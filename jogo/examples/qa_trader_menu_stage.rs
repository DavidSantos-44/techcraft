//! Prepares only a NEW disposable room inside a pre-existing T root.
//! An actual executable still needs authenticated T launch binding.
use jogo_voxel::{
    aldeia_zumbi::trader_menu_scope::*,
    block::{STONE,AIR},chunk::{Chunk,ChunkPos},item::{ItemRegistry,ItemStack,ITEM_EMERALD,ITEM_BOOK},
    math::{IVec3,Vec3},save::{self,PlayerSave},shell::{self,WorldEntry},
    survival::{GameMode,SurvivalState},world::World,
};
use std::{path::{Path,PathBuf},io::Write};
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn create(path:&Path,bytes:&[u8])->std::io::Result<()>{
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;f.sync_all()
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let root=PathBuf::from(args.next().ok_or("root T QA ausente")?);
    if args.next().is_some()||!root.is_absolute()||!real(&root,true)||!real(&root.join("mundos"),true)
        ||!real(&root.join("atualizador.txt"),false)||!real(&root.join("techcraft-geral-root.txt"),false)
        ||std::fs::read_to_string(root.join("atualizador.txt"))?.trim()!="off"
        ||!std::fs::read_to_string(root.join("techcraft-geral-root.txt"))?.lines().any(|l|l=="mode=T"){
        return Err("root T QA inválido".into());
    }
    let dir=root.join("mundos").join(SLUG);
    if std::fs::symlink_metadata(&dir).is_ok()||std::fs::symlink_metadata(root.join(ROOT_MARKER)).is_ok(){
        return Err("sala ou marcador já existe; não sobrescrever".into());
    }
    std::fs::create_dir(&dir)?;
    let cp=ChunkPos::new(0,0);let mut w=World::new(SEED);w.insert_chunk(Chunk::new(cp));
    for x in 2..=13{for z in 2..=13{for y in 140..=144{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    w.relight_chunk(cp);
    let trader=Vec3::new(8.5,141.,8.5);
    assert!(w.aldeia.chegar(trader,SEED));
    let feet=trader+Vec3::new(0.,0.,2.5);let reg=ItemRegistry::new();let mut state=SurvivalState::new();
    state.mode=GameMode::Survival;state.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_EMERALD,32));
    state.inventory.slots[2]=Some(ItemStack::new(&reg,ITEM_BOOK,1));
    let player=PlayerSave::new(feet,0.,0.,feet,state);
    let bytes=save::game_to_bytes(&w,Some(&player),&std::collections::HashMap::new());
    let path=dir.join(shell::WORLD_SAVE_FILE);create(&path,&bytes)?;
    shell::write_world_meta(&WorldEntry{name:"QA comerciante menu".into(),slug:SLUG.into(),dir:dir.clone(),save_path:path.clone(),
        seed:Some(SEED),mode:Some("survival".into()),size_bytes:bytes.len()as u64,modified_unix:None})?;
    let restored=save::load_game(&path)?;
    assert_eq!(restored.world.aldeia,w.aldeia);
    assert_eq!(restored.player.unwrap().survival.inventory.count_item(ITEM_EMERALD),32);
    create(&root.join(ROOT_MARKER),ROOT_MAGIC)?;create(&dir.join(ROOM_MARKER),ROOM_MAGIC)?;
    println!("G42_TRADER_MENU_STAGE_OK trader=1 llamas=2 emerald=32 legacy_alz1=1 markers=2 reopened=1");
    Ok(())
}
