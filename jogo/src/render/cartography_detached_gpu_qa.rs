//! Detached real GPU raster of a Map2 selected native item; no game-window UI.
use super::*;
use crate::cartography_raster_rgba::{self as rgba,RgbaError,RGBA_BYTES};
use crate::cartography_core::SIDE;
use wgpu::{self as g,util::DeviceExt};
const ROW:usize=SIDE*4;
const SHADER:&str=r#"
@group(0) @binding(0) var image: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
 var xy=array<vec2<f32>,4>(vec2(-1.,1.),vec2(1.,1.),vec2(1.,-1.),vec2(-1.,-1.));
 return vec4(xy[i],0.,1.);
}
@fragment fn fs(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{
 return textureLoad(image,vec2<i32>(p.xy),0);
}"#;
#[derive(Debug,PartialEq,Eq)]
enum Error{Scope,Selection,Raster(RgbaError)}
struct Raster{
    device:g::Device,queue:g::Queue,image:g::Texture,target:g::Texture,
    bind:g::BindGroup,pipeline:g::RenderPipeline,indices:g::Buffer,read:g::Buffer,
    id:Option<MapId>,cached:Vec<u8>,
}
impl Raster{
    fn new()->Self{
        let instance=g::Instance::new(g::InstanceDescriptor{backends:if cfg!(windows){g::Backends::DX12}else{g::Backends::VULKAN},..Default::default()});
        let adapter=pollster::block_on(instance.request_adapter(&g::RequestAdapterOptions{power_preference:g::PowerPreference::LowPower,compatible_surface:None,force_fallback_adapter:false})).expect("detached GPU adapter required");
        println!("MAP2_GPU_ADAPTER {:?}",adapter.get_info());
        let(device,queue)=pollster::block_on(adapter.request_device(&g::DeviceDescriptor{label:Some("Map2 detached QA"),required_features:g::Features::empty(),required_limits:g::Limits::downlevel_defaults(),memory_hints:Default::default()},None)).unwrap();
        let size=g::Extent3d{width:SIDE as u32,height:SIDE as u32,depth_or_array_layers:1};
        let texture=|usage|device.create_texture(&g::TextureDescriptor{label:None,size,mip_level_count:1,sample_count:1,dimension:g::TextureDimension::D2,format:g::TextureFormat::Rgba8Unorm,usage,view_formats:&[]});
        let image=texture(g::TextureUsages::TEXTURE_BINDING|g::TextureUsages::COPY_DST);
        let target=texture(g::TextureUsages::RENDER_ATTACHMENT|g::TextureUsages::COPY_SRC);
        let view=image.create_view(&Default::default());
        let layout=device.create_bind_group_layout(&g::BindGroupLayoutDescriptor{label:None,entries:&[g::BindGroupLayoutEntry{binding:0,visibility:g::ShaderStages::FRAGMENT,ty:g::BindingType::Texture{sample_type:g::TextureSampleType::Float{filterable:false},view_dimension:g::TextureViewDimension::D2,multisampled:false},count:None}]});
        let bind=device.create_bind_group(&g::BindGroupDescriptor{label:None,layout:&layout,entries:&[g::BindGroupEntry{binding:0,resource:g::BindingResource::TextureView(&view)}]});
        let pl=device.create_pipeline_layout(&g::PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
        let shader=device.create_shader_module(g::ShaderModuleDescriptor{label:None,source:g::ShaderSource::Wgsl(SHADER.into())});
        let pipeline=device.create_render_pipeline(&g::RenderPipelineDescriptor{label:None,layout:Some(&pl),vertex:g::VertexState{module:&shader,entry_point:"vs",compilation_options:Default::default(),buffers:&[]},fragment:Some(g::FragmentState{module:&shader,entry_point:"fs",compilation_options:Default::default(),targets:&[Some(g::ColorTargetState{format:g::TextureFormat::Rgba8Unorm,blend:None,write_mask:g::ColorWrites::ALL})]}),primitive:g::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
        let indices=device.create_buffer_init(&g::util::BufferInitDescriptor{label:None,contents:bytemuck::cast_slice(&[0u16,1,2,0,2,3]),usage:g::BufferUsages::INDEX});
        let read=device.create_buffer(&g::BufferDescriptor{label:None,size:RGBA_BYTES as u64,usage:g::BufferUsages::MAP_READ|g::BufferUsages::COPY_DST,mapped_at_creation:false});
        Self{device,queue,image,target,bind,pipeline,indices,read,id:None,cached:vec![0;RGBA_BYTES]}
    }
    fn preview(&mut self,a:&App)->Result<(MapId,usize,Vec<u8>),Error>{
        let Some(session)=a.map2_session.as_ref().filter(|s|s.matches(a))else{self.id=None;return Err(Error::Scope);};
        if a.screen!=ShellScreen::Playing||a.ui_open{self.id=None;return Err(Error::Scope);}
        let Some(stack)=a.survival.inventory.slots.get(a.survival.inventory.selected).copied().flatten()else{self.id=None;return Err(Error::Selection);};
        let Ok(Some(Stack::Map(row)))=session.ids.model_stack(stack,&session.maps,&a.items)else{self.id=None;return Err(Error::Selection);};
        let id=row.id;let mut exact=vec![0;RGBA_BYTES];
        if let Err(e)=rgba::convert_map(&session.maps,id,&mut exact){self.id=None;return Err(Error::Raster(e));}
        // G43 same 128x128 row-span contract, full upload on ID switch or refusal.
        let mut first=SIDE;let mut end=0;
        if self.id!=Some(id){first=0;end=SIDE;}else{for y in 0..SIDE{if self.cached[y*ROW..(y+1)*ROW]!=exact[y*ROW..(y+1)*ROW]{first=first.min(y);end=y+1;}}}
        let bytes=if first<end{
            self.queue.write_texture(g::ImageCopyTexture{texture:&self.image,mip_level:0,origin:g::Origin3d{x:0,y:first as u32,z:0},aspect:g::TextureAspect::All},&exact[first*ROW..end*ROW],g::ImageDataLayout{offset:0,bytes_per_row:Some(ROW as u32),rows_per_image:Some((end-first)as u32)},g::Extent3d{width:SIDE as u32,height:(end-first)as u32,depth_or_array_layers:1});
            (end-first)*ROW
        }else{0};
        self.cached=exact; self.id=Some(id);
        let view=self.target.create_view(&Default::default());
        let mut enc=self.device.create_command_encoder(&g::CommandEncoderDescriptor{label:None});
        {
            let mut pass=enc.begin_render_pass(&g::RenderPassDescriptor{label:None,color_attachments:&[Some(g::RenderPassColorAttachment{view:&view,resolve_target:None,ops:g::Operations{load:g::LoadOp::Clear(g::Color{r:1.,g:0.,b:1.,a:1.}),store:g::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&self.bind,&[]);pass.set_index_buffer(self.indices.slice(..),g::IndexFormat::Uint16);pass.draw_indexed(0..6,0,0..1);
        }
        enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:&self.target,mip_level:0,origin:g::Origin3d::ZERO,aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&self.read,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(ROW as u32),rows_per_image:Some(SIDE as u32)}},g::Extent3d{width:SIDE as u32,height:SIDE as u32,depth_or_array_layers:1});
        self.queue.submit(Some(enc.finish()));let slice=self.read.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move |r|tx.send(r).unwrap());self.device.poll(g::Maintain::Wait);rx.recv().unwrap().unwrap();
        let actual=slice.get_mapped_range().to_vec();self.read.unmap();assert_eq!(actual,self.cached,"detached MapId GPU pixels");
        Ok((id,bytes,actual))
    }
}
pub(super) fn verify(a:&mut App,id:MapId,lock:MapId,zoom:MapId,original:ItemStack,locked:ItemStack,zoomed:ItemStack){
    let select=|a:&mut App,stack:ItemStack|{
        let i=a.survival.inventory.slots[..9].iter().position(|s|*s==Some(stack)).expect("cold native hotbar");
        a.survival.inventory.set_selected(i);
    };
    // Selection reads actual cold App inventory; no synthetic register or input.
    let mut gpu=Raster::new();
    select(a,locked);let state_before=a.map2_session.as_ref().unwrap().maps.encode();
    let (raw,n,cold)=gpu.preview(a).unwrap();assert_eq!((raw,n),(lock,RGBA_BYTES));assert_eq!(&cold[RGBA_BYTES-4..],&rgba::packed_abgr(42).unwrap().to_le_bytes());
    select(a,original);assert_eq!(gpu.preview(a),Err(Error::Raster(RgbaError::UnknownColor(19))));assert_eq!(a.map2_session.as_ref().unwrap().maps.encode(),state_before);
    // The inherited table fixture deliberately used an unaudited code 77. Reject it, then edit only this disposable in-memory test raster (never save).
    a.map2_session.as_mut().unwrap().maps.update_color(id,crate::dimension::Dimension::Overworld,127,127,6).unwrap();
    let state_before=a.map2_session.as_ref().unwrap().maps.encode();let(raw,n,initial)=gpu.preview(a).unwrap();assert_eq!((raw,n),(id,RGBA_BYTES));assert_eq!(&initial[RGBA_BYTES-4..],&[127,178,56,255]);
    assert_eq!(gpu.preview(a).unwrap(),(id,0,initial.clone()));assert_eq!(a.map2_session.as_ref().unwrap().maps.encode(),state_before);
    let pos=a.player.pos;a.player.pos.x+=1.;assert_eq!(gpu.preview(a).unwrap(),(id,0,initial.clone()));a.player.pos=pos;
    use crate::dimension::Dimension;
    a.map2_session.as_mut().unwrap().maps.update_color(id,Dimension::Overworld,0,19,6).unwrap();
    let (raw,n,one)=gpu.preview(a).unwrap();assert_eq!((raw,n),(id,ROW));assert_eq!(&one[19*ROW..19*ROW+4],&[127,178,56,255]);
    a.map2_session.as_mut().unwrap().maps.update_color(id,Dimension::Overworld,127,20,10).unwrap();
    a.map2_session.as_mut().unwrap().maps.update_color(id,Dimension::Overworld,0,22,50).unwrap();
    let (raw,n,span)=gpu.preview(a).unwrap();assert_eq!((raw,n),(id,3*ROW));assert_eq!(&span[22*ROW..22*ROW+4],&[64,64,255,255]);
    select(a,locked);let(raw,n,lock_pixels)=gpu.preview(a).unwrap();assert_eq!((raw,n),(lock,RGBA_BYTES));assert_eq!(&lock_pixels[RGBA_BYTES-4..],&rgba::packed_abgr(42).unwrap().to_le_bytes());
    assert_eq!(gpu.preview(a).unwrap(),(lock,0,lock_pixels.clone()));
    select(a,zoomed);let(raw,n,zoom_pixels)=gpu.preview(a).unwrap();assert_eq!((raw,n),(zoom,RGBA_BYTES));assert!(zoom_pixels.iter().all(|&v|v==0));
    select(a,original);assert_eq!(gpu.preview(a).unwrap(),(id,RGBA_BYTES,span.clone()));
    // Valid native identity but unverified palette refuses, never draws old pixels.
    a.map2_session.as_mut().unwrap().maps.update_color(id,Dimension::Overworld,0,19,14).unwrap();
    assert_eq!(gpu.preview(a),Err(Error::Raster(RgbaError::UnknownColor(3))));
    a.map2_session.as_mut().unwrap().maps.update_color(id,Dimension::Overworld,0,19,6).unwrap();
    assert_eq!(gpu.preview(a).unwrap(),(id,RGBA_BYTES,span.clone()));
    let slot=a.survival.inventory.selected;let held=a.survival.inventory.slots[slot].take();assert_eq!(gpu.preview(a),Err(Error::Selection));a.survival.inventory.slots[slot]=held;
    assert_eq!(gpu.preview(a).unwrap(),(id,RGBA_BYTES,span.clone()));
    // Invalid authority changes neither native world nor the backing save.
    let marker=a.map2_session.as_ref().unwrap().root.join("qa-map2-recipe-facts.txt");
    fs::write(&marker,b"invalid").unwrap();assert_eq!(gpu.preview(a),Err(Error::Scope));fs::write(&marker,RECIPE_FACTS).unwrap();
    assert_eq!(gpu.preview(a).unwrap(),(id,RGBA_BYTES,span.clone()));
    select(a,locked);assert_eq!(gpu.preview(a).unwrap(),(lock,RGBA_BYTES,lock_pixels));
    println!("MAP2_SELECTED_DETACHED_GPU_OK pixels=16384 vertices=4 triangles=2 cold_full=65536 unchanged=0 move=0 one_row=512 span3=1536 locked_isolated=1 zoom_blank=1 invalid_palette_refused=1 wrong_slot_refused=1 stale_scope_refused=1 actual_ui=0 external_assets=0");
}
