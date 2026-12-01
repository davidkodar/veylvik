//! The look of every template: a backdrop, a headline that enters, holds and leaves in its
//! own way, and a small spaced-out line between two rules. Authored on the 960 x 540 canvas.
use super::add;
use serde_json::{Value, json};
use veylvik_document::{Composition, NodeId, Operation, registry};

/// How long every template runs, in seconds: twice the four-second loops of the library's
/// effects, so a template loops without a seam.
pub(super) const LENGTH: f32 = 8.0;
pub(super) const RATE: i64 = 24;
/// When the headline starts to arrive, and when everything has left again.
const ARRIVE: f32 = 0.3;
const GONE: f32 = 7.55;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Font {
    Heavy,
    Light,
    Condensed,
    Serif,
    SerifItalic,
    Mono,
}
impl Font {
    fn source(self) -> &'static str {
        match self {
            Self::Heavy => "heavy",
            Self::Light => "light",
            Self::Condensed => "condensed",
            Self::Serif => "serif",
            Self::SerifItalic => "serif_italic",
            Self::Mono => "mono",
        }
    }
    /// About how wide a capital is, as a share of the size.
    fn width(self) -> f32 {
        match self {
            Self::Heavy => 0.78,
            Self::Light => 0.64,
            Self::Condensed => 0.4,
            Self::Serif | Self::SerifItalic => 0.66,
            Self::Mono => 0.6,
        }
    }
}

/// How the headline arrives (and, reversed, leaves).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Entrance {
    /// Letters rise into place out of a blur, first to last.
    Rise,
    /// The whole word comes into focus while its spacing closes up.
    Focus,
    /// Letters spring up from nothing in a random order.
    Scatter,
    /// Letters drop in from above and settle with a little overshoot.
    Drop,
    /// Words slide in from the left, one after another.
    Slide,
    /// Letters open out from the middle of the word.
    Unfold,
    /// Letters appear one at a time, as typed.
    Type,
    /// A bright edge sweeps across and leaves the word behind it.
    Wipe,
    /// Letters swing into place, turning as they come, from both ends in.
    Swing,
    /// Letters rise in and the word keeps travelling sideways, `pixels` over the length.
    Glide(f32),
}

impl Entrance {
    pub(super) fn phrase(self) -> &'static str {
        match self {
            Self::Rise => "rises into place letter by letter out of a blur",
            Self::Focus => "comes into focus as its spacing closes up",
            Self::Scatter => "springs up from nothing in a random order",
            Self::Drop => "drops in letter by letter and settles",
            Self::Slide => "slides in word by word",
            Self::Unfold => "opens out from its middle",
            Self::Type => "is typed out a letter at a time",
            Self::Wipe => "is revealed by a sweeping bright edge",
            Self::Swing => "swings into place from both ends",
            Self::Glide(_) => "rises in and keeps drifting sideways",
        }
    }
}
#[derive(Clone, Copy)]
pub(super) enum Backdrop {
    /// A dark room: a graded wall with a pool of coloured light drifting slowly across it.
    Studio {
        top: [f32; 3],
        bottom: [f32; 3],
        pool: [f32; 3],
    },
    /// Warm paper with a fine grain.
    Paper { tone: [f32; 3] },
    /// A sky over a low horizon line that glows.
    Horizon {
        sky: [f32; 3],
        low: [f32; 3],
        glow: [f32; 3],
    },
    /// Dark, with soft out-of-focus lights drifting past.
    Bokeh {
        base: [f32; 3],
        lights: [[f32; 3]; 3],
    },
    /// Dark glass with fine horizontal lines.
    Lines { base: [f32; 3], line: [f32; 3] },
    /// Plain black: the effect paints the light.
    Void,
}

impl Backdrop {
    pub(super) fn phrase(self) -> &'static str {
        match self {
            Self::Studio { .. } => "in a dark room with a slowly moving pool of light",
            Self::Paper { .. } => "on grained paper",
            Self::Horizon { .. } => "above a glowing horizon",
            Self::Bokeh { .. } => "in front of drifting out-of-focus lights",
            Self::Lines { .. } => "on a lined screen",
            Self::Void => "in the dark",
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Design {
    pub headline: &'static str,
    pub kicker: &'static str,
    pub font: Font,
    pub entrance: Entrance,
    /// The headline's colour at its top and at its foot.
    pub ink: [[f32; 3]; 2],
    /// The small line and its rules.
    pub accent: [f32; 3],
    pub backdrop: Backdrop,
    /// The headline's middle on the 960 x 540 canvas.
    pub at: [f32; 2],
    /// Size relative to what fits the frame (1 = fit).
    pub size: f32,
    /// How fast its design runs: 2 plays it all in half the length, for an effect that
    /// shows its source at half speed.
    pub pace: f32,
    /// A backdrop that does not move, for an effect that samples moments beyond the ends.
    pub still: bool,
}
impl Design {
    pub(super) const fn new(
        headline: &'static str,
        kicker: &'static str,
        font: Font,
        entrance: Entrance,
    ) -> Self {
        Self {
            headline,
            kicker,
            font,
            entrance,
            ink: [[1.0, 1.0, 1.0], [0.72, 0.74, 0.8]],
            accent: [0.75, 0.75, 0.8],
            backdrop: Backdrop::Studio {
                top: [0.012, 0.013, 0.02],
                bottom: [0.002, 0.002, 0.004],
                pool: [0.05, 0.06, 0.09],
            },
            at: [480.0, 282.0],
            size: 1.0,
            pace: 1.0,
            still: false,
        }
    }
    pub(super) const fn ink(mut self, top: [f32; 3], foot: [f32; 3]) -> Self {
        self.ink = [top, foot];
        self
    }
    pub(super) const fn accent(mut self, accent: [f32; 3]) -> Self {
        self.accent = accent;
        self
    }
    pub(super) const fn on(mut self, backdrop: Backdrop) -> Self {
        self.backdrop = backdrop;
        self
    }
    pub(super) const fn at(mut self, x: f32, y: f32) -> Self {
        self.at = [x, y];
        self
    }
    pub(super) const fn still(mut self) -> Self {
        self.still = true;
        self
    }
    pub(super) const fn pace(mut self, pace: f32) -> Self {
        self.pace = pace;
        self
    }
    fn arrive(&self) -> f32 {
        ARRIVE / self.pace
    }
    fn gone(&self) -> f32 {
        GONE / self.pace
    }
    fn length(&self) -> f32 {
        LENGTH / self.pace
    }
    pub(super) const fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    /// The headline's size in pixels: as large as fits 78% of the frame's width, at most a
    /// third of its height.
    pub(super) fn points(&self) -> f32 {
        let widest = self
            .headline
            .lines()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        let lines = self.headline.lines().count().max(1) as f32;
        let fit = (750.0 / (widest * (self.font.width() + 0.06))).min(190.0 / lines);
        (fit * self.size).round()
    }
    fn pieces(&self) -> usize {
        match self.entrance {
            Entrance::Focus => 1,
            Entrance::Slide => self.headline.split_whitespace().count().max(1),
            _ => self
                .headline
                .chars()
                .filter(|c| !c.is_whitespace())
                .count()
                .max(1),
        }
    }
}

/// A constant setting.
pub(super) fn c(value: f32) -> Value {
    json!({"kind": "constant", "value": value})
}
/// A setting eased between keys given as (seconds, value).
pub(super) fn eased(keys: &[(f32, f32)]) -> Value {
    keyed("smooth", keys)
}
pub(super) fn linear(keys: &[(f32, f32)]) -> Value {
    keyed("linear", keys)
}
fn keyed(kind: &str, keys: &[(f32, f32)]) -> Value {
    json!({"kind": kind, "keys": keys.iter().map(|(t, v)| json!({
        "time": {"ticks": (t * RATE as f32).round() as i64, "rate": RATE},
        "value": v,
    })).collect::<Vec<_>>()})
}
/// An operation of `kind` with `set` written over its defaults.
pub(super) fn op(kind: &str, set: Value) -> Operation {
    let kind = registry::TYPES
        .iter()
        .find(|t| t.type_id == kind)
        .unwrap_or_else(|| panic!("node type {kind}"));
    let mut operation = kind.default_operation();
    for (key, value) in set.as_object().unwrap() {
        operation[key] = value.clone();
    }
    serde_json::from_value(operation).unwrap_or_else(|e| panic!("{}: {e}", kind.type_id))
}
fn rgba(c: [f32; 3]) -> Value {
    json!([c[0], c[1], c[2], 1.0])
}
fn node(
    doc: &mut Composition,
    label: &str,
    kind: &str,
    set: Value,
    inputs: &[(&str, NodeId)],
) -> NodeId {
    add(doc, label, op(kind, set), inputs)
}
fn over(doc: &mut Composition, label: &str, bg: NodeId, fg: NodeId) -> NodeId {
    node(
        doc,
        label,
        "merge",
        json!({}),
        &[("background", bg), ("foreground", fg)],
    )
}
fn colour(doc: &mut Composition, label: &str, c: [f32; 3], mask: NodeId) -> NodeId {
    let ink = node(
        doc,
        &format!("{label} colour"),
        "solid",
        json!({"color": rgba(c)}),
        &[],
    );
    node(
        doc,
        label,
        "mask",
        json!({}),
        &[("image", ink), ("mask", mask)],
    )
}
fn ramp(
    doc: &mut Composition,
    label: &str,
    from: f32,
    to: f32,
    top: [f32; 3],
    foot: [f32; 3],
) -> NodeId {
    let g = node(
        doc,
        &format!("{label} ramp"),
        "gradient",
        json!({"mode": "linear", "start_x": c(0.0), "start_y": c(from), "end_x": c(0.0), "end_y": c(to)}),
        &[],
    );
    node(
        doc,
        label,
        "colorize",
        json!({"low": rgba(top), "high": rgba(foot)}),
        &[("image", g)],
    )
}
fn ellipse(
    doc: &mut Composition,
    label: &str,
    x: Value,
    y: f32,
    rx: f32,
    ry: f32,
    feather: f32,
) -> NodeId {
    node(
        doc,
        label,
        "ellipse",
        json!({"x": x, "y": c(y), "radius_x": c(rx), "radius_y": c(ry), "feather": c(feather)}),
        &[],
    )
}

/// The backdrop, darkened towards its corners.
pub(super) fn backdrop(doc: &mut Composition, d: &Design) -> NodeId {
    let plate = match d.backdrop {
        Backdrop::Void => node(
            doc,
            "Black",
            "solid",
            json!({"color": [0.0, 0.0, 0.0, 1.0]}),
            &[],
        ),
        Backdrop::Studio { top, bottom, pool } => {
            let wall = ramp(doc, "Wall", 0.0, 540.0, top, bottom);
            let light = ellipse(
                doc,
                "Light pool shape",
                if d.still {
                    c(480.0)
                } else {
                    eased(&[(0.0, 380.0), (d.length() * 0.5, 580.0), (d.length(), 380.0)])
                },
                250.0,
                420.0,
                230.0,
                300.0,
            );
            let light = colour(doc, "Light pool", pool, light);
            node(
                doc,
                "Light on the wall",
                "blend",
                json!({"mode": "add", "opacity": c(1.0)}),
                &[("background", wall), ("foreground", light)],
            )
        }
        Backdrop::Paper { tone } => {
            let paper = ramp(doc, "Paper", 0.0, 540.0, tone, tone.map(|v| v * 0.82));
            let grain = node(
                doc,
                "Paper fibres",
                "fractal_noise",
                json!({"seed": 61, "scale": c(2.2), "octaves": c(4.0), "roughness": c(0.7), "evolution": c(0.0)}),
                &[],
            );
            let grain = node(
                doc,
                "Fibre shade",
                "colorize",
                json!({"low": [0.0, 0.0, 0.0, 1.0], "high": [1.0, 1.0, 1.0, 1.0]}),
                &[("image", grain)],
            );
            node(
                doc,
                "Paper grain",
                "blend",
                json!({"mode": "soft_light", "opacity": c(0.35)}),
                &[("background", paper), ("foreground", grain)],
            )
        }
        Backdrop::Horizon { sky, low, glow } => {
            let air = ramp(doc, "Sky", 0.0, 400.0, sky, low);
            let line = ellipse(
                doc,
                "Horizon glow shape",
                c(480.0),
                400.0,
                700.0,
                26.0,
                60.0,
            );
            let line = colour(doc, "Horizon glow", glow, line);
            let air = node(
                doc,
                "Glowing horizon",
                "blend",
                json!({"mode": "add", "opacity": c(1.0)}),
                &[("background", air), ("foreground", line)],
            );
            let ground = node(
                doc,
                "Ground shape",
                "rectangle",
                json!({"x": c(480.0), "y": c(475.0), "width": c(1000.0), "height": c(150.0), "feather": c(6.0)}),
                &[],
            );
            let ground = colour(doc, "Ground", low.map(|v| v * 0.12), ground);
            over(doc, "Land and sky", air, ground)
        }
        Backdrop::Bokeh { base, lights } => {
            let mut plate = ramp(doc, "Night", 0.0, 540.0, base, base.map(|v| v * 0.35));
            // Small, dim and many, at three depths: the near ones larger and softer.
            let spots: [(f32, f32, f32); 14] = [
                (90.0, 120.0, 18.0),
                (210.0, 380.0, 12.0),
                (330.0, 90.0, 9.0),
                (420.0, 460.0, 22.0),
                (560.0, 70.0, 14.0),
                (640.0, 420.0, 10.0),
                (760.0, 140.0, 26.0),
                (880.0, 330.0, 15.0),
                (40.0, 300.0, 30.0),
                (930.0, 70.0, 11.0),
                (260.0, 220.0, 7.0),
                (700.0, 250.0, 8.0),
                (500.0, 300.0, 6.0),
                (150.0, 500.0, 16.0),
            ];
            for (i, (x, y, r)) in spots.into_iter().enumerate() {
                let drift = 10.0 + r * 1.6;
                let r = r * 2.2;
                let disc = ellipse(
                    doc,
                    "Out-of-focus light shape",
                    eased(&[
                        (0.0, x - drift),
                        (d.length() * 0.5, x + drift),
                        (d.length(), x - drift),
                    ]),
                    y,
                    r,
                    r,
                    r * 0.9,
                );
                let light = colour(doc, "Out-of-focus light", lights[i % 3], disc);
                plate = node(
                    doc,
                    "Lights behind",
                    "blend",
                    json!({"mode": "add", "opacity": c(0.06 + 0.003 * (66.0 - r))}),
                    &[("background", plate), ("foreground", light)],
                );
            }
            plate
        }
        Backdrop::Lines { base, line } => {
            let glass = ramp(doc, "Dark glass", 0.0, 540.0, base, base.map(|v| v * 0.3));
            let rule = node(
                doc,
                "Scan line shape",
                "rectangle",
                json!({"x": c(480.0), "y": c(6.0), "width": c(960.0), "height": c(1.0), "feather": c(0.5)}),
                &[],
            );
            let rule = colour(doc, "Scan line", line, rule);
            let pair = node(
                doc,
                "Scan line pair",
                "repeat",
                json!({"columns": c(1.0), "rows": c(2.0), "step_x": c(0.0), "step_y": c(9.0), "fade": c(0.0)}),
                &[("image", rule)],
            );
            let rules = node(
                doc,
                "Scan lines",
                "repeat",
                json!({"columns": c(1.0), "rows": c(32.0), "step_x": c(0.0), "step_y": c(18.0), "fade": c(0.0)}),
                &[("image", pair)],
            );
            node(
                doc,
                "Lined glass",
                "blend",
                json!({"mode": "add", "opacity": c(1.0)}),
                &[("background", glass), ("foreground", rules)],
            )
        }
    };
    // Corners fall away so the eye goes to the middle.
    let frame = node(
        doc,
        "Frame",
        "rectangle",
        json!({"x": c(480.0), "y": c(270.0), "width": c(1100.0), "height": c(700.0)}),
        &[],
    );
    let middle = ellipse(doc, "Vignette middle", c(480.0), 270.0, 560.0, 330.0, 280.0);
    let corners = node(
        doc,
        "Vignette corners",
        "combine_mask",
        json!({"mode": "subtract"}),
        &[("mask", frame), ("other", middle)],
    );
    let shade = node(
        doc,
        "Vignette",
        "solid",
        json!({"color": [0.0, 0.0, 0.0, 0.55]}),
        &[],
    );
    let shade = node(
        doc,
        "Vignette shade",
        "mask",
        json!({}),
        &[("image", shade), ("mask", corners)],
    );
    over(doc, "Backdrop", plate, shade)
}

/// The headline as letters (white coverage that enters and leaves) and the same coloured.
pub(super) struct Title {
    pub letters: NodeId,
    pub coloured: NodeId,
}
pub(super) fn title(doc: &mut Composition, d: &Design) -> Title {
    let size = d.points();
    let pieces = d.pieces() as f32;
    let (unit, from, duration, stagger) = match d.entrance {
        Entrance::Rise | Entrance::Glide(_) => (
            "character",
            json!({"opacity": 0.0, "offset": [0.0, 46.0], "blur": 10.0, "ease": "out"}),
            0.85,
            0.05,
        ),
        Entrance::Focus => (
            "whole",
            json!({"opacity": 0.0, "scale": 1.12, "blur": 34.0, "ease": "in_out"}),
            1.7,
            0.0,
        ),
        Entrance::Scatter => (
            "character",
            json!({"opacity": 0.0, "scale": 0.0, "rotation": -35.0, "blur": 4.0, "order": "random", "seed": 7, "ease": "back"}),
            0.7,
            0.045,
        ),
        Entrance::Drop => (
            "character",
            json!({"opacity": 0.0, "offset": [0.0, -70.0], "blur": 5.0, "ease": "back"}),
            0.75,
            0.06,
        ),
        Entrance::Slide => (
            "word",
            json!({"opacity": 0.0, "offset": [-110.0, 0.0], "blur": 26.0, "ease": "out"}),
            1.0,
            0.22,
        ),
        Entrance::Unfold => (
            "character",
            json!({"opacity": 0.0, "scale": 0.55, "blur": 16.0, "order": "middle", "ease": "in_out"}),
            1.0,
            0.07,
        ),
        Entrance::Type => (
            "character",
            json!({"opacity": 0.0, "ease": "linear"}),
            0.04,
            0.085,
        ),
        Entrance::Wipe => ("whole", json!({"opacity": 1.0}), 0.001, 0.0),
        Entrance::Swing => (
            "character",
            json!({"opacity": 0.0, "offset": [0.0, 30.0], "rotation": 70.0, "scale": 0.6, "blur": 6.0, "order": "edges", "ease": "back"}),
            0.8,
            0.06,
        ),
    };
    let (duration, stagger) = (duration / d.pace, stagger / d.pace);
    let span = duration + stagger * (pieces - 1.0);
    let exit = (d.gone() - span).max(d.arrive() + span + 1.2 / d.pace);
    let wiped = d.entrance == Entrance::Wipe;
    let mut letters = json!({"opacity": 0.0, "offset": [0.0, 0.0], "scale": 1.0, "rotation": 0.0, "blur": 0.0, "order": "forward", "seed": 0, "ease": "out"});
    for (k, v) in from.as_object().unwrap() {
        letters[k] = v.clone();
    }
    let tracking = size * 0.04;
    let x = match d.entrance {
        Entrance::Glide(pixels) => linear(&[
            (0.0, d.at[0] - pixels * 0.5),
            (d.length(), d.at[0] + pixels * 0.5),
        ]),
        _ => c(d.at[0]),
    };
    let text = node(
        doc,
        "Headline · edit the words here",
        "text",
        json!({
            "content": d.headline,
            "font": {"source": d.font.source()},
            "alignment": "center",
            "size": c(size),
            "x": x,
            "y": c(d.at[1]),
            "tracking": if d.entrance == Entrance::Focus { eased(&[(d.arrive(), tracking + size * 0.05), (d.arrive() + 2.2 / d.pace, tracking), (exit, tracking), (d.gone(), tracking + size * 0.04)]) } else { c(tracking) },
            "line_height": c(1.0),
            "color": [1.0, 1.0, 1.0, 1.0],
            "typography": {
                "anchor": [0.5, 0.5],
                "unit": unit,
                "start": d.arrive(),
                "duration": duration,
                "stagger": stagger,
                "exit": if wiped { Value::Null } else { json!(exit) },
                "letters": if wiped { Value::Null } else { letters },
            },
        }),
        &[],
    );
    let letters = if wiped {
        wipe(doc, d, size, text)
    } else {
        text
    };
    let half = size * 0.5 * d.headline.lines().count() as f32;
    let paint = ramp(
        doc,
        "Headline",
        d.at[1] - half,
        d.at[1] + half,
        d.ink[0],
        d.ink[1],
    );
    let coloured = node(
        doc,
        "Coloured headline",
        "mask",
        json!({}),
        &[("image", paint), ("mask", letters)],
    );
    Title { letters, coloured }
}

/// A band that opens from the left to show the word and closes to the right to hide it,
/// with a bright edge riding its front.
fn wipe(doc: &mut Composition, d: &Design, size: f32, text: NodeId) -> NodeId {
    let widest = d
        .headline
        .lines()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1) as f32;
    let half = widest * size * d.font.width() * 0.5 + 40.0;
    let (l, r) = (d.at[0] - half, d.at[0] + half);
    let open = (d.arrive(), d.arrive() + 1.1);
    let close = (d.gone() - 1.0, d.gone());
    // Left and right edges of the band over time.
    let left = [(0.0, l), (close.0, l), (close.1, r)];
    let right = [(open.0, l), (open.1, r), (d.length(), r)];
    let middle: Vec<(f32, f32)> = [0.0, open.0, open.1, close.0, close.1, d.length()]
        .iter()
        .map(|&t| (t, (at(&left, t) + at(&right, t)) * 0.5))
        .collect();
    let width: Vec<(f32, f32)> = [0.0, open.0, open.1, close.0, close.1, d.length()]
        .iter()
        .map(|&t| (t, (at(&right, t) - at(&left, t)).max(0.0)))
        .collect();
    let band = node(
        doc,
        "Wipe band",
        "rectangle",
        json!({"x": linear(&middle), "y": c(d.at[1]), "width": linear(&width), "height": c(size * 2.0), "feather": c(10.0)}),
        &[],
    );
    let shown = node(
        doc,
        "Headline as wiped",
        "mask",
        json!({}),
        &[("image", text), ("mask", band)],
    );
    let edge_x = [
        (open.0 - 0.05, l - 60.0),
        (open.0, l),
        (open.1, r),
        (close.0, l),
        (close.1, r),
        (close.1 + 0.05, r + 60.0),
    ];
    let edge = node(
        doc,
        "Wipe edge",
        "rectangle",
        json!({"x": linear(&edge_x), "y": c(d.at[1]), "width": c(3.0), "height": c(size * 1.3), "feather": c(4.0)}),
        &[],
    );
    let lit = node(
        doc,
        "Wipe edge light",
        "fade",
        json!({"opacity": eased(&[(open.0, 0.0), (open.0 + 0.1, 1.0), (open.1, 1.0), (open.1 + 0.25, 0.0), (close.0, 0.0), (close.0 + 0.1, 1.0), (close.1, 1.0), (close.1 + 0.2, 0.0)])}),
        &[("image", edge)],
    );
    node(
        doc,
        "Headline with its wipe",
        "blend",
        json!({"mode": "add", "opacity": c(1.0)}),
        &[("background", shown), ("foreground", lit)],
    )
}
fn at(keys: &[(f32, f32)], t: f32) -> f32 {
    if t <= keys[0].0 {
        return keys[0].1;
    }
    for w in keys.windows(2) {
        if t <= w[1].0 {
            let s = (t - w[0].0) / (w[1].0 - w[0].0).max(1e-6);
            return w[0].1 + (w[1].1 - w[0].1) * s;
        }
    }
    keys[keys.len() - 1].1
}

/// The small spaced-out line above the headline and a rule either side of it.
pub(super) fn kicker(doc: &mut Composition, d: &Design) -> Option<NodeId> {
    if d.kicker.is_empty() {
        return None;
    }
    let size = 15.0;
    let lines = d.headline.lines().count().max(1) as f32;
    let y = d.at[1] - d.points() * (0.37 + 0.5 * (lines - 1.0)) - 24.0;
    let arrive = d.arrive() + 0.55;
    let pieces = d
        .kicker
        .chars()
        .filter(|c| !c.is_whitespace())
        .count()
        .max(1) as f32;
    let exit = d.gone() - 0.45 - 0.025 * pieces;
    let text = node(
        doc,
        "Small line · edit the words here",
        "text",
        json!({
            "content": d.kicker,
            "font": {"source": "medium"},
            "alignment": "center",
            "size": c(size),
            "x": c(d.at[0]),
            "y": c(y),
            "tracking": c(size * 0.42),
            "color": rgba(d.accent),
            "typography": {
                "anchor": [0.5, 0.5],
                "unit": "character",
                "start": arrive,
                "duration": 0.45,
                "stagger": 0.025,
                "exit": exit,
                "letters": {"opacity": 0.0, "offset": [0.0, 8.0], "scale": 1.0, "rotation": 0.0, "blur": 3.0, "order": "middle", "seed": 0, "ease": "out"},
            },
        }),
        &[],
    );
    let half = pieces * size * (0.7 + 0.42) * 0.5 + 22.0;
    let mut out = text;
    for (side, sign) in [("left", -1.0), ("right", 1.0)] {
        let grow = 64.0;
        let inner = d.at[0] + sign * half;
        // A rule grows outwards from beside the words and shrinks back towards them.
        let w = [
            (arrive, 0.0),
            (arrive + 0.8, grow),
            (exit, grow),
            (exit + 0.6, 0.0),
        ];
        let x: Vec<(f32, f32)> = w
            .iter()
            .map(|&(t, v)| (t, inner + sign * v * 0.5))
            .collect();
        let rule = node(
            doc,
            &format!("Rule, {side}"),
            "rectangle",
            json!({"x": eased(&x), "y": c(y), "width": eased(&w), "height": c(1.0), "color": rgba(d.accent)}),
            &[],
        );
        out = over(doc, "Small line and rules", out, rule);
    }
    Some(out)
}
