use crate::{
    kit::{self, ButtonStyle, Content},
    theme as t,
};
use eframe::egui::{self, Align2, Color32, Id, Rect, Vec2};

pub const DEFAULTS: [u64; 4] = [25 * 60, 5 * 60, 15 * 60, 45 * 60];

pub const MAX: u64 = 999 * 60 + 59;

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

/// Настройки четырёх быстрых таймеров. Возвращает занятую высоту.
pub fn draw(ui: &mut egui::Ui, area: Rect, accent: Color32, values: &mut [u64; 4]) -> f32 {
    let row_h = 28.0;
    let gap = 5.0;
    let title_h = 20.0;
    let reset_h = 24.0;
    let height = title_h + gap + row_h * 2.0 + 8. + reset_h;
    let left = area.left();
    let width = area.width();
    kit::text(
        ui,
        area.min,
        Align2::LEFT_TOP,
        "Быстрые таймеры · мин:сек",
        t::medium(14.0),
        t::TEXT_PRIMARY(),
    );

    for i in 0..4 {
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
        let mut text = ui
            .data_mut(|d| d.get_temp::<String>(Id::new(("quick_seconds", i))))
            .unwrap_or_else(|| input_value(values[i]));
        let response = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut text)
                .id(Id::new(("quick_seconds_edit", i)))
                .desired_width(edit_rect.width())
                .font(t::regular(12.0))
                .horizontal_align(egui::Align::Center),
        );
        if response.changed() {
            ui.data_mut(|d| d.insert_temp(Id::new(("quick_seconds", i)), text.clone()));
        }
        if response.lost_focus() {
            if let Some(parsed) = parse_duration(&text) {
                values[i] = parsed;
            }
            text = input_value(values[i]);
            ui.data_mut(|d| d.insert_temp(Id::new(("quick_seconds", i)), text));
        }
    }
    let reset = Rect::from_min_size(
        egui::pos2(left, area.top() + height - reset_h),
        Vec2::new(width, reset_h),
    );
    let reset_text = "Вернуть 25 / 5 / 15 / 45 мин";
    if kit::button(
        ui,
        reset,
        Id::new("quick_seconds_reset"),
        Content::Text {
            label: reset_text,
            font: t::regular(11.0),
        },
        ButtonStyle::ghost(accent, 8),
        true,
    )
    .clicked()
    {
        *values = DEFAULTS;
        for i in 0..4 {
            ui.data_mut(|d| d.insert_temp(Id::new(("quick_seconds", i)), input_value(values[i])));
        }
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
