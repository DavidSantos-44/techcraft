//! Signed/isolated game-world commit for the audited simple voxel subset.
//! Explicit terrain rule, immutable plan checked before the first write.
//! Pending light/mesh/loot callbacks belong to the later App adapter.
use crate::{block::{self,BlockId},creeper_game_block_effect::{Plan,Cell,actual_cell},math::IVec3,world::World,dimension::Dimension};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum TerrainRule{Keep,Change}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub(crate) struct Receipt{pub changed:Vec<IVec3>,pub destroyed:Vec<(IVec3,BlockId)>}
fn key(p:IVec3)->(i32,i32,i32){(p.x,p.y,p.z)}
fn destructible(id:BlockId)->bool{
    #[cfg(feature="qa-creeper-materials")]
    if let Some(m)=crate::creeper_materials::known(id){return m.simple_commit;}
    matches!(id,block::STONE|block::COBBLESTONE|block::DEEPSLATE|block::STONE_SLAB_BOTTOM|block::STONE_SLAB_TOP|block::STONE_SLAB_DOUBLE
        |block::DIRT|block::SAND|block::GRASS|block::GRAVEL|block::GLASS|block::PLANKS)
}
pub(crate) fn preflight_known(world:&World,plan:&Plan)->Option<()>{
    preflight_with(world,plan,destructible)
}
pub(crate) fn preflight_with(world:&World,plan:&Plan,mut allowed:impl FnMut(BlockId)->bool)->Option<()>{
    // The currently mapped simple materials and setter guarantee that
    // no block-entity callback can veto or replace the selected block.
    // No automatic edit in a Java-sync dimension or unknown holder.
    if world.dimension!=Dimension::Overworld||plan.draws!=1352||!plan.still_current(world)
        ||plan.cells.windows(2).any(|w|key(w[0].0)>=key(w[1].0))
        ||plan.observed.windows(2).any(|w|key(w[0].0)>=key(w[1].0)){return None;}
    for &(p,id) in &plan.cells{
        if plan.observed.binary_search_by_key(&key(p),|r|key(r.0)).ok().is_none_or(|i|plan.observed[i].1!=id)
            ||!matches!(actual_cell(world,p),Cell::Known{block,..} if block==id)
            ||(id!=block::AIR&&!allowed(id)){return None;}
    }
    Some(())
}
pub(crate) fn commit_known(world:&mut World,plan:&Plan,rule:TerrainRule)->Option<Receipt>{
    if rule==TerrainRule::Keep{return Some(Receipt::default());}
    preflight_known(world,plan)?;
    let mut receipt=Receipt::default();
    for &(p,id) in plan.nonempty(){
        let prior=world.set_block_quiet(p,block::AIR);
        // All rows were prevalidated, only simple resident blocks are
        // admitted. Preserve the same ordinary edit/observer journal as
        // any other world write; no synthetic sphere fallback.
        assert_eq!(prior,id);assert_eq!(world.get_block(p),block::AIR);
        receipt.destroyed.push((p,id));receipt.changed.push(p);
    }
    Some(receipt)
}
#[test]
fn creeper_game_block_commit_real_edits_rule_stale_and_journal(){
    use crate::{chunk::ChunkPos,creeper_game_block_effect::select,creeper_game_effect::Power,world::MudancaMundo};
    let mut w=World::new(73);for x in -1..=1{for z in -1..=1{w.ensure_chunk(ChunkPos::new(x,z));}}
    for x in -8..=24{for z in -8..=24{for y in 234..256{w.set_block_quiet(IVec3::new(x,y,z),block::AIR);}}}
    let glass=IVec3::new(9,248,8);let dirt=IVec3::new(8,247,8);let obsidian=IVec3::new(7,248,8);
    w.set_block_quiet(glass,block::GLASS);w.set_block_quiet(dirt,block::DIRT);w.set_block_quiet(obsidian,block::OBSIDIAN);
    let plan=select(Power::Ordinary,[8.25,248.75,8.125],|p|actual_cell(&w,p),||Some(0.5)).unwrap();
    assert_eq!(plan.nonempty().count(),2);let before=w.chunk_count();
    let _=w.drenar_mudancas();
    assert_eq!(commit_known(&mut w,&plan,TerrainRule::Keep),Some(Receipt::default()));assert!(w.drenar_mudancas().0.is_empty());
    assert_eq!(w.get_block(glass),block::GLASS);
    w.set_block_quiet(obsidian,block::AIR);let _=w.drenar_mudancas();
    assert!(commit_known(&mut w,&plan,TerrainRule::Change).is_none());assert!(w.drenar_mudancas().0.is_empty());
    assert_eq!(w.get_block(glass),block::GLASS);assert_eq!(w.get_block(dirt),block::DIRT);
    w.set_block_quiet(obsidian,block::OBSIDIAN);let _=w.drenar_mudancas();
    let mut forged=plan.clone();forged.cells.push((obsidian,block::OBSIDIAN));forged.cells.sort_unstable_by_key(|r|key(r.0));
    assert!(commit_known(&mut w,&forged,TerrainRule::Change).is_none());assert!(w.drenar_mudancas().0.is_empty());
    let got=commit_known(&mut w,&plan,TerrainRule::Change).unwrap();
    assert_eq!(got.changed,vec![dirt,glass]);assert_eq!(got.destroyed,vec![(dirt,block::DIRT),(glass,block::GLASS)]);
    assert_eq!(w.get_block(dirt),block::AIR);assert_eq!(w.get_block(glass),block::AIR);assert_eq!(w.get_block(obsidian),block::OBSIDIAN);
    let (journal,overflow)=w.drenar_mudancas();assert!(!overflow);
    let edits:Vec<_>=journal.into_iter().filter_map(|m|if let MudancaMundo::Edicao(p)=m{Some(p)}else{None}).collect();
    assert_eq!(edits,got.changed);assert_eq!(w.chunk_count(),before);
    assert!(commit_known(&mut w,&plan,TerrainRule::Change).is_none());assert!(w.drenar_mudancas().0.is_empty());
    println!("CREEPER_GAME_BLOCK_COMMIT_OK real_edits=2 terrain_rule=1 stale_blocker=1 forged_refused=1 journal_exact=1 no_load=1 no_replay=1");
}
