//! Disposable actual-App render probe. No persistent world/session, no normal switch.
use super::*;
use crate::horse::{HorseArmor,HorseRecord};
use std::path::Path;
use wgpu::{Buffer,Device,CommandEncoder,Texture};

type Key=(wgpu::Id<wgpu::Buffer>,wgpu::Id<wgpu::Buffer>,u32);
#[derive(Default)]
pub(super) struct CaptureState {pub capture:bool,pub pixels:Vec<u8>,pub measure:bool,pub phases:[f64;19],pub trace_casters:bool,pub observed_casters:Vec<Key>}
pub(super) struct PhaseTimer{previous:Option<Instant>,pub samples:[f64;19]}
impl PhaseTimer{
    pub fn new(enabled:bool)->Self{Self{previous:enabled.then(Instant::now),samples:[0.;19]}}
    pub fn mark(&mut self,i:usize){if let Some(p)=self.previous{let t=Instant::now();self.samples[i]=t.duration_since(p).as_secs_f64()*1e6;self.previous=Some(t);}}
}
#[derive(Default)]
pub(super) struct Metrics{
    pub active:std::cell::Cell<bool>,pub fixed_time:std::cell::Cell<Option<f32>>,
    us:std::cell::Cell<f64>,calls:std::cell::Cell<usize>,vertices:std::cell::Cell<usize>,
}
impl Metrics{
    pub(super) fn record(&self,us:f64,vertices:usize){self.us.set(self.us.get()+us);self.calls.set(self.calls.get()+1);self.vertices.set(self.vertices.get()+vertices);}
    fn reset(&self,time:f32){self.active.set(true);self.fixed_time.set(Some(time));self.us.set(0.);self.calls.set(0);self.vertices.set(0);}
}
pub(super) fn enabled()->bool{
    let Some(root)=std::env::var_os("TECHCRAFT_MOB_FACE_PROBE_ROOT")else{return false;};
    let Ok(root)=std::fs::canonicalize(root)else{return false;};
    let Ok(exe)=std::env::current_exe()else{return false;};
    let Some(dir)=exe.parent().and_then(|p|std::fs::canonicalize(p).ok())else{return false;};
    let cwd=std::env::current_dir().ok().and_then(|p|std::fs::canonicalize(p).ok());
    dir==root&&cwd.as_ref()==Some(&root)
        &&std::fs::read_to_string(root.join("mob-face-probe.txt")).ok().is_some_and(|s|s.trim()=="G78_MOB_FACE_CPU_V1")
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
    if !enabled()||app.current_world.is_some()||!app.worlds.is_empty(){return Err("mob face runtime needs empty dedicated root".into());}
    app.screen=ShellScreen::Playing;
    app.base_seed=73;
    app.world=World::new(73);
    app.player=Player::new(Vec3::new(8.5,141.,8.5));
    app.player.yaw=0.;app.player.pitch=-0.025;
    app.survival.mode=GameMode::Survival;
    app.survival.inventory.selected=0;
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,crate::item::ITEM_WHEAT,7));
    use crate::generation::{generate_chunk,terrain_height};
    let center=ChunkPos::from_world(379,-231);
    let x=379;let z=-231;let y=terrain_height(73,x,z) as f32+4.;
    app.player.pos=Vec3::new(x as f32+0.5,y,z as f32+0.5);
    app.player.pitch=-0.18;
    let mut ps=Vec::new();
    for dz in -6..=6{for dx in -6..=6{
        let cp=center.offset(dx,dz);app.world.insert_chunk(generate_chunk(73,cp));ps.push(cp);
    }}
    app.world.relight_positions(&ps);
    let gfx=app.gfx.as_mut().ok_or("Gfx absent")?;
    gfx.clear_chunks();
    for &cp in &ps{
        let c=app.world.chunk(cp).unwrap();
        let snapshot=ChunkSnapshot::capture_world(c,&app.world,Some(73));
        let m=crate::meshing::mesh_snapshot_sections(&snapshot,&app.world.registry);
        gfx.upload_chunk(cp,&m,crate::occlusion::chunk_connectivity(c,&app.world.registry));
    }
    if gfx.shadow_resolution!=1280{return Err(format!("expected Bonito shadow 1280 got {}",gfx.shadow_resolution));}
    Ok(ps)
}
fn stage(app:&mut App,n:usize){
    app.mobs.clear();app.drops.clear();app.orbs.clear();
    app.brasa.get_mut().reset();app.trama.get_mut().reset();app.forja.get_mut().reset();app.alazao.get_mut().reset();
    let mut horses=Vec::new();
    let kinds=[MobKind::Cow,MobKind::Sheep,MobKind::Pig,MobKind::Chicken,MobKind::Zombie,MobKind::Skeleton,
        MobKind::MooshroomRed,MobKind::Squid,MobKind::Fox,MobKind::Husk];
    for i in 0..n{
        let d=if n==1{13.}else{[13.,25.,36.][i%3]};
        let x=((i/3)%7) as f32*1.05-3.;
        let p=|offset|app.player.pos+Vec3::new(x+offset,0.,-d-(i/21) as f32*1.2);
        let mut b=Mob::new(MobKind::Creeper,p(-4.5),1001+2*i as u64);b.creeper_charged=i%3==0;b.age=0.37;app.mobs.push(b);
        let mut t=Mob::new(if i%2==0{MobKind::Spider}else{MobKind::CaveSpider},p(-1.5),2001+2*i as u64);t.age=0.37;app.mobs.push(t);
        let mut g=Mob::new(MobKind::Golem,p(1.5),3001+2*i as u64);g.age=0.37;app.mobs.push(g);
        horses.push(HorseRecord{id:4001+i as u32,pos:p(4.5),yaw:0.,temper:0,tamed:true,saddled:i%3==0,health:20.,
            armor:if i%2==0{HorseArmor::from_code(2)}else{None}});
        for (k,kind) in kinds.into_iter().enumerate(){
            let mut m=Mob::new(kind,p((k as f32-4.5)*0.7)+Vec3::new(0.,0.,-3.-k as f32*0.25),10001+2*(i*10+k) as u64);
            m.age=0.37+i as f32*0.02;m.walk_phase=i as f32*0.07+k as f32*0.3;m.vel.x=if k%2==0{1.5}else{0.};m.yaw=k as f32*0.5;
            if k%3==0{m.hurt_timer=0.08;}app.mobs.push(m);
        }
    }
    assert!(app.horses.restore(&horses));
    for i in 0..6{
        let p=app.player.pos+Vec3::new(i as f32*0.3-1.,0.4,-6.);
        app.drops.push(DroppedItem::new(ItemStack::new(&app.items,crate::item::ITEM_DIAMOND,1),p,Vec3::ZERO));
        app.orbs.push(XpOrb::new(3,p+Vec3::new(0.,0.2,0.3)));
    }
}
fn stat_key(s:DrawStats)->[usize;8]{[s.chunks_drawn,s.sections_drawn,s.sections_total,s.quads_drawn,s.shadow_sections,s.shadow_quads,s.hud_vertices,s.entity_vertices]}
struct Frame {
    hud:Vec<HudVertex>,split:bool,vertices:Vec<GpuVertex>,
    vm:Vec<GpuVertex>,vm_u:Uniforms,u:Uniforms,sky:SkyUniforms,aspect:f32,
    entity_us:f64,generic_us:f64,generic_calls:usize,generic_vertices:usize,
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
    app.mob_face_probe.reset(time);
    let start=Instant::now();
    #[cfg(feature="qa-entity-cull")]
    let vertices={let view=app.entity_view_for_frame(u.mvp,u.anim_params[0]);app.take_entity_frame_with_view(time,view.as_ref())};
    #[cfg(not(feature="qa-entity-cull"))]
    let vertices=app.take_entity_frame(time);
    let entity_us=start.elapsed().as_secs_f64()*1e6;
    let generic_us=app.mob_face_probe.us.get();let generic_calls=app.mob_face_probe.calls.get();let generic_vertices=app.mob_face_probe.vertices.get();
    let(vm,vm_u)=app.viewmodel_vertices(aspect,time);
    Frame{hud,split,vertices,vm,vm_u,u,sky,aspect,entity_us,generic_us,generic_calls,generic_vertices}
}
fn draw(app:&mut App,f:&Frame,capture:bool,shadow_redraw:bool,visible:&HashSet<SectionPos>,measure:bool)->DrawStats{
    let gfx=app.gfx.as_mut().unwrap();
    gfx.mob_face_capture.capture=capture;
    gfx.mob_face_capture.measure=measure;
    let presented=gfx.frames_presented;
    let result=gfx.draw(&f.u,true,shadow_redraw,Some(visible),[0.52,0.72,0.84],app.player.eye(),&f.hud,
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
fn changed_chunk(app:&mut App,at:IVec3,block:crate::block::BlockId){
    app.world.set_block(at,block);let cp=ChunkPos::from_world(at.x,at.z);
    app.world.relight_positions(&[cp]);let c=app.world.chunk(cp).unwrap();
    let m=crate::meshing::mesh_snapshot_sections(&ChunkSnapshot::capture_world(c,&app.world,Some(app.base_seed)),&app.world.registry);
    let con=crate::occlusion::chunk_connectivity(c,&app.world.registry);
    let g=app.gfx.as_mut().unwrap();let version=g.chunk_version;g.upload_chunk(cp,&m,con);
    assert_eq!(g.chunk_version,version.wrapping_add(1));
}
fn live(g:&Gfx)->HashSet<Key>{
    g.chunks.values().flat_map(|c|c.sections.iter()).filter_map(|s|s.opaque.as_ref().map(|p|(p.0.global_id(),p.1.global_id(),p.2))).collect()
}
pub(super) fn run(app:&mut App)->Result<(),String>{
    let ps=setup(app)?;assert_eq!(ps.len(),169);
    let active:HashSet<_>=ps.iter().copied().collect();
    stage(app,0);app.drops.clear();app.orbs.clear();
    let base=app.player.pos;let at=IVec3::new(379,crate::generation::terrain_height(73,379,-231)+1,-231);
    let original=app.world.get_block(at);let different=if original==crate::block::STONE{crate::block::AIR}else{crate::block::STONE};
    let mut resident=HashSet::<Key>::new();let mut previous=Vec::<Key>::new();
    let(mut total,mut hits,mut misses,mut stale,mut unchanged_order,mut max_cache,mut max_live,mut versions)=(0,0,0,0,0,0,0,0);
    let mut last_version=app.gfx.as_ref().unwrap().chunk_version;
    for sample in 0..66{
        app.player.pos=base+Vec3::new((sample%7)as f32*1.3,0.,(sample%11)as f32*0.7);
        app.player.yaw=(sample%9)as f32*0.65;
        if sample%8==0{changed_chunk(app,at,if (sample/8)%2==0{different}else{original});}
        // Same explicit invalidation as whole-bundle test, plus actual unload/reupload.
        if sample==33{resident.clear();}
        if sample==41{let cp=ChunkPos::from_world(at.x,at.z);app.gfx.as_mut().unwrap().remove_chunk(cp);}
        if sample==42{changed_chunk(app,at,original);}
        if sample==55{let settings=app.config.settings();app.gfx.as_mut().unwrap().apply_graphics_settings(settings);resident.clear();}
        let gfx=app.gfx.as_ref().unwrap();let current=live(gfx);
        max_live=max_live.max(current.len());assert!(current.len()<=4096);
        let version=gfx.chunk_version;if version!=last_version{versions+=1;last_version=version;}
        let before=resident.len();resident.retain(|k|current.contains(k));stale+=before-resident.len();
        let conn=gfx.connectivity_map();let visible=visible_sections(app.player.eye(),&conn,&active);
        let mut f=scene(app,0.3+sample as f32*0.01);
        let angle=sample as f32*0.035;let sun=Vec3::new(angle.sin()*0.7,0.77,angle.cos()*0.7).normalized();
        f.u.light_mvp=light_space_matrix(app.player.pos,sun,64.,128./1280.);
        f.u.sun_dir=[sun.x,sun.y,sun.z,f.u.sun_dir[3]];
        app.gfx.as_mut().unwrap().mob_face_capture.trace_casters=true;
        let stats=draw(app,&f,false,true,&visible,false);
        let gfx=app.gfx.as_ref().unwrap();let keys=&gfx.mob_face_capture.observed_casters;
        assert_eq!(keys.len(),stats.shadow_sections);assert_eq!(keys.iter().map(|k|(k.2/6)as usize).sum::<usize>(),stats.shadow_quads);
        assert!(keys.iter().all(|k|current.contains(k))&&keys.iter().collect::<HashSet<_>>().len()==keys.len());
        let h=keys.iter().filter(|k|resident.contains(*k)).count();let m=keys.len()-h;
        if sample>=6{total+=keys.len();hits+=h;misses+=m;unchanged_order+=usize::from(keys==&previous);}
        resident.extend(keys.iter().copied());max_cache=max_cache.max(resident.len());
        assert!(resident.len()<=4096&&resident.is_subset(&current));previous=keys.clone();
        crate::diag::info(&format!("SECTION_TRACE frame={sample} casters={} hit={h} miss={m} live={} resident={} version={version} exact_count=1",keys.len(),current.len(),resident.len()));
        if [0,33,42,65].contains(&sample){
            app.gfx.as_mut().unwrap().mob_face_capture.trace_casters=false;
            let a=draw(app,&f,true,true,&visible,false);
            let img=std::mem::take(&mut app.gfx.as_mut().unwrap().mob_face_capture.pixels);
            app.gfx.as_mut().unwrap().mob_face_capture.trace_casters=true;
            let b=draw(app,&f,true,true,&visible,false);
            assert_eq!(stat_key(a),stat_key(b));assert_eq!(img,app.gfx.as_ref().unwrap().mob_face_capture.pixels);
            crate::diag::info(&format!("SECTION_TRACE_PARITY frame={sample} rgba=1"));
        }
        app.recycle_entity_frame(f.vertices);
    }
    changed_chunk(app,at,original);
    assert!(total>0&&hits+misses==total&&stale>0&&versions>0&&unchanged_order<60);
    // No bundle created or executed; this estimates an upper bound on hits.
    // The native order and all live resource identities remained original.
    crate::diag::info(&format!("SECTION_TRACE_COMPLETE casters={total} hits={hits} misses={misses} hit_pct={:.3} stale={stale} max_cache={max_cache} max_live={max_live} version_changes={versions} whole_order_hits={unchanged_order} additional_pipeline_bind_calls={} native_bundle_calls={total} no_bundle_execution=1 no_optimization=1",
        hits as f64*100./total as f64,2*(total-60)));
    Ok(())
}
