//! Art-directed, editable compositions. Particles support a subject, rather than
//! serving as the entire demonstration. No raster artwork or external fonts.
use super::design::Design;
use super::*;
use veylvik_document::{BlendMode, GradientMode};
struct Art {
    doc: Composition,
}
impl Art {
    fn node(&mut self, name: &str, op: Operation, inputs: &[(&str, NodeId)]) -> NodeId {
        add(&mut self.doc, name, op, inputs)
    }
    fn solid(&mut self, name: &str, color: [f32; 4]) -> NodeId {
        self.node(
            name,
            Operation::Solid(veylvik_document::nodes::Solid { color }),
            &[],
        )
    }
    fn path(&mut self, name: &str, commands: Vec<PathCommand>) -> NodeId {
        self.node(
            name,
            Operation::Path(veylvik_document::nodes::Path {
                tracked_at: None,
                geometry: PathMask {
                    keys: vec![],
                    fill_rule: FillRule::NonZero,
                    commands,
                },
                ..veylvik_document::nodes::Path::filled(Default::default())
            }),
            &[],
        )
    }
    fn mask(&mut self, name: &str, image: NodeId, mask: NodeId) -> NodeId {
        self.node(
            name,
            Operation::Mask(veylvik_document::nodes::Mask {}),
            &[("image", image), ("mask", mask)],
        )
    }
    fn over(&mut self, name: &str, bg: NodeId, fg: NodeId) -> NodeId {
        self.node(
            name,
            Operation::Merge(veylvik_document::nodes::Merge {}),
            &[("background", bg), ("foreground", fg)],
        )
    }
    fn plus(&mut self, name: &str, bg: NodeId, fg: NodeId, amount: f32) -> NodeId {
        self.node(
            name,
            Operation::Blend(veylvik_document::nodes::Blend {
                mode: BlendMode::Add,
                opacity: amount.into(),
            }),
            &[("background", bg), ("foreground", fg)],
        )
    }
    fn blur(&mut self, image: NodeId, r: f32) -> NodeId {
        self.node(
            "Soft diffusion",
            Operation::Blur(veylvik_document::nodes::Blur {
                radius: r.into(),
                filter: Default::default(),
            }),
            &[("image", image)],
        )
    }
    fn glow(&mut self, image: NodeId, r: f32) -> NodeId {
        let a = self.blur(image, r);
        let b = self.blur(a, r * 0.5);
        self.plus("Radiant halo", image, b, 0.8)
    }
    fn tint(&mut self, name: &str, image: NodeId, low: [f32; 4], high: [f32; 4]) -> NodeId {
        self.node(
            name,
            Operation::Colorize(veylvik_document::nodes::Colorize { low, high }),
            &[("image", image)],
        )
    }
    fn ellipse(
        &mut self,
        name: &str,
        x: Scalar,
        y: Scalar,
        rx: Scalar,
        ry: Scalar,
        f: f32,
    ) -> NodeId {
        self.node(
            name,
            Operation::Ellipse(veylvik_document::nodes::Ellipse {
                x,
                y,
                radius_x: rx,
                radius_y: ry,
                feather: f.into(),
                ..Default::default()
            }),
            &[],
        )
    }
    fn gradient(&mut self, name: &str, start: f32, end: f32) -> NodeId {
        self.node(
            name,
            Operation::Gradient(veylvik_document::nodes::Gradient {
                mode: GradientMode::Linear,
                start_x: 0.0.into(),
                start_y: start.into(),
                end_x: 0.0.into(),
                end_y: end.into(),
            }),
            &[],
        )
    }
    fn palette(
        &mut self,
        name: &str,
        start: f32,
        end: f32,
        low: [f32; 4],
        high: [f32; 4],
    ) -> NodeId {
        let g = self.gradient(name, start, end);
        self.tint(name, g, low, high)
    }
    fn move_art(
        &mut self,
        name: &str,
        image: NodeId,
        offset: [Scalar; 2],
        scale: [Scalar; 2],
        angle: Scalar,
        pivot: [f32; 2],
    ) -> NodeId {
        self.node(
            name,
            Operation::Affine(veylvik_document::nodes::Affine {
                x: offset[0].clone(),
                y: offset[1].clone(),
                scale_x: scale[0].clone(),
                scale_y: scale[1].clone(),
                rotation: angle,
                pivot_x: pivot[0].into(),
                pivot_y: pivot[1].into(),
                ..Default::default()
            }),
            &[("image", image)],
        )
    }
    fn noise(&mut self, scale: f32, seed: u32) -> NodeId {
        self.node(
            "Animated material turbulence",
            Operation::FractalNoise(veylvik_document::nodes::FractalNoise {
                seed,
                scale: scale.into(),
                octaves: 4.0.into(),
                roughness: 0.58.into(),
                evolution: cycle(0.0, 1.8),
            }),
            &[],
        )
    }
    fn displace(&mut self, name: &str, image: NodeId, map: NodeId, x: f32, y: f32) -> NodeId {
        self.node(
            name,
            Operation::Displace(veylvik_document::nodes::Displace {
                x: x.into(),
                y: y.into(),
            }),
            &[("image", image), ("map", map)],
        )
    }
    /// The template's headline as white letters that enter and leave.
    fn text(&mut self, look: &Design) -> NodeId {
        super::design::title(&mut self.doc, look).letters
    }
    /// The same headline in its own colours.
    fn coloured(&mut self, look: &Design) -> NodeId {
        super::design::title(&mut self.doc, look).coloured
    }
    fn atmosphere(
        &mut self,
        bg: NodeId,
        color: [f32; 4],
        x: f32,
        y: f32,
        rx: f32,
        ry: f32,
    ) -> NodeId {
        let ink = self.solid("Atmosphere color", color);
        let shape = self.ellipse(
            "Atmosphere falloff",
            x.into(),
            y.into(),
            rx.into(),
            ry.into(),
            rx * 0.7,
        );
        let light = self.mask("Atmosphere", ink, shape);
        self.plus("Atmospheric light", bg, light, 0.6)
    }
    fn material(&mut self, mask: NodeId, palette: NodeId) -> NodeId {
        self.mask("Material inside lettering", palette, mask)
    }
}
fn outline(a: &mut Art, mask: NodeId, dx: f32, dy: f32, color: [f32; 4]) -> NodeId {
    let shifted = a.node(
        "Bevel offset",
        Operation::Transform(veylvik_document::nodes::Transform {
            x: dx.into(),
            y: dy.into(),
        }),
        &[("image", mask)],
    );
    let diff = a.node(
        "Bevel edge",
        Operation::CombineMask(veylvik_document::nodes::CombineMask {
            mode: veylvik_document::MaskMode::Subtract,
        }),
        &[("mask", mask), ("other", shifted)],
    );
    let ink = a.solid("Bevel light", color);
    a.mask("Polished edge", ink, diff)
}
fn gold_fire(a: &mut Art, bg: NodeId, with_fire: bool, look: &Design) -> Result<NodeId> {
    let mask = a.text(look);
    let bg = a.atmosphere(bg, [0.12, 0.012, 0.001, 1.0], 480.0, 300.0, 320.0, 130.0);
    let face = a.node(
        "Polished gold studio reflections",
        Operation::Material(veylvik_document::nodes::Material {
            smooth_edges: true,
            brushing: Default::default(),
            colours: None,
            optics: None,
            studio: Default::default(),
            kind: veylvik_document::MaterialKind::Gold,
            scale: 180.0.into(),
            bevel: 5.0.into(),
            roughness: 0.15.into(),
            lighting: cycle(0.0, 0.12),
            grain: 0.65.into(),
            emission: 1.0.into(),
            shot: 1.0.into(),
            normal_strength: 1.0.into(),
            height_depth: 4.0.into(),
            normal_directx: false,
            brush_angle: 0.0.into(),
            ridges: 0.0.into(),
            imperfections: 0.0.into(),
        }),
        &[("image", mask)],
    );
    let mut extrusion = a.solid("Transparent depth", [0.0; 4]);
    let bronze = a.solid("Bronze sides", [0.16, 0.045, 0.003, 1.0]);
    let side = a.mask("Metal side face", bronze, mask);
    for i in (1..=5).rev() {
        let shifted = a.node(
            "Extruded gold depth",
            Operation::Transform(veylvik_document::nodes::Transform {
                x: (i as f32 * 1.5).into(),
                y: (i as f32 * 2.0).into(),
            }),
            &[("image", side)],
        );
        extrusion = a.over("Layered depth", extrusion, shifted);
    }
    let rim = outline(a, mask, 2.0, 3.0, [3.0, 1.9, 0.55, 1.0]);
    let face = a.plus("Gold bevel highlights", face, rim, 0.8);
    let face = a.over("Isolated metallic lettering", extrusion, face);
    if !with_fire {
        return Ok(face);
    }
    a.doc.output = face;
    let shine = veylvik_document::presets::builtin::build("metallic_shine")?.instantiate(
        &a.doc,
        &[("input_1".into(), face)].into(),
        Some(NodePosition { x: 0.0, y: 1200.0 }),
    )?;
    a.doc = Document::new(a.doc.clone())?.prepare(0, &shine.commands)?;
    let face = shine.output;
    let fire = a.node(
        "Fire · rising turbulent volume",
        Operation::Fire(veylvik_document::nodes::Fire {
            seed: 297,
            x: 480.0.into(),
            y: 340.0.into(),
            width: 660.0.into(),
            height: 295.0.into(),
            evolution: Scalar::Linear {
                keys: vec![
                    Key {
                        time: Time { ticks: 0, rate: 1 },
                        value: 0.0,
                        segment: None,
                    },
                    Key {
                        time: Time { ticks: 4, rate: 1 },
                        value: 4.0,
                        segment: None,
                    },
                ],
            },
            intensity: 1.1.into(),
            turbulence: 1.4.into(),
        }),
        &[],
    );
    let halo = a.blur(fire, 6.0);
    let fire = a.plus("Subtle fire scattering", fire, halo, 0.12);
    let bg = a.plus("Fire behind gold", bg, fire, 0.9);
    let face = a.over("Shining gold over flame", bg, face);
    // Ground reflection is deliberately dim and blurred, giving the title weight.
    let reflection = a.move_art(
        "Inverted reflection",
        face,
        [0.0.into(), 110.0.into()],
        [1.0.into(), (-0.35).into()],
        0.0.into(),
        [480.0, 340.0],
    );
    let reflection = a.blur(reflection, 2.0);
    Ok(a.plus("Smoky reflected light", face, reflection, 0.10))
}
fn sand(a: &mut Art, bg: NodeId, look: &Design) -> NodeId {
    let mask = a.text(look);
    let noise = a.noise(3.5, 47);
    let grain = a.tint(
        "Sand grain color",
        noise,
        [0.07, 0.025, 0.006, 1.0],
        [1.3, 0.65, 0.18, 1.0],
    );
    let text = a.material(mask, grain);
    let rim = outline(a, mask, 2.0, 3.0, [1.8, 0.95, 0.3, 1.0]);
    let text = a.plus("Sandstone relief", text, rim, 0.6);
    let bg = a.atmosphere(bg, [0.13, 0.04, 0.007, 1.0], 480.0, 340.0, 350.0, 160.0);
    let bg = a.over("Carved sand title", bg, text);
    let dunes = a.ellipse(
        "Wind carved dune",
        490.0.into(),
        490.0.into(),
        520.0.into(),
        90.0.into(),
        25.0,
    );
    let ink = a.palette(
        "Dune material",
        400.0,
        540.0,
        [0.15, 0.06, 0.015, 1.0],
        [0.012, 0.004, 0.001, 1.0],
    );
    let dunes = a.mask("Sand dune", ink, dunes);
    a.over("Dune foreground", bg, dunes)
}
fn winter(a: &mut Art, bg: NodeId, look: &Design) -> NodeId {
    let bg = a.atmosphere(bg, [0.015, 0.12, 0.3, 1.0], 480.0, 270.0, 360.0, 220.0);
    let mut peaks = vec![];
    polygon(
        &mut peaks,
        &[
            [0.0, 470.0],
            [140.0, 340.0],
            [240.0, 420.0],
            [360.0, 320.0],
            [510.0, 440.0],
            [670.0, 335.0],
            [850.0, 425.0],
            [960.0, 360.0],
            [960.0, 540.0],
            [0.0, 540.0],
        ],
    );
    let shape = a.path("Distant mountain silhouettes", peaks);
    let ink = a.palette(
        "Cold mountains",
        320.0,
        540.0,
        [0.08, 0.17, 0.29, 1.0],
        [0.004, 0.015, 0.04, 1.0],
    );
    let mountains = a.mask("Mountain material", ink, shape);
    let bg = a.over("Winter landscape", bg, mountains);
    let mask = a.text(look);
    let noise = a.noise(9.0, 982);
    let frost = a.tint(
        "Crystalline ice",
        noise,
        [0.025, 0.12, 0.3, 1.0],
        [0.45, 0.85, 1.3, 1.0],
    );
    let text = a.material(mask, frost);
    let edge = outline(a, mask, -2.0, 4.0, [1.5, 1.8, 2.0, 1.0]);
    let text = a.plus("Frosted bevel", text, edge, 0.8);
    a.over("Frozen title", bg, text)
}
fn nova(a: &mut Art, bg: NodeId, look: &Design) -> NodeId {
    let outer = a.ellipse(
        "Nova outer disk",
        480.0.into(),
        265.0.into(),
        155.0.into(),
        155.0.into(),
        5.0,
    );
    let inner = a.ellipse(
        "Nova eclipse",
        480.0.into(),
        265.0.into(),
        142.0.into(),
        142.0.into(),
        3.0,
    );
    let ring = a.node(
        "Plasma rim",
        Operation::CombineMask(veylvik_document::nodes::CombineMask {
            mode: veylvik_document::MaskMode::Subtract,
        }),
        &[("mask", outer), ("other", inner)],
    );
    let turbulence = a.noise(40.0, 71);
    let ring = a.displace("Unstable plasma", ring, turbulence, 14.0, 14.0);
    let fire = a.palette(
        "Cosmic temperature",
        100.0,
        430.0,
        [0.15, 0.4, 2.5, 1.0],
        [2.0, 0.03, 0.5, 1.0],
    );
    let ring = a.mask("Radiant plasma", fire, ring);
    let ring = a.glow(ring, 15.0);
    let bg = a.atmosphere(bg, [0.12, 0.007, 0.2, 1.0], 480.0, 265.0, 230.0, 200.0);
    let bg = a.plus("Nova corona", bg, ring, 1.0);
    let text = a.coloured(look);
    a.over("Nova title", bg, text)
}
fn atmosphere_plate(a: &mut Art, id: &str) -> NodeId {
    let sky = a.palette(
        "Sky gradient",
        0.0,
        540.0,
        if id == "light_smoke" {
            [0.008, 0.016, 0.03, 1.0]
        } else {
            [0.08, 0.18, 0.32, 1.0]
        },
        if id == "light_smoke" {
            [0.04, 0.06, 0.09, 1.0]
        } else {
            [0.5, 0.58, 0.63, 1.0]
        },
    );
    let mut commands = vec![];
    polygon(
        &mut commands,
        &[
            [0.0, 470.0],
            [130.0, 420.0],
            [260.0, 455.0],
            [450.0, 390.0],
            [650.0, 450.0],
            [800.0, 400.0],
            [960.0, 450.0],
            [960.0, 540.0],
            [0.0, 540.0],
        ],
    );
    let ground = a.path("Distant terrain", commands);
    let ink = a.solid("Terrain silhouette", [0.025, 0.045, 0.052, 1.0]);
    let ground = a.mask("Distant landscape", ink, ground);
    let mut plate = a.over("Sky and horizon", sky, ground);
    if matches!(id, "fog_layer" | "drifting_fog") {
        let mut trees = vec![];
        for i in 0..12 {
            let x = i as f32 * 86.0;
            let h = 60.0 + (i % 3) as f32 * 22.0;
            polygon(
                &mut trees,
                &[[x, 470.0 - h], [x - 24.0, 485.0], [x + 24.0, 485.0]],
            );
        }
        let trees = a.path("Trees behind fog", trees);
        let ink = a.solid("Tree silhouettes", [0.008, 0.025, 0.027, 1.0]);
        let trees = a.mask("Forest depth", ink, trees);
        plate = a.over("Forest before atmosphere", plate, trees);
    }
    plate
}
pub(super) fn build(id: &str) -> Result<Scene> {
    let look = super::looks::design(id);
    let mut doc = veylvik_document::blank(960, 540, Time::new(super::design::RATE, 1)?)?;
    doc.frame_count = (super::design::LENGTH * super::design::RATE as f32) as u32;
    doc.nodes.clear();
    let mut a = Art { doc };
    let mut bg = super::design::backdrop(&mut a.doc, &look);
    let kicker = super::design::kicker(&mut a.doc, &look);
    if let Some(kicker) = kicker {
        bg = a.over("Backdrop and small line", bg, kicker);
    }
    let optics = matches!(
        id,
        "surface_reflection"
            | "condensation"
            | "clear_glass"
            | "frosted_glass_material"
            | "sun_glints"
            | "metal_patina"
    );
    let environment = if optics {
        let sky = atmosphere_plate(&mut a, "clouds");
        let clouds = a.node(
            "Animated reflection clouds",
            Operation::Atmosphere(veylvik_document::nodes::Atmosphere {
                kind: veylvik_document::AtmosphereKind::Clouds,
                seed: 397,
                x: 480.0.into(),
                y: 420.0.into(),
                width: 1000.0.into(),
                height: 450.0.into(),
                evolution: Scalar::Linear {
                    keys: vec![
                        Key {
                            time: Time::new(0, 1)?,
                            value: 0.0,
                            segment: None,
                        },
                        Key {
                            time: Time::new(4, 1)?,
                            value: 4.0,
                            segment: None,
                        },
                    ],
                },
                density: 4.0.into(),
                detail: 1.0.into(),
                lighting: 1.0.into(),
            }),
            &[],
        );
        a.over("Cloud reflection environment", sky, clouds)
    } else {
        bg
    };
    let before = match id {
        "condensation" => {
            let letters = a.text(&look);
            a.mask("Animated sky inside letters", environment, letters)
        }
        "surface_reflection" | "sun_glints" | "metal_patina" => {
            let mask = a.text(&look);
            a.node(
                "Polished base material",
                Operation::Material(veylvik_document::nodes::Material {
                    smooth_edges: true,
                    brushing: Default::default(),
                    colours: None,
                    optics: None,
                    studio: Default::default(),
                    kind: if id == "metal_patina" {
                        veylvik_document::MaterialKind::Bronze
                    } else {
                        veylvik_document::MaterialKind::Gold
                    },
                    scale: 180.0.into(),
                    bevel: 5.0.into(),
                    roughness: 0.15.into(),
                    lighting: cycle(0.0, 0.12),
                    grain: 0.35.into(),
                    emission: 1.0.into(),
                    shot: 1.0.into(),
                    normal_strength: 1.0.into(),
                    height_depth: 4.0.into(),
                    normal_directx: false,
                    brush_angle: 0.0.into(),
                    ridges: 0.0.into(),
                    imperfections: 0.0.into(),
                }),
                &[("image", mask)],
            )
        }
        // Glass and water show what is behind them: they bend the lights of the backdrop.
        "water_drips" | "clear_glass" | "frosted_glass_material" => a.text(&look),
        "wet_drips" => {
            if let Some(kicker) = kicker {
                bg = a.over("Backdrop and small line", environment, kicker);
            } else {
                bg = environment;
            }
            a.text(&look)
        }
        id if veylvik_document::presets::builtin::category(id) == "Materials" => a.text(&look),
        id if veylvik_document::presets::builtin::category(id) == "Atmosphere" => {
            let plate = atmosphere_plate(&mut a, id);
            let plate = match kicker {
                Some(kicker) => a.over("Landscape and small line", plate, kicker),
                None => plate,
            };
            let title = a.coloured(&look);
            a.over("Title in the landscape", plate, title)
        }
        "embers" => gold_fire(&mut a, bg, true, &look)?,
        "metallic_shine" => gold_fire(&mut a, bg, false, &look)?,
        "fireflies" | "liquid_shimmer" => a.text(&look),
        "dust_motes" => sand(&mut a, bg, &look),
        "snowfall" => winter(&mut a, bg, &look),
        "starfield" => nova(&mut a, bg, &look),
        _ => unreachable!(),
    };
    let backdrop = if veylvik_document::presets::builtin::category(id) == "Atmosphere" {
        before
    } else {
        bg
    };
    a.doc.nodes.get_mut(&backdrop).unwrap().scene_background = true;
    a.doc.output = before;
    let liquid = matches!(
        id,
        "condensation" | "fireflies" | "liquid_shimmer" | "wet_drips" | "water_drips"
    );
    let preset_id = if matches!(id, "fireflies" | "liquid_shimmer") {
        "wet_drips"
    } else {
        id
    };
    let mut preset = veylvik_document::presets::builtin::build(preset_id)?;
    if id == "fireflies" {
        for node in preset.nodes.values_mut() {
            if let Operation::Colorize(tint) = &mut node.operation {
                tint.high = [0.025, 0.12, 0.006, 1.0];
            }
        }
        if let Some(control) = preset.group.controls.get_mut("liquid_colour") {
            control.default = serde_json::json!([0.025, 0.12, 0.006, 1.0]);
        }
    }
    let instance = preset.instantiate(
        &a.doc,
        &preset
            .group
            .inputs
            .iter()
            .map(|(key, input)| {
                let node = match input.label.as_str() {
                    "Reflection scene" => environment,
                    "Background to refract" => bg,
                    _ => before,
                };
                (key.clone(), node)
            })
            .collect(),
        Some(NodePosition { x: 0.0, y: 1500.0 }),
    )?;
    let document = Document::new(a.doc)?;
    let mut composition = document.prepare(0, &instance.commands)?;
    composition.output = instance.output;
    let before = if liquid
        || id == "metallic_shine"
        || id == "sun_glints"
        || veylvik_document::presets::builtin::category(id) == "Materials"
    {
        let mut a = Art { doc: composition };
        let before = a.over("Original lettering over background", bg, before);
        a.doc.output = a.over("Finished lettering over background", bg, instance.output);
        composition = a.doc;
        before
    } else {
        before
    };
    composition.validate()?;
    Ok(Scene {
        composition,
        before,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drips_follow_editable_text_instead_of_fixed_coordinates() {
        let scene = build("liquid_shimmer").unwrap();
        let doc = &scene.composition;
        let drip = doc
            .nodes
            .values()
            .find(|n| matches!(n.operation, Operation::Drip(_)))
            .unwrap();
        assert!(matches!(
            doc.nodes[&drip.inputs["image"]].operation,
            Operation::Text(_)
        ));
        let evolution = drip.operation.scalar("evolution").unwrap();
        assert_eq!(evolution.at(Time::new(0, 1).unwrap()).unwrap(), 0.0);
        assert_eq!(evolution.at(Time::new(4, 1).unwrap()).unwrap(), 4.0);
    }
}
