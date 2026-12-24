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

/// Identidade real do adaptador selecionado (não o GPU presumido do PC).
/// Debug de strings evita que nomes com nova linha injetem outro registro.
pub(super) fn gpu_stamp(info:&wgpu::AdapterInfo,max:u32,required:u32,allocated:u32)->String{
    format!("GPU_AB_IDENTITY backend={:?} type={:?} vendor={:08x} device={:08x} name={:?} driver={:?} driver_info={:?} max_layers={} required_layers={} allocated_layers={}",
        info.backend,info.device_type,info.vendor,info.device,info.name,info.driver,info.driver_info,max,required,allocated)
}

const HUD_WARMUP:usize=60;
const HUD_SAMPLES:usize=120;
/// Primeira janela estável, antes das edições; o HUD F3 já está aberto.
/// CPU HUD e intervalo entre frames são distribuições independentes,
/// não uma decomposição de tempo de GPU.
struct SteadyHud {
    warm:usize,len:usize,hud:[f64;HUD_SAMPLES],interval:[f64;HUD_SAMPLES],
}
impl Default for SteadyHud{
    fn default()->Self{Self{warm:0,len:0,hud:[0.;HUD_SAMPLES],interval:[0.;HUD_SAMPLES]}}
}
impl SteadyHud{
    fn ready(&self)->bool{self.len==HUD_SAMPLES}
    fn observe(&mut self,ready:bool,frame:f64,hud:f32){
        if self.ready(){return;}
        if !ready||!frame.is_finite()||frame<=0.||!hud.is_finite()||hud<0.{
            self.warm=0;self.len=0;return;
        }
        if self.warm<HUD_WARMUP{self.warm+=1;return;}
        self.hud[self.len]=hud as f64;self.interval[self.len]=frame;self.len+=1;
    }
    fn summarize(&self)->Option<[f64;4]>{
        if !self.ready(){return None;}
        let percentiles=|mut values:[f64;HUD_SAMPLES]|{
            values.sort_by(f64::total_cmp);
            [values[(HUD_SAMPLES*50).div_ceil(100)-1],values[(HUD_SAMPLES*95).div_ceil(100)-1]]
        };
        let h=percentiles(self.hud);let f=percentiles(self.interval);Some([h[0],h[1],f[0],f[1]])
    }
}

#[cfg(feature="qa-draw-breakdown")]
fn paired_steady_ready(ready:bool,sample:Option<crate::draw_breakdown::Sample>,frame:f64,hud:f32,draw:f32)->bool{
    ready&&sample.is_some()&&frame.is_finite()&&frame>0.
        &&hud.is_finite()&&hud>=0.&&draw.is_finite()&&draw>=0.
}

pub(super) struct Probe {
    root:PathBuf,pub entry:WorldEntry,scene:Scene,mode:char,began:Instant,done:bool,
    stamp:Option<(u32,u32,wgpu::PresentMode)>,stable:usize,pending:Option<Pending>,
    samples:Vec<Sample>,initial_draw:Option<(usize,usize,usize)>,steady_hud:SteadyHud,
    #[cfg(feature="qa-draw-breakdown")]
    draw_calibration:Option<crate::draw_breakdown::Calibration>,
    #[cfg(feature="qa-draw-breakdown")]
    steady_draw:crate::draw_breakdown::Steady,
}

impl Probe {
    pub fn from_env(partial:bool)->Result<Option<Self>,String> {
        let Some(root)=std::env::var_os("TECHCRAFT_QA_MALHA_AB_ROOT") else{return Ok(None);};
        let mode=match std::env::var("TECHCRAFT_QA_MALHA_AB_MODE").as_deref() {
            Ok("A") if !partial=>'A',Ok("B") if partial=>'B',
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
        #[cfg(feature="qa-draw-breakdown")]
        let draw_calibration=crate::draw_breakdown::permitted(&root,
            crate::launch_root::authenticated_general_root(if mode=='A'{"M-A"}else{"M-B"}))
            .then(crate::draw_breakdown::calibrate);
        Ok(Some(Self{root,entry,scene:Scene::new(),mode,began:Instant::now(),done:false,
            stamp:None,stable:0,pending:None,samples:Vec::with_capacity(ROUNDS),initial_draw:None,steady_hud:Default::default(),
            #[cfg(feature="qa-draw-breakdown")] draw_calibration,
            #[cfg(feature="qa-draw-breakdown")] steady_draw:Default::default(),
        }))
    }
    pub fn pending(&self)->bool {!self.done}
    #[cfg(feature="qa-draw-breakdown")]
    pub(super) fn draw_probe_enabled(&self)->bool{
        !self.done&&self.draw_calibration.is_some()&&!self.steady_draw.ready()
    }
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
        if let Some(gfx)=&app.gfx{let _=writeln!(out,"{}",gfx.qa_gpu_identity);}
        let _=writeln!(out,"faces_array={}",crate::mob_model::part_faces_direct_array() as u8);
        let _=writeln!(out,"hud_exato={}",crate::perf::hud_exact_runtime_enabled() as u8);
        #[cfg(feature="qa-visible-index-queue")]
        let _=writeln!(out,"visible_queue={}",crate::occlusion::visible_index_enabled() as u8);
        #[cfg(feature="qa-frustum-positive-mask")]
        let _=writeln!(out,"frustum_mask={}",crate::math::qa_frustum_mask_enabled() as u8);
        if let Some([h50,h95,f50,f95])=self.steady_hud.summarize(){
            let _=writeln!(out,"HUD_F3_STEADY_OK samples=120 warmup=60 cpu_hud_p50_ms={h50:.3} cpu_hud_p95_ms={h95:.3} interval_p50_ms={f50:.3} interval_p95_ms={f95:.3}");
        }
        #[cfg(feature="qa-draw-breakdown")]
        if let Some(calibration)=self.draw_calibration {
            let _=writeln!(out,"CPU draw: estágios independentes do mesmo F3 estável; acquire/submit/present podem esperar driver, não são tempos GPU.");
            if let Some(row)=crate::draw_breakdown::report(&self.steady_draw,calibration){let _=writeln!(out,"{row}");}
            else{let _=writeln!(out,"DRAW_CPU_BREAKDOWN_INCOMPLETE");}
        }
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
        let written=OpenOptions::new().create_new(true).write(true).open(self.root.join(scene::REPORT))
            .and_then(|mut f|f.write_all(out.as_bytes()));
        if let Some(gfx)=&app.gfx {
            gfx.window.set_title(if success&&written.is_ok(){"Medicao malha pronta — F3 e feche o jogo"}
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
        // The same contiguous stable samples feed HUD/F3 and CPU draw
        // when the authenticated diagnostic is active. A lost surface
        // resets both, not merely the draw columns.
        #[cfg(feature="qa-draw-breakdown")]
        let steady_ready=if self.draw_calibration.is_some(){
            paired_steady_ready(ready,app.last_draw.draw_cpu,dt_ms,cpu.hud_ms,cpu.draw_ms)
        }else{ready};
        #[cfg(not(feature="qa-draw-breakdown"))]
        let steady_ready=ready;
        if self.samples.is_empty(){self.steady_hud.observe(steady_ready,dt_ms,cpu.hud_ms);}
        #[cfg(feature="qa-draw-breakdown")]
        if self.samples.is_empty()&&self.draw_calibration.is_some(){
            self.steady_draw.observe(steady_ready,app.last_draw.draw_cpu,cpu.draw_ms);
        }
        if !ready {self.stable=0;return;}
        self.stable+=1;
        let required=if self.samples.is_empty(){HUD_WARMUP+HUD_SAMPLES}else{15};
        if self.stable<required||(self.samples.is_empty()&&!self.steady_hud.ready()){return;}
        #[cfg(feature="qa-draw-breakdown")]
        if self.samples.is_empty()&&self.draw_calibration.is_some()&&!self.steady_draw.ready(){return;}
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
    #[cfg(feature="qa-draw-breakdown")]
    #[test]
    fn mesh_ab_draw_and_hud_share_contiguous_ready_samples(){
        use crate::draw_breakdown::{Sample,Steady,Calibration};
        let mut hud=SteadyHud::default();let mut draw=Steady::default();
        let mut frame=|h:&mut SteadyHud,d:&mut Steady,valid:bool,s:Option<Sample>,dt:f64,hud_ms:f32,draw_ms:f32|{
            let ready=paired_steady_ready(valid,s,dt,hud_ms,draw_ms);
            h.observe(ready,dt,hud_ms);d.observe(ready,s,draw_ms);
        };
        for _ in 0..179{frame(&mut hud,&mut draw,true,Some(Sample([1;5])),6.,1.,2.);}
        assert!(!hud.ready()&&!draw.ready());
        frame(&mut hud,&mut draw,true,None,6.,1.,2.);
        for _ in 0..179{frame(&mut hud,&mut draw,true,Some(Sample([2;5])),7.,2.,3.);}
        assert!(!hud.ready()&&!draw.ready());
        frame(&mut hud,&mut draw,true,Some(Sample([2;5])),7.,f32::NAN,3.);
        for _ in 0..180{frame(&mut hud,&mut draw,true,Some(Sample([3;5])),8.,4.,5.);}
        assert!(hud.ready()&&draw.ready());
        assert_eq!(hud.summarize(),Some([4.,4.,8.,8.]));
        let r=crate::draw_breakdown::report(&draw,Calibration::default()).unwrap();
        assert!(r.contains("outer_draw_p50_ms=5.000000"));assert!(r.contains("write_buffers_p50_ms=0.000003"));
        println!("DRAW_HUD_PAIRED_WINDOW_OK samples=120 warmup=60 reset=2");
    }
    fn fake_probe()->Probe {
        let base=std::env::temp_dir().join("unused-ab-probe-not-written");
        let entry=WorldEntry{name:scene::NAME.into(),slug:"qa-malha-ab".into(),dir:base.clone(),
            save_path:base.join("mundo.dvxl"),seed:Some(scene::SEED),mode:None,size_bytes:0,modified_unix:None};
        Probe{root:base,entry,scene:Scene::new(),mode:'B',began:Instant::now(),done:false,
            stamp:None,stable:0,pending:None,samples:Vec::new(),initial_draw:None,steady_hud:Default::default(),
            #[cfg(feature="qa-draw-breakdown")] draw_calibration:None,
            #[cfg(feature="qa-draw-breakdown")] steady_draw:Default::default(),
        }
    }
    #[test]
    fn mesh_ab_gpu_identity_records_actual_backend_and_atlas(){
        let info=wgpu::AdapterInfo{name:"QA\nGPU".into(),vendor:0x10de,device:0x1234,device_type:wgpu::DeviceType::DiscreteGpu,
            driver:"QA driver".into(),driver_info:"1".into(),backend:wgpu::Backend::Dx12};
        let line=gpu_stamp(&info,2048,1054,1230);
        assert_eq!(line,"GPU_AB_IDENTITY backend=Dx12 type=DiscreteGpu vendor=000010de device=00001234 name=\"QA\\nGPU\" driver=\"QA driver\" driver_info=\"1\" max_layers=2048 required_layers=1054 allocated_layers=1230");
        assert_eq!(line.lines().count(),1);assert_ne!(line,gpu_stamp(&info,1024,996,1024));
        let mut other=info.clone();other.backend=wgpu::Backend::Vulkan;assert_ne!(line,gpu_stamp(&other,2048,1054,1230));
        other=info;other.driver_info="2".into();assert_ne!(line,gpu_stamp(&other,2048,1054,1230));
        println!("MESH_AB_GPU_IDENTITY_OK actual=1 backend=1 driver=1 atlas=1 escaped=1");
    }
    #[test]
    fn mesh_ab_hud_steady_raw_cpu_reset_exact_percentiles(){
        let mut h=SteadyHud::default();
        for _ in 0..90{h.observe(true,99.,99.);}
        h.observe(false,1.,1.);assert_eq!((h.warm,h.len),(0,0));
        for _ in 0..61{h.observe(true,7.,7.);}
        h.observe(true,7.,f32::NAN);assert_eq!((h.warm,h.len),(0,0));
        for _ in 0..HUD_WARMUP{h.observe(true,100.,100.);}
        for i in (1..=HUD_SAMPLES).rev(){h.observe(true,i as f64*2.,i as f32);}
        assert_eq!(h.summarize(),Some([60.,114.,120.,228.]));
        h.observe(false,0.,0.);assert_eq!(h.summarize(),Some([60.,114.,120.,228.]));
        println!("MESH_AB_STEADY_HUD_OK warmup=60 samples=120 reset=2 raw=1 p50=60 p95=114 frozen=1");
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
            samples:Vec::new(),initial_draw:None,steady_hud:Default::default(),
            #[cfg(feature="qa-draw-breakdown")] draw_calibration:None,
            #[cfg(feature="qa-draw-breakdown")] steady_draw:Default::default(),
        };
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
