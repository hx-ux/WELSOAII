#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::view,
}

struct SwarmShaderUniform {
    // x: time_secs, y: beat_pos, z: beat_progress, w: instance_count
    time_data: vec4<f32>,
    // x: pattern_mode, y: spread_radius, z: particle_size, w: z_wave_amp
    spatial_data: vec4<f32>,
    // x: twist, y: beat_pulse, z: sdf_shape_mode, w: emissive_boost
    fx_data: vec4<f32>,
    // Primary & secondary linear RGBA colors
    color_a: vec4<f32>,
    color_b: vec4<f32>,
    // x: win_half_w, y: win_half_h, z: sdf_softness, w: ring_thickness
    viewport_data: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> swarm: SwarmShaderUniform;

const TAU: f32 = 6.28318530718;
const GOLDEN_ANGLE: f32 = 2.39996322973;

fn hash11(p: f32) -> f32 {
    var x = fract(p * 0.1031);
    x *= x + 33.33;
    x *= x + x;
    return fract(x);
}

fn cosine_palette(t: f32, a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let phase = 0.5 + 0.5 * cos(TAU * (t + vec3<f32>(0.0, 0.33, 0.67)));
    return mix(a, b, fract(t)) * (0.65 + 0.55 * phase);
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;

    let idx = f32(vertex.instance_index);
    let total = max(swarm.time_data.w, 1.0);
    let norm = idx / total;

    let t = swarm.time_data.x;
    let beats = swarm.time_data.y;
    let beat_prog = swarm.time_data.z;

    let mode = u32(swarm.spatial_data.x + 0.5);
    let spread = swarm.spatial_data.y;
    let base_size = swarm.spatial_data.z;
    let z_amp = swarm.spatial_data.w;

    let twist = swarm.fx_data.x;
    let beat_pulse = swarm.fx_data.y;

    let half_w = swarm.viewport_data.x;
    let half_h = swarm.viewport_data.y;

    let beat_kick = pow(1.0 - beat_prog, 2.0) * beat_pulse;

    var center = vec3<f32>(0.0, 0.0, 0.0);
    var scale_factor = 1.0 + beat_kick * 0.6;
    var rot_angle = t + idx * 0.15;

    if (mode == 0u) {
        // Mode 0: Phyllotaxis Golden-Spiral Galaxy + radial shockwave
        let r_frac = sqrt(norm);
        let theta = idx * GOLDEN_ANGLE + t * (0.4 + (1.0 - r_frac) * twist);
        let shockwave = sin(r_frac * 12.0 - beats * TAU * 0.5) * beat_pulse * 0.18;
        let radius = (r_frac + shockwave) * min(half_w, half_h) * spread * (1.0 + beat_kick * 0.15);
        center.x = cos(theta) * radius;
        center.y = sin(theta) * radius;
        center.z = sin(r_frac * TAU * 2.0 - t * 2.0) * z_amp;
        scale_factor *= (0.45 + 0.85 * (1.0 - r_frac * 0.5)) * (1.0 + max(shockwave, 0.0) * 1.5);
        rot_angle = theta;
    } else if (mode == 1u) {
        // Mode 1: 3D Cyber Wave Lattice
        let cols = max(floor(sqrt(total * (half_w / max(half_h, 1.0)))), 1.0);
        let rows = max(ceil(total / cols), 1.0);
        let col = idx % cols;
        let row = floor(idx / cols);
        let u = (col + 0.5) / cols * 2.0 - 1.0;
        let v = (row + 0.5) / rows * 2.0 - 1.0;

        let dist = length(vec2<f32>(u, v));
        let wave = sin(dist * 6.0 * max(abs(twist), 0.25) - t * 3.0)
                 + cos(u * 4.0 + t * 1.7) * sin(v * 4.0 - t * 1.3) * 0.5;

        center.x = u * half_w * spread + sin(v * 3.14159 + t) * beat_kick * 25.0;
        center.y = v * half_h * spread + wave * 28.0 * (0.5 + beat_pulse * 0.5);
        center.z = wave * z_amp;
        scale_factor *= 0.65 + 0.55 * (0.5 + 0.5 * wave);
        rot_angle = wave * 1.57 + t;
    } else {
        // Mode 2: Harmonic Strange Attractor Vortex Ribbon
        let strand = idx % 5.0;
        let strand_phase = strand * (TAU / 5.0);
        let s = norm * TAU * (2.0 + abs(twist));
        let orbit_t = t * 0.85 + s;

        let rx = sin(orbit_t + strand_phase) * cos(orbit_t * 0.5 - t * 0.3);
        let ry = cos(orbit_t - strand_phase) * sin(orbit_t * 0.7 + t * 0.4);
        let rz = sin(orbit_t * 1.618 + strand_phase);

        let radial_boost = (0.75 + 0.25 * rz) * (1.0 + beat_kick * 0.22);
        center.x = rx * half_w * spread * radial_boost;
        center.y = ry * half_h * spread * radial_boost;
        center.z = rz * z_amp;
        scale_factor *= 0.5 + 0.75 * (0.5 + 0.5 * rz);
        rot_angle = orbit_t;
    }

    let c = cos(rot_angle);
    let s_rot = sin(rot_angle);
    let local_xy = vertex.position.xy * base_size * scale_factor;
    let rotated_xy = vec2<f32>(
        local_xy.x * c - local_xy.y * s_rot,
        local_xy.x * s_rot + local_xy.y * c
    );

    let world_from_local = mesh_functions::get_world_from_local(0u);
    let local_pos = vec4<f32>(center.x + rotated_xy.x, center.y + rotated_xy.y, 0.0, 1.0);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, local_pos);
    out.position = view.clip_from_world * vec4<f32>(out.world_position.xyz, 1.0);

#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif

#ifdef VERTEX_NORMALS
    out.world_normal = vec3<f32>(0.0, 0.0, 1.0);
#endif

#ifdef VERTEX_COLORS
    let color_phase = fract(norm * 2.0 + beats * 0.12 + hash11(idx) * 0.15);
    let rgb = cosine_palette(color_phase, swarm.color_a.rgb, swarm.color_b.rgb) * swarm.fx_data.w;
    let alpha = mix(swarm.color_a.a, swarm.color_b.a, color_phase);
    out.color = vec4<f32>(rgb, alpha);
#endif

    return out;
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    var uv = vec2<f32>(0.0, 0.0);
#ifdef VERTEX_UVS_A
    uv = mesh.uv * 2.0 - vec2<f32>(1.0, 1.0);
#endif

    let r = length(uv);
    let shape_mode = u32(swarm.fx_data.z + 0.5);
    let softness = clamp(swarm.viewport_data.z, 0.05, 1.0);
    let ring_w = clamp(swarm.viewport_data.w, 0.05, 0.6);

    var mask = 0.0;
    var core_glow = 0.0;

    if (shape_mode == 0u) {
        // Glowing Plasma Orb SDF
        mask = smoothstep(1.0, 1.0 - softness, r);
        core_glow = exp(-r * r * 4.5) * 0.85;
    } else if (shape_mode == 1u) {
        // Neon Laser Ring SDF
        let ring_dist = abs(r - (0.68 - ring_w * 0.5));
        mask = smoothstep(ring_w, ring_w * (1.0 - softness * 0.85), ring_dist);
        core_glow = exp(-ring_dist * 10.0) * 0.5;
    } else {
        // 4-Point Cyber Star / Diamond Flare SDF
        let p = abs(uv);
        let star_d = (p.x + p.y) * 0.72 + pow(p.x * p.y, 0.45) * 0.85;
        mask = smoothstep(1.0, 1.0 - softness, star_d);
        core_glow = exp(-star_d * 4.0) * 0.9;
    }

    if (mask <= 0.002) {
        discard;
    }

    var base_col = swarm.color_a;
#ifdef VERTEX_COLORS
    base_col = mesh.color;
#endif

    let hdr_rgb = base_col.rgb * (mask + core_glow);
    return vec4<f32>(hdr_rgb, base_col.a * mask);
}
