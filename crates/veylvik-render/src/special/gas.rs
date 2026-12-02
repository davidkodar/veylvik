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
    let wrote = renderer.gas(scene_hook::GasJob {
        device: &this.device,
        queue: &this.queue,
        encoder: &mut *encoder,
        scene: &scene,
        camera,
        width: plan.width,
        height: plan.height,
        target,
        at: nodes::particles::gas_at(plan.width, plan.height),
        quick: cx.scene_quick,
    })?;
    if !wrote {
        encoder.clear_buffer(target, 0, None);
    }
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
