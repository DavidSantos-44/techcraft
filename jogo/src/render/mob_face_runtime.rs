//! Disposable actual-App render probe. No persistent world/session, no normal switch.
use super::*;
use crate::horse::{HorseArmor,HorseRecord};
use std::path::Path;
use wgpu::{Buffer,Device,CommandEncoder,Texture};

type Key=(wgpu::Id<wgpu::Buffer>,wgpu::Id<wgpu::Buffer>,u32);
#[derive(Default)]
pub(super) struct CaptureState {pub capture:bool,pub pixels:Vec<u8>,pub measure:bool,pub phases:[f64;19],pub trace_casters:bool,pub observed_casters:Vec<Key>,pub observed_opaque:Vec<Key>,pub observed_transparent:Vec<Key>}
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
    let mut upload_us=0.;let mut bytes=0usize;
    for &cp in &ps{
        let c=app.world.chunk(cp).unwrap();
        let snapshot=ChunkSnapshot::capture_world(c,&app.world,Some(73));
        let m=crate::meshing::mesh_snapshot_sections(&snapshot,&app.world.registry);
        bytes+=verified_mesh_bytes(&m);
        let t=Instant::now();gfx.upload_chunk(cp,&m,crate::occlusion::chunk_connectivity(c,&app.world.registry));upload_us+=t.elapsed().as_secs_f64()*1e6;
    }
    assert_eq!(bytes as u64,live(gfx).iter().map(|n|n.v+n.i).sum::<u64>());
    crate::diag::info(&format!("ARENA_INITIAL_UPLOAD actual_bytes={bytes} upload_wall_us={upload_us:.3} chunks={}",ps.len()));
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
fn verified_mesh_bytes(mesh:&[Mesh])->usize{
    let stride=std::mem::size_of::<GpuVertex>();
    mesh.iter().map(|m|{
        assert!(m.indices.iter().all(|&i|(i as usize)<m.vertices.len()));
        assert!(m.transparent_indices.iter().all(|&i|(i as usize)<m.transparent_vertices.len()));
        (if m.indices.is_empty(){0}else{m.vertices.len()*stride+m.indices.len()*4})+
        (if m.transparent_indices.is_empty(){0}else{m.transparent_vertices.len()*stride+m.transparent_indices.len()*4})
    }).sum()
}
fn changed_chunk(app:&mut App,at:IVec3,block:crate::block::BlockId)->(f64,usize){
    app.world.set_block(at,block);let cp=ChunkPos::from_world(at.x,at.z);
    app.world.relight_positions(&[cp]);let c=app.world.chunk(cp).unwrap();
    let m=crate::meshing::mesh_snapshot_sections(&ChunkSnapshot::capture_world(c,&app.world,Some(app.base_seed)),&app.world.registry);
    let bytes=verified_mesh_bytes(&m);let con=crate::occlusion::chunk_connectivity(c,&app.world.registry);
    let g=app.gfx.as_mut().unwrap();let version=g.chunk_version;let t=Instant::now();g.upload_chunk(cp,&m,con);let us=t.elapsed().as_secs_f64()*1e6;
    assert_eq!(g.chunk_version,version.wrapping_add(1));(us,bytes)
}
#[derive(Clone,Copy)]
struct Need{key:Key,v:u64,i:u64}
fn live(g:&Gfx)->Vec<Need>{
    let mut ordered:Vec<_>=g.chunks.iter().collect();ordered.sort_by_key(|(cp,_)|(cp.x,cp.z));
    let stride=std::mem::size_of::<GpuVertex>()as u64;
    ordered.into_iter().flat_map(|(_,c)|c.sections.iter()).flat_map(|s|[s.opaque.as_ref(),s.transparent.as_ref()])
        .flatten().map(|p|{
            let v=p.0.size();let i=p.1.size();assert!(v>0&&v%stride==0&&i==u64::from(p.2)*4);
            Need{key:(p.0.global_id(),p.1.global_id(),p.2),v,i}
        }).collect()
}
#[derive(Clone,Copy)]
struct Allocation{page:usize,v:u64,i:u64,nv:u64,ni:u64}
struct Page{v:Vec<(u64,u64)>,i:Vec<(u64,u64)>,count:usize}
impl Page{
    fn new(v:u64,i:u64)->Self{Self{v:vec![(0,v)],i:vec![(0,i)],count:0}}
    fn fit(&self,v:u64,i:u64)->bool{self.v.iter().any(|&(_,n)|n>=v)&&self.i.iter().any(|&(_,n)|n>=i)}
    fn take(span:&mut Vec<(u64,u64)>,n:u64)->u64{
        let idx=span.iter().position(|&(_,len)|len>=n).unwrap();let(off,len)=span[idx];
        if len==n{span.remove(idx);}else{span[idx]=(off+n,len-n);}off
    }
    fn give(span:&mut Vec<(u64,u64)>,off:u64,len:u64){
        span.push((off,len));span.sort_unstable_by_key(|x|x.0);
        let mut j=0;
        while j+1<span.len(){let (a,n)=span[j];let(b,m)=span[j+1];assert!(a+n<=b);
            if a+n==b{span[j]=(a,n+m);span.remove(j+1);}else{j+=1;}}
    }
}
struct Arena{
    vc:u64,ic:u64,pages:Vec<Option<Page>>,alloc:HashMap<Key,Allocation>,retired:Vec<(usize,Allocation)>,
    max_pages:usize,max_waste:f64,max_retired:u64,alloc_times:Vec<f64>,initial_alloc_us:f64,upload_bytes:u64,
    changes:usize,retire_count:usize,bind_reductions:[[Vec<f64>;3];3],overhead:[Vec<f64>;3],failed:bool,
}
impl Arena{
    fn new(mib:u64)->Self{
        let stride=std::mem::size_of::<GpuVertex>()as u64;
        let vc=(mib<<20)/stride*stride;let ic=(mib<<20)/8;
        Self{vc,ic,pages:Vec::new(),alloc:HashMap::new(),retired:Vec::new(),max_pages:0,max_waste:0.,
            max_retired:0,alloc_times:Vec::new(),initial_alloc_us:0.,upload_bytes:0,changes:0,retire_count:0,
            bind_reductions:std::array::from_fn(|_|std::array::from_fn(|_|Vec::new())),overhead:std::array::from_fn(|_|Vec::new()),failed:false}
    }
    fn allocate(&mut self,n:Need)->Option<Allocation>{
        if n.v>self.vc||n.i>self.ic{return None;}
        let p=self.pages.iter().position(|p|p.as_ref().is_some_and(|p|p.fit(n.v,n.i))).or_else(||self.pages.iter().position(Option::is_none)).unwrap_or(self.pages.len());
        if p>=128{return None;}
        if p==self.pages.len(){self.pages.push(None);}
        let page=self.pages[p].get_or_insert_with(||Page::new(self.vc,self.ic));
        let v=Page::take(&mut page.v,n.v);let i=Page::take(&mut page.i,n.i);page.count+=1;
        let a=Allocation{page:p,v,i,nv:n.v,ni:n.i};
        let stride=std::mem::size_of::<GpuVertex>()as u64;
        assert_eq!(v%stride,0);assert_eq!(i%4,0);
        assert!(v+n.v<=self.vc&&i+n.i<=self.ic);
        // Checked local-to-page translation. Actual source indices independently
        // validated below their local vertex count before original upload.
        let _base=i32::try_from(v/stride).unwrap();let _last_vertex=i32::try_from((v+n.v)/stride).unwrap();
        let first=u32::try_from(i/4).unwrap();assert_eq!(u32::try_from((i+n.i)/4).unwrap()-first,n.key.2);
        Some(a)
    }
    fn reconcile(&mut self,frame:usize,live:&[Need],version_changed:bool)->u64{
        if self.failed{return 0;}
        let start=Instant::now();let mut uploaded=0;
        // A 3-frame deferred lifetime is only a simulated retirement policy.
        // Actual candidate must use queue completion/fences, not time alone.
        let mut j=0;
        while j<self.retired.len(){
            if self.retired[j].0<=frame{
                let (_,a)=self.retired.swap_remove(j);let p=self.pages[a.page].as_mut().unwrap();
                Page::give(&mut p.v,a.v,a.nv);Page::give(&mut p.i,a.i,a.ni);p.count-=1;
                if p.count==0{self.pages[a.page]=None;} 
            }else{j+=1;}
        }
        if version_changed{
            let live_ids:HashSet<_>=live.iter().map(|n|n.key).collect();
            let dead:Vec<_>=self.alloc.keys().filter(|k|!live_ids.contains(*k)).copied().collect();
            for k in dead{let a=self.alloc.remove(&k).unwrap();self.retired.push((frame+3,a));self.retire_count+=1;}
            for &n in live{if !self.alloc.contains_key(&n.key){
                let Some(a)=self.allocate(n)else{self.failed=true;return 0;};
                self.alloc.insert(n.key,a);uploaded+=n.v+n.i;
            }}
            assert_eq!(self.alloc.len(),live.len());
            self.changes+=1;let us=start.elapsed().as_secs_f64()*1e6;if frame==0{self.initial_alloc_us=us;}else{self.alloc_times.push(us);}
        }
        self.upload_bytes+=uploaded;
        let used: u64=self.alloc.values().map(|a|a.nv+a.ni).sum();
        let retired:u64=self.retired.iter().map(|(_,a)|a.nv+a.ni).sum();
        let count=self.pages.iter().filter(|p|p.is_some()).count();
        self.max_pages=self.max_pages.max(count);self.max_retired=self.max_retired.max(retired);
        if used>0{self.max_waste=self.max_waste.max(100.*((count as u64*(self.vc+self.ic)-used)as f64/used as f64));}
        uploaded
    }
    fn trace(&mut self,vectors:[&[Key];3],warm:bool,group:usize){
        if self.failed{return;}
        let mut switches=[0usize;3];
        let mut base_time=0.;let mut arena_time=0.;
        for repeat in 0..10{
            for candidate in [repeat%2==0,repeat%2!=0]{
                let t=Instant::now();
                for (track,keys) in vectors.iter().enumerate(){
                    let mut previous=None;let mut count=0;
                    for k in keys.iter(){
                        if candidate{
                            let a=&self.alloc[k];
                            let base=i32::try_from(a.v/(std::mem::size_of::<GpuVertex>()as u64)).unwrap();
                            let first=u32::try_from(a.i/4).unwrap();let last=first.checked_add(k.2).unwrap();
                            if previous!=Some(a.page){count+=1;previous=Some(a.page);}
                            std::hint::black_box((a.page,base,first..last));
                        }else{std::hint::black_box(k);count+=1;}
                    }
                    if candidate{switches[track]=count;}else{assert_eq!(count,keys.len());}
                }
                let us=t.elapsed().as_secs_f64()*1e6;if candidate{arena_time+=us;}else{base_time+=us;}
            }
        }
        if warm{
            for (track,keys) in vectors.iter().enumerate(){
                if !keys.is_empty(){self.bind_reductions[group][track].push(100.*(1.-switches[track]as f64/keys.len()as f64));}
            }
            self.overhead[group].push((arena_time-base_time)/10.);
        }
    }
    fn report(&mut self,upload50:f64,upload95:f64){
        if self.failed{crate::diag::info(&format!("ARENA_REJECT page_v={} page_i={} oversized_or_bound=1",self.vc,self.ic));return;}
        let mut material=true;let mut max_extra=0f64;
        for (group,scene) in ["ordinary","moving","mixed"].into_iter().enumerate(){
            for (i,name) in ["shadow","opaque","transparent"].into_iter().enumerate(){
                let v=&mut self.bind_reductions[group][i];v.sort_by(|a,b|a.total_cmp(b));
                // Conservative bad-tail reduction is P05, not the best-tail P95.
                let p50=v[v.len()/2];let p05=v[v.len()*5/100];material&=p50>=50.&&p05>=50.;
                crate::diag::info(&format!("ARENA_BINDINGS label={scene} page_v={} track={name} reduction_p50={p50:.3} reduction_p05={p05:.3}",self.vc));
            }
            let (_,over95)=pct(&mut self.overhead[group]);max_extra=max_extra.max(over95);
        }
        material&=max_extra<=75.&&self.max_waste<=15.;
        let (alloc50,alloc95)=pct(&mut self.alloc_times);
        material&=alloc50<=upload50*0.05&&alloc95<=upload95*0.05;
        crate::diag::info(&format!("ARENA_POLICY page_v={} page_i={} max_pages={} max_waste_pct={:.3} max_retired_bytes={} total_bytes_staged={} retire_count={} version_changes={} lookup_extra_p95_us={max_extra:.3} initial_alloc_us={:.3} alloc_p50_us={alloc50:.3} alloc_p95_us={alloc95:.3} material_opportunity={material} no_gpu_arena=1",
            self.vc,self.ic,self.max_pages,self.max_waste,self.max_retired,self.upload_bytes,self.retire_count,self.changes,self.initial_alloc_us));
    }
}
pub(super) fn run(app:&mut App)->Result<(),String>{
    let ps=setup(app)?;assert_eq!(ps.len(),169);
    let active:HashSet<_>=ps.iter().copied().collect();
    let base=app.player.pos;let at=IVec3::new(379,crate::generation::terrain_height(73,379,-231)+1,-231);
    let original=app.world.get_block(at);let different=if original==crate::block::STONE{crate::block::AIR}else{crate::block::STONE};
    let mut arenas=[Arena::new(4),Arena::new(16),Arena::new(64)];
    let mut version=None;let mut upload_us=Vec::new();
    let mut raw_bytes=0;let mut last_bytes=0;let mut live_mid=0;
    for sample in 0..66usize{
        // stationary ordinary, then moving/edit, then mixed entities.
        if sample==0{stage(app,0);app.drops.clear();app.orbs.clear();}
        if sample==44{stage(app,10);}
        if sample>=22{
            app.player.pos=base+Vec3::new((sample%7)as f32*1.3,0.,(sample%11)as f32*0.7);app.player.yaw=(sample%9)as f32*0.65;
            if sample%8==0{let(us,bytes)=changed_chunk(app,at,if (sample/8)%2==0{different}else{original});upload_us.push(us);last_bytes=bytes as u64;}
            if sample==41{let cp=ChunkPos::from_world(at.x,at.z);app.gfx.as_mut().unwrap().remove_chunk(cp);last_bytes=0;}
            if sample==42{let(us,bytes)=changed_chunk(app,at,original);upload_us.push(us);last_bytes=bytes as u64;}
            if sample==55{let settings=app.config.settings();app.gfx.as_mut().unwrap().apply_graphics_settings(settings);}
        }
        let gfx=app.gfx.as_ref().unwrap();let needs=live(gfx);let current=gfx.chunk_version;let changed=version!=Some(current);
        if sample==0{last_bytes=needs.iter().map(|n|n.v+n.i).sum();live_mid=needs.len();}
        if changed{raw_bytes+=last_bytes;}
        for a in &mut arenas{let plan_bytes=a.reconcile(sample,&needs,changed);if !a.failed{assert_eq!(plan_bytes,if changed{last_bytes}else{0});}}
        version=Some(current);
        let conn=gfx.connectivity_map();let visible=visible_sections(app.player.eye(),&conn,&active);
        let mut f=scene(app,0.3+sample as f32*0.01);
        let angle=if sample<22{0.}else{sample as f32*0.035};let sun=Vec3::new(angle.sin()*0.7,0.77,angle.cos()*0.7).normalized();
        f.u.light_mvp=light_space_matrix(app.player.pos,sun,64.,128./1280.);
        f.u.sun_dir=[sun.x,sun.y,sun.z,f.u.sun_dir[3]];
        app.gfx.as_mut().unwrap().mob_face_capture.trace_casters=true;
        let stats=draw(app,&f,false,true,&visible,false);
        let g=app.gfx.as_ref().unwrap();let c=&g.mob_face_capture;
        assert_eq!(c.observed_casters.len(),stats.shadow_sections);assert_eq!(c.observed_opaque.len(),stats.sections_drawn);
        assert_eq!(c.observed_casters.iter().map(|k|(k.2/6)as usize).sum::<usize>(),stats.shadow_quads);
        assert_eq!(c.observed_opaque.iter().chain(c.observed_transparent.iter()).map(|k|(k.2/6)as usize).sum::<usize>(),stats.quads_drawn);
        for a in &mut arenas{a.trace([&c.observed_casters,&c.observed_opaque,&c.observed_transparent],sample>=6,if sample<22{0}else if sample<44{1}else{2});}
        if [0,22,42,65].contains(&sample){
            app.gfx.as_mut().unwrap().mob_face_capture.trace_casters=false;
            let a=draw(app,&f,true,true,&visible,false);let img=std::mem::take(&mut app.gfx.as_mut().unwrap().mob_face_capture.pixels);
            app.gfx.as_mut().unwrap().mob_face_capture.trace_casters=true;
            let b=draw(app,&f,true,true,&visible,false);
            assert_eq!(stat_key(a),stat_key(b));assert_eq!(img,app.gfx.as_ref().unwrap().mob_face_capture.pixels);
            crate::diag::info(&format!("ARENA_TRACE_PARITY frame={sample} rgba=1"));
        }
        app.recycle_entity_frame(f.vertices);
    }
    let (u50,u95)=pct(&mut upload_us);
    for a in &mut arenas{if !a.failed{assert_eq!(a.upload_bytes,raw_bytes);}a.report(u50,u95);}
    crate::diag::info(&format!("ARENA_TRACE_COMPLETE original_staged_bytes={raw_bytes} initial_sections={live_mid} actual_edit_upload_p50_us={u50:.3} actual_edit_upload_p95_us={u95:.3} exact_source_indices=1 no_gpu_arena=1 no_optimization=1"));
    Ok(())
}
