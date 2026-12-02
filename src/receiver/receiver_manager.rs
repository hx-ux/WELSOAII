use std::{fmt::format, fs, path::Path};

use anyhow::Result;
use nannou::prelude::{
    egui::{self, Color32},
    *,
};
use serde::{Deserialize, Serialize};

use crate::{
    animator::ObjectShape,
    receiver::{FirstLedPosition, LayoutMode, ReceiverGrid},
    ui::{
        icons::{
            ICON_ADD, ICON_EYE_ACTIVE, ICON_EYE_DISABLED, ICON_MOD_CONNECTED, ICON_PLUG,
            ICON_PLUG_CONNECTED, ICON_REMOVE, ICON_SAVE,
        },
        style_definitions::custom_colors,
    },
    utils::{AppLogger, FileManager, Severity},
};

#[derive(Serialize, Deserialize)]
struct PersistedReceivers {
    grids: Vec<ReceiverGrid>,
    selected_index: Option<usize>,
}

pub struct ReceiverGridManager {
    pub grids: Vec<ReceiverGrid>,
    pub selected_index: Option<usize>,
    logger: AppLogger,
    // dirty: bool,
    save_error_logged: bool,
}

impl ReceiverGridManager {
    pub fn default_grid(logger: AppLogger) -> ReceiverGrid {
        ReceiverGrid::new(
            Rect::from_x_y_w_h(0.0, 0.0, 400.0, 300.0),
            20,
            20,
            LayoutMode::Column,
            FirstLedPosition::TopLeft,
            logger,
        )
    }

    pub fn new_default(logger: AppLogger) -> Self {
        let default_grid = Self::default_grid(logger.clone());
        Self {
            grids: vec![default_grid],
            selected_index: Some(0),
            logger,
            // dirty: false,
            save_error_logged: false,
        }
    }

    pub fn load_or_default(logger: AppLogger) -> Self {
        let path = match FileManager::receivers_path() {
            Ok(p) => p,
            Err(e) => {
                logger.log(
                    format!(
                        "Warning: Could not determine receivers path ({e}). Using default grid."
                    ),
                    Severity::Error,
                );
                return Self::new_default(logger);
            }
        };

        Self::load_from_path(&path, logger)
    }

    pub fn load_from_path(path: &Path, logger: AppLogger) -> Self {
        let file = match fs::File::open(path) {
            Ok(f) => f,
            Err(e) => {
                logger.log(
                    format!(
                        "No existing receiver grids found at {:?} ({}). Using default grid.",
                        path, e
                    ),
                    Severity::Info,
                );
                return Self::new_default(logger);
            }
        };

        match serde_json::from_reader::<_, PersistedReceivers>(file) {
            Ok(mut persisted) => {
                for grid in &mut persisted.grids {
                    grid.initialize(logger.clone());
                }

                let selected_index = if persisted.grids.is_empty() {
                    None
                } else {
                    match persisted.selected_index {
                        Some(idx) if idx < persisted.grids.len() => Some(idx),
                        _ => Some(0),
                    }
                };

                logger.log(
                    format!(
                        "Loaded {} receiver grid(s) from file.",
                        persisted.grids.len()
                    ),
                    Severity::Info,
                );

                Self {
                    grids: persisted.grids,
                    selected_index,
                    logger,
                    // dirty: false,
                    save_error_logged: false,
                }
            }
            Err(e) => {
                logger.log(
                    format!(
                        "Error parsing receiver grids file: {}. Falling back to default grid.",
                        e
                    ),
                    Severity::Error,
                );
                Self::new_default(logger)
            }
        }
    }

    pub fn save_to_path(&mut self, path: &Path) -> Result<()> {
        let persisted = PersistedReceivers {
            grids: self.grids.clone(),
            selected_index: self.selected_index,
        };
        FileManager::save_json_to_path(path, &persisted)?;
        // self.dirty = false;
        self.save_error_logged = false;
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        let path = FileManager::receivers_path()?;
        self.save_to_path(&path)
    }

    pub fn add_grid(&mut self) -> usize {
        let rect = match self.grids.last() {
            Some(last) => {
                let r = last.rect();
                Rect::from_x_y_w_h(r.x() + 30.0, r.y() - 30.0, 400.0, 300.0)
            }
            None => Rect::from_x_y_w_h(0.0, 0.0, 400.0, 300.0),
        };

        for grid in self.grids.iter_mut() {
            grid.edit_mode = false;
            grid.grid_visible = false;
        }
        let mut grid = ReceiverGrid::new(
            rect,
            20,
            20,
            LayoutMode::Column,
            FirstLedPosition::TopLeft,
            self.logger.clone(),
        );
        let count = self.grids.iter().len() + 1;
        grid.device.name = format!("Grid{}", count);
        grid.grid_visible = true;

        self.grids.push(grid);
        let new_idx = self.grids.len() - 1;
        self.selected_index = Some(new_idx);
        // self.mark_dirty();
        self.logger
            .log(format!("Added receiver grid"), Severity::Info);
        new_idx
    }

    pub fn remove_grid(&mut self, remove_idx: usize) {
        if remove_idx >= self.grids.len() {
            return;
        }

        let mut removed = self.grids.remove(remove_idx);
        removed.disconnect();
        let name = removed.display_name(remove_idx);
        self.logger
            .log(format!("Removed receiver grid: {name}"), Severity::Info);

        if let Some(current_idx) = self.selected_index {
            if current_idx == remove_idx {
                self.selected_index = if self.grids.is_empty() {
                    None
                } else {
                    Some(remove_idx.saturating_sub(1))
                };
            } else if current_idx > remove_idx {
                self.selected_index = Some(current_idx - 1);
            }
        }

        // self.mark_dirty();
    }

    pub fn selected_grid_mut(&mut self) -> Option<&mut ReceiverGrid> {
        let idx = self.selected_index?;
        self.grids.get_mut(idx)
    }

    pub fn move_selected_by(&mut self, offset: Vec2) {
        let moved = self
            .selected_grid_mut()
            .is_some_and(|grid| grid.move_by(offset));
        if moved {
            // self.mark_dirty();
        }
    }

    pub fn resize_selected_by(&mut self, amount: Vec2) {
        let resized = self
            .selected_grid_mut()
            .is_some_and(|grid| grid.resize_by(amount));
        // if resized {
        //     self.mark_dirty();
        // }
    }

    pub fn reset_all_cells(&mut self) {
        for grid in &mut self.grids {
            grid.reset_cells();
        }
    }

    pub fn apply_object(&mut self, obj_shape: &ObjectShape, obj_color: Srgba) {
        for grid in &mut self.grids {
            grid.apply_object(obj_shape, obj_color);
        }
    }

    pub fn update_and_send_all(&mut self) {
        for grid in &mut self.grids {
            grid.update_led_buffer_and_send();
        }
    }

    pub fn disconnect_all(&mut self) {
        for grid in &mut self.grids {
            grid.disconnect();
        }
    }

    pub fn draw_all(&self, draw: &Draw) {
        // Draw unselected grids first so the selected grid renders clearly on top.
        for (idx, grid) in self.grids.iter().enumerate() {
            if self.selected_index != Some(idx) {
                grid.draw(draw, false);
            }
        }
        if let Some(selected_idx) = self.selected_index
            && let Some(grid) = self.grids.get(selected_idx)
        {
            grid.draw(draw, true);
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let mut index_to_remove = None;

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("DEVICES")
                    .size(15.0)
                    .color(Color32::WHITE),
            );
            ui.add_space(5.0);
            if ui.button(egui::RichText::new(ICON_ADD)).clicked() {
                self.add_grid();
            }

            let save_label = egui::RichText::new(ICON_SAVE);

            if ui.button(save_label).clicked() {
                match self.save() {
                    Ok(()) => {
                        self.logger.log("Saved receiver grids", Severity::Info);
                    }
                    Err(err) => {
                        self.logger.log(
                            format!("Error saving receiver grids: {err}"),
                            Severity::Error,
                        );
                    }
                }
            }
        });

        ui.separator();

        egui::ScrollArea::vertical()
            .id_salt("receiver_grid_list")
            .max_height(150.0)
            .show(ui, |ui| {
                for index in 0..self.grids.len() {
                    let is_selected = self.selected_index == Some(index);
                    let display_name = self.grids[index].display_name(index);
                    let is_visible = self.grids[index].grid_visible;
                    let is_connected: bool = self.grids[index].device.establish_conn;

                    ui.horizontal(|ui| {
                        let indicator_color = if is_selected {
                            custom_colors::ACCENT
                        } else {
                            Color32::from_gray(55)
                        };

                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(3.0, 14.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, egui::CornerRadius::ZERO, indicator_color);

                        let conn_icon = if is_connected {
                            egui::RichText::new(ICON_PLUG_CONNECTED).color(Color32::GREEN)
                        } else {
                            egui::RichText::new(ICON_PLUG).color(Color32::from_gray(110))
                        };
                        ui.label(conn_icon);

                        let label = egui::RichText::new(display_name.to_uppercase()).color(
                            if is_selected {
                                custom_colors::ACCENT
                            } else {
                                Color32::from_gray(150)
                            },
                        );

                        if ui.button(label).clicked() && self.selected_index != Some(index) {
                            self.selected_index = Some(index);
                        }

                        let eye_icon = if is_visible {
                            ICON_EYE_ACTIVE
                        } else {
                            ICON_EYE_DISABLED
                        };
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(eye_icon))
                                    .min_size(egui::vec2(12.0, 12.0)),
                            )
                            .clicked()
                        {
                            self.grids[index].grid_visible = !is_visible;
                        }

                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(ICON_REMOVE))
                                    .min_size(egui::vec2(12.0, 12.0)),
                            )
                            .clicked()
                        {
                            index_to_remove = Some(index);
                        }
                    });
                }
            });

        if let Some(remove_idx) = index_to_remove {
            self.remove_grid(remove_idx);
        }

        ui.separator();

        if let Some(selected_idx) = self.selected_index {
            if let Some(grid) = self.grids.get_mut(selected_idx) {
                grid.ui(ui, selected_idx);
                // if changed {
                //     // self.mark_dirty();
                // }
            }
        } else {
            ui.label(egui::RichText::new("NO DEVICE SELECTED").color(Color32::from_gray(140)));
        }
    }
}
