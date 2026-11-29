//! A video export in parts, so a crash costs one part rather than the whole render: each part's
//! frames are encoded to a file of their own in a work folder beside the output, with a record
//! of the parts finished; the same export started again keeps them and goes on from the first
//! one missing. A key names the export (the composition, its settings, the encoder and this
//! build): parts made for another are never joined in. Joined without re-encoding at the end.
use crate::Result;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Frames in one part: about ten seconds, so a crash costs at most that much rendering.
pub(crate) const PART_FRAMES: usize = 240;

/// The finished parts of one export.
pub(crate) struct Parts {
    folder: PathBuf,
    record: Record,
    extension: &'static str,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    /// Which export these parts belong to (see [`key`]).
    key: String,
    parts: Vec<Done>,
}
/// A finished part: its place, its frames and the light it was measured to carry (HDR10's
/// brightest and average, when measured).
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Done {
    pub index: usize,
    pub frames: u32,
    pub light: Option<[f32; 2]>,
}
/// What names one export: its composition, settings (all but where the file goes), the
/// encoder chosen, and this program (another build may draw a frame differently).
pub(crate) fn key(composition: &[u8], settings: &[u8], encoder: &str) -> String {
    let program = std::env::current_exe()
        .and_then(fs::metadata)
        .map(|m| {
            let when = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            format!("{}:{when}", m.len())
        })
        .unwrap_or_default();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for part in [
        composition,
        settings,
        encoder.as_bytes(),
        program.as_bytes(),
    ] {
        for byte in part.iter().chain(&[0xff]) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}
impl Parts {
    /// The work folder for `target` (hidden, beside it), kept as it is when it holds parts of
    /// this same export, emptied otherwise.
    pub(crate) fn open(target: &Path, key: String, extension: &'static str) -> Result<Self> {
        let folder = folder(target)?;
        let kept = fs::read(folder.join("parts.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok())
            .filter(|record| record.key == key);
        let record = match kept {
            Some(record) => record,
            None => {
                let _ = fs::remove_dir_all(&folder);
                use std::os::unix::fs::DirBuilderExt;
                fs::DirBuilder::new().mode(0o700).create(&folder)?;
                Record {
                    key,
                    parts: Vec::new(),
                }
            }
        };
        Ok(Self {
            folder,
            record,
            extension,
        })
    }
    /// Part `index`'s file.
    pub(crate) fn file(&self, index: usize) -> PathBuf {
        self.folder
            .join(format!("part-{index:05}.{}", self.extension))
    }
    /// Part `index`, when it was finished before and its file is still there.
    pub(crate) fn finished(&self, index: usize) -> Option<&Done> {
        self.record
            .parts
            .iter()
            .find(|done| done.index == index)
            .filter(|_| fs::metadata(self.file(index)).is_ok_and(|m| m.len() > 0))
    }
    /// Record a part as finished once its file is safely written.
    pub(crate) fn finish(&mut self, done: Done) -> Result<()> {
        fs::File::open(self.file(done.index))?.sync_all()?;
        self.record.parts.retain(|d| d.index != done.index);
        self.record.parts.push(done);
        veylvik_document::atomic_write(
            &self.folder.join("parts.json"),
            &serde_json::to_vec(&self.record)?,
        )?;
        Ok(())
    }
    /// The parts `0..count` joined into one file in the work folder, their streams copied as
    /// they are; `timecode` is written into the joined file.
    pub(crate) fn join(
        &self,
        count: usize,
        timecode: Option<&str>,
        ten_bit: bool,
    ) -> Result<PathBuf> {
        let joined = self.folder.join(format!("joined.{}", self.extension));
        let _ = fs::remove_file(&joined);
        if count == 1 && timecode.is_none() {
            fs::rename(self.file(0), &joined)?;
            return Ok(joined);
        }
        let list = self.folder.join("parts.txt");
        let mut lines = String::new();
        for index in 0..count {
            // The concat list quotes names with single quotes; ours have none.
            lines.push_str(&format!("file '{}'\n", self.file(index).display()));
        }
        fs::write(&list, lines)?;
        let mut command = Command::new("ffmpeg");
        command
            .args(["-hide_banner", "-v", "error", "-nostdin"])
            .args(["-f", "concat", "-safe", "0", "-i"])
            .arg(&list)
            .args(["-map", "0:v", "-c", "copy"]);
        if let Some(timecode) = timecode {
            command.args(["-timecode", timecode]);
        }
        if self.extension == "mov" {
            command.args(["-f", "mov"]);
        } else {
            command.args(["-movflags", "+faststart", "-f", "mp4"]);
            if ten_bit {
                command.args(["-tag:v", "hvc1"]);
            }
        }
        let output = command
            .arg(&joined)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .output()?;
        if !output.status.success() {
            return Err(format!(
                "Could not join the video's parts: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )
            .into());
        }
        Ok(joined)
    }
    /// Done with them: the export was published or cancelled.
    pub(crate) fn remove(self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}
/// Where the parts of an export to `target` are kept: a hidden folder beside it.
fn folder(target: &Path) -> Result<PathBuf> {
    let name = target
        .file_name()
        .ok_or("Missing output filename")?
        .to_string_lossy();
    Ok(target.with_file_name(format!(".{name}.veylvik-parts")))
}
/// The ranges of `0..total` frames each part covers.
pub(crate) fn ranges(total: usize) -> Vec<std::ops::Range<usize>> {
    (0..total.div_ceil(PART_FRAMES))
        .map(|i| i * PART_FRAMES..((i + 1) * PART_FRAMES).min(total))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parts_of_this_export_are_kept_and_parts_of_another_thrown_away() {
        let dir = std::env::temp_dir().join(format!("veylvik-parts-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("film.mp4");
        let mut parts = Parts::open(&target, "a".into(), "mp4").unwrap();
        fs::write(parts.file(0), b"part").unwrap();
        parts
            .finish(Done {
                index: 0,
                frames: 240,
                light: Some([900.0, 120.0]),
            })
            .unwrap();
        // Started again, the same export finds part 0 and not part 1.
        let again = Parts::open(&target, "a".into(), "mp4").unwrap();
        assert_eq!(again.finished(0).unwrap().light, Some([900.0, 120.0]));
        assert!(again.finished(1).is_none());
        // A part whose file is gone is not finished.
        fs::remove_file(again.file(0)).unwrap();
        assert!(again.finished(0).is_none());
        fs::write(again.file(0), b"part").unwrap();
        // Another export (a changed composition, say) starts from nothing.
        let other = Parts::open(&target, "b".into(), "mp4").unwrap();
        assert!(other.finished(0).is_none());
        assert!(!other.file(0).exists());
        other.remove();
        assert!(!folder(&target).unwrap().exists());
        assert_eq!(ranges(500), [0..240, 240..480, 480..500]);
        assert_eq!(ranges(240).len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
}
