//! The one way into GPU work that draws on the renderer's buffers: the pool is locked, refused once an earlier GPU error left the device in doubt, and kept within what the budget leaves; the work runs with the device watching for validation and out-of-memory errors. A validation error marks the renderer unusable; running out of memory does not (the device is whole), it frees the pool and is reported as `Error::OutOfMemory`, which `retrying` meets by freeing every cache and trying once more. Every entry point (render, read-back, video conversion and encoding, texture import, scratch compute, drawing) goes through here, so the policy is written once.
use crate::{Error, Renderer, Result, error, pool::Pool};
use std::sync::MutexGuard;

/// What every refused call says once the renderer is unusable: the first failure, too.
fn refusal(why: &str) -> String {
    format!("renderer unavailable after a GPU failure ({why}); create a new renderer")
}

impl Renderer {
    /// The resource pool, locked for GPU work; refused after a GPU failure.
    pub(crate) fn working_pool(&self) -> Result<MutexGuard<'_, Pool>> {
        let pool = self
            .pool
            .lock()
            .map_err(|_| error("renderer resource pool poisoned"))?;
        if let Some(why) = &pool.failed {
            return Err(error(refusal(why)));
        }
        Ok(pool)
    }
    /// The pool, locked and trimmed to what the budget leaves less `reserve` bytes (held
    /// apart for memory outside the pool), with the bytes the budget leaves.
    pub(crate) fn admit(&self, reserve: u64) -> Result<(MutexGuard<'_, Pool>, u64)> {
        let mut pool = self.working_pool()?;
        let available = self.budget_bytes.saturating_sub(pool.stats().held_bytes);
        pool.trim(self.pool_limit_bytes.min(available.saturating_sub(reserve)));
        Ok((pool, available))
    }
    /// Why the renderer was marked unusable: the first failure, or `None` while it works.
    pub fn failure(&self) -> Option<String> {
        match self.pool.lock() {
            Ok(pool) => pool.failed.clone(),
            Err(_) => Some("renderer resource pool poisoned".into()),
        }
    }
    /// Whether the device still takes work: a tiny submission must finish within two
    /// seconds with nothing caught. A lost or hung device fails it. A renderer that only
    /// gave up (an error in one render, a wait that ran out) passes, so a new renderer
    /// made on the same device can go on.
    pub fn device_works(&self) -> bool {
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal = self.device.push_error_scope(wgpu::ErrorFilter::Internal);
        let probe = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("is the device still there"),
            size: 16,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.clear_buffer(&probe, 0, None);
        let sent = self.queue.submit([encoder.finish()]);
        let finished = self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(sent),
            timeout: Some(std::time::Duration::from_secs(2)),
        });
        probe.destroy();
        let internal = pollster::block_on(internal.pop());
        let validation = pollster::block_on(validation.pop());
        finished.is_ok() && internal.is_none() && validation.is_none()
    }
    /// Trims the pool to the budget again after work.
    pub(crate) fn settle(&self, pool: &mut Pool) {
        let available = self.budget_bytes.saturating_sub(pool.stats().held_bytes);
        pool.trim(self.pool_limit_bytes.min(available));
    }
    /// Runs `work` with the device watching for validation and out-of-memory errors; one
    /// marks the renderer unusable and is returned in place of the work's result.
    pub(crate) fn guarded<T>(
        &self,
        pool: &mut Pool,
        work: impl FnOnce(&mut Pool) -> Result<T>,
    ) -> Result<T> {
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let allocation = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let result = work(pool);
        let allocation_error = pollster::block_on(allocation.pop());
        let validation_error = pollster::block_on(validation.pop());
        if let Some(e) = caught(pool, allocation_error, validation_error) {
            return Err(e);
        }
        result
    }
    /// Lets go of everything this renderer keeps between calls: kept frames and node
    /// results, drawn shapes, idle buffers and the 3D renderer's caches.
    pub fn free_gpu_memory(&self) -> Result<()> {
        self.clear_frame_cache()?;
        if let Some(scene) = self.scene_renderer.read().ok().and_then(|s| s.clone()) {
            scene.release();
        }
        self.working_pool()?.trim(0);
        Ok(())
    }
    /// Runs `work`; if the card ran out of memory, frees what this renderer keeps and
    /// runs it once more. A second shortage is returned, after freeing again: something
    /// made during a render that ran short (a 3D render target, say) may never have been
    /// made, and kept it would break the next render that uses it.
    pub(crate) fn retrying<T>(&self, mut work: impl FnMut() -> Result<T>) -> Result<T> {
        match work() {
            Err(e) if e.is_out_of_memory() => {
                self.free_gpu_memory()?;
                let again = work();
                if again.as_ref().is_err_and(Error::is_out_of_memory) {
                    self.free_gpu_memory()?;
                }
                again
            }
            other => other,
        }
    }
}
/// What an error scope caught. Running out of memory leaves the device whole: idle
/// buffers are let go and the renderer stays usable. Any other error marks it unusable.
pub(crate) fn caught(
    pool: &mut Pool,
    allocation: Option<wgpu::Error>,
    validation: Option<wgpu::Error>,
) -> Option<Error> {
    if let Some(e) = allocation {
        pool.trim(0);
        return Some(Error::OutOfMemory(e.to_string()));
    }
    validation.map(|e| {
        unusable(pool, &e);
        error(e)
    })
}
/// After a GPU failure nothing more is sent to the device: buffers are let go and every
/// later call is refused, naming the first failure.
pub(crate) fn unusable(pool: &mut Pool, why: impl std::fmt::Display) {
    pool.trim(0);
    pool.failed.get_or_insert_with(|| why.to_string());
}
#[cfg(test)]
mod tests {
    use super::*;
    fn source(text: &str) -> wgpu::ErrorSource {
        text.to_string().into()
    }
    #[test]
    fn running_out_of_memory_leaves_the_renderer_usable_and_anything_else_does_not() {
        let mut pool = Pool::default();
        let out = caught(
            &mut pool,
            Some(wgpu::Error::OutOfMemory {
                source: source("full"),
            }),
            None,
        );
        assert!(out.is_some_and(|e| e.is_out_of_memory()));
        assert!(pool.failed.is_none());
        // a validation error raised by the objects whose allocation failed is part of the same shortage
        let both = caught(
            &mut pool,
            Some(wgpu::Error::OutOfMemory {
                source: source("full"),
            }),
            Some(wgpu::Error::Validation {
                source: source("invalid buffer"),
                description: "invalid buffer".into(),
            }),
        );
        assert!(both.is_some_and(|e| e.is_out_of_memory()));
        assert!(pool.failed.is_none());
        let bad = caught(
            &mut pool,
            None,
            Some(wgpu::Error::Validation {
                source: source("bad"),
                description: "bad".into(),
            }),
        );
        assert!(bad.is_some_and(|e| !e.is_out_of_memory()));
        assert!(pool.failed.is_some_and(|why| why.contains("bad")));
        assert!(caught(&mut Pool::default(), None, None).is_none());
    }
    #[test]
    #[ignore = "requires Vulkan"]
    fn a_submission_the_queue_refused_leaves_nothing_to_wait_for() {
        // On a full card a buffer fails to allocate and the queue refuses the submission
        // that uses it; the index handed back was never sent. Waiting on it must not be
        // taken for work lost on the card (which would mark the renderer unusable).
        let renderer = Renderer::new().unwrap();
        let device = renderer.device();
        let gone = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256,
            usage: wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let target = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gone.destroy();
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&gone, 0, &target, 0, 256);
        let refused = renderer.queue.submit([encoder.finish()]);
        assert!(
            pollster::block_on(scope.pop()).is_some(),
            "the queue took it"
        );
        renderer.wait(refused).unwrap();
        assert!(!renderer.device_failed());
    }
    #[test]
    #[ignore = "requires Vulkan"]
    fn a_renderer_that_gave_up_is_told_apart_from_a_lost_device() {
        let renderer = Renderer::new().unwrap();
        assert!(renderer.device_works() && renderer.failure().is_none());
        // Gave up on a render: the device is whole, a new renderer on it can go on.
        unusable(&mut renderer.pool.lock().unwrap(), "a render was given up");
        assert!(renderer.device_failed());
        assert_eq!(renderer.failure().as_deref(), Some("a render was given up"));
        assert!(renderer.device_works());
        let again = Renderer::from_device(
            renderer.device().clone(),
            renderer.queue().clone(),
            renderer.adapter_info().clone(),
        )
        .unwrap();
        assert!(!again.device_failed());
        // Lost: nothing more is taken, and asking does not panic.
        renderer.device().destroy();
        assert!(!renderer.device_works());
        assert!(!again.device_works());
    }
    #[test]
    #[ignore = "requires Vulkan"]
    fn a_shortage_is_met_by_freeing_memory_and_trying_once_more() {
        let renderer = Renderer::new().unwrap();
        let mut calls = 0;
        let result = renderer.retrying(|| {
            calls += 1;
            if calls == 1 {
                Err(Error::OutOfMemory("full".into()))
            } else {
                Ok(7)
            }
        });
        assert_eq!((result.unwrap(), calls), (7, 2));
        // a second shortage is reported, and only one retry is made
        let mut calls = 0;
        let result: Result<()> = renderer.retrying(|| {
            calls += 1;
            Err(Error::OutOfMemory("full".into()))
        });
        assert!(result.is_err_and(|e| e.is_out_of_memory()) && calls == 2);
        assert!(!renderer.device_failed());
        // What a render that ran short made may never have been made: freed both times,
        // so the 3D engine keeps none of it for the next render.
        struct Engine(std::sync::atomic::AtomicU32);
        impl crate::SceneRenderer for Engine {
            fn render(&self, _: crate::SceneJob<'_>) -> Result<()> {
                Ok(())
            }
            fn release(&self) {
                self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let engine = std::sync::Arc::new(Engine(Default::default()));
        renderer.set_scene_renderer(engine.clone());
        let _ = renderer.retrying(|| -> Result<()> { Err(Error::OutOfMemory("full".into())) });
        assert_eq!(engine.0.load(std::sync::atomic::Ordering::Relaxed), 2);
        let _ = renderer.retrying(|| -> Result<()> { Ok(()) });
        assert_eq!(engine.0.load(std::sync::atomic::Ordering::Relaxed), 2);
        // other errors are not retried
        let mut calls = 0;
        let result: Result<()> = renderer.retrying(|| {
            calls += 1;
            Err(error("something else"))
        });
        assert!(result.is_err() && calls == 1);
    }
}
