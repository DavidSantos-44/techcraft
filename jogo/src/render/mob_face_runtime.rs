//! Disposable actual-App render probe. No persistent world/session, no normal switch.
use super::*;
use crate::horse::{HorseArmor,HorseRecord};
use std::path::Path;
use wgpu::{Buffer,Device,CommandEncoder,Texture};

#[derive(Default)]
pub(super) struct CaptureState {pub capture:bool,pub pixels:Vec<u8>}
#[derive(Default)]
pub(super) struct Metrics{
    pub active:std::cell::Cell<bool>,pub fixed_time:std::cell::Cell<Option<f32>>,
    #[cfg(feature="qa-parttex-cache-candidate")]
    pub candidate:std::cell::Cell<bool>,
    #[cfg(feature="qa-parttex-cache-candidate")]
    cache:std::cell::RefCell<Option<parttex_replay_impl::Cache>>,
    us:std::cell::Cell<f64>,calls:std::cell::Cell<usize>,vertices:std::cell::Cell<usize>,
    #[cfg(feature="qa-parttex-metadata-baseline")]
    trace_active:std::cell::Cell<bool>,
    #[cfg(feature="qa-parttex-metadata-baseline")]
    trace:std::cell::RefCell<Vec<crate::mob_model::PartTex>>,
}
impl Metrics{
    pub(super) fn record(&self,us:f64,vertices:usize){self.us.set(self.us.get()+us);self.calls.set(self.calls.get()+1);self.vertices.set(self.vertices.get()+vertices);}
    fn reset(&self,time:f32){self.active.set(true);self.fixed_time.set(Some(time));self.us.set(0.);self.calls.set(0);self.vertices.set(0);}

    #[cfg(feature="qa-parttex-cache-candidate")]
    pub(super) fn cached_faces(&self,part:&crate::mob_model::MobPart)->[crate::mob_model::MobFace;6]{
        // Non-cacheable trivial variants and nonfinite parameters keep
        // the exact original code and do not allocate a table.
        let Some(key)=parttex_replay_impl::key(part.tex)else{return crate::mob_model::part_faces(part);};
        let mut cache=self.cache.borrow_mut();
        let cache=cache.get_or_insert_with(parttex_replay_impl::Cache::new);
        cache.visit_key(key,part.tex,|meta|crate::mob_model::part_faces_with_metadata(part,meta))
    }
    #[cfg(feature="qa-parttex-cache-candidate")]
    fn clear_cache(&self){*self.cache.borrow_mut()=None;}
    #[cfg(feature="qa-parttex-cache-candidate")]
    fn cache_stats(&self)->(usize,usize,usize,usize,usize){
        self.cache.borrow().as_ref().map_or((0,0,0,0,0),parttex_replay_impl::Cache::stats)
    }
    #[cfg(feature="qa-parttex-cache-candidate")]
    fn churn_cache(&self){
        let mut cache=self.cache.borrow_mut();
        cache.get_or_insert_with(parttex_replay_impl::Cache::new).churn_actual();
    }
    #[cfg(feature="qa-parttex-metadata-baseline")]
    pub(super) fn trace_part(&self,tex:crate::mob_model::PartTex,faces:&[crate::mob_model::MobFace;6]){
        if !self.trace_active.get(){return;}
        use crate::mob_model::{qa_parttex_metadata,qa_parttex_meta_bits_equal,PartTexMeta};
        let expected=qa_parttex_metadata(tex);
        for (a,b) in expected.iter().zip(faces){assert!(qa_parttex_meta_bits_equal(a,&PartTexMeta{tile:b.tile,uvs:b.uvs,shade:b.shade}),"extracted raw metadata differs");}
        self.trace.borrow_mut().push(tex);
    }
    #[cfg(feature="qa-parttex-metadata-baseline")]
    fn start_trace(&self){self.trace.borrow_mut().clear();self.trace_active.set(true);}
    #[cfg(feature="qa-parttex-metadata-baseline")]
    fn end_trace(&self)->Vec<crate::mob_model::PartTex>{self.trace_active.set(false);std::mem::take(&mut *self.trace.borrow_mut())}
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
    let mut ps=Vec::new();
    for cz in -4..=1{for cx in -2..=2{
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
fn draw(app:&mut App,f:&Frame,capture:bool,shadow_redraw:bool)->DrawStats{
    let gfx=app.gfx.as_mut().unwrap();
    gfx.mob_face_capture.capture=capture;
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
pub(super) fn run(app:&mut App)->Result<(),String>{
    #[cfg(feature="qa-parttex-cache-candidate")]
    {return run_cache_candidate(app);}
    #[cfg(not(feature="qa-parttex-cache-candidate"))]
    {run_baseline(app)}
}
fn run_baseline(app:&mut App)->Result<(),String>{
    let ps=setup(app)?;
    let (w,h,present)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height,g.config.present_mode)).unwrap();
    crate::diag::info(&format!("MOB_FACE_BASELINE_SCENE actual_app=1 chunks={} size={}x{} shadow=1280 present={present:?}",ps.len(),w,h));
    let mut material=true;
    #[cfg(feature="qa-parttex-metadata-baseline")]
    let mut metadata_gate=true;
    #[cfg(feature="qa-parttex-metadata-baseline")]
    let mut all_traces=Vec::new();
    for (label,n) in [("empty",0usize),("sparse",1),("mixed",10),("overflow",40)]{
        stage(app,n);
        #[cfg(feature="qa-parttex-metadata-baseline")]
        app.mob_face_probe.start_trace();
        let f=scene(app,0.3);
        #[cfg(feature="qa-parttex-metadata-baseline")]
        let trace=app.mob_face_probe.end_trace();
        let old=draw(app,&f,true,true);
        let img=std::mem::take(&mut app.gfx.as_mut().unwrap().mob_face_capture.pixels);
        let again=draw(app,&f,true,true);
        assert_eq!(stat_key(old),stat_key(again));assert_eq!(img,app.gfx.as_ref().unwrap().mob_face_capture.pixels);
        assert!(old.quads_drawn>0&&old.shadow_quads>0&&old.hud_vertices>0&&!f.vm.is_empty());
        if n!=0{assert!(f.generic_calls>=n*10&&f.generic_vertices>0);}
        if n==40{assert!(f.vertices.len()>ENTITY_CAPACITY);}
        let source_vertices=f.vertices.len();let generic_calls=f.generic_calls;let generic_vertices=f.generic_vertices;
        app.recycle_entity_frame(f.vertices);
        let mut timings:[Vec<f64>;5]=std::array::from_fn(|_|Vec::new());
        for sample in 0..42{
            let start=Instant::now();let f=scene(app,0.3);let scene_end=Instant::now();
            let st=draw(app,&f,false,sample%4==0);let d=Instant::now();
            app.gfx.as_ref().unwrap().device.poll(wgpu::Maintain::Wait);let end=Instant::now();
            assert_eq!(st.entity_vertices,old.entity_vertices);assert_eq!(f.generic_calls,generic_calls);
            if sample>=6{
                for(v,x)in timings.iter_mut().zip([f.entity_us,f.generic_us,(scene_end-start).as_secs_f64()*1e6,(d-start).as_secs_f64()*1e6,(end-start).as_secs_f64()*1e6]){v.push(x);}
            }
            app.recycle_entity_frame(f.vertices);
        }
        let (e50,e95)=pct(&mut timings[0]);let(g50,g95)=pct(&mut timings[1]);let(s50,s95)=pct(&mut timings[2]);let(c50,c95)=pct(&mut timings[3]);let(f50,f95)=pct(&mut timings[4]);
        let fraction=100.*g50/e50.max(1.);
        if n==10{material&=g50>=250.&&fraction>=20.;}
        #[cfg(feature="qa-parttex-metadata-baseline")]
        {
            metadata_gate&=parttex_replay(label,&trace,g50);
            all_traces.push(trace);
        }
        crate::diag::info(&format!("MOB_FACE_BASELINE scenario={label} ordinary_calls={generic_calls} ordinary_vertices={generic_vertices} source_vertices={source_vertices} entity_p50_us={e50:.3} entity_p95_us={e95:.3} generic_p50_us={g50:.3} generic_p95_us={g95:.3} generic_fraction={fraction:.3} scene_p50_us={s50:.3} scene_p95_us={s95:.3} scene_draw_p50_us={c50:.3} scene_draw_p95_us={c95:.3} complete_p50_us={f50:.3} complete_p95_us={f95:.3} exact_rgba=1"));
    }
    // Actual re-entry and changed animation state still use same draw
    // route. This baseline records the target workload before any
    // geometry code is changed.
    stage(app,10);
    for (i,yaw) in [0.,std::f32::consts::PI,0.,0.3,0.].into_iter().enumerate(){
        app.player.yaw=yaw;for m in &mut app.mobs{m.walk_phase+=0.3;m.hurt_timer=(i%2) as f32*0.1;}
        #[cfg(feature="qa-parttex-metadata-baseline")]
        app.mob_face_probe.start_trace();
        let f=scene(app,0.3+i as f32*0.1);
        #[cfg(feature="qa-parttex-metadata-baseline")]
        all_traces.push(app.mob_face_probe.end_trace());
        let st=draw(app,&f,true,true);let img=std::mem::take(&mut app.gfx.as_mut().unwrap().mob_face_capture.pixels);
        assert_eq!(stat_key(st),stat_key(draw(app,&f,true,true)));assert_eq!(img,app.gfx.as_ref().unwrap().mob_face_capture.pixels);
        app.recycle_entity_frame(f.vertices);crate::diag::info(&format!("MOB_FACE_BASELINE_REENTRY frame={i} exact_rgba=1"));
    }
    #[cfg(feature="qa-parttex-metadata-baseline")]
    {parttex_churn(&all_traces);crate::diag::info(&format!("PARTTEX_METADATA_BASELINE_COMPLETE material_opportunity={metadata_gate} no_cache_in_renderer=1"));}
    crate::diag::info(&format!("MOB_FACE_BASELINE_COMPLETE material={material} target_geometry_unchanged=1"));
    Ok(())
}

#[cfg(feature="qa-parttex-metadata-baseline")]
mod parttex_replay_impl{
    use super::*;
    use crate::mob_model::{PartTex,EntitySheet,PartTexMeta,qa_parttex_metadata,qa_parttex_meta_bits_equal};
    const CAPACITY:usize=512;
    #[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
    pub(super) enum Key{Sheet(EntitySheet,[u32;2],[u32;3],bool),Flat(EntitySheet,[u32;4],bool)}
    pub(super) fn key(tex:PartTex)->Option<Key>{match tex{
        PartTex::Sheet{sheet,uv,size,mirror} if uv.into_iter().chain(size).all(f32::is_finite)=>Some(Key::Sheet(sheet,uv.map(f32::to_bits),size.map(f32::to_bits),mirror)),
        PartTex::Flat{sheet,rect,mirror} if rect.into_iter().all(f32::is_finite)=>Some(Key::Flat(sheet,rect.map(f32::to_bits),mirror)),
        // Tile and CrossPlant are already trivial. Unknown/non-finite
        // values never enter the bounded cache.
        _=>None,
    }}
    fn bucket(key:Key)->usize{
        let mut h=0xcbf29ce484222325u64;let mut mix=|v:u32|{h=(h^v as u64).wrapping_mul(0x100000001b3);};
        match key{
            Key::Sheet(s,u,d,m)=>{mix(1);mix(s as u32);for x in u.into_iter().chain(d){mix(x);}mix(m as u32);}
            Key::Flat(s,r,m)=>{mix(2);mix(s as u32);for x in r{mix(x);}mix(m as u32);}
        }
        ((h^(h>>32)^(h>>17)) as usize)&(CAPACITY-1)
    }
    #[derive(Clone,Copy)]
    struct Entry{key:Key,meta:[PartTexMeta;6]}
    pub(super) struct Cache{slot:Vec<Option<Entry>>,hits:usize,misses:usize,direct:usize,collisions:usize}
    impl Cache{
        pub(super) fn new()->Self{Self{slot:vec![None;CAPACITY],hits:0,misses:0,direct:0,collisions:0}}
        fn clear(&mut self){self.slot.fill(None);self.hits=0;self.misses=0;self.direct=0;self.collisions=0;}
        // A direct-mapped table, exact full key comparison. Collision
        // evicts only the metadata entry; it can never return wrong UV.
        // Borrow metadata directly as eventual face construction would.
        fn visit<R>(&mut self,tex:PartTex,consume:impl FnOnce(&[PartTexMeta;6])->R)->R{
            let Some(k)=key(tex)else{self.direct+=1;return consume(&qa_parttex_metadata(tex));};
            self.visit_key(k,tex,consume)
        }
        pub(super) fn visit_key<R>(&mut self,k:Key,tex:PartTex,consume:impl FnOnce(&[PartTexMeta;6])->R)->R{
            let idx=bucket(k);
            let entry=&mut self.slot[idx];
            if entry.as_ref().is_some_and(|e|e.key==k){self.hits+=1;}
            else{self.misses+=1;self.collisions+=usize::from(entry.is_some());*entry=Some(Entry{key:k,meta:qa_parttex_metadata(tex)});}
            consume(&entry.as_ref().unwrap().meta)
        }
        #[cfg(feature="qa-parttex-cache-candidate")]
        pub(super) fn stats(&self)->(usize,usize,usize,usize,usize){
            (self.slot.len(),self.slot.iter().filter(|x|x.is_some()).count(),self.hits,self.misses,self.collisions)
        }
        #[cfg(feature="qa-parttex-cache-candidate")]
        pub(super) fn churn_actual(&mut self){
            let varied:Vec<_>=(0..2048).map(|n|PartTex::Sheet{sheet:EntitySheet::Chest,uv:[n as f32*0.015625,7.],size:[5.,9.,11.],mirror:n%2!=0}).collect();
            verify(self,&varied);assert!(self.collisions>0);
        }

    }
    fn equal(a:&[PartTexMeta;6],b:&[PartTexMeta;6])->bool{a.iter().zip(b).all(|(a,b)|qa_parttex_meta_bits_equal(a,b))}
    fn verify(cache:&mut Cache,trace:&[PartTex]){
        for &tex in trace{let base=qa_parttex_metadata(tex);cache.visit(tex,|m|assert!(equal(&base,m),"exact-key cache metadata mismatch"));}
        assert_eq!(cache.slot.len(),CAPACITY);
    }
    fn uncached(trace:&[PartTex])->f64{
        let t=Instant::now();
        for &tex in trace{let m=qa_parttex_metadata(std::hint::black_box(tex));std::hint::black_box(&m);}
        t.elapsed().as_secs_f64()*1e6
    }
    fn cached(cache:&mut Cache,trace:&[PartTex])->f64{
        let t=Instant::now();
        for &tex in trace{cache.visit(std::hint::black_box(tex),|m|{std::hint::black_box(m);});}
        t.elapsed().as_secs_f64()*1e6
    }
    pub(super) fn replay(label:&str,trace:&[PartTex],generic_p50:f64)->bool{
        if trace.is_empty(){
            crate::diag::info(&format!("PARTTEX_METADATA_BASELINE scenario={label} parts=0 distinct=0 lookup_us=0 allocations=0 gate=true"));
            return true;
        }
        let distinct:std::collections::HashSet<_>=trace.iter().filter_map(|&t|key(t)).collect();
        let mut cache=Cache::new();verify(&mut cache,trace);
        let mut a=Vec::new();let mut b=Vec::new();let mut cold=Vec::new();let mut cold_alloc=Vec::new();
        for sample in 0..80{
            let (ta,tb)=if sample%2==0{(uncached(trace),cached(&mut cache,trace))}
                else{let tb=cached(&mut cache,trace);(uncached(trace),tb)};
            let t=Instant::now();let mut fresh=Cache::new();let allocation=t.elapsed().as_secs_f64()*1e6;
            let tc=cached(&mut fresh,trace);
            if sample>=10{a.push(ta);b.push(tb);cold.push(tc);cold_alloc.push(allocation);}
        }
        let (a50,a95)=pct(&mut a);let(b50,b95)=pct(&mut b);let(c50,c95)=pct(&mut cold);let(alloc50,alloc95)=pct(&mut cold_alloc);
        let gain50=100.*(a50-b50)/a50.max(1e-6);let gain95=100.*(a95-b95)/a95.max(1e-6);
        let fraction=100.*a50/generic_p50.max(1.);
        let mut one=Cache::new();verify(&mut one,trace);let initial_misses=one.misses;let initial_hits=one.hits;
        verify(&mut one,trace);let repeat_hits=one.hits-initial_hits;let repeat_misses=one.misses-initial_misses;
        let no_regress=gain50>=-5.&&gain95>=-5.;
        let warm_material=gain50>=15.&&gain95>=15.;
        // Actual baseline generic CPU budget, not a synthetic FPS
        // claim. Cold setup cost includes table allocation separately.
        let cold_extra=(c95+alloc95-a95).max(0.);
        let gate=match label{
            "sparse"=>no_regress&&cold_extra<=5.,
            "mixed"=>a50>=100.&&fraction>=15.&&warm_material&&cold_extra<=generic_p50*0.05,
            "overflow"=>warm_material&&cold_extra<=generic_p50*0.05,
            _=>true,
        };
        crate::diag::info(&format!("PARTTEX_METADATA_BASELINE scenario={label} parts={} distinct={} uncached_p50_us={a50:.3} uncached_p95_us={a95:.3} warm_p50_us={b50:.3} warm_p95_us={b95:.3} cold_p50_us={c50:.3} cold_p95_us={c95:.3} alloc_p50_us={alloc50:.3} alloc_p95_us={alloc95:.3} gain50={gain50:.3} gain95={gain95:.3} generic_fraction={fraction:.3} initial_misses={initial_misses} repeat_hits={repeat_hits} repeat_misses={repeat_misses} collisions={} direct={} capacity={CAPACITY} bytes={} gate={gate}",
            trace.len(),distinct.len(),one.collisions,one.direct,CAPACITY*std::mem::size_of::<Option<Entry>>()));
        gate
    }
    pub(super) fn churn(traces:&[Vec<PartTex>]){
        let mut c=Cache::new();
        for t in traces{verify(&mut c,t);}
        // Adversarial finite UV keys > capacity, with exact collision
        // compare and stable raw metadata. Re-enter actual pose traces
        // after eviction; no dependence on world, atlas, or pose state.
        let varied:Vec<_>=(0..2048).map(|n|PartTex::Sheet{sheet:EntitySheet::Chest,uv:[n as f32*0.015625,7.],size:[5.,9.,11.],mirror:n%2!=0}).collect();
        verify(&mut c,&varied);assert!(c.collisions>0);
        for t in traces.iter().rev(){verify(&mut c,t);}
        let entries=c.slot.iter().filter(|x|x.is_some()).count();assert!(entries<=CAPACITY);
        crate::diag::info(&format!("PARTTEX_METADATA_CHURN_EXACT trace_frames={} collision_replacements={} entries={entries} capacity={CAPACITY} no_runtime_cache=1",traces.len(),c.collisions));
    }
}
#[cfg(feature="qa-parttex-metadata-baseline")]
fn parttex_replay(label:&str,trace:&[crate::mob_model::PartTex],generic:f64)->bool{parttex_replay_impl::replay(label,trace,generic)}
#[cfg(feature="qa-parttex-metadata-baseline")]
fn parttex_churn(traces:&[Vec<crate::mob_model::PartTex>]){parttex_replay_impl::churn(traces)}
#[cfg(feature="qa-parttex-cache-candidate")]
fn prove_scene(app:&mut App,time:f32)->(DrawStats,usize,usize,usize){
    // Advance all existing renderer-local tracks once at this fixed
    // game pose/time, then compare two complete actual scene builds.
    app.mob_face_probe.candidate.set(false);
    let warm=scene(app,time);app.recycle_entity_frame(warm.vertices);
    let a=scene(app,time);
    let old=draw(app,&a,true,true);
    let pixels=std::mem::take(&mut app.gfx.as_mut().unwrap().mob_face_capture.pixels);
    app.mob_face_probe.candidate.set(true);
    let b=scene(app,time);
    let new=draw(app,&b,true,true);
    assert_eq!(stat_key(old),stat_key(new));
    assert_eq!(bytemuck::cast_slice::<GpuVertex,u8>(&a.vertices),bytemuck::cast_slice::<GpuVertex,u8>(&b.vertices),"complete ordinary vertices differed");
    assert_eq!(bytemuck::cast_slice::<GpuVertex,u8>(&a.vm),bytemuck::cast_slice::<GpuVertex,u8>(&b.vm));
    assert_eq!(pixels,app.gfx.as_ref().unwrap().mob_face_capture.pixels,"actual surface differs");
    assert_eq!((a.generic_calls,a.generic_vertices),(b.generic_calls,b.generic_vertices));
    assert!(old.quads_drawn>0&&old.shadow_quads>0&&old.hud_vertices>0&&!a.vm.is_empty());
    let result=(old,a.vertices.len(),a.generic_calls,a.generic_vertices);
    app.recycle_entity_frame(b.vertices);
    result
}
#[cfg(feature="qa-parttex-cache-candidate")]
fn run_cache_candidate(app:&mut App)->Result<(),String>{
    let ps=setup(app)?;
    let (w,h,present)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height,g.config.present_mode)).unwrap();
    crate::diag::info(&format!("PARTTEX_CACHE_ACTUAL_SCENE chunks={} size={}x{} shadow=1280 present={present:?}",ps.len(),w,h));
    let gain=|a:f64,b:f64|100.*(a-b)/a.max(1e-6);
    let no_regression=|pair:(f64,f64)|pair.0>=-5.&&pair.1>=-5.;
    let mut dense_gate=true;let mut guard=true;
    for (label,n) in [("empty",0usize),("sparse",1),("mixed",10),("overflow",40)]{
        stage(app,n);
        app.mob_face_probe.clear_cache();assert_eq!(app.mob_face_probe.cache_stats(),(0,0,0,0,0));
        let (old,source_vertices,generic_calls,generic_vertices)=prove_scene(app,0.3);
        let cold=app.mob_face_probe.cache_stats();
        if n==0{assert_eq!(cold,(0,0,0,0,0));}else{assert_eq!(cold.0,512);assert!(cold.1>0&&cold.1<=512);}
        if n==40{assert!(source_vertices>ENTITY_CAPACITY);}
        if n!=0{assert!(generic_calls>=n*10&&generic_vertices>0);}
        let mut a:[Vec<f64>;5]=std::array::from_fn(|_|Vec::new());
        let mut b:[Vec<f64>;5]=std::array::from_fn(|_|Vec::new());
        for sample in 0..70{
            for candidate in if sample%2==0{[false,true]}else{[true,false]}{
                app.mob_face_probe.candidate.set(candidate);
                let start=Instant::now();let f=scene(app,0.3);let scene_end=Instant::now();
                let st=draw(app,&f,false,sample%4==0);let submitted=Instant::now();
                app.gfx.as_ref().unwrap().device.poll(wgpu::Maintain::Wait);let done=Instant::now();
                assert_eq!(st.entity_vertices,old.entity_vertices);assert_eq!(st.quads_drawn,old.quads_drawn);
                assert_eq!(f.generic_calls,generic_calls);assert_eq!(f.vertices.len(),source_vertices);
                if sample>=10{
                    let into=if candidate{&mut b}else{&mut a};
                    for(v,x)in into.iter_mut().zip([f.generic_us,f.entity_us,(scene_end-start).as_secs_f64()*1e6,(submitted-start).as_secs_f64()*1e6,(done-start).as_secs_f64()*1e6]){v.push(x);}
                }
                app.recycle_entity_frame(f.vertices);
            }
        }
        let mut gs=[(0.,0.);5];
        for(i,name)in ["generic","entity","scene","scene_plus_draw_cpu","render_frame_complete"].into_iter().enumerate(){
            let (a50,a95)=pct(&mut a[i]);let (b50,b95)=pct(&mut b[i]);
            gs[i]=(gain(a50,b50),gain(a95,b95));
            crate::diag::info(&format!("PARTTEX_CACHE_AB scenario={label} metric={name} old_p50_us={a50:.3} new_p50_us={b50:.3} old_p95_us={a95:.3} new_p95_us={b95:.3} gain50={:.3} gain95={:.3}",gs[i].0,gs[i].1));
        }
        if n>=10{dense_gate&=gs[0].0>=15.&&gs[0].1>=15.&&gs[1].0>=15.&&gs[1].1>=15.;}
        else{
            if n!=0{guard&=no_regression(gs[0]);}
            guard&=no_regression(gs[1])&&no_regression(gs[2]);
        }
        guard&=no_regression(gs[3])&&no_regression(gs[4]);
        let stats=app.mob_face_probe.cache_stats();
        if n==0{assert_eq!(stats,(0,0,0,0,0));}else{assert_eq!(stats.0,512);assert!(stats.1>0&&stats.1<=512&&stats.2>0);}
        crate::diag::info(&format!("PARTTEX_CACHE_EXACT scenario={label} rgba_bytes={} source_vertices={source_vertices} generic_calls={generic_calls} generic_vertices={generic_vertices} world_quads={} shadow_quads={} hud={} cache_slots={} occupied={} hits={} misses={} collisions={}",w*h*4,old.quads_drawn,old.shadow_quads,old.hud_vertices,stats.0,stats.1,stats.2,stats.3,stats.4));
    }
    stage(app,10);
    app.mob_face_probe.churn_cache();
    let pre=app.mob_face_probe.cache_stats();assert_eq!(pre.0,512);assert!(pre.4>0);
    crate::diag::info(&format!("PARTTEX_CACHE_ACTUAL_CHURN capacity={} occupied={} collisions={}",pre.0,pre.1,pre.4));
    for (i,yaw) in [0.,std::f32::consts::PI,0.,0.3,0.].into_iter().enumerate(){
        app.player.yaw=yaw;for m in &mut app.mobs{m.walk_phase+=0.3;m.hurt_timer=(i%2) as f32*0.1;}
        let (_,vertices,calls,_) = prove_scene(app,0.3+i as f32*0.1);
        crate::diag::info(&format!("PARTTEX_CACHE_REENTRY frame={i} vertices={vertices} calls={calls} exact_rgba=1"));
    }
    crate::diag::info(&format!("PARTTEX_CACHE_COMPLETE exact_rgba=1 exact_vertices=1 dense_gate={dense_gate} sparse_guard={guard} default_unchanged=1"));
    Ok(())
}
#[cfg(all(test,feature="qa-parttex-cache-candidate"))]
#[test]
fn exact_ordinary_cached_metadata_vertices_all_selected_poses(){
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(73);
    app.mob_face_probe.reset(0.3);
    let kinds=[MobKind::Cow,MobKind::Sheep,MobKind::Pig,MobKind::Chicken,MobKind::Zombie,MobKind::Skeleton,
        MobKind::MooshroomRed,MobKind::MooshroomBrown,MobKind::Squid,MobKind::GlowSquid,MobKind::Fox,MobKind::Husk,
        MobKind::Drowned,MobKind::PigZombie,MobKind::Rabbit,MobKind::Ghast,MobKind::Slime,MobKind::MagmaCube];
    let mut vertices=0;
    for kind in kinds{for step in 0..12{
        let mut m=Mob::new(kind,Vec3::new(8.5,141.,8.5),1001+2*step as u64);
        m.age=0.1*step as f32;m.walk_phase=step as f32*0.5;m.yaw=step as f32*0.43;m.vel.x=if step%2==0{1.5}else{0.};m.hurt_timer=if step%3==0{0.12}else{0.};m.attack_cooldown=0.7;
        app.mob_face_probe.candidate.set(false);let mut a=Vec::new();app.mob_vertices(&mut a,&m);
        app.mob_face_probe.candidate.set(true);let mut b=Vec::new();app.mob_vertices(&mut b,&m);
        assert_eq!(bytemuck::cast_slice::<GpuVertex,u8>(&a),bytemuck::cast_slice::<GpuVertex,u8>(&b),"kind {kind:?} pose {step}");
        vertices+=a.len();
    }}
    assert!(vertices>50_000);
    let cache=app.mob_face_probe.cache_stats();assert_eq!(cache.0,512);assert!(cache.1>0&&cache.1<=512&&cache.2>0);
    println!("PARTTEX_CACHE_UNIT_EXACT poses=216 vertices={vertices}");
}
