//! Creates exactly one NEW disposable fixture; no user saves/asset access.
use jogo_voxel::{block::{GOLD_BLOCK,EMERALD_BLOCK,DIAMOND_BLOCK,STONE},
    world::World,chunk::{Chunk,ChunkPos},math::{Vec3,IVec3},save::{self,PlayerSave},
    survival::SurvivalState,item::{ItemRegistry,ItemStack,ITEM_ENDER_PEARL},shell::{self,WorldEntry}};
use std::{path::PathBuf,io::Write};
fn create(path:&std::path::Path,bytes:&[u8])->std::io::Result<()>{
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;f.sync_all()
}
fn real(path:&std::path::Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(path)else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=PathBuf::from(std::env::args_os().nth(1).ok_or("root QA ausente")?);
    if !root.is_absolute()||root.file_name().and_then(|n|n.to_str())!=Some("qa-end-nativo")
        ||!real(&root,true)||!real(&root.join("mundos"),true)||!real(&root.join("atualizador.txt"),false)
        ||!real(&root.join("techcraft-geral-root.txt"),false)
        ||std::fs::read_to_string(root.join("atualizador.txt"))?.trim()!="off"
        ||!std::fs::read_to_string(root.join("techcraft-geral-root.txt"))?.lines().any(|l|l=="mode=T"){
        return Err("root QA inválido".into());
    }
    let seed=910121u64;let slug="qa-pearl-clock";
    let dir=root.join("mundos").join(slug);
    if std::fs::symlink_metadata(root.join("qa-pearl-root.txt")).is_ok()||std::fs::symlink_metadata(&dir).is_ok(){
        return Err("fixture QA já existe; não sobrescrever".into());
    }
    std::fs::create_dir(&dir)?;
    let mut w=World::new(seed);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    for(p,b)in [(IVec3::new(1,141,1),GOLD_BLOCK),(IVec3::new(2,141,1),EMERALD_BLOCK),(IVec3::new(3,141,1),DIAMOND_BLOCK)]{w.set_block_quiet(p,b);}
    for x in 0..16{for z in 0..16{w.set_block_quiet(IVec3::new(x,79,z),STONE);}}
    for z in 1..5{for y in 80..85{w.set_block_quiet(IVec3::new(8,y,z),STONE);}}
    let pos=Vec3::new(2.5,80.,2.5);
    let mut s=SurvivalState::new();s.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_ENDER_PEARL,3));
    let player=PlayerSave::new(pos,-std::f32::consts::FRAC_PI_2,0.,pos,s);
    let bytes=save::game_to_bytes(&w,Some(&player),&std::collections::HashMap::new());
    let path=dir.join(shell::WORLD_SAVE_FILE);create(&path,&bytes)?;
    shell::write_world_meta(&WorldEntry{name:"QA Pérola: voo e teleporte".into(),slug:slug.into(),dir:dir.clone(),save_path:path,
        seed:Some(seed),mode:Some("survival".into()),size_bytes:bytes.len()as u64,modified_unix:None})?;
    create(&root.join("qa-pearl-root.txt"),b"TECHCRAFT QA PEARL ROOT 1\n")?;
    create(&dir.join("qa-pearl-world.txt"),b"TECHCRAFT QA PEARL ROOM 1\n")?;
    println!("PEARL_RUNTIME_STAGE_OK seed=910121 source_items=3 new_room=1");
    Ok(())
}
