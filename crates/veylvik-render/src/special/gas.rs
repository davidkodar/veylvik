//! How the gas of the particles' scene dims light along each pixel's ray, worked out by the 3D renderer for the particles to read at their own depth; without one loaded, or with no gas, a cleared buffer says there is none.
use crate::*;
use veylvik_document::Operation;

pub(super) fn run(cx: &mut super::PassCx<'_, '_>) -> Result<()> {
    let this = cx.renderer;
    let (plan, scheduled, time, buffers) = (cx.plan, cx.pass, cx.time, cx.buffers);
    let encoder: &mut wgpu::CommandEncoder = &mut *cx.encoder;
    let target = &buffers[scheduled.output];
    let renderer = this
        .scene_renderer
        .read()
        .map_err(|_| error("scene renderer lock poisoned"))?
        .clone();
    let Some(renderer) = renderer else {
        encoder.clear_buffer(target, 0, None);
        return Ok(());
    };
    let Operation::Particles(particles) = &plan.nodes[scheduled.node].operation else {
        return Err(error("the gas pass belongs to a Particles node"));
    };
    let scene = scene_hook::scene_of(plan, scheduled.node, time)?;
    // Filmed with the camera, particles stay in front of it: no gas between.
    if scene.volumes.is_empty() || particles.with_camera {
        encoder.clear_buffer(target, 0, None);
        return Ok(());
    }
    // The camera the particles are filmed through (as `nodes::particles::camera`).
    let index = particles
        .camera
        .at(time)
        .map_err(error)?
        .round()
        .clamp(0.0, 64.0) as usize;
    let camera = scene.camera(index, plan.width, plan.height);
    // Measured once for every particle system filming the same scene through the same
    // camera at this moment, into a buffer the renderer keeps, and copied to each.
    let key = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        format!(
            "{:?}{index}{}{}{}{:?}",
            scene_hook::scene_fingerprint(plan, scheduled.node, time)?,
            plan.width,
            plan.height,
            cx.scene_quick,
            time
        )
        .hash(&mut hasher);
        hasher.finish()
    };
    let bytes = u64::from(plan.width.div_ceil(2)) * u64::from(plan.height.div_ceil(2)) * 16;
    let offset = u64::from(nodes::particles::gas_at(plan.width, plan.height)) * 16;
    let mut kept = this
        .gas_kept
        .lock()
        .map_err(|_| error("gas lock poisoned"))?;
    if !matches!(&*kept, Some((k, b)) if *k == key && b.size() == bytes) {
        let buffer = match kept.take() {
            Some((_, b)) if b.size() == bytes => b,
            _ => this.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gas along the camera's rays"),
                size: bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
        };
        let wrote = renderer.gas(scene_hook::GasJob {
            device: &this.device,
            queue: &this.queue,
            encoder: &mut *encoder,
            scene: &scene,
            camera,
            width: plan.width,
            height: plan.height,
            target: &buffer,
            at: 0,
            quick: cx.scene_quick,
        })?;
        if !wrote {
            encoder.clear_buffer(target, 0, None);
            return Ok(());
        }
        *kept = Some((key, buffer));
    }
    let (_, buffer) = kept.as_ref().expect("kept above");
    encoder.copy_buffer_to_buffer(buffer, 0, target, offset, bytes);
    Ok(())
}

/// What decides this pass's picture besides its node's settings, for the frame cache.
pub(super) fn words(
    plan: &crate::plan::Plan,
    pass: &crate::plan::Pass,
    request: RenderRequest,
    words: &mut Vec<u32>,
    _value: &mut dyn FnMut(usize, &mut Vec<u32>),
) -> Result<()> {
    // The gas of the particles' scene: key what the scene holds, and how it is drawn.
    words.push(7);
    words.extend(crate::scene_hook::scene_fingerprint(
        plan,
        pass.node,
        request.time,
    )?);
    words.push(u32::from(request.scene_quick));
    Ok(())
}
