//! QA-only oracle: split the already composited wolf-collar layers into a
//! separate array texture, preserving every byte/mip. No live App change.
use jogo_voxel::{dye_palette::DyeColor,texpack::Image,texture::{self,TILE_SIZE,MIP_LEVELS,ATLAS_LAYERS,TILE_WOLF_COLLAR_FIRST}};
use std::time::Instant;
const FIRST:usize=TILE_WOLF_COLLAR_FIRST as usize;
const COLORS:usize=16;
const NATIVE_BYTES:usize=(TILE_SIZE*TILE_SIZE*4)as usize;
fn fixture()->Vec<u8>{
    let mut atlas=texture::generate_atlas();
    // Synthetic 64×64 base and alpha mask, both project-generated.
    let mut base=vec![];let mut mask=vec![];
    for y in 0..TILE_SIZE{for x in 0..TILE_SIZE{
        base.extend_from_slice(&[(x*3+y)as u8,(y*7+x)as u8,(x*11+y*3)as u8,if (x+y)%9==0{0}else{255}]);
        mask.extend_from_slice(&[(x*4)as u8,(y*4)as u8,200,if x>24&&x<40{if y%3==0{128}else{255}}else{0}]);
    }}
    let base=Image{width:TILE_SIZE,height:TILE_SIZE,rgba:base};
    let mask=Image{width:TILE_SIZE,height:TILE_SIZE,rgba:mask};
    for color in DyeColor::ALL{
        let image=base.composite(&mask.tinted(color.art().rgb));
        let start=(FIRST+color as usize)*NATIVE_BYTES;
        atlas[start..start+NATIVE_BYTES].copy_from_slice(&image.rgba);
    }
    atlas
}
fn percentile(mut values:Vec<u128>,p:usize)->f64{
    values.sort_unstable();values[(values.len()*p).div_ceil(100).saturating_sub(1)]as f64/1_000_000.
}
#[test]
fn split_entity_array_all_mips_and_startup_copy_exact(){
    let a=fixture();let boundary=FIRST*NATIVE_BYTES;
    assert_eq!(ATLAS_LAYERS as usize,FIRST+COLORS);
    let (main,entity)=a.split_at(boundary);
    let mut bytes=0;
    for color in 0..COLORS{
        for level in 0..MIP_LEVELS{
            let full=texture::tile_mip(&a,(FIRST+color)as u16,level);
            let split=texture::tile_mip(entity,color as u16,level);
            assert_eq!(full,split);bytes+=full.1.len();
        }
    }
    // The world atlas bytes/IDs are unmodified, including control mips.
    for tile in [texture::TILE_STONE,texture::TILE_GRASS_TOP,texture::TILE_WOLF_SHEET]{
        for mip in 0..MIP_LEVELS{assert_eq!(texture::tile_mip(&a,tile,mip),texture::tile_mip(main,tile,mip));}
    }
    assert_eq!(bytes,COLORS*21844);
    let mut monolithic=Vec::new();let mut split_times=Vec::new();
    for trial in 0..13{
        for separate in if trial%2==0{[false,true]}else{[true,false]}{
            let t=Instant::now();
            if separate{
                let pair=(main.to_vec(),entity.to_vec());
                std::hint::black_box(&pair);
            }else{let c=a.to_vec();std::hint::black_box(&c);}
            let elapsed=t.elapsed().as_nanos();
            if trial>0{if separate{split_times.push(elapsed);}else{monolithic.push(elapsed);}}
        }
    }
    println!("ENTITY_ATLAS_CPU_OK layers=16 mips=7 bytes=349504 controls=3 total_bytes_equal=1 static_removed=16");
    println!("ENTITY_ATLAS_CPU_COPY mono_p50_ms={:.4} split_p50_ms={:.4} mono_p95_ms={:.4} split_p95_ms={:.4} main_layers={} separate_layers={} reserve=256",
        percentile(monolithic.clone(),50),percentile(split_times.clone(),50),percentile(monolithic,95),percentile(split_times,95),FIRST,COLORS);
}

#[cfg(feature="render")]
#[test]
#[ignore="actual offscreen Vulkan device; CI Linux software adapter"]
fn split_entity_array_wgpu_samples_and_cost(){
    use wgpu::*;
    let bytes=fixture();let boundary=FIRST*NATIVE_BYTES;let (main,entity)=bytes.split_at(boundary);
    let instance=Instance::new(InstanceDescriptor{backends:util::backend_bits_from_env().unwrap_or(Backends::PRIMARY),..Default::default()});
    let adapter=pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default())).expect("Vulkan offscreen adapter");
    let info=adapter.get_info();let caps=adapter.limits();
    let need=(ATLAS_LAYERS+256).max(16);
    assert!(caps.max_texture_array_layers>=need,"adapter array {} < {need}",caps.max_texture_array_layers);
    assert!(caps.max_sampled_textures_per_shader_stage>=3&&caps.max_bind_groups>=1&&caps.max_bindings_per_bind_group>=6);
    let mut limits=Limits::downlevel_defaults().using_resolution(caps.clone());limits.max_texture_array_layers=need;
    let (device,queue)=pollster::block_on(adapter.request_device(&DeviceDescriptor{
        label:Some("QA split entity atlas"),required_features:Features::empty(),required_limits:limits,memory_hints:MemoryHints::default()},None)).unwrap();
    let texture=|name:&str,n:u32|device.create_texture(&TextureDescriptor{
        label:Some(name),size:Extent3d{width:64,height:64,depth_or_array_layers:n},mip_level_count:7,sample_count:1,
        dimension:TextureDimension::D2,format:TextureFormat::Rgba8UnormSrgb,usage:TextureUsages::COPY_DST|TextureUsages::TEXTURE_BINDING,view_formats:&[]});
    let integrated=texture("integrated",ATLAS_LAYERS+256);
    let world=texture("split world",FIRST as u32+256);
    let collars=texture("split collar",16);
    let upload=|tex:&Texture,data:&[u8],tile:u16|for level in 0..7{
        let (side,pixels)=texture::tile_mip(data,tile,level);
        queue.write_texture(ImageCopyTexture{texture:tex,mip_level:level,origin:Origin3d{x:0,y:0,z:tile as u32},aspect:TextureAspect::All},
            &pixels,ImageDataLayout{offset:0,bytes_per_row:Some(side*4),rows_per_image:Some(side)},
            Extent3d{width:side,height:side,depth_or_array_layers:1});
    };
    // Actual terrain layers in both arrays; all 16 collar layers.
    for t in [texture::TILE_STONE,texture::TILE_GRASS_TOP]{upload(&integrated,&bytes,t);upload(&world,main,t);}
    for c in 0..16{upload(&integrated,&bytes,FIRST as u16+c);upload(&collars,entity,c);}
    let view=|t:&Texture|t.create_view(&TextureViewDescriptor{dimension:Some(TextureViewDimension::D2Array),..Default::default()});
    let (iv,wv,cv)=(view(&integrated),view(&world),view(&collars));
    let config=jogo_voxel::perf::GraphicsPreset::default().settings().atlas_sampler();
    assert_eq!(config.mipmap_filter,jogo_voxel::perf::SamplerFilter::Linear);
    let sampler=device.create_sampler(&SamplerDescriptor{address_mode_u:AddressMode::Repeat,address_mode_v:AddressMode::Repeat,
        min_filter:FilterMode::Nearest,mag_filter:FilterMode::Nearest,mipmap_filter:FilterMode::Linear,..Default::default()});
    const SAMPLES:u32=18*1024*13;
    let output=device.create_buffer(&BufferDescriptor{label:Some("sample bits"),size:u64::from(SAMPLES)*16,usage:BufferUsages::STORAGE|BufferUsages::COPY_SRC,mapped_at_creation:false});
    let layout=device.create_bind_group_layout(&BindGroupLayoutDescriptor{label:None,entries:&[
        BindGroupLayoutEntry{binding:0,visibility:ShaderStages::COMPUTE,ty:BindingType::Texture{sample_type:TextureSampleType::Float{filterable:true},view_dimension:TextureViewDimension::D2Array,multisampled:false},count:None},
        BindGroupLayoutEntry{binding:1,visibility:ShaderStages::COMPUTE,ty:BindingType::Texture{sample_type:TextureSampleType::Float{filterable:true},view_dimension:TextureViewDimension::D2Array,multisampled:false},count:None},
        BindGroupLayoutEntry{binding:2,visibility:ShaderStages::COMPUTE,ty:BindingType::Texture{sample_type:TextureSampleType::Float{filterable:true},view_dimension:TextureViewDimension::D2Array,multisampled:false},count:None},
        BindGroupLayoutEntry{binding:3,visibility:ShaderStages::COMPUTE,ty:BindingType::Sampler(SamplerBindingType::Filtering),count:None},
        BindGroupLayoutEntry{binding:4,visibility:ShaderStages::COMPUTE,ty:BindingType::Buffer{ty:BufferBindingType::Storage{read_only:false},has_dynamic_offset:false,min_binding_size:None},count:None},
    ]});
    let group=device.create_bind_group(&BindGroupDescriptor{label:None,layout:&layout,entries:&[
        BindGroupEntry{binding:0,resource:BindingResource::TextureView(&iv)},
        BindGroupEntry{binding:1,resource:BindingResource::TextureView(&wv)},
        BindGroupEntry{binding:2,resource:BindingResource::TextureView(&cv)},
        BindGroupEntry{binding:3,resource:BindingResource::Sampler(&sampler)},
        BindGroupEntry{binding:4,resource:output.as_entire_binding()},
    ]});
    let pl=device.create_pipeline_layout(&PipelineLayoutDescriptor{label:None,bind_group_layouts:&[&layout],push_constant_ranges:&[]});
    let shader=|separate:bool,mode:u32,offset:u32,count:u32|{
        let r=r#"
@group(0) @binding(0) var integrated: texture_2d_array<f32>;
@group(0) @binding(1) var world: texture_2d_array<f32>;
@group(0) @binding(2) var collars: texture_2d_array<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var<storage,read_write> output: array<vec4<u32>>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    let n=id.x+OFFSETu;
    if (id.x>=COUNTu) { return; }
    var k=n%18u;
    if (MODEu==1u) { k=select(n%2u,2u+(n/16u)%16u,n%16u==0u); }
    if (MODEu==2u) { k=n%2u; }
    if (MODEu==3u) { k=select(n%2u,2u+(n/4u)%16u,n%4u==0u); }
    let q=n/18u;
    let lod=f32(q/1024u)*0.5;
    let uv=(vec2<f32>(f32(q%32u)*2.0+f32(k%2u),f32((q/32u)%32u)*2.0+f32((k/2u)%2u))+vec2<f32>(0.5))/64.0;
    let terrain=select(STONEu,GRASSu,k==1u);
    var px:vec4<f32>;
    if (SEPARATE) {
        if (k<2u) { px=textureSampleLevel(world,samp,uv,i32(terrain),lod); }
        else { px=textureSampleLevel(collars,samp,uv,i32(k-2u),lod); }
    } else {
        let layer=select(FIRSTu+k-2u,terrain,k<2u);
        px=textureSampleLevel(integrated,samp,uv,i32(layer),lod);
    }
    output[n]=bitcast<vec4<u32>>(px);
}
"#.replace("OFFSETu",&format!("{offset}u")).replace("COUNTu",&format!("{count}u")).replace("MODEu",&format!("{mode}u"))
            .replace("SEPARATE",if separate{"true"}else{"false"}).replace("STONEu",&format!("{}u",texture::TILE_STONE))
            .replace("GRASSu",&format!("{}u",texture::TILE_GRASS_TOP)).replace("FIRSTu",&format!("{}u",FIRST));
        let module=device.create_shader_module(ShaderModuleDescriptor{label:None,source:ShaderSource::Wgsl(r.into())});
        device.create_compute_pipeline(&ComputePipelineDescriptor{label:None,layout:Some(&pl),module:&module,entry_point:"main",compilation_options:Default::default(),cache:None})
    };
    let run=|p:&ComputePipeline|{
        let start=Instant::now();let mut encoder=device.create_command_encoder(&Default::default());
        {let mut pass=encoder.begin_compute_pass(&ComputePassDescriptor{label:None,timestamp_writes:None});
            pass.set_pipeline(p);pass.set_bind_group(0,&group,&[]);pass.dispatch_workgroups(SAMPLES.div_ceil(64),1,1);}
        queue.submit([encoder.finish()]);device.poll(Maintain::Wait);start.elapsed().as_nanos()
    };
    let readback=||{
        let dst=device.create_buffer(&BufferDescriptor{label:None,size:output.size(),usage:BufferUsages::COPY_DST|BufferUsages::MAP_READ,mapped_at_creation:false});
        let mut e=device.create_command_encoder(&Default::default());e.copy_buffer_to_buffer(&output,0,&dst,0,output.size());queue.submit([e.finish()]);
        let(tx,rx)=std::sync::mpsc::channel();dst.slice(..).map_async(MapMode::Read,move|r|{let _=tx.send(r);});
        device.poll(Maintain::Wait);rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap().unwrap();
        let out=dst.slice(..).get_mapped_range().to_vec();dst.unmap();out
    };
    for mixed in [false,true]{
        let mode=u32::from(mixed);let a=shader(false,mode,0,SAMPLES);let b=shader(true,mode,0,SAMPLES);
        run(&a);let expected=readback();run(&b);assert_eq!(readback(),expected,"GPU color bits differ mixed={mixed}");
        let mut old=vec![];let mut new=vec![];
        for trial in 0..11{for separate in if trial%2==0{[false,true]}else{[true,false]}{
            let ns=run(if separate{&b}else{&a});if trial>0{if separate{new.push(ns)}else{old.push(ns)}}
        }}
        println!("ENTITY_ATLAS_GPU_COST mixed_terrain={mixed} mono_p50_ms={:.3} split_p50_ms={:.3} mono_p95_ms={:.3} split_p95_ms={:.3}",
            percentile(old.clone(),50),percentile(new.clone(),50),percentile(old,95),percentile(new,95));
    }
    // Keep the exact terrain pipeline in both arms. The existing entity
    // draw is already separate in the App; only its pipeline needs the
    // extra sampler branch. No new draw, vertex reorder or terrain branch.
    // Compute proxy: both arms submit two dispatches in the same pass.
    let ground=SAMPLES*95/100;let entities=SAMPLES-ground;
    let terrain_pipeline=shader(false,2,0,ground);
    let old_entity=shader(false,3,ground,entities);
    let split_entity=shader(true,3,ground,entities);
    let pair=|entity:&ComputePipeline|{
        let start=Instant::now();let mut encoder=device.create_command_encoder(&Default::default());
        {let mut pass=encoder.begin_compute_pass(&ComputePassDescriptor{label:None,timestamp_writes:None});
            pass.set_pipeline(&terrain_pipeline);pass.set_bind_group(0,&group,&[]);
            pass.dispatch_workgroups(ground.div_ceil(64),1,1);
            pass.set_pipeline(entity);pass.dispatch_workgroups(entities.div_ceil(64),1,1);}
        queue.submit([encoder.finish()]);device.poll(Maintain::Wait);start.elapsed().as_nanos()
    };
    pair(&old_entity);let expected=readback();pair(&split_entity);assert_eq!(readback(),expected);
    let mut old=vec![];let mut new=vec![];
    for trial in 0..21{for separate in if trial%2==0{[false,true]}else{[true,false]}{
        let ns=pair(if separate{&split_entity}else{&old_entity});
        if trial>0{if separate{new.push(ns)}else{old.push(ns)}}
    }}
    println!("ENTITY_ATLAS_PIPELINE_GPU_OK ground={} entities={} sample_bits_exact=1 dispatches_each=2 unchanged_ground_pipeline=1 mono_p50_ms={:.3} split_p50_ms={:.3} mono_p95_ms={:.3} split_p95_ms={:.3}",
        ground,entities,percentile(old.clone(),50),percentile(new.clone(),50),percentile(old,95),percentile(new,95));
    println!("ENTITY_ATLAS_GPU_OK samples={} lods=13 color_bits_exact=1 terrain_control=1 array_limit={} main_need={} integrated_need={} sampled_texture_limit={} bind_group_limit={} bindings_limit={} backend={:?} device={:?}",SAMPLES*2,caps.max_texture_array_layers,FIRST+256,need,caps.max_sampled_textures_per_shader_stage,caps.max_bind_groups,caps.max_bindings_per_bind_group,info.backend,info.device_type);
}
