//! Exclusive MGR actual native saved map reader. No App or save writer.
//! Scope identity and observed current save digest are separate. Integrity
//! checks are not a secret signature or external rollback protection.
use super::*;
use crate::{cartography_item_carrier::MapItemIds,cartography_table_session::Stack,
    cartography_core::MapId,cartography_raster_rgba::{self as rgba,RGBA_BYTES},
    item::ItemRegistry,save::cartography_native_qa as carrier};
#[cfg(feature="qa-cartography-graphics-runtime")]
pub const ARG:&str="--techcraft-map-runtime";
const MODE:&str="MGR";
const LEAF:&str="qa-map-runtime";
const FLAG:&str="TECHCRAFT_QA_MAP_RUNTIME";
const MANIFEST:&str="map-runtime-manifest.txt";
const ROOT_MARK:&str="qa-map-runtime-root.txt";
const ROOM_MARK:&str="qa-map-runtime-room.txt";
const ROOM_BYTES:&[u8]=b"TECHCRAFT MAP RUNTIME ROOM 1\nseed=815426\nread-only native map carrier\n";
const MAX_SAVE:u64=64*1024*1024;
/// Private registry permit: only immutable scope preflight or the explicit
/// disposable fixture author can mint. Never used by ordinary registry.
pub(crate) struct RegistryPermit{_private:()}
#[cfg(feature="qa-cartography-graphics-runtime")]
#[derive(Clone,Debug,PartialEq,Eq)]
struct Identity{exe:PathBuf,root:PathBuf,save:PathBuf,source:String,exe_sha:String}
#[cfg(feature="qa-cartography-graphics-runtime")]
struct Source{map_id:MapId,item:u16,count:u8,pixels:Box<[u8]>,store_sha:String}
#[cfg(feature="qa-cartography-graphics-runtime")]
pub struct Capability{identity:Identity,observed_sha:String,source:Source}
fn exact_children(path:&Path,names:&[&str])->Result<(),Error>{
    let mut entries=fs::read_dir(path).map_err(|_|Error::Tree)?.map(|e|e.map(|v|v.file_name())).collect::<Result<Vec<_>,_>>().map_err(|_|Error::Tree)?;
    entries.sort();let mut expected=names.iter().map(|n|OsString::from(*n)).collect::<Vec<_>>();expected.sort();
    if entries!=expected{return Err(Error::Tree);}Ok(())
}
fn strict_manifest(raw:&[u8])->Result<(String,String),Error>{
    let s=std::str::from_utf8(raw).map_err(|_|Error::Manifest)?;
    let lines=s.split_terminator('\n').collect::<Vec<_>>();
    if lines.len()!=5||lines[0]!="TECHCRAFT MAP RUNTIME MANIFEST 1"||lines[3]!="seed=815426"||lines[4]!="updater=off"{return Err(Error::Manifest);}
    let field=|i:usize,k:&str,n:usize|lines[i].strip_prefix(k).filter(|v|hex(v,n)&&v.bytes().all(|b|!b.is_ascii_uppercase())).map(str::to_owned).ok_or(Error::Manifest);
    let source=field(1,"source=",40)?;let exe=field(2,"exe_sha256=",64)?;
    let exact=format!("TECHCRAFT MAP RUNTIME MANIFEST 1\nsource={source}\nexe_sha256={exe}\nseed=815426\nupdater=off\n");
    if raw!=exact.as_bytes(){return Err(Error::Manifest);}Ok((source,exe))
}
#[cfg(feature="qa-cartography-graphics-runtime")]
fn immutable_identity(exe:&Path,cwd:&Path,env:&Env)->Result<Identity,Error>{
    if !env.value(MODE_ENV,MODE)||!env.value(FLAG,"1")||!env.value("TECHCRAFT_UPDATE_URL","off")
        ||!["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT"].iter().all(|n|env.value(n,"off"))
        ||env.qa_keys().any(|k|k!=FLAG)||PERF_FLAGS.iter().any(|f|env.present(f))
        ||["TECHCRAFT_JAVA_REF","TECHCRAFT_NASCENTES_NOVO_MUNDO","TECHCRAFT_NASCENTES_RUNTIME_SESSION","TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","TECHCRAFT_END_NAVIO_EXIGIR"].iter().any(|n|env.present(n)){return Err(Error::Flags);}
    let root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or(Error::Root)?;
    if root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err(Error::Root);}
    real(exe,false)?;real(cwd,true)?;real(&root,true)?;real(root.parent().ok_or(Error::Root)?,true)?;
    let exe=canonical(exe)?;let root=canonical(&root)?;let package=exe.parent().ok_or(Error::Root)?;
    if root!=package.join(LEAF)||canonical(cwd)?!=root{return Err(Error::Root);}
    let worlds=root.join("mundos");let room=worlds.join(LEAF);let save=room.join("mundo.dvxl");
    real(&worlds,true)?;real(&room,true)?;real(&save,false)?;
    exact_children(&root,&[ROOT_MARK,"mundos"])?;exact_children(&worlds,&[LEAF])?;exact_children(&room,&[ROOM_MARK,"mundo.dvxl"])?;
    if canonical(&save)?!=save||read(&room.join(ROOM_MARK),256)?!=ROOM_BYTES{return Err(Error::Marker);}
    let(source,exe_sha)=strict_manifest(&read(&package.join(MANIFEST),1024)?)?;
    if sha256_hex(&read(&exe,MAX_HASH_FILE)?)!=exe_sha{return Err(Error::Manifest);}
    if read(&package.join("atualizador.txt"),64)?!=b"off\n"{return Err(Error::Updater);}
    let marker=format!("TECHCRAFT MAP RUNTIME ROOT 1\nmode=MGR\nsource={source}\nexe_sha256={exe_sha}\nseed=815426\nrelative={LEAF}\n");
    if read(&root.join(ROOT_MARK),1024)?!=marker.as_bytes(){return Err(Error::Marker);}
    Ok(Identity{exe,root,save,source,exe_sha})
}
fn assert_private_registry()->Result<(),Error>{
    if ItemRegistry::new().ids().any(|id|matches!(id.0,65000..=65002)){return Err(Error::Marker);}Ok(())
}
#[cfg(feature="qa-cartography-graphics-runtime")]
fn decode_source(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,permit:&RegistryPermit)->Result<Source,Error>{
    let loaded=carrier::graphics_open(bytes,registry,ids,permit).map_err(|_|Error::Marker)?;
    let player=loaded.game.player.as_ref().ok_or(Error::Marker)?;
    if player.survival.inventory.selected!=0||!loaded.live_drops.is_empty(){return Err(Error::Marker);}
    let native=player.survival.inventory.held().ok_or(Error::Marker)?;
    let Ok(Some(Stack::Map(row)))=ids.model_stack(native,&loaded.maps,registry)else{return Err(Error::Marker);};
    if row.count.get()!=1||native.item.0!=65000||row.id.value()!=0{return Err(Error::Marker);}
    let before=loaded.maps.encode();let mut pixels=vec![0;RGBA_BYTES];
    rgba::convert_map(&loaded.maps,row.id,&mut pixels).map_err(|_|Error::Marker)?;
    if pixels.iter().all(|&p|p==0)||loaded.maps.encode()!=before{return Err(Error::Marker);}
    Ok(Source{map_id:row.id,item:native.item.0,count:row.count.get(),pixels:pixels.into_boxed_slice(),store_sha:sha256_hex(&before)})
}
#[cfg(feature="qa-cartography-graphics-runtime")]
pub fn validate_process()->Result<Capability,Error>{
    let identity=immutable_identity(&std::env::current_exe().map_err(|_|Error::Path)?,&std::env::current_dir().map_err(|_|Error::Cwd)?,&Env::process())?;
    let bytes=read(&identity.save,MAX_SAVE)?;
    if !bytes.starts_with(b"MCQ2"){return Err(Error::Marker);} // no DVXL bootstrap
    let observed_sha=sha256_hex(&bytes);
    assert_private_registry()?;
    let permit=RegistryPermit{_private:()};let(registry,ids)=ItemRegistry::cartography_runtime_registry(&permit);
    let source=decode_source(&bytes,&registry,ids,&permit)?;
    let cap=Capability{identity,observed_sha,source};
    cap.recheck()?;Ok(cap)
}
#[cfg(feature="qa-cartography-graphics-runtime")]
impl Capability{
    fn recheck(&self)->Result<(),Error>{
        let identity=immutable_identity(&self.identity.exe,&std::env::current_dir().map_err(|_|Error::Cwd)?,&Env::process())?;
        if identity!=self.identity||sha256_hex(&read(&identity.save,MAX_SAVE)?)!=self.observed_sha{return Err(Error::Marker);}
        Ok(())
    }
}
/// Explicit disposable author. Returns bytes only; called by an example
/// which writes stdout, never a game save or live authority.
#[cfg(feature="qa-cartography-graphics-runtime")]
#[doc(hidden)]
pub fn author_witness(kind:&str)->Result<Vec<u8>,String>{
    assert_private_registry().map_err(|e|format!("{e:?}"))?;
    let permit=RegistryPermit{_private:()};let(registry,ids)=ItemRegistry::cartography_runtime_registry(&permit);
    let(native,outer,stripped)=carrier::graphics_author_fixture(&registry,ids,&permit).map_err(|e|format!("{e:?}"))?;
    match kind{"native"=>Ok(native),"outer"=>Ok(outer),"stripped"=>Ok(stripped),_=>Err("Unknown author witness".into())}
}

#[cfg(feature="qa-cartography-graphics-runtime")]
mod window{
    use super::*;
    use std::{sync::Arc,time::{Duration,Instant}};
    use wgpu as g;
    use winit::{application::ApplicationHandler,event::WindowEvent,event_loop::{ActiveEventLoop,ControlFlow,EventLoop},window::{Window,WindowId}};
    const SHADER:&str=r#"
struct Out { @builtin(position) pos:vec4<f32>, @location(0) uv:vec2<f32> };
@group(0) @binding(0) var image:texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) n:u32)->Out{
 var xy=array<vec2<f32>,3>(vec2(-1.,1.),vec2(-1.,-3.),vec2(3.,1.));
 let p=xy[n];return Out(vec4(p,0.,1.),vec2((p.x+1.)*.5,(1.-p.y)*.5));
}
@fragment fn fs(input:Out)->@location(0) vec4<f32>{
 let dim=textureDimensions(image);let ij=min(vec2<i32>(clamp(input.uv,vec2<f32>(0.,0.),vec2<f32>(1.,1.))*vec2<f32>(dim)),vec2<i32>(dim)-vec2<i32>(1,1));
 return textureLoad(image,ij,0);
}"#;
    struct Raster{bind:g::BindGroup,pipeline:g::RenderPipeline}
    impl Raster{
        fn new(device:&g::Device,queue:&g::Queue,format:g::TextureFormat,source:&Source)->Result<Self,String>{
            let size=g::Extent3d{width:128,height:128,depth_or_array_layers:1};
            let image=device.create_texture(&g::TextureDescriptor{label:Some("MGR native saved MapId pixels"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST,view_formats:&[]});
            let view=image.create_view(&Default::default());
            queue.write_texture(g::ImageCopyTexture{texture:&image,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},&source.pixels,g::ImageDataLayout{offset:0,bytes_per_row:Some(512),rows_per_image:Some(128)},size);
            let layout=device.create_bind_group_layout(&g::BindGroupLayoutDescriptor{label:None,entries:&[g::BindGroupLayoutEntry{binding:0,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Texture{sample_type:g::TextureSampleType::Float{filterable:false},view_dimension:g::TextureViewDimension::D2,multisampled:false},count:None}]});
            let bind=device.create_bind_group(&g::BindGroupDescriptor{label:None,layout:&layout,entries:&[g::BindGroupEntry{binding:0,resource:g::BindingResource::TextureView(&view)}]});
            let pl=device.create_pipeline_layout(&g::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
            let shader=device.create_shader_module(g::ShaderModuleDescriptor{label:None,source:g::ShaderSource::Wgsl(SHADER.into())});
            let make=|format|device.create_render_pipeline(&g::RenderPipelineDescriptor{label:None,layout:Some(&pl),vertex:g::VertexState{module:&shader,entry_point:"vs",compilation_options:Default::default(),buffers:&[]},fragment:Some(g::FragmentState{module:&shader,entry_point:"fs",compilation_options:Default::default(),targets:&[Some(g::ColorTargetState{format,blend:None,write_mask:g::ColorWrites::ALL})]}),primitive:g::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
            let pipeline=make(format);
            let readpipe=make(g::TextureFormat::Rgba8Unorm);
            let target=device.create_texture(&g::TextureDescriptor{label:None,size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::RENDER_ATTACHMENT|g::TextureUsages::COPY_SRC,view_formats:&[]});
            let read=device.create_buffer(&g::BufferDescriptor{label:None,size:RGBA_BYTES as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
            let mut enc=device.create_command_encoder(&Default::default());let target_view=target.create_view(&Default::default());Self::draw_to(&mut enc,&target_view,&readpipe,&bind);
            enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:&target,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&read,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(512),rows_per_image:Some(128)}},size);
            queue.submit(Some(enc.finish()));let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move |r|{let _=tx.send(r);});device.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
            let actual=slice.get_mapped_range();if &*actual!=source.pixels.as_ref(){return Err("MGR native saved map readback mismatch".into());}
            let hash=sha256_hex(&actual);drop(actual);read.unmap();
            println!("MGR_NATIVE_MAP_READBACK_OK native_id={} item={} count={} pixels=16384 bytes=65536 rgba_sha={} store_sha={} actual_saved_map=1 synthetic_draw=0 map_alloc_on_draw=0",source.map_id.value(),source.item,source.count,hash,source.store_sha);
            Ok(Self{bind,pipeline})
        }
        fn draw_to(enc:&mut g::CommandEncoder,view:&g::TextureView,pipeline:&g::RenderPipeline,bind:&g::BindGroup){
            let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:Some("Native saved MapId read-only"),color_attachments:&[Some(g::RenderPassColorAttachment{view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Clear(g::Color{r:1.,g:0.,b:1.,a:1.}),store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(pipeline);pass.set_bind_group(0,bind,&[]);pass.draw(0..3,0..1);
        }
    }
    struct Surface{window:Arc<Window>,surface:g::Surface<'static>,device:g::Device,queue:g::Queue,config:g::SurfaceConfiguration,raster:Raster}
    impl Surface{
        fn new(window:Arc<Window>,source:&Source)->Result<Self,String>{
            let instance=g::Instance::new(g::InstanceDescriptor{backends:if cfg!(windows){g::Backends::DX12}else{g::Backends::VULKAN},..Default::default()});
            let surface=instance.create_surface(window.clone()).map_err(|e|e.to_string())?;
            let adapter=pollster::block_on(instance.request_adapter(&g::RequestAdapterOptions{power_preference:g::PowerPreference::LowPower,compatible_surface:Some(&surface),force_fallback_adapter:false})).ok_or("No MGR graphics adapter")?;
            println!("MGR_GPU_ADAPTER {:?}",adapter.get_info());
            let(device,queue)=pollster::block_on(adapter.request_device(&g::DeviceDescriptor{label:Some("MGR read-only native map"),required_features:g::Features::empty(),required_limits:g::Limits::downlevel_defaults(),memory_hints:Default::default()},None)).map_err(|e|e.to_string())?;
            let size=window.inner_size();let caps=surface.get_capabilities(&adapter);let format=*caps.formats.first().ok_or("No surface format")?;
            let config=g::SurfaceConfiguration{usage:g::TextureUsages::RENDER_ATTACHMENT,format,width:size.width.max(1),height:size.height.max(1),present_mode:g::PresentMode::Fifo,alpha_mode:*caps.alpha_modes.first().ok_or("No alpha mode")?,view_formats:vec![],desired_maximum_frame_latency:2};
            surface.configure(&device,&config);
            let raster=Raster::new(&device,&queue,format,source)?;
            Ok(Self{window,surface,device,queue,config,raster})
        }
        fn present(&self)->Result<(),String>{
            let tex=self.surface.get_current_texture().map_err(|e|e.to_string())?;
            let view=tex.texture.create_view(&Default::default());let mut encoder=self.device.create_command_encoder(&Default::default());
            Raster::draw_to(&mut encoder,&view,&self.raster.pipeline,&self.raster.bind);
            self.queue.submit(Some(encoder.finish()));tex.present();self.device.poll(g::Maintain::Wait);Ok(())
        }
    }
    struct State{cap:Capability,surface:Option<Surface>,error:Option<String>,presented:bool,next_check:Instant}
    impl State{fn stop(&mut self,e:&ActiveEventLoop,err:String){self.error=Some(err);e.exit();}}
    impl ApplicationHandler for State{
        fn resumed(&mut self,e:&ActiveEventLoop){
            if self.surface.is_some(){return;}
            if let Err(err)=self.cap.recheck(){self.stop(e,format!("MGR_STALE_BEFORE_DRAW {err:?}"));return;}
            let title=format!("TechCraft MGR QA - MapId {} salvo - somente leitura - SEM jogo",self.cap.source.map_id.value());
            let attrs=Window::default_attributes().with_title(title).with_inner_size(winit::dpi::LogicalSize::new(512,512));
            let window=match e.create_window(attrs){Ok(w)=>Arc::new(w),Err(err)=>{self.stop(e,err.to_string());return;}};
            match Surface::new(window,&self.cap.source){Ok(gfx)=>{gfx.window.request_redraw();self.surface=Some(gfx)},Err(err)=>self.stop(e,err)}
        }
        fn window_event(&mut self,e:&ActiveEventLoop,_:WindowId,event:WindowEvent){
            match event{
                WindowEvent::CloseRequested=>e.exit(),
                WindowEvent::Resized(size)=>{if let Some(gfx)=self.surface.as_mut(){if size.width>0&&size.height>0{gfx.config.width=size.width;gfx.config.height=size.height;gfx.surface.configure(&gfx.device,&gfx.config);gfx.window.request_redraw();}}}
                WindowEvent::RedrawRequested=>{
                    if let Err(err)=self.cap.recheck(){self.stop(e,format!("MGR_STALE_BEFORE_DRAW {err:?}"));return;}
                    if let Some(gfx)=self.surface.as_ref(){
                        if let Err(err)=gfx.present(){self.stop(e,err);return;}
                        if !self.presented{self.presented=true;println!("MGR_NATIVE_MAP_VISIBLE_OK actual_surface=1 native_saved_map=1 native_id={} item={} count={} save_sha={} source={} input_commit=0 save_write=0 full_app=0",self.cap.source.map_id.value(),self.cap.source.item,self.cap.source.count,self.cap.observed_sha,self.cap.identity.source);}
                    }
                    self.next_check=Instant::now()+Duration::from_millis(400);
                }
                _=>{}
            }
        }
        fn about_to_wait(&mut self,e:&ActiveEventLoop){
            if self.surface.is_some()&&Instant::now()>=self.next_check{
                if let Some(gfx)=&self.surface{gfx.window.request_redraw();}
                self.next_check=Instant::now()+Duration::from_millis(400);
            }
            e.set_control_flow(ControlFlow::WaitUntil(self.next_check));
        }
    }
    pub(super) fn run(cap:Capability)->Result<(),String>{
        let e=EventLoop::new().map_err(|e|e.to_string())?;
        let mut state=State{cap,surface:None,error:None,presented:false,next_check:Instant::now()+Duration::from_millis(400)};
        e.run_app(&mut state).map_err(|e|e.to_string())?;
        if let Some(error)=state.error{return Err(error);}
        if !state.presented{return Err("MGR closed before real presentation".into());}Ok(())
    }
}
#[cfg(feature="qa-cartography-graphics-runtime")]
pub fn run_window(cap:Capability)->Result<(),String>{window::run(cap)}

#[cfg(feature="qa-cartography-app-readonly")]
#[path="map_app_readonly.rs"]
pub mod app_readonly;

#[cfg(feature="qa-cartography-app-transaction")]
#[path="map_app_transaction.rs"]
pub mod app_transaction;

#[cfg(feature="qa-cartography-app-craft")]
#[path="map_app_craft.rs"]
pub mod app_craft;

#[cfg(feature="qa-cartography-app-exploration")]
#[path="map_app_exploration.rs"]
pub mod app_exploration;

#[cfg(feature="qa-cartography-app-live")]
#[path="map_app_live.rs"]
pub mod app_live;

#[cfg(feature="qa-cartography-app-live-craft")]
#[path="map_app_live_craft.rs"]
pub mod app_live_craft;
