//! QA-only direct borrowed vertex bytes. No runtime path or geometry
//! change; both upload functions create the identical GPU buffer usage.
use super::*;
use crate::{meshing::{Vertex,mesh_snapshot_sections},chunk::Chunk};
use std::{hint::black_box,time::{Instant,Duration}};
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
fn special_cpu_exact()->usize{
    let m=special_fixture();let p=pairs(&m);let bytes=byte_len(&p);let mut a=vec![0;bytes];let mut b=vec![0;bytes];
    cpu_copy(&p,false,&mut a,false);cpu_copy(&p,true,&mut b,false);assert!(a==b);bytes
}
fn layout_exact(){
    use std::mem::{size_of,align_of,offset_of};
    assert_eq!((size_of::<Vertex>(),align_of::<Vertex>()),(size_of::<GpuVertex>(),align_of::<GpuVertex>()));
    assert_eq!(size_of::<Vertex>(),60);
    macro_rules! field{($f:ident)=>{assert_eq!(offset_of!(Vertex,$f),offset_of!(GpuVertex,$f));}}
    field!(position);field!(normal);field!(color);field!(uv);field!(tile);field!(light);
    let v=Vertex{position:[f32::from_bits(0x7fc01234),-0.0,f32::INFINITY],normal:[f32::NEG_INFINITY,1.0,f32::from_bits(1)],
        color:[0.,1.,-1.,f32::from_bits(0x7fa12345)],uv:[-0.,f32::MAX],tile:u32::MAX,light:[f32::MIN,-0.]};
    let old=GpuVertex::from(&v);assert_eq!(bytemuck::bytes_of(&v),bytemuck::bytes_of(&old));
}
fn byte_len(p:&[Pair<'_>])->usize{p.iter().map(|p|p.v.len()*60+p.i.len()*4).sum()}
fn cpu_copy(p:&[Pair<'_>],direct:bool,out:&mut[u8],profile:bool)->(u128,u128){
    let mut at=0;let mut pack_ns=0;let t=Instant::now();
    for row in p{
        let conversion=profile.then(Instant::now);
        // Exactly previous upload_pair_device allocation and conversion.
        let old=if direct{None}else{Some(row.v.iter().map(GpuVertex::from).collect::<Vec<_>>())};
        let bytes=if let Some(old)=old.as_ref(){bytemuck::cast_slice(old)}else{bytemuck::cast_slice(row.v)};
        if let Some(t)=conversion{pack_ns+=t.elapsed().as_nanos();}
        out[at..at+bytes.len()].copy_from_slice(bytes);at+=bytes.len();
        let ib=bytemuck::cast_slice(row.i);out[at..at+ib.len()].copy_from_slice(ib);at+=ib.len();
        black_box(&out[..at]);
    }
    assert_eq!(at,out.len());(t.elapsed().as_nanos(),pack_ns)
}
fn pct(mut ns:Vec<u128>,p:usize)->f64{ns.sort_unstable();ns[(ns.len()*p).div_ceil(100).saturating_sub(1)]as f64/1e6}
fn direct_gpu(device:&wgpu::Device,p:&Pair<'_>,readback:bool)->Option<BufferPair>{
    if p.i.is_empty(){return None}
    let extra=if readback{wgpu::BufferUsages::COPY_SRC}else{wgpu::BufferUsages::empty()};
    let v=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("chunk-vertices"),contents:bytemuck::cast_slice(p.v),usage:wgpu::BufferUsages::VERTEX|extra});
    let i=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("chunk-indices"),contents:bytemuck::cast_slice(p.i),usage:wgpu::BufferUsages::INDEX|extra});
    Some((v,i,p.i.len()as u32))
}
fn gpu_upload(device:&wgpu::Device,p:&[Pair<'_>],direct:bool,readback:bool)->Vec<BufferPair>{
    p.iter().map(|row|if direct{direct_gpu(device,row,readback).unwrap()}else{Gfx::upload_pair_device(device,row.v,row.i,readback).unwrap()}).collect()
}
fn readback(device:&wgpu::Device,queue:&wgpu::Queue,b:&[BufferPair],expected:usize)->Vec<u8>{
    let dst=device.create_buffer(&wgpu::BufferDescriptor{label:Some("QA complete upload byte witness"),size:expected as u64,
        usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
    let mut enc=device.create_command_encoder(&Default::default());let mut at=0;
    for (v,i,_) in b{for buf in [v,i]{enc.copy_buffer_to_buffer(buf,0,&dst,at,buf.size());at+=buf.size();}}
    assert_eq!(at,expected as u64);queue.submit([enc.finish()]);
    let(tx,rx)=std::sync::mpsc::channel();dst.slice(..).map_async(wgpu::MapMode::Read,move |r|{let _=tx.send(r);});
    device.poll(wgpu::Maintain::Wait);rx.recv_timeout(Duration::from_secs(20)).unwrap().unwrap();
    let data=dst.slice(..).get_mapped_range().to_vec();dst.unmap();data
}
#[test]
#[ignore="QA actual native upload packing CPU A/B 10 pairs"]
fn upload_direct_native_cpu_ab(){
    layout_exact();let special=special_cpu_exact();
    let meshes=fixture();let rows=pairs(&meshes);let size=byte_len(&rows);
    let quads:usize=meshes.iter().map(|m|m.quad_count()).sum();assert!(size>20_000_000&&quads>100_000);
    let mut old=vec![0;size];let mut new=vec![0;size];
    let(_,pack)=cpu_copy(&rows,false,&mut old,true);cpu_copy(&rows,true,&mut new,true);assert!(old==new,"CPU upload bytes differ");
    // Include transparent/special and dense native, same index order.
    let mut a=Vec::new();let mut b=Vec::new();
    for rep in 0..10{
        let (x,y)=if rep%2==0{let x=cpu_copy(&rows,false,&mut old,false);let y=cpu_copy(&rows,true,&mut new,false);(x,y)}
            else{let y=cpu_copy(&rows,true,&mut new,false);let x=cpu_copy(&rows,false,&mut old,false);(x,y)};
        assert_eq!(old,new);a.push(x.0);b.push(y.0);
    }
    let (o50,o95,n50,n95)=(pct(a.clone(),50),pct(a,95),pct(b.clone(),50),pct(b,95));let gain=100.*(o50-n50)/o50;
    println!("UPLOAD_DIRECT_CPU_AB_OK chunks=29 sections=464 pairs={} reps=10 quads={quads} bytes={size} pack_profile_ms={:.3} old_p50_ms={o50:.3} old_p95_ms={o95:.3} new_p50_ms={n50:.3} new_p95_ms={n95:.3} gain_percent={gain:.2} threshold15={} exact=1 repr_c=1 nan_bits=1 transparent=1 special_bytes={special} copper=1 candle=1 cpu_proxy=1",rows.len(),pack as f64/1e6,usize::from(gain>=15.));
    assert!(gain>=15.,"CPU stage below predeclared threshold");
}
#[test]
#[ignore="QA actual offscreen WGPU upload/create and GPU byte readback"]
fn upload_direct_actual_gpu_ab(){
    layout_exact();
    let instance=wgpu::Instance::new(wgpu::InstanceDescriptor{
        backends:wgpu::util::backend_bits_from_env().unwrap_or(wgpu::Backends::PRIMARY),..Default::default()});
    let Some(adapter)=pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))else{
        if cfg!(target_os="windows"){println!("UPLOAD_DIRECT_GPU_ADAPTER_UNAVAILABLE windows=1");return}
        panic!("mandatory Linux offscreen adapter missing");
    };
    let info=adapter.get_info();
    println!("UPLOAD_DIRECT_GPU_ADAPTER backend={:?} type={:?}",info.backend,info.device_type);
    let (device,queue)=pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor{
        label:Some("QA upload direct"),required_features:wgpu::Features::empty(),
        required_limits:wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),memory_hints:wgpu::MemoryHints::default()},None)).unwrap();
    assert!(Gfx::upload_pair_device(&device,&[],&[],true).is_none());
    assert!(direct_gpu(&device,&Pair{v:&[],i:&[]},true).is_none());
    let sm=special_fixture();let sp=pairs(&sm);let sb=byte_len(&sp);let mut expected_special=vec![0;sb];cpu_copy(&sp,false,&mut expected_special,false);
    let so=gpu_upload(&device,&sp,false,true);let sn=gpu_upload(&device,&sp,true,true);
    assert!(readback(&device,&queue,&so,sb)==expected_special&&readback(&device,&queue,&sn,sb)==expected_special);
    drop(so);drop(sn);device.poll(wgpu::Maintain::Wait);
    let meshes=fixture();let rows=pairs(&meshes);let size=byte_len(&rows);
    let mut expected=vec![0;size];cpu_copy(&rows,false,&mut expected,false);
    device.push_error_scope(wgpu::ErrorFilter::Validation);device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let old=gpu_upload(&device,&rows,false,true);let new=gpu_upload(&device,&rows,true,true);
    assert_eq!(old.len(),new.len());
    for (a,b) in old.iter().zip(&new){assert_eq!((a.0.size(),a.1.size(),a.2),(b.0.size(),b.1.size(),b.2));}
    assert!(readback(&device,&queue,&old,size)==expected,"baseline GPU bytes differ");assert!(readback(&device,&queue,&new,size)==expected,"direct GPU bytes differ");
    drop(old);drop(new);device.poll(wgpu::Maintain::Wait);
    assert!(pollster::block_on(device.pop_error_scope()).is_none());assert!(pollster::block_on(device.pop_error_scope()).is_none());
    let run=|direct|{
        let t=Instant::now();let buffers=gpu_upload(&device,&rows,direct,false);let elapsed=t.elapsed().as_nanos();black_box(&buffers);
        drop(buffers);device.poll(wgpu::Maintain::Wait);elapsed
    };
    run(false);run(true);let mut a=Vec::new();let mut b=Vec::new();
    for rep in 0..10{let (x,y)=if rep%2==0{let x=run(false);let y=run(true);(x,y)}else{let y=run(true);let x=run(false);(x,y)};a.push(x);b.push(y);}
    let (o50,o95,n50,n95)=(pct(a.clone(),50),pct(a,95),pct(b.clone(),50),pct(b,95));let gain=100.*(o50-n50)/o50;
    println!("UPLOAD_DIRECT_GPU_AB_OK chunks=29 sections=464 rows={} reps=10 bytes={size} old_p50_ms={o50:.3} old_p95_ms={o95:.3} new_p50_ms={n50:.3} new_p95_ms={n95:.3} gain_percent={gain:.2} threshold15={} readback=1 order=1 indices=1 usage=1 quality=1 special_bytes={sb} empty=1 cpu_create_only=1",rows.len(),usize::from(gain>=15.));
    assert!(gain>=15.,"actual wgpu create stage below predeclared threshold");
}
