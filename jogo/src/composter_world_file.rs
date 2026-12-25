//! Explicit file entry for CPS5 isolated native QA. Never used by ordinary
//! saves. The inner CPS4/DVXL stays exact. Root and room markers are only
//! scope markers, not cryptographic authentication.
use std::{io::Write,path::Path};
use crate::{composter_world_clock::{self as cps5,WorldClock},composter_world_rack::WorldRacks,save::SaveGame};
const MAX_FILE:usize=128*1024*1024+3*4096*15+512;
pub const ROOT:&[u8]=b"TECHCRAFT CPS5 QA WORLD ROOT\n";
pub const ROOM:&[u8]=b"TECHCRAFT CPS5 QA WORLD ROOM\n";
fn matches(root:&Path,path:&Path)->bool{
    let Ok(root)=root.canonicalize()else{return false;};
    let want=root.join("mundos/qa-compoteira-mundo-clock/mundo.dvxl");
    let Some(dir)=path.parent()else{return false;};
    if path.file_name()!=want.file_name()||dir.canonicalize().ok().as_deref()!=want.parent(){return false;}
    // A dangling symlink must not be treated as a fresh save.
    match path.symlink_metadata(){
        Ok(m) if !m.file_type().is_file()||path.canonicalize().ok().as_deref()!=Some(want.as_path())=>return false,
        Ok(_)=>{},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(_)=>return false,
    }
    for (p,m) in [(root.join("qa-compoteira-mundo-clock-root.txt"),ROOT),(dir.join("qa-compoteira-mundo-clock-world.txt"),ROOM)] {
        let Ok(meta)=p.symlink_metadata()else{return false;};
        if !meta.file_type().is_file()||meta.len()!=m.len()as u64||std::fs::read(p).ok().as_deref()!=Some(m){return false;}
    }
    true
}
pub fn open(root:&Path,path:&Path)->Result<(Vec<u8>,SaveGame,WorldRacks,WorldClock),String>{
    if !matches(root,path){return Err("unsigned CPS5 world room".into());}
    let meta=std::fs::metadata(path).map_err(|e|e.to_string())?;
    if meta.len()>MAX_FILE as u64{return Err("oversize CPS5".into());}
    cps5::open_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).ok_or("invalid CPS5 world room".into())
}
pub fn persist(root:&Path,path:&Path,native:&[u8],racks:&WorldRacks,clock:&WorldClock)->Result<(),String>{
    if !matches(root,path){return Err("unsigned CPS5 world room".into());}
    if path.exists(){open(root,path)?;}
    let bytes=cps5::seal(native,racks,clock).ok_or("invalid CPS5 snapshot")?;
    cps5::open_bytes(&bytes).ok_or("invalid encoded CPS5")?;
    let temp=path.with_extension("cps5-tmp");
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
    let result=(||{file.write_all(&bytes)?;file.sync_all()?;drop(file);std::fs::rename(&temp,path)})();
    if result.is_err(){let _=std::fs::remove_file(temp);}
    result.map_err(|e|e.to_string())
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{dimension::Dimension,world::World,save::{self,SaveExtras}};
    use std::collections::HashMap;
    #[test] fn composter_world_file_cps5_isolated_atomic_reopen(){
        let seed=0x12758;let w=Dimension::ALL.map(|d|World::new_dimension(seed,d));
        let e=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let n=save::game_to_bytes_dimensions(seed,&w[0],None,&e,&[(&w[1],&e),(&w[2],&e)]);
        let racks=WorldRacks::new(seed);let mut clock=WorldClock::new(seed);
        let root=std::env::temp_dir().join(format!("tc-cps5-file-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let dir=root.join("mundos/qa-compoteira-mundo-clock");std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join("mundo.dvxl");
        assert!(persist(&root,&path,&n,&racks,&clock).is_err());
        std::fs::write(root.join("qa-compoteira-mundo-clock-root.txt"),ROOT).unwrap();
        std::fs::write(dir.join("qa-compoteira-mundo-clock-world.txt"),ROOM).unwrap();
        assert!(persist(&root,&dir.join("other.dvxl"),&n,&racks,&clock).is_err());
        persist(&root,&path,&n,&racks,&clock).unwrap();
        let first=std::fs::read(&path).unwrap();let (_,g,r,c)=open(&root,&path).unwrap();assert_eq!(g.base_seed,seed);assert_eq!(r,racks);assert_eq!(c,clock);
        clock.uniform(&w[1]).unwrap();
        let temp=path.with_extension("cps5-tmp");std::fs::write(&temp,b"previous temporary").unwrap();
        assert!(persist(&root,&path,&n,&racks,&clock).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),first);assert_eq!(std::fs::read(&temp).unwrap(),b"previous temporary");
        std::fs::remove_file(&temp).unwrap();
        persist(&root,&path,&n,&racks,&clock).unwrap();
        let second=std::fs::read(&path).unwrap();assert_ne!(first,second);
        let (nn,_,r,c)=open(&root,&path).unwrap();assert_eq!(nn,n);assert_eq!(r,racks);assert_eq!(c,clock);
        assert!(persist(&root,&path,&n,&racks,&WorldClock::new(seed+1)).is_err());assert_eq!(std::fs::read(&path).unwrap(),second);
        let old=crate::composter_world_rack::seal(&n,&racks).unwrap();std::fs::write(&path,&old).unwrap();
        assert!(open(&root,&path).is_err());assert!(persist(&root,&path,&n,&racks,&clock).is_err());assert_eq!(std::fs::read(&path).unwrap(),old);
        std::fs::write(&path,&second).unwrap();std::fs::write(dir.join("qa-compoteira-mundo-clock-world.txt"),b"wrong").unwrap();
        assert!(open(&root,&path).is_err());assert!(persist(&root,&path,&n,&racks,&clock).is_err());assert_eq!(std::fs::read(&path).unwrap(),second);
        std::fs::remove_dir_all(&root).unwrap();
        println!("COMPOSTER_WORLD_FILE_OK reopens=2 old_reader_refused=1 marker_refused=2 wrong_path_refused=1 existing_temp_unchanged=1 mismatched_clock_refused=1 previous_unchanged=1 native_exact=1");
    }
}
