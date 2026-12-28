//! Exclusive Map2 graphics-room launcher preflight. No runtime map registry,
 //! App input, map UI, native writer, or ordinary launch capability.
use super::*;
use crate::{block,chunk::{Chunk,ChunkPos},dimension::Dimension,math::{IVec3,Vec3},save,world::World};
pub const ARG:&str="--techcraft-map-graphics";
pub const MODE:&str="MG";
pub const LEAF:&str="qa-map-graphics";
pub const SEED:u64=815425;
const FLAG:&str="TECHCRAFT_QA_MAP_GRAPHICS";
const ROOT_MARK:&str="qa-map-graphics-root.txt";
const ROOM_MARK:&str="qa-map-graphics-room.txt";
const ROOM:&str="qa-map-graphics";
const MANIFEST:&str="map-graphics-manifest.txt";
const ROOM_BYTES:&[u8]=b"TECHCRAFT MAP GRAPHICS PREFLIGHT ROOM 1\nseed=815425\nno map runtime\n";
const MARK:[(IVec3,crate::block::BlockId);3]=[(IVec3::new(1,149,1),block::STONE),(IVec3::new(2,149,1),block::SAND),(IVec3::new(3,149,1),block::DEEPSLATE)];
const MAX_NATIVE:u64=8*1024*1024;
#[doc(hidden)]
pub fn fixture_bytes()->Vec<u8>{
    let mut w=World::new(SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{w.set_block_quiet(IVec3::new(x,149,z),block::STONE);}}
    for (p,b) in MARK{w.set_block_quiet(p,b);}
    let p=Vec3::new(4.5,150.,4.5);
    let player=save::PlayerSave::new(p,0.,0.,p,crate::survival::SurvivalState::new());
    save::game_to_bytes(&w,Some(&player),&HashMap::new())
}
#[doc(hidden)]
pub fn room_marker()->&'static [u8]{ROOM_BYTES}
#[derive(Clone,Debug)]
pub struct Capability{exe:PathBuf,root:PathBuf,source:String,exe_sha:String,native_sha:String}
impl Capability{
    pub fn root(&self)->&Path{&self.root}
    pub fn source(&self)->&str{&self.source}
    pub fn native_sha(&self)->&str{&self.native_sha}
    pub fn recheck(&self)->Result<(),Error>{
        let again=select_graphics(&self.exe,&std::env::current_dir().map_err(|_|Error::Cwd)?,&Env::process())?;
        if self.root!=again.root||self.source!=again.source||self.exe_sha!=again.exe_sha||self.native_sha!=again.native_sha{return Err(Error::Marker);}
        Ok(())
    }
}
fn exact_children(path:&Path,names:&[&str])->Result<(),Error>{
    let mut entries=fs::read_dir(path).map_err(|_|Error::Tree)?.map(|e|e.map(|v|v.file_name())).collect::<Result<Vec<_>,_>>().map_err(|_|Error::Tree)?;
    entries.sort();let mut expected=names.iter().map(|n|OsString::from(*n)).collect::<Vec<_>>();expected.sort();
    if entries!=expected{return Err(Error::Tree);}Ok(())
}
fn strict_manifest(raw:&[u8])->Result<(String,String,String),Error>{
    let s=std::str::from_utf8(raw).map_err(|_|Error::Manifest)?;
    let lines=s.split_terminator('\n').collect::<Vec<_>>();
    if lines.len()!=6||lines[0]!="TECHCRAFT MAP GRAPHICS MANIFEST 1"||lines[4]!="seed=815425"||lines[5]!="updater=off"{return Err(Error::Manifest);}
    let field=|i:usize,k:&str,n:usize|lines[i].strip_prefix(k).filter(|v|hex(v,n)&&v.bytes().all(|b|!b.is_ascii_uppercase())).map(str::to_owned).ok_or(Error::Manifest);
    let source=field(1,"source=",40)?;let exe=field(2,"exe_sha256=",64)?;let native=field(3,"native_sha256=",64)?;
    let exact=format!("TECHCRAFT MAP GRAPHICS MANIFEST 1\nsource={source}\nexe_sha256={exe}\nnative_sha256={native}\nseed=815425\nupdater=off\n");
    if raw!=exact.as_bytes(){return Err(Error::Manifest);}Ok((source,exe,native))
}
fn select_graphics(exe:&Path,cwd:&Path,env:&Env)->Result<Capability,Error>{
    // Disjoint from every normal or general package mode; no fallback.
    if !env.value(MODE_ENV,MODE)||!env.value(FLAG,"1")||!env.value("TECHCRAFT_UPDATE_URL","off")
        ||!["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT"].iter().all(|n|env.value(n,"off"))
        ||env.qa_keys().any(|k|k!=FLAG)||PERF_FLAGS.iter().any(|f|env.present(f))
        ||["TECHCRAFT_JAVA_REF","TECHCRAFT_NASCENTES_NOVO_MUNDO","TECHCRAFT_NASCENTES_RUNTIME_SESSION","TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","TECHCRAFT_END_NAVIO_EXIGIR"].iter().any(|n|env.present(n)){return Err(Error::Flags);}
    let root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or(Error::Root)?;
    if root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err(Error::Root);}
    real(exe,false)?;real(cwd,true)?;real(&root,true)?;real(root.parent().ok_or(Error::Root)?,true)?;
    let exe=canonical(exe)?;let package=exe.parent().ok_or(Error::Root)?;
    let root=canonical(&root)?;if root!=package.join(LEAF)||canonical(cwd)?!=root{return Err(Error::Root);}
    // Exact, read-only disposable tree. Old Map2 marker/tree and ordinary
    // worlds, extra files, links/reparse, other seed or stale bytes refuse.
    let worlds=root.join("mundos");let room=worlds.join(ROOM);let native=room.join("mundo.dvxl");
    real(&worlds,true)?;real(&room,true)?;real(&native,false)?;
    exact_children(&root,&[ROOT_MARK,"mundos"])?;exact_children(&worlds,&[ROOM])?;exact_children(&room,&[ROOM_MARK,"mundo.dvxl"])?;
    if canonical(&native)?!=native||read(&room.join(ROOM_MARK),256)?!=ROOM_BYTES{return Err(Error::Marker);}
    let manifest=read(&package.join(MANIFEST),1024)?;let(source,exe_sha,native_sha)=strict_manifest(&manifest)?;
    if sha256_hex(&read(&exe,MAX_HASH_FILE)?)!=exe_sha{return Err(Error::Manifest);}
    if read(&package.join("atualizador.txt"),64)?!=b"off\n"{return Err(Error::Updater);}
    let marker=format!("TECHCRAFT MAP GRAPHICS ROOT 1\nmode=MG\nsource={source}\nexe_sha256={exe_sha}\nnative_sha256={native_sha}\nrelative={LEAF}\n");
    if read(&root.join(ROOT_MARK),1024)?!=marker.as_bytes(){return Err(Error::Marker);}
    let bytes=read(&native,MAX_NATIVE)?;
    if sha256_hex(&bytes)!=native_sha||bytes!=fixture_bytes(){return Err(Error::Marker);}
    let saved=save::game_from_bytes(&bytes).map_err(|_|Error::Marker)?;
    if saved.base_seed!=SEED||saved.world.seed!=SEED||saved.dimension!=Dimension::Overworld||MARK.iter().any(|(p,b)|!saved.world.is_resident(*p)||saved.world.get_block(*p)!=*b){return Err(Error::Marker);}
    if crate::item::ItemRegistry::new().ids().any(|id|matches!(id.0,65000..=65002)){return Err(Error::Marker);}
    Ok(Capability{exe,root,source,exe_sha,native_sha})
}
pub fn validate_process()->Result<Capability,Error>{
    select_graphics(&std::env::current_exe().map_err(|_|Error::Path)?,&std::env::current_dir().map_err(|_|Error::Cwd)?,&Env::process())
}

mod window{
    use super::*;
    use std::sync::Arc;
    use wgpu as g;
    use winit::{application::ApplicationHandler,event::WindowEvent,event_loop::{ActiveEventLoop,EventLoop},window::{Window,WindowId}};
    struct Surface{window:Arc<Window>,surface:g::Surface<'static>,device:g::Device,queue:g::Queue,config:g::SurfaceConfiguration}
    impl Surface{
        fn new(window:Arc<Window>)->Result<Self,String>{
            let instance=g::Instance::new(g::InstanceDescriptor{backends:if cfg!(windows){g::Backends::DX12}else{g::Backends::VULKAN},..Default::default()});
            let surface=instance.create_surface(window.clone()).map_err(|e|e.to_string())?;
            let adapter=pollster::block_on(instance.request_adapter(&g::RequestAdapterOptions{power_preference:g::PowerPreference::LowPower,compatible_surface:Some(&surface),force_fallback_adapter:false})).ok_or("No graphics adapter")?;
            let info=adapter.get_info();println!("MAP_GRAPHICS_ADAPTER {:?}",info);
            let(device,queue)=pollster::block_on(adapter.request_device(&g::DeviceDescriptor{label:Some("Map graphics capability only"),required_features:g::Features::empty(),required_limits:g::Limits::downlevel_defaults(),memory_hints:Default::default()},None)).map_err(|e|e.to_string())?;
            let size=window.inner_size();let caps=surface.get_capabilities(&adapter);
            let format=*caps.formats.first().ok_or("No surface format")?;
            let config=g::SurfaceConfiguration{usage:g::TextureUsages::RENDER_ATTACHMENT,format,width:size.width.max(1),height:size.height.max(1),present_mode:g::PresentMode::Fifo,alpha_mode:*caps.alpha_modes.first().ok_or("No alpha mode")?,view_formats:vec![],desired_maximum_frame_latency:2};
            surface.configure(&device,&config);
            Ok(Self{window,surface,device,queue,config})
        }
        fn present(&self)->Result<(),String>{
            let tex=self.surface.get_current_texture().map_err(|e|e.to_string())?;
            let view=tex.texture.create_view(&Default::default());let mut encoder=self.device.create_command_encoder(&Default::default());
            {let _pass=encoder.begin_render_pass(&g::RenderPassDescriptor{label:Some("QA capability placeholder; no map UI"),color_attachments:&[Some(g::RenderPassColorAttachment{view:&view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Clear(g::Color{r:0.08,g:0.18,b:0.24,a:1.0}),store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});}
            self.queue.submit(Some(encoder.finish()));tex.present();self.device.poll(g::Maintain::Wait);
            Ok(())
        }
    }
    struct State{cap:Capability,surface:Option<Surface>,error:Option<String>,presented:bool}
    impl State{fn stop(&mut self,e:&ActiveEventLoop,err:String){self.error=Some(err);e.exit();}}
    impl ApplicationHandler for State{
        fn resumed(&mut self,e:&ActiveEventLoop){
            if self.surface.is_some(){return;}
            if let Err(err)=self.cap.recheck(){self.stop(e,format!("Stale graphics capability: {err:?}"));return;}
            let attrs=Window::default_attributes().with_title("TechCraft QA MAPA - autorizacao grafica; SEM interface jogavel").with_inner_size(winit::dpi::LogicalSize::new(640,400));
            let window=match e.create_window(attrs){Ok(w)=>Arc::new(w),Err(err)=>{self.stop(e,err.to_string());return;}};
            match Surface::new(window){Ok(gfx)=>{gfx.window.request_redraw();self.surface=Some(gfx)},Err(err)=>self.stop(e,err)}
        }
        fn window_event(&mut self,e:&ActiveEventLoop,_:WindowId,event:WindowEvent){
            match event{
                WindowEvent::CloseRequested=>e.exit(),
                WindowEvent::Resized(size)=>{if let Some(gfx)=self.surface.as_mut(){if size.width>0&&size.height>0{gfx.config.width=size.width;gfx.config.height=size.height;gfx.surface.configure(&gfx.device,&gfx.config);gfx.window.request_redraw();}}}
                WindowEvent::RedrawRequested=>{
                    if let Err(err)=self.cap.recheck(){self.stop(e,format!("Stale graphics capability: {err:?}"));return;}
                    if let Some(gfx)=self.surface.as_ref(){
                        if let Err(err)=gfx.present(){self.stop(e,err);return;}
                        if !self.presented{self.presented=true;println!("MAP_GRAPHICS_FIRST_FRAME_OK mode=MG seed=815425 present=1 runtime_map_registry=0 app_input=0 map_ui=0 save_write=0 native_sha={} source={}",self.cap.native_sha(),self.cap.source());}
                    }
                }
                _=>{}
            }
        }
    }
    pub(super) fn run(cap:Capability)->Result<(),String>{
        let e=EventLoop::new().map_err(|e|e.to_string())?;
        let mut state=State{cap,surface:None,error:None,presented:false};
        e.run_app(&mut state).map_err(|e|e.to_string())?;
        if let Some(error)=state.error{return Err(error);}
        if !state.presented{return Err("Graphics room closed before actual frame".into());}Ok(())
    }
}
pub fn run_window(cap:Capability)->Result<(),String>{window::run(cap)}
