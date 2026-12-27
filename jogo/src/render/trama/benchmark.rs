use super::super::*;
#[test]
#[ignore = "manual software Vulkan comparison"]
fn trama_offscreen() {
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
    let mut rig = trama::Renderer::new(&device, &queue, format, &layout);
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
        size: 65536 * std::mem::size_of::<GpuVertex>() as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut vertices = Vec::with_capacity(65536);
    use crate::math::{mat_mul, perspective, view_matrix};
    let root = std::path::PathBuf::from(std::env::var_os("ASTRA_STAGE").unwrap());
    let entry = crate::shell::list_worlds(&root.join("mundos"))
        .into_iter()
        .find(|w| w.slug == "trama-campo")
        .unwrap();
    app.load_save_from(&entry.save_path).unwrap();
    let mut group: Vec<_> = app
        .mobs
        .iter()
        .filter(|m| m.kind == MobKind::CaveSpider)
        .cloned()
        .collect();
    assert_eq!(group.len(), 10);
    assert!(group.iter().all(|m| m.kind == MobKind::CaveSpider));
    for i in 10..50 {
        group.push(Mob::new(MobKind::CaveSpider, Vec3::ZERO, 11001 + i * 2));
    }
    let center = Vec3::new(8., 105., 5.);
    let path = std::env::var("ASTRA_RGBA").unwrap_or_default();
    let dir = if path.contains("top") {
        Vec3::new(0., 1., 0.001)
    } else if path.contains("wall") {
        Vec3::new(1., 0.12, -0.8)
    } else if path.contains("side") {
        Vec3::new(1., 0.015, 0.0)
    } else if portrait && !path.contains("front") {
        Vec3::new(0.62, 0.12, 1.)
    } else {
        Vec3::new(0., 0., 1.)
    };
    for count in [1, 10, 50] {
        if portrait && count != 1 {
            break;
        }
        let columns = count.min(10);
        for (i, m) in group.iter_mut().enumerate() {
            m.pos = center
                + Vec3::new(
                    (i % columns) as f32 * 3. - (columns - 1) as f32 * 1.5,
                    0.,
                    ((count / columns - 1) as f32 * 0.5 - (i / columns) as f32) * 2.6,
                );
            m.yaw = std::f32::consts::PI;
            m.kind = if i % 2 == 0 {
                MobKind::CaveSpider
            } else {
                MobKind::Spider
            };
            m.cave_climbing = i % 4 == 0;
            if m.cave_climbing {
                m.pos.y += 0.8;
            }
        }
        for (lod, d) in [13., 36., 70.].into_iter().enumerate() {
            if portrait && lod != 0 {
                break;
            }
            let target = center
                + Vec3::new(
                    0.,
                    if path.contains("wall") {
                        0.
                    } else if portrait {
                        0.52
                    } else {
                        1.14
                    },
                    0.,
                );
            let eye = target + dir.normalized() * if portrait { 4.65 } else { d };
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
            for run in if portrait { 1..2 } else { 0..8 } {
                let new = run % 2 == 1;
                let start = Instant::now();
                for frame in 0..if portrait { 1 } else { 16 } {
                    vertices.clear();
                    let t = frame as f32 / 60.;
                    if portrait && path.contains("wall") {
                        push_box(
                            &mut vertices,
                            center,
                            Vec3::new(-4., -4., 0.35),
                            Vec3::new(4., 4., 0.6),
                            0.,
                            1,
                            1,
                            [0.52, 0.49, 0.55],
                            [1., 0.],
                        );
                    }
                    if !portrait {
                        push_box(
                            &mut vertices,
                            center,
                            Vec3::new(-14., -0.6, -14.),
                            Vec3::new(14., 0., 14.),
                            0.,
                            1,
                            1,
                            [0.38, 0.32, 0.46],
                            [1., 0.],
                        );
                    }
                    if new {
                        let mut f = app.trama.borrow_mut();
                        f.clear();
                        for m in &group[..count] {
                            if portrait {
                                let motion = super::Motion {
                                    wall: path.contains("wall") as u8 as f32,
                                    cave: path.contains("cave"),
                                    idle: 0.4,
                                    ..Default::default()
                                };
                                f.pack(lod, center, m.yaw, motion, t);
                            } else {
                                assert!(f.add(m, eye, t, &app.world));
                            }
                        }
                        if !portrait {
                            assert_eq!(f.drops[lod], (count + 1) / 2);
                        }
                        assert_eq!(f.counts[lod], count);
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
                }
                if !portrait {
                    let ms = start.elapsed().as_secs_f64() * 1000. / 16.;
                    println!(
                        "count {count} LOD {lod} run {run} new {new} ms {ms:.4} fps {:.2}",
                        1000. / ms
                    );
                }
            }
        }
        if !portrait {
            continue;
        }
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
            .filter(|p| p[0] > 170 || p[1] > 165)
            .count()
            > if portrait { 100 } else { 2 }
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
