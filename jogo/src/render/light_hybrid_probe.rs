//! Exclusive H-A/H-B Acer benchmark. No default changes, no mesh A/B flags.
//! Real visible App: 12 source placements/removals (six synchronous, six
//! budgeted external edits), same seed/camera/quality; no GPU timestamp claim.
use super::*;
use crate::{block::{AIR,GOLD_BLOCK,GLOWSTONE},mesh_ab_scene::{self as scene,Scene,POS,ROUNDS},shell::WorldEntry};
use std::{fs::OpenOptions,io::Write,path::PathBuf,time::Duration};
const WARMUP:usize=60;
const STEADY:usize=120;
const MAX_EDIT_FRAMES:usize=8192;
const REPORT:&str="resultado-luz.txt";

#[derive(Clone,Copy,Debug)]
struct Frame{interval:f64,update:f64,stream:f64,hud:f64,draw:f64}
impl Frame{
    fn new(interval:f64,cpu:CpuStages)->Option<Self>{
        let f=Self{interval,update:cpu.update_ms.into(),stream:cpu.stream_ms.into(),hud:cpu.hud_ms.into(),draw:cpu.draw_ms.into()};
        (interval>0.&&[interval,f.update,f.stream,f.hud,f.draw].into_iter().all(|x|x.is_finite()&&x>=0.)).then_some(f)
    }
}
fn percentile(frames:&[Frame],read:fn(&Frame)->f64,p:usize)->f64{
    let mut v=frames.iter().map(read).collect::<Vec<_>>();v.sort_unstable_by(f64::total_cmp);
    v[(v.len()*p).div_ceil(100)-1]
}
fn plan(round:usize)->(BlockId,BlockId,bool){
    let before=if round%2==0{AIR}else{GLOWSTONE};
    let after=if before==AIR{GLOWSTONE}else{AIR};
    (before,after,round>=6)
}
struct Edit{start:Instant,after:BlockId,budgeted:bool,edit_cpu_ms:f64,light_cpu_ms:f64,light_calls:usize,notifications:Vec<ChunkPos>,frames:Vec<Frame>,ready_once:bool}
struct Sample{edit:Edit,elapsed_ms:f64,light_hash:String}
pub(super) struct Probe{
    root:PathBuf,pub entry:WorldEntry,scene:Scene,mode:char,began:Instant,done:bool,
    stamp:Option<(u32,u32,wgpu::PresentMode)>,initial_draw:Option<(usize,usize,usize)>,initial_hash:Option<String>,
    stable:usize,steady:Vec<Frame>,pending:Option<Edit>,samples:Vec<Sample>,
}
impl Probe{
    pub fn from_binding()->Result<Option<Self>,String>{
        let Some((root,mode))=crate::launch_root::authenticated_light_hybrid_root() else{return Ok(None)};
        let (root,entry)=scene::checked_root(root)?;
        if root.join(REPORT).symlink_metadata().is_ok()||std::env::current_dir().ok().and_then(|p|std::fs::canonicalize(p).ok()).as_ref()!=Some(&root){
            return Err("Raiz H usada ou incorreta".into());
        }
        if crate::light::hybrid_runtime_enabled()!=(mode=='B'){return Err("Modo H e rota da luz divergiram".into())}
        Ok(Some(Self{root,entry,scene:Scene::new(),mode,began:Instant::now(),done:false,
            stamp:None,initial_draw:None,initial_hash:None,stable:0,steady:Vec::with_capacity(STEADY),pending:None,samples:Vec::with_capacity(ROUNDS)}))
    }
    pub fn pending(&self)->bool{!self.done}
    pub fn timing_active(&self)->bool{self.pending.is_some()}
    pub fn record_relight(&mut self,ms:f64,backlog_before:usize,notifications:&[ChunkPos]){
        if let Some(e)=&mut self.pending{
            if backlog_before!=0||!notifications.is_empty(){e.light_cpu_ms+=ms;e.light_calls+=1;e.notifications.extend_from_slice(notifications);}
        }
    }
    fn matches_world(&self,app:&App)->bool{
        app.base_seed==scene::SEED&&app.world.dimension==Dimension::Overworld&&app.survival.mode==GameMode::Creative
            &&app.current_world.as_ref().is_some_and(|w|w.name==self.entry.name&&w.slug==self.entry.slug&&w.seed==Some(scene::SEED))
            &&app.world.get_block(self.scene.edit+IVec3::new(0,-1,0))==GOLD_BLOCK
    }
    fn witness(&self,app:&App)->Option<String>{
        // Exact final light channels for the edited and four adjacent chunks.
        // Outside the sampled frame interval: no hash cost in a later edit.
        let mut bytes=Vec::with_capacity(5*65536*2+2);
        for p in [POS,POS.offset(1,0),POS.offset(-1,0),POS.offset(0,1),POS.offset(0,-1)]{
            let c=app.world.chunk(p)?;bytes.extend_from_slice(c.sky_light());bytes.extend_from_slice(c.block_light());
        }
        bytes.extend_from_slice(&app.world.get_block(self.scene.edit).0.to_le_bytes());
        Some(crate::updater::sha256_hex(&bytes))
    }
    fn report(&mut self,app:&App,ok:bool,reason:&str){
        self.done=true;
        let mut text=String::new();use std::fmt::Write as _;
        let _=writeln!(text,"H_SCENE seed={} edit={},{},{} camera={:?} yaw={:.4} pitch={:.4}",scene::SEED,self.scene.edit.x,self.scene.f3_y(),self.scene.edit.z,self.scene.camera,self.scene.yaw,self.scene.pitch);
        let _=writeln!(text,"H_QUALITY bonito=1 radius=6 shadow=1280 f3=1 peaceful=1 clear=1 stamp={:?} draw={:?}",self.stamp,self.initial_draw);
        if let Some(gfx)=&app.gfx{let _=writeln!(text,"{}",gfx.qa_gpu_identity);}
        let _=writeln!(text,"H_MODE mode={} hybrid={} mesh_flags=0",self.mode,u8::from(crate::light::hybrid_runtime_enabled()));
        if let Some(h)=&self.initial_hash{let _=writeln!(text,"H_INITIAL_LIGHT_SHA256 {h}");}
        if self.steady.len()==STEADY{
            let v=&self.steady;
            let _=writeln!(text,"H_STEADY samples={STEADY} warmup={WARMUP} interval_p50={:.3} interval_p95={:.3} interval_p99={:.3} update_p95={:.3} stream_p95={:.3} hud_p95={:.3} draw_p95={:.3}",percentile(v,|f|f.interval,50),percentile(v,|f|f.interval,95),percentile(v,|f|f.interval,99),percentile(v,|f|f.update,95),percentile(v,|f|f.stream,95),percentile(v,|f|f.hud,95),percentile(v,|f|f.draw,95));
        }
        for (i,s) in self.samples.iter().enumerate(){
            let e=&s.edit;let v=&e.frames;
            let over=v.iter().filter(|f|f.interval>1000./180.).count();
            let _=writeln!(text,"H_EDIT {} budgeted={} block={} edit_cpu_ms={:.3} light_cpu_ms={:.3} light_calls={} settled_ms={:.3} frames={} over_5_556={} interval_p50={:.3} interval_p95={:.3} interval_p99={:.3} worst={:.3} update_p95={:.3} stream_p95={:.3} hud_p95={:.3} draw_p95={:.3}",i+1,u8::from(e.budgeted),e.after.0,e.edit_cpu_ms,e.light_cpu_ms,e.light_calls,s.elapsed_ms,v.len(),over,percentile(v,|f|f.interval,50),percentile(v,|f|f.interval,95),percentile(v,|f|f.interval,99),percentile(v,|f|f.interval,100),percentile(v,|f|f.update,95),percentile(v,|f|f.stream,95),percentile(v,|f|f.hud,95),percentile(v,|f|f.draw,95));
            let _=writeln!(text,"H_EDIT_WITNESS {} {} notify={:?}",i+1,s.light_hash,e.notifications);
        }
        if ok{let _=writeln!(text,"LIGHT_HYBRID_RUN_OK edits=12 synchronous=6 budgeted=6 final_air=1 backlog=0");}
        else{let _=writeln!(text,"LIGHT_HYBRID_ABORT {reason}");}
        let result=OpenOptions::new().create_new(true).write(true).open(self.root.join(REPORT)).and_then(|mut f|f.write_all(text.as_bytes()));
        if let Some(gfx)=&app.gfx{gfx.window.set_title(if ok&&result.is_ok(){"Luz A/B pronta — F3 e feche o jogo"}else{"Luz A/B interrompida — veja resultado-luz.txt"});}
        if let Err(e)=result{crate::diag::error(&format!("Luz A/B: {e}"));}
        crate::diag::info(&text);
    }
    pub fn frame(&mut self,app:&mut App,interval:f64,cpu:CpuStages){
        if self.done{return}
        if self.began.elapsed()>Duration::from_secs(240){self.report(app,false,"tempo limite");return;}
        if app.screen!=ShellScreen::Playing{if self.stamp.is_some(){self.report(app,false,"mundo pausado/trocado");}return;}
        if !self.matches_world(app)||(app.player.pos-self.scene.camera).length()>0.04||(app.player.yaw-self.scene.yaw).abs()>0.002
            ||(app.player.pitch-self.scene.pitch).abs()>0.002||app.settings.preset!=GraphicsPreset::Bonito||app.settings.radius!=6
            ||app.settings.difficulty!=crate::shell::Difficulty::Peaceful||app.survival.inventory.selected!=0{
            self.report(app,false,"mundo, camera ou preset divergente");return;
        }
        if !app.grabbed||app.ui_open{if self.stamp.is_some(){self.report(app,false,"perdeu foco/UI aberta");}return;}
        let Some(gfx)=&app.gfx else{return};
        if gfx.shadow_resolution!=1280||app.mesh_partial.is_some()||app.mesh_ab_probe.is_some()||app.relight_legacy_mesh||app.snapshot_legacy
            ||crate::mob_model::part_faces_direct_array()||crate::perf::hud_exact_runtime_enabled(){
            self.report(app,false,"sombra ou flags de malha divergentes");return;
        }
        let stamp=(gfx.config.width,gfx.config.height,gfx.config.present_mode);
        if let Some(previous)=self.stamp{if previous!=stamp||!app.debug_open{self.report(app,false,"resolucao/apresentacao/F3 mudou");return;}}
        else{app.debug_open=true;self.stamp=Some(stamp);}
        let ready=app.streamer.pending_count()==0&&app.generation.in_flight()==0&&app.mesh_queue.is_empty()
            &&app.mesh_ready.is_empty()&&app.meshing.in_flight()==0&&app.fluids.light_backlog()==0
            &&gfx.chunks.contains_key(&POS)&&app.last_draw.quads_drawn>0;
        let Some(frame)=Frame::new(interval,cpu)else{
            self.report(app,false,"intervalo ou amostra CPU invalida");return;
        };
        if let Some(e)=&mut self.pending{
            if e.frames.len()>=MAX_EDIT_FRAMES||e.start.elapsed()>Duration::from_secs(20)||app.world.get_block(self.scene.edit)!=e.after{
                self.report(app,false,"edicao alterada ou sem estabilizar");return;
            }
            e.frames.push(frame);
            if !ready{e.ready_once=false;return}
            if !e.ready_once{e.ready_once=true;return}
            let e=self.pending.take().unwrap();
            let elapsed_ms=e.start.elapsed().as_secs_f64()*1000.;
            if e.budgeted&&(e.light_calls==0||e.notifications.is_empty()){self.report(app,false,"edicao orcada sem relight publicado");return;}
            let Some(light_hash)=self.witness(app)else{self.report(app,false,"chunk alvo ausente");return;};
            let neighbor=self.scene.edit+IVec3::new(1,0,0);
            if app.world.get_light(neighbor).1!=if e.after==GLOWSTONE{14}else{0}{self.report(app,false,"luz apos edicao divergente");return;}
            self.samples.push(Sample{edit:e,elapsed_ms,light_hash});
            self.stable=0;
            if self.samples.len()==ROUNDS{
                let ok=app.world.get_block(self.scene.edit)==AIR&&self.initial_hash.as_deref()==self.samples.last().map(|s|s.light_hash.as_str());
                self.report(app,ok,"luz final nao voltou ao inicial");
            }
            return
        }
        if !ready{self.stable=0;if self.samples.is_empty(){self.steady.clear();}return;}
        self.stable+=1;
        if self.samples.is_empty(){
            if self.stable>WARMUP&&self.steady.len()<STEADY{self.steady.push(frame);}
            if self.steady.len()!=STEADY{return}
        }else if self.stable<15{return}
        if self.initial_draw.is_none(){
            self.initial_draw=Some((app.last_draw.chunks_drawn,app.last_draw.sections_drawn,app.last_draw.quads_drawn));
            self.initial_hash=self.witness(app);
            if self.initial_hash.is_none(){self.report(app,false,"chunk inicial ausente");return;}
            // Hash outside the edit CPU/latency interval and before a new frame.
            self.stable=0;return;
        }
        let(before,after,budgeted)=plan(self.samples.len());
        if app.world.get_block(self.scene.edit)!=before{self.report(app,false,"bloco inicial divergente");return;}
        if let Some(gfx)=&app.gfx{gfx.window.set_title(&format!("Luz {}: edicao {}/{}",self.mode,self.samples.len()+1,ROUNDS));}
        let start=Instant::now();
        if budgeted{
            app.world.set_block_quiet(self.scene.edit,after);
            app.fluids.notify_external_voxel_light(&mut app.world,&[self.scene.edit]);
        }else{app.world.set_block(self.scene.edit,after);}
        app.queue_affected(self.scene.edit);
        self.pending=Some(Edit{start,after,budgeted,edit_cpu_ms:start.elapsed().as_secs_f64()*1000.,light_cpu_ms:0.,light_calls:0,notifications:Vec::new(),frames:Vec::new(),ready_once:false});
    }
}
#[cfg(test)]
#[test]
fn light_hybrid_script_plan_and_samples_exact(){
    let mut current=AIR;let mut budgeted=0;
    for i in 0..ROUNDS{let(before,after,b)=plan(i);assert_eq!(current,before);assert_ne!(before,after);current=after;budgeted+=usize::from(b);}
    assert_eq!((current,budgeted),(AIR,6));
    let v=(1..=100).map(|i|Frame::new(i as f64,CpuStages{update_ms:i as f32,..Default::default()}).unwrap()).collect::<Vec<_>>();
    assert_eq!(percentile(&v,|f|f.interval,50),50.);assert_eq!(percentile(&v,|f|f.update,95),95.);assert_eq!(percentile(&v,|f|f.interval,99),99.);
    assert!(Frame::new(f64::NAN,CpuStages::default()).is_none());
    println!("LIGHT_HYBRID_PLAN_OK edits=12 synchronous=6 budgeted=6 final_air=1 intervals=100 exact=1");
}

#[cfg(test)]
#[test]
fn light_hybrid_script_headless_exact(){
    use std::sync::atomic::Ordering;
    use crate::streaming::{ChunkStreamer,StreamConfig};
    let base=std::env::temp_dir().join(format!("tc-hybrid-h-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&base).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Guard(base.clone());let root=base.join("scene");
    scene::prepare_fresh(&root).unwrap();
    let (_,entry)=scene::checked_root(&root).unwrap();
    let p=Scene::new();
    let mut runs=Vec::new();
    for enable in [false,true]{
        crate::light::QA_APP_HYBRID_STACK.store(enable,Ordering::Relaxed);
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=crate::save::load_game(&entry.save_path).unwrap().world;
        app.world.generate_area(POS,2);
        app.streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:1,load_budget:1});
        app.streamer.prime(&mut app.world,POS,2);
        app.player.pos=p.camera;app.fluids=FluidSystem::new();app.snapshot_probe=None;app.relight_legacy_mesh=false;
        app.mesh_queue.clear();app.mesh_queued.clear();app.mesh_version.clear();
        let probe=Probe{root:root.clone(),entry:entry.clone(),scene:p,mode:if enable{'B'}else{'A'},began:Instant::now(),done:false,stamp:None,initial_draw:None,initial_hash:None,stable:0,steady:Vec::new(),pending:None,samples:Vec::new()};
        let initial=probe.witness(&app).unwrap();
        let mut witnesses=Vec::new();
        for i in 0..ROUNDS{
            let(before,after,budgeted)=plan(i);assert_eq!(app.world.get_block(p.edit),before);
            if budgeted{app.world.set_block_quiet(p.edit,after);app.fluids.notify_external_voxel_light(&mut app.world,&[p.edit]);}
            else{app.world.set_block(p.edit,after);}
            app.queue_affected(p.edit);
            let mut notify=Vec::new();let mut steps=0;
            loop{notify.extend(app.process_fluid_relight_frame());steps+=1;assert!(steps<1000);if app.fluids.light_backlog()==0{break;}}
            if budgeted{assert!(!notify.is_empty());}
            assert_eq!(app.world.get_light(p.edit+IVec3::new(1,0,0)).1,if after==GLOWSTONE{14}else{0});
            witnesses.push((probe.witness(&app).unwrap(),notify));
        }
        assert_eq!(witnesses.last().unwrap().0,initial);
        runs.push((initial,witnesses));drop(app);
    }
    crate::light::QA_APP_HYBRID_STACK.store(true,Ordering::Relaxed);
    assert_eq!(runs[0],runs[1]);
    println!("LIGHT_HYBRID_SCRIPT_APP_OK edits=12 synchronous=6 budgeted=6 final_air=1 hashes=13 notifications=1 no_gpu=1");
}
