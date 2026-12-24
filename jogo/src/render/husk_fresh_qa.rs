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
const CLOCK_MARKER:&str="qa-husk-clock-root.txt";
const CLOCK_MAGIC:&[u8]=b"TECHCRAFT QA HUSK CLOCK ROOT 1\n";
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
/// Observation, not verified Java history. Only derives from the actual
/// completed 20 Hz farm/bee/armor-stand/livestock slice, and from the
/// real successful bed interaction. Other simulation still uses dt.
struct Probe {
    clock: crate::phantom_attempt::JavaWorldClock,
    source_last: u64,
}
pub(super) struct Session{bound:Option<FreshBound>,probe:Option<Probe>}
impl Session{
    pub(super) fn observe(&mut self,dt:f32,day:u64,phase:f32){
        if let Some(bound)=self.bound.as_mut(){bound.observe(dt,day,phase);}
    }
    pub(super) fn invalidate(&mut self){self.bound=None;self.probe=None;}
    fn observe_completed_slice(&mut self,source:u64,daylight:bool) {
        if let Some(probe)=self.probe.as_mut(){
            if probe.source_last.checked_add(1)!=Some(source) {
                self.probe=None;return;
            }
            probe.source_last=source;
            probe.clock.advance(1,daylight);
        }
    }
    fn observed_sleep(&mut self,daylight:bool){
        if let Some(probe)=self.probe.as_mut(){probe.clock.skip_to_next_morning(daylight);}
    }
    #[cfg(test)]
    pub(super) fn clock_observation(&self)->Option<(u64,u64)>{
        let clock=self.probe.as_ref()?.clock;
        Some((clock.day_ticks(),clock.simulated_ticks()))
    }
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
        let probe=(marker(&root.join(CLOCK_MARKER),CLOCK_MAGIC)
            &&self.farm_clock==0&&self.farm_acc==0.0&&self.phantom_timing.is_none())
            .then(||Probe{clock:crate::phantom_attempt::JavaWorldClock::default(),source_last:0});
        self.husk_fresh_trial=Some(Session{bound:Some(bound),probe});
    }
    /// Only called on actual completed farm slices. A stopped frame
    /// does not emit a slice; no independent frame accumulator exists.
    pub(super) fn observe_husk_completed_slice(&mut self){
        let valid=self.screen==ShellScreen::Playing&&!self.survival.is_dead()
            &&self.advancement_screen.is_none()&&self.world.dimension==Dimension::Overworld
            &&self.survival.mode==GameMode::Survival&&self.phantom_timing.is_none();
        if let Some(session)=self.husk_fresh_trial.as_mut(){
            if valid {session.observe_completed_slice(self.farm_clock,!self.day.paused);}
            else {session.probe=None;}
        }
    }
    pub(super) fn observe_husk_sleep(&mut self){
        let valid=self.screen==ShellScreen::Playing&&!self.survival.is_dead()
            &&self.world.dimension==Dimension::Overworld&&self.survival.mode==GameMode::Survival
            &&self.phantom_timing.is_none();
        if let Some(session)=self.husk_fresh_trial.as_mut(){
            if valid{session.observed_sleep(!self.day.paused);}else{session.probe=None;}
        }
    }
    /// A reopened signed scene stays in QA but its unpersisted history
    /// is unknown. It must neither recreate a fresh baseline nor use the
    /// old guessed duration. Unrelated worlds retain ordinary behavior.
    pub(super) fn reopened_fresh_husk(&self,path:&Path,base_seed:u64)->Option<Session>{
        let root=self.fresh_husk_root()?;let dir=path.parent()?;
        if base_seed!=SEED||!exact_dir(&root,dir)||!real(path,false)
            ||path.file_name().and_then(|s|s.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
            ||!marker(&dir.join(WORLD_MARKER),WORLD_MAGIC){return None;}
        Some(Session{bound:None,probe:None})
    }
}
