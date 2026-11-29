use crate::utils::{FileManager, Severity};
use crate::{parameters::ConstantParam, utils::AppLogger};
use bevy::window::WindowLevel;
use nannou::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter};

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
pub enum AppMode {
    Presentation,
    Edit,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum WindowPresentMode {
    #[default]
    #[strum(to_string = "Mailbox (Fast VSync)")]
    Mailbox,
    #[strum(to_string = "Fifo (Standard VSync)")]
    Fifo,
    #[strum(to_string = "Immediate (Uncapped)")]
    Immediate,
}

impl WindowPresentMode {
    pub fn to_bevy(self) -> PresentMode {
        match self {
            Self::Mailbox => PresentMode::Mailbox,
            Self::Fifo => PresentMode::Fifo,
            Self::Immediate => PresentMode::Immediate,
        }
    }
}

fn default_unfocused_power_save() -> bool {
    true
}

fn default_decorations() -> bool {
    true
}

#[derive(Serialize, Deserialize, Debug)]
pub struct AppSettings {
    pub framerate: ConstantParam<f64>,
    pub view_window_size: (u32, u32),
    pub app_mode: AppMode,
    pub control_windows_opacity: ConstantParam<u8>,
    pub fully_transparent: bool,
    #[serde(default)]
    pub present_mode: WindowPresentMode,
    #[serde(default = "default_unfocused_power_save")]
    pub unfocused_power_save: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default = "default_decorations")]
    pub decorations: bool,
    #[serde(skip)]
    pub runtime_dirty: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            framerate: ConstantParam::new(60.0, 20.0, 240.0, "FPS-Limit", "fps_limit"),
            view_window_size: (1000, 1000),
            app_mode: AppMode::Edit,
            control_windows_opacity: ConstantParam::new(200, 1, 255, "Opacity", "opacity"),
            fully_transparent: false,
            present_mode: WindowPresentMode::Mailbox,
            unfocused_power_save: true,
            always_on_top: false,
            decorations: true,
            runtime_dirty: false,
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

        match serde_json::from_reader(file) {
            Ok(settings) => {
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

    /// Synchronize Winit update rate, unfocused reactive wait mode, and Bevy window properties live.
    pub fn sync_to_bevy(&mut self, app: &App, window_entity: Entity) {
        if !self.runtime_dirty {
            return;
        }
        self.runtime_dirty = false;

        let fps = self.framerate.value;
        app.set_focused_update_mode(UpdateMode::rate(fps));
        if self.unfocused_power_save {
            app.set_unfocused_update_mode(UpdateMode::wait());
        } else {
            app.set_unfocused_update_mode(UpdateMode::rate(fps));
        }

        let present_mode = self.present_mode.to_bevy();
        let always_on_top = self.always_on_top;
        let decorations = self.decorations;

        app.command_scope(move |mut commands| {
            commands.queue(move |world: &mut World| {
                if let Some(mut win) = world.get_mut::<bevy::window::Window>(window_entity) {
                    win.present_mode = present_mode;
                    win.decorations = decorations;
                    win.window_level = if always_on_top {
                        WindowLevel::AlwaysOnTop
                    } else {
                        WindowLevel::Normal
                    };
                }
            });
        });
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, logger: &AppLogger) -> bool {
        let mut changed = false;
        ui.separator();
        ui.horizontal(|ui| {
            changed |= ui
                .radio_value(&mut self.app_mode, AppMode::Presentation, "Presentation (P)")
                .changed();
            changed |= ui
                .radio_value(&mut self.app_mode, AppMode::Edit, "Edit (E)")
                .changed();
        });

        changed |= self.control_windows_opacity.slider_ui(ui);
        let mut runtime_changed = self.framerate.drag_ui(ui);

        ui.horizontal(|ui| {
            ui.label("Swapchain VSync:");
            egui::ComboBox::from_id_salt("present_mode")
                .selected_text(self.present_mode.to_string())
                .show_ui(ui, |ui| {
                    for mode in WindowPresentMode::iter() {
                        runtime_changed |= ui
                            .selectable_value(&mut self.present_mode, mode, mode.to_string())
                            .changed();
                    }
                });
        });

        runtime_changed |= ui
            .checkbox(
                &mut self.unfocused_power_save,
                "Bevy Reactive Wait When Unfocused (Power Save)",
            )
            .changed();
        runtime_changed |= ui
            .checkbox(&mut self.always_on_top, "Window Always On Top")
            .changed();
        runtime_changed |= ui
            .checkbox(&mut self.decorations, "Window Titlebar & Borders")
            .changed();

        changed |= ui
            .checkbox(&mut self.fully_transparent, "Transparent UI Panels")
            .changed();

        if runtime_changed {
            self.runtime_dirty = true;
            changed = true;
        }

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
