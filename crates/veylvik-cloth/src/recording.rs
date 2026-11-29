//! A cloth simulation's motion as recorded: where every point of every sheet was sixty times a second, readable at any moment, and written to and read from a small binary file so an approved simulation can be kept exactly as it is.
use crate::world::RECORDS;
use crate::*;

/// Sheets a recording may hold.
const MOST_SHEETS: usize = 1024;
/// Records it may hold: five minutes.
const MOST_RECORDS: usize = 300 * 60 + 1;
const MAGIC: &[u8; 8] = b"VEYCLOTH";
const VERSION: u32 = 1;

/// The recorded motion of a set of sheets.
#[derive(Debug, Clone)]
pub struct Recording {
    /// Each sheet's columns and rows.
    grids: Vec<(usize, usize)>,
    /// Points its maker chose to recognise the sheets by (a scene keeps each sheet's
    /// corners where they were when it let go).
    pub marks: Vec<V3>,
    records: Vec<Vec<V3>>,
}
impl Recording {
    pub(crate) fn new(grids: Vec<(usize, usize)>, records: Vec<Vec<V3>>) -> Self {
        Self {
            grids,
            marks: Vec::new(),
            records,
        }
    }
    pub fn grids(&self) -> &[(usize, usize)] {
        &self.grids
    }
    /// Seconds from the start it covers.
    pub fn seconds(&self) -> f32 {
        self.records.len().saturating_sub(1) as f32 / RECORDS
    }
    /// Where sheet `index`'s points are `seconds` from the start.
    pub fn pose(&self, index: usize, seconds: f32) -> Vec<V3> {
        let base: usize = self.grids[..index].iter().map(|g| g.0 * g.1).sum();
        let (c, r) = self.grids[index];
        pose_at(&self.records, base, c * r, seconds)
    }
    /// The recording as bytes: a header, each sheet's grid, the marks, then every record
    /// (little-endian 32-bit floats).
    pub fn to_bytes(&self) -> Vec<u8> {
        let points: usize = self.grids.iter().map(|g| g.0 * g.1).sum();
        let mut out = Vec::with_capacity(24 + self.records.len() * points * 12);
        out.extend_from_slice(MAGIC);
        for n in [
            VERSION,
            self.grids.len() as u32,
            self.marks.len() as u32,
            self.records.len() as u32,
        ] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        for (c, r) in &self.grids {
            out.extend_from_slice(&(*c as u32).to_le_bytes());
            out.extend_from_slice(&(*r as u32).to_le_bytes());
        }
        let mut put = |v: f32| out.extend_from_slice(&v.to_le_bytes());
        self.marks.iter().flatten().for_each(|v| put(*v));
        for record in &self.records {
            record.iter().flatten().for_each(|v| put(*v));
        }
        out
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let word = |at: usize| -> Result<usize, String> {
            bytes
                .get(at..at + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
                .ok_or_else(|| "the cloth bake is cut short".to_string())
        };
        if bytes.get(..8) != Some(MAGIC.as_slice()) {
            return Err("not a cloth bake".into());
        }
        if word(8)? != VERSION as usize {
            return Err("a cloth bake from another version".into());
        }
        let (sheets, marks, records) = (word(12)?, word(16)?, word(20)?);
        if sheets > MOST_SHEETS || marks > MOST_SHEETS * 8 || records > MOST_RECORDS || records == 0
        {
            return Err("a cloth bake larger than allowed".into());
        }
        let mut grids = Vec::with_capacity(sheets);
        let mut points = 0usize;
        for s in 0..sheets {
            let (c, r) = (word(24 + s * 8)?, word(28 + s * 8)?);
            points = points.saturating_add(c.saturating_mul(r));
            grids.push((c, r));
        }
        if points > crate::MOST_VERTICES {
            return Err("a cloth bake larger than allowed".into());
        }
        let mut at = 24 + sheets * 8;
        let floats = marks * 3 + records * points * 3;
        if bytes.len() != at + floats * 4 {
            return Err("the cloth bake is the wrong size".into());
        }
        let mut next = || {
            let b = &bytes[at..at + 4];
            at += 4;
            f32::from_le_bytes([b[0], b[1], b[2], b[3]])
        };
        let marks = (0..marks).map(|_| [next(), next(), next()]).collect();
        let records = (0..records)
            .map(|_| (0..points).map(|_| [next(), next(), next()]).collect())
            .collect();
        Ok(Self {
            grids,
            marks,
            records,
        })
    }
}
/// The `count` points from `base` of `records`, `seconds` in (between records eased
/// linearly; past the end where they ended).
pub(crate) fn pose_at(records: &[Vec<V3>], base: usize, count: usize, seconds: f32) -> Vec<V3> {
    let at = (seconds.max(0.0) * RECORDS).min((records.len() - 1) as f32);
    let first = at.floor() as usize;
    let second = (first + 1).min(records.len() - 1);
    let t = at - first as f32;
    let (a, b) = (&records[first], &records[second]);
    (base..base + count).map(|k| lerp(a[k], b[k], t)).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_recording_read_back_from_its_bytes_is_the_same_motion() {
        let mut r = Recording::new(
            vec![(2, 2), (3, 2)],
            (0..5)
                .map(|t| (0..10).map(|k| [t as f32, k as f32, 0.5]).collect())
                .collect(),
        );
        r.marks = vec![[1.0, 2.0, 3.0]];
        let back = Recording::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.grids, r.grids);
        assert_eq!(back.marks, r.marks);
        assert_eq!(back.pose(1, 0.025), r.pose(1, 0.025));
        let mut bytes = r.to_bytes();
        bytes.pop();
        assert!(Recording::from_bytes(&bytes).is_err());
    }
}
