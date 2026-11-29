//! Vector path masks.
#[allow(unused_imports)]
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub geometry: vector::PathMask,
    /// With a Planar track on the `track` input: the moment the shape (and its keys) is
    /// drawn against. The shape follows the surface's motion from there; None means the
    /// track's own reference frame. Not written when None.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracked_at: Option<crate::Time>,
    /// Whether the inside is covered; off leaves only the stroke.
    #[serde(default = "yes")]
    pub fill: bool,
    /// The line drawn along the outline, in pixels (0: none), centred on it.
    #[serde(default = "zero")]
    pub stroke_width: Scalar,
    #[serde(default)]
    pub line: vector::LineStyle,
    /// Dashes along the stroke: drawn `dash` pixels, then `gap` pixels left out (a dash
    /// of 0 draws it whole), the pattern slid along by `dash_offset` pixels.
    #[serde(default = "zero")]
    pub dash: Scalar,
    #[serde(default = "zero")]
    pub gap: Scalar,
    #[serde(default = "zero")]
    pub dash_offset: Scalar,
    /// The part of each outline drawn, as shares of its length from its first point:
    /// from `trim_start` to `trim_end`, slid along by `trim_offset` (a closed outline goes
    /// round; an open one stops at its ends). 0 to 1 draws it all; keyed, it draws on.
    #[serde(default = "zero")]
    pub trim_start: Scalar,
    #[serde(default = "one")]
    pub trim_end: Scalar,
    #[serde(default = "zero")]
    pub trim_offset: Scalar,
}
fn yes() -> bool {
    true
}
fn zero() -> Scalar {
    Scalar::from(0.0)
}
fn one() -> Scalar {
    Scalar::from(1.0)
}
impl Path {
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
    /// A filled shape with no stroke, drawn whole: how a Path was before strokes.
    pub fn filled(geometry: vector::PathMask) -> Self {
        Self {
            geometry,
            tracked_at: None,
            fill: true,
            stroke_width: zero(),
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

pub static PATH: NodeType = NodeType {
    type_id: "path",
    version: 1,
    label: "Path mask",
    description: "Vector contours drawn into an antialiased white alpha mask: filled (Fill), stroked along the outline (Stroke width pixels, centred on it, with caps, joins and dashes: Dash pixels drawn then Gap left out, slid by Dash offset), or both. A contour ended by Close is an outline with an inside; one left open is a line (its fill is closed by a straight edge). Trim start and Trim end draw only that share of each contour's length from its first point, slid along by Trim offset (round and round on a closed outline); key them to draw a line on. Optional geometry.keys animate matching points with linear interpolation; point counts and segment types must match at every key. Connect a Planar track to the optional track input and the shape follows the tracked surface (move, turn, scale and perspective) from tracked_at ({ticks, rate}; null = the track's reference frame), the moment its points and keys are drawn against; keys still shape it, so it can be corrected where the track drifts. The track is read as motion only: its picture is not made.",
    inputs: &["track"],
    optional: &["track"],
    output: PortKind::Image,
    parameters: &[
        other("geometry", ParameterKind::Path, "pixels"),
        // Filled unless turned off, as a shape was before strokes.
        Parameter {
            default: 1.0,
            ..other("fill", ParameterKind::Boolean, "covers the inside")
        },
        scalar("stroke_width", "pixels", 0.0, 4000.0, 0.0),
        other("line", ParameterKind::LineStyle, "caps and joins"),
        scalar("dash", "pixels", 0.0, 10000.0, 0.0),
        scalar("gap", "pixels", 0.0, 10000.0, 0.0),
        scalar("dash_offset", "pixels", -100000.0, 100000.0, 0.0),
        scalar("trim_start", "share", 0.0, 1.0, 0.0),
        scalar("trim_end", "share", 0.0, 1.0, 1.0),
        scalar("trim_offset", "share", -10.0, 10.0, 0.0),
    ],
};

impl Path {
    /// The motion along `track`, in the frame's pixels, from the moment the shape is drawn
    /// against (`tracked_at`, or the track's reference frame) to `time`. Track coordinates
    /// are fractions of the frame.
    pub fn track_motion(
        &self,
        track: &crate::planar::Track,
        time: Time,
        width: u32,
        height: u32,
    ) -> Result<crate::planar::Homography> {
        let drawn = self.tracked_at.unwrap_or(track.reference_time);
        let back = track.motion_at(drawn)?.inverse().ok_or_else(|| {
            crate::Error(
                "the track cannot be undone at the frame the shape is drawn against".into(),
            )
        })?;
        let motion = track.motion_at(time)?.compose(back);
        let (w, h) = (f64::from(width), f64::from(height));
        let to_pixels = crate::planar::Homography {
            matrix: [w, 0., 0., 0., h, 0., 0., 0., 1.],
        };
        let from_pixels = crate::planar::Homography {
            matrix: [1. / w, 0., 0., 0., 1. / h, 0., 0., 0., 1.],
        };
        Ok(to_pixels.compose(motion).compose(from_pixels))
    }
    /// The shape at `time` as it is seen: its own keys, then carried along `track`.
    pub fn shown_at(
        &self,
        track: Option<&crate::planar::Track>,
        time: Time,
        width: u32,
        height: u32,
    ) -> Result<vector::PathMask> {
        let shape = self.geometry.at(time)?;
        match track {
            Some(track) => carried(&shape, self.track_motion(track, time, width, height)?),
            None => Ok(shape),
        }
    }
    /// Takes `shown`, the shape as seen at `time` (edited in the viewer), back to the
    /// moment it is drawn against and keeps it there: as the shape, or as a key at `time`.
    pub fn edit_shown_at(
        &mut self,
        track: Option<&crate::planar::Track>,
        time: Time,
        width: u32,
        height: u32,
        shown: vector::PathMask,
    ) -> Result<()> {
        let drawn = match track {
            Some(track) => {
                let back = self
                    .track_motion(track, time, width, height)?
                    .inverse()
                    .ok_or_else(|| crate::Error("the track cannot be undone here".into()))?;
                carried(&shown, back)?
            }
            None => shown,
        };
        self.geometry.edit_at(time, drawn)
    }
}
/// `shape` with every point moved by `motion` (pixels to pixels); refused where the motion
/// takes a point past the horizon.
fn carried(
    shape: &vector::PathMask,
    motion: crate::planar::Homography,
) -> Result<vector::PathMask> {
    let failed = std::cell::Cell::new(false);
    let limit = f64::from(vector::MAX_PATH_COORDINATE);
    let moved = shape.moved_by(
        |[x, y]| match motion.project([f64::from(x), f64::from(y)]) {
            Some([u, v]) => [u.clamp(-limit, limit) as f32, v.clamp(-limit, limit) as f32],
            None => {
                failed.set(true);
                [x, y]
            }
        },
    );
    if failed.get() {
        return fail(
            "the tracked surface turns past the horizon here, so the shape cannot follow it",
        );
    }
    Ok(moved)
}
node!(
    Path,
    PATH,
    [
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
            self.geometry.validate()?;
            self.line.validate()
        }
    }
);
