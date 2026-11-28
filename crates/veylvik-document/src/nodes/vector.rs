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
}

pub static PATH: NodeType = NodeType {
    type_id: "path",
    version: 1,
    label: "Path mask",
    description: "Closed vector contours rasterized into an antialiased white alpha mask. Optional geometry.keys animate matching points with linear interpolation; point counts and segment types must match at every key. Connect a Planar track to the optional track input and the shape follows the tracked surface (move, turn, scale and perspective) from tracked_at ({ticks, rate}; null = the track's reference frame), the moment its points and keys are drawn against; keys still shape it, so it can be corrected where the track drifts. The track is read as motion only: its picture is not made.",
    inputs: &["track"],
    optional: &["track"],
    output: PortKind::Image,
    parameters: &[other("geometry", ParameterKind::Path, "pixels")],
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
node!(Path, PATH, [], {
    fn validate(&self) -> Result<()> {
        self.geometry.validate()
    }
});
