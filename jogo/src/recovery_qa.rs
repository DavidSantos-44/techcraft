//! Dedicated QA-only recovery compass. No normal activation or asset fallback.
use crate::{item::{ItemDef,ItemId,ITEM_COMPASS},crafting::Recipe,texpack::TexturePack};
use std::{cell::{Cell,RefCell},path::{Path,PathBuf},sync::OnceLock};
pub const COMPASS:ItemId=ItemId(4100);
pub const ECHO:ItemId=ItemId(4101);
pub const COMPASS_NAME:&str="bussola de recuperacao";
pub const ECHO_NAME:&str="fragmento de eco";
pub const ROOT_MARKER:&str="TECHCRAFT RECOVERY COMPASS QA 1\n";
pub const WORLD_MARKER:&str="TECHCRAFT RECOVERY COMPASS QA ROOM 1\n";
pub const SLUG:&str="qa-bussola-recuperacao";
pub const SEED:u64=94041;
pub const TABLE:crate::math::IVec3=crate::math::IVec3::new(3,150,8);
pub const ECHO_CHEST:crate::math::IVec3=crate::math::IVec3::new(6,150,11);
pub(crate) const ECHO_MARKER:&str="qa-recovery-echo-stage.txt";
pub(crate) fn echo_seed()->u64{crate::structures::hash_region(SEED,(ECHO_CHEST.x,ECHO_CHEST.z),0x4543484f)}
pub(crate) fn echo_marker(c:&crate::recovery_echo_catalog::Catalog)->String{
    format!("TECHCRAFT R ECHO MARGINAL 1\nsha256={}\nseed={}\ncount={}\n",c.digest(),echo_seed(),c.count(echo_seed()))
}
pub(crate) fn echo_catalog_for_stage(root:&Path,local:&Path)->Result<Option<crate::recovery_echo_catalog::Catalog>,String>{
    let marker=root.join(ECHO_MARKER);
    let meta=match marker.symlink_metadata(){Ok(m)=>m,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())};
    if !meta.is_file()||meta.file_type().is_symlink()||meta.len()>256{return Err("Invalid R echo marker".into());}
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("Redirected R echo marker".into());}}
    let cat=crate::vanilla_data::recovery_echo_catalog_from_local(local)?;
    if std::fs::read(marker).map_err(|e|e.to_string())?!=echo_marker(&cat).as_bytes(){return Err("R echo source/catalog digest mismatch".into());}
    Ok(Some(cat))
}
pub(crate) fn with_echo_stage_binding<T>(root:&Path,local:&Path,f:impl FnOnce()->Result<T,String>)->Result<T,String>{
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    let _binding=TempBinding::push(&root)?;
    let _pack=load_assets(local)?;
    f()
}

const ROOT_FILE:&str="qa-recovery-root.txt";
const WORLD_FILE:&str="qa-recovery-world.txt";
thread_local!{
    static TEMP_ROOT:RefCell<Option<PathBuf>>=const{RefCell::new(None)};
    static PRIVATE_READ:Cell<bool>=const{Cell::new(false)};
}
struct Runtime{root:PathBuf,pack:TexturePack}
static RUNTIME:OnceLock<Runtime>=OnceLock::new();
pub fn active()->bool{RUNTIME.get().is_some()||TEMP_ROOT.with(|s|s.borrow().is_some())}
pub fn runtime_active()->bool{RUNTIME.get().is_some()}
pub(crate) fn runtime_pack()->Option<&'static TexturePack>{RUNTIME.get().map(|r|&r.pack)}
pub const fn reserved(id:ItemId)->bool{id.0==4100||id.0==4101}
pub const ATLAS_EXTRA:u32=5;
const CELL:u32=20;
const GUTTER:u32=2;
// 3x3 cells per 64px page, four pages. Preserve every original 16px
// texel and duplicate 2px edge gutters rather than rescaling frames.
pub fn frame_cell(frame:u8)->(u16,u32,u32){
    let frame=frame.min(31);
    let base=(crate::texture::ATLAS_LAYERS+crate::texture::qa_atlas_extra())as u16;
    let index=u32::from(frame%9);
    (base+u16::from(frame/9),(index%3)*CELL+GUTTER,(index/3)*CELL+GUTTER)
}
pub fn compass_tile(frame:u8)->u16{frame_cell(frame).0}
pub fn echo_tile()->u16{compass_tile(0)+4}
pub fn frame_uv(frame:u8,uv:[f32;2])->[f32;2]{
    let (_,x,y)=frame_cell(frame);
    [(x as f32+16.*uv[0])/64.,(y as f32+16.*uv[1])/64.]
}
pub fn item_defs()->[ItemDef;2]{[
    ItemDef{id:COMPASS,name:COMPASS_NAME,max_stack:64,places:None,tool:None,armor:None,food:None,color:[0.22,0.65,0.67],tile:compass_tile(0)},
    ItemDef{id:ECHO,name:ECHO_NAME,max_stack:64,places:None,tool:None,armor:None,food:None,color:[0.12,0.46,0.46],tile:echo_tile()}
]}
pub fn recipe()->Recipe{
    let mut pattern=vec![Some(ECHO);9];pattern[4]=Some(ITEM_COMPASS);
    Recipe{name:COMPASS_NAME,pattern,width:3,height:3,ingredients:Vec::new(),output:COMPASS,output_count:1,initial_planks:None}
}
fn markers(root:&Path)->bool{
    std::fs::read(root.join(ROOT_FILE)).ok().as_deref()==Some(ROOT_MARKER.as_bytes())
    &&std::fs::read(root.join("mundos").join(SLUG).join(WORLD_FILE)).ok().as_deref()==Some(WORLD_MARKER.as_bytes())
}
pub fn matches(path:&Path)->bool{
    let check=|root:&Path|markers(root)&&path.file_name().and_then(|s|s.to_str())==Some("mundo.dvxl")
        &&path.parent().and_then(|p|p.canonicalize().ok()).as_ref()==Some(&root.join("mundos").join(SLUG));
    if let Some(runtime)=RUNTIME.get(){return check(&runtime.root);}
    TEMP_ROOT.with(|r|r.borrow().as_ref().is_some_and(|root|check(root)))
}
fn complete(pack:&TexturePack)->bool{
    (0..32u8).all(|f|pack.tile(compass_tile(f)).is_some()&&pack.recovery_compass_sprite(f).is_some())
        &&pack.tile(echo_tile()).is_some()&&pack.item_icon(ECHO_NAME).is_some()&&pack.item_icon(COMPASS_NAME).is_some()
}
struct TempBinding;
impl TempBinding{
    fn push(root:&Path)->Result<Self,String>{
        if active()||!markers(root){return Err("invalid or nested recovery scope".into());}
        #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
        if crate::stonecutter_station_qa::active(){return Err("recovery/stonecutter scopes conflict".into());}
        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        if crate::chiseled_bookshelf_runtime::active(){return Err("recovery/shelf scopes conflict".into());}
        TEMP_ROOT.with(|r|*r.borrow_mut()=Some(root.to_path_buf()));Ok(Self)
    }
}
impl Drop for TempBinding{fn drop(&mut self){TEMP_ROOT.with(|r|*r.borrow_mut()=None);}}
fn load_assets(source:&Path)->Result<TexturePack,String>{
    let pack=crate::texpack::load_from_path(source)?;
    if !complete(&pack){return Err("local recovery compass frames or echo shard missing".into());}
    Ok(pack)
}
/// Feature alone is inert. Only an authenticated R root, both explicit
/// markers and a local reference path can enable these private IDs.
pub fn initialize_runtime()->Result<bool,String>{
    let Some((root,local))=crate::launch_root::authenticated_recovery_scope()else{return Ok(false);};
    let root=root.to_path_buf();
    let _echo=echo_catalog_for_stage(&root,local)?;
    let binding=TempBinding::push(&root)?;
    let pack=load_assets(local)?;
    drop(binding);
    RUNTIME.set(Runtime{root,pack}).map_err(|_|"runtime already installed".to_string())?;
    Ok(true)
}
#[cfg(test)]
pub struct Scope{_binding:TempBinding,pub pack:TexturePack}
#[cfg(test)]
impl Scope{
    pub fn enter(root:&Path,source:&Path)->Result<Self,String>{
        let root=root.canonicalize().map_err(|e|e.to_string())?;
        let binding=TempBinding::push(&root)?;
        let pack=load_assets(source)?;
        Ok(Self{_binding:binding,pack})
    }
}
// Private save claims only after this world's explicit player record.
// Reset even on malformed payloads/early return.
pub(crate) struct ReadGuard;
impl ReadGuard{
    pub(crate) fn begin()->Self{assert!(!PRIVATE_READ.with(Cell::get));Self}
    pub(crate) fn mark(&self){assert!(active());PRIVATE_READ.with(|p|p.set(true));}
}
impl Drop for ReadGuard{fn drop(&mut self){PRIVATE_READ.with(|p|p.set(false));}}
pub(crate) fn private_read()->bool{active()&&PRIVATE_READ.with(Cell::get)}
