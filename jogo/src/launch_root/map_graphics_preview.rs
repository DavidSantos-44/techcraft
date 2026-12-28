//! Exclusive MG read-only projection of synthetic core rows. No item registry,
//! native save carrier, user input, or claim of the Java client UI.
use crate::{cartography_core::{MapStore,MapId,MapStack,Material,MaterialStack,Operation,SIDE},
    cartography_table_session::{Session,Caps,Stack,InputSlot},
    cartography_raster_rgba::{self as rgba,RGBA_BYTES},dimension::Dimension};
use std::num::NonZeroU8;
use wgpu as g;
pub(super) const W:usize=960;
pub(super) const H:usize=640;
const ROW:usize=W*4;
const BG:[u8;4]=[15,23,31,255];
const CARD:[u8;4]=[32,43,54,255];
const EDGE:[u8;4]=[87,111,130,255];
const EMPTY:[u8;4]=[24,33,41,255];
const WHITE:[u8;4]=[224,235,239,255];
const MUTED:[u8;4]=[146,182,201,255];
const GOOD:[u8;4]=[116,211,155,255];
const WARN:[u8;4]=[235,155,106,255];
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
struct Rect{x:usize,y:usize,w:usize,h:usize}
impl Rect{
    fn hit(self,x:usize,y:usize)->bool{x>=self.x&&y>=self.y&&x<self.x+self.w&&y<self.y+self.h}
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum Slot{Source,Material,Output}
#[derive(Clone,Copy)]
struct Layout{panel:Rect,source:Rect,material:Rect,output:Rect}
impl Layout{
    fn new(i:usize)->Self{
        let x=12+(i%2)*474;let y=44+(i/2)*294;
        // The only typed slot geometry. Draw and hit classifications use
        // the same half-open boundaries, including disabled empty output.
        Self{panel:Rect{x,y,w:462,h:282},source:Rect{x:x+20,y:y+66,w:SIDE,h:SIDE},
            material:Rect{x:x+190,y:y+94,w:64,h:64},output:Rect{x:x+314,y:y+66,w:SIDE,h:SIDE}}
    }
    fn hit(self,x:usize,y:usize)->Option<Slot>{
        [(Slot::Source,self.source),(Slot::Material,self.material),(Slot::Output,self.output)].into_iter().find_map(|(s,r)|r.hit(x,y).then_some(s))
    }
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum Output{
    None,
    Shared{source:MapId,count:u8},
    PendingLock{source:MapId,prospective:u32},
    PendingZoom{prospective:u32},
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
struct Projection{source:Option<MapId>,material:Option<Material>,output:Output}
fn project(session:&Session,store:&MapStore)->Projection{
    let inputs=session.inputs();let source=inputs.input.map(|r|r.id);
    let material=inputs.material.map(|r|r.kind);
    let output=match (session.preview(store),inputs.preview(store),source){
        (Ok(lease),Ok(raw),Some(source)) if lease.result()==raw.result=>{
            let result=lease.result();match raw.operation{
                Operation::Clone if result.id==source&&result.count.get()==2=>Output::Shared{source,count:2},
                Operation::Lock if result.id!=source&&result.count.get()==1=>Output::PendingLock{source,prospective:result.id.value()},
                Operation::Zoom if result.id!=source&&result.count.get()==1=>Output::PendingZoom{prospective:result.id.value()},
                _=>Output::None,
            }
        }
        _=>Output::None
    };
    Projection{source,material,output}
}
fn nz(n:u8)->NonZeroU8{NonZeroU8::new(n).unwrap()}
fn fixture_session(source:MapId,material:Option<Material>,store:&MapStore)->Session{
    // Synthetic fixture construction only, before display. No real clicks,
    // no take_output, no native typed-item creation.
    let mut session=Session::new(Caps{map:nz(64),material:nz(64)});
    let mut hand=Some(Stack::Map(MapStack{id:source,count:nz(1)}));
    assert!(session.exchange_cursor(&mut hand,store).unwrap()&&hand.is_none());
    assert!(session.click_input(InputSlot::Map,store).unwrap());
    if let Some(kind)=material{
        let mut material=Some(Stack::Material(MaterialStack{kind,count:nz(1)}));
        assert!(session.exchange_cursor(&mut material,store).unwrap()&&material.is_none());
        assert!(session.click_input(InputSlot::Material,store).unwrap());
    }
    assert!(session.cursor().is_none());session
}
// Original 5x7 raster labels, not external art or Java font.
fn glyph(c:u8)->[u8;7]{match c{
 b'A'=>[14,17,17,31,17,17,17],b'B'=>[30,17,17,30,17,17,30],b'C'=>[14,17,16,16,16,17,14],
 b'D'=>[30,17,17,17,17,17,30],b'E'=>[31,16,16,30,16,16,31],b'F'=>[31,16,16,30,16,16,16],
 b'G'=>[14,17,16,23,17,17,15],b'H'=>[17,17,17,31,17,17,17],b'I'=>[31,4,4,4,4,4,31],
 b'J'=>[7,2,2,2,18,18,12],b'K'=>[17,18,20,24,20,18,17],b'L'=>[16,16,16,16,16,16,31],
 b'M'=>[17,27,21,21,17,17,17],b'N'=>[17,25,21,19,17,17,17],b'O'=>[14,17,17,17,17,17,14],
 b'P'=>[30,17,17,30,16,16,16],b'Q'=>[14,17,17,17,21,18,13],b'R'=>[30,17,17,30,20,18,17],
 b'S'=>[15,16,16,14,1,1,30],b'T'=>[31,4,4,4,4,4,4],b'U'=>[17,17,17,17,17,17,14],
 b'V'=>[17,17,17,17,17,10,4],b'W'=>[17,17,17,21,21,21,10],b'X'=>[17,17,10,4,10,17,17],
 b'Y'=>[17,17,10,4,4,4,4],b'Z'=>[31,1,2,4,8,16,31],b'0'=>[14,17,19,21,25,17,14],
 b'1'=>[4,12,4,4,4,4,14],b'2'=>[14,17,1,2,4,8,31],b'3'=>[30,1,1,14,1,1,30],
 b'-'=>[0,0,0,31,0,0,0],b' '=>[0;7],_=>panic!("unlisted QA glyph"),
}}
struct Canvas{pixels:Vec<u8>,scratch:Vec<u8>}
impl Canvas{
    fn new()->Self{Self{pixels:vec![0;W*H*4],scratch:vec![0;RGBA_BYTES]}}
    fn rect(&mut self,r:Rect,color:[u8;4]){assert!(r.x+r.w<=W&&r.y+r.h<=H);for y in r.y..r.y+r.h{for x in r.x..r.x+r.w{let n=(y*W+x)*4;self.pixels[n..n+4].copy_from_slice(&color);}}}
    fn frame(&mut self,r:Rect){self.rect(Rect{x:r.x-2,y:r.y-2,w:r.w+4,h:r.h+4},EDGE);self.rect(r,EMPTY);}
    fn text(&mut self,x:usize,y:usize,t:&str,scale:usize,color:[u8;4]){
        for(i,c)in t.bytes().enumerate(){for(j,row)in glyph(c).into_iter().enumerate(){for k in 0..5{if row&(1<<(4-k))!=0{self.rect(Rect{x:x+(i*6+k)*scale,y:y+j*scale,w:scale,h:scale},color);}}}}
    }
    fn map(&mut self,r:Rect,store:&MapStore,source:MapId)->bool{
        // Never read a prospective ID. Conversion itself is atomic for
        // unsupported palette values; already-cleared destination stays empty.
        assert_eq!((r.w,r.h),(SIDE,SIDE));self.scratch.fill(0);
        if rgba::convert_map(store,source,&mut self.scratch).is_err(){return false;}
        for y in 0..SIDE{for x in 0..SIDE{let i=(y*SIDE+x)*4;let o=((r.y+y)*W+r.x+x)*4;if self.scratch[i+3]!=0{self.pixels[o..o+4].copy_from_slice(&self.scratch[i..i+4]);}}}
        true
    }
    fn pixel(&self,x:usize,y:usize)->[u8;4]{self.pixels[(y*W+x)*4..(y*W+x+1)*4].try_into().unwrap()}
    fn panel(&mut self,layout:Layout,title:&str,p:Projection,store:&MapStore){
        self.rect(layout.panel,CARD);
        self.text(layout.panel.x+14,layout.panel.y+12,title,3,WHITE);
        for (r,label) in [(layout.source,"SOURCE"),(layout.material,"INPUT"),(layout.output,"PREVIEW")]{self.frame(r);self.text(r.x,r.y-18,label,2,MUTED);}
        let source_ok=p.source.is_some_and(|id|self.map(layout.source,store,id));
        if !source_ok{self.text(layout.source.x+10,layout.source.y+57,if p.source.is_some(){"UNKNOWN"}else{"EMPTY"},2,WARN);}
        if let Some(m)=p.material{
            self.text(layout.material.x+6,layout.material.y+27,match m{Material::EmptyMap=>"MAP",Material::GlassPane=>"PANE",Material::Paper=>"PAPER"},1,WHITE);
        }else{self.text(layout.material.x+8,layout.material.y+27,"NONE",2,WARN);}
        let (status,color)=match (p.output,source_ok){
            (Output::Shared{source,count:2},true)=>{assert!(self.map(layout.output,store,source));("SHARED ID - TWO COPIES",GOOD)}
            (Output::PendingLock{source,..},true)=>{assert!(self.map(layout.output,store,source));("LOCK PENDING - SAME PIXELS",GOOD)}
            (Output::PendingZoom{..},true)=>("ZOOM PENDING - BLANK",GOOD),
            _=>("NO VALID PREVIEW",WARN),
        };
        self.text(layout.panel.x+14,layout.panel.y+233,status,2,color);
        self.text(layout.panel.x+14,layout.panel.y+254,"NO CLICK - QA ONLY",2,MUTED);
    }
}
fn synthetic_canvas()->Canvas{
    let mut store=MapStore::default();let id=store.create_empty_map_at(0,0,Dimension::Overworld).unwrap();
    for z in 0..SIDE{for x in 0..SIDE{
        let dx=x as i32-64;let dz=z as i32-64;let d=dx*dx+dz*dz;
        let color=if d>2650{48+((x/7+z/8)%4)as u8}else if d>2240{8+((x+z)%4)as u8}else if (x+2*z)%31<4{44+((x+z)%4)as u8}else if (x/9+z/8)%5==0{28+((x+z)%4)as u8}else{4+((x/5+z/6)%4)as u8};
        store.update_color(id,Dimension::Overworld,x,z,color).unwrap();
    }}
    let unknown=store.create_empty_map_at(128,0,Dimension::Overworld).unwrap();store.update_color(unknown,Dimension::Overworld,0,0,14).unwrap();
    let sessions=[fixture_session(id,Some(Material::EmptyMap),&store),fixture_session(id,Some(Material::GlassPane),&store),fixture_session(id,Some(Material::Paper),&store),fixture_session(unknown,None,&store)];
    let old=store.encode();let model=sessions.clone();let views=sessions.each_ref().map(|s|project(s,&store));
    assert_eq!(views[0].output,Output::Shared{source:id,count:2});
    assert_eq!(views[1].output,Output::PendingLock{source:id,prospective:2});
    assert_eq!(views[2].output,Output::PendingZoom{prospective:2});
    assert_eq!(views[3].output,Output::None);
    let mut canvas=Canvas::new();canvas.rect(Rect{x:0,y:0,w:W,h:H},BG);
    canvas.text(14,12,"SYNTHETIC MAP QA - READ ONLY - NOT GAME UI",2,WHITE);
    let layouts=std::array::from_fn::<_,4,_>(Layout::new);
    for (i,(layout,view)) in layouts.into_iter().zip(views).enumerate(){
        canvas.panel(layout,["CLONE 2","LOCK PENDING","ZOOM PENDING","INVALID INPUT"][i],view,&store);
        for (role,r)in [(Slot::Source,layout.source),(Slot::Material,layout.material),(Slot::Output,layout.output)]{
            assert_eq!(layout.hit(r.x,r.y),Some(role));assert_eq!(layout.hit(r.x+r.w-1,r.y+r.h-1),Some(role));
            assert_eq!(layout.hit(r.x+r.w,r.y),None);assert_eq!(layout.hit(r.x,r.y+r.h),None);
        }
    }
    let mut expected=vec![0;RGBA_BYTES];rgba::convert_map(&store,id,&mut expected).unwrap();
    // All visible original source rasters and clone/lock preview pixels
    // must match exactly. Zoom and invalid output must be uniform blank.
    for i in 0..3{let l=layouts[i];for y in 0..SIDE{for x in 0..SIDE{let p:[u8;4]=expected[(y*SIDE+x)*4..(y*SIDE+x+1)*4].try_into().unwrap();let p=if p[3]==0{EMPTY}else{p};assert_eq!(canvas.pixel(l.source.x+x,l.source.y+y),p);assert_eq!(canvas.pixel(l.output.x+x,l.output.y+y),if i<2{p}else{EMPTY});}}}
    let invalid=layouts[3];for y in 0..SIDE{for x in 0..SIDE{assert_eq!(canvas.pixel(invalid.output.x+x,invalid.output.y+y),EMPTY);}}
    assert_eq!(canvas.pixel(invalid.source.x,invalid.source.y),EMPTY);
    assert_eq!(sessions,model);assert_eq!(store.encode(),old);assert_eq!(store.len(),2);
    println!("MAP_GRAPHICS_HUD_PROJECTION_OK typed_slots=12 hit_edges=48 source_pixels=49152 clone_pixels=16384 lock_pixels=16384 zoom_blank=16384 invalid_blank=16384 unknown_refused=1 store_rows=2 no_preview_alloc=1 no_mutation=1 actual_input=0");
    canvas
}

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
pub(super) struct GpuPreview{bind:g::BindGroup,surface_pipeline:g::RenderPipeline}
impl GpuPreview{
    pub(super) fn new(device:&g::Device,queue:&g::Queue,surface_format:g::TextureFormat)->Result<Self,String>{
        let canvas=synthetic_canvas();
        let size=g::Extent3d{width:W as u32,height:H as u32,depth_or_array_layers:1};
        let image=device.create_texture(&g::TextureDescriptor{label:Some("Synthetic QA panel"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST,view_formats:&[]});
        let view=image.create_view(&Default::default());
        queue.write_texture(g::ImageCopyTexture{texture:&image,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},&canvas.pixels,g::ImageDataLayout{offset:0,bytes_per_row:Some(ROW as u32),rows_per_image:Some(H as u32)},size);
        let layout=device.create_bind_group_layout(&g::BindGroupLayoutDescriptor{label:None,entries:&[g::BindGroupLayoutEntry{binding:0,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Texture{sample_type:g::TextureSampleType::Float{filterable:false},view_dimension:g::TextureViewDimension::D2,multisampled:false},count:None}]});
        let bind=device.create_bind_group(&g::BindGroupDescriptor{label:None,layout:&layout,entries:&[g::BindGroupEntry{binding:0,resource:g::BindingResource::TextureView(&view)}]});
        let pl=device.create_pipeline_layout(&g::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
        let shader=device.create_shader_module(g::ShaderModuleDescriptor{label:None,source:g::ShaderSource::Wgsl(SHADER.into())});
        let pipeline=|format|device.create_render_pipeline(&g::RenderPipelineDescriptor{label:None,layout:Some(&pl),vertex:g::VertexState{module:&shader,entry_point:"vs",compilation_options:Default::default(),buffers:&[]},fragment:Some(g::FragmentState{module:&shader,entry_point:"fs",compilation_options:Default::default(),targets:&[Some(g::ColorTargetState{format,blend:None,write_mask:g::ColorWrites::ALL})]}),primitive:g::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
        let surface_pipeline=pipeline(surface_format);
        let readback_pipeline=pipeline(g::TextureFormat::Rgba8Unorm);
        let target=device.create_texture(&g::TextureDescriptor{label:Some("Exact same displayed canvas readback"),size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage:g::TextureUsages::RENDER_ATTACHMENT|g::TextureUsages::COPY_SRC,view_formats:&[]});
        let read=device.create_buffer(&g::BufferDescriptor{label:None,size:(ROW*H)as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut enc=device.create_command_encoder(&Default::default());
        let target_view=target.create_view(&Default::default());Self::draw_to(&mut enc,&target_view,&readback_pipeline,&bind);
        enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:&target,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&read,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(ROW as u32),rows_per_image:Some(H as u32)}},size);
        queue.submit(Some(enc.finish()));let slice=read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move |r|{let _=tx.send(r);});device.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
        let actual=slice.get_mapped_range();if &*actual!=canvas.pixels.as_slice(){return Err("Synthetic HUD RGBA readback mismatch".into());}
        let hash=crate::updater::sha256_hex(&actual);drop(actual);read.unmap();
        println!("MAP_GRAPHICS_HUD_READBACK_OK pixels={} bytes={} shared_canvas=1 synthetic=1 state_write=0 map_alloc_on_draw=0 input_commit=0 full_client_ui=0 sha={}",W*H,ROW*H,hash);
        // Immutable texture and binding retained; subsequent window draw
        // creates no map/session/store or CPU raster and uploads zero bytes.
        Ok(Self{bind,surface_pipeline})
    }
    fn draw_to(enc:&mut g::CommandEncoder,view:&g::TextureView,pipeline:&g::RenderPipeline,bind:&g::BindGroup){
        let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:Some("Read-only synthetic map projection"),color_attachments:&[Some(g::RenderPassColorAttachment{view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Clear(g::Color{r:1.,g:0.,b:1.,a:1.}),store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
        pass.set_pipeline(pipeline);pass.set_bind_group(0,bind,&[]);pass.draw(0..3,0..1);
    }
    pub(super) fn draw(&self,enc:&mut g::CommandEncoder,view:&g::TextureView){Self::draw_to(enc,view,&self.surface_pipeline,&self.bind);}
}
