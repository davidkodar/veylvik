//! Editable vector text.
#[allow(unused_imports)]
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub content: String,
    pub font: Box<TextFont>,
    pub alignment: TextAlignment,
    pub rtl: bool,
    pub language: String,
    pub size: Scalar,
    pub x: Scalar,
    pub y: Scalar,
    pub tracking: Scalar,
    pub line_height: Scalar,
    pub rotation: Scalar,
    pub scale_x: Scalar,
    pub scale_y: Scalar,
    pub wrap_width: Scalar,
    #[serde(default = "text::zero")]
    pub box_height: Scalar,
    #[serde(default = "text::zero")]
    pub padding: Scalar,
    #[serde(default)]
    pub typography: Box<text::Typography>,
    pub underline: bool,
    pub features: String,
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

pub static TEXT: NodeType = NodeType {
    type_id: "text",
    version: 1,
    label: "Text",
    description: "Editable vector text with portable bundled or embedded fonts. Multiline alignment, tracking, line spacing and animated size/position. White alpha source for any material or colour. Explicit LTR/RTL per line; no automatic mixed-script bidi or fallback. Stroke width outlines the letters (centred on their outlines, drawn over the fill in Stroke colour, with caps, joins and dashes); Fill off leaves the outlines alone. Trim start and Trim end draw only that share of each letter's outlines, slid by Trim offset; key them to write the letters on. The fill stays whole.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[
        other("content", ParameterKind::TextContent, "text"),
        other("font", ParameterKind::TextFont, "font"),
        other("alignment", ParameterKind::TextAlignment, "alignment"),
        other("rtl", ParameterKind::Boolean, "direction"),
        other("language", ParameterKind::TextLanguage, "language"),
        scalar("size", "pixels", 1.0, 4096.0, 160.0),
        scalar("x", "pixels", -32768.0, 32768.0, 480.0),
        scalar("y", "pixels", -32768.0, 32768.0, 320.0),
        scalar("tracking", "pixels", -128.0, 512.0, 0.0),
        scalar("line_height", "factor", 0.1, 4.0, 1.25),
        scalar("rotation", "degrees", -36000.0, 36000.0, 0.0),
        scalar("scale_x", "factor", -100.0, 100.0, 1.0),
        scalar("scale_y", "factor", -100.0, 100.0, 1.0),
        scalar("wrap_width", "pixels", 0.0, 8192.0, 0.0),
        scalar("box_height", "pixels", 0.0, 8192.0, 0.0),
        scalar("padding", "pixels", 0.0, 4096.0, 0.0),
        other(
            "typography",
            ParameterKind::Typography,
            "text layout and animation",
        ),
        other("underline", ParameterKind::Boolean, "style"),
        other("features", ParameterKind::TextFeatures, "OpenType"),
        Parameter {
            default: 1.0,
            ..other("color", ParameterKind::Color, "linear RGBA")
        },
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

node!(
    Text,
    TEXT,
    [
        size,
        x,
        y,
        tracking,
        line_height,
        rotation,
        scale_x,
        scale_y,
        wrap_width,
        box_height,
        padding,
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
            crate::text::validate(&self.content, &self.font, &self.language)?;
            self.typography.validate()?;
            for span in &self.typography.spans {
                if span.end > self.content.len()
                    || !self.content.is_char_boundary(span.start)
                    || !self.content.is_char_boundary(span.end)
                {
                    return fail("Character styles must use UTF-8 boundaries inside the text");
                }
            }
            if self.features.len() > 256 || !self.features.is_ascii() {
                return fail("OpenType feature list must be ASCII, at most 256 bytes");
            }
            if self.color.iter().any(|v| !v.is_finite()) || !(0.0..=1.0).contains(&self.color[3]) {
                return fail("Text colour needs finite RGB and alpha in [0,1]");
            }
            self.line.validate()?;
            vector::validate_stroke_colour(self.stroke_color)?;
            Ok(())
        }
    }
);

impl Text {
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
