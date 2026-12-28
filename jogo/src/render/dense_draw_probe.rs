//! Dedicated diagnostic sample collector. Frame intervals belong to the
//! previous Redraw; no GPU wait, capture or timing allocation in this path.
use super::*;
use crate::{dense_draw_scope as scope,perf::{CpuStages,DenseDrawCpu}};
use std::fmt::Write;
const WARMUP:usize=180;
const N:usize=600;
// Only the single cold, untimed geometry witness gets a deterministic
// clock. Do not touch App simulation or wall-clock animation in live frames.
thread_local!{static CHECKPOINT_CLOCK:std::cell::Cell<Option<f32>>=const{std::cell::Cell::new(None)};}
pub(super) fn checkpoint_clock()->Option<f32>{CHECKPOINT_CLOCK.with(|c|c.get())}
fn with_checkpoint_clock<R>(action:impl FnOnce()->R)->R{
    assert!(checkpoint_clock().is_none());
    struct Reset;
    impl Drop for Reset{fn drop(&mut self){CHECKPOINT_CLOCK.with(|c|c.set(None));}}
    let _reset=Reset;
    CHECKPOINT_CLOCK.with(|c|c.set(Some(0.)));
    action()
}

#[derive(Clone,Copy,Debug,PartialEq)]
struct Stamp{
    pos:Vec3,yaw:f32,pitch:f32,size:(u32,u32),present:wgpu::PresentMode,
    chunks:usize,sections:usize,quads:usize,weather:WeatherKind,day:f32,slot:usize,
}
#[derive(Clone,Copy,Default)]
struct Sample{frame:f32,cpu:CpuStages,draw:DenseDrawCpu,counts:[usize;6],tick:u64,weather:f32}
pub(super) struct Probe{
    stamp:Option<Stamp>,stable:usize,len:usize,previous:Option<Sample>,
    data:Box<[Sample]>,excluded:usize,surface_excluded:usize,restarts:usize,checkpoint_done:bool,asset_identity:String,
}
impl Probe{
    pub(super) fn new()->Self{
        Self{stamp:None,stable:0,len:0,previous:None,data:vec![Sample::default();N].into_boxed_slice(),excluded:0,surface_excluded:0,restarts:0,checkpoint_done:false,asset_identity:String::new()}
    }
    fn reset(&mut self){if self.stable>0||self.len>0{self.restarts+=1;}self.stable=0;self.len=0;self.stamp=None;self.previous=None;}
    fn add(&mut self,stamp:Stamp,ready:bool,frame:f32,s:Sample)->Option<String>{
        if !ready||!s.draw.presented||!frame.is_finite()||frame<=0.||!s.cpu.total_ms().is_finite()||
            s.draw.ms.iter().any(|v|!v.is_finite()||*v<0.){
            self.excluded+=1;if !s.draw.presented{self.surface_excluded+=1;}
            self.reset();return None;
        }
        if self.stamp!=Some(stamp){self.reset();self.stamp=Some(stamp);}
        let mut old=self.previous.replace(s)?;
        self.stable+=1;
        if self.stable<=WARMUP{return None;}
        old.frame=frame;self.data[self.len]=old;self.len+=1;
        (self.len==N).then(||self.report(stamp))
    }
    /// One untimed ordinary cold checkpoint at the first actual Playing
    /// frame, before update. Uses the actual installed Gfx/atlas and existing
    /// CPU geometry path; this is not a screenshot or a GPU measurement.
    pub(super) fn checkpoint(&mut self,a:&mut App){
        if self.checkpoint_done||a.screen!=ShellScreen::Playing||a.base_seed!=scope::SEED||a.gfx.is_none(){return;}
        let wolves=a.mobs.iter().filter(|m|m.wolf_sitting()&&m.health>0.).count();
        if wolves!=scope::WOLVES{return;}
        self.asset_identity=crate::texpack::global().map(|p|scope::digest(&p.source_path).unwrap_or_else(|_|"local_unverified".into())).unwrap_or_else(||"procedural_fallback".into());
        let size={let g=a.gfx.as_ref().unwrap();(g.config.width,g.config.height)};
        let aspect=size.0 as f32/size.1.max(1)as f32;
        let (v,h,vm,u)=with_checkpoint_clock(||{
            let v=a.entity_vertices_with_view(0.,Vec::new(),None);
            let mut split=false;let h=a.playing_hotbar_hud(aspect,Some(0.),&mut split);
            let (vm,u)=a.viewmodel_vertices(aspect,0.);
            (v,h,vm,u)
        });
        assert!(checkpoint_clock().is_none());
        assert!(!v.is_empty()&&!h.is_empty());
        crate::diag::info(&format!("DENSE_DRAW_COLD_GEOMETRY_OK wolves={wolves} entity_count={} hud_count={} vm_count={} entity_sha={} hud_sha={} vm_sha={} vm_uniform_sha={} visual_time=0 actual_gfx=1 cpu_geometry_not_pixels=1",
            v.len(),h.len(),vm.len(),crate::updater::sha256_hex(bytemuck::cast_slice(&v)),crate::updater::sha256_hex(bytemuck::cast_slice(&h)),
            crate::updater::sha256_hex(bytemuck::cast_slice(&vm)),crate::updater::sha256_hex(bytemuck::bytes_of(&u))));
        self.checkpoint_done=true;
    }
    pub(super) fn frame(&mut self,a:&App,frame:f32,cpu:CpuStages)->Option<String>{
        assert!(checkpoint_clock().is_none(),"untimed proof clock leaked into live sampling");
        let Some(g)=a.gfx.as_ref()else{return None;};
        let d=a.last_draw;
        let stamp=Stamp{pos:a.player.pos,yaw:a.player.yaw,pitch:a.player.pitch,size:(g.config.width,g.config.height),present:g.config.present_mode,
            chunks:d.chunks_drawn,sections:d.sections_drawn,quads:d.quads_drawn,weather:a.weather.kind,day:a.day.time_of_day,slot:a.survival.inventory.selected};
        
        let tick=a.native_clock.map(|c|c.simulated_ticks()).unwrap_or(0);
        let wolves=a.mobs.iter().filter(|m|m.wolf_sitting()&&m.health>0.).count();
        let ready=self.checkpoint_done&&a.screen==ShellScreen::Playing&&a.grabbed&&!a.ui_open&&!a.debug_open
            &&a.current_world.as_ref().is_some_and(|e|e.name==scope::NAME&&e.seed==Some(scope::SEED))
            &&a.base_seed==scope::SEED&&a.world.dimension==Dimension::Overworld&&wolves==scope::WOLVES
            &&a.settings.preset==GraphicsPreset::Bonito&&a.settings.radius==6&&g.shadow_resolution==1280
            &&a.native_clock.is_some_and(|c|!c.daylight())&&a.streamer.pending_count()==0&&a.generation.in_flight()==0
            &&a.mesh_queue.is_empty()&&a.mesh_ready.is_empty()&&a.meshing.in_flight()==0&&d.quads_drawn>0&&d.entity_vertices>0&&d.hud_vertices>0;
        if !ready&&a.screen==ShellScreen::Playing&&self.excluded%300==0{
            crate::diag::info(&format!("DENSE_DRAW_WAIT excluded={} grabbed={} ui={} debug={} wolves={} native_clock={:?} pending={} generation={} queue={} ready={} meshing={} draws={:?}",self.excluded,a.grabbed,a.ui_open,a.debug_open,wolves,a.native_clock,a.streamer.pending_count(),a.generation.in_flight(),a.mesh_queue.len(),a.mesh_ready.len(),a.meshing.in_flight(),d));
        }
        // Native stage counters from the actual rendered frame, not an inferred batch.
        self.add(stamp,ready,frame,Sample{frame:0.,cpu,draw:d.dense_draw,counts:[d.chunks_drawn,d.sections_drawn,d.quads_drawn,d.shadow_quads,d.entity_vertices,d.hud_vertices],tick,weather:a.weather.intensity})
    }
    fn report(&self,stamp:Stamp)->String{
        let s=scope::scope().expect("authenticated scope");
        let first=self.data.first().unwrap();let last=self.data.last().unwrap();
        let over=self.data.iter().filter(|s|s.frame>1000./180.).count();
        let elapsed=self.data.iter().map(|s|f64::from(s.frame)).sum::<f64>();
        let mut out=format!("DENSE_DRAW_COMPLETE mode={} samples={N} warmup={WARMUP} actual_redraw=1 native_wolves={} seed={} present_config={:?} size={}x{} camera={:?} yaw={} pitch={} weather={:?} day={} chunks={} sections={} quads={} fixed_quality=Bonito/r6/sombra1280 excluded={} surface_excluded={} restarts={} first_tick={} last_tick={} interval_sum_ms={:.3} above_180_budget={over}/{N} world_sha={} settings_sha={} asset_identity={} no_gpu_time=1 no_acer_claim=1\n",
            s.mode.label(),scope::WOLVES,scope::SEED,stamp.present,stamp.size.0,stamp.size.1,stamp.pos,stamp.yaw,stamp.pitch,stamp.weather,stamp.day,
            stamp.chunks,stamp.sections,stamp.quads,self.excluded,self.surface_excluded,self.restarts,first.tick,last.tick,elapsed,s.world_sha,s.settings_sha,self.asset_identity);
        let _=writeln!(out,"Nota: AutoVsync não identifica modo interno do driver; Immediate somente quando suportado. Stress de lobos, não FPS médio. Animação e simulação continuam; percentis não somam.");
        let mut costs=[0f32;N];
        let mut report=|name:&str,read:fn(&Sample)->f32|{
            for(i,s)in self.data.iter().enumerate(){costs[i]=read(s);}
            costs.sort_unstable_by(f32::total_cmp);
            let _=writeln!(out,"{name} min={:.4} p50={:.4} p95={:.4} p99={:.4} max={:.4}",costs[0],costs[299],costs[569],costs[593],costs[N-1]);
        };
        report("frame",|s|s.frame);
        report("update",|s|s.cpu.update_ms);report("stream",|s|s.cpu.stream_ms);
        report("hud",|s|s.cpu.hud_ms);report("entities",|s|s.cpu.entities_ms);
        report("scene",|s|s.cpu.scene_ms);report("draw",|s|s.cpu.draw_ms);
        report("upload",|s|s.draw.ms[0]);report("acquire",|s|s.draw.ms[1]);report("encode",|s|s.draw.ms[2]);report("submit",|s|s.draw.ms[3]);report("present",|s|s.draw.ms[4]);
        report("world_chunks",|s|s.counts[0]as f32);report("world_sections",|s|s.counts[1]as f32);report("world_quads",|s|s.counts[2]as f32);
        report("shadow_quads",|s|s.counts[3]as f32);report("entity_vertices",|s|s.counts[4]as f32);report("hud_vertices",|s|s.counts[5]as f32);
        report("weather_intensity",|s|s.weather);
        // Only after the entire sample loop: exact multiset hashes of the
        // six native render counters and weather bits. No new captured
        // data, allocations, timers or resource changes while measuring.
        let mut values=[0u64;N];
        let mut bytes=Vec::with_capacity(N*8);
        let mut digest=|name:&str,read:fn(&Sample)->u64|{
            for(i,s)in self.data.iter().enumerate(){values[i]=read(s);}
            values.sort_unstable();bytes.clear();
            for v in values{bytes.extend_from_slice(&v.to_le_bytes());}
            let _=writeln!(out,"{name}_digest sha256={}",crate::updater::sha256_hex(&bytes));
        };
        digest("world_chunks",|s|s.counts[0]as u64);digest("world_sections",|s|s.counts[1]as u64);digest("world_quads",|s|s.counts[2]as u64);
        digest("shadow_quads",|s|s.counts[3]as u64);digest("entity_vertices",|s|s.counts[4]as u64);digest("hud_vertices",|s|s.counts[5]as u64);
        digest("weather_intensity",|s|u64::from(s.weather.to_bits()));
        out
    }
}
pub(super) fn choose_present(base:wgpu::PresentMode,available:&[wgpu::PresentMode])->wgpu::PresentMode{
    if scope::scope().is_some_and(|s|s.mode==scope::Mode::B)&&available.contains(&wgpu::PresentMode::Immediate){wgpu::PresentMode::Immediate}else{base}
}
pub(super) fn finish_report(report:&str)->Result<(),String>{
    let s=scope::scope().ok_or("escopo ausente")?;
    if scope::digest(&s.save)?!=s.world_sha||scope::digest(&s.root.join(scope::SETTINGS))?!=s.settings_sha||scope::digest(&s.save.parent().ok_or("mundo sem pai")?.join("meta.cfg"))?!=s.meta_sha{return Err("snapshot inicial modificado".into());}
    use std::io::Write as _;
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(s.root.join(scope::REPORT)).map_err(|e|e.to_string())?;
    f.write_all(report.as_bytes()).map_err(|e|e.to_string())?;
    crate::diag::info(report);Ok(())
}

#[cfg(test)]
#[test]
fn dense_draw_sampling_alignment_and_surface_exclusion(){
    let mut p=Probe::new();
    let stamp=Stamp{pos:Vec3::new(0.5,100.,0.5),yaw:0.,pitch:0.,size:(1280,720),present:wgpu::PresentMode::Fifo,chunks:1,sections:1,quads:1,weather:WeatherKind::Clear,day:0.5,slot:0};
    let s=Sample{draw:DenseDrawCpu{ms:[1.;5],presented:true},..Default::default()};
    for _ in 0..=WARMUP{assert!(p.add(stamp,true,5.,s).is_none());}
    assert!(p.add(stamp,true,7.,s).is_none());assert_eq!(p.len,1);assert_eq!(p.data[0].frame,7.);
    let bad=Sample{draw:DenseDrawCpu::default(),..s};
    assert!(p.add(stamp,true,7.,bad).is_none());assert_eq!(p.len,0);assert_eq!(p.surface_excluded,1);assert!(p.previous.is_none());
    assert!(checkpoint_clock().is_none());
    with_checkpoint_clock(||assert_eq!(checkpoint_clock(),Some(0.)));
    assert!(checkpoint_clock().is_none());
    let failed=std::panic::catch_unwind(||with_checkpoint_clock(||panic!("intentional checkpoint cleanup test")));
    assert!(failed.is_err()&&checkpoint_clock().is_none());
    println!("DENSE_DRAW_SAMPLE_ALIGNMENT_OK prev_frame=1 surface_excluded=1 checkpoint_reset=1");
}
