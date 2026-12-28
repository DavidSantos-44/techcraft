//! MGC dedicated actual App/Gfx, ordered authenticated craft and activation. The ordinary input,
// update, streaming, save, death and shell handlers are never delegated.
use super::*;
use crate::{launch_root::map_runtime::app_craft::Capability,
    cartography_core::MapStore,cartography_item_carrier::MapItemIds,
    cartography_item_carrier::{self as native,MapHand,MapDelivery,EmptyMapUse},cartography_raster_rgba::{self as rgba,RGBA_BYTES},
    save::cartography_native_qa as carrier};
use std::time::Duration;
use wgpu as g;
pub(super) struct Initial{pub(super) world:World,pub(super) player:save::PlayerSave,pub(super) registry:ItemRegistry,pub(super) maps:MapStore,pub(super) ids:MapItemIds,pub(super) seed:u64}
pub(super) struct Maps{pub(super) maps:MapStore,pub(super) ids:MapItemIds}
fn frozen(app:&App,cap:&Capability)->Result<(),String>{
    if app.current_world.is_some()||!app.inactive.is_empty()||app.world.chunk_count()!=1||app.base_seed!=carrier::MC_SEED||app.streamer.active_count()!=0
        ||!app.generation.is_dormant_map_readonly()||!app.meshing.is_dormant_map_readonly()
        ||!app.mesh_queue.is_empty()||!app.mesh_ready.is_empty()||!app.mesh_queued.is_empty()||!app.recipes.is_empty()
        ||!app.keys.is_empty()||app.mouse_left||app.mouse_right||app.grabbed||!app.furnaces.is_empty()||!app.chests.is_empty()||!app.drops.is_empty(){
        return Err("MGC frozen native state/worker contract changed".into());
    }
    let rows=app.map_app_readonly.as_ref().ok_or("Missing MGC store")?;
    let p=save::PlayerSave::new(app.player.pos,app.player.yaw,app.player.pitch,app.spawn,app.survival.clone());
    cap.check_snapshot(&app.world,&p,&rows.maps,&app.items,rows.ids).map_err(|e|format!("MGC_STALE_OR_NATIVE_STATE {e:?}"))
}

#[derive(Clone,Copy,Debug)]
struct Rect{x:u32,y:u32,w:u32,h:u32}
impl Rect{fn hits(self,x:f64,y:f64)->bool{x>=self.x as f64&&x<(self.x+self.w)as f64&&y>=self.y as f64&&y<(self.y+self.h)as f64}}
const N:usize=14;
const OUTPUT:usize=12;const CURSOR:usize=13;
// Inventory 0..3, workbench grid 3..12, output, cursor.
// Same pixel layout for actual overlay, surface readback and click hit.
fn layout(width:u32,height:u32)->Result<[Rect;N],String>{
    if width<1100||height<700{return Err("MGC surface too small".into());}
    let x=30;let y=(height-600)/2;
    let mut p=[(0,0);N];
    for i in 0..3{p[i]=(i as u32*144,468);}
    for i in 0..9{p[i+3]=((i%3)as u32*144,(i/3)as u32*144);}
    p[OUTPUT]=(450,144);p[CURSOR]=(450,468);
    Ok(p.map(|(dx,dy)|Rect{x:x+dx,y:y+dy,w:128,h:128}))
}
fn recipe(ids:MapItemIds)->crate::crafting::Recipe{
    use crate::item::{ITEM_PAPER,ITEM_COMPASS};
    // Exact existing source-verified Map2 3x3 shaped recipe, not a new
    // production recipe or claim about client assets.
    crate::crafting::Recipe{name:"TEST mapa vazio",pattern:(0..9).map(|i|Some(if i==4{ITEM_COMPASS}else{ITEM_PAPER})).collect(),width:3,height:3,ingredients:vec![],output:ids.empty,output_count:1,initial_planks:None}
}
fn sentinel(reg:&ItemRegistry)->ItemStack{ItemStack::new(reg,crate::item::ITEM_STONE,64)}
#[derive(Clone)]
struct Work{grid:crate::crafting::CraftingGrid,inv:[Option<ItemStack>;3],cursor:Option<ItemStack>,made:bool}
impl Work{
    fn new(app:&App)->Result<Self,String>{
        let inv=std::array::from_fn(|i|app.survival.inventory.slots[i]);
        if inv!=[Some(ItemStack::new(&app.items,crate::item::ITEM_PAPER,8)),Some(ItemStack::new(&app.items,crate::item::ITEM_COMPASS,1)),Some(sentinel(&app.items))]{return Err("MGC wrong initial native materials".into());}
        Ok(Self{grid:crate::crafting::CraftingGrid::new(3,3),inv,cursor:None,made:false})
    }
    fn click(&mut self,slot:usize,right:bool,reg:&ItemRegistry)->bool{
        if self.made{return false;}
        let target=match slot{0..=2=>&mut self.inv[slot],3..=11=>&mut self.grid.cells[slot-3],_=>return false};
        let old=(*target,self.cursor);
        self.cursor=crate::item::click_stack_slot(target,self.cursor,right,reg);
        old!=(*target,self.cursor)
    }
    fn exact_stock(&self,reg:&ItemRegistry,ids:MapItemIds)->bool{
        let mut n=[0u32;4];
        for s in self.inv.iter().chain(self.grid.cells.iter()).chain(std::iter::once(&self.cursor)).flatten(){
            if *s!=ItemStack::new(reg,s.item,s.count)||s.count==0{return false;}
            let i=if s.item==crate::item::ITEM_PAPER{0}else if s.item==crate::item::ITEM_COMPASS{1}else if s.item==crate::item::ITEM_STONE{2}else if s.item==ids.empty{3}else{return false;};
            n[i]+=u32::from(s.count);
        }
        if self.made{n==[0,0,64,1]}else{n==[8,1,64,0]}
    }
}
#[derive(Clone,Copy)]
enum Tile{Empty,Stack(ItemStack),Preview}
fn tiles(app:&App,work:Option<&Work>)->Result<[Tile;N],String>{
    let rows=app.map_app_readonly.as_ref().ok_or("Missing MGC rows")?;
    let tile=|x:Option<ItemStack>|x.map(Tile::Stack).unwrap_or(Tile::Empty);
    let mut result=[Tile::Empty;N];
    if let Some(w)=work{
        if !w.exact_stock(&app.items,rows.ids){return Err("MGC staged stock invariant".into());}
        for i in 0..3{result[i]=tile(w.inv[i]);}
        for(i,c)in w.grid.cells.iter().enumerate(){result[i+3]=tile(*c);}
        let preview=w.grid.preview(&[recipe(rows.ids)],&app.items);
        result[OUTPUT]=if preview==Some(ItemStack::new(&app.items,rows.ids.empty,1))&&!w.made{Tile::Preview}else{Tile::Empty};
        result[CURSOR]=tile(w.cursor);
    }else{for i in 0..3{result[i]=tile(app.survival.inventory.slots[i]);}}
    Ok(result)
}
fn paint(tiles:[Tile;N],maps:&MapStore,ids:MapItemIds,reg:&ItemRegistry)->Result<Vec<u8>,String>{
    let mut all=vec![0;N*RGBA_BYTES];
    for (tile,dst) in tiles.into_iter().zip(all.chunks_exact_mut(RGBA_BYTES)){
        let mut map=false;
        if let Tile::Stack(s)=tile{if s.item==ids.filled{
            let Some(crate::cartography_table_session::Stack::Map(m))=ids.model_stack(s,maps,reg).map_err(|e|format!("{e:?}"))?else{return Err("MGC malformed native held map".into());};
            rgba::convert_map(maps,m.id,dst).map_err(|e|format!("{e:?}"))?;
            for(i,p)in dst.chunks_exact_mut(4).enumerate(){if p[3]==0{let c=if(i%128/8+i/128/8)%2==0{88}else{112};p.copy_from_slice(&[c,c,c,255]);}}
            map=true;
        }}
        if !map{
        // Clearly labelled procedural QA tokens; not original client assets.
        for(i,p)in dst.chunks_exact_mut(4).enumerate(){
            let x=(i%128)as i32;let y=(i/128)as i32;
            let c=match tile{
                Tile::Empty=>[45,45,45,255],
                Tile::Preview=>if(18..110).contains(&x)&&(12..116).contains(&y){[215,198,145,255]}else{[45,45,45,255]},
                Tile::Stack(s)if s.item==ids.empty=>if(18..110).contains(&x)&&(12..116).contains(&y){[215,198,145,255]}else{[45,45,45,255]},
                Tile::Stack(s)if s.item==crate::item::ITEM_PAPER=>{let c=if(18..110).contains(&x)&&(12..116).contains(&y){if y%15==0{180}else{235}}else{45};[c,c,c,255]},
                Tile::Stack(s)if s.item==crate::item::ITEM_COMPASS=>{let d=(x-64)*(x-64)+(y-64)*(y-64);if d<2304{if (x-64).abs()<6&&y<65{[205,42,42,255]}else if (x-64).abs()<6{[205,205,205,255]}else{[93,104,115,255]}}else{[45,45,45,255]}},
                Tile::Stack(s)if s.item==crate::item::ITEM_STONE=>if(16..112).contains(&x)&&(16..112).contains(&y){let c=if(x/8+y/8)%2==0{128}else{150};[c,c,c,255]}else{[45,45,45,255]},
                _=>return Err("MGC unsupported visible item".into())
            };p.copy_from_slice(&c);
        }}
        // Counts are also encoded inside the actual readback tile, not only
        // in diagnostic text. Small original 3x5 numeral on dark backing.
        if let Tile::Stack(stack)=tile{
            let digits=stack.count.to_string();let glyphs:[u16;10]=[0b111101101101111,0b010110010010111,0b111001111100111,0b111001111001111,0b101101111001001,0b111100111001111,0b111100111101111,0b111001010010010,0b111101111101111,0b111101111001111];
            let x0=126-digits.len()*12;
            for y in 108..126{for x in x0.saturating_sub(2)..126{dst[(y*128+x)*4..(y*128+x)*4+4].copy_from_slice(&[22,22,22,255]);}}
            for(i,d)in digits.bytes().enumerate(){let glyph=glyphs[(d-b'0')as usize];for y in 0..5{for x in 0..3{if glyph&(1<<(14-(y*3+x)))!=0{
                for dy in 0..3{for dx in 0..3{let px=x0+i*12+x*3+dx;let py=109+y*3+dy;dst[(py*128+px)*4..(py*128+px)*4+4].copy_from_slice(&[255,255,255,255]);}}
            }}}}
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
        let image=device.create_texture(&g::TextureDescriptor{label:Some("MGC typed visible ownership"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST,view_formats:&[]});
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
        if self.pixels.len()!=N*RGBA_BYTES{return Err("MGC missing projected pixels".into());}
        for(i,r)in rects.iter().enumerate(){queue.write_buffer(&self.uniforms[i],0,bytemuck::cast_slice(&[r.x,r.y,r.w,r.h,i as u32,0,0,0]));}
        {
            let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:Some("MGC actual typed HUD"),color_attachments:&[Some(g::RenderPassColorAttachment{view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Load,store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&self.pipeline);
            for(i,r)in rects.iter().enumerate(){pass.set_viewport(r.x as f32,r.y as f32,r.w as f32,r.h as f32,0.,1.);pass.set_scissor_rect(r.x,r.y,r.w,r.h);pass.set_bind_group(0,&self.bind[i],&[]);pass.draw(0..3,0..1);}
        }
        let regions=rects.map(|r|{
            let buffer=device.create_buffer(&g::BufferDescriptor{label:Some("MGC actual surface readback"),size:RGBA_BYTES as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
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
                if a!=expected{return Err(format!("MGC actual surface mismatch slot {i} pixel {j} {a:?} != {expected:?}"));}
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
        d.dimension==dim&&d.world.dimension==dim&&d.world.seed==dim.seed_for(carrier::MC_SEED)&&d.world.chunk_count()==0
        &&d.furnaces.is_empty()&&d.chests.is_empty()&&d.button_timers.is_empty()&&d.enchanting.is_empty()
        &&d.anvils.is_empty()&&d.brewing.is_empty()&&d.village_mobs.is_empty()&&d.wither.is_none()&&d.beacons.is_empty()
        &&d.world.drop_records().is_empty()&&d.tech.machines.is_empty()&&d.tech.conduits.is_empty()
        &&d.tech.digital==empty.digital&&d.tech.kinetic==empty.kinetic)
}


use winit::{application::ApplicationHandler,event::{WindowEvent,ElementState,MouseButton},keyboard::{PhysicalKey,KeyCode},event_loop::{ActiveEventLoop,ControlFlow,EventLoop},window::{Window,WindowId}};
struct State{app:App,cap:Capability,companions:Vec<save::DimensionSave>,error:Option<String>,presented:bool,next:Instant,
    work:Option<Work>,shown:Option<crate::crafting::CraftingGrid>,pointer:Option<(f64,f64)>,pressed:[bool;2],last_frame:String,commits:u32,air_view:bool}
impl State{
    fn new(cap:Capability)->Result<Self,String>{
        let loaded=cap.load().map_err(|e|format!("{e:?}"))?;
        let mut game=loaded.game;
        if game.dimension!=Dimension::Overworld||game.world.chunk_count()!=1||!game.furnaces.is_empty()||!game.chests.is_empty()||!companions_exact(&game.others){return Err("MGC exact native shell/companions required".into());}
        let companions=std::mem::take(&mut game.others);let player=game.player.take().ok_or("No native PlayerSave")?;
        let initial=Initial{world:game.world,player,registry:loaded.registry,maps:loaded.maps,ids:loaded.ids,seed:game.base_seed};
        let mut app=App::build_inner(||AudioEngine::without_output_for_qa(cap.root().join("absent-audio.cfg")),Some(initial));
        app.screen=ShellScreen::Playing;frozen(&app,&cap)?;
        let hit=raycast(&app.world,app.player.eye(),app.player.look_dir(),6.).ok_or("MGC fixed ray missed workbench")?;
        if hit.block!=carrier::MC_TABLE||hit.id!=crate::block::CRAFTING_TABLE{return Err("MGC fixed ray wrong block".into());}
        Ok(Self{app,cap,companions,error:None,presented:false,next:Instant::now()+Duration::from_millis(400),work:None,shown:None,pointer:None,pressed:[false;2],last_frame:String::new(),commits:0,air_view:false})
    }
    fn check(&self)->Result<(),String>{
        if !companions_exact(&self.companions){return Err("MGC inactive companions changed".into());}
        frozen(&self.app,&self.cap)
    }
    // A temporary QA-only Player view. Both actual renderer and actual
    // raycast consume it. Native persistent App.player remains exact.
    fn view(&self)->Player{
        let mut p=Player::new(self.app.player.pos);
        if self.air_view{p.yaw=std::f32::consts::PI;p.pitch=0.;}else{p.yaw=self.app.player.yaw;p.pitch=self.app.player.pitch;}
        p
    }
    fn air_legal(&self)->bool{
        let p=self.view();let eye=p.eye();let dir=p.look_dir();
        // All ray samples at actual view position are resident and air, no
        // chunk loading, no interaction with an absent section.
        (0..=24).all(|i|{let q=(eye+dir*(i as f32*0.25)).block_pos();self.app.world.is_resident(q)&&self.app.world.get_block(q)==crate::block::AIR})
        &&raycast(&self.app.world,eye,dir,6.).is_none()
    }
    fn stop(&mut self,e:&ActiveEventLoop,err:String){self.error=Some(err);e.exit();}
    fn redraw(&self){if let Some(gfx)=self.app.gfx.as_ref(){gfx.window.request_redraw();}}
    fn refuse(&self,reason:&str){println!("MGC_INPUT_REFUSED reason={} stage={} digest={} maps={} commits={}",reason,self.cap.stage(),self.cap.digest(),self.app.map_app_readonly.as_ref().unwrap().maps.len(),self.commits);}
    fn cancel(&mut self)->Result<(),String>{
        self.check()?;
        if self.work.take().is_some(){self.shown=None;self.presented=false;println!("MGC_CANCEL_OK stage={} digest={} maps=0 writes=0",self.cap.stage(),self.cap.digest());}
        if self.air_view{self.air_view=false;self.presented=false;}
        self.check()
    }
    fn click(&mut self,right:bool)->Result<(),String>{
        self.check()?;
        if !self.presented{self.refuse("no_visible_frame");return Ok(());}
        if self.work.is_none(){
            if !right{self.refuse("workbench_closed");return Ok(());}
            if self.cap.stage()==1{return self.activate();}
            if self.cap.stage()!=0{self.refuse("already_activated");return Ok(());}
            let p=self.view();let hit=raycast(&self.app.world,p.eye(),p.look_dir(),6.).ok_or("MGC actual table ray lost")?;
            if hit.block!=carrier::MC_TABLE||hit.id!=crate::block::CRAFTING_TABLE{self.refuse("wrong_ray");return Ok(());}
            self.work=Some(Work::new(&self.app)?);self.shown=None;self.presented=false;
            println!("MGC_RAY_WORKBENCH_OPEN_OK block={:?}",hit.block);return self.check();
        }
        let Some((x,y))=self.pointer else{self.refuse("no_pointer");return Ok(())};
        let Some(gfx)=self.app.gfx.as_ref()else{return Err("missing Gfx".into());};
        let rects=layout(gfx.config.width,gfx.config.height)?;
        let Some(slot)=rects.iter().position(|r|r.hits(x,y))else{self.refuse("outside");return Ok(())};
        let work=self.work.as_ref().unwrap();
        if work.made{
            if slot==0&&!right{return self.place_blank();}
            self.refuse("staged_blank_only_slot0");return Ok(());
        }
        if slot==OUTPUT{if right{self.refuse("right_result");return Ok(());}return self.craft();}
        if slot==CURSOR{self.refuse("cursor_card");return Ok(());}
        let ids=self.app.map_app_readonly.as_ref().unwrap().ids;
        let mut planned=work.clone();
        if planned.click(slot,right,&self.app.items){
            if !planned.exact_stock(&self.app.items,ids){return Err("MGC stock transfer invalid".into());}
            self.work=Some(planned);self.shown=None;self.presented=false;
        }else{self.refuse("empty_click");}
        self.check()
    }
    fn craft(&mut self)->Result<(),String>{
        self.check()?;
        let rows=self.app.map_app_readonly.as_ref().unwrap();
        let w=self.work.as_ref().ok_or("No workbench")?;
        if self.cap.stage()!=0||!rows.maps.is_empty()||w.made||self.shown.as_ref()!=Some(&w.grid){
            self.refuse("wrong_or_stale_recipe");return Ok(());
        }
        if w.cursor.is_some(){self.refuse("occupied_cursor");return Ok(());}
        if w.inv[0].is_some(){self.refuse("occupied_destination");return Ok(());}
        if w.inv!=[None,None,Some(sentinel(&self.app.items))]||!w.exact_stock(&self.app.items,rows.ids)
            ||w.grid.cells.iter().enumerate().any(|(i,c)|*c!=Some(ItemStack::new(&self.app.items,if i==4{crate::item::ITEM_COMPASS}else{crate::item::ITEM_PAPER},1))){
            self.refuse("wrong_recipe_stock");return Ok(());
        }
        let mut planned=w.clone();
        let made=planned.grid.craft_once_with_remainders(&[recipe(rows.ids)],&self.app.items).ok_or("MGC actual craft refused after exact preview")?;
        if made.output!=ItemStack::new(&self.app.items,rows.ids.empty,1)||!made.overflow.is_empty()||planned.grid.cells.iter().any(Option::is_some){return Err("MGC craft result invalid".into());}
        planned.cursor=Some(made.output);planned.made=true;
        if !planned.exact_stock(&self.app.items,rows.ids){return Err("MGC craft stock invariant".into());}
        // Visible native blank on staged cursor; no durable debit yet.
        self.work=Some(planned);self.shown=None;self.presented=false;self.check()?;
        println!("MGC_STAGED_CRAFT_OK paper=8 compass=1 blank=1 native_maps=0 save_unchanged=1");Ok(())
    }
    fn place_blank(&mut self)->Result<(),String>{
        self.check()?;
        let rows=self.app.map_app_readonly.as_ref().unwrap();let w=self.work.as_ref().ok_or("No staged blank")?;
        if self.cap.stage()!=0||!rows.maps.is_empty()||!w.made||w.cursor!=Some(ItemStack::new(&self.app.items,rows.ids.empty,1))
            ||w.grid.cells.iter().any(Option::is_some)||w.inv!=[None,None,Some(sentinel(&self.app.items))]{
            self.refuse("wrong_blank_placement");return Ok(());
        }
        let mut planned=w.clone();
        planned.cursor=crate::item::click_stack_slot(&mut planned.inv[0],planned.cursor,false,&self.app.items);
        if planned.cursor.is_some()||planned.inv[0]!=Some(ItemStack::new(&self.app.items,rows.ids.empty,1))||!planned.exact_stock(&self.app.items,rows.ids){return Err("MGC actual blank placement invalid".into());}
        let mut survival=self.app.survival.clone();for i in 0..3{survival.inventory.slots[i]=planned.inv[i];}
        let p=save::PlayerSave::new(self.app.player.pos,self.app.player.yaw,self.app.player.pitch,self.app.spawn,survival.clone());
        let candidate=carrier::mc_snapshot(&self.app.world,&p,&rows.maps,&self.app.items,rows.ids).map_err(|e|format!("MGC craft candidate invalid {e:?}"))?;
        self.check()?;self.cap.commit(&candidate)?;
        self.app.survival=survival;self.work=None;self.shown=None;self.presented=false;self.commits+=1;self.check()?;
        println!("MGC_CRAFT_COMMIT_OK stage=1 paper=0 compass=0 blank=1 native_maps=0 atomic_replace=1 digest={}",self.cap.digest());Ok(())
    }
    fn activate(&mut self)->Result<(),String>{
        self.check()?;
        if self.cap.stage()!=1||self.work.is_some()||!self.air_view||!self.air_legal(){self.refuse("actual_air_view_required");return Ok(());}
        let rows=self.app.map_app_readonly.as_ref().unwrap();
        if !rows.maps.is_empty()||self.app.survival.inventory.selected!=0||self.app.survival.inventory.held()!=Some(ItemStack::new(&self.app.items,rows.ids.empty,1)){
            self.refuse("no_native_blank");return Ok(());
        }
        let mut survival=self.app.survival.clone();let mut maps=rows.maps.clone();let mut off=survival.offhand();
        let pos=self.app.player.pos.block_pos();
        let got=native::use_empty_map(&mut maps,&self.app.items,rows.ids,&mut survival.inventory,&mut off,MapHand::Main,false,false,pos.x,pos.z,self.app.world.dimension).map_err(|e|format!("MGC actual native use {e:?}"))?;
        if !matches!(got,EmptyMapUse::ServerConsume{map_id,delivery:MapDelivery::Hand}if map_id.value()==0)||maps.len()!=1||off!=survival.offhand(){return Err("MGC actual activation delivery invalid".into());}
        let p=save::PlayerSave::new(self.app.player.pos,self.app.player.yaw,self.app.player.pitch,self.app.spawn,survival.clone());
        let candidate=carrier::mc_snapshot(&self.app.world,&p,&maps,&self.app.items,rows.ids).map_err(|e|format!("MGC use candidate invalid {e:?}"))?;
        self.check()?;self.cap.commit(&candidate)?;
        self.app.survival=survival;self.app.map_app_readonly.as_mut().unwrap().maps=maps;self.air_view=false;self.presented=false;self.commits+=1;self.check()?;
        println!("MGC_ACTIVATE_COMMIT_OK stage=2 real_air_ray=1 resident_air=1 native_use=1 map_id=0 blank=0 maps=1 atomic_replace=1 digest={}",self.cap.digest());Ok(())
    }
    fn init_gfx(&mut self,window:std::sync::Arc<Window>)->Result<(),String>{
        self.check()?;let mut gfx=Gfx::new(window)?;
        gfx.apply_graphics_settings(self.app.config.settings());
        let cp=ChunkPos::new(0,0);let chunk=self.app.world.chunk(cp).ok_or("MGC native chunk absent")?;
        let snapshot=ChunkSnapshot::capture_world(chunk,&self.app.world,Some(self.app.base_seed));
        let sections=crate::meshing::mesh_snapshot_sections(&snapshot,&self.app.world.registry);
        let connections=crate::occlusion::connectivity_with_summaries(&|x,y,z|snapshot.block_local(x,y,z),&self.app.world.registry,snapshot.section_summaries());
        if sections.iter().map(|m|m.quad_count()).sum::<usize>()==0{return Err("MGC native chunk meshed no geometry".into());}
        gfx.upload_chunk(cp,&sections,connections);
        gfx.map_app_overlay=Some(Overlay::new(&gfx.device,gfx.config.format));
        self.app.gfx=Some(gfx);self.check()
    }
    fn frame(&mut self)->Result<(),String>{
        self.check()?;let ts=tiles(&self.app,self.work.as_ref())?;
        let rows=self.app.map_app_readonly.as_ref().unwrap();let ids=rows.ids;let pixels=paint(ts,&rows.maps,ids,&self.app.items)?;
        let lease=self.work.as_ref().filter(|w|!w.made&&w.grid.preview(&[recipe(ids)],&self.app.items)==Some(ItemStack::new(&self.app.items,ids.empty,1))).map(|w|w.grid.clone());
        let mcount=rows.maps.len();let store_sha=crate::updater::sha256_hex(&rows.maps.encode());
        if self.air_view&&!self.air_legal(){return Err("MGC presented QA air ray invalid".into());}
        let view=self.view();let (eye,look)=(view.eye(),view.look_dir());let app=&mut self.app;
        let(gw,gh)=app.gfx.as_ref().map(|g|(g.config.width,g.config.height)).ok_or("MGC missing actual Gfx")?;
        let rects=layout(gw,gh)?;let aspect=gw as f32/gh as f32;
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
        crate::hud::push_rect(&mut hud,-0.006,-0.001,0.006,0.001,[1.;4]);crate::hud::push_rect(&mut hud,-0.001,-0.010,0.001,0.010,[1.;4]);
        let labels=["INV 1","INV 2","SENTINELA","1","2","3","4","5","6","7","8","9","RESULTADO","CURSOR"];
        let code=|t:Tile|match t{Tile::Empty=>"E".into(),Tile::Preview=>"B?".into(),Tile::Stack(s)if s.item==ids.empty=>format!("B{}",s.count),
            Tile::Stack(s)if s.item==ids.filled=>"M0x1".into(),Tile::Stack(s)if s.item==crate::item::ITEM_PAPER=>format!("P{}",s.count),Tile::Stack(s)if s.item==crate::item::ITEM_COMPASS=>format!("C{}",s.count),Tile::Stack(s)if s.item==crate::item::ITEM_STONE=>format!("S{}",s.count),_=>"INVALID".into()};
        let states=ts.map(code);
        for(i,r)in rects.iter().enumerate(){
            let x=2.*(r.x+r.w/2)as f32/gw as f32-1.;let y=1.-2.*(r.y-18)as f32/gh as f32;
            crate::hud::push_text_centered(&mut hud,&format!("{} {}",labels[i],states[i]),x,y,0.019,aspect,[1.;4]);
        }
        let title=match(self.cap.stage(),self.work.as_ref().map(|w|w.made),self.air_view){
            (0,None,_)=>"MGC QA - CLIQUE DIREITO NA BANCADA",
            (0,Some(false),_)=>"MGC QA - 8 PAPEL E BUSSOLA AO CENTRO",
            (0,Some(true),_)=>"MGC QA - COLOQUE MAPA VAZIO NO INV 1",
            (1,_,false)=>"MGC QA - SETA DIREITA PARA VIRAR AO AR",
            (1,_,true)=>"MGC QA - CLIQUE DIREITO NO AR",
            _=>"MGC QA - MAPA ATIVADO E SALVO",
        };
        crate::hud::push_text_centered(&mut hud,title,0.3,0.94,0.024,aspect,[1.;4]);
        let gfx=app.gfx.as_mut().unwrap();let before=gfx.frames_presented;
        gfx.map_app_overlay.as_mut().unwrap().update(&gfx.queue,pixels);
        let stats=gfx.draw(&u,shadow,shadow,None,sky,eye,&hud,None,false,&[],&app.prisma.borrow(),&app.linen.borrow(),&app.ocaso.borrow(),None,&[],&u);
        let overlay=gfx.map_app_overlay.as_ref().ok_or("No MGC actual overlay")?;
        if let Some(error)=&overlay.failure{return Err(error.clone());}
        if !overlay.proven||gfx.frames_presented!=before+1||stats.chunks_drawn!=1||stats.quads_drawn==0{return Err("MGC actual surface/native geometry failed".into());}
        let digest=overlay.digest.clone();self.check()?;
        self.shown=lease;self.presented=true;
        let coords=rects.iter().map(|r|format!("{},{}",r.x+r.w/2,r.y+r.h/2)).collect::<Vec<_>>().join(";");
        let mark=format!("MGC_FRAME_OK slots={} open={} stage={} view={} maps={} store_sha={} save_sha={} surface_sha={} coords={} size={}x{} pixels={} chunks=1 quads={} actual_surface_copy=1 workers=0 input_writes={} source={}",
            states.join(","),u8::from(self.work.is_some()),self.cap.stage(),if self.air_view{"air"}else{"table"},mcount,store_sha,self.cap.digest(),digest,coords,gw,gh,N*128*128,stats.quads_drawn,self.commits,self.cap.source());
        if mark!=self.last_frame{println!("{mark}");self.last_frame=mark;}Ok(())
    }
}
impl ApplicationHandler for State{
    fn resumed(&mut self,e:&ActiveEventLoop){
        if self.app.gfx.is_some(){return;}
        let attrs=Window::default_attributes().with_title("TechCraft MGC QA - craft").with_inner_size(winit::dpi::LogicalSize::new(1280,720));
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
            WindowEvent::KeyboardInput{event,..} if event.state==ElementState::Pressed&&!event.repeat=>{
                match event.physical_key{
                    PhysicalKey::Code(KeyCode::Escape)=>{if let Err(err)=self.cancel(){self.stop(e,err);return;}self.redraw();}
                    PhysicalKey::Code(KeyCode::ArrowRight)if self.cap.stage()==1&&self.work.is_none()&&self.presented=>{
                        if let Err(err)=self.check(){self.stop(e,err);return;}
                        self.air_view=true;self.presented=false;self.redraw();
                    }
                    _=>{}
                }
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
    if state.last_frame.is_empty(){return Err("MGC closed before actual App frame".into());}
    Ok(())
}
