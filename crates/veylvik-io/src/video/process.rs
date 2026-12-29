//! Bounded child-process I/O. Children are killed and reaped on timeout or drop.
use crate::Result;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread::JoinHandle,
    time::Duration,
};
const TIMEOUT: Duration = Duration::from_secs(30);
pub use veylvik_media::process::capture;
use veylvik_media::process::diagnostics;
pub struct Decoder {
    child: Child,
    receiver: Option<mpsc::Receiver<std::io::Result<Vec<u8>>>>,
    reader: Option<JoinHandle<()>>,
    errors: Option<JoinHandle<String>>,
    pub next: usize,
}
impl Decoder {
    pub fn new(command: &mut Command, frame_bytes: usize, next: usize) -> Result<Self> {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not start FFmpeg; install FFmpeg: {e}"))?;
        let mut stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        // At most one decoded frame waits ahead of the caller.
        let (sender, receiver) = mpsc::sync_channel(1);
        let reader = std::thread::spawn(move || {
            loop {
                let mut bytes = vec![0; frame_bytes];
                let result = stdout.read_exact(&mut bytes).map(|_| bytes);
                let failed = result.is_err();
                if sender.send(result).is_err() || failed {
                    break;
                }
            }
        });
        let errors = std::thread::spawn(move || diagnostics(stderr));
        Ok(Self {
            child,
            receiver: Some(receiver),
            reader: Some(reader),
            errors: Some(errors),
            next,
        })
    }
    pub fn read(&mut self) -> Result<Vec<u8>> {
        match self.receiver.as_ref().unwrap().recv_timeout(TIMEOUT) {
            Ok(Ok(bytes)) => {
                self.next += 1;
                Ok(bytes)
            }
            result => {
                let _ = self.child.kill();
                let _ = self.child.wait();
                let errors = self
                    .errors
                    .take()
                    .and_then(|t| t.join().ok())
                    .unwrap_or_default();
                Err(format!(
                    "Video frame decode failed or timed out ({:?}): {errors}",
                    result.err()
                )
                .into())
            }
        }
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.receiver.take();
        if let Some(thread) = self.reader.take() {
            let _ = thread.join();
        }
        if let Some(thread) = self.errors.take() {
            let _ = thread.join();
        }
    }
}
