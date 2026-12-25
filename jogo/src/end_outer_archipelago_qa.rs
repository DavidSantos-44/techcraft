//! Original bounded-cost architecture for an unbounded-on-demand End
//! archipelago. Technical QA, not the Java density/RNG implementation.
//! Official reference establishes a ~1000-block separation and multiple
//! small/large island biomes; shapes reuse TechCraft's own column solver.
//! No ordinary generator, save, gateway or city changes are enabled here.
use crate::{block::{AIR,VOID_STONE,CHORUS_STEM,CHORUS_FLOWER,BlockRegistry},
    chunk::{Chunk,ChunkPos,CHUNK_SIZE},generation::final_island_column,light};
const CELL:i32=128;
const GAP:i32=1000;
const MAX_RADIUS:i32=76;
const EDGE_MARGIN:i32=5;
const WORLD_LIMIT:i32=crate::dimension::WORLD_LIMIT;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum IslandKind{Small,Highland}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Island{
    pub cell:(i32,i32),
    pub x:i32,pub z:i32,pub top:i32,pub radius:i32,pub kind:IslandKind,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Column{pub top:i32,pub bottom:i32,pub kind:IslandKind,pub chorus:bool}
fn mix(mut x:u64)->u64{
    x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x=(x^(x>>27)).wrapping_mul(0x94d049bb133111eb);
    x^(x>>31)
}
fn draw(seed:u64,cx:i32,cz:i32,domain:u64)->u64{
    mix(seed^mix((cx as i64 as u64).wrapping_mul(0x9e3779b97f4a7c15))
        ^mix((cz as i64 as u64).wrapping_mul(0xd1b54a32d192ed03))^domain)
}
/// Stable coordinate-only region record, independent of all neighboring
/// cells and query order. Bounded by TechCraft's current world limit;
/// generator does not allocate or enumerate the unexplored world.
pub fn island(seed:u64,cx:i32,cz:i32)->Option<Island>{
    let ox=i64::from(cx)*i64::from(CELL);let oz=i64::from(cz)*i64::from(CELL);
    let x=ox+64+(draw(seed,cx,cz,0x5ca001)%49)as i64-24;
    let z=oz+64+(draw(seed,cx,cz,0x5ca002)%49)as i64-24;
    if x.abs()>i64::from(WORLD_LIMIT-MAX_RADIUS-EDGE_MARGIN)||z.abs()>i64::from(WORLD_LIMIT-MAX_RADIUS-EDGE_MARGIN){return None;}
    let kind=match draw(seed,cx,cz,0x5ca003)%8{0..=2=>IslandKind::Highland,3..=4=>IslandKind::Small,_=>return None};
    let r=match kind{IslandKind::Highland=>45+(draw(seed,cx,cz,0x5ca004)%32)as i32,IslandKind::Small=>10+(draw(seed,cx,cz,0x5ca004)%15)as i32};
    let safe=i64::from(GAP+r+EDGE_MARGIN);
    if x*x+z*z<safe*safe{return None;}
    let top=match kind{IslandKind::Highland=>150+(draw(seed,cx,cz,0x5ca005)%19)as i32,IslandKind::Small=>143+(draw(seed,cx,cz,0x5ca005)%18)as i32};
    Some(Island{cell:(cx,cz),x:x as i32,z:z as i32,top,radius:r,kind})
}
fn intersects(i:Island,ox:i32,oz:i32)->bool{
    let dist=|a:i32,o:i32| (i64::from(o)-i64::from(a)).max(i64::from(a)-i64::from(o)-i64::from(CHUNK_SIZE-1));
    dist(i.x,ox)<=i64::from(i.radius+EDGE_MARGIN)&&dist(i.z,oz)<=i64::from(i.radius+EDGE_MARGIN)
}
/// Query at most a 3x3 region window for every chunk. Since centers lie
/// within [40,88] of a 128-cell and radii <=76+5, no further cell can
/// intersect a chunk aligned to sixteen-block boundaries.
pub fn nearby(seed:u64,pos:ChunkPos)->Option<Vec<Island>>{
    let ox=i64::from(pos.x)*i64::from(CHUNK_SIZE);let oz=i64::from(pos.z)*i64::from(CHUNK_SIZE);
    if ox.abs()>i64::from(WORLD_LIMIT)||oz.abs()>i64::from(WORLD_LIMIT){return None;}
    let (ox,oz)=(ox as i32,oz as i32);
    let (cx,cz)=(ox.div_euclid(CELL),oz.div_euclid(CELL));
    let mut out=Vec::with_capacity(9);
    for z in cz-1..=cz+1{for x in cx-1..=cx+1{
        if let Some(i)=island(seed,x,z){if intersects(i,ox,oz){out.push(i);}}
    }}
    Some(out)
}
pub fn column(seed:u64,x:i32,z:i32,near:&[Island])->Option<Column>{
    let mut best=None;
    for i in near{
        let Some((top,bottom))=final_island_column(seed,x,z,i.x,i.z,i.top,i.radius)else{continue;};
        let dx=i64::from(x)-i64::from(i.x);let dz=i64::from(z)-i64::from(i.z);
        let core=i64::from((i.radius-12).max(0));
        let chorus=i.kind==IslandKind::Highland&&dx*dx+dz*dz<=core*core;
        let col=Column{top,bottom,kind:i.kind,chorus};
        // Deterministic order-independent tie break: higher top,
        // deeper bottom, highland, then chorus permission.
        let rank=|c:Column|(c.top,-c.bottom,c.kind==IslandKind::Highland,c.chorus);
        if best.is_none_or(|b|rank(col)>rank(b)){best=Some(col);}
    }
    best
}
/// Explicit QA gateway selector: reuse the existing verified inner
/// pairing, then select one deterministic safe highland in the outer
/// direction. This is not Java's exact gateway search procedure.
pub fn gateway_pair(seed:u64)->Option<crate::endgame::EndGatewayPair>{
    use crate::{endgame::EndGatewayPair,math::IVec3};
    let old=EndGatewayPair::for_seed(seed);
    let x=i64::from(old.inner.x);let z=i64::from(old.inner.z);
    let (tx,tz)=((x*1200/96)as i32,(z*1200/96)as i32);
    let (rx,rz)=(tx.div_euclid(CELL),tz.div_euclid(CELL));
    // Tests use a fixed bound independent of render radius or history.
    let mut best:Option<(i64,Island)>=None;
    for cz in rz-5..=rz+5{for cx in rx-5..=rx+5{
        let Some(i)=island(seed,cx,cz)else{continue;};
        if i.kind!=IslandKind::Highland||i64::from(i.x)*x+i64::from(i.z)*z<=0{continue;}
        let (dx,dz)=(i64::from(i.x)-i64::from(tx),i64::from(i.z)-i64::from(tz));
        let score=dx*dx+dz*dz;
        if best.is_none_or(|(s,b)|(score,i.cell)<(s,b.cell)){best=Some((score,i));}
    }}
    let (_,i)=best?;
    let side=if i.x>=0{1}else{-1};
    let outer=IVec3::new(i.x+side*7,i.top+11,i.z);
    let outer_landing=IVec3::new(i.x+side*10,i.top,i.z);
    Some(EndGatewayPair{inner:old.inner,inner_landing:old.inner_landing,outer,outer_landing})
}
/// Fresh isolated chunk candidate. Exact old central arena (including
/// dragon/crystals, but no legacy external rewards); then true gap; then
/// procedural islands without pedestal/elytra chest approximation.
pub fn generate(seed:u64,pos:ChunkPos)->Option<Chunk>{
    let islands=nearby(seed,pos)?;
    let (ox,oz)=pos.origin();
    if ox<=64&&ox>=-80&&oz<=64&&oz>=-80{
        return Some(crate::generation::generate_final_chunk_without_legacy_rewards(seed,pos));
    }
    let mut chunk=Chunk::new(pos);
    if !islands.is_empty(){
        for lz in 0..CHUNK_SIZE{for lx in 0..CHUNK_SIZE{
            let x=ox+lx;let z=oz+lz;
            let Some(c)=column(seed,x,z,&islands)else{continue;};
            for y in c.bottom..=c.top{chunk.set(lx,y,lz,VOID_STONE);}
            if c.chorus{
                let h=crate::endgame::chorus_height(seed,x,z);
                for dy in 1..h{if Chunk::in_bounds(lx,c.top+dy,lz){chunk.set(lx,c.top+dy,lz,CHORUS_STEM);}}
                if h>0&&Chunk::in_bounds(lx,c.top+h,lz){chunk.set(lx,c.top+h,lz,CHORUS_FLOWER);}
            }
        }}
    }
    light::compute_chunk_light_ambient(&mut chunk,&BlockRegistry::new(),|_|(AIR,9,0),Some(9));
    chunk.dirty=true;chunk.edited=false;
    Some(chunk)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn end_outer_archipelago_order_bounds_and_far_regions(){
        use crate::block::{CHEST,END_CRYSTAL};
        let mut count=0;let mut highlands=0;let mut small=0;let mut empty=0;
        let mut far=0;let mut samples=0;
        for seed in [0,42,123456,u64::MAX]{
            for (x,z) in [(0,0),(48,0),(-32,32),(32,-32)]{
                let p=ChunkPos::from_world(x,z);
                let old=crate::generation::generate_final_chunk_without_legacy_rewards(seed,p);
                let new=generate(seed,p).unwrap();
                assert_eq!(old.blocks(),new.blocks());assert_eq!(old.sky_light(),new.sky_light());assert_eq!(old.block_light(),new.block_light());
            }
            // Explicitly reject the old eight fixed-ring pedestals.
            for (x,z,_,_) in crate::endgame::outer_islands(seed){
                let c=generate(seed,ChunkPos::from_world(x,z)).unwrap();
                assert!(c.blocks().iter().all(|&b|b==AIR));
            }
            for (rx,rz) in [(8,8),(-8,-8),(40,-30),(-156,190),(400,700),(-700,-400)]{
                for dz in -2..=2{for dx in -2..=2{
                    let (cx,cz)=(rx+dx,rz+dz);
                    let Some(i)=island(seed,cx,cz)else{empty+=1;continue;};count+=1;
                    if i.kind==IslandKind::Highland{highlands+=1;} else{small+=1;}
                    assert!(i.x as i64*i.x as i64+i.z as i64*i.z as i64>=i64::from(GAP)*i64::from(GAP));
                    if i.x.abs().max(i.z.abs())>10000{far+=1;}
                    for p in [ChunkPos::from_world(i.x,i.z),ChunkPos::from_world(i.x+i.radius,i.z),ChunkPos::from_world(i.x,i.z-i.radius)]{
                        let n=nearby(seed,p).unwrap();assert!(n.len()<=9);
                        let (ox,oz)=p.origin();let mut oracle=Vec::new();
                        for z in oz.div_euclid(CELL)-2..=oz.div_euclid(CELL)+2{for x in ox.div_euclid(CELL)-2..=ox.div_euclid(CELL)+2{
                            if let Some(j)=island(seed,x,z){oracle.push(j);}
                        }}
                        let mut reverse=n.clone();reverse.reverse();
                        for (lx,lz) in [(0,0),(15,0),(0,15),(15,15),(8,8)]{
                            let (x,z)=(ox+lx,oz+lz);
                            assert_eq!(column(seed,x,z,&n),column(seed,x,z,&oracle));
                            assert_eq!(column(seed,x,z,&n),column(seed,x,z,&reverse));samples+=1;
                        }
                        let c=generate(seed,p).unwrap();
                        assert!(!c.blocks().contains(&CHEST));assert!(!c.blocks().contains(&END_CRYSTAL));
                        assert!(!c.edited);
                        if p==ChunkPos::from_world(i.x,i.z){assert!(c.blocks().contains(&VOID_STONE));}
                    }
                }}
            }
        }
        assert!(count>250&&highlands>100&&small>50&&empty>100&&far>100&&samples>3000);
        assert!(nearby(0,ChunkPos::new(i32::MAX,i32::MIN)).is_none());
        assert_ne!(island(1,40,40),island(2,40,40));
        println!("END_OUTER_ARCHIPELAGO_QA_OK regions={count} highlands={highlands} small={small} empty={empty} far={far} oracle_samples={samples} central_legacy_exact=1 ring_removed=1 no_fake_chests=1 order_exact=1 normal_untouched=1");
    }
    #[test]
    fn end_outer_archipelago_native_worker_and_edit_isolation(){
        use crate::{dimension::Dimension,world::World,end_city_scene::EndCityWorkerPlan,jobs::GenerationPool,
            math::IVec3,block::STONE};
        use std::{sync::Arc,time::{Instant,Duration}};
        let base=23;let mut world=World::new_dimension(base,Dimension::Final);let seed=world.seed;
        let plan=Arc::new(EndCityWorkerPlan::archipelago_qa(seed));
        assert!(plan.to_persisted_bytes().is_err(),"never write QA terrain via legacy ECP");
        let mut wrong=World::new_dimension(base+1,Dimension::Final);
        assert!(!wrong.bind_end_city_plan(Arc::clone(&plan)));
        let mut ordinary=World::new_dimension(base,Dimension::Overworld);
        assert!(!ordinary.bind_end_city_plan(Arc::clone(&plan)));
        assert!(world.bind_end_city_plan(Arc::clone(&plan)));
        let i=(80..90).flat_map(|x|(80..90).map(move|z|(x,z))).find_map(|(x,z)|island(seed,x,z)).unwrap();
        let center=ChunkPos::from_world(i.x,i.z);
        let positions=[center,center.offset(1,0),center.offset(-1,0),center.offset(0,-1)];
        let mut pool=GenerationPool::with_end_city_preview(3,Arc::clone(&plan));
        // A real generation pool takes jobs from both dimensions; only
        // the matching seed/End is scoped to the QA archipelago.
        for p in positions{pool.submit_dimension(Dimension::Final,seed,p);}
        pool.submit_dimension(Dimension::Final,seed+1,center);
        pool.submit_dimension(Dimension::Overworld,seed,center);
        let mut count=0;let until=Instant::now()+Duration::from_secs(15);
        while count<6 {
            let Some((dim,s,c))=pool.try_recv()else{assert!(Instant::now()<until);std::thread::yield_now();continue;};
            if dim==Dimension::Final&&s==seed{
                let expected=generate(seed,c.pos).unwrap();
                assert_eq!(c.blocks(),expected.blocks());assert_eq!(c.block_light(),expected.block_light());assert_eq!(c.sky_light(),expected.sky_light());
                let p=c.pos;
                if p==center{
                    // Synchronous terrain arrives before buffered result.
                    assert_eq!(world.ensure_chunk(p).blocks(),expected.blocks());
                    let edit=IVec3::new(i.x,i.top+4,i.z);
                    world.set_block_quiet(edit,STONE);
                    assert!(!world.insert_generated_chunk(c));assert_eq!(world.get_block(edit),STONE);
                }else{assert!(world.insert_generated_chunk(c));}
            }else{
                let old=crate::generation::generate_chunk_for(dim,s,c.pos);
                assert_eq!(c.blocks(),old.blocks());assert_eq!(c.sky_light(),old.sky_light());assert_eq!(c.block_light(),old.block_light());
            }
            count+=1;
        }
        assert_eq!(pool.in_flight(),0);
        assert!(world.item_frames().is_empty()&&world.ship_treasures().is_empty());
        println!("END_OUTER_ARCHIPELAGO_WORKER_OK native=4 workers=3 wrong_scope_legacy=2 edit_wins=1 no_fake_rewards=1 persistence_refused=1");
    }

    #[test]
    fn end_outer_archipelago_gateway_returns_real_safe_landings(){
        use crate::{dimension::Dimension,world::World,end_city_scene::EndCityWorkerPlan,endgame::{build_gateway,gateway_landing},
        block::END_GATEWAY,math::IVec3};
        use std::sync::Arc;
        let mut count=0;
        for base in [0,1,2,18,42,81,1000,15938,923456,u64::MAX]{
            let mut world=World::new_dimension(base,Dimension::Final);let seed=world.seed;
            let plan=Arc::new(EndCityWorkerPlan::archipelago_qa(seed));
            assert!(world.bind_end_city_plan(plan));
            let pair=gateway_pair(seed).unwrap();assert_eq!(gateway_pair(seed),Some(pair));
            let x=i64::from(pair.outer.x);let z=i64::from(pair.outer.z);
            assert!(x*x+z*z>=i64::from(GAP)*i64::from(GAP));
            assert_eq!(pair.route(pair.inner),Some((pair.outer,pair.outer_landing)));
            assert_eq!(pair.route(pair.outer),Some((pair.inner,pair.inner_landing)));
            build_gateway(&mut world,pair.inner).unwrap();
            let outer=gateway_landing(&mut world,pair.outer_landing).unwrap();
            build_gateway(&mut world,pair.outer).unwrap();
            let inner=gateway_landing(&mut world,pair.inner_landing).unwrap();
            for landing in [outer,inner]{
                let p=landing.block_pos();
                assert_eq!(world.get_block(p+IVec3::new(0,-1,0)),VOID_STONE);
                assert_eq!(world.get_block(p),AIR);assert_eq!(world.get_block(p+IVec3::new(0,1,0)),AIR);
            }
            assert_eq!(world.get_block(pair.inner),END_GATEWAY);assert_eq!(world.get_block(pair.outer),END_GATEWAY);
            assert!(build_gateway(&mut world,pair.outer).unwrap().is_empty());
            assert!(world.ship_treasures().is_empty());
            count+=1;
        }
        println!("END_OUTER_ARCHIPELAGO_GATEWAY_OK seeds={count} native_real_landings=20 return_pairs=10 gap1000=1 idempotent_build=1 no_fake_rewards=1");
    }

}
