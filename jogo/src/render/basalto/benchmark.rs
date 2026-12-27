use super::super::*;
#[test]
#[ignore = "manual software Vulkan comparison"]
fn basalto_offscreen() {
    use wgpu::*;
    let mut u = Uniforms::zeroed();
    let portrait = std::env::var_os("ASTRA_PORTRAIT").is_some();
    u.fog_color = [0.09, 0.055, 0.15, 300.];
    u.light_color = if std::env::var_os("BASALTO_DARK").is_some() {
        [0.; 4]
    } else {
        [1.; 4]
    };
    u.sun_dir = [-0.5, 0.77, 0.39, 0.];
    u.anim_params = [0., 1., 0., 0.];
    u.water_sprite_layers = water_sprite_layers(0);
    let rig_test::Scene {
        device,
        queue,
        format,
        layout,
        opaque,
        ib,
        ub,
        ..
    } = rig_test::scene(&u);
    let mut rig = basalto::Renderer::new(&device, &queue, format, &layout);
    let mut app = App::build(AudioEngine::silent_for_test);
    let (width, height) = if portrait {
        (1152u32, 1152u32)
    } else {
        (768, 480)
    };
    let tex = device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&TextureViewDescriptor::default());
    let depth = Gfx::make_depth(&device, width, height);
    use crate::math::{mat_mul, perspective, view_matrix};

    use wgpu::util::DeviceExt;
    let seed = 20261212;
    let chunk = crate::generation::generate_chunk(seed, crate::chunk::ChunkPos::from_world(8, 8));
    app.world.insert_chunk(chunk);
    let terrain = crate::meshing::mesh_chunk(
        app.world.chunks().next().unwrap(),
        &app.world.registry,
        |p| app.world.get_block(p),
        |p| app.world.get_light(p),
    );
    let floor: Vec<_> = terrain
        .indices
        .iter()
        .map(|&i| GpuVertex::from(&terrain.vertices[i as usize]))
        .collect();
    let ground = device.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&floor),
        usage: BufferUsages::VERTEX,
    });
    let center = Vec3::new(8., app.world.surface_height(8, 8) as f32 + 25., 8.);
    let path = std::env::var("ASTRA_RGBA").unwrap_or_default();
    let key = path.trim_end_matches(".rgba").split('-').last().unwrap();
    let dir = if matches!(key, "three" | "air" | "up") {
        Vec3::new(-0.8, 0.4, 1.)
    } else {
        Vec3::new(0., 0.08, 1.)
    };
    let mut group: Vec<_> = (0..50)
        .map(|i| {
            Mob::new_slime(
                MobKind::MagmaCube,
                center,
                441 + i,
                [2, 1, 4][i as usize % 3],
            )
            .unwrap()
        })
        .collect();
    for count in if portrait {
        [
            if key == "sizes" || key == "neighbors" {
                3
            } else {
                1
            },
            0,
            0,
        ]
    } else {
        [1, 10, 50]
    } {
        if count == 0 {
            break;
        }
        let target = center
            + Vec3::new(
                0.,
                if portrait {
                    if count == 3 {
                        1.
                    } else {
                        if key == "air" {
                            0.85
                        } else {
                            0.55
                        }
                    }
                } else {
                    0.
                },
                0.,
            );
        let eye = target
            + dir.normalized()
                * if portrait {
                    if count == 3 {
                        7.6
                    } else {
                        3.8
                    }
                } else {
                    31.
                };
        {
            u.mvp = mat_mul(
                perspective(
                    if portrait { 0.70 } else { 1.12 },
                    width as f32 / height as f32,
                    0.1,
                    320.,
                ),
                view_matrix(eye, (target - eye).normalized()),
            );
            u.light_mvp = u.mvp;
            u.camera_pos = [eye.x, eye.y, eye.z, 160.];
            queue.write_buffer(&ub, 0, bytemuck::bytes_of(&u));
            for run in if portrait { 1..2 } else { 0..4 } {
                let enabled = run % 2 == 1;
                app.basalto.borrow_mut().reset();
                let mut times = vec![];
                for frame in 0..if portrait { 1 } else { 30 } {
                    let start = Instant::now();

                    let t = frame as f32 / 60.;
                    let mut f = app.basalto.borrow_mut();
                    if portrait && matches!(key, "flat" | "up") {
                        f.burst(center, t - 0.15, 1.);
                    }
                    f.clear(eye, t);
                    f.force_near = !enabled;
                    for (i, h) in group[..count].iter_mut().enumerate() {
                        let phase = (t * 1.7 + i as f32 * 0.31).fract();
                        let jump = if portrait {
                            match key {
                                "flat" => 0.98,
                                "up" => 0.1,
                                "air" => 0.35,
                                _ => 0.75,
                            }
                        } else {
                            phase
                        };
                        h.age = t;
                        h.yaw = std::f32::consts::PI;
                        h.slime.grounded = jump >= 0.7;
                        h.slime.jump_left = if jump > 0.94 { 0 } else { 8 };
                        h.vel.y = if h.slime.grounded {
                            0.
                        } else {
                            (1. - jump / 0.35) * crate::slime::jump_velocity(h.kind, h.slime.size)
                        };
                        let rise = if h.slime.grounded || portrait {
                            0.
                        } else {
                            jump * (0.7 - jump) * 6.
                        };
                        h.pos = if portrait {
                            let (x, z) = if count == 1 {
                                (0., 0.)
                            } else if key == "neighbors" {
                                [(-0.45, 0.4), (0., 0.7), (0.5, -0.7)][i]
                            } else {
                                [(-1.32, 0.), (-0.47, 0.), (0.91, 0.)][i]
                            };
                            center + Vec3::new(x, if key == "up" { 0.14 } else { 0. }, z)
                        } else {
                            let row = if count < 50 { 2 } else { i / 10 };
                            let d = if count == 1 {
                                31.
                            } else {
                                [12., 23., 34., 46., 60.][i % 5]
                            };
                            let x = if count == 1 {
                                0.
                            } else {
                                (i % 10) as f32 - 4.5
                            };
                            eye + Vec3::new(x * d * 0.16, (row as f32 - 2.) * d * 0.16 + rise - 1.2, -d)
                        };
                        assert!(f.add(h, eye, t, [u.light_color[0], 0.]));
                    }
                    rig.upload(&queue, &f);
                    drop(f);
                    let mut e = device.create_command_encoder(&Default::default());
                    {
                        let mut pass = e.begin_render_pass(&RenderPassDescriptor {
                            label: None,
                            color_attachments: &[Some(RenderPassColorAttachment {
                                view: &view,
                                resolve_target: None,
                                ops: Operations {
                                    load: LoadOp::Clear(Color {
                                        r: 0.64 * u.light_color[0] as f64,
                                        g: 0.65 * u.light_color[0] as f64,
                                        b: 0.62 * u.light_color[0] as f64,
                                        a: 1.,
                                    }),
                                    store: StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                                view: &depth,
                                depth_ops: Some(Operations {
                                    load: LoadOp::Clear(1.),
                                    store: StoreOp::Store,
                                }),
                                stencil_ops: None,
                            }),
                            timestamp_writes: None,
                            occlusion_query_set: None,
                        });
                        if !portrait {
                            pass.set_pipeline(&opaque);
                            pass.set_bind_group(0, &ib, &[]);
                            pass.set_vertex_buffer(0, ground.slice(..));
                            pass.draw(0..floor.len() as u32, 0..1);
                        }
                        rig.draw(&mut pass, &ib);
                    }
                    queue.submit([e.finish()]);
                    device.poll(Maintain::Wait);
                    if frame >= 10 {
                        times.push(start.elapsed().as_secs_f64());
                    }
                }
                if !portrait && run >= 2 {
                    times.sort_by(f64::total_cmp);
                    println!(
                        "Basalto {count} LOD {enabled} fps {:.2} mean_ms {:.3} worst_ms {:.3}",
                        20. / times.iter().sum::<f64>(),
                        times.iter().sum::<f64>() * 50.,
                        times[19] * 1000.
                    );
                }
            }
        }
    }
    if !portrait {
        return;
    }
    let read = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(width * height * 4),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut e = device.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(
        ImageCopyTexture {
            texture: &tex,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        ImageCopyBuffer {
            buffer: &read,
            layout: ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
        },
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([e.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    read.slice(..).map_async(MapMode::Read, move |r| {
        tx.send(r).unwrap();
    });
    device.poll(Maintain::Wait);
    rx.recv().unwrap().unwrap();
    let image = read.slice(..).get_mapped_range();
    assert!(
        image
            .chunks_exact(4)
            .filter(|p| p[0] as i32 - p[1] as i32 > 15)
            .count()
            > if portrait { 100 } else { 2 }
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
