//! Bancada A/B do pacote geral, somente em raiz descartável assinada.
//! A mesma sequência de 12 edições é feita no App real, sem entrada
//! humana variável. Mede CPU/driver em torno dos uploads e intervalos
//! de quadros, nunca timestamps de GPU.
use super::*;
use crate::mesh_ab_scene::{self as scene,Scene,POS,ROUNDS};
use crate::shell::WorldEntry;
use std::{fs::OpenOptions,io::Write,path::{Path,PathBuf},time::Duration};
use crate::block::{AIR,GOLD_BLOCK};

#[derive(Clone,Copy)]
struct Timing {seq:u64,capture_ms:f64,worker_ms:f64,upload_ms:f64,bytes:usize,sections:usize,delta:bool}
struct Pending {
    start:Instant,want:BlockId,submitted:Option<(u64,f64)>,published:Option<Timing>,
    worst:f64,over:usize,frames:usize,stream_peak:f64,ready_once:bool,
}
struct Sample {timing:Timing,settled_ms:f64,worst:f64,over:usize,frames:usize,stream_peak:f64}

pub(super) struct Probe {
    root:PathBuf,pub entry:WorldEntry,scene:Scene,mode:char,began:Instant,done:bool,
    stamp:Option<(u32,u32,wgpu::PresentMode)>,stable:usize,pending:Option<Pending>,
    samples:Vec<Sample>,initial_draw:Option<(usize,usize,usize)>,
    bundle:Option<BundleRun>,
}

#[derive(Default)]
struct BundleRun {
    warm:usize, warm_hits:usize, warm_builds:usize,
    samples:Vec<(f64,f64,bool,bool)>,
}
impl BundleRun {
    fn started(&self)->bool {self.warm>=60}
    fn observe(&mut self,enabled:bool,frame:f64,draw:f64,hit:bool,build:bool)->Result<bool,&'static str>{
        if !frame.is_finite()||frame<=0.||!draw.is_finite()||draw<0.||(!enabled&&(hit||build))||(hit&&build){
            return Err("amostra ou modo bundle invalido");
        }
        if self.warm<60{self.warm+=1;self.warm_hits+=hit as usize;self.warm_builds+=build as usize;return Ok(false)}
        if self.samples.len()>=120{return Err("amostras bundle excedidas")}
        self.samples.push((frame,draw,hit,build));
        Ok(self.samples.len()==120)
    }
    fn report(&self,mode:char,success:bool,reason:&str)->String {
        use std::fmt::Write as _;
        let mut out=String::new();
        let _=writeln!(out,"bundle={} warmup={} warm_hits={} warm_builds={}",(mode=='B') as u8,self.warm,self.warm_hits,self.warm_builds);
        let _=writeln!(out,"i frame_ms cpu_draw_ms hit build");
        for (i,(frame,draw,hit,build)) in self.samples.iter().enumerate(){let _=writeln!(out,"{} {:.6} {:.6} {} {}",i+1,frame,draw,*hit as u8,*build as u8);}
        if success && self.samples.len()==120 {
            let p=|i:usize,n:usize|{let mut v:Vec<_>=self.samples.iter().map(|s|if i==0{s.0}else{s.1}).collect();v.sort_by(f64::total_cmp);v[(v.len()*n).div_ceil(100)-1]};
            let hits=self.samples.iter().filter(|s|s.2).count();let builds=self.samples.iter().filter(|s|s.3).count();
            let _=writeln!(out,"CPU draw P50 {:.6} P95 {:.6} | frame P50 {:.6} P95 {:.6} | hits {} builds {} (não mede GPU)",p(1,50),p(1,95),p(0,50),p(0,95),hits,builds);
            let _=writeln!(out,"BUNDLE_AB_RUN_OK samples=120 warmup=60");
        }else{let _=writeln!(out,"BUNDLE_AB_ABORT {reason}");}
        out
    }
}
impl Probe {
    pub fn from_env(partial:bool)->Result<Option<Self>,String> {
        let Some(root)=std::env::var_os("TECHCRAFT_QA_MALHA_AB_ROOT") else{return Ok(None);};
        let bundle=std::env::var_os("TECHCRAFT_QA_BUNDLE_AB").as_deref()==Some(std::ffi::OsStr::new("1"));
        #[cfg(feature="qa-world-draw-bundle")]
        let bundle_enabled=super::draw_bundle::enabled();
        #[cfg(not(feature="qa-world-draw-bundle"))]
        let bundle_enabled=false;
        if bundle && (partial || !cfg!(feature="qa-world-draw-bundle")) {
            return Err("Bancada bundle exige malha completa e feature bundle".into());
        }
        if !bundle && bundle_enabled {return Err("Bancada malha exige bundle desligado".into());}
        let selected=if bundle {bundle_enabled}else{partial};
        let mode=match std::env::var("TECHCRAFT_QA_MALHA_AB_MODE").as_deref() {
            Ok("A") if !selected=>'A',Ok("B") if selected=>'B',
            _=>return Err("Modo A/B e opção de malha não coincidem".into()),
        };
        let (root,entry)=scene::checked_root(&PathBuf::from(root))?;
        let expected_name=if mode=='A' {"A"}else{"B"};
        if root.file_name().and_then(|n|n.to_str())!=Some(expected_name)
            || !root.parent().and_then(Path::file_name).and_then(|n|n.to_str())
                .is_some_and(|n|n.starts_with("malha-ab-"))
            || std::env::current_dir().ok().and_then(|p|std::fs::canonicalize(p).ok()).as_ref()!=Some(&root) {
            return Err("O App A/B só abre na própria raiz descartável".into());
        }
        Ok(Some(Self{root,entry,scene:Scene::new(),mode,began:Instant::now(),done:false,
            stamp:None,stable:0,pending:None,samples:Vec::with_capacity(ROUNDS),initial_draw:None,bundle:bundle.then(BundleRun::default)}))
    }
    pub fn is_bundle(&self)->bool{self.bundle.is_some()}
    pub fn pending(&self)->bool {!self.done}
    fn matches_world(&self,app:&App)->bool {
        app.base_seed==scene::SEED && app.world.dimension==Dimension::Overworld
            && app.current_world.as_ref().is_some_and(|w|w.name==self.entry.name
                && w.slug==self.entry.slug && w.seed==Some(scene::SEED))
            && app.survival.mode==GameMode::Creative
            && app.world.get_block(self.scene.edit+IVec3::new(0,-1,0))==GOLD_BLOCK
    }
    pub fn capture(&mut self,pos:ChunkPos,seq:u64,ms:f64) {
        if pos!=POS{return}
        if let Some(e)=&mut self.pending {e.submitted=Some((seq,ms));}
    }
    pub fn upload(&mut self,pos:ChunkPos,seq:u64,worker_ms:f64,upload_ms:f64,
        bytes:usize,sections:usize,delta:bool) {
        if pos!=POS{return}
        if let Some(e)=&mut self.pending {
            if let Some((capture_seq,capture_ms))=e.submitted {
                if capture_seq==seq {
                    e.published=Some(Timing{seq,capture_ms,worker_ms,upload_ms,bytes,sections,delta});
                    e.ready_once=false;
                }
            }
        }
    }
    fn expected(&self)->BlockId {
        if self.samples.len()%2==0 { AIR } else { GLASS }
    }
    fn begin_edit(&mut self)->BlockId {
        assert!(self.pending.is_none()&&self.samples.len()<ROUNDS);
        let want=if self.expected()==AIR { GLASS } else { AIR };
        self.pending=Some(Pending{start:Instant::now(),want,submitted:None,published:None,
            worst:0.,over:0,frames:0,stream_peak:0.,ready_once:false});
        want
    }
    /// Um quadro extra depois da publicação confirmada para incluir o
    /// intervalo da apresentação anterior. Sem versão atual não acaba.
    fn observe_pending(&mut self,ready:bool,current:Option<u64>,dt_ms:f64,stream_ms:f32)->bool {
        let Some(e)=&mut self.pending else{return false};
        if dt_ms.is_finite()&&dt_ms>0. {
            e.worst=e.worst.max(dt_ms);e.over+=usize::from(dt_ms>1000./180.);e.frames+=1;
            e.stream_peak=e.stream_peak.max(f64::from(stream_ms));
        }
        let published=e.published.filter(|t|Some(t.seq)==current);
        if ready && published.is_some() {
            if !e.ready_once {e.ready_once=true;return false;}
            let e=self.pending.take().unwrap();
            self.samples.push(Sample{timing:published.unwrap(),settled_ms:e.start.elapsed().as_secs_f64()*1000.,
                worst:e.worst,over:e.over,frames:e.frames,stream_peak:e.stream_peak});
            self.stable=0;
            true
        }else{e.ready_once=false;false}
    }
    fn write_report(&mut self,app:&App,success:bool,reason:&str) {
        self.done=true;
        let mut out=String::new();use std::fmt::Write as _;
        let _=writeln!(out,"Malha {} | seed {} | bloco F3 {} {} {} | camera {:?} yaw {:.4} pitch {:.4}",
            self.mode,scene::SEED,self.scene.edit.x,self.scene.f3_y(),self.scene.edit.z,
            self.scene.camera,self.scene.yaw,self.scene.pitch);
        let _=writeln!(out,"Bonito raio 6 sombra 1280 | F3 pacifico claro | {:?} | inicial chunks/secoes/quads {:?}",
            self.stamp,self.initial_draw);
        if let Some(bundle)=&self.bundle {
            let uncapped=self.stamp.is_some_and(|(_,_,mode)|mode==wgpu::PresentMode::Immediate);
            let _=writeln!(out,"uncapped={} (Immediate quando suportado; fallback explicito, nao compare FPS limitado pelo monitor)",uncapped as u8);
            out.push_str(&bundle.report(self.mode,success,reason));
        } else {
        let _=writeln!(out,"CPU: captura + worker + upload (inclui criação/guarda wgpu nesta máquina).");
        let _=writeln!(out,"Prazo edição até cena assentada + quadro seguinte: inclui relight, escalonamento e desenho; não é tempo GPU.");
        let _=writeln!(out,"i seq delta secoes bytes captura_ms worker_ms upload_ms assentada_ms pior_frame_ms over_180 frames stream_pico_ms");
        for (i,s) in self.samples.iter().enumerate() {
            let t=s.timing;
            let _=writeln!(out,"{} {} {} {} {} {:.3} {:.3} {:.3} {:.3} {:.3} {} {} {:.3}",
                i+1,t.seq,t.delta as u8,t.sections,t.bytes,t.capture_ms,t.worker_ms,t.upload_ms,
                s.settled_ms,s.worst,s.over,s.frames,s.stream_peak);
        }
        if success {
            let p=|read:fn(&Sample)->f64,percent:usize| {
                let mut v=self.samples.iter().map(read).collect::<Vec<_>>();v.sort_by(f64::total_cmp);
                v[(v.len()*percent).div_ceil(100)-1]
            };
            let _=writeln!(out,"P50 CPU soma {:.3} ms | P95 {:.3} ms | P50 assentada {:.3} ms | P95 {:.3} ms | P95 pior quadro por edição {:.3} ms",
                p(|s|s.timing.capture_ms+s.timing.worker_ms+s.timing.upload_ms,50),
                p(|s|s.timing.capture_ms+s.timing.worker_ms+s.timing.upload_ms,95),
                p(|s|s.settled_ms,50),p(|s|s.settled_ms,95),p(|s|s.worst,95));
            let _=writeln!(out,"Bytes alvo acumulados {} | quadros janela edição acima de 5,556 ms: {}/{}",
                self.samples.iter().map(|s|s.timing.bytes).sum::<usize>(),
                self.samples.iter().map(|s|s.over).sum::<usize>(),
                self.samples.iter().map(|s|s.frames).sum::<usize>());
            let _=writeln!(out,"MESH_AB_RUN_OK edits=12 final_air=1");
        } else {let _=writeln!(out,"MESH_AB_ABORT {reason}");}
        }
        let written=OpenOptions::new().create_new(true).write(true).open(self.root.join(scene::REPORT))
            .and_then(|mut f|f.write_all(out.as_bytes()));
        if let Some(gfx)=&app.gfx {
            gfx.window.set_title(if success&&written.is_ok(){if self.bundle.is_some(){"Medicao bundle pronta — feche o jogo"}else{"Medicao malha pronta — F3 e feche o jogo"}}
                else{"Bancada malha interrompida — veja resultado-malha.txt"});
        }
        if let Err(error)=written {crate::diag::error(&format!("bancada malha: {error}"));}
        crate::diag::info(&out);
    }
    pub fn frame(&mut self,app:&mut App,dt_ms:f64,cpu:CpuStages) {
        if self.done{return}
        if self.began.elapsed()>Duration::from_secs(180) {
            self.write_report(app,false,"tempo limite sem estabilizar streaming/edicoes");return;
        }
        if app.screen!=ShellScreen::Playing {
            if self.stamp.is_some(){self.write_report(app,false,"mundo pausado/trocado durante a bancada");}
            return;
        }
        if !self.matches_world(app) {
            self.write_report(app,false,"mundo nao corresponde ao save descartavel");return;
        }
        if (app.player.pos-self.scene.camera).length()>0.04
            || (app.player.yaw-self.scene.yaw).abs()>0.002 || (app.player.pitch-self.scene.pitch).abs()>0.002
            || app.settings.preset!=GraphicsPreset::Bonito || app.settings.radius!=6
            || app.survival.inventory.selected!=0 {
            self.write_report(app,false,"camera/preset mudou; nao mova nem redimensione");return;
        }
        if !app.grabbed || app.ui_open {
            if self.stamp.is_some(){self.write_report(app,false,"janela perdeu foco/UI aberta");}
            return;
        }
        let Some(gfx)=&app.gfx else{return};
        if gfx.shadow_resolution!=1280 {
            self.write_report(app,false,"resolucao sombra diferente");return;
        }
        let stamp=(gfx.config.width,gfx.config.height,gfx.config.present_mode);
        if let Some(previous)=self.stamp {
            if previous!=stamp || !app.debug_open {
                self.write_report(app,false,"resolucao/apresentacao/F3 mudou");return;
            }
        }else{
            app.debug_open=true;
            self.stamp=Some(stamp);
        }
        let ready=app.streamer.pending_count()==0&&app.generation.in_flight()==0
            && app.mesh_queue.is_empty()&&app.mesh_ready.is_empty()&&app.meshing.in_flight()==0
            && app.fluids.light_backlog()==0&&gfx.chunks.contains_key(&POS)&&app.last_draw.quads_drawn>0;
        if self.bundle.is_some() {
            if app.world.get_block(self.scene.edit)!=AIR {
                self.write_report(app,false,"bloco inicial bundle inesperado");return;
            }
            if !ready {if self.bundle.as_ref().unwrap().started(){self.write_report(app,false,"streaming voltou durante as amostras");}else{*self.bundle.as_mut().unwrap()=BundleRun::default();self.initial_draw=None;}return;}
            if self.initial_draw.is_none(){self.initial_draw=Some((app.last_draw.chunks_drawn,app.last_draw.sections_drawn,app.last_draw.quads_drawn));}
            let draw=(app.last_draw.chunks_drawn,app.last_draw.sections_drawn,app.last_draw.quads_drawn);
            if Some(draw)!=self.initial_draw {
                self.write_report(app,false,"contagem de geometria bundle mudou");return;
            }
            #[cfg(feature="qa-world-draw-bundle")]
            let (hit,build)=(app.last_draw.bundle_hit,app.last_draw.bundle_build);
            #[cfg(not(feature="qa-world-draw-bundle"))]
            let (hit,build)=(false,false);
            let enabled=self.mode=='B';
            let run=self.bundle.as_mut().unwrap();
            match run.observe(enabled, dt_ms, f64::from(cpu.draw_ms),hit,build) {
                Err(reason)=>self.write_report(app,false,reason),
                Ok(true)=>self.write_report(app,true,""),
                Ok(false)=>{},
            }
            return;
        }
        if let Some(e)=&mut self.pending {
            if app.world.get_block(self.scene.edit)!=e.want || e.start.elapsed()>Duration::from_secs(20) {
                self.write_report(app,false,"edicao nao assentou ou bloco alterado fora do roteiro");return;
            }
            let current=app.mesh_version.get(&POS).copied();
            if self.observe_pending(ready,current,dt_ms,cpu.stream_ms) && self.samples.len()==ROUNDS {
                let success=app.world.get_block(self.scene.edit)==AIR;
                self.write_report(app,success,"bloco final inesperado");
            }
            return;
        }
        if !ready {self.stable=0;return;}
        self.stable+=1;
        let required=if self.samples.is_empty(){180}else{15};
        if self.stable<required{return;}
        if self.initial_draw.is_none(){self.initial_draw=Some((app.last_draw.chunks_drawn,app.last_draw.sections_drawn,app.last_draw.quads_drawn));}
        let expected=self.expected();
        if app.world.get_block(self.scene.edit)!=expected {
            self.write_report(app,false,"bloco inicial da proxima edicao divergente");return;
        }
        if let Some(gfx)=&app.gfx{gfx.window.set_title(&format!("Malha {}: edicao {}/{}",self.mode,self.samples.len()+1,ROUNDS));}
        // A edição usa o mesmo set_block + relight/queue_affected do App.
        // Sem entrada/som/drop adicional: isola a remalhagem realmente visível.
        let want=self.begin_edit();
        app.world.set_block(self.scene.edit,want);
        app.queue_affected(self.scene.edit);
    }
}

pub(super) fn mesh_bytes(mesh:&Mesh)->usize {
    let pair=|vertices:usize,indices:usize|if indices==0{0}else{
        vertices*std::mem::size_of::<GpuVertex>()+indices*std::mem::size_of::<u32>()
    };
    pair(mesh.vertices.len(),mesh.indices.len())+pair(mesh.transparent_vertices.len(),mesh.transparent_indices.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fake_probe()->Probe {
        let base=std::env::temp_dir().join("unused-ab-probe-not-written");
        let entry=WorldEntry{name:scene::NAME.into(),slug:"qa-malha-ab".into(),dir:base.clone(),
            save_path:base.join("mundo.dvxl"),seed:Some(scene::SEED),mode:None,size_bytes:0,modified_unix:None};
        Probe{root:base,entry,scene:Scene::new(),mode:'B',began:Instant::now(),done:false,
            stamp:None,stable:0,pending:None,samples:Vec::new(),initial_draw:None,bundle:None}
    }
    #[test]
    fn bundle_ab_present_authenticated_modes(){
        let choose=super::super::terrain_probe::present_mode;
        use wgpu::PresentMode::*;
        let modes=[Fifo,AutoVsync,Immediate];
        assert_eq!(choose(&modes,false),AutoVsync);
        assert_eq!(choose(&modes,true),Immediate);
        assert_eq!(choose(&modes,true),choose(&modes,true));
        assert_eq!(choose(&[Fifo],true),Fifo);
        assert_eq!(choose(&[AutoVsync],true),AutoVsync);
        println!("BUNDLE_AB_PRESENT_OK modes=3 normal=1 matching=1 fallback=1");
    }
    #[test]
    fn bundle_ab_raw_report_counts_actual_draw_decisions() {
        for enabled in [false,true] {
            let mut run=BundleRun::default();
            for i in 0..60 {assert!(!run.observe(enabled,6.,2.,enabled&&i>2,enabled&&i==2).unwrap());}
            for i in 0..120 {assert_eq!(run.observe(enabled,6.+i as f64/100.,2.+i as f64/100.,enabled,false).unwrap(),i==119);}
            let report=run.report(if enabled{'B'}else{'A'},true,"");
            assert!(report.contains("CPU draw P50 2.590000 P95 3.130000"));
            assert!(report.contains(&format!("hits {} builds 0",if enabled{120}else{0})));
            assert_eq!(report.lines().filter(|l|l.as_bytes().first().is_some_and(u8::is_ascii_digit)).count(),120);
            assert!(report.contains("BUNDLE_AB_RUN_OK samples=120 warmup=60"));
            assert!(run.observe(enabled,6.,2.,false,false).is_err());
        }
        assert!(BundleRun::default().observe(false,6.,2.,true,false).is_err());
        println!("BUNDLE_AB_REPORT_OK modes=2 raw=120 warmup=60 wrong_flag=1");
    }
    #[test]
    fn mesh_ab_exact_12_edits_only_complete_latest_published_frame() {
        let mut p=fake_probe();let mut current=AIR;
        for i in 0..ROUNDS {
            assert_eq!(p.expected(),current);
            let want=p.begin_edit();assert_ne!(want,current);current=want;
            let seq=(i as u64)*2+2;
            p.capture(POS,seq,0.20);
            // Resultado atrasado e fila ativa não encerra a edição.
            p.upload(POS,seq-1,1.,2.,10,1,true);
            assert!(!p.observe_pending(true,Some(seq),6.,0.5));
            p.upload(POS,seq,1.,2.,10,1,true);
            assert!(!p.observe_pending(false,Some(seq),7.,0.5));
            assert!(!p.observe_pending(true,Some(seq+1),5.,0.5));
            assert!(!p.observe_pending(true,Some(seq),5.,0.5));
            // Próximo intervalo contém o custo do desenho/upload anterior.
            assert!(p.observe_pending(true,Some(seq),6.,0.5));
            let s=&p.samples[i];assert_eq!(s.frames,5);assert_eq!(s.over,3);assert_eq!(s.worst,7.);
            assert_eq!(s.timing.seq,seq);
        }
        assert_eq!(current,AIR);assert!(p.pending.is_none());assert_eq!(p.samples.len(),12);
        println!("MESH_AB_SEQUENCE_OK edits=12 final_air=1 stale_refused=12 waits_next_frame=12");
    }

    #[test]
    fn mesh_ab_probe_matches_upload_sequence_and_counts_geometry_bytes() {
        let base=std::env::temp_dir().join("unused-ab-probe-not-written");
        let entry=WorldEntry{name:scene::NAME.into(),slug:"qa-malha-ab".into(),dir:base.clone(),
            save_path:base.join("mundo.dvxl"),seed:Some(scene::SEED),mode:None,size_bytes:0,modified_unix:None};
        let mut p=Probe{root:base,entry,scene:Scene::new(),mode:'B',began:Instant::now(),done:false,
            stamp:None,stable:0,pending:Some(Pending{start:Instant::now(),want:GLASS,submitted:None,
                published:None,worst:0.,over:0,frames:0,stream_peak:0.,ready_once:false}),
            samples:Vec::new(),initial_draw:None,bundle:None};
        p.capture(POS,11,0.25);p.capture(POS,12,0.30);
        p.upload(POS,11,1.,2.,100,5,true);
        assert!(p.pending.as_ref().unwrap().published.is_none());
        p.upload(POS.offset(1,0),12,1.,2.,100,5,true);
        assert!(p.pending.as_ref().unwrap().published.is_none());
        p.upload(POS,12,1.,2.,100,5,true);
        let got=p.pending.as_ref().unwrap().published.unwrap();
        assert_eq!(got.seq,12);assert_eq!(got.capture_ms,0.30);assert_eq!(got.bytes,100);
        assert!(got.delta);
        assert_eq!(mesh_bytes(&Mesh::default()),0);
        println!("MESH_AB_PROBE_OK stale=1 neighbor=1 exact_seq=1 empty_bytes=0");
    }
}
