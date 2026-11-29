//! Nodes that synthesize images without inputs.
#[allow(unused_imports)]
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solid {
    pub color: [f32; 4],
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    pub mode: GradientMode,
    pub start_x: Scalar,
    pub start_y: Scalar,
    pub end_x: Scalar,
    pub end_y: Scalar,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Noise {
    pub seed: u32,
    pub scale: Scalar,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FractalNoise {
    pub seed: u32,
    pub scale: Scalar,
    pub octaves: Scalar,
    pub roughness: Scalar,
    pub evolution: Scalar,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fire {
    pub seed: u32,
    pub x: Scalar,
    pub y: Scalar,
    pub width: Scalar,
    pub height: Scalar,
    pub evolution: Scalar,
    pub intensity: Scalar,
    pub turbulence: Scalar,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Atmosphere {
    pub kind: AtmosphereKind,
    pub seed: u32,
    pub x: Scalar,
    pub y: Scalar,
    pub width: Scalar,
    pub height: Scalar,
    pub evolution: Scalar,
    pub density: Scalar,
    pub detail: Scalar,
    pub lighting: Scalar,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ellipse {
    pub x: Scalar,
    pub y: Scalar,
    pub radius_x: Scalar,
    pub radius_y: Scalar,
    pub feather: Scalar,
    /// Whether the inside is drawn; off leaves only the stroke.
    #[serde(default = "super::outline_defaults::yes")]
    pub fill: bool,
    /// A line along the outline, in pixels (0: none), centred on it, drawn over the fill
    /// in its own colour (straight scene-linear RGB and opacity).
    #[serde(default = "super::outline_defaults::zero")]
    pub stroke_width: Scalar,
    #[serde(default = "super::outline_defaults::white")]
    pub stroke_color: [f32; 4],
    #[serde(default)]
    pub line: vector::LineStyle,
    /// Dashes: `dash` pixels drawn, `gap` pixels left out, slid along by `dash_offset`.
    #[serde(default = "super::outline_defaults::zero")]
    pub dash: Scalar,
    #[serde(default = "super::outline_defaults::zero")]
    pub gap: Scalar,
    #[serde(default = "super::outline_defaults::zero")]
    pub dash_offset: Scalar,
    /// The share of each outline the stroke draws (the fill stays whole): from
    /// `trim_start` to `trim_end`, slid along by `trim_offset`; keyed, it draws on.
    #[serde(default = "super::outline_defaults::zero")]
    pub trim_start: Scalar,
    #[serde(default = "super::outline_defaults::one")]
    pub trim_end: Scalar,
    #[serde(default = "super::outline_defaults::zero")]
    pub trim_offset: Scalar,
}

pub static SOLID: NodeType = NodeType {
    type_id: "solid",
    version: 1,
    label: "Solid",
    description: "Straight scene-linear Rec.709 colour, converted to premultiplied pixels.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[other("color", ParameterKind::Color, "linear RGBA")],
};
pub static GRADIENT: NodeType = NodeType {
    type_id: "gradient",
    version: 1,
    label: "Gradient",
    description: "Opaque grayscale ramp clamped to [0,1]. Linear projects from start to end; radial uses start as center and the endpoint distance as radius. Distances below 0.000001 pixels produce black. Connect Colorize for colors or Channel mask for alpha coverage.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("mode", ParameterKind::GradientMode, "gradient mode"),
        scalar("start_x", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("start_y", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("end_x", "pixels", -1_000_000.0, 1_000_000.0, 640.0),
        scalar("end_y", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
    ],
};
pub static NOISE: NodeType = NodeType {
    type_id: "noise",
    version: 1,
    label: "Noise",
    description: "Deterministic cell noise with a seed.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("seed", ParameterKind::Seed, "integer"),
        scalar("scale", "pixels", 1.0, 8192.0, 18.0),
    ],
};
pub static FRACTAL_NOISE: NodeType = NodeType {
    type_id: "fractal_noise",
    version: 1,
    label: "Fractal noise",
    description: "Opaque grayscale fractal value noise with quintic interpolation. Scale sets the first octave cell size; octaves round to an integer, roughness controls successive amplitude, evolution moves through a continuous third dimension. Deterministic for a seed and parameter values.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("seed", ParameterKind::Seed, "integer"),
        scalar("scale", "pixels", 1.0, 8192.0, 128.0),
        scalar("octaves", "count", 1.0, 8.0, 4.0),
        scalar("roughness", "factor", 0.0, 1.0, 0.5),
        scalar("evolution", "units", -8192.0, 8192.0, 0.0),
    ],
};
pub static FIRE: NodeType = NodeType {
    type_id: "fire",
    version: 1,
    label: "Procedural fire",
    description: "Layered emitting fire volume with rising periodic turbulence and temperature variation. Transparent background; evolution advances upward and repeats every four units. Stateless, not a fluid simulation.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("seed", ParameterKind::Seed, "seed"),
        scalar("x", "pixels", -32768.0, 32768.0, 480.0),
        scalar("y", "pixels", -32768.0, 32768.0, 350.0),
        scalar("width", "pixels", 1.0, 8192.0, 600.0),
        scalar("height", "pixels", 1.0, 8192.0, 240.0),
        scalar("evolution", "cycles", -10000.0, 10000.0, 0.0),
        scalar("intensity", "factor", 0.0, 16.0, 1.0),
        scalar("turbulence", "factor", 0.0, 3.0, 1.0),
    ],
};
pub static ATMOSPHERE: NodeType = NodeType {
    type_id: "atmosphere",
    version: 1,
    label: "Smoke, fog and clouds",
    description: "Layered procedural density with turbulent advection, absorption and directional shading. Transparent smoke plumes, soot, fog layers, drifting banks and clouds. Evolution repeats every four units; deterministic approximation, not fluid simulation.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("kind", ParameterKind::AtmosphereKind, "atmosphere"),
        other("seed", ParameterKind::Seed, "integer"),
        scalar("x", "pixels", -32768.0, 32768.0, 480.0),
        scalar("y", "pixels", -32768.0, 32768.0, 500.0),
        scalar("width", "pixels", 1.0, 8192.0, 700.0),
        scalar("height", "pixels", 1.0, 8192.0, 450.0),
        scalar("evolution", "cycles", -10000.0, 10000.0, 0.0),
        scalar("density", "factor", 0.0, 16.0, 1.0),
        scalar("detail", "factor", 0.1, 4.0, 1.0),
        scalar("lighting", "factor", 0.0, 4.0, 1.0),
    ],
};
/// A rectangle with optionally rounded corners, as coverage.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rectangle {
    /// Its centre.
    pub x: Scalar,
    pub y: Scalar,
    pub width: Scalar,
    pub height: Scalar,
    /// Corner radius, at most half the shorter side.
    pub corner: Scalar,
    pub feather: Scalar,
    /// Its fill: straight scene-linear RGB and opacity. White is plain coverage.
    #[serde(default = "white")]
    pub color: [f32; 4],
    /// Whether the inside is drawn; off leaves only the stroke.
    #[serde(default = "super::outline_defaults::yes")]
    pub fill: bool,
    /// A line along the outline, in pixels (0: none), centred on it, drawn over the fill
    /// in its own colour (straight scene-linear RGB and opacity).
    #[serde(default = "super::outline_defaults::zero")]
    pub stroke_width: Scalar,
    #[serde(default = "super::outline_defaults::white")]
    pub stroke_color: [f32; 4],
    #[serde(default)]
    pub line: vector::LineStyle,
    /// Dashes: `dash` pixels drawn, `gap` pixels left out, slid along by `dash_offset`.
    #[serde(default = "super::outline_defaults::zero")]
    pub dash: Scalar,
    #[serde(default = "super::outline_defaults::zero")]
    pub gap: Scalar,
    #[serde(default = "super::outline_defaults::zero")]
    pub dash_offset: Scalar,
    /// The share of each outline the stroke draws (the fill stays whole): from
    /// `trim_start` to `trim_end`, slid along by `trim_offset`; keyed, it draws on.
    #[serde(default = "super::outline_defaults::zero")]
    pub trim_start: Scalar,
    #[serde(default = "super::outline_defaults::one")]
    pub trim_end: Scalar,
    #[serde(default = "super::outline_defaults::zero")]
    pub trim_offset: Scalar,
}
fn white() -> [f32; 4] {
    [1.0; 4]
}
pub static RECTANGLE: NodeType = NodeType {
    type_id: "rectangle",
    version: 1,
    label: "Rectangle",
    description: "A filled rectangle, centred on x, y: Colour is its fill (white for plain coverage to use as a mask). Corner rounds the corners by that radius in pixels, up to half the shorter side (a pill or a circle). Feather is the width in pixels of the soft edge, centred on the outline, at least 1 pixel. Zero width or height is transparent. Animate width and height for bars, plates and wipes. Fill off leaves only the stroke: a line of Stroke width pixels along the outline, centred on it, drawn over the fill in Stroke colour, with caps, joins and dashes (Dash pixels drawn then Gap left out, slid by Dash offset). Trim start and Trim end draw only that share of the stroke from the top left corner, clockwise, slid round by Trim offset; key them to draw the outline on. The fill stays whole.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        scalar("x", "pixels", -1_000_000.0, 1_000_000.0, 320.0),
        scalar("y", "pixels", -1_000_000.0, 1_000_000.0, 180.0),
        scalar("width", "pixels", 0.0, 16384.0, 300.0),
        scalar("height", "pixels", 0.0, 16384.0, 200.0),
        scalar("corner", "pixels", 0.0, 8192.0, 0.0),
        scalar("feather", "pixels", 0.0, 8192.0, 1.0),
        other("color", ParameterKind::Color, "linear RGBA"),
        // Filled unless turned off, as a shape was before strokes.
        Parameter {
            default: 1.0,
            ..other("fill", ParameterKind::Boolean, "covers the inside")
        },
        scalar("stroke_width", "pixels", 0.0, 4000.0, 0.0),
        Parameter {
            default: 1.0,
            ..other("stroke_color", ParameterKind::Color, "linear RGBA")
        },
        other("line", ParameterKind::LineStyle, "caps and joins"),
        scalar("dash", "pixels", 0.0, 10000.0, 0.0),
        scalar("gap", "pixels", 0.0, 10000.0, 0.0),
        scalar("dash_offset", "pixels", -100000.0, 100000.0, 0.0),
        scalar("trim_start", "share", 0.0, 1.0, 0.0),
        scalar("trim_end", "share", 0.0, 1.0, 1.0),
        scalar("trim_offset", "share", -10.0, 10.0, 0.0),
    ],
};
pub static ELLIPSE: NodeType = NodeType {
    type_id: "ellipse",
    version: 1,
    label: "Ellipse mask",
    description: "White premultiplied ellipse coverage. Feather is the width in pixels of the soft edge, centred on the outline (half inside, half outside), at least 1 pixel; it is measured along the smaller radius, so long thin ellipses soften unevenly. Zero radius is transparent. Fill off leaves only the stroke: a line of Stroke width pixels along the outline, centred on it, drawn over the fill in Stroke colour, with caps, joins and dashes (Dash pixels drawn then Gap left out, slid by Dash offset). Trim start and Trim end draw only that share of the stroke from the top, clockwise, slid round by Trim offset; key them to draw the circle on. The fill stays whole.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        scalar("x", "pixels", -1_000_000.0, 1_000_000.0, 320.0),
        scalar("y", "pixels", -1_000_000.0, 1_000_000.0, 180.0),
        scalar("radius_x", "pixels", 0.0, 8192.0, 100.0),
        scalar("radius_y", "pixels", 0.0, 8192.0, 100.0),
        scalar("feather", "pixels", 0.0, 8192.0, 1.0),
        // Filled unless turned off, as a shape was before strokes.
        Parameter {
            default: 1.0,
            ..other("fill", ParameterKind::Boolean, "covers the inside")
        },
        scalar("stroke_width", "pixels", 0.0, 4000.0, 0.0),
        Parameter {
            default: 1.0,
            ..other("stroke_color", ParameterKind::Color, "linear RGBA")
        },
        other("line", ParameterKind::LineStyle, "caps and joins"),
        scalar("dash", "pixels", 0.0, 10000.0, 0.0),
        scalar("gap", "pixels", 0.0, 10000.0, 0.0),
        scalar("dash_offset", "pixels", -100000.0, 100000.0, 0.0),
        scalar("trim_start", "share", 0.0, 1.0, 0.0),
        scalar("trim_end", "share", 0.0, 1.0, 1.0),
        scalar("trim_offset", "share", -10.0, 10.0, 0.0),
    ],
};

node!(Solid, SOLID, [], {
    fn validate(&self) -> Result<()> {
        if self.color.iter().any(|v| !v.is_finite()) || !(0.0..=1.0).contains(&self.color[3]) {
            return fail("solid needs finite RGB and alpha in [0,1]");
        }
        Ok(())
    }
});
node!(Gradient, GRADIENT, [start_x, start_y, end_x, end_y]);
node!(Noise, NOISE, [scale]);
node!(
    FractalNoise,
    FRACTAL_NOISE,
    [scale, octaves, roughness, evolution]
);
node!(
    Fire,
    FIRE,
    [x, y, width, height, evolution, intensity, turbulence]
);
node!(
    Atmosphere,
    ATMOSPHERE,
    [x, y, width, height, evolution, density, detail, lighting]
);
node!(
    Ellipse,
    ELLIPSE,
    [
        x,
        y,
        radius_x,
        radius_y,
        feather,
        stroke_width,
        dash,
        gap,
        dash_offset,
        trim_start,
        trim_end,
        trim_offset
    ],
    {
        fn validate(&self) -> Result<()> {
            self.line.validate()?;
            vector::validate_stroke_colour(self.stroke_color)
        }
    }
);
node!(
    Rectangle,
    RECTANGLE,
    [
        x,
        y,
        width,
        height,
        corner,
        feather,
        stroke_width,
        dash,
        gap,
        dash_offset,
        trim_start,
        trim_end,
        trim_offset
    ],
    {
        fn validate(&self) -> Result<()> {
            let [r, g, b, a] = self.color;
            if [r, g, b]
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=64.0).contains(v))
                || !(0.0..=1.0).contains(&a)
            {
                return fail("rectangle fill needs RGB within 0..=64 and opacity within 0..=1");
            }
            self.line.validate()?;
            vector::validate_stroke_colour(self.stroke_color)?;
            Ok(())
        }
    }
);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dust {
    pub seed: u32,
    pub evolution: Scalar,
    pub density: Scalar,
    pub size: Scalar,
    pub drift: Scalar,
}
pub static DUST: NodeType = NodeType {
    type_id: "dust",
    version: 1,
    label: "Airborne dust",
    description: "Depth-layered, softly lit airborne dust with coherent drift and depth of field. Animate evolution to move the particles. Stateless; four-second loop.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("seed", ParameterKind::Seed, "seed"),
        scalar("evolution", "seconds", -10000.0, 10000.0, 0.0),
        scalar("density", "factor", 0.0, 1.0, 0.65),
        scalar("size", "pixels", 0.1, 32.0, 1.2),
        scalar("drift", "factor", 0.0, 5.0, 1.0),
    ],
};
node!(Dust, DUST, [evolution, density, size, drift]);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drip {
    pub seed: u32,
    pub evolution: Scalar,
    pub spacing: Scalar,
    pub length: Scalar,
    pub radius: Scalar,
}
pub static DRIP: NodeType = NodeType {
    type_id: "drip",
    version: 1,
    label: "Liquid drips",
    description: "Liquid coverage extends from the lowest opaque edge of each seeded source column. Growing necks pinch off into gravity-driven droplets. Outputs a white alpha mask for material or colour fill; animate evolution. Stateless four-second loop.",
    inputs: &["image"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("seed", ParameterKind::Seed, "seed"),
        scalar("evolution", "seconds", -10000.0, 10000.0, 0.0),
        scalar("spacing", "pixels", 8.0, 1024.0, 48.0),
        scalar("length", "pixels", 0.0, 8192.0, 140.0),
        scalar("radius", "pixels", 1.0, 256.0, 5.0),
    ],
};
node!(Drip, DRIP, [evolution, spacing, length, radius]);

impl Ellipse {
    /// What it draws of its outline besides the fill (see `vector::Outline`).
    pub fn outline(&self) -> vector::Outline<'_> {
        vector::Outline {
            fill: self.fill,
            stroke_width: &self.stroke_width,
            line: self.line,
            dash: &self.dash,
            gap: &self.gap,
            dash_offset: &self.dash_offset,
            trim_start: &self.trim_start,
            trim_end: &self.trim_end,
            trim_offset: &self.trim_offset,
        }
    }
}
impl Rectangle {
    /// What it draws of its outline besides the fill (see `vector::Outline`).
    pub fn outline(&self) -> vector::Outline<'_> {
        vector::Outline {
            fill: self.fill,
            stroke_width: &self.stroke_width,
            line: self.line,
            dash: &self.dash,
            gap: &self.gap,
            dash_offset: &self.dash_offset,
            trim_start: &self.trim_start,
            trim_end: &self.trim_end,
            trim_offset: &self.trim_offset,
        }
    }
}
/// The shapes as the registry starts them, so code that builds one names only what differs.
impl Default for Ellipse {
    fn default() -> Self {
        Self::unstroked(320.0, 180.0, 100.0, 100.0, 1.0)
    }
}
impl Ellipse {
    /// A filled ellipse with no stroke, as an Ellipse was before strokes.
    pub fn unstroked(x: f32, y: f32, radius_x: f32, radius_y: f32, feather: f32) -> Self {
        use super::outline_defaults::{one, white, yes, zero};
        Self {
            x: x.into(),
            y: y.into(),
            radius_x: radius_x.into(),
            radius_y: radius_y.into(),
            feather: feather.into(),
            fill: yes(),
            stroke_width: zero(),
            stroke_color: white(),
            line: vector::LineStyle::default(),
            dash: zero(),
            gap: zero(),
            dash_offset: zero(),
            trim_start: zero(),
            trim_end: one(),
            trim_offset: zero(),
        }
    }
}
impl Default for Rectangle {
    fn default() -> Self {
        use super::outline_defaults::{one, white, yes, zero};
        Self {
            x: 320.0.into(),
            y: 180.0.into(),
            width: 300.0.into(),
            height: 200.0.into(),
            corner: 0.0.into(),
            feather: 1.0.into(),
            color: white(),
            fill: yes(),
            stroke_width: zero(),
            stroke_color: white(),
            line: vector::LineStyle::default(),
            dash: zero(),
            gap: zero(),
            dash_offset: zero(),
            trim_start: zero(),
            trim_end: one(),
            trim_offset: zero(),
        }
    }
}
