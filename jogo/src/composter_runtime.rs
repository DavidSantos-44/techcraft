//! Dedicated P profile. Only a verified signed room, local user JAR and
//! exact model/atlas budget. No registered new block or item.
use std::{path::{Path,PathBuf},sync::OnceLock,io::{Read,Write}};
use crate::{composter_local_catalog::Catalog,composter_clock as clock,composter_rack as qa,texpack::TexturePack,vanilla_data::VanillaData};
const LIMIT:u32=2048;
const MAX_EXTRA:u32=16;
const MAX_JAR:u64=512*1024*1024;
pub const JAR_MARKER:&str="qa-compoteira-java.sha256";
struct Runtime{root:PathBuf,catalog:Catalog,pack:TexturePack,data:VanillaData,base:u32,dual:bool}
static RUNTIME:OnceLock<Runtime>=OnceLock::new();
pub fn active()->bool{RUNTIME.get().is_some()}
pub(crate) fn root()->Option<&'static Path>{RUNTIME.get().map(|r|r.root.as_path())}
pub(crate) fn pack()->Option<&'static TexturePack>{RUNTIME.get().map(|r|&r.pack)}
pub(crate) fn data()->Option<&'static VanillaData>{RUNTIME.get().map(|r|&r.data)}
pub(crate) fn extra_layers()->u32{RUNTIME.get().map_or(0,|r|r.catalog.texture_count() as u32)}
pub(crate) fn append_layers(bytes:&mut Vec<u8>){
    if let Some(r)=RUNTIME.get(){*bytes=r.catalog.append_atlas(bytes).expect("validated composter atlas prefix changed");}
}
fn budget(minimum:u32,extra:u32)->bool{extra>0&&extra<=MAX_EXTRA&&minimum.checked_add(extra).is_some_and(|n|n<=LIMIT)}
fn hash_local(path:&Path)->Result<String,String>{
    let m=path.symlink_metadata().map_err(|e|e.to_string())?;
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("reparse local JAR".into());}}
    if !path.is_absolute()||!m.is_file()||m.file_type().is_symlink()||m.len()>MAX_JAR{return Err("invalid local JAR".into());}
    let mut f=std::fs::File::open(path).map_err(|e|e.to_string())?;
    let mut h=crate::updater::Sha256::new();let mut buf=vec![0;64*1024];let mut len=0u64;
    loop{let n=f.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}len+=n as u64;if len>MAX_JAR{return Err("local JAR cap exceeded".into());}h.update(&buf[..n]);}
    if len!=m.len(){return Err("local JAR changed length".into());}
    Ok(h.finalize_hex())
}
fn pinned(root:&Path,jar:&Path)->Result<String,String>{
    let p=root.join(JAR_MARKER);let m=p.symlink_metadata().map_err(|e|e.to_string())?;
    if !m.is_file()||m.file_type().is_symlink()||m.len()>70{return Err("invalid local JAR marker".into());}
    let expected=std::fs::read_to_string(p).map_err(|e|e.to_string())?;
    let expected=expected.trim();
    if expected.len()!=64||!expected.bytes().all(|b|b.is_ascii_hexdigit()){return Err("invalid local JAR digest".into());}
    let actual=hash_local(jar)?;
    if !actual.eq_ignore_ascii_case(expected){return Err("local JAR differs from the test room marker".into());}
    Ok(actual)
}
pub(crate) fn world_matches(root:&Path,path:&Path)->bool{
    #[cfg(feature="qa-composter-hopper-runtime")]
    {crate::save::composter_hopper_profile::matches(root,path)||(RUNTIME.get().is_some_and(|r|r.dual)&&clock::matches(root,path))}
    #[cfg(not(feature="qa-composter-hopper-runtime"))]
    {clock::matches(root,path)}
}
pub fn initialize_runtime()->Result<bool,String>{
    let Some((root,jar,dual))=crate::launch_root::authenticated_composter_scope()else{return Ok(false);};
    if active(){return Err("nested composter runtime".into());}
    let expected=pinned(root,jar)?;
    let base=crate::texture::atlas_layers();let minimum=crate::viewmodel::required_atlas_layers();
    let catalog=crate::vanilla_data::composter_catalog_from_local_jar(jar,base,LIMIT)?;
    let extra=catalog.texture_count() as u32;
    if catalog.base_layers()!=base||!budget(minimum,extra){return Err(format!("composter atlas budget refused: minimum={minimum}, extra={extra}, cap={LIMIT}"));}
    let pack=crate::texpack::load_from_path(jar)?;
    use crate::texture::*;
    if [TILE_STONE,TILE_DIRT,TILE_GRASS_TOP,TILE_GRASS_SIDE,TILE_SAND,TILE_GRAVEL,TILE_LOG_SIDE,TILE_LEAVES,TILE_WATER].into_iter().any(|t|pack.tile(t).is_none()){return Err("incomplete local base texture pack".into());}
    let mut data=crate::vanilla_data::load_from_path(jar)?;
    if !data.models.install_composter_catalog(&catalog)||!(0..=8).all(|i|data.models.composter_level(i).is_some_and(|q|!q.is_empty())){return Err("incomplete local composter models".into());}
    if pinned(root,jar)?!=expected{return Err("local JAR changed during bake".into());}
    #[cfg(feature="qa-composter-hopper-runtime")]
    {crate::save::composter_hopper_profile::open(root,&root.join("mundos/qa-compoteira-funis/mundo.dvxl"),&crate::item::ItemRegistry::new())?;}
    if dual||!cfg!(feature="qa-composter-hopper-runtime"){let path=root.join("mundos/qa-compoteira-tempo/mundo.dvxl");clock::open(root,&path)?;}
    RUNTIME.set(Runtime{root:root.to_path_buf(),catalog,pack,data,base,dual}).map_err(|_|"composter runtime already installed".to_owned())?;
    crate::diag::info(&format!("COMPOTEIRA QA: nove modelos, {extra} camadas, mínimo={} limite={LIMIT}; somente sala P",minimum+extra));
    Ok(true)
}
pub fn check_runtime()->Result<(),String>{
    let r=RUNTIME.get().ok_or("composter runtime inactive")?;
    let extra=extra_layers();let min=crate::viewmodel::required_atlas_layers();
    if crate::texture::atlas_layers()!=r.base+extra||!budget(min.checked_sub(extra).ok_or("invalid atlas base")?,extra){return Err("composter atlas budget changed".into());}
    if crate::item::ItemRegistry::new().get(crate::item::ITEM_COMPOSTER).is_none_or(|i|i.places!=Some(crate::block::COMPOSTER)){return Err("composter registry mismatch".into());}
    println!("COMPOSTER_RUNTIME_ROOT_OK states=9 existing_block=180 existing_item=424 extra={extra} base={} required={min} cap={LIMIT}",r.base);
    #[cfg(feature="qa-composter-hopper-runtime")]
    if !r.dual{println!("COMPOSTER_CPS3_RUNTIME_ROOT_OK exclusive_room=1 two_native_hoppers=1 local_models=9");}
    if r.dual{println!("COMPOSTER_DUAL_RUNTIME_ROOT_OK rooms=2 codecs=2 single_p_refused=1");}
    Ok(())
}
/// One new sealed disposable room, no overwrite and no asset copy.
/// Caller prepares root/launcher marker and updater off.
pub fn stage_scene(root:&Path)->Result<PathBuf,String>{
    use crate::{math::{IVec3,Vec3},world::World,block::{AIR,STONE,GLOWSTONE,COMPOSTER,comparator_block},item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE,ITEM_SEEDS,ITEM_STONE},save::{self,PlayerSave},survival::{GameMode,SurvivalState},shell::{WorldEntry,write_world_meta}};
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    if root.file_name().and_then(|s|s.to_str())!=Some("qa-compoteira")||!std::fs::read(root.join("atualizador.txt")).ok().is_some_and(|v|v==b"off"||v==b"off\n")
        ||!std::fs::read(root.join("techcraft-geral-root.txt")).ok().is_some_and(|v|v.windows(6).any(|s|s==b"mode=P")){return Err("invalid composter stage root".into());}
    let worlds=root.join("mundos");std::fs::create_dir_all(&worlds).map_err(|e|e.to_string())?;
    if std::fs::read_dir(&worlds).map_err(|e|e.to_string())?.next().is_some()||root.join("qa-compoteira-tempo-root.txt").exists(){return Err("composter stage already exists".into());}
    let dir=worlds.join("qa-compoteira-tempo");std::fs::create_dir(&dir).map_err(|e|e.to_string())?;
    struct Cleanup{dir:PathBuf,marker:PathBuf,armed:bool}impl Drop for Cleanup{fn drop(&mut self){if self.armed{let _=std::fs::remove_dir_all(&self.dir);let _=std::fs::remove_file(&self.marker);}}}
    let marker=root.join("qa-compoteira-tempo-root.txt");
    let mut clean=Cleanup{dir:dir.clone(),marker:marker.clone(),armed:true};
    let write_new=|p:&Path,b:&[u8]|std::fs::OpenOptions::new().write(true).create_new(true).open(p).and_then(|mut f|f.write_all(b)).map_err(|e|e.to_string());
    write_new(&marker,clock::ROOT)?;write_new(&dir.join("qa-compoteira-tempo-world.txt"),clock::ROOM)?;
    let mut w=World::new(qa::SEED);
    for x in 2..=14{for z in 3..=13{for y in 149..=154{
        let id=if y==149{STONE}else if y==154&&(x==4||x==12)&&(z==5||z==11){GLOWSTONE}else{AIR};
        w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    for p in [IVec3::new(5,150,8),IVec3::new(10,150,8)]{w.set_block_quiet(p,COMPOSTER);w.set_block_quiet(p+IVec3::new(1,0,0),comparator_block(2,false,0));}
    #[cfg(feature="qa-composter-lifecycle")]
    {
        for p in crate::composter_lifecycle::POINTS{w.set_block_quiet(p+IVec3::new(1,0,0),comparator_block(2,false,0));}
        write_new(&dir.join("qa-compoteira-lifecycle-world.txt"),crate::composter_lifecycle::MARKER)?;
    }
    let items=ItemRegistry::new();let mut sv=SurvivalState::new();sv.mode=GameMode::Survival;
    sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,32));sv.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_SEEDS,64));sv.inventory.slots[2]=Some(ItemStack::new(&items,ITEM_STONE,1));
    #[cfg(feature="qa-composter-lifecycle")]
    {sv.inventory.slots[4]=Some(ItemStack::new(&items,crate::item::ITEM_COMPOSTER,2));sv.inventory.slots[5]=Some(ItemStack::new(&items,crate::item::ITEM_IRON_AXE,1));}
    let spawn=Vec3::new(5.5,150.,5.5);let player=PlayerSave::new(spawn,std::f32::consts::PI,0.,spawn,sv);
    let native=save::game_to_bytes(&w,Some(&player),&Default::default());let path=dir.join("mundo.dvxl");clock::persist(&root,&path,&native,&qa::Rack::default(),clock::State::default())?;
    let entry=WorldEntry{name:"QA Compoteira".into(),slug:"qa-compoteira-tempo".into(),dir:dir.clone(),save_path:path.clone(),seed:Some(qa::SEED),mode:Some(GameMode::Survival.name().to_string()),size_bytes:std::fs::metadata(&path).map_err(|e|e.to_string())?.len(),modified_unix:None};
    write_world_meta(&entry).map_err(|e|e.to_string())?;
    #[cfg(not(feature="qa-composter-lifecycle"))]
    write_new(&dir.join("LEIA-TESTE.txt"),b"Teste duas compoteiras: torta de abobora preenche, sementes podem falhar consumindo uma. Observe o nivel, comparador e maturacao. Extraia farinha, salve e reabra. Colocacao, mineracao e funil automatico ainda nao habilitados nesta sala.\n")?;
    #[cfg(feature="qa-composter-lifecycle")]
    write_new(&dir.join("LEIA-TESTE.txt"),b"Teste as duas compoteiras iniciais; depois coloque outras nos dois pisos diante dos comparadores em z=11 (x=5 e 10), encha e quebre com mao vazia ou machado de ferro simples. Uma compoteira pronta devolve bloco e farinha. Salve/reabra. Funil automatico ainda nao habilitado.\n")?;
    clean.armed=false;Ok(path)
}
#[cfg(test)]
#[test]fn composter_runtime_stage_and_budget(){
    assert!(!active());assert_eq!(extra_layers(),0);assert!(initialize_runtime().is_ok_and(|v|!v));
    assert!(budget(2032,16));assert!(!budget(2033,16));assert!(!budget(2030,17));assert!(!budget(2030,0));
    let tmp=std::env::temp_dir().join(format!("tc-composter-stage-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());
    let root=tmp.join("qa-compoteira");std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join("atualizador.txt"),b"off").unwrap();std::fs::write(root.join("techcraft-geral-root.txt"),b"mode=P\n").unwrap();
    let path=stage_scene(&root).unwrap();let old=std::fs::read(&path).unwrap();assert!(stage_scene(&root).is_err());assert_eq!(std::fs::read(&path).unwrap(),old);
    assert!(crate::save::game_from_bytes(&old).is_err());assert!(clock::open(&root,&path).is_ok());assert!(root.join("mundos/qa-compoteira-tempo/meta.cfg").is_file());
    println!("COMPOSTER_RUNTIME_STAGE_OK create_once=1 two_cells=1 ordinary_refused=1 budget_reject3=1 inactive_normal=1");
}

/// Separate P binary with one different signed CPS3 room. Never migrates
/// or adds another scene into the original CPS2 test package.
#[cfg(feature="qa-composter-hopper-runtime")]
pub fn stage_hopper_scene(root:&Path)->Result<PathBuf,String>{stage_hopper_scene_inner(root,false)}
#[cfg(feature="qa-composter-hopper-runtime")]
fn stage_hopper_scene_inner(root:&Path,dual:bool)->Result<PathBuf,String>{
    use crate::{math::{IVec3,Vec3},block::{AIR,STONE,GLOWSTONE,COMPOSTER,HOPPER,CHEST,LEVER_ON,comparator_block},world::World,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE,ITEM_STONE},tech::TechState,storage::ChestState,save::{self,SaveExtras,PlayerSave,composter_hopper_profile as profile},survival::{GameMode,SurvivalState},shell::{WorldEntry,write_world_meta}};
    use std::collections::HashMap;
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    if root.file_name().and_then(|s|s.to_str())!=Some("qa-compoteira")||!std::fs::read(root.join("atualizador.txt")).ok().is_some_and(|v|v==b"off"||v==b"off\n")
        ||!std::fs::read(root.join("techcraft-geral-root.txt")).ok().is_some_and(|v|v.windows(6).any(|s|s==b"mode=P")){return Err("invalid CPS3 stage root".into());}
    let worlds=root.join("mundos");std::fs::create_dir_all(&worlds).map_err(|e|e.to_string())?;
    let marker=root.join("qa-compoteira-funis-root.txt");
    let entries=std::fs::read_dir(&worlds).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    if marker.exists(){return Err("CPS3 stage already exists".into());}
    if dual{
        if entries.len()!=1||entries[0].path()!=worlds.join("qa-compoteira-tempo"){return Err("dual stage needs just-created CPS2 room".into());}
        clock::open(&root,&worlds.join("qa-compoteira-tempo/mundo.dvxl"))?;
    }else if !entries.is_empty()||root.join("qa-compoteira-tempo-root.txt").exists(){return Err("CPS3 stage already exists or CPS2 marker present".into());}
    let dir=worlds.join("qa-compoteira-funis");std::fs::create_dir(&dir).map_err(|e|e.to_string())?;
    struct Cleanup{dir:PathBuf,marker:PathBuf,armed:bool}impl Drop for Cleanup{fn drop(&mut self){if self.armed{let _=std::fs::remove_dir_all(&self.dir);let _=std::fs::remove_file(&self.marker);}}}
    let mut clean=Cleanup{dir:dir.clone(),marker:marker.clone(),armed:true};
    let write_new=|p:&Path,b:&[u8]|std::fs::OpenOptions::new().write(true).create_new(true).open(p).and_then(|mut f|f.write_all(b)).map_err(|e|e.to_string());
    write_new(&marker,profile::ROOT)?;write_new(&dir.join("qa-compoteira-funis-world.txt"),profile::ROOM)?;
    let mut w=World::new(qa::SEED);
    for x in 2..=10{for z in 2..=10{for y in 147..=155{
        let id=if y==147{STONE}else if y==154&&(x==2||x==10)&&(z==2||z==10){GLOWSTONE}else{AIR};w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    // All auxiliary fixtures stand on blocks; no unsupported lever or comparator.
    for p in [profile::LEVER,profile::LOWER_LEVER,profile::INPUT_COMPARATOR,profile::COMPOST_COMPARATOR]{w.set_block_quiet(p+IVec3::new(0,-1,0),STONE);}
    for p in [profile::LEVER,profile::LOWER_LEVER]{w.set_block_quiet(p,LEVER_ON);}
    w.set_block_quiet(profile::COMPOST_COMPARATOR,comparator_block(3,false,0));w.set_block_quiet(profile::INPUT_COMPARATOR,comparator_block(2,false,0));
    w.set_block_quiet(profile::COMPOST,COMPOSTER);let items=ItemRegistry::new();let mut tech=TechState::new();let mut chests=HashMap::new();
    for p in profile::HOPPERS{w.set_block_quiet(p,HOPPER);tech.ensure_kinetic(p);}
    for p in profile::CHESTS{w.set_block_quiet(p,CHEST);chests.insert(p,ChestState::new());}
    chests.get_mut(&profile::CHESTS[1]).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,7));
    let mut sv=SurvivalState::new();sv.mode=GameMode::Survival;sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_STONE,64));
    let spawn=Vec3::new(5.5,148.,9.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);
    let extras=SaveExtras{furnaces:&HashMap::new(),chests:&chests,button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let native=save::game_to_bytes_dimensions(qa::SEED,&w,Some(&player),&extras,&[]);let path=dir.join("mundo.dvxl");
    profile::persist(&root,&path,&native,&qa::Rack::default(),clock::State::default(),&tech,&items)?;
    let entry=WorldEntry{name:"QA Compoteira com funis".into(),slug:"qa-compoteira-funis".into(),dir:dir.clone(),save_path:path.clone(),seed:Some(qa::SEED),mode:Some(GameMode::Survival.name().to_string()),size_bytes:std::fs::metadata(&path).map_err(|e|e.to_string())?.len(),modified_unix:None};
    write_world_meta(&entry).map_err(|e|e.to_string())?;
    write_new(&dir.join("LEIA-TESTE.txt"),b"7 tortas no bau superior. Duas alavancas ligadas inicialmente. Desligue a superior para alimentar a compoteira; aguarde nivel 8 e sinal do comparador. Desligue a inferior para extrair farinha. Abra o bau de baixo, confirme uma farinha, salve/reabra. Funil de cinco posicoes com inventario. Sala fixa; mineracao e colocacao indisponiveis.\n")?;
    clean.armed=false;Ok(path)
}
#[cfg(all(test,feature="qa-composter-hopper-runtime"))]
#[test]fn composter_hopper_runtime_stage_native(){
    let base=std::env::temp_dir().join(format!("tc-cps3-stage-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(base.clone());
    let root=base.join("qa-compoteira");std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join("atualizador.txt"),b"off").unwrap();std::fs::write(root.join("techcraft-geral-root.txt"),b"mode=P\n").unwrap();
    let path=stage_hopper_scene(&root).unwrap();let initial=std::fs::read(&path).unwrap();assert!(stage_hopper_scene(&root).is_err());assert!(stage_scene(&root).is_err());assert_eq!(std::fs::read(&path).unwrap(),initial);
    assert!(world_matches(&root,&path));assert!(clock::open(&root,&path).is_err());assert!(crate::save::game_from_bytes(&initial).is_err());
    let (_,g,_,_)=crate::save::composter_hopper_profile::open(&root,&path,&crate::item::ItemRegistry::new()).unwrap();
    assert!(crate::redstone::power_at(&g.world,crate::save::composter_hopper_profile::HOPPERS[0])>0);
    assert!(crate::redstone::power_at(&g.world,crate::save::composter_hopper_profile::HOPPERS[1])>0);
    println!("COMPOSTER_CPS3_STAGE_NATIVE_OK create_once=1 cps2_refused=1 two_levers=1 sealed_bytes=1");
}

/// Only for a brand-new disposable root, transactionally create both
/// existing independent room shapes. Never add to a user's previous P.
#[cfg(feature="qa-composter-dual-runtime")]
pub fn stage_dual_scene(root:&Path)->Result<[PathBuf;2],String>{
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    if root.join("qa-compoteira-funis-root.txt").exists(){return Err("CPS3 marker present before dual stage".into());}
    let a=stage_scene(&root)?;
    match stage_hopper_scene_inner(&root,true){
        Ok(b)=>Ok([a,b]),
        Err(e)=>{if let Some(dir)=a.parent(){let _=std::fs::remove_dir_all(dir);}let _=std::fs::remove_file(root.join("qa-compoteira-tempo-root.txt"));Err(e)}
    }
}
