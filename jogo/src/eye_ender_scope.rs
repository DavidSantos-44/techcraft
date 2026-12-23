//! Signed eye room QA. A real T process binding is required; the world
//! seed/block signature and files alone never enable a normal/N/S/M game.
use crate::{world::World,math::IVec3,block::{BlockId,GOLD_BLOCK,EMERALD_BLOCK,DIAMOND_BLOCK},dimension::Dimension,save::SaveGame};
use std::path::Path;
pub const SEED:u64=91;
pub const WORLD_SLUG:&str="qa-olhos-do-ender";
pub const ROOT_MARKER:&str="qa-eye-ender-root.txt";
pub const WORLD_MARKER:&str="qa-eye-ender-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA EYE ENDER ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA EYE ENDER WORLD 1\n";
const MARKERS:[(IVec3,BlockId);3]=[(IVec3::new(1,141,1),DIAMOND_BLOCK),(IVec3::new(2,141,1),GOLD_BLOCK),(IVec3::new(3,141,1),EMERALD_BLOCK)];
pub fn mark(w:&mut World){assert_eq!(w.seed,SEED);assert_eq!(w.dimension,Dimension::Overworld);for(p,b)in MARKERS{w.set_block_quiet(p,b);}}
pub fn scope(w:&World)->bool{w.seed==SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)}
pub const FRAME_CENTER:IVec3=IVec3::new(20,148,10);
/// Disposable preparer only; never called by normal generation.
pub fn prepare_room(w:&mut World){
    mark(w);
    for x in 0..=31{for z in 0..=31{
        w.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=156{w.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    for (i,p) in crate::endgame::final_frame_positions(FRAME_CENTER).into_iter().enumerate(){
        w.set_block_quiet(p,if i==0{crate::block::FINAL_FRAME_EYE}else{crate::block::FINAL_FRAME});
    }
}
fn real(path:&Path,dir:bool)->bool{
 let Ok(m)=std::fs::symlink_metadata(path)else{return false;};
 #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
 !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,magic:&[u8])->bool{
 real(path,false)&&std::fs::metadata(path).is_ok_and(|m|m.len()==magic.len()as u64)&&std::fs::read(path).ok().as_deref()==Some(magic)
}
pub fn sign_new(root:&Path,path:&Path)->std::io::Result<()>{
 use std::{fs::OpenOptions,io::Write};
 let dir=path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
 if dir!=root.join("mundos").join(WORLD_SLUG)||path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE){return Err(std::io::ErrorKind::InvalidInput.into());}
 let mut r=OpenOptions::new().write(true).create_new(true).open(root.join(ROOT_MARKER))?;r.write_all(ROOT_MAGIC)?;
 let mut m=OpenOptions::new().write(true).create_new(true).open(dir.join(WORLD_MARKER))?;m.write_all(WORLD_MAGIC)
}
pub fn open_for_root(root:&Path,path:&Path,game:&SaveGame)->bool{
 let dir=root.join("mundos").join(WORLD_SLUG);
 if !real(root,true)||!real(&root.join("mundos"),true)||!real(&dir,true)||!real(path,false){return false;}
 let (Ok(expected),Ok(actual))=(dir.join(crate::shell::WORLD_SAVE_FILE).canonicalize(),path.canonicalize())else{return false;};
 let world=if game.dimension==Dimension::Overworld{Some(&game.world)}else{game.others.iter().find(|d|d.dimension==Dimension::Overworld).map(|d|&d.world)};
 expected==actual&&marker(&root.join(ROOT_MARKER),ROOT_MAGIC)&&marker(&dir.join(WORLD_MARKER),WORLD_MAGIC)&&world.is_some_and(scope)
}
pub fn open_authenticated(path:&Path,game:&SaveGame)->bool{
 crate::launch_root::authenticated_eye_root().is_some_and(|root|open_for_root(root,path,game))
}
pub fn has_state(game:&SaveGame)->bool{
 game.endgame.eye_counter!=0||game.endgame.projectiles.iter().any(|p|p.eye_flight.is_some())||
 game.others.iter().any(|d|d.endgame.eye_counter!=0||d.endgame.projectiles.iter().any(|p|p.eye_flight.is_some()))
}
