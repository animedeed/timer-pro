//! Подсветка плашки. Поток захвата передаёт интерфейсу только время импульса.
use crate::media::Snapshot;
use eframe::egui;
#[cfg(test)]
use eframe::egui::{Color32, Rect, Ui};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct MusicGlow {
    #[cfg(windows)]
    session: Option<Session>,
    #[cfg(windows)]
    exclusive: std::sync::Arc<std::sync::Mutex<()>>,
    pulse: Option<(Instant, f32)>,
    alternate: bool,
    playing: bool,
    faded_at: Option<Instant>,
}

#[cfg(windows)]
struct Session {
    source: String,
    title: String,
    artist: String,
    position: Option<f64>,
    pulses: std::sync::mpsc::Receiver<Instant>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(windows)]
impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
    }
}

#[cfg(windows)]
impl Session {
    fn start(
        ctx: egui::Context,
        track: &Snapshot,
        position: Option<f64>,
        exclusive: std::sync::Arc<std::sync::Mutex<()>>,
    ) -> Option<Self> {
        use crate::beat_capture::{SAMPLE_RATE, capture_until};
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let source = track.source_id.clone();
        let (tx, pulses) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("music-glow".into())
            .spawn(move || {
                let stopped = || cancelled.load(Ordering::Acquire);
                while !stopped() {
                    // При смене песни предыдущая активация Windows может ещё выполняться.
                    let _guard = match exclusive.try_lock() {
                        Ok(guard) => guard,
                        Err(std::sync::TryLockError::WouldBlock) => {
                            std::thread::sleep(Duration::from_millis(25));
                            continue;
                        }
                        Err(std::sync::TryLockError::Poisoned(err)) => err.into_inner(),
                    };
                    if let Some(pid) = crate::volume::music_pid(&source) {
                        if stopped() {
                            return;
                        }
                        let mut detector = crate::beat::BeatDetector::new(SAMPLE_RATE);
                        let mut check_at = Instant::now() + Duration::from_secs(3);
                        let _ = capture_until(
                            pid,
                            Duration::MAX,
                            || {},
                            || {
                                if stopped() {
                                    return true;
                                }
                                if Instant::now() >= check_at {
                                    check_at = Instant::now() + Duration::from_secs(3);
                                    return crate::volume::music_pid(&source) != Some(pid)
                                        || stopped();
                                }
                                false
                            },
                            |samples| {
                                if samples.is_empty() {
                                    detector.reset();
                                    return;
                                }
                                for block in samples.chunks(441) {
                                    if detector.push(block) && tx.try_send(Instant::now()).is_ok() {
                                        ctx.request_repaint();
                                    }
                                }
                            },
                        );
                    }
                    drop(_guard);
                    if !stopped() {
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            })
            .ok()?;
        Some(Self {
            source: track.source_id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            position,
            pulses,
            stop,
        })
    }
}

impl MusicGlow {
    pub fn reset(&mut self) {
        #[cfg(windows)]
        {
            self.session = None;
        }
        self.pulse = None;
        self.playing = false;
        self.faded_at = None;
    }

    #[cfg(windows)]
    pub fn sync(&mut self, ctx: &egui::Context, active: bool, snapshot: Option<&Snapshot>) {
        let Some(track) = snapshot.filter(|s| s.playing) else {
            #[cfg(windows)]
            {
                self.session = None;
            }
            if self.playing {
                self.playing = false;
                self.faded_at = Some(Instant::now());
            }
            return;
        };
        self.playing = true;
        self.faded_at = None;
        if !active || track.source_id.is_empty() {
            self.session = None;
            return;
        }
        let position = track.progress.map(|p| f64::from(p) * track.duration_secs);
        let changed = self.session.as_ref().is_some_and(|session| {
            session.source != track.source_id
                || session.title != track.title
                || session.artist != track.artist
                || session.position.zip(position).is_some_and(|(old, new)| {
                    let tolerance = (track.duration_secs / 100.0).max(4.0);
                    new < old - tolerance || new > old + tolerance
                })
        });
        if changed {
            self.session = None;
            self.faded_at = Some(Instant::now());
            self.pulse = None;
        }
        if let Some(session) = self.session.as_mut() {
            session.position = position;
            if let Ok(instant) = session.pulses.try_recv() {
                let from = self.pulse.map_or(0.0, |(last, initial)| {
                    envelope(
                        instant.saturating_duration_since(last).as_secs_f32(),
                        initial,
                    )
                });
                self.alternate = !self.alternate;
                self.pulse = Some((instant, from));
            }
        } else {
            self.session = Session::start(ctx.clone(), track, position, self.exclusive.clone());
        }
        self.faded_at = None;
    }

    #[cfg(not(windows))]
    pub fn sync(&mut self, _: &egui::Context, _: bool, _: Option<&Snapshot>) {}

    // Expose the signal without coupling the new widget to the classic player surface.
    pub fn recent_real_beat(&self)->bool{
        self.playing&&self.pulse.is_some_and(|(at,_)|at.elapsed()<Duration::from_secs(3))
    }
    pub fn wave_direction(&self,preview:Option<Duration>)->f32{
        let right=preview.map_or(self.alternate,|dt| (dt.as_millis()/500)%2==0);
        if right {1.} else {-1.}
    }
    pub fn wave_energy(&self, preview:Option<Duration>)->f32{
        if let Some(dt)=preview {return envelope((dt.as_millis()%500) as f32/1000.,0.);}
        self.pulse.map_or(0.,|(at,from)|envelope(at.elapsed().as_secs_f32(),from))
    }

    /// Полный фон плеера; вызывается до отрисовки его содержимого.
    #[cfg(test)]
    pub fn backdrop(
        &self,
        ui: &Ui,
        rect: Rect,
        accent: Color32,
        light: bool,
        above: bool,
        playing: bool,
        motion: bool,
        enabled: bool,
        preview: Option<Duration>,
    ) {
        if !ui.is_rect_visible(rect) || rect.width() <= 2.0 || rect.height() <= 2.0 {
            return;
        }
        let fade = if playing {
            1.
        } else {
            self.faded_at
                .map_or(0., |at| decay(at.elapsed().as_secs_f32()))
        };
        let beat = if let Some(elapsed) = preview {
            envelope((elapsed.as_millis() % 500) as f32 / 1000.0, 0.0)
        } else {
            self.pulse.map_or(0., |(instant, from)| {
                envelope(instant.elapsed().as_secs_f32(), from)
            }) * fade
        };
        let base = if motion {
            if enabled { 0.38 } else { 0.64 }
        } else {
            0.
        };
        let power = (base * fade + beat * 0.62).min(1.);
        let animated = preview.is_some()
            || (motion && fade > 0.)
            || self
                .pulse
                .is_some_and(|(at, _)| at.elapsed().as_secs_f32() < PULSE_SECS);
        let time = ui.input(|i| i.time as f32);
        let mesh = backdrop_mesh(
            rect,
            accent,
            light,
            above,
            time,
            power,
            beat,
            ui.ctx().pixels_per_point(),
        );
        ui.painter().add(mesh);
        if animated {
            schedule_frame(ui, 16);
        }
    }
}

// На концах шаг по углу, иначе первый отрезок скругления выглядит прямым.
#[cfg(test)]
const CAP: usize = 20;
#[cfg(test)]
const STEPS: usize = 192;
const PULSE_SECS: f32 = 0.4;

// Полосы заполняют вогнутый волнистый контур без отсечения свечения.
#[cfg(test)]
fn backdrop_mesh(
    rect: Rect,
    accent: Color32,
    light: bool,
    above: bool,
    time: f32,
    power: f32,
    beat: f32,
    scale: f32,
) -> egui::Mesh {
    use std::f32::consts::PI;
    // Граница в физических пикселях не должна утолщаться при переходе на другой монитор.
    let feather = (1.35 / scale.max(0.5)).min(rect.width().min(rect.height()) * 0.2);
    let body = rect.height() * 66.0 / 82.0 - 2.0 * feather;
    let rect = rect.shrink(feather);
    let wave_space = rect.height() - body;
    let radius = (body * (if light { 24.0 } else { 31.0 }) / 66.0).min(rect.width() / 2.0);
    let base = if light {
        Color32::from_rgb(222, 244, 234)
    } else {
        Color32::from_rgb(24, 25, 42)
    };
    let tint = if light {
        accent.lerp_to_gamma(Color32::from_rgb(177, 229, 208), 0.65)
    } else {
        accent
    };
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(7 * (STEPS + 1));
    mesh.indices.reserve(36 * (STEPS + 1));
    for i in 0..=STEPS {
        let j = i.min(STEPS - i);
        let offset = if j < CAP {
            radius * (1.0 - (j as f32 * PI / (2. * CAP as f32)).cos())
        } else {
            radius + (rect.width() - 2. * radius) * (j - CAP) as f32 / (STEPS - 2 * CAP) as f32
        };
        let x = if i > STEPS / 2 {
            rect.width() - offset
        } else {
            offset
        };
        let edge = offset;
        let round = if edge < radius {
            radius - (radius * radius - (radius - edge).powi(2)).max(0.0).sqrt()
        } else {
            0.0
        };
        let f = ((x - radius) / (rect.width() - 2.0 * radius).max(0.001)).clamp(0.0, 1.0);
        let env = (PI * f).sin().max(0.0).powf(1.2);
        let u = ((f - 0.5).powi(2) + 0.0004).sqrt() - 0.02;
        let pulse = 0.5 + 0.5 * (time * 2.0 * PI + u * 3.0).cos();
        let a = if light {
            (0.5 + 0.5 * (14.0 * PI * u + (time * 2.7).sin() * (u * 6.0).sin()).cos()).powf(1.6)
        } else {
            0.5 + 0.5 * (8.0 * PI * u - time * 3.3).cos()
        };
        let b = 0.5 + 0.5 * (20.0 * u + time * 4.0).sin();
        let wave = wave_space
            * power
            * env
            * (1.3 + (if light { 13.0 } else { 10.0 }) * a * (0.4 + 0.4 * pulse + 0.2 * b))
            / 16.0;
        let y0 = round;
        let y1 = body - round + wave;
        let point = |y: f32| {
            egui::pos2(
                rect.left() + x,
                if above {
                    rect.bottom() - y
                } else {
                    rect.top() + y
                },
            )
        };
        let glow =
            (-(x / rect.width() - 0.28 - 0.17 * power * (time * 0.86).sin()).powi(2) / 0.065).exp();
        let glow2 = (-(x / rect.width() - 0.83).powi(2) / 0.045).exp();
        let strength = if light { 0.15 } else { 0.35 };
        let color = base.lerp_to_gamma(
            tint,
            ((glow + glow2 * 0.45) * strength * (0.75 + power * 0.35 + beat * 0.8)).min(0.75),
        );
        let middle = base.lerp_to_gamma(color, 0.75);
        let index = mesh.vertices.len() as u32;
        for (y, c) in [(y0, color), ((y0 + y1) * 0.5, middle), (y1, color)] {
            mesh.colored_vertex(point(y), c);
        }
        if i > 0 {
            for row in 0..2 {
                let a = index - 3 + row;
                let b = index + row;
                mesh.add_triangle(a, b, b + 1);
                mesh.add_triangle(a, b + 1, a + 1);
            }
        }
    }
    // У произвольного Mesh нет автоматического сглаживания egui. Внешняя полоса
    // переходит от цвета рамки к прозрачности строго по нормали, в том числе в изгибах.
    let count = 2 * (STEPS + 1);
    let edge = |i: usize| {
        if i <= STEPS {
            3 * i
        } else {
            3 * (count - 1 - i) + 2
        }
    };
    let rim = if light {
        Color32::from_rgb(91, 156, 142)
    } else {
        Color32::WHITE
    };
    let start = mesh.vertices.len() as u32;
    for i in 0..count {
        let vertex = mesh.vertices[edge(i)];
        let prev = mesh.vertices[edge((i + count - 1) % count)].pos;
        let next = mesh.vertices[edge((i + 1) % count)].pos;
        let tangent =
            ((vertex.pos - prev).normalized() + (next - vertex.pos).normalized()).normalized();
        let outward = egui::vec2(tangent.y, -tangent.x) * if above { -feather } else { feather };
        let border = vertex
            .color
            .lerp_to_gamma(rim, if light { 0.32 } else { 0.19 });
        mesh.colored_vertex(vertex.pos + outward * 0.23, border);
        mesh.colored_vertex(vertex.pos + outward, Color32::TRANSPARENT);
    }
    for i in 0..count {
        let j = (i + 1) % count;
        let a = start + 2 * i as u32;
        let b = start + 2 * j as u32;
        mesh.add_triangle(edge(i) as u32, edge(j) as u32, b);
        mesh.add_triangle(edge(i) as u32, b, a);
        mesh.add_triangle(a, b, b + 1);
        mesh.add_triangle(a, b + 1, a + 1);
    }
    mesh
}

#[cfg(test)]
fn decay(seconds: f32) -> f32 {
    let v = (1. - seconds / 0.65).clamp(0., 1.);
    v * v * (3. - 2. * v)
}

#[cfg(test)]
fn schedule_frame(ui: &Ui, delay_ms: u64) {
    // egui 0.36 вычитает predicted_dt из задержки. Без поправки получаем
    // непрерывные перерисовки даже для короткого подъёма яркости.
    let prediction = ui.input(|i| i.predicted_dt);
    ui.ctx().request_repaint_after(
        Duration::from_millis(delay_ms)
            + Duration::try_from_secs_f32(prediction).unwrap_or_default(),
    );
}

fn envelope(age: f32, from: f32) -> f32 {
    let smooth = |x: f32| x * x * (3.0 - 2.0 * x);
    if age < 0.08 {
        from + (1.0 - from) * smooth(age / 0.08)
    } else {
        1.0 - smooth(((age - 0.08) / (PULSE_SECS - 0.08)).min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curved_fill_has_continuous_transparent_fringe() {
        let rect = Rect::from_min_size(egui::pos2(0.3, 0.7), egui::vec2(326., 82.));
        for scale in [1., 1.25, 1.5, 2.] {
            for above in [false, true] {
                for light in [false, true] {
                    let mesh = backdrop_mesh(
                        rect,
                        Color32::LIGHT_BLUE,
                        light,
                        above,
                        0.6,
                        1.0,
                        0.8,
                        scale,
                    );
                    let fringe = &mesh.vertices[3 * (STEPS + 1)..];
                    assert_eq!(fringe.len(), 4 * (STEPS + 1));
                    for pair in fringe.chunks_exact(2) {
                        assert_eq!((pair[0].color.a(), pair[1].color.a()), (255, 0));
                        assert!(((pair[0].pos - pair[1].pos).length() * scale - 1.04).abs() < 0.01);
                    }
                }
            }
        }
    }

    #[test]
    fn backdrop_geometry_is_symmetric_mirrored_and_bounded() {
        for width in [326.0, 350.0] {
            let rect = Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(width, 82.0));
            for time in [0.0, 0.37, 1.2] {
                let mesh = backdrop_mesh(
                    rect,
                    Color32::LIGHT_BLUE,
                    false,
                    false,
                    time,
                    1.0,
                    0.5,
                    1.25,
                );
                let mirror =
                    backdrop_mesh(rect, Color32::LIGHT_BLUE, false, true, time, 1.0, 0.5, 1.25);
                assert!(mesh.is_valid() && mirror.is_valid());
                assert!(
                    mesh.vertices
                        .iter()
                        .all(|v| rect.expand(0.001).contains(v.pos))
                );
                for (a, b) in mesh.vertices.iter().zip(&mirror.vertices) {
                    assert!((a.pos.x - b.pos.x).abs() < 0.001);
                    assert!((a.pos.y + b.pos.y - rect.top() - rect.bottom()).abs() < 0.001);
                }
                for i in 0..=STEPS {
                    let a = mesh.vertices[i * 3 + 2].pos.y;
                    let b = mesh.vertices[(STEPS - i) * 3 + 2].pos.y;
                    assert!((a - b).abs() < 0.001);
                }
            }
        }
    }
    #[test]
    fn backdrop_moves_only_when_power_is_present() {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(326.0, 82.0));
        let render = |time, power| {
            backdrop_mesh(
                rect,
                Color32::LIGHT_BLUE,
                true,
                false,
                time,
                power,
                0.0,
                1.0,
            )
        };
        let positions =
            |mesh: egui::Mesh| mesh.vertices.into_iter().map(|v| v.pos).collect::<Vec<_>>();
        assert_eq!(positions(render(0.0, 0.0)), positions(render(1.0, 0.0)));
        assert_ne!(positions(render(0.0, 0.35)), positions(render(1.0, 0.35)));
    }
    #[test]
    fn pulse_is_continuous_on_fast_beats() {
        let prior = envelope(0.2, 0.0);
        assert!(prior > 0.0 && prior < 1.0);
        assert_eq!(envelope(0.0, prior), prior);
        assert_eq!(envelope(0.08, prior), 1.0);
        assert_eq!(envelope(0.41, prior), 0.0);
    }
    #[test]
    fn pause_fades_without_a_jump() {
        assert_eq!(decay(0.), 1.);
        assert!((decay(0.325) - 0.5).abs() < 0.001);
        assert_eq!(decay(0.65), 0.);
        assert_eq!(decay(1.), 0.);
    }

    #[test]
    fn real_attack_gain_is_visible_and_bounded() {
        use crate::beat::attack_gain;
        assert!(attack_gain(0.02, 0.001) > 0.7);
        assert_eq!(attack_gain(0.0001, 0.01), 0.0);
        assert!(attack_gain(1.0, 0.0001) <= 1.0);
    }
    #[test]
    fn backdrop_stays_inside_and_responds_to_accent_and_pulse() {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(326.0, 82.0));
        let render = |accent, beat| backdrop_mesh(rect, accent, false, false, 0.0, 0.35, beat, 1.0);
        let a = render(Color32::LIGHT_BLUE, 0.0);
        let b = render(Color32::LIGHT_RED, 0.0);
        let c = render(Color32::LIGHT_BLUE, 1.0);
        assert!(a.is_valid());
        assert!(
            a.vertices
                .iter()
                .all(|v| rect.expand(0.001).contains(v.pos))
        );
        assert!(
            a.vertices
                .iter()
                .zip(&b.vertices)
                .any(|(x, y)| x.color != y.color)
        );
        assert!(
            a.vertices
                .iter()
                .zip(&c.vertices)
                .any(|(x, y)| x.color != y.color)
        );
    }
}
