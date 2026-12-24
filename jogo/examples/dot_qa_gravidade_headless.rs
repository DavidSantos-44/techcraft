use std::{hint::black_box,time::Instant};
use jogo_voxel::{block::{GRAVEL,SAND,STONE},falling_blocks::FallingBlocks,math::IVec3,world::World};
fn main(){
    let (mut idle,mut empty)=(World::new(1),FallingBlocks::new());
    let start=Instant::now();
    for _ in 0..10_000 {
        let step=black_box(empty.tick(&mut idle));
        assert!(step.changed.is_empty() && step.drops.is_empty());
    }
    println!("Sem eventos: 10.000 ticks, zero trabalho em voxel; {:.3} ms total (Linux)",start.elapsed().as_secs_f64()*1000.);
    for cols in [1,4,32] {
        let mut w=World::new(1);
        let mut f=FallingBlocks::with_limits(512,256,4);
        for i in 0..cols {
            let (x,z)=(2*(i%8),2*(i/8));
            w.set_block_quiet(IVec3::new(x,80,z),STONE);
            for j in 0..4 {w.set_block_quiet(IVec3::new(x,95+j,z),if j%2==0{SAND}else{GRAVEL});}
            f.notify_edit(&w,IVec3::new(x,94,z));
        }
        let (mut samples,mut edits,mut peak,mut drops)=(Vec::new(),0,0,0);
        for _ in 0..200 {
            let start=Instant::now();
            let step=black_box(f.tick(&mut w));
            samples.push(start.elapsed().as_secs_f64()*1000.);
            peak=peak.max(f.active().len());
            edits+=step.changed.len();
            drops+=step.drops.len()+step.expired_in_void.len();
            if f.active().is_empty() && f.pending()==0{break;}
        }
        for i in 0..cols {for j in 0..4 {
            assert_eq!(w.get_block(IVec3::new(2*(i%8),81+j,2*(i/8))),if j%2==0{SAND}else{GRAVEL});
        }}
        assert_eq!(f.pending(),0);
        assert_eq!((edits,drops),(cols as usize*8,0));
        samples.sort_by(f64::total_cmp);
        let n=samples.len();
        println!("{cols} torres/{} blocos: {n} ticks, pico {peak} ativos, {edits} edições, {drops} perdas; P50 {:.4}/P95 {:.4}/máx {:.4} ms",
            cols*4,samples[(n-1)/2],samples[(n*95).div_ceil(100)-1],samples[n-1]);
    }
}
