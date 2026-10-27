use crate::{
    animator::animation_type::{AnimationType, UpdateBehaviour},
    modulator::Modulator,
    parameters::ModulatedParam,
    preset::PresetState,
    timecode::TimeCode,
    utils::FileManager,
};
use nannou::prelude::*;
use nannou_egui::egui;

pub mod animation_type;
#[allow(clippy::module_inception)]
pub mod animator;
mod animators;

pub use animator::Animator;

pub enum ObjectShape {
    Circle(Vec2, f32),
    Rect(Rect),
}

pub trait AnimatedObject {
    fn update(&mut self, win_rect: &Rect, clock: &TimeCode);
    fn draw(&self, draw: &Draw);
    fn shape(&self) -> ObjectShape;
    fn color(&self) -> Rgba8;
}

pub trait AnimatorSettings {
    fn control_ui(&mut self, ui: &mut egui::Ui, mods: &[Box<dyn Modulator>]);
    fn animation_type(&self) -> AnimationType;
    fn init(&mut self);
    fn set_dimension(&mut self, _window_rect: &Rect) {}
    fn hot_update(&mut self);
    fn draw(&self, draw: &Draw);
    fn update(&mut self, win_rect: &Rect, timecode: &TimeCode);
    fn get_objects(&self) -> Vec<&dyn AnimatedObject>;
    #[allow(dead_code)]
    fn get_objects_mut(&mut self) -> Vec<&mut dyn AnimatedObject>;
    fn modulated_params_mut(&mut self) -> Vec<&mut ModulatedParam>;

    fn update_modulations(&mut self, beat_pos: f32, modulators: &[Box<dyn Modulator>]) {
        let mut any_modulated = false;
        for param in self.modulated_params_mut() {
            param.modulate(beat_pos, modulators);
            if param.modulation_active {
                any_modulated = true;
            }
        }
        if any_modulated {
            self.hot_update();
        }
    }

    fn reset_modulations(&mut self) {
        for param in self.modulated_params_mut() {
            param.ghost_value = None;
        }
    }

    fn set_visibility(&mut self, state: bool);
    fn get_visibility(&self) -> bool;

    fn preset_state(&self) -> &PresetState;
    fn preset_state_mut(&mut self) -> &mut PresetState;
    fn to_json(&self) -> anyhow::Result<String>;
    fn apply_json(&mut self, json: &str) -> anyhow::Result<()>;

    fn save_preset(&mut self) -> anyhow::Result<()> {
        let raw_name = self.preset_state().preset_save_name.trim();
        if !raw_name.is_empty() {
            let filename = if raw_name.ends_with(".json") {
                raw_name.to_string()
            } else {
                format!("{raw_name}.json")
            };
            let mut path = FileManager::preset_path(self.animation_type())?;
            path.push(&filename);
            std::fs::write(path, self.to_json()?)?;

            self.load_preset_list()?;
            self.preset_state_mut().selected_presets = filename;
        }

        Ok(())
    }

    fn load_preset_list(&mut self) -> anyhow::Result<()> {
        let dir = FileManager::preset_path(self.animation_type())?;
        let mut names = Vec::new();
        if dir.is_dir() {
            for e in std::fs::read_dir(dir)? {
                let path = e?.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("json")
                    && let Some(name) = path.file_name()
                {
                    names.push(name.to_string_lossy().into_owned());
                }
            }
        }
        names.sort();

        let st = self.preset_state_mut();
        if !names.contains(&st.selected_presets) {
            st.selected_presets = names.first().cloned().unwrap_or_default();
        }
        st.available_presets = names;
        Ok(())
    }

    fn load_preset(&mut self) -> anyhow::Result<()> {
        let selected = &self.preset_state().selected_presets;
        if !selected.is_empty() {
            let mut path = FileManager::preset_path(self.animation_type())?;
            path.push(selected);
            let json = std::fs::read_to_string(path)?;
            self.apply_json(&json)?
        }

        Ok(())
    }

    fn preset_ui(&mut self, ui: &mut egui::Ui) -> anyhow::Result<()> {
        match self.preset_state_mut().ui(ui) {
            UpdateBehaviour::None => {}
            UpdateBehaviour::NeedsReset => {}
            UpdateBehaviour::HotUpdate => {}
            UpdateBehaviour::LoadPreset => {
                self.load_preset()?;
            }
            UpdateBehaviour::SavePresets => {
                self.save_preset()?;
            }
        }
        Ok(())
    }
}
