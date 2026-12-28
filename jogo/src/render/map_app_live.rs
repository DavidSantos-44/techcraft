//! MGL private live corridor. Real ordinary App shell, input, movement,
//! clock, native save pipeline and Gfx draw; no ordinary launch authority.
use super::*;
use crate::{launch_root::map_runtime::app_live::Capability,cartography_core::MapStore,
    cartography_item_carrier::MapItemIds,cartography_table_session::Stack,
    cartography_raster_tick::RasterSteps,cartography_raster_rgba::{self as rgba,RGBA_BYTES},
    save::cartography_native_qa as carrier,shell::ButtonId};
use wgpu as g;
pub(super) struct Initial{pub(super) world:World,pub(super) player:save::PlayerSave,pub(super) registry:ItemRegistry,pub(super) maps:MapStore,pub(super) ids:MapItemIds,pub(super) seed:u64}
pub(super) struct Maps{pub(super) maps:MapStore,pub(super) ids:MapItemIds}
pub(super) struct Session{
    cap:Capability,active:bool,steps:RasterSteps,last_tick:Option<u64>,active_ticks:u64,inactive_ticks:u64,
    changed:usize,unknown:usize,unloaded:usize,failure:Option<String>,last_frame:String,saves:u32
}
impl Session{
    fn new(cap:Capability)->Self{Self{cap,active:false,steps:Default::default(),last_tick:None,active_ticks:0,inactive_ticks:0,changed:0,unknown:0,unloaded:0,failure:None,last_frame:String::new(),saves:0}}
    pub(super) fn load_app(&self,path:&Path)->Result<crate::launch_root::map_runtime::app_live::NativeLoaded,String>{
        if path!=self.cap.path()||self.active{return Err("MGL private entry mismatch or already open".into());}
        self.cap.load().map_err(|e|format!("MGL native open {e:?}"))
    }
}
fn selected_map(maps:&MapStore,inv:&crate::item::Inventory,ids:MapItemIds,items:&ItemRegistry)->Result<(crate::cartography_core::MapId,bool),String>{
    let s=inv.slots[0].ok_or("MGL missing map slot0")?;
    let Some(Stack::Map(row))=ids.model_stack(s,maps,items).map_err(|e|format!("{e:?}"))?else{return Err("MGL no native typed map".into());};
    if row.id.value()!=0||row.count.get()!=1{return Err("MGL wrong MapId/count".into());}
    let other=crate::item::ItemStack::new(items,crate::item::ITEM_STONE,1);
    if inv.slots[1]!=Some(other)||inv.selected>1||inv.slots.iter().skip(2).any(Option::is_some){return Err("MGL wrong material or selection".into());}
    let active=inv.selected==0&&inv.held()==Some(s);
    if !active&&inv.held()!=Some(other){return Err("MGL wrong inactive held material".into());}
    Ok((row.id,active))
}
#[derive(Clone,Copy,Debug)]
struct Rect{x:u32,y:u32,w:u32,h:u32}
const N:usize=1;
fn layout(width:u32,height:u32)->Result<[Rect;N],String>{
    if width<640||height<480{return Err("MGL surface too small".into());}
    Ok([Rect{x:width-284,y:height-334,w:256,h:256}])
}
fn paint(maps:&MapStore,id:crate::cartography_core::MapId)->Result<Vec<u8>,String>{
    let mut pixels=vec![0;RGBA_BYTES];rgba::convert_map(maps,id,&mut pixels).map_err(|e|format!("{e:?}"))?;
    for(i,p)in pixels.chunks_exact_mut(4).enumerate(){if p[3]==0{let c=if(i%128/8+i/128/8)%2==0{88}else{112};p.copy_from_slice(&[c,c,c,255]);}}
    Ok(pixels)
}
const SHADER:&str=r#"
struct Rect { data:vec4<u32>, tile:vec4<u32> };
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
 let c=textureLoad(image,vec2<i32>(texel+vec2<u32>(0u,128u*rect.tile.x)),0);
 if SRGB {
   let v=select(c.rgb/12.92,pow((c.rgb+vec3<f32>(0.055))/1.055,vec3<f32>(2.4)),c.rgb>vec3<f32>(0.04045));
   return vec4(v,c.a);
 }
 return c;
}"#;
pub(super) struct Overlay{pipeline:g::RenderPipeline,image:g::Texture,bind:[g::BindGroup;N],uniforms:[g::Buffer;N],pixels:Vec<u8>,bgra:bool,active:bool,capture:bool,
    pub(super) failure:Option<String>,pub(super) proven:bool,pub(super) digest:String}
pub(super) struct Capture{regions:Option<[Region;N]>}
struct Region{buffer:g::Buffer,rect:Rect,pitch:usize}
impl Overlay{
    fn new(device:&g::Device,format:g::TextureFormat,capture:bool)->Self{
        let size=g::Extent3d{width:128,height:128*N as u32,depth_or_array_layers:1};
        let image=device.create_texture(&g::TextureDescriptor{label:Some("MGL typed visible ownership"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST,view_formats:&[]});
        let view=image.create_view(&Default::default());
        let layout=device.create_bind_group_layout(&g::BindGroupLayoutDescriptor{label:None,entries:&[
            g::BindGroupLayoutEntry{binding:0,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Texture{sample_type:g::TextureSampleType::Float{filterable:false},view_dimension:g::TextureViewDimension::D2,multisampled:false},count:None},
            g::BindGroupLayoutEntry{binding:1,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Buffer{ty:g::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]});
        let uniforms=std::array::from_fn(|_|device.create_buffer(&g::BufferDescriptor{label:None,size:32,usage:g::BufferUsages::UNIFORM|g::BufferUsages::COPY_DST,mapped_at_creation:false}));
        let bind=std::array::from_fn(|i|device.create_bind_group(&g::BindGroupDescriptor{label:None,layout:&layout,entries:&[g::BindGroupEntry{binding:0,resource:g::BindingResource::TextureView(&view)},g::BindGroupEntry{binding:1,resource:uniforms[i].as_entire_binding()}]}));
        let pl=device.create_pipeline_layout(&g::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
        let shader=device.create_shader_module(g::ShaderModuleDescriptor{label:None,source:g::ShaderSource::Wgsl(SHADER.replace("SRGB_CONST",if format.is_srgb(){"true"}else{"false"}).into())});
        let pipeline=device.create_render_pipeline(&g::RenderPipelineDescriptor{label:None,layout:Some(&pl),vertex:g::VertexState{module:&shader,entry_point:"vs",compilation_options:Default::default(),buffers:&[]},fragment:Some(g::FragmentState{module:&shader,entry_point:"fs",compilation_options:Default::default(),targets:&[Some(g::ColorTargetState{format,blend:None,write_mask:g::ColorWrites::ALL})]}),primitive:g::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
        Self{pipeline,image,bind,uniforms,pixels:Vec::new(),active:false,capture,bgra:matches!(format,g::TextureFormat::Bgra8Unorm|g::TextureFormat::Bgra8UnormSrgb),failure:None,proven:false,digest:String::new()}
    }
    fn update(&mut self,queue:&g::Queue,pixels:Vec<u8>){
        if self.pixels==pixels{return;}
        queue.write_texture(g::ImageCopyTexture{texture:&self.image,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},&pixels,g::ImageDataLayout{offset:0,bytes_per_row:Some(512),rows_per_image:Some(128*N as u32)},g::Extent3d{width:128,height:128*N as u32,depth_or_array_layers:1});
        self.digest=crate::updater::sha256_hex(&pixels);self.pixels=pixels;self.proven=false;
    }
    pub(super) fn draw_capture(&mut self,device:&g::Device,queue:&g::Queue,enc:&mut g::CommandEncoder,view:&g::TextureView,frame:&g::Texture,width:u32,height:u32)->Result<Capture,String>{
        if !self.active{return Ok(Capture{regions:None});}
        let rects=layout(width,height)?;
        if self.pixels.len()!=N*RGBA_BYTES{return Err("MGL missing projected pixels".into());}
        for(i,r)in rects.iter().enumerate(){queue.write_buffer(&self.uniforms[i],0,bytemuck::cast_slice(&[r.x,r.y,r.w,r.h,i as u32,0,0,0]));}
        {
            let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:Some("MGL actual typed HUD"),color_attachments:&[Some(g::RenderPassColorAttachment{view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Load,store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&self.pipeline);
            for(i,r)in rects.iter().enumerate(){pass.set_viewport(r.x as f32,r.y as f32,r.w as f32,r.h as f32,0.,1.);pass.set_scissor_rect(r.x,r.y,r.w,r.h);pass.set_bind_group(0,&self.bind[i],&[]);pass.draw(0..3,0..1);}
        }
        if !self.capture||self.proven{return Ok(Capture{regions:None});}
        let regions=rects.map(|r|{
            let pitch=((r.w as usize*4+255)/256)*256;
            let buffer=device.create_buffer(&g::BufferDescriptor{label:Some("MGL actual surface readback"),size:(pitch*r.h as usize)as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
            enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:frame,mip_level:0,origin:g::Origin3d{x:r.x,y:r.y,z:0},aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&buffer,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(pitch as u32),rows_per_image:Some(r.h)}},g::Extent3d{width:r.w,height:r.h,depth_or_array_layers:1});
            Region{buffer,rect:r,pitch}
        });Ok(Capture{regions:Some(regions)})
    }
}
impl Capture{
    pub(super) fn finish(self,device:&g::Device,overlay:&mut Overlay)->Result<(),String>{
        let Some(regions)=self.regions else{return Ok(());};
        for(i,region)in regions.into_iter().enumerate(){
            let slice=region.buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move |r|{let _=tx.send(r);});device.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
            let actual=slice.get_mapped_range();
            let r=region.rect;
            for y in 0..r.h{for x in 0..r.w{
                let sx=((2*x+1)*128)/(2*r.w);let sy=((2*y+1)*128)/(2*r.h);
                let off=i*RGBA_BYTES+(sy as usize*128+sx as usize)*4;
                let mut expected:[u8;4]=overlay.pixels[off..off+4].try_into().unwrap();if overlay.bgra{expected.swap(0,2);}
                let j=y as usize*region.pitch+x as usize*4;
                if actual[j..j+4]!=expected{return Err(format!("MGL actual surface mismatch region {i} pixel {x},{y}: {:?} != {expected:?}",&actual[j..j+4]));}
            }}
            drop(actual);region.buffer.unmap();
        }overlay.proven=true;Ok(())
    }
}

impl App{
    pub(super) fn map_live_fail(&mut self,error:String){
        if let Some(s)=self.map_live_session.as_mut(){if s.failure.is_none(){s.failure=Some(error);}}
    }
    pub(super) fn map_live_refuse_save(&mut self,error:&str){
        println!("MGL_SAVE_REFUSED {error}");
        self.map_live_fail(error.to_owned());
    }
    pub(super) fn map_live_refresh_worlds(&mut self){
        let result=self.map_live_session.as_ref().ok_or("MGL no session".to_owned()).and_then(|s|s.cap.recheck(false).map(|()|s.cap.entry()).map_err(|e|format!("MGL stale world list {e:?}")));
        match result{Ok(entry)=>{self.worlds=vec![entry];self.world_selected=0;self.worlds_scroll=0;},Err(e)=>{self.worlds.clear();self.map_live_fail(e);}}
    }
    pub(super) fn map_live_shell_button(&self,id:ButtonId)->bool{
        match self.screen{
            ShellScreen::Title=>matches!(id,ButtonId::Play|ButtonId::Quit),
            ShellScreen::Worlds=>matches!(id,ButtonId::OpenWorld|ButtonId::Back),
            ShellScreen::Paused=>matches!(id,ButtonId::Continue|ButtonId::SaveAndTitle),
            ShellScreen::Error=>matches!(id,ButtonId::Back),
            _=>false
        }
    }
    pub(super) fn map_live_allows_open(&self,entry:&WorldEntry)->bool{
        self.map_live_session.as_ref().is_some_and(|s|!s.active&&s.cap.recheck(false).is_ok()&&entry.save_path==s.cap.path()&&entry.slug=="qa-map-app-live"&&entry.seed==Some(carrier::ML_SEED))
    }
    pub(super) fn map_live_title(&mut self){
        if let Some(s)=self.map_live_session.as_mut(){s.active=false;s.last_tick=None;}
        self.current_world=None;
    }
    pub(super) fn map_live_restore_maps(&mut self,maps:MapStore)->Result<(),String>{
        if !carrier::ml_maps_valid(&maps){return Err("MGL malformed live rows".into());}
        let row=self.map_app_readonly.as_mut().ok_or("MGL no private registry")?;
        row.maps=maps;let s=self.map_live_session.as_mut().ok_or("MGL no live session")?;
        s.steps=Default::default();s.last_tick=None;s.active_ticks=0;s.inactive_ticks=0;s.changed=0;s.unknown=0;s.unloaded=0;s.active=true;
        Ok(())
    }
    pub(super) fn map_live_mesh_residents(&mut self)->Result<(),String>{
        if !carrier::ml_world_scope(&self.world)||!self.generation.is_dormant_map_readonly()||!self.meshing.is_dormant_map_readonly()
            ||!self.mesh_queue.is_empty()||!self.mesh_queued.is_empty()||!self.mesh_ready.is_empty(){return Err("MGL finite native stream preflight".into());}
        let exact=carrier::ml_positions();
        if !self.streamer.activate_map_live_residents(&self.world,&exact){return Err("MGL fixed resident activation".into());}
        let gfx=self.gfx.as_mut().ok_or("MGL missing real Gfx")?;
        for cp in exact{
            let c=self.world.chunk(cp).ok_or("MGL missing native resident")?;
            let snapshot=ChunkSnapshot::capture_world(c,&self.world,Some(self.base_seed));
            let sections=crate::meshing::mesh_snapshot_sections(&snapshot,&self.world.registry);
            let connections=crate::occlusion::connectivity_with_summaries(&|x,y,z|snapshot.block_local(x,y,z),&self.world.registry,snapshot.section_summaries());
            if sections.iter().map(|m|m.quad_count()).sum::<usize>()==0{return Err("MGL empty native terrain mesh".into());}
            gfx.upload_chunk(cp,&sections,connections);
        }
        if gfx.chunks.len()!=9||self.streamer.active_count()!=9||self.streamer.pending_count()!=0{return Err("MGL native resident count mismatch".into());}
        println!("MGL_NATIVE_RESIDENTS_OK authored=9 resident=9 active=9 uploaded=9 pending=0 generation_workers=0 mesh_workers=0 no_ensure=1");
        Ok(())
    }
    fn map_live_runtime_valid(&self)->bool{
        self.map_live_session.as_ref().is_some_and(|s|s.active&&s.cap.recheck(false).is_ok()&&self.current_world.as_ref().is_some_and(|entry|entry.save_path==s.cap.path()))
            &&self.base_seed==carrier::ML_SEED&&carrier::ml_resident_scope(&self.world)&&self.streamer.active_count()==9
            &&carrier::ml_positions().iter().all(|&p|self.streamer.is_active(p))
            &&self.streamer.pending_count()==0&&self.generation.is_dormant_map_readonly()&&self.meshing.is_dormant_map_readonly()
            &&self.mesh_queue.is_empty()&&self.mesh_queued.is_empty()&&self.mesh_ready.is_empty()&&self.eco.is_none()&&self.eco_texto.is_none()
            &&self.inactive.len()==2&&self.inactive.iter().all(|d|d.world.chunk_count()==0&&d.drops.is_empty()&&d.mobs.is_empty())
            &&self.survival.mode==GameMode::Survival&&!self.survival.is_dead()&&!self.player.flying&&!self.player.seated
            &&carrier::ml_player_in_room(self.player.pos)&&self.native_clock.is_some()&&!self.ui_open&&self.cursor_stack.is_none()
            &&self.craft_grid.cells.iter().all(Option::is_none)&&self.survival.offhand().is_none()
            &&self.furnaces.is_empty()&&self.chests.is_empty()&&self.drops.is_empty()&&self.orbs.is_empty()&&self.mobs.is_empty()
            &&self.enchanting.is_empty()&&self.anvils.is_empty()&&self.brewing.is_empty()&&self.wither.is_none()&&self.beacons.is_empty()
    }
    pub(super) fn map_live_save_ready(&self)->bool{
        matches!(self.screen,ShellScreen::Playing|ShellScreen::Paused)&&self.map_live_runtime_valid()
            &&self.map_app_readonly.as_ref().is_some_and(|r|selected_map(&r.maps,&self.survival.inventory,r.ids,&self.items).is_ok())
    }
    pub(super) fn map_live_projection(&self)->Result<carrier::AppProjection,String>{
        if !self.map_live_save_ready(){return Err("MGL unsafe native snapshot".into());}
        let row=self.map_app_readonly.as_ref().ok_or("MGL missing native map store")?;
        let player=save::PlayerSave::new(self.player.pos,self.player.yaw,self.player.pitch,self.spawn,self.survival.clone());
        carrier::ml_project(&self.world,&player,&self.chests,&self.drops,&row.maps,&self.items,row.ids).map_err(|e|format!("MGL native projection {e:?}"))
    }
    pub(super) fn map_live_publish(&mut self,path:&Path,bytes:&[u8])->Result<(),String>{
        let s=self.map_live_session.as_mut().ok_or("MGL no save owner")?;
        if !s.active||path!=s.cap.path(){return Err("MGL nonbound path".into());}
        s.cap.commit(bytes)?;s.saves+=1;
        println!("MGL_SAVE_OK atomic_replace=1 native_cold=1 tracker_persisted=0 saves={} digest={}",s.saves,s.cap.digest());Ok(())
    }
    pub(super) fn map_live_ticks(&mut self,before:u64,after:crate::native_world_clock::Clock){
        if self.map_live_session.is_none(){return;}
        let result=(||->Result<(),String>{
            let s=self.map_live_session.as_mut().ok_or("MGL session missing")?;
            if !s.active{return Err("MGL native tick outside live room".into());}
            let next=after.simulated_ticks();let delta=next.checked_sub(before).ok_or("MGL backwards clock")?;
            if delta>2||s.last_tick.is_some_and(|v|v!=before){return Err("MGL nonnative tick sequence".into());}
            s.last_tick=Some(next);if delta==0{return Ok(());}
            if !carrier::ml_player_in_room(self.player.pos)||!carrier::ml_resident_scope(&self.world){return Err("MGL player/resident boundary".into());}
            let row=self.map_app_readonly.as_mut().ok_or("MGL native store absent")?;
            let(id,active)=selected_map(&row.maps,&self.survival.inventory,row.ids,&self.items)?;
            let mut changed=0usize;let mut unknown=0usize;let mut missing=0usize;
            for _ in 0..delta{
                let report=s.steps.tick(&mut row.maps,id,&self.world,self.player.pos.x as f64,self.player.pos.z as f64,active,true).map_err(|e|format!("MGL actual sampled tick {e:?}"))?;
                if report.stepped!=active{return Err("MGL selected tick ownership".into());}
                changed+=report.changed;unknown+=report.unresolved_columns;missing+=report.unloaded_pixels;
                if active{s.active_ticks+=1;}else{s.inactive_ticks+=1;}
            }
            s.changed+=changed;s.unknown+=unknown;s.unloaded+=missing;
            println!("MGL_TICK_OK before={before} clock={next} delta={delta} selected={} active={} step={} x={:.5} z={:.5} changed={changed} unknown={unknown} nonresident={missing}",self.survival.inventory.selected,active as u8,s.steps.step(id),self.player.pos.x,self.player.pos.z);
            Ok(())
        })();
        if let Err(e)=result{self.map_live_fail(e);}
    }
    pub(super) fn map_live_prepare_overlay(&mut self)->Result<(),String>{
        let s=self.map_live_session.as_ref().ok_or("MGL missing session")?;
        if let Some(e)=s.failure.as_ref(){return Err(e.clone());}
        s.cap.recheck(false).map_err(|e|format!("MGL stale lease {e:?}"))?;
        let live=matches!(self.screen,ShellScreen::Playing|ShellScreen::Paused);
        if live&&!self.map_live_runtime_valid(){return Err("MGL unsupported runtime state or resident boundary".into());}
        if matches!(self.screen,ShellScreen::Death|ShellScreen::Settings|ShellScreen::Create){return Err("MGL unsupported shell".into());}
        let capture=s.cap.capture();
        let visible=self.screen==ShellScreen::Playing&&self.survival.inventory.selected==0;
        let pixels=if visible{
            let row=self.map_app_readonly.as_ref().ok_or("MGL native map rows missing")?;
            let(id,active)=selected_map(&row.maps,&self.survival.inventory,row.ids,&self.items)?;
            if !active{return Err("MGL visible selection mismatch".into());}
            Some(paint(&row.maps,id)?)
        }else{None};
        let Some(gfx)=self.gfx.as_mut()else{return Ok(());};
        if let Some(pixels)=pixels{
            if gfx.map_app_overlay.is_none(){gfx.map_app_overlay=Some(Overlay::new(&gfx.device,gfx.config.format,capture));}
            let overlay=gfx.map_app_overlay.as_mut().expect("MGL created panel");
            if !overlay.active{overlay.proven=false;}
            overlay.active=true;overlay.update(&gfx.queue,pixels);
        }else if let Some(overlay)=gfx.map_app_overlay.as_mut(){overlay.active=false;}
        Ok(())
    }
    fn map_live_after_present(&mut self)->Result<(),String>{
        let s=self.map_live_session.as_mut().ok_or("MGL session missing")?;
        if let Some(e)=s.failure.as_ref(){return Err(e.clone());}
        let gfx=self.gfx.as_ref().ok_or("MGL real surface missing")?;
        if let Some(e)=gfx.map_app_overlay.as_ref().and_then(|o|o.failure.as_ref()){return Err(e.clone());}
        let screen=format!("{:?}",self.screen);
        let clock=self.native_clock.map(|c|c.simulated_ticks()).unwrap_or(0);
        let row=self.map_app_readonly.as_ref().ok_or("MGL native map rows missing")?;
        let id=row.maps.id_from_value(0).ok_or("MGL map ID0 absent")?;
        let map=row.maps.get(id).ok_or("MGL map0 absent")?;
        let visible=gfx.map_app_overlay.as_ref().is_some_and(|m|m.active);
        let surface_proven=gfx.map_app_overlay.as_ref().is_some_and(|m|m.active&&m.proven);
        let surface_sha=gfx.map_app_overlay.as_ref().filter(|m|m.active).map(|m|m.digest.as_str()).unwrap_or("none");
        let nonzero=map.colors().iter().filter(|&&x|x!=0).count();
        let line=format!("MGL_FRAME_OK screen={screen} clock={clock} step={} active_ticks={} inactive_ticks={} selected={} x={:.5} y={:.5} z={:.5} yaw={:.5} map_id=0 nonzero={nonzero} far={} unknown_pixel={} unknown={} nonresident={} resident={} active={} pending={} drawn={} quads={} panel={} pixels={} surface_sha={surface_sha} store_sha={} save_sha={} saves={} source={}",
            s.steps.step(id),s.active_ticks,s.inactive_ticks,self.survival.inventory.selected,self.player.pos.x,self.player.pos.y,self.player.pos.z,self.player.yaw,
            map.color(127,79).unwrap_or(255),map.color(6,75).unwrap_or(255),s.unknown,s.unloaded,self.world.chunk_count(),self.streamer.active_count(),self.streamer.pending_count(),
            self.last_draw.chunks_drawn,self.last_draw.quads_drawn,visible as u8,if surface_proven{65536}else{0},crate::updater::sha256_hex(&row.maps.encode()),s.cap.digest(),s.saves,s.cap.source());
        if s.last_frame!=line{s.last_frame=line.clone();println!("{line}");}
        Ok(())
    }
}
struct LiveApp{app:App,error:Option<String>}
impl LiveApp{
    fn new(cap:Capability)->Result<Self,String>{
        let loaded=cap.load().map_err(|e|format!("{e:?}"))?;let game=loaded.game;
        let player=game.player.ok_or("MGL no native player")?;
        let initial=Initial{world:game.world,player,registry:loaded.registry,maps:loaded.maps,ids:loaded.ids,seed:carrier::ML_SEED};
        let audio_path=cap.root().join("mgl-audio.cfg");
        let mut app=App::build_inner(||AudioEngine::without_output_for_qa(audio_path),Some(initial));
        app.map_live_session=Some(Session::new(cap));app.settings.difficulty=crate::shell::Difficulty::Peaceful;
        // All configuration stays in memory. apply_settings(false) still persists audio via apply_config.
        app.refresh_worlds();app.goto(ShellScreen::Title);
        Ok(Self{app,error:None})
    }
    fn stop(&mut self,e:&ActiveEventLoop,msg:String){self.error=Some(msg);e.exit();}
    fn safe_event(&self,event:&WindowEvent)->bool{
        match event{
            WindowEvent::KeyboardInput{event,..}=>{
                let PhysicalKey::Code(code)=event.physical_key else{return false;};
                if self.app.screen==ShellScreen::Playing{
                    matches!(code,KeyCode::KeyW|KeyCode::KeyA|KeyCode::KeyS|KeyCode::KeyD|KeyCode::Escape|KeyCode::Digit1|KeyCode::Digit2|KeyCode::Space|KeyCode::ShiftLeft|KeyCode::ShiftRight|KeyCode::ControlLeft|KeyCode::ControlRight)
                }else{matches!(code,KeyCode::Enter|KeyCode::Escape|KeyCode::ArrowUp|KeyCode::ArrowDown|KeyCode::Tab|KeyCode::KeyW|KeyCode::KeyS|KeyCode::Space)}
            }
            WindowEvent::MouseInput{..}|WindowEvent::MouseWheel{..}=>self.app.screen!=ShellScreen::Playing,
            _=>true
        }
    }
}
impl ApplicationHandler for LiveApp{
    fn resumed(&mut self,e:&ActiveEventLoop){
        self.app.resumed(e);
        if let Some(gfx)=self.app.gfx.as_ref(){gfx.window.set_title("TechCraft MGL QA - mapa vivo");}
    }
    fn window_event(&mut self,e:&ActiveEventLoop,id:WindowId,event:WindowEvent){
        if !self.safe_event(&event){
            if matches!(event,WindowEvent::KeyboardInput{ref event,..}if event.state==ElementState::Pressed&&!event.repeat)||matches!(event,WindowEvent::MouseInput{state:ElementState::Pressed,..}){println!("MGL_UNSUPPORTED_INPUT_REFUSED");}
            return;
        }
        let redraw=matches!(event,WindowEvent::RedrawRequested);let presented_screen=self.app.screen;
        let before=self.app.gfx.as_ref().map(|gfx|gfx.frames_presented).unwrap_or(0);
        self.app.window_event(e,id,event);
        if let Some(msg)=self.app.map_live_session.as_ref().and_then(|s|s.failure.clone()){self.stop(e,msg);return;}
        if self.app.screen==ShellScreen::Death{self.stop(e,"MGL unsupported death".into());return;}
        if redraw&&self.app.screen==presented_screen&&self.app.gfx.as_ref().is_some_and(|gfx|gfx.frames_presented>before){
            if let Err(err)=self.app.map_live_after_present(){self.stop(e,err);}
        }
    }
    fn device_event(&mut self,e:&ActiveEventLoop,id:DeviceId,event:DeviceEvent){if self.app.screen==ShellScreen::Playing{self.app.device_event(e,id,event);}}
}
pub(crate) fn run(cap:Capability)->Result<(),String>{
    let event=EventLoop::new().map_err(|e|e.to_string())?;event.set_control_flow(ControlFlow::Poll);
    let mut state=LiveApp::new(cap)?;event.run_app(&mut state).map_err(|e|e.to_string())?;
    if let Some(err)=state.error.or(state.app.startup_error){return Err(err);}Ok(())
}
