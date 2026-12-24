use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{wheat_block,AIR,FARMLAND,STONE,WATER},chunk::ChunkPos,
    drops::{update_drops,DroppedItem},enchant::Enchantment,farming::plant_seeds,
    generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_IRON_HOE,ITEM_SEEDS,ITEM_WHEAT},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{block_drops_with,GameMode,SurvivalState},world::World,
};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_trigo_fortuna <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,chunk));
    let floor=(3..=13).flat_map(|x|(3..=13).map(move|z|(x,z)))
        .map(|(x,z)|w.surface_height(x,z)).max().unwrap()+3;
    for x in 3..=13 {for z in 3..=13 {for y in floor..=floor+4 {
        w.set_block_quiet(IVec3::new(x,y,z),if y==floor {STONE}else{AIR});
    }}}
    let r=ItemRegistry::new();
    let common=ItemStack::new(&r,ITEM_IRON_HOE,1);
    let mut enchanted=common;
    enchanted.enchants.set(Enchantment::Fortune,3);
    let mature=wheat_block(3);
    let crop_def=w.registry.get(mature).clone();
    let seed_count=|p,tool| block_drops_with(None,mature,&crop_def,p,Some(tool),&r,None,true)
        .iter().filter(|s|s.item==ITEM_SEEDS).map(|s|u32::from(s.count)).sum::<u32>();
    let target=(5..=10).flat_map(|x|(5..=9).map(move|z|IVec3::new(x,floor+1,z)))
        .find(|&p|seed_count(p,enchanted)>=seed_count(p,common)+2).ok_or("recorte")?;
    let land=target+IVec3::new(0,-1,0);
    w.set_block(land,FARMLAND);
    w.set_block(land+IVec3::new(2,0,0),WATER);
    w.set_block(target,mature);
    w.relight_positions(&[chunk]);
    let start=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+2.35);
    let pitch=-0.62;
    for (name,tool) in [("QA trigo enxada comum",common),("QA trigo Fortuna III",enchanted)] {
        let count=seed_count(target,tool);
        let mut s=SurvivalState::new();
        s.inventory.slots[0]=Some(tool);
        let entry=create_world_entry(&out.join("mundos"),name,seed,GameMode::Survival.name())?;
        save_game(&w,&PlayerSave::new(start,0.,pitch,start,s),&HashMap::new(),&entry.save_path)?;
        let mut opened=load_game(&entry.save_path)?;
        let mut p=opened.player.take().unwrap();
        assert_eq!(p.survival.inventory.held(),Some(tool));
        let mut eye=Player::new(p.pos);
        eye.pitch=p.pitch;
        let hit=raycast(&opened.world,eye.eye(),eye.look_dir(),6.).ok_or("trigo está fora da mira")?;
        assert_eq!(hit.block,target);
        assert_eq!(hit.id,mature);
        let mut drops:Vec<_>=block_drops_with(None,hit.id,opened.world.registry.get(hit.id),hit.block,p.survival.inventory.held(),&r,None,true)
            .into_iter().map(|stack| DroppedItem::from_block(stack,hit.block)).collect();
        opened.world.set_block(target,AIR);
        let collect=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+0.5);
        for _ in 0..30 {
            update_drops(&mut drops,&opened.world,collect,&mut p.survival.inventory,&r,0.05);
        }
        assert!(drops.is_empty());
        assert_eq!(p.survival.inventory.count_plain_item(ITEM_WHEAT),1);
        assert_eq!(p.survival.inventory.count_plain_item(ITEM_SEEDS),count);
        assert!(plant_seeds(&mut opened.world,target));
        assert!(p.survival.inventory.remove_plain_item(ITEM_SEEDS,1));
        let check=out.join("verificacao-interna.dvxl");
        save_game(&opened.world,&p,&HashMap::new(),&check)?;
        let after=load_game(&check)?;
        assert_eq!(after.world.get_block(target),wheat_block(0));
        let inventory=after.player.unwrap().survival.inventory;
        assert_eq!(inventory.count_plain_item(ITEM_SEEDS),count-1);
        assert_eq!(inventory.count_plain_item(ITEM_WHEAT),1);
        std::fs::remove_file(check)?;
        println!("{name} mira em {:?}: 1 trigo e {count} sementes coletados, replantou uma e reabriu no estágio 0 com {} sementes.",target,count-1);
    }
    Ok(())
}
