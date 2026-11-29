// use crate::{
//     animator::{
//         AnimatedObject, AnimatorSettings, ObjectShape,
//         animation_type::{AnimationType, SwarmPattern, SwarmSdfShape},
//     },
//     bevy_fx::{SwarmShaderModel, SwarmShaderUniform},
//     color::{ColorPalette, ColorParam},
//     modulator::Modulator,
//     parameters::{ConstantParam, ModulatedParam},
//     timecode::TimeCode,
// };
// use bevy::render::render_resource::{BlendState, PolygonMode};
// use nannou::prelude::*;
// use serde::{Deserialize, Serialize};
// use strum::IntoEnumIterator;

// fn default_rect() -> Rect {
//     Rect::from_w_h(1000.0, 1000.0)
// }

// /// Bevy-exclusive GPU-Instanced WGSL Shader Animator.
// ///
// /// Renders up to 2,048 procedural SDF instances in a single GPU draw call
// /// using `draw.shader_model(SwarmShaderModel).instanced().primitive(...).range(0..N)`.
// #[derive(Serialize, Deserialize)]
// pub struct BevyShaderSwarmSettings {
//     pub instance_count: ConstantParam<u32>,
//     pub pattern: SwarmPattern,
//     pub sdf_shape: SwarmSdfShape,
//     pub speed: ModulatedParam,
//     pub spread: ModulatedParam,
//     pub particle_size: ModulatedParam,
//     pub z_wave_amp: ModulatedParam,
//     pub twist: ModulatedParam,
//     pub beat_pulse: ModulatedParam,
//     pub sdf_softness: ModulatedParam,
//     pub ring_thickness: ModulatedParam,
//     pub color: ColorParam,
//     #[serde(skip)]
//     #[serde(default = "default_rect")]
//     dimension: Rect,
//     #[serde(skip)]
//     phase: f32,
//     #[serde(skip)]
//     beat_pos: f32,
//     #[serde(skip)]
//     beat_progress: f32,
//     #[serde(skip)]
//     proxies: Vec<SwarmProxyObject>,
//     pub visible: bool,
// }

// impl BevyShaderSwarmSettings {
//     pub fn new(win_rect: &Rect) -> Self {
//         Self {
//             instance_count: ConstantParam::new(512, 32, 2048, "GPU Instances", "swarm_instances"),
//             pattern: SwarmPattern::default(),
//             sdf_shape: SwarmSdfShape::default(),
//             speed: ModulatedParam::new(1.2, 0.05, 6.0, "Flow Speed", "swarm_speed"),
//             spread: ModulatedParam::new(0.85, 0.2, 1.6, "Field Spread", "swarm_spread"),
//             particle_size: ModulatedParam::new(28.0, 4.0, 110.0, "Instance Size", "swarm_size"),
//             z_wave_amp: ModulatedParam::new(140.0, 0.0, 500.0, "3D Z-Wave Depth", "swarm_z"),
//             twist: ModulatedParam::new(1.5, -5.0, 5.0, "Swirl / Freq", "swarm_twist"),
//             beat_pulse: ModulatedParam::new(0.65, 0.0, 2.0, "Beat Shockwave", "swarm_beat"),
//             sdf_softness: ModulatedParam::new(0.45, 0.05, 0.95, "SDF Glow Softness", "swarm_soft"),
//             ring_thickness: ModulatedParam::new(0.22, 0.05, 0.55, "Ring Width", "swarm_ring_w"),
//             color: ColorParam::new_from_palette(ColorPalette::Playa),
//             dimension: *win_rect,
//             phase: 0.0,
//             beat_pos: 0.0,
//             beat_progress: 0.0,
//             proxies: Vec::new(),
//             visible: true,
//         }
//     }

//     fn compute_instance_pos(&self, idx: usize, total: usize) -> (Vec2, f32, Srgba) {
//         let idx_f = idx as f32;
//         let total_f = total.max(1) as f32;
//         let norm = idx_f / total_f;
//         let t = self.phase;
//         let beats = self.beat_pos;
//         let beat_prog = self.beat_progress;
//         let spread = self.spread.value();
//         let base_size = self.particle_size.value();
//         let twist = self.twist.value();
//         let beat_pulse = self.beat_pulse.value();
//         let half_w = self.dimension.w() * 0.5;
//         let half_h = self.dimension.h() * 0.5;
//         let beat_kick = (1.0 - beat_prog).powi(2) * beat_pulse;

//         let (x, y, scale_factor) = match self.pattern {
//             SwarmPattern::PhyllotaxisGalaxy => {
//                 let r_frac = norm.sqrt();
//                 let theta = idx_f * 2.399_963_1 + t * (0.4 + (1.0 - r_frac) * twist);
//                 let shockwave = (r_frac * 12.0 - beats * TAU * 0.5).sin() * beat_pulse * 0.18;
//                 let radius =
//                     (r_frac + shockwave) * half_w.min(half_h) * spread * (1.0 + beat_kick * 0.15);
//                 let s = (1.0 + beat_kick * 0.6)
//                     * (0.45 + 0.85 * (1.0 - r_frac * 0.5))
//                     * (1.0 + shockwave.max(0.0) * 1.5);
//                 (theta.cos() * radius, theta.sin() * radius, s)
//             }
//             SwarmPattern::CyberLattice => {
//                 let cols = (total_f * (half_w / half_h.max(1.0)))
//                     .sqrt()
//                     .floor()
//                     .max(1.0);
//                 let rows = (total_f / cols).ceil().max(1.0);
//                 let col = idx_f % cols;
//                 let row = (idx_f / cols).floor();
//                 let u = (col + 0.5) / cols * 2.0 - 1.0;
//                 let v = (row + 0.5) / rows * 2.0 - 1.0;
//                 let dist = u.hypot(v);
//                 let wave = (dist * 6.0 * twist.abs().max(0.25) - t * 3.0).sin()
//                     + (u * 4.0 + t * 1.7).cos() * (v * 4.0 - t * 1.3).sin() * 0.5;
//                 let x = u * half_w * spread + (v * PI + t).sin() * beat_kick * 25.0;
//                 let y = v * half_h * spread + wave * 28.0 * (0.5 + beat_pulse * 0.5);
//                 let s = (1.0 + beat_kick * 0.6) * (0.65 + 0.55 * (0.5 + 0.5 * wave));
//                 (x, y, s)
//             }
//             SwarmPattern::AttractorVortex => {
//                 let strand = (idx % 5) as f32;
//                 let strand_phase = strand * (TAU / 5.0);
//                 let s_angle = norm * TAU * (2.0 + twist.abs());
//                 let orbit_t = t * 0.85 + s_angle;
//                 let rx = (orbit_t + strand_phase).sin() * (orbit_t * 0.5 - t * 0.3).cos();
//                 let ry = (orbit_t - strand_phase).cos() * (orbit_t * 0.7 + t * 0.4).sin();
//                 let rz = (orbit_t * 1.618 + strand_phase).sin();
//                 let radial_boost = (0.75 + 0.25 * rz) * (1.0 + beat_kick * 0.22);
//                 let x = rx * half_w * spread * radial_boost;
//                 let y = ry * half_h * spread * radial_boost;
//                 let s = (1.0 + beat_kick * 0.6) * (0.5 + 0.75 * (0.5 + 0.5 * rz));
//                 (x, y, s)
//             }
//         };

//         let radius = (base_size * scale_factor * 0.45).max(4.0);
//         let col = self.color.value_mapped(idx);
//         (vec2(x, y), radius, col)
//     }

//     fn sync_proxies(&mut self) {
//         if !self.visible {
//             self.proxies.clear();
//             return;
//         }
//         // Sample up to 96 representative instances for the WLED ReceiverGrid
//         let total = self.instance_count.value.max(1) as usize;
//         let sample_count = total.min(96);
//         let step = (total / sample_count.max(1)).max(1);

//         self.proxies.clear();
//         for i in 0..sample_count {
//             let idx = (i * step).min(total - 1);
//             let (pos, radius, color) = self.compute_instance_pos(idx, total);
//             self.proxies.push(SwarmProxyObject { pos, radius, color });
//         }
//     }
// }

// impl AnimatorSettings for BevyShaderSwarmSettings {
//     fn control_ui(&mut self, ui: &mut egui::Ui, modulators: &[Box<dyn Modulator>]) {
//         ui.label("GPU Instanced Pattern:");
//         ui.horizontal_wrapped(|ui| {
//             for pat in SwarmPattern::iter() {
//                 if ui
//                     .radio_value(&mut self.pattern, pat, pat.to_string())
//                     .changed()
//                 {
//                     self.hot_update();
//                 }
//             }
//         });

//         ui.label("WGSL Fragment SDF Shape:");
//         ui.horizontal_wrapped(|ui| {
//             for shape in SwarmSdfShape::iter() {
//                 if ui
//                     .radio_value(&mut self.sdf_shape, shape, shape.to_string())
//                     .changed()
//                 {
//                     self.hot_update();
//                 }
//             }
//         });

//         if self.instance_count.slider_ui(ui) {
//             self.hot_update();
//         }
//         if self.speed.slider_ui(ui, modulators) {
//             self.hot_update();
//         }
//         if self.spread.slider_ui(ui, modulators) {
//             self.hot_update();
//         }
//         if self.particle_size.slider_ui(ui, modulators) {
//             self.hot_update();
//         }
//         if self.z_wave_amp.slider_ui(ui, modulators) {
//             self.hot_update();
//         }
//         if self.twist.slider_ui(ui, modulators) {
//             self.hot_update();
//         }
//         if self.beat_pulse.slider_ui(ui, modulators) {
//             self.hot_update();
//         }
//         if self.sdf_softness.slider_ui(ui, modulators) {
//             self.hot_update();
//         }
//         if self.sdf_shape == SwarmSdfShape::LaserRing
//             && self.ring_thickness.slider_ui(ui, modulators)
//         {
//             self.hot_update();
//         }
//         if self.color.ui(ui, modulators) {
//             self.hot_update();
//         }
//     }

//     fn animation_type(&self) -> AnimationType {
//         AnimationType::BevyShaderSwarm
//     }

//     fn init(&mut self) {
//         self.sync_proxies();
//     }

//     fn set_dimension(&mut self, window_rect: &Rect) {
//         self.dimension = *window_rect;
//     }

//     fn hot_update(&mut self) {
//         self.sync_proxies();
//     }

//     fn draw(&self, draw: &Draw) {
//         if !self.visible {
//             return;
//         }

//         let count = self.instance_count.value.max(1);
//         let col_a = LinearRgba::from(self.color.value_mapped(0)).to_vec4();
//         let col_b = LinearRgba::from(self.color.value_mapped(3)).to_vec4();

//         let uniform = SwarmShaderUniform {
//             time_data: vec4(self.phase, self.beat_pos, self.beat_progress, count as f32),
//             spatial_data: vec4(
//                 self.pattern as u32 as f32,
//                 self.spread.value(),
//                 self.particle_size.value(),
//                 self.z_wave_amp.value(),
//             ),
//             // fx_data: vec4(
//             //     self.twist.value(),
//             //     self.beat_pulse.value(),
//             //     self.sdf_shape as u32 as f32,
//             // ),
//             color_a: col_a,
//             color_b: col_b,
//             viewport_data: vec4(
//                 self.dimension.w() * 0.5,
//                 self.dimension.h() * 0.5,
//                 self.sdf_softness.value(),
//                 self.ring_thickness.value(),
//             ),
//         };

//         let model = SwarmShaderModel {
//             uniform,
//             polygon_mode: PolygonMode::Fill,
//             blend: Some(BlendState {
//                 color: BLEND_ADD,
//                 alpha: BLEND_NORMAL,
//             }),
//         };

//         let shader_draw = draw.shader_model(model);
//         shader_draw
//             .instanced()
//             .primitive(shader_draw.rect().w_h(1.0, 1.0).color(WHITE))
//             .range(0..count);
//     }

//     fn update(&mut self, win_rect: &Rect, timecode: &TimeCode) {
//         self.dimension = *win_rect;
//         self.phase += timecode.get_delta_time() * self.speed.value();
//         self.beat_pos = timecode.get_beats();
//         self.beat_progress = timecode.get_beat_progress();
//         self.sync_proxies();
//     }

//     fn get_objects(&self) -> Vec<&dyn AnimatedObject> {
//         self.proxies
//             .iter()
//             .map(|p| p as &dyn AnimatedObject)
//             .collect()
//     }

//     fn get_objects_mut(&mut self) -> Vec<&mut dyn AnimatedObject> {
//         self.proxies
//             .iter_mut()
//             .map(|p| p as &mut dyn AnimatedObject)
//             .collect()
//     }

//     fn modulated_params_mut(&mut self) -> Vec<&mut ModulatedParam> {
//         let mut params = vec![
//             &mut self.speed,
//             &mut self.spread,
//             &mut self.particle_size,
//             &mut self.z_wave_amp,
//             &mut self.twist,
//             &mut self.beat_pulse,
//             &mut self.sdf_softness,
//             &mut self.ring_thickness,
//         ];
//         params.extend(self.color.modulated_params_mut());
//         params
//     }

//     fn set_visibility(&mut self, state: bool) {
//         self.visible = state;
//         self.hot_update();
//     }

//     fn get_visibility(&self) -> bool {
//         self.visible
//     }

//     fn to_json_value(&self) -> serde_json::Value {
//         serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
//     }
// }

// pub struct SwarmProxyObject {
//     pos: Vec2,
//     radius: f32,
//     color: Srgba,
// }

// impl AnimatedObject for SwarmProxyObject {
//     fn update(&mut self, _win_rect: &Rect, _clock: &TimeCode) {}
//     fn draw(&self, _draw: &Draw) {}
//     fn shape(&self) -> ObjectShape {
//         ObjectShape::Circle(self.pos, self.radius)
//     }
//     fn color(&self) -> Srgba {
//         self.color
//     }
// }
