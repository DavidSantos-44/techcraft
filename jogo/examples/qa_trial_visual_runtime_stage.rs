//! New disposable T-shaped source only; exact four output files.
use jogo_voxel::{omen_stage_qa as q,shell};
use std::{path::{Path,PathBuf},fs,io::Write};
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=fs::symlink_metadata(p)else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn create(p:&Path,bytes:&[u8])->std::io::Result<()>{let mut f=fs::OpenOptions::new().write(true).create_new(true).open(p)?;f.write_all(bytes)?;f.sync_all()}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let root=PathBuf::from(args.next().ok_or("root QA ausente")?);if args.next().is_some(){return Err("somente raiz QA nova".into());}
    if !root.is_absolute()||root.file_name().and_then(|n|n.to_str())!=Some("qa-end-nativo")||!real(&root,true)||!real(&root.join("mundos"),true)
        ||!real(&root.join("atualizador.txt"),false)||!real(&root.join("techcraft-geral-root.txt"),false)
        ||fs::read(root.join("atualizador.txt"))?!=b"off\n"||fs::read(root.join("techcraft-geral-root.txt"))?!=b"TECHCRAFT GERAL ROOT 1\nmode=T\n"{
        return Err("root temporária QA T inválida".into());
    }
    let dir=root.join("mundos").join(q::VISUAL_SLUG);if fs::symlink_metadata(&dir).is_ok()||fs::symlink_metadata(root.join(q::VISUAL_ROOT_MARKER)).is_ok(){return Err("fixture existente; não sobrescrever".into());}
    let fixture=q::build_visual14_playable()?;fs::create_dir(&dir)?;
    create(&dir.join(shell::WORLD_SAVE_FILE),&fixture.bytes)?;
    create(&dir.join(shell::WORLD_META_FILE),format!("# Mundo do jogo voxel do David\nname=QA agouro visual 14\nseed={}\nmode=survival\n",q::SEED).as_bytes())?;
    create(&root.join(q::VISUAL_ROOT_MARKER),q::VISUAL_ROOT_MAGIC)?;create(&dir.join(q::VISUAL_WORLD_MARKER),q::VISUAL_WORLD_MAGIC)?;
    let l=fixture.layout;println!("TRIAL_VISUAL_RUNTIME_STAGE_OK seed={} bottles={} milk={} villagers={} red_steps={} blue_steps={} ladder={} new_room=1 stone=16 glass=16 ordinary_keys=2 ominous_keys=2",q::SEED,q::BOTTLES,q::MILK,fixture.villagers,l.red.len(),l.blue.len(),l.neutral.y-l.shaft.y+2);
    println!("TRIAL_VISUAL_ROUTE neutral={:?} raid={:?} yellow_landing={:?} trial={:?}",l.neutral,l.raid,l.landing,l.trial);Ok(())
}
