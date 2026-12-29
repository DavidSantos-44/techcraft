use super::super::*;
#[test]
#[ignore = "manual software Vulkan benchmark"]
fn bambu_offscreen() {
    use wgpu::*;
    let mut u = Uniforms::zeroed();
    let portrait = std::env::var_os("ASTRA_PORTRAIT").is_some();
    u.fog_color = [0.09, 0.055, 0.15, 300.];
    u.light_color = if std::env::var_os("BAMBU_DARK").is_some() {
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
    let mut rig = bambu::Renderer::new(&device, &queue, format, &layout);
    let mut world = crate::world::World::new(20261212);
    let mut f = bambu::Frame::default();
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
    let mut floor = floor;
    if portrait {
        floor.clear();
        push_box(
            &mut floor,
            center,
            Vec3::new(-9., -0.25, -9.),
            Vec3::new(9., 0., 9.),
            0.,
            crate::texture::TILE_STONE,
            crate::texture::TILE_STONE,
            [0.62, 0.66, 0.7],
            [1., 0.],
        );
    }
    let ground = device.create_buffer_init(&util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&floor),
        usage: BufferUsages::VERTEX,
    });
    let dir = match key {
        "front" => Vec3::new(0., 0.05, -1.),
        "side" => Vec3::new(-1., 0.04, 0.),
        "seated" => Vec3::new(0.84, 0.38, -1.),
        "sit" => Vec3::new(0., 0.1, -1.),
        "sleep" | "roll" => Vec3::new(0.7, 0.85, -1.),
        _ if portrait && key.parse::<usize>().is_ok() => Vec3::new(0., 0.12, -1.),
        "walk" => Vec3::new(-1., 0.09, -0.38),
        _ if portrait => Vec3::new(-0.82, 0.22, -1.),
        _ => Vec3::new(0., 0.85, 1.),
    };
    let mut group = [center; 50];
    for (count, d) in [(1usize, 23.), (10, 23.), (50, 23.)] {
        if portrait && count > 1 {
            break;
        }
        let cols = count.min(10);
        for (i, m) in group[..count].iter_mut().enumerate() {
            *m = center
                + Vec3::new(
                    ((i % cols) as f32 - (cols - 1) as f32 * 0.5) * 2.2,
                    0.,
                    ((i / cols) as f32 - (count / cols - 1) as f32 * 0.5) * 3.4,
                );
        }
        {
            let target = center + Vec3::new(0., if key == "baby" { 0.35 } else { 0.68 }, 0.);
            let eye = target + dir.normalized() * if portrait { 3.3 } else { d };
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
                {
                    let mut times = vec![];
                    for frame in 0..if portrait { 1 } else { 30 } {
                        let start = Instant::now();
                        let t = frame as f32 / 60.;
                        {
                            f.clear();
                            for (j, &pos) in group[..count].iter().enumerate() {
                                let motion = bambu::Motion {
                                    t: t + 0.4,
                                    phase: t * 5. + j as f32,
                                    walk: (!portrait || key == "walk") as u8 as f32,
                                    gene: if portrait {
                                        key.parse().unwrap_or(0)
                                    } else {
                                        j % 7
                                    },
                                    baby: key == "baby",
                                    sit: matches!(key, "sit" | "seated") as u8 as f32,
                                    food: if matches!(key, "sit" | "seated") {
                                        2.8
                                    } else {
                                        0.
                                    },
                                    roll: if key == "roll" { 0.5 } else { 0. },
                                    sleep: (key == "sleep") as u8 as f32,
                                    ..Default::default()
                                };
                                let yaw = if portrait { 0. } else { 1.57 };
                                let q =
                                    pos + Vec3::new(-1.5 * t, 0., 0.08 * (t * 2. + j as f32).sin());
                                f.pose(
                                    q,
                                    yaw,
                                    [1., 0.],
                                    if portrait {
                                        0
                                    } else {
                                        bambu::lod((q - eye).length())
                                    },
                                    motion,
                                );
                            }
                            assert_eq!(f.counts.iter().map(|a| a[0]).sum::<usize>(), count);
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
                                            r: if portrait { 0.065 } else { 0.021 },
                                            g: if portrait { 0.082 } else { 0.005 },
                                            b: if portrait { 0.12 } else { 0.024 },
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
                            {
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
                            "Bambu distance={d} {count} fps {:.2} mean_ms {:.3} worst_ms {:.3}",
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
