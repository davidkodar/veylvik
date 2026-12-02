//! How much gas lies along each pixel's camera ray, for particles in the scene to be dimmed by what lies in front of them: four values a pixel (gas.wgsl), from the same media both renderers draw.
use crate::Engine;
use veylvik_render::Result;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Gas {
    camera: [[f32; 4]; 3],
    lens: [f32; 4],
    counts: [f32; 4],
}
/// Steps along each ray: enough for where the gas lies, its depth is only a guide.
const STEPS: f32 = 64.0;
impl Engine {
    fn gas_pipeline(&self, device: &wgpu::Device) -> &wgpu::ComputePipeline {
        self.gas_pass.get_or_init(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("3D gas for particles"),
                source: wgpu::ShaderSource::Wgsl(
                    format!(
                        "{}\n{}",
                        veylvik_trace::VOLUME_WGSL,
                        include_str!("gas.wgsl")
                    )
                    .into(),
                ),
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("3D gas for particles"),
                layout: None,
                module: &module,
                entry_point: Some("gas_along_rays"),
                compilation_options: Default::default(),
                cache: None,
            })
        })
    }
    /// Writes the gas along each pixel's ray into the job's target; false when the scene
    /// has none.
    pub(crate) fn particle_gas(&self, job: veylvik_render::GasJob<'_>) -> Result<bool> {
        let (device, queue) = (job.device, job.queue);
        // How much gas lies along each ray, for dimming particles: soft, so read from the
        // baked grid in every render.
        let (media, grid) = self.media(device, queue, job.encoder, job.scene, true)?;
        if media.is_empty() {
            return Ok(false);
        }
        let count = media.len();
        let media: Vec<[f32; 4]> = media.into_iter().flatten().collect();
        let camera = &job.camera;
        let gas = Gas {
            camera: [camera.world[0], camera.world[1], camera.world[2]],
            lens: [
                veylvik_scene::home_distance(job.width, camera.focal_length, camera.sensor_width),
                job.width as f32,
                job.height as f32,
                job.at as f32,
            ],
            counts: [count as f32, STEPS, f32::from(u8::from(job.quick)), 0.0],
        };
        let uniform = veylvik_render::filled(
            device,
            queue,
            "3D gas",
            bytemuck::bytes_of(&gas),
            wgpu::BufferUsages::UNIFORM,
        )?;
        let media = veylvik_render::filled(
            device,
            queue,
            "3D gas media",
            bytemuck::cast_slice(&media),
            wgpu::BufferUsages::STORAGE,
        )?;
        let pipeline = self.gas_pipeline(device);
        let noise = self.noise(device, queue);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3D gas"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: media.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&grid),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: job.target.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&noise.view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&noise.sampler),
                },
            ],
        });
        let mut pass = job
            .encoder
            .begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("3D gas"),
                timestamp_writes: None,
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(
            job.width.div_ceil(2).div_ceil(8),
            job.height.div_ceil(2).div_ceil(8),
            1,
        );
        Ok(true)
    }
}
