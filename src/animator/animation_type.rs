use nannou::prelude::{
    BLEND_ADD, BLEND_DARKEST, BLEND_LIGHTEST, BLEND_NORMAL, BLEND_REVERSE_SUBTRACT, BLEND_SUBTRACT,
    Srgba, wgpu,
};
use serde::{Deserialize, Serialize};
use strum_macros::{Display, EnumIter, EnumString};

#[allow(dead_code)]
#[derive(Debug, PartialEq, Eq)]
// Defines how the animators behave if a Param is changed
pub enum UpdateBehaviour {
    None,
    NeedsReset,
    HotUpdate,
    LoadPreset,
    SavePresets,
}

#[derive(
    Debug, PartialEq, Eq, Clone, Copy, Default, EnumString, Display, EnumIter, Serialize, Deserialize,
)]
pub enum AnimationType {
    #[default]
    #[strum(to_string = "Bouncing Balls")]
    BouncingBalls = 0,
    #[strum(to_string = "Pulse Background")]
    PulseBackground = 1,
    #[strum(to_string = "Scan Line")]
    ScanLine = 2,
    #[strum(to_string = "Wave Lines")]
    WaveLines = 3,
    #[strum(to_string = "Quantum Tunnel")]
    QuantumTunnel = 4,
    #[strum(to_string = "Acid Mirage")]
    AcidMirage = 5,
    #[strum(to_string = "Bevy GPU Swarm")]
    BevyShaderSwarm = 6,
}

/// Bevy GPU pipeline blend modes (`draw.blend(...)`) and matching LED grid compositing.
#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum LayerBlendMode {
    #[default]
    #[strum(to_string = "Normal")]
    Normal,
    #[strum(to_string = "Add (Glow)")]
    Add,
    #[strum(to_string = "Lightest (Max)")]
    Lightest,
    #[strum(to_string = "Subtract")]
    Subtract,
    #[strum(to_string = "Rev Subtract")]
    ReverseSubtract,
    #[strum(to_string = "Darkest (Min)")]
    Darkest,
}

impl LayerBlendMode {
    pub fn to_wgpu(self) -> wgpu::BlendComponent {
        match self {
            Self::Normal => BLEND_NORMAL,
            Self::Add => BLEND_ADD,
            Self::Lightest => BLEND_LIGHTEST,
            Self::Subtract => BLEND_SUBTRACT,
            Self::ReverseSubtract => BLEND_REVERSE_SUBTRACT,
            Self::Darkest => BLEND_DARKEST,
        }
    }

    /// Composites `src` onto `dst` for `ReceiverGrid` physical WLED output.
    pub fn blend_srgba(self, dst: Srgba, src: Srgba, dst_active: bool) -> Srgba {
        if !dst_active {
            return src;
        }
        let a = src.alpha.clamp(0.0, 1.0);
        match self {
            Self::Normal => Srgba::new(
                dst.red * (1.0 - a) + src.red * a,
                dst.green * (1.0 - a) + src.green * a,
                dst.blue * (1.0 - a) + src.blue * a,
                (dst.alpha + a).clamp(0.0, 1.0),
            ),
            Self::Add => Srgba::new(
                dst.red + src.red * a,
                dst.green + src.green * a,
                dst.blue + src.blue * a,
                (dst.alpha + a).clamp(0.0, 1.0),
            ),
            Self::Lightest => Srgba::new(
                dst.red.max(src.red * a),
                dst.green.max(src.green * a),
                dst.blue.max(src.blue * a),
                dst.alpha.max(a),
            ),
            Self::Subtract => Srgba::new(
                (dst.red - src.red * a).max(0.0),
                (dst.green - src.green * a).max(0.0),
                (dst.blue - src.blue * a).max(0.0),
                dst.alpha,
            ),
            Self::ReverseSubtract => Srgba::new(
                (src.red * a - dst.red).max(0.0),
                (src.green * a - dst.green).max(0.0),
                (src.blue * a - dst.blue).max(0.0),
                a,
            ),
            Self::Darkest => Srgba::new(
                dst.red.min(src.red),
                dst.green.min(src.green),
                dst.blue.min(src.blue),
                dst.alpha.max(a),
            ),
        }
    }
}

/// Bevy GPU rasterizer polygon mode (`draw.polygon_mode(...)`).
#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum LayerPolygonMode {
    #[default]
    #[strum(to_string = "Fill")]
    Fill,
    #[strum(to_string = "Wireframe")]
    Wireframe,
    #[strum(to_string = "Points")]
    Points,
}

impl LayerPolygonMode {
    pub fn to_wgpu(self) -> wgpu::PolygonMode {
        match self {
            Self::Fill => wgpu::PolygonMode::Fill,
            Self::Wireframe => wgpu::PolygonMode::Line,
            Self::Points => wgpu::PolygonMode::Point,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum ScanLineModes {
    #[default]
    #[strum(to_string = "Ping Pong")]
    PingPong,
    #[strum(to_string = "Wrap Around")]
    WrapAround,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum PulseModes {
    #[default]
    #[strum(to_string = "Smooth")]
    Smooth,
    #[strum(to_string = "Elastic")]
    Elastic,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum PulseShape {
    #[default]
    #[strum(to_string = "Square")]
    Square,
    #[strum(to_string = "Circle")]
    Circle,
    #[strum(to_string = "Diamond")]
    Diamond,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum MirageMode {
    #[default]
    #[strum(to_string = "Kundalini")]
    Kundalini,
    #[strum(to_string = "Vortex")]
    HypnoVortex,
    #[strum(to_string = "Attractor Web")]
    AttractorWeb,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum SwarmPattern {
    #[default]
    #[strum(to_string = "Phyllotaxis Galaxy")]
    PhyllotaxisGalaxy = 0,
    #[strum(to_string = "3D Cyber Lattice")]
    CyberLattice = 1,
    #[strum(to_string = "Attractor Vortex")]
    AttractorVortex = 2,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize, Default, Display, EnumIter)]
pub enum SwarmSdfShape {
    #[default]
    #[strum(to_string = "Plasma Orb")]
    PlasmaOrb = 0,
    #[strum(to_string = "Laser Ring")]
    LaserRing = 1,
    #[strum(to_string = "Cyber Star")]
    CyberStar = 2,
}
