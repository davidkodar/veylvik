//! How a shape is drawn: its fill, its stroke (width, caps, joins, dashes) and the share of
//! each contour drawn (trim), as one value that names the drawing in the vector cache. Trim
//! cuts each contour by length, so a keyed end draws a line on at an even speed.
use vello_common::kurbo::{
    BezPath, Cap, Join, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Stroke,
};
use veylvik_document::{
    Time,
    nodes::Path,
    vector::{LineCap, LineJoin, Outline},
};

/// How finely lengths along curves are measured, in pixels.
const ACCURACY: f64 = 0.05;
/// Corners sharper than this (as a multiple of the width) are cut, as most tools do.
const MITER_LIMIT: f64 = 4.0;

/// What is drawn of a shape at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawing {
    pub fill: bool,
    /// Stroke width in pixels; 0 draws none.
    pub stroke: f32,
    pub caps: LineCap,
    pub joins: LineJoin,
    /// Dash and gap lengths in pixels (no dashes when either is 0) and how far the pattern
    /// is slid along.
    pub dash: [f32; 3],
    /// Trim start, end and offset, as shares of each contour's length.
    pub trim: [f32; 3],
}
impl Drawing {
    /// Filled and whole: a text's or an older shape's drawing.
    pub const FILLED: Self = Self {
        fill: true,
        stroke: 0.0,
        caps: LineCap::Butt,
        joins: LineJoin::Miter,
        dash: [0.0; 3],
        trim: [0.0, 1.0, 0.0],
    };
    /// A Path node's drawing at `time`.
    pub fn of(path: &Path, time: Time) -> veylvik_document::Result<Self> {
        Self::of_outline(path.outline(), time)
    }
    /// A drawn node's outline settings at `time`.
    pub fn of_outline(outline: Outline<'_>, time: Time) -> veylvik_document::Result<Self> {
        Ok(Self {
            fill: outline.fill,
            stroke: outline.stroke_width.at(time)?.max(0.0),
            caps: outline.line.caps,
            joins: outline.line.joins,
            dash: [
                outline.dash.at(time)?.max(0.0),
                outline.gap.at(time)?.max(0.0),
                outline.dash_offset.at(time)?,
            ],
            trim: [
                outline.trim_start.at(time)?.clamp(0.0, 1.0),
                outline.trim_end.at(time)?.clamp(0.0, 1.0),
                outline.trim_offset.at(time)?,
            ],
        })
    }
    /// The words that name this drawing in the frame cache's key.
    pub(crate) fn words(&self, words: &mut Vec<u32>) {
        words.extend([
            5,
            u32::from(self.fill),
            self.stroke.to_bits(),
            self.caps as u32,
            self.joins as u32,
        ]);
        words.extend(self.dash.map(f32::to_bits));
        words.extend(self.trim.map(f32::to_bits));
    }
    /// Whether anything at all is drawn.
    pub fn draws(&self) -> bool {
        (self.fill || self.stroke > 0.0) && self.trim[1] > self.trim[0]
    }
    /// How far the drawing reaches beyond the outline's points, in pixels.
    pub fn reach(&self) -> f32 {
        if self.stroke > 0.0 {
            // Half the width, times the miter limit at sharp corners; square caps reach
            // out by a diagonal half width.
            self.stroke * 0.5 * MITER_LIMIT as f32
        } else {
            0.0
        }
    }
    fn trims(&self) -> bool {
        self.trim != [0.0, 1.0, 0.0] && !(self.trim[1] - self.trim[0] >= 1.0 && self.trim[2] == 0.0)
    }
    pub(crate) fn stroke_style(&self) -> Option<Stroke> {
        if self.stroke <= 0.0 {
            return None;
        }
        let cap = match self.caps {
            LineCap::Butt => Cap::Butt,
            LineCap::Round => Cap::Round,
            LineCap::Square => Cap::Square,
        };
        let join = match self.joins {
            LineJoin::Miter => Join::Miter,
            LineJoin::Round => Join::Round,
            LineJoin::Bevel => Join::Bevel,
        };
        let mut style = Stroke::new(f64::from(self.stroke))
            .with_caps(cap)
            .with_join(join)
            .with_miter_limit(MITER_LIMIT);
        let [dash, gap, offset] = self.dash.map(f64::from);
        if dash > 0.0 && gap > 0.0 {
            style = style.with_dashes(offset, [dash, gap]);
        }
        Some(style)
    }
    /// `geometry` cut to what this drawing draws of each contour.
    pub(crate) fn trimmed(&self, geometry: &BezPath) -> BezPath {
        if !self.trims() {
            return geometry.clone();
        }
        let [start, end, offset] = self.trim.map(f64::from);
        let mut out = BezPath::new();
        for contour in contours(geometry) {
            let lengths: Vec<f64> = contour
                .segments
                .iter()
                .map(|s| s.arclen(ACCURACY))
                .collect();
            let total: f64 = lengths.iter().sum();
            if total <= 0.0 {
                continue;
            }
            let (from, to) = if contour.closed {
                // Round and round: the start slides by the offset, the span stays.
                let from = (start + offset).rem_euclid(1.0);
                (from, from + (end - start))
            } else {
                (
                    (start + offset).clamp(0.0, 1.0),
                    (end + offset).clamp(0.0, 1.0),
                )
            };
            if to <= from {
                continue;
            }
            let mut first = true;
            // A closed contour's span may run past its end and on from its start.
            let laps: &[f64] = if contour.closed { &[0.0, 1.0] } else { &[0.0] };
            for lap in laps {
                let (a, b) = ((from - lap).max(0.0) * total, ((to - lap).min(1.0)) * total);
                if b <= a {
                    continue;
                }
                piece(&contour.segments, &lengths, a, b, &mut out, &mut first);
            }
        }
        out
    }
}

/// The point `share` of the way along `path`'s length from its first point, and its
/// direction there in degrees clockwise from the x axis. A path whose every contour is
/// closed goes round and round; an open one stops at its ends. None for a path of no length.
pub fn along(path: &veylvik_document::vector::PathMask, share: f32) -> Option<([f32; 2], f32)> {
    use veylvik_document::vector::PathCommand;
    let mut geometry = BezPath::new();
    let point = |p: [f32; 2]| (f64::from(p[0]), f64::from(p[1]));
    for command in &path.commands {
        match command {
            PathCommand::Move { to } => geometry.move_to(point(*to)),
            PathCommand::Line { to } => geometry.line_to(point(*to)),
            PathCommand::Quad { control, to } => geometry.quad_to(point(*control), point(*to)),
            PathCommand::Cubic {
                control1,
                control2,
                to,
            } => geometry.curve_to(point(*control1), point(*control2), point(*to)),
            PathCommand::Close {} => geometry.close_path(),
        }
    }
    let found = contours(&geometry);
    let segments: Vec<PathSeg> = found.iter().flat_map(|c| c.segments.clone()).collect();
    let lengths: Vec<f64> = segments.iter().map(|s| s.arclen(ACCURACY)).collect();
    let total: f64 = lengths.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let share = f64::from(share);
    let share = if found.iter().all(|c| c.closed) {
        share.rem_euclid(1.0)
    } else {
        share.clamp(0.0, 1.0)
    };
    let mut left = share * total;
    let last = segments.len() - 1;
    for (i, (segment, length)) in segments.iter().zip(&lengths).enumerate() {
        if (left > *length && i < last) || *length <= 0.0 {
            left -= length;
            continue;
        }
        let t = segment.inv_arclen(left.min(*length), ACCURACY);
        let at = segment.eval(t);
        // The direction just ahead (or, at the very end, just behind).
        let (a, b) = if t < 1.0 - 1e-4 {
            (at, segment.eval((t + 1e-4).min(1.0)))
        } else {
            (segment.eval(t - 1e-4), at)
        };
        let angle = (b.y - a.y).atan2(b.x - a.x).to_degrees();
        return Some(([at.x as f32, at.y as f32], angle as f32));
    }
    None
}
struct Contour {
    segments: Vec<PathSeg>,
    closed: bool,
}
/// The path's contours, each as its segments (a closed one with its closing edge).
fn contours(path: &BezPath) -> Vec<Contour> {
    let mut found = Vec::new();
    let mut current: Option<BezPath> = None;
    let finish = |path: Option<BezPath>, closed: bool, found: &mut Vec<Contour>| {
        if let Some(path) = path {
            let segments: Vec<PathSeg> = path.segments().collect();
            if !segments.is_empty() {
                found.push(Contour { segments, closed });
            }
        }
    };
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(p) => {
                finish(current.take(), false, &mut found);
                let mut next = BezPath::new();
                next.move_to(p);
                current = Some(next);
            }
            PathEl::ClosePath => {
                if let Some(mut path) = current.take() {
                    path.close_path();
                    finish(Some(path), true, &mut found);
                }
            }
            other => {
                if let Some(path) = &mut current {
                    path.push(other);
                }
            }
        }
    }
    finish(current, false, &mut found);
    found
}
/// Appends the stretch of `segments` from length `a` to length `b` along them; the first
/// stretch of a contour starts a new subpath, a later one (round past the start) carries on.
fn piece(
    segments: &[PathSeg],
    lengths: &[f64],
    a: f64,
    b: f64,
    out: &mut BezPath,
    first: &mut bool,
) {
    let mut along = 0.0;
    for (segment, length) in segments.iter().zip(lengths) {
        let (low, high) = (along, along + length);
        along = high;
        if high <= a || low >= b || *length <= 0.0 {
            continue;
        }
        let t0 = if a > low {
            segment.inv_arclen(a - low, ACCURACY)
        } else {
            0.0
        };
        let t1 = if b < high {
            segment.inv_arclen(b - low, ACCURACY)
        } else {
            1.0
        };
        let part = segment.subsegment(t0..t1);
        if *first {
            out.move_to(part.start());
            *first = false;
        }
        match part {
            PathSeg::Line(l) => out.line_to(l.p1),
            PathSeg::Quad(q) => out.quad_to(q.p1, q.p2),
            PathSeg::Cubic(c) => out.curve_to(c.p1, c.p2, c.p3),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn square() -> BezPath {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((100.0, 0.0));
        p.line_to((100.0, 100.0));
        p.line_to((0.0, 100.0));
        p.close_path();
        p
    }
    fn length(path: &BezPath) -> f64 {
        path.segments().map(|s| s.arclen(ACCURACY)).sum()
    }
    fn trim(start: f32, end: f32, offset: f32) -> Drawing {
        Drawing {
            trim: [start, end, offset],
            ..Drawing::FILLED
        }
    }
    #[test]
    fn trim_draws_its_share_of_each_contour_by_length() {
        // A 400 px square: half of it is 200 px, from its first point along its edges.
        let half = trim(0.0, 0.5, 0.0).trimmed(&square());
        assert!((length(&half) - 200.0).abs() < 0.1, "{}", length(&half));
        assert_eq!(half.segments().last().unwrap().end(), (100.0, 100.0).into());
        // Slid by three quarters, the half runs from the last corner round past the start.
        let round = trim(0.0, 0.5, 0.75).trimmed(&square());
        assert!((length(&round) - 200.0).abs() < 0.1);
        assert_eq!(
            round.segments().next().unwrap().start(),
            (0.0, 100.0).into()
        );
        assert_eq!(round.segments().last().unwrap().end(), (100.0, 0.0).into());
        // One subpath: the stroke does not break where it passes the start.
        assert_eq!(
            round
                .elements()
                .iter()
                .filter(|e| matches!(e, PathEl::MoveTo(_)))
                .count(),
            1
        );
        // Untrimmed, the path is kept as it is, closed.
        assert_eq!(trim(0.0, 1.0, 0.0).trimmed(&square()), square());
        // Nothing between equal ends.
        assert!(trim(0.4, 0.4, 0.0).trimmed(&square()).is_empty());
    }
    #[test]
    fn an_open_line_stops_at_its_ends_when_slid() {
        let mut line = BezPath::new();
        line.move_to((0.0, 0.0));
        line.line_to((100.0, 0.0));
        let slid = trim(0.0, 0.5, 0.75).trimmed(&line);
        assert!((length(&slid) - 25.0).abs() < 0.1, "{}", length(&slid));
        let curve = {
            let mut c = BezPath::new();
            c.move_to((0.0, 0.0));
            c.curve_to((0.0, 100.0), (100.0, 100.0), (100.0, 0.0));
            c
        };
        let total = length(&curve);
        let third = trim(0.0, 1.0 / 3.0, 0.0).trimmed(&curve);
        assert!((length(&third) - total / 3.0).abs() < 0.2);
    }
}
