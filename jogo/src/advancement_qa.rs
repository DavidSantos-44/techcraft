//! Bancada de avanços: dois marcadores próprios + raiz explícita.
//! Nada é ativado em mundos do usuário sem esta sala descartável.
use crate::{advancement::{Progress,split_qa_save},save::{SaveGame,SaveError}};
use std::path::{Path,PathBuf};
pub const ROOT_ENV:&str="TECHCRAFT_QA_AVANCOS";
pub const ROOT_MARKER:&str="qa-avancos-root.txt";
pub const WORLD_MARKER:&str="qa-avancos-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA AVANCOS ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA AVANCOS WORLD 1\n";

pub fn sign_new(root:&Path,path:&Path)->std::io::Result<()>{
    use std::{io::Write,fs::OpenOptions};
    let mut r=OpenOptions::new().write(true).create_new(true).open(root.join(ROOT_MARKER))?;
    r.write_all(ROOT_MAGIC)?;
    let dir=path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let mut f=OpenOptions::new().write(true).create_new(true).open(dir.join(WORLD_MARKER))?;
    f.write_all(WORLD_MAGIC)
}
pub fn is_qa_save(root:&Path,path:&Path)->bool{
    let (Ok(root),Ok(path))=(root.canonicalize(),path.canonicalize())else{return false;};
    if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE){return false;}
    let Some(dir)=path.parent()else{return false;};
    if dir.parent()!=Some(root.join("mundos").as_path())||!path.starts_with(&root){return false;}
    let matches=|file:PathBuf,magic:&[u8]|std::fs::metadata(&file).is_ok_and(|m|m.is_file()&&m.len()==magic.len()as u64)&&
        std::fs::read(file).ok().as_deref()==Some(magic);
    matches(root.join(ROOT_MARKER),ROOT_MAGIC)&&matches(dir.join(WORLD_MARKER),WORLD_MAGIC)
}
pub struct Session {
    root:PathBuf,
    path:PathBuf,
    pub progress:Progress,
}
impl Session{
    pub fn open(root:&Path,path:&Path)->Result<(Self,SaveGame),SaveError>{
        if !is_qa_save(root,path){return Err(SaveError::CorruptChunk);}
        let bytes=std::fs::read(path)?;
        let(base,progress)=split_qa_save(&bytes)?;
        let game=crate::save::game_from_bytes(&base)?;
        if game.player.is_none(){return Err(SaveError::CorruptChunk);}
        Ok((Self{root:root.canonicalize()?,path:path.canonicalize()?,progress},game))
    }
    pub fn persist(&self,path:&Path,base:Vec<u8>)->Result<(),SaveError>{
        if path.canonicalize()?!=self.path||!is_qa_save(&self.root,path){return Err(SaveError::CorruptChunk);}
        crate::save::save_advancement_qa(&self.root,path,base,&self.progress)
    }
}
