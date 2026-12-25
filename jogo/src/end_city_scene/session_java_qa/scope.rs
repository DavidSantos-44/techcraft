//! Explicit signed package room. Uses only the chosen local Java JAR;
//! the package has no generated save or source templates until the
//! owner opens this disposable room.
use super::*;
use crate::{save::{PlayerSave,SaveExtras,game_to_bytes_dimensions},survival::{GameMode,SurvivalState},
    item::{ItemRegistry,ItemStack,ITEM_ENDER_PEARL},math::Vec3,physics::Player};
use std::{fs,path::{Path,PathBuf}};
fn marker(path:&Path,expected:&[u8])->bool{path.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==expected.len()as u64)&&fs::read(path).is_ok_and(|b|b==expected)}
pub(crate) const SEED:u64=42;
pub(crate) const SLUG:&str="qa-end-java";
pub(crate) fn room_path()->Option<PathBuf>{
    let (root,_)=crate::launch_root::authenticated_java_end_scope()?;
    let room=root.join("mundos").join(SLUG);
    if room.canonicalize().ok().as_ref()!=Some(&room)||!room.symlink_metadata().ok()?.file_type().is_dir(){return None;}
    if fs::read(root.join("qa-end-java-root.txt")).ok()?.as_slice()!=crate::launch_root::END_JAVA_ROOT_MARKER
        ||fs::read(room.join("qa-end-java-world.txt")).ok()?.as_slice()!=crate::launch_root::END_JAVA_ROOM_MARKER{return None;}
    let meta=room.join("meta.cfg");if !meta.symlink_metadata().ok()?.file_type().is_file(){return None;}
    Some(room)
}
pub(crate) fn matches(path:&Path)->bool{
    let Some(room)=room_path()else{return false;};
    path.file_name().and_then(|p|p.to_str())==Some(archive::FILE)
        &&path.parent().and_then(|p|p.canonicalize().ok()).as_ref()==Some(&room)
        &&path.symlink_metadata().ok().is_none_or(|m|m.file_type().is_file())
}
pub(crate) fn open(path:&Path)->Result<(Arc<Session>,archive::Archive,crate::save::SaveGame),String>{
    if !matches(path){return Err("Mundo fora do End procedural QA".into());}
    let (_,jar)=crate::launch_root::authenticated_java_end_scope().ok_or("Raiz End procedural não autenticada")?;
    let session=Arc::new(Session::from_local(SEED,jar)?);
    let (archive,game)=archive::Archive::open(&room_path().ok_or("Sala End procedural ausente")?,Arc::clone(&session)).map_err(|e|format!("{e:?}"))?;
    Ok((session,archive,game))
}
/// The existing metadata-only slot is materialized once. No code opens
/// or adopts a legacy/native DVXL from this directory.
pub(crate) fn prepare()->Result<(),String>{
    let room=room_path().ok_or("Raiz End procedural inválida")?;
    let path=room.join(archive::FILE);
    if path.symlink_metadata().is_ok(){
        let (_,_,game)=open(&path)?;
        println!("END_JAVA_ROOM_READY existing=1 seed={} source_bound=1",game.base_seed);return Ok(());
    }
    let (_,jar)=crate::launch_root::authenticated_java_end_scope().ok_or("Raiz End procedural não autenticada")?;
    let session=Arc::new(Session::from_local(SEED,jar)?);
    let mut world=World::new_dimension(SEED,Dimension::Final);
    let mut end=EndgameState::default();end.boss_defeated=true;end.exit_portal_built=true;
    session.bind(&mut world,&mut end).map_err(|e|format!("{e:?}"))?;
    crate::endgame::build_exit_portal(&mut world);
    let inner=session.issue_gateway(&mut world,&mut end,true).map_err(|e|format!("{e:?}"))?.ok_or("Portal inicial não gerado")?;
    // Small clearly separate QA arrival pad, not part of any outer
    // island or city; puts David directly in front of the actual inner
    // gateway so no already-approved dragon fight must be repeated.
    let norm=(f64::from(inner.x).powi(2)+f64::from(inner.z).powi(2)).sqrt();
    let (dx,dz)=((-4.0*f64::from(inner.x)/norm).round()as i32,(-4.0*f64::from(inner.z)/norm).round()as i32);
    let center=inner+IVec3::new(dx,-1,dz);
    for x in -1..=1{for z in -1..=1{
        let p=center+IVec3::new(x,0,z);session.ensure(&mut world,&mut end,ChunkPos::from_world(p.x,p.z)).map_err(|e|format!("{e:?}"))?;
        if !world.get_block(p).is_air(){return Err("Plataforma de acesso encontrou um bloco".into());}
        world.set_block(p,VOID_STONE);
    }}
    let feet=Vec3::new(center.x as f32+0.5,center.y as f32+1.0,center.z as f32+0.5);
    let mut pl=Player::new(feet);
    let target=Vec3::new(inner.x as f32+0.5,inner.y as f32+0.5,inner.z as f32+0.5);
    let diff=target-pl.eye();pl.yaw=(-diff.x).atan2(-diff.z);pl.pitch=diff.y.atan2((diff.x*diff.x+diff.z*diff.z).sqrt());
    let mut survival=SurvivalState::new();survival.mode=GameMode::Creative;
    let items=ItemRegistry::new();let _=survival.inventory.add(ItemStack::new(&items,ITEM_ENDER_PEARL,16),&items);
    let (sx,sy,sz)=crate::generation::find_dry_spawn(SEED).ok_or("Spawn do Overworld ausente")?;
    let spawn=Vec3::new(sx as f32+0.5,sy as f32,sz as f32+0.5);
    let player=PlayerSave::new(pl.pos,pl.yaw,pl.pitch,spawn,survival);
    let ledger=session.snapshot_ledger(&mut world,&mut end).map_err(|e|format!("{e:?}"))?;
    let gateways=session.snapshot_gateways();
    let mut native=end.clone();native.shulkers.guards.clear();
    let (f,c,t,n,a)=(std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&n,anvils:&a,tech:None,village:None,
        endgame:Some(&native),structures:None,brewing:None,wither:None,beacons:None};
    let bytes=game_to_bytes_dimensions(SEED,&world,Some(&player),&extras,&[]);
    archive::Archive::initialize_existing(&room,session,&bytes,&ledger,&gateways).map_err(|e|format!("{e:?}"))?;
    println!("END_JAVA_ROOM_READY existing=0 seed={SEED} source_bound=1 access_pad=9 inner_gateway=1");
    Ok(())
}
