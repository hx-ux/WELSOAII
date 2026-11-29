use crate::{
    animator::{
        Animator, AnimatorSettings,
        animation_type::AnimationType,
        animator::LayerRenderConfig,
        animators::{
            acid_mirage::AcidMirageSettings, bevy_shader_swarm::BevyShaderSwarmSettings,
            bouncing_ball::BouncingBallSettings, pulse_background::PulseBackgroundSettings,
            quantum_tunnel::QuantumTunnelSettings, scan_line::ScanLineSettings,
            wave_lines::WaveLinesSettings,
        },
    },
    bevy_fx::BevyFxSettings,
    receiver::{GridRenderMode, LayoutMode},
    ui::controls::monospace_text_edit,
    utils::{AppLogger, FileManager, Severity},
};
use anyhow::{Context, Result};
use nannou::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
pub struct SavedLayerPreset {
    pub animation_type: AnimationType,
    pub render_config: LayerRenderConfig,
    #[serde(default)]
    pub settings: serde_json::Value,
}

#[derive(Serialize, Deserialize)]
pub struct ScenePreset {
    pub name: String,
    pub description: String,
    pub tempo_bpm: f32,
    pub bevy_fx: BevyFxSettings,
    pub grid_cols: u32,
    pub grid_rows: u32,
    #[serde(default)]
    pub grid_layout: LayoutMode,
    #[serde(default)]
    pub grid_render_mode: GridRenderMode,
    #[serde(default = "default_grid_bounds")]
    pub grid_xywh: [f32; 4],
    pub layers: Vec<SavedLayerPreset>,
}

fn default_grid_bounds() -> [f32; 4] {
    [0.0, 0.0, 400.0, 300.0]
}

#[derive(Clone)]
pub struct SceneManager {
    pub preset_name: String,
    pub desc: String,
    pub available_presets: Vec<PathBuf>,
}

impl Default for SceneManager {
    fn default() -> Self {
        let available_presets = FileManager::list_presets().unwrap_or_default();
        Self {
            preset_name: "cyber_stage".to_string(),
            desc: String::new(),
            available_presets,
        }
    }
}

impl SceneManager {
    pub fn refresh_presets(&mut self) {
        self.available_presets = FileManager::list_presets().unwrap_or_default();
    }

    pub fn save_preset(
        &mut self,
        animator: &Animator,
        bevy_fx: &BevyFxSettings,
        logger: &AppLogger,
    ) -> Result<PathBuf> {
        let path = FileManager::preset_path(&self.preset_name)?;
        let layers = animator
            .active_animations
            .iter()
            .enumerate()
            .map(|(idx, layer)| SavedLayerPreset {
                animation_type: layer.animation_type(),
                render_config: animator
                    .layer_configs
                    .get(idx)
                    .copied()
                    .unwrap_or_default(),
                settings: layer.to_json_value(),
            })
            .collect();

        let r = animator.grid.main_rect;
        let preset = ScenePreset {
            name: self.preset_name.clone(),
            description: self.desc.clone(),
            tempo_bpm: animator.timecode.tempo.value,
            bevy_fx: bevy_fx.clone(),
            grid_cols: animator.grid.cols,
            grid_rows: animator.grid.rows,
            grid_layout: animator.grid.layout_mode,
            grid_render_mode: animator.grid.render_mode,
            grid_xywh: [r.x(), r.y(), r.w(), r.h()],
            layers,
        };
        nannou::io::save_to_json(&path, &preset)
            .with_context(|| format!("Failed to save scene preset to {:?}", path))?;
        self.refresh_presets();
        logger.log(
            format!("Saved scene preset to {:?}", path),
            Severity::Info,
        );
        Ok(path)
    }

    pub fn load_preset_from_path(
        &mut self,
        path: &Path,
        win_rect: &Rect,
        animator: &mut Animator,
        bevy_fx: &mut BevyFxSettings,
        logger: &AppLogger,
    ) -> Result<()> {
        let preset: ScenePreset = nannou::io::load_from_json(path)
            .with_context(|| format!("Failed to load scene preset from {:?}", path))?;

        self.preset_name = preset.name;
        self.desc = preset.description;
        animator.timecode.tempo.value = preset.tempo_bpm;
        animator.grid.cols = preset.grid_cols.max(2);
        animator.grid.rows = preset.grid_rows.max(2);
        animator.grid.layout_mode = preset.grid_layout;
        animator.grid.render_mode = preset.grid_render_mode;
        let [gx, gy, gw, gh] = preset.grid_xywh;
        animator.grid.main_rect = Rect::from_x_y_w_h(gx, gy, gw.max(20.0), gh.max(20.0));
        animator.grid.update_cells();

        animator.active_animations.clear();
        animator.layer_configs.clear();

        for saved in preset.layers {
            let mut layer: Box<dyn AnimatorSettings> = match saved.animation_type {
                AnimationType::BouncingBalls => serde_json::from_value(saved.settings)
                    .map(|s: BouncingBallSettings| Box::new(s) as Box<dyn AnimatorSettings>)
                    .unwrap_or_else(|_| Box::new(BouncingBallSettings::new(win_rect))),
                AnimationType::PulseBackground => serde_json::from_value(saved.settings)
                    .map(|s: PulseBackgroundSettings| Box::new(s) as Box<dyn AnimatorSettings>)
                    .unwrap_or_else(|_| Box::new(PulseBackgroundSettings::new(win_rect))),
                AnimationType::ScanLine => serde_json::from_value(saved.settings)
                    .map(|s: ScanLineSettings| Box::new(s) as Box<dyn AnimatorSettings>)
                    .unwrap_or_else(|_| Box::new(ScanLineSettings::new(win_rect))),
                AnimationType::WaveLines => serde_json::from_value(saved.settings)
                    .map(|s: WaveLinesSettings| Box::new(s) as Box<dyn AnimatorSettings>)
                    .unwrap_or_else(|_| Box::new(WaveLinesSettings::new(win_rect))),
                AnimationType::QuantumTunnel => serde_json::from_value(saved.settings)
                    .map(|s: QuantumTunnelSettings| Box::new(s) as Box<dyn AnimatorSettings>)
                    .unwrap_or_else(|_| Box::new(QuantumTunnelSettings::new(win_rect))),
                AnimationType::AcidMirage => serde_json::from_value(saved.settings)
                    .map(|s: AcidMirageSettings| Box::new(s) as Box<dyn AnimatorSettings>)
                    .unwrap_or_else(|_| Box::new(AcidMirageSettings::new(win_rect))),
                AnimationType::BevyShaderSwarm => serde_json::from_value(saved.settings)
                    .map(|s: BevyShaderSwarmSettings| Box::new(s) as Box<dyn AnimatorSettings>)
                    .unwrap_or_else(|_| Box::new(BevyShaderSwarmSettings::new(win_rect))),
            };
            layer.set_dimension(win_rect);
            layer.init();
            layer.hot_update();
            animator.active_animations.push(layer);
            animator.layer_configs.push(saved.render_config);
        }

        animator.current_animation_index = if animator.active_animations.is_empty() {
            None
        } else {
            Some(0)
        };

        *bevy_fx = preset.bevy_fx;
        bevy_fx.ecs_dirty = true;

        logger.log(
            format!("Loaded scene preset from {:?}", path),
            Severity::Info,
        );
        Ok(())
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        win_rect: &Rect,
        animator: &mut Animator,
        bevy_fx: &mut BevyFxSettings,
        logger: &AppLogger,
    ) -> bool {
        let mut changed = false;

        ui.horizontal(|ui| {
            ui.label("Preset Name:");
            ui.add(monospace_text_edit(&mut self.preset_name, "preset_name"));
            if ui.button("Save Preset").clicked() {
                if let Err(e) = self.save_preset(animator, bevy_fx, logger) {
                    logger.log(format!("{e:#}"), Severity::Error);
                } else {
                    changed = true;
                }
            }
            if ui.button("Refresh").clicked() {
                self.refresh_presets();
            }
        });

        ui.add_space(6.0);
        ui.separator();
        ui.label("Saved Scene Presets (or Drag & Drop a .json file onto the window):");

        let presets = self.available_presets.clone();
        if presets.is_empty() {
            ui.small("No saved presets yet.");
        } else {
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for path in presets {
                        let label = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("preset");
                        ui.horizontal(|ui| {
                            if ui.button(format!("Load '{label}'")).clicked() {
                                if let Err(e) = self.load_preset_from_path(
                                    &path, win_rect, animator, bevy_fx, logger,
                                ) {
                                    logger.log(format!("{e:#}"), Severity::Error);
                                } else {
                                    changed = true;
                                }
                            }
                            ui.small(path.display().to_string());
                        });
                    }
                });
        }

        changed
    }
}
