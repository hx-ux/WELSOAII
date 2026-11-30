use crate::utils::{FileManager, Severity};
use crate::{parameters::ConstantParam, utils::AppLogger};
use nannou::prelude::egui;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum AppMode {
    Presentation,
    Edit,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct AppSettings {
    pub framerate: ConstantParam<f64>,
    pub view_window_size: (u32, u32),
    pub app_mode: AppMode,
    pub control_windows_opacity: ConstantParam<u8>,
    pub fully_transparent: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            framerate: ConstantParam::new(60.0, 20.0, 200.0, "FPS-Limit", "fps_limit"),
            view_window_size: (1000, 1000),
            app_mode: AppMode::Edit,
            control_windows_opacity: ConstantParam::new(200, 1, 255, "Opacity", "opacity"),
            fully_transparent: false,
        }
    }
}

impl AppSettings {
    pub const APP_NAME: &str = "Welosa2";

    pub fn load_or_default(logger: &AppLogger) -> Self {
        let path = match FileManager::app_settings_path() {
            Ok(p) => p,
            Err(e) => {
                logger.log(
                    format!(
                        "Warning: Could not determine app settings path ({e}). Using defaults."
                    ),
                    Severity::Error,
                );
                return Self::default();
            }
        };

        let file = match fs::File::open(&path) {
            Ok(f) => f,
            Err(e) => {
                logger.log(
                    format!(
                        "No existing settings found at {:?} ({}). Using defaults.",
                        path, e
                    ),
                    Severity::Info,
                );
                return Self::default();
            }
        };

        match serde_json::from_reader::<_, Self>(file) {
            Ok(mut settings) => {
                let defaults = Self::default();
                if settings.framerate.display_text.is_empty() {
                    settings.framerate.display_text = defaults.framerate.display_text;
                }
                if settings.control_windows_opacity.display_text.is_empty() {
                    settings.control_windows_opacity.display_text =
                        defaults.control_windows_opacity.display_text;
                }
                logger.log(
                    "Global settings successfully loaded from file.",
                    Severity::Info,
                );
                settings
            }
            Err(e) => {
                logger.log(
                    format!(
                        "Error parsing settings file: {}. Falling back to defaults.",
                        e
                    ),
                    Severity::Error,
                );
                Self::default()
            }
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, logger: &AppLogger) -> bool {
        let mut changed = false;
        ui.separator();
        ui.horizontal(|ui| {
            changed |= ui
                .radio_value(&mut self.app_mode, AppMode::Presentation, "Presentation")
                .changed();
            changed |= ui
                .radio_value(&mut self.app_mode, AppMode::Edit, "Edit")
                .changed();
        });

        changed |= self.control_windows_opacity.slider_ui(ui);
        changed |= self.framerate.drag_ui(ui);

        changed |= ui
            .checkbox(&mut self.fully_transparent, "transparent")
            .changed();

        if ui.button("Save Settings").clicked() {
            match FileManager::save_app_settings(self) {
                Ok(_) => {
                    logger.log("Saved Settings file", Severity::Info);
                }
                Err(err) => {
                    logger.log(
                        format!("Error saving settings file: {}", err),
                        Severity::Error,
                    );
                }
            }
        }
        changed
    }
}
