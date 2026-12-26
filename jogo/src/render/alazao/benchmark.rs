use super::super::*;
#[test]
#[ignore = "manual software Vulkan comparison"]
fn alazao_offscreen() {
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
    let mut rig = alazao::Renderer::new(&device, &queue, format, &layout);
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
    let root = std::path::PathBuf::from(std::env::var_os("ASTRA_STAGE").unwrap());
    let entry = crate::shell::list_worlds(&root.join("mundos"))
        .into_iter()
        .find(|w| w.slug == "astra-cavalos")
        .unwrap();
    app.load_save_from(&entry.save_path).unwrap();
    let rows = app.horses.records();
    assert_eq!(rows.len(), 12);
    let center = Vec3::new(8., 141., 6.);
    let path = std::env::var("ASTRA_RGBA").unwrap_or_default();
    let dir = if portrait {
        if path.contains("rear") || path.contains("gallop") || path.contains("graze") {
            Vec3::new(-1., 0.025, 0.08)
        } else {
            Vec3::new(-0.9, 0.13, 0.72)
        }
    } else {
        Vec3::new(0., 0., 1.)
    };
    let mut group: Vec<_> = (0..50).map(|i| rows[i % rows.len()]).collect();
    for count in [1usize, 10, 50] {
        if portrait && count != 1 {
            break;
        }
        let columns = count.min(10);
        for (i, m) in group.iter_mut().take(count).enumerate() {
            if portrait {
                let key = path.trim_end_matches(".rgba").split('-').last().unwrap();
                *m = rows[key.parse::<usize>().unwrap_or(1)];
                if key == "gallop" || key == "rear" {
                    m.id = 4096 + 7;
                }
            }
            m.pos = center
                + Vec3::new(
                    (i % columns) as f32 * 2. - (columns - 1) as f32,
                    0.,
                    ((count / columns - 1) as f32 * 0.5 - (i / columns) as f32) * 3.,
                );
        }
        for (lod, d) in [13., 36., 56.].into_iter().enumerate() {
            if portrait && lod != 0 {
                break;
            }
            let target = center
                + Vec3::new(
                    0.,
                    if path.contains("rear") {
                        1.48
                    } else if path.contains("graze") {
                        0.86
                    } else {
                        1.14
                    },
                    if path.contains("gallop") { -0.1 } else { 0.14 },
                );
            let eye = target
                + dir.normalized()
                    * if portrait {
                        if path.contains("gallop") {
                            5.65
                        } else {
                            4.7
                        }
                    } else {
                        d
                    };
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
                        let mut f = app.alazao.borrow_mut();
                        f.clear();
                        for (i, h) in group[..count].iter().enumerate() {
                            if portrait {
                                let m = super::Motion {
                                    extended: path.contains("gallop") as u8 as f32,
                                    rear: path.contains("rear") as u8 as f32,
                                    graze: path.contains("graze") as u8 as f32,
                                    ..Default::default()
                                };
                                let native_visual=std::env::var("ASTRA_NATIVE_HORSE").ok().map(|v|match v.as_str(){
                                    "adult-white"=>(1.,0,0),"adult-black"=>(1.,4,4),"baby-white"=>(0.5,0,0),
                                    _=>panic!("unknown native horse witness"),
                                });
                                f.pack(lod, h, super::Motion{demo_foal:true,native_visual,..m}, [1., 0.]);
                            } else {
                                f.add(i, h, (eye - h.pos).length(), t, false, [1., 0.],true);
                            }
                        }
                        assert_eq!(f.counts[lod][0], count);
                        rig.upload(&queue, &f);
                    } else {
                        for m in &group[..count] {
                            super::super::horses_ui::draw_horse(
                                &mut vertices,
                                super::super::horses_ui::HorseDrawPose {
                                    pos: m.pos,
                                    yaw: m.yaw,
                                    stride: 0.,
                                    stride_amount: 0.,
                                    coat: (m.id % 7) as u8,
                                    markings: ((m.id >> 12) % 5) as u8,
                                    saddled: m.saddled,
                                    armor: m.armor,
                                },
                                [1., 0.],
                            );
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
            .filter(|p| p[0] < 65 || p[0] > 160)
            .count()
            > if portrait { 100 } else { 2 }
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
