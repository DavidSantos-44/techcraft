//! Validação cruzada com o leitor pré-baú. Use somente as fixtures
//! sintéticas produzidas por dot_qa_bau_leitor_antigo.
use jogo_voxel::{save::{game_from_bytes,save_version_of,world_to_bytes,save_world}};
use std::{env,fs,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let dir=PathBuf::from(env::args_os().nth(1).ok_or("diretório de fixtures de QA")?);
    let clean=fs::read(dir.join("antes-v22.sav"))?;
    assert_eq!(save_version_of(&clean),Some(22));
    let clean_world=game_from_bytes(&clean)?.world;
    assert_eq!(world_to_bytes(&clean_world),clean,"v22 sem poses precisa continuar byte-idêntico");
    let path=dir.join("protegido-v23.sav");
    let old=fs::read(dir.join("sem-protecao-v22.sav"))?;
    let prior=game_from_bytes(&old)?.world;
    let mut extra=path.as_os_str().to_os_string();extra.push(".v22.bak");
    let backup=PathBuf::from(extra);
    assert!(!path.exists() && !backup.exists(),"use uma pasta de fixture ainda não rodada");
    fs::write(&path,&old)?;
    save_world(&prior,&path)?;
    let marked=fs::read(&path)?;
    assert_eq!(save_version_of(&marked),Some(23));
    assert_eq!(fs::read(&backup)?,old);
    assert_eq!(marked.len(),old.len());
    assert_eq!(&marked[8..marked.len()-4],&old[8..old.len()-4]);
    let re=game_from_bytes(&marked)?.world;
    save_world(&re,&path)?;
    assert_eq!(fs::read(&path)?,marked);
    assert_eq!(fs::read(&backup)?,old);
    println!("novo leitor: v22 sem poses byte-idêntico; v22→v23 altera apenas header e CRC. Backup exato {} B; regravação estável.",old.len());
    Ok(())
}
