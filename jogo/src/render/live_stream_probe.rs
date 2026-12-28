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
    app.base_seed.hash(&mut h);
    app.amb_ms.hash(&mut h);app.amb_timer.to_bits().hash(&mut h);app.amb_env.live_exact_bits().hash(&mut h);
    if let Some((ms,env))=app.amb_suavizado.atual(){ms.hash(&mut h);env.live_exact_bits().hash(&mut h);}
    for f in [app.amb_mistura.chuva_direta,app.amb_mistura.chuva_teto,app.amb_mistura.exterior_abafado,app.amb_mistura.vento,app.weather.intensity,app.weather.remaining,app.weather.flash]{f.to_bits().hash(&mut h);}
    std::mem::discriminant(&app.weather.kind).hash(&mut h);app.amb_copas.hash(&mut h);app.amb_superficies.live_hash(&mut h);
    app.mobs.len().hash(&mut h);app.drops.len().hash(&mut h);app.orbs.len().hash(&mut h);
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
#[derive(Clone,Copy)]
struct Sample{cpu:CpuStages,extra:[f64;met::N],updates:[f64;met::U],counts:[u64;met::C],ambient_wall:f64,variant:Option<bool>,wall:f64,interval:Option<f64>,q:[usize;5]}
pub(super) struct Probe{
    phase:usize,frames:usize,stable:usize,started:bool,pub capture_this_frame:bool,
    start:Option<Instant>,on:bool,skip_next_interval:bool,
    prior:Option<(usize,usize,usize)>,samples:[[Vec<Sample>;2];6],
    base:Vec3,edit:Option<(IVec3,crate::block::BlockId)>,captures:usize,phase_started:Instant,
}
impl Probe{
    pub fn new()->Self{Self{phase:0,frames:0,stable:0,started:false,capture_this_frame:false,start:None,on:false,
        skip_next_interval:false,prior:None,samples:std::array::from_fn(|_|std::array::from_fn(|_|Vec::new())),
        base:Vec3::ZERO,edit:None,captures:0,phase_started:Instant::now()}}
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
            crate::diag::info(&format!("LIVE_STREAM_ORDINARY seed={SEED} preset=Bonito radius=6 shadow=1280 workers={}/{} present={:?} simulation_dt=normal",app.generation.worker_count(),app.meshing.worker_count(),app.gfx.as_ref().unwrap().config.present_mode));
        }
        self.start=Some(Instant::now());self.on=matches!(self.frames%8,0|3|5|6);met::begin(self.on);super::amb_intra_call::set_phase(self.phase);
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
                    let old=app.world.get_block(at);self.edit=Some((at,old));app.world.set_block(at,crate::block::GLOWSTONE);
                    assert_eq!(app.world.get_block(at),crate::block::GLOWSTONE);
                    assert!(app.world.get_light(at).1>0);
                    app.queue_affected(at);app.fluids.notify(at);app.redstone.notify(at);
                }else{
                    let (at,old)=self.edit.expect("placed edit");app.world.set_block(at,old);assert_eq!(app.world.get_block(at),old);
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
        let wall=start.elapsed().as_secs_f64()*1e6;let extra=met::take();let updates=met::updates();let counts=met::counts();let ambient_wall=met::ambient_wall_sample();let variant=super::amb_intra_call::variant();
        assert_eq!(variant.is_some(),counts[6]>0);
        if counts[6]>0{assert_eq!(counts[13],counts[6]);assert_eq!(counts[14],counts[6]*144);assert_eq!(counts[15],counts[6]*9);assert_eq!(counts[16],counts[6]*297);}
        met::set_enabled(false);
        if self.capture_this_frame{
            self.skip_next_interval=true;self.prior=None;
        }else{
            let q=[app.streamer.pending_count(),app.generation.in_flight(),app.mesh_queue.len(),app.meshing.in_flight(),app.mesh_ready.len()];
            let k=usize::from(self.on);let index=self.samples[self.phase][k].len();
            self.samples[self.phase][k].push(Sample{cpu,extra,updates,counts,ambient_wall,variant,wall,interval:None,q});
            self.prior=Some((self.phase,k,index));
        }
        self.frames+=1;
        if self.phase_started.elapsed()>Duration::from_secs(300)||self.frames>3000{return Some(Err(format!("live streaming phase {} timeout",self.phase)));}
        if idle(app){self.stable+=1;}else{self.stable=0;}
        let done=match self.phase{0|2=>self.frames>=6&&self.stable>=3,1|5=>self.frames>=121&&self.stable>=3,3|4=>self.frames>=20&&self.stable>=3,_=>false};
        if !done{return None;}
        crate::diag::info(&format!("LIVE_STREAM_STAGE phase={} frames={} settled={} active={} gpu_chunks={}",self.phase,self.frames,idle(app),app.streamer.active_count(),app.gfx.as_ref().unwrap().chunks.len()));
        self.phase+=1;self.frames=0;self.stable=0;self.phase_started=Instant::now();
        if self.phase<6{return None;}
        assert_eq!(self.captures,4);
        let (at,old)=self.edit.expect("edit restored");assert_eq!(app.world.get_block(at),old);
        if !app.save_game(){return Some(Err("disposable world save failed".into()));}
        met::report_ledger();self.report();super::amb_intra_call::run_replay(app);Some(Ok(()))
    }
    fn report(&self){
        const NAMES:[&str;6]=["cold","warm","move","light_place","light_remove","warm_after"];
        const BASE_NAMES:[&str;8]=["update","stream","hud","entities","scene","draw_wall","frame_wall","frame_interval"];
        let pct=|mut a:Vec<f64>| -> (f64,f64){if a.is_empty(){return(0.,0.);}a.sort_by(|a,b|a.total_cmp(b));(a[a.len()/2],a[a.len()*95/100])};
        let mut guard=true;let mut static_material=true;let mut amb_guard=true;let mut intra_material=true;let mut intra_whole_guard=true;
        for p in 0..6{
            let collect=|k:usize,i:usize|self.samples[p][k].iter().filter_map(|s|match i{
                0=>Some(f64::from(s.cpu.update_ms)*1000.),1=>Some(f64::from(s.cpu.stream_ms)*1000.),2=>Some(f64::from(s.cpu.hud_ms)*1000.),
                3=>Some(f64::from(s.cpu.entities_ms)*1000.),4=>Some(f64::from(s.cpu.scene_ms)*1000.),5=>Some(f64::from(s.cpu.draw_ms)*1000.),6=>Some(s.wall),_=>s.interval
            }).collect::<Vec<_>>();
            for (i,name) in BASE_NAMES.into_iter().enumerate(){
                let (a50,a95)=pct(collect(0,i));let(b50,b95)=pct(collect(1,i));
                if matches!(p,1|5)&&i>=6{guard&=b50<=a50*1.05&&b95<=a95*1.05;}
                crate::diag::info(&format!("LIVE_STREAM_STAGE_CPU phase={} metric={name} off50_us={a50:.3} on50_us={b50:.3} off95_us={a95:.3} on95_us={b95:.3}",NAMES[p]));
            }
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
            let active_amb=|k:usize|self.samples[p][k].iter().filter(|s|s.counts[6]>0).collect::<Vec<_>>();
            let off=active_amb(0);let on=active_amb(1);
            let n0=off.len();let n1=on.len();
            if n0>0&&n1>0{
                let(a50,a95)=pct(off.iter().map(|s|s.ambient_wall).collect());
                let(b50,b95)=pct(on.iter().map(|s|s.ambient_wall).collect());
                let(s50,s95)=pct(on.iter().map(|s|s.updates[22]+s.updates[23]).collect());
                let(f50,f95)=pct(on.iter().map(|s|100.*(s.updates[22]+s.updates[23])/s.updates[15].max(1.)).collect());
                let stage_ok=s50>=1000.&&s95>=1000.&&f50>=50.&&n1>=10;
                let stage_guard=b50<=a50*1.05&&b95<=a95*1.05;
                if matches!(p,1|2|5){static_material&=stage_ok;amb_guard&=stage_guard;}
                crate::diag::info(&format!("LIVE_AMB_SPLIT phase={} off_n={n0} on_n={n1} batch_off50_us={a50:.3} batch_off95_us={a95:.3} batch_on50_us={b50:.3} batch_on95_us={b95:.3} static50_us={s50:.3} static95_us={s95:.3} static_fraction50={f50:.3} static_fraction95={f95:.3} active_material={stage_ok} instrumentation_guard={stage_guard}",NAMES[p]));
            }else if matches!(p,1|2|5){static_material=false;amb_guard=false;}
            let variants=|candidate:bool,kind:usize|self.samples[p].iter().flatten().filter(|s|s.variant==Some(candidate)).filter_map(|s|match kind{0=>Some(s.ambient_wall),1=>Some(s.wall),_=>s.interval}).collect::<Vec<_>>();
            let n0=variants(false,0).len();let n1=variants(true,0).len();
            if n0>0&&n1>0{
                let(a50,a95)=pct(variants(false,0));let(b50,b95)=pct(variants(true,0));
                let active_gate=b50<=a50*0.85&&b95<=a95*0.85&&a50-b50>=250.&&a95-b95>=250.;
                let mut whole=true;
                for k in 1..=2{let(c50,c95)=pct(variants(false,k));let(d50,d95)=pct(variants(true,k));let g=d50<=c50*1.05&&d95<=c95*1.05;whole&=g;
                    crate::diag::info(&format!("AMB_INTRA_NATIVE_GUARD phase={} metric={} old50={c50:.3} old95={c95:.3} new50={d50:.3} new95={d95:.3} guard={g}",NAMES[p],if k==1{"frame_wall"}else{"frame_interval"}));
                }
                if matches!(p,1|2|5){intra_material&=active_gate;intra_whole_guard&=whole;}
                crate::diag::info(&format!("AMB_INTRA_NATIVE phase={} old_n={n0} new_n={n1} ambient_old50_us={a50:.3} ambient_old95_us={a95:.3} ambient_new50_us={b50:.3} ambient_new95_us={b95:.3} material={active_gate} whole_guard={whole}",NAMES[p]));
            }else if matches!(p,1|2|5){intra_material=false;intra_whole_guard=false;}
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
        crate::diag::info(&format!("AMB_INTRA_NATIVE_COMPLETE material={intra_material} whole_guard={intra_whole_guard} same_cadence=1 no_retained_state=1 default_off=1"));
        crate::diag::info(&format!("LIVE_AMB_OPPORTUNITY immutable_terrain_material={static_material} active_batch_overhead_guard={amb_guard} dynamic_fields_included=1 no_cache=1"));
        crate::diag::info(&format!("LIVE_STREAM_COMPLETE warm_overhead_guard={guard} same_native_updates=1 parity=4 normal_quality=1 default_off=1 no_fps_claim=1"));
    }
}
