use super::super::*;
#[test]
#[ignore = "manual software Vulkan benchmark"]
fn fenda_offscreen() {
    use wgpu::*;
    let mut u = Uniforms::zeroed();
    let portrait = std::env::var_os("ASTRA_PORTRAIT").is_some();
    u.fog_color = [0.09, 0.055, 0.15, 300.];
    u.light_color = if std::env::var_os("FENDA_DARK").is_some() {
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
    let mut rig = fenda::Renderer::new(&device, &queue, format, &layout);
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
    let dir = match key {
        "side" => Vec3::new(1., 0., 0.),
        "three" | "crawl" => Vec3::new(-0.81, 0.24, 1.),
        _ => Vec3::new(0., 0., 1.),
    };
    let mut group: Vec<_> = (0..50)
        .map(|i| Mob::new(MobKind::Endermite, center, 441 + i as u64))
        .collect();
    let vb = device.create_buffer(&BufferDescriptor {
        label: None,
        size: 65536 * std::mem::size_of::<GpuVertex>() as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut cubes = Vec::with_capacity(65536);
    for count in [1usize, 10, 50] {
        if portrait && count != 1 {
            break;
        }
        let cols = count.min(10);
        for (i, m) in group[..count].iter_mut().enumerate() {
            m.pos = center
                + Vec3::new(
                    ((i % cols) as f32 - (cols - 1) as f32 * 0.5) * 0.62,
                    ((count / cols - 1) as f32 * 0.5 - (i / cols) as f32) * 0.36,
                    0.,
                );
            m.yaw = std::f32::consts::PI;
        }
        {
            let d = 4.;
            let mut pool = crate::anim::ParticleSystem::new(1600, 123);

            let target = center + Vec3::new(0., 0.085, if portrait { 0.04 } else { 0. });
            let eye = target + dir.normalized() * if portrait { 1.08 } else { d };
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
                let update =
                    |pool: &mut crate::anim::ParticleSystem, group: &mut [Mob], step: usize| {
                        for mob in group {
                            mob.age = step as f32 / 60.;
                            super::emit(pool, mob, eye, 1. / 60.);
                        }
                        pool.update(1. / 60.);
                    };
                for j in 1..=80 {
                    update(&mut pool, &mut group[..count], j);
                }
                let mut times = vec![];
                for frame in 0..if portrait { 1 } else { 30 } {
                    let start = Instant::now();
                    update(&mut pool, &mut group[..count], 81 + frame);
                    cubes.clear();
                    for p in pool.particles() {
                        let r = (p.size * p.alpha()).max(0.004);
                        let v = Vec3::new(r, r, r);
                        push_box(
                            &mut cubes,
                            p.pos,
                            v * (-1.),
                            v,
                            p.age * 3.,
                            p.tile,
                            p.tile,
                            p.tint,
                            [1., 1.],
                        );
                    }
                    queue.write_buffer(&vb, 0, bytemuck::cast_slice(&cubes));
                    let t = frame as f32 / 60.;
                    for mob in &mut group[..count] {
                        mob.walk_phase = if portrait { 0.84 } else { t * 4. };
                        mob.vel.x = if !portrait || key == "crawl" { 1.6 } else { 0. };
                    }
                    {
                        let mut f = app.fenda.borrow_mut();
                        f.clear();
                        for h in &group[..count] {
                            assert!(f.add(h, eye, t, [u.light_color[0], 0.]));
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
                                        r: 0.021,
                                        g: 0.015,
                                        b: 0.024,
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
                        pass.set_pipeline(&opaque);
                        pass.set_bind_group(0, &ib, &[]);
                        pass.set_vertex_buffer(0, vb.slice(..));
                        pass.draw(0..cubes.len() as u32, 0..1);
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
                        "Fenda {count} fps {:.2} worst {:.2}",
                        20. / times.iter().sum::<f64>(),
                        1. / times[19]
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
            .filter(|p| p[0] > 160 && p[2] > 160)
            .count()
            > if portrait { 100 } else { 2 }
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
