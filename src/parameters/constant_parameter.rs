use nannou::prelude::egui;
use serde::{Deserialize, Serialize};

use crate::ui::icons::ICON_REFRESH;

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
                        let s = steps as f64;
                        let snapped = (self.value.to_f64() / s).round() * s;
                        let clamped = snapped.clamp(self.lower.to_f64(), self.upper.to_f64());
                        self.value = T::from_f64(clamped);
                    }
                    changed = true;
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
