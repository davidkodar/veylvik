//! A liquid simulation's motion as recorded: where every droplet was sixty times a second (droplets poured later join later records) and which source each came from, readable at any moment, and written to and read from a binary file so an approved simulation can be kept exactly as it is.
use crate::world::{MOST_DROPLETS, RECORDS};

use crate::*;

/// Records it may hold: five minutes.
const MOST_RECORDS: usize = 300 * 60 + 1;
const MAGIC: &[u8; 8] = b"VEYFLUID";
const VERSION: u32 = 1;

/// Where the droplets were at one moment: each as three steps of 1/65535 of the box
/// round them all (a quarter pixel or finer for a liquid 16,000 pixels across).
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    lo: V3,
    step: V3,
    points: Vec<[u16; 3]>,
}
impl Record {
    pub(crate) fn new(points: &[V3]) -> Self {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in points {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if points.is_empty() {
            (lo, hi) = ([0.0; 3], [0.0; 3]);
        }
        let step: V3 = std::array::from_fn(|k| ((hi[k] - lo[k]) / 65535.0).max(1e-6));
        let points = points
            .iter()
            .map(|p| {
                std::array::from_fn(|k| {
                    ((p[k] - lo[k]) / step[k]).round().clamp(0.0, 65535.0) as u16
                })
            })
            .collect();
        Self { lo, step, points }
    }
    pub(crate) fn len(&self) -> usize {
        self.points.len()
    }
    pub(crate) fn at(&self, i: usize) -> V3 {
        let q = self.points[i];
        std::array::from_fn(|k| self.lo[k] + q[k] as f32 * self.step[k])
    }
}
/// The recorded motion of a liquid's droplets.
#[derive(Debug, Clone)]
pub struct Recording {
    /// Which source each droplet came from.
    from: Vec<u16>,
    /// Points its maker chose to recognise the sources by (a scene keeps each source's
    /// middle where it was when the liquid let go, and its droplets' spacing).
    pub marks: Vec<V3>,
    records: Vec<Record>,
}
impl Recording {
    pub(crate) fn new(from: Vec<u16>, records: Vec<Record>) -> Self {
        Self {
            from,
            marks: Vec::new(),
            records,
        }
    }
    /// Seconds from the start it covers.
    pub fn seconds(&self) -> f32 {
        self.records.len().saturating_sub(1) as f32 / RECORDS
    }
    /// Which source each droplet came from.
    pub fn sources(&self) -> &[u16] {
        &self.from
    }
    /// Where the droplets are `seconds` from the start, as many as there were by then.
    pub fn pose(&self, seconds: f32) -> Vec<V3> {
        pose_at(&self.records, seconds)
    }
    /// The recording as bytes: a header, every droplet's source, the marks, then every
    /// record's box, count and points (little-endian).
    pub fn to_bytes(&self) -> Vec<u8> {
        let points: usize = self.records.iter().map(Record::len).sum();
        let mut out = Vec::with_capacity(24 + self.from.len() * 2 + points * 6);
        out.extend_from_slice(MAGIC);
        for n in [
            VERSION,
            self.from.len() as u32,
            self.marks.len() as u32,
            self.records.len() as u32,
        ] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        for s in &self.from {
            out.extend_from_slice(&s.to_le_bytes());
        }
        for v in self.marks.iter().flatten() {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for record in &self.records {
            for v in record.lo.iter().chain(&record.step) {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&(record.len() as u32).to_le_bytes());
            for v in record.points.iter().flatten() {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        out
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let short = || "the liquid bake is cut short".to_string();
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let part = bytes.get(at..at + n).ok_or_else(short)?;
            at += n;
            Ok(part)
        };
        if take(8)? != MAGIC.as_slice() {
            return Err("not a liquid bake".into());
        }
        let mut word = || -> Result<usize, String> {
            let b = bytes.get(at..at + 4).ok_or_else(short)?;
            at += 4;
            Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        };
        if word()? != VERSION as usize {
            return Err("a liquid bake from another version".into());
        }
        let (droplets, marks, records) = (word()?, word()?, word()?);
        if droplets > MOST_DROPLETS || marks > 4096 || records > MOST_RECORDS || records == 0 {
            return Err("a liquid bake larger than allowed".into());
        }
        let float = |b: &[u8], i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let part = bytes.get(at..at + droplets * 2).ok_or_else(short)?;
        at += droplets * 2;
        let from = part
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        let part = bytes.get(at..at + marks * 12).ok_or_else(short)?;
        at += marks * 12;
        let marks = (0..marks)
            .map(|m| [0, 1, 2].map(|k| float(part, m * 12 + k * 4)))
            .collect();
        let mut out = Vec::with_capacity(records);
        for _ in 0..records {
            let b = bytes.get(at..at + 28).ok_or_else(short)?;
            at += 28;
            let lo = [0, 1, 2].map(|k| float(b, k * 4));
            let step = [0, 1, 2].map(|k| float(b, 12 + k * 4));
            let n = u32::from_le_bytes([b[24], b[25], b[26], b[27]]) as usize;
            if n > droplets {
                return Err("the liquid bake is damaged".into());
            }
            let part = bytes.get(at..at + n * 6).ok_or_else(short)?;
            at += n * 6;
            let points = part
                .as_chunks::<6>()
                .0
                .iter()
                .map(|c| [0, 1, 2].map(|k| u16::from_le_bytes([c[k * 2], c[k * 2 + 1]])))
                .collect();
            out.push(Record { lo, step, points });
        }
        if at != bytes.len() {
            return Err("the liquid bake is the wrong size".into());
        }
        Ok(Self {
            from,
            marks,
            records: out,
        })
    }
}
/// The droplets of `records` `seconds` in: those there at the record before, eased
/// linearly towards the next (past the end, where they ended).
pub(crate) fn pose_at(records: &[Record], seconds: f32) -> Vec<V3> {
    let at = (seconds.max(0.0) * RECORDS).min((records.len() - 1) as f32);
    let first = at.floor() as usize;
    let second = (first + 1).min(records.len() - 1);
    let t = at - first as f32;
    let (a, b) = (&records[first], &records[second]);
    (0..a.len())
        .map(|k| {
            let p = a.at(k);
            if k < b.len() { lerp(p, b.at(k), t) } else { p }
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_liquid_recording_read_back_from_its_bytes_is_the_same_motion() {
        let mut r = Recording::new(
            vec![0, 1, 1],
            vec![
                Record::new(&[[0.0, 1.0, 2.0]]),
                Record::new(&[[1.0, 1.0, 2.0], [5.0, 5.0, 5.0], [6.0, 6.0, 6.0]]),
            ],
        );
        r.marks = vec![[1.0, 2.0, 3.0]];
        let back = Recording::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.sources(), r.sources());
        assert_eq!(back.marks, r.marks);
        let half = back.pose(0.5 / RECORDS)[0];
        assert!(
            (half[0] - 0.5).abs() < 1e-3 && (half[2] - 2.0).abs() < 1e-3,
            "{half:?}"
        );
        assert_eq!(back.pose(1.0), r.pose(1.0));
        let mut bytes = r.to_bytes();
        bytes.pop();
        assert!(Recording::from_bytes(&bytes).is_err());
    }
}
