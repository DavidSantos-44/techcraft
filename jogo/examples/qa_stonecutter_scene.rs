//! Disposable process-proof scene. No station IDs exist before actual T auth.
use jogo_voxel::{stonecutter_station_qa as qa,world::World,chunk::{Chunk,ChunkPos},math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_IRON_INGOT,ITEM_STONE,ITEM_WOODEN_PICKAXE},survival::{SurvivalState,GameMode},save::{self,PlayerSave}};
fn main(){
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).expect("disposable root argument"));
    assert!(!root.exists(),"fresh QA root required");
    assert!(!qa::active());
    std::fs::create_dir_all(root.join("mundos")).unwrap();
    let entry=jogo_voxel::shell::create_world_entry(&root.join("mundos"),"QA Cortador Pedra",qa::SEED,GameMode::Survival.name()).unwrap();
    assert_eq!(entry.slug,"qa-cortador-pedra");
    let mut w=World::new(qa::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    for y in 89..=95{for x in 0..16{for z in 0..16{let p=IVec3::new(x,y,z);w.set_block_quiet(p,qa::room_block(p));}}}
    assert!(qa::room_valid(&w));
    let items=ItemRegistry::new();assert!(items.get(qa::ITEM).is_none());let mut player=SurvivalState::new();player.mode=GameMode::Survival;
    for (i,id,count) in [(0,ITEM_IRON_INGOT,8),(1,ITEM_STONE,24),(2,ITEM_WOODEN_PICKAXE,1)]{player.inventory.slots[i]=Some(ItemStack::new(&items,id,count));}
    let pos=Vec3::new(3.5,90.,10.5);
    save::save_game(&w,&PlayerSave::new(pos,0.,0.,pos,player),&Default::default(),&entry.save_path).unwrap();
    std::fs::write(root.join("qa-stonecutter-root.txt"),"TECHCRAFT STONECUTTER QA RUNTIME 1\n").unwrap();
    std::fs::write(entry.dir.join("qa-stonecutter-world.txt"),"TECHCRAFT STONECUTTER QA ROOM 1\n").unwrap();
    std::fs::write(root.join("atualizador.txt"),"off\n").unwrap();
    assert!(save::game_from_bytes(&std::fs::read(&entry.save_path).unwrap()).is_ok());
    println!("STONECUTTER_SCENE_READY legacy=1 room=1 item_registered=0");
}
