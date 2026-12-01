//! Fluid: the solids of a 3D scene become liquid from a moment on (filled with it, or pouring it out), flowing, splashing and pooling over the scene's other solids and colliders, drawn as one smooth surface in the solid's own look.
#[allow(unused_imports)]
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, integer, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

/// Where the liquid comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FluidSource {
    /// Each solid turns into its own volume of liquid at Start.
    #[default]
    Fill,
    /// Each solid pours liquid out of itself from Start on.
    Pour,
}
choices!(FluidSource { Fill, Pour });

/// Turns the solids of its Scene input into liquid.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fluid3d {
    /// Seconds into the composition when the liquid lets go.
    pub start: Scalar,
    #[serde(default)]
    pub source: FluidSource,
    /// Pixels a second, every second, downwards.
    pub gravity: Scalar,
    /// How far apart the liquid's droplets sit, in pixels: its finest detail.
    pub droplet: Scalar,
    /// How much each droplet takes its neighbours' speed, 0 (water) to 1 (honey).
    pub viscosity: Scalar,
    /// How strongly its surface holds together, 0 to 1 (molten metal, ferrofluid).
    pub cohesion: Scalar,
    /// How hard it clings to what it flows over (0 is ice).
    pub friction: Scalar,
    /// Pouring: the speed the liquid leaves at, pixels a second.
    pub pour_x: Scalar,
    pub pour_y: Scalar,
    pub pour_z: Scalar,
    /// Pouring: droplets a second.
    pub rate: Scalar,
    /// Pouring: for how many seconds from Start.
    pub pour_for: Scalar,
    /// An endless floor.
    pub floor: bool,
    /// How far below the frame's bottom edge the floor lies, in pixels (negative: above).
    pub floor_offset: Scalar,
    /// Rounds of smoothing on the surface.
    pub smooth: u32,
    /// Which droplets pour first.
    #[serde(default)]
    pub seed: u32,
    /// The motion baked to this file (relative to the project): read from it instead of
    /// simulated while it still fits the sources. Empty: simulated.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bake: String,
    /// The settings the bake was made with: a bake made with other settings is not read
    /// (it is simulated again until it is baked again, or the settings are put back).
    /// Settings a later Veylvik adds are not compared. None: not known (a bake from
    /// before they were kept), so only where things start is checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baked_with: Option<serde_json::Value>,
}

pub static FLUID_3D: NodeType = NodeType {
    type_id: "fluid_3d",
    version: 1,
    label: "Fluid",
    description: "Turns every closed solid on its Scene input (shapes, 3D text, pieces) into liquid from Start seconds on, drawn as one smooth surface in the solid's own colour or look (a gold look gives molten gold; a glass look, path traced, clear liquid). Source fill: each solid becomes its own volume of liquid at Start and falls, splashes and pools, setting off with the speed it had; pour: each solid pours liquid out of itself at Rate droplets a second for Pour for seconds, leaving at Pour x, y and z pixels a second, and moves as its keys say (a moving spout). Gravity pulls down at so many pixels a second, every second. Droplet is how far apart the liquid's droplets sit, in pixels: smaller is finer and costs far more. Viscosity is how much the liquid flows as one, 0 water to 1 honey; Cohesion how strongly its surface holds together (blobs of molten metal); Friction how hard it clings to what it flows over. It flows over and round every other solid in its Scene input and the shapes of the optional Colliders input (moving as their keys or a Rigid bodies node before it say). Floor adds an endless floor Floor offset pixels below the frame's bottom edge. Smooth is the rounds of smoothing on the surface. The settings are read once, at Start. The same setup always moves the same way, and is worked out once and kept, so the first look at a late moment takes longest. Bake writes the motion to a file beside the project and reads it from then on. Outputs a scene.",
    inputs: &["scene", "colliders"],
    optional: &["colliders"],
    output: PortKind::Scene,
    parameters: &[
        scalar("start", "seconds", -3600.0, 3600.0, 1.0),
        other("source", ParameterKind::FluidSource, "fill or pour"),
        scalar(
            "gravity",
            "pixels per second squared",
            -1_000_000.0,
            1_000_000.0,
            3000.0,
        ),
        scalar("droplet", "pixels", 2.0, 200.0, 10.0),
        scalar("viscosity", "factor", 0.0, 1.0, 0.1),
        scalar("cohesion", "factor", 0.0, 1.0, 0.3),
        scalar("friction", "factor", 0.0, 4.0, 1.0),
        scalar(
            "pour_x",
            "pixels per second",
            -1_000_000.0,
            1_000_000.0,
            0.0,
        ),
        scalar(
            "pour_y",
            "pixels per second",
            -1_000_000.0,
            1_000_000.0,
            400.0,
        ),
        scalar(
            "pour_z",
            "pixels per second",
            -1_000_000.0,
            1_000_000.0,
            0.0,
        ),
        scalar("rate", "droplets per second", 0.0, 1_000_000.0, 3000.0),
        scalar("pour_for", "seconds", 0.0, 300.0, 2.0),
        Parameter {
            default: 1.0,
            ..other("floor", ParameterKind::Boolean, "an endless floor")
        },
        scalar("floor_offset", "pixels", -1_000_000.0, 1_000_000.0, 0.0),
        integer("smooth", "rounds", 0, 8, 2),
        other("seed", ParameterKind::Seed, "integer"),
    ],
};
node!(
    Fluid3d,
    FLUID_3D,
    [
        start,
        gravity,
        droplet,
        viscosity,
        cohesion,
        friction,
        pour_x,
        pour_y,
        pour_z,
        rate,
        pour_for,
        floor_offset
    ]
);
