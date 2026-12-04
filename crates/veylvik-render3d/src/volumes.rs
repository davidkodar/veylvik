//! Volumes (smoke, mist, haze) in the interactive renderer: after the solids, a pass steps each pixel's camera ray through the media to the nearest solid (volume_pass.wgsl), with the same medium the path tracer reads (veylvik-trace's volume.wgsl).
use crate::Engine;
use veylvik_render::Result;
use veylvik_trace::{Medium, VolumeShape};

/// Steps along each camera ray through the media, at most.
const STEPS_MOST: u32 = 512;

/// A scene's volume as both renderers read it.
pub(crate) fn medium(v: &veylvik_scene::Volume) -> Medium {
    use veylvik_document::nodes::VolumeShape as S;
    Medium {
        world: v.world,
        size: v.size,
        // A grid from a file fills its whole box.
        shape: match v.shape {
            _ if v.grid.is_some() => VolumeShape::Box,
            S::Box => VolumeShape::Box,
            S::Sphere => VolumeShape::Sphere,
            S::Ground => VolumeShape::Ground,
        },
        // Density is per 100 pixels.
        sigma: v.density / 100.0,
        absorption: v.absorption,
        forward: v.forward,
        softness: v.softness,
        colour: v.colour,
        noise: v.noise,
        noise_size: v.noise_size,
        detail: v.detail,
        seed: v.seed,
        drift: v.drift,
        glow: v.glow,
        glow_colour: v.glow_colour,
        core_colour: v.core_colour,
        wisps: v.wisps,
        swirl: v.swirl.to_radians(),
        swirl_falloff: v.swirl_falloff,
        heart_colour: v.heart_colour,
        from_file: v.grid.is_some(),
        fine: v.fine_detail,
        glow_by_thickness: v.glow_by_thickness,
        coverage: v.coverage,
        lit_glow: v.lit_glow,
        hue_spread: v.hue_spread,
        ragged: v.ragged,
        hollow: v.hollow,
        arms: v.arms,
        arm_pitch: v.arm_pitch,
        arm_width: v.arm_width,
        between_arms: v.between_arms,
        field: None,
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Fog {
    camera: [[f32; 4]; 3],
    lens: [f32; 4],
    counts: [f32; 4],
    /// 1: the camera's view reads the baked grid too (the viewer's quick look).
    modes: [f32; 4],
}
/// What the volume pass reads: the solids' picture and depth, the scene's lights and
/// shadow maps, and the environment.
pub(crate) struct Behind<'a> {
    pub resolved: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub lights: &'a wgpu::Buffer,
    pub light_count: usize,
    /// Each light's star size in pixels in this frame (0: not seen) and brightness, in the
    /// lights' order.
    pub stars: Vec<[f32; 2]>,
    pub environment: &'a wgpu::Buffer,
    pub shadow_maps: &'a wgpu::TextureView,
    pub shadow_sampler: &'a wgpu::Sampler,
    pub strength: f32,
    /// The viewer's quick look: noisy volumes from their baked grid.
    pub quick: bool,
    /// The viewer while something is dragged: stepped through at half the resolution.
    pub rough: bool,
}
/// The volume pass's three programs: every pixel, or one of each 2 x 2 block and then
/// every pixel from those.
pub(crate) struct Pipelines {
    full: wgpu::ComputePipeline,
    half: wgpu::ComputePipeline,
    up: wgpu::ComputePipeline,
    light: wgpu::ComputePipeline,
    stars: wgpu::ComputePipeline,
}
/// How many dispatches the march walks its rays in (volume_pass.wgsl's STRETCHES).
const STRETCHES: u32 = 16;
/// The most cells all volumes' light grids hold together (16 bytes each: 32 MiB), the
/// most along a side, and the deepest the stacked grids may be.
const LIGHT_CELLS_MOST: f64 = 2.0 * 1024.0 * 1024.0;
const LIGHT_SIDE_MOST: u32 = 128;
const LIGHT_DEPTH_MOST: u32 = 2048;
/// Each volume's light grid, stacked along z: (first cell along z, cells along x, y, z),
/// about as fine every way, sharing the cells between the volumes; and the whole extent.
fn light_layout(sizes: &[[f32; 3]]) -> (Vec<[u32; 4]>, [u32; 3]) {
    let mut budget = LIGHT_CELLS_MOST / sizes.len().max(1) as f64;
    loop {
        let mut z = 0;
        let slabs: Vec<[u32; 4]> = sizes
            .iter()
            .map(|size| {
                let s = size.map(|s| f64::from(s.max(1.0)));
                let cell = (s[0] * s[1] * s[2] / budget).cbrt();
                let [x, y, d] = s.map(|s| ((s / cell).round() as u32).clamp(2, LIGHT_SIDE_MOST));
                let slab = [z, x, y, d];
                z += d;
                slab
            })
            .collect();
        if z <= LIGHT_DEPTH_MOST || budget < 16.0 {
            let x = slabs.iter().map(|s| s[1]).max().unwrap_or(1);
            let y = slabs.iter().map(|s| s[2]).max().unwrap_or(1);
            return (slabs, [x, y, z.clamp(1, LIGHT_DEPTH_MOST)]);
        }
        budget *= 0.8;
    }
}
impl Engine {
    fn volume_pipeline(&self, device: &wgpu::Device) -> &Pipelines {
        self.volume_pass.get_or_init(|| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("3D volumes"),
                source: wgpu::ShaderSource::Wgsl(
                    format!(
                        "{}{}\n{}\n{}",
                        include_str!("scene.wgsl"),
                        veylvik_render::ENVIRONMENT_WGSL,
                        veylvik_trace::VOLUME_WGSL,
                        include_str!("volume_pass.wgsl")
                    )
                    .into(),
                ),
            });
            let make = |entry| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("3D volumes"),
                    layout: None,
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            };
            Pipelines {
                full: make("through_volumes"),
                half: make("through_volumes_half"),
                up: make("volumes_up"),
                light: make("light_cells"),
                stars: make("lights_as_stars"),
            }
        })
    }
    /// The picture with the scene's volumes in front of and among its solids, or None when
    /// it has none.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn through_volumes(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &veylvik_scene::Scene,
        camera: &veylvik_scene::Camera,
        [width, height]: [u32; 2],
        behind: Behind<'_>,
    ) -> Result<Option<wgpu::TextureView>> {
        let any_star = behind.stars.iter().any(|s| s[0] > 0.0 && s[1] > 0.0);
        if scene.volumes.is_empty() && !any_star {
            return Ok(None);
        }
        // Baked in every render: the light's way through the gas reads the grid; the
        // camera's view reads it only in the viewer's quick look.
        let (media, grid) = if scene.volumes.is_empty() {
            (Vec::new(), self.empty_grid(device))
        } else {
            self.media(device, queue, encoder, scene, true)?
        };
        if media.is_empty() && !any_star {
            return Ok(None);
        }
        let noise = self.noise(device, queue);
        let count = media.len();
        let mut media: Vec<[f32; 4]> = media.into_iter().flatten().collect();
        // A buffer is never empty, though no volume reads it.
        if media.is_empty() {
            media.push([0.0; 4]);
        }
        let pipelines = self.volume_pipeline(device);
        let pipeline = if behind.rough {
            &pipelines.half
        } else {
            &pipelines.full
        };
        let fogged = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("3D volumes"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::COLOUR,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let fog = Fog {
            camera: [camera.world[0], camera.world[1], camera.world[2]],
            lens: [
                veylvik_scene::home_distance(width, camera.focal_length, camera.sensor_width),
                width as f32,
                height as f32,
                crate::NEAR,
            ],
            counts: [
                count as f32,
                behind.light_count as f32,
                behind.strength,
                // As many as the volume that asks for most (the viewer's or an output's).
                scene
                    .volumes
                    .iter()
                    .map(|v| {
                        if behind.quick {
                            v.preview_steps
                        } else {
                            v.final_steps
                        }
                    })
                    .max()
                    .unwrap_or(64)
                    .clamp(8, STEPS_MOST) as f32,
            ],
            modes: [f32::from(u8::from(behind.quick)), 1.0, 0.0, 0.0],
        };
        let uniform = veylvik_render::filled(
            device,
            queue,
            "3D volumes",
            bytemuck::bytes_of(&fog),
            wgpu::BufferUsages::UNIFORM,
        )?;
        let media = veylvik_render::filled(
            device,
            queue,
            "3D media",
            bytemuck::cast_slice(&media),
            wgpu::BufferUsages::STORAGE,
        )?;
        let scene_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3D volumes scene"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: behind.lights.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: behind.environment.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(behind.shadow_maps),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(behind.shadow_sampler),
                },
            ],
        });
        let texture = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: width.div_ceil(2),
                        height: height.div_ceil(2),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let halves = behind.rough.then(|| {
            (
                texture("3D volumes at half size", crate::COLOUR),
                texture(
                    "3D volumes' solids at half size",
                    wgpu::TextureFormat::R32Float,
                ),
            )
        });
        let view = wgpu::BindingResource::TextureView;
        // The light grid: how much gas lies towards the sky and the first lights from each
        // cell of each volume, worked out once before the camera's rays read it.
        // (world to box rows, box to world, size) of each volume packed above.
        type Placed = ([[f32; 4]; 3], [[f32; 4]; 4], [f32; 3]);
        let boxes: Vec<Placed> = scene
            .volumes
            .iter()
            .map(medium)
            .filter_map(|m| m.packed().map(|p| ([p[0], p[1], p[2]], m.world, m.size)))
            .collect();
        let (slabs, extent) = light_layout(&boxes.iter().map(|b| b.2).collect::<Vec<_>>());
        let mut table: Vec<[f32; 4]> = Vec::with_capacity(boxes.len() * 8);
        for ((to_box, world, size), slab) in boxes.iter().zip(&slabs) {
            table.extend([
                to_box[0], to_box[1], to_box[2], world[0], world[1], world[2],
            ]);
            table.push(slab.map(|c| c as f32));
            let half = size.map(|s| s.max(1e-3) * 0.5);
            table.push([half[0], half[1], half[2], half[0] * half[1] * half[2]]);
        }
        if table.is_empty() {
            table.push([0.0; 4]);
        }
        let light_slabs = veylvik_render::filled(
            device,
            queue,
            "3D volumes' light grids",
            bytemuck::cast_slice(&table),
            wgpu::BufferUsages::STORAGE,
        )?;
        let light_cells = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3D volumes' light grids"),
            size: wgpu::Extent3d {
                width: extent[0],
                height: extent[1],
                depth_or_array_layers: extent[2],
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let light_view = light_cells.create_view(&Default::default());
        {
            let light = &pipelines.light;
            let lights_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3D volumes' light grids"),
                layout: &light.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 1,
                    resource: behind.lights.as_entire_binding(),
                }],
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3D volumes' light grids"),
                layout: &light.get_bind_group_layout(1),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: media.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: view(&grid),
                    },
                    wgpu::BindGroupEntry {
                        binding: 10,
                        resource: view(&noise.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 11,
                        resource: wgpu::BindingResource::Sampler(&noise.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 12,
                        resource: view(&light_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 14,
                        resource: light_slabs.as_entire_binding(),
                    },
                ],
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("3D volumes' light grids"),
                timestamp_writes: None,
            });
            pass.set_pipeline(light);
            pass.set_bind_group(0, &lights_group, &[]);
            pass.set_bind_group(1, &group, &[]);
            pass.dispatch_workgroups(
                extent[0].div_ceil(4),
                extent[1].div_ceil(4),
                extent[2].div_ceil(4),
            );
        }
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: view(behind.resolved),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: view(behind.depth),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: media.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: view(&grid),
            },
            wgpu::BindGroupEntry {
                binding: 10,
                resource: view(&noise.view),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::Sampler(&noise.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 13,
                resource: view(&light_view),
            },
            wgpu::BindGroupEntry {
                binding: 14,
                resource: light_slabs.as_entire_binding(),
            },
        ];
        match &halves {
            None => entries.push(wgpu::BindGroupEntry {
                binding: 3,
                resource: view(&fogged),
            }),
            Some((light, far)) => entries.extend([
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: view(light),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: view(far),
                },
            ]),
        }
        // The march walks every ray in stretches (volume_pass.wgsl's STRETCH steps a
        // dispatch), keeping where each ray is in `rays`, so no thread of the card runs
        // long and the card can turn to other programs, such as the desktop, between them.
        let (w, h) = match halves {
            Some(_) => (width.div_ceil(2), height.div_ceil(2)),
            None => (width, height),
        };
        let rays = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3D volumes' rays"),
            size: u64::from(w) * u64::from(h) * 32,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let mut stretches = Vec::with_capacity(STRETCHES as usize);
        for stretch in 0..STRETCHES {
            let mut own = fog;
            own.modes[3] = stretch as f32;
            let own = veylvik_render::filled(
                device,
                queue,
                "3D volumes stretch",
                bytemuck::bytes_of(&own),
                wgpu::BufferUsages::UNIFORM,
            )?;
            let mut with = entries.clone();
            with[0] = wgpu::BindGroupEntry {
                binding: 0,
                resource: own.as_entire_binding(),
            };
            with.push(wgpu::BindGroupEntry {
                binding: 18,
                resource: rays.as_entire_binding(),
            });
            stretches.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3D volumes"),
                layout: &pipeline.get_bind_group_layout(1),
                entries: &with,
            }));
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("3D volumes"),
                timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &scene_group, &[]);
            for group in &stretches {
                pass.set_bind_group(1, group, &[]);
                pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
            }
        }
        if let Some((light, far)) = &halves {
            // Brought back up to every pixel.
            let up = &pipelines.up;
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3D volumes brought up"),
                layout: &up.get_bind_group_layout(1),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: view(behind.resolved),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: view(behind.depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: view(&fogged),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: view(light),
                    },
                    wgpu::BindGroupEntry {
                        binding: 9,
                        resource: view(far),
                    },
                ],
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("3D volumes brought up"),
                timestamp_writes: None,
            });
            let nothing = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("3D volumes brought up (nothing)"),
                layout: &up.get_bind_group_layout(0),
                entries: &[],
            });
            pass.set_pipeline(up);
            pass.set_bind_group(0, &nothing, &[]);
            pass.set_bind_group(1, &group, &[]);
            pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
        }
        if !any_star {
            return Ok(Some(fogged));
        }
        // The lights seen as stars, over the finished picture.
        let starred = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("3D lights as stars"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::COLOUR,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let sizes: Vec<[f32; 4]> = behind
            .stars
            .iter()
            .map(|s| [s[0], s[1], 0.0, 0.0])
            .collect();
        let sizes = veylvik_render::filled(
            device,
            queue,
            "3D lights as stars",
            bytemuck::cast_slice(&sizes),
            wgpu::BufferUsages::STORAGE,
        )?;
        let program = &pipelines.stars;
        let lights_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3D lights as stars"),
            layout: &program.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 1,
                resource: behind.lights.as_entire_binding(),
            }],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3D lights as stars"),
            layout: &program.get_bind_group_layout(1),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: view(behind.depth),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: media.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: view(&grid),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: view(&noise.view),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::Sampler(&noise.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 15,
                    resource: sizes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 16,
                    resource: view(&fogged),
                },
                wgpu::BindGroupEntry {
                    binding: 17,
                    resource: view(&starred),
                },
            ],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("3D lights as stars"),
            timestamp_writes: None,
        });
        pass.set_pipeline(program);
        pass.set_bind_group(0, &lights_group, &[]);
        pass.set_bind_group(1, &group, &[]);
        pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
        drop(pass);
        Ok(Some(starred))
    }
}
