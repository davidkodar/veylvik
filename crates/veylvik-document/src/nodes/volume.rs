//! A volume: smoke, mist, haze or dust filling a shape in a 3D scene, a see-through medium that light scatters in and is dimmed by, lit and shadowed by the scene's lights and seen in front of and behind its objects.
#[allow(unused_imports)]
use crate::registry::{NodeType, Parameter, ParameterKind, PortKind, integer, other, scalar};
#[allow(unused_imports)]
use crate::*;
use serde::{Deserialize, Serialize};

/// What a volume fills.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VolumeShape {
    /// A box size x by y by z.
    #[default]
    Box,
    /// An ellipsoid within that box.
    Sphere,
    /// Mist lying on the bottom of the box, thinning upwards over its height.
    Ground,
}
choices!(VolumeShape {
    Box,
    Sphere,
    Ground
});

/// A medium filling a shape.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Volume3d {
    #[serde(default)]
    pub placement: crate::nodes::Placement,
    /// A NanoVDB file (.nvdb) whose density grid fills the box in place of its shape and
    /// noise (empty: none).
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub shape: VolumeShape,
    pub size_x: Scalar,
    pub size_y: Scalar,
    pub size_z: Scalar,
    /// How thick it is: light going 100 pixels through it is dimmed to e^-density.
    pub density: Scalar,
    /// The colour of the light it scatters (linear RGB).
    pub colour: Track3,
    /// The share of the light it stops that it swallows rather than scatters (0 white
    /// smoke, 1 black soot).
    pub absorption: Scalar,
    /// Which way it scatters light: towards where the light was going (up to 1: haze in
    /// a sunbeam glows looking towards the sun), evenly (0) or back (down to -1).
    pub forward: Scalar,
    /// How much noise breaks it into wisps and clumps (0: even).
    pub noise: Scalar,
    /// The size of the noise's largest clumps in pixels.
    pub noise_size: Scalar,
    /// Layers of finer noise over the largest (1 to 6).
    pub detail: Scalar,
    /// How fast the noise drifts, in pixels a second along x, y and z.
    pub drift_x: Scalar,
    pub drift_y: Scalar,
    pub drift_z: Scalar,
    /// How far in from its edges it fades, as a share of its half size.
    pub softness: Scalar,
    /// Light it gives off itself, as glowing gas does (0: none): a slab 100 pixels thick
    /// at its density glows about this bright, more where it is denser.
    #[serde(default = "zero")]
    pub glow: Scalar,
    /// The colour it glows away from its middle (linear RGB), as hydrogen's red in a
    /// nebula's outskirts.
    #[serde(default = "thin_glow")]
    pub glow_colour: Track3,
    /// The colour it glows towards its middle, as oxygen's teal at a nebula's hot heart.
    #[serde(default = "core_glow")]
    pub core_colour: Track3,
    /// How far the noise is drawn out into filaments and sheets instead of puffs (0 to 1),
    /// as glowing gas and torn smoke are.
    #[serde(default = "zero")]
    pub wisps: Scalar,
    /// How far its noise turns about its own y axis at its middle, in degrees (0: none),
    /// drawing it round into spiral arms as a galaxy's or a swirling disk's.
    #[serde(default = "zero")]
    pub swirl: Scalar,
    /// How fast the swirl falls away from the middle towards the rim (1: evenly; more:
    /// only near the middle).
    #[serde(default = "one")]
    pub swirl_falloff: Scalar,
    /// The colour its glow takes at its very heart, past Core colour: white-hot round the
    /// stars that light a nebula (above 1, it blooms).
    #[serde(default = "heart_glow")]
    pub heart_colour: Track3,
    /// How strongly finer layers of noise break it up where the camera comes near enough
    /// to see them (0: none; far away it is unchanged). Files made before it read 0.
    #[serde(default = "zero")]
    pub fine_detail: Scalar,
    /// Glow is how bright the gas looks where it is thick (1: about full brightness, at any
    /// Density), thin wisps in proportion to how much gas the eye looks through. Off: the
    /// light it gives off per 100 pixels, whatever its density (files made before it).
    #[serde(default)]
    pub glow_by_thickness: bool,
    /// The share of its room its noise leaves gas in (1: all of it, as before): lower keeps
    /// only the densest clumps, with clear space between them, so flying through it shows
    /// clouds near and far instead of an even haze.
    #[serde(default = "one")]
    pub coverage: Scalar,
    /// How brightly it glows its own colours where the scene's lights reach it, as gas
    /// round hot young stars does (0: not at all): it rises with the light falling on it
    /// and levels off at Lit glow where fully lit (opaque gas then shows Lit glow x its
    /// colour); the sides of its clouds facing the lights shine, the far sides, shaded by
    /// the gas itself, stay dark.
    #[serde(default = "zero")]
    pub lit_glow: Scalar,
    /// How far a slow noise turns its glow's hues from place to place (0: not at all, 1:
    /// all the way round), for gas of many colours.
    #[serde(default = "zero")]
    pub hue_spread: Scalar,
    /// How far slow noise tears its outline inwards (0: its shape's own smooth outline,
    /// 1: torn up to half the way in), so a sphere or box of gas does not show as one:
    /// the clouds end in ragged edges, as real ones do.
    #[serde(default = "zero")]
    pub ragged: Scalar,
    /// The share of its shape, from the middle out, that is empty (0: none, up to 0.95):
    /// a cavity with walls, as the young stars at a nebula's heart blow out of their gas
    /// and light from inside. The walls fade in over the last part of the way out.
    #[serde(default = "zero")]
    pub hollow: Scalar,
    /// Spiral arms gathering its gas, as a galaxy's do (0: none, up to 8), lying in the
    /// volume's own x-z plane round its y axis: logarithmic spirals as tightly wound as Arm
    /// pitch says (degrees between an arm and a circle: small wraps them round many times,
    /// large opens them out), each about Arm width of the room between arms wide, with
    /// Between arms of the gas left between them. Its noise bends the arms, so they branch
    /// and fray instead of running as perfect curves; stars born in it follow them.
    #[serde(default)]
    pub arms: u32,
    #[serde(default = "arm_pitch")]
    pub arm_pitch: Scalar,
    #[serde(default = "arm_width")]
    pub arm_width: Scalar,
    #[serde(default = "between_arms")]
    pub between_arms: Scalar,
    /// Steps along each ray through the volumes in the viewer (8 to 512).
    #[serde(default = "sixty_four")]
    pub preview_steps: u32,
    /// Steps along each ray through the volumes in output renders (8 to 512); path
    /// tracing does not step.
    #[serde(default = "one_twenty_eight")]
    pub final_steps: u32,
    /// Which noise; the same seed always gives the same clumps.
    #[serde(default)]
    pub seed: u32,
}

fn zero() -> Scalar {
    0.0.into()
}
fn one() -> Scalar {
    1.0.into()
}
fn arm_pitch() -> Scalar {
    18.0.into()
}
fn arm_width() -> Scalar {
    0.35.into()
}
fn between_arms() -> Scalar {
    0.15.into()
}
fn heart_glow() -> Track3 {
    [1.8, 1.7, 1.5].into()
}
fn sixty_four() -> u32 {
    64
}
fn one_twenty_eight() -> u32 {
    128
}
fn thin_glow() -> Track3 {
    [1.0, 0.25, 0.3].into()
}
fn core_glow() -> Track3 {
    [0.3, 0.85, 0.8].into()
}
pub static VOLUME_3D: NodeType = NodeType {
    type_id: "volume_3d",
    version: 1,
    label: "Volume",
    description: "Smoke, mist, haze or dust filling a shape in a 3D scene: a see-through medium that the scene's lights shine into and through, so it glows where it is lit, is dark where objects shade it (light shafts through haze) and dims what is behind it. Shape box fills a box size_x by size_y by size_z pixels, sphere the ellipsoid within it, and ground lies on the box's bottom and thins upwards over its height, as mist on a field. Density is how thick it is (light going 100 pixels through it is dimmed to e to the minus density); Colour is the colour of the light it scatters, and Absorption the share it swallows instead (0 white smoke, 1 black soot). Forward sets which way it scatters: up to 1 most light goes on the way it was going, so haze glows looking towards the light, 0 evenly, below 0 back. Noise breaks it into wisps and clumps, Noise size pixels across at the largest, with Detail layers of finer noise, drifting at drift_x, drift_y and drift_z pixels a second; Softness fades it in from its edges, and Ragged tears its outline inwards with slow noise so its shape does not show; Hollow empties that share of it from the middle out, a cavity with walls (as young stars blow out of a nebula's heart); Seed picks the noise. Wisps (0 to 1) draws the noise out into stretched filaments and sheets instead of puffs, as glowing gas and torn smoke are (it costs about twice the noise). Glow makes it give off light itself, as the gas of a nebula does, in proportion to how dense it is at each point: a slab 100 pixels thick glows about Glow bright; it glows Core colour towards its middle and Glow colour farther out (oxygen's teal at a nebula's hot heart and hydrogen's red in its outskirts, by default). Heart colour is the colour at its very middle, past Core colour (white-hot round the stars that light a nebula; above 1 it blooms). Swirl turns its noise about the volume's own y axis by that many degrees at its middle, less towards the rim by Swirl falloff (1 evenly, more only near the middle), drawing it round as a swirling disk's; key it to set it turning. Arms (1 to 8) gathers the gas into a galaxy's spiral arms in the volume's x-z plane, as tightly wound as Arm pitch (degrees), Arm width of the room between arms wide, with Between arms of the gas between them; the noise frays them. Preview steps and Final steps are the steps along each ray through the volumes in the viewer and in output renders (8 to 512; the most any volume in the scene asks for is used; path tracing does not step). Glowing light needs no scene light, is seen in front of and through the rest of the medium, and lights nothing else. It is placed like any part of the scene (position 0 is the frame's middle at depth 0) and casts no shadows on objects. Outputs a scene.",
    inputs: &[],
    optional: &[],
    output: PortKind::Scene,
    parameters: &[
        other("placement", ParameterKind::Placement, "transform"),
        other("shape", ParameterKind::VolumeShape, "what it fills"),
        scalar("size_x", "pixels", 1.0, 1_000_000.0, 600.0),
        scalar("size_y", "pixels", 1.0, 1_000_000.0, 400.0),
        scalar("size_z", "pixels", 1.0, 1_000_000.0, 600.0),
        other("file", ParameterKind::FilePath, "NanoVDB file"),
        scalar("density", "per 100 pixels", 0.0, 100.0, 0.5),
        other("colour", ParameterKind::Colour3, "linear RGB"),
        scalar("absorption", "factor", 0.0, 1.0, 0.0),
        scalar("forward", "factor", -0.95, 0.95, 0.3),
        scalar("noise", "factor", 0.0, 1.0, 0.6),
        scalar("noise_size", "pixels", 1.0, 1_000_000.0, 150.0),
        scalar("detail", "layers", 1.0, 6.0, 4.0),
        scalar("drift_x", "pixels a second", -100_000.0, 100_000.0, 0.0),
        scalar("drift_y", "pixels a second", -100_000.0, 100_000.0, 0.0),
        scalar("drift_z", "pixels a second", -100_000.0, 100_000.0, 0.0),
        scalar("softness", "factor", 0.0, 1.0, 0.3),
        scalar("wisps", "factor", 0.0, 1.0, 0.0),
        scalar("swirl", "degrees", -36_000.0, 36_000.0, 0.0),
        scalar("swirl_falloff", "factor", 0.05, 16.0, 1.0),
        other("heart_colour", ParameterKind::Colour3, "linear RGB"),
        scalar("fine_detail", "factor", 0.0, 1.0, 1.0),
        scalar("coverage", "share", 0.0, 1.0, 1.0),
        scalar("lit_glow", "factor", 0.0, 100.0, 0.0),
        scalar("hue_spread", "factor", 0.0, 1.0, 0.0),
        scalar("ragged", "factor", 0.0, 1.0, 0.0),
        scalar("hollow", "share", 0.0, 0.95, 0.0),
        integer("arms", "arms", 0, 8, 0),
        scalar("arm_pitch", "degrees", 3.0, 80.0, 18.0),
        scalar("arm_width", "share", 0.05, 1.0, 0.35),
        scalar("between_arms", "share", 0.0, 1.0, 0.15),
        Parameter {
            default: 1.0,
            ..other(
                "glow_by_thickness",
                ParameterKind::Boolean,
                "glow as brightness where thick",
            )
        },
        integer("preview_steps", "steps", 8, 512, 64),
        integer("final_steps", "steps", 8, 512, 128),
        scalar("glow", "factor", 0.0, 1000.0, 0.0),
        other("glow_colour", ParameterKind::Colour3, "linear RGB"),
        other("core_colour", ParameterKind::Colour3, "linear RGB"),
        other("seed", ParameterKind::Seed, "integer"),
    ],
};

node!(
    Volume3d,
    VOLUME_3D,
    [
        size_x,
        size_y,
        size_z,
        density,
        absorption,
        forward,
        noise,
        noise_size,
        detail,
        drift_x,
        drift_y,
        drift_z,
        softness,
        wisps,
        swirl,
        swirl_falloff,
        fine_detail,
        coverage,
        lit_glow,
        hue_spread,
        ragged,
        hollow,
        arm_pitch,
        arm_width,
        between_arms,
        glow
    ]
);
