//! Bounded FFmpeg and ffprobe output shared by the audio and video readers.
use crate::Result;
use std::{
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
const TIMEOUT: Duration = Duration::from_secs(30);

pub fn diagnostics(mut stream: impl Read) -> String {
    let mut tail = Vec::new();
    let mut chunk = [0; 2048];
    while let Ok(n) = stream.read(&mut chunk) {
        if n == 0 {
            break;
        }
        tail.extend_from_slice(&chunk[..n]);
        if tail.len() > 8192 {
            tail.drain(..tail.len() - 8192);
        }
    }
    String::from_utf8_lossy(&tail).trim().to_owned()
}
pub fn capture(command: &mut Command, limit: usize) -> Result<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start FFmpeg/ffprobe; install FFmpeg: {e}"))?;
    let output = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        output
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let errors = std::thread::spawn(move || diagnostics(stderr));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if start.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                break Err("Video indexing exceeded 30 seconds; use a shorter shot".to_owned());
            }
            Err(e) => break Err(e.to_string()),
        }
    };
    if status.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let bytes = reader.join().map_err(|_| "Video probe reader failed")??;
    let errors = errors.join().unwrap_or_default();
    let status = status?;
    if bytes.len() > limit {
        return Err("Video index exceeds its memory limit; use a shorter shot".into());
    }
    if !status.success() {
        return Err(format!(
            "this is not a readable video: the file is damaged, incomplete or of another kind ({})",
            errors.replace('\n', "; ")
        )
        .into());
    }
    Ok(bytes)
}
