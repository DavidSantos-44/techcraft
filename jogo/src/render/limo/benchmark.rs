use super::super::*;
#[test]
#[ignore = "manual software Vulkan comparison"]
fn limo_offscreen() {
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
    let compare=std::env::var_os("ASTRA_LIMO_DIRECT_COMPARE").is_some();
    let mut rig=if compare{limo::Renderer::new_mode(&device,&queue,format,&layout,false)}
        else{limo::Renderer::new(&device,&queue,format,&layout)};
    let mut direct=compare.then(||limo::Renderer::new_mode(&device,&queue,format,&layout,true));
    let mut rows=Vec::new();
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
        .find(|w| w.slug == "astra-limo")
        .unwrap();
    app.load_save_from(&entry.save_path).unwrap();
    let center = Vec3::new(8., 141., 6.);
    let path = std::env::var("ASTRA_RGBA").unwrap_or_default();
    let key = path.trim_end_matches(".rgba").split('-').last().unwrap();
    let dir = match key {
        "side" => Vec3::new(1., 0., 0.),
        "three" | "attack" | "armor" | "walk" => Vec3::new(-0.81, 0.14, 1.),
        k if k.starts_with("armor")=>Vec3::new(-0.81,0.14,1.),
        _ => Vec3::new(0., 0., 1.),
    };
    let variants = [
        MobKind::Zombie,
        MobKind::Husk,
        MobKind::Drowned,
        MobKind::ZombieVillager,
    ];
    let mut group: Vec<_> = (0..50)
        .map(|i| Mob::new(variants[i % 4], center, 441 + i as u64))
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
            m.yaw = std::f32::consts::PI;
        }
        for (lod, d) in [13., 36., 56.].into_iter().enumerate() {
            if portrait && lod != 0 {
                break;
            }
            let target = center + Vec3::new(0., 1.14, 0.);
            let eye = target + dir.normalized() * if portrait { 3.75 } else { d };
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
            let mut reference:Option<Vec<u8>>=None;
            let mut timings=[Vec::new(),Vec::new()];
            for run in if portrait { if compare{0..2}else{1..2} } else { 0..8 } {
                let new = run % 2 == 1;
                let start = Instant::now();
                for frame in 0..if portrait { 1 } else { 16 } {
                    vertices.clear();
                    let t = frame as f32 / 60.;
                    for mob in &mut group[..count] {
                        mob.age = t;
                        mob.walk_phase = t * 4.;
                        mob.vel.x = 1.6;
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
                    if new||compare {
                        let mut f = app.limo.borrow_mut();
                        f.clear();
                        for h in &group[..count] {
                            if portrait {
                                let strike = (key == "attack") as u8 as f32;
                                let armor = if key == "armor" { 2 } else { key.strip_prefix("armor").and_then(|n|n.parse::<u8>().ok()).filter(|n|(1..=5).contains(n)).unwrap_or(0) };
                                let motion = super::Motion {
                                    v: key.parse::<usize>().unwrap_or(0) % 4,
                                    armor: [armor; 5],
                                    strike,
                                    baby: key == "4",
                                    walk: (key == "walk") as u8 as f32,
                                    phase: 1.57,
                                    ..Default::default()
                                };
                                f.pack(lod, h.pos, h.yaw, motion, [1., 0.]);
                            } else {
                                assert!(f.add(h, eye, false, [1., 0.]));
                            }
                        }
                        assert_eq!(f.counts[lod][0], count);
                        if compare&&new{direct.as_mut().unwrap().upload(&queue,&f);}else{rig.upload(&queue,&f);}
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
                        if compare&&new{direct.as_ref().unwrap().draw(&mut pass,&ib);}
                        else if new||compare{rig.draw(&mut pass,&ib);}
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
                    if compare&&run>=2{timings[usize::from(new)].push(ms);}
                }
                if compare&&run<2{
                    let image=limo_compare_read(&device,&queue,&tex,width,height);
                    if new{
                        let prior=reference.take().unwrap();
                        assert!(prior==image,"Limo pixels changed count={count} lod={lod} differing_bytes={}",prior.iter().zip(&image).filter(|(a,b)|a!=b).count());
                    }else{reference=Some(image);}
                }
            }
            if compare&&!portrait{
                for t in &mut timings{t.sort_by(f64::total_cmp);}
                let old=timings[0][timings[0].len()/2];let new=timings[1][timings[1].len()/2];
                let old_tail=*timings[0].last().unwrap();let new_tail=*timings[1].last().unwrap();
                println!("LIMO_DIRECT_PIXELS_OK count={count} lod={lod} old_ms={old:.4} direct_ms={new:.4} tail_old_ms={old_tail:.4} tail_direct_ms={new_tail:.4}");
                rows.push((count,lod,old,new,old_tail,new_tail));
            }else if compare&&portrait{println!("LIMO_DIRECT_PORTRAIT_OK key={key}");}
        }
        if !portrait {
            continue;
        }
    }
    if compare&&!portrait{
        assert_eq!(rows.len(),9);
        let pass=rows.iter().all(|&(count,lod,old,new,old_tail,new_tail)|{
            let required=if lod==0&&count>=10{0.85}else{1.05};
            new<=old*required&&new_tail<=old_tail*1.05
        });
        println!("LIMO_DIRECT_AB_RESULT {} pixel_pairs=9 software_only=1 quality_unchanged=1",if pass{"PASS"}else{"VETO"});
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

fn limo_compare_read(device:&wgpu::Device,queue:&wgpu::Queue,tex:&wgpu::Texture,width:u32,height:u32)->Vec<u8>{
    use wgpu::*;
    // All benchmark widths are multiples of 64 pixels; row alignment is exact.
    assert_eq!((width*4)%256,0);
    let buf=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(width*height*4),
        usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
    let mut e=device.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(ImageCopyTexture{texture:tex,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
        ImageCopyBuffer{buffer:&buf,layout:ImageDataLayout{offset:0,bytes_per_row:Some(width*4),rows_per_image:Some(height)}},
        Extent3d{width,height,depth_or_array_layers:1});
    queue.submit([e.finish()]);
    let(tx,rx)=std::sync::mpsc::channel();
    buf.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());
    device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
    let data=buf.slice(..).get_mapped_range().to_vec();data
}
