//! Private positional composter QA snapshot. Tests and authenticated
//! dedicated process probe only; no normal App ownership or menu entry.
//! No save-version increment or parser dispatch for normal worlds.
use crate::{block::{AIR,COMPOSTER},composter::{Attempt,State},dimension::Dimension,
    item::{ItemRegistry,ItemStack},math::{IVec3,Vec3},save,world::World,updater::sha256_hex};
const MAGIC:&[u8;4]=b"CPQ1";
const SEED:u64=291213;
const AT:IVec3=IVec3::new(5,160,5);
const MARK:IVec3=IVec3::new(1,160,1);
const MAX:usize=16*1024*1024;
struct Scene { world:World, state:Option<State>, player:save::PlayerSave }
impl Scene {
    fn world_valid(w:&World)->bool {
        w.seed==SEED&&w.dimension==Dimension::Overworld&&w.is_resident(AT)&&w.is_resident(MARK)
            &&w.get_block(MARK)==crate::block::DIAMOND_BLOCK
            &&matches!(w.get_block(AT),AIR|COMPOSTER)
    }
    fn fresh()->Self {
        let mut world=World::new(SEED);
        world.set_block_quiet(MARK,crate::block::DIAMOND_BLOCK);
        world.set_block_quiet(AT,COMPOSTER);
        let mut survival=crate::survival::SurvivalState::new();
        let registry=ItemRegistry::new();
        survival.inventory.slots[4]=Some(ItemStack{name:crate::item::ItemName::new("QA fonte"),..ItemStack::new(&registry,crate::item::ITEM_SEEDS,3)});
        for i in 5..11{survival.inventory.slots[i]=Some(ItemStack::new(&registry,crate::item::ITEM_CAKE,1));}
        let pos=Vec3::new(5.5,162.,5.5);
        let player=save::PlayerSave::new(pos,0.,0.,pos,survival);
        Self{world,state:Some(State::default()),player}
    }
    fn remove(&mut self)->bool {
        if self.state.is_none()||self.world.get_block(AT)!=COMPOSTER{return false;}
        self.world.set_block(AT,AIR);
        if self.world.get_block(AT)!=AIR{return false;}
        self.state=None;true
    }
    fn place(&mut self)->bool {
        if self.state.is_some()||!self.world.is_resident(AT)||self.world.get_block(AT)!=AIR{return false;}
        self.world.set_block(AT,COMPOSTER);
        if self.world.get_block(AT)!=COMPOSTER{return false;}
        self.state=Some(State::default());true
    }
    fn insert(&mut self,index:usize,reg:&ItemRegistry,roll:impl FnOnce()->f64)->Attempt {
        let Some(state)=self.state.as_mut()else{return Attempt::Refused;};
        let Some(slot)=self.player.survival.inventory.slots.get_mut(index)else{return Attempt::Refused;};
        state.insert_item(&self.world,AT,slot,reg,roll)
    }
    fn tick(&mut self)->bool {self.state.as_mut().is_some_and(State::tick)}
    fn native(&self)->Vec<u8>{save::game_to_bytes(&self.world,Some(&self.player),&std::collections::HashMap::new())}
    fn encode(&self)->Option<Vec<u8>> {
        if !Self::world_valid(&self.world)||self.state.is_some()!=(self.world.get_block(AT)==COMPOSTER){return None;}
        let inner=self.native();
        if inner.len()>MAX{return None;}
        let Some(state)=self.state.filter(|s|s.level()!=0)else{return Some(inner);};
        let mut data=Vec::new();data.extend_from_slice(MAGIC);
        data.extend_from_slice(&(inner.len() as u32).to_le_bytes());
        data.extend_from_slice(&[state.level(),state.pending_ticks()]);
        for x in [AT.x,AT.y,AT.z]{data.extend_from_slice(&x.to_le_bytes());}
        data.extend_from_slice(&inner);
        data.extend_from_slice(sha256_hex(&data).as_bytes());Some(data)
    }
    fn open(data:&[u8])->Option<Self>{
        if data.len()>MAX+86{return None;}
        let (inner,state)=if data.starts_with(MAGIC){
            let n=u32::from_le_bytes(data.get(4..8)?.try_into().ok()?) as usize;
            if n>MAX||data.len()!=22+n+64||sha256_hex(&data[..22+n]).as_bytes()!=&data[22+n..]{return None;}
            let state=State::checked(data[8],data[9])?;
            if state.level()==0{return None;}
            let pos=IVec3::new(i32::from_le_bytes(data[10..14].try_into().ok()?),i32::from_le_bytes(data[14..18].try_into().ok()?),i32::from_le_bytes(data[18..22].try_into().ok()?));
            if pos!=AT{return None;}
            (&data[22..22+n],Some(state))
        }else{(data,None)};
        let game=save::game_from_bytes(inner).ok()?;
        let world=game.world;let player=game.player?;
        if player.survival.mode!=crate::survival::GameMode::Survival{return None;}
        if !Self::world_valid(&world){return None;}
        let state=match world.get_block(AT){COMPOSTER=>Some(state.unwrap_or_default()),AIR if state.is_none()=>None,_=>return None};
        let scene=Self{world,state,player};(scene.native()==inner).then_some(scene)
    }
}
#[cfg(test)]
mod tests{
    use super::*;

    #[test]
    fn composter_java_scene_positional_archive() {
        let reg=ItemRegistry::new();let mut scene=Scene::fresh();
        let base=scene.encode().unwrap();assert_eq!(base,scene.native());
        let source=scene.player.survival.inventory.slots[4].unwrap();
        assert_eq!(scene.insert(4,&reg,||panic!("first draw")),Attempt::Accepted{raised:true});
        assert_eq!(scene.insert(4,&reg,||0.99),Attempt::Accepted{raised:false});
        assert_eq!(scene.player.survival.inventory.slots[4],Some(ItemStack{count:1,..source}));
        for i in 5..11{
            assert_eq!(scene.insert(i,&reg,||0.99),Attempt::Accepted{raised:true});assert!(scene.player.survival.inventory.slots[i].is_none());
        }
        for _ in 0..9{assert!(!scene.tick());}
        let mid=scene.encode().unwrap();assert!(mid.starts_with(MAGIC));assert!(save::world_from_bytes(&mid).is_err());
        let mut opened=Scene::open(&mid).unwrap();assert_eq!(opened.state,State::checked(7,11));assert_eq!(opened.player.survival.inventory.slots[4],Some(ItemStack{count:1,..source}));assert_eq!(opened.encode().unwrap(),mid);
        for _ in 0..10{assert!(!opened.tick());}assert!(opened.tick());
        let ready=opened.encode().unwrap();let mut opened=Scene::open(&ready).unwrap();assert_eq!(opened.state,State::checked(8,0));assert_eq!(opened.player.survival.inventory.slots[4],Some(ItemStack{count:1,..source}));assert_eq!(opened.encode().unwrap(),ready);
        assert!(opened.remove());let removed=opened.encode().unwrap();assert!(!removed.starts_with(MAGIC));assert_eq!(removed,opened.native());
        let mut opened=Scene::open(&removed).unwrap();assert!(opened.state.is_none());assert!(opened.place());assert_eq!(opened.state,Some(State::default()));
        assert_eq!(opened.encode().unwrap(),opened.native());
        let mut modified=mid.clone();modified[8]=8;assert!(Scene::open(&modified).is_none());
        let mut modified=mid.clone();modified[10]^=1;let n=modified.len()-64;let hash=sha256_hex(&modified[..n]);modified[n..].copy_from_slice(hash.as_bytes());assert!(Scene::open(&modified).is_none());
        assert!(Scene::open(&mid[..mid.len()-1]).is_none());assert!(Scene::open(&save::world_to_bytes(&World::new(SEED+1))).is_none());
        println!("COMPOSTER_POSITIONAL_ARCHIVE_OK reopens=3 mid_ticks=11 ready=8 remove_reset=1 replaced_empty=1 legacy_exact=2 wrong_pos_refused=1 corrupt=2 wrong_world=1 ordinary_refused=1 new_versions=0 source_inventory_reopens=2");
    }
}

#[cfg(feature="qa-composter-room")]
mod runtime {
    use super::*;
    use std::{fs,io::Write,path::{Path,PathBuf}};
    const ROOT_MARK:&[u8]=b"TECHCRAFT QA COMPOSTER ROOT 1\n";
    const ROOM_MARK:&[u8]=b"TECHCRAFT QA COMPOSTER ENTITY 1\nseed=291213\n";
    fn real(path:&Path,dir:bool)->bool{
        let Ok(meta)=path.symlink_metadata()else{return false;};
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return false;}}
        !meta.file_type().is_symlink()&&if dir{meta.is_dir()}else{meta.is_file()}
    }
    fn exact(path:&Path,bytes:&[u8])->bool{real(path,false)&&fs::metadata(path).is_ok_and(|m|m.len()==bytes.len() as u64)&&fs::read(path).ok().as_deref()==Some(bytes)}
    fn authorized()->Option<PathBuf>{
        let root=crate::launch_root::authenticated_composter_root()?;
        let room=root.join("qa-composter-entity");let save=room.join("scene.cpq");
        if !real(root,true)||!real(&room,true)||!real(&save,false)||save.canonicalize().ok()?!=save
            ||!exact(&root.join("qa-composter-root.txt"),ROOT_MARK)||!exact(&room.join("qa-composter-room.txt"),ROOM_MARK){return None;}
        Some(save)
    }
    fn read(path:&Path)->Result<Vec<u8>,String>{
        if !real(path,false)||fs::metadata(path).map_err(|e|e.to_string())?.len()>(MAX+86)as u64{return Err("invalid size/path".into());}
        let data=fs::read(path).map_err(|e|e.to_string())?;if data.len()>MAX+86{return Err("invalid size".into());}Ok(data)
    }
    fn create(path:&Path,data:&[u8])->Result<(),String>{
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
        file.write_all(data).and_then(|_|file.sync_all()).map_err(|e|e.to_string())
    }
    pub fn prepare(root:&Path)->Result<(),String>{
        if !root.is_absolute()||root.exists()||root.symlink_metadata().is_ok(){return Err("new absolute destination required".into());}
        let parent=root.parent().ok_or("no parent")?;
        if !real(parent,true)||root.components().any(|part|matches!(part,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err("invalid parent".into());}
        let scene=Scene::fresh();let data=scene.encode().ok_or("fixture encoding")?;
        fs::create_dir(root).map_err(|e|e.to_string())?;
        let room=root.join("qa-composter-entity");fs::create_dir(&room).map_err(|e|e.to_string())?;
        create(&root.join("qa-composter-root.txt"),ROOT_MARK)?;
        create(&room.join("qa-composter-room.txt"),ROOM_MARK)?;
        create(&room.join("scene.cpq"),&data)?;
        println!("COMPOSTER_STAGE_OK seed=291213 files=3 native_empty=1 outside_menu=1");Ok(())
    }
    fn write(scene:&Scene,expected:&[u8])->Result<Vec<u8>,String>{
        let path=authorized().ok_or("scope refused")?;
        if read(&path)?!=expected{return Err("stale snapshot".into());}
        let bytes=scene.encode().ok_or("invalid state")?;
        if Scene::open(&bytes).and_then(|s|s.encode()).as_deref()!=Some(bytes.as_slice()){return Err("encode round trip".into());}
        let tmp=path.with_extension("cpq-tmp");
        create(&tmp,&bytes)?;
        let result=(||{if authorized().as_ref()!=Some(&path)||read(&path)?!=expected{return Err("stale scope".into());}fs::rename(&tmp,&path).map_err(|e|e.to_string())})();
        if result.is_err(){let _=fs::remove_file(&tmp);}result?;Ok(bytes)
    }
    pub fn process_probe()->Result<(),String>{
        let path=authorized().ok_or("exact authenticated T composter scope required")?;
        let original=read(&path)?;
        let mut scene=Scene::open(&original).ok_or("invalid fixture")?;
        if original!=Scene::fresh().encode().ok_or("fixture encode")?{return Err("fresh source only".into());}
        let reg=ItemRegistry::new();let source=scene.player.survival.inventory.slots[4].ok_or("missing source")?;
        assert_eq!(scene.insert(4,&reg,||panic!("first draw")),Attempt::Accepted{raised:true});
        assert_eq!(scene.insert(4,&reg,||0.99),Attempt::Accepted{raised:false});
        for i in 5..11{assert_eq!(scene.insert(i,&reg,||0.99),Attempt::Accepted{raised:true});}
        assert_eq!(scene.state,State::checked(7,20));for _ in 0..9{assert!(!scene.tick());}
        let mid=write(&scene,&original)?;assert!(save::game_from_bytes(&mid).is_err());
        assert!(write(&scene,&original).is_err()); // rejected stale write, file intact
        let mut scene=Scene::open(&read(&path)?).ok_or("mid reopen")?;
        assert_eq!(scene.state,State::checked(7,11));assert_eq!(scene.player.survival.inventory.slots[4],Some(ItemStack{count:1,..source}));
        for _ in 0..10{assert!(!scene.tick());}assert!(scene.tick());
        let ready=write(&scene,&mid)?;assert!(save::game_from_bytes(&ready).is_err());
        let mut scene=Scene::open(&read(&path)?).ok_or("ready reopen")?;
        assert_eq!(scene.state,State::checked(8,0));assert_eq!(scene.player.survival.inventory.slots[4],Some(ItemStack{count:1,..source}));
        assert!(scene.remove());let removed=write(&scene,&ready)?;assert_eq!(removed,scene.native());
        let mut scene=Scene::open(&read(&path)?).ok_or("removed reopen")?;
        assert!(scene.place());assert_eq!(scene.state,Some(State::default()));let empty=write(&scene,&removed)?;
        assert_eq!(empty,scene.native());assert_eq!(read(&path)?,empty);assert_ne!(empty,original);
        assert!(scene.player.survival.inventory.slots[5..11].iter().all(Option::is_none));
        println!("COMPOSTER_PROCESS_OK T=1 spent=8 failed_roll=1 ticks=20 physical_reopens=3 named_remainder=1 stale_refused=1 native_empty=1 ready_reader_refused=2 replace_reset=1 normal_menu=0 player_use=0");Ok(())
    }
}
#[cfg(feature="qa-composter-room")]
pub use runtime::{prepare,process_probe};
