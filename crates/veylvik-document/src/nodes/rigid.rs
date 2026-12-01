//! Rigid bodies: Fracture breaks the solids of a 3D scene into closed pieces (by letter, into irregular shards, or both), and Rigid bodies lets them fall, collide, slide and pile up from a moment on, with a floor, colliders and a burst to throw them.
#[allow(unused_imports)]
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, integer, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

/// How Fracture breaks things.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FractureSplit {
    /// Each solid into irregular shards.
    #[default]
    Pieces,
    /// A 3D text into its letters (each mark that stands alone: the dot of an i too).
    Letters,
    /// Into letters, then each letter into shards.
    LettersThenPieces,
}
choices!(FractureSplit {
    Pieces,
    Letters,
    LettersThenPieces
});

/// Breaks every solid on its Scene input into pieces.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fracture3d {
    #[serde(default)]
    pub split: FractureSplit,
    /// About how many shards each solid (or letter) breaks into.
    pub pieces: u32,
    /// Where the cracks gather, in pixels from the solid's middle in its own frame.
    pub impact_x: Scalar,
    pub impact_y: Scalar,
    pub impact_z: Scalar,
    /// How strongly they gather there: 0 breaks evenly, 1 into small shards near it and
    /// large ones away from it.
    pub focus: Scalar,
    /// Which irregular pattern of shards.
    #[serde(default)]
    pub seed: u32,
    /// The cut faces get a look of their own (else they are shaded like the outside).
    pub inside: bool,
    /// Their colour (linear RGB).
    pub inside_colour: Track3,
    /// How rough they are, 0 to 1.
    pub inside_roughness: Scalar,
    /// Their own light, as a share of their colour added unlit: glowing cracks.
    pub inside_glow: Scalar,
}

pub static FRACTURE_3D: NodeType = NodeType {
    type_id: "fracture_3d",
    version: 1,
    label: "Fracture",
    description: "Breaks every shape, 3D text, figure and earlier piece on its Scene input into closed pieces, each still shaded like what it was cut from (the cut faces too). Split pieces cuts each solid into about Pieces irregular shards (Voronoi cells round points scattered inside it by Seed); letters breaks a 3D text into its letters, every mark that stands alone (the dot of an i too); letters then pieces does both. Impact x, y and z is where the cracks gather, in pixels from the solid's middle in its own frame, and Focus how strongly: 0 breaks evenly, 1 into small shards near the impact and large ones away from it. Inside gives the cut faces a look of their own: Inside colour, Inside roughness and Inside glow (their colour added as light, for glowing or molten cracks); a piece broken again keeps its earlier cuts as inside faces. On its own the pieces stay where they were, so the thing looks whole; put a Rigid bodies node after it to let them fall apart. Cameras and lights on the input pass through. Image cards, models, splats and shadow catchers are not broken. Outputs a scene.",
    inputs: &["scene"],
    optional: &[],
    output: PortKind::Scene,
    parameters: &[
        other("split", ParameterKind::FractureSplit, "how it breaks"),
        integer("pieces", "pieces", 2, 512, 24),
        scalar("impact_x", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("impact_y", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("impact_z", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("focus", "factor", 0.0, 1.0, 0.0),
        other("seed", ParameterKind::Seed, "integer"),
        other("inside", ParameterKind::Boolean, "a look of their own"),
        other("inside_colour", ParameterKind::Colour3, "linear RGB"),
        scalar("inside_roughness", "factor", 0.0, 1.0, 0.8),
        scalar("inside_glow", "factor", 0.0, 64.0, 0.0),
    ],
};
node!(
    Fracture3d,
    FRACTURE_3D,
    [
        impact_x,
        impact_y,
        impact_z,
        focus,
        inside_roughness,
        inside_glow
    ]
);

/// Lets the solids of a scene fall and collide from a moment on.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RigidBodies3d {
    /// Seconds into the composition when they let go: before it they move as their
    /// scene says, from it on the simulation moves them.
    pub start: Scalar,
    /// Pixels a second, every second, downwards.
    pub gravity: Scalar,
    /// How much of its speed a piece keeps when it hits something, 0 to 1.
    pub bounce: Scalar,
    /// How hard pieces grip what they slide over (0 is ice).
    pub friction: Scalar,
    /// The share of their speed they lose to the air each second.
    pub drag: Scalar,
    /// An endless floor.
    pub floor: bool,
    /// How far below the frame's bottom edge the floor lies, in pixels (negative: above).
    pub floor_offset: Scalar,
    /// A blast at the moment they let go: pieces near it are thrown away from it at up
    /// to this many pixels a second.
    pub burst: Scalar,
    /// Where it is, in pixels from the frame's middle at depth 0.
    pub burst_x: Scalar,
    pub burst_y: Scalar,
    pub burst_z: Scalar,
    /// How far it reaches: a piece this far away gets half the speed.
    pub burst_reach: Scalar,
    /// Degrees a second each piece is set turning at the moment they let go, in a
    /// random direction.
    pub spin: Scalar,
    /// The most collision balls standing in for one piece: more follow its shape more
    /// closely and cost more.
    pub detail: u32,
    /// Which random turns.
    #[serde(default)]
    pub seed: u32,
    /// The motion baked to this file (relative to the project): read from it instead
    /// of simulated while it still fits the pieces. Empty: simulated.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bake: String,
    /// The settings the bake was made with: a bake made with other settings is not read
    /// (it is simulated again until it is baked again, or the settings are put back).
    /// Settings a later Veylvik adds are not compared. None: not known (a bake from
    /// before they were kept), so only where things start is checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baked_with: Option<serde_json::Value>,
}

pub static RIGID_BODIES_3D: NodeType = NodeType {
    type_id: "rigid_bodies_3d",
    version: 1,
    label: "Rigid bodies",
    description: "Lets every shape, 3D text, figure and piece on its Scene input fall, collide, slide, bounce and pile up as solid bodies, from Start seconds on: before it they move as their scene says (key them flying in, for instance), and at Start each sets off with the speed and turn it had. Put a Fracture before it to break things first. Gravity pulls down at so many pixels a second, every second; Bounce is the share of speed a piece keeps when it hits something; Friction how hard pieces grip what they slide over; Drag what the air takes. Floor adds an endless floor Floor offset pixels below the frame's bottom edge. The shapes on the optional Colliders input are hit but never moved (they may move as their own keys say, and push the pieces as they do): planes and boxes exactly, everything else closely; they are drawn as part of the scene too. Burst throws the pieces away from the point burst_x, burst_y, burst_z (pixels from the frame's middle at depth 0) at up to Burst pixels a second at Start, half that Burst reach pixels away; Spin sets each piece turning at up to that many degrees a second. Detail is the most collision balls standing in for one piece. The settings are read once, at Start; keys on them are not followed. The same setup always moves the same way, and is worked out once and kept, so the first look at a late moment takes longest. Image cards, models and splats are left where their scene puts them. Bake writes the motion to a file beside the project and reads it from then on, so an approved simulation stays exactly as it is; a bake made for other pieces (the scene before it changed) is set aside and the pieces are simulated again. Outputs a scene.",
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
        scalar("bounce", "factor", 0.0, 1.0, 0.2),
        scalar("friction", "factor", 0.0, 2.0, 0.6),
        scalar("drag", "per second", 0.0, 10.0, 0.0),
        Parameter {
            default: 1.0,
            ..other("floor", ParameterKind::Boolean, "an endless floor")
        },
        scalar("floor_offset", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("burst", "pixels per second", 0.0, 1_000_000.0, 0.0),
        scalar("burst_x", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("burst_y", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("burst_z", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        scalar("burst_reach", "pixels", 1.0, 1_000_000.0, 400.0),
        scalar("spin", "degrees per second", 0.0, 100_000.0, 0.0),
        integer("detail", "balls", 4, 256, 48),
        other("seed", ParameterKind::Seed, "integer"),
    ],
};
node!(
    RigidBodies3d,
    RIGID_BODIES_3D,
    [
        start,
        gravity,
        bounce,
        friction,
        drag,
        floor_offset,
        burst,
        burst_x,
        burst_y,
        burst_z,
        burst_reach,
        spin
    ]
);
