//! QA structural ordered face bitsets from immutable snapshot.
use crate::{block::{STONE,GLASS,WATER,LAVA,GLOWSTONE,GRASS,TORCH,OAK_FENCE,SNOW_LAYER,FLOWER,BlockId,fluid_info},chunk::{Chunk,ChunkPos,class_table,classify},world::World,meshing::{ChunkSnapshot,Mesh,Vertex,qa_mesh_snapshot_sections_bitset,qa_validate_dense_face_masks,qa_mesh_snapshot_sections_merge_rows}};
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
fn mesh_bitset_dense_six_slabs_fluid_special_halo(){
    let mut fluids=0;for raw in 0..=u16::MAX{let id=BlockId(raw);if fluid_info(id).is_some(){fluids+=1;assert!(!classify(class_table(),id).opaque);}}assert!(fluids>0);
    let pos=ChunkPos{x:-3,z:-7};let mut w=World::new(7);let mut chunks=Vec::new();
    for p in [pos,pos.offset(1,0),pos.offset(0,-1)]{
        let mut c=Chunk::new(p);for y in 112..128{for z in 0..16{for x in 0..16{
            let k=(x+y+z)%10;
            let b=if y<122{STONE}else{match k{0=>GLASS,1=>WATER,2=>LAVA,3=>GLOWSTONE,4=>GRASS,5=>TORCH,_=>STONE}};
            c.set(x,y,z,b);
        }}}
        // Sparse special/edge controls, including extreme y faces.
        for (x,y,z,b) in [(0,0,0,STONE),(15,255,15,GLASS),(0,128,15,OAK_FENCE),(15,129,0,SNOW_LAYER),(8,130,8,FLOWER),(9,130,8,TORCH)]{c.set(x,y,z,b);}
        chunks.push(c);
    }
    w.insert_chunks_batch(chunks);
    let (ox,oz)=pos.origin();let candle=crate::math::IVec3::new(ox+11,130,oz+8);let copper=crate::math::IVec3::new(ox+12,130,oz+8);
    w.set_block(candle,crate::vela_corda::candle_block(3,true));w.set_candle_color(candle,Some(crate::dye_palette::DyeColor::Red));
    w.set_block(copper,crate::cobre::alcapao(false,false,0));crate::cobre::aplicar_item(&mut w,copper,crate::cobre::item(crate::cobre::Familia::Alcapao,2,true));
    assert_eq!(w.candle_color(candle),Some(crate::dye_palette::DyeColor::Red));
    let state=crate::cobre::estado(&w,copper).unwrap();assert_eq!(state.stage,2);assert!(state.waxed);
    let mut scans=0;let mut candidates=0;let mut build=0;let mut dense=0;let mut bytes=0;let mut checks=0;let mut row_bytes=0;
    for p in [pos,pos.offset(1,0),pos.offset(0,-1)]{
        let snap=ChunkSnapshot::capture_world(w.chunk(p).unwrap(),&w,Some(7));
        for y in [0,112,128,240]{checks+=qa_validate_dense_face_masks(&snap,y);}
        let(a,_)=qa_mesh_snapshot_sections_bitset(&snap,&w.registry,false,true);let(b,(d,m,n,k))=qa_mesh_snapshot_sections_bitset(&snap,&w.registry,true,true);
        bytes+=compare(&a,&b);dense+=d;build+=m;scans+=n;candidates+=k;assert!(a.iter().any(|m|!m.transparent_vertices.is_empty()));
        let (plain,old)=qa_mesh_snapshot_sections_merge_rows(&snap,&w.registry,false,true);
        let (rows,new)=qa_mesh_snapshot_sections_merge_rows(&snap,&w.registry,true,true);
        compare(&plain,&a);row_bytes+=compare(&plain,&rows);
        assert_eq!(old[2..],new[2..]);assert_eq!(new[0],new[2]);assert_eq!(new[1],0);

    }
    assert_eq!(checks,3*4*6*4096);assert!(dense>0&&candidates<scans);assert_eq!(build,dense*5632);
    println!("MESH_MERGE_ROWS_NEGATIVE_OK chunks=3 bytes={row_bytes} halo=1 special=1 transparent=1 order=1 K_off=1 exact=1");
    println!("MESH_BITSET_NEGATIVE_OK fluids={fluids} chunks=3 checked={checks} dense={dense} builds={build} scans={scans} candidates={candidates} bytes={bytes} halo=1 special=1 candle_color=1 copper_state=1 transparent=1 exact=1");
}
fn pct(v:&mut[f64],p:usize)->f64{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]}
#[test]
#[ignore="Actual dense section mesh ordered bitset including build, 29 chunks 10 pairs exact"]
fn mesh_bitset_dense_ordered_natural_ab(){
    let(w,center)=natural_fixture();
    let mut positions:Vec<_>=w.chunks().map(|c|c.pos).collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
    let mut selected=positions.iter().take(25).copied().collect::<Vec<_>>();selected.extend(positions.iter().rev().take(4).copied());assert_eq!(selected.len(),29);
    let snaps:Vec<_>=selected.iter().map(|p|ChunkSnapshot::capture_world(w.chunk(*p).unwrap(),&w,Some(7))).collect();
    let run=|bitset:bool|{let t=Instant::now();let meshes:Vec<_>=snaps.iter().map(|s|qa_mesh_snapshot_sections_bitset(s,&w.registry,bitset,false).0).collect();(t.elapsed().as_secs_f64()*1000.,meshes)};
    let(_,a)=run(false);let(_,b)=run(true);for(x,y)in a.iter().zip(&b){compare(x,y);}drop(a);drop(b);
    let mut baseline=Vec::new();let mut candidate=Vec::new();let mut bytes=0;
    for rep in 0..10{
        let((ot,a),(nt,b))=if rep%2==0{let a=run(false);let b=run(true);(a,b)}else{let b=run(true);let a=run(false);(a,b)};
        for(x,y)in a.iter().zip(&b){bytes+=compare(x,y);}baseline.push(ot);candidate.push(nt);
    }
    let mut dense=0;let mut build=0;let mut scans=0;let mut candidates=0;let mut quads=0;
    for snap in &snaps{let(a,_)=qa_mesh_snapshot_sections_bitset(snap,&w.registry,false,true);let(b,(d,m,n,k))=qa_mesh_snapshot_sections_bitset(snap,&w.registry,true,true);
        compare(&a,&b);dense+=d;build+=m;scans+=n;candidates+=k;quads+=a.iter().map(Mesh::quad_count).sum::<usize>();}
    assert!(dense>0&&candidates<scans);assert_eq!(build,dense*5632);
    let op50=pct(&mut baseline,50);let op95=pct(&mut baseline,95);let np50=pct(&mut candidate,50);let np95=pct(&mut candidate,95);let gain=1.-np50/op50;
    println!("MESH_BITSET_AB_OK pairs=10 chunks=29 sections=464 dense={dense} builds={build} scans={scans} candidates={candidates} masks_bytes={} quads={quads} bytes={bytes} old_p50_ms={op50:.3} old_p95_ms={op95:.3} new_p50_ms={np50:.3} new_p95_ms={np95:.3} gain_percent={:.2} threshold15={} exact=1",3*18*16*2*2,gain*100.,u8::from(gain>=0.15&&np95<=op95));
}

pub(crate) fn natural_fixture()->(World,ChunkPos){
    let seed=7;let mut w=World::new(seed);
    // Same 169 coordinates used by seed7 S39; G29 native generator,
    // no spring provider, no save, no personal world.
    let chunks=(8..=20).flat_map(|x|(-4..=8).map(move |z|crate::generation::generate_chunk(seed,ChunkPos{x,z}))).collect();
    w.insert_chunks_batch(chunks);assert_eq!(w.chunk_count(),169);(w,ChunkPos{x:14,z:6})
}


#[test]
#[ignore="Real section greedy final-mask occupancy CPU gate; not K, actual meshes exact"]
fn mesh_merge_rows_natural_ab(){
    let(w,center)=natural_fixture();
    let mut positions:Vec<_>=w.chunks().map(|c|c.pos).collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
    let mut selected=positions.iter().take(25).copied().collect::<Vec<_>>();selected.extend(positions.iter().rev().take(4).copied());assert_eq!(selected.len(),29);
    let snaps:Vec<_>=selected.iter().map(|p|ChunkSnapshot::capture_world(w.chunk(*p).unwrap(),&w,Some(7))).collect();
    let run=|rows:bool|{let t=Instant::now();let meshes:Vec<_>=snaps.iter().map(|s|qa_mesh_snapshot_sections_merge_rows(s,&w.registry,rows,false).0).collect();(t.elapsed().as_secs_f64()*1000.,meshes)};
    let(_,a)=run(false);let(_,b)=run(true);for(x,y)in a.iter().zip(&b){compare(x,y);}drop(a);drop(b);
    let mut baseline=Vec::new();let mut candidate=Vec::new();let mut bytes=0;
    for rep in 0..10{
        let((ot,a),(nt,b))=if rep%2==0{let a=run(false);let b=run(true);(a,b)}else{let b=run(true);let a=run(false);(a,b)};
        for(x,y)in a.iter().zip(&b){bytes+=compare(x,y);}baseline.push(ot);candidate.push(nt);
    }
    let(mut old,mut new)=([0usize;4],[0usize;4]);let mut quads=0;
    for snap in &snaps{
        let(a,os)=qa_mesh_snapshot_sections_merge_rows(snap,&w.registry,false,true);
        let(b,ns)=qa_mesh_snapshot_sections_merge_rows(snap,&w.registry,true,true);
        compare(&a,&b);for i in 0..4{old[i]+=os[i];new[i]+=ns[i];}
        quads+=a.iter().map(Mesh::quad_count).sum::<usize>();
    }
    assert_eq!(old[2..],new[2..]);assert_eq!(new[0],new[2]);assert_eq!(new[1],0);assert!(old[1]>0&&old[3]>0);
    println!("MESH_MERGE_ROWS_PROFILE chunks=29 sections=464 outer_old={} outer_new={} empty_visits_old={} empty_visits_new={} rectangles={} cleared_cells={} row_scratch_bytes=32 quads={quads} order=1 exact=1",old[0],new[0],old[1],new[1],old[2],old[3]);
    let op50=pct(&mut baseline,50);let op95=pct(&mut baseline,95);let np50=pct(&mut candidate,50);let np95=pct(&mut candidate,95);let gain=1.-np50/op50;
    let pass=gain>=0.15&&np95<=op95;
    println!("MESH_MERGE_ROWS_AB pairs=10 chunks=29 sections=464 bytes={bytes} quads={quads} old_p50_ms={op50:.3} old_p95_ms={op95:.3} new_p50_ms={np50:.3} new_p95_ms={np95:.3} gain_percent={:.2} threshold15={} K_off=1 exact=1",gain*100.,u8::from(pass));
    assert!(pass,"fixed mesh 15% and P95 veto");
}
