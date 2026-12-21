// Отклик Джарвиса не проходит через wave_event. Он не попадает в журнал,
// не трогает уведомления и не требует включать уведомления Windows.
#[derive(Clone, PartialEq)]
enum JarvisLine {
    Listening,
    Reply(String, bool),
}

#[derive(Default)]
struct JarvisToast {
    motion: crate::reveal::Motion,
    line: Option<JarvisLine>,
}

// Ищем свободную грань рядом с островом. Напоминания и уже открытые
// панели сохраняют своё положение. Все координаты относительно якоря окна.
fn jarvis_bounds(work: Rect, face: Rect, occupied: &[Rect], gap: f32) -> Option<Rect> {
    let fits = |r: &Rect| {
        work.contains_rect(*r)
            && !face.intersects(*r)
            && !occupied.iter().any(|other| other.intersects(*r))
    };
    let stack = occupied.iter().copied().fold(face, Rect::union);
    for width in [318., 246.] {
        let size = vec2(width, 54.);
        let x = (face.center().x - width * 0.5)
            .clamp(work.left(), (work.right() - width).max(work.left()));
        let y = (face.top() + gap).clamp(work.top(), (work.bottom() - size.y).max(work.top()));
        let places = [
            pos2(x, face.bottom() + gap),
            pos2(x, face.top() - gap - size.y),
            pos2(x, stack.bottom() + gap),
            pos2(x, stack.top() - gap - size.y),
            pos2(face.right() + gap, y),
            pos2(face.left() - gap - width, y),
            pos2(stack.right() + gap, y),
            pos2(stack.left() - gap - width, y),
        ];
        if let Some(rect) = places
            .into_iter()
            .map(|pos| Rect::from_min_size(pos, size))
            .find(fits)
        {
            return Some(rect);
        }
    }
    None
}

impl TimerApp {
    fn jarvis_phase(&mut self, ctx: &egui::Context) -> f32 {
        let line = if self.voice_listening {
            Some(JarvisLine::Listening)
        } else {
            self.voice_feedback
                .as_ref()
                .map(|(text, ok, _)| JarvisLine::Reply(text.clone(), *ok))
        };
        let open = line.is_some();
        let chip = &mut self.wave.jarvis;
        let phase = if self.config.wave_layout.animate {
            chip.motion.advance_timed(ctx, open, 0.17, 0.13)
        } else {
            chip.motion.settle(open)
        };
        if open || phase <= 0. {
            chip.line = line;
        }
        phase
    }

    fn draw_jarvis(&mut self, root: &mut Ui, rect: Rect, phase: f32, accent: Color32) {
        let Some(line) = self.wave.jarvis.line.as_ref() else {
            return;
        };
        let k = phase * phase * (3. - 2. * phase);
        let mut ui = root.new_child(UiBuilder::new().max_rect(rect).id_salt("jarvis_status"));
        ui.set_clip_rect(rect.intersect(root.clip_rect()));
        ui.multiply_opacity(k);
        let r = rect.shrink2(vec2((1. - k) * 7., 0.));
        wave_panel(ui.painter(), r, 20, false, 0., accent, !t::is_light());
        let (glyph, color, label) = match line {
            JarvisLine::Listening => (ph::MICROPHONE, accent, "Слушаю команду…"),
            JarvisLine::Reply(text, true) => (ph::CHECK, accent, text.as_str()),
            JarvisLine::Reply(text, false) => (ph::WARNING, t::DANGER(), text.as_str()),
        };
        let center = rect.left_center() + vec2(27., 0.);
        if matches!(line, JarvisLine::Listening) && self.config.wave_layout.animate {
            // Реальный уровень уже открытого пользователем микрофона. Показ сам не открывает устройство.
            let level = self
                .voice
                .as_ref()
                .map_or(0., |v| v.level().clamp(0., 1.).sqrt());
            let breath = 0.5 + 0.5 * (ui.input(|i| i.time) * 5.).sin() as f32;
            ui.painter()
                .circle_filled(center, 16. + 2. * breath + 4. * level, t::tint(accent, 36));
            ui.ctx().request_repaint_after(Duration::from_millis(24));
        }
        ui.painter().circle_filled(center, 15., t::tint(color, 46));
        static_icon(
            &ui,
            Rect::from_center_size(center, vec2(22., 22.)),
            glyph,
            18.,
            false,
            color,
        );
        let x = rect.left() + 52.;
        kit::text(
            &ui,
            pos2(x, rect.top() + 16.),
            Align2::LEFT_CENTER,
            "Джарвис",
            t::medium(11.5),
            color,
        );
        let result = matches!(line, JarvisLine::Reply(..));
        let width = rect.width() - 52. - if result { 39. } else { 14. };
        kit::text_trunc(
            &ui,
            pos2(x, rect.top() + 35.),
            Align2::LEFT_CENTER,
            label,
            t::medium(14.),
            t::TEXT_PRIMARY(),
            width,
        );
        let hit = ui.interact(
            Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height())),
            Id::new("jarvis_label"),
            Sense::hover(),
        );
        hit.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("Джарвис · {label}"))
        });
        if kit::galley(&ui, label, t::medium(14.), color).size().x > width {
            hit.on_hover_text(label);
        }
        if result && self.voice_feedback.is_some() && phase >= 0.98 {
            let close = Rect::from_center_size(rect.right_center() - vec2(21., 0.), vec2(30., 30.));
            if cover_button(
                &ui,
                close,
                "jarvis_dismiss",
                ph::X,
                "Скрыть ответ",
                14.,
                ButtonStyle::ghost(t::TEXT_SECONDARY(), 10),
                true,
            )
            .clicked()
            {
                self.voice_feedback = None;
                root.ctx().request_repaint();
            }
        }
    }
}
