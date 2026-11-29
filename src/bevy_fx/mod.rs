use crate::{
    modulator::Modulator,
    parameters::{ConstantParam, ModulatedParam},
};
use bevy::{
    app::Plugin,
    asset::{load_internal_asset, uuid_handle},
    camera::Hdr,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    mesh::MeshVertexBufferLayoutRef,
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter},
    render::{
        render_resource::{
            AsBindGroup, AsBindGroupShaderType, BlendState, PolygonMode,
            RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        },
        texture::GpuImage,
        view::Msaa,
    },
    shader::ShaderRef,
};
use nannou::prelude::render::{
    NannouCamera, ShaderModel, ShaderModelPipeline, ShaderModelPipelineKey,
};
use nannou::prelude::*;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter};

pub const SWARM_SHADER_HANDLE: Handle<Shader> =
    uuid_handle!("93f4b211-8c7e-4b3a-9d61-2f18a91c4e77");

/// Bevy plugin that embeds the custom WGSL instanced shader into the binary
/// so it works regardless of the runtime working directory.
pub struct BevySwarmShaderPlugin;

impl Plugin for BevySwarmShaderPlugin {
    fn build(&self, app: &mut bevy::app::App) {
        load_internal_asset!(
            app,
            SWARM_SHADER_HANDLE,
            "instanced_shader.wgsl",
            Shader::from_wgsl
        );
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct SwarmShaderUniform {
    pub time_data: Vec4,
    pub spatial_data: Vec4,
    pub fx_data: Vec4,
    pub color_a: Vec4,
    pub color_b: Vec4,
    pub viewport_data: Vec4,
}

#[derive(Eq, PartialEq, Hash, Clone, Debug)]
pub struct SwarmBindGroupKey {
    pub polygon_mode: PolygonMode,
    pub blend: Option<BlendState>,
}

/// Custom Bevy `ShaderModel` used with `draw.shader_model(...)` and `draw.instanced()`.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
#[bind_group_data(SwarmBindGroupKey)]
#[uniform(0, SwarmShaderUniform)]
pub struct SwarmShaderModel {
    pub uniform: SwarmShaderUniform,
    pub polygon_mode: PolygonMode,
    pub blend: Option<BlendState>,
}

impl Default for SwarmShaderModel {
    fn default() -> Self {
        Self {
            uniform: SwarmShaderUniform::default(),
            polygon_mode: PolygonMode::Fill,
            blend: Some(BlendState {
                color: BLEND_ADD,
                alpha: BLEND_NORMAL,
            }),
        }
    }
}

impl From<&SwarmShaderModel> for SwarmBindGroupKey {
    fn from(model: &SwarmShaderModel) -> Self {
        Self {
            polygon_mode: model.polygon_mode,
            blend: model.blend,
        }
    }
}

impl AsBindGroupShaderType<SwarmShaderUniform> for SwarmShaderModel {
    fn as_bind_group_shader_type(&self, _images: &RenderAssets<GpuImage>) -> SwarmShaderUniform {
        self.uniform
    }
}

impl ShaderModel for SwarmShaderModel {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Handle(SWARM_SHADER_HANDLE)
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(SWARM_SHADER_HANDLE)
    }

    fn specialize(
        _pipeline: &ShaderModelPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: ShaderModelPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(blend) = key.bind_group_data.blend
            && let Some(fragment) = descriptor.fragment.as_mut()
        {
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(blend);
            }
        }
        descriptor.primitive.polygon_mode = key.bind_group_data.polygon_mode;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum BevyBloomMode {
    #[default]
    #[strum(to_string = "Energy Conserving")]
    EnergyConserving,
    #[strum(to_string = "Additive (Laser)")]
    Additive,
}

impl BevyBloomMode {
    pub fn to_bevy(self) -> BloomCompositeMode {
        match self {
            Self::EnergyConserving => BloomCompositeMode::EnergyConserving,
            Self::Additive => BloomCompositeMode::Additive,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum BevyTonemapping {
    #[default]
    #[strum(to_string = "None (Linear)")]
    None,
    #[strum(to_string = "ACES Fitted")]
    AcesFitted,
    #[strum(to_string = "Reinhard")]
    Reinhard,
    #[strum(to_string = "Reinhard Luminance")]
    ReinhardLuminance,
    #[strum(to_string = "PBR Neutral")]
    KhronosPbrNeutral,
    #[strum(to_string = "Display Transform")]
    SomewhatBoring,
}

impl BevyTonemapping {
    pub fn to_bevy(self) -> Tonemapping {
        match self {
            Self::None => Tonemapping::None,
            Self::AcesFitted => Tonemapping::AcesFitted,
            Self::Reinhard => Tonemapping::Reinhard,
            Self::ReinhardLuminance => Tonemapping::ReinhardLuminance,
            Self::KhronosPbrNeutral => Tonemapping::KhronosPbrNeutral,
            Self::SomewhatBoring => Tonemapping::SomewhatBoringDisplayTransform,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum BevyMsaa {
    #[strum(to_string = "Off (1x)")]
    Off,
    #[strum(to_string = "2x MSAA")]
    Sample2,
    #[default]
    #[strum(to_string = "4x MSAA")]
    Sample4,
    #[strum(to_string = "8x MSAA")]
    Sample8,
}

impl BevyMsaa {
    pub fn to_bevy(self) -> Msaa {
        match self {
            Self::Off => Msaa::Off,
            Self::Sample2 => Msaa::Sample2,
            Self::Sample4 => Msaa::Sample4,
            Self::Sample8 => Msaa::Sample8,
        }
    }
}

/// Bevy 0.19 rendering pipeline settings: HDR, post-processing Bloom, Tonemapping,
/// MSAA, and persistent canvas afterimage trails on Nannou's default window camera.
#[derive(Serialize, Deserialize, Clone)]
pub struct BevyFxSettings {
    pub hdr_enabled: bool,
    pub bloom_enabled: bool,
    pub bloom_mode: BevyBloomMode,
    pub bloom_intensity: ModulatedParam,
    pub bloom_low_freq_boost: ModulatedParam,
    pub bloom_low_freq_curvature: ConstantParam<f32>,
    pub bloom_high_pass_freq: ConstantParam<f32>,
    pub bloom_threshold: ModulatedParam,
    pub bloom_threshold_softness: ConstantParam<f32>,
    pub tonemapping: BevyTonemapping,
    pub deband_dither: bool,
    pub msaa: BevyMsaa,
    pub trail_persistence: ModulatedParam,
    #[serde(skip)]
    pub ecs_dirty: bool,
}

impl Default for BevyFxSettings {
    fn default() -> Self {
        Self {
            hdr_enabled: true,
            bloom_enabled: true,
            bloom_mode: BevyBloomMode::EnergyConserving,
            bloom_intensity: ModulatedParam::new(0.25, 0.0, 1.2, "Bloom Intensity", "bloom_int"),
            bloom_low_freq_boost: ModulatedParam::new(
                0.7,
                0.0,
                1.0,
                "Low-Freq Boost",
                "bloom_lfb",
            ),
            bloom_low_freq_curvature: ConstantParam::new(
                0.95,
                0.0,
                1.0,
                "Boost Curvature",
                "bloom_lfc",
            ),
            bloom_high_pass_freq: ConstantParam::new(
                1.0,
                0.05,
                1.0,
                "High-Pass Freq",
                "bloom_hpf",
            ),
            bloom_threshold: ModulatedParam::new(0.45, 0.0, 3.0, "Prefilter Threshold", "bloom_th"),
            bloom_threshold_softness: ConstantParam::new(
                0.25,
                0.0,
                1.0,
                "Threshold Softness",
                "bloom_soft",
            ),
            tonemapping: BevyTonemapping::None,
            deband_dither: true,
            msaa: BevyMsaa::Sample4,
            trail_persistence: ModulatedParam::new(
                0.0,
                0.0,
                0.96,
                "Afterimage Trails",
                "trail_persist",
            ),
            ecs_dirty: true,
        }
    }
}

impl BevyFxSettings {
    pub fn build_bloom(&self) -> Bloom {
        Bloom {
            intensity: self.bloom_intensity.value(),
            low_frequency_boost: self.bloom_low_freq_boost.value(),
            low_frequency_boost_curvature: self.bloom_low_freq_curvature.value,
            high_pass_frequency: self.bloom_high_pass_freq.value,
            prefilter: BloomPrefilter {
                threshold: self.bloom_threshold.value(),
                threshold_softness: self.bloom_threshold_softness.value,
            },
            composite_mode: self.bloom_mode.to_bevy(),
            ..Bloom::default()
        }
    }

    pub fn update_modulations(&mut self, beat_pos: f32, modulators: &[Box<dyn Modulator>]) {
        let mut any_modulated = false;
        for param in self.modulated_params_mut() {
            param.ghost_value = None;
            param.modulate(beat_pos, modulators);
            if param.modulation_active {
                any_modulated = true;
            }
        }
        if any_modulated {
            self.ecs_dirty = true;
        }
    }

    pub fn modulated_params_mut(&mut self) -> Vec<&mut ModulatedParam> {
        vec![
            &mut self.bloom_intensity,
            &mut self.bloom_low_freq_boost,
            &mut self.bloom_threshold,
            &mut self.trail_persistence,
        ]
    }

    /// Synchronize HDR, Bloom, Tonemapping, DebandDither, and MSAA onto Nannou's
    /// default window camera (`NannouCamera`) without touching its projection or transform.
    pub fn sync_to_ecs(&mut self, app: &App) {
        if !self.ecs_dirty {
            return;
        }
        self.ecs_dirty = false;

        let hdr_enabled = self.hdr_enabled;
        let bloom_enabled = self.bloom_enabled && self.hdr_enabled;
        let bloom = self.build_bloom();
        let tonemapping = self.tonemapping.to_bevy();
        let dither = if self.deband_dither {
            DebandDither::Enabled
        } else {
            DebandDither::Disabled
        };
        let msaa = self.msaa.to_bevy();

        app.command_scope(move |mut commands| {
            commands.queue(move |world: &mut World| {
                let mut q = world.query_filtered::<Entity, With<NannouCamera>>();
                let cam_entities: Vec<Entity> = q.iter(world).collect();
                for camera in cam_entities {
                    if let Ok(mut cam_entity) = world.get_entity_mut(camera) {
                        if hdr_enabled {
                            cam_entity.insert(Hdr);
                        } else {
                            cam_entity.remove::<Hdr>();
                        }

                        if bloom_enabled {
                            cam_entity.insert(bloom.clone());
                        } else {
                            cam_entity.remove::<Bloom>();
                        }

                        cam_entity.insert((tonemapping, dither, msaa));
                    }
                }
            });
        });
    }

    /// Clear or decay the persistent Bevy canvas.
    ///
    /// When `trail_persistence > 0.005`, we omit `draw.background()` so Bevy's camera keeps
    /// `ClearColorConfig::None` (preserving the previous frame via Bevy's MSAA-writeback pass)
    /// and draw a translucent fade quad over the frame.
    pub fn apply_background(&self, draw: &Draw, win_rect: &Rect) {
        let persistence = self.trail_persistence.value().clamp(0.0, 0.98);
        if persistence <= 0.005 {
            draw.background().color(BLACK);
        } else {
            let fade_alpha = (1.0 - persistence).clamp(0.015, 1.0);
            draw.blend(BLEND_NORMAL)
                .rect()
                .xy(win_rect.xy())
                .wh(win_rect.wh() * 2.0)
                .color(Color::srgba(0.0, 0.0, 0.0, fade_alpha));
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, modulators: &[Box<dyn Modulator>]) -> bool {
        let mut changed = false;

        ui.horizontal_wrapped(|ui| {
            ui.label("Quick Presets:");
            if ui.button("Neon Bloom").clicked() {
                self.hdr_enabled = true;
                self.bloom_enabled = true;
                self.bloom_mode = BevyBloomMode::EnergyConserving;
                self.bloom_intensity.reset();
                self.tonemapping = BevyTonemapping::None;
                changed = true;
            }
            if ui.button("Laser Overdrive").clicked() {
                self.hdr_enabled = true;
                self.bloom_enabled = true;
                self.bloom_mode = BevyBloomMode::Additive;
                self.tonemapping = BevyTonemapping::AcesFitted;
                changed = true;
            }
            if ui.button("Clean SDR").clicked() {
                self.hdr_enabled = false;
                self.bloom_enabled = false;
                self.trail_persistence.reset();
                changed = true;
            }
        });

        ui.separator();

        ui.horizontal(|ui| {
            changed |= ui
                .checkbox(&mut self.hdr_enabled, "HDR Framebuffer (Rgba16Float)")
                .changed();
            changed |= ui
                .add_enabled(
                    self.hdr_enabled,
                    egui::Checkbox::new(&mut self.bloom_enabled, "Post-Process Bloom"),
                )
                .changed();
            changed |= ui.checkbox(&mut self.deband_dither, "Deband Dither").changed();
        });

        ui.horizontal(|ui| {
            ui.label("Tonemapping:");
            egui::ComboBox::from_id_salt("bevy_tonemapping")
                .selected_text(self.tonemapping.to_string())
                .show_ui(ui, |ui| {
                    for mode in BevyTonemapping::iter() {
                        changed |= ui
                            .selectable_value(&mut self.tonemapping, mode, mode.to_string())
                            .changed();
                    }
                });

            ui.label("MSAA:");
            egui::ComboBox::from_id_salt("bevy_msaa")
                .selected_text(self.msaa.to_string())
                .show_ui(ui, |ui| {
                    for sample in BevyMsaa::iter() {
                        changed |= ui
                            .selectable_value(&mut self.msaa, sample, sample.to_string())
                            .changed();
                    }
                });
        });

        if self.hdr_enabled && self.bloom_enabled {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Bloom Composite:");
                for mode in BevyBloomMode::iter() {
                    changed |= ui
                        .radio_value(&mut self.bloom_mode, mode, mode.to_string())
                        .changed();
                }
            });
            changed |= self.bloom_intensity.slider_ui(ui, modulators);
            changed |= self.bloom_low_freq_boost.slider_ui(ui, modulators);
            changed |= self.bloom_threshold.slider_ui(ui, modulators);
            changed |= self.bloom_low_freq_curvature.slider_ui(ui);
            changed |= self.bloom_high_pass_freq.slider_ui(ui);
            changed |= self.bloom_threshold_softness.slider_ui(ui);
        }

        ui.separator();
        changed |= self.trail_persistence.slider_ui(ui, modulators);

        if changed {
            self.ecs_dirty = true;
        }
        changed
    }
}
