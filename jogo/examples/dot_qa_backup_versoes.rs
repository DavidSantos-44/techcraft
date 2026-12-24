use jogo_voxel::{
    block::{AIR,STONE,WATER},chunk::ChunkPos,cod::CodFleet,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BUCKET,ITEM_COD_BUCKET},math::{IVec3,Vec3},
    save::{load_game,save_game,save_version_of,version_backup_path,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,fs,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_backup_versoes <pasta-nova>")?);
    if args.next().is_some() {return Err("informe somente uma pasta nova".into());}
    fs::create_dir(&out)?;
    let seed=9;
    let chunk=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,chunk));
    for x in 4..=13 {for z in 4..=13 {
        w.set_block_quiet(IVec3::new(x,140,z),STONE);
        for y in 141..147 {w.set_block_quiet(IVec3::new(x,y,z),AIR);}
        let tank=(6..=10).contains(&x)&&(6..=10).contains(&z);
        w.set_block_quiet(IVec3::new(x,141,z),if tank {WATER}else{STONE});
    }}
    w.relight_positions(&[chunk]);
    let r=ItemRegistry::new();
    let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_COD_BUCKET,1));
    let p=Vec3::new(8.5,142.0,11.1);
    let player=PlayerSave::new(p,0.0,-0.56,p,s);
    let entry=create_world_entry(&out.join("mundos"),"QA backup do mundo",seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let before=fs::read(&entry.save_path)?;
    assert_eq!(save_version_of(&before),Some(16));
    let demo=out.join("migracao-qa.dvxl");
    fs::write(&demo,&before)?;
    let loaded=load_game(&demo)?;
    let mut world=loaded.world;
    let mut player=loaded.player.ok_or("save inicial sem jogador")?;
    let mut cod=CodFleet::default();
    cod.release_selected(&mut world,&mut player.survival.inventory,&r,IVec3::new(8,141,8))
        .ok_or("não soltou peixe no save de laboratório")?;
    assert!(world.set_cod_records(&cod.archive()));
    save_game(&world,&player,&HashMap::new(),&demo)?;
    let backup=version_backup_path(&demo,16);
    assert_eq!(fs::read(&backup)?,before);
    assert_eq!(save_version_of(&fs::read(&demo)?),Some(21));
    let loaded=load_game(&demo)?;
    let player=loaded.player.ok_or("save novo sem jogador")?;
    assert_eq!(player.survival.inventory.held().unwrap().item,ITEM_BUCKET);
    assert_eq!(loaded.world.cod_records().len(),1);
    save_game(&loaded.world,&player,&HashMap::new(),&demo)?;
    assert_eq!(fs::read(&backup)?,before);
    assert!(!version_backup_path(&demo,21).exists());
    println!("QA backup: v16→v21; cópia v16 idêntica, um peixe e balde vazio na reabertura; sem nova cópia ao salvar v21 novamente.");
    Ok(())
}
