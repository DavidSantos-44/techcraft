use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    alchemy::{brew_step,BrewingStandState},block::{AIR,BREWING_STAND,STONE},chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BLAZE_POWDER,ITEM_SUGAR,ITEM_WATER_BOTTLE,ITEM_NETHER_WART},math::{IVec3,Vec3},
    physics::Player,raycast::raycast,save::{load_game,save_game_extras,PlayerSave,SaveExtras},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};

fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_pocao_troca <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut world=World::new(seed);
    world.insert_chunk(generate_chunk(seed,chunk));
    let floor=(5..=11).flat_map(|x|(5..=11).map(move |z|(x,z)))
        .map(|(x,z)|world.surface_height(x,z)).max().unwrap()+3;
    for x in 5..=11 {for z in 5..=11 {for y in floor..=floor+4 {
        world.set_block_quiet(IVec3::new(x,y,z),if y==floor {STONE}else{AIR});
    }}}
    let table=IVec3::new(8,floor+1,7);
    world.set_block(table,BREWING_STAND);
    world.relight_positions(&[chunk]);
    let items=ItemRegistry::new();
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_SUGAR,1));
    state.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_BLAZE_POWDER,1));
    let base=brew_step(ITEM_WATER_BOTTLE,ITEM_NETHER_WART).unwrap();
    let mut stand=BrewingStandState::new();
    stand.bottles[0]=Some(ItemStack::new(&items,base,1));
    stand.fuel=Some(ItemStack::new(&items,ITEM_BLAZE_POWDER,1));
    let brewing=HashMap::from([(table,stand)]);
    let start=Vec3::new(8.5,(floor+1) as f32,9.6);
    let pitch=-0.48;
    let furnaces=HashMap::new();
    let chests=HashMap::new();
    let buttons=HashMap::new();
    let enchanting=HashMap::new();
    let anvils=HashMap::new();
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,
        enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:None,
        structures:None,brewing:Some(&brewing),wither:None,beacons:None};
    let entry=create_world_entry(&out.join("mundos"),"QA troca de ingrediente da poção",seed,GameMode::Survival.name())?;
    save_game_extras(&world,&PlayerSave::new(start,0.,pitch,start,state),&extras,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let p=back.player.unwrap();
    let mut body=Player::new(p.pos);
    body.pitch=p.pitch;
    assert_eq!(raycast(&back.world,body.eye(),body.look_dir(),6.).unwrap().block,table);
    assert_eq!(p.survival.mode,GameMode::Survival);
    assert_eq!(p.survival.inventory.count_item(ITEM_SUGAR),1);
    assert_eq!(p.survival.inventory.count_item(ITEM_BLAZE_POWDER),1);
    let replay=back.brewing[&table];
    assert_eq!(replay.bottles[0].unwrap().item,base);
    assert_eq!(replay.fuel.unwrap().count,1);
    assert_eq!(replay.brew_remaining,0.0);
    assert!(replay.ingredient.is_none());
    println!("QA reabriu de frente para o suporte abastecido, pronto para comparar açúcar e pó de blaze.");
    Ok(())
}
