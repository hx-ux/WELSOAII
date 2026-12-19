use crate::color::ColorPalette;
use nannou::prelude::egui::{self, Rect, Sense, Ui, pos2, vec2};

pub struct PaletteStrip {
    palette: ColorPalette,
    height: f32,
}

impl PaletteStrip {
    pub fn new(palette: ColorPalette) -> Self {
        Self {
            palette,
            height: 16.0,
        }
    }

    pub fn show(self, ui: &mut Ui) {
        let colors = self.palette.as_slice();
        let w = ui.available_width().clamp(80.0, 200.0);
        let (rect, _) = ui.allocate_exact_size(vec2(w, self.height), Sense::hover());

        if !colors.is_empty() {
            let inner = rect.shrink(2.0);
            let seg_w = inner.width() / colors.len() as f32 * 0.5;
            for (idx, c) in colors.iter().enumerate() {
                let seg_rect = Rect::from_min_size(
                    pos2(inner.left() + idx as f32 * seg_w, inner.top()),
                    vec2((seg_w - 0.8).max(0.5), inner.height()),
                );

                let r = c.red * 255.0;
                let g = c.green * 255.0;
                let b = c.blue * 255.0;
                let a = c.alpha * 255.0;

                ui.painter().rect_filled(
                    seg_rect,
                    10.0,
                    egui::Color32::from_rgba_unmultiplied(r as u8, g as u8, b as u8, a as u8),
                );
            }
        }
    }
}
