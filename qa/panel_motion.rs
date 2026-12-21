// Дополнение только к --test-profile ... --wave-preview. Никаких событий мыши ОС.
// Проверяем подряд кадры OpenGL, включая кадры смены области окна Windows.
use super::*;
use std::fmt::Write as _;

pub(super) const START: u8 = 114;

#[derive(Default)]
pub(super) struct MotionProbe {
    samples: String,
    settled: u8,
}

impl MotionProbe {
    pub(super) fn begin(&mut self) {
        self.samples = String::from("step,ms,width,height,alpha,settled\n");
        self.settled = 0;
    }
}

// Самодостаточная тестовая обложка, без локальных макетов и изображений пользователя.
pub(super) fn fixture_cover() -> crate::media::Cover {
    const N: usize = 256;
    let mut rgba = Vec::with_capacity(N * N * 4);
    for j in 0..N {
        for i in 0..N {
            let x = i as f32 / N as f32;
            let y = j as f32 / N as f32;
            let d = (x - 0.69).hypot(y - 0.25);
            let light = (-d * 4.0).exp();
            let mut color = [
                133. + 206. * y + light * 84.,
                46. + 128. * y + light * 56.,
                98. + 15. * y,
            ];
            if d < 0.112 {
                color = [255., 220. - 94. * (y - 0.25), 134.];
            }
            for n in 0..5 {
                let t = n as f32;
                let rise = 0.34
                    + 0.12 * t
                    + 0.115 * (x * 4.7 + t * 1.8).sin()
                    + 0.039 * (x * 13. - t * 0.9).cos()
                    + 0.02 * (x * 23. + t * 2.5).sin();
                if y > rise {
                    color = [
                        199. - 40. * t + 36. * x,
                        67. - 11. * t,
                        80. - 8. * t + 22. * x,
                    ];
                }
            }
            rgba.extend_from_slice(&[color[0] as u8, color[1] as u8, color[2] as u8, 255]);
        }
    }
    crate::media::Cover {
        key: 221,
        size: [N, N],
        rgba,
    }
}

impl TimerApp {
    pub(super) fn probe_motion(&mut self, ctx: &egui::Context, stage: u8, since: Instant) {
        let step = stage - START;
        let elapsed = since.elapsed().as_millis();
        let profile = storage::get_default_path();
        // Ждём фактического завершения движения и ещё три кадра. Под нагрузкой
        // копирование буфера может быть медленным, одного таймера недостаточно.
        if elapsed > 9000 {
            let _ = std::fs::write(
                profile.join("native-wave-error.txt"),
                format!("Завис переход {step}"),
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if let Some(img) = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        }) {
            if let Some(bounds) = self.surface.bounds {
                let pp = ctx.pixels_per_point();
                let mut min_alpha = 255;
                // В этой раскладке сверху таймер, ниже дата и кнопки, обложка справа.
                let origin = -bounds.min.to_vec2();
                for (x, y) in [(134., 32.), (42., 104.), (176., 104.), (346., 68.)] {
                    for dx in [-9., 0., 9.] {
                        for dy in [-9., 0., 9.] {
                            let p = (origin + vec2(x + dx, y + dy)) * pp;
                            let ic = (p.x.round() as usize, p.y.round() as usize);
                            let alpha = if ic.0 < img.width() && ic.1 < img.height() {
                                img[ic].a()
                            } else {
                                0
                            };
                            min_alpha = min_alpha.min(alpha);
                        }
                    }
                }
                let settled = self.wave.panels_settled();
                self.motion_probe.settled = if settled {
                    self.motion_probe.settled + 1
                } else {
                    0
                };
                let _ = writeln!(
                    self.motion_probe.samples,
                    "{step},{elapsed},{},{},{},{}",
                    img.width(),
                    img.height(),
                    min_alpha,
                    u8::from(settled)
                );
            }
        }
        if self.motion_probe.settled >= 3 {
            self.motion_probe.settled = 0;
            match step {
                0 | 1 => self.wave_toggle_quick(Quick::Panel(Page::Wifi)),
                2 => self.wave_go(Page::Timers),
                4 => self.wave_go(Page::Notes),
                3 | 5 => self.wave_home(None),
                _ => {
                    let _ = std::fs::write(profile.join("motion.csv"), &self.motion_probe.samples);
                    let _ = std::fs::write(
                        profile.join("native-wave-ok.txt"),
                        "Cover, dock, panels, reminders, media, Jarvis and transitions rendered.",
                    );
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
            self.wave_preview = Some((stage + 1, Instant::now()));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        ctx.request_repaint();
    }
}
