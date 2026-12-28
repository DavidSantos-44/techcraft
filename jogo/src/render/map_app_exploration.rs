//! MGE dedicated actual App/Gfx, authenticated actual resident held-map raster. The ordinary input,
// update, streaming, save, death and shell handlers are never delegated.
use super::*;
use crate::{launch_root::map_runtime::app_exploration::Capability,
    cartography_core::MapStore,cartography_item_carrier::MapItemIds,
    cartography_table_session::Stack,cartography_raster_tick::{RasterSteps,TickReport},cartography_raster_rgba::{self as rgba,RGBA_BYTES},
    save::cartography_native_qa as carrier};
use std::time::Duration;
use wgpu as g;
pub(super) struct Initial{pub(super) world:World,pub(super) player:save::PlayerSave,pub(super) registry:ItemRegistry,pub(super) maps:MapStore,pub(super) ids:MapItemIds,pub(super) seed:u64}
pub(super) struct Maps{pub(super) maps:MapStore,pub(super) ids:MapItemIds}
fn frozen(app:&App,cap:&Capability)->Result<(),String>{
    if app.current_world.is_some()||!app.inactive.is_empty()||app.world.chunk_count()!=4||app.base_seed!=carrier::ME_SEED||app.streamer.active_count()!=0
        ||!app.generation.is_dormant_map_readonly()||!app.meshing.is_dormant_map_readonly()
        ||!app.mesh_queue.is_empty()||!app.mesh_ready.is_empty()||!app.mesh_queued.is_empty()||!app.recipes.is_empty()
        ||!app.keys.is_empty()||app.mouse_left||app.mouse_right||app.grabbed||!app.furnaces.is_empty()||!app.chests.is_empty()||!app.drops.is_empty(){
        return Err("MGE frozen native state/worker contract changed".into());
    }
    let rows=app.map_app_readonly.as_ref().ok_or("Missing MGE store")?;
    let p=save::PlayerSave::new(app.player.pos,app.player.yaw,app.player.pitch,app.spawn,app.survival.clone());
    cap.check_snapshot(&app.world,&p,&rows.maps,&app.items,rows.ids).map_err(|e|format!("MGE_STALE_OR_NATIVE_STATE {e:?}"))
}

#[derive(Clone,Copy,Debug)]
struct Rect{x:u32,y:u32,w:u32,h:u32}
const N:usize=3;
fn layout(width:u32,height:u32)->Result<[Rect;N],String>{
    if width<900||height<540{return Err("MGE surface too small".into());}
    Ok([Rect{x:30,y:height-164,w:128,h:128},Rect{x:190,y:height-164,w:128,h:128},Rect{x:30,y:70,w:256,h:256}])
}
struct Work{maps:MapStore,inventory:crate::item::Inventory,steps:RasterSteps,changed:usize,unloaded:usize,unknown:usize}
impl Work{
    fn new(app:&App)->Result<Self,String>{
        let rows=app.map_app_readonly.as_ref().ok_or("No MGE store")?;
        if carrier::me_done(&rows.maps).map_err(|e|format!("{e:?}"))?{return Err("MGE final already saved".into());}
        Ok(Self{maps:rows.maps.clone(),inventory:app.survival.inventory.clone(),steps:RasterSteps::default(),changed:0,unloaded:0,unknown:0})
    }
    fn id(&self)->Result<crate::cartography_core::MapId,String>{self.maps.id_from_value(0).ok_or("MGE MapId0 missing".into())}
    fn step(&self)->Result<i32,String>{Ok(self.steps.step(self.id()?))}
}
fn selected_map(maps:&MapStore,inv:&crate::item::Inventory,ids:MapItemIds,items:&ItemRegistry)->Result<(crate::cartography_core::MapId,bool),String>{
    let s=inv.slots[0].ok_or("No map in native slot0")?;
    let Some(Stack::Map(row))=ids.model_stack(s,maps,items).map_err(|e|format!("{e:?}"))?else{return Err("No current native map claim".into());};
    if row.id.value()!=0||row.count.get()!=1{return Err("Wrong MGE MapId/count".into());}
    let other=crate::item::ItemStack::new(items,crate::item::ITEM_STONE,1);
    if inv.slots[1]!=Some(other)||inv.selected>1{return Err("Wrong MGE sentinel/selection".into());}
    let active=inv.selected==0&&inv.held()==Some(s);
    if !active&&inv.held()!=Some(other){return Err("Wrong MGE inactive hand".into());}
    Ok((row.id,active))
}
fn paint(maps:&MapStore,id:crate::cartography_core::MapId,active:bool)->Result<Vec<u8>,String>{
    let mut pixels=vec![0;N*RGBA_BYTES];
    let mut map=vec![0;RGBA_BYTES];
    rgba::convert_map(maps,id,&mut map).map_err(|e|format!("{e:?}"))?;
    for(i,p)in map.chunks_exact_mut(4).enumerate(){if p[3]==0{let c=if(i%128/8+i/128/8)%2==0{88}else{112};p.copy_from_slice(&[c,c,c,255]);}}
    pixels[..RGBA_BYTES].copy_from_slice(&map);
    for(i,p)in pixels[RGBA_BYTES..2*RGBA_BYTES].chunks_exact_mut(4).enumerate(){let x=i%128;let y=i/128;let c=if(16..112).contains(&x)&&(16..112).contains(&y){if(x/8+y/8)%2==0{128}else{150}}else{45};p.copy_from_slice(&[c,c,c,255]);}
    if active{pixels[2*RGBA_BYTES..].copy_from_slice(&map);}
    else{for p in pixels[2*RGBA_BYTES..].chunks_exact_mut(4){p.copy_from_slice(&[45,45,45,255]);}}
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
pub(super) struct Overlay{pipeline:g::RenderPipeline,image:g::Texture,bind:[g::BindGroup;N],uniforms:[g::Buffer;N],pixels:Vec<u8>,bgra:bool,
    pub(super) failure:Option<String>,pub(super) proven:bool,pub(super) digest:String}
pub(super) struct Capture{regions:[Region;N]}
struct Region{buffer:g::Buffer,rect:Rect,pitch:usize}
impl Overlay{
    fn new(device:&g::Device,format:g::TextureFormat)->Self{
        let size=g::Extent3d{width:128,height:128*N as u32,depth_or_array_layers:1};
        let image=device.create_texture(&g::TextureDescriptor{label:Some("MGE typed visible ownership"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST,view_formats:&[]});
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
        if self.pixels.len()!=N*RGBA_BYTES{return Err("MGE missing projected pixels".into());}
        for(i,r)in rects.iter().enumerate(){queue.write_buffer(&self.uniforms[i],0,bytemuck::cast_slice(&[r.x,r.y,r.w,r.h,i as u32,0,0,0]));}
        {
            let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:Some("MGE actual typed HUD"),color_attachments:&[Some(g::RenderPassColorAttachment{view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Load,store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&self.pipeline);
            for(i,r)in rects.iter().enumerate(){pass.set_viewport(r.x as f32,r.y as f32,r.w as f32,r.h as f32,0.,1.);pass.set_scissor_rect(r.x,r.y,r.w,r.h);pass.set_bind_group(0,&self.bind[i],&[]);pass.draw(0..3,0..1);}
        }
        let regions=rects.map(|r|{
            let pitch=((r.w as usize*4+255)/256)*256;
            let buffer=device.create_buffer(&g::BufferDescriptor{label:Some("MGE actual surface readback"),size:(pitch*r.h as usize)as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
            enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:frame,mip_level:0,origin:g::Origin3d{x:r.x,y:r.y,z:0},aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&buffer,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(pitch as u32),rows_per_image:Some(r.h)}},g::Extent3d{width:r.w,height:r.h,depth_or_array_layers:1});
            Region{buffer,rect:r,pitch}
        });Ok(Capture{regions})
    }
}
impl Capture{
    pub(super) fn finish(self,device:&g::Device,overlay:&mut Overlay)->Result<(),String>{
        for(i,region)in self.regions.into_iter().enumerate(){
            let slice=region.buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move |r|{let _=tx.send(r);});device.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
            let actual=slice.get_mapped_range();
            let r=region.rect;
            for y in 0..r.h{for x in 0..r.w{
                let sx=((2*x+1)*128)/(2*r.w);let sy=((2*y+1)*128)/(2*r.h);
                let off=i*RGBA_BYTES+(sy as usize*128+sx as usize)*4;
                let mut expected:[u8;4]=overlay.pixels[off..off+4].try_into().unwrap();if overlay.bgra{expected.swap(0,2);}
                let j=y as usize*region.pitch+x as usize*4;
                if actual[j..j+4]!=expected{return Err(format!("MGE actual surface mismatch region {i} pixel {x},{y}: {:?} != {expected:?}",&actual[j..j+4]));}
            }}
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
        d.dimension==dim&&d.world.dimension==dim&&d.world.seed==dim.seed_for(carrier::ME_SEED)&&d.world.chunk_count()==0
        &&d.furnaces.is_empty()&&d.chests.is_empty()&&d.button_timers.is_empty()&&d.enchanting.is_empty()
        &&d.anvils.is_empty()&&d.brewing.is_empty()&&d.village_mobs.is_empty()&&d.wither.is_none()&&d.beacons.is_empty()
        &&d.world.drop_records().is_empty()&&d.tech.machines.is_empty()&&d.tech.conduits.is_empty()
        &&d.tech.digital==empty.digital&&d.tech.kinetic==empty.kinetic)
}


use winit::{application::ApplicationHandler,event::{WindowEvent,ElementState},keyboard::{PhysicalKey,KeyCode},event_loop::{ActiveEventLoop,ControlFlow,EventLoop},window::{Window,WindowId}};
struct State{app:App,cap:Capability,companions:Vec<save::DimensionSave>,error:Option<String>,presented:bool,next:Instant,
    work:Option<Work>,last_frame:String,commits:u32}
impl State{
    fn new(cap:Capability)->Result<Self,String>{
        let loaded=cap.load().map_err(|e|format!("{e:?}"))?;
        let mut game=loaded.game;
        if game.dimension!=Dimension::Overworld||game.world.chunk_count()!=4||!game.furnaces.is_empty()||!game.chests.is_empty()||!companions_exact(&game.others){return Err("MGE exact native shell/companions required".into());}
        let companions=std::mem::take(&mut game.others);let player=game.player.take().ok_or("No native PlayerSave")?;
        let initial=Initial{world:game.world,player,registry:loaded.registry,maps:loaded.maps,ids:loaded.ids,seed:game.base_seed};
        let mut app=App::build_inner(||AudioEngine::without_output_for_qa(cap.root().join("absent-audio.cfg")),Some(initial));
        app.screen=ShellScreen::Playing;frozen(&app,&cap)?;
        let work=if cap.done(){None}else{Some(Work::new(&app)?)};
        Ok(Self{app,cap,companions,error:None,presented:false,next:Instant::now()+Duration::from_millis(400),work,last_frame:String::new(),commits:0})
    }
    fn check(&self)->Result<(),String>{
        if !companions_exact(&self.companions){return Err("MGE inactive companions changed".into());}
        frozen(&self.app,&self.cap)
    }
    fn stop(&mut self,e:&ActiveEventLoop,err:String){self.error=Some(err);e.exit();}
    fn redraw(&self){if let Some(gfx)=self.app.gfx.as_ref(){gfx.window.request_redraw();}}
    fn refuse(&self,reason:&str){println!("MGE_INPUT_REFUSED reason={reason} done={} digest={} commits={}",u8::from(self.cap.done()),self.cap.digest(),self.commits);}
    fn cancel(&mut self)->Result<(),String>{
        self.check()?;
        if let Some(w)=&self.work{
            let step=w.step()?;let selected=w.inventory.selected;
            if step!=0||selected!=0{
                self.work=Some(Work::new(&self.app)?);self.presented=false;
                println!("MGE_CANCEL_OK discarded_steps={step} digest={} writes=0",self.cap.digest());
            }
        }
        self.check()
    }
    fn select(&mut self,n:usize)->Result<(),String>{
        self.check()?;
        if !self.presented{self.refuse("no_visible_frame");return Ok(());}
        let Some(w)=self.work.as_mut()else{self.refuse("already_saved");return Ok(());};
        if n>1{return Err("MGE bad QA selection".into());}
        if w.inventory.selected!=n{w.inventory.selected=n;self.presented=false;}
        self.check()
    }
    fn step(&mut self)->Result<(),String>{
        self.check()?;
        if !self.presented{self.refuse("no_visible_frame");return Ok(());}
        let Some(w)=self.work.as_mut()else{self.refuse("already_saved");return Ok(());};
        let rows=self.app.map_app_readonly.as_ref().unwrap();
        let(id,active)=selected_map(&w.maps,&w.inventory,rows.ids,&self.app.items)?;
        let prev=w.steps.step(id);
        if prev>=16{self.refuse("sixteen_steps_complete");return Ok(());}
        let before=w.maps.encode();
        let r=w.steps.tick(&mut w.maps,id,&self.app.world,self.app.player.pos.x as f64,self.app.player.pos.z as f64,active,true).map_err(|e|format!("MGE resident sample refused {e:?}"))?;
        if !active{
            if r!=TickReport::default()||w.steps.step(id)!=prev||w.maps.encode()!=before{return Err("MGE inactive hand changed raster".into());}
            println!("MGE_INACTIVE_STEP_OK selected=1 step={prev} bytes_exact=1");return self.check();
        }
        if !r.stepped||w.steps.step(id)!=prev+1{return Err("MGE actual stripe cadence mismatch".into());}
        w.changed+=r.changed;w.unloaded+=r.unloaded_pixels;w.unknown+=r.unresolved_columns;
        let n=w.maps.get(id).unwrap().colors().iter().filter(|&&b|b!=0).count();
        if n!=w.changed||w.maps.len()!=1||w.changed>992{return Err("MGE raster changed unexpected pixels/identity".into());}
        if prev+1==16{
            if w.changed!=992||w.unknown==0||w.unloaded==0||w.maps.encode()!=carrier::me_expected_maps(true).map_err(|e|format!("{e:?}"))?.encode(){return Err("MGE independent full packed raster mismatch".into());}
        }
        println!("MGE_STEP_OK step={} visited={} changed={} total_changed={} unloaded={} unknown_columns={} map_id=0 native_chunks=4 no_generation=1",
            prev+1,r.visited_columns,r.changed,w.changed,r.unloaded_pixels,r.unresolved_columns);
        self.presented=false;self.check()
    }
    fn commit(&mut self)->Result<(),String>{
        self.check()?;
        if !self.presented{self.refuse("no_visible_frame");return Ok(());}
        let Some(w)=self.work.as_ref()else{self.refuse("already_saved");return Ok(());};
        let rows=self.app.map_app_readonly.as_ref().unwrap();let(_,active)=selected_map(&w.maps,&w.inventory,rows.ids,&self.app.items)?;
        if !active||w.step()?!=16||w.changed!=992||w.unknown==0||w.unloaded==0{
            self.refuse("incomplete_or_inactive");return Ok(());
        }
        if w.maps.encode()!=carrier::me_expected_maps(true).map_err(|e|format!("{e:?}"))?.encode(){return Err("MGE independent final packed bytes failed".into());}
        let candidate_maps=w.maps.clone();
        // Persistent selected slot/pos/yaw never changes; only MapStore row
        // colors are installed after the exact atomic native reread.
        let p=save::PlayerSave::new(self.app.player.pos,self.app.player.yaw,self.app.player.pitch,self.app.spawn,self.app.survival.clone());
        let candidate=carrier::me_snapshot(&self.app.world,&p,&candidate_maps,&self.app.items,rows.ids).map_err(|e|format!("MGE final candidate invalid {e:?}"))?;
        self.check()?;self.cap.commit(&candidate)?;
        self.app.map_app_readonly.as_mut().unwrap().maps=candidate_maps;
        self.work=None;self.presented=false;self.commits+=1;self.check()?;
        println!("MGE_COMMIT_OK logical_steps=16 independent_pixels=16384 changed=992 map_id=0 atomic_replace=1 native_cold=1 tracker_persisted=0 digest={}",self.cap.digest());Ok(())
    }
    fn init_gfx(&mut self,window:std::sync::Arc<Window>)->Result<(),String>{
        self.check()?;let mut gfx=Gfx::new(window)?;gfx.apply_graphics_settings(self.app.config.settings());
        for cx in 0..2{for cz in 0..2{
            let cp=ChunkPos::new(cx,cz);let chunk=self.app.world.chunk(cp).ok_or("MGE native resident chunk absent")?;
            let snapshot=ChunkSnapshot::capture_world(chunk,&self.app.world,Some(self.app.base_seed));
            let sections=crate::meshing::mesh_snapshot_sections(&snapshot,&self.app.world.registry);
            let connections=crate::occlusion::connectivity_with_summaries(&|x,y,z|snapshot.block_local(x,y,z),&self.app.world.registry,snapshot.section_summaries());
            if sections.iter().map(|m|m.quad_count()).sum::<usize>()==0{return Err("MGE native chunk meshed no geometry".into());}
            gfx.upload_chunk(cp,&sections,connections);
        }}
        gfx.map_app_overlay=Some(Overlay::new(&gfx.device,gfx.config.format));
        self.app.gfx=Some(gfx);self.check()
    }
    fn frame(&mut self)->Result<(),String>{
        self.check()?;
        let rows=self.app.map_app_readonly.as_ref().unwrap();
        let (maps,inventory,step,tracker)=if let Some(w)=&self.work{(&w.maps,&w.inventory,w.step()?,true)}else{(&rows.maps,&self.app.survival.inventory,16,false)};
        let(id,active)=selected_map(maps,inventory,rows.ids,&self.app.items)?;
        let nonzero=maps.get(id).ok_or("No MGE map")?.colors().iter().filter(|&&b|b!=0).count();
        let mut rgba_raw=vec![0;RGBA_BYTES];rgba::convert_map(maps,id,&mut rgba_raw).map_err(|e|format!("{e:?}"))?;
        let raw_sha=crate::updater::sha256_hex(&rgba_raw);
        let store_sha=crate::updater::sha256_hex(&maps.encode());let native_sha=crate::updater::sha256_hex(&rows.maps.encode());
        let pixels=paint(maps,id,active)?;
        let selected=inventory.selected;let app=&mut self.app;
        let(gw,gh)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height)).ok_or("MGE missing actual Gfx")?;
        let rects=layout(gw,gh)?;let aspect=gw as f32/gh as f32;
        let(eye,look)=(app.player.eye(),app.player.look_dir());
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
        let mut hud=Vec::new();
        let labels=[if selected==0{"1 MAPA SELECIONADO"}else{"1 MAPA"},if selected==1{"2 PEDRA SELECIONADA"}else{"2 PEDRA"},if active{"MAPA RESIDENTE 2X"}else{"MAPA NAO SELECIONADO"}];
        for(i,r)in rects.iter().enumerate(){
            let x=2.*(r.x+r.w/2)as f32/gw as f32-1.;let y=1.-2.*(r.y-17)as f32/gh as f32;
            crate::hud::push_text_centered(&mut hud,labels[i],x,y,0.022,aspect,[1.;4]);
        }
        let title=if self.cap.done(){"MGE QA - MAPA SALVO (16 PASSOS)"}else if step==16{"MGE QA - ENTER SALVA / ESC CANCELA"}else{"MGE QA - 1 MAPA / 2 PEDRA / ESPACO PASSO"};
        crate::hud::push_text_centered(&mut hud,title,0.35,0.94,0.022,aspect,[1.;4]);
        crate::hud::push_text_centered(&mut hud,&format!("PASSO {step}/16 - {nonzero} PIXELS"),0.35,0.88,0.024,aspect,[1.;4]);
        let gfx=app.gfx.as_mut().unwrap();let before=gfx.frames_presented;gfx.map_app_overlay.as_mut().unwrap().update(&gfx.queue,pixels);
        let stats=gfx.draw(&u,shadow,shadow,None,sky,eye,&hud,None,false,&[],&app.prisma.borrow(),&app.linen.borrow(),&app.ocaso.borrow(),None,&[],&u);
        let overlay=gfx.map_app_overlay.as_ref().ok_or("No MGE actual overlay")?;
        if let Some(error)=&overlay.failure{return Err(error.clone());}
        if !overlay.proven||gfx.frames_presented!=before+1||stats.chunks_drawn==0||stats.quads_drawn==0{return Err("MGE actual surface/native geometry failed".into());}
        let digest=overlay.digest.clone();self.check()?;self.presented=true;
        let mark=format!("MGE_FRAME_OK done={} step={} tracker_live={} selected={} active={} map_id=0 maps=1 nonzero={} raw_sha={} store_sha={} native_store_sha={} save_sha={} surface_sha={} pixels=98304 resident=4 drawn={} quads={} actual_surface_copy=1 workers=0 input_writes={} source={}",
            u8::from(self.cap.done()),step,u8::from(tracker),selected,u8::from(active),nonzero,raw_sha,store_sha,native_sha,self.cap.digest(),digest,stats.chunks_drawn,stats.quads_drawn,self.commits,self.cap.source());
        if mark!=self.last_frame{println!("{mark}");self.last_frame=mark;}Ok(())
    }
}
impl ApplicationHandler for State{
    fn resumed(&mut self,e:&ActiveEventLoop){
        if self.app.gfx.is_some(){return;}
        let attrs=Window::default_attributes().with_title("TechCraft MGE QA - resident map").with_inner_size(winit::dpi::LogicalSize::new(1280,720));
        let w=match e.create_window(attrs){Ok(v)=>std::sync::Arc::new(v),Err(err)=>{self.stop(e,err.to_string());return;}};
        match self.init_gfx(w){Ok(())=>self.redraw(),Err(err)=>self.stop(e,err)}
    }
    fn window_event(&mut self,e:&ActiveEventLoop,_:WindowId,event:WindowEvent){
        match event{
            WindowEvent::CloseRequested=>{if let Err(err)=self.cancel(){self.stop(e,err);}else{e.exit();}},
            WindowEvent::Resized(size)=>{if let Some(gfx)=self.app.gfx.as_mut(){if size.width>0&&size.height>0{gfx.resize(size.width,size.height);self.presented=false;gfx.window.request_redraw();}}}
            WindowEvent::KeyboardInput{event,..} if event.state==ElementState::Pressed&&!event.repeat=>{
                let result=match event.physical_key{
                    PhysicalKey::Code(KeyCode::Escape)=>self.cancel(),
                    PhysicalKey::Code(KeyCode::Digit1)=>self.select(0),
                    PhysicalKey::Code(KeyCode::Digit2)=>self.select(1),
                    PhysicalKey::Code(KeyCode::Space)=>self.step(),
                    PhysicalKey::Code(KeyCode::Enter)=>self.commit(),
                    _=>Ok(())
                };
                if let Err(err)=result{self.stop(e,err);return;}self.redraw();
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
    if state.last_frame.is_empty(){return Err("MGE closed before actual App frame".into());}
    Ok(())
}
