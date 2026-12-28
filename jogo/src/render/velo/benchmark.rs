use super::super::*;
#[test]
#[ignore = "manual software Vulkan comparison"]
fn velo_offscreen() {
    use wgpu::*;
    let mut u = Uniforms::zeroed();
    let portrait = std::env::var_os("ASTRA_PORTRAIT").is_some();
    u.fog_color = [0.09, 0.055, 0.15, 300.];
    u.light_color = [1.; 4];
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
    let mut rig = velo::Renderer::new(&device, &queue, format, &layout);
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
    let vb = device.create_buffer(&BufferDescriptor {
        label: None,
        size: 131072 * std::mem::size_of::<GpuVertex>() as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut vertices = Vec::with_capacity(131072);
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
    let center = Vec3::new(8., app.world.surface_height(8, 8) as f32 + 1., 8.);
    let path = std::env::var("ASTRA_RGBA").unwrap_or_default();
    let key = path.trim_end_matches(".rgba").split('-').last().unwrap();
    let dir = match key {
        "side" => Vec3::new(1., 0., 0.),
        "three" | "root" | "bare" | "baby" | "rainbow" | "walk" => Vec3::new(-0.81, 0.24, 1.),
        _ => Vec3::new(0., 0., 1.),
    };
    let mut group: Vec<_> = (0..50)
        .map(|i| Mob::new(MobKind::Sheep, center, 441 + i as u64))
        .collect();
    for count in [1usize, 10, 50] {
        if portrait && count != 1 {
            break;
        }
        let cols = count.min(10);
        for (i, m) in group[..count].iter_mut().enumerate() {
            m.pos = center
                + Vec3::new(
                    (i % cols) as f32 * 1.42 - (cols - 1) as f32 * 0.71,
                    0.,
                    ((count / cols - 1) as f32 * 0.5 - (i / cols) as f32) * 1.66,
                );
            if !portrait {
                m.pos.y = app
                    .world
                    .surface_height(m.pos.x.floor() as i32, m.pos.z.floor() as i32)
                    as f32
                    + 1.;
                m.restore_wool_color(crate::dye_palette::DyeColor::ALL[i % 16]);
            }
            m.yaw = std::f32::consts::PI;
        }
        for (lod, d) in [13.].into_iter().enumerate() {
            if portrait && lod != 0 {
                break;
            }
            let target = center + Vec3::new(0., 0.58, if portrait { 0.02 } else { 0. });
            let eye = target + dir.normalized() * if portrait { 3.2 } else { d };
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
                let new = run % 2 == 1;
                let mut times = vec![];
                for frame in 0..if portrait { 1 } else { 110 } {
                    let start = Instant::now();
                    vertices.clear();
                    let t = frame as f32 / 60.;
                    for mob in &mut group[..count] {
                        mob.age = t;
                        mob.walk_phase = t * 4.;
                        mob.vel.x = 1.6;
                    }
                    if new {
                        let mut f = app.velo.borrow_mut();
                        f.clear();
                        for h in &group[..count] {
                            if portrait {
                                let motion = super::Motion {
                                    shorn: key == "bare",
                                    root: (key == "root") as u8 as f32,
                                    coat: if key == "rainbow" { 16 } else { 0 },
                                    baby: key == "baby",
                                    walk: (key == "walk") as u8 as f32,
                                    phase: 1.57,
                                    ..Default::default()
                                };
                                f.pack(lod, h.pos, h.yaw, motion, [1., 0.]);
                            } else {
                                assert!(f.add(h, eye, t, [1., 0.]));
                            }
                        }
                        assert_eq!(f.counts[lod][2], count);
                        rig.upload(&queue, &f);
                    } else {
                        for m in &group[..count] {
                            app.mob_vertices(&mut vertices, m);
                        }
                    }
                    if !vertices.is_empty() {
                        queue.write_buffer(&vb, 0, bytemuck::cast_slice(&vertices));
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
                                        r: 0.105,
                                        g: 0.078,
                                        b: 0.163,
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
                        if new {
                            rig.draw(&mut pass, &ib);
                        }
                        if !vertices.is_empty() {
                            pass.set_pipeline(&opaque);
                            pass.set_bind_group(0, &ib, &[]);
                            pass.set_vertex_buffer(0, vb.slice(..));
                            pass.draw(0..vertices.len() as u32, 0..1);
                        }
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
                        "Velo {count} new {new} fps {:.2} low {:.2}",
                        100. / times.iter().sum::<f64>(),
                        1. / times[99]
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
            .filter(|p| p[0] < 65 || p[0] > 160)
            .count()
            > if portrait { 100 } else { 2 }
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
