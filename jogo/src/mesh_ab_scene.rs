//! Cena descartável e determinística para comparar a malha do App no PC.
//! O launcher copia a mesma imagem de save para duas raízes novas.
use crate::{block::{AIR,GLASS,GOLD_BLOCK,STONE},chunk::{ChunkPos,WORLD_HEIGHT,WORLD_MIN_Y},
    item::{ItemRegistry,ItemStack}, math::{IVec3,Vec3},save::{load_game,save_game,PlayerSave},
    shell::{create_world_entry,list_worlds,WorldEntry},survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,fs,path::{Path,PathBuf}};

pub const SEED:u64=7;
pub const NAME:&str="QA Malha AB";
pub const MARKER:&str="malha-ab.qa";
pub const REPORT:&str="resultado-malha.txt";
pub const ROUNDS:usize=12;
pub const POS:ChunkPos=ChunkPos{x:0,z:0};

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Scene {pub edit:IVec3,pub camera:Vec3,pub yaw:f32,pub pitch:f32}
impl Scene {
    pub fn new()->Self {
        let y=(4..=12).flat_map(|x|(4..=14).map(move |z|crate::generation::terrain_height(SEED,x,z))).max().unwrap()+3;
        assert!((2..WORLD_HEIGHT-3).contains(&y));
        Self{edit:IVec3::new(8,y,8),camera:Vec3::new(8.5,y as f32,12.5),yaw:0.,pitch:-0.27}
    }
    pub fn marker(self)->String {
        format!("TECHCRAFT_MESH_AB_QA_1\nseed={SEED}\nedit={},{},{}\n",self.edit.x,self.edit.y,self.edit.z)
    }
    pub fn f3_y(self)->i32 {self.edit.y+WORLD_MIN_Y}
}
impl Default for Scene {fn default()->Self{Self::new()}}

fn real(path:&Path,dir:bool)->bool {
    let Ok(meta)=fs::symlink_metadata(path) else{return false;};
    if meta.file_type().is_symlink() || (dir && !meta.is_dir()) || (!dir && !meta.is_file()) {return false;}
    #[cfg(windows)]
    {use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return false;}}
    true
}

pub fn checked_root(root:&Path)->Result<(PathBuf,WorldEntry),String> {
    if !real(root,true) || !real(&root.join(MARKER),false) || !real(&root.join("mundos"),true)
        || !real(&root.join("atualizador.txt"),false)
        || fs::read_to_string(root.join("atualizador.txt")).ok().as_deref().map(str::trim)!=Some("off")
        || fs::read_to_string(root.join(MARKER)).ok().as_deref()!=Some(Scene::new().marker().as_str())
    {return Err("raiz/assinatura/atualizador da bancada inválidos".into());}
    let root=fs::canonicalize(root).map_err(|e|e.to_string())?;
    if fs::symlink_metadata(root.join(REPORT)).is_ok() {return Err("bancada já medida; prepare uma cópia nova".into());}
    let worlds=root.join("mundos");
    for child in fs::read_dir(&worlds).map_err(|e|e.to_string())? {
        let child=child.map_err(|e|e.to_string())?.path();
        if !real(&child,true) {return Err("entrada não é pasta real".into());}
    }
    let mut entries=list_worlds(&worlds);
    if entries.len()!=1 {return Err("a bancada exige um único mundo descartável".into());}
    let entry=entries.pop().unwrap();
    if entry.name!=NAME || entry.seed!=Some(SEED) || !real(&entry.dir,true) || !real(&entry.save_path,false)
        || fs::canonicalize(&entry.dir).ok().as_deref().and_then(Path::parent)!=Some(worlds.as_path())
    {return Err("entrada da bancada não corresponde à assinatura".into());}
    Ok((root,entry))
}

pub fn prepare_fresh(root:&Path)->Result<Scene,Box<dyn std::error::Error>> {
    fs::create_dir(root)?; // nunca sobrescreve uma pasta existente
    let scene=Scene::new();let mut world=World::new(SEED);
    world.generate_area(POS,2);
    for x in 4..=12 {for z in 4..=14 {
        world.set_block_quiet(IVec3::new(x,scene.edit.y-1,z),STONE);
        for y in scene.edit.y..=scene.edit.y+3 {world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    world.set_block_quiet(scene.edit+IVec3::new(0,-1,0),GOLD_BLOCK);
    world.set_block_quiet(scene.edit,AIR);
    world.relight_chunk(POS);
    let mut s=SurvivalState::new();s.mode=GameMode::Creative;
    // GLASS é bloco padrão da paleta criativa. Usa registro para portar o item.
    let items=ItemRegistry::new();
    let item=items.item_for_block(GLASS).ok_or("vidro fora do registro")?;
    s.inventory.slots[0]=Some(ItemStack::new(&items,item,64));
    let player=PlayerSave::new(scene.camera,scene.yaw,scene.pitch,scene.camera,s);
    let entry=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Creative.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.player.as_ref(),Some(&player));
    assert_eq!(loaded.world.get_block(scene.edit),AIR);
    assert_eq!(loaded.world.get_block(scene.edit+IVec3::new(0,-1,0)),GOLD_BLOCK);
    fs::write(root.join("atualizador.txt"),"off\n")?;
    fs::write(root.join(MARKER),scene.marker())?;
    assert!(checked_root(root).is_ok());
    Ok(scene)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mesh_ab_scene_fresh_save_guard(){
        let base=std::env::temp_dir().join(format!("techcraft-malha-scene-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&base).unwrap();
        let root=base.join("A");
        assert!(checked_root(&root).is_err());
        let scene=prepare_fresh(&root).unwrap();
        let (_,entry)=checked_root(&root).unwrap();
        let bytes=fs::read(&entry.save_path).unwrap();
        assert!(prepare_fresh(&root).is_err());
        assert_eq!(fs::read(&entry.save_path).unwrap(),bytes);
        let loaded=load_game(&entry.save_path).unwrap();
        assert_eq!(loaded.player.as_ref().unwrap().pos,scene.camera);
        assert_eq!(loaded.world.get_block(scene.camera.block_pos()),AIR);
        assert_eq!(loaded.world.get_block(scene.edit),AIR);
        fs::write(root.join(MARKER),"wrong").unwrap();
        assert!(checked_root(&root).is_err());
        fs::write(root.join(MARKER),scene.marker()).unwrap();
        fs::write(root.join("atualizador.txt"),"on").unwrap();
        assert!(checked_root(&root).is_err());
        fs::write(root.join("atualizador.txt"),"off").unwrap();
        fs::write(root.join(REPORT),"old result").unwrap();
        assert!(checked_root(&root).is_err());
        assert_eq!(fs::read(&entry.save_path).unwrap(),bytes);
        fs::remove_dir_all(base).unwrap();
        println!("MESH_AB_SCENE_GUARD_OK fresh=1 existing_refused=1 marker_refused=1 updater_refused=1 report_refused=1 save_unchanged=1");
    }
}
