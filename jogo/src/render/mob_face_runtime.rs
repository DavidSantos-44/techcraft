//! Disposable actual-App render probe. No persistent world/session, no normal switch.
use super::*;
use crate::horse::{HorseArmor,HorseRecord};
use std::path::Path;
use wgpu::{Buffer,Device,CommandEncoder,Texture};

#[derive(Default)]
pub(super) struct CaptureState {
    pub capture:bool,pub pixels:Vec<u8>,pub measure:bool,pub phases:[f64;19],
    pub use_shadow_bundle:bool,pub force_bundle_miss:bool,pub last_bundle_hit:bool,pub shadow_bundle:ShadowBundleCache,
}
type RowKey=(wgpu::Id<wgpu::Buffer>,wgpu::Id<wgpu::Buffer>,u32);
#[derive(PartialEq,Eq)]
struct BundleIdentity{
    device:wgpu::Id<wgpu::Device>,pipeline:wgpu::Id<wgpu::RenderPipeline>,
    bind:wgpu::Id<wgpu::BindGroup>,view:wgpu::Id<wgpu::TextureView>,version:u64,
}
struct OrderedBundle{identity:BundleIdentity,rows:Vec<RowKey>,bundle:wgpu::RenderBundle}
#[derive(Default)]
pub(super) struct ShadowBundleCache{entry:Option<OrderedBundle>}
impl ShadowBundleCache{
    pub(super) fn clear(&mut self){self.entry=None;}
    pub(super) fn get_or_record<'a>(&'a mut self,device:&wgpu::Device,pipeline:&wgpu::RenderPipeline,
        bind:&wgpu::BindGroup,view:&wgpu::TextureView,version:u64,casters:&[(f32,&BufferPair)])->(&'a wgpu::RenderBundle,bool){
        assert!(!casters.is_empty()&&casters.len()<=4096);
        let identity=BundleIdentity{device:device.global_id(),pipeline:pipeline.global_id(),
            bind:bind.global_id(),view:view.global_id(),version};
        let row_keys=||casters.iter().map(|(_,p)|(p.0.global_id(),p.1.global_id(),p.2));
        let hit=self.entry.as_ref().is_some_and(|e|e.identity==identity&&e.rows.iter().copied().eq(row_keys()));
        if !hit{
            self.clear();
            let mut enc=device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor{
                label:Some("QA ordered immutable shadow commands"),color_formats:&[],
                depth_stencil:Some(wgpu::RenderBundleDepthStencil{format:wgpu::TextureFormat::Depth32Float,depth_read_only:false,stencil_read_only:true}),
                sample_count:1,multiview:None,
            });
            enc.set_pipeline(pipeline);enc.set_bind_group(0,bind,&[]);
            for (_,(vb,ib,count)) in casters{
                enc.set_vertex_buffer(0,vb.slice(..));
                enc.set_index_buffer(ib.slice(..),wgpu::IndexFormat::Uint32);
                enc.draw_indexed(0..*count,0,0..1);
            }
            self.entry=Some(OrderedBundle{identity,rows:row_keys().collect(),bundle:enc.finish(&wgpu::RenderBundleDescriptor{label:Some("QA immutable ordered casters")})});
        }
        (&self.entry.as_ref().unwrap().bundle,hit)
    }
}
// Read the actual depth view via textureLoad into bit-identical f32 words. This is
// capture-only and does not modify the shadow texture usage or timed path.
fn depth_words(gfx:&Gfx)->Vec<u8>{
    let n=gfx.shadow_resolution;
    let size=u64::from(n)*u64::from(n)*4;
    let d=&gfx.device;
    let shader=d.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("QA actual shadow depth bits"),
        source:wgpu::ShaderSource::Wgsl(r#"
@group(0) @binding(0) var dep: texture_depth_2d;
@group(0) @binding(1) var<storage,read_write> words: array<u32>;
@compute @workgroup_size(8,8) fn main(@builtin(global_invocation_id) id:vec3<u32>){
  let dims=textureDimensions(dep);
  if(id.x<dims.x&&id.y<dims.y){words[id.y*dims.x+id.x]=bitcast<u32>(textureLoad(dep,vec2<i32>(id.xy),0));}
}
"#.into())});
    let pipeline=d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{
        label:Some("QA shadow readback"),layout:None,module:&shader,entry_point:"main",compilation_options:Default::default(),cache:None});
    let buf=d.create_buffer(&wgpu::BufferDescriptor{label:Some("QA depth words"),size,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
    let read=d.create_buffer(&wgpu::BufferDescriptor{label:Some("QA depth readback"),size,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
    let bind=d.create_bind_group(&wgpu::BindGroupDescriptor{label:None,layout:&pipeline.get_bind_group_layout(0),entries:&[
        wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(&gfx.shadow_view)},
        wgpu::BindGroupEntry{binding:1,resource:buf.as_entire_binding()}]});
    let mut e=d.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:None});
    {let mut p=e.begin_compute_pass(&wgpu::ComputePassDescriptor{label:None,timestamp_writes:None});
      p.set_pipeline(&pipeline);p.set_bind_group(0,&bind,&[]);p.dispatch_workgroups(n.div_ceil(8),n.div_ceil(8),1);}
    e.copy_buffer_to_buffer(&buf,0,&read,0,size);gfx.queue.submit([e.finish()]);
    let (tx,rx)=std::sync::mpsc::channel();read.slice(..).map_async(wgpu::MapMode::Read,move|r|tx.send(r).unwrap());
    d.poll(wgpu::Maintain::Wait);rx.recv().unwrap().unwrap();
    let result=read.slice(..).get_mapped_range().to_vec();read.unmap();result
}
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
fn draw(app:&mut App,f:&Frame,capture:bool,shadow_redraw:bool,visible:&HashSet<SectionPos>,candidate:bool)->DrawStats{
    let gfx=app.gfx.as_mut().unwrap();
    gfx.mob_face_capture.capture=capture;
    gfx.mob_face_capture.measure=true;
    gfx.mob_face_capture.use_shadow_bundle=candidate;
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
const METRICS:[&str;6]=["shadow_total","encoder_cpu","queue_submit","present","draw_wall","whole_complete"];
#[derive(Default)]
struct Samples{lat:[[Vec<f64>;6];2]}
impl Samples{
    fn add(&mut self,candidate:bool,p:[f64;19],draw:f64,whole:f64){
        let shadow=p[3]+p[4]+p[17];
        // Includes real lookup/build and all encoder/closure work, excludes
        // surface acquisition, submit and present, which are reported separately.
        let cpu=p.iter().enumerate().filter(|(i,_)|![1,14,15,16].contains(i)).map(|(_,v)|*v).sum::<f64>();
        for(v,x)in self.lat[usize::from(candidate)].iter_mut().zip([shadow,cpu,p[14],p[16],draw,whole]){v.push(x);}
    }
    fn report(&mut self,label:&str,require_gain:bool)->bool{
        let mut ok=true;
        for (i,name) in METRICS.into_iter().enumerate(){
            let (a50,a95)=pct(&mut self.lat[0][i]);let(b50,b95)=pct(&mut self.lat[1][i]);
            let material=require_gain&&i<=1;
            let guard=if material{a50>=250.&&a95>=250.&&b50<=a50*0.85&&b95<=a95*0.85}
                else{b50<=a50*1.05&&b95<=a95*1.05};
            ok&=guard;
            crate::diag::info(&format!("SHADOW_BUNDLE_AB label={label} metric={name} old50={a50:.3} new50={b50:.3} old95={a95:.3} new95={b95:.3} material={material} gate={guard}"));
        }
        ok
    }
}
fn compare_pixels(app:&mut App,f:&Frame,visible:&HashSet<SectionPos>,expect_cold:bool)->DrawStats{
    let old=draw(app,f,true,true,visible,false);
    let img=std::mem::take(&mut app.gfx.as_mut().unwrap().mob_face_capture.pixels);
    let depth=depth_words(app.gfx.as_ref().unwrap());
    assert_eq!(depth.len(),1280*1280*4);
    let st=draw(app,f,true,true,visible,true);
    let gfx=app.gfx.as_ref().unwrap();
    assert_eq!(gfx.mob_face_capture.last_bundle_hit,!expect_cold);
    assert_eq!(stat_key(old),stat_key(st));assert_eq!(img,gfx.mob_face_capture.pixels);
    assert_eq!(depth,depth_words(gfx));old
}
fn timed(app:&mut App,f:&Frame,visible:&HashSet<SectionPos>,redraw:bool,candidate:bool,force_miss:bool,
    samples:&mut Samples,accept:bool)->(DrawStats,bool){
    app.gfx.as_mut().unwrap().mob_face_capture.force_bundle_miss=force_miss&&candidate;
    let t=Instant::now();let st=draw(app,f,false,redraw,visible,candidate);let e=Instant::now();
    let gfx=app.gfx.as_ref().unwrap();gfx.device.poll(wgpu::Maintain::Wait);let end=Instant::now();
    let hit=gfx.mob_face_capture.last_bundle_hit;
    if accept{samples.add(candidate,gfx.mob_face_capture.phases,e.duration_since(t).as_secs_f64()*1e6,end.duration_since(t).as_secs_f64()*1e6);}
    app.gfx.as_mut().unwrap().mob_face_capture.force_bundle_miss=false;
    (st,hit)
}
fn publish_edit(app:&mut App,at:IVec3,block:crate::block::BlockId){
    app.world.set_block(at,block);let cp=ChunkPos::from_world(at.x,at.z);
    app.world.relight_positions(&[cp]);
    let c=app.world.chunk(cp).unwrap();
    let snapshot=ChunkSnapshot::capture_world(c,&app.world,Some(app.base_seed));
    let m=crate::meshing::mesh_snapshot_sections(&snapshot,&app.world.registry);
    let conn=crate::occlusion::chunk_connectivity(c,&app.world.registry);
    let gfx=app.gfx.as_mut().unwrap();let old=gfx.chunk_version;
    gfx.upload_chunk(cp,&m,conn);assert_eq!(gfx.chunk_version,old.wrapping_add(1));
    assert!(gfx.mob_face_capture.shadow_bundle.entry.is_none());
}
pub(super) fn run(app:&mut App)->Result<(),String>{
    let ps=setup(app)?;assert_eq!(ps.len(),169);
    let active:HashSet<_>=ps.iter().copied().collect();
    let conn=app.gfx.as_ref().unwrap().connectivity_map();
    let (w,h,present)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height,g.config.present_mode)).unwrap();
    crate::diag::info(&format!("SHADOW_BUNDLE_SCENE generated_chunks={} size={}x{} shadow=1280 present={present:?}",ps.len(),w,h));
    let mut dense=true;let mut guard=true;
    for (label,n) in [("ordinary",0usize),("sparse",1),("mixed",10),("overflow",40)]{
        stage(app,n);if n==0{app.drops.clear();app.orbs.clear();}
        let visible=visible_sections(app.player.eye(),&conn,&active);
        let f=scene(app,0.3);
        app.gfx.as_mut().unwrap().mob_face_capture.shadow_bundle.clear();
        let old=compare_pixels(app,&f,&visible,true);
        assert!(old.quads_drawn>0&&old.shadow_quads>0&&old.hud_vertices>0&&!f.vm.is_empty());
        assert_eq!(stat_key(old),stat_key(compare_pixels(app,&f,&visible,false)));
        if n==40{assert!(f.vertices.len()>ENTITY_CAPACITY);}
        app.recycle_entity_frame(f.vertices);
        let mut hits=Samples::default();let mut cached=Samples::default();let mut seen=0;
        for sample in 0..66{
            let f=scene(app,0.3);
            for redraw in [false,true]{
                for candidate in [sample%2==0,sample%2!=0]{
                    let (st,hit)=timed(app,&f,&visible,redraw,candidate,false,
                        if redraw{&mut hits}else{&mut cached},sample>=6);
                    assert_eq!(st.entity_vertices,old.entity_vertices);assert_eq!(st.quads_drawn,old.quads_drawn);
                    if redraw&&candidate{assert!(hit);if sample>=6{seen+=1;}}
                    else {assert!(!hit);}
                }
            }
            app.recycle_entity_frame(f.vertices);
        }
        assert_eq!(seen,60);
        let ok=hits.report(&format!("{label}-redraw-hit"),n!=1);
        if n!=1{dense&=ok;}else{guard&=ok;}
        guard&=cached.report(&format!("{label}-cached"),false);
        crate::diag::info(&format!("SHADOW_BUNDLE_PARITY label={label} exact_rgba=1 exact_depth=1 source_counts=1 hits={seen}"));
    }
    // Actual cold construction cost, timed from inside draw, not hidden in setup.
    stage(app,0);app.drops.clear();app.orbs.clear();
    let visible=visible_sections(app.player.eye(),&conn,&active);
    let mut misses=Samples::default();
    for sample in 0..66{
        let f=scene(app,0.3);
        for candidate in [sample%2==0,sample%2!=0]{
            let (_,hit)=timed(app,&f,&visible,true,candidate,true,&mut misses,sample>=6);assert!(!hit);
        }
        app.recycle_entity_frame(f.vertices);
    }
    let miss_guard=misses.report("forced-cold-construction",false);guard&=miss_guard;
    // Movement / actual changed section publication + explicit clear.
    // Alternating edit changes the real GPU identity, not a synthetic cache key.
    let base=app.player.pos;let at=IVec3::new(379,crate::generation::terrain_height(73,379,-231)+1,-231);
    let original=app.world.get_block(at);let different=if original==crate::block::STONE{crate::block::AIR}else{crate::block::STONE};
    let mut churn=Samples::default();let mut churn_hits=0;let mut churn_misses=0;
    for sample in 0..66{
        app.player.pos=base+Vec3::new((sample%7)as f32*1.3,0.,(sample%11)as f32*0.7);
        app.player.yaw=(sample%9)as f32*0.65;
        if sample%8==0{publish_edit(app,at,if (sample/8)%2==0{different}else{original});}
        if sample==33{let gfx=app.gfx.as_mut().unwrap();gfx.mob_face_capture.shadow_bundle.clear();}
        let conn=app.gfx.as_ref().unwrap().connectivity_map();let visible=visible_sections(app.player.eye(),&conn,&active);
        let mut f=scene(app,0.3+sample as f32*0.01);
        // Changing light direction forces real caster-order changes.
        let angle=sample as f32*0.035;let sun=Vec3::new(angle.sin()*0.7,0.77,angle.cos()*0.7).normalized();
        f.u.light_mvp=light_space_matrix(app.player.pos,sun,64.,128./1280.);
        f.u.sun_dir=[sun.x,sun.y,sun.z,f.u.sun_dir[3]];
        let mut old=None;let mut new=None;
        for candidate in [sample%2==0,sample%2!=0]{
            let (st,hit)=timed(app,&f,&visible,true,candidate,false,&mut churn,sample>=6);
            if candidate{new=Some(stat_key(st));if sample>=6{if hit{churn_hits+=1;}else{churn_misses+=1;}}}
            else{old=Some(stat_key(st));}
        }
        assert_eq!(old,new);
        if sample%11==0{let _=compare_pixels(app,&f,&visible,false);}
        app.recycle_entity_frame(f.vertices);
    }
    assert_eq!(churn_hits+churn_misses,60);assert!(churn_misses>0);
    guard&=churn.report("moving-edit-publication",false);
    publish_edit(app,at,original);app.player.pos=base;app.player.yaw=0.;
    // Preset recreation also invalidates even if the value is unchanged.
    let settings=app.config.settings();app.gfx.as_mut().unwrap().apply_graphics_settings(settings);
    assert!(app.gfx.as_ref().unwrap().mob_face_capture.shadow_bundle.entry.is_none());
    let conn=app.gfx.as_ref().unwrap().connectivity_map();let visible=visible_sections(app.player.eye(),&conn,&active);
    let f=scene(app,0.3);let _=compare_pixels(app,&f,&visible,true);app.recycle_entity_frame(f.vertices);
    crate::diag::info(&format!("SHADOW_BUNDLE_CHURN exact_rgba=1 exact_depth=1 hits={churn_hits} misses={churn_misses} publication=1 graphics_invalidate=1"));
    // Normal refresh cadence from unmodified ShadowCache::decide, 180
    // virtual display ticks. Separate from forced redraw workload.
    let mut cadence=Samples::default();let mut shadow_cache=[ShadowCache::default();2];let mut redraws=0;
    for frame in 0..180{
        let mut f=scene(app,0.3+frame as f32/180.);
        let now=frame as f32/180.;let a=shadow_cache[0].decide(true,1280,f.u.light_mvp,now);
        let b=shadow_cache[1].decide(true,1280,f.u.light_mvp,now);assert_eq!(a,b);
        f.u.light_mvp=a.0;redraws+=usize::from(a.1);
        for candidate in [frame%2==0,frame%2!=0]{
            let _=timed(app,&f,&visible,a.1,candidate,false,&mut cadence,true);
        }
        app.recycle_entity_frame(f.vertices);
    }
    assert_eq!(shadow_cache[0].redraws,shadow_cache[1].redraws);assert!(redraws>=9&&redraws<=11);
    guard&=cadence.report("normal-180-virtual-cadence",false);
    // Empty renderer: no live caster, no allocation and no changes.
    app.gfx.as_mut().unwrap().clear_chunks();
    let empty=HashSet::new();let mut empty_samples=Samples::default();
    for sample in 0..66{
        let f=scene(app,0.3);
        for candidate in [sample%2==0,sample%2!=0]{
            let(st,hit)=timed(app,&f,&empty,true,candidate,false,&mut empty_samples,sample>=6);
            assert!(!hit);assert_eq!(st.shadow_sections,0);assert!(app.gfx.as_ref().unwrap().mob_face_capture.shadow_bundle.entry.is_none());
        }
        app.recycle_entity_frame(f.vertices);
    }
    guard&=empty_samples.report("empty-no-live-buffer",false);
    let f=scene(app,0.3);let st=draw(app,&f,true,true,&empty,false);
    let img=std::mem::take(&mut app.gfx.as_mut().unwrap().mob_face_capture.pixels);let depth=depth_words(app.gfx.as_ref().unwrap());
    assert_eq!(stat_key(st),stat_key(draw(app,&f,true,true,&empty,true)));assert_eq!(img,app.gfx.as_ref().unwrap().mob_face_capture.pixels);
    assert_eq!(depth,depth_words(app.gfx.as_ref().unwrap()));app.recycle_entity_frame(f.vertices);
    crate::diag::info(&format!("SHADOW_BUNDLE_COMPLETE dense_gate={dense} regression_guard={guard} miss_guard={miss_guard} redraws={redraws} default_off=1 no_fps_claim=1"));
    Ok(())
}
