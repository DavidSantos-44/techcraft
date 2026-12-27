//! Disposable actual-App render probe. No persistent world/session, no normal switch.
use super::*;
use crate::horse::{HorseArmor,HorseRecord};
use std::path::Path;
use wgpu::{Buffer,Device,CommandEncoder,Texture};

#[derive(Default)]
pub(super) struct GfxProbe {
    pub packed:bool,pub capture:bool,pub pixels:Vec<u8>,
    #[cfg(feature="qa-rig-part-clip")]
    pub clip:bool,
    pub checks:[(usize,usize,usize);4],pub upload_us:f64,
}
pub(super) fn enabled()->bool{
    let Some(root)=std::env::var_os("TECHCRAFT_RIG_PACKET_PROBE_ROOT")else{return false;};
    let Ok(root)=std::fs::canonicalize(root)else{return false;};
    let Ok(exe)=std::env::current_exe()else{return false;};
    let Some(dir)=exe.parent().and_then(|p|std::fs::canonicalize(p).ok())else{return false;};
    let cwd=std::env::current_dir().ok().and_then(|p|std::fs::canonicalize(p).ok());
    dir==root&&cwd.as_ref()==Some(&root)
        &&std::fs::read_to_string(root.join("rig-packet-probe.txt")).ok().is_some_and(|s|s.trim()=="G78_RIG_PACKET_RUNTIME_V1")
        &&std::fs::read_to_string(root.join("atualizador.txt")).ok().is_some_and(|s|s.trim()=="off")
        &&std::env::var("TEXTURAS_MINECRAFT").ok().as_deref()==Some("off")
        &&std::env::var("SONS_MINECRAFT").ok().as_deref()==Some("off")
        &&std::env::var("DADOS_MINECRAFT").ok().as_deref()==Some("off")
        &&!root.join("textures.zip").exists()
}
pub(super) struct Capture{buffer:Buffer,w:u32,h:u32,row:u32}
pub(super) fn capture(d:&Device,e:&mut CommandEncoder,tex:&Texture,w:u32,h:u32)->Capture{
    let row=(w*4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)*wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer=d.create_buffer(&wgpu::BufferDescriptor{label:Some("actual runtime QA readback"),size:u64::from(row*h),
        usage:wgpu::BufferUsages::COPY_DST|wgpu::BufferUsages::MAP_READ,mapped_at_creation:false});
    e.copy_texture_to_buffer(wgpu::ImageCopyTexture{texture:tex,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},
        wgpu::ImageCopyBuffer{buffer:&buffer,layout:wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(row),rows_per_image:Some(h)}},
        wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1});
    Capture{buffer,w,h,row}
}
impl Capture{
    pub(super) fn finish(self,d:&Device)->Vec<u8>{
        let(tx,rx)=std::sync::mpsc::channel();
        self.buffer.slice(..).map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
        d.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
        let mut pixels=Vec::with_capacity((self.w*self.h*4) as usize);
        {let p=self.buffer.slice(..).get_mapped_range();for row in p.chunks_exact(self.row as usize){pixels.extend_from_slice(&row[..(self.w*4) as usize]);}}
        self.buffer.unmap();pixels
    }
}
fn setup(app:&mut App)->Result<Vec<ChunkPos>,String>{
    if !enabled()||app.current_world.is_some()||!app.worlds.is_empty(){return Err("rig packet runtime needs empty dedicated root".into());}
    app.screen=ShellScreen::Playing;
    app.base_seed=73;
    app.world=World::new(73);
    app.player=Player::new(Vec3::new(8.5,141.,8.5));
    app.player.yaw=0.;app.player.pitch=-0.025;
    app.survival.mode=GameMode::Survival;
    app.survival.inventory.selected=0;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,crate::item::ITEM_WHEAT,7));
    let mut ps=Vec::new();
    let zmax=if cfg!(feature="qa-rig-part-clip"){4}else{1};
    let xmax=if cfg!(feature="qa-rig-part-clip"){3}else{2};
    for cz in -4..=zmax{for cx in -xmax..=xmax{
        let cp=ChunkPos::new(cx,cz);let mut c=crate::chunk::Chunk::new(cp);
        for z in 0..16{for x in 0..16{
            use crate::block::*;
            c.set(x,140,z,if (x+z)%5==0{STONE}else{GRASS});
            if (x==0||x==15)&&(z%7==0){for y in 141..144{c.set(x,y,z,STONE);}}
            if (cx==-2||cx==2)&&x%5==2&&z%6==2{for y in 141..143{c.set(x,y,z,GLASS);}}
        }}
        app.world.insert_chunk(c);ps.push(cp);
    }}
    app.world.relight_positions(&ps);
    let gfx=app.gfx.as_mut().ok_or("Gfx absent")?;
    gfx.clear_chunks();
    for &cp in &ps{
        let c=app.world.chunk(cp).unwrap();
        let m=crate::meshing::mesh_chunk_sections(c,&app.world.registry,|q|app.world.get_block(q),|q|app.world.get_light(q));
        gfx.upload_chunk(cp,&m,crate::occlusion::chunk_connectivity(c,&app.world.registry));
    }
    if gfx.shadow_resolution!=1280{return Err(format!("expected Bonito shadow 1280 got {}",gfx.shadow_resolution));}
    Ok(ps)
}
fn stage(app:&mut App,n:usize){
    app.mobs.clear();app.drops.clear();app.orbs.clear();
    app.brasa.get_mut().reset();app.trama.get_mut().reset();app.forja.get_mut().reset();app.alazao.get_mut().reset();
    let mut horses=Vec::new();
    for i in 0..n{
        let d=if n==1{13.}else{[13.,36.,56.][i%3]};
        let x=((i/3)%7) as f32*1.05-3.;
        let p=|offset|app.player.pos+Vec3::new(x+offset,0.,-d-(i/21) as f32*1.2);
        let mut b=Mob::new(MobKind::Creeper,p(-4.5),1001+2*i as u64);b.creeper_charged=i%3==0;b.age=0.37;app.mobs.push(b);
        let mut t=Mob::new(if i%2==0{MobKind::Spider}else{MobKind::CaveSpider},p(-1.5),2001+2*i as u64);t.age=0.37;app.mobs.push(t);
        let mut g=Mob::new(MobKind::Golem,p(1.5),3001+2*i as u64);g.age=0.37;app.mobs.push(g);
        horses.push(HorseRecord{id:4001+i as u32,pos:p(4.5),yaw:0.,temper:0,tamed:true,saddled:i%3==0,health:20.,
            armor:if i%2==0{HorseArmor::from_code(2)}else{None}});
    }
    assert!(app.horses.restore(&horses));
    for i in 0..6{
        let p=app.player.pos+Vec3::new(i as f32*0.3-1.,0.4,-6.);
        app.drops.push(DroppedItem::new(ItemStack::new(&app.items,crate::item::ITEM_DIAMOND,1),p,Vec3::ZERO));
        app.orbs.push(XpOrb::new(3,p+Vec3::new(0.,0.2,0.3)));
    }
    // Ordinary mesh path and draw lists remain live alongside the approved rigs.
    let mut pig=Mob::new(MobKind::Pig,app.player.pos+Vec3::new(2.,0.,-8.),991);
    pig.age=0.37;app.mobs.push(pig);
}
fn stat_key(s:DrawStats)->[usize;8]{[s.chunks_drawn,s.sections_drawn,s.sections_total,s.quads_drawn,s.shadow_sections,s.shadow_quads,s.hud_vertices,s.entity_vertices]}
struct Frame {
    hud:Vec<HudVertex>,split:bool,vertices:Vec<GpuVertex>,
    vm:Vec<GpuVertex>,vm_u:Uniforms,u:Uniforms,sky:SkyUniforms,aspect:f32,
}
fn scene(app:&mut App,time:f32)->Frame{
    let gfx=app.gfx.as_ref().unwrap();let aspect=gfx.config.width as f32/gfx.config.height as f32;
    let eye=app.player.eye();let look=app.player.look_dir();let sun=Vec3::new(-0.5,0.77,0.39).normalized();
    let settings=app.config.settings();
    let u=Uniforms{mvp:mat_mul(app.world_projection(aspect,192.),view_matrix(eye,look)),
        light_mvp:light_space_matrix(app.player.pos,sun,settings.shadow_distance.max(1.),settings.shadow_distance*2./1280.),
        camera_pos:[eye.x,eye.y,eye.z,100.],fog_color:[0.52,0.72,0.84,192.],light_color:[1.,1.,1.,settings.saturation],
        sun_dir:[sun.x,sun.y,sun.z,time],shadow_params:[1.,1./1280.,settings.shadow_strength,0.0008],
        anim_params:[0.3,1.,0.,crate::ambience::NEBLINA_Y_MEIO],water_sprite_layers:water_sprite_layers(7)};
    let right=look.cross(Vec3::new(0.,1.,0.)).normalized();let up=right.cross(look).normalized();
    let sky=SkyUniforms{cam_right:[right.x,right.y,right.z,aspect],cam_up:[up.x,up.y,up.z,(app.settings.fov_deg.to_radians()*0.5).tan()],
        cam_forward:[look.x,look.y,look.z,time],sun_dir:[sun.x,sun.y,sun.z,0.2],horizon_color:[0.52,0.72,0.84,1.],
        zenith_color:[0.28,0.52,0.83,0.],sun_color:[1.,0.92,0.8,1.],cloud_color:[0.92,0.94,1.,1.],ambience:[0.;4]};
    let mut split=false;let hud=app.playing_hotbar_hud(aspect,Some(time),&mut split);
    #[cfg(feature="qa-entity-cull")]
    let vertices={let view=app.entity_view_for_frame(u.mvp,u.anim_params[0]);app.take_entity_frame_with_view(time,view.as_ref())};
    #[cfg(not(feature="qa-entity-cull"))]
    let vertices=app.take_entity_frame(time);
    let(vm,vm_u)=app.viewmodel_vertices(aspect,time);
    Frame{hud,split,vertices,vm,vm_u,u,sky,aspect}
}
fn draw(app:&mut App,f:&Frame,packed:bool,capture:bool,shadow_redraw:bool)->DrawStats{draw_mode(app,f,if packed{1}else{0},capture,shadow_redraw)}
fn draw_mode(app:&mut App,f:&Frame,mode:u8,capture:bool,shadow_redraw:bool)->DrawStats{
    let gfx=app.gfx.as_mut().unwrap();
    gfx.packet_probe.packed=mode!=0;gfx.packet_probe.capture=capture;
    #[cfg(feature="qa-rig-part-clip")]
    {gfx.packet_probe.clip=mode==2;}
    let presented=gfx.frames_presented;
    let result=gfx.draw(&f.u,true,shadow_redraw,None,[0.52,0.72,0.84],app.player.eye(),&f.hud,
        f.split.then_some((f.aspect,app.survival.inventory.selected)),false,&f.vertices,
        &app.prisma.borrow(),&app.linen.borrow(),&app.ocaso.borrow(),
        #[cfg(feature="qa-cidade-ancestral")]&app.resonance.borrow(),
        &app.forja.borrow(),&app.brasa.borrow(),&app.trama.borrow(),&app.alazao.borrow(),
        #[cfg(feature="visual-enderman-astra")]&app.umbra.borrow(),Some(&f.sky),&f.vm,&f.vm_u,
        #[cfg(feature="qa-end-panorama")]&[]);
    assert_eq!(gfx.frames_presented,presented+1,"actual surface frame was not presented");
    result
}
fn pct(v:&mut[f64])->(f64,f64){v.sort_by(|a,b|a.total_cmp(b));(v[v.len()/2],v[v.len()*95/100])}
fn gain(a:f64,b:f64)->f64{100.*(a-b)/a}
pub(super) fn run(app:&mut App)->Result<(),String>{
    #[cfg(feature="qa-rig-part-clip")]
    {return run_clip(app);}
    #[cfg(not(feature="qa-rig-part-clip"))]
    {run_packet(app)}
}
fn run_packet(app:&mut App)->Result<(),String>{
    let ps=setup(app)?;
    let (w,h,present)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height,g.config.present_mode)).unwrap();
    crate::diag::info(&format!("RIG_PACKET_RUNTIME_SCENE actual_app=1 chunks={} size={}x{} shadow=1280 present={present:?}",ps.len(),w,h));
    let mut dense_gate=true;let mut sparse_gate=true;let mut zero_pixels=Vec::new();
    for n in [0usize,1,10,40]{
        stage(app,n);
        let f=scene(app,0.3);
        let mut ref_img=Vec::new();
        let old=draw(app,&f,false,true,true);
        std::mem::swap(&mut ref_img,&mut app.gfx.as_mut().unwrap().packet_probe.pixels);
        let new=draw(app,&f,true,true,true);
        let g=app.gfx.as_ref().unwrap();let image=&g.packet_probe.pixels;
        assert_eq!(stat_key(old),stat_key(new));
        assert_eq!(ref_img,*image,"full actual-surface pixels differ n={n}");
        assert!(old.quads_drawn>0&&old.shadow_quads>0&&old.hud_vertices>0&&old.entity_vertices>0&&f.vm.len()>0);
        assert_eq!(ref_img.len(),w as usize*h as usize*4);
        let checks=g.packet_probe.checks;
        let (calls_before,calls_after,bytes)=checks.into_iter().fold((0,0,0),|(a,b,c),(d,e,f)|(a+d,b+e,c+f));
        if n==0{assert_eq!((calls_before,calls_after,bytes),(0,0,0));zero_pixels=ref_img.clone();}
        else{
            assert_eq!(calls_after,4);assert!(calls_before>4&&checks.iter().all(|x|x.2>0));
            assert!(ref_img.chunks_exact(4).zip(zero_pixels.chunks_exact(4)).filter(|(a,b)|a!=b).count()>100);
        }
        app.recycle_entity_frame(f.vertices);
        let mut a:[Vec<f64>;4]=std::array::from_fn(|_|Vec::new());
        let mut b:[Vec<f64>;4]=std::array::from_fn(|_|Vec::new());
        for sample in 0..42{
            for packed in if sample%2==0{[false,true]}else{[true,false]}{
                let start=Instant::now();let f=scene(app,0.3);let s=Instant::now();
                let st=draw(app,&f,packed,false,sample%4==0);let d=Instant::now();
                let upload=app.gfx.as_ref().unwrap().packet_probe.upload_us;
                // Actual submission, surface present and completion; excludes
                // simulation/streaming, and is reported separately from CPU.
                app.gfx.as_ref().unwrap().device.poll(wgpu::Maintain::Wait);let end=Instant::now();
                assert_eq!(st.entity_vertices,old.entity_vertices);assert_eq!(st.quads_drawn,old.quads_drawn);
                app.recycle_entity_frame(f.vertices);
                if sample>=6{
                    let into=if packed{&mut b}else{&mut a};
                    for (v,x) in into.iter_mut().zip([upload,(d-s).as_secs_f64()*1e6,(d-start).as_secs_f64()*1e6,(end-start).as_secs_f64()*1e6]){v.push(x);}
                }
            }
        }
        let mut gs=[(0.,0.);4];
        for (i,name) in ["upload","draw_cpu","scene_plus_draw_cpu","render_frame_complete"].into_iter().enumerate(){
            let (a50,a95)=pct(&mut a[i]);let (b50,b95)=pct(&mut b[i]);gs[i]=(gain(a50,b50),gain(a95,b95));
            crate::diag::info(&format!("RIG_PACKET_RUNTIME_AB n={n} metric={name} old_p50_us={a50:.3} new_p50_us={b50:.3} old_p95_us={a95:.3} new_p95_us={b95:.3} gain50={:.3} gain95={:.3}",gs[i].0,gs[i].1));
        }
        // Sparse guard includes zero entities of these four rig types.
        let no_regress=|v:(f64,f64)|v.0>=-5.&&v.1>=-5.;
        if n<=1{sparse_gate&=no_regress(gs[1])&&no_regress(gs[2])&&no_regress(gs[3]);}
        else{dense_gate&=gs[0].0>=15.&&gs[0].1>=15.&&gs[2].0>=8.&&gs[2].1>=8.&&no_regress(gs[3]);}
        crate::diag::info(&format!("RIG_PACKET_RUNTIME_EXACT n={n} rgba_bytes={} entity_indices={} world_quads={} shadow_quads={} hud={} vm=1 old_writes={calls_before} packed_writes={calls_after} active_bytes={bytes}",w*h*4,old.entity_vertices,old.quads_drawn,old.shadow_quads,old.hud_vertices));
    }
    crate::diag::info(&format!("RIG_PACKET_RUNTIME_COMPLETE actual_app=1 exact_pixels=1 dense_gate={dense_gate} sparse_gate={sparse_gate} default_unchanged=1"));
    Ok(())
}

#[cfg(feature="qa-rig-part-clip")]
#[derive(Clone,Copy,Debug)]
enum Layout {Front,Behind,Mixed,Edge,Overflow}
#[cfg(feature="qa-rig-part-clip")]
fn clip_stage(app:&mut App,n:usize,layout:Layout){
    // Existing setup resets all Frame tracks. No new culling occurs
    // until AFTER the normal App scene has populated every rig.
    stage(app,0);
    let mut horses=Vec::new();
    for i in 0..n{
        let d=if n==1||matches!(layout,Layout::Overflow){13.}else if matches!(layout,Layout::Edge)||matches!(layout,Layout::Mixed)&&i%4==2{[13.,20.,30.][i%3]}else{[13.,36.,56.][i%3]};
        let x=((i/3)%7) as f32*1.05-3.;
        let behind=matches!(layout,Layout::Behind|Layout::Overflow)&&i%4!=3||matches!(layout,Layout::Mixed)&&i%4<2;
        let side=if i%2==0{-1.}else{1.};
        let edge=matches!(layout,Layout::Edge)||matches!(layout,Layout::Mixed)&&i%4==2;
        let edge_x=side*d*(app.settings.fov_deg.to_radians()*0.5).tan()*(1280./720.);
        let x=if edge{edge_x+((i%3) as f32-1.)*0.12}else{x};
        let p=|offset|app.player.pos+Vec3::new(x+offset,0.,if behind{d}else{-d});
        let mut b=Mob::new(MobKind::Creeper,p(-4.5),1001+2*i as u64);b.creeper_charged=i%3==0;b.age=0.37;b.hurt_timer=if i%5==0{0.15}else{0.};app.mobs.push(b);
        let mut t=Mob::new(if i%2==0{MobKind::Spider}else{MobKind::CaveSpider},p(-1.5),2001+2*i as u64);t.age=0.37;app.mobs.push(t);
        let mut g=Mob::new(MobKind::Golem,p(1.5),3001+2*i as u64);g.age=0.37;g.health=if i%3==0{20.}else{g.health};g.walk_phase=0.5;g.vel.x=0.8;app.mobs.push(g);
        horses.push(HorseRecord{id:4001+i as u32,pos:p(4.5),yaw:0.,temper:0,tamed:true,saddled:i%3==0,health:20.,
            armor:if i%2==0{HorseArmor::from_code(2)}else{None}});
    }
    assert!(app.horses.restore(&horses));
}
#[cfg(feature="qa-rig-part-clip")]
fn proof_clip_frame(app:&mut App,frame:&Frame)->(DrawStats,usize,usize){
    // Same App-packed Frame in all three routes. Rust immutable
    // &Frame ownership ensures candidate cannot modify tracks, etc.
    let base=draw_mode(app,frame,0,true,true);
    let ref_img=std::mem::take(&mut app.gfx.as_mut().unwrap().packet_probe.pixels);
    let packet=draw_mode(app,frame,1,true,true);
    let packed_img=std::mem::take(&mut app.gfx.as_mut().unwrap().packet_probe.pixels);
    assert_eq!(stat_key(base),stat_key(packet));
    assert_eq!(ref_img,packed_img);
    let clip=draw_mode(app,frame,2,true,true);
    let g=app.gfx.as_ref().unwrap();
    let img=&g.packet_probe.pixels;
    assert_eq!(&ref_img,img,"exact full surface RGBA differs");
    let reports=[g.forja.clip_report(),g.brasa.clip_report(),g.trama.clip_report(),g.alazao.clip_report()];
    let mut omitted=0;let mut omitted_indices=0;
    for r in reports{
        assert_eq!(r.source_instances,r.kept_instances+r.rejected_instances);
        assert_eq!(r.checked_rejections,r.rejected_instances,"per-index oracle must check every rejection");
        omitted+=r.rejected_instances;omitted_indices+=r.source_indices-r.kept_indices;
    }
    assert_eq!(&stat_key(base)[..7],&stat_key(clip)[..7]);
    assert_eq!(base.entity_vertices,clip.entity_vertices+omitted_indices);
    assert!(base.quads_drawn>0&&base.shadow_quads>0&&base.hud_vertices>0&&frame.vm.len()>0);
    (base,omitted,omitted_indices)
}
#[cfg(feature="qa-rig-part-clip")]
fn run_clip(app:&mut App)->Result<(),String>{
    let ps=setup(app)?;
    let (w,h,present)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height,g.config.present_mode)).unwrap();
    crate::diag::info(&format!("RIG_PART_CLIP_ACTUAL_SCENE chunks={} size={}x{} shadow=1280 present={present:?}",ps.len(),w,h));
    // Re-entry at later animation times, with live damage/movement
    // and exact same Frame in all three routes on every actual frame.
    clip_stage(app,40,Layout::Behind);
    for (j,yaw) in [0.,std::f32::consts::PI,0.,0.22,0.].into_iter().enumerate(){
        app.player.yaw=yaw;
        for m in &mut app.mobs{m.walk_phase+=2.0;m.hurt_timer=(j%2) as f32*0.1;if m.kind==MobKind::Golem&&j==2{m.health=(m.health-8.).max(1.);}}
        let f=scene(app,0.3+j as f32*0.1);
        let (_,omitted,indices)=proof_clip_frame(app,&f);
        crate::diag::info(&format!("RIG_PART_CLIP_REENTRY frame={j} omitted_parts={omitted} omitted_indices={indices} exact_rgba=1"));
        app.recycle_entity_frame(f.vertices);
    }
    app.player.yaw=0.;
    // Saturate original tracks and a single LOD; test fallback/ordinary
    // upload cap order without changing Frame construction.
    clip_stage(app,270,Layout::Overflow);
    // Force actual ordinary vertex truncation too, but all XP is in
    // view so the existing drop/orb preflight does not activate.
    for i in 0..1901{app.orbs.push(XpOrb::new(3,app.player.pos+Vec3::new((i%19) as f32*0.001,0.4,-4.)));}
    let f=scene(app,0.3);
    assert!(f.vertices.len()>ENTITY_CAPACITY,"ordinary upload cap was not actually exercised");
    let (old,omitted,indices)=proof_clip_frame(app,&f);
    crate::diag::info(&format!("RIG_PART_CLIP_OVERFLOW mob_count={} ordinary_vertices={} indices={} omitted_parts={omitted} omitted_indices={indices}",app.mobs.len(),f.vertices.len(),old.entity_vertices));
    app.recycle_entity_frame(f.vertices);
    let mut offscreen_gate=true;let mut guard=true;
    for (label,n,layout) in [("empty",0,Layout::Front),("sparse",1,Layout::Front),("front",40,Layout::Front),("behind",40,Layout::Behind),("mixed",40,Layout::Mixed),("edge",40,Layout::Edge)]{
        clip_stage(app,n,layout);let f=scene(app,0.3);
        let (old,omitted,indices)=proof_clip_frame(app,&f);
        let g=app.gfx.as_ref().unwrap();
        let rgba=g.packet_probe.pixels.len();
        assert_eq!(rgba,(w*h*4) as usize);
        app.recycle_entity_frame(f.vertices);
        let mut timings:[[Vec<f64>;3];3]=std::array::from_fn(|_|std::array::from_fn(|_|Vec::new()));
        for sample in 0..42{
            for mode in [sample%3,(sample+1)%3,(sample+2)%3]{
                let start=Instant::now();let frame=scene(app,0.3);let prep=Instant::now();
                let st=draw_mode(app,&frame,mode as u8,false,sample%4==0);let submitted=Instant::now();
                app.gfx.as_ref().unwrap().device.poll(wgpu::Maintain::Wait);let done=Instant::now();
                assert_eq!(st.quads_drawn,old.quads_drawn);
                if mode==2{
                    let g=app.gfx.as_ref().unwrap();let r=[g.forja.clip_report(),g.brasa.clip_report(),g.trama.clip_report(),g.alazao.clip_report()];
                    let skipped:usize=r.into_iter().map(|x|x.source_indices-x.kept_indices).sum();
                    assert_eq!(st.entity_vertices+skipped,old.entity_vertices);
                }else{assert_eq!(st.entity_vertices,old.entity_vertices);}
                app.recycle_entity_frame(frame.vertices);
                if sample>=6{
                    for(v,x)in timings[mode].iter_mut().zip([(submitted-prep).as_secs_f64()*1e6,(submitted-start).as_secs_f64()*1e6,(done-start).as_secs_f64()*1e6]){v.push(x);}
                }
            }
        }
        let mut packet_gain=[(0.,0.);3];let mut orig_gain=[(0.,0.);3];
        for (i,name) in ["draw_cpu","scene_plus_draw_cpu","render_frame_complete"].into_iter().enumerate(){
            let (a50,a95)=pct(&mut timings[0][i]);let (b50,b95)=pct(&mut timings[1][i]);let (c50,c95)=pct(&mut timings[2][i]);
            packet_gain[i]=(gain(b50,c50),gain(b95,c95));orig_gain[i]=(gain(a50,c50),gain(a95,c95));
            crate::diag::info(&format!("RIG_PART_CLIP_AB scenario={label} metric={name} original_p50={a50:.3} packed_p50={b50:.3} clip_p50={c50:.3} original_p95={a95:.3} packed_p95={b95:.3} clip_p95={c95:.3} packet_gain50={:.3} packet_gain95={:.3} original_gain50={:.3} original_gain95={:.3}",packet_gain[i].0,packet_gain[i].1,orig_gain[i].0,orig_gain[i].1));
        }
        let no_regress=|x:(f64,f64)|x.0>=-5.&&x.1>=-5.;
        guard&=orig_gain.into_iter().all(no_regress);
        if matches!(layout,Layout::Behind|Layout::Mixed){
            // Material gain specifically from culling, against the
            // exact packed-all control, not inherited upload savings.
            offscreen_gate&=omitted>0&&indices>0
                &&packet_gain[1].0>=8.&&packet_gain[1].1>=8.
                &&packet_gain[2].0>=15.&&packet_gain[2].1>=15.;
        } else {
            guard&=packet_gain.into_iter().all(no_regress);
        }
        crate::diag::info(&format!("RIG_PART_CLIP_EXACT scenario={label} rgba_bytes={rgba} source_entity_indices={} omitted_parts={omitted} omitted_indices={indices} terrain_quads={} shadow_quads={} hud={}",old.entity_vertices,old.quads_drawn,old.shadow_quads,old.hud_vertices));
    }
    crate::diag::info(&format!("RIG_PART_CLIP_COMPLETE exact_rgba=1 state_immutable=1 offscreen_gate={offscreen_gate} sparse_guard={guard} default_unchanged=1"));
    Ok(())
}
