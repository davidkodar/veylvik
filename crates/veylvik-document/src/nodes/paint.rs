//! Paint: strokes laid on a picture in order, each painting a colour, cloning from a source picture or revealing the original, for clean-up work (wires, rigs, blemishes) and touch-ups. A stroke builds up to its opacity and no further, lives for the frames it is given, and with a Planar track on the track input follows the tracked surface as a tracked mask does.
#[allow(unused_imports)]
use crate::registry::{NodeType, ParameterKind, PortKind, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

/// Most strokes a Paint node holds.
pub const MAX_STROKES: usize = 1024;
/// Most points one stroke holds.
pub const MAX_STROKE_POINTS: usize = 4096;
/// Most points all strokes hold together.
pub const MAX_PAINT_POINTS: usize = 65536;
/// Largest brush, in pixels across.
pub const MAX_BRUSH: f32 = 2048.0;

/// What a stroke does where it passes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeKind {
    /// Lays its colour over the picture.
    #[default]
    Paint,
    /// Copies the source picture from `offset` away (the picture itself, unless the
    /// source input is wired): hides a wire, a rig or a blemish with what is beside it.
    Clone,
    /// Brings back the picture as it came in, under earlier strokes.
    Reveal,
}
impl StrokeKind {
    pub const ALL: [Self; 3] = [Self::Paint, Self::Clone, Self::Reveal];
    pub fn label(self) -> &'static str {
        match self {
            Self::Paint => "Paint",
            Self::Clone => "Clone",
            Self::Reveal => "Reveal",
        }
    }
}
/// One stroke: a brush dragged along points (pixels; with a track, as seen at the moment
/// the node is drawn against).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stroke {
    #[serde(default)]
    pub kind: StrokeKind,
    pub points: Vec<[f32; 2]>,
    /// Brush diameter in pixels.
    pub size: f32,
    /// 0: a hard edge; 1: soft from the middle out.
    #[serde(default = "half")]
    pub softness: f32,
    /// How far the stroke covers what is under it, 0..1.
    #[serde(default = "one")]
    pub opacity: f32,
    /// A paint stroke's colour, linear Rec.709.
    #[serde(default = "white")]
    pub colour: [f32; 3],
    /// A clone stroke copies from this far away, in pixels (the source point minus the
    /// brush point).
    #[serde(default)]
    pub offset: [f32; 2],
    /// The first moment the stroke shows; None: from the start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Time>,
    /// The moment it stops showing (not included); None: to the end. A stroke for one
    /// frame runs from that frame to the next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Time>,
}
fn half() -> f32 {
    0.5
}
fn one() -> f32 {
    1.0
}
fn white() -> [f32; 3] {
    [1.0; 3]
}
impl Stroke {
    /// Whether it shows at `time`.
    pub fn shows_at(&self, time: Time) -> Result<bool> {
        Ok(self
            .from
            .map_or(Ok(true), |from| Ok(!time.compare(from)?.is_lt()))?
            && self
                .until
                .map_or(Ok(true), |until| Ok(time.compare(until)?.is_lt()))?)
    }
    pub fn validate(&self) -> Result<()> {
        if self.points.is_empty() || self.points.len() > MAX_STROKE_POINTS {
            return fail(format!(
                "a paint stroke takes 1..{MAX_STROKE_POINTS} points"
            ));
        }
        let coordinate = |v: f32| v.is_finite() && v.abs() <= vector::MAX_PATH_COORDINATE;
        if self.points.iter().flatten().any(|v| !coordinate(*v))
            || self.offset.iter().any(|v| !coordinate(*v))
        {
            return fail("paint stroke points and offsets must be finite, within ±32768 pixels");
        }
        if !(0.5..=MAX_BRUSH).contains(&self.size) {
            return fail(format!("a brush is 0.5..{MAX_BRUSH} pixels across"));
        }
        if !(0.0..=1.0).contains(&self.softness) || !(0.0..=1.0).contains(&self.opacity) {
            return fail("brush softness and opacity are 0..1");
        }
        if self
            .colour
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=64.0).contains(v))
        {
            return fail("a paint colour is linear RGB within 0..64");
        }
        for time in self.from.iter().chain(&self.until) {
            time.seconds()?;
        }
        if let (Some(from), Some(until)) = (self.from, self.until)
            && !from.compare(until)?.is_lt()
        {
            return fail("a paint stroke must stop after it starts");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paint {
    #[serde(default)]
    pub strokes: Vec<Stroke>,
    /// With a Planar track on the track input: the moment the strokes are drawn against;
    /// None means the track's reference frame. Not written when None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracked_at: Option<Time>,
}
impl Paint {
    /// The motion along `track`, in pixels, from the moment the strokes are drawn against to
    /// `time` (as for a tracked mask).
    pub fn track_motion(
        &self,
        track: &crate::planar::Track,
        time: Time,
        width: u32,
        height: u32,
    ) -> Result<crate::planar::Homography> {
        crate::nodes::Path {
            geometry: Default::default(),
            tracked_at: self.tracked_at,
            ..crate::nodes::Path::filled(Default::default())
        }
        .track_motion(track, time, width, height)
    }
}
pub fn strokes_schema() -> serde_json::Value {
    let time = crate::registry::time_schema();
    serde_json::json!({"type":"array","maxItems":MAX_STROKES,"items":{"type":"object","properties":{
        "kind":{"type":"string","enum":StrokeKind::ALL},
        "points":{"type":"array","minItems":1,"maxItems":MAX_STROKE_POINTS,"items":{"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":-32768,"maximum":32768}}},
        "size":{"type":"number","minimum":0.5,"maximum":MAX_BRUSH,"description":"brush diameter in pixels"},
        "softness":{"type":"number","minimum":0,"maximum":1},
        "opacity":{"type":"number","minimum":0,"maximum":1},
        "colour":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number","minimum":0,"maximum":64}},
        "offset":{"type":"array","minItems":2,"maxItems":2,"items":{"type":"number","minimum":-32768,"maximum":32768},"description":"clone: where it copies from, relative to the brush, in pixels"},
        "from":time,"until":time
    },"required":["points","size"],"additionalProperties":false}})
}

pub static PAINT: NodeType = NodeType {
    type_id: "paint",
    version: 1,
    label: "Paint",
    description: "Strokes laid on the image in order: paint lays a colour, clone copies the source picture from offset away (the image itself unless the optional source input is wired; wire a Time remap there to clone from another frame), reveal brings back the image as it came in. Each stroke has points (pixels), size (diameter), softness, opacity, and from/until ({ticks, rate}, until not included; null = from the start / to the end), and builds up to its opacity, however its dabs overlap. Connect a Planar track to the optional track input and the strokes follow the tracked surface from tracked_at (null = the track's reference frame), as a tracked Path mask does; a clone stroke's source point follows it too. Works on premultiplied colour; keeps the image's alpha where it paints.",
    inputs: &["image", "source", "track"],
    optional: &["source", "track"],
    output: PortKind::Image,
    parameters: &[other("strokes", ParameterKind::Strokes, "pixels")],
};

node!(Paint, PAINT, [], {
    fn validate(&self) -> Result<()> {
        if self.strokes.len() > MAX_STROKES {
            return fail(format!("a Paint node holds at most {MAX_STROKES} strokes"));
        }
        if self.strokes.iter().map(|s| s.points.len()).sum::<usize>() > MAX_PAINT_POINTS {
            return fail(format!(
                "a Paint node's strokes hold at most {MAX_PAINT_POINTS} points together"
            ));
        }
        for stroke in &self.strokes {
            stroke.validate()?;
        }
        if let Some(time) = self.tracked_at {
            time.seconds()?;
        }
        Ok(())
    }
});
