use crate::{
    kit::{self, ButtonStyle, Content},
    theme as t,
};
use eframe::egui::{self, Align2, Color32, Id, Rect, Vec2};
use egui_phosphor::regular as ph;

pub const DEFAULTS: [u64; 4] = [25 * 60, 5 * 60, 15 * 60, 45 * 60];

pub const MAX: u64 = 999 * 60 + 59;

#[derive(Clone, Default)]
struct Draft {
    text: String,
    last_focused_pass: u64,
}

fn input_value(seconds: u64) -> String {
    if seconds % 60 == 0 {
        (seconds / 60).to_string()
    } else {
        label(seconds)
    }
}

/// Короткая длительность, помещающаяся в кнопку шириной 65 px.
pub fn label(seconds: u64) -> String {
    let minutes = seconds / 60;
    let seconds = seconds % 60;
    if seconds == 0 {
        format!("{minutes}м")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

pub fn name(i: usize, seconds: u64) -> String {
    let prefix = if matches!(i, 1 | 2) {
        "Перерыв"
    } else {
        "Фокус"
    };
    format!("{prefix} {}", input_value(seconds))
}

fn duration_edit(
    ui: &mut egui::Ui,
    rect: Rect,
    id: Id,
    text: &mut String,
) -> egui::text_edit::TextEditOutput {
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::centered_and_justified(
                egui::Direction::TopDown,
            )),
        |ui| {
            egui::TextEdit::singleline(text)
                .id(id)
                .interactive(ui.is_enabled())
                .desired_width(rect.width())
                .min_size(rect.size())
                .font(t::regular(12.0))
                .horizontal_align(egui::Align::Center)
                .vertical_align(egui::Align::Center)
                .show(ui)
        },
    )
    .inner
}

/// При смене вкладки TextEdit исчезает до события lost_focus.
pub fn commit_valid(ctx: &egui::Context, values: &mut [u64; 4]) -> bool {
    let before = *values;
    for (i, value) in values.iter_mut().enumerate() {
        let id = Id::new(("quick_seconds", i));
        let edit = Id::new(("quick_seconds_edit", i));
        if let Some(seconds) = ctx
            .data(|d| d.get_temp::<Draft>(id))
            .and_then(|d| parse_duration(&d.text))
        {
            *value = seconds;
            ctx.memory_mut(|m| m.surrender_focus(edit));
            ctx.data_mut(|d| {
                d.remove::<Draft>(id);
                d.remove::<egui::text_edit::TextEditState>(edit);
            });
        }
    }
    *values != before
}

/// Настройки четырёх быстрых таймеров. Возвращает занятую высоту.
pub fn draw(ui: &mut egui::Ui, area: Rect, accent: Color32, values: &mut [u64; 4]) -> f32 {
    let row_h = 28.0;
    let gap = 5.0;
    let title_h = 20.0;
    let reset_h = 24.0;
    let height = title_h + gap + row_h * 2.0 + 8. + reset_h;
    let left = area.left();
    let width = area.width();
    let pass = ui.ctx().cumulative_pass_nr();
    kit::text(
        ui,
        area.min,
        Align2::LEFT_TOP,
        "Быстрые таймеры · мин:сек",
        t::medium(14.0),
        t::TEXT_PRIMARY(),
    );

    for (i, value) in values.iter_mut().enumerate() {
        let row = i / 2;
        let col = i % 2;
        let pair_w = (width - gap) / 2.0;
        let x = left + col as f32 * (pair_w + gap);
        let y = area.top() + title_h + gap + row as f32 * (row_h + 3.0);
        let label_w = 76.0_f32.min(pair_w * 0.53);
        kit::text(
            ui,
            egui::pos2(x, y + row_h / 2.0),
            Align2::LEFT_CENTER,
            match i {
                0 | 3 => "Фокус",
                _ => "Перерыв",
            },
            t::regular(11.0),
            t::TEXT_SECONDARY(),
        );
        let edit_rect = Rect::from_min_size(
            egui::pos2(x + label_w, y),
            Vec2::new(pair_w - label_w, row_h),
        );
        let draft_id = Id::new(("quick_seconds", i));
        let edit_id = Id::new(("quick_seconds_edit", i));
        let draft = ui.data_mut(|d| d.remove_temp::<Draft>(draft_id));
        let had_draft = draft.is_some();
        let mut draft = draft.unwrap_or_else(|| Draft {
            text: input_value(*value),
            last_focused_pass: pass,
        });
        let response = duration_edit(ui, edit_rect, edit_id, &mut draft.text)
            .response
            .response;
        if !had_draft && !response.changed() {
            continue;
        }
        let parsed = parse_duration(&draft.text);
        let focused = ui.memory(|m| m.has_focus(edit_id));
        // После пропуска отрисовки сохраняем незаконченный ввод до следующей правки.
        let blurred = draft.last_focused_pass + 1 >= pass;
        if !focused && (blurred || parsed.is_some()) {
            let cancelled = blurred
                && response.lost_focus()
                && ui.input(|input| input.key_pressed(egui::Key::Escape));
            if let Some(parsed) = parsed.filter(|_| !cancelled) {
                *value = parsed;
            }
            ui.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(edit_id));
            if draft.text != input_value(*value) {
                ui.ctx().request_repaint();
            }
        } else {
            if focused {
                draft.last_focused_pass = pass;
            }
            ui.data_mut(|d| d.insert_temp(draft_id, draft));
            if parsed.is_none() {
                ui.painter().rect_stroke(
                    response.rect,
                    t::RADIUS_CTRL,
                    egui::Stroke::new(1.0, t::DANGER()),
                    egui::StrokeKind::Inside,
                );
                response.on_hover_text("Введите 1–999 минут или мин:сек от 0:01 до 999:59");
            }
        }
    }
    let reset = Rect::from_min_size(
        egui::pos2(left, area.top() + height - reset_h),
        Vec2::new(width, reset_h),
    );
    let reset_text = "Вернуть 25 / 5 / 15 / 45 мин";
    let response = kit::button(
        ui,
        reset,
        Id::new("quick_seconds_reset"),
        Content::IconText {
            glyph: ph::ARROW_COUNTER_CLOCKWISE,
            size: 14.0,
            fill: false,
            label: reset_text,
            font: t::medium(11.0),
            gap: 6.0,
        },
        ButtonStyle {
            stroke: Some(t::tint(accent, 0x55)),
            ..ButtonStyle::secondary_bright(t::RADIUS_CTRL)
        },
        true,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, reset_text));
    if response.clicked() {
        *values = DEFAULTS;
        for i in 0..4 {
            let edit_id = Id::new(("quick_seconds_edit", i));
            ui.memory_mut(|m| m.surrender_focus(edit_id));
            ui.data_mut(|d| {
                d.remove::<Draft>(Id::new(("quick_seconds", i)));
                d.remove::<egui::text_edit::TextEditState>(edit_id);
            });
        }
        ui.ctx().request_repaint();
    }
    height
}

fn parse_duration(input: &str) -> Option<u64> {
    let s = input.trim();
    if let Some((minutes, seconds)) = s.split_once(':') {
        let m = minutes.trim().parse::<u64>().ok()?;
        let sec = seconds.trim().parse::<u64>().ok()?;
        if sec >= 60 {
            return None;
        }
        let total = m.checked_mul(60)?.checked_add(sec)?;
        (1..=MAX).contains(&total).then_some(total)
    } else {
        let n = s.parse::<u64>().ok()?;
        if n == 0 {
            None
        } else {
            n.checked_mul(60).filter(|v| *v <= MAX)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, pos2, vec2};

    fn frame(
        ctx: &egui::Context,
        events: Vec<Event>,
        draw: impl FnMut(&mut egui::Ui),
    ) -> egui::FullOutput {
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 200.0))),
            events,
            ..Default::default()
        };
        raw.viewports
            .get_mut(&raw.viewport_id)
            .unwrap()
            .native_pixels_per_point = Some(1.25);
        let mut output = ctx.run_ui(raw, draw);
        output.textures_delta.clear();
        output
    }

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn replace(text: &str) -> Vec<Event> {
        vec![key(Key::A, Modifiers::COMMAND), Event::Paste(text.into())]
    }

    fn click(pos: egui::Pos2) -> Vec<Event> {
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        vec![Event::PointerMoved(pos), button(true), button(false)]
    }

    #[test]
    fn presets_edit_centers_at_125_percent() {
        let ctx = egui::Context::default();
        t::install_fonts(&ctx);
        frame(&ctx, vec![], |ui| {
            assert_eq!(ui.pixels_per_point(), 1.25);
            for (i, width) in [288.0_f32, 305.0].into_iter().enumerate() {
                let pair_w = (width - 5.0) / 2.0;
                let rect = Rect::from_min_size(
                    egui::pos2(87.3, 35.3 + i as f32 * 31.0),
                    Vec2::new(pair_w - 76.0_f32.min(pair_w * 0.53), 28.0),
                );
                let output = duration_edit(ui, rect, Id::new(i), &mut "999:59".to_owned());
                let text_center = output.galley_pos.y + output.galley.size().y / 2.0;
                let error_px = (text_center - output.response.rect.center().y) * 1.25;
                assert!(error_px.abs() <= 1.0, "смещение строки {error_px:.2} px");
                assert!(rect.expand(0.8).contains_rect(output.response.rect));
                assert!(
                    output
                        .response
                        .rect
                        .shrink(1.0)
                        .contains_rect(Rect::from_min_size(
                            output.galley_pos,
                            output.galley.size()
                        ))
                );
            }
        });
    }

    #[test]
    fn leaving_settings_applies_duration_before_first_quick_start() {
        let ctx = egui::Context::default();
        t::install_fonts(&ctx);
        let mut values = DEFAULTS;
        let area = Rect::from_min_size(pos2(12., 10.), vec2(288., 150.));
        for events in [vec![], click(pos2(120., 49.)), replace("0:47")] {
            frame(&ctx, events, |ui| {
                draw(ui, area, Color32::BLUE, &mut values);
            });
        }
        assert!(commit_valid(&ctx, &mut values));
        assert_eq!(values[0], 47);
        assert!(!commit_valid(&ctx, &mut values));
    }

    #[test]
    fn presets_commit_cancel_and_finish_draft_after_tab_switch() {
        let ctx = egui::Context::default();
        t::install_fonts(&ctx);
        let area = Rect::from_min_size(pos2(12.0, 10.0), vec2(288.0, 150.0));
        let mut values = DEFAULTS;
        let mut step = |visible, events| {
            frame(&ctx, events, |ui| {
                if visible {
                    draw(ui, area, Color32::BLUE, &mut values);
                }
            });
            values
        };
        let first = pos2(120.0, 49.0);
        step(true, vec![]);
        step(true, click(first));
        assert_eq!(step(true, replace("1:30")), DEFAULTS);
        assert_eq!(step(true, vec![key(Key::Enter, Modifiers::NONE)])[0], 90);

        step(true, click(first));
        step(true, replace("1:60"));
        assert_eq!(step(true, click(pos2(20.0, 150.0)))[0], 90);
        step(true, click(first));
        step(true, replace("99"));
        assert_eq!(step(true, vec![key(Key::Escape, Modifiers::NONE)])[0], 90);

        step(true, click(first));
        step(true, replace("0:47"));
        for _ in 0..3 {
            assert_eq!(step(false, vec![])[0], 90);
        }
        assert_eq!(step(true, vec![]), [47, 300, 900, 2700]);

        step(true, click(first));
        step(true, replace("1:"));
        step(false, vec![]);
        assert_eq!(step(true, vec![])[0], 47);
        assert_eq!(
            ctx.data_mut(|d| d.get_temp::<Draft>(Id::new(("quick_seconds", 0))))
                .unwrap()
                .text,
            "1:"
        );
        step(true, click(first));
        step(true, replace("1:23"));
        step(true, vec![key(Key::Tab, Modifiers::NONE)]);
        assert_eq!(step(true, vec![])[0], 83);
    }

    #[test]
    fn presets_reset_has_fill_hover_icon_and_clears_draft_in_both_themes() {
        let original_theme = t::is_light();
        for light in [false, true] {
            t::set_light(light);
            let ctx = egui::Context::default();
            let accent = Color32::from_rgb(90, 120, 160);
            t::install_fonts(&ctx);
            t::apply_style(&ctx, accent);
            let area = Rect::from_min_size(pos2(12.0, 10.0), vec2(305.0, 150.0));
            let mut values = [60, 120, 180, 240];
            let mut step = |events| {
                frame(&ctx, events, |ui| {
                    assert_eq!(draw(ui, area, accent, &mut values), 113.0);
                })
            };
            let center = pos2(area.center().x, 111.0);
            let fill = |out: &egui::FullOutput| {
                out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Rect(r) if r.rect.contains(center) && r.rect.width() >= 304.0 => {
                        Some(r.fill)
                    }
                    _ => None,
                })
            };
            let idle = step(vec![]);
            assert_eq!(fill(&idle), Some(t::SURFACE_2()));
            assert!(idle.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Text(text) if text.galley.job.text == ph::ARROW_COUNTER_CLOCKWISE)));
            step(vec![Event::PointerMoved(center)]);
            let mut hovered = step(vec![]);
            for _ in 0..15 {
                hovered = step(vec![]);
            }
            assert_eq!(fill(&hovered), Some(t::SURFACE_3()));
            assert_eq!(
                hovered.platform_output.cursor_icon,
                egui::CursorIcon::PointingHand
            );

            step(click(pos2(120.0, 49.0)));
            step(replace("4:09"));
            step(click(center));
            let reset = step(vec![]);
            assert_eq!(values, DEFAULTS);
            assert!(reset.shapes.iter().any(
                |s| matches!(&s.shape, egui::Shape::Text(text) if text.galley.job.text == "25")
            ));
            assert!(
                ctx.data_mut(|d| d.get_temp::<Draft>(Id::new(("quick_seconds", 0))))
                    .is_none()
            );
        }
        t::set_light(original_theme);
    }

    #[test]
    fn labels_and_names_are_compact_and_semantic() {
        assert_eq!(label(25 * 60), "25м");
        assert_eq!(label(90), "1:30");
        assert_eq!(name(0, 25 * 60), "Фокус 25");
        assert_eq!(name(1, 5 * 60), "Перерыв 5");
        assert_eq!(name(3, 45 * 60), "Фокус 45");
    }

    #[test]
    fn presets_round_trip_and_recover_bad_input() {
        for seconds in [1, 25, 60, 90, 1500, MAX] {
            assert_eq!(parse_duration(&input_value(seconds)), Some(seconds));
        }
        let cfg: crate::models::AppConfig =
            serde_json::from_str(r#"{"quick_seconds":[0,15,60000,"bad"],"light_theme":true}"#)
                .unwrap();
        assert_eq!(cfg.quick_seconds, [1500, 15, 900, 2700]);
        assert!(cfg.light_theme);
        let saved = serde_json::to_string(&cfg).unwrap();
        assert_eq!(
            serde_json::from_str::<crate::models::AppConfig>(&saved)
                .unwrap()
                .quick_seconds,
            cfg.quick_seconds
        );
    }

    #[test]
    fn parses_minutes_seconds_and_rejects_bad_values() {
        assert_eq!(parse_duration("25"), Some(1500));
        assert_eq!(parse_duration("1:30"), Some(90));
        for bad in ["", "0", "0:00", "1:60", "abc", "18446744073709551615"] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
    }
}
