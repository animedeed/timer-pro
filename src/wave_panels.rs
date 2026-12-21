// Для перехода между страницами окно Windows сразу получает наибольший размер.
// Внутри меняется только видимый край, ширина полей и точка крепления не прыгают.
const PAGE_OPEN: f32 = 0.64;
const QUICK_OPEN: f32 = 0.56;
const PAGE_CLOSE: f32 = 0.39;
const QUICK_CLOSE: f32 = 0.33;
const RESIZE_TIME: f64 = 0.25;

#[derive(Clone, Copy)]
struct PanelResize {
    from: Rect,
    to: Rect,
    since: f64,
    quick: bool,
}
impl PanelResize {
    fn at(self, now: f64) -> Rect {
        let x = ((now - self.since) / RESIZE_TIME).clamp(0., 1.) as f32;
        let k = x * x * (3. - 2. * x);
        Rect::from_min_max(
            self.from.min.lerp(self.to.min, k),
            self.from.max.lerp(self.to.max, k),
        )
    }
    fn update(
        active: &mut Option<Self>,
        to: Rect,
        quick: bool,
        now: f64,
        animate: bool,
    ) -> (Rect, Rect) {
        let previous = active.filter(|s| animate && s.quick == quick);
        let mut next = if let Some(old) = previous.filter(|s| s.to == to) {
            old
        } else {
            let from = previous
                .filter(|s| s.to.intersects(to))
                .map(|s| s.at(now))
                .unwrap_or(to);
            Self {
                from,
                to,
                since: now,
                quick,
            }
        };
        let shown = next.at(now);
        if shown == to {
            next.from = to;
        }
        *active = Some(next);
        (shown, next.from.union(to))
    }
}

#[derive(Clone, Copy)]
struct Attachment {
    tile: Rect,
    axis: egui::Vec2,
    point: Pos2,
    music: bool,
}

fn visible_face(slots: [Rect; 4], art: bool) -> Rect {
    if art {
        slots[TIME]
            .union(slots[ART])
            .union(slots[ACTIONS])
            .union(slots[DATE])
    } else {
        slots[TIME].union(slots[ACTIONS]).union(slots[DATE])
    }
}

// Продлеваем линию от нажатой кнопки до внешней грани ближайшей плитки.
// При скрытом плеере у связи нет пустой колонки, которую надо было бы пересекать.
fn panel_attachment(slots: [Rect; 4], art: bool, panel: Rect, focus: Pos2) -> Attachment {
    let face = visible_face(slots, art);
    let axis = if panel.left() >= face.right() - 0.5 {
        vec2(1., 0.)
    } else if panel.right() <= face.left() + 0.5 {
        vec2(-1., 0.)
    } else if panel.center().y >= face.center().y {
        vec2(0., 1.)
    } else {
        vec2(0., -1.)
    };
    let side = axis.x != 0.;
    let along = |p: Pos2| if side { p.y } else { p.x };
    let target = along(focus);
    let edge = |r: Rect| r.center() + axis * ((if side { r.width() } else { r.height() }) * 0.5);
    let mut best = (f32::INFINITY, TIME, 0.);
    for (i, r) in slots.into_iter().enumerate() {
        if i == ART && !art {
            continue;
        }
        if (edge(r) - edge(face)).dot(axis).abs() > 1. {
            continue;
        }
        let low = along(r.min).max(along(panel.min));
        let high = along(r.max).min(along(panel.max));
        if high <= low {
            continue;
        }
        let pad = ((high - low) * 0.5).min(32.);
        let at = target.clamp(low + pad, (high - pad).max(low + pad));
        let distance = (target - at).abs();
        if distance < best.0 {
            best = (distance, i, at);
        }
    }
    let (_, tile, at) = best;
    let r = slots[tile];
    let mut point = edge(r);
    if side {
        point.y = at;
    } else {
        point.x = at;
    }
    Attachment {
        tile: r,
        axis,
        point,
        music: tile == ART,
    }
}

impl Attachment {
    fn draw(self, p: &egui::Painter, shell: Rect, phase: f32, light: CoverLight) {
        let side = self.axis.x != 0.;
        let forward = self.axis.x + self.axis.y > 0.;
        let mut tile = self.tile;
        if self.music {
            tile = tile.shrink(cover_padding(p));
            // Нижняя связь начинается под сплошной частью движущейся обложки.
            if !side && forward {
                tile.max.y -= 9.;
            } else if side {
                tile.max.y -= cover_depth(0., light.phase, light.beat, light.level);
            }
        }
        let source = if side {
            LinkEdge::side(tile, forward, 0.)
        } else {
            LinkEdge::row(tile, forward)
        };
        let rad = 23f32.min(shell.width().min(shell.height()) * 0.5);
        let target = if side {
            LinkEdge::new(
                if forward { shell.left() } else { shell.right() },
                shell.top(),
                shell.bottom(),
                rad,
                rad,
            )
        } else {
            LinkEdge::new(
                if forward { shell.top() } else { shell.bottom() },
                shell.left(),
                shell.right(),
                rad,
                rad,
            )
        };
        let (a, b) = if forward {
            (source, target)
        } else {
            (target, source)
        };
        let at = if side { self.point.y } else { self.point.x };
        let k = ((phase - 0.09) / 0.17).clamp(0., 1.);
        let width = 10.5 + 1.6 * (1. - phase);
        liquid_link(
            p,
            a,
            b,
            side,
            LinkSpan::new(at, width),
            k * k * (3. - 2. * k),
            light,
        );
    }
}

#[derive(Clone, Copy)]
struct PanelFrame {
    full: Rect,
    shown: Rect,
    phase: f32,
    open: bool,
    quick: bool,
    attachment: Attachment,
}

impl PanelFrame {
    fn unfold(
        self,
        root: &mut Ui,
        title: &str,
        icon: &'static str,
        accent: Color32,
        light: CoverLight,
    ) -> Option<Ui> {
        let origin = crate::reveal::Origin::attached(self.attachment.point, self.attachment.axis);
        let reveal = crate::reveal::Reveal::at(self.shown, origin, self.phase);
        let shell = reveal.shell;
        self.attachment
            .draw(root.painter(), shell, self.phase, light);
        let radius = (shell.height().min(shell.width()) * 0.5)
            .min(t::block_radius() as f32)
            .round() as u8;
        if self.quick && shell.width() >= 20. && shell.height() >= 10. {
            wave_panel(root.painter(), shell, 23, false, 0., accent, !t::is_light());
        } else {
            root.painter().rect(
                shell,
                radius,
                t::BLOCK_BG(),
                t::block_stroke(),
                StrokeKind::Inside,
            );
        }
        let id = if self.quick {
            "wave_flyout"
        } else {
            "cover_main_panel"
        };
        reveal.content_ui(
            root,
            self.full,
            self.phase,
            title,
            Some(icon),
            accent,
            self.open,
            id,
        )
    }
}

// При смене страницы меняется только маска. Сторону выбирают те же функции,
// что и при отрисовке. Учитываем обе позиции обложки, в том числе без сеанса.
fn flyout_bounds(work: Rect, face: Rect, height: f32, gap: f32) -> Rect {
    let shift = vec2(face.left(), 0.);
    quick_bounds(
        work.translate(-shift),
        face.width(),
        MINI_BLOCK_H,
        height,
        gap,
        MINI_BLOCK_H,
        0.,
    )
    .translate(shift)
}

fn panel_envelope(work: Rect, base: Rect, gap: f32) -> Rect {
    let mut bounds = base;
    // Если высокая страница уходит вбок, невысокая всё ещё может
    // раскрываться сверху или снизу. Проверяем обе границы выбора.
    let below = work.bottom() - MINI_BLOCK_H - 8.;
    let above = -work.top() - 8.;
    for h in [595., below.clamp(49., 395.), above.clamp(49., 395.)] {
        bounds = bounds.union(deck_bounds(work, h));
    }
    let left = CoverLayout::default().slots(base, gap);
    let right = CoverLayout {
        music_right: true,
        ..Default::default()
    }
    .slots(base, gap);
    for face in [
        visible_face(left, true),
        visible_face(left, false),
        visible_face(right, false),
    ] {
        for h in [223., 248., 250., 310., 384.] {
            bounds = bounds.union(flyout_bounds(work, face, h, gap));
        }
    }
    // Дополнительная строка для Джарвиса рядом с открытыми заметками.
    let extra = 54. + gap;
    if bounds.top() < base.top() {
        bounds.min.y = (bounds.min.y - extra).max(work.top()).min(bounds.min.y);
    }
    if bounds.bottom() > base.bottom() {
        bounds.max.y = (bounds.max.y + extra).min(work.bottom()).max(bounds.max.y);
    }
    bounds
}
