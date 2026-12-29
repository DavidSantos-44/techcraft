//! MLC private live corridor. Real ordinary App shell, input, movement,
//! clock, native save pipeline and Gfx draw; no ordinary launch authority.
use super::*;
use crate::{launch_root::map_runtime::app_live_craft::Capability,cartography_core::MapStore,
    cartography_item_carrier::MapItemIds,cartography_table_session::Stack,
    cartography_raster_tick::RasterSteps,cartography_raster_rgba::{self as rgba,RGBA_BYTES},
    save::cartography_native_qa as carrier,shell::ButtonId};
use wgpu as g;
pub(super) struct Initial{pub(super) world:World,pub(super) player:save::PlayerSave,pub(super) registry:ItemRegistry,pub(super) maps:MapStore,pub(super) ids:MapItemIds,pub(super) seed:u64}
pub(super) struct Maps{pub(super) maps:MapStore,pub(super) ids:MapItemIds}
pub(super) struct Session{
    cap:Capability,active:bool,steps:RasterSteps,last_tick:Option<u64>,active_ticks:u64,inactive_ticks:u64,
    changed:usize,unknown:usize,unloaded:usize,failure:Option<String>,last_frame:String,saves:u32,
    presented:Option<UiState>,pending:Option<UiState>,close_expected:Option<crate::item::Inventory>,ui_serial:u64,empty_roi:Option<Vec<u8>>,trace_redraws:u8,trace_events:u8,repeat_marked:bool,
}
impl Session{
    fn new(cap:Capability)->Self{Self{cap,active:false,steps:Default::default(),last_tick:None,active_ticks:0,inactive_ticks:0,changed:0,unknown:0,unloaded:0,failure:None,last_frame:String::new(),saves:0,presented:None,pending:None,close_expected:None,ui_serial:0,empty_roi:None,trace_redraws:0,trace_events:0,repeat_marked:false}}
    pub(super) fn load_app(&self,path:&Path)->Result<crate::launch_root::map_runtime::app_live_craft::NativeLoaded,String>{
        if path!=self.cap.path()||self.active{return Err("MLC private entry mismatch or already open".into());}
        self.cap.load().map_err(|e|format!("MLC native open {e:?}"))
    }
}
fn selected_map(maps:&MapStore,inv:&crate::item::Inventory,ids:MapItemIds,items:&ItemRegistry)->Result<(crate::cartography_core::MapId,bool),String>{
    let s=inv.slots[0].ok_or("MLC missing map slot0")?;
    let Some(Stack::Map(row))=ids.model_stack(s,maps,items).map_err(|e|format!("{e:?}"))?else{return Err("MLC no native typed map".into());};
    if row.id.value()!=0||row.count.get()!=1{return Err("MLC wrong MapId/count".into());}
    let other=crate::item::ItemStack::new(items,crate::item::ITEM_STONE,1);
    if inv.slots[1]!=Some(other)||inv.selected>1||inv.slots.iter().skip(2).any(Option::is_some){return Err("MLC wrong material or selection".into());}
    let active=inv.selected==0&&inv.held()==Some(s);
    if !active&&inv.held()!=Some(other){return Err("MLC wrong inactive held material".into());}
    Ok((row.id,active))
}
#[derive(Clone,Debug,PartialEq)]
struct UiState{inv:crate::item::Inventory,grid:CraftingGrid,cursor:Option<crate::item::ItemStack>}
impl UiState{
    fn of(a:&App)->Self{Self{inv:a.survival.inventory.clone(),grid:a.craft_grid.clone(),cursor:a.cursor_stack}}
    fn stock(&self,reg:&ItemRegistry,ids:MapItemIds)->bool{
        use crate::item::{ITEM_PAPER,ITEM_COMPASS,ITEM_STONE,ItemStack};
        if self.inv.selected!=0||self.inv.slots[1]!=Some(ItemStack::new(reg,ITEM_STONE,1))
            ||self.inv.slots.iter().skip(3).any(Option::is_some)||self.grid.width!=3||self.grid.height!=3{return false;}
        if self.inv.slots[0].is_some_and(|s|s.item!=ITEM_PAPER&&s.item!=ids.empty)
            ||self.inv.slots[2].is_some_and(|s|s.item!=ITEM_COMPASS)
            ||self.grid.cells.iter().enumerate().any(|(i,s)|s.is_some_and(|v|v.item!=if i==4{ITEM_COMPASS}else{ITEM_PAPER})){return false;}
        let mut counts=[0u32;4];
        for s in self.inv.slots.iter().chain(self.grid.cells.iter()).chain(std::iter::once(&self.cursor)).flatten(){
            if *s!=ItemStack::new(reg,s.item,s.count)||s.count==0{return false;}
            let i=if s.item==ITEM_PAPER{0}else if s.item==ITEM_COMPASS{1}else if s.item==ITEM_STONE{2}else if s.item==ids.empty{3}else{return false;};
            counts[i]+=u32::from(s.count);
        }
        counts==[8,1,1,0]||counts==[0,0,1,1]
    }
    fn planned(&self,hit:&UiHit,right:bool,reg:&ItemRegistry,ids:MapItemIds,recipes:&[Recipe])->Option<Self>{
        let mut next=self.clone();
        match *hit{
            UiHit::Inventory(slot) if matches!(slot,0|2)=>{next.cursor=next.inv.click_slot(slot,next.cursor.take(),right,reg);}
            UiHit::Craft(cell) if cell<9=>{
                let mut holder=crate::item::Inventory::new();holder.slots[0]=next.grid.cells[cell];
                next.cursor=holder.click_slot(0,next.cursor.take(),right,reg);next.grid.cells[cell]=holder.slots[0];
            }
            UiHit::Output if !right&&next.cursor.is_none()=>{
                let expected=crate::item::ItemStack::new(reg,ids.empty,1);
                if next.grid.preview(recipes,reg)!=Some(expected){return None;}
                let result=next.grid.craft_once_with_remainders(recipes,reg)?;
                if result.output!=expected||!result.overflow.is_empty()||next.grid.cells.iter().any(Option::is_some){return None;}
                next.cursor=Some(result.output);
            }
            _=>return None,
        }
        if next==*self||!next.stock(reg,ids){return None;}Some(next)
    }
}
fn recipe(ids:MapItemIds)->Recipe{
    use crate::item::{ITEM_PAPER,ITEM_COMPASS};
    Recipe{name:"QA mapa vazio",pattern:(0..9).map(|i|Some(if i==4{ITEM_COMPASS}else{ITEM_PAPER})).collect(),width:3,height:3,ingredients:vec![],output:ids.empty,output_count:1,initial_planks:None}
}
fn point(rect:(f32,f32,f32,f32),w:u32,h:u32)->(u32,u32){
    ((((rect.0+rect.2)*0.5+1.)*0.5*w as f32).round()as u32,((1.-(rect.1+rect.3)*0.5)*0.5*h as f32).round()as u32)
}
fn roi(rect:(f32,f32,f32,f32),w:u32,h:u32)->Option<Rect>{
    let x0=((rect.0+1.)*0.5*w as f32).ceil()as u32+3;let x1=((rect.2+1.)*0.5*w as f32).floor()as u32-3;
    let y0=((1.-rect.3)*0.5*h as f32).ceil()as u32+3;let y1=((1.-rect.1)*0.5*h as f32).floor()as u32-3;
    if x0>=x1||y0>=y1||x1>w||y1>h{return None;}Some(Rect{x:x0,y:y0,w:x1-x0,h:y1-y0})
}
fn pointer_clear(p:(f32,f32),r:(f32,f32,f32,f32))->bool{
    p.0<r.0-0.12||p.0>r.2+0.12||p.1<r.1-0.12||p.1>r.3+0.12
}
#[derive(Clone,Copy,Debug)]
struct Rect{x:u32,y:u32,w:u32,h:u32}
const N:usize=1;
fn layout(width:u32,height:u32)->Result<[Rect;N],String>{
    if width<640||height<480{return Err("MLC surface too small".into());}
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
    pub(super) failure:Option<String>,pub(super) proven:bool,pub(super) digest:String,ui_roi:Option<Rect>,ui_pixels:Option<Vec<u8>>,trace:bool}
pub(super) struct Capture{regions:Option<[Region;N]>,ui:Option<Region>}
struct Region{buffer:g::Buffer,rect:Rect,pitch:usize}
impl Overlay{
    fn new(device:&g::Device,format:g::TextureFormat,capture:bool)->Self{
        let size=g::Extent3d{width:128,height:128*N as u32,depth_or_array_layers:1};
        let image=device.create_texture(&g::TextureDescriptor{label:Some("MLC typed visible ownership"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST,view_formats:&[]});
        let view=image.create_view(&Default::default());
        let layout=device.create_bind_group_layout(&g::BindGroupLayoutDescriptor{label:None,entries:&[
            g::BindGroupLayoutEntry{binding:0,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Texture{sample_type:g::TextureSampleType::Float{filterable:false},view_dimension:g::TextureViewDimension::D2,multisampled:false},count:None},
            g::BindGroupLayoutEntry{binding:1,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Buffer{ty:g::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]});
        let uniforms=std::array::from_fn(|_|device.create_buffer(&g::BufferDescriptor{label:None,size:32,usage:g::BufferUsages::UNIFORM|g::BufferUsages::COPY_DST,mapped_at_creation:false}));
        let bind=std::array::from_fn(|i|device.create_bind_group(&g::BindGroupDescriptor{label:None,layout:&layout,entries:&[g::BindGroupEntry{binding:0,resource:g::BindingResource::TextureView(&view)},g::BindGroupEntry{binding:1,resource:uniforms[i].as_entire_binding()}]}));
        let pl=device.create_pipeline_layout(&g::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
        let shader=device.create_shader_module(g::ShaderModuleDescriptor{label:None,source:g::ShaderSource::Wgsl(SHADER.replace("SRGB_CONST",if format.is_srgb(){"true"}else{"false"}).into())});
        let pipeline=device.create_render_pipeline(&g::RenderPipelineDescriptor{label:None,layout:Some(&pl),vertex:g::VertexState{module:&shader,entry_point:"vs",compilation_options:Default::default(),buffers:&[]},fragment:Some(g::FragmentState{module:&shader,entry_point:"fs",compilation_options:Default::default(),targets:&[Some(g::ColorTargetState{format,blend:None,write_mask:g::ColorWrites::ALL})]}),primitive:g::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
        Self{pipeline,image,bind,uniforms,pixels:Vec::new(),active:false,capture,bgra:matches!(format,g::TextureFormat::Bgra8Unorm|g::TextureFormat::Bgra8UnormSrgb),failure:None,proven:false,digest:String::new(),ui_roi:None,ui_pixels:None,trace:false}
    }
    fn update(&mut self,queue:&g::Queue,pixels:Vec<u8>){
        if self.pixels==pixels{return;}
        queue.write_texture(g::ImageCopyTexture{texture:&self.image,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},&pixels,g::ImageDataLayout{offset:0,bytes_per_row:Some(512),rows_per_image:Some(128*N as u32)},g::Extent3d{width:128,height:128*N as u32,depth_or_array_layers:1});
        self.digest=crate::updater::sha256_hex(&pixels);self.pixels=pixels;self.proven=false;
    }
    pub(super) fn draw_capture(&mut self,device:&g::Device,queue:&g::Queue,enc:&mut g::CommandEncoder,view:&g::TextureView,frame:&g::Texture,width:u32,height:u32)->Result<Capture,String>{
        if self.trace{println!("MLC_W_TRACE overlay_draw_enter active={} proven={} capture={}",self.active as u8,self.proven as u8,self.capture as u8);}
        if let Some(r)=self.ui_roi.take(){
            if self.active{return Err("MLC simultaneous native output and map overlays".into());}
            let pitch=((r.w as usize*4+255)/256)*256;
            let buffer=device.create_buffer(&g::BufferDescriptor{label:Some("MLC actual native output readback"),size:(pitch*r.h as usize)as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
            // Native HUD is already rendered; do not paint the output ROI.
            enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:frame,mip_level:0,origin:g::Origin3d{x:r.x,y:r.y,z:0},aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&buffer,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(pitch as u32),rows_per_image:Some(r.h)}},g::Extent3d{width:r.w,height:r.h,depth_or_array_layers:1});
            return Ok(Capture{regions:None,ui:Some(Region{buffer,rect:r,pitch})});
        }
        if !self.active{return Ok(Capture{regions:None,ui:None});}
        let rects=layout(width,height)?;
        if self.pixels.len()!=N*RGBA_BYTES{return Err("MLC missing projected pixels".into());}
        for(i,r)in rects.iter().enumerate(){queue.write_buffer(&self.uniforms[i],0,bytemuck::cast_slice(&[r.x,r.y,r.w,r.h,i as u32,0,0,0]));}
        {
            let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:Some("MLC actual typed HUD"),color_attachments:&[Some(g::RenderPassColorAttachment{view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Load,store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&self.pipeline);
            for(i,r)in rects.iter().enumerate(){pass.set_viewport(r.x as f32,r.y as f32,r.w as f32,r.h as f32,0.,1.);pass.set_scissor_rect(r.x,r.y,r.w,r.h);pass.set_bind_group(0,&self.bind[i],&[]);pass.draw(0..3,0..1);}
        }
        if !self.capture||self.proven{if self.trace{println!("MLC_W_TRACE overlay_draw_exit_no_readback");}return Ok(Capture{regions:None,ui:None});}
        let regions=rects.map(|r|{
            let pitch=((r.w as usize*4+255)/256)*256;
            let buffer=device.create_buffer(&g::BufferDescriptor{label:Some("MLC actual surface readback"),size:(pitch*r.h as usize)as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
            enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:frame,mip_level:0,origin:g::Origin3d{x:r.x,y:r.y,z:0},aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&buffer,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(pitch as u32),rows_per_image:Some(r.h)}},g::Extent3d{width:r.w,height:r.h,depth_or_array_layers:1});
            Region{buffer,rect:r,pitch}
        });if self.trace{println!("MLC_W_TRACE overlay_draw_exit_readback_queued");}Ok(Capture{regions:Some(regions),ui:None})
    }
}
impl Capture{
    pub(super) fn finish(self,device:&g::Device,overlay:&mut Overlay)->Result<(),String>{
        if overlay.trace{println!("MLC_W_TRACE overlay_finish_enter readback={}",self.regions.is_some() as u8);}
        if let Some(region)=self.ui{
            let slice=region.buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move |r|{let _=tx.send(r);});device.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
            let actual=slice.get_mapped_range();let mut bytes=Vec::new();
            for y in 0..region.rect.h as usize{let a=y*region.pitch;bytes.extend_from_slice(&actual[a..a+region.rect.w as usize*4]);}
            drop(actual);region.buffer.unmap();overlay.ui_pixels=Some(bytes);
            return Ok(());
        }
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
                if actual[j..j+4]!=expected{return Err(format!("MLC actual surface mismatch region {i} pixel {x},{y}: {:?} != {expected:?}",&actual[j..j+4]));}
            }}
            drop(actual);region.buffer.unmap();
        }overlay.proven=true;if overlay.trace{println!("MLC_W_TRACE overlay_finish_exit_readback");}Ok(())
    }
}

impl App{
    pub(super) fn map_live_fail(&mut self,error:String){
        if let Some(s)=self.map_live_session.as_mut(){if s.failure.is_none(){s.failure=Some(error);}}
    }
    pub(super) fn map_live_refuse_save(&mut self,error:&str){
        println!("MLC_SAVE_REFUSED {error}");
        self.map_live_fail(error.to_owned());
    }
    pub(super) fn map_live_refresh_worlds(&mut self){
        let result=self.map_live_session.as_ref().ok_or("MLC no session".to_owned()).and_then(|s|s.cap.recheck(false).map(|()|s.cap.entry()).map_err(|e|format!("MLC stale world list {e:?}")));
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
        self.map_live_session.as_ref().is_some_and(|s|!s.active&&s.cap.recheck(false).is_ok()&&entry.save_path==s.cap.path()&&entry.slug=="qa-map-app-live-craft"&&entry.seed==Some(carrier::MLC_SEED))
    }
    pub(super) fn map_live_title(&mut self){
        if let Some(s)=self.map_live_session.as_mut(){s.active=false;s.last_tick=None;s.presented=None;s.pending=None;s.close_expected=None;s.empty_roi=None;}
        self.current_world=None;
    }
    pub(super) fn map_live_restore_maps(&mut self,maps:MapStore)->Result<(),String>{
        if carrier::mlc_stage(&self.survival.inventory,&maps,&self.items,self.map_app_readonly.as_ref().ok_or("MLC missing registry")?.ids).is_err(){return Err("MLC malformed live rows".into());}
        let row=self.map_app_readonly.as_mut().ok_or("MLC no private registry")?;
        row.maps=maps;let s=self.map_live_session.as_mut().ok_or("MLC no live session")?;
        s.steps=Default::default();s.last_tick=None;s.active_ticks=0;s.inactive_ticks=0;s.changed=0;s.unknown=0;s.unloaded=0;s.active=true;s.presented=None;s.pending=None;s.close_expected=None;s.empty_roi=None;
        Ok(())
    }
    pub(super) fn map_live_mesh_residents(&mut self)->Result<(),String>{
        if !carrier::mlc_world_scope(&self.world)||!self.generation.is_dormant_map_readonly()||!self.meshing.is_dormant_map_readonly()
            ||!self.mesh_queue.is_empty()||!self.mesh_queued.is_empty()||!self.mesh_ready.is_empty(){return Err("MLC finite native stream preflight".into());}
        let exact=carrier::mlc_positions();
        if !self.streamer.activate_map_live_residents(&self.world,&exact){return Err("MLC fixed resident activation".into());}
        let gfx=self.gfx.as_mut().ok_or("MLC missing real Gfx")?;
        for cp in exact{
            let c=self.world.chunk(cp).ok_or("MLC missing native resident")?;
            let snapshot=ChunkSnapshot::capture_world(c,&self.world,Some(self.base_seed));
            let sections=crate::meshing::mesh_snapshot_sections(&snapshot,&self.world.registry);
            let connections=crate::occlusion::connectivity_with_summaries(&|x,y,z|snapshot.block_local(x,y,z),&self.world.registry,snapshot.section_summaries());
            if sections.iter().map(|m|m.quad_count()).sum::<usize>()==0{return Err("MLC empty native terrain mesh".into());}
            gfx.upload_chunk(cp,&sections,connections);
        }
        if gfx.chunks.len()!=9||self.streamer.active_count()!=9||self.streamer.pending_count()!=0{return Err("MLC native resident count mismatch".into());}
        println!("MLC_NATIVE_RESIDENTS_OK authored=9 resident=9 active=9 uploaded=9 pending=0 generation_workers=0 mesh_workers=0 no_ensure=1");
        Ok(())
    }
    fn map_live_runtime_valid(&self)->bool{
        self.map_live_session.as_ref().is_some_and(|s|s.active&&s.cap.recheck(false).is_ok()&&self.current_world.as_ref().is_some_and(|entry|entry.save_path==s.cap.path()))
            &&self.base_seed==carrier::MLC_SEED&&carrier::mlc_resident_scope(&self.world)&&self.streamer.active_count()==9
            &&carrier::mlc_positions().iter().all(|&p|self.streamer.is_active(p))
            &&self.streamer.pending_count()==0&&self.generation.is_dormant_map_readonly()&&self.meshing.is_dormant_map_readonly()
            &&self.mesh_queue.is_empty()&&self.mesh_queued.is_empty()&&self.mesh_ready.is_empty()&&self.eco.is_none()&&self.eco_texto.is_none()
            &&self.inactive.len()==2&&self.inactive.iter().all(|d|d.world.chunk_count()==0&&d.drops.is_empty()&&d.mobs.is_empty())
            &&self.survival.mode==GameMode::Survival&&!self.survival.is_dead()&&!self.player.flying&&!self.player.seated
            &&carrier::mlc_player_in_room(self.player.pos)&&self.native_clock.is_some()&&self.survival.offhand().is_none()&&self.survival.armor.iter().all(Option::is_none)
            &&self.mlc_runtime_inventory()
            &&self.furnaces.is_empty()&&self.chests.is_empty()&&self.drops.is_empty()&&self.orbs.is_empty()&&self.mobs.is_empty()
            &&self.enchanting.is_empty()&&self.anvils.is_empty()&&self.brewing.is_empty()&&self.wither.is_none()&&self.beacons.is_empty()
    }
    pub(super) fn map_live_save_ready(&self)->bool{
        matches!(self.screen,ShellScreen::Playing|ShellScreen::Paused)&&self.map_live_runtime_valid()
            &&!self.ui_open&&self.cursor_stack.is_none()&&self.craft_grid.cells.iter().all(Option::is_none)
            &&self.map_app_readonly.as_ref().is_some_and(|r|carrier::mlc_stage(&self.survival.inventory,&r.maps,&self.items,r.ids).is_ok())
    }
    pub(super) fn map_live_projection(&self)->Result<carrier::AppProjection,String>{
        if !self.map_live_save_ready(){return Err("MLC unsafe native snapshot".into());}
        let row=self.map_app_readonly.as_ref().ok_or("MLC missing native map store")?;
        let player=save::PlayerSave::new(self.player.pos,self.player.yaw,self.player.pitch,self.spawn,self.survival.clone());
        carrier::mlc_project(&self.world,&player,&self.chests,&self.drops,&row.maps,&self.items,row.ids).map_err(|e|format!("MLC native projection {e:?}"))
    }
    pub(super) fn map_live_publish(&mut self,path:&Path,bytes:&[u8])->Result<(),String>{
        let s=self.map_live_session.as_mut().ok_or("MLC no save owner")?;
        if !s.active||path!=s.cap.path(){return Err("MLC nonbound path".into());}
        s.cap.commit(bytes)?;s.saves+=1;
        println!("MLC_SAVE_OK stage={} atomic_replace=1 native_cold=1 tracker_persisted=0 saves={} digest={}",s.cap.stage(),s.saves,s.cap.digest());Ok(())
    }
    pub(super) fn map_live_ticks(&mut self,before:u64,after:crate::native_world_clock::Clock){
        if self.map_live_session.is_none(){return;}
        let traced=self.map_live_session.as_ref().is_some_and(|s|s.trace_redraws>0);
        if traced{println!("MLC_W_TRACE native_ticks_enter before={before} after={} x={:.5} z={:.5}",after.simulated_ticks(),self.player.pos.x,self.player.pos.z);}
        let result=(||->Result<(),String>{
            let s=self.map_live_session.as_mut().ok_or("MLC session missing")?;
            if !s.active{return Err("MLC native tick outside live room".into());}
            let next=after.simulated_ticks();let delta=next.checked_sub(before).ok_or("MLC backwards clock")?;
            if delta>2||s.last_tick.is_some_and(|v|v!=before){return Err("MLC nonnative tick sequence".into());}
            s.last_tick=Some(next);if delta==0{return Ok(());}
            if !carrier::mlc_player_in_room(self.player.pos)||!carrier::mlc_resident_scope(&self.world){return Err("MLC player/resident boundary".into());}
            let row=self.map_app_readonly.as_mut().ok_or("MLC native store absent")?;
            if row.maps.is_empty(){
                println!("MLC_TICK_NO_MAP_OK before={before} clock={next} delta={delta} maps=0");
                return Ok(());
            }
            let(id,active)=selected_map(&row.maps,&self.survival.inventory,row.ids,&self.items)?;
            let mut changed=0usize;let mut unknown=0usize;let mut missing=0usize;
            for _ in 0..delta{
                if traced{println!("MLC_W_TRACE sample_enter step={} active={}",s.steps.step(id),active as u8);}
                let report=s.steps.tick(&mut row.maps,id,&self.world,self.player.pos.x as f64,self.player.pos.z as f64,active,true).map_err(|e|format!("MLC actual sampled tick {e:?}"))?;
                if traced{println!("MLC_W_TRACE sample_exit step={} changed={}",s.steps.step(id),report.changed);}
                if report.stepped!=active{return Err("MLC selected tick ownership".into());}
                changed+=report.changed;unknown+=report.unresolved_columns;missing+=report.unloaded_pixels;
                if active{s.active_ticks+=1;}else{s.inactive_ticks+=1;}
            }
            s.changed+=changed;s.unknown+=unknown;s.unloaded+=missing;
            println!("MLC_TICK_OK before={before} clock={next} delta={delta} selected={} active={} step={} x={:.5} z={:.5} changed={changed} unknown={unknown} nonresident={missing}",self.survival.inventory.selected,active as u8,s.steps.step(id),self.player.pos.x,self.player.pos.z);
            Ok(())
        })();
        if traced{println!("MLC_W_TRACE native_ticks_exit ok={}",result.is_ok() as u8);}
        if let Err(e)=result{self.map_live_fail(e);}
    }
    fn mlc_runtime_inventory(&self)->bool{
        let Some(r)=self.map_app_readonly.as_ref()else{return false;};
        let Some(s)=self.map_live_session.as_ref()else{return false;};
        if self.ui_open{
            s.cap.stage()==0&&r.maps.is_empty()&&self.craft_grid.width==3&&self.craft_grid.height==3
                &&UiState::of(self).stock(&self.items,r.ids)&&self.cpu_grid.iter().all(Option::is_none)
                &&self.furnace_open.is_none()&&self.chest_open.is_none()&&self.dispenser_open.is_none()
                &&self.enchant_open.is_none()&&self.anvil_open.is_none()&&self.brewing_open.is_none()
                &&self.machine_open.is_none()&&self.trade_open.is_none()
        }else{
            self.cursor_stack.is_none()&&self.craft_grid.cells.iter().all(Option::is_none)&&self.cpu_grid.iter().all(Option::is_none)
                &&carrier::mlc_stage(&self.survival.inventory,&r.maps,&self.items,r.ids).is_ok_and(|v|v>=s.cap.stage()&&v<=s.cap.stage()+1)
        }
    }
    pub(super) fn mlc_right_preflight(&mut self,initial:bool)->bool{
        if !initial{return true;}
        let Some(s)=self.map_live_session.as_ref()else{return true;};
        if !s.active||s.cap.recheck(false).is_err()||self.ui_open||!self.grabbed||sneak_pressed(self.mod_keys())||!self.mlc_runtime_inventory(){println!("MLC_INPUT_REFUSED right_scope");return true;}
        let Some(r)=self.map_app_readonly.as_ref()else{return true;};
        let Ok(stage)=carrier::mlc_stage(&self.survival.inventory,&r.maps,&self.items,r.ids)else{return true;};
        let hit=raycast(&self.world,self.player.eye(),self.player.look_dir(),6.0);
        if stage==0&&s.cap.stage()==0&&hit.is_some_and(|h|h.block==carrier::MLC_TABLE&&h.id==CRAFTING_TABLE){
            println!("MLC_NATIVE_TABLE_RAY_OK x=-58 y=150 z=2");return false; // native use_right_body performs actual UI open
        }
        if stage!=1||s.cap.stage()!=1||hit.is_some(){println!("MLC_INPUT_REFUSED real_air_blank_required");return true;}
        use crate::cartography_item_carrier::{self as native,MapHand,EmptyMapUse,MapDelivery};
        let pos=self.player.pos.block_pos();let ids=r.ids;let mut planned=r.maps.clone();let mut inv=self.survival.inventory.clone();let mut off=self.survival.offhand();
        let expected=native::use_empty_map(&mut planned,&self.items,ids,&mut inv,&mut off,MapHand::Main,false,false,pos.x,pos.z,self.world.dimension);
        if !matches!(expected,Ok(EmptyMapUse::ServerConsume{map_id,delivery:MapDelivery::Hand})if map_id.value()==0)
            ||off.is_some()||!matches!(carrier::mlc_stage(&inv,&planned,&self.items,ids),Ok(2)){println!("MLC_INPUT_REFUSED activation_candidate");return true;}
        let r=self.map_app_readonly.as_mut().unwrap();let mut off=self.survival.offhand();
        let got=native::use_empty_map(&mut r.maps,&self.items,ids,&mut self.survival.inventory,&mut off,MapHand::Main,false,false,pos.x,pos.z,self.world.dimension);
        if got!=expected||r.maps!=planned||self.survival.inventory!=inv||off.is_some(){self.map_live_fail("MLC native activation diverged".into());return true;}
        println!("MLC_NATIVE_ACTIVATE_OK actual_ray_miss=1 native_hand=1 map_id=0 maps=1 blank=0 disk_pending=1");
        true
    }
    pub(super) fn mlc_click_preflight(&mut self,hit:&UiHit,right:bool)->bool{
        if !self.ui_open||!self.mlc_runtime_inventory()||ui_shift_pressed(self.mod_keys()){println!("MLC_INPUT_REFUSED modal_or_shift");return false;}
        let r=self.map_app_readonly.as_ref().unwrap();let current=UiState::of(self);
        let s=self.map_live_session.as_mut().unwrap();
        if s.cap.recheck(false).is_err()||s.pending.is_some()||s.presented.as_ref()!=Some(&current){println!("MLC_INPUT_REFUSED stale_preview");return false;}
        let Some(next)=current.planned(hit,right,&self.items,r.ids,&self.recipes)else{println!("MLC_INPUT_REFUSED invalid_click");return false;};
        s.presented=None;s.pending=Some(next);
        true
    }
    fn mlc_after_native_click(&mut self)->Result<(),String>{
        let actual=UiState::of(self);let s=self.map_live_session.as_mut().unwrap();
        if let Some(expected)=s.close_expected.take(){if self.ui_open||actual.inv!=expected||actual.cursor.is_some()||actual.grid.cells.iter().any(Option::is_some){return Err("MLC native close return differed".into());}}
        if let Some(expected)=s.pending.take(){
            if actual!=expected{return Err("MLC actual native click diverged".into());}
            println!("MLC_NATIVE_UI_CLICK_OK staged=1 disk_unchanged=1");
        }
        Ok(())
    }
    pub(super) fn mlc_close_preflight(&mut self)->bool{
        if !self.mlc_runtime_inventory()||self.map_live_session.as_ref().is_none_or(|s|s.cap.recheck(false).is_err()){println!("MLC_INPUT_REFUSED close_scope");return false;}
        let r=self.map_app_readonly.as_ref().unwrap();let mut inv=self.survival.inventory.clone();let mut grid=self.craft_grid.clone();let mut cpu=self.cpu_grid.clone();let mut cursor=self.cursor_stack;
        let returned=crate::crafting::take_menu_stacks(&mut grid,&mut cpu,&mut cursor);
        if returned.into_iter().any(|x|inv.add(x,&self.items).is_some())||carrier::mlc_stage(&inv,&r.maps,&self.items,r.ids).is_err(){println!("MLC_INPUT_REFUSED close_noncanonical_or_overflow");return false;}
        if let Some(s)=self.map_live_session.as_mut(){s.presented=None;s.pending=None;s.close_expected=Some(inv);s.empty_roi=None;}
        true
    }
    pub(super) fn map_live_prepare_overlay(&mut self)->Result<(),String>{
        let s=self.map_live_session.as_ref().ok_or("MLC missing session")?;
        let traced=s.trace_redraws>0;
        if traced{println!("MLC_W_TRACE prepare_overlay_enter");}
        if let Some(e)=s.failure.as_ref(){return Err(e.clone());}
        s.cap.recheck(false).map_err(|e|format!("MLC stale lease {e:?}"))?;
        let live=matches!(self.screen,ShellScreen::Playing|ShellScreen::Paused);
        if live&&!self.map_live_runtime_valid(){s.cap.recheck(false).map_err(|e|format!("MLC stale lease {e:?}"))?;return Err("MLC unsupported runtime state or resident boundary".into());}
        if matches!(self.screen,ShellScreen::Death|ShellScreen::Settings|ShellScreen::Create){return Err("MLC unsupported shell".into());}
        let capture=s.cap.capture();
        let row=self.map_app_readonly.as_ref().ok_or("MLC native map rows missing")?;
        let pixels=if self.screen==ShellScreen::Playing&&!self.ui_open&&!row.maps.is_empty()&&self.survival.inventory.selected==0{
            let(id,active)=selected_map(&row.maps,&self.survival.inventory,row.ids,&self.items)?;
            if !active{return Err("MLC visible selection mismatch".into());}Some(paint(&row.maps,id)?)
        }else{None};
        let ui=if self.ui_open&&s.presented.as_ref()!=Some(&UiState::of(self)){
            let layout=self.personal_inventory_layout();
            if !pointer_clear(self.mouse_ndc,layout.output){None}else{
                let g=self.gfx.as_ref().ok_or("MLC actual UI requires Gfx")?;
                Some(roi(layout.output,g.config.width,g.config.height).ok_or("MLC output ROI outside surface")?)
            }
        }else{None};
        let Some(gfx)=self.gfx.as_mut()else{return Ok(());};
        if pixels.is_some()||ui.is_some(){if gfx.map_app_overlay.is_none(){gfx.map_app_overlay=Some(Overlay::new(&gfx.device,gfx.config.format,capture));}}
        if let Some(overlay)=gfx.map_app_overlay.as_mut(){
            if let Some(pixels)=pixels{
                if !overlay.active{overlay.proven=false;}
                overlay.active=true;overlay.update(&gfx.queue,pixels);
            }else{overlay.active=false;}
            overlay.ui_roi=ui;overlay.trace=traced;
        }
        if traced{println!("MLC_W_TRACE prepare_overlay_exit");}
        Ok(())
    }
    fn map_live_after_present(&mut self)->Result<(),String>{
        if self.map_live_session.as_ref().is_some_and(|s|s.trace_redraws>0){println!("MLC_W_TRACE after_present_enter");}
        let gfx=self.gfx.as_mut().ok_or("MLC real surface missing")?;
        if let Some(e)=gfx.map_app_overlay.as_ref().and_then(|o|o.failure.as_ref()){return Err(e.clone());}
        let ui_pixels=gfx.map_app_overlay.as_mut().and_then(|o|o.ui_pixels.take());
        let (w,h)=(gfx.config.width,gfx.config.height);
        let visible=gfx.map_app_overlay.as_ref().is_some_and(|m|m.active);
        let surface_proven=gfx.map_app_overlay.as_ref().is_some_and(|m|m.active&&m.proven);
        let surface_sha=gfx.map_app_overlay.as_ref().filter(|m|m.active).map(|m|m.digest.clone()).unwrap_or("none".into());
        let layout=if self.ui_open{Some(self.personal_inventory_layout())}else{None};
        let ui_state=if self.ui_open{Some(UiState::of(self))}else{None};
        let row=self.map_app_readonly.as_ref().ok_or("MLC native map rows missing")?;
        let s=self.map_live_session.as_mut().ok_or("MLC session missing")?;
        if let Some(e)=s.failure.as_ref(){return Err(e.clone());}
        if let (Some(bytes),Some(ui),Some(layout))=(ui_pixels,ui_state.as_ref(),layout.as_ref()){
            let preview=ui.grid.preview(&self.recipes,&self.items).is_some();
            if !preview&&s.empty_roi.is_none(){s.empty_roi=Some(bytes.clone());}
            let baseline=s.empty_roi.as_ref().ok_or("MLC missing actual empty output baseline")?;
            if baseline.len()!=bytes.len(){return Err("MLC output ROI geometry changed".into());}
            let changed=baseline.chunks_exact(4).zip(bytes.chunks_exact(4)).filter(|(a,b)|a!=b).count();
            if preview&&(changed==0)||!preview&&changed!=0{return Err("MLC actual native output pixels contradict preview".into());}
            s.ui_serial+=1;s.presented=Some(ui.clone());
            let mut spots=Vec::new();
            for i in [0,1,2]{let(x,y)=point(layout.inventory[i],w,h);spots.push(format!("i{i}={x},{y}"));}
            for(i,r)in layout.craft.iter().enumerate(){let(x,y)=point(*r,w,h);spots.push(format!("c{i}={x},{y}"));}
            let(x,y)=point(layout.output,w,h);spots.push(format!("out={x},{y}"));
            println!("MLC_UI_FRAME_OK serial={} preview={} output_pixels={} changed={} roi_sha={} {} size={}x{}",s.ui_serial,preview as u8,bytes.len()/4,changed,crate::updater::sha256_hex(&bytes),spots.join(" "),w,h);
        }
        let screen=format!("{:?}",self.screen);let clock=self.native_clock.map(|c|c.simulated_ticks()).unwrap_or(0);
        let map=row.maps.id_from_value(0).and_then(|id|row.maps.get(id).map(|m|(id,m)));
        let (step,nonzero,far,unknown_pixel)=map.map_or((0,0,0,0),|(id,m)|(s.steps.step(id),m.colors().iter().filter(|&&x|x!=0).count(),m.color(127,79).unwrap_or(255),m.color(6,75).unwrap_or(255)));
        let stage=if self.ui_open{0}else{carrier::mlc_stage(&self.survival.inventory,&row.maps,&self.items,row.ids).unwrap_or(s.cap.stage())};
        let ray=raycast(&self.world,self.player.eye(),self.player.look_dir(),6.0).is_some();
        let line=format!("MLC_FRAME_OK screen={screen} stage={stage} durable={} ui={} ray_hit={} clock={clock} step={step} active_ticks={} inactive_ticks={} selected={} x={:.5} y={:.5} z={:.5} yaw={:.5} pitch={:.5} maps={} nonzero={nonzero} far={far} unknown_pixel={unknown_pixel} unknown={} nonresident={} resident={} active={} pending={} drawn={} quads={} panel={} pixels={} surface_sha={surface_sha} store_sha={} save_sha={} saves={} source={}",
            s.cap.stage(),self.ui_open as u8,ray as u8,s.active_ticks,s.inactive_ticks,self.survival.inventory.selected,self.player.pos.x,self.player.pos.y,self.player.pos.z,self.player.yaw,self.player.pitch,row.maps.len(),s.unknown,s.unloaded,self.world.chunk_count(),self.streamer.active_count(),self.streamer.pending_count(),self.last_draw.chunks_drawn,self.last_draw.quads_drawn,visible as u8,if surface_proven{65536}else{0},crate::updater::sha256_hex(&row.maps.encode()),s.cap.digest(),s.saves,s.cap.source());
        if s.last_frame!=line{s.last_frame=line.clone();println!("{line}");}
        if s.trace_redraws>0{println!("MLC_W_TRACE after_present_exit");}
        Ok(())
    }
}
struct LiveApp{app:App,error:Option<String>}
impl LiveApp{
    fn new(cap:Capability)->Result<Self,String>{
        let loaded=cap.load().map_err(|e|format!("{e:?}"))?;let game=loaded.game;
        let player=game.player.ok_or("MLC no native player")?;
        let initial=Initial{world:game.world,player,registry:loaded.registry,maps:loaded.maps,ids:loaded.ids,seed:carrier::MLC_SEED};
        let audio_path=cap.root().join("mlc-audio.cfg");
        let mut app=App::build_inner(||AudioEngine::without_output_for_qa(audio_path),Some(initial));
        let ids=app.map_app_readonly.as_ref().ok_or("MLC no private registry")?.ids;
        if !app.recipes.is_empty(){return Err("MLC nonprivate recipes".into());}app.recipes.push(recipe(ids));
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
                    if self.app.ui_open{return matches!(code,KeyCode::Escape|KeyCode::KeyE|KeyCode::ShiftLeft|KeyCode::ShiftRight);}
                    let mapped=self.app.map_app_readonly.as_ref().is_some_and(|r|!r.maps.is_empty());
                    if mapped{matches!(code,KeyCode::KeyW|KeyCode::Escape|KeyCode::Digit1|KeyCode::Digit2)}
                    else{matches!(code,KeyCode::Escape)}
                }else{matches!(code,KeyCode::Enter|KeyCode::Escape|KeyCode::ArrowUp|KeyCode::ArrowDown|KeyCode::Tab|KeyCode::KeyW|KeyCode::KeyS|KeyCode::Space)}
            }
            WindowEvent::MouseInput{button,..}=>self.app.screen!=ShellScreen::Playing||if self.app.ui_open{matches!(button,MouseButton::Left|MouseButton::Right)}else{*button==MouseButton::Right},
            WindowEvent::MouseWheel{..}=>false,
            WindowEvent::CloseRequested=>!self.app.ui_open,
            _=>true
        }
    }
}
impl ApplicationHandler for LiveApp{
    fn resumed(&mut self,e:&ActiveEventLoop){
        self.app.resumed(e);
        if let Some(gfx)=self.app.gfx.as_ref(){gfx.window.set_title("TechCraft MLC QA - mapa vivo fabricacao");}
    }
    fn window_event(&mut self,e:&ActiveEventLoop,id:WindowId,event:WindowEvent){
        let w_event=matches!(&event,WindowEvent::KeyboardInput{event,..}if event.physical_key==PhysicalKey::Code(KeyCode::KeyW)&&!event.repeat);
        if w_event&&matches!(&event,WindowEvent::KeyboardInput{event,..}if event.state==ElementState::Pressed){
            if let Some(s)=self.app.map_live_session.as_mut(){s.trace_redraws=12;s.trace_events=16;s.repeat_marked=false;}
        }
        let trace_any=self.app.map_live_session.as_mut().is_some_and(|s|{if s.trace_events==0{return false;}s.trace_events-=1;true});
        let at=trace_any.then(std::time::Instant::now);
        if trace_any{match &event{WindowEvent::KeyboardInput{event,..}=>println!("MLC_EVENT_TRACE window keyboard={:?} state={:?} repeat={}",event.physical_key,event.state,event.repeat),WindowEvent::RedrawRequested=>println!("MLC_EVENT_TRACE window redraw"),_=>println!("MLC_EVENT_TRACE window kind={:?}",std::mem::discriminant(&event))}}
        let trace_redraw=matches!(&event,WindowEvent::RedrawRequested)&&self.app.map_live_session.as_ref().is_some_and(|s|s.trace_redraws>0);
        if w_event||trace_redraw{println!("MLC_W_TRACE event_enter w_event={} redraw={} x={:.5} clock={:?}",w_event as u8,trace_redraw as u8,self.app.player.pos.x,self.app.native_clock.map(|c|c.simulated_ticks()));}
        // Native C movement reads the held-key set (physical press/release).
        // A repeated already-held W is not an accepted input or a state
        // transition. Dropping this exact no-op prevents X11 repeat backlog
        // from starving redraw; every real event/redraw retains full lease.
        let redundant_w=matches!(&event,WindowEvent::KeyboardInput{event,..}if event.physical_key==PhysicalKey::Code(KeyCode::KeyW)&&event.state==ElementState::Pressed&&event.repeat)
            &&self.app.screen==ShellScreen::Playing&&!self.app.ui_open&&self.app.keys.contains(&KeyCode::KeyW)
            &&self.app.map_live_session.as_ref().is_some_and(|s|s.active)
            &&self.app.map_app_readonly.as_ref().is_some_and(|r|!r.maps.is_empty());
        if redundant_w{
            if let Some(s)=self.app.map_live_session.as_mut(){if !s.repeat_marked{s.repeat_marked=true;println!("MLC_HELD_REPEAT_NOOP physical_w=1 already_held=1 forwarded=0");}}
            return;
        }
        let refused=self.app.map_live_session.as_ref().is_none_or(|s|s.cap.recheck(false).is_err());
        if let Some(t)=at{println!("MLC_EVENT_TRACE window lease_elapsed_ms={:.3} allowed={}",t.elapsed().as_secs_f64()*1000.,(!refused) as u8);}
        if refused{self.stop(e,"MLC stale pre-event lease".into());return;}
        if !self.safe_event(&event){
            if matches!(event,WindowEvent::KeyboardInput{ref event,..}if event.state==ElementState::Pressed&&!event.repeat)||matches!(event,WindowEvent::MouseInput{state:ElementState::Pressed,..}|WindowEvent::CloseRequested){println!("MLC_UNSUPPORTED_INPUT_REFUSED");}
            return;
        }
        let redraw=matches!(event,WindowEvent::RedrawRequested);let presented_screen=self.app.screen;
        let before=self.app.gfx.as_ref().map(|gfx|gfx.frames_presented).unwrap_or(0);
        if w_event||trace_redraw{println!("MLC_W_TRACE event_forward_begin");}
        self.app.window_event(e,id,event);
        if w_event||trace_redraw{println!("MLC_W_TRACE event_forward_end");}
        if let Some(t)=at{println!("MLC_EVENT_TRACE window forwarding_elapsed_ms={:.3}",t.elapsed().as_secs_f64()*1000.);}
        if let Err(msg)=self.app.mlc_after_native_click(){self.stop(e,msg);return;}
        if let Some(msg)=self.app.map_live_session.as_ref().and_then(|s|s.failure.clone()){self.stop(e,msg);return;}
        if self.app.screen==ShellScreen::Death{self.stop(e,"MLC unsupported death".into());return;}
        if redraw&&self.app.screen==presented_screen&&self.app.gfx.as_ref().is_some_and(|gfx|gfx.frames_presented>before){
            if let Err(err)=self.app.map_live_after_present(){self.stop(e,err);}
        }
        if trace_redraw{if let Some(s)=self.app.map_live_session.as_mut(){s.trace_redraws=s.trace_redraws.saturating_sub(1);}}
    }
    fn device_event(&mut self,e:&ActiveEventLoop,id:DeviceId,event:DeviceEvent){
        let trace_any=self.app.map_live_session.as_mut().is_some_and(|s|{if s.trace_events==0{return false;}s.trace_events-=1;true});
        let at=trace_any.then(std::time::Instant::now);
        if trace_any{println!("MLC_EVENT_TRACE device event={event:?}");}
        let allowed=self.app.screen==ShellScreen::Playing&&self.app.map_live_session.as_ref().is_some_and(|s|s.cap.recheck(false).is_ok());
        if let Some(t)=at{println!("MLC_EVENT_TRACE device lease_elapsed_ms={:.3} allowed={}",t.elapsed().as_secs_f64()*1000.,allowed as u8);}
        if allowed{self.app.device_event(e,id,event);}
        if let Some(t)=at{println!("MLC_EVENT_TRACE device forwarding_elapsed_ms={:.3}",t.elapsed().as_secs_f64()*1000.);}
    }
}
pub(crate) fn run(cap:Capability)->Result<(),String>{
    let event=EventLoop::new().map_err(|e|e.to_string())?;event.set_control_flow(ControlFlow::Poll);
    let mut state=LiveApp::new(cap)?;event.run_app(&mut state).map_err(|e|e.to_string())?;
    if let Some(err)=state.error.or(state.app.startup_error){return Err(err);}Ok(())
}
