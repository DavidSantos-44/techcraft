//! Dedicated MGA real App/Gfx read-only visualization. Never delegates the
//! ordinary ApplicationHandler, init_shell, update, stream, save or inputs.
use super::*;
use crate::{launch_root::map_runtime::app_readonly::Capability,
    cartography_core::MapStore,cartography_item_carrier::MapItemIds,
    cartography_table_session::Stack,cartography_raster_rgba::{self as rgba,RGBA_BYTES}};
use wgpu as g;
pub(super) struct Initial{pub(super) world:World,pub(super) player:save::PlayerSave,pub(super) registry:ItemRegistry,pub(super) maps:MapStore,pub(super) ids:MapItemIds,pub(super) seed:u64}
pub(super) struct Maps{pub(super) maps:MapStore,pub(super) ids:MapItemIds}
struct Selected{pixels:Box<[u8]>,id:u32,store_sha:String}
fn selected(app:&App)->Result<Selected,String>{
    let rows=app.map_app_readonly.as_ref().ok_or("No private MGA rows")?;
    let stack=app.survival.inventory.held().ok_or("No native held map")?;
    let Ok(Some(Stack::Map(row)))=rows.ids.model_stack(stack,&rows.maps,&app.items)else{return Err("Noncanonical native held map".into());};
    if app.survival.inventory.selected!=0||stack.item.0!=65000||row.count.get()!=1||row.id.value()!=0{return Err("Wrong selected native identity".into());}
    let before=rows.maps.encode();let mut pixels=vec![0;RGBA_BYTES];
    rgba::convert_map(&rows.maps,row.id,&mut pixels).map_err(|e|format!("{e:?}"))?;
    if rows.maps.encode()!=before{return Err("Map render changed source".into());}
    Ok(Selected{pixels:pixels.into_boxed_slice(),id:row.id.value(),store_sha:crate::updater::sha256_hex(&before)})
}
fn frozen(app:&App,cap:&Capability)->Result<(),String>{
    if app.current_world.is_some()||!app.inactive.is_empty()||app.world.chunk_count()!=1||app.base_seed!=815426||app.streamer.active_count()!=0
        ||!app.generation.is_dormant_map_readonly()||!app.meshing.is_dormant_map_readonly()
        ||!app.mesh_queue.is_empty()||!app.mesh_ready.is_empty()||!app.mesh_queued.is_empty()||!app.recipes.is_empty()
        ||!app.keys.is_empty()||app.mouse_left||app.mouse_right||app.grabbed||!app.furnaces.is_empty()||!app.chests.is_empty()||!app.drops.is_empty(){
        return Err("MGA frozen native state/worker contract changed".into());
    }
    let rows=app.map_app_readonly.as_ref().ok_or("Missing MGA store")?;
    let p=save::PlayerSave::new(app.player.pos,app.player.yaw,app.player.pitch,app.spawn,app.survival.clone());
    cap.check_snapshot(&app.world,&p,&app.chests,&app.drops,&rows.maps,&app.items,rows.ids).map_err(|e|format!("MGA_STALE_OR_NATIVE_STATE {e:?}"))
}
#[derive(Clone,Copy,Debug)]
struct Rect{x:u32,y:u32,w:u32,h:u32}
fn layout(width:u32,height:u32)->Result<(Rect,Rect),String>{
    if width<400||height<300{return Err("MGA surface too small for exact visible map".into());}
    let aspect=width as f32/height as f32;
    let (x0,y0,x1,y1)=crate::hud::map_app_readonly_hotbar_rect(aspect,0).ok_or("MGA requires local-assets-off fallback hotbar")?;
    let left=((x0+1.)*0.5*width as f32).ceil()as u32;let right=((x1+1.)*0.5*width as f32).floor()as u32;
    let top=((1.-y1)*0.5*height as f32).ceil()as u32;let bottom=((1.-y0)*0.5*height as f32).floor()as u32;
    let available=(right-left).min(bottom-top).saturating_sub(4);
    let side=[64,32,16,8].into_iter().find(|&s|s<=available).ok_or("MGA selected slot too small")?;
    let slot=Rect{x:left+(right-left-side)/2,y:top+(bottom-top-side)/2,w:side,h:side};
    let panel=Rect{x:width-148,y:28,w:128,h:128};
    assert!(slot.x>=left&&slot.y>=top&&slot.x+slot.w<=right&&slot.y+slot.h<=bottom);
    assert!(panel.x+panel.w<=width&&panel.y+panel.h<=height);
    Ok((slot,panel))
}
const SHADER:&str=r#"
struct Rect { data:vec4<u32> };
@group(0) @binding(0) var image:texture_2d<f32>;
@group(0) @binding(1) var<uniform> rect:Rect;
const SRGB:bool=SRGB_CONST;
@vertex fn vs(@builtin(vertex_index) n:u32)->@builtin(position) vec4<f32>{
 var xy=array<vec2<f32>,3>(vec2(-1.,1.),vec2(-1.,-3.),vec2(3.,1.));
 return vec4(xy[n],0.,1.);
}
@fragment fn fs(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{
 let rel=vec2<u32>(p.xy)-rect.data.xy;
 let texel=min(((rel*2u+vec2<u32>(1u,1u))*128u)/(rect.data.zw*2u),vec2<u32>(127u,127u));
 let c=textureLoad(image,vec2<i32>(texel),0);
 if SRGB {
   let v=select(c.rgb/12.92,pow((c.rgb+vec3<f32>(0.055))/1.055,vec3<f32>(2.4)),c.rgb>vec3<f32>(0.04045));
   return vec4(v,c.a);
 }
 return c;
}"#;
pub(super) struct Overlay{pipeline:g::RenderPipeline,bind:[g::BindGroup;2],uniforms:[g::Buffer;2],pixels:Box<[u8]>,bgra:bool,
    pub(super) failure:Option<String>,pub(super) proven:bool,pub(super) slot_pixels:u32,pub(super) rgba_sha:String}
pub(super) struct Capture{regions:[Region;2]}
struct Region{buffer:g::Buffer,rect:Rect,pitch:usize}
impl Overlay{
    fn new(device:&g::Device,queue:&g::Queue,format:g::TextureFormat,source:Selected)->Self{
        let size=g::Extent3d{width:128,height:128,depth_or_array_layers:1};
        let image=device.create_texture(&g::TextureDescriptor{label:Some("MGA native MapId actual HUD raster"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST,view_formats:&[]});
        let view=image.create_view(&Default::default());
        queue.write_texture(g::ImageCopyTexture{texture:&image,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},&source.pixels,g::ImageDataLayout{offset:0,bytes_per_row:Some(512),rows_per_image:Some(128)},size);
        let layout=device.create_bind_group_layout(&g::BindGroupLayoutDescriptor{label:None,entries:&[
            g::BindGroupLayoutEntry{binding:0,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Texture{sample_type:g::TextureSampleType::Float{filterable:false},view_dimension:g::TextureViewDimension::D2,multisampled:false},count:None},
            g::BindGroupLayoutEntry{binding:1,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Buffer{ty:g::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]});
        let uniforms=std::array::from_fn(|_|device.create_buffer(&g::BufferDescriptor{label:None,size:16,usage:g::BufferUsages::UNIFORM|g::BufferUsages::COPY_DST,mapped_at_creation:false}));
        let bind=std::array::from_fn(|i|device.create_bind_group(&g::BindGroupDescriptor{label:None,layout:&layout,entries:&[g::BindGroupEntry{binding:0,resource:g::BindingResource::TextureView(&view)},g::BindGroupEntry{binding:1,resource:uniforms[i].as_entire_binding()}]}));
        let pl=device.create_pipeline_layout(&g::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
        let shader=device.create_shader_module(g::ShaderModuleDescriptor{label:None,source:g::ShaderSource::Wgsl(SHADER.replace("SRGB_CONST",if format.is_srgb(){"true"}else{"false"}).into())});
        let pipeline=device.create_render_pipeline(&g::RenderPipelineDescriptor{label:None,layout:Some(&pl),vertex:g::VertexState{module:&shader,entry_point:"vs",compilation_options:Default::default(),buffers:&[]},fragment:Some(g::FragmentState{module:&shader,entry_point:"fs",compilation_options:Default::default(),targets:&[Some(g::ColorTargetState{format,blend:None,write_mask:g::ColorWrites::ALL})]}),primitive:g::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
        let rgba_sha=crate::updater::sha256_hex(&source.pixels);
        Self{pipeline,bind,uniforms,pixels:source.pixels,bgra:matches!(format,g::TextureFormat::Bgra8Unorm|g::TextureFormat::Bgra8UnormSrgb),failure:None,proven:false,slot_pixels:0,rgba_sha}
    }
    pub(super) fn draw_capture(&mut self,device:&g::Device,queue:&g::Queue,enc:&mut g::CommandEncoder,view:&g::TextureView,frame:&g::Texture,width:u32,height:u32)->Result<Capture,String>{
        let(slot,panel)=layout(width,height)?;let rects=[slot,panel];
        for(i,r)in rects.iter().enumerate(){queue.write_buffer(&self.uniforms[i],0,bytemuck::cast_slice(&[r.x,r.y,r.w,r.h]));}
        {
            let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:Some("MGA actual saved map over regular App HUD"),color_attachments:&[Some(g::RenderPassColorAttachment{view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Load,store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&self.pipeline);
            for(i,r)in rects.iter().enumerate(){pass.set_viewport(r.x as f32,r.y as f32,r.w as f32,r.h as f32,0.,1.);pass.set_scissor_rect(r.x,r.y,r.w,r.h);pass.set_bind_group(0,&self.bind[i],&[]);pass.draw(0..3,0..1);}
        }
        let regions=rects.map(|r|{
            let pitch=((r.w as usize*4+255)/256)*256;
            let buffer=device.create_buffer(&g::BufferDescriptor{label:Some("MGA actual surface region"),size:(pitch*r.h as usize)as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
            enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:frame,mip_level:0,origin:g::Origin3d{x:r.x,y:r.y,z:0},aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&buffer,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(pitch as u32),rows_per_image:Some(r.h)}},g::Extent3d{width:r.w,height:r.h,depth_or_array_layers:1});
            Region{buffer,rect:r,pitch}
        });
        Ok(Capture{regions})
    }
}
impl Capture{
    pub(super) fn finish(self,device:&g::Device,overlay:&mut Overlay)->Result<(),String>{
        for(i,region)in self.regions.into_iter().enumerate(){
            let slice=region.buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move |r|{let _=tx.send(r);});device.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
            let actual=slice.get_mapped_range();let r=region.rect;
            for y in 0..r.h{for x in 0..r.w{
                let sx=((2*x+1)*128)/(2*r.w);let sy=((2*y+1)*128)/(2*r.h);
                let offset=(sy as usize*128+sx as usize)*4;
                let mut expected:[u8;4]=overlay.pixels[offset..offset+4].try_into().unwrap();
                if overlay.bgra{expected.swap(0,2);}
                let j=y as usize*region.pitch+x as usize*4;
                if actual[j..j+4]!=expected{return Err(format!("MGA actual surface mismatch region {i} ({x},{y}): {:?} != {:?}",&actual[j..j+4],expected));}
            }}
            drop(actual);region.buffer.unmap();if i==0{overlay.slot_pixels=r.w*r.h;}
        }
        overlay.proven=true;Ok(())
    }
}

use std::time::Duration;
use winit::{application::ApplicationHandler,event::WindowEvent,event_loop::{ActiveEventLoop,ControlFlow,EventLoop},window::{Window,WindowId}};
fn companions_exact(others:&[save::DimensionSave])->bool{
    // game_to_bytes_extras (save.rs916–950) authors both inactive worlds
    // implicitly and its native reader restores them. They are not absent.
    if others.len()!=2{return false;}
    let empty=crate::tech::TechState::default();
    others.iter().zip([Dimension::Infernal,Dimension::Final]).all(|(d,dim)|
        d.dimension==dim&&d.world.dimension==dim&&d.world.seed==dim.seed_for(815426)&&d.world.chunk_count()==0
        &&d.furnaces.is_empty()&&d.chests.is_empty()&&d.button_timers.is_empty()&&d.enchanting.is_empty()
        &&d.anvils.is_empty()&&d.brewing.is_empty()&&d.village_mobs.is_empty()&&d.wither.is_none()&&d.beacons.is_empty()
        &&d.world.drop_records().is_empty()&&d.tech.machines.is_empty()&&d.tech.conduits.is_empty()
        &&d.tech.digital==empty.digital&&d.tech.kinetic==empty.kinetic)
}
struct State{app:App,cap:Capability,companions:Vec<save::DimensionSave>,source_store_sha:String,source_rgba_sha:String,error:Option<String>,presented:bool,next:Instant}
impl State{
    fn new(cap:Capability)->Result<Self,String>{
        let loaded=cap.load().map_err(|e|format!("{e:?}"))?;
        let mut game=loaded.game;
        if game.dimension!=Dimension::Overworld||game.world.chunk_count()!=1||!game.furnaces.is_empty()||!game.chests.is_empty()||!companions_exact(&game.others){return Err("MGA exact native shell and two canonical empty inactive companions required".into());}
        let companions=std::mem::take(&mut game.others);
        let player=game.player.take().ok_or("No native PlayerSave")?;
        let initial=Initial{world:game.world,player,registry:loaded.registry,maps:loaded.maps,ids:loaded.ids,seed:game.base_seed};
        // Constructor uses native world from the outset and dormant pools,
        // no panorama prime, recipes, ordinary init_shell or normal events.
        let mut app=App::build_inner(||AudioEngine::without_output_for_qa(cap.root().join("absent-audio.cfg")),Some(initial));
        app.screen=ShellScreen::Playing;
        frozen(&app,&cap)?;
        let source=selected(&app)?;let source_rgba_sha=crate::updater::sha256_hex(&source.pixels);
        Ok(Self{app,cap,companions,source_store_sha:source.store_sha,source_rgba_sha,error:None,presented:false,next:Instant::now()+Duration::from_millis(400)})
    }
    fn check(&self)->Result<(),String>{
        if !companions_exact(&self.companions){return Err("MGA immutable inactive companions changed".into());}
        // Full envelope re-encode in frozen() includes the same implicit
        // canonical companions. The actual loaded companion values remain owned here, never streamed.
        frozen(&self.app,&self.cap)
    }
    fn stop(&mut self,e:&ActiveEventLoop,err:String){self.error=Some(err);e.exit();}
    fn init_gfx(&mut self,window:std::sync::Arc<Window>)->Result<(),String>{
        self.check()?;
        let source=selected(&self.app)?;
        if source.store_sha!=self.source_store_sha||crate::updater::sha256_hex(&source.pixels)!=self.source_rgba_sha{return Err("MGA native source changed before GPU".into());}
        let mut gfx=Gfx::new(window)?;
        gfx.apply_graphics_settings(self.app.config.settings());
        // Same immutable snapshot/meshing/connectivity production functions
        // as the worker, synchronously read-only from the loaded chunk.
        let cp=ChunkPos::new(0,0);let chunk=self.app.world.chunk(cp).ok_or("MGA native chunk absent")?;
        let snapshot=ChunkSnapshot::capture_world(chunk,&self.app.world,Some(self.app.base_seed));
        let sections=crate::meshing::mesh_snapshot_sections(&snapshot,&self.app.world.registry);
        let connections=crate::occlusion::connectivity_with_summaries(&|x,y,z|snapshot.block_local(x,y,z),&self.app.world.registry,snapshot.section_summaries());
        if sections.iter().map(|m|m.quad_count()).sum::<usize>()==0{return Err("MGA native chunk meshed no geometry".into());}
        gfx.upload_chunk(cp,&sections,connections);
        let overlay=Overlay::new(&gfx.device,&gfx.queue,gfx.config.format,source);
        gfx.map_app_overlay=Some(overlay);
        self.app.gfx=Some(gfx);
        self.check()?;Ok(())
    }
    fn frame(&mut self)->Result<(),String>{
        self.check()?;
        let source=selected(&self.app)?;
        if source.id!=0||source.store_sha!=self.source_store_sha||crate::updater::sha256_hex(&source.pixels)!=self.source_rgba_sha{return Err("MGA visible held map changed".into());}
        let app=&mut self.app;
        let(gw,gh)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height)).ok_or("MGA missing actual Gfx")?;
        let aspect=gw as f32/gh as f32;
        let (eye,look)=(app.player.eye(),app.player.look_dir());
        let settings=app.config.settings();let sky=app.day.sky_color();let light=app.day.light_color();let sun=app.day.sun_direction();
        let shadow=settings.shadow_resolution>0&&app.day.sun_elevation()>0.03;
        let texel=if settings.shadow_resolution>0{settings.shadow_distance*2./settings.shadow_resolution as f32}else{0.};
        let u=Uniforms{
            mvp:mat_mul(app.world_projection(aspect,64.),view_matrix(eye,look)),
            light_mvp:light_space_matrix(app.player.pos,sun,settings.shadow_distance.max(1.),texel),
            camera_pos:[eye.x,eye.y,eye.z,48.],fog_color:[sky[0],sky[1],sky[2],64.],light_color:[light[0],light[1],light[2],settings.saturation],
            sun_dir:[sun.x,sun.y,sun.z,0.],shadow_params:[if shadow{1.}else{0.},if shadow{1./settings.shadow_resolution as f32}else{0.},settings.shadow_strength,0.0008],
            anim_params:[settings.wind_sway,1.,0.,crate::ambience::NEBLINA_Y_MEIO],water_sprite_layers:water_sprite_layers(0),
        };
        // Actual native hotbar state through production fallback geometry.
        // The selected typed map has its own real texture pass instead of
        // misleading generic paper icon. No click targets or input handling.
        let mut slots=[SlotView::default();9];
        for(i,slot)in slots.iter_mut().enumerate(){if i!=app.survival.inventory.selected{*slot=app.slot_view(app.survival.inventory.slots[i]);}}
        let mut hud=crate::hud::build_survival_hud_timed(aspect,app.survival.inventory.selected,slots,app.survival.health,app.survival.hunger,None,false,app.survival.experience.fraction(),app.survival.experience.level,0.);
        crate::hud::push_text_centered(&mut hud,"MGA MAPA SALVO - SOMENTE LEITURA",0.,0.94,0.018,aspect,[1.;4]);
        let gfx=app.gfx.as_mut().unwrap();let before=gfx.frames_presented;
        let stats=gfx.draw(&u,shadow,shadow,None,sky,eye,&hud,None,false,&[],&app.prisma.borrow(),&app.linen.borrow(),&app.ocaso.borrow(),None,&[],&u);
        let overlay=gfx.map_app_overlay.as_ref().ok_or("No MGA actual overlay")?;
        if let Some(error)=&overlay.failure{return Err(error.clone());}
        if !overlay.proven||overlay.rgba_sha!=self.source_rgba_sha||gfx.frames_presented!=before+1||stats.chunks_drawn!=1||stats.quads_drawn==0{return Err("MGA real surface/native geometry gate failed".into());}
        let slot_pixels=overlay.slot_pixels;
        self.check()?;
        if !self.presented{
            self.presented=true;
            println!("MGA_ACTUAL_APP_VISIBLE_OK native_id=0 item=65000 slot=0 chunks={} quads={} panel_pixels=16384 slot_pixels={} rgba_sha={} store_sha={} save_sha={} source={} actual_surface_copy=1 state_exact=1 empty_companions=2 workers=0 inflight=0 submissions=0 input_commit=0 save_write=0 ordinary_handlers=0 full_game=0",stats.chunks_drawn,stats.quads_drawn,slot_pixels,self.source_rgba_sha,self.source_store_sha,crate::launch_root::map_runtime::app_readonly::IMPORT_SHA,self.cap.source());
        }
        Ok(())
    }
}
impl ApplicationHandler for State{
    fn resumed(&mut self,e:&ActiveEventLoop){
        if self.app.gfx.is_some(){return;}
        let attrs=Window::default_attributes().with_title("TechCraft MGA QA - mapa salvo MapId 0 - somente leitura").with_inner_size(winit::dpi::LogicalSize::new(1280,720));
        let w=match e.create_window(attrs){Ok(v)=>std::sync::Arc::new(v),Err(err)=>{self.stop(e,err.to_string());return;}};
        match self.init_gfx(w){Ok(())=>{self.app.gfx.as_ref().unwrap().window.request_redraw();},Err(err)=>self.stop(e,err)}
    }
    fn window_event(&mut self,e:&ActiveEventLoop,_:WindowId,event:WindowEvent){
        match event{
            WindowEvent::CloseRequested=>e.exit(), // No App closeRequested/save route.
            WindowEvent::Resized(size)=>{if let Some(gfx)=self.app.gfx.as_mut(){if size.width>0&&size.height>0{gfx.resize(size.width,size.height);gfx.window.request_redraw();}}}
            WindowEvent::RedrawRequested=>{if self.app.gfx.is_some(){if let Err(err)=self.frame(){self.stop(e,err);return;}self.next=Instant::now()+Duration::from_millis(400);}}
            _=>{} // No mouse/key/device/ordinary menu dispatch.
        }
    }
    fn about_to_wait(&mut self,e:&ActiveEventLoop){
        if self.app.gfx.is_some()&&Instant::now()>=self.next{
            self.app.gfx.as_ref().unwrap().window.request_redraw();
            self.next=Instant::now()+Duration::from_millis(400);
        }
        e.set_control_flow(ControlFlow::WaitUntil(self.next));
    }
}
pub(crate) fn run(cap:Capability)->Result<(),String>{
    let event=EventLoop::new().map_err(|e|e.to_string())?;
    let mut state=State::new(cap)?;event.run_app(&mut state).map_err(|e|e.to_string())?;
    if let Some(error)=state.error{return Err(error);}
    if !state.presented{return Err("MGA closed before actual App frame".into());}
    Ok(())
}
