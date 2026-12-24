//! QA exact intrinsic seed-border elimination, independent of worker.
use crate::{chunk::{Chunk,ChunkPos,CHUNK_SIZE,WORLD_HEIGHT},world::World,dimension::Dimension,light::{draft_chunk_light,qa_draft_intrinsic_no_border},block::{AIR,STONE,WATER,LAVA,GLOWSTONE,GLASS},math::IVec3};
use std::{cell::Cell,time::Instant};

#[test]
fn intrinsic_seed_border_zero_contributions_synthetic(){
    let mut count=0;let mut calls=0;
    for dimension in [Dimension::Overworld,Dimension::Infernal,Dimension::Final]{
        let mut w=World::new(7);w.dimension=dimension;
        let origin=ChunkPos{x:0,z:0};let mut chunks=Vec::new();
        for case in 0..5{
            let p=origin.offset(case,0);let mut c=Chunk::new(p);
            if case==1{for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{c.set(x,y,z,STONE);}}}}
            if case>=2{for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
                let b=if case==2{
                    if y<110{STONE}else if y<127{WATER}else{AIR}
                }else if case==3{
                    if (x+y+z)%13==0{GLOWSTONE}else if (x+y+z)%5==0{GLASS}else if y<120{STONE}else{AIR}
                }else{
                    if (x+y+z)%11==0{LAVA}else if (x+y+z)%7==0{WATER}else if y<85{STONE}else{AIR}
                };
                if b!=AIR{c.set(x,y,z,b);}
            }}}}
            chunks.push(c);
        }
        w.insert_chunks_batch(chunks);
        for case in 0..5{
            let p=origin.offset(case,0);let c=w.chunk(p).unwrap();let ambient=dimension.ambient_sky_light();let n=Cell::new(0usize);
            let constant=draft_chunk_light(c,|p:IVec3|{
                n.set(n.get()+1);(AIR,if (0..WORLD_HEIGHT).contains(&p.y){ambient.unwrap_or(0)}else{0},0)
            },ambient);
            let old=w.qa_intrinsic_light(p).unwrap();
            let candidate=qa_draft_intrinsic_no_border(c,ambient);
            assert_eq!(old,constant);assert_eq!(old,candidate);
            if case==1{assert_eq!(n.get(),0);}else{assert!(n.get()>0);}
            count+=1;calls+=n.get();
        }
    }
    assert_eq!(count,15);assert!(calls>0);
    println!("SPRING_INTRINSIC_BORDER_ZERO_OK cases=15 dims=3 calls_removed={calls} exact=1 no_border_called=1");
}
fn pct(v:&mut [f64],p:usize)->f64{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]}
#[test]
#[ignore="10 paired real cohorts 169, exact intrinsic channels"]
fn intrinsic_seed_border_no_calls_natural_ab(){
    let (mut w,_,_,late,footprint,center)=crate::spring_pilot::qa_issue152_app_inputs();
    let missing:Vec<_>=late.into_iter().filter(|(p,_)|!w.contains_chunk(*p)).map(|(_,c)|c.as_ref().clone()).collect();w.insert_chunks_batch(missing);
    let mut positions:Vec<_>=w.chunks().map(|c|c.pos).collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));assert_eq!(positions.len(),169);
    let ambient=w.dimension.ambient_sky_light();
    let run=|candidate:bool|{
        let t=Instant::now();let out:Vec<_>=positions.iter().map(|&p|if candidate{qa_draft_intrinsic_no_border(w.chunk(p).unwrap(),ambient)}else{w.qa_intrinsic_light(p).unwrap()}).collect();
        (t.elapsed().as_secs_f64()*1000.,out)
    };
    // Warm, no result selection, alternate measured order.
    let (_,a)=run(false);let (_,b)=run(true);assert_eq!(a,b);drop(a);drop(b);
    let mut old=Vec::new();let mut candidate=Vec::new();let mut bytes=0;
    for i in 0..10{
        let ((ot,a),(ct,b))=if i%2==0{let l=run(false);let r=run(true);(l,r)}else{let r=run(true);let l=run(false);(l,r)};
        assert_eq!(a,b);bytes+=a.iter().map(|(s,b)|s.len()+b.len()).sum::<usize>();old.push(ot);candidate.push(ct);
    }
    for (&p,&id) in &footprint{assert_eq!(w.get_block(p),id);}
    let op50=pct(&mut old,50);let op95=pct(&mut old,95);let cp50=pct(&mut candidate,50);let cp95=pct(&mut candidate,95);let gain=1.-cp50/op50;
    println!("SPRING_INTRINSIC_BORDER_AB_OK pairs=10 chunks=169 writes={} bytes={bytes} old_p50_ms={op50:.3} old_p95_ms={op95:.3} new_p50_ms={cp50:.3} new_p95_ms={cp95:.3} gain_percent={:.2} exact=1 threshold15={}",footprint.len(),gain*100.,u8::from(gain>=0.15&&cp95<=op95));
}
