//! GPU errors nothing was watching for become a message in the status line, never a crash: wgpu's own answer to them is to panic. Only for a window Studio owns; a host's device keeps the host's handler.
use eframe::egui;
use std::sync::{Arc, Mutex};

/// What the card reported that no error scope caught, waiting to be told.
#[derive(Clone, Default)]
pub(crate) struct Unwatched(Arc<Mutex<Option<(String, usize)>>>);

impl Unwatched {
    /// Catches `device`'s unwatched errors from now on; `context` is woken to tell them.
    pub(crate) fn watch(device: &wgpu::Device, context: Option<egui::Context>) -> Self {
        let unwatched = Self::default();
        let held = unwatched.0.clone();
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let message = match &error {
                wgpu::Error::OutOfMemory { .. } => format!(
                    "The graphics card ran out of memory ({error}). Another program may be \
                     holding it; Veylvik goes on once memory frees"
                ),
                _ => format!("Graphics card error: {error}"),
            };
            if let Ok(mut held) = held.lock() {
                // Only the latest is told, with how many came since the last telling.
                let count = held.as_ref().map_or(0, |(_, n)| *n);
                *held = Some((message, count + 1));
            }
            if let Some(context) = &context {
                context.request_repaint();
            }
        }));
        unwatched
    }
    /// The latest unwatched error since the last call, if any.
    pub(crate) fn take(&self) -> Option<String> {
        let (message, count) = self.0.lock().ok()?.take()?;
        Some(if count > 1 {
            format!("{message} ({} more like it)", count - 1)
        } else {
            message
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires Vulkan"]
    fn an_error_no_scope_caught_is_told_not_a_crash() {
        let (_, _, device, _) = pollster::block_on(veylvik_render::create_gpu()).unwrap();
        let unwatched = Unwatched::watch(&device, None);
        assert_eq!(unwatched.take(), None);
        // Larger than any buffer the card allows, outside any error scope.
        for _ in 0..2 {
            let _ = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("far too large"),
                size: u64::MAX / 2,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
        }
        let told = unwatched.take().expect("the error was told");
        assert!(told.contains("Graphics card error"), "{told}");
        assert!(told.ends_with("(1 more like it)"), "{told}");
        assert_eq!(unwatched.take(), None);
    }
}
