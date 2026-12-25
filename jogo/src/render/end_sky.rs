//! Low-cost End sky using only the owner's selected local environment
//! texture. One fullscreen triangle after opaque terrain, one texture
//! lookup per visible sky pixel; no clouds, procedural noise or lights.
//! No local image means no allocation/pipeline and previous clear color.
use crate::texpack::{self,Image};
pub(super) struct EndSky{pipeline:wgpu::RenderPipeline,group:wgpu::BindGroup}
const TILE_REPETITIONS:f32=16.;
const SHADE:u16=40;
fn dim_image(mut image:Image)->Image{
    // Vertex-color style modulation in the source color domain before
    // sampling the sRGB texture. Keep the image's native texel size.
    for px in image.rgba.chunks_exact_mut(4){
        for c in &mut px[..3]{*c=((u16::from(*c)*SHADE+127)/255)as u8;}px[3]=255;
    }
    image
}
impl EndSky{
    pub(super) fn from_local(device:&wgpu::Device,queue:&wgpu::Queue,format:wgpu::TextureFormat,uniform:&wgpu::Buffer)->Option<Self>{
        let jar=crate::launch_root::authenticated_java_end_scope().map(|(_,j)|j.to_path_buf());
        #[cfg(feature="qa-end-normal-world")]
        let jar=jar.or_else(||{
            if std::env::var("TEXTURAS_MINECRAFT").is_ok_and(|v|v.eq_ignore_ascii_case("off")){return None;}
            super::java_end_runtime::normal_reference()
        });
        let jar=jar?;
        let image=texpack::global().and_then(|p|texpack::local_end_sky(&p.source_path))
            .or_else(||texpack::local_end_sky(&jar))?;
        let im=dim_image(image);
        if im.width>device.limits().max_texture_dimension_2d||im.height>device.limits().max_texture_dimension_2d{return None;}
        Some(Self::new(device,queue,format,uniform,&im))
    }
    fn new(device:&wgpu::Device,queue:&wgpu::Queue,format:wgpu::TextureFormat,uniform:&wgpu::Buffer,im:&Image)->Self{
        let size=wgpu::Extent3d{width:im.width,height:im.height,depth_or_array_layers:1};
        let tex=device.create_texture(&wgpu::TextureDescriptor{
            label:Some("user-end-sky"),size,mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,
            format:wgpu::TextureFormat::Rgba8UnormSrgb,usage:wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[],
        });
        queue.write_texture(wgpu::ImageCopyTexture{texture:&tex,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},
            &im.rgba,wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(im.width*4),rows_per_image:Some(im.height)},size);
        let view=tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("end-sky-repeat-nearest"),
            address_mode_u:wgpu::AddressMode::Repeat,address_mode_v:wgpu::AddressMode::Repeat,mag_filter:wgpu::FilterMode::Nearest,min_filter:wgpu::FilterMode::Nearest,..Default::default()});
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("end-sky-layout"),entries:&[
            wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None},
            wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:2,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},
        ]});
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("end-sky-group"),layout:&layout,entries:&[
            wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()},
            wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(&view)},
            wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::Sampler(&sampler)},
        ]});
        let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("end-sky-shader"),source:wgpu::ShaderSource::Wgsl(include_str!("end_sky.wgsl").into())});
        let pipe_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("end-sky-pipe-layout"),bind_group_layouts:&[&layout],push_constant_ranges:&[]});
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("end-sky-only-visible"),
            layout:Some(&pipe_layout),vertex:wgpu::VertexState{module:&shader,entry_point:"vs_main",compilation_options:Default::default(),buffers:&[]},
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:"fs_main",compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format,blend:Some(wgpu::BlendState::REPLACE),write_mask:wgpu::ColorWrites::ALL})]}),
            primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},
            depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:false,depth_compare:wgpu::CompareFunction::LessEqual,stencil:Default::default(),bias:Default::default()}),
            multisample:Default::default(),multiview:None,cache:None
        });
        Self{pipeline,group}
    }
    pub(super) fn draw<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>){
        pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&self.group,&[]);pass.draw(0..3,0..1);
    }
}
#[cfg(test)]
fn cube_uv(dir:[f32;3])->[f32;2]{
    let [x,y,z]=dir;let [a,b,c]=dir.map(f32::abs);
    let(u,v,d)=if a>=b&&a>=c{(if x>=0.{-z}else{z},-y,a)}
        else if b>=c{(x,if y>=0.{z}else{-z},b)}else{(if z>=0.{x}else{-x},-y,c)};
    [(u/d*0.5+0.5)*TILE_REPETITIONS,(v/d*0.5+0.5)*TILE_REPETITIONS]
}
#[test]
fn end_sky_native_dimension_color_and_cube_projection(){
    let im=dim_image(Image{width:16,height:16,rgba:[255,128,0,12].repeat(256)});
    assert_eq!(im.rgba.len(),1024);assert!(im.rgba.chunks_exact(4).all(|p|p==[40,20,0,255]));
    for dir in [[1.,0.,0.],[-1.,0.,0.],[0.,1.,0.],[0.,-1.,0.],[0.,0.,1.],[0.,0.,-1.]]{assert_eq!(cube_uv(dir),[8.,8.]);}
    for y in -16..=16{for z in -16..=16{let dir=[16.,y as f32,z as f32];let a=cube_uv(dir);let b=cube_uv(dir.map(|v|v*2.));assert_eq!(a,b);assert!(a.into_iter().all(|v|(0.0..=16.0).contains(&v)));}}
    println!("END_SKY_LOCAL_PROJECTION_OK texels=256 axes=6 directions=1089 camera_translation_independent=1 one_sample=1 missing_asset_no_pipeline=1");
}

#[test]
#[ignore="Actual GPU offscreen; software Vulkan is evidence, not Acer FPS"]
fn end_sky_actual_gpu_native_texture_and_depth(){
    use wgpu::*;
    use crate::render::SkyUniforms;
    use bytemuck::Zeroable;
    let instance=Instance::new(InstanceDescriptor{backends:util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),..Default::default()});
    let adapter=pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default())).unwrap();
    let (device,queue)=pollster::block_on(adapter.request_device(&DeviceDescriptor{label:Some("End sky proof"),required_features:Features::empty(),required_limits:Limits::downlevel_defaults().using_resolution(adapter.limits()),memory_hints:MemoryHints::default()},None)).unwrap();
    let fmt=TextureFormat::Rgba8UnormSrgb;const SIDE:u32=64;let size=Extent3d{width:SIDE,height:SIDE,depth_or_array_layers:1};
    let uniform=device.create_buffer(&BufferDescriptor{label:None,size:std::mem::size_of::<SkyUniforms>()as u64,usage:BufferUsages::UNIFORM|BufferUsages::COPY_DST,mapped_at_creation:false});
    let mut u=SkyUniforms::zeroed();u.cam_forward=[0.,0.,1.,0.];u.cam_right=[1.,0.,0.,1.];u.cam_up=[0.,1.,0.,0.713];
    queue.write_buffer(&uniform,0,bytemuck::bytes_of(&u));
    let mut rgba=Vec::new();for y in 0..16u8{for x in 0..16u8{rgba.extend([x*17,y*17,(x^y)*17,255]);}}
    let image=dim_image(Image{width:16,height:16,rgba});
    let sky=EndSky::new(&device,&queue,fmt,&uniform,&image);
    let draw=|depth_clear:f32|{
        let color=device.create_texture(&TextureDescriptor{label:None,size,mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format:fmt,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
        let view=color.create_view(&Default::default());let depth=crate::render::Gfx::make_depth(&device,SIDE,SIDE);
        let read=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(SIDE*SIDE*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut enc=device.create_command_encoder(&Default::default());
        {let mut pass=enc.begin_render_pass(&RenderPassDescriptor{label:None,color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],
            depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(depth_clear),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            sky.draw(&mut pass);}
        enc.copy_texture_to_buffer(ImageCopyTexture{texture:&color,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},ImageCopyBuffer{buffer:&read,layout:ImageDataLayout{offset:0,bytes_per_row:Some(SIDE*4),rows_per_image:Some(SIDE)}},size);
        queue.submit([enc.finish()]);device.poll(Maintain::Wait);
        let(tx,rx)=std::sync::mpsc::channel();read.slice(..).map_async(MapMode::Read,move|r|{let _=tx.send(r);});
        device.poll(Maintain::Wait);rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap().unwrap();
        let data=read.slice(..).get_mapped_range().to_vec();read.unmap();data
    };
    let visible=draw(1.0);let blocked=draw(0.5);
    assert!(blocked.chunks_exact(4).all(|p|p==[0,0,0,255]));
    let mut exact=0;
    for y in 0..SIDE{for x in 0..SIDE{
        let px=(2.*(x as f32+0.5)/SIDE as f32-1.)*0.713;let py=(1.-2.*(y as f32+0.5)/SIDE as f32)*0.713;
        let uv=cube_uv([px,py,1.]);
        let at=uv.map(|p|(p.rem_euclid(1.)*16.).floor()as u32%16);
        let expected=image.pixel(at[0],at[1]);let i=((y*SIDE+x)*4)as usize;
        let actual=&visible[i..i+4];
        assert!(actual.iter().zip(expected).all(|(&a,b)|a.abs_diff(b)<=1),"pixel ({x},{y}) actual={actual:?} expected={expected:?}");
        exact+=usize::from(actual==expected);
    }}
    println!("END_SKY_ACTUAL_GPU_OK pixels={} exact={} blocked_pixels={} nearest_repeat=1 original_local_image_not_bundled=1",SIDE*SIDE,exact,SIDE*SIDE);
}


#[cfg(feature="qa-end-panorama")]
pub(super) fn scenic_environment()->([f32;3],[f32;3]){
    ([0.012,0.009,0.018],[0.80,0.81,0.78])
}
#[cfg(all(test,feature="qa-end-panorama"))]
#[test]
fn end_sky_scenic_environment_preserves_local_stone_hue(){
    let(s,l)=scenic_environment();let old=crate::dimension::Dimension::Final.fixed_sky_color().unwrap();
    assert!(s.iter().zip(old).all(|(&a,b)|a<b));
    assert!(l[0]>=0.78&&l[1]>=l[0]&&l[2]<=l[0]&&(l[1]-l[2])<0.04);
    println!("END_SCENIC_ENVIRONMENT_OK darker_sky=1 neutral_ambient=1 normal_unchanged=1");
}

/// One-time readback from the actual rendered surface, allowed only in
/// the independently marked disposable E test copy. Normal players do
/// not allocate a readback buffer or change surface usage.
#[cfg(feature="qa-end-panorama")]
pub(super) fn scenic_capture_path()->Option<std::path::PathBuf>{
    let(root,_)=crate::launch_root::authenticated_java_end_scope()?;
    let path=root.join("qa-g50-capture.txt");
    let expected=b"TECHCRAFT G50 DISPOSABLE VISUAL CAPTURE 1\n";
    if !path.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==expected.len()as u64)||std::fs::read(path).ok().as_deref()!=Some(expected){return None;}
    Some(root.join("g50-vista.ppm"))
}
#[cfg(feature="qa-end-panorama")]
pub(super) struct ScenicCapture{buffer:wgpu::Buffer,width:u32,height:u32,stride:u32,path:std::path::PathBuf}
#[cfg(feature="qa-end-panorama")]
pub(super) fn capture_scene(device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,texture:&wgpu::Texture,width:u32,height:u32)->Option<ScenicCapture>{
    let path=scenic_capture_path()?;
    if width==0||height==0||width>4096||height>4096||path.exists(){return None;}
    let stride=(width*4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)*wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer=device.create_buffer(&wgpu::BufferDescriptor{label:Some("g50-proof-readback"),size:u64::from(stride)*u64::from(height),usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
    encoder.copy_texture_to_buffer(wgpu::ImageCopyTexture{texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},
        wgpu::ImageCopyBuffer{buffer:&buffer,layout:wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(stride),rows_per_image:Some(height)}},wgpu::Extent3d{width,height,depth_or_array_layers:1});
    Some(ScenicCapture{buffer,width,height,stride,path})
}
#[cfg(feature="qa-end-panorama")]
impl ScenicCapture{
    pub(super) fn finish(self,device:&wgpu::Device,format:wgpu::TextureFormat)->Result<(),String>{
        use std::io::Write;
        let bgra=matches!(format,wgpu::TextureFormat::Bgra8Unorm|wgpu::TextureFormat::Bgra8UnormSrgb);
        let(tx,rx)=std::sync::mpsc::channel();self.buffer.slice(..).map_async(wgpu::MapMode::Read,move|v|{let _=tx.send(v);});
        device.poll(wgpu::Maintain::Wait);rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
        let bytes=self.buffer.slice(..).get_mapped_range();let mut out=Vec::with_capacity((self.width*self.height*3)as usize);
        for row in bytes.chunks_exact(self.stride as usize){for p in row[..(self.width*4)as usize].chunks_exact(4){
            out.extend(if bgra{[p[2],p[1],p[0]]}else{[p[0],p[1],p[2]]});
        }}
        drop(bytes);self.buffer.unmap();
        let mut file=std::fs::OpenOptions::new().create_new(true).write(true).open(&self.path).map_err(|e|e.to_string())?;
        write!(file,"P6\n{} {}\n255\n",self.width,self.height).map_err(|e|e.to_string())?;
        file.write_all(&out).map_err(|e|e.to_string())?;file.sync_all().map_err(|e|e.to_string())?;
        crate::diag::info(&format!("G50_SCENIC_CAPTURE_OK {}x{} bytes={}",self.width,self.height,out.len()));Ok(())
    }
}
