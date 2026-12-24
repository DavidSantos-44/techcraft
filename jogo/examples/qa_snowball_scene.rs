//! Disposable plain DVXL input for authenticated process proof.
use jogo_voxel::{snowball_flight_qa as qa,world::World,chunk::{Chunk,ChunkPos},math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_SNOWBALL,ItemName},survival::{SurvivalState,GameMode},save::{self,PlayerSave}};
fn main(){
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).expect("fresh QA root"));
    assert!(!root.exists());std::fs::create_dir_all(root.join("mundos")).unwrap();
    let entry=jogo_voxel::shell::create_world_entry(&root.join("mundos"),"QA Bola de Neve",qa::SEED,GameMode::Survival.name()).unwrap();
    assert_eq!(entry.slug,qa::SLUG);
    let mut w=World::new(qa::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    for y in 80..=86{for x in 0..16{for z in 0..16{let p=IVec3::new(x,y,z);w.set_block_quiet(p,qa::room_block(p));}}}
    assert!(qa::room_valid(&w));let items=ItemRegistry::new();let mut player=SurvivalState::new();
    let mut snow=ItemStack::new(&items,ITEM_SNOWBALL,3);snow.name=ItemName::new("Neve QA");player.inventory.slots[0]=Some(snow);
    let pos=Vec3::new(2.5,81.,6.5);save::save_game(&w,&PlayerSave::new(pos,-std::f32::consts::FRAC_PI_2,0.,pos,player),&Default::default(),&entry.save_path).unwrap();
    std::fs::write(root.join("qa-snowball-root.txt"),qa::ROOT_MAGIC).unwrap();
    std::fs::write(entry.dir.join("qa-snowball-world.txt"),qa::ROOM_MAGIC).unwrap();
    let loaded=save::load_game(&entry.save_path).unwrap();
    assert!(qa::room_valid(&loaded.world));assert_eq!(loaded.player.unwrap().survival.inventory.slots[0],Some(snow));
    println!("PLAYER_SNOWBALL_SCENE_READY plain=1 room=1 named3=1 files=4 new_room=1");
}
