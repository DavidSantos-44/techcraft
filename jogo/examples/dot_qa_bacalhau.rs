use jogo_voxel::{
    block::{AIR,STONE,WATER},chunk::ChunkPos,cod::{CodFleet,submerged},generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BUCKET,ITEM_COD_BUCKET,ITEM_WATER_BUCKET},math::{IVec3,Vec3},
    physics::Player,save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_bacalhau <pasta-nova>")?);
    if args.next().is_some() {return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=9;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..15 {for z in 4..14 {
        w.set_block_quiet(IVec3::new(x,140,z),STONE);
        for y in 141..=147 {w.set_block_quiet(IVec3::new(x,y,z),AIR);}
        let well=((5..=9).contains(&x)||(11..=13).contains(&x))&&(6..=10).contains(&z);
        w.set_block_quiet(IVec3::new(x,141,z),if well{WATER}else{STONE});
    }}
    let a=IVec3::new(8,141,8);
    let b=IVec3::new(12,141,8);
    w.relight_positions(&[cp]);
    let reg=ItemRegistry::new();
    let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_COD_BUCKET,1));
    let mut fish=CodFleet::default();
    assert!(fish.release_selected(&mut w,&mut s.inventory,&reg,a).is_some());
    s.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_WATER_BUCKET,1));
    assert!(w.set_cod_records(&fish.archive()));
    let pos=Vec3::new(8.5,142.0,11.15);
    let mut player=Player::new(pos);
    let target=fish.records().next().ok_or("sem peixe inicial")?.pos+Vec3::new(0.0,0.12,0.0);
    let look=target-player.eye();
    player.pitch=look.y.atan2(-look.z);
    let output=PlayerSave::new(pos,0.0,player.pitch,pos,s);
    let entry=create_world_entry(&out.join("mundos"),"QA bacalhau e balde",seed,GameMode::Survival.name())?;
    save_game(&w,&output,&HashMap::new(),&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;
    let mut back=loaded.world;
    let mut inv=loaded.player.ok_or("sem jogador")?.survival.inventory;
    assert!(fish.restore(&back.take_cod_records()));
    assert!(fish.capture_selected(&back,&mut inv,&reg,player.eye(),player.look_dir()).is_some());
    assert_eq!(inv.held().unwrap().item,ITEM_COD_BUCKET);
    assert!(fish.capture_selected(&back,&mut inv,&reg,player.eye(),player.look_dir()).is_none());
    assert_eq!(fish.release_selected(&mut back,&mut inv,&reg,b).ok_or("destino invalido")?.changed,None);
    assert_eq!(inv.held().unwrap().item,ITEM_BUCKET);
    assert!(back.set_cod_records(&fish.archive()));
    let check=out.join("bacalhau-qa.sav");
    let mut after = output;
    after.survival.inventory = inv;
    save_game(&back,&after,&HashMap::new(),&check)?;
    let loaded = load_game(&check)?;
    let restored = loaded.world;
    assert_eq!(loaded.player.ok_or("sem jogador ao reabrir")?.survival.inventory.held().unwrap().item,ITEM_BUCKET);
    assert_eq!(restored.cod_records().len(),1);
    let p=restored.cod_records()[0].pos;
    assert!(p.x>=12.0 && submerged(&restored,p));
    println!("QA bacalhau: capturou 1 e não duplicou, soltou 1 no tanque cheio, balde vazio, reabriu 1 peixe na água.");
    Ok(())
}
