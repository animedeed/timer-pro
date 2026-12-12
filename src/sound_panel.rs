//! Операции Core Audio выполняются вне отрисовки. Уровень применяется при отпускании.
use crate::{
    kit::{self, ButtonStyle, Content},
    theme as t,
    volume::{self, Device, Panel},
};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Rect, Sense, Ui, UiBuilder};
use egui_phosphor::regular as ph;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::Instant;

#[derive(Default)]
pub struct SoundPanel {
    pub open: bool,
    pub return_menu: bool,
    source: Option<String>,
    snapshot: Option<Panel>,
    task: Option<Receiver<Result<Panel, String>>>,
    error: Option<String>,
    since: Option<Instant>,
}

enum Action {
    Read,
    Device(String),
    Volume(f32),
}

impl SoundPanel {
    pub fn show(&mut self, menu: bool) {
        self.open = true;
        self.return_menu = menu;
        self.since = Some(Instant::now());
        self.snapshot = None;
        self.error = None;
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

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        accent: Color32,
        source: Option<(&str, &str)>,
    ) -> bool {
        let id = source.map(|s| s.0.to_owned()).filter(|s| !s.is_empty());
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
            self.send(ui.ctx(), Action::Read);
        }
        let k = self.since.map_or(1.0, |t| kit::tween(t, 0.28));
        if k < 1.0 {
            ui.ctx().request_repaint();
        }
        let mut inner = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("sound"));
        inner.multiply_opacity(k);
        let ui = &mut inner;
        let r = rect.shrink(17.0).translate(vec2(0., 6. * (1. - k)));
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
            || ui.input(|i| i.key_pressed(egui::Key::Escape))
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
                source.map_or("Плеер", |s| s.1),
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
