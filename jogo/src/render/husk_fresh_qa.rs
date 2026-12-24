//! Fresh-history certificate only. A signed T scene created now has no
//! inherited occupation. Reopening it cannot recreate that evidence.
use super::*;
use crate::husk::FreshBound;
pub(super) const SEED:u64=910122;
const SLUG:&str="qa-husk-regional-fresco";
const ROOT_MARKER:&str="qa-husk-fresh-root.txt";
const WORLD_MARKER:&str="qa-husk-fresh-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA HUSK FRESH ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA HUSK FRESH WORLD 1\n";
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,magic:&[u8])->bool{
    real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==magic.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(magic)
}
fn exact_dir(root:&Path,dir:&Path)->bool{
    let worlds=root.join("mundos");let expected=worlds.join(SLUG);
    real(root,true)&&real(&worlds,true)&&real(dir,true)&&marker(&root.join(ROOT_MARKER),ROOT_MAGIC)
        &&expected.canonicalize().ok().zip(dir.canonicalize().ok()).is_some_and(|(a,b)|a==b)
}
pub(super) struct Session{bound:Option<FreshBound>}
impl Session{
    pub(super) fn observe(&mut self,dt:f32,day:u64,phase:f32){
        if let Some(bound)=self.bound.as_mut(){bound.observe(dt,day,phase);}
    }
    pub(super) fn invalidate(&mut self){self.bound=None;}
    pub(super) fn duration(&self,difficulty:crate::shell::Difficulty,day:u64,phase:f32)->Option<u32>{
        self.bound.as_ref()?.duration(difficulty,day,phase)
    }
}
impl App{
    fn fresh_husk_root(&self)->Option<std::path::PathBuf>{
        #[cfg(test)]if let Some(root)=self.husk_fresh_test_root.as_ref(){return Some(root.clone());}
        crate::launch_root::authenticated_general_root("T").map(Path::to_owned)
    }
    /// Only called after create_world_entry + new_game, before the
    /// first normal snapshot exists. On all other routes leave off.
    pub(super) fn begin_fresh_husk(&mut self,entry:&WorldEntry){
        let Some(root)=self.fresh_husk_root()else{return;};
        if self.base_seed!=SEED||self.world.seed!=SEED||self.world.dimension!=Dimension::Overworld
            ||self.survival.mode!=GameMode::Survival||entry.slug!=SLUG||entry.seed!=Some(SEED)
            ||!exact_dir(&root,&entry.dir)||entry.save_path!=entry.dir.join(crate::shell::WORLD_SAVE_FILE)
            ||entry.save_path.symlink_metadata().is_ok(){return;}
        let Some(bound)=FreshBound::new(self.day.day_index,self.day.time_of_day)else{return;};
        use std::io::Write;
        let path=entry.dir.join(WORLD_MARKER);
        let Ok(mut file)=std::fs::OpenOptions::new().write(true).create_new(true).open(&path)else{return;};
        if file.write_all(WORLD_MAGIC).and_then(|_|file.sync_all()).is_err(){drop(file);let _=std::fs::remove_file(path);return;}
        self.husk_fresh_trial=Some(Session{bound:Some(bound)});
    }
    /// A reopened signed scene stays in QA but its unpersisted history
    /// is unknown. It must neither recreate a fresh baseline nor use the
    /// old guessed duration. Unrelated worlds retain ordinary behavior.
    pub(super) fn reopened_fresh_husk(&self,path:&Path,base_seed:u64)->Option<Session>{
        let root=self.fresh_husk_root()?;let dir=path.parent()?;
        if base_seed!=SEED||!exact_dir(&root,dir)||!real(path,false)
            ||path.file_name().and_then(|s|s.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
            ||!marker(&dir.join(WORLD_MARKER),WORLD_MAGIC){return None;}
        Some(Session{bound:None})
    }
}
