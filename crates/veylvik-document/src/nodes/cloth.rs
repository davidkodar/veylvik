//! Cloth: the planes and image cards of a 3D scene become sheets of cloth from a moment on, hanging from pinned edges, draping over the scene's solids and colliders, folding onto themselves and blowing in the wind.
#[allow(unused_imports)]
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, integer, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

/// Which points of a sheet hold still (moving only as the sheet's own keys say).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClothPin {
    /// None: the whole sheet falls.
    #[default]
    None,
    /// Its top edge: a curtain or a banner.
    TopEdge,
    /// The two top corners: a sheet hung on a line.
    TopCorners,
    /// Its left edge: a flag on its pole.
    LeftEdge,
    /// All four corners.
    Corners,
    /// Every edge: a drum skin or a trampoline.
    AllEdges,
}
choices!(ClothPin {
    None,
    TopEdge,
    TopCorners,
    LeftEdge,
    Corners,
    AllEdges
});

/// Turns the planes and cards of its Scene input into cloth.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cloth3d {
    /// Seconds into the composition when they let go: before it they are as their scene
    /// says, from it on the simulation moves them.
    pub start: Scalar,
    /// Pixels a second, every second, downwards.
    pub gravity: Scalar,
    /// Which points hold still.
    #[serde(default)]
    pub pin: ClothPin,
    /// How much the threads stretch, 0 (not at all) to 1 (like rubber).
    pub stretch: Scalar,
    /// How stiffly it resists folding, 0 (silk) to 1 (card).
    pub bend: Scalar,
    /// How strongly the air pushes on it (and the wind blows it), a share a second.
    pub air: Scalar,
    /// The share of its speed it loses every second whatever its shape.
    pub drag: Scalar,
    /// The wind, pixels a second.
    pub wind_x: Scalar,
    pub wind_y: Scalar,
    pub wind_z: Scalar,
    /// How much the wind comes and goes, 0 (steady) to 1.
    pub gusts: Scalar,
    /// How hard it grips what it lies on (0 is ice).
    pub friction: Scalar,
    /// How far it keeps off surfaces and itself, in pixels.
    pub thickness: Scalar,
    /// Whether it is kept off itself where it folds.
    pub self_collision: bool,
    /// An endless floor.
    pub floor: bool,
    /// How far below the frame's bottom edge the floor lies, in pixels (negative: above).
    pub floor_offset: Scalar,
    /// Points across a sheet's longer side: more fold finer and cost more.
    pub detail: u32,
    /// Which gusts.
    #[serde(default)]
    pub seed: u32,
    /// The motion baked to this file (relative to the project): read from it instead of
    /// simulated while it still fits the sheets. Empty: simulated.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bake: String,
    /// The settings the bake was made with: a bake made with other settings is not read
    /// (it is simulated again until it is baked again, or the settings are put back).
    /// Settings a later Veylvik adds are not compared. None: not known (a bake from
    /// before they were kept), so only where things start is checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baked_with: Option<serde_json::Value>,
}

pub static CLOTH_3D: NodeType = NodeType {
    type_id: "cloth_3d",
    version: 1,
    label: "Cloth",
    description: "Turns every plane and image card on its Scene input into a sheet of cloth from Start seconds on: before it they are as their scene says, and at Start each sets off with the speed it had. Pin holds points still (the top edge for a curtain, the left edge for a flag, the top corners for a sheet on a line); pinned points follow the sheet's own keys, so a pole can carry its flag. Gravity pulls down at so many pixels a second, every second; Stretch is how much the threads give (0 not at all); Bend how stiffly it resists folding (0 silk, 1 card); Air how strongly the air pushes on its faces (growing with the square of the speed it meets them at, as real air does), which slows its fall and lets the wind (Wind x, y and z, pixels a second) blow it, Gusts making the wind come and go across the sheet; Drag what it loses whatever its shape. It drapes over and slides on every other solid in its Scene input and on the shapes of the optional Colliders input (balls exactly, everything else by its surface, moving as their keys or a Rigid bodies node before it say), Friction being how hard it grips, Thickness how far it keeps off them and off itself where it folds (Self collision). Floor adds an endless floor Floor offset pixels below the frame's bottom edge. Detail is the points across a sheet's longer side. The settings are read once, at Start. The same setup always moves the same way, and is worked out once and kept, so the first look at a late moment takes longest. Bake writes the motion to a file beside the project and reads it from then on; a bake made for other sheets is set aside and the cloth simulated again. Outputs a scene.",
    inputs: &["scene", "colliders"],
    optional: &["colliders"],
    output: PortKind::Scene,
    parameters: &[
        scalar("start", "seconds", -3600.0, 3600.0, 1.0),
        scalar(
            "gravity",
            "pixels per second squared",
            -1_000_000.0,
            1_000_000.0,
            3000.0,
        ),
        other("pin", ParameterKind::ClothPin, "which points hold still"),
        scalar("stretch", "factor", 0.0, 1.0, 0.05),
        scalar("bend", "factor", 0.0, 1.0, 0.15),
        scalar("air", "per second", 0.0, 100.0, 1.5),
        scalar("drag", "per second", 0.0, 10.0, 0.0),
        scalar(
            "wind_x",
            "pixels per second",
            -1_000_000.0,
            1_000_000.0,
            0.0,
        ),
        scalar(
            "wind_y",
            "pixels per second",
            -1_000_000.0,
            1_000_000.0,
            0.0,
        ),
        scalar(
            "wind_z",
            "pixels per second",
            -1_000_000.0,
            1_000_000.0,
            0.0,
        ),
        scalar("gusts", "factor", 0.0, 1.0, 0.3),
        scalar("friction", "factor", 0.0, 2.0, 0.5),
        scalar("thickness", "pixels", 0.1, 1000.0, 3.0),
        Parameter {
            default: 1.0,
            ..other("self_collision", ParameterKind::Boolean, "kept off itself")
        },
        Parameter {
            default: 1.0,
            ..other("floor", ParameterKind::Boolean, "an endless floor")
        },
        scalar("floor_offset", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        integer("detail", "points", 8, 160, 48),
        other("seed", ParameterKind::Seed, "integer"),
    ],
};
node!(
    Cloth3d,
    CLOTH_3D,
    [
        start,
        gravity,
        stretch,
        bend,
        air,
        drag,
        wind_x,
        wind_y,
        wind_z,
        gusts,
        friction,
        thickness,
        floor_offset
    ]
);
