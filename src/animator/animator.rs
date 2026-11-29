use crate::{
    animator::{
        AnimatorSettings, ObjectShape,
        animation_type::{AnimationType, LayerBlendMode, LayerPolygonMode},
        animators::{
            acid_mirage::AcidMirageSettings, bevy_shader_swarm::BevyShaderSwarmSettings,
            bouncing_ball::BouncingBallSettings, pulse_background::PulseBackgroundSettings,
            quantum_tunnel::QuantumTunnelSettings, scan_line::ScanLineSettings,
            wave_lines::WaveLinesSettings,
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
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;

/// Per-layer Bevy GPU pipeline render configuration (Blend Mode, Polygon Mode, Solo).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct LayerRenderConfig {
    pub blend_mode: LayerBlendMode,
    pub polygon_mode: LayerPolygonMode,
    pub solo: bool,
}

impl Default for LayerRenderConfig {
    fn default() -> Self {
        Self {
            blend_mode: LayerBlendMode::Normal,
            polygon_mode: LayerPolygonMode::Fill,
            solo: false,
        }
    }
}

pub struct Animator {
    pub grid: ReceiverGrid,
    pub timecode: TimeCode,
    pub modulators: Vec<Box<dyn Modulator>>,
    pub active_animations: Vec<Box<dyn AnimatorSettings>>,
    pub layer_configs: Vec<LayerRenderConfig>,
    pub current_animation_index: Option<usize>,
    pub logger: AppLogger,
}

impl Animator {
    pub fn new(win_rect: &Rect, grid: ReceiverGrid, logger: AppLogger) -> Self {
        let active_animations: Vec<Box<dyn AnimatorSettings>> =
            vec![Box::new(BouncingBallSettings::new(win_rect))];
        let layer_configs = vec![LayerRenderConfig::default()];

        let modulators: Vec<Box<dyn Modulator>> = vec![
            Box::new(WaveModulator::new(0)),
            Box::new(WaveModulator::new(1)),
            Box::new(WaveModulator::new(2)),
        ];

        Animator {
            timecode: TimeCode::new(),
            modulators,
            grid,
            active_animations,
            layer_configs,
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
            AnimationType::BevyShaderSwarm => Box::new(BevyShaderSwarmSettings::new(win_rect)),
        };

        let default_blend = match animation_type {
            AnimationType::AcidMirage
            | AnimationType::QuantumTunnel
            | AnimationType::BevyShaderSwarm => LayerBlendMode::Add,
            _ => LayerBlendMode::Normal,
        };

        animator.init();
        self.active_animations.push(animator);
        self.layer_configs.push(LayerRenderConfig {
            blend_mode: default_blend,
            ..LayerRenderConfig::default()
        });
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

    pub fn set_all_dimensions(&mut self, win_rect: &Rect) {
        for ani in self.active_animations.iter_mut() {
            ani.set_dimension(win_rect);
        }
    }

    fn ensure_layer_configs(&mut self) {
        if self.layer_configs.len() < self.active_animations.len() {
            self.layer_configs
                .resize(self.active_animations.len(), LayerRenderConfig::default());
        } else if self.layer_configs.len() > self.active_animations.len() {
            self.layer_configs.truncate(self.active_animations.len());
        }
    }

    pub fn update(&mut self, win_rect: &Rect, delta_time: f32) {
        self.ensure_layer_configs();
        self.timecode.update(delta_time);
        self.apply_modulations();

        for animations in self.active_animations.iter_mut() {
            animations.update(win_rect, &self.timecode);
        }

        for cell in self.grid.cells.iter_mut() {
            cell.reset();
        }

        let any_solo = self.layer_configs.iter().any(|c| c.solo);

        for (layer_idx, layer) in self.active_animations.iter().enumerate() {
            let cfg = self
                .layer_configs
                .get(layer_idx)
                .copied()
                .unwrap_or_default();
            if !layer.get_visibility() || (any_solo && !cfg.solo) {
                continue;
            }

            for obj in layer.get_objects() {
                let obj_shape = obj.shape();
                let obj_color = obj.color();

                let (min_col, max_col, min_row, max_row) = match &obj_shape {
                    ObjectShape::Circle(pos, radius) => self.grid.get_cell_range(
                        pos.x - radius,
                        pos.x + radius,
                        pos.y - radius,
                        pos.y + radius,
                    ),
                    ObjectShape::Ring(pos, radius, thickness) => {
                        let outer = radius + thickness * 0.5;
                        self.grid.get_cell_range(
                            pos.x - outer,
                            pos.x + outer,
                            pos.y - outer,
                            pos.y + outer,
                        )
                    }
                    ObjectShape::Rect(r) => {
                        self.grid
                            .get_cell_range(r.left(), r.right(), r.bottom(), r.top())
                    }
                    ObjectShape::Polyline(pts, thickness) => {
                        if pts.is_empty() {
                            continue;
                        }
                        let mut min_x = f32::INFINITY;
                        let mut max_x = f32::NEG_INFINITY;
                        let mut min_y = f32::INFINITY;
                        let mut max_y = f32::NEG_INFINITY;
                        for p in pts {
                            min_x = min_x.min(p.x);
                            max_x = max_x.max(p.x);
                            min_y = min_y.min(p.y);
                            max_y = max_y.max(p.y);
                        }
                        let pad = thickness * 0.5;
                        self.grid
                            .get_cell_range(min_x - pad, max_x + pad, min_y - pad, max_y + pad)
                    }
                };

                for row in min_row..=max_row {
                    for col in min_col..=max_col {
                        let idx = self.grid.get_cell_index(row, col);
                        if idx >= self.grid.cells.len() {
                            continue;
                        }

                        let cell = &mut self.grid.cells[idx];

                        let intersects = match &obj_shape {
                            ObjectShape::Circle(pos, radius) => {
                                let closest_x = pos.x.clamp(cell.rect.left(), cell.rect.right());
                                let closest_y = pos.y.clamp(cell.rect.bottom(), cell.rect.top());
                                ((pos.x - closest_x).powi(2) + (pos.y - closest_y).powi(2))
                                    < (radius * radius)
                            }
                            ObjectShape::Ring(pos, radius, thickness) => {
                                let cell_center = cell.rect.xy();
                                let cell_half_diag =
                                    0.5 * (cell.rect.w().hypot(cell.rect.h()));
                                let dist = pos.distance(cell_center);
                                let band = thickness * 0.5 + cell_half_diag * 0.75;
                                (dist - radius).abs() <= band
                            }
                            ObjectShape::Rect(r) => {
                                r.left() < cell.rect.right()
                                    && r.right() > cell.rect.left()
                                    && r.top() > cell.rect.bottom()
                                    && r.bottom() < cell.rect.top()
                            }
                            ObjectShape::Polyline(pts, thickness) => {
                                let center = cell.rect.xy();
                                let threshold =
                                    thickness * 0.5 + 0.5 * cell.rect.w().min(cell.rect.h());
                                let threshold_sq = threshold * threshold;
                                pts.windows(2).any(|seg| {
                                    point_segment_dist_sq(center, seg[0], seg[1]) <= threshold_sq
                                })
                            }
                        };

                        if intersects {
                            cell.display_color = cfg.blend_mode.blend_srgba(
                                cell.display_color,
                                obj_color,
                                cell.is_active,
                            );
                            cell.is_active = true;
                        }
                    }
                }
            }
        }
        self.grid.update_led_buffer_and_send();
    }

    pub fn draw_animator(&self, draw: &Draw) {
        let any_solo = self.layer_configs.iter().any(|c| c.solo);

        for (idx, ani) in self.active_animations.iter().enumerate() {
            let cfg = self.layer_configs.get(idx).copied().unwrap_or_default();
            if !ani.get_visibility() || (any_solo && !cfg.solo) {
                continue;
            }

            let layer_draw = draw
                .blend(cfg.blend_mode.to_wgpu())
                .polygon_mode(cfg.polygon_mode.to_wgpu());
            ani.draw(&layer_draw);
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
        self.grid.draw(&draw.blend(BLEND_NORMAL));
    }

    pub fn modulators_ui(&mut self, ui: &mut egui::Ui) {
        let current_beat = self.timecode.get_beats();
        for modulator in self.modulators.iter_mut() {
            modulator.ui(ui, current_beat);
        }
    }

    pub fn animator_layer_ui(&mut self, ui: &mut egui::Ui, win_rect: &Rect) {
        self.ensure_layer_configs();
        let mut index_to_remove = None;
        let mut swap_pair: Option<(usize, usize)> = None;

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

        let len = self.active_animations.len();
        ui.vertical(|ui| {
            for index in 0..len {
                let is_selected = self.current_animation_index == Some(index);
                let anim_name = self.active_animations[index].animation_type().to_string();
                let is_visible = self.active_animations[index].get_visibility();
                let is_solo = self.layer_configs[index].solo;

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

                    let solo_text = egui::RichText::new("S").color(if is_solo {
                        egui::Color32::from_rgb(255, 200, 0)
                    } else {
                        egui::Color32::from_gray(120)
                    });
                    if ui
                        .add(egui::Button::new(solo_text).min_size(egui::vec2(12.0, 12.0)))
                        .on_hover_text("Solo Layer")
                        .clicked()
                    {
                        self.layer_configs[index].solo = !is_solo;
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
                        .on_hover_text("Toggle Visibility")
                        .clicked()
                    {
                        self.active_animations[index].set_visibility(!is_visible);
                    }

                    if index > 0
                        && ui
                            .add(
                                egui::Button::new(egui::RichText::new("↑"))
                                    .min_size(egui::vec2(12.0, 12.0)),
                            )
                            .on_hover_text("Move Layer Up")
                            .clicked()
                    {
                        swap_pair = Some((index, index - 1));
                    }

                    if index + 1 < len
                        && ui
                            .add(
                                egui::Button::new(egui::RichText::new("↓"))
                                    .min_size(egui::vec2(12.0, 12.0)),
                            )
                            .on_hover_text("Move Layer Down")
                            .clicked()
                    {
                        swap_pair = Some((index, index + 1));
                    }

                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("×"))
                                .min_size(egui::vec2(12.0, 12.0)),
                        )
                        .on_hover_text("Delete Layer")
                        .clicked()
                    {
                        index_to_remove = Some(index);
                    }
                });
            }

            if let Some((a, b)) = swap_pair {
                self.active_animations.swap(a, b);
                self.layer_configs.swap(a, b);
                if self.current_animation_index == Some(a) {
                    self.current_animation_index = Some(b);
                } else if self.current_animation_index == Some(b) {
                    self.current_animation_index = Some(a);
                }
            }

            if let Some(remove_idx) = index_to_remove {
                let removed = self.active_animations.remove(remove_idx);
                if remove_idx < self.layer_configs.len() {
                    self.layer_configs.remove(remove_idx);
                }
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
        self.ensure_layer_configs();
        ui.vertical(|ui| {
            if let Some(index) = self.current_animation_index {
                if let Some(cfg) = self.layer_configs.get_mut(index) {
                    ui.add(egui::Separator::default().spacing(4.0));
                    ui.horizontal(|ui| {
                        ui.label("Blend:");
                        egui::ComboBox::from_id_salt(format!("layer_blend_{index}"))
                            .selected_text(cfg.blend_mode.to_string())
                            .show_ui(ui, |ui| {
                                for mode in LayerBlendMode::iter() {
                                    ui.selectable_value(
                                        &mut cfg.blend_mode,
                                        mode,
                                        mode.to_string(),
                                    );
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        ui.label("Mesh:");
                        for poly in LayerPolygonMode::iter() {
                            ui.radio_value(&mut cfg.polygon_mode, poly, poly.to_string());
                        }
                    });
                }

                if let Some(animator) = self.active_animations.get_mut(index) {
                    ui.add(egui::Separator::default().spacing(4.0));
                    animator.control_ui(ui, &self.modulators);
                }
            } else {
                ui.label(egui::RichText::new("SELECT A LAYER"));
            }
        });
    }
}

fn point_segment_dist_sq(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-6 {
        return p.distance_squared(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    p.distance_squared(proj)
}
