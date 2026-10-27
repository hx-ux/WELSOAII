use nannou_egui::egui;

use crate::animator::animation_type::UpdateBehaviour;
#[derive(Default, Clone)]
pub struct PresetState {
    pub preset_save_name: String, // text box for saving
    pub available_presets: Vec<String>,
    pub selected_presets: String,
}

impl PresetState {
    pub fn ui(&mut self, ui: &mut egui::Ui) -> UpdateBehaviour {
        let mut action = UpdateBehaviour::None;

        ui.label("Presets");

        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.preset_save_name);
            if ui.button("Save").clicked() && !self.preset_save_name.trim().is_empty() {
                action = UpdateBehaviour::SavePresets;
            }
        });

        ui.horizontal(|ui| {
            egui::ComboBox::from_id_source("preset_selector")
                .selected_text(&self.selected_presets)
                .show_ui(ui, |ui| {
                    for preset in &self.available_presets {
                        ui.selectable_value(&mut self.selected_presets, preset.clone(), preset);
                    }
                });

            if ui.button("Load").clicked() && !self.selected_presets.is_empty() {
                action = UpdateBehaviour::LoadPreset;
            }
        });

        action
    }
}
