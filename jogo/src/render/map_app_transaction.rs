//! MGT dedicated actual App/Gfx, one authenticated zoom. The ordinary input,
// update, streaming, save, death and shell handlers are never delegated.
use super::*;
use crate::{launch_root::map_runtime::app_transaction::Capability,
    cartography_core::MapStore,cartography_item_carrier::MapItemIds,
    cartography_table_session::{self as table,Stack,InputSlot},cartography_raster_rgba::{self as rgba,RGBA_BYTES},
    save::cartography_native_qa as carrier};
use std::{num::NonZeroU8,time::Duration};
use wgpu as g;
pub(super) struct Initial{pub(super) world:World,pub(super) player:save::PlayerSave,pub(super) registry:ItemRegistry,pub(super) maps:MapStore,pub(super) ids:MapItemIds,pub(super) seed:u64}
pub(super) struct Maps{pub(super) maps:MapStore,pub(super) ids:MapItemIds}
fn frozen(app:&App,cap:&Capability)->Result<(),String>{
    if app.current_world.is_some()||!app.inactive.is_empty()||app.world.chunk_count()!=1||app.base_seed!=carrier::TX_SEED||app.streamer.active_count()!=0
        ||!app.generation.is_dormant_map_readonly()||!app.meshing.is_dormant_map_readonly()
        ||!app.mesh_queue.is_empty()||!app.mesh_ready.is_empty()||!app.mesh_queued.is_empty()||!app.recipes.is_empty()
        ||!app.keys.is_empty()||app.mouse_left||app.mouse_right||app.grabbed||!app.furnaces.is_empty()||!app.chests.is_empty()||!app.drops.is_empty(){
        return Err("MGT frozen native state/worker contract changed".into());
    }
    let rows=app.map_app_readonly.as_ref().ok_or("Missing MGT store")?;
    let p=save::PlayerSave::new(app.player.pos,app.player.yaw,app.player.pitch,app.spawn,app.survival.clone());
    cap.check_snapshot(&app.world,&p,&rows.maps,&app.items,rows.ids).map_err(|e|format!("MGT_STALE_OR_NATIVE_STATE {e:?}"))
}
#[derive(Clone,Copy,Debug)]
struct Rect{x:u32,y:u32,w:u32,h:u32}
impl Rect{fn hits(self,x:f64,y:f64)->bool{x>=self.x as f64&&x<(self.x+self.w)as f64&&y>=self.y as f64&&y<(self.y+self.h)as f64}}
const N:usize=6;
// Slot0 map, slot1 paper, table map, table material, output, cursor.
fn layout(width:u32,height:u32)->Result<[Rect;N],String>{
    if width<1100||height<600{return Err("MGT surface too small".into());}
    let x=30;let y=(height-320)/2;
    Ok([(0,188),(192,188),(0,0),(192,0),(384,0),(384,188)].map(|(dx,dy)|Rect{x:x+dx,y:y+dy,w:128,h:128}))
}
#[derive(Clone)]
struct Work{model:table::Session,inv:[Option<Stack>;2]}
impl Work{
    fn new(app:&App)->Result<Self,String>{
        let rows=app.map_app_readonly.as_ref().ok_or("No MGT store")?;
        let read=|i:usize|rows.ids.model_stack(app.survival.inventory.slots[i].ok_or("Missing native input")?,&rows.maps,&app.items).map_err(|e|format!("{e:?}"));
        let inv=[read(0)?,read(1)?];let cap=NonZeroU8::new(64).unwrap();
        Ok(Self{model:table::Session::new(table::Caps{map:cap,material:cap}),inv})
    }
    fn click(&mut self,slot:usize,maps:&MapStore)->Result<bool,table::Error>{
        match slot{0|1=>self.model.exchange_cursor(&mut self.inv[slot],maps),2=>self.model.click_input(InputSlot::Map,maps),3=>self.model.click_input(InputSlot::Material,maps),_=>Ok(false)}
    }
}
#[derive(Clone,Copy)]
enum Tile{Empty,Stack(Stack),Preview}
fn tiles(app:&App,work:Option<&Work>)->Result<[Tile;N],String>{
    let rows=app.map_app_readonly.as_ref().ok_or("Missing MGT rows")?;
    let read=|i:usize|->Result<Option<Stack>,String>{let Some(s)=app.survival.inventory.slots[i]else{return Ok(None)};rows.ids.model_stack(s,&rows.maps,&app.items).map_err(|e|format!("{e:?}"))};
    let (inv,inputs,cursor,preview)=if let Some(w)=work{
        let slots=w.model.inputs();
        (w.inv,[slots.input.map(Stack::Map),slots.material.map(Stack::Material)],w.model.cursor(),w.model.preview(&rows.maps).is_ok())
    }else{([read(0)?,read(1)?],[None,None],None,false)};
    let tile=|x:Option<Stack>|x.map(Tile::Stack).unwrap_or(Tile::Empty);
    Ok([tile(inv[0]),tile(inv[1]),tile(inputs[0]),tile(inputs[1]),if preview{Tile::Preview}else{Tile::Empty},tile(cursor)])
}
fn paint(tiles:[Tile;N],maps:&MapStore)->Result<Vec<u8>,String>{
    let mut all=vec![0;N*RGBA_BYTES];
    for (tile,dst) in tiles.into_iter().zip(all.chunks_exact_mut(RGBA_BYTES)){
        match tile{
            Tile::Stack(Stack::Map(m))=>{
                rgba::convert_map(maps,m.id,dst).map_err(|e|format!("{e:?}"))?;
                // Blank native map transparency is visibly composited over
                // the exact same checkerboard as a prospective zoom (no ID).
                for (i,p) in dst.chunks_exact_mut(4).enumerate(){if p[3]==0{let c=if (i%128/8+i/128/8)%2==0{88}else{112};p.copy_from_slice(&[c,c,c,255]);}}
            }
            Tile::Preview=>{for(i,p)in dst.chunks_exact_mut(4).enumerate(){let c=if(i%128/8+i/128/8)%2==0{88}else{112};p.copy_from_slice(&[c,c,c,255]);}}
            Tile::Stack(Stack::Material(m))=>{
                if m.kind!=crate::cartography_core::Material::Paper{return Err("MGT only paper material".into());}
                for(i,p)in dst.chunks_exact_mut(4).enumerate(){let x=i%128;let y=i/128;let c=if (18..110).contains(&x)&&(12..116).contains(&y){if y%15==0{180}else{235}}else{45};p.copy_from_slice(&[c,c,c,255]);}
            }
            Tile::Empty=>{for p in dst.chunks_exact_mut(4){p.copy_from_slice(&[45,45,45,255]);}}
        }
    }Ok(all)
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
 let c=textureLoad(image,vec2<i32>(rel+vec2<u32>(0u,128u*rect.tile.x)),0);
 if SRGB {
   let v=select(c.rgb/12.92,pow((c.rgb+vec3<f32>(0.055))/1.055,vec3<f32>(2.4)),c.rgb>vec3<f32>(0.04045));
   return vec4(v,c.a);
 }
 return c;
}"#;
pub(super) struct Overlay{pipeline:g::RenderPipeline,image:g::Texture,bind:[g::BindGroup;N],uniforms:[g::Buffer;N],pixels:Vec<u8>,bgra:bool,
    pub(super) failure:Option<String>,pub(super) proven:bool,pub(super) digest:String}
pub(super) struct Capture{regions:[Region;N]}
struct Region{buffer:g::Buffer}
impl Overlay{
    fn new(device:&g::Device,format:g::TextureFormat)->Self{
        let size=g::Extent3d{width:128,height:128*N as u32,depth_or_array_layers:1};
        let image=device.create_texture(&g::TextureDescriptor{label:Some("MGT typed visible ownership"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST,view_formats:&[]});
        let view=image.create_view(&Default::default());
        let layout=device.create_bind_group_layout(&g::BindGroupLayoutDescriptor{label:None,entries:&[
            g::BindGroupLayoutEntry{binding:0,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Texture{sample_type:g::TextureSampleType::Float{filterable:false},view_dimension:g::TextureViewDimension::D2,multisampled:false},count:None},
            g::BindGroupLayoutEntry{binding:1,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Buffer{ty:g::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None}]});
        let uniforms=std::array::from_fn(|_|device.create_buffer(&g::BufferDescriptor{label:None,size:32,usage:g::BufferUsages::UNIFORM|g::BufferUsages::COPY_DST,mapped_at_creation:false}));
        let bind=std::array::from_fn(|i|device.create_bind_group(&g::BindGroupDescriptor{label:None,layout:&layout,entries:&[g::BindGroupEntry{binding:0,resource:g::BindingResource::TextureView(&view)},g::BindGroupEntry{binding:1,resource:uniforms[i].as_entire_binding()}]}));
        let pl=device.create_pipeline_layout(&g::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
        let shader=device.create_shader_module(g::ShaderModuleDescriptor{label:None,source:g::ShaderSource::Wgsl(SHADER.replace("SRGB_CONST",if format.is_srgb(){"true"}else{"false"}).into())});
        let pipeline=device.create_render_pipeline(&g::RenderPipelineDescriptor{label:None,layout:Some(&pl),vertex:g::VertexState{module:&shader,entry_point:"vs",compilation_options:Default::default(),buffers:&[]},fragment:Some(g::FragmentState{module:&shader,entry_point:"fs",compilation_options:Default::default(),targets:&[Some(g::ColorTargetState{format,blend:None,write_mask:g::ColorWrites::ALL})]}),primitive:g::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
        Self{pipeline,image,bind,uniforms,pixels:Vec::new(),bgra:matches!(format,g::TextureFormat::Bgra8Unorm|g::TextureFormat::Bgra8UnormSrgb),failure:None,proven:false,digest:String::new()}
    }
    fn update(&mut self,queue:&g::Queue,pixels:Vec<u8>){
        if self.pixels==pixels{return;}
        queue.write_texture(g::ImageCopyTexture{texture:&self.image,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},&pixels,g::ImageDataLayout{offset:0,bytes_per_row:Some(512),rows_per_image:Some(128*N as u32)},g::Extent3d{width:128,height:128*N as u32,depth_or_array_layers:1});
        self.digest=crate::updater::sha256_hex(&pixels);self.pixels=pixels;self.proven=false;
    }
    pub(super) fn draw_capture(&mut self,device:&g::Device,queue:&g::Queue,enc:&mut g::CommandEncoder,view:&g::TextureView,frame:&g::Texture,width:u32,height:u32)->Result<Capture,String>{
        let rects=layout(width,height)?;
        if self.pixels.len()!=N*RGBA_BYTES{return Err("MGT missing projected pixels".into());}
        for(i,r)in rects.iter().enumerate(){queue.write_buffer(&self.uniforms[i],0,bytemuck::cast_slice(&[r.x,r.y,r.w,r.h,i as u32,0,0,0]));}
        {
            let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:Some("MGT actual typed HUD"),color_attachments:&[Some(g::RenderPassColorAttachment{view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Load,store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&self.pipeline);
            for(i,r)in rects.iter().enumerate(){pass.set_viewport(r.x as f32,r.y as f32,r.w as f32,r.h as f32,0.,1.);pass.set_scissor_rect(r.x,r.y,r.w,r.h);pass.set_bind_group(0,&self.bind[i],&[]);pass.draw(0..3,0..1);}
        }
        let regions=rects.map(|r|{
            let buffer=device.create_buffer(&g::BufferDescriptor{label:Some("MGT actual surface readback"),size:RGBA_BYTES as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
            enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:frame,mip_level:0,origin:g::Origin3d{x:r.x,y:r.y,z:0},aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&buffer,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(512),rows_per_image:Some(128)}},g::Extent3d{width:128,height:128,depth_or_array_layers:1});
            Region{buffer}
        });Ok(Capture{regions})
    }
}
impl Capture{
    pub(super) fn finish(self,device:&g::Device,overlay:&mut Overlay)->Result<(),String>{
        for(i,region)in self.regions.into_iter().enumerate(){
            let slice=region.buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move |r|{let _=tx.send(r);});device.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
            let actual=slice.get_mapped_range();
            for(j,(a,b))in actual.chunks_exact(4).zip(overlay.pixels[i*RGBA_BYTES..(i+1)*RGBA_BYTES].chunks_exact(4)).enumerate(){
                let mut expected:[u8;4]=b.try_into().unwrap();if overlay.bgra{expected.swap(0,2);}
                if a!=expected{return Err(format!("MGT actual surface mismatch slot {i} pixel {j} {a:?} != {expected:?}"));}
            }
            drop(actual);region.buffer.unmap();
        }overlay.proven=true;Ok(())
    }
}
fn companions_exact(others:&[save::DimensionSave])->bool{
    // game_to_bytes_extras (save.rs916–950) authors both inactive worlds
    // implicitly and its native reader restores them. They are not absent.
    if others.len()!=2{return false;}
    let empty=crate::tech::TechState::default();
    others.iter().zip([Dimension::Infernal,Dimension::Final]).all(|(d,dim)|
        d.dimension==dim&&d.world.dimension==dim&&d.world.seed==dim.seed_for(carrier::TX_SEED)&&d.world.chunk_count()==0
        &&d.furnaces.is_empty()&&d.chests.is_empty()&&d.button_timers.is_empty()&&d.enchanting.is_empty()
        &&d.anvils.is_empty()&&d.brewing.is_empty()&&d.village_mobs.is_empty()&&d.wither.is_none()&&d.beacons.is_empty()
        &&d.world.drop_records().is_empty()&&d.tech.machines.is_empty()&&d.tech.conduits.is_empty()
        &&d.tech.digital==empty.digital&&d.tech.kinetic==empty.kinetic)
}

use winit::{application::ApplicationHandler,event::{WindowEvent,ElementState,MouseButton},keyboard::{PhysicalKey,KeyCode},event_loop::{ActiveEventLoop,ControlFlow,EventLoop},window::{Window,WindowId}};
struct State{app:App,cap:Capability,companions:Vec<save::DimensionSave>,error:Option<String>,presented:bool,next:Instant,
    work:Option<Work>,shown:Option<table::OutputLease>,pointer:Option<(f64,f64)>,pressed:[bool;2],last_frame:String,commits:u32}
impl State{
    fn new(cap:Capability)->Result<Self,String>{
        let loaded=cap.load().map_err(|e|format!("{e:?}"))?;
        let mut game=loaded.game;
        if game.dimension!=Dimension::Overworld||game.world.chunk_count()!=1||!game.furnaces.is_empty()||!game.chests.is_empty()||!companions_exact(&game.others){return Err("MGT exact native shell/companions required".into());}
        let companions=std::mem::take(&mut game.others);let player=game.player.take().ok_or("No native PlayerSave")?;
        let initial=Initial{world:game.world,player,registry:loaded.registry,maps:loaded.maps,ids:loaded.ids,seed:game.base_seed};
        let mut app=App::build_inner(||AudioEngine::without_output_for_qa(cap.root().join("absent-audio.cfg")),Some(initial));
        app.screen=ShellScreen::Playing;frozen(&app,&cap)?;
        let hit=raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).ok_or("MGT fixed ray missed table")?;
        if hit.block!=carrier::TX_TABLE||hit.id!=crate::block::CRAFTING_TABLE{return Err("MGT fixed ray wrong block".into());}
        Ok(Self{app,cap,companions,error:None,presented:false,next:Instant::now()+Duration::from_millis(400),work:None,shown:None,pointer:None,pressed:[false;2],last_frame:String::new(),commits:0})
    }
    fn check(&self)->Result<(),String>{
        if !companions_exact(&self.companions){return Err("MGT inactive companions changed".into());}
        frozen(&self.app,&self.cap)
    }
    fn stop(&mut self,e:&ActiveEventLoop,err:String){self.error=Some(err);e.exit();}
    fn redraw(&self){if let Some(gfx)=self.app.gfx.as_ref(){gfx.window.request_redraw();}}
    fn refuse(&self,reason:&str){println!("MGT_INPUT_REFUSED reason={} digest={} maps={} commits={}",reason,self.cap.digest(),self.app.map_app_readonly.as_ref().unwrap().maps.len(),self.commits);}
    fn cancel(&mut self)->Result<(),String>{
        self.check()?;if self.work.take().is_some(){self.shown=None;self.presented=false;println!("MGT_CANCEL_OK digest={} maps=1 writes=0",self.cap.digest());}self.check()
    }
    fn click(&mut self,right:bool)->Result<(),String>{
        self.check()?;
        if !self.presented{self.refuse("no_visible_frame");return Ok(());}
        if right{
            if self.work.is_some()||self.cap.done(){self.refuse("right_not_openable");return Ok(());}
            let hit=raycast(&self.app.world,self.app.player.eye(),self.app.player.look_dir(),6.).ok_or("MGT actual table ray lost")?;
            if hit.block!=carrier::TX_TABLE||hit.id!=crate::block::CRAFTING_TABLE{self.refuse("wrong_ray");return Ok(());}
            self.work=Some(Work::new(&self.app)?);self.shown=None;self.presented=false;
            println!("MGT_RAY_TABLE_OPEN_OK block={:?} native_maps=1",hit.block);return self.check();
        }
        let Some((x,y))=self.pointer else{self.refuse("no_pointer");return Ok(())};
        let Some(gfx)=self.app.gfx.as_ref()else{return Err("missing Gfx".into());};
        let rects=layout(gfx.config.width,gfx.config.height)?;
        let Some(slot)=rects.iter().position(|r|r.hits(x,y))else{self.refuse("outside");return Ok(())};
        if self.work.is_none(){self.refuse("table_closed");return Ok(());}
        if slot==4{return self.take();}
        if slot==5{self.refuse("cursor_card");return Ok(());}
        let rows=self.app.map_app_readonly.as_ref().unwrap();
        let mut planned=self.work.as_ref().unwrap().clone();
        match planned.click(slot,&rows.maps){
            Ok(true)=>{self.work=Some(planned);self.shown=None;self.presented=false;},
            Ok(false)=>self.refuse("empty_click"),
            Err(_)=>self.refuse("wrong_input"),
        }self.check()
    }
    fn take(&mut self)->Result<(),String>{
        self.check()?;
        let rows=self.app.map_app_readonly.as_ref().unwrap();
        let w=self.work.as_ref().ok_or("No workspace")?;
        let slots=w.model.inputs();
        if self.cap.done()||rows.maps.len()!=1||w.inv.iter().any(Option::is_some)||w.model.cursor().is_some()
            ||!slots.input.is_some_and(|m|m.id.value()==0&&m.count.get()==1)
            ||!slots.material.is_some_and(|m|m.kind==crate::cartography_core::Material::Paper&&m.count.get()==8)
            ||self.shown.is_none()||w.model.preview(&rows.maps).ok()!=self.shown{
            self.refuse("stale_or_incomplete_output");return Ok(());
        }
        // No MapId allocation before this visible, validated output hit.
        let mut planned=w.clone();let mut maps=rows.maps.clone();let lease=self.shown.unwrap();
        let out=planned.model.take_output(&mut maps,lease).map_err(|e|format!("MGT output plan {e:?}"))?;
        if out.id.value()!=1||out.count.get()!=1||maps.len()!=2{return Err("MGT unexpected zoom candidate".into());}
        planned.model.exchange_cursor(&mut planned.inv[0],&maps).map_err(|e|format!("{e:?}"))?;
        planned.model.close_return(&maps,&mut planned.inv).map_err(|e|format!("{e:?}"))?;
        if planned.model.cursor().is_some()||!planned.model.closed(){return Err("MGT residual cursor".into());}
        let mut survival=self.app.survival.clone();
        for i in 0..2{survival.inventory.slots[i]=planned.inv[i].map(|x|rows.ids.native_stack(x,&maps,&self.app.items)).transpose().map_err(|e|format!("{e:?}"))?;}
        let p=save::PlayerSave::new(self.app.player.pos,self.app.player.yaw,self.app.player.pitch,self.app.spawn,survival.clone());
        let candidate=carrier::tx_snapshot(&self.app.world,&p,&maps,&self.app.items,rows.ids).map_err(|e|format!("MGT candidate invalid {e:?}"))?;
        self.check()?;self.cap.commit(&candidate)?;
        // Only after actual atomic disk replacement and native reread.
        self.app.survival=survival;self.app.map_app_readonly.as_mut().unwrap().maps=maps;
        self.work=None;self.shown=None;self.presented=false;self.commits+=1;self.check()?;
        println!("MGT_COMMIT_OK source_id=0 zoom_id=1 maps=2 paper=7 atomic_replace=1 cold_native_read=1 digest={} commits=1",self.cap.digest());
        Ok(())
    }
    fn init_gfx(&mut self,window:std::sync::Arc<Window>)->Result<(),String>{
        self.check()?;let mut gfx=Gfx::new(window)?;
        gfx.apply_graphics_settings(self.app.config.settings());
        let cp=ChunkPos::new(0,0);let chunk=self.app.world.chunk(cp).ok_or("MGT native chunk absent")?;
        let snapshot=ChunkSnapshot::capture_world(chunk,&self.app.world,Some(self.app.base_seed));
        let sections=crate::meshing::mesh_snapshot_sections(&snapshot,&self.app.world.registry);
        let connections=crate::occlusion::connectivity_with_summaries(&|x,y,z|snapshot.block_local(x,y,z),&self.app.world.registry,snapshot.section_summaries());
        if sections.iter().map(|m|m.quad_count()).sum::<usize>()==0{return Err("MGT native chunk meshed no geometry".into());}
        gfx.upload_chunk(cp,&sections,connections);
        gfx.map_app_overlay=Some(Overlay::new(&gfx.device,gfx.config.format));
        self.app.gfx=Some(gfx);self.check()
    }
    fn frame(&mut self)->Result<(),String>{
        self.check()?;let ts=tiles(&self.app,self.work.as_ref())?;
        let rows=self.app.map_app_readonly.as_ref().unwrap();let pixels=paint(ts,&rows.maps)?;
        let lease=self.work.as_ref().and_then(|w|w.model.preview(&rows.maps).ok());
        let mcount=rows.maps.len();let store_sha=crate::updater::sha256_hex(&rows.maps.encode());
        let app=&mut self.app;
        let(gw,gh)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height)).ok_or("MGT missing actual Gfx")?;
        let rects=layout(gw,gh)?;let aspect=gw as f32/gh as f32;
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
        // No generic hotbar/cursor: each item appears in exactly one typed
        // visible ownership card. Native stored inventory is unchanged until
        // commit; the staged representation is the only presented projection.
        let mut hud=Vec::new();
        crate::hud::push_rect(&mut hud,-0.006,-0.001,0.006,0.001,[1.;4]);
        crate::hud::push_rect(&mut hud,-0.001,-0.010,0.001,0.010,[1.;4]);
        let labels=["INV MAPA","INV PAPEL","MESA MAPA","MESA PAPEL","AMPLIAR","CURSOR"];
        let code=|t:Tile|match t{Tile::Empty=>"E".into(),Tile::Preview=>"Z".into(),Tile::Stack(Stack::Map(m))=>format!("M{}x{}",m.id.value(),m.count),Tile::Stack(Stack::Material(m))=>format!("P{}",m.count)};
        let states=ts.map(code);
        for(i,r)in rects.iter().enumerate(){
            let x=2.*(r.x+r.w/2)as f32/gw as f32-1.;let y=1.-2.*(r.y-23)as f32/gh as f32;
            crate::hud::push_text_centered(&mut hud,&format!("{} {}",labels[i],states[i]),x,y,0.024,aspect,[1.;4]);
        }
        let title=if self.cap.done(){"MGT QA - MAPA AMPLIADO - SALVO"}else if self.work.is_some(){"MGT QA - MESA TESTE - AMPLIAR COM PAPEL"}else{"MGT QA - CLIQUE DIREITO NA MESA TESTE"};
        crate::hud::push_text_centered(&mut hud,title,0.,0.94,0.024,aspect,[1.;4]);
        let gfx=app.gfx.as_mut().unwrap();let before=gfx.frames_presented;
        gfx.map_app_overlay.as_mut().unwrap().update(&gfx.queue,pixels);
        let stats=gfx.draw(&u,shadow,shadow,None,sky,eye,&hud,None,false,&[],&app.prisma.borrow(),&app.linen.borrow(),&app.ocaso.borrow(),None,&[],&u);
        let overlay=gfx.map_app_overlay.as_ref().ok_or("No MGT actual overlay")?;
        if let Some(error)=&overlay.failure{return Err(error.clone());}
        if !overlay.proven||gfx.frames_presented!=before+1||stats.chunks_drawn!=1||stats.quads_drawn==0{return Err("MGT actual surface/native geometry failed".into());}
        let digest=overlay.digest.clone();self.check()?;
        self.shown=lease;self.presented=true;
        let coords=rects.iter().map(|r|format!("{},{}",r.x+r.w/2,r.y+r.h/2)).collect::<Vec<_>>().join(";");
        let mark=format!("MGT_FRAME_OK slots={} open={} done={} maps={} store_sha={} save_sha={} surface_sha={} coords={} size={}x{} pixels={} chunks=1 quads={} actual_surface_copy=1 workers=0 input_writes={} source={}",
            states.join(","),u8::from(self.work.is_some()),u8::from(self.cap.done()),mcount,store_sha,self.cap.digest(),digest,coords,gw,gh,N*128*128,stats.quads_drawn,self.commits,self.cap.source());
        if mark!=self.last_frame{println!("{mark}");self.last_frame=mark;}
        Ok(())
    }
}
impl ApplicationHandler for State{
    fn resumed(&mut self,e:&ActiveEventLoop){
        if self.app.gfx.is_some(){return;}
        let attrs=Window::default_attributes().with_title("TechCraft MGT QA - zoom").with_inner_size(winit::dpi::LogicalSize::new(1280,720));
        let w=match e.create_window(attrs){Ok(v)=>std::sync::Arc::new(v),Err(err)=>{self.stop(e,err.to_string());return;}};
        match self.init_gfx(w){Ok(())=>self.redraw(),Err(err)=>self.stop(e,err)}
    }
    fn window_event(&mut self,e:&ActiveEventLoop,_:WindowId,event:WindowEvent){
        match event{
            WindowEvent::CloseRequested=>{if let Err(err)=self.cancel(){self.stop(e,err);}else{e.exit();}},
            WindowEvent::Resized(size)=>{if let Some(gfx)=self.app.gfx.as_mut(){if size.width>0&&size.height>0{gfx.resize(size.width,size.height);self.shown=None;self.presented=false;gfx.window.request_redraw();}}}
            WindowEvent::CursorMoved{position,..}=>self.pointer=Some((position.x,position.y)),
            WindowEvent::CursorLeft{..}=>self.pointer=None,
            WindowEvent::Focused(false)=>{self.pressed=[false;2];self.pointer=None;},
            WindowEvent::MouseInput{state,button,..}=>{
                let i=match button{MouseButton::Left=>0,MouseButton::Right=>1,_=>return};
                if state==ElementState::Pressed{if self.pressed[i]{return;}self.pressed[i]=true;
                    if let Err(err)=self.click(i==1){self.stop(e,err);return;}self.redraw();
                }else{self.pressed[i]=false;}
            }
            WindowEvent::KeyboardInput{event,..} if event.state==ElementState::Pressed&&!event.repeat&&event.physical_key==PhysicalKey::Code(KeyCode::Escape)=>{
                if let Err(err)=self.cancel(){self.stop(e,err);return;}self.redraw();
            }
            WindowEvent::RedrawRequested=>{if self.app.gfx.is_some(){if let Err(err)=self.frame(){self.stop(e,err);return;}self.next=Instant::now()+Duration::from_millis(400);}}
            _=>{}
        }
    }
    fn about_to_wait(&mut self,e:&ActiveEventLoop){
        if self.app.gfx.is_some()&&Instant::now()>=self.next{self.redraw();self.next=Instant::now()+Duration::from_millis(400);}
        e.set_control_flow(ControlFlow::WaitUntil(self.next));
    }
}
pub(crate) fn run(cap:Capability)->Result<(),String>{
    let event=EventLoop::new().map_err(|e|e.to_string())?;
    let mut state=State::new(cap)?;event.run_app(&mut state).map_err(|e|e.to_string())?;
    if let Some(error)=state.error{return Err(error);}
    if state.last_frame.is_empty(){return Err("MGT closed before actual App frame".into());}
    Ok(())
}
