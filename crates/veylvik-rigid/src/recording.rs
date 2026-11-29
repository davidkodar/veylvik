//! A simulation's motion as recorded: where each body's middle was and how it was turned sixty times a second, readable at any moment, and written to and read from a small binary file so an approved simulation can be kept exactly as it is.
use crate::body::Pose;
use crate::world::RECORDS;
use crate::*;

/// Bodies a recording may hold.
const MOST_BODIES: usize = 2048;
/// Records it may hold: five minutes.
const MOST_RECORDS: usize = 300 * 60 + 1;
const MAGIC: &[u8; 8] = b"VEYRIGID";
const VERSION: u32 = 1;

/// The recorded motion of a set of bodies.
#[derive(Debug, Clone)]
pub struct Recording {
    /// Each body's middle where it started.
    pub(crate) rests: Vec<V3>,
    /// A point per body its maker chose to recognise the bodies by (a scene keeps
    /// where each piece was placed when it set off).
    pub marks: Vec<V3>,
    pub(crate) records: Vec<Vec<Pose>>,
}
impl Recording {
    pub(crate) fn new(rests: Vec<V3>, records: Vec<Vec<Pose>>) -> Self {
        Self {
            marks: vec![[0.0; 3]; rests.len()],
            rests,
            records,
        }
    }
    pub fn bodies(&self) -> usize {
        self.rests.len()
    }
    /// Seconds from the start it covers.
    pub fn seconds(&self) -> f32 {
        self.records.len().saturating_sub(1) as f32 / RECORDS
    }
    /// Body `index` moved from where it started to where it is `seconds` from the start
    /// (between records eased linearly; past the end where it ended).
    pub fn pose(&self, index: usize, seconds: f32) -> Mat4 {
        pose_at(&self.records, index, self.rests[index], seconds)
    }
    /// The recording as bytes: a header, then each body's start and mark, then every
    /// record (little-endian 32-bit floats).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(20 + self.records.len() * self.rests.len() * 28);
        out.extend_from_slice(MAGIC);
        for n in [VERSION, self.rests.len() as u32, self.records.len() as u32] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        let mut put = |v: f32| out.extend_from_slice(&v.to_le_bytes());
        for (rest, mark) in self.rests.iter().zip(&self.marks) {
            rest.iter().chain(mark).for_each(|v| put(*v));
        }
        for record in &self.records {
            for pose in record {
                pose.x.iter().chain(&pose.q).for_each(|v| put(*v));
            }
        }
        out
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let word = |at: usize| -> Result<u32, String> {
            bytes
                .get(at..at + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or_else(|| "the rigid body bake is cut short".to_string())
        };
        if bytes.get(..8) != Some(MAGIC.as_slice()) {
            return Err("not a rigid body bake".into());
        }
        if word(8)? != VERSION {
            return Err("a rigid body bake from another version".into());
        }
        let (bodies, records) = (word(12)? as usize, word(16)? as usize);
        if bodies > MOST_BODIES || records > MOST_RECORDS || records == 0 {
            return Err("a rigid body bake larger than allowed".into());
        }
        let floats = bodies * 6 + records * bodies * 7;
        if bytes.len() != 20 + floats * 4 {
            return Err("the rigid body bake is the wrong size".into());
        }
        let mut at = 20;
        let mut next = || {
            let b = &bytes[at..at + 4];
            at += 4;
            f32::from_le_bytes([b[0], b[1], b[2], b[3]])
        };
        let mut rests = Vec::with_capacity(bodies);
        let mut marks = Vec::with_capacity(bodies);
        for _ in 0..bodies {
            rests.push([next(), next(), next()]);
            marks.push([next(), next(), next()]);
        }
        let records = (0..records)
            .map(|_| {
                (0..bodies)
                    .map(|_| Pose {
                        x: [next(), next(), next()],
                        q: [next(), next(), next(), next()],
                    })
                    .collect()
            })
            .collect();
        Ok(Self {
            rests,
            marks,
            records,
        })
    }
}
/// Body `index` of `records`, which started with its middle at `rest`, `seconds` in.
pub(crate) fn pose_at(records: &[Vec<Pose>], index: usize, rest: V3, seconds: f32) -> Mat4 {
    let at = (seconds.max(0.0) * RECORDS).min((records.len() - 1) as f32);
    let first = at.floor() as usize;
    let second = (first + 1).min(records.len() - 1);
    let t = at - first as f32;
    let (a, b) = (records[first][index], records[second][index]);
    let x: V3 = std::array::from_fn(|k| a.x[k] + (b.x[k] - a.x[k]) * t);
    let dot4 = |p: [f32; 4], q: [f32; 4]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2] + p[3] * q[3];
    let flip = if dot4(a.q, b.q) < 0.0 { -1.0 } else { 1.0 };
    let q: [f32; 4] = std::array::from_fn(|k| a.q[k] + (b.q[k] * flip - a.q[k]) * t);
    let l = dot4(q, q).sqrt().max(1e-20);
    let r = rotation(q.map(|v| v / l));
    let moved = sub(x, apply(&r, rest));
    [
        [r[0][0], r[0][1], r[0][2], moved[0]],
        [r[1][0], r[1][1], r[1][2], moved[1]],
        [r[2][0], r[2][1], r[2][2], moved[2]],
        [0.0, 0.0, 0.0, 1.0],
    ]
}
