use crate::{
    modulator::Modulator,
    ui::{
        controls::GhostValueSlider,
        icons::{ICON_MOD_CONNECTED, ICON_MOD_NOT_CONNECTED, ICON_REFRESH},
    },
};
use nannou::prelude::egui;
use serde::{Deserialize, Serialize};

fn default_mod_amount() -> f32 {
    1.0
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct ModulatedParam {
    pub value: f32,
    #[serde(skip)]
    pub modulated_value: f32,
    #[serde(default)]
    pub default_value: f32,
    pub lower: f32,
    pub upper: f32,
    #[serde(default)]
    pub display_text: String,
    #[serde(default)]
    pub modulation_active: bool,
    #[serde(skip)]
    pub ghost_value: Option<f32>,
    // unique id for routing and persistence
    pub identifier: String,
    #[serde(default = "default_mod_amount")]
    pub mod_amount: f32,
    #[serde(default)]
    pub modulator_index: usize,
}

impl ModulatedParam {
    pub fn new(
        default_value: f32,
        lower: f32,
        upper: f32,
        display_text: &str,
        identifier: &str,
    ) -> Self {
        Self {
            value: default_value,
            modulated_value: default_value,
            default_value,
            lower,
            upper,
            display_text: display_text.to_string(),
            ghost_value: None,
            modulation_active: false,
            mod_amount: 1.0,
            identifier: identifier.to_string(),
            modulator_index: 0,
        }
    }

    pub fn reset(&mut self) {
        self.value = self.default_value;
    }

    pub fn modulate(&mut self, beat_pos: f32, modulators: &[Box<dyn Modulator>]) {
        if self.modulation_active
            && let Some(mod_matrix) = modulators.get(self.modulator_index)
        {
            let mod_offset = mod_matrix.modulated_value(beat_pos, self.mod_amount);
            let full_range = self.upper - self.lower;
            let modulated = (self.value + mod_offset * full_range).clamp(self.lower, self.upper);
            self.ghost_value = Some(modulated);
            self.modulated_value = modulated;
        } else {
            self.ghost_value = None;
        }
    }

    pub fn value(&self) -> f32 {
        if self.modulation_active && self.ghost_value.is_some() {
            self.modulated_value
        } else {
            self.value
        }
    }

    pub fn slider_ui(&mut self, ui: &mut egui::Ui, modulators: &[Box<dyn Modulator>]) -> bool {
        let mut changed = false;

        let mod_desc = if self.modulation_active {
            ICON_MOD_CONNECTED
        } else {
            ICON_MOD_NOT_CONNECTED
        };

        ui.vertical(|ui| {
            if !self.display_text.is_empty() {
                ui.label(&self.display_text);
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    changed |= ui
                        .add(egui::Slider::new(&mut self.value, self.lower..=self.upper))
                        .changed();

                    if self.modulation_active && self.ghost_value.is_some() {
                        changed |= ui
                            .add(GhostValueSlider::new(
                                &mut self.value,
                                self.ghost_value,
                                self.lower,
                                self.upper,
                            ))
                            .changed();
                    }
                });

                if ui.button(ICON_REFRESH).clicked() {
                    changed = true;
                    self.reset();
                }
                if ui.button(mod_desc).clicked() {
                    self.modulation_active = !self.modulation_active;
                    if !self.modulation_active {
                        self.ghost_value = None;
                    }
                    changed = true;
                }

                if self.modulation_active {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.mod_amount)
                                .speed(0.05)
                                .range(0.0..=1.0),
                        )
                        .changed();

                    ui.label("LFO:");
                    ui.horizontal(|ui| {
                        ui.separator();
                        egui::MenuBar::new().ui(ui, |ui| {
                            ui.menu_button(self.modulator_index.to_string(), |ui| {
                                for index in 0..modulators.len() {
                                    if ui.button(index.to_string()).clicked() {
                                        self.modulator_index = index;
                                        changed = true;
                                        ui.close();
                                    }
                                }
                            });
                        });
                    });
                }
            })
        });

        changed
    }
}
