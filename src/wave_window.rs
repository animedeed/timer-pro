//! Один и тот же буфер OpenGL для острова и его панелей. Изменяем только
//! видимую и доступную указателю область Windows, без WM_SIZE при раскрытии.
use eframe::egui::{self, Rect};

#[derive(Default)]
pub(super) struct WindowSurface {
    pub(super) bounds: Option<Rect>,
    visible: Option<Rect>,
    applied: Option<[i32; 4]>,
    fallback: bool,
}

impl WindowSurface {
    pub(super) fn choose(&mut self, envelope: Rect, active: Rect, dragging: bool) -> Rect {
        let surface = if !cfg!(windows) || self.fallback {
            active
        } else if dragging {
            // Во время перетаскивания меняется только позиция. Выбор новой
            // стороны у границы монитора делаем после отпускания.
            self.bounds.unwrap_or(envelope).union(active)
        } else {
            envelope.union(active)
        };
        self.bounds = Some(surface);
        surface
    }

    pub(super) fn show(&mut self, active: Rect) {
        self.visible = Some(active);
    }

    /// Подсказки, списки и всплывающие поля egui размещаются внутри
    /// активной области. Система координат указателя остаётся оконной.
    pub(super) fn prepare_input(&self, input: &mut egui::RawInput) {
        let (Some(full), Some(view)) = (input.screen_rect, self.visible) else {
            return;
        };
        let view = full.intersect(view);
        if self.fallback || !view.is_positive() {
            return;
        }
        let inset = &mut input.safe_area_insets.get_or_insert_default().0;
        inset.left = inset.left.max(view.left() - full.left());
        inset.top = inset.top.max(view.top() - full.top());
        inset.right = inset.right.max(full.right() - view.right());
        inset.bottom = inset.bottom.max(full.bottom() - view.bottom());
    }

    fn pixels(&self, pp: f32) -> Option<[i32; 4]> {
        self.visible
            .map(|r| [r.left(), r.top(), r.right(), r.bottom()].map(|v| (v * pp).round() as i32))
    }

    #[cfg(windows)]
    pub(super) fn apply(&mut self, frame: &eframe::Frame, ctx: &egui::Context) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, SetWindowRgn};

        let Some(px) = self.pixels(ctx.pixels_per_point()) else {
            return;
        };
        if self.fallback || self.applied == Some(px) {
            return;
        }
        let [l, t, r, b] = px;
        if r <= l || b <= t {
            return;
        }
        let handle = frame.window_handle();
        if let Some(RawWindowHandle::Win32(win)) = handle.as_ref().ok().map(|h| h.as_raw()) {
            let hwnd = HWND(win.hwnd.get() as *mut _);
            // У окна нет рамки, начало клиентской области совпадает с началом окна.
            // При успехе Windows забирает HRGN, при неудаче освобождаем его сами.
            // Не просим GDI стирать фон перед ближайшим swap в Glow.
            unsafe {
                let area = CreateRectRgn(l, t, r, b);
                if !area.is_invalid() {
                    if SetWindowRgn(hwnd, Some(area), false) != 0 {
                        self.applied = Some(px);
                        ctx.request_repaint();
                        return;
                    }
                    let _ = DeleteObject(area.into());
                }
                let _ = SetWindowRgn(hwnd, None, false);
            }
        }
        // Даже при отказе GDI не оставляем невидимую часть поверх чужих окон.
        self.fallback = true;
        self.applied = None;
        ctx.request_repaint();
    }

    /// Снимок для QA содержит ту же область, которая показана на рабочем столе.
    /// Полный размер клиентской области параллельно измеряет WavePreview.cs.
    pub(super) fn capture(&self, image: &egui::ColorImage) -> (u32, u32, Vec<u8>) {
        let w = image.width() as i32;
        let h = image.height() as i32;
        let [l, t, r, b] = self.applied.unwrap_or([0, 0, w, h]);
        let x = l.clamp(0, w);
        let y = t.clamp(0, h);
        let end = r.clamp(x, w);
        let bottom = b.clamp(y, h);
        let mut rgba = Vec::with_capacity(((end - x) * (bottom - y) * 4) as usize);
        for row in y..bottom {
            let start = (row * w + x) as usize;
            let stop = (row * w + end) as usize;
            for p in &image.pixels[start..stop] {
                rgba.extend_from_slice(&p.to_srgba_unmultiplied());
            }
        }
        ((end - x) as u32, (bottom - y) as u32, rgba)
    }
}
