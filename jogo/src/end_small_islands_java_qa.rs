//! Native small End island placement, separate from the base density
//! graph and city structure start geometry. All writes are End Stone,
//! so stamps from neighboring sources commute and lazy clips are exact.
use crate::{chunk::ChunkPos,dimension::WORLD_LIMIT,math::IVec3,end_decoration_random_qa::{DecorationRandom,zoom_seed,zoom_quart},
    end_island_java_qa::EndBiome};

fn valid_chunk(at:ChunkPos)->bool{
    let max=WORLD_LIMIT/16;(-max..=max).contains(&at.x)&&(-max..=max).contains(&at.z)
}
#[derive(Default)]
struct Origin{probes:Vec<(IVec3,bool)>,cells:Vec<IVec3>}
fn island(center:IVec3,rng:&mut DecorationRandom,out:&mut Vec<IVec3>){
    let mut radius=4.0+rng.bounded(3).unwrap()as f32;let mut y=0;
    while radius>0.5{
        let lo=(-radius).floor()as i32;let hi=radius.ceil()as i32;
        for x in lo..=hi{for z in lo..=hi{
            if (x*x+z*z)as f32<=(radius+1.)*(radius+1.){out.push(center+IVec3::new(x,y,z));}
        }}
        radius-=0.5+rng.bounded(2).unwrap()as f32;y-=1;
    }
}
fn origin(base:u64,zoom:u64,at:ChunkPos,mut biome:impl FnMut(IVec3)->Option<EndBiome>)->Option<Origin>{
    if !valid_chunk(at){return None;}
    let (ox,oz)=at.origin();let (_,mut rng)=DecorationRandom::feature(base,ox,oz,0,0);
    let mut out=Origin::default();
    if rng.next_float()>=1.0f32/14.0f32{return Some(out);}
    let count=if rng.bounded(4)?<3{1}else{2};
    for _ in 0..count{
        let p=IVec3::new(ox+rng.bounded(16)? as i32,0,oz+rng.bounded(16)? as i32);
        let p=p+IVec3::new(0,55+rng.bounded(16)? as i32,0);
        let b=biome(zoom_quart(zoom,p)?)?==EndBiome::Small;
        out.probes.push((p,b));
        if b{island(p,&mut rng,&mut out.cells);}
    }
    Some(out)
}
pub(crate) fn for_chunk(base:u64,zoom:u64,target:ChunkPos,mut biome:impl FnMut(IVec3)->Option<EndBiome>)->Option<Vec<IVec3>>{
    if !valid_chunk(target){return None;}
    let mut out=Vec::new();
    for dz in -1..=1{for dx in -1..=1{
        let owner=target.offset(dx,dz);if !valid_chunk(owner){continue;}
        let plan=origin(base,zoom,owner,&mut biome)?;
        out.extend(plan.cells.into_iter().filter(|p|ChunkPos::from_world(p.x,p.z)==target));
    }}
    // Source order cannot change End Stone union; avoid repeating writes.
    out.sort_unstable_by_key(|p|(p.y,p.z,p.x));out.dedup();
    Some(out)
}
#[cfg(feature="qa-end-small-islands")]
pub(crate) fn nearby_centers(base:u64,zoom:u64,center:ChunkPos,radius:i32,mut biome:impl FnMut(IVec3)->Option<EndBiome>)->Option<Vec<IVec3>>{
    if !valid_chunk(center)||!(1..=24).contains(&radius){return None;}
    let mut out=Vec::new();let(ox,oz)=center.origin();
    for dz in -radius..=radius{for dx in -radius..=radius{
        let c=center.offset(dx,dz);if !valid_chunk(c){continue;}
        let plan=origin(base,zoom,c,&mut biome)?;
        out.extend(plan.probes.into_iter().filter_map(|(p,ok)|ok.then_some(p)));
    }}
    out.sort_unstable_by_key(|p|{let x=i64::from(p.x-ox-8);let z=i64::from(p.z-oz-8);(x*x+z*z,p.x,p.z,p.y)});
    out.dedup();Some(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::end_island_java_qa::EndIslandDensity;
    use std::fmt::Write;
    fn rows(mut emit:impl FnMut(u64,String)){
        for base in [0,1,42,u64::MAX,1<<63,0x123456789abcdef]{
            let noise=EndIslandDensity::new(base);let zoom=zoom_seed(base);
            for dz in -16..16{for dx in -16..16{
                let c=ChunkPos::new(dx-80,dz-80);let(ox,oz)=c.origin();
                let out=origin(base,zoom,c,|q|Some(noise.biome(q.x,q.z))).unwrap();
                let mut row=format!("{base} {ox} {oz} ");
                for(i,(p,b))in out.probes.iter().enumerate(){if i>0{row.push(';');}write!(&mut row,"{},{},{},{}",p.x,p.y,p.z,if *b{"Y"}else{"N"}).unwrap();}
                row.push_str(" | ");
                for(i,p)in out.cells.iter().enumerate(){if i>0{row.push(';');}write!(&mut row,"{},{},{}",p.x,p.y,p.z).unwrap();}
                emit(base,row);
            }}
        }
    }
    #[test]
    fn end_small_islands_digest_matrix(){
        use std::collections::BTreeMap;
        let mut traces=BTreeMap::<u64,String>::new();
        rows(|seed,row|writeln!(traces.entry(seed).or_default(),"{row}").unwrap());
        let(mut n,mut accepted,mut rejected,mut writes)=(0,0,0,0);
        for line in include_str!("../qa/end-region/java1211-small-islands-digests.txt").lines(){
            let f=line.split_whitespace().collect::<Vec<_>>();assert_eq!(f.len(),6);
            let seed=f[0].parse::<u64>().unwrap();let trace=&traces[&seed];
            let (mut y,mut r,mut w)=(0,0,0);
            for row in trace.lines(){
                let (p,t)=row.split_once(" | ").unwrap();
                for c in p.splitn(4,' ').nth(3).unwrap().split(';').filter(|s|!s.is_empty()){
                    match c.rsplit_once(',').unwrap().1{"Y"=>y+=1,"N"=>r+=1,_=>panic!()}
                }
                w+=t.split(';').filter(|s|!s.is_empty()).count();
            }
            assert_eq!([trace.lines().count(),y,r,w],std::array::from_fn::<_,4,_>(|i|f[i+1].parse::<usize>().unwrap()));
            assert_eq!(crate::updater::sha256_hex(trace.as_bytes()),f[5]);
            n+=trace.lines().count();accepted+=y;rejected+=r;writes+=w;
        }
        assert_eq!((n,accepted,writes),(6144,238,69630));
        println!("END_SMALL_ISLANDS_PLACED_DIGEST_OK owners={n} islands={accepted} biome_refused={rejected} writes={writes}");
    }
    #[test]
    fn end_small_islands_clipped_native_coverage(){
        use crate::end_blended_java_qa::EndTerrainDensity;
        use std::collections::{BTreeMap,BTreeSet};
        let seed=42;let noise=EndIslandDensity::new(seed);let zoom=zoom_seed(seed);
        let terrain=EndTerrainDensity::new(seed);
        let mut all=BTreeMap::<ChunkPos,BTreeSet<(i32,i32,i32)>>::new();
        for z in -97..=-64{for x in -97..=-64{
            let p=origin(seed,zoom,ChunkPos::new(x,z),|q|Some(noise.biome(q.x,q.z))).unwrap();
            for v in p.cells{all.entry(ChunkPos::from_world(v.x,v.z)).or_default().insert((v.y,v.z,v.x));}
        }}
        let(mut before,mut after,mut added_cells,mut additional_chunks,mut stamped)=(0,0,0,0,0);
        for z in -96..=-65{for x in -96..=-65{
            let c=ChunkPos::new(x,z);let clipped=for_chunk(seed,zoom,c,|q|Some(noise.biome(q.x,q.z))).unwrap();
            let expected=all.get(&c).cloned().unwrap_or_default();
            assert_eq!(clipped.iter().map(|p|(p.y,p.z,p.x)).collect::<BTreeSet<_>>(),expected);
            if !clipped.is_empty(){stamped+=1;}
            let mask=terrain.chunk_mask(c).unwrap();
            let old=(0..128).any(|y|(0..16).any(|x|(0..16).any(|z|mask.solid(x,y,z))));
            let delta=clipped.iter().filter(|p|!mask.solid(p.x.rem_euclid(16)as usize,p.y as usize,p.z.rem_euclid(16)as usize)).count();
            before+=usize::from(old);after+=usize::from(old||delta>0);added_cells+=delta;additional_chunks+=usize::from(!old&&delta>0);
        }}
        assert!(additional_chunks>0&&added_cells>0);assert_eq!(before+additional_chunks,after);
        println!("END_SMALL_ISLANDS_NATIVE_COVERAGE_OK chunks=1024 base_nonempty={before} decorated_nonempty={after} newly_occupied={additional_chunks} new_end_stone={added_cells} stamped_chunks={stamped} exact_neighbor_union=1");
    }
    #[test]
    #[ignore="external evidence-only reference numeric trace"]
    fn end_small_islands_direct_placed(){
        let reference=std::fs::read_to_string(std::env::var_os("TECHCRAFT_SMALL_END_ORACLE").unwrap()).unwrap();
        let mut lines=reference.lines();let mut n=0;
        rows(|_,row|{assert_eq!(Some(row.as_str()),lines.next(),"row {n}");n+=1;});
        assert_eq!(lines.next(),None);assert_eq!(n,6144);println!("END_SMALL_ISLANDS_DIRECT_OK owners={n}");
    }
}
