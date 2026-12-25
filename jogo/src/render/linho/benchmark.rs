use super::super::*;
#[test]
#[ignore = "manual software Vulkan comparison"]
fn linho_offscreen() {
    use wgpu::*;
    let mut u = Uniforms::zeroed();
    let portrait = std::env::var_os("ASTRA_PORTRAIT").is_some();
    u.mvp = [
        [0.096, 0., 0., 0.],
        [0., 0.16, 0., 0.],
        [0., 0., -0.1, 0.],
        [0., -0.28, 0.5, 1.],
    ];
    if portrait {
        u.mvp = [
            [0.096, 0., 0., 0.],
            [0., 0.113, 0., 0.],
            [0., 0., -0.1, 0.],
            [0., -0.118, 0.5, 1.],
        ];
    }
    u.light_mvp = u.mvp;
    u.camera_pos = [0., 0., 2., 100.];
    u.fog_color = [0.15, 0.2, 0.3, 200.];
    u.light_color = [1., 1., 1., 1.];
    u.sun_dir = [-0.3, 0.5, 0.8, 0.];
    u.anim_params = [0., 1., 0., 0.];
    u.water_sprite_layers = water_sprite_layers(0);
    let rig_test::Scene {
        device,
        queue,
        format,
        pl,
        opaque,
        ib,
        ub,
    } = rig_test::scene(&u);
    let mut rig = linho::Renderer::new(&device, format, &pl);
    rig.reverse = std::env::var_os("ASTRA_REVERSE").is_some();
    #[cfg(feature="qa-linho-index16")]
    let compare_index=std::env::var_os("ASTRA_COMPARE_INDEX16").is_some()&&!portrait;
    #[cfg(not(feature="qa-linho-index16"))]
    let compare_index=false;
    let mut rig32=compare_index.then(||linho::Renderer::new_indexed(&device,format,&pl,false));
    let angle: f32 = std::env::var("ASTRA_YAW")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.);
    let mut app = App::build(AudioEngine::silent_for_test);
    app.player.pos = Vec3::new(0., 0., -6.);
    let point = Vec3::ZERO;
    let mut mob = Mob::new(MobKind::Villager, point, 9);
    mob.yaw = std::f32::consts::PI + angle;
    mob.vel.x = 2.;
    let (width, height): (u32, u32) = if portrait { (2112, 1792) } else { (512, 512) };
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
    use crate::village::{Profession, VillagerData};
    let stage = std::path::PathBuf::from(std::env::var_os("ASTRA_STAGE").unwrap());
    let entry = crate::shell::list_worlds(&stage.join("mundos"))
        .into_iter()
        .find(|w| w.slug == "astra-linho")
        .unwrap();
    app.load_save_from(&entry.save_path).unwrap();
    assert_eq!(app.base_seed, 430077);
    app.current_world = Some(entry);
    app.linen_gallery(0.);
    assert_eq!(app.linen.borrow().count, 77);
    for (lod, d) in [8., 23., 46.].into_iter().enumerate() {
        if portrait && lod > 0 {
            break;
        }
        let center = Vec3::new(8., 150., 0.);
        let eye = center + Vec3::new(0., 5., d);
        app.player.pos = eye;
        if !portrait {
            u.mvp = mat_mul(
                perspective(1.22, 1., 0.05, 100.),
                view_matrix(eye, (center + Vec3::new(0., 1., 0.) - eye).normalized()),
            );
            u.camera_pos = [eye.x, eye.y, eye.z, 100.];
            queue.write_buffer(&ub, 0, bytemuck::bytes_of(&u));
        }
        for run in if portrait { 1..2 } else { 0..8 } {
            let index16 = run % 2 == 1;
            let new = index16||compare_index;
            let rig=if compare_index&&!index16{rig32.as_mut().unwrap()}else{&mut rig};
            let start = Instant::now();
            for frame in 0..if portrait { 1 } else { 16 } {
                vertices.clear();
                app.linen.borrow_mut().clear();
                if !portrait {
                    for (x, z, w, h, tile) in [
                        (0., 0., 11., 0., 1),
                        (-8., -5., 2., 4., 3),
                        (8., -5., 2., 4., 3),
                        (0., -8., 2., 3., 3),
                    ] {
                        push_box(
                            &mut vertices,
                            center + Vec3::new(x, 0., z),
                            Vec3::new(-w, -0.4, -w),
                            Vec3::new(w, h, w),
                            0.,
                            tile,
                            tile,
                            [1.; 3],
                            [1., 0.],
                        );
                    }
                }
                for i in 0..if portrait { 77 } else { 24 } {
                    mob.id = i as u64 + 1;
                    mob.walk_phase = frame as f32 * 0.055 + i as f32;
                    if portrait {
                        let col = i % 11;
                        mob.pos =
                            Vec3::new((col as f32 - 5.) * 1.86, (3. - (i / 11) as f32) * 2.48, 0.);
                        mob.vel = Vec3::ZERO;
                        app.linen.borrow_mut().add(
                            &mob,
                            super::Outfit {
                                region: i / 11,
                                job: if col == 10 { 8 } else { col },
                                baby: col == 10,
                            },
                            mob.pos + Vec3::new(angle.sin() * 6., 1.58, angle.cos() * 6.),
                            1.,
                            0,
                            [1., 0.],
                        );
                    } else {
                        mob.pos = center
                            + Vec3::new(
                                ((i % 6) as f32 - 2.5) * 1.63,
                                0.,
                                ((i / 6) as f32 - 1.5) * 2.,
                            );
                        let c = IVec3::new(8, 150, 0);
                        mob.villager = Some(VillagerData::new(
                            Profession::ALL.get(i % 5).copied(),
                            c,
                            c,
                            c,
                            c,
                        ));
                        if new {
                            assert!(app.linen_instance(&mob, frame as f32 / 60.));
                        } else {
                            app.mob_vertices(&mut vertices, &mob);
                        }
                    }
                }
                if new {
                    assert_eq!(
                        app.linen.borrow().groups[lod * super::PARTS].len(),
                        if portrait { 77 } else { 24 }
                    );
                    rig.upload(&queue, &app.linen.borrow());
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
                                    r: 0.11,
                                    g: 0.135,
                                    b: 0.18,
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
                if compare_index{
                    println!("LINHO_INDEX_AB lod={lod} run={run} index16={index16} ms={ms:.4}");
                }else{
                    println!("LOD {lod} run {run} new {new} ms {ms:.4} fps {:.2}",1000. / ms);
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
            .filter(|p| p[1] > 116 && p[0] < 70)
            .count()
            > 50
    );
    if let Some(path) = std::env::var_os("ASTRA_RGBA") {
        std::fs::write(path, &*image).unwrap();
    }
}
