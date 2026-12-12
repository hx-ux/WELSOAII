use crate::{
    animator::{
        AnimatorSettings, ObjectShape,
        animation_type::AnimationType,
        animators::{
            acid_mirage::AcidMirageSettings, bouncing_ball::BouncingBallSettings,
            pulse_background::PulseBackgroundSettings, quantum_tunnel::QuantumTunnelSettings,
            scan_line::ScanLineSettings, wave_lines::WaveLinesSettings,
        },
    },
    modulator::{Modulator, wave_modulator::WaveModulator},
    receiver::ReceiverGrid,
    timecode::TimeCode,
    ui::icons::{ICON_EYE_ACTIVE, ICON_EYE_DISABLED},
    utils::{AppLogger, Severity},
};
use nannou::prelude::egui::Color32;
use nannou::prelude::*;
use strum::IntoEnumIterator;

pub struct Animator {
    pub grid: ReceiverGrid,
    pub timecode: TimeCode,
    pub modulators: Vec<Box<dyn Modulator>>,
    pub active_animations: Vec<Box<dyn AnimatorSettings>>,
    pub current_animation_index: Option<usize>,
    pub logger: AppLogger,
}

impl Animator {
    pub fn new(win_rect: &Rect, grid: ReceiverGrid, logger: AppLogger) -> Self {
        let active_animations: Vec<Box<dyn AnimatorSettings>> =
            vec![Box::new(BouncingBallSettings::new(win_rect))];

        let modulators: Vec<Box<dyn Modulator>> = vec![
            Box::new(WaveModulator::new(0)),
            Box::new(WaveModulator::new(1)),
        ];

        Animator {
            timecode: TimeCode::new(),
            modulators,
            grid,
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

        for cell in self.grid.cells.iter_mut() {
            cell.reset();
        }

        for layer in self.active_animations.iter() {
            if !layer.get_visibility() || layer.scale_factor() <= 0.0 {
                continue;
            }

            for obj in layer.get_objects() {
                let Some(obj_shape) = layer.transform_shape(obj.shape()) else {
                    continue;
                };
                let obj_color = obj.color();

                let (min_col, max_col, min_row, max_row) = shape_cell_range(&self.grid, &obj_shape);

                for row in min_row..=max_row {
                    for col in min_col..=max_col {
                        let idx = self.grid.get_cell_index(row, col);
                        if idx >= self.grid.cells.len() {
                            continue;
                        }

                        let cell = &mut self.grid.cells[idx];
                        if cell.is_active {
                            continue;
                        }

                        if shape_intersects_rect(&obj_shape, &cell.rect) {
                            cell.is_active = true;
                            cell.display_color = obj_color;
                        }
                    }
                }
            }
        }
        self.grid.update_led_buffer_and_send();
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
        self.grid.draw(draw);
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

fn shape_cell_range(grid: &ReceiverGrid, shape: &ObjectShape) -> (u32, u32, u32, u32) {
    match shape {
        ObjectShape::Circle(pos, radius) => grid.get_cell_range(
            pos.x - radius,
            pos.x + radius,
            pos.y - radius,
            pos.y + radius,
        ),
        ObjectShape::Rect(r) => grid.get_cell_range(r.left(), r.right(), r.bottom(), r.top()),
        ObjectShape::RotatedRect {
            center,
            size,
            angle_rad,
        } => {
            let (sin_a, cos_a) = angle_rad.sin_cos();
            let hw = size.x * 0.5;
            let hh = size.y * 0.5;
            let aabb_hw = hw * cos_a.abs() + hh * sin_a.abs();
            let aabb_hh = hw * sin_a.abs() + hh * cos_a.abs();
            grid.get_cell_range(
                center.x - aabb_hw,
                center.x + aabb_hw,
                center.y - aabb_hh,
                center.y + aabb_hh,
            )
        }
    }
}

fn shape_intersects_rect(shape: &ObjectShape, cell_rect: &Rect) -> bool {
    match shape {
        ObjectShape::Circle(pos, radius) => {
            let closest_x = pos.x.clamp(cell_rect.left(), cell_rect.right());
            let closest_y = pos.y.clamp(cell_rect.bottom(), cell_rect.top());
            ((pos.x - closest_x).powi(2) + (pos.y - closest_y).powi(2)) < (radius * radius)
        }
        ObjectShape::Rect(r) => {
            r.left() < cell_rect.right()
                && r.right() > cell_rect.left()
                && r.top() > cell_rect.bottom()
                && r.bottom() < cell_rect.top()
        }
        ObjectShape::RotatedRect {
            center,
            size,
            angle_rad,
        } => {
            let eu = size.x * 0.5;
            let ev = size.y * 0.5;
            if eu <= 0.0 || ev <= 0.0 {
                return false;
            }
            let ex = cell_rect.w() * 0.5;
            let ey = cell_rect.h() * 0.5;
            let (sin_a, cos_a) = angle_rad.sin_cos();
            let abs_c = cos_a.abs();
            let abs_s = sin_a.abs();
            let dx = center.x - cell_rect.x();
            let dy = center.y - cell_rect.y();

            dx.abs() < ex + eu * abs_c + ev * abs_s
                && dy.abs() < ey + eu * abs_s + ev * abs_c
                && (dx * cos_a + dy * sin_a).abs() < eu + ex * abs_c + ey * abs_s
                && (-dx * sin_a + dy * cos_a).abs() < ev + ex * abs_s + ey * abs_c
        }
    }
}
