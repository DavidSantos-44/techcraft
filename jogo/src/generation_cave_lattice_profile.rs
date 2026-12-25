//! Diagnostic only: wall CPU time of the exact existing CaveFields::new
//! call in the real generator. No noise or world generation changes.
use super::*;
use std::{cell::Cell,collections::HashSet,hint::black_box,time::Instant};
thread_local!{
    static PROFILE:Cell<Option<(usize,u128)>>=const{Cell::new(None)};
}
pub(super) fn timed_fields(seed:u64,origin:(i32,i32))->CaveFields{
    if !PROFILE.with(|s|s.get().is_some()){return CaveFields::new(seed,origin);}
    let began=Instant::now();
    let fields=CaveFields::new(seed,origin);
    let elapsed=began.elapsed().as_nanos();
    PROFILE.with(|s|{let(n,ns)=s.get().expect("enabled");s.set(Some((n+1,ns+elapsed)));});
    fields
}
fn run(seed:u64,points:&[(i32,i32)],profile:bool)->(Vec<Chunk>,f64,f64){
    PROFILE.with(|s|s.set(profile.then_some((0,0))));
    let began=Instant::now();
    let chunks=points.iter().map(|&(x,z)|black_box(generate_chunk(black_box(seed),black_box(ChunkPos::new(x,z))))).collect::<Vec<_>>();
    let elapsed=began.elapsed().as_secs_f64()*1000.;
    let stage=PROFILE.with(|s|s.replace(None));
    if profile{assert_eq!(stage.unwrap().0,points.len());}
    (chunks,elapsed,stage.map_or(0.,|(_,ns)|ns as f64*1e-6))
}
fn exact(a:&[Chunk],b:&[Chunk])->usize{
    assert_eq!(a.len(),b.len());let mut voxels=0;
    for(a,b)in a.iter().zip(b){
        assert_eq!(a.pos,b.pos);assert_eq!(a.blocks(),b.blocks());
        assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
        assert_eq!(a.section_summaries(),b.section_summaries());assert_eq!((a.dirty,a.edited),(b.dirty,b.edited));
        for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
            assert_eq!(a.river_surface_current(x,y,z),b.river_surface_current(x,y,z));
            assert_eq!(a.generated_aquifer_border(x,y,z),b.generated_aquifer_border(x,y,z));voxels+=1;
        }}}
    }
    voxels
}
fn quantile(v:&mut[f64],p:f64)->f64{v.sort_by(f64::total_cmp);v[((v.len()-1)as f64*p).ceil()as usize]}
fn corner_occurrences(points:&[(i32,i32)])->(usize,usize){
    let(mut calls,mut unique)=(0usize,0usize);
    for &(x,z) in points{
        let origin=ChunkPos::new(x,z).origin();
        // Same seven scale expressions as CaveFields::new. Seeds are
        // distinct, so dedupe strictly within one field, never across seeds.
        for scale in [1.0f32/30.0,1.0/30.0,1.0/17.0,1.0/17.0,1.0/46.0,1.0/13.0,1.0/11.0]{
            let mut corners=HashSet::new();
            for gy in 0..GRID_Y{for gz in 0..GRID_XZ{for gx in 0..GRID_XZ{
                let wx=origin.0+gx as i32*STEP;let wy=gy as i32*STEP;let wz=origin.1+gz as i32*STEP;
                let (xi,yi,zi)=((wx as f32*scale).floor()as i32,(wy as f32*scale).floor()as i32,(wz as f32*scale).floor()as i32);
                for dx in [0,1]{for dy in [0,1]{for dz in [0,1]{corners.insert((xi+dx,yi+dy,zi+dz));calls+=1;}}}
            }}}
            unique+=corners.len();
        }
    }
    (calls,unique)
}
#[test]
#[ignore="Actual generator stage profile; no optimization or GPU"]
fn cave_lattice_construction_profile(){
    let mut veto=false;
    for(label,seed,points)in[
      ("forest",7,[(-20,-25),(-15,-25),(-10,-25),(-20,-30),(-20,-35),(-15,-35),(-10,-35),(-15,-40)]),
      ("other",7,[(-5,0),(-5,5),(-10,10),(-5,10),(0,10),(10,-15),(15,-15),(15,-10)]),
      ("wet-river",0,[(-28,-17),(-27,-17),(-28,-18),(-27,-18),(0,0),(1,0),(0,1),(1,1)])
    ]{
        let (calls,unique)=corner_occurrences(&points);assert!(unique<calls);
        let(a,_,_)=run(seed,&points,false);let(b,_,_)=run(seed,&points,true);exact(&a,&b);drop(a);drop(b);
        let(mut old,mut inst,mut stage,mut shares)=(Vec::new(),Vec::new(),Vec::new(),Vec::new());let mut voxels=0;
        for i in 0..24{
            let((a,x,_),(b,y,s))=if i%2==0{let a=run(seed,&points,false);let b=run(seed,&points,true);(a,b)}
                else{let b=run(seed,&points,true);let a=run(seed,&points,false);(a,b)};
            assert!(s>0.&&s<=y);voxels+=exact(&a,&b);old.push(x);inst.push(y);stage.push(s);shares.push(100.*s/y);
        }
        let a50=quantile(&mut old,0.5);let b50=quantile(&mut inst,0.5);let s50=quantile(&mut stage,0.5);
        let share50=quantile(&mut shares,0.5);let overhead=100.*(b50-a50)/a50;
        let pass=share50>=15.&&overhead<=5.;veto|=!pass;
        println!("LATTICE_CONSTRUCTION_PROFILE scene={label} pairs=24 chunks=8 voxels={voxels} full_p50_ms={a50:.5} profiled_p50_ms={b50:.5} construction_p50_ms={s50:.5} share_p50_percent={share50:.2} overhead_percent={overhead:.2} corner_calls={calls} unique_per_field={unique} pass={} exact=1",u8::from(pass));
    }
    println!("LATTICE_CONSTRUCTION_GATE veto={}",u8::from(veto));
    assert!(!veto,"predeclared material-stage or profiling-overhead veto");
}
