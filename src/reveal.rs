//! Плашка вытягивается из видимого края и раскрывается. Связь с плиткой рисует wave_panels.
//! Поля сразу размечаются в конечном размере — их текст не растягивается.
use crate::{kit, theme as t};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Ui, UiBuilder, Vec2};
#[cfg(test)]
use eframe::egui::{Stroke, StrokeKind};
#[cfg(test)]
use egui_phosphor::regular as ph;

fn span(p: f32, from: f32, to: f32) -> f32 {
    let x = ((p - from) / (to - from)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// Длинная кромка движется с почти постоянной скоростью, с мягкими краями разгона.
fn unroll(p: f32, from: f32, to: f32) -> f32 {
    let x = ((p - from) / (to - from)).clamp(0., 1.);
    const EDGE: f32 = 0.18;
    let end = 2. * EDGE * (1. - EDGE);
    if x < EDGE {
        x * x / end
    } else if x > 1. - EDGE {
        1. - (1. - x).powi(2) / end
    } else {
        (x - EDGE / 2.) / (1. - EDGE)
    }
}

#[derive(Default)]
pub struct Motion {
    phase: f32,
    speed: f32,
    last_frame: Option<f64>,
    pending_time: f32,
    opening: bool,
    open_time: f32,
}

impl Motion {
    pub fn hidden(&self) -> bool {
        self.phase == 0.
    }

    pub(crate) fn at_target(&self, open: bool) -> bool {
        self.phase == if open { 1. } else { 0. }
    }

    pub fn advance(&mut self, ctx: &egui::Context, open: bool, close_time: f32) -> f32 {
        ctx.input(|i| self.tick(i.time, i.predicted_dt, open, close_time));
        if !self.at_target(open) {
            ctx.request_repaint();
        }
        self.phase
    }

    pub fn settle(&mut self, open: bool) -> f32 {
        self.phase = if open { 1. } else { 0. };
        self.opening = open;
        self.speed = 0.;
        self.pending_time = 0.;
        self.last_frame = None;
        self.phase
    }

    pub fn advance_timed(
        &mut self,
        ctx: &egui::Context,
        open: bool,
        open_time: f32,
        close_time: f32,
    ) -> f32 {
        self.open_time = open_time;
        self.advance(ctx, open, close_time)
    }

    fn tick(&mut self, time: f64, predicted_dt: f32, open: bool, close_time: f32) {
        let first_step = predicted_dt.clamp(0., 1. / 60.);
        let elapsed = self
            .last_frame
            .replace(time)
            .map_or(first_step, |last| (time - last).max(0.) as f32);
        let turning = self.opening != open;
        self.opening = open;
        if self.at_target(open) {
            self.pending_time = 0.;
            return;
        }
        if turning || elapsed >= t::ANIM_REVEAL_PAUSE {
            self.pending_time = 0.;
            self.step(elapsed.min(first_step), open, close_time);
        } else if elapsed > 0. {
            // Короткий следующий кадр догоняет длинный в пределах прежнего шага.
            let available = elapsed + self.pending_time;
            let dt = available.min(t::ANIM_REVEAL_MAX_STEP);
            self.pending_time = (available - dt).min(t::ANIM_REVEAL_MAX_STEP);
            self.step(dt, open, close_time);
        }
    }

    fn step(&mut self, dt: f32, open: bool, close_time: f32) {
        let target_speed = if open {
            1. / if self.open_time > 0. {
                self.open_time
            } else {
                t::ANIM_MENU_OPEN
            }
        } else {
            -1. / close_time
        };
        let turn = t::ANIM_REVEAL_TURN;
        // Интеграл скорости даёт ту же траекторию при разном шаге кадра.
        let blend = -(-dt / turn).exp_m1();
        self.phase = (self.phase + target_speed * dt + (self.speed - target_speed) * turn * blend)
            .clamp(0., 1.);
        self.speed += (target_speed - self.speed) * blend;
        if self.phase == 0. || self.phase == 1. {
            self.speed = 0.;
        }
    }
}

/// Место соединения со стопкой. Корень перемычки рисуется под родителем.
#[derive(Clone, Copy)]
pub struct Origin {
    root: Pos2,
    axis: Vec2,
}

impl Origin {
    #[cfg(test)]
    pub fn menu(parent: Rect, up: bool, wave: bool) -> Self {
        let axis = vec2(0., if up { -1. } else { 1. });
        // Свободные 16 точек плеера отведены под волну. Основание капли
        // заходит под сплошную часть на пару точек даже в паузе.
        let inset = if wave { 18. } else { 3. };
        Self {
            root: parent.center() + axis * (parent.height() / 2. - inset),
            axis,
        }
    }

    #[cfg(test)]
    pub fn notes(widget: Rect, right: bool) -> Self {
        let axis = vec2(if right { 1. } else { -1. }, 0.);
        Self {
            root: widget.center() + axis * (widget.width() / 2. - 6.),
            axis,
        }
    }

    #[cfg(test)]
    pub fn menu_stack(widget: Rect, player: Option<Rect>, up: bool, action_x: f32) -> Self {
        let mut edge = Self::menu(widget, up, false);
        if let Some(player) = player {
            let player_edge = Self::menu(player, up, false);
            let wave = ((player.height() - t::MUSIC_MINI_H) / (t::MUSIC_H - t::MUSIC_MINI_H))
                .clamp(0., 1.);
            let player_y = player_edge.root.y - edge.axis.y * (15. * wave);
            // При пересечении виджета обе кромки сходятся в одной координате.
            edge.root.y = if up {
                edge.root.y.min(player_y)
            } else {
                edge.root.y.max(player_y)
            };
        }
        edge.root.x = action_x;
        edge
    }

    // У панели «Обложки» корень находится на грани конкретной видимой плитки.
    pub(crate) fn attached(point: Pos2, axis: Vec2) -> Self {
        Self {
            root: point - axis * 2.,
            axis,
        }
    }

    fn sideways(self) -> bool {
        self.axis.x != 0.
    }
}

pub(crate) struct Reveal {
    pub(crate) shell: Rect,
    label_y: f32,
    #[cfg(test)]
    tint: f32,
    title: f32,
    content: f32,
}

impl Reveal {
    pub(crate) fn at(full: Rect, origin: Origin, p: f32) -> Self {
        let p = p.clamp(0., 1.);
        let side = origin.sideways();
        let travel = span(p, 0., 0.32);
        let pill = span(p, 0.10, 0.36);
        // Шапка должна уже помещаться, когда становятся читаемы надписи.
        let across = unroll(p, 0.27, if side { 0.72 } else { 0.68 });
        let height = unroll(p, 0.28, 1.);
        let diameter = (8. + 20. * span(p, 0., 0.21)).min(full.width().min(full.height()));
        let w = egui::lerp(diameter..=full.width().min(136.), pill);
        let h = egui::lerp(diameter..=full.height().min(42.), pill);
        let within =
            |value: f32, center: f32, room: f32| center + (value - center).clamp(-room, room);
        let landing = if side {
            pos2(
                full.center().x - origin.axis.x * (full.width() - w) / 2.,
                within(origin.root.y, full.center().y, (full.height() - h) / 2.),
            )
        } else {
            pos2(
                within(origin.root.x, full.center().x, (full.width() - w) / 2.),
                full.center().y - origin.axis.y * (full.height() - h) / 2.,
            )
        };
        let start = origin.root - origin.axis * 6.;
        let capsule = Rect::from_center_size(start.lerp(landing, travel), vec2(w, h));
        let edge = |from: Pos2, to: Pos2| {
            pos2(
                egui::lerp(from.x..=to.x, across),
                egui::lerp(from.y..=to.y, height),
            )
        };
        let shell = Rect::from_min_max(edge(capsule.min, full.min), edge(capsule.max, full.max));
        Self {
            shell,
            label_y: capsule.center().y,
            #[cfg(test)]
            tint: 1. - span(p, 0.14, 0.43),
            title: span(p, 0.26, 0.34) * (1. - span(p, 0.45, 0.57)),
            content: span(p, 0.55, 0.84),
        }
    }
}

// Шейка остаётся видимой в начале раскрытия подписи и сходится при обратном ходе.
#[cfg(test)]
fn bridge(ui: &Ui, origin: Origin, drop: Rect, p: f32, fill: Color32) {
    let length = (drop.center() - origin.root).dot(origin.axis);
    let release = 1. - span(p, 0.23, 0.39);
    if release <= 0. || length <= 0. {
        return;
    }
    let end = (drop.height().min(drop.width()) * 0.39).min(14.);
    let neck = end.min(7.) * (1. - span(p, 0.19, 0.35));
    let start = if origin.sideways() { 15. } else { 23. };
    let side = origin.axis.rot90();
    let fringe = 1.12 / ui.pixels_per_point();
    let mut mesh = egui::Mesh::default();
    for i in 0..=28 {
        let t = i as f32 / 28.;
        let center = origin.root + origin.axis * (length * t);
        let r = (neck + (start - neck) * (1. - t).powi(3) + (end - neck) * t.powi(3)) * release;
        let body = kit::lerp(t::BLOCK_BG(), fill, span(t, 0., 0.75));
        let body = body.gamma_multiply(release);
        let first = mesh.vertices.len() as u32;
        for (x, color) in [
            (-r - fringe, Color32::TRANSPARENT),
            (-r, body),
            (r, body),
            (r + fringe, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(center + side * x, color);
        }
        if i > 0 {
            for j in 0..3 {
                let b = first + j;
                mesh.add_triangle(b - 4, b, b + 1);
                mesh.add_triangle(b - 4, b + 1, b - 3);
            }
        }
    }
    ui.painter().add(mesh);
}

#[cfg(test)]
pub fn panel(
    ui: &mut Ui,
    full: Rect,
    origin: Origin,
    p: f32,
    title: &str,
    accent: Color32,
    open: bool,
) -> Option<Ui> {
    let notes = origin.sideways();
    let r = Reveal::at(full, origin, p);
    let radius = (r.shell.height().min(r.shell.width()) / 2.)
        .min(t::block_radius() as f32)
        .round() as u8;
    let fill = kit::lerp(t::BLOCK_BG(), accent, r.tint);
    bridge(ui, origin, r.shell, p, fill);
    ui.painter().rect(
        r.shell,
        radius,
        fill,
        Stroke::new(1., t::BLOCK_STROKE().gamma_multiply(span(p, 0.19, 0.40))),
        StrokeKind::Inside,
    );
    r.content_ui(
        ui,
        full,
        p,
        title,
        notes.then_some(ph::NOTEPAD),
        accent,
        open,
        if notes { "notes" } else { "menu" },
    )
}

impl Reveal {
    // Поля получают конечную ширину до начала анимации. Закрытая часть не обрабатывает ввод.
    pub(crate) fn content_ui(
        &self,
        ui: &mut Ui,
        full: Rect,
        p: f32,
        title: &str,
        icon: Option<&'static str>,
        accent: Color32,
        open: bool,
        id: &'static str,
    ) -> Option<Ui> {
        let r = self;
        let radius = (r.shell.height().min(r.shell.width()) / 2.)
            .min(t::block_radius() as f32)
            .round();
        if r.title > 0. {
            let center = pos2(r.shell.center().x, r.label_y);
            let text = kit::galley(ui, title, t::medium(13.), t::TEXT_PRIMARY());
            let mark = if icon.is_some() { 24. } else { 15. };
            let left = center.x - (text.size().x + mark) / 2.;
            let title_opacity = r.title * span(left - r.shell.left(), 8., 14.);
            if title_opacity > 0. {
                let mut label = ui.painter().with_clip_rect(r.shell);
                label.multiply_opacity(title_opacity);
                if let Some(glyph) = icon {
                    label.text(
                        pos2(left + 8., center.y),
                        Align2::CENTER_CENTER,
                        glyph,
                        t::icon(17., false),
                        accent,
                    );
                } else {
                    label.circle_filled(pos2(left + 3.5, center.y), 3.5, accent);
                }
                kit::paint_galley(
                    &label,
                    pos2(left + mark, center.y),
                    Align2::LEFT_CENTER,
                    text,
                    t::TEXT_PRIMARY(),
                );
            }
        }
        if r.content <= 0. {
            return None;
        }
        // При росте вверх шапка следует за краем, чтобы отсечение не перечёркивало название.
        let content_rect = full.translate(vec2(0., r.shell.top() - full.top()));
        let mut content = ui.new_child(UiBuilder::new().max_rect(content_rect).id_salt(id));
        let clip = if p < 1. {
            r.shell
                .shrink(radius * (1. - std::f32::consts::FRAC_1_SQRT_2))
        } else {
            r.shell.intersect(content_rect)
        };
        content.set_clip_rect(clip.intersect(ui.clip_rect()));
        if p < 1. || !open {
            let opacity = content.opacity();
            content.disable();
            content.set_opacity(opacity * r.content);
        }
        Some(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_root_follows_painted_player_then_hands_off_to_widget() {
        let widget = Rect::from_min_size(pos2(0., 200.), vec2(t::WINDOW_W, t::WIDGET_H));
        let action_x = 295.;
        let gap = 6.;
        for up in [false, true] {
            for h in [t::MUSIC_MINI_H, t::MUSIC_H] {
                let widget_edge = Origin::menu(widget, up, false).root.y;
                let player_y = if up {
                    widget.top() - h - gap
                } else {
                    widget.bottom() + gap
                };
                let player = Rect::from_min_size(pos2(12., player_y), vec2(t::MUSIC_W, h));
                let player_edge = |r| Origin::menu(r, up, h == t::MUSIC_H).root.y;
                let mut prev = Origin::menu_stack(widget, Some(player), up, action_x).root;
                assert_eq!(prev, pos2(action_x, player_edge(player)));
                for step in 1..=140 {
                    let y = if up { step as f32 } else { -(step as f32) };
                    let moved = player.translate(vec2(0., y));
                    let root = Origin::menu_stack(widget, Some(moved), up, action_x).root;
                    assert!((root.y - prev.y).abs() <= 1.);
                    assert!(root.y == widget_edge || root.y == player_edge(moved));
                    assert_eq!(root.x, action_x);
                    prev = root;
                }
                assert_eq!(prev, pos2(action_x, widget_edge));
                assert_eq!(Origin::menu_stack(widget, None, up, action_x).root, prev);
            }
        }
    }

    #[test]
    fn n7_144hz_reversals_keep_anchor_and_bounds() {
        let anchor = pos2(-913., 1107.);
        let mut frames = 0;
        let mut drift = 0_f32;
        for dpi in [1_f32, 1.25, 1.5] {
            for up in [false, true] {
                for side in [None, Some(false), Some(true)] {
                    let widget = Rect::from_min_size(Pos2::ZERO, vec2(t::WINDOW_W, t::WIDGET_H));
                    let gap = 11.;
                    let (origin, full, close) = if let Some(right) = side {
                        let x = if right {
                            widget.right() + gap
                        } else {
                            -gap - t::NOTES_W
                        };
                        let y = if up { widget.bottom() - 700. } else { 0. };
                        (
                            Origin::notes(widget, right),
                            Rect::from_min_size(pos2(x, y), vec2(t::NOTES_W, 700.)),
                            t::ANIM_NOTES_CLOSE,
                        )
                    } else {
                        let y = if up {
                            -gap - t::MENU_H
                        } else {
                            widget.bottom() + gap
                        };
                        (
                            Origin::menu_stack(widget, None, up, 175.),
                            Rect::from_min_size(pos2(0., y), vec2(t::WINDOW_W, t::MENU_H)),
                            t::ANIM_MENU_CLOSE,
                        )
                    };
                    let mut motion = Motion::default();
                    let mut window = widget;
                    let mut turns = 0;
                    let mut last_speed = 0_f32;
                    for i in 0..440 {
                        let open = i < 80 || (108..290).contains(&i);
                        motion.tick(i as f64 / 144., 1. / 144., open, close);
                        if last_speed * motion.speed < 0. {
                            turns += 1;
                        }
                        last_speed = motion.speed;
                        let next = if open || !motion.hidden() {
                            widget.union(full)
                        } else {
                            widget
                        };
                        // Кадр до применения команды и повтор после округления позиции Windows.
                        for bounds in [window, next] {
                            let min_px = anchor + bounds.min.to_vec2() * dpi;
                            let min = pos2(min_px.x.round(), min_px.y.round());
                            let offset = crate::app::widget_offset(anchor, min / dpi, dpi);
                            drift = drift.max((min + offset * dpi).distance(anchor));
                        }
                        window = next;
                        if !motion.hidden() {
                            let shell = Reveal::at(full, origin, motion.phase).shell;
                            assert!(window.expand(0.001).contains_rect(shell));
                            assert!(shell.width() <= full.width() + 0.001);
                            assert!(shell.height() <= full.height() + 0.001);
                        }
                        if i == 289 {
                            assert_eq!(motion.phase, 1.);
                        }
                        frames += 1;
                    }
                    assert_eq!(turns, 2);
                    assert!(motion.hidden());
                    assert_eq!(window, widget);
                }
            }
        }
        assert!(drift < 0.001);
        eprintln!("144 Гц, {frames} шагов, максимум ошибки якоря {drift} px");
    }

    #[test]
    fn drop_leaves_real_edge_and_meets_panel_on_all_sides() {
        let parent = Rect::from_min_size(pos2(400., 700.), vec2(350., 82.));
        for gap in [4., 16.] {
            for side in [false, true] {
                for reverse in [false, true] {
                    let origin = if side {
                        Origin::notes(parent, reverse)
                    } else {
                        Origin::menu(parent, reverse, true)
                    };
                    let full = if side {
                        Rect::from_min_size(
                            pos2(
                                if reverse {
                                    parent.right() + gap
                                } else {
                                    parent.left() - gap - 350.
                                },
                                parent.top(),
                            ),
                            vec2(350., 698.),
                        )
                    } else {
                        Rect::from_min_size(
                            pos2(
                                parent.left(),
                                if reverse {
                                    parent.top() - 540. - gap
                                } else {
                                    parent.bottom() + gap
                                },
                            ),
                            vec2(350., 540.),
                        )
                    };
                    let at = |p| Reveal::at(full, origin, p);
                    assert!(parent.contains(at(0.).shell.center()));
                    assert!(!parent.contains(at(0.25).shell.center()));
                    assert!(full.expand(0.001).contains_rect(at(0.4).shell));
                    assert_eq!(at(0.4).title, 1.);
                    assert_eq!(at(0.6).title, 0.);
                    let mut size = Vec2::ZERO;
                    for i in 0..=100 {
                        let r = at(i as f32 / 100.);
                        assert!(
                            r.shell.width() + 0.001 >= size.x && r.shell.height() + 0.001 >= size.y
                        );
                        assert!(r.title < 0.01 || r.shell.width() > 100.);
                        assert!(r.title * r.content < 0.001);
                        assert!(parent.union(full).expand(0.001).contains_rect(r.shell));
                        size = r.shell.size();
                    }
                    assert_eq!(at(1.).shell, full);
                }
            }
        }
    }

    #[test]
    fn long_notes_edge_moves_gradually_at_frame_rate_in_both_directions() {
        let parent = Rect::from_min_size(pos2(400., 700.), vec2(350., 64.));
        for right in [false, true] {
            for up in [false, true] {
                let full = Rect::from_min_size(
                    pos2(if right { 756. } else { 44. }, if up { 64. } else { 700. }),
                    vec2(350., 700.),
                );
                let origin = Origin::notes(parent, right);
                let mut motion = Motion::default();
                for open in [true, false] {
                    let mut peak: f32 = 0.;
                    let mut frames = 0;
                    while motion.phase != if open { 1. } else { 0. } {
                        assert!(frames < 65);
                        let before = Reveal::at(full, origin, motion.phase).shell;
                        motion.step(1. / 60., open, t::ANIM_NOTES_CLOSE);
                        let after = Reveal::at(full, origin, motion.phase).shell;
                        let edge_delta = (before.min - after.min)
                            .abs()
                            .max((before.max - after.max).abs());
                        peak = peak.max(edge_delta.x.max(edge_delta.y));
                        frames += 1;
                    }
                    println!(
                        "notes right={right} up={up} open={open}: {frames} frames, {peak:.1} pt/frame"
                    );
                    assert!(peak < if open { 22. } else { 28. }, "{peak}");
                    assert!(frames <= if open { 57 } else { 45 });
                }
            }
        }
    }

    #[test]
    fn reversing_motion_keeps_position_and_brakes_before_turning() {
        let mut motion = Motion::default();
        for _ in 0..30 {
            motion.step(1. / 60., true, t::ANIM_NOTES_CLOSE);
        }
        let before = motion.phase;
        motion.step(0., false, t::ANIM_NOTES_CLOSE);
        assert_eq!(motion.phase, before);
        motion.step(1. / 120., false, t::ANIM_NOTES_CLOSE);
        assert!(motion.phase > before && motion.phase - before < 0.01);
        assert!(motion.speed > 0.);
        for _ in 0..4 {
            motion.step(1. / 120., false, t::ANIM_NOTES_CLOSE);
        }
        assert!(motion.speed < 0.);
        let before = motion.phase;
        motion.step(1. / 120., true, t::ANIM_NOTES_CLOSE);
        assert!(motion.phase < before && before - motion.phase < 0.01);
        for _ in 0..60 {
            motion.step(1. / 60., true, t::ANIM_NOTES_CLOSE);
        }
        assert_eq!(motion.phase, 1.);
        assert_eq!(motion.speed, 0.);
    }

    #[test]
    fn uneven_frames_recover_time_with_the_same_step_limit() {
        let parent = Rect::from_min_size(pos2(400., 0.), vec2(350., 64.));
        let full = Rect::from_min_size(pos2(756., 0.), vec2(350., 700.));
        let origin = Origin::notes(parent, true);
        for open in [true, false] {
            let initial = if open { 0. } else { 1. };
            let sample = |recover_time| {
                let mut motion = Motion {
                    phase: initial,
                    last_frame: Some(0.),
                    opening: !open,
                    ..Default::default()
                };
                let mut peak: f32 = 0.;
                let mut elapsed = 0.;
                for frame in 0..60 {
                    let dt = if frame % 2 == 0 { 1. / 60. } else { 0.050 };
                    elapsed += dt;
                    let before = Reveal::at(full, origin, motion.phase).shell.bottom();
                    if recover_time {
                        motion.tick(elapsed, 1. / 60., open, t::ANIM_NOTES_CLOSE);
                    } else {
                        motion.step(
                            (dt as f32).min(t::ANIM_REVEAL_MAX_STEP),
                            open,
                            t::ANIM_NOTES_CLOSE,
                        );
                    }
                    let after = Reveal::at(full, origin, motion.phase).shell.bottom();
                    peak = peak.max((after - before).abs());
                    if motion.phase == 1. - initial {
                        return (elapsed, peak);
                    }
                }
                panic!("движение не дошло до края");
            };
            let (before, before_peak) = sample(false);
            let (after, after_peak) = sample(true);
            println!(
                "open={open}: {before:.3} -> {after:.3} s, {before_peak:.2} -> {after_peak:.2} pt/frame"
            );
            assert!(after <= before - 0.15);
            assert!(after_peak <= before_peak + 0.01);
        }
    }

    #[test]
    fn first_frame_pause_and_same_pass_do_not_spend_stale_time() {
        let mut motion = Motion::default();
        let mut reference = Motion::default();
        let dt = 1. / 60.;
        motion.tick(8., 0.25, true, t::ANIM_NOTES_CLOSE);
        reference.step(dt, true, t::ANIM_NOTES_CLOSE);
        assert_eq!(motion.phase, reference.phase);
        motion.tick(8.05, dt, true, t::ANIM_NOTES_CLOSE);
        assert!(motion.pending_time > 0.);
        let before = motion.phase;
        motion.tick(8.05, dt, true, t::ANIM_NOTES_CLOSE);
        assert_eq!(motion.phase, before);
        reference.phase = motion.phase;
        reference.speed = motion.speed;
        reference.step(dt, true, t::ANIM_NOTES_CLOSE);
        motion.tick(20., dt, true, t::ANIM_NOTES_CLOSE);
        assert_eq!(motion.pending_time, 0.);
        assert_eq!(motion.phase, reference.phase);
    }

    #[test]
    fn closing_panel_stays_disabled_when_inertia_reaches_full_size() {
        let mut motion = Motion {
            phase: 0.9926,
            speed: 1. / t::ANIM_MENU_OPEN,
            ..Default::default()
        };
        motion.step(1. / 60., false, t::ANIM_NOTES_CLOSE);
        assert_eq!(motion.phase, 1.);
        let ctx = egui::Context::default();
        t::install_fonts(&ctx);
        let full = Rect::from_min_size(pos2(380., 150.), vec2(350., 540.));
        let parent = Rect::from_min_size(pos2(24., 80.), vec2(350., 64.));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for (origin, title) in [
                (Origin::notes(parent, true), "Заметки"),
                (Origin::menu(parent, false, false), "Звук"),
            ] {
                let panel = panel(
                    ui,
                    full,
                    origin,
                    motion.phase,
                    title,
                    Color32::LIGHT_BLUE,
                    false,
                )
                .unwrap();
                let control = panel.interact(full, egui::Id::new(title), egui::Sense::click());
                assert!(!control.enabled());
                assert_eq!(panel.max_rect(), full);
            }
        });
        out.textures_delta.clear();
    }

    #[test]
    fn short_viewport_clips_input_and_keeps_layout_at_full_size() {
        let ctx = egui::Context::default();
        t::install_fonts(&ctx);
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(720., 210.));
        let full = Rect::from_min_size(pos2(20., -72.), vec2(350., 240.));
        let origin = Origin::menu(
            Rect::from_min_size(pos2(20., 174.), vec2(350., 64.)),
            true,
            false,
        );
        for p in [0.56, 0.83, 0.999, 1.] {
            let raw = egui::RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                let inner = panel(ui, full, origin, p, "Звук", Color32::LIGHT_BLUE, true).unwrap();
                let shell = Reveal::at(full, origin, p).shell;
                let maximum = inner.max_rect();
                assert!((maximum.top() - shell.top()).abs() < 0.001);
                assert!((maximum.size() - full.size()).length() < 0.001);
                assert!(viewport.contains_rect(inner.clip_rect()));
                assert!(shell.contains_rect(inner.clip_rect()));
                let control =
                    inner.interact(maximum, egui::Id::new("test_sound"), egui::Sense::click());
                assert!(inner.clip_rect().contains_rect(control.interact_rect));
                assert_eq!(control.enabled(), p == 1.);
            });
            out.textures_delta.clear();
        }
    }

    #[test]
    fn controls_are_not_clickable_through_the_opening_panel() {
        let ctx = egui::Context::default();
        t::install_fonts(&ctx);
        let full = Rect::from_min_size(pos2(380., 150.), vec2(350., 540.));
        for origin in [
            Origin::menu(
                Rect::from_min_size(pos2(380., 62.), vec2(350., 82.)),
                false,
                true,
            ),
            Origin::menu(
                Rect::from_min_size(pos2(380., 696.), vec2(350., 64.)),
                true,
                false,
            ),
            Origin::notes(Rect::from_min_size(pos2(24., 150.), vec2(350., 64.)), true),
            Origin::notes(
                Rect::from_min_size(pos2(736., 626.), vec2(350., 64.)),
                false,
            ),
        ] {
            for p in [
                0., 0.15, 0.23, 0.39, 0.5, 0.72, 0.88, 0.94, 0.99, 1., 0.73, 0.40, 0.,
            ] {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1120., 850.))),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| {
                    let inner = panel(ui, full, origin, p, "Система", Color32::LIGHT_BLUE, true);
                    if let Some(inner) = inner {
                        assert_eq!(inner.is_enabled(), p == 1.);
                        assert!((inner.max_rect().height() - full.height()).abs() < 0.001);
                        assert_eq!(inner.max_rect().width(), full.width());
                        if p < 1. {
                            assert!(Reveal::at(full, origin, p)
                                .shell
                                .contains_rect(inner.clip_rect()));
                        }
                    } else {
                        assert!(p <= 0.55);
                    }
                });
                out.textures_delta.clear();
                let primitives = ctx.tessellate(out.shapes, out.pixels_per_point);
                assert!(!primitives.is_empty());
                for item in primitives {
                    if let egui::epaint::Primitive::Mesh(mesh) = item.primitive {
                        assert!(mesh.is_valid() && mesh.vertices.iter().all(|v| v.pos.is_finite()));
                    }
                }
            }
        }
    }
}
