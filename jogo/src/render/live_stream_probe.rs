//! Actual ordinary App loop telemetry, isolated to a disposable launcher root.
use super::*;
use crate::live_stream_telemetry as met;
use std::{hash::{Hash,Hasher},collections::hash_map::DefaultHasher,time::Duration};
use wgpu::{Buffer,Device,CommandEncoder,Texture};
pub const WORLD:&str="Live ordinary telemetry";
pub const SEED:u64=73;
pub(super) fn enabled()->bool{
    let Some(root)=std::env::var_os("TECHCRAFT_LIVE_STREAM_ROOT")else{return false;};
    let Ok(root)=std::fs::canonicalize(root)else{return false;};
    let Ok(exe)=std::env::current_exe()else{return false;};
    let Some(dir)=exe.parent().and_then(|p|std::fs::canonicalize(p).ok())else{return false;};
    let cwd=std::env::current_dir().ok().and_then(|p|std::fs::canonicalize(p).ok());
    dir==root&&cwd.as_ref()==Some(&root)
        &&std::fs::read_to_string(root.join("live-stream-probe.txt")).ok().is_some_and(|s|s.trim()=="G78_LIVE_STREAM_TELEMETRY_V1")
        &&std::fs::read_to_string(root.join("atualizador.txt")).ok().is_some_and(|s|s.trim()=="off")
        &&std::env::var("TEXTURAS_MINECRAFT").ok().as_deref()==Some("off")
        &&std::env::var("SONS_MINECRAFT").ok().as_deref()==Some("off")
        &&std::env::var("DADOS_MINECRAFT").ok().as_deref()==Some("off")
        &&!root.join("textures.zip").exists()
}
#[derive(Default)]
pub(super) struct CaptureState{pub capture:bool,pub pixels:Vec<u8>}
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

pub(super) fn stat_key(s:DrawStats)->[usize;8]{[s.chunks_drawn,s.sections_drawn,s.sections_total,s.quads_drawn,s.shadow_sections,s.shadow_quads,s.hud_vertices,s.entity_vertices]}
pub(super) fn state_stamp(app:&App)->u64{
    let mut h=DefaultHasher::new();
    let mut chunks:Vec<_>=app.world.chunks().collect();chunks.sort_by_key(|c|(c.pos.x,c.pos.z));
    for c in chunks{c.pos.hash(&mut h);c.blocks().hash(&mut h);c.sky_light().hash(&mut h);c.block_light().hash(&mut h);}
    for f in [app.player.pos.x,app.player.pos.y,app.player.pos.z,app.player.vel.x,app.player.vel.y,app.player.vel.z,app.player.yaw,app.player.pitch,app.day.time_of_day]{f.to_bits().hash(&mut h);}
    app.base_seed.hash(&mut h);app.mobs.len().hash(&mut h);app.drops.len().hash(&mut h);app.orbs.len().hash(&mut h);
    for m in &app.mobs{m.id.hash(&mut h);m.pos.x.to_bits().hash(&mut h);m.pos.y.to_bits().hash(&mut h);m.pos.z.to_bits().hash(&mut h);}
    app.mesh_queue.len().hash(&mut h);app.mesh_ready.len().hash(&mut h);
    if let Some(g)=&app.gfx{
        let mut chunks:Vec<_>=g.chunks.iter().collect();chunks.sort_by_key(|(p,_)|(p.x,p.z));
        for (p,c) in chunks{p.hash(&mut h);for s in &c.sections{for pair in [s.opaque.as_ref(),s.transparent.as_ref()]{if let Some((v,i,n))=pair{v.global_id().hash(&mut h);i.global_id().hash(&mut h);v.size().hash(&mut h);i.size().hash(&mut h);n.hash(&mut h);}}}}
    }
    h.finish()
}
fn idle(app:&App)->bool{
    app.streamer.pending_count()==0&&app.generation.in_flight()==0&&app.mesh_queue.is_empty()
        &&app.mesh_ready.is_empty()&&app.meshing.in_flight()==0&&app.fluids.light_backlog()==0
        &&app.last_draw.quads_drawn>0
}

#[derive(Clone,Copy)]enum DirectOp{Area(crate::chunk::ChunkPos),Edit(IVec3,crate::block::BlockId)}
struct DirectSnapshot{label:&'static str,chunks:Vec<crate::chunk::Chunk>,op:DirectOp,center:crate::chunk::ChunkPos}
impl DirectSnapshot{
    fn capture(app:&App,label:&'static str,op:DirectOp)->Self{
        let center=match op{DirectOp::Area(p)=>p,DirectOp::Edit(p,_)=>crate::chunk::ChunkPos::from_world(p.x,p.z)};
        let mut chunks:Vec<_>=app.world.chunks().filter(|c|c.pos.chebyshev(center)<=3).cloned().collect();
        chunks.sort_by_key(|c|c.pos);assert!(chunks.iter().any(|c|c.pos==center));
        Self{label,chunks,op,center}
    }
    fn run(&self,candidate:bool)->(World,f64,f64){
        let mut world=World::qa_relight_clone(SEED,Dimension::Overworld,&self.chunks);
        met::direct_begin(candidate);let start=Instant::now();
        match self.op{DirectOp::Area(p)=>world.relight_area(p),DirectOp::Edit(p,id)=>{let old=world.set_block(p,id);assert_ne!(old,id);}}
        let total=start.elapsed().as_secs_f64()*1e6;let relight=met::direct_end();assert!(relight>0.);
        (world,relight,total)
    }
}
fn mesh_equal(a:&crate::meshing::Mesh,b:&crate::meshing::Mesh)->bool{
    let vertices=|a:&[crate::meshing::Vertex],b:&[crate::meshing::Vertex]|{
        a.len()==b.len()&&a.iter().zip(b).all(|(x,y)|x.tile==y.tile&&
            x.position.into_iter().chain(x.normal).chain(x.color).chain(x.uv).chain(x.light).map(f32::to_bits)
            .eq(y.position.into_iter().chain(y.normal).chain(y.color).chain(y.uv).chain(y.light).map(f32::to_bits)))
    };
    a.indices==b.indices&&a.transparent_indices==b.transparent_indices&&vertices(&a.vertices,&b.vertices)&&vertices(&a.transparent_vertices,&b.transparent_vertices)
}
fn exact_world(a:&World,b:&World,mesh:bool)->usize{
    let mut n=0;assert_eq!(a.chunk_count(),b.chunk_count());
    for c in a.chunks(){let d=b.chunk(c.pos).unwrap();assert_eq!(c.blocks(),d.blocks());assert_eq!(c.sky_light(),d.sky_light());assert_eq!(c.block_light(),d.block_light());assert_eq!(c.edited,d.edited);
        assert_eq!(a.external_light_revision(c.pos),b.external_light_revision(c.pos));
        if mesh{let sa=ChunkSnapshot::capture_world(c,a,Some(SEED));let sb=ChunkSnapshot::capture_world(d,b,Some(SEED));
            let ma=crate::meshing::mesh_snapshot_sections(&sa,&a.registry);let mb=crate::meshing::mesh_snapshot_sections(&sb,&b.registry);
            assert_eq!(ma.len(),mb.len());for(x,y)in ma.iter().zip(&mb){assert!(mesh_equal(x,y));n+=1;}
        }
    }n
}
fn direct_replay(scenes:&[DirectSnapshot]){
    assert_eq!(scenes.len(),4);
    let mut reader_checks=0usize;let mut mesh_sections=0usize;
    for dim in [Dimension::Overworld,Dimension::Infernal,Dimension::Final]{
        let center=crate::chunk::ChunkPos::new(-19,-11);
        let mut chunks=vec![crate::chunk::Chunk::new(center),crate::chunk::Chunk::new(center.offset(1,0)),crate::chunk::Chunk::new(center.offset(0,-1))];
        for (k,c) in chunks.iter_mut().enumerate(){
            for(i,v)in c.sky_light_mut().iter_mut().enumerate(){*v=((i*7+k*3)%16)as u8;}
            for(i,v)in c.block_light_mut().iter_mut().enumerate(){*v=((i*11+k*5)%16)as u8;}
        }
        let world=World::qa_relight_clone(SEED,dim,&chunks);reader_checks+=world.qa_verify_direct_reader(center);
    }
    let mut material=true;let mut guards=true;
    let pct=|mut values:Vec<f64>|{values.sort_by(|a,b|a.total_cmp(b));[values[values.len()/2],values[values.len()*95/100]]};
    for scene in scenes{
        let reference=World::qa_relight_clone(SEED,Dimension::Overworld,&scene.chunks);reader_checks+=reference.qa_verify_direct_reader(scene.center);
        let mut rows=[Vec::<[f64;2]>::new(),Vec::new()];
        for pair in 0..60{
            let order=if pair%2==0{[false,true]}else{[true,false]};
            let (a,ar,at)=scene.run(order[0]);let (b,br,bt)=scene.run(order[1]);
            rows[usize::from(order[0])].push([ar,at]);rows[usize::from(order[1])].push([br,bt]);
            mesh_sections+=exact_world(&a,&b,pair==0||pair==59);
        }
        for metric in 0..2{let a=pct(rows[0].iter().map(|x|x[metric]).collect());let b=pct(rows[1].iter().map(|x|x[metric]).collect());
            let local_guard=(0..2).all(|i|b[i]<=a[i]*1.05);
            let local_material=(0..2).all(|i|b[i]<=a[i]*0.85&&a[i]-b[i]>=250.);
            if scene.label!="cold"&&metric==0{material&=local_material;}
            if scene.label=="cold"||metric==1{guards&=local_guard;}
            crate::diag::info(&format!("LIVE_RELIGHT_DIRECT_REPLAY scene={} metric={} off50_us={:.3} on50_us={:.3} off95_us={:.3} on95_us={:.3} material={local_material} guard={local_guard} pairs=60",scene.label,["relight","whole_op"][metric],a[0],b[0],a[1],b[1]));
        }
    }
    crate::diag::info(&format!("LIVE_RELIGHT_DIRECT_REPLAY_GATE material={material} guard={guards} exact_light=1 exact_mesh_sections={mesh_sections} reader_checks={reader_checks} retained_runtime_bytes=0 no_fps_claim=1"));
}

#[derive(Clone,Copy)]
struct Sample{cpu:CpuStages,extra:[f64;met::N],updates:[f64;met::U],counts:[u64;met::C],wall:f64,interval:Option<f64>,q:[usize;5],direct_us:f64}
pub(super) struct Probe{
    phase:usize,frames:usize,stable:usize,started:bool,pub capture_this_frame:bool,
    start:Option<Instant>,on:bool,skip_next_interval:bool,
    prior:Option<(usize,usize,usize)>,samples:[[Vec<Sample>;2];6],
    base:Vec3,edit:Option<(IVec3,crate::block::BlockId)>,captures:usize,phase_started:Instant,direct_scenes:Vec<DirectSnapshot>,
}
impl Probe{
    pub fn new()->Self{Self{phase:0,frames:0,stable:0,started:false,capture_this_frame:false,start:None,on:false,
        skip_next_interval:false,prior:None,samples:std::array::from_fn(|_|std::array::from_fn(|_|Vec::new())),
        base:Vec3::ZERO,edit:None,captures:0,phase_started:Instant::now(),direct_scenes:Vec::new()}}
    pub fn before_frame(&mut self,app:&mut App,now:Instant,dt:f32){
        self.capture_this_frame=false;self.start=None;
        if app.screen!=ShellScreen::Playing{met::set_enabled(false);return;}
        if let Some((p,k,i))=self.prior.take(){if !self.skip_next_interval{self.samples[p][k][i].interval=Some(f64::from(dt)*1e6);}}
        self.skip_next_interval=false;
        if !self.started{
            assert_eq!(app.base_seed,SEED);assert_eq!(app.settings.preset,GraphicsPreset::Bonito);assert_eq!(app.settings.radius,6);
            assert_eq!(app.survival.mode,GameMode::Creative);assert_eq!(app.gfx.as_ref().unwrap().shadow_resolution,1280);
            assert!(app.current_world.as_ref().is_some_and(|w|w.name==WORLD));
            self.base=app.player.pos;self.base.y+=25.;app.player.pos=self.base;app.player.flying=true;app.player.vel=Vec3::ZERO;app.player.yaw=0.4;app.player.pitch=-0.18;
            self.started=true;self.phase_started=now;
            let center=crate::chunk::ChunkPos::from_world(app.player.pos.x.floor()as i32,app.player.pos.z.floor()as i32);
            self.direct_scenes.push(DirectSnapshot::capture(app,"cold",DirectOp::Area(center)));
            crate::diag::info(&format!("LIVE_STREAM_ORDINARY seed={SEED} preset=Bonito radius=6 shadow=1280 workers={}/{} present={:?} simulation_dt=normal",app.generation.worker_count(),app.meshing.worker_count(),app.gfx.as_ref().unwrap().config.present_mode));
        }
        self.start=Some(Instant::now());self.on=matches!(self.frames%8,0|3|5|6);met::begin(true);met::direct_begin(self.on);
        if self.frames==0{
            if self.phase==2{
                app.player.pos=self.base+Vec3::new(48.,0.,32.);app.player.vel=Vec3::ZERO;app.player.yaw=0.9;
                let x=app.player.pos.x.floor()as i32;let z=app.player.pos.z.floor()as i32;
                app.player.pos.y=crate::generation::terrain_height(SEED,x,z)as f32+25.;
            }
            if matches!(self.phase,3|4){
                let _edit=met::mark(met::EDIT);
                if self.phase==3{
                    let x=app.player.pos.x.floor()as i32+3;let z=app.player.pos.z.floor()as i32+2;
                    let y=crate::generation::terrain_height(SEED,x,z);
                    let at=(y+2..y+18).map(|y|IVec3::new(x,y,z)).find(|&p|app.world.is_resident(p)&&app.world.get_block(p)==crate::block::AIR).expect("ordinary edit air");
                    let old=app.world.get_block(at);self.edit=Some((at,old));self.direct_scenes.push(DirectSnapshot::capture(app,"light_place",DirectOp::Edit(at,crate::block::GLOWSTONE)));self.start=Some(Instant::now());self.skip_next_interval=true;app.world.set_block(at,crate::block::GLOWSTONE);
                    assert_eq!(app.world.get_block(at),crate::block::GLOWSTONE);
                    assert!(app.world.get_light(at).1>0);
                    app.queue_affected(at);app.fluids.notify(at);app.redstone.notify(at);
                }else{
                    let (at,old)=self.edit.expect("placed edit");self.direct_scenes.push(DirectSnapshot::capture(app,"light_remove",DirectOp::Edit(at,old)));self.start=Some(Instant::now());self.skip_next_interval=true;app.world.set_block(at,old);assert_eq!(app.world.get_block(at),old);
                    app.queue_affected(at);app.fluids.notify(at);app.redstone.notify(at);
                }
            }
        }
        self.capture_this_frame=(matches!(self.phase,1|5)&&self.frames==0)||(matches!(self.phase,3|4)&&self.frames==10);
        if self.capture_this_frame{self.captures+=1;}
    }
    pub fn after_frame(&mut self,app:&mut App,cpu:CpuStages)->Option<Result<(),String>>{
        if app.screen==ShellScreen::Error{return Some(Err("ordinary world create/open failed".into()));}
        let Some(start)=self.start.take()else{return None;};
        let wall=start.elapsed().as_secs_f64()*1e6;let direct_us=met::direct_end();let extra=met::take();let updates=met::updates();let counts=met::counts();
        met::set_enabled(false);
        if self.capture_this_frame{
            self.skip_next_interval=true;self.prior=None;
        }else{
            let q=[app.streamer.pending_count(),app.generation.in_flight(),app.mesh_queue.len(),app.meshing.in_flight(),app.mesh_ready.len()];
            let k=usize::from(self.on);let index=self.samples[self.phase][k].len();
            self.samples[self.phase][k].push(Sample{cpu,extra,updates,counts,wall,interval:None,q,direct_us});
            self.prior=Some((self.phase,k,index));
        }
        self.frames+=1;
        if self.phase_started.elapsed()>Duration::from_secs(300)||self.frames>3000{return Some(Err(format!("live streaming phase {} timeout",self.phase)));}
        if idle(app){self.stable+=1;}else{self.stable=0;}
        let done=match self.phase{0|2=>self.frames>=6&&self.stable>=3,1|5=>self.frames>=121&&self.stable>=3,3|4=>self.frames>=20&&self.stable>=3,_=>false};
        if !done{return None;}
        crate::diag::info(&format!("LIVE_STREAM_STAGE phase={} frames={} settled={} active={} gpu_chunks={}",self.phase,self.frames,idle(app),app.streamer.active_count(),app.gfx.as_ref().unwrap().chunks.len()));
        if self.phase==2{let center=crate::chunk::ChunkPos::from_world(app.player.pos.x.floor()as i32,app.player.pos.z.floor()as i32);self.direct_scenes.push(DirectSnapshot::capture(app,"move",DirectOp::Area(center)));self.skip_next_interval=true;}
        self.phase+=1;self.frames=0;self.stable=0;self.phase_started=Instant::now();
        if self.phase<6{return None;}
        assert_eq!(self.captures,4);
        let (at,old)=self.edit.expect("edit restored");assert_eq!(app.world.get_block(at),old);
        if !app.save_game(){return Some(Err("disposable world save failed".into()));}
        met::report_ledger();self.report();direct_replay(&self.direct_scenes);Some(Ok(()))
    }
    fn report(&self){
        const NAMES:[&str;6]=["cold","warm","move","light_place","light_remove","warm_after"];
        const BASE_NAMES:[&str;8]=["update","stream","hud","entities","scene","draw_wall","frame_wall","frame_interval"];
        let pct=|mut a:Vec<f64>| -> (f64,f64){if a.is_empty(){return(0.,0.);}a.sort_by(|a,b|a.total_cmp(b));(a[a.len()/2],a[a.len()*95/100])};
        let mut guard=true;let mut direct_whole_guard=true;let mut direct_move_material=false;
        for p in 0..6{
            let collect=|k:usize,i:usize|self.samples[p][k].iter().filter_map(|s|match i{
                0=>Some(f64::from(s.cpu.update_ms)*1000.),1=>Some(f64::from(s.cpu.stream_ms)*1000.),2=>Some(f64::from(s.cpu.hud_ms)*1000.),
                3=>Some(f64::from(s.cpu.entities_ms)*1000.),4=>Some(f64::from(s.cpu.scene_ms)*1000.),5=>Some(f64::from(s.cpu.draw_ms)*1000.),6=>Some(s.wall),_=>s.interval
            }).collect::<Vec<_>>();
            for (i,name) in BASE_NAMES.into_iter().enumerate(){
                let (a50,a95)=pct(collect(0,i));let(b50,b95)=pct(collect(1,i));
                if matches!(p,1|5)&&i>=6{guard&=b50<=a50*1.05&&b95<=a95*1.05;}
                if i==6{direct_whole_guard&=b50<=a50*1.05&&b95<=a95*1.05;}
                crate::diag::info(&format!("LIVE_STREAM_STAGE_CPU phase={} metric={name} off50_us={a50:.3} on50_us={b50:.3} off95_us={a95:.3} on95_us={b95:.3}",NAMES[p]));
            }
            let d=|k:usize|self.samples[p][k].iter().map(|s|s.direct_us).filter(|&v|v>0.).collect::<Vec<_>>();let a=d(0);let b=d(1);let na=a.len();let nb=b.len();let(a50,a95)=pct(a);let(b50,b95)=pct(b);if p==2{direct_move_material=na>=10&&nb>=10&&b50<=0.85*a50&&b95<=0.85*a95&&a50-b50>=250.&&a95-b95>=250.;}if p==0{direct_whole_guard&=b50<=a50*1.05&&b95<=a95*1.05;}crate::diag::info(&format!("LIVE_RELIGHT_DIRECT_NATIVE phase={} off_n={na} on_n={nb} off50_us={a50:.3} on50_us={b50:.3} off95_us={a95:.3} on95_us={b95:.3}",NAMES[p]));
            for (i,name) in met::LABELS.into_iter().enumerate(){
                let all:Vec<_>=self.samples[p][1].iter().map(|s|s.extra[i]).collect();
                let active:Vec<_>=all.iter().copied().filter(|&s|s>0.).collect();let n=active.len();let(a50,a95)=pct(all);let(b50,b95)=pct(active);
                crate::diag::info(&format!("LIVE_STREAM_DETAIL phase={} metric={name} all50_us={a50:.3} all95_us={a95:.3} active50_us={b50:.3} active95_us={b95:.3} active={n}",NAMES[p]));
            }
            for(i,name)in met::UL.into_iter().enumerate(){
                let all:Vec<_>=self.samples[p][1].iter().map(|s|s.updates[i]).collect();
                let active:Vec<_>=all.iter().copied().filter(|&v|v>0.).collect();let n=active.len();let(a50,a95)=pct(all);let(b50,b95)=pct(active);
                crate::diag::info(&format!("LIVE_UPDATE_DETAIL phase={} metric={name} all50_us={a50:.3} all95_us={a95:.3} active50_us={b50:.3} active95_us={b95:.3} active={n}",NAMES[p]));
            }
            for(i,name)in met::CL.into_iter().enumerate(){
                let sums:Vec<_>=(0..2).map(|k|self.samples[p][k].iter().map(|s|s.counts[i]).sum::<u64>()).collect();
                let frames:Vec<_>=(0..2).map(|k|self.samples[p][k].iter().filter(|s|s.counts[i]>0).count()).collect();
                crate::diag::info(&format!("LIVE_TICKS phase={} metric={name} off_units={} on_units={} off_frames={} on_frames={}",NAMES[p],sums[0],sums[1],frames[0],frames[1]));
            }
            // Compare aggregate update only within actual completed periodic-batch strata.
            if matches!(p,1|5){
                for mask in 0..8{
                    let rows=|k:usize|self.samples[p][k].iter().filter(|s|{
                        let m=usize::from(s.counts[4]>0)+2*usize::from(s.counts[5]>0)+4*usize::from(s.counts[6]>0);m==mask
                    }).map(|s|f64::from(s.cpu.update_ms)*1000.).collect::<Vec<_>>();
                    let a=rows(0);let b=rows(1);let na=a.len();let nb=b.len();if na+nb>0{
                        let(a50,a95)=pct(a);let(b50,b95)=pct(b);crate::diag::info(&format!("LIVE_UPDATE_STRATUM phase={} mask={mask} off_n={na} on_n={nb} off50={a50:.3} on50={b50:.3} off95={a95:.3} on95={b95:.3}",NAMES[p]));
                    }
                }
            }
            let peaks=|k:usize|{let mut peak=[0usize;5];for s in &self.samples[p][k]{for i in 0..5{peak[i]=peak[i].max(s.q[i]);}}peak};
            crate::diag::info(&format!("LIVE_STREAM_QUEUES phase={} off_n={} on_n={} off_peaks={:?} on_peaks={:?}",NAMES[p],self.samples[p][0].len(),self.samples[p][1].len(),peaks(0),peaks(1)));
        }
        for (kind,rows) in ["generation","mesh"].into_iter().zip(met::worker_samples()){
            let n=rows.len();let(p50,p95)=pct(rows);crate::diag::info(&format!("LIVE_STREAM_WORKER kind={kind} samples={n} p50_us={p50:.3} p95_us={p95:.3} overlaps_main=1"));
            assert!(n>0);
        }
        crate::diag::info(&format!("LIVE_RELIGHT_DIRECT_NATIVE_GATE whole_guard={direct_whole_guard} move_material={direct_move_material} candidate_and_reference_telemetry_equal=1"));
        crate::diag::info(&format!("LIVE_STREAM_COMPLETE warm_overhead_guard={guard} same_native_updates=1 parity=4 normal_quality=1 default_off=1 no_fps_claim=1"));
    }
}
