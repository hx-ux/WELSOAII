use crate::{
    animator::{
        AnimatorSettings,
        animation_type::AnimationType,
        animators::{
            acid_mirage::AcidMirageSettings, bouncing_ball::BouncingBallSettings,
            pulse_background::PulseBackgroundSettings, quantum_tunnel::QuantumTunnelSettings,
            scan_line::ScanLineSettings, wave_lines::WaveLinesSettings,
        },
    },
    modulator::{Modulator, wave_modulator::WaveModulator},
    receiver::ReceiverGridManager,
    timecode::TimeCode,
    ui::icons::{ICON_EYE_ACTIVE, ICON_EYE_DISABLED},
    utils::{AppLogger, Severity},
};
use nannou::prelude::egui::Color32;
use nannou::prelude::*;
use strum::IntoEnumIterator;

pub struct Animator {
    pub receivers: ReceiverGridManager,
    pub timecode: TimeCode,
    pub modulators: Vec<Box<dyn Modulator>>,
    pub active_animations: Vec<Box<dyn AnimatorSettings>>,
    pub current_animation_index: Option<usize>,
    pub logger: AppLogger,
}

impl Animator {
    pub fn new(win_rect: &Rect, receivers: ReceiverGridManager, logger: AppLogger) -> Self {
        let active_animations: Vec<Box<dyn AnimatorSettings>> =
            vec![Box::new(BouncingBallSettings::new(win_rect))];

        let modulators: Vec<Box<dyn Modulator>> = vec![
            Box::new(WaveModulator::new(0)),
            Box::new(WaveModulator::new(1)),
        ];

        Animator {
            timecode: TimeCode::new(),
            modulators,
            receivers,
            active_animations,
            current_animation_index: Some(0),
            logger,
        }
    }

    pub fn add_animator(&mut self, win_rect: &Rect, animation_type: AnimationType) {
        let mut animator: Box<dyn AnimatorSettings> = match animation_type {
            AnimationType::BouncingBalls => Box::new(BouncingBallSettings::new(win_rect)),
            AnimationType::PulseBackground => Box::new(PulseBackgroundSettings::new(win_rect)),
            AnimationType::ScanLine => Box::new(ScanLineSettings::new(win_rect)),
            AnimationType::WaveLines => Box::new(WaveLinesSettings::new(win_rect)),
            AnimationType::QuantumTunnel => Box::new(QuantumTunnelSettings::new(win_rect)),
            AnimationType::AcidMirage => Box::new(AcidMirageSettings::new(win_rect)),
        };

        animator.init();
        self.active_animations.push(animator);
        self.current_animation_index = Some(self.active_animations.len() - 1);
        self.logger.log(
            format!("Added animation layer: {}", animation_type),
            Severity::Info,
        );
    }

    pub fn init_all_layers(&mut self, win_rect: &Rect) {
        for ani in self.active_animations.iter_mut() {
            ani.set_dimension(win_rect);
            ani.init();
        }
    }

    pub fn update(&mut self, win_rect: &Rect, delta_time: f32) {
        self.timecode.update(delta_time);
        self.apply_modulations();

        for animations in self.active_animations.iter_mut() {
            animations.update(win_rect, &self.timecode);
        }

        self.receivers.reset_all_cells();

        for animator in self.active_animations.iter() {
            if !animator.get_visibility() || animator.scale_factor() <= 0.0 {
                continue;
            }

            for obj in animator.get_objects() {
                let Some(obj_shape) = animator.transform_shape(obj.shape()) else {
                    continue;
                };
                let obj_color = obj.color();
                let (left, right, bottom, top) = obj_shape.bounds();

                for grid in self.receivers.grids.iter_mut() {
                    let (min_col, max_col, min_row, max_row) =
                        grid.get_cell_range(left, right, bottom, top);

                    for row in min_row..=max_row {
                        for col in min_col..=max_col {
                            let idx = grid.get_cell_index(row, col);
                            if idx >= grid.cells.len() {
                                continue;
                            }

                            let cell = &mut grid.cells[idx];
                            if cell.is_active {
                                continue;
                            }

                            if obj_shape.intersects_cell(&cell.rect) {
                                cell.is_active = true;
                                cell.display_color = obj_color;
                            }
                        }
                    }
                }
            }
        }
        self.receivers.update_and_send_all();
    }

    pub fn draw_animator(&self, draw: &Draw) {
        for ani in self.active_animations.iter() {
            if !ani.get_visibility() || ani.scale_factor() <= 0.0 {
                continue;
            }
            let transformed_draw = ani.apply_draw_transform(draw);
            ani.draw(&transformed_draw);
        }
    }

    fn clear_mod_ghosts(&mut self) {
        for effect in &mut self.active_animations {
            effect.reset_modulations();
        }
    }

    fn apply_modulations(&mut self) {
        self.clear_mod_ghosts();
        let beat_pos = self.timecode.get_beats();
        for effect in &mut self.active_animations {
            effect.update_modulations(beat_pos, &self.modulators);
        }
    }

    pub fn draw_grid(&self, draw: &Draw) {
        self.receivers.draw_all(draw);
    }

    pub fn modulators_ui(&mut self, ui: &mut egui::Ui) {
        let current_beat = self.timecode.get_beats();
        for modulator in self.modulators.iter_mut() {
            modulator.ui(ui, current_beat);
        }
    }

    pub fn animator_layer_ui(&mut self, ui: &mut egui::Ui, win_rect: &Rect) {
        let mut index_to_remove = None;

        ui.horizontal_top(|ui| {
            ui.label(
                egui::RichText::new("LAYERS")
                    .size(15.0)
                    .color(Color32::WHITE),
            );
            ui.add_space(5.0);
            ui.menu_button(egui::RichText::new("+"), |ui| {
                for anim_type in AnimationType::iter() {
                    if ui
                        .button(egui::RichText::new(anim_type.to_string().to_uppercase()))
                        .clicked()
                    {
                        self.add_animator(win_rect, anim_type);
                        ui.close();
                    }
                }
            });
        });

        ui.separator();

        ui.vertical(|ui| {
            for index in 0..self.active_animations.len() {
                let is_selected = self.current_animation_index == Some(index);
                let anim_name = self.active_animations[index].animation_type().to_string();
                let is_visible = self.active_animations[index].get_visibility();

                ui.horizontal(|ui| {
                    let indicator_color = if is_selected {
                        egui::Color32::from_rgb(255, 102, 0)
                    } else {
                        egui::Color32::from_gray(55)
                    };

                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(3.0, 14.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, egui::CornerRadius::ZERO, indicator_color);

                    let label =
                        egui::RichText::new(anim_name.to_uppercase()).color(if is_selected {
                            egui::Color32::from_rgb(255, 102, 0)
                        } else {
                            egui::Color32::from_gray(150)
                        });

                    if ui.button(label).clicked() {
                        self.current_animation_index = Some(index);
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
                        self.active_animations[index].set_visibility(!is_visible);
                    }

                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("×"))
                                .min_size(egui::vec2(12.0, 12.0)),
                        )
                        .clicked()
                    {
                        index_to_remove = Some(index);
                    }
                });
            }

            if let Some(remove_idx) = index_to_remove {
                let removed = self.active_animations.remove(remove_idx);
                self.logger.log(
                    format!("Removed animation layer: {}", removed.animation_type()),
                    Severity::Info,
                );

                if let Some(current_idx) = self.current_animation_index {
                    if current_idx == remove_idx {
                        self.current_animation_index = if self.active_animations.is_empty() {
                            None
                        } else {
                            Some(remove_idx.saturating_sub(1))
                        };
                    } else if current_idx > remove_idx {
                        self.current_animation_index = Some(current_idx - 1);
                    }
                }
            }
        });
    }

    pub fn animator_ui(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            if let Some(index) = self.current_animation_index {
                if let Some(animator) = self.active_animations.get_mut(index) {
                    ui.add(egui::Separator::default().spacing(4.0));
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.push_id(index, |ui| {
                            animator.control_ui(ui, &self.modulators);
                            ui.add(egui::Separator::default().spacing(4.0));
                            animator.position_ui(ui);
                        });
                    });
                }
            } else {
                ui.label(egui::RichText::new("SELECT A LAYER"));
            }
        });
    }
}
