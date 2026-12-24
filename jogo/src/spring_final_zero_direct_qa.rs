//! QA canonical final: skip only proven zero-contribution cardinal queries.
use crate::{block::{AIR,GLOWSTONE,STONE,WATER},chunk::{Chunk,ChunkPos},math::IVec3,world::{QaFinalDrafts,World}};
use std::{collections::HashMap,time::Instant};
fn drafts(world:&World)->HashMap<ChunkPos,(Vec<u8>,Vec<u8>)>{
    world.chunks().map(|c|(c.pos,crate::light::qa_draft_intrinsic_no_border(c,world.dimension.ambient_sky_light()))).collect()
}
#[test]
fn canonical_final_zero_direct_sky_border_negative_emitters(){
    let pos=ChunkPos{x:0,z:0};let neighbors=[pos.offset(1,0),pos.offset(-1,0),pos.offset(0,1),pos.offset(0,-1)];
    let mut w=World::new(7);w.insert_chunks_batch(std::iter::once(pos).chain(neighbors).map(Chunk::new).collect());
    let d=drafts(&w);let bundle=QaFinalDrafts::new(&d);
    let (a,calls)=w.qa_final_draft_reference::<true>(pos,&d).unwrap();let (b,fast_calls)=w.qa_final_draft_skip_direct::<true>(pos,&bundle).unwrap();
    assert_eq!(a,b);assert!(calls>fast_calls);
    let removed=calls-fast_calls;
    let sources=[IVec3::new(16,230,8),IVec3::new(-1,230,8),IVec3::new(8,230,16),IVec3::new(8,230,-1)];
    let watched=[(15,230,8),(0,230,8),(8,230,15),(8,230,0)];
    let mut negative=0;
    for (index,&source) in sources.iter().enumerate(){
        w.set_block(source,GLOWSTONE);let d=drafts(&w);let bundle=QaFinalDrafts::new(&d);
        let (a,c)=w.qa_final_draft_reference::<true>(pos,&d).unwrap();let (b,k)=w.qa_final_draft_skip_direct::<true>(pos,&bundle).unwrap();
        assert_eq!(a,b);let (x,y,z)=watched[index];assert_eq!(a.1[Chunk::cell_index(x,y,z)],14);assert!(k<c);
        // Absent draft of resident luminous neighbor must fall back to
        // actual live border; candidate must NOT classify it as zero.
        let mut incomplete=d;incomplete.remove(&neighbors[index]);let bundle=QaFinalDrafts::new(&incomplete);
        let (a,_)=w.qa_final_draft_reference::<true>(pos,&incomplete).unwrap();let (b,_)=w.qa_final_draft_skip_direct::<true>(pos,&bundle).unwrap();assert_eq!(a,b);assert_eq!(a.1[Chunk::cell_index(x,y,z)],14);
        negative+=2;w.set_block(source,AIR);
    }
    // Dark perimeter / attenuation and nonzero block: no sky15 shortcut.
    for y in 225..230{for x in 0..16{w.ensure_chunk(pos).set(x,y,0,STONE);}}
    w.ensure_chunk(pos).set(8,230,0,WATER);
    let d=drafts(&w);let bundle=QaFinalDrafts::new(&d);let(a,_)=w.qa_final_draft_reference::<true>(pos,&d).unwrap();let(b,_)=w.qa_final_draft_skip_direct::<true>(pos,&bundle).unwrap();assert_eq!(a,b);
    println!("SPRING_FINAL_ZERO_DIRECT_OK skipped={removed} emitters={negative} dark_water=1 exact=1");
}
fn pct(v:&mut[f64],p:usize)->f64{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]}
#[test]
#[ignore="10 natural pairs, charge zero summaries to candidate"]
fn canonical_final_zero_direct_sky_border_ab(){
    let(mut w,_,_,late,footprint,center)=crate::spring_pilot::qa_issue152_app_inputs();
    let missing:Vec<_>=late.into_iter().filter(|(p,_)|!w.contains_chunk(*p)).map(|(_,c)|c.as_ref().clone()).collect();w.insert_chunks_batch(missing);
    let d=drafts(&w);let mut positions:Vec<_>=d.keys().copied().collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));assert_eq!(positions.len(),169);
    let run=|fast:bool|{
        let t=Instant::now();let out:Vec<_>=if fast{
            let bundle=QaFinalDrafts::new(&d);positions.iter().map(|&p|w.qa_final_draft_skip_direct::<false>(p,&bundle).unwrap().0).collect()
        }else{positions.iter().map(|&p|w.qa_final_draft_reference::<false>(p,&d).unwrap().0).collect()};
        (t.elapsed().as_secs_f64()*1000.,out)
    };
    let (_,a)=run(false);let(_,b)=run(true);assert_eq!(a,b);drop(a);drop(b);
    let mut old=Vec::new();let mut new=Vec::new();let mut bytes=0;
    for rep in 0..10{
        let ((ot,a),(nt,b))=if rep%2==0{let a=run(false);let b=run(true);(a,b)}else{let b=run(true);let a=run(false);(a,b)};
        assert_eq!(a,b);bytes+=a.iter().map(|(s,b)|s.len()+b.len()).sum::<usize>();old.push(ot);new.push(nt);
    }
    let bundle=QaFinalDrafts::new(&d);let mut old_calls=0;let mut new_calls=0;
    for &p in &positions{let(a,c)=w.qa_final_draft_reference::<true>(p,&d).unwrap();let(b,k)=w.qa_final_draft_skip_direct::<true>(p,&bundle).unwrap();assert_eq!(a,b);old_calls+=c;new_calls+=k;}
    assert!(new_calls<old_calls);for (&p,&id) in &footprint{assert_eq!(w.get_block(p),id);}
    let op50=pct(&mut old,50);let op95=pct(&mut old,95);let np50=pct(&mut new,50);let np95=pct(&mut new,95);let gain=1.-np50/op50;
    println!("SPRING_FINAL_ZERO_DIRECT_AB_OK pairs=10 chunks=169 bytes={bytes} old_calls={old_calls} new_calls={new_calls} old_p50_ms={op50:.3} old_p95_ms={op95:.3} new_p50_ms={np50:.3} new_p95_ms={np95:.3} gain_percent={:.2} threshold15={} exact=1",gain*100.,u8::from(gain>=0.15&&np95<=op95));
}
