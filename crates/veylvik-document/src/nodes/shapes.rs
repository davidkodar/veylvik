//! Shapes: several vector shapes in one node, each with its own fill and stroke in its own
//! colour, laid over one another in list order in scene-linear light.
use super::outline_defaults::{one, white, yes, zero};
use crate::registry::{NodeType, ParameterKind, PortKind, other};
use crate::*;
use serde::{Deserialize, Serialize};

/// The most shapes one node holds.
pub const MAX_SHAPES: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shapes {
    /// Drawn first to last: a later shape lies over an earlier one.
    pub shapes: Vec<Shape>,
}
/// One shape: an outline with a fill and a stroke of its own.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// Its name in the inspector and in an imported drawing.
    #[serde(default)]
    pub label: String,
    pub geometry: vector::PathMask,
    /// Whether the inside is drawn, in `fill_color` (straight scene-linear RGB, 0..=64, and
    /// opacity).
    #[serde(default = "yes")]
    pub fill: bool,
    #[serde(default = "white")]
    pub fill_color: [f32; 4],
    /// A line along the outline in pixels (0: none), centred on it, over the fill.
    #[serde(default = "zero")]
    pub stroke_width: Scalar,
    #[serde(default = "white")]
    pub stroke_color: [f32; 4],
    #[serde(default)]
    pub line: vector::LineStyle,
    #[serde(default = "zero")]
    pub dash: Scalar,
    #[serde(default = "zero")]
    pub gap: Scalar,
    #[serde(default = "zero")]
    pub dash_offset: Scalar,
    /// The share of each contour drawn, fill and stroke alike (see `nodes::Path`).
    #[serde(default = "zero")]
    pub trim_start: Scalar,
    #[serde(default = "one")]
    pub trim_end: Scalar,
    #[serde(default = "zero")]
    pub trim_offset: Scalar,
    /// The whole shape's opacity, fill and stroke together (0 to 1).
    #[serde(default = "one")]
    pub opacity: Scalar,
}
/// The animatable settings of a shape, with their bounds and units.
pub const SHAPE_SETTINGS: [(&str, f32, f32, &str); 8] = [
    ("stroke_width", 0.0, 4000.0, "pixels"),
    ("dash", 0.0, 10000.0, "pixels"),
    ("gap", 0.0, 10000.0, "pixels"),
    ("dash_offset", -100000.0, 100000.0, "pixels"),
    ("trim_start", 0.0, 1.0, "share"),
    ("trim_end", 0.0, 1.0, "share"),
    ("trim_offset", -10.0, 10.0, "share"),
    ("opacity", 0.0, 1.0, "share"),
];
impl Shape {
    /// A shape filled in `colour`, with no stroke.
    pub fn filled(label: impl Into<String>, geometry: vector::PathMask, colour: [f32; 4]) -> Self {
        Self {
            label: label.into(),
            geometry,
            fill: yes(),
            fill_color: colour,
            stroke_width: zero(),
            stroke_color: white(),
            line: vector::LineStyle::default(),
            dash: zero(),
            gap: zero(),
            dash_offset: zero(),
            trim_start: zero(),
            trim_end: one(),
            trim_offset: zero(),
            opacity: one(),
        }
    }
    /// What it draws of its outline (see `vector::Outline`).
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
    /// The animatable setting called `name` (one of `SHAPE_SETTINGS`).
    pub fn setting(&self, name: &str) -> Option<&Scalar> {
        Some(match name {
            "stroke_width" => &self.stroke_width,
            "dash" => &self.dash,
            "gap" => &self.gap,
            "dash_offset" => &self.dash_offset,
            "trim_start" => &self.trim_start,
            "trim_end" => &self.trim_end,
            "trim_offset" => &self.trim_offset,
            "opacity" => &self.opacity,
            _ => return None,
        })
    }
    pub fn setting_mut(&mut self, name: &str) -> Option<&mut Scalar> {
        Some(match name {
            "stroke_width" => &mut self.stroke_width,
            "dash" => &mut self.dash,
            "gap" => &mut self.gap,
            "dash_offset" => &mut self.dash_offset,
            "trim_start" => &mut self.trim_start,
            "trim_end" => &mut self.trim_end,
            "trim_offset" => &mut self.trim_offset,
            "opacity" => &mut self.opacity,
            _ => return None,
        })
    }
    fn validate(&self) -> Result<()> {
        if self.label.len() > 256 {
            return fail("a shape's name is at most 256 bytes");
        }
        self.geometry.validate()?;
        self.line.validate()?;
        vector::validate_stroke_colour(self.fill_color).map_err(|_| {
            Error("a shape's fill needs RGB within 0..=64 and opacity within 0..=1".into())
        })?;
        vector::validate_stroke_colour(self.stroke_color)?;
        for (name, min, max, _) in SHAPE_SETTINGS {
            self.setting(name).unwrap().bounded(min, max, name)?;
        }
        Ok(())
    }
}
/// A shape's setting named `shapes.N.NAME` (as keys and expressions name it).
fn split(name: &str) -> Option<(usize, &str)> {
    let rest = name.strip_prefix("shapes.")?;
    let (index, setting) = rest.split_once('.')?;
    Some((index.parse().ok()?, setting))
}
pub static SHAPES: NodeType = NodeType {
    type_id: "shapes",
    version: 1,
    label: "Shapes",
    description: "Several vector shapes in one node, laid over one another first to last in scene-linear light (colours may be brighter than white): each has a fill in Fill colour (straight RGB and opacity) and a stroke along its outline in Stroke colour (Stroke width pixels, centred, with caps, joins and dashes), trim (Trim start, end and offset: the share of each contour drawn, fill and stroke alike; key it to draw a shape on) and an Opacity for the whole shape. At most 64 shapes; an imported SVG drawing becomes one Shapes node. A shape's animatable settings are named shapes.N.stroke_width, shapes.N.trim_end and so on, N counting from 0.",
    inputs: &[],
    optional: &[],
    output: PortKind::Image,
    parameters: &[other("shapes", ParameterKind::Shapes, "shapes")],
};
impl super::NodeOp for Shapes {
    fn descriptor(&self) -> &'static NodeType {
        &SHAPES
    }
    fn scalar(&self, name: &str) -> Option<&Scalar> {
        let (index, setting) = split(name)?;
        self.shapes.get(index)?.setting(setting)
    }
    fn scalar_mut(&mut self, name: &str) -> Option<&mut Scalar> {
        let (index, setting) = split(name)?;
        self.shapes.get_mut(index)?.setting_mut(setting)
    }
    fn validate(&self) -> Result<()> {
        if self.shapes.len() > MAX_SHAPES {
            return fail(format!("a Shapes node holds at most {MAX_SHAPES} shapes"));
        }
        for (i, shape) in self.shapes.iter().enumerate() {
            shape
                .validate()
                .map_err(|e| Error(format!("shape {} ({}): {}", i + 1, shape.label, e.0)))?;
        }
        Ok(())
    }
}
impl Shapes {
    /// What a new Shapes node starts with: a white square at the frame's usual middle.
    pub fn starting() -> Self {
        Self {
            shapes: vec![Shape::filled(
                "Square",
                vector::PathMask::rectangle([320.0, 180.0], [100.0, 100.0], 0.0),
                [1.0; 4],
            )],
        }
    }
    pub fn schema() -> serde_json::Value {
        let scalar = |min: f32, max: f32| crate::registry::scalar_schema(Some(min), Some(max));
        let colour = serde_json::json!({"type":"array","minItems":4,"maxItems":4,"prefixItems":[{"type":"number","minimum":0,"maximum":64},{"type":"number","minimum":0,"maximum":64},{"type":"number","minimum":0,"maximum":64},{"type":"number","minimum":0,"maximum":1}]});
        let mut properties = serde_json::json!({
            "label": {"type":"string","maxLength":256},
            "geometry": vector::schema(),
            "fill": {"type":"boolean"},
            "fill_color": colour,
            "stroke_color": colour,
            "line": vector::LineStyle::schema(),
        });
        for (name, min, max, _) in SHAPE_SETTINGS {
            properties[name] = scalar(min, max);
        }
        serde_json::json!({"type":"array","maxItems":MAX_SHAPES,"items":{"type":"object","additionalProperties":false,"required":["geometry"],"properties":properties}})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::NodeOp;
    #[test]
    fn a_shapes_settings_are_named_by_its_place_and_checked_against_their_bounds() {
        let op: crate::Operation =
            serde_json::from_value(SHAPES.default_operation()).expect("a new Shapes node reads");
        op.validate().unwrap();
        let crate::Operation::Shapes(mut node) = op else {
            panic!("not Shapes")
        };
        node.shapes.push(Shape::filled(
            "second",
            node.shapes[0].geometry.clone(),
            [2.0, 1.0, 0.5, 1.0],
        ));
        *node.scalar_mut("shapes.1.trim_end").unwrap() = 0.25.into();
        assert_eq!(
            node.shapes[1]
                .trim_end
                .at(Time::new(0, 1).unwrap())
                .unwrap(),
            0.25
        );
        assert!(node.scalar("shapes.2.trim_end").is_none());
        assert!(node.scalar("shapes.0.colour").is_none());
        node.validate().unwrap();
        // Out of bounds, a colour too bright, or too many shapes, is refused.
        node.shapes[1].opacity = 1.5.into();
        assert!(node.validate().is_err());
        node.shapes[1].opacity = 1.0.into();
        node.shapes[1].fill_color = [65.0, 0.0, 0.0, 1.0];
        assert!(node.validate().is_err());
        node.shapes[1].fill_color = [1.0; 4];
        node.shapes = vec![node.shapes[0].clone(); MAX_SHAPES + 1];
        assert!(node.validate().is_err());
    }
}
