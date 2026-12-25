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
    last_inventory:[Option<crate::item::ItemStack>;crate::advancement::PLAYER_INVENTORY_SLOTS],
    inventory_acc:f32,
    strongholds:[crate::math::IVec3;18],
    last_location:Option<(crate::dimension::Dimension,crate::math::IVec3,bool)>,
}
impl Session{
    pub fn open(root:&Path,path:&Path)->Result<(Self,SaveGame),SaveError>{
        if !is_qa_save(root,path){return Err(SaveError::CorruptChunk);}
        let bytes=std::fs::read(path)?;
        let(base,progress)=split_qa_save(&bytes)?;
        let game=crate::save::game_from_bytes(&base)?;
        let player=game.player.as_ref().ok_or(SaveError::CorruptChunk)?;
        let last_inventory=crate::advancement::InventorySnapshot::player_slots(&player.survival);
        let strongholds=crate::endgame::fortaleza::centros(game.base_seed);
        Ok((Self{root:root.canonicalize()?,path:path.canonicalize()?,progress,last_inventory,inventory_acc:0.,strongholds,last_location:None},game))
    }
    /// Detecta mudanças incluindo esvaziar e equipamento, a 20 Hz.
    /// Mutações transitórias entre amostras ainda não são listeners Java.
    pub fn inventory_changes(&mut self,player:&crate::survival::SurvivalState,registry:&crate::item::ItemRegistry,dt:f32,flush:bool)
        ->Option<(crate::advancement::InventorySnapshot,u64)>{
        if dt.is_finite()&&dt>0.{self.inventory_acc+=dt.min(0.25);}
        if !flush&&self.inventory_acc<0.05{return None;}
        self.inventory_acc=self.inventory_acc.rem_euclid(0.05);
        let slots=crate::advancement::InventorySnapshot::player_slots(player);
        let changed=slots.iter().zip(&self.last_inventory).enumerate().fold(0u64,|mask,(i,(now,old))|mask|(((now!=old)as u64)<<i));
        if changed==0{return None;}
        self.last_inventory=slots;
        Some((crate::advancement::InventorySnapshot::new(slots,registry),changed))
    }
    /// Reavalia quando o bloco, dimensão ou residência muda. Cache só
    /// para a sessão QA; não procura estrutura no disco nem no frame normal.
    /// Cadência Java de sampling ainda não homologada; evento detecta a
    /// entrada real nas peças geradas, inclusive depois de carregar chunk.
    pub fn entered_stronghold(&mut self,world:&crate::world::World,pos:crate::math::Vec3)->bool{
        if !pos.x.is_finite()||!pos.y.is_finite()||!pos.z.is_finite(){self.last_location=None;return false;}
        let block=pos.block_pos();let resident=world.is_resident(block);
        let current=(world.dimension,block,resident);
        if self.last_location==Some(current){return false;}self.last_location=Some(current);
        resident&&world.dimension==crate::dimension::Dimension::Overworld
            &&self.strongholds.iter().any(|&c|crate::endgame::stronghold_piece_contains(c,block))
    }
    pub fn persist(&self,path:&Path,base:Vec<u8>)->Result<(),SaveError>{
        if path.canonicalize()?!=self.path||!is_qa_save(&self.root,path){return Err(SaveError::CorruptChunk);}
        crate::save::save_advancement_qa(&self.root,path,base,&self.progress)
    }
}
