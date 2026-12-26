//! Opt-in virtual-game loot adapter for the audited simple voxel plan.
//! Caller owns rule/power/context and randomness. Existing local converted
//! loot tables and engine ground-item type; no silent invented drops.
use crate::{creeper_game_block_commit::{self as mutation,TerrainRule},creeper_game_block_effect::Plan,
    creeper_game_effect::Power,drops::{DroppedItem,DROP_ARCHIVE_LIMIT,validate_archive},item::{ItemRegistry,persistable_stack},
    vanilla_data::VanillaData,vanilla_loot::{LootContext,block_state_props},world::World};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum DropRule { Full,Decay(Power) }
pub(crate) struct Prepared{
    plan:Plan,
    drops:Vec<DroppedItem>,
}
impl Prepared {
    /// Validate the complete world and catalog before consuming any draws.
    /// Explicit source context; RNG is not derived just from cell position.
    pub(crate) fn prepare(world:&World,plan:&Plan,items:&ItemRegistry,data:&VanillaData,rule:DropRule,
        has_entity:bool,mut seed:impl FnMut()->Option<u64>)->Option<Self>{
        mutation::preflight_known(world,plan)?;
        for &(_,id) in plan.nonempty(){data.block_loot(id)?;}
        let mut drops=Vec::new();
        for &(pos,id) in plan.nonempty(){
            let table=data.block_loot(id)?;
            let mut context=LootContext::new(seed()?);
            context.explosion_radius=match rule{DropRule::Full=>None,DropRule::Decay(Power::Ordinary)=>Some(3.),DropRule::Decay(Power::Charged)=>Some(6.)};
            context.has_entity=has_entity;context.block_props=block_state_props(id);
            for stack in data.roll_loot(table,&context,items){
                if !persistable_stack(stack,items){return None;}
                drops.push(DroppedItem::from_block(stack,pos));
            }
        }
        validate_archive(&drops,items).ok()?;
        Some(Self{plan:plan.clone(),drops})
    }
    /// Consume the prepared transaction only after the second world
    /// validation, then insert real ground drops once. No replay if stale.
    pub(crate) fn commit(self,world:&mut World,output:&mut Vec<DroppedItem>,items:&ItemRegistry)->Option<mutation::Receipt>{
        if output.len().checked_add(self.drops.len())?>DROP_ARCHIVE_LIMIT{return None;}
        validate_archive(output,items).ok()?;
        let receipt=mutation::commit_known(world,&self.plan,TerrainRule::Change)?;
        output.extend(self.drops);
        Some(receipt)
    }
}
#[test]
fn creeper_game_loot_actual_catalog_prepare_commit_and_stale_refusal(){
    use crate::{block::{DIRT,SAND,AIR,OBSIDIAN},chunk::ChunkPos,item::ITEM_DIRT,
        math::IVec3,creeper_game_block_effect::{select,actual_cell}};
    let mut w=World::new(73);for x in -1..=1{for z in -1..=1{w.ensure_chunk(ChunkPos::new(x,z));}}
    for x in 0..16{for z in 0..16{for y in 239..257{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let second=IVec3::new(9,248,8);let dirt=IVec3::new(8,247,8);let obsidian=IVec3::new(7,248,8);
    // The support-enabled profile deliberately removed falling materials
    // from the old simple transaction. Its direct falling and neighbor
    // notices have their own independent tests. Keep every generic loot
    // assertion on two stable materials, and explicitly prove the old
    // adapter now refuses selected sand even with a complete catalog.
    #[cfg(feature="qa-creeper-falling-support")]
    let (second_block,second_item,second_name)=(crate::block::GLASS,crate::item::ITEM_GLASS,"glass");
    #[cfg(not(feature="qa-creeper-falling-support"))]
    let (second_block,second_item,second_name)=(SAND,crate::item::ITEM_SAND,"sand");
    for(p,b)in [(second,second_block),(dirt,DIRT),(obsidian,OBSIDIAN)]{w.set_block_quiet(p,b);}
    let plan=select(Power::Ordinary,[8.25,248.75,8.125],|p|actual_cell(&w,p),||Some(0.5)).unwrap();
    assert_eq!(plan.nonempty().count(),2);
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-creeper-loot-{}-{nonce}",std::process::id()));
    let dir=root.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    // Authored synthetic 16-stack fixture, deliberately not a vanilla
    // dirt/sand table. Tests the context and conversion, not block yields.
    let table=|name:&str|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":16}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    std::fs::write(dir.join("dirt.json"),table("dirt")).unwrap();
    let missing=crate::vanilla_data::load_from_path(&root).unwrap();
    let items=ItemRegistry::new();let mut draws=0;
    assert!(Prepared::prepare(&w,&plan,&items,&missing,DropRule::Decay(Power::Ordinary),true,||{draws+=1;Some(7)}).is_none());assert_eq!(draws,0);
    std::fs::write(dir.join(format!("{second_name}.json")),table(second_name)).unwrap();
    #[cfg(feature="qa-creeper-falling-support")]
    std::fs::write(dir.join("sand.json"),table("sand")).unwrap();
    let data=crate::vanilla_data::load_from_path(&root).unwrap();
    #[cfg(feature="qa-creeper-falling-support")]
    {
        w.set_block_quiet(second,SAND);
        let falling_plan=select(Power::Ordinary,[8.25,248.75,8.125],|p|actual_cell(&w,p),||Some(0.5)).unwrap();
        assert!(falling_plan.nonempty().any(|(p,id)|*p==second&&*id==SAND));
        assert!(data.block_loot(SAND).is_some());
        let mut invalid_draws=0;
        assert!(Prepared::prepare(&w,&falling_plan,&items,&data,DropRule::Full,true,||{invalid_draws+=1;Some(7)}).is_none());
        assert_eq!(invalid_draws,0);assert_eq!(w.get_block(second),SAND);
        w.set_block_quiet(second,second_block);
        assert!(plan.still_current(&w));
        println!("CREEPER_GAME_LOOT_OLD_FALL_REFUSED full_catalog=1 no_draw=1 no_write=1");
    }
    let full=Prepared::prepare(&w,&plan,&items,&data,DropRule::Full,true,||{draws+=1;Some(7)}).unwrap();
    assert_eq!(draws,2);assert_eq!(full.drops.len(),2);assert!(full.drops.iter().all(|d|d.stack.count==16));
    let decay=Prepared::prepare(&w,&plan,&items,&data,DropRule::Decay(Power::Charged),true,||Some(7)).unwrap();
    assert!(decay.drops.iter().map(|d|u32::from(d.stack.count)).sum::<u32>()<32);
    assert!(decay.drops.iter().all(|d|persistable_stack(d.stack,&items)));
    let mut output=Vec::new();let _=w.drenar_mudancas();
    w.set_block_quiet(obsidian,AIR);let _=w.drenar_mudancas();
    assert!(full.commit(&mut w,&mut output,&items).is_none());assert!(output.is_empty());assert!(w.drenar_mudancas().0.is_empty());
    assert_eq!(w.get_block(dirt),DIRT);assert_eq!(w.get_block(second),second_block);
    w.set_block_quiet(obsidian,OBSIDIAN);let _=w.drenar_mudancas();
    let capacity=Prepared::prepare(&w,&plan,&items,&data,DropRule::Full,true,||Some(8)).unwrap();
    let filler=DroppedItem::from_block(crate::item::ItemStack::new(&items,ITEM_DIRT,1),dirt);
    let mut full_archive=vec![filler;DROP_ARCHIVE_LIMIT-1];
    assert!(capacity.commit(&mut w,&mut full_archive,&items).is_none());
    assert_eq!(full_archive.len(),DROP_ARCHIVE_LIMIT-1);assert_eq!(w.get_block(dirt),DIRT);
    assert!(w.drenar_mudancas().0.is_empty());
    let full=Prepared::prepare(&w,&plan,&items,&data,DropRule::Full,true,||Some(8)).unwrap();
    let replay=Prepared::prepare(&w,&plan,&items,&data,DropRule::Full,true,||Some(8)).unwrap();
    let receipt=full.commit(&mut w,&mut output,&items).unwrap();assert_eq!(receipt.changed.len(),2);
    assert_eq!(output.len(),2);assert_eq!(output[0].stack.item,ITEM_DIRT);assert_eq!(output[1].stack.item,second_item);
    assert!(output.iter().all(|d|d.stack.count==16&&d.age==0.&&d.pickup_delay>0.));
    assert_eq!(w.get_block(dirt),AIR);assert_eq!(w.get_block(second),AIR);assert_eq!(w.get_block(obsidian),OBSIDIAN);
    assert!(replay.commit(&mut w,&mut output,&items).is_none());assert_eq!(output.len(),2);
    println!("CREEPER_GAME_LOOT_OK converted_fixture=2 missing_no_draw=1 full=32 decay_less=1 real_drops=2 stale_no_mutation=1 replay_no_duplicate=1 archive_full_refused=1");
}
