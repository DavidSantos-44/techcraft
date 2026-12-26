//! Fictional voxel game only: original source-derived cell selection
//! contract. No terrain mutation, drops, chaining or runtime activation.
//! Missing or unverified resistance refuses the whole plan. No hardness
//! substitution. The caller owns the explicit random draw stream.
use crate::{block::{self,BlockId},math::IVec3,world::World,creeper_game_effect::{Point,Power}};
use std::collections::HashMap;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum Cell{Outside,Unknown,Known{block:BlockId,resistance:Option<f32>}}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Plan{pub cells:Vec<(IVec3,BlockId)>,pub observed:Vec<(IVec3,BlockId)>,pub draws:u16}
impl Plan{
    pub(crate) fn nonempty(&self)->impl Iterator<Item=&(IVec3,BlockId)>{self.cells.iter().filter(|(_,id)|*id!=block::AIR)}
    pub(crate) fn still_current(&self,world:&World)->bool{
        self.observed.iter().all(|(p,id)|world.is_resident(*p)&&world.get_block(*p)==*id)
    }
}
const STEP:f64=0.3f32 as f64;
const DECAY:f32=0.22500001;
/// Select actual voxel cells with a bounded source-derived arithmetic
/// witness. All positions (even air) remain in the canonical plan; later
/// engine block effect must revalidate before touching a cell.
pub(crate) fn select(power:Power,center:Point,mut cell:impl FnMut(IVec3)->Cell,mut draw:impl FnMut()->Option<f32>)->Option<Plan>{
    if !center.into_iter().all(|c|c.is_finite()&&c.abs()<30_000_000.){return None;}
    let radius=match power{Power::Ordinary=>3.,Power::Charged=>6.};
    let mut selected=HashMap::new();let mut seen=HashMap::new();let mut draws=0;
    for ix in 0..16{for iy in 0..16{for iz in 0..16{
        if [ix,iy,iz].into_iter().all(|n|n>0&&n<15){continue;}
        let ray=[ix,iy,iz].map(|n|f64::from((n as f32/15.)*2.-1.));
        let length=(ray[0]*ray[0]+ray[1]*ray[1]+ray[2]*ray[2]).sqrt();
        let step=ray.map(|v|v/length*STEP);
        let sample=draw()?;if !sample.is_finite()||!(0.0..1.0).contains(&sample){return None;}
        draws+=1;
        let mut budget=radius*(0.7+sample*0.6);
        let mut pos=center;
        while budget>0.{
            let at=IVec3::new(pos[0].floor() as i32,pos[1].floor() as i32,pos[2].floor() as i32);
            let (block,resistance)=match cell(at){Cell::Outside=>break,Cell::Unknown=>return None,Cell::Known{block,resistance}=>(block,resistance)};
            if seen.insert(at,block).is_some_and(|previous|previous!=block){return None;}
            // Both block and fluid resistance are already resolved by the
            // cell mapping. Air without fluid contributes no resistance.
            if let Some(r)=resistance{
                if !r.is_finite()||r<0.{return None;}
                budget-=(r+0.3)*0.3;
            }
            if budget>0.{
                if selected.insert(at,block).is_some_and(|previous|previous!=block){return None;}
            }
            for i in 0..3{pos[i]+=step[i];}
            budget-=DECAY;
        }
    }}}
    let mut cells=selected.into_iter().collect::<Vec<_>>();
    cells.sort_unstable_by_key(|(p,_)|(p.x,p.y,p.z));
    let mut observed=seen.into_iter().collect::<Vec<_>>();observed.sort_unstable_by_key(|(p,_)|(p.x,p.y,p.z));
    Some(Plan{cells,observed,draws})
}
/// Audited ordinary engine block IDs only. Unmapped, nonresident, custom
/// fluid-containing/waterlogged or special blocks never become "air".
pub(crate) fn actual_cell(world:&World,p:IVec3)->Cell{
    if !(0..crate::chunk::WORLD_HEIGHT).contains(&p.y)||p.x<=-30_000_000||p.x>=30_000_000||p.z<=-30_000_000||p.z>=30_000_000{return Cell::Outside;}
    if !world.is_resident(p){return Cell::Unknown;}
    let id=world.get_block(p);
    let resistance=match id{
        block::AIR=>None,
        block::STONE|block::COBBLESTONE|block::DEEPSLATE|block::STONE_SLAB_BOTTOM|block::STONE_SLAB_TOP|block::STONE_SLAB_DOUBLE=>Some(6.),
        block::DIRT|block::SAND=>Some(0.5),
        block::GRASS|block::GRAVEL=>Some(0.6),
        block::GLASS=>Some(0.3),
        block::PLANKS=>Some(3.),
        block::OBSIDIAN=>Some(1200.),
        block::BEDROCK=>Some(3_600_000.),
        _ if block::is_fluid(id)=>Some(100.),
        _=>{
            #[cfg(feature="qa-creeper-materials")]
            {match crate::creeper_materials::known(id){Some(m)=>Some(m.resistance),None=>return Cell::Unknown}}
            #[cfg(not(feature="qa-creeper-materials"))]
            {return Cell::Unknown;}
        },
    };
    Cell::Known{block:id,resistance}
}
#[test]
fn creeper_game_block_effect_air_reference(){
    use crate::slime_spawn::{NaturalDraws,SchedulerRandom};
    for (power,expected_count,expected_digest) in [
        (Power::Ordinary,562usize,"31662fce8e9d443303c258bd33c930935ebf2122c0fa90fe14334e0348cf67e2"),
        (Power::Charged,3003usize,"1fdb2c16438b2fba3f6ca5a9eaa9e9df597e31f873ff6c227a35751c6cdff209"),
    ]{
        let mut rng=SchedulerRandom::direct_reference_seed(4242);
        let plan=select(power,[8.25,128.75,8.125],|_|Cell::Known{block:block::AIR,resistance:None},||rng.unit()).unwrap();
        let mut b=Vec::new();for (p,_) in &plan.cells{for n in [p.x,p.y,p.z]{b.extend(n.to_le_bytes());}}
        let digest=crate::updater::sha256_hex(&b);
        assert_eq!(plan.draws,1352);assert_eq!(plan.cells.len(),expected_count);assert_eq!(digest,expected_digest);
        assert_eq!(plan.nonempty().count(),0);
        println!("CREEPER_GAME_BLOCK_EFFECT_REFERENCE_OK power={power:?} draws={} cells={} sha={digest}",plan.draws,plan.cells.len());
    }
}
#[test]
fn creeper_game_block_effect_actual_world_and_unknown_refusal(){
    use crate::chunk::ChunkPos;
    let mut w=World::new(73);for x in -1..=1{for z in -1..=1{w.ensure_chunk(ChunkPos::new(x,z));}}
    let c=[8.25,248.75,8.125];
    // All reachable cells known in the game, including above internal y255.
    for x in -8..=24{for z in -8..=24{for y in 234..256{w.set_block_quiet(IVec3::new(x,y,z),block::AIR);}}}
    let glass=IVec3::new(9,248,8);let dirt=IVec3::new(8,247,8);let obsidian=IVec3::new(7,248,8);
    w.set_block_quiet(glass,block::GLASS);w.set_block_quiet(dirt,block::DIRT);w.set_block_quiet(obsidian,block::OBSIDIAN);
    let plan=select(Power::Ordinary,c,|p|actual_cell(&w,p),||Some(0.5)).unwrap();
    assert_eq!(plan.draws,1352);assert!(plan.still_current(&w));
    assert!(plan.nonempty().any(|(p,id)|*p==glass&&*id==block::GLASS));
    assert!(plan.nonempty().any(|(p,id)|*p==dirt&&*id==block::DIRT));
    assert!(plan.nonempty().all(|(p,_)|*p!=obsidian));
    assert_eq!(w.get_block(glass),block::GLASS);assert_eq!(w.get_block(dirt),block::DIRT);
    w.set_block_quiet(obsidian,block::AIR);assert!(!plan.still_current(&w)); // even a nonselected blocker
    w.set_block_quiet(obsidian,block::OBSIDIAN);assert!(plan.still_current(&w));
    w.set_block_quiet(glass,block::STONE);assert!(!plan.still_current(&w));
    let at=IVec3::new(8,248,8);w.set_block_quiet(at,block::WATER);
    let fluid=select(Power::Ordinary,c,|p|actual_cell(&w,p),||Some(0.5)).unwrap();
    assert_eq!(fluid.cells.len(),0); // center in verified high-resistance fluid
    w.set_block_quiet(at,block::TORCH);
    #[cfg(not(feature="qa-creeper-torch-support"))]
    assert!(select(Power::Ordinary,c,|p|actual_cell(&w,p),||Some(0.5)).is_none());
    #[cfg(feature="qa-creeper-torch-support")]
    {
        let torch=select(Power::Ordinary,c,|p|actual_cell(&w,p),||Some(0.5)).unwrap();
        assert!(torch.nonempty().any(|&(p,id)|p==at&&id==block::TORCH));
        assert!(crate::creeper_game_block_commit::preflight_known(&w,&torch).is_none());
    }
    assert!(select(Power::Ordinary,[100.25,248.75,100.125],|p|actual_cell(&w,p),||Some(0.5)).is_none());
    println!("CREEPER_GAME_BLOCK_EFFECT_WORLD_OK actual_glass=1 actual_dirt=1 obsidian_preserved=1 fluid=1 stale_refused=1 unknown_refused=1 missing_refused=1 no_mutation=1");
}
