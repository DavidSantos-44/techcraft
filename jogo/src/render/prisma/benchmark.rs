use super::super::*;
#[test]
#[ignore = "manual software Vulkan comparison"]
fn prisma_offscreen() {
    use wgpu::*;
    let mut u = Uniforms::zeroed();
    let portrait = std::env::var_os("ASTRA_PORTRAIT").is_some();
    let paired=std::env::var_os("ASTRA_PRISMA_INDIRECT_PAIR").is_some();
    assert!(!paired||!portrait);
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
    let mut rig = prisma::Renderer::new(&device, &queue, format, &layout);
    let mut app = App::build(AudioEngine::silent_for_test);
    let (width, height) = if portrait {
        (1536u32, 960u32)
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
        .find(|w| w.slug == "qa-pouso-do-dragao")
        .unwrap();
    app.load_save_from(&entry.save_path).unwrap();
    let mut boss = app.endgame.boss.unwrap();
    boss.pos = Vec3::new(0.5, 165., 0.5);
    boss.yaw = std::f32::consts::PI;
    let filename = std::env::var("ASTRA_RGBA").unwrap_or_default();
    let landed = filename.contains("perch");
    let front = filename.contains("front");
    let side = filename.contains("side");
    if landed {
        boss.phase = crate::endgame::DragonPhase::Perched;
    }
    // Read back only after each timed cohort, preserving original benchmark timings.
    let capture_batch = |suffix: &str| {
        if portrait || filename.is_empty() { return; }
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
            assert_eq!(image.len(), (width * height * 4) as usize);
        assert!(image.chunks_exact(4).any(|p| p != &image[0..4]));
        std::fs::write(format!("{filename}-{suffix}.rgba"), &*image).unwrap();
    };
    for (lod, d) in [16., 42., 82.].into_iter().enumerate() {
        if portrait && lod != 0 {
            break;
        }
        let direction = if front {
            Vec3::new(0., -0.062, 1.)
        } else if side {
            Vec3::new(1., 0.13, 0.)
        } else {
            Vec3::new(0.65, if landed { 0.41 } else { 0.69 }, 0.8)
        };
        let target = boss.pos
            + Vec3::new(
                0.,
                if side {
                    1.1
                } else if front {
                    0.0
                } else if landed {
                    -0.55
                } else {
                    0.
                },
                0.,
            );
        let eye = target + direction.normalized() * d;
        u.mvp = mat_mul(
            perspective(
                if portrait {
                    if landed {
                        0.69
                    } else {
                        if side {
                            0.92
                        } else {
                            0.83
                        }
                    }
                } else {
                    1.12
                },
                1.6,
                0.1,
                320.,
            ),
            view_matrix(eye, (target - eye).normalized()),
        );
        u.light_mvp = u.mvp;
        u.camera_pos = [eye.x, eye.y, eye.z, 160.];
        queue.write_buffer(&ub, 0, bytemuck::bytes_of(&u));
        for run in if paired {0..16} else if portrait { 1..2 } else { 0..8 } {
            let new=paired||run%2==1;
            let indirect=matches!(run%4,1|2);
            let start = Instant::now();
            for frame in 0..if portrait { 1 } else { 16 } {
                vertices.clear();
                let t = frame as f32 / 60.;
                if landed || !portrait {
                    push_box(
                        &mut vertices,
                        boss.pos,
                        Vec3::new(-14., -4.6, -14.),
                        Vec3::new(14., -4., 14.),
                        0.,
                        1,
                        1,
                        [0.38, 0.32, 0.46],
                        [1., 0.],
                    );
                }
                if new {
                    let m = super::Motion {
                        phase: (if side { 1.5 } else { 0.19 }) + t * 5.,
                        land: landed as u8 as f32,
                        fire: if landed { 1. } else { 0. },
                        ..Default::default()
                    };
                    let a = super::pose(&boss, m, t, |_| 161.);
                    let mut f = app.prisma.borrow_mut();
                    f.pack(a, &boss, m, d, t);
                    assert_eq!(f.level, lod);
                    rig.upload(&queue, &f);
                } else {
                    app.dragon_vertices(&mut vertices, &boss, t);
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
                        if paired{rig.draw_mode(&mut pass,&ib,indirect);}else{rig.draw(&mut pass,&ib);}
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
                let ms=start.elapsed().as_secs_f64()*1000./16.;
                if paired{
                    println!("PRISMA_INDIRECT_PAIR lod={lod} run={run} indirect={indirect} ms={ms:.5}");
                    capture_batch(&format!("pair-lod-{lod}-run-{run}"));
                }else{
                    println!("LOD {lod} run {run} new {new} ms {ms:.4} fps {:.2}",1000./ms);
                }
            }
        }
        if !paired{capture_batch(&format!("lod-{lod}"));}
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
            .filter(|p| p[2] > 185 && p[1] < 105)
            .count()
            > 50
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
