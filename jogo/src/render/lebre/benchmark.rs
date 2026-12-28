use super::super::*;
#[test]
#[ignore = "manual software Vulkan benchmark"]
fn lebre_offscreen() {
    use wgpu::*;
    let mut u = Uniforms::zeroed();
    let portrait = std::env::var_os("ASTRA_PORTRAIT").is_some();
    u.fog_color = [0.09, 0.055, 0.15, 300.];
    u.light_color = if std::env::var_os("LEBRE_DARK").is_some() {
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
    let mut rig = lebre::Renderer::new(&device, &queue, format, &layout);
    let mut world = crate::world::World::new(20261212);
    let mut f = lebre::Frame::default();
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
    world.insert_chunk(chunk);
    let terrain = crate::meshing::mesh_chunk(
        world.chunks().next().unwrap(),
        &world.registry,
        |p| world.get_block(p),
        |p| world.get_light(p),
    );
    let floor: Vec<_> = terrain
        .indices
        .iter()
        .map(|&i| GpuVertex::from(&terrain.vertices[i as usize]))
        .collect();
    let center = Vec3::new(8., world.surface_height(8, 8) as f32 + 25., 8.);
    let path = std::env::var("ASTRA_RGBA").unwrap_or_default();
    let key = path.trim_end_matches(".rgba").split('-').last().unwrap();
    let ground = device.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&floor),
        usage: BufferUsages::VERTEX,
    });
    let dir = match key {
        "front" => Vec3::new(0., 0., 1.),
        "side" | "jump" | "prep" | "land" => Vec3::new(1., 0.08, 0.),
        "family" => Vec3::new(-0.25, 0.24, 1.),
        _ if portrait => Vec3::new(-0.92, 0.35, 1.),
        _ => Vec3::new(0., 0., 1.),
    };

    let mut group = [center; 50];
    for (count, d) in [
        (1usize, 15.),
        (10, 15.),
        (50, 15.),
        (1, 26.),
        (10, 26.),
        (50, 26.),
        (1, 6.),
        (1, 8.),
        (10, 8.),
        (50, 8.),
        (1, 10.),
        (10, 10.),
        (50, 10.),
    ] {
        if portrait && (count != 1 || d != 15.) {
            break;
        }
        let cols = count.min(10);
        for (i, m) in group[..count].iter_mut().enumerate() {
            *m = center
                + Vec3::new(
                    ((i % cols) as f32 - (cols - 1) as f32 * 0.5) * (2.12 * d / 14.),
                    ((count / cols - 1) as f32 * 0.5 - (i / cols) as f32) * (2.95 * d / 14.),
                    0.,
                );
        }
        {
            let target = center + Vec3::new(0., 0.74, 0.);
            let eye = target
                + dir.normalized()
                    * if portrait {
                        if key == "family" {
                            3.35
                        } else {
                            2.75
                        }
                    } else {
                        d
                    };
            u.mvp = mat_mul(
                perspective(
                    if portrait { 0.70 } else { 1.05 },
                    width as f32 / height as f32,
                    0.1,
                    320.,
                ),
                view_matrix(eye, (target - eye).normalized()),
            );
            u.light_mvp = u.mvp;
            u.camera_pos = [eye.x, eye.y, eye.z, 160.];
            queue.write_buffer(&ub, 0, bytemuck::bytes_of(&u));
            {
                let mut mobs: Vec<_> = group[..count]
                    .iter()
                    .enumerate()
                    .map(|(i, &p)| Mob::new(MobKind::Rabbit, p, 2 * i as u64 + 1))
                    .collect();
                for hopping in [true, false] {
                    if portrait && hopping {
                        continue;
                    }
                    let mut times = vec![];
                    for frame in 0..if portrait { 1 } else { 30 } {
                        let start = Instant::now();
                        let t = frame as f32 / 60.;
                        {
                            f.clear();
                            for (j, &pos) in group[..count].iter().enumerate() {
                                let yaw = std::f32::consts::PI;
                                if portrait {
                                    let jump = key == "jump";
                                    let color = if key == "dark" {
                                        5
                                    } else {
                                        key.parse().unwrap_or(0)
                                    };
                                    let ear = if jump {
                                        0.94
                                    } else if color == 5 {
                                        0.7
                                    } else if key == "prep" {
                                        0.44
                                    } else if key == "land" {
                                        0.62
                                    } else {
                                        0.07
                                    };
                                    let motion = lebre::Motion {
                                        color,
                                        ear: [ear; 2],
                                        seed: 93,
                                        air: jump as u8 as f32,
                                        squash: match key {
                                            "prep" => 1.,
                                            "land" => 0.78,
                                            _ => 0.,
                                        },
                                        ..Default::default()
                                    };
                                    if key == "family" {
                                        f.pose(
                                            pos + Vec3::new(0.4, 0., 0.),
                                            yaw,
                                            [1., 0.],
                                            0,
                                            lebre::Motion {
                                                baby: true,
                                                ..motion
                                            },
                                        );
                                    }
                                    f.pose(
                                        pos + Vec3::new(
                                            if key == "family" { -0.42 } else { 0. },
                                            if jump { 0.36 } else { 0. },
                                            0.,
                                        ),
                                        yaw,
                                        if key == "dark" { [0., 0.] } else { [1., 0.] },
                                        0,
                                        motion,
                                    );
                                } else {
                                    let m = &mut mobs[j];
                                    m.yaw = yaw;
                                    let phase = (t + j as f32 * 0.137) % 0.53;
                                    if hopping {
                                        m.vel.y = 5.2 - phase * 19.62;
                                        m.pos.y = pos.y + phase * (5.2 - 9.81 * phase);
                                    }
                                    f.add(m, &world, eye, t, [1., 0.]);
                                }
                            }
                            assert_eq!(
                                f.counts.iter().map(|a| a[0]).sum::<usize>(),
                                count + usize::from(key == "family")
                            );
                            rig.upload(&queue, &f);
                        }
                        let mut e = device.create_command_encoder(&Default::default());
                        {
                            let mut pass = e.begin_render_pass(&RenderPassDescriptor {
                                label: None,
                                color_attachments: &[Some(RenderPassColorAttachment {
                                    view: &view,
                                    resolve_target: None,
                                    ops: Operations {
                                        load: LoadOp::Clear(Color {
                                            r: if key == "dark" {
                                                0.002
                                            } else if portrait {
                                                0.49
                                            } else {
                                                0.021
                                            },
                                            g: if key == "dark" {
                                                0.003
                                            } else if portrait {
                                                0.58
                                            } else {
                                                0.005
                                            },
                                            b: if key == "dark" {
                                                0.005
                                            } else if portrait {
                                                0.67
                                            } else {
                                                0.024
                                            },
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
                    if !portrait {
                        times.sort_by(f64::total_cmp);
                        println!(
                            "Lebre distance={d} hopping={hopping} {count} fps {:.2} mean_ms {:.3} worst_ms {:.3}",
                            20. / times.iter().sum::<f64>(),
                            times.iter().sum::<f64>() * 50.,
                            times[19] * 1000.
                        );
                    }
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
            .filter(|p| p[1] > 90 && p[2] > 90 && p[0] != image[0])
            .count()
            > if portrait { 100 } else { 2 }
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
