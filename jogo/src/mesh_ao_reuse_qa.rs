//! QA actual section mesh AO side reuse; no visual geometry change.
use crate::{block::{STONE,GLASS,WATER,GLOWSTONE,GRASS},chunk::{Chunk,ChunkPos},world::World,meshing::{ChunkSnapshot,Mesh,Vertex,qa_mesh_snapshot_sections_ao}};
use std::time::Instant;
fn vertex_bits(a:&Vertex,b:&Vertex)->bool{
    a.position.map(f32::to_bits)==b.position.map(f32::to_bits)&&a.normal.map(f32::to_bits)==b.normal.map(f32::to_bits)&&a.color.map(f32::to_bits)==b.color.map(f32::to_bits)&&a.uv.map(f32::to_bits)==b.uv.map(f32::to_bits)&&a.tile==b.tile&&a.light.map(f32::to_bits)==b.light.map(f32::to_bits)
}
fn exact(a:&Mesh,b:&Mesh)->bool{
    a.indices==b.indices&&a.transparent_indices==b.transparent_indices&&a.vertices.len()==b.vertices.len()&&a.transparent_vertices.len()==b.transparent_vertices.len()
    &&a.vertices.iter().zip(&b.vertices).all(|(a,b)|vertex_bits(a,b))&&a.transparent_vertices.iter().zip(&b.transparent_vertices).all(|(a,b)|vertex_bits(a,b))
}
fn compare(a:&[Mesh],b:&[Mesh])->usize{
    assert_eq!(a.len(),b.len());let mut bytes=0;
    for (x,y) in a.iter().zip(b){assert!(exact(x,y),"mesh bitwise diff");
        bytes+=(x.vertices.len()+x.transparent_vertices.len())*std::mem::size_of::<Vertex>()+(x.indices.len()+x.transparent_indices.len())*4;
    }bytes
}
#[test]
fn mesh_ao_side_reuse_synthetic_edges_transparent(){
    let pos=ChunkPos{x:-3,z:-7};let mut w=World::new(7);let mut chunks=Vec::new();
    for p in [pos,pos.offset(1,0),pos.offset(0,-1)]{
        let mut c=Chunk::new(p);for y in 110..116{for z in 0..16{for x in 0..16{
            if (x+y+z)%3==0||x==0||x==15||z==0||z==15{
                let b=match (x+y+z)%5{0=>STONE,1=>GLASS,2=>WATER,3=>GLOWSTONE,_=>GRASS};c.set(x,y,z,b);
            }
        }}}chunks.push(c);
    }
    w.insert_chunks_batch(chunks);let mut old_calls=0;let mut new_calls=0;let mut bytes=0;
    for p in [pos,pos.offset(1,0),pos.offset(0,-1)]{
        let snap=ChunkSnapshot::capture_world(w.chunk(p).unwrap(),&w,Some(7));
        let(a,c)=qa_mesh_snapshot_sections_ao(&snap,&w.registry,false,true);let(b,k)=qa_mesh_snapshot_sections_ao(&snap,&w.registry,true,true);
        bytes+=compare(&a,&b);old_calls+=c;new_calls+=k;
        assert!(a.iter().any(|m|!m.transparent_vertices.is_empty()));
    }
    assert!(old_calls>0&&new_calls*3<=old_calls*2);
    println!("MESH_AO_REUSE_NEGATIVE_OK chunks=3 missing_halo=1 transparent=1 bytes={bytes} old_calls={old_calls} new_calls={new_calls} exact=1");
}
fn pct(v:&mut[f64],p:usize)->f64{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]}
#[test]
#[ignore="Real section snapshots natural, actual CPU A/B exact vertices/order"]
fn mesh_ao_side_reuse_natural_ab(){
    let(mut w,_,_,late,_,center)=crate::spring_pilot::qa_issue152_app_inputs();
    let missing:Vec<_>=late.into_iter().filter(|(p,_)|!w.contains_chunk(*p)).map(|(_,c)|c.as_ref().clone()).collect();w.insert_chunks_batch(missing);
    let mut positions:Vec<_>=w.chunks().map(|c|c.pos).collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
    let mut selected=positions.iter().take(25).copied().collect::<Vec<_>>();selected.extend(positions.iter().rev().take(4).copied());assert_eq!(selected.len(),29);
    let snaps:Vec<_>=selected.iter().map(|p|ChunkSnapshot::capture_world(w.chunk(*p).unwrap(),&w,Some(7))).collect();
    let run=|reuse:bool|{let t=Instant::now();let meshes:Vec<_>=snaps.iter().map(|s|qa_mesh_snapshot_sections_ao(s,&w.registry,reuse,false).0).collect();(t.elapsed().as_secs_f64()*1000.,meshes)};
    let(_,a)=run(false);let(_,b)=run(true);for (x,y) in a.iter().zip(&b){compare(x,y);}drop(a);drop(b);
    let mut baseline=Vec::new();let mut candidate=Vec::new();let mut bytes=0;
    for rep in 0..10{
        let((ot,a),(nt,b))=if rep%2==0{let a=run(false);let b=run(true);(a,b)}else{let b=run(true);let a=run(false);(a,b)};
        for (x,y) in a.iter().zip(&b){bytes+=compare(x,y);}baseline.push(ot);candidate.push(nt);
    }
    let mut old_calls=0;let mut new_calls=0;let mut quads=0;
    for snap in &snaps{let(a,c)=qa_mesh_snapshot_sections_ao(snap,&w.registry,false,true);let(b,k)=qa_mesh_snapshot_sections_ao(snap,&w.registry,true,true);compare(&a,&b);old_calls+=c;new_calls+=k;quads+=a.iter().map(Mesh::quad_count).sum::<usize>();}
    assert!(old_calls>0&&new_calls*3<=old_calls*2);
    let op50=pct(&mut baseline,50);let op95=pct(&mut baseline,95);let np50=pct(&mut candidate,50);let np95=pct(&mut candidate,95);let gain=1.-np50/op50;
    println!("MESH_AO_REUSE_AB_OK pairs=10 chunks=29 sections=464 quads={quads} bytes={bytes} old_calls={old_calls} new_calls={new_calls} old_p50_ms={op50:.3} old_p95_ms={op95:.3} new_p50_ms={np50:.3} new_p95_ms={np95:.3} gain_percent={:.2} threshold15={} exact=1",gain*100.,u8::from(gain>=0.15&&np95<=op95));
}
