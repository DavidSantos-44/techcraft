//! Regressão do passe real de entidades. Nenhum asset externo.
use super::*;
use crate::item::{ITEM_DIAMOND, ITEM_SHULKER_BOX, ITEM_STONE, ITEM_WHEAT};
use crate::math::{transform_point, Mat4};
use std::hint::black_box;

fn app_at(eye_base: Vec3) -> App {
    let mut app = App::build(AudioEngine::silent_for_test);
    app.screen = ShellScreen::Playing;
    app.player = Player::new(eye_base);
    app.world = World::new_dimension(61, Dimension::Infernal);
    app
}

fn camera(eye: Vec3, yaw: f32, pitch: f32, fov: f32, aspect: f32) -> Mat4 {
    let mut player = Player::new(eye);
    player.yaw = yaw;
    player.pitch = pitch;
    mat_mul(
        perspective(fov.to_radians(), aspect, 0.1, 192.),
        view_matrix(player.pos, player.look_dir()),
    )
}

fn mix(app: &mut App, count: usize, all_front: bool) {
    let ids = [ITEM_WHEAT, ITEM_DIAMOND];
    let feet = app.player.pos;
    for i in 0..count {
        let x = if all_front {
            (i % 16) as f32 * 0.33 - 2.5
        } else {
            (i % 16) as f32 * 2.15 - 16.0
        };
        let z = if all_front {
            -(10. + (i / 16) as f32 * 3.5)
        } else {
            (i / 16) as f32 * 4.5 - 13.
        };
        let y = 0.35 + (i % 7) as f32 * 0.13;
        let pos = feet + Vec3::new(x, y, z);
        // Chunks residentes e iluminação consultada pelo passe real.
        app.world.set_block_quiet(pos.block_pos() + IVec3::new(0,-1,0), STONE);
        let stack = ItemStack::new(&app.items, ids[i % ids.len()], 1);
        let mut drop = DroppedItem::new(stack, pos, Vec3::ZERO);
        drop.age = (i as f32) * 0.17;
        app.drops.push(drop);
        let mut orb = XpOrb::new(3, pos + Vec3::new(-0.08, 0.15, 0.3));
        orb.age = (i as f32) * 0.039;
        app.orbs.push(orb);
    }
}

/// Oráculo independente em clip space, sem usar Frustum ou a caixa da
/// candidata. Todos os três vértices descartados devem ficar fora pelo
/// mesmo plano, mesmo com a pior deslocação possível do shader.
fn on_one_outside_side(tri: &[GpuVertex], m: Mat4) -> bool {
    for axis in 0..2 {
        for sign in [-1., 1.] {
            let wind_margin = if tri[0].tile == u32::from(crate::texture::TILE_XP_ORB) {
                [0.0; 3]
            } else {
                [0.2125, 0.04675, 0.14875]
            };
            let max_shift = (0..3)
                .map(|i| (m[i][3] + sign * m[i][axis]).abs() * wind_margin[i])
                .sum::<f32>()
                + 0.02;
            if tri.iter().all(|v| {
                let [x, y, z] = v.position;
                let clip = transform_point(m, Vec3::new(x, y, z));
                clip[3] + sign * clip[axis] < -max_shift
            }) {
                return true;
            }
        }
    }
    false
}

fn retained_triangles_are_identical(
    reference: &[GpuVertex],
    candidate: &[GpuVertex],
    m: Mat4,
) -> usize {
    let mut kept = candidate.chunks_exact(3).peekable();
    let mut removed = 0;
    for tri in reference.chunks_exact(3) {
        let same = kept.peek().is_some_and(|next| {
            bytemuck::cast_slice::<_, u8>(next) == bytemuck::cast_slice::<_, u8>(tri)
        });
        if same {
            kept.next();
        } else {
            assert!(
                on_one_outside_side(tri, m),
                "a candidata cortou uma possível face visível: {:?}",
                tri[0].position
            );
            removed += 1;
        }
    }
    assert!(
        kept.next().is_none(),
        "mudou ordem ou bytes dos vértices restantes"
    );
    removed
}

#[test]
fn entity_view_same_visible_triangles_across_cameras() {
    let mut samples = 0;
    let mut removed = 0;
    for shift in [
        Vec3::ZERO,
        Vec3::new(20000., 0., -52000.),
        Vec3::new(70000., 0., 70000.),
    ] {
        let mut app = app_at(Vec3::new(8.5, 80., 8.5) + shift);
        mix(&mut app, 117, false);
        // Materiais de bloco e
        // shulker fora da tela (nunca cortados por presumir o modelo).
        for (id, loc) in [
            (ITEM_STONE, Vec3::new(0., 1., 11.)),
            (ITEM_SHULKER_BOX, Vec3::new(1., 1., 11.)),
        ] {
            app.drops.push(DroppedItem::new(
                ItemStack::new(&app.items, id, 1),
                app.player.pos + loc,
                Vec3::ZERO,
            ));
        }
        for yaw in [0., 0.8, -1.45, 2.4] {
            for pitch in [-0.81, 0.0, 0.47] {
                for (fov, aspect) in [(30., 0.8), (70., 16. / 9.), (110., 21. / 9.)] {
                    let m = camera(app.player.eye(), yaw, pitch, fov, aspect);
                    let view = Frustum::from_view_proj(m);
                    let reference = app.entity_vertices(3.75, Vec::new());
                    let candidate = app.entity_vertices_with_view(3.75, Vec::new(), Some(&view));
                    removed += retained_triangles_are_identical(&reference, &candidate, m);
                    if shift.x > 65_536. {
                        assert_eq!(reference.len(), candidate.len());
                    }
                    samples += 1;
                }
            }
        }
    }
    assert!(removed > 10_000);
    println!("ENTITY_VIEW_CLIP_OK cameras={samples} omitted_triangles={removed}");
}

#[test]
fn entity_view_keeps_edge_and_original_overflow() {
    let mut app = app_at(Vec3::new(8.5, 80., 8.5));
    let m = camera(app.player.eye(), 0., 0., 90., 1.);
    let view = Frustum::from_view_proj(m);
    // Em 90° quadrado, x=-4.07 está fora no centro, mas o orbe cruza.
    let edge = app.player.eye() + Vec3::new(-4.07, 0., -4.);
    app.orbs.push(XpOrb::new(3, edge));
    let edge_frame = app.entity_vertices_with_view(0., Vec::new(), Some(&view));
    assert_eq!(edge_frame.len(), 36);
    assert!(
        retained_triangles_are_identical(&app.entity_vertices(0., Vec::new()), &edge_frame, m) == 0
    );

    // Se a fila antiga chegava ao limite, mantenha exatamente os mesmos
    // primeiros vértices, mesmo com um drop/XP visível depois deles.
    let hide = app.player.pos + Vec3::new(1., 0., 8.);
    for i in 0..1900 {
        app.orbs
            .push(XpOrb::new(3, hide + Vec3::new(i as f32 * 0.001, 0., 0.)));
    }
    app.orbs
        .push(XpOrb::new(3, app.player.pos + Vec3::new(0., 0., -4.)));
    let full = app.entity_vertices(0., Vec::new());
    let tested = app.entity_vertices_with_view(0., Vec::new(), Some(&view));
    assert!(full.len() > ENTITY_CAPACITY);
    assert!(bytemuck::cast_slice::<_, u8>(&full) == bytemuck::cast_slice::<_, u8>(&tested));
    println!(
        "ENTITY_VIEW_CAP_OK vertices={} cap={ENTITY_CAPACITY}",
        full.len()
    );
}

#[test]
fn entity_view_pilot_keeps_default_until_enough_objects_are_outside() {
    let mut app = app_at(Vec3::new(8.5, 80., 8.5));
    let front = camera(app.player.eye(), 0., 0., 70., 16. / 9.);
    let back = camera(app.player.eye(), std::f32::consts::PI, 0., 70., 16. / 9.);
    mix(&mut app, 15, true);
    assert!(app.entity_view_for_frame(back, 1.).is_none(), "30 objetos");
    mix(&mut app, 112, true);
    assert!(app.entity_view_for_frame(front, 1.).is_none());
    assert!(app.entity_view_for_frame(back, 1.).is_some());
    assert!(app.entity_view_for_frame(back, 2.51).is_none());
    assert!(app.entity_view_for_frame(back, f32::NAN).is_none());
    // Um objeto visível individual em meio a dezenas atrás da câmera.
    // A amostra deve apenas habilitar o teste geométrico por objeto.
    app.orbs.push(XpOrb::new(
        3, app.player.eye() + Vec3::new(0., 0., 6.),
    ));
    let view = app.entity_view_for_frame(back, 1.);
    let reference = app.entity_vertices(0., Vec::new());
    let selected = app.entity_vertices_with_view(0., Vec::new(), view.as_ref());
    assert_eq!(selected.len(), 36);
    assert!(retained_triangles_are_identical(&reference, &selected, back) > 0);

    // Mesmo que uma pequena minoria fora da vista passe sem recorte,
    // o caminho original deve manter todos os bytes e a ordem.
    app.orbs.pop();
    app.orbs.push(XpOrb::new(3, app.player.eye() + Vec3::new(0., 0., 6.)));
    let view = app.entity_view_for_frame(front, 1.);
    assert!(view.is_none());
    let default = app.entity_vertices_with_view(0., Vec::new(), view.as_ref());
    let active = app.entity_vertices(0., Vec::new());
    assert!(bytemuck::cast_slice::<_,u8>(&default) == bytemuck::cast_slice::<_,u8>(&active));
    app.goto(ShellScreen::Title);
    assert!(app.entity_view_for_frame(back, 1.).is_none());
    println!("ENTITY_VIEW_PILOT_OK samples=12 bypasses=6 visible_vertices=36");
}

#[test]
#[ignore = "mede CPU, sem janela nem GPU; não é o FPS do Acer"]
fn entity_view_cpu_ab() {
    let width = std::mem::size_of::<GpuVertex>();
    let stats = |v: &mut [u128]| {
        v.sort_unstable();
        (v[v.len() / 2], v[(v.len() * 95) / 100])
    };
    for (label, all_front) in [("mixed", false), ("all_front", true)] {
        let mut app = app_at(Vec3::new(8.5, 80., 8.5));
        mix(&mut app, 112, all_front);
        let m = camera(app.player.eye(), 0., 0., 70., 16. / 9.);
        let mut before = Vec::new();
        let mut after = Vec::new();
        let (mut bytes_a, mut bytes_b) = (0, 0);
        for i in 0..1230usize {
            let time = (i % 240) as f32 * 0.02;
            for mode in [i & 1, 1 - (i & 1)] {
                let start = Instant::now();
                // Exatamente as duas entradas que RedrawRequested usa, incluindo
                // heurística, resgate da Vec e reciclagem no fim do quadro.
                let frame = if mode == 0 {
                    app.take_entity_frame(black_box(time))
                } else {
                    app.take_entity_frame_for_camera(black_box(time), black_box(m), black_box(1.))
                };
                let bytes = black_box(&frame).len().min(ENTITY_CAPACITY) * width;
                app.recycle_entity_frame(frame);
                let ns = start.elapsed().as_nanos();
                if mode == 0 { bytes_a = bytes; } else { bytes_b = bytes; }
                if i >= 30 {
                    if mode == 0 {
                        before.push(ns);
                    } else {
                        after.push(ns);
                    }
                }
            }
        }
        let (p50a, p95a) = stats(&mut before);
        let (p50b, p95b) = stats(&mut after);
        println!("ENTITY_VIEW_CPU label={label} before_bytes={} after_bytes={} p50ns={p50a},{p50b} p95ns={p95a},{p95b}",bytes_a,bytes_b);
        if all_front {
            assert_eq!(bytes_a, bytes_b);
        } else {
            assert!(bytes_a > bytes_b * 2);
        }
    }
}

#[test]
fn entity_view_real_app_crosses_edge_and_keeps_new_static_entities() {
    use crate::{item_frame::ItemFrame, sign::SignPose};
    let mut app = app_at(Vec3::new(8.5,80.,8.5));
    let support = IVec3::new(8,80,13);
    app.world.set_block_quiet(support, STONE);
    let frame = ItemFrame::placed(support+IVec3::new(0,0,1), IVec3::new(0,0,1)).unwrap();
    assert!(app.world.place_item_frame(frame));
    assert!(app.world.insert_frame_item(frame, ItemStack::new(&app.items, ITEM_STONE,1), &app.items));
    let sign = IVec3::new(10,80,14);
    let pose=SignPose::Standing(0);
    app.world.set_block_quiet(pose.support(sign), STONE);
    assert!(app.world.place_sign(sign, pose));
    for side in 0..2 {
        assert!(app.world.set_sign_text(sign,pose.id(),side,["Teste".into(),"Lado".into(),String::new(),String::new()]));
    }
    let mut stationary = Vec::new();
    app.ship_frame_vertices(&mut stationary,None);
    let frame_count = stationary.len();
    app.sign_vertices(&mut stationary,None);
    assert!(stationary.len()>frame_count && frame_count>0);
    // A maioria fica atrás. Cada frame desloca o alvo através da borda e
    // depois cruza o olho, enquanto a câmera gira e a animação avança.
    for i in 0..96 {
        app.orbs.push(XpOrb::new(3,app.player.eye()+Vec3::new((i%8) as f32*0.1,0.,9.)));
    }
    app.orbs.push(XpOrb::new(3,app.player.eye()));
    let mut phases=0;
    let mut omitted=0;
    for i in 0..49 {
        let step=i as f32;
        let yaw=(step-24.)*0.016;
        let m=camera(app.player.eye(),yaw,0.0,90.,1.);
        let delta=Vec3::new(-4.6+step*0.19,0.,-4.+step*0.17);
        app.orbs.last_mut().unwrap().pos=app.player.eye()+delta;
        let time=step*0.21;
        assert!(app.entity_view_for_frame(m,2.5).is_some());
        let full=app.take_entity_frame(time);
        let selected=app.take_entity_frame_for_camera(time,m,2.5);
        assert_eq!(bytemuck::cast_slice::<_,u8>(&full[..stationary.len()]),
                   bytemuck::cast_slice::<_,u8>(&stationary));
        assert_eq!(bytemuck::cast_slice::<_,u8>(&selected[..stationary.len()]),
                   bytemuck::cast_slice::<_,u8>(&stationary));
        omitted+=retained_triangles_are_identical(&full,&selected,m);
        app.recycle_entity_frame(full);
        app.recycle_entity_frame(selected);
        phases+=1;
    }
    assert!(omitted>0);
    // Os modelos permanentes anteriores aos drops entram também no teto.
    for i in 0..1900 {
        app.orbs.push(XpOrb::new(3,app.player.eye()+Vec3::new(i as f32*0.001,0.,8.)));
    }
    let m=camera(app.player.eye(),0.,0.,90.,1.);
    let baseline=app.take_entity_frame(1.);
    let selected=app.take_entity_frame_for_camera(1.,m,2.5);
    assert!(baseline.len()>ENTITY_CAPACITY);
    assert_eq!(bytemuck::cast_slice::<_,u8>(&baseline),bytemuck::cast_slice::<_,u8>(&selected));
    println!("ENTITY_VIEW_REAL_APP_OK phases={phases} sign=1 frame=1 cap_same=1");
}

#[test]
#[ignore = "requere adaptador wgpu; cobertura geométrica, não FPS"]
fn entity_view_real_gpu_pixels() {
    use wgpu::{util::DeviceExt, *};
    let instance=Instance::new(InstanceDescriptor{
        backends:util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),..Default::default()
    });
    let adapter=pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default())).unwrap();
    let info=adapter.get_info();
    println!("ENTITY_VIEW_GPU_ADAPTER backend={:?} type={:?}",info.backend,info.device_type);
    let (device,queue)=pollster::block_on(adapter.request_device(&DeviceDescriptor{
        label:Some("QA entity pixel comparison"),required_features:Features::empty(),
        required_limits:Limits::downlevel_defaults().using_resolution(adapter.limits()),
        memory_hints:MemoryHints::default()
    },None)).unwrap();
    // VS de produção, incluindo a deformação por vento e MVP reais. FS
    // diagnóstico sem atlas do cliente; codifica posição/cor/UV/tile/luz
    // para que a leitura não dependa de assets nem de transparências.
    let code=format!("{}\n{}",crate::shaders::world_shader(),r#"
@fragment fn fs_qa(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.2 + 0.55 * in.color.r,
       0.15 + 0.65 * in.uv.x,
       0.1 + 0.35 * f32(in.tile % 13u) / 13.0 + 0.4 * in.light.x, 1.0);
}"#);
    let code=device.create_shader_module(ShaderModuleDescriptor{
        label:Some("world VS; diagnostic FS"),source:ShaderSource::Wgsl(code.into())
    });
    let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
        label:Some("entity coverage"),layout:None,
        vertex:VertexState{module:&code,entry_point:"vs_main",compilation_options:Default::default(),
            buffers:&[VertexBufferLayout{array_stride:std::mem::size_of::<GpuVertex>() as u64,
                step_mode:VertexStepMode::Vertex,
                attributes:&vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4,3=>Float32x2,4=>Uint32,5=>Float32x2]}]},
        fragment:Some(FragmentState{module:&code,entry_point:"fs_qa",compilation_options:Default::default(),
            targets:&[Some(ColorTargetState{format:TextureFormat::Rgba8Unorm,blend:Some(BlendState::REPLACE),write_mask:ColorWrites::ALL})]}),
        primitive:PrimitiveState{cull_mode:Some(Face::Back),..Default::default()},
        depth_stencil:Some(DepthStencilState{format:TextureFormat::Depth32Float,depth_write_enabled:true,
            depth_compare:CompareFunction::Less,stencil:Default::default(),bias:Default::default()}),
        multisample:Default::default(),multiview:None,cache:None,
    });
    const SIZE:u32=128;
    let extent=Extent3d{width:SIZE,height:SIZE,depth_or_array_layers:1};
    let target=|label,format,usage|device.create_texture(&TextureDescriptor{
        label:Some(label),size:extent,mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,
        format,usage,view_formats:&[],
    });
    let color=target("entity color",TextureFormat::Rgba8Unorm,TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC);
    let depth=target("entity depth",TextureFormat::Depth32Float,TextureUsages::RENDER_ATTACHMENT);
    let color_view=color.create_view(&Default::default());
    let depth_view=depth.create_view(&Default::default());
    let draw=|vertices:&[GpuVertex],mvp:Mat4,time:f32,wind:f32| {
        let mut u=Uniforms::zeroed();
        u.mvp=mvp;u.light_mvp=mvp;u.sun_dir=[0.,1.,0.,time];u.anim_params[0]=wind;
        let ub=device.create_buffer_init(&util::BufferInitDescriptor{
            label:Some("uniforms"),contents:bytemuck::bytes_of(&u),usage:BufferUsages::UNIFORM
        });
        let bind=device.create_bind_group(&BindGroupDescriptor{
            label:Some("uniforms"),layout:&pipeline.get_bind_group_layout(0),
            entries:&[BindGroupEntry{binding:0,resource:ub.as_entire_binding()}]
        });
        assert!(!vertices.is_empty());
        let vertex=device.create_buffer_init(&util::BufferInitDescriptor{
            label:Some("real entity vertices"),contents:bytemuck::cast_slice(vertices),usage:BufferUsages::VERTEX
        });
        let dst=device.create_buffer(&BufferDescriptor{
            label:Some("entity pixel readback"),size:u64::from(SIZE*SIZE*4),
            usage:BufferUsages::COPY_DST|BufferUsages::MAP_READ,mapped_at_creation:false
        });
        let mut enc=device.create_command_encoder(&Default::default());
        {
            let mut pass=enc.begin_render_pass(&RenderPassDescriptor{
                label:Some("entity pixel test"),
                color_attachments:&[Some(RenderPassColorAttachment{view:&color_view,resolve_target:None,
                    ops:Operations{load:LoadOp::Clear(Color::TRANSPARENT),store:StoreOp::Store}})],
                depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth_view,
                    depth_ops:Some(Operations{load:LoadOp::Clear(1.0),store:StoreOp::Discard}),stencil_ops:None}),
                timestamp_writes:None,occlusion_query_set:None,
            });
            pass.set_pipeline(&pipeline);pass.set_bind_group(0,&bind,&[]);pass.set_vertex_buffer(0,vertex.slice(..));
            pass.draw(0..vertices.len() as u32,0..1);
        }
        enc.copy_texture_to_buffer(ImageCopyTexture{texture:&color,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},
            ImageCopyBuffer{buffer:&dst,layout:ImageDataLayout{offset:0,bytes_per_row:Some(SIZE*4),rows_per_image:Some(SIZE)}},extent);
        queue.submit([enc.finish()]);
        let (tx,rx)=std::sync::mpsc::sync_channel(1);
        let view=dst.slice(..);
        view.map_async(MapMode::Read,move|r|{let _=tx.send(r);});
        device.poll(Maintain::Wait);
        rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap().unwrap();
        let bytes=view.get_mapped_range().to_vec();dst.unmap();bytes
    };
    let mut app=app_at(Vec3::new(8.5,80.,8.5));
    mix(&mut app,112,false);
    app.orbs.push(XpOrb::new(3,app.player.eye()+Vec3::new(-4.07,0.,-4.)));
    let mut pixels=0;
    let mut pairs=0;
    let mut cut=0;
    for (yaw,pitch,fov,time) in [(0.,0.,90.,0.),(0.2,0.12,70.,1.1),(-1.15,-0.1,55.,2.9),(2.45,0.25,110.,5.7)] {
        let m=camera(app.player.eye(),yaw,pitch,fov,1.);
        let mut a=app.take_entity_frame(time);
        let mut b=app.take_entity_frame_for_camera(time,m,2.5);
        assert!(!a.is_empty()&&!b.is_empty());
        cut+=a.len()-b.len();
        for stress_wind in [false,true] {
            if stress_wind {
                // Também força tile de planta de amplitude máxima nas
                // cópias de diagnóstico dos drops (XP continua sem vento).
                for v in a.iter_mut().chain(b.iter_mut()) {
                    if v.tile!=u32::from(crate::texture::TILE_XP_ORB) { v.tile=171; }
                }
            }
            let x=draw(&a,m,time,2.5);
            let y=draw(&b,m,time,2.5);
            assert_eq!(x,y,"diferença de pixels em yaw={yaw} stress={stress_wind}");
            let visible=x.chunks_exact(4).filter(|p|p[3]>0).count();
            assert!(visible>0,"cena vazia não demonstra igualdade");
            pixels+=visible;pairs+=1;
        }
        app.recycle_entity_frame(a);app.recycle_entity_frame(b);
    }
    assert!(cut>0);
    println!("ENTITY_VIEW_GPU_OK pairs={pairs} covered_pixels={pixels} omitted_vertices={cut} diagnostic_fragment=1 identical=1");
}
