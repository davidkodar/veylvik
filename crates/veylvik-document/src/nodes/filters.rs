//! Spatial filters and transforms of one image.
#[allow(unused_imports)]
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, integer, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

/// How Blur spreads each pixel over its radius.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlurFilter {
    /// Equal weights: fastest, but bright points become squares.
    #[default]
    Box,
    /// Gaussian falloff (sigma = radius / 3): smooth and round, like a soft lens.
    Gaussian,
}
impl BlurFilter {
    pub const ALL: [Self; 2] = [Self::Box, Self::Gaussian];
    pub fn label(self) -> &'static str {
        match self {
            Self::Box => "Box",
            Self::Gaussian => "Gaussian",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blur {
    pub radius: Scalar,
    /// Projects saved before the filter existed are box blurs.
    #[serde(default)]
    pub filter: BlurFilter,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LensBlur {
    pub radius: Scalar,
    pub highlights: Scalar,
    pub threshold: Scalar,
    /// The in-focus depth when a depth pass is connected (in the pass's units).
    #[serde(default = "default_focus")]
    pub focus: Scalar,
}
fn default_focus() -> Scalar {
    10.0.into()
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Morphology {
    pub radius: Scalar,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Displace {
    pub x: Scalar,
    pub y: Scalar,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transform {
    pub x: Scalar,
    pub y: Scalar,
}
/// Copies of the image laid out in a grid, each over the one before.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repeat {
    pub columns: Scalar,
    pub rows: Scalar,
    /// Pixels from one copy to the next, across and down.
    pub step_x: Scalar,
    pub step_y: Scalar,
    /// How much each further copy fades (0 keeps them all alike).
    pub fade: Scalar,
    /// How the copies are laid out: a grid, one step on from the last, or along a path.
    #[serde(default)]
    pub mode: RepeatMode,
    /// Copies in the Steps and Path modes (whole, 1 to 256).
    #[serde(default = "six")]
    pub count: Scalar,
    /// Steps: each copy turned this many degrees further, and sized this much again,
    /// about the anchor (a turn of 360 / count makes a ring).
    #[serde(default = "super::outline_defaults::zero")]
    pub turn: Scalar,
    #[serde(default = "super::outline_defaults::one")]
    pub grow: Scalar,
    /// The image's point each step turns about, and the point a Path copy puts on the path.
    #[serde(default = "super::outline_defaults::zero")]
    pub anchor_x: Scalar,
    #[serde(default = "super::outline_defaults::zero")]
    pub anchor_y: Scalar,
    /// Path: the share of the path the copies spread over, and how far they are slid
    /// along it (keyed, they march).
    #[serde(default = "super::outline_defaults::one")]
    pub spread: Scalar,
    #[serde(default = "super::outline_defaults::zero")]
    pub slide: Scalar,
    /// Path: each copy turned to the path's direction where it sits.
    #[serde(default)]
    pub orient: bool,
}
fn six() -> Scalar {
    Scalar::from(6.0)
}
/// How a Repeat node lays out its copies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    /// Columns and rows, each copy a step across and down.
    #[default]
    Grid,
    /// Each copy one step on from the last: moved by the step, turned and sized about the
    /// anchor (a ring, a spiral, a fan).
    Steps,
    /// Spread along the drawn path on the path input.
    Path,
}
choices!(RepeatMode { Grid, Steps, Path });
impl RepeatMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grid",
            Self::Steps => "Steps (ring, spiral)",
            Self::Path => "Along a path",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Affine {
    pub x: Scalar,
    pub y: Scalar,
    pub scale_x: Scalar,
    pub scale_y: Scalar,
    pub rotation: Scalar,
    pub pivot_x: Scalar,
    pub pivot_y: Scalar,
    /// With a Path or Shapes node on the `path` input: where along it the pivot is
    /// carried, as a share of its length from its first point (keyed, the layer travels;
    /// round and round on a closed outline). x and y then offset it from that point.
    #[serde(default = "super::outline_defaults::zero")]
    pub along: Scalar,
    /// Turned to the path's direction there (added to the rotation).
    #[serde(default)]
    pub turn: bool,
}

pub static BLUR: NodeType = NodeType {
    type_id: "blur",
    version: 1,
    label: "Blur",
    description: "Blur within radius pixels (rounded to an integer); transparent borders. Filter box averages equally (fast; bright points turn square), gaussian falls off smoothly (sigma = radius / 3) for a round, lens-like softness.",
    inputs: &["image"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        scalar("radius", "pixels", 0.0, 256.0, 4.0),
        other("filter", ParameterKind::BlurFilter, ""),
    ],
};
pub static LENS_BLUR: NodeType = NodeType {
    type_id: "lens_blur",
    version: 1,
    label: "Lens blur",
    description: "Out-of-focus lens blur: every pixel spreads evenly over a disc of radius pixels, so lights become round bokeh, even single-pixel ones (large discs are prefiltered to the sample spacing). Highlights boosts colour brighter than threshold (scene-linear luminance) by 1 + highlights x (luminance - threshold) before blurring, so lights bloom into bright discs instead of fading. Premultiplied colour and alpha blur together; transparent borders. Animate radius for a rack focus. With the optional depth input (a depth pass, such as a Blender Depth layer, read from its red channel), each pixel's disc is radius x |1 - focus / depth| capped at radius, so pixels at the focus depth stay sharp and the far background gets the full radius; a pixel gathers within its own disc, and nearer pixels only mix in when their own disc reaches it, so sharp foreground does not smear into the blurred background (blurred foreground edges stay within their silhouette). Depth 0 or below counts as infinitely far.",
    inputs: &["image", "depth"],
    optional: &["depth"],
    output: PortKind::Image,
    parameters: &[
        scalar("radius", "pixels", 0.0, 128.0, 12.0),
        scalar("highlights", "gain", 0.0, 16.0, 2.0),
        scalar("threshold", "luminance", 0.0, 64.0, 0.8),
        scalar("focus", "depth units", 0.0, 1.0e6, 10.0),
    ],
};
pub static MORPHOLOGY: NodeType = NodeType {
    type_id: "morphology",
    version: 1,
    label: "Grow/shrink mask",
    description: "Expand alpha with a positive radius (dilation), contract with a negative radius (erosion). Uses a square neighborhood and transparent borders. Radius rounds to the nearest integer, half away from zero. Outputs a white premultiplied mask, including at radius zero; source RGB is ignored.",
    inputs: &["image"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[scalar("radius", "pixels", -256.0, 256.0, 2.0)],
};
pub static DISPLACE: NodeType = NodeType {
    type_id: "displace",
    version: 1,
    label: "Displace",
    description: "Map red/green displace image horizontally/vertically. Straight map 0.5 is neutral, 0/1 give negative/positive strength; map alpha attenuates displacement. Map channels clamp to [0,1] before alpha weighting. Bilinear premultiplied sampling with transparent borders.",
    inputs: &["image", "map"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        scalar("x", "pixels", -8192.0, 8192.0, 20.0),
        scalar("y", "pixels", -8192.0, 8192.0, 20.0),
    ],
};
pub static TRANSFORM: NodeType = NodeType {
    type_id: "transform",
    version: 1,
    label: "Transform",
    description: "Bilinear translation with transparent borders.",
    inputs: &["image"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        scalar("x", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("y", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
    ],
};
pub static REPEAT: NodeType = NodeType {
    type_id: "repeat",
    version: 1,
    label: "Repeat",
    description: "Copies of the image, later ones lying over earlier ones; Fade makes each further copy that much fainter (0.1 leaves the tenth at about a third). Mode grid: Columns across and Rows down (whole numbers, up to 32 each and 256 copies in all), each Step pixels from the one before, the first where the image is. Mode steps: Count copies (up to 256), each one step on from the last: turned Turn degrees further and sized Grow times again about the image's Anchor point, then moved by the Step (a Turn of 360 / Count makes a ring; with a Step, a spiral). Mode path: Count copies spread along the Path or Shapes node (its first shape) on the optional path input, over Spread of its length and slid along by Slide (key it and they march), each with its Anchor point on the path and, with Orient, turned to the path's direction. The path is read as motion only. One copy is the image itself.",
    inputs: &["image", "path"],
    optional: &["path"],
    output: PortKind::Image,
    parameters: &[
        scalar("columns", "count", 1.0, 32.0, 4.0),
        scalar("rows", "count", 1.0, 32.0, 1.0),
        scalar("step_x", "pixels", -8192.0, 8192.0, 200.0),
        scalar("step_y", "pixels", -8192.0, 8192.0, 200.0),
        scalar("fade", "amount", 0.0, 1.0, 0.0),
        other("mode", ParameterKind::RepeatMode, "layout"),
        scalar("count", "count", 1.0, 256.0, 6.0),
        scalar("turn", "degrees", -36000.0, 36000.0, 60.0),
        scalar("grow", "factor", 0.01, 100.0, 1.0),
        scalar("anchor_x", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("anchor_y", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("spread", "share", -100.0, 100.0, 1.0),
        scalar("slide", "share", -1000.0, 1000.0, 0.0),
        other("orient", ParameterKind::Boolean, "turn with the path"),
    ],
};
pub static AFFINE: NodeType = NodeType {
    type_id: "affine",
    version: 1,
    label: "Affine transform",
    description: "Scale around a pixel-space pivot, rotate clockwise, then translate; bilinear sampling and transparent borders. Scale magnitude below 0.000001 produces transparent output. Connect a Path or Shapes node (its first shape) to the optional path input and the pivot travels along it: Along is the share of its length from its first point (key it from 0 to 1 to travel the whole way; a closed outline goes round and round), x and y offset it from there, and Turn with path turns the layer to the path's direction. Connect another Affine transform to the optional parent input and this one moves with it: its own transform first, then the parent's (and that one's parent's). Path and parent are read as motion only; their pictures are not made.",
    inputs: &["image", "path", "parent"],
    optional: &["path", "parent"],
    output: PortKind::Image,
    parameters: &[
        scalar("x", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("y", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("scale_x", "factor", -1000.0, 1000.0, 1.0),
        scalar("scale_y", "factor", -1000.0, 1000.0, 1.0),
        scalar(
            "rotation",
            "degrees clockwise",
            -1_000_000.0,
            1_000_000.0,
            0.0,
        ),
        scalar("pivot_x", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("pivot_y", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("along", "share", -1000.0, 1000.0, 0.0),
        other("turn", ParameterKind::Boolean, "turn with the path"),
    ],
};

node!(Blur, BLUR, [radius]);
node!(LensBlur, LENS_BLUR, [radius, highlights, threshold, focus]);
node!(Morphology, MORPHOLOGY, [radius]);
node!(Displace, DISPLACE, [x, y]);
node!(Transform, TRANSFORM, [x, y]);
node!(
    Repeat,
    REPEAT,
    [
        columns, rows, step_x, step_y, fade, count, turn, grow, anchor_x, anchor_y, spread, slide
    ]
);
node!(
    Affine,
    AFFINE,
    [x, y, scale_x, scale_y, rotation, pivot_x, pivot_y, along]
);

/// Flat receiving-plane shadow. Lighting is resolved from the lighting input branch.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    #[serde(default)]
    pub follow_lighting: bool,
    pub distance: Scalar,
    pub softness: Scalar,
    pub strength: Scalar,
    pub x: Scalar,
    pub y: Scalar,
    /// Zero selects all enabled area lights; 1–8 selects a particular emitter.
    pub light: Scalar,
}
/// Occlusion where a layer meets the surface behind it: darkest and tightest at the
/// layer's edge, fading softly within its reach, leaning away from the light.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactShadow {
    pub reach: Scalar,
    pub strength: Scalar,
    pub lean: Scalar,
    pub angle: Scalar,
}
pub static CONTACT_SHADOW: NodeType = NodeType {
    type_id: "contact_shadow",
    version: 1,
    label: "Contact shadow",
    description: "Ambient occlusion where a layer meets the surface behind it, so it sits on that surface: dense and sharp right at the layer's edge, fading softly over Reach pixels, and shifted Lean pixels away from the light. With a material on the optional Lighting input it leans away from that material's lights; otherwise towards Angle (degrees, 90 = down). Outputs black premultiplied occlusion only; merge it behind the layer, together with or instead of a cast Shadow.",
    inputs: &["image", "lighting"],
    optional: &["lighting"],
    output: PortKind::Image,
    parameters: &[
        scalar("reach", "pixels", 0., 256., 16.),
        scalar("strength", "factor", 0., 1., 0.7),
        scalar("lean", "pixels", 0., 512., 3.),
        scalar("angle", "degrees", -3600., 3600., 90.),
    ],
};
pub static SHADOW: NodeType = NodeType {
    type_id: "shadow",
    version: 1,
    label: "Shadow",
    description: "Black premultiplied shadow on a flat receiving plane. Manual offset or area-light projection from the nearest material in the lighting input. Environment reflections do not cast directional shadows. The Lighting input is optional: without it the manual offset is used. Outputs shadow only; merge behind the original image.",
    inputs: &["image", "lighting"],
    optional: &["lighting"],
    output: PortKind::Image,
    parameters: &[
        other("follow_lighting", ParameterKind::Boolean, "lighting"),
        scalar("distance", "pixels", 0., 2000., 20.),
        scalar("softness", "pixels", 0., 256., 8.),
        scalar("strength", "factor", 0., 1., 0.65),
        scalar("x", "pixels", -8192., 8192., 8.),
        scalar("y", "pixels", -8192., 8192., 12.),
        scalar("light", "light index (0 = all)", 0., 8., 0.),
    ],
};
node!(Shadow, SHADOW, [distance, softness, strength, x, y, light]);
node!(
    ContactShadow,
    CONTACT_SHADOW,
    [reach, strength, lean, angle]
);

/// Grain like a plate's, added to a clean image such as 3D rendered over footage.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchGrain {
    pub amount: Scalar,
    pub size: Scalar,
    pub shadows: Scalar,
    pub midtones: Scalar,
    pub highlights: Scalar,
    pub red: Scalar,
    pub blue: Scalar,
    pub colour: Scalar,
}
pub static MATCH_GRAIN: NodeType = NodeType {
    type_id: "match_grain",
    version: 1,
    label: "Match grain",
    description: "Adds fresh grain every frame to a clean image, such as 3D rendered over footage, so it matches the plate. Shadows, Midtones and Highlights are the grain's strength (standard deviation, linear light) at luminance 0.02, 0.18 and 0.9, blended between; Red and Blue scale it against green; Colour is how much the channels move together (0 independent, 1 grey grain); Size is the grain's blur radius in pixels. Studio's Measure from plate fills them from the optional Plate input, which is otherwise unused. Amount scales the result (1 = matched); grain follows alpha, so edges blend.",
    inputs: &["image", "plate"],
    optional: &["plate"],
    output: PortKind::Image,
    parameters: &[
        scalar("amount", "factor", 0.0, 4.0, 1.0),
        scalar("size", "pixels", 0.0, 9.0, 2.0),
        scalar("shadows", "std", 0.0, 0.5, 0.012),
        scalar("midtones", "std", 0.0, 0.5, 0.008),
        scalar("highlights", "std", 0.0, 0.5, 0.006),
        scalar("red", "factor", 0.0, 4.0, 1.0),
        scalar("blue", "factor", 0.0, 4.0, 1.2),
        scalar("colour", "factor", 0.0, 1.0, 0.35),
    ],
};
node!(
    MatchGrain,
    MATCH_GRAIN,
    [
        amount, size, shadows, midtones, highlights, red, blue, colour
    ]
);

/// A lens's radial distortion removed from or put back on an image, so work done in a
/// straight (ideal) frame lines up with footage shot through a real lens.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LensDistortion {
    /// Put the lens's distortion on (for 3D or graphics made in the ideal frame);
    /// otherwise take it off (to straighten footage).
    #[serde(default)]
    pub redistort: bool,
    pub k1: Scalar,
    pub k2: Scalar,
    /// Enlarge the picture just enough that the bend leaves no empty rim. Off keeps
    /// every pixel exactly where the lens puts it, as matching footage needs.
    #[serde(default)]
    pub fill: bool,
}
impl LensDistortion {
    /// The share of the frame's size the picture is read from (1 or less) so that
    /// no output pixel reads outside a `width` x `height` source: the largest zoom-out
    /// for which every point on the frame's edge still samples inside it.
    pub fn fill_zoom(k1: f32, k2: f32, redistort: bool, width: u32, height: u32) -> f32 {
        let (w, h) = (f64::from(width), f64::from(height));
        let radius = 0.5 * w.hypot(h);
        let nearest = 0.5 * w.min(h) / radius;
        let (k1, k2) = (f64::from(k1), f64::from(k2));
        let factor = |r: f64| 1.0 + k1 * r * r + k2 * r.powi(4);
        let slope = |r: f64| 1.0 + 3.0 * k1 * r * r + 5.0 * k2 * r.powi(4);
        // How far from the centre, relative to itself, a point at radius r reads.
        let reads = |r: f64| -> Option<f64> {
            if !redistort {
                return (slope(r) > 0.0).then(|| factor(r));
            }
            let mut ideal = r;
            for _ in 0..24 {
                let s = slope(ideal);
                if s <= 0.0 {
                    return None;
                }
                ideal -= (ideal * factor(ideal) - r) / s;
            }
            (ideal >= 0.0 && (ideal * factor(ideal) - r).abs() < 1e-6).then(|| ideal / r)
        };
        // Along the frame's edge the radius runs from the nearest side to the corner.
        let fits = |zoom: f64| {
            (0..=32).all(|i| {
                let r = nearest + (1.0 - nearest) * f64::from(i) / 32.0;
                reads(zoom * r).is_some_and(|scale| zoom * scale <= 1.0)
            })
        };
        if fits(1.0) {
            return 1.0;
        }
        let (mut low, mut high) = (0.05, 1.0);
        for _ in 0..32 {
            let middle = 0.5 * (low + high);
            if fits(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        low as f32
    }
}
pub static LENS_DISTORTION: NodeType = NodeType {
    type_id: "lens_distortion",
    version: 1,
    label: "Lens distortion",
    description: "Radial lens distortion (Brown-Conrady k1, k2) about the frame centre, with radii normalised by half the frame diagonal: a point at ideal radius r is seen at r (1 + k1 r^2 + k2 r^4). Negative k1 is barrel distortion (wide lenses), positive is pincushion. Off (default) removes the distortion, straightening the footage; Redistort puts it on, so 3D or graphics made in the ideal frame bend like the footage. The camera solve measures k1 and k2 and adds a Redistort node after Render scene. Bilinear premultiplied sampling; areas with no source pixels, or beyond where the lens folds over, are transparent. Fill enlarges the picture about the centre just enough that no such empty rim shows, for a lens look on a finished picture; leave it off where pixels must stay exactly in place, as when matching solved footage.",
    inputs: &["image"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("redistort", ParameterKind::Boolean, "put the distortion on"),
        scalar("k1", "factor", -1.0, 1.0, 0.0),
        scalar("k2", "factor", -1.0, 1.0, 0.0),
        other("fill", ParameterKind::Boolean, "fill the frame"),
    ],
};
node!(LensDistortion, LENS_DISTORTION, [k1, k2]);

/// A blur along lines through a point, as a fast move towards it or a zoom makes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoomBlur {
    pub amount: Scalar,
    pub x: Scalar,
    pub y: Scalar,
}
pub static ZOOM_BLUR: NodeType = NodeType {
    type_id: "zoom_blur",
    version: 1,
    label: "Zoom blur",
    description: "Smears the picture along lines through a point, more the farther from it: the streaking of a fast move towards that point, or of a zoom during the exposure. Amount (0 to 1) is the share of each pixel's distance from the point that it is smeared over, towards the point; x and y (pixels) place the point, the frame's middle for a move straight ahead. Thirty-two samples a pixel, premultiplied, so alpha smears with the colour. Key Amount to speed up and slow down.",
    inputs: &["image"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        scalar("amount", "factor", 0.0, 1.0, 0.15),
        scalar("x", "pixels", -1.0e6, 1.0e6, 960.0),
        scalar("y", "pixels", -1.0e6, 1.0e6, 540.0),
    ],
};
node!(ZoomBlur, ZOOM_BLUR, [amount, x, y]);

/// Rays from bright light, as a telescope's mirror supports spread a star's light.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiffractionSpikes {
    /// How many rays: 4 as Hubble's, 6 as JWST's, up to 16.
    pub points: u32,
    pub angle: Scalar,
    pub length: Scalar,
    pub intensity: Scalar,
    pub threshold: Scalar,
    pub fringe: Scalar,
    pub secondary: Scalar,
}
pub static DIFFRACTION_SPIKES: NodeType = NodeType {
    type_id: "diffraction_spikes",
    version: 1,
    label: "Diffraction spikes",
    description: "Rays from bright light, as the struts holding a telescope's mirror spread a star's light: points (2 to 16) rays evenly round, turned by angle (degrees; 0 points the first ray right). Light above threshold (scene-linear, 1 = white) is spread along each ray over length pixels, fading out; intensity scales them. Fringe (0 to 1) shifts each ray from bluish near the light to reddish far out, as a lens's dispersion does. Secondary (0 to 1) adds a fainter pair across the first ray, as JWST's support strut does. 4 points at 45 degrees looks like Hubble; 6 points at 30 degrees with secondary 0.5 like JWST. The light is added; alpha is kept. Each bright 2 x 2 block draws its own rays, so the cost follows how much of the frame is above threshold: keep threshold above the ordinary picture.",
    inputs: &["image"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        integer("points", "rays", 2, 16, 6),
        scalar("angle", "degrees", -360.0, 360.0, 30.0),
        scalar("length", "pixels", 0.0, 2048.0, 160.0),
        scalar("intensity", "factor", 0.0, 64.0, 1.0),
        scalar("threshold", "factor", 0.0, 1000.0, 1.0),
        scalar("fringe", "factor", 0.0, 1.0, 0.3),
        scalar("secondary", "factor", 0.0, 1.0, 0.0),
    ],
};
node!(
    DiffractionSpikes,
    DIFFRACTION_SPIKES,
    [angle, length, intensity, threshold, fringe, secondary]
);

/// The background's light wrapping round a foreground's edges, as it does in a lens.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightWrap {
    pub radius: Scalar,
    pub amount: Scalar,
}
pub static LIGHT_WRAP: NodeType = NodeType {
    type_id: "light_wrap",
    version: 1,
    label: "Light wrap",
    description: "Lets the background's light spill onto the edges of a foreground, so 3D or a keyed subject sits in the shot instead of looking pasted on. The background is blurred by radius pixels and added to the foreground just inside its edges, where the foreground's own blurred alpha falls away, times amount; a bright sky or sun behind an object softens and brightens its rim, a dark background does nothing. Alpha is unchanged and nothing is added outside the foreground: merge the result over the same background afterwards.",
    inputs: &["image", "background"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        scalar("radius", "pixels", 1.0, 256.0, 24.0),
        scalar("amount", "factor", 0.0, 4.0, 0.6),
    ],
};
node!(LightWrap, LIGHT_WRAP, [radius, amount]);

/// Glow from the brightest light in an image, as a lens and the air around it make.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bloom {
    pub threshold: Scalar,
    pub knee: Scalar,
    pub intensity: Scalar,
    pub radius: Scalar,
    /// Horizontal lens streaks through the brightest light (0 is none).
    #[serde(default = "no_streak")]
    pub streak: Scalar,
    pub tint: [f32; 4],
}
fn no_streak() -> Scalar {
    0.0.into()
}
pub static BLOOM: NodeType = NodeType {
    type_id: "bloom",
    version: 1,
    label: "Bloom",
    description: "Light brighter than threshold (scene-linear luminance) spreads as soft glow over its surroundings, in its own colour times tint. The part above the threshold (knee softens where it starts, as a share of the threshold) is blurred with a wide gaussian of radius pixels and a tight one of a fifth of it, and 0.55 x wide + 0.45 x tight, times intensity, is added to the image, so lights keep a hot core with a long falloff. Streak adds a horizontal lens streak through the brightest light: the bright part blurred sideways only, over radius pixels, times streak and intensity. Alpha is unchanged: the glow is added light and shows over whatever the image is merged onto; put Bloom after the merge to light the background too. Works on HDR values, so highlights far above 1 glow most.",
    inputs: &["image"],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        scalar("threshold", "luminance", 0.0, 64.0, 1.0),
        scalar("knee", "factor", 0.0, 1.0, 0.5),
        scalar("intensity", "factor", 0.0, 16.0, 0.8),
        scalar("radius", "pixels", 1.0, 256.0, 80.0),
        scalar("streak", "factor", 0.0, 8.0, 0.0),
        Parameter {
            default: 1.0,
            ..other("tint", ParameterKind::Color, "linear RGBA")
        },
    ],
};
node!(
    Bloom,
    BLOOM,
    [threshold, knee, intensity, radius, streak],
    {
        fn validate(&self) -> Result<()> {
            if self
                .tint
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=64.0).contains(v))
            {
                return fail("Bloom tint needs values in 0..=64");
            }
            Ok(())
        }
    }
);
/// No change: the image where it is, following nothing.
impl Default for Affine {
    fn default() -> Self {
        use super::outline_defaults::{one, zero};
        Self {
            x: zero(),
            y: zero(),
            scale_x: one(),
            scale_y: one(),
            rotation: zero(),
            pivot_x: zero(),
            pivot_y: zero(),
            along: zero(),
            turn: false,
        }
    }
}
/// Four copies in a row, as the registry starts it.
impl Default for Repeat {
    fn default() -> Self {
        use super::outline_defaults::{one, zero};
        Self {
            columns: 4.0.into(),
            rows: 1.0.into(),
            step_x: 200.0.into(),
            step_y: 200.0.into(),
            fade: zero(),
            mode: RepeatMode::Grid,
            count: six(),
            turn: zero(),
            grow: one(),
            anchor_x: zero(),
            anchor_y: zero(),
            spread: one(),
            slide: zero(),
            orient: false,
        }
    }
}
