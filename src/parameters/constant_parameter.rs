use nannou::prelude::egui;
use serde::{Deserialize, Serialize};

use crate::ui::{
    icons::{ICON_MINUS, ICON_PLUS, ICON_REFRESH},
    style_definitions::custom_colors,
};

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, PartialOrd)]
pub struct ConstantParam<T> {
    pub value: T,
    pub default: T,
    pub lower: T,
    pub upper: T,
    #[serde(default)]
    pub display_text: String,
    pub identifier: String,
    pub steps: Option<f32>,
}

impl<T> ConstantParam<T> {
    pub fn new(default: T, lower: T, upper: T, display_text: &str, identifier: &str) -> Self
    where
        T: Clone,
    {
        Self {
            value: default.clone(),
            default,
            lower,
            upper,
            display_text: display_text.to_string(),
            identifier: identifier.to_string(),
            steps: None,
        }
    }

    pub fn steps(mut self, steps: f32) -> Self {
        self.steps = Some(steps);
        self
    }

    pub fn drag_ui(&mut self, ui: &mut egui::Ui) -> bool
    where
        T: egui::emath::Numeric + Clone,
    {
        let mut changed = false;
        ui.vertical(|ui| {
            if !self.display_text.is_empty() {
                ui.label(&self.display_text);
            }
            ui.horizontal(|ui| {
                if ui.button(ICON_MINUS).clicked() {
                    changed |= self.decrement();
                }

                let mut drag = egui::DragValue::new(&mut self.value)
                    .speed(self.steps.unwrap_or(1.0))
                    .range(self.lower..=self.upper);

                if let Some(steps) = self.steps
                    && steps.fract() == 0.0
                {
                    drag = drag.max_decimals(0);
                }

                if ui.add(drag).changed() {
                    if let Some(steps) = self.steps
                        && steps > 0.0
                    {
                        let step = steps as f64;
                        let snapped = (self.value.to_f64() / step).round() * step;
                        let clamped = snapped.clamp(self.lower.to_f64(), self.upper.to_f64());
                        self.value = T::from_f64(clamped);
                    }
                    changed = true;
                }

                if ui.button(ICON_PLUS).clicked() {
                    changed |= self.increment();
                }

                if ui.button(ICON_REFRESH).clicked() {
                    changed = true;
                    self.reset();
                }
            });
        });

        changed
    }

    pub fn slider_ui(&mut self, ui: &mut egui::Ui) -> bool
    where
        T: egui::emath::Numeric + Clone,
    {
        let mut changed = false;
        ui.vertical(|ui| {
            if !self.display_text.is_empty() {
                ui.label(&self.display_text);
            }
            ui.horizontal(|ui| {
                let mut slider = egui::Slider::new(&mut self.value, self.lower..=self.upper);

                if let Some(steps) = self.steps {
                    slider = slider.step_by(steps as f64);
                    if steps.fract() == 0.0 {
                        slider = slider.max_decimals(0);
                    }
                }

                changed |= ui.add(slider).changed();

                if ui.button(ICON_REFRESH).clicked() {
                    changed = true;
                    self.reset();
                }
            });
        });

        changed
    }

    pub fn increment(&mut self) -> bool
    where
        T: egui::emath::Numeric,
    {
        self.step_by(1.0)
    }

    pub fn decrement(&mut self) -> bool
    where
        T: egui::emath::Numeric,
    {
        self.step_by(-1.0)
    }

    fn step_by(&mut self, direction: f64) -> bool
    where
        T: egui::emath::Numeric,
    {
        let step = self
            .steps
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(1.0) as f64;
        let lower = self.lower.to_f64();
        let upper = self.upper.to_f64();
        let (min, max) = (lower.min(upper), lower.max(upper));
        let next = (self.value.to_f64() + direction * step).clamp(min, max);
        let new_value = T::from_f64(next);
        if new_value == self.value {
            return false;
        }
        self.value = new_value;
        true
    }

    pub fn reset(&mut self)
    where
        T: Clone,
    {
        self.value = self.default.clone();
    }
}

impl ConstantParam<bool> {
    pub fn checkbox_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;

        ui.horizontal(|ui| {
            changed |= ui.checkbox(&mut self.value, &self.display_text).changed();
        });

        changed
    }
}

impl ConstantParam<(f32, f32)> {
    pub fn xy_pad_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        const PAD_SPAN: f32 = 500.0;
        let pad_size = egui::vec2(400.0, 66.0);
        let (rect, response) = ui.allocate_exact_size(pad_size, egui::Sense::click_and_drag());
        let mut changed = false;

        if response.double_clicked() {
            self.reset();
            changed = true;
        } else if (response.dragged() || response.clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let norm_x = ((pointer.x - rect.center().x) / (rect.width() * 0.5)).clamp(-1.0, 1.0);
            let norm_y = ((rect.center().y - pointer.y) / (rect.height() * 0.5)).clamp(-1.0, 1.0);
            let next_x = (norm_x * PAD_SPAN)
                .round()
                .clamp(self.value.0, self.value.1);
            let next_y = (norm_y * PAD_SPAN)
                .round()
                .clamp(self.value.0, self.value.1);

            if next_x != self.value.0 || next_y != self.value.1 {
                self.value.0 = next_x;
                self.value.1 = next_y;
                changed = true;
            }
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let center = rect.center();
            let border_color = if response.hovered() || response.dragged() {
                custom_colors::ACCENT
            } else {
                egui::Color32::from_gray(70)
            };

            painter.rect(
                rect,
                egui::CornerRadius::same(4),
                custom_colors::NONINTERACTIVE_BG,
                egui::Stroke::new(1.0_f32, border_color),
                egui::StrokeKind::Inside,
            );

            let grid_stroke = egui::Stroke::new(0.8_f32, egui::Color32::from_gray(48));
            painter.line_segment(
                [
                    egui::pos2(rect.left(), center.y),
                    egui::pos2(rect.right(), center.y),
                ],
                grid_stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x, rect.top()),
                    egui::pos2(center.x, rect.bottom()),
                ],
                grid_stroke,
            );

            let handle_x =
                center.x + (self.value.0 / PAD_SPAN).clamp(-1.0, 1.0) * (rect.width() * 0.5);
            let handle_y =
                center.y - (self.value.1 / PAD_SPAN).clamp(-1.0, 1.0) * (rect.height() * 0.5);
            let handle = egui::pos2(handle_x, handle_y);

            painter.line_segment(
                [center, handle],
                egui::Stroke::new(1.2_f32, custom_colors::SELECTION_STROKE),
            );
            painter.circle_filled(handle, 4.5, custom_colors::ACCENT);
        }

        response.on_hover_text("Drag to position (double-click to center)");
        changed
    }
}
