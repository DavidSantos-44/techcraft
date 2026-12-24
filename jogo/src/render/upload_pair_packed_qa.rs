//! QA only: one mapped GPU buffer per vertex/index PAIR, not per
//! section group. Same GpuVertex::from conversion; no direct POD path.
//! Separate ranges bind to the same buffer; draw order and local index
//! base remain exactly old, no cross-section allocation retention.
use super::*;
use crate::{meshing::{Vertex,mesh_snapshot_sections},chunk::Chunk};
use std::{hint::black_box,time::{Instant,Duration},ops::Range};
struct Pair<'a>{v:&'a[Vertex],i:&'a[u32]}
fn pairs(meshes:&[Mesh])->Vec<Pair<'_>>{
    meshes.iter().flat_map(|m|[Pair{v:&m.vertices,i:&m.indices},Pair{v:&m.transparent_vertices,i:&m.transparent_indices}]).filter(|p|!p.i.is_empty()).collect()
}
fn fixture()->Vec<Mesh>{
    let seed=7;let mut w=World::new(seed);let center=ChunkPos{x:14,z:6};
    let chunks=(8..=20).flat_map(|x|(-4..=8).map(move |z|crate::generation::generate_chunk(seed,ChunkPos{x,z}))).collect();
    w.insert_chunks_batch(chunks);assert_eq!(w.chunk_count(),169);
    let mut all:Vec<_>=w.chunks().map(|c|c.pos).collect();
    all.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
    let mut selected=all.iter().take(25).copied().collect::<Vec<_>>();selected.extend(all.iter().rev().take(4).copied());
    let meshes=selected.into_iter().flat_map(|p|{
        let s=ChunkSnapshot::capture_world(w.chunk(p).unwrap(),&w,Some(seed));mesh_snapshot_sections(&s,&w.registry)
    }).collect::<Vec<_>>();
    assert_eq!(meshes.len(),29*SECTIONS_PER_CHUNK);assert!(meshes.iter().any(|m|!m.transparent_indices.is_empty()));
    meshes
}
fn special_fixture()->Vec<Mesh>{
    use crate::block::{STONE,WATER,GLASS,GLOWSTONE,TORCH,OAK_FENCE,SNOW_LAYER,FLOWER};
    let p=ChunkPos{x:-3,z:-7};let mut w=World::new(7);
    let mut chunks=Vec::new();for pos in [p,p.offset(1,0),p.offset(0,-1)]{
        let mut c=Chunk::new(pos);
        for y in 112..128{for z in 0..16{for x in 0..16{
            let id=if y<122{STONE}else{match (x+y+z)%7{0=>GLASS,1=>WATER,2=>GLOWSTONE,3=>TORCH,_=>STONE}};
            c.set(x,y,z,id);
        }}}
        for (x,y,z,id) in [(0,0,0,STONE),(15,255,15,GLASS),(0,128,15,OAK_FENCE),(15,129,0,SNOW_LAYER),(8,130,8,FLOWER)]{c.set(x,y,z,id);}
        chunks.push(c)
    }
    w.insert_chunks_batch(chunks);
    let (ox,oz)=p.origin();let candle=IVec3::new(ox+11,130,oz+8);let copper=IVec3::new(ox+12,130,oz+8);
    w.set_block(candle,crate::vela_corda::candle_block(3,true));w.set_candle_color(candle,Some(crate::dye_palette::DyeColor::Red));
    w.set_block(copper,crate::cobre::alcapao(false,false,0));crate::cobre::aplicar_item(&mut w,copper,crate::cobre::item(crate::cobre::Familia::Alcapao,2,true));
    let state=crate::cobre::estado(&w,copper).unwrap();assert_eq!(state.stage,2);assert!(state.waxed);
    [p,p.offset(1,0),p.offset(0,-1)].into_iter().flat_map(|pos|{
        let s=ChunkSnapshot::capture_world(w.chunk(pos).unwrap(),&w,Some(7));mesh_snapshot_sections(&s,&w.registry)
    }).collect()
}

fn byte_len(p:&[Pair<'_>])->usize{p.iter().map(|p|p.v.len()*std::mem::size_of::<GpuVertex>()+p.i.len()*4).sum()}
fn expected(p:&[Pair<'_>])->Vec<u8>{
    let mut out=Vec::with_capacity(byte_len(p));
    for row in p{let v:Vec<GpuVertex>=row.v.iter().map(GpuVertex::from).collect();out.extend_from_slice(bytemuck::cast_slice(&v));out.extend_from_slice(bytemuck::cast_slice(row.i));}
    out
}
struct PackedPair{buffer:wgpu::Buffer,v:Range<u64>,i:Range<u64>,count:u32}
fn packed(device:&wgpu::Device,p:&Pair<'_>,readback:bool)->Option<PackedPair>{
    if p.i.is_empty(){return None}
    let verts:Vec<GpuVertex>=p.v.iter().map(GpuVertex::from).collect();
    let vb:&[u8]=bytemuck::cast_slice(&verts);let ib:&[u8]=bytemuck::cast_slice(p.i);
    let v_end=vb.len()as u64;let end=v_end+ib.len()as u64;assert!(v_end>0&&v_end%4==0&&end%4==0);
    let extra=if readback{wgpu::BufferUsages::COPY_SRC}else{wgpu::BufferUsages::empty()};
    let buffer=device.create_buffer(&wgpu::BufferDescriptor{
        label:Some("QA pair vertex+index"),size:end,
        usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::INDEX|extra,mapped_at_creation:true});
    {let mut map=buffer.slice(..).get_mapped_range_mut();map[..vb.len()].copy_from_slice(vb);map[vb.len()..].copy_from_slice(ib);}
    buffer.unmap();
    Some(PackedPair{buffer,v:0..v_end,i:v_end..end,count:p.i.len()as u32})
}
fn old_upload(device:&wgpu::Device,p:&[Pair<'_>],readback:bool)->Vec<BufferPair>{
    p.iter().map(|r|Gfx::upload_pair_device(device,r.v,r.i,readback).unwrap()).collect()
}
fn new_upload(device:&wgpu::Device,p:&[Pair<'_>],readback:bool)->Vec<PackedPair>{
    p.iter().map(|r|packed(device,r,readback).unwrap()).collect()
}
fn mapped_read(device:&wgpu::Device,buf:&wgpu::Buffer)->Vec<u8>{
    let(tx,rx)=std::sync::mpsc::channel();buf.slice(..).map_async(wgpu::MapMode::Read,move|r|{let _=tx.send(r);});
    device.poll(wgpu::Maintain::Wait);rx.recv_timeout(Duration::from_secs(20)).unwrap().unwrap();
    let bytes=buf.slice(..).get_mapped_range().to_vec();buf.unmap();bytes
}
fn read_old(device:&wgpu::Device,queue:&wgpu::Queue,old:&[BufferPair],size:usize)->Vec<u8>{
    let dst=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:size as u64,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
    let mut enc=device.create_command_encoder(&Default::default());let mut at=0;
    for (v,i,_) in old{for buf in [v,i]{enc.copy_buffer_to_buffer(buf,0,&dst,at,buf.size());at+=buf.size();}}
    assert_eq!(at,size as u64);queue.submit([enc.finish()]);mapped_read(device,&dst)
}
fn read_new(device:&wgpu::Device,queue:&wgpu::Queue,new:&[PackedPair],size:usize)->Vec<u8>{
    let dst=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:size as u64,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
    let mut enc=device.create_command_encoder(&Default::default());let mut at=0;
    for pair in new{
        assert_eq!(pair.v.start,0);assert_eq!(pair.v.end,pair.i.start);assert_eq!(pair.i.end,pair.buffer.size());
        assert_eq!(pair.i.end-pair.i.start,4*u64::from(pair.count));assert_eq!(pair.i.start%4,0);
        enc.copy_buffer_to_buffer(&pair.buffer,0,&dst,at,pair.buffer.size());at+=pair.buffer.size();
    }
    assert_eq!(at,size as u64);queue.submit([enc.finish()]);mapped_read(device,&dst)
}
fn exact_uploaded(device:&wgpu::Device,queue:&wgpu::Queue,rows:&[Pair<'_>])->usize{
    let want=expected(rows);let size=want.len();let a=old_upload(device,rows,true);let b=new_upload(device,rows,true);
    assert_eq!(a.len(),b.len());
    for ((vb,ib,n),p) in a.iter().zip(&b){assert_eq!((vb.size(),ib.size(),*n),(p.v.end-p.v.start,p.i.end-p.i.start,p.count));assert_eq!(vb.size()+ib.size(),p.buffer.size());}
    assert!(read_old(device,queue,&a,size)==want);assert!(read_new(device,queue,&b,size)==want);
    size
}
fn render_pixel_exact(device:&wgpu::Device,queue:&wgpu::Queue)->(usize,usize){
    const SIDE:u32=64;
    let make=|x:f32,y:f32,z:f32,color:[f32;4]|Vertex{position:[x,y,z],normal:[0.,0.,1.],color,uv:[x,y],tile:0,light:[1.,0.]};
    let quad=|x0:f32,y0:f32,x1:f32,y1:f32,z:f32,color:[f32;4]|vec![make(x0,y0,z,color),make(x1,y0,z,color),make(x1,y1,z,color),make(x0,y1,z,color)];
    let a=quad(-0.8,-0.8,0.4,0.5,0.6,[1.,0.1,0.2,1.]);
    let b=quad(-0.4,-0.2,0.85,0.85,0.3,[0.1,0.3,1.,0.5]);
    let c=quad(-0.1,-0.5,0.65,0.15,0.2,[0.1,1.,0.1,0.6]);
    let idx=[0u32,1,2,0,2,3];let rows=[Pair{v:&a,i:&idx},Pair{v:&b,i:&idx},Pair{v:&c,i:&idx}];
    let old=old_upload(device,&rows,false);let new=new_upload(device,&rows,false);
    let shader=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:None,source:wgpu::ShaderSource::Wgsl(r#"
struct V { @builtin(position) pos: vec4<f32>, @location(0) color: vec4<f32> }
@vertex fn vs_main(@location(0) pos:vec3<f32>,@location(2) color:vec4<f32>)->V {
  var o:V;o.pos=vec4<f32>(pos,1.0);o.color=color;return o;
}
@fragment fn fs_main(i:V)->@location(0) vec4<f32>{return i.color;}
"#.into())});
    let layout=wgpu::VertexBufferLayout{array_stride:std::mem::size_of::<GpuVertex>()as u64,step_mode:wgpu::VertexStepMode::Vertex,
        attributes:&wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4,3=>Float32x2,4=>Uint32,5=>Float32x2]};
    let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:None,layout:None,
        vertex:wgpu::VertexState{module:&shader,entry_point:"vs_main",compilation_options:Default::default(),buffers:&[layout]},
        fragment:Some(wgpu::FragmentState{module:&shader,entry_point:"fs_main",compilation_options:Default::default(),
            targets:&[Some(wgpu::ColorTargetState{format:wgpu::TextureFormat::Rgba8Unorm,blend:Some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),
        primitive:wgpu::PrimitiveState::default(),depth_stencil:None,multisample:Default::default(),multiview:None,cache:None});
    let draw=|packed:bool|{
        let tex=device.create_texture(&wgpu::TextureDescriptor{label:None,size:wgpu::Extent3d{width:SIDE,height:SIDE,depth_or_array_layers:1},
            mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba8Unorm,
            usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::COPY_SRC,view_formats:&[]});
        let view=tex.create_view(&Default::default());let read=device.create_buffer(&wgpu::BufferDescriptor{label:None,size:u64::from(SIDE*SIDE*4),
            usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let mut enc=device.create_command_encoder(&Default::default());
        {let mut pass=enc.begin_render_pass(&wgpu::RenderPassDescriptor{label:None,color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&view,resolve_target:None,
            ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store:wgpu::StoreOp::Store}})],depth_stencil_attachment:None,timestamp_writes:None,occlusion_query_set:None});
        pass.set_pipeline(&pipeline);
        for i in 0..rows.len(){if packed{
            let p=&new[i];pass.set_vertex_buffer(0,p.buffer.slice(p.v.clone()));pass.set_index_buffer(p.buffer.slice(p.i.clone()),wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..p.count,0,0..1);
        }else{let(v,i,n)=&old[i];pass.set_vertex_buffer(0,v.slice(..));pass.set_index_buffer(i.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..*n,0,0..1);}}}
        enc.copy_texture_to_buffer(wgpu::ImageCopyTexture{texture:&tex,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},
            wgpu::ImageCopyBuffer{buffer:&read,layout:wgpu::ImageDataLayout{offset:0,bytes_per_row:Some(SIDE*4),rows_per_image:Some(SIDE)}},wgpu::Extent3d{width:SIDE,height:SIDE,depth_or_array_layers:1});
        queue.submit([enc.finish()]);mapped_read(device,&read)
    };
    let a=draw(false);let b=draw(true);assert!(a==b,"actual indexed draw pixel mismatch");
    let colors=a.chunks_exact(4).map(|p|[p[0],p[1],p[2],p[3]]).collect::<HashSet<_>>().len();
    assert!(colors>=5);(a.len(),colors)
}
fn replacement_exact(device:&wgpu::Device,queue:&wgpu::Queue,rows:&[Pair<'_>])->usize{
    assert!(rows.len()>=12);let mut selected=rows[..8].iter().map(|r|Pair{v:r.v,i:r.i}).collect::<Vec<_>>();
    let mut old=old_upload(device,&selected,true);let mut new=new_upload(device,&selected,true);
    let keep_old=old[1].0.global_id();let keep_new=new[1].buffer.global_id();
    for (dst,src) in [(0,8),(2,9),(4,10),(6,11)]{
        selected[dst]=Pair{v:rows[src].v,i:rows[src].i};old[dst]=Gfx::upload_pair_device(device,selected[dst].v,selected[dst].i,true).unwrap();
        new[dst]=packed(device,&selected[dst],true).unwrap();
    }
    assert_eq!(old[1].0.global_id(),keep_old);assert_eq!(new[1].buffer.global_id(),keep_new);
    let want=expected(&selected);let bytes=want.len();
    assert_eq!(old.iter().map(|(v,i,_)|v.size()+i.size()).sum::<u64>(),new.iter().map(|p|p.buffer.size()).sum::<u64>());
    assert!(read_old(device,queue,&old,bytes)==want&&read_new(device,queue,&new,bytes)==want);
    bytes
}
fn pct(mut ns:Vec<u128>,p:usize)->f64{ns.sort_unstable();ns[(ns.len()*p).div_ceil(100).saturating_sub(1)]as f64/1e6}
#[test]
#[ignore="QA actual pair buffer create and indexed render pixels"]
fn packed_pair_actual_create_ab(){
    let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{backends:wgpu::util::backend_bits_from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
    let Some(adapter)=pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))else{
        println!("PACKED_PAIR_ADAPTER_UNAVAILABLE platform={}",std::env::consts::OS);panic!("actual GPU adapter required, no promotion");
    };
    let info=adapter.get_info();println!("PACKED_PAIR_ADAPTER backend={:?} type={:?}",info.backend,info.device_type);
    let(device,queue)=pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor{label:Some("QA packed pair"),
        required_features:wgpu::Features::empty(),required_limits:wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),memory_hints:wgpu::MemoryHints::default()},None)).unwrap();
    device.push_error_scope(wgpu::ErrorFilter::Validation);device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    assert!(Gfx::upload_pair_device(&device,&[],&[],true).is_none());assert!(packed(&device,&Pair{v:&[],i:&[]},true).is_none());
    let sm=special_fixture();let special=exact_uploaded(&device,&queue,&pairs(&sm));
    let meshes=fixture();let rows=pairs(&meshes);let bytes=exact_uploaded(&device,&queue,&rows);
    let (pixels,colors)=render_pixel_exact(&device,&queue);let delta=replacement_exact(&device,&queue,&rows);
    assert!(pollster::block_on(device.pop_error_scope()).is_none());assert!(pollster::block_on(device.pop_error_scope()).is_none());
    let run=|packed_path:bool|{
        let t=Instant::now();
        if packed_path{let b=new_upload(&device,&rows,false);let ns=t.elapsed().as_nanos();black_box(&b);drop(b);device.poll(wgpu::Maintain::Wait);ns}
        else{let b=old_upload(&device,&rows,false);let ns=t.elapsed().as_nanos();black_box(&b);drop(b);device.poll(wgpu::Maintain::Wait);ns}
    };
    run(false);run(true);let mut a=Vec::new();let mut b=Vec::new();
    for rep in 0..10{let(x,y)=if rep%2==0{let x=run(false);let y=run(true);(x,y)}else{let y=run(true);let x=run(false);(x,y)};a.push(x);b.push(y);}
    let(ao,ap,bo,bp)=(pct(a.clone(),50),pct(a,95),pct(b.clone(),50),pct(b,95));let gain=100.*(ao-bo)/ao;
    println!("PACKED_PAIR_GPU_AB_OK chunks=29 sections=464 pairs={} allocations_old={} allocations_new={} reps=10 bytes={bytes} special_bytes={special} delta4_bytes={delta} pixel_bytes={pixels} colors={colors} old_p50_ms={ao:.3} old_p95_ms={ap:.3} new_p50_ms={bo:.3} new_p95_ms={bp:.3} gain_percent={gain:.2} threshold15={} readback=1 render=1 order=1 aligned=1 same_live_bytes=1 retained=1 same_conversion=1 cpu_create_only=1",rows.len(),rows.len()*2,rows.len(),usize::from(gain>=15.));
    assert!(gain>=15.,"actual GPU creation gain below 15%, no promotion");
}
