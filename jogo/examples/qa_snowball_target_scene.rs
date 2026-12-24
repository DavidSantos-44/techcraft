//! Fresh, process-only target fixture. No user/world or Java assets.
use jogo_voxel::{snowball_flight_qa as flight,snowball_target_qa as target,world::World,chunk::{Chunk,ChunkPos},math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_SNOWBALL,ItemName},survival::{SurvivalState,GameMode},save::{self,PlayerSave}};
fn main(){
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).expect("fresh target QA root"));
    assert!(!root.exists());std::fs::create_dir_all(root.join("mundos")).unwrap();
    let entry=jogo_voxel::shell::create_world_entry(&root.join("mundos"),"QA Bola de Neve",flight::SEED,GameMode::Survival.name()).unwrap();
    assert_eq!(entry.slug,flight::SLUG);
    let mut w=World::new(flight::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    for y in 80..=86{for x in 0..16{for z in 0..16{let p=IVec3::new(x,y,z);w.set_block_quiet(p,flight::room_block(p));}}}
    assert!(flight::room_valid(&w));let items=ItemRegistry::new();let mut player=SurvivalState::new();
    let mut snow=ItemStack::new(&items,ITEM_SNOWBALL,4);snow.name=ItemName::new("Neve QA");player.inventory.slots[0]=Some(snow);
    let pos=Vec3::new(2.5,81.,6.5);let p=PlayerSave::new(pos,-std::f32::consts::FRAC_PI_2,0.,pos,player);
    let bytes=save::game_to_bytes(&w,Some(&p),&Default::default());
    let ts=[target::Target::new(target::Origin::Blaze,Vec3::new(8.5,81.,6.5),0.,true).unwrap(),
        target::Target::new(target::Origin::Cow,Vec3::new(8.5,81.,9.5),0.,true).unwrap()];
    let bytes=target::wrap(&bytes,&ts,&items).unwrap();std::fs::write(&entry.save_path,bytes).unwrap();
    std::fs::write(root.join("qa-snowball-root.txt"),flight::ROOT_MAGIC).unwrap();
    std::fs::write(entry.dir.join("qa-snowball-world.txt"),flight::ROOM_MAGIC).unwrap();
    std::fs::write(root.join("qa-snowball-target-root.txt"),b"TECHCRAFT QA SNOWBALL TARGET ROOT 1\n").unwrap();
    std::fs::write(entry.dir.join("qa-snowball-target-world.txt"),b"TECHCRAFT QA SNOWBALL TARGET ROOM 1\n").unwrap();
    std::fs::write(root.join("atualizador.txt"),b"off\n").unwrap();
    println!("SNOWBALL_TARGET_SCENE_READY sbt1=1 room=1 fixed_targets=2 item4=1");
}
