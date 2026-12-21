//! Операции Core Audio выполняются вне отрисовки. Уровень применяется при отпускании.
use crate::{
    kit::{self, ButtonStyle, Content},
    reveal::Motion,
    theme as t,
    volume::{self, Device, Panel},
};
use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use egui_phosphor::regular as ph;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

#[derive(Default)]
pub struct SoundPanel {
    route: Route,
    shown_sound: bool,
    motion: Motion,
    source: Option<String>,
    snapshot: Option<Panel>,
    task: Option<Receiver<Result<Panel, String>>>,
    error: Option<String>,
}

// Целевая страница и та, что ещё видна при закрытии, могут различаться.
#[derive(Default, PartialEq, Debug)]
enum Route {
    #[default]
    Closed,
    Player,
    Menu,
}

enum Action {
    Read,
    Device(String),
    Volume(f32),
}

impl SoundPanel {
    pub fn show(&mut self, menu: bool) {
        self.route = if menu { Route::Menu } else { Route::Player };
        if !self.shown_sound || self.hidden() {
            self.snapshot = None;
            self.error = None;
        }
    }

    pub fn is_open(&self) -> bool {
        matches!(self.route, Route::Player | Route::Menu)
    }

    pub fn from_player(&self) -> bool {
        self.route == Route::Player
    }

    pub fn close(&mut self, menu: &mut bool) {
        *menu = self.route == Route::Menu;
        self.route = Route::Closed;
    }

    pub fn hidden(&self) -> bool {
        self.motion.hidden()
    }

    #[cfg(test)]
    pub fn wants_page(&self, menu_open: bool, sound: bool) -> bool {
        menu_open && sound == self.is_open()
    }

    #[cfg(test)]
    pub fn page(&mut self, ctx: &egui::Context, menu_open: bool) -> (bool, f32) {
        if !menu_open {
            self.route = Route::Closed;
        }
        let wanted = self.is_open();
        if menu_open && self.motion.hidden() {
            self.shown_sound = wanted;
        }
        let expanding = self.wants_page(menu_open, self.shown_sound);
        let phase = self.motion.advance(ctx, expanding, t::ANIM_MENU_CLOSE);
        // Страница меняется внутри общей капли, пока обе подписи скрыты.
        if menu_open && !expanding && phase <= 0.16 {
            self.shown_sound = wanted;
            ctx.request_repaint();
        }
        (self.shown_sound, phase)
    }

    fn send(&mut self, ctx: &egui::Context, action: Action) {
        let source = self.source.clone();
        let ctx = ctx.clone();
        let (tx, rx) = channel();
        self.task = Some(rx);
        self.error = None;
        std::thread::spawn(move || {
            let result = match action {
                Action::Read => Ok(()),
                Action::Volume(level) => source
                    .clone()
                    .ok_or_else(|| "Источник недоступен".to_string())
                    .and_then(|id| volume::set_player(id, level)),
                Action::Device(id) => volume::select_device(&id),
            }
            .and_then(|_| volume::panel(source));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    /// Получаем список в начале перехода, пока панель ещё не видна.
    pub fn update(&mut self, ctx: &egui::Context, menu: &mut bool, source: Option<&str>) {
        if !self.is_open() {
            return;
        }
        if !*menu {
            self.route = Route::Closed;
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.close(menu);
            return;
        }
        let id = source.filter(|s| !s.is_empty()).map(str::to_owned);
        if self.source != id {
            self.source = id;
            self.snapshot = None;
            self.error = None;
            self.task = None;
        }
        if let Some(rx) = &self.task {
            let result = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Не удалось получить устройства".into()))
                }
                Err(TryRecvError::Empty) => None,
            };
            if let Some(result) = result {
                self.task = None;
                match result {
                    Ok(p) => self.snapshot = Some(p),
                    Err(msg) => {
                        self.error = Some(msg);
                        self.snapshot = None;
                    }
                }
            }
        }
        if self.task.is_none() && self.snapshot.is_none() && self.error.is_none() {
            self.send(ctx, Action::Read);
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, rect: Rect, accent: Color32, source: Option<&str>) -> bool {
        let mut inner = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("sound"));
        let ui = &mut inner;
        let r = rect.shrink(17.0);
        let x = r.left();
        let y = r.top();
        kit::text(
            ui,
            pos2(x, y + 15.),
            Align2::LEFT_CENTER,
            "Звук",
            t::medium(17.),
            t::TEXT_PRIMARY(),
        );
        let close = Rect::from_min_size(pos2(r.right() - 32., y), vec2(32., 32.));
        if kit::button(
            ui,
            close,
            Id::new("sound_close"),
            Content::Icon {
                glyph: ph::X,
                size: 17.,
                fill: false,
            },
            ButtonStyle::secondary_bright(16),
            true,
        )
        .clicked()
        {
            return true;
        }
        if kit::button(
            ui,
            close.translate(vec2(-38., 0.)),
            Id::new("reload_devices"),
            Content::Icon {
                glyph: ph::ARROW_CLOCKWISE,
                size: 16.,
                fill: false,
            },
            ButtonStyle::ghost(t::TEXT_SECONDARY(), 16),
            self.task.is_none(),
        )
        .on_hover_text("Обновить список")
        .clicked()
        {
            self.send(ui.ctx(), Action::Read);
        }
        if let Some(msg) = &self.error {
            ui.painter().galley(
                pos2(x, y + 56.),
                ui.painter()
                    .layout(msg.clone(), t::regular(13.), t::DANGER(), r.width()),
                t::DANGER(),
            );
            return false;
        }
        let Some(p) = &mut self.snapshot else {
            kit::text(
                ui,
                pos2(x, y + 65.),
                Align2::LEFT_CENTER,
                "Загрузка устройств…",
                t::regular(13.),
                t::TEXT_SECONDARY(),
            );
            return false;
        };
        let mut action = None;
        let ready = self.task.is_none();
        if let Some(level) = &mut p.level {
            kit::text_trunc(
                ui,
                pos2(x, y + 61.),
                Align2::LEFT_CENTER,
                source.unwrap_or("Плеер"),
                t::medium(13.),
                t::TEXT_PRIMARY(),
                122.,
            );
            let slider = Rect::from_min_size(pos2(x + 128., y + 47.), vec2(r.width() - 172., 28.));
            if ready && kit::slider(ui, slider, Id::new("player_volume"), level, accent).released {
                action = Some(Action::Volume(*level));
            }
            kit::text(
                ui,
                pos2(r.right(), y + 61.),
                Align2::RIGHT_CENTER,
                &format!("{:.0}%", *level * 100.),
                t::mono(12.),
                t::TEXT_PRIMARY(),
            );
        } else {
            kit::text(
                ui,
                pos2(x, y + 61.),
                Align2::LEFT_CENTER,
                "Нет активного источника громкости",
                t::regular(13.),
                t::TEXT_SECONDARY(),
            );
        }
        kit::text(
            ui,
            pos2(x, y + 90.),
            Align2::LEFT_CENTER,
            "Громкость приложения, где играет трек",
            t::regular(11.),
            t::TEXT_SECONDARY(),
        );
        let mut list = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_max(pos2(x, y + 110.), r.max))
                .id_salt("audio_devices"),
        );
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut list, |ui| {
                for (name, icon, devices) in [
                    ("Вывод звука", ph::HEADPHONES, &p.outputs),
                    ("Ввод звука", ph::MICROPHONE, &p.inputs),
                ] {
                    let (head, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::hover());
                    kit::overline(ui, head.left_center(), name);
                    if devices.is_empty() {
                        ui.label("Нет подключённых устройств");
                    }
                    for device in devices {
                        if device_row(ui, device, icon, accent, ready) {
                            action = Some(Action::Device(device.id.clone()))
                        }
                    }
                }
                ui.add_space(8.);
                ui.label("Выбор меняет устройство по умолчанию в Windows.");
            });
        if let Some(a) = action {
            self.send(ui.ctx(), a)
        }
        false
    }
}
fn device_row(ui: &mut Ui, d: &Device, icon: &str, accent: Color32, ready: bool) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 6., 40.), Sense::hover());
    let style = if d.selected {
        ButtonStyle::accent(accent, 12)
    } else {
        ButtonStyle::secondary(12)
    };
    let b = kit::button(
        ui,
        r,
        Id::new(("device", &d.id)),
        Content::Text {
            label: "",
            font: t::regular(12.),
        },
        style,
        ready,
    )
    .on_hover_text(&d.name);
    let color = if d.selected {
        accent
    } else {
        t::TEXT_PRIMARY()
    };
    let c = r.left_center();
    kit::text(
        ui,
        c + vec2(18., 0.),
        Align2::CENTER_CENTER,
        icon,
        t::icon(17., false),
        color,
    );
    kit::text_trunc(
        ui,
        c + vec2(36., 0.),
        Align2::LEFT_CENTER,
        &d.name,
        t::regular(12.),
        color,
        r.width() - 70.,
    );
    if d.selected {
        kit::text(
            ui,
            r.right_center() - vec2(18., 0.),
            Align2::CENTER_CENTER,
            ph::CHECK,
            t::icon(16., false),
            color,
        );
    }
    b.clicked() && !d.selected
}

#[cfg(test)]
mod transition_tests {
    use super::*;

    fn sample(ctx: &egui::Context, panel: &mut SoundPanel, frame: u32, menu: bool) -> (bool, f32) {
        let input = egui::RawInput {
            time: Some(f64::from(frame) / 60.),
            ..Default::default()
        };
        let mut page = (false, 0.);
        let mut out = ctx.run_ui(input, |_| page = panel.page(ctx, menu));
        out.textures_delta.clear();
        page
    }

    #[test]
    fn closing_during_swap_keeps_current_side_and_size() {
        let ctx = egui::Context::default();
        let mut sound = SoundPanel::default();
        for frame in 0..60 {
            sample(&ctx, &mut sound, frame, true);
        }
        sound.show(true);
        for frame in 60..72 {
            sample(&ctx, &mut sound, frame, true);
        }
        let before = sample(&ctx, &mut sound, 72, true);
        let after = sample(&ctx, &mut sound, 73, false);
        assert!(!before.0 && !after.0);
        assert!(after.1 < before.1 && before.1 - after.1 < 0.03);
        for frame in 74..110 {
            let (page, _) = sample(&ctx, &mut sound, frame, false);
            assert!(!page);
        }
        assert!(sound.hidden());
    }

    #[test]
    fn input_target_changes_before_the_visible_page_moves() {
        let ctx = egui::Context::default();
        let mut panel = SoundPanel::default();
        let mut menu = true;
        for frame in 0..=60 {
            sample(&ctx, &mut panel, frame, menu);
        }
        panel.show(true);
        let (shown_sound, phase) = sample(&ctx, &mut panel, 60, menu);
        assert_eq!((shown_sound, phase), (false, 1.));
        assert!(!panel.wants_page(menu, shown_sound));
        for frame in 61..=150 {
            sample(&ctx, &mut panel, frame, menu);
        }
        panel.close(&mut menu);
        let (shown_sound, phase) = sample(&ctx, &mut panel, 150, menu);
        assert_eq!((shown_sound, phase), (true, 1.));
        assert!(!panel.wants_page(menu, shown_sound));
        assert!(!panel.wants_page(false, false));
    }

    #[test]
    fn quick_page_changes_reverse_until_label_is_hidden() {
        let ctx = egui::Context::default();
        let mut sound = SoundPanel::default();
        let mut menu = true;
        let mut before = (false, 0.);
        let mut changes = 0;
        for frame in 0..275 {
            match frame {
                60 | 76 | 94 => sound.show(true),
                68 | 83 | 177 => sound.close(&mut menu),
                _ => {}
            }
            let now = sample(&ctx, &mut sound, frame, menu);
            assert!(
                (now.1 - before.1).abs() < 0.03,
                "{frame}: {before:?} -> {now:?}"
            );
            if now.0 != before.0 {
                assert!(now.1 <= 0.16);
                assert!(frame >= 94);
                changes += 1;
            }
            if frame == 176 {
                assert_eq!(now, (true, 1.));
            }
            before = now;
        }
        assert_eq!(changes, 2);
        assert_eq!(before, (false, 1.));
    }

    #[test]
    fn second_click_reopens_closing_panel_and_escape_works_before_drawing() {
        let ctx = egui::Context::default();
        let mut panel = SoundPanel::default();
        let mut menu = true;
        panel.show(false);
        panel.close(&mut menu);
        assert!(!menu && !panel.is_open());
        panel.show(menu);
        menu = true;
        assert!(panel.is_open());
        for from_menu in [true, false] {
            panel.show(from_menu);
            let event = egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let input = egui::RawInput {
                events: vec![event],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |_| panel.update(&ctx, &mut menu, None));
            out.textures_delta.clear();
            assert_eq!(menu, from_menu);
            assert!(!panel.is_open());
            assert!(panel.task.is_none());
        }
    }
}
