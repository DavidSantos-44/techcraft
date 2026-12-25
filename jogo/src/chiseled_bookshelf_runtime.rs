//! Exclusive opt-in shelf scene. Validates the user-selected local Java
//! source, every model state and the full conservative atlas budget before
//! installing any registry/atlas/model state. Not called from normal startup
//! unless the explicit signed L binding requests this room.
use std::{path::{Path,PathBuf},sync::OnceLock};
use crate::{block::{BlockDef,BlockId,BlockRegistry},item::{ItemId,ItemRegistry},
    chiseled_bookshelf_catalog_qa::{Catalog,FIRST,LAST},texpack::TexturePack,vanilla_data::VanillaData};
const ACER_FREE:u32=17;
const ACER_LIMIT:u32=2048;
struct Runtime{root:PathBuf,catalog:Catalog,pack:TexturePack,data:VanillaData}
static RUNTIME:OnceLock<Runtime>=OnceLock::new();
pub fn active()->bool{RUNTIME.get().is_some()}
pub(crate) fn root()->Option<&'static Path>{RUNTIME.get().map(|s|s.root.as_path())}
pub(crate) fn pack()->Option<&'static TexturePack>{RUNTIME.get().map(|s|&s.pack)}
pub(crate) fn data()->Option<&'static VanillaData>{RUNTIME.get().map(|s|&s.data)}
pub(crate) fn extra_layers()->u32{RUNTIME.get().map_or(0,|s|s.catalog.texture_count() as u32)}
pub(crate) fn append_layers(bytes:&mut Vec<u8>){
    if let Some(r)=RUNTIME.get(){assert!(r.catalog.append_into(bytes).is_some(),"validated shelf atlas prefix changed");}
}
fn budget(base:u32,extra:u32,limit:u32)->bool{
    extra>0&&extra<=ACER_FREE&&base.checked_add(extra).is_some_and(|n|n<=limit.min(ACER_LIMIT))
}
pub(crate) fn block_def()->BlockDef{
    let r=RUNTIME.get().expect("shelf registry without scope");
    let tile=r.catalog.base_layers() as u16;
    BlockDef{name:"Estante entalhada (QA)",solid:true,opaque:true,breakable:false,colors:[[1.;3];3],
        alpha:1.,emission:0,light_attenuation:15,tiles:[tile;3],hardness:-1.,
        preferred_tool:None,min_tool_tier:0,drop:None,xp_drop:(0,0)}
}
pub fn initialize_runtime()->Result<bool,String>{
    let Some((root,jar))=crate::launch_root::authenticated_shelf_scope()else{return Ok(false);};
    if active(){return Err("nested shelf runtime".into());}
    #[cfg(feature="qa-recovery-compass-runtime")]
    if crate::recovery_qa::active(){return Err("shelf/recovery scopes conflict".into());}
    let reg=BlockRegistry::new();let items=ItemRegistry::new();
    if reg.len()>=FIRST as usize||items.get(ItemId(3800)).is_some(){return Err("reserved shelf ID collision".into());}
    let catalog=crate::vanilla_data::chiseled_bookshelf_catalog_from_local(jar)?;
    let extra=catalog.texture_count() as u32;let base=crate::viewmodel::required_atlas_layers();
    if catalog.base_layers()!=crate::texture::atlas_layers()||!budget(base,extra,ACER_LIMIT){
        return Err(format!("shelf atlas budget refused: base_min={base} extra={extra} free_max={ACER_FREE} total_max={ACER_LIMIT}"));
    }
    // Same exact selected local archive supplies normal textures/models,
    // alongside the separately baked shelf model rows. No procedural shelf.
    let pack=crate::texpack::load_from_path(jar)?;
    use crate::texture::*;
    if [TILE_STONE,TILE_DIRT,TILE_GRASS_TOP,TILE_GRASS_SIDE,TILE_SAND,TILE_GRAVEL,TILE_LOG_SIDE,TILE_LEAVES,TILE_WATER]
        .into_iter().any(|tile|pack.tile(tile).is_none()){return Err("incomplete local base texture pack".into());}
    let mut data=crate::vanilla_data::load_from_path(jar)?;
    if !data.models.install_shelf_catalog(&catalog){return Err("incomplete shelf model bake".into());}
    for raw in FIRST..=LAST{
        if !data.models.has_model(BlockId(raw)){return Err("missing shelf model".into());}
    }
    let scope=Runtime{root:root.to_path_buf(),catalog,pack,data};
    RUNTIME.set(scope).map_err(|_|"shelf runtime already installed".to_string())?;
    crate::diag::info(&format!("ESTANTE QA: modelos=256 camadas={extra} minimo={base} limite=2048; somente sala L assinada"));
    Ok(true)
}
/// Launch-root check-only path for the dedicated shelf process. It never
/// opens a world or writes save bytes; no old G39 reserve assertion is reused.
pub fn check_runtime()->Result<(),String>{
    let r=RUNTIME.get().ok_or("shelf runtime inactive")?;
    let n=r.catalog.texture_count() as u32;let minimum=crate::viewmodel::required_atlas_layers();
    if !budget(minimum.checked_sub(n).ok_or("invalid shelf minimum")?,n,ACER_LIMIT){return Err("shelf atlas budget changed".into());}
    let reg=BlockRegistry::new();
    for raw in FIRST..=LAST{
        if !reg.get(BlockId(raw)).solid||!r.data.models.has_model(BlockId(raw)){return Err("shelf registry/model mismatch".into());}
    }
    println!("SHELF_RUNTIME_ROOT_OK model_states=256 extra={n} base_min={} minimum_with_shelf={minimum} cap={ACER_LIMIT}",minimum-n);
    Ok(())
}
#[cfg(test)]
#[test]
fn chiseled_bookshelf_runtime_budget_and_normal_inert(){
    assert!(!active());assert_eq!(extra_layers(),0);
    assert!(budget(2031,17,2048));assert!(!budget(2031,18,2048));
    assert!(!budget(2032,17,2048));assert!(!budget(2031,17,2047));
    assert!(!budget(2031,0,2048));assert!(!budget(u32::MAX,1,2048));
    assert!(initialize_runtime().is_ok_and(|active|!active));
    assert!(BlockRegistry::new().len()<FIRST as usize);
    assert!(ItemRegistry::new().get(ItemId(3800)).is_none());
    println!("SHELF_RUNTIME_BUDGET_OK actual_free_ceiling=17 reject_extra18=1 reject_low_adapter=1 no_binding_inert=1 normal_registry_empty=1");
}

/// Build one new disposable pre-placed shelf room. This is an explicit
/// staging helper, never called during normal runtime. No asset retrieval.
pub fn stage_scene(root:&Path)->Result<std::path::PathBuf,String>{
    use crate::{chiseled_bookshelf::{Shelf},chiseled_bookshelf_app_carrier as qa,
        math::{IVec3,Vec3},world::World,block::{STONE,AIR,GLOWSTONE,comparator_block},
        item::{ItemStack,ItemName,ITEM_BOOK,ITEM_ENCHANTED_BOOK},enchant::{EnchantSet,Enchantment},
        save::{self,PlayerSave},survival::{SurvivalState,GameMode},shell::{WorldEntry,write_world_meta}};
    fn regular(p:&Path,dir:bool)->bool{
        let Ok(m)=std::fs::symlink_metadata(p)else{return false;};
        #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
        !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
    }
    if active()||!root.is_absolute()||root.file_name().and_then(|n|n.to_str())!=Some("qa-estante-entalhada")
        ||!regular(root,true)||!regular(&root.join("mundos"),true)||!regular(&root.join("atualizador.txt"),false)
        ||!regular(&root.join("techcraft-geral-root.txt"),false)
        ||std::fs::read_to_string(root.join("atualizador.txt")).ok().is_none_or(|s|s.trim()!="off")
        ||std::fs::read_to_string(root.join("techcraft-geral-root.txt")).ok().is_none_or(|s|!s.lines().any(|l|l=="mode=L")){
        return Err("invalid disposable L stage root".into());
    }
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    let dirs=std::fs::read_dir(root.join("mundos")).map_err(|e|e.to_string())?.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    if !dirs.is_empty(){return Err("dedicated L root must contain only new shelf room".into());}
    let dir=root.join("mundos/qa-estante");let marker=root.join("qa-estante-root.txt");
    if dir.exists()||marker.exists(){return Err("shelf stage already exists; never overwrite".into());}
    std::fs::create_dir(&dir).map_err(|e|e.to_string())?;
    struct Cleanup{dir:PathBuf,marker:PathBuf,armed:bool,marker_owned:bool}
    impl Drop for Cleanup{fn drop(&mut self){if self.armed{let _=std::fs::remove_dir_all(&self.dir);if self.marker_owned{let _=std::fs::remove_file(&self.marker);}}}}
    let mut cleanup=Cleanup{dir:dir.clone(),marker:marker.clone(),armed:true,marker_owned:false};
    use std::io::Write;
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&marker).map_err(|e|e.to_string())?;
    cleanup.marker_owned=true;f.write_all(b"TECHCRAFT CSQ1 TEST ROOT\n").map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(dir.join("qa-estante-world.txt")).map_err(|e|e.to_string())?;
    f.write_all(b"TECHCRAFT CSQ1 TEST ROOM\n").map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;
    let mut w=World::new(qa::SEED);
    for x in 5..=11{for z in 4..=11{for y in 149..=154{
        let wall=x==5||x==11||z==4||z==11;
        let id=if y==154&&x==8&&z==7{GLOWSTONE}else if y==149||y==154||wall{STONE}else{AIR};
        w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    let state=qa::State{facing:0,shelf:Shelf::default()};
    w.set_block_quiet(qa::POS,state.id());w.set_block_quiet(qa::POS+IVec3::new(1,0,0),comparator_block(2,false,0));
    let items=ItemRegistry::new();let mut survival=SurvivalState::new();survival.mode=GameMode::Survival;
    survival.inventory.slots[0]=Some(ItemStack{name:ItemName::new("livro QA"),..ItemStack::new(&items,ITEM_BOOK,5)});
    let mut enchants=EnchantSet::new();enchants.set(Enchantment::Sharpness,3);
    survival.inventory.slots[1]=Some(ItemStack{name:ItemName::new("encanto QA"),enchants,..ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1)});
    let spawn=Vec3::new(8.5,150.,5.5);let player=PlayerSave::new(spawn,std::f32::consts::PI,0.,spawn,survival);
    let inner=save::game_to_bytes(&w,Some(&player),&Default::default());
    let path=dir.join("mundo.dvxl");qa::persist(&root,&path,&inner,&state,&items)?;
    let entry=WorldEntry{name:"QA Estante".into(),slug:"qa-estante".into(),dir:dir.clone(),save_path:path.clone(),
        seed:Some(qa::SEED),mode:Some(GameMode::Survival.name().to_string()),size_bytes:std::fs::metadata(&path).map_err(|e|e.to_string())?.len(),modified_unix:None};
    write_world_meta(&entry).map_err(|e|e.to_string())?;
    std::fs::OpenOptions::new().write(true).create_new(true).open(dir.join("LEIA-TESTE.txt")).map_err(|e|e.to_string())?
        .write_all(b"Use os livros dos slots 1 e 2. Clique no centro de cada uma das seis cavidades; remova e veja o comparador. Salve, reabra e confira os livros. Nao quebra nem coloca estante nesta sala.\n").map_err(|e|e.to_string())?;
    cleanup.armed=false;Ok(path)
}
#[cfg(test)]
#[test]
fn chiseled_bookshelf_stage_create_once_native(){
    let tmp=std::env::temp_dir().join(format!("tc-shelf-runtime-stage-{}",std::process::id()));
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _c=Clean(tmp.clone());let root=tmp.join("qa-estante-entalhada");
    std::fs::create_dir_all(root.join("mundos")).unwrap();std::fs::write(root.join("atualizador.txt"),b"off").unwrap();
    std::fs::write(root.join("techcraft-geral-root.txt"),b"mode=L\n").unwrap();
    let path=stage_scene(&root).unwrap();let old=std::fs::read(&path).unwrap();assert!(stage_scene(&root).is_err());assert_eq!(old,std::fs::read(&path).unwrap());
    assert!(crate::save::game_from_bytes(&old).is_err());
    let g=crate::chiseled_bookshelf_app_carrier::open(&root,&path,&ItemRegistry::new()).unwrap();
    assert!(g.world.qa_shelf.as_ref().unwrap().valid(&g.world));
    assert!(root.join("mundos/qa-estante/meta.cfg").is_file());
    println!("SHELF_STAGE_NATIVE_OK create_once=1 ordinary_refused=1 books=6 comparator=1 room_marker=1 meta=1");
}
