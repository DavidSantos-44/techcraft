//! Exclusive disposable executable Cow room. Not an ordinary-world grant.
use super::*;
use crate::{save::normal_egg_profile as profile,chunk::{Chunk,ChunkPos},math::{Vec3,IVec3},save::PlayerSave};
use std::{path::{Path,PathBuf},fs,io::Write};
pub(crate) const SEED:u64=197;
const INSTANCE:u128=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
const NAME:&str="QA Vaca normal";const SLUG:&str="qa-vaca-normal";
const MANIFEST:&str="qa-normal-cow-manifest.txt";const SCENE:&str="qa-normal-cow-room.txt";
const PROOF:&str="qa-normal-cow-process-proof.txt";
const PROOF_TEXT:&[u8]=b"TECHCRAFT NORMAL COW DISPOSABLE PROCESS PROOF 1\n";
pub const ROOM_ARG:&str="--techcraft-qa-normal-cow-room";
pub const PREPARE_ARG:&str="--techcraft-qa-normal-cow-prepare";
pub const PROOF_ARG:&str="--techcraft-qa-normal-cow-process-proof";
pub(crate) const ROOM_RADIUS:i32=6;
pub(crate) struct RoomCapability{root:PathBuf,path:PathBuf,preparing:bool}
impl RoomCapability{
    pub(crate) fn path(&self)->&Path{&self.path}
    pub(crate) fn instance(&self)->u128{INSTANCE}
    pub(crate) fn seed(&self)->u64{SEED}
    pub(crate) fn preparing(&self)->bool{self.preparing}
}
pub struct RoomLaunchGuard{_inner:profile::AppFixtureGuard}
fn plain(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    !m.file_type().is_symlink()&&if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn canonical_regular(path:&Path,dir:bool)->Result<PathBuf,String>{
    if !path.is_absolute()||!plain(path,dir)||path.ancestors().skip(1).filter(|p|!p.as_os_str().is_empty()).any(|p|!plain(p,true)){
        return Err("arquivo/pasta ou ancestral não regular".into())
    }
    path.canonicalize().map_err(|e|e.to_string())
}
fn read_exact(path:&Path,max:u64)->Result<Vec<u8>,String>{
    canonical_regular(path,false)?;
    let n=path.metadata().map_err(|e|e.to_string())?.len();
    if n>max{return Err("arquivo excede limite".into())}
    fs::read(path).map_err(|e|e.to_string())
}
fn scene_bytes()->Vec<u8>{format!("TECHCRAFT NORMAL COW FIXTURE ROOM 1\nseed={SEED}\ninstance={INSTANCE:032x}\n").into_bytes()}
fn root()->Result<PathBuf,String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("exige binding comum imutável do executável")?;
    let root=canonical_regular(root,true)?;
    let cwd=canonical_regular(&std::env::current_dir().map_err(|e|e.to_string())?,true)?;
    let exe=canonical_regular(&std::env::current_exe().map_err(|e|e.to_string())?,false)?;
    let name=if cfg!(windows){"techcraft-cow-qa.exe"}else{"techcraft-cow-qa"};
    if cwd!=root||exe.parent()!=Some(root.as_path())||exe.file_name().and_then(|x|x.to_str())!=Some(name){return Err("raiz, cwd ou nome de executável incorreto".into())}
    if crate::ecossistema::chave_ligada()||std::env::vars_os().any(|(k,_)|{
        let k=k.to_string_lossy();k.starts_with("TECHCRAFT_QA_")||k.starts_with("TECHCRAFT_GERAL_LAUNCH_")
            ||k.starts_with("TECHCRAFT_NASCENTES_")||k.starts_with("TECHCRAFT_END_NAVIO_")
            ||matches!(k.as_ref(),"TECHCRAFT_MALHA_PARCIAL"|"TECHCRAFT_ENTITY_FACE_ARRAY"|"TECHCRAFT_PERF_HUD_EXATO"|"TECHCRAFT_PERF_VISIBLE_QUEUE"|"TECHCRAFT_PERF_FRUSTUM_MASK")
    })||std::env::var_os("TECHCRAFT_UPDATE_URL").is_some_and(|v|v!="off"){return Err("flags de outro perfil/ECO/atualizador não autorizadas".into())}
    let hash=crate::updater::sha256_hex(&read_exact(&exe,256*1024*1024)?);
    let expected=format!("TECHCRAFT NORMAL COW FIXTURE MANIFEST 1\nexe={name}\nsha256={hash}\nroom={SLUG}\nseed={SEED}\ninstance={INSTANCE:032x}\nupdater=off\n");
    if read_exact(&root.join(MANIFEST),512)?!=expected.as_bytes(){return Err("manifesto/hash do executável inválido".into())}
    if String::from_utf8(read_exact(&root.join("atualizador.txt"),32)?).map_err(|_|"atualizador inválido")?.trim()!="off"{return Err("atualizador não desativado".into())}
    Ok(root)
}
fn verify_existing(proof:bool)->Result<RoomCapability,String>{
    let root=root()?;
    if proof&&read_exact(&root.join(PROOF),128)?!=PROOF_TEXT{return Err("prova exige cópia descartável explícita".into())}
    let worlds=root.join("mundos");let dir=worlds.join(SLUG);let path=dir.join(crate::shell::WORLD_SAVE_FILE);
    if canonical_regular(&worlds,true)?!=worlds||canonical_regular(&dir,true)?!=dir||canonical_regular(&path,false)?!=path{return Err("mundo fora da raiz canônica".into())}
    let entries:Vec<_>=fs::read_dir(&worlds).map_err(|e|e.to_string())?.collect::<Result<_,_>>().map_err(|e:std::io::Error|e.to_string())?;
    if entries.len()!=1||entries[0].path()!=dir{return Err("a raiz precisa conter exatamente uma sala descartável".into())}
    for e in fs::read_dir(&dir).map_err(|e|e.to_string())?{let p=e.map_err(|e|e.to_string())?.path();if !plain(&p,false){return Err("registro de sala não regular".into())}}
    if read_exact(&dir.join(SCENE),128)?!=scene_bytes()||!profile::header(&path){return Err("marcador/NEO1 da sala inválido".into())}
    let listed=crate::shell::list_worlds(&worlds);
    if listed.len()!=1||listed[0].name!=NAME||listed[0].slug!=SLUG||listed[0].save_path!=path{return Err("metadados do mundo não correspondem à sala".into())}
    Ok(RoomCapability{root,path,preparing:false})
}
fn put_new(path:&Path,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty(){return Err("arquivo vazio".into())}
    let mut f=fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e|e.to_string())?;
    f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
fn authored_world()->World{
    let mut w=World::new(SEED);
    // The authored sterile halo covers the capped room streamer. Edits
    // persist in normal chunk carrier; never generate a user's terrain.
    for x in -(ROOM_RADIUS+1)..=ROOM_RADIUS+1{for z in -(ROOM_RADIUS+1)..=ROOM_RADIUS+1{
        let mut c=Chunk::new(ChunkPos::new(x,z));c.edited=true;w.insert_chunk(c);
    }}
    for x in 1..=14{for z in 1..=14{
        w.set_block_quiet(IVec3::new(x,218,z),crate::block::BEDROCK);
        w.set_block_quiet(IVec3::new(x,219,z),crate::block::STONE);
        w.set_block_quiet(IVec3::new(x,225,z),crate::block::BEDROCK);
        if x==1||x==14||z==1||z==14{for y in 219..=225{w.set_block_quiet(IVec3::new(x,y,z),crate::block::BEDROCK);}}
    }}
    for x in [5,10]{for z in [5,10]{w.set_block_quiet(IVec3::new(x,224,z),crate::block::GLOWSTONE);}}
    w.set_block_quiet(IVec3::new(10,220,8),crate::block::STONE_SLAB_BOTTOM);
    w
}
pub fn prepare_room()->Result<(),String>{
    let root=root()?;
    let worlds=root.join("mundos");
    if worlds.exists(){canonical_regular(&worlds,true)?;if fs::read_dir(&worlds).map_err(|e|e.to_string())?.next().is_some(){return Err("preparo só em pasta descartável vazia".into())}}
    else{fs::create_dir(&worlds).map_err(|e|e.to_string())?}
    let entry=crate::shell::create_world_entry(&worlds,NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    if entry.slug!=SLUG||entry.dir!=worlds.join(SLUG)||entry.save_path.exists(){return Err("sala preparada fora do destino exclusivo".into())}
    let cap=RoomCapability{root:root.clone(),path:entry.save_path.clone(),preparing:true};
    let mut w=authored_world();
    let nether=World::new_dimension(SEED,Dimension::Infernal);let end=World::new_dimension(SEED,Dimension::Final);
    let feet=Vec3::new(8.5,220.,10.5);let d=Vec3::new(8.5,219.99,8.5)-(feet+Vec3::new(0.,1.62,0.));
    let reg=ItemRegistry::new();let mut survival=SurvivalState::new();
    survival.inventory.slots[0]=Some(ItemStack::new(&reg,crate::spawn_egg::COW,1));
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,survival);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=save::SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=profile::prepare_playable_pending(&cap,&mut w,&player,&[(&nether,&extras),(&end,&extras)],&extras).map_err(|e|e.to_string())?;
    put_new(&entry.dir.join(SCENE),&scene_bytes())?;put_new(&entry.save_path,&bytes)?;
    let existing=verify_existing(false)?;
    let _guard=profile::begin_playable_app_fixture(&existing).map_err(|e|e.to_string())?;
    println!("NORMAL_COW_PLAYABLE_PREPARED one_stock_persisted=1 sealed_room=1 exclusive_root=1");
    Ok(())
}
pub fn initialize_room()->Result<RoomLaunchGuard,String>{
    let cap=verify_existing(false)?;
    let inner=profile::begin_playable_app_fixture(&cap).map_err(|e|e.to_string())?;
    println!("NORMAL_COW_PLAYABLE_ROOT_OK one_authenticated_room=1");
    Ok(RoomLaunchGuard{_inner:inner})
}
fn aim(a:&mut App,feet:Vec3,target:Vec3){
    a.player.pos=feet;let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
}
fn mid(r:(f32,f32,f32,f32))->(f32,f32){((r.0+r.2)*0.5,(r.1+r.3)*0.5)}
fn export(cap:&RoomCapability,name:&str)->Result<(),String>{
    if let Some(root)=std::env::var_os("TC_NORMAL_COW_PLAYABLE_EXPORT"){
        let root=PathBuf::from(root);fs::create_dir_all(&root).map_err(|e|e.to_string())?;
        fs::copy(cap.path(),root.join(format!("{name}.dvxl"))).map_err(|e|e.to_string())?;
        fs::write(root.join(format!("{name}-stripped.dvxl")),profile::app_fixture_stripped(cap.path()).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    }Ok(())
}
pub fn process_proof()->Result<(),String>{
    let cap=verify_existing(true)?;
    let _guard=profile::begin_playable_app_fixture(&cap).map_err(|e|e.to_string())?;
    let stock=ItemStack::new(&ItemRegistry::new(),crate::spawn_egg::COW,1);
    if let Some(root)=std::env::var_os("TC_NORMAL_COW_PLAYABLE_EXPORT"){
        let root=PathBuf::from(root);fs::create_dir_all(&root).map_err(|e|e.to_string())?;
        let plain=World::new(SEED);let nether=World::new_dimension(SEED,Dimension::Infernal);let end=World::new_dimension(SEED,Dimension::Final);
        let p=PlayerSave::new(Vec3::new(8.5,220.,10.5),0.,0.,Vec3::new(8.5,220.,10.5),SurvivalState::new());
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=save::SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let raw=save::game_to_bytes_dimensions(SEED,&plain,Some(&p),&extras,&[(&nether,&extras),(&end,&extras)]);
        if raw.is_empty(){return Err("controle comum vazio".into())}
        fs::write(root.join("playable-ordinary.dvxl"),raw).map_err(|e|e.to_string())?;
    }
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(cap.root.join("normal-cow-audio.cfg"))));
        a.normal_cow_process_menu_open()?;Ok(a)
    };
    let mut a=open()?;assert!(a.normal_cow_pending_locked());
    assert_eq!(a.survival.inventory.slots[0],Some(stock));assert!(a.mobs.is_empty());
    // Real simulation in sealed authored room, no mob/item stock source.
    for _ in 0..80{a.update(0.05);assert!(a.normal_cow_pending_locked());}
    assert!(a.mobs.is_empty()&&a.drops.is_empty());assert_eq!(a.survival.inventory.slots[0],Some(stock));
    let inventory=a.survival.inventory.clone();let raw=fs::read(cap.path()).map_err(|e|e.to_string())?;
    a.drop_key();a.drop_selected(true);a.swap_secondary();a.toggle_mode();
    assert_eq!(a.survival.inventory,inventory);assert!(a.survival.offhand().is_none());assert!(a.drops.is_empty());assert_eq!(a.survival.mode,GameMode::Survival);
    a.open_ui(2,2);let layout=a.personal_inventory_layout();a.mouse_ndc=mid(layout.inventory[0]);
    assert!(matches!(inventory_hit_test(&layout,a.mouse_ndc),Some(UiHit::Inventory(0))));
    a.ui_click(false);a.ui_click(true);a.keys.insert(KeyCode::ShiftLeft);a.ui_click(false);a.drop_key();a.keys.remove(&KeyCode::ShiftLeft);
    assert_eq!(a.survival.inventory,inventory);assert!(a.cursor_stack.is_none());assert!(a.drops.is_empty());a.close_ui();
    aim(&mut a,Vec3::new(8.5,220.,10.5),Vec3::new(8.5,219.99,8.5));
    let target=IVec3::new(8,219,8);assert_eq!(a.world.get_block(target),crate::block::STONE);
    assert!(!a.pick_look_block());a.mouse_left=true;for _ in 0..20{a.break_tick(0.05);}a.mouse_left=false;
    assert_eq!(a.world.get_block(target),crate::block::STONE);
    a.select_hotbar(1);a.use_right(true);assert!(a.mobs.is_empty());assert_eq!(a.survival.inventory.slots[0],Some(stock));
    a.select_hotbar(0);
    a.normal_cow_process_save_title()?;export(&cap,"playable-pending")?;
    let mut a=open()?;assert!(a.normal_cow_pending_locked());assert_eq!(a.survival.inventory.slots[0],Some(stock));
    a.load_save();assert!(a.normal_cow_pending_locked());assert_eq!(a.survival.inventory.slots[0],Some(stock));
    // Actual death handler must stop before any stack/orb loss.
    let pending=fs::read(cap.path()).map_err(|e|e.to_string())?;a.survival.health=0.;a.on_player_death();
    assert_eq!(a.screen,ShellScreen::Error);assert_eq!(a.survival.inventory.slots[0],Some(stock));assert!(a.drops.is_empty());
    assert_eq!(fs::read(cap.path()).map_err(|e|e.to_string())?,pending);
    let mut a=open()?;assert!(a.normal_cow_pending_locked());assert_eq!(a.survival.inventory.slots[0],Some(stock));
    aim(&mut a,Vec3::new(10.5,220.,10.5),Vec3::new(10.5,220.49,8.5));a.use_right(true);
    assert!(a.mobs.is_empty());assert_eq!(a.survival.inventory.slots[0],Some(stock));
    aim(&mut a,Vec3::new(8.5,220.,10.5),Vec3::new(8.5,219.99,8.5));let counter=a.survival.use_counter;a.use_right(true);
    assert_eq!(a.mobs.len(),1);assert!(a.survival.inventory.held().is_none());assert_eq!(a.mobs[0].normal_cow_marker().unwrap().token,1);
    assert_eq!(a.survival.use_counter,counter);assert!(!a.normal_cow_pending_locked());
    a.normal_cow_process_save_title()?;export(&cap,"playable-spent")?;
    let mut a=open()?;assert_eq!(a.mobs.len(),1);assert_eq!(a.mobs[0].normal_cow_marker().unwrap().token,1);assert!(a.survival.inventory.held().is_none());
    // Post-spend native Cow can move and die; no artificial freeze.
    a.update(0.05);a.mobs[0].health=0.;a.update(0.05);assert!(a.mobs.is_empty());
    a.normal_cow_process_save_title()?;export(&cap,"playable-retired")?;
    let a=open()?;assert!(a.mobs.is_empty());assert!(!a.normal_cow_pending_locked());assert!(a.survival.inventory.held().is_none());
    assert_ne!(raw,fs::read(cap.path()).map_err(|e|e.to_string())?);
    println!("NORMAL_COW_PLAYABLE_PROCESS_OK actual_menu=4 actual_preclick_save_quit_cold=1 f9=1 native_update=80 q_drop_secondary_ui_shift_pick_mode_break_other_use_locked=1 pending_death_no_drop_reopen=1 slab_refused=1 real_right_click_debit=1 spent_cold_marker=1 actual_retire_cold=1 no_regrant=1");
    Ok(())
}
