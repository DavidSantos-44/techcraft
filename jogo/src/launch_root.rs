//! Binding do processo da prévia geral. O launcher prepara o root, mas
//! o próprio executável verifica a identidade antes de log, cwd ou saves.
//! Sem modo explícito, o comportamento legado (exe-dir) é intocado.
use std::{collections::HashMap,ffi::OsString,fs,path::{Path,PathBuf}};
use crate::{updater::sha256_hex,vanilla_data::parse_json};

pub const MODE_ENV:&str="TECHCRAFT_GERAL_LAUNCH_MODE";
pub const ROOT_ENV:&str="TECHCRAFT_GERAL_LAUNCH_ROOT";
pub const CHECK_ARG:&str="--techcraft-launch-root-check";
const ROOT_MARKER:&str="techcraft-geral-root.txt";
const MAX_HASH_FILE:u64=256*1024*1024;
const PERF_FLAGS:[&str;5]=["TECHCRAFT_MALHA_PARCIAL","TECHCRAFT_ENTITY_FACE_ARRAY","TECHCRAFT_PERF_HUD_EXATO","TECHCRAFT_PERF_VISIBLE_QUEUE","TECHCRAFT_PERF_FRUSTUM_MASK"];
const T_ROOT_FLAGS:[&str;7]=["TECHCRAFT_QA_END_NATIVO_ROOT","TECHCRAFT_QA_PHANTOM_ROOT","TECHCRAFT_QA_CAT_ROOT","TECHCRAFT_QA_END_SHIP_DEFERRED_ROOT","TECHCRAFT_QA_END_TRAIL_DEFERRED_ROOT","TECHCRAFT_QA_SHULKER_ROOT","TECHCRAFT_QA_AVANCOS"];
const LIGHT_HYBRID_ROOT:&str="TECHCRAFT_QA_LIGHT_HYBRID_ROOT";
const LIGHT_HYBRID_MARKER:&str="qa-light-hybrid-root.txt";
const LIGHT_HYBRID_REPORT:&str="resultado-luz.txt";
const MAP_CACHE_FLAG:&str="TECHCRAFT_QA_CONNECTIVITY_MAP";
const MAP_CACHE_ROOT:&str="TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT";
const MESH_BITSET_FLAG:&str="TECHCRAFT_QA_MESH_BITSET";
const MESH_BITSET_ROOT:&str="TECHCRAFT_QA_MESH_BITSET_ROOT";
const RSB_FLAG:&str="TECHCRAFT_QA_REDSTONE_BLOCK";
const RSB_ROOT:&str="TECHCRAFT_QA_REDSTONE_BLOCK_ROOT";
const COMPOSTER_FLAG:&str="TECHCRAFT_QA_COMPOSTER";
const COMPOSTER_ROOT:&str="TECHCRAFT_QA_COMPOSTER_ROOT";
const SHELF_FLAG:&str="TECHCRAFT_QA_SHELF";
const SHELF_ROOT:&str="TECHCRAFT_QA_SHELF_ROOT";
const STC_FLAG:&str="TECHCRAFT_QA_STONECUTTER";
const STC_ROOT:&str="TECHCRAFT_QA_STONECUTTER_ROOT";
const RECOVERY_FLAG:&str="TECHCRAFT_QA_RECOVERY_COMPASS";
const RECOVERY_ROOT:&str="TECHCRAFT_QA_RECOVERY_ROOT";
const JAVA_END_FLAG:&str="TECHCRAFT_QA_END_JAVA";
const JAVA_END_ROOT:&str="TECHCRAFT_QA_END_JAVA_ROOT";
const END_JAVA_PREVIEW_VERSION:u16=if cfg!(feature="qa-end-panorama"){50}else if cfg!(feature="qa-end-chorus-runtime"){49}else if cfg!(feature="qa-end-small-islands"){48}else{47};
pub(crate) const END_JAVA_ROOT_MARKER:&[u8]=if cfg!(feature="qa-end-panorama"){b"TECHCRAFT END JAVA ROOT 4\n"}else if cfg!(feature="qa-end-chorus-runtime"){b"TECHCRAFT END JAVA ROOT 3\n"}else if cfg!(feature="qa-end-small-islands"){b"TECHCRAFT END JAVA ROOT 2\n"}else{b"TECHCRAFT END JAVA ROOT 1\n"};
pub(crate) const END_JAVA_ROOM_MARKER:&[u8]=if cfg!(feature="qa-end-panorama"){b"TECHCRAFT END JAVA ROOM 4\nseed=42\n"}else if cfg!(feature="qa-end-chorus-runtime"){b"TECHCRAFT END JAVA ROOM 3\nseed=42\n"}else if cfg!(feature="qa-end-small-islands"){b"TECHCRAFT END JAVA ROOM 2\nseed=42\n"}else{b"TECHCRAFT END JAVA ROOM 1\nseed=42\n"};
pub(crate) const END_JAVA_SAVE_MAGIC:[u8;4]=if cfg!(feature="qa-end-chorus-runtime"){*b"EJW4"}else if cfg!(feature="qa-end-small-islands"){*b"EJW3"}else{*b"EJW2"};

const T_LIGHT_FLAGS:[&str;2]=["TECHCRAFT_QA_LIGHT_CLOSURE","TECHCRAFT_QA_DIRECT_SKY"];
const T_BOOL_FLAGS:[&str;3]=["TECHCRAFT_QA_PHANTOM_TIMING","TECHCRAFT_QA_PHANTOM_NATURAL","TECHCRAFT_QA_ICONES"];

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Binding{mode:Option<String>,root:PathBuf,redstone:bool,stonecutter_jar:Option<PathBuf>,omen_app:bool,feather_room:bool,wolf_care:bool,rod_room:bool,snowball_room:bool,trial_visual14:bool,golem_creation:bool,mesh_bitset:bool,grindstone_room:bool,connectivity_map:bool,recovery_jar:Option<PathBuf>,shelf_jar:Option<PathBuf>,composter_jar:Option<PathBuf>,composter_dual:bool,bat_room:bool,endermite_room:bool,java_end_jar:Option<PathBuf>}
impl Binding{
    pub fn root(&self)->&Path{&self.root}
    pub fn mode(&self)->&str{self.mode.as_deref().unwrap_or("normal")}
    pub fn mesh_bitset(&self)->bool{self.mesh_bitset}
    pub fn connectivity_map(&self)->bool{self.connectivity_map}
    pub fn grindstone_room(&self)->bool{self.grindstone_room}
    pub fn is_general(&self)->bool{self.mode.is_some()}
}
static PROCESS_BINDING:std::sync::OnceLock<Binding>=std::sync::OnceLock::new();
/// Chamado uma vez pelo main depois da validação real do processo.
pub fn install_process_binding(binding:&Binding)->Result<(),Error>{
    PROCESS_BINDING.set(binding.clone()).map_err(|_|Error::Flags)
}
/// Outros módulos QA podem verificar a raiz aprovada, sem reabrir o
/// manifesto nem confiar em env por conta própria.
pub fn authenticated_general_root(mode:&str)->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()==mode&&b.stonecutter_jar.is_none()&&b.recovery_jar.is_none()&&b.shelf_jar.is_none()&&b.composter_jar.is_none()&&b.java_end_jar.is_none()).map(Binding::root)
}
#[cfg(feature="qa-end-java-runtime")]
pub(crate) fn authenticated_java_end_scope()->Option<(&'static Path,&'static Path)>{
    let b=PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="E")?;
    Some((b.root(),b.java_end_jar.as_deref()?))
}
#[cfg(feature="qa-end-normal-world")]
pub(crate) fn ordinary_end_root()->Option<&'static Path>{
    // No signed QA mode or legacy experimental N room borrows this
    // authority. Ordinary launch identity is installed once by main.
    PROCESS_BINDING.get().filter(|b|!b.is_general()&&b.mode()=="normal").map(Binding::root)
}
#[cfg(feature="qa-composter-runtime")]
pub(crate) fn authenticated_composter_scope()->Option<(&'static Path,&'static Path,bool)>{
    let b=PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="P"&&b.stonecutter_jar.is_none()&&b.recovery_jar.is_none()&&b.shelf_jar.is_none())?;
    Some((b.root(),b.composter_jar.as_deref()?,b.composter_dual))
}
/// Isolated R scope. The heap-owned root and local JAR are captured by
/// select, not supplied again by mutable environment variables.
#[cfg(feature="qa-recovery-compass-runtime")]
pub(crate) fn authenticated_recovery_scope()->Option<(&'static Path,&'static Path)>{
    let b=PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="R"&&b.stonecutter_jar.is_none()&&b.shelf_jar.is_none())?;
    Some((b.root(),b.recovery_jar.as_deref()?))
}
/// Dedicated L identity never borrows normal/T/C or performance authorization.
#[cfg(feature="qa-chiseled-bookshelf-runtime")]
pub fn authenticated_shelf_scope()->Option<(&'static Path,&'static Path)>{
    let b=PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="L"&&b.stonecutter_jar.is_none()&&b.recovery_jar.is_none())?;
    Some((b.root(),b.shelf_jar.as_deref()?))
}
/// Immutable permission captured only by select() after all checks.
pub fn authenticated_stonecutter_scope()->Option<(&'static Path,&'static Path)>{
    let binding=PROCESS_BINDING.get().filter(|b|b.is_general()&&matches!(b.mode(),"T"|"C"))?;
    Some((binding.root(),binding.stonecutter_jar.as_deref()?))
}
/// Modern C proof may mutate only an explicitly marked disposable copy.
#[cfg(feature="qa-stonecutter-runtime")]
pub(crate) fn stonecutter_process_proof_allowed()->bool{
    let Some(b)=PROCESS_BINDING.get().filter(|b|b.stonecutter_jar.is_some())else{return false;};
    b.mode()=="T"||(b.mode()=="C"&&read(&b.root().join("qa-stonecutter-process-proof.txt"),128).ok().as_deref()==Some(b"TECHCRAFT STONECUTTER DISPOSABLE PROCESS PROOF 1\n"))
}
/// Only the explicitly declared, checked G30 Omen room can use the
/// shared clock. A generic legacy T binding is insufficient.
#[cfg(feature="qa-omen-app")]
pub(crate) fn authenticated_omen_root()->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.omen_app&&b.stonecutter_jar.is_none()).map(Binding::root)
}
/// A copied Feather room and generic T are insufficient without the explicit
/// G30 manifest capability captured in the actual process binding.
#[cfg(feature="qa-feather-runtime-room")]
pub(crate) fn authenticated_feather_root()->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.feather_room&&b.stonecutter_jar.is_none()).map(Binding::root)
}
/// Only the G31 explicit Wolf care capability can authorize this room.
/// Legacy T, normal and the dedicated stonecutter identity remain off.
#[cfg(feature="qa-wolf-armor-repair")]
pub(crate) fn authenticated_wolf_care_root()->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.wolf_care&&b.stonecutter_jar.is_none()).map(Binding::root)
}
#[cfg(feature="qa-rod-runtime-room")]
pub(crate) fn authenticated_rod_root()->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.rod_room&&b.stonecutter_jar.is_none()).map(Binding::root)
}
/// Explicit G31 T room; other prepared T scenes remain accessible.
#[cfg(feature="qa-player-snowball-runtime")]
pub fn authenticated_snowball_root()->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.snowball_room&&b.stonecutter_jar.is_none()).map(Binding::root)
}
/// Separate exclusive Visual14 room, never inherited from adjacent Omen or generic T.
#[cfg(feature="qa-trial-vault-origin")]
pub fn authenticated_trial_visual_root()->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.trial_visual14&&b.stonecutter_jar.is_none()).map(Binding::root)
}
/// Player-created golems use an independent signed GQA1 room only.
#[cfg(feature="qa-golem-creation-app")]
pub fn authenticated_golem_creation_root()->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.golem_creation&&b.stonecutter_jar.is_none()).map(Binding::root)
}
pub fn authenticated_redstone_scope()->bool{
    PROCESS_BINDING.get().is_some_and(|b|b.mode()=="T"&&b.redstone)
}
#[cfg(feature="qa-mesh-ordered-bitset")]
pub(crate) fn authenticated_mesh_bitset_scope()->bool{
    PROCESS_BINDING.get().is_some_and(|b|b.mode()=="M-B"&&b.mesh_bitset&&b.stonecutter_jar.is_none())
}
fn mesh_bitset_scope(env:&Env,root:&Path)->bool{
    cfg!(feature="qa-mesh-ordered-bitset")&&env.value(MESH_BITSET_FLAG,"1")&&same_path(env,MESH_BITSET_ROOT,root)
        &&read(&root.join("qa-mesh-bitset-root.txt"),128).is_ok_and(|v|v==b"TECHCRAFT QA MESH BITSET ROOT 1\n")
}
#[cfg(feature="qa-connectivity-map-retention")]
pub(crate) fn authenticated_connectivity_map_scope()->bool{
    PROCESS_BINDING.get().is_some_and(|b|b.mode()=="M-B"&&b.connectivity_map&&!b.mesh_bitset&&b.stonecutter_jar.is_none())
}
fn connectivity_map_scope(env:&Env,root:&Path)->bool{
    cfg!(feature="qa-connectivity-map-retention")&&env.value(MAP_CACHE_FLAG,"1")&&same_path(env,MAP_CACHE_ROOT,root)
        &&read(&root.join("qa-connectivity-map-root.txt"),128).is_ok_and(|v|v==b"TECHCRAFT QA CONNECTIVITY MAP ROOT 1\n")
}
#[cfg(feature="qa-light-hybrid-runtime")]
pub(crate) fn authenticated_light_hybrid_enabled()->bool{
    PROCESS_BINDING.get().is_some_and(|b|b.mode()=="H-B")
}
#[cfg(feature="qa-light-hybrid-runtime")]
pub(crate) fn authenticated_light_hybrid_root()->Option<(&'static Path,char)>{
    let b=PROCESS_BINDING.get()?;
    match b.mode(){"H-A"=>Some((b.root(),'A')),"H-B"=>Some((b.root(),'B')),_=>None}
}
/// Tests and purpose-built headless examples can opt in without the
/// game main. Once main installs a binding, only authenticated T may
/// read the light diagnostic flags; inherited normal-mode flags are off.
#[cfg(feature="qa-light-boundary-closure")]
pub(crate) fn permits_light_qa_in_process()->bool{
    PROCESS_BINDING.get().map_or(true, |b|b.is_general()&&b.mode()=="T"&&b.stonecutter_jar.is_none())
}
#[cfg(feature="qa-light-boundary-closure")]
pub fn light_qa_modes()->(bool,bool){
    (crate::fluid::boundary_closure_enabled(),crate::light::direct_sky_enabled())
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Path,Link,Manifest,Marker,Flags,Updater,Root,Cwd,Tree,MeshIdentity,Io}
struct Env(HashMap<OsString,OsString>);
impl Env{
    fn process()->Self{Self(std::env::vars_os().collect())}
    fn text(&self,n:&str)->Option<&str>{self.0.get(std::ffi::OsStr::new(n)).and_then(|v|v.to_str())}
    fn present(&self,n:&str)->bool{self.0.get(std::ffi::OsStr::new(n)).is_some_and(|v|!v.is_empty())}
    fn value(&self,n:&str,v:&str)->bool{self.text(n)==Some(v)}
    fn path(&self,n:&str)->Option<PathBuf>{self.0.get(std::ffi::OsStr::new(n)).filter(|v|!v.is_empty()).map(PathBuf::from)}
    fn qa_keys(&self)->impl Iterator<Item=&str>{
        self.0.iter().filter_map(|(k,v)|k.to_str().filter(|k|k.starts_with("TECHCRAFT_QA_")&&!v.is_empty()))
    }
}
fn linked(m:&fs::Metadata)->bool{
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;m.file_type().is_symlink()||m.file_attributes()&0x400!=0}
    #[cfg(not(windows))]{m.file_type().is_symlink()}
}
fn real(path:&Path,dir:bool)->Result<(),Error>{
    let m=path.symlink_metadata().map_err(|_|Error::Path)?;
    if linked(&m){return Err(Error::Link);}
    if (dir&&!m.is_dir())||(!dir&&!m.is_file()){return Err(Error::Path);}
    Ok(())
}
fn read(path:&Path,limit:u64)->Result<Vec<u8>,Error>{
    real(path,false)?;
    if fs::metadata(path).map_err(|_|Error::Io)?.len()>limit{return Err(Error::Path);}
    let bytes=fs::read(path).map_err(|_|Error::Io)?;
    if bytes.len()as u64>limit{return Err(Error::Path);}Ok(bytes)
}
fn canonical(path:&Path)->Result<PathBuf,Error>{path.canonicalize().map_err(|_|Error::Path)}
fn hex(s:&str,n:usize)->bool{s.len()==n&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn text(raw:&[u8])->Result<String,Error>{
    let raw=raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw);
    Ok(std::str::from_utf8(raw).map_err(|_|Error::Io)?.replace("\r\n","\n"))
}
#[derive(Clone)]
struct Manifest{kind:String,version:u16,source:String,exe:String,qa_exe:Option<String>,perf_exe:Option<String>,golem_repair:bool,omen_app:bool,feather_room:bool,wolf_care:bool,rod_room:bool,snowball_room:bool,mesh_bitset_ab:bool,connectivity_map_ab:bool,rod_extended_loot:bool,wolf_absorption:bool,trial_visual_sha:Option<String>,golem_creation_sha:Option<String>,stonecutter_exe:Option<String>,grindstone_room:bool,recovery_exe:Option<String>,shelf_exe:Option<String>,light_hybrid_exe:Option<String>,composter_exe:Option<String>,composter_dual:bool,bat_room:bool,endermite_room:bool,focus_llama:bool}
impl Manifest{
    fn hash_for_mode(&self,mode:&str)->&str{if mode=="T"{self.qa_exe.as_deref().unwrap_or(&self.exe)}else if matches!(mode,"S"|"M-A"|"M-B"){self.perf_exe.as_deref().unwrap_or(&self.exe)}else if mode=="R"{self.recovery_exe.as_deref().unwrap_or(&self.exe)}else if mode=="L"{self.shelf_exe.as_deref().unwrap_or(&self.exe)}else if mode=="P"{self.composter_exe.as_deref().unwrap_or(&self.exe)}else if matches!(mode,"H-A"|"H-B"){self.light_hybrid_exe.as_deref().unwrap_or(&self.exe)}else{&self.exe}}
    fn hash_for_scope(&self,mode:&str,stonecutter:bool)->&str{if stonecutter{self.stonecutter_exe.as_deref().expect("validated Stonecutter scope")}else{self.hash_for_mode(mode)}}
}
const ASTRA_ANY:bool=cfg!(feature="qa-camaras")||cfg!(feature="qa-cidade-ancestral");
const ASTRA_BOTH:bool=cfg!(feature="qa-camaras")&&cfg!(feature="qa-cidade-ancestral");
fn manifest(package:&Path)->Result<Manifest,Error>{
    let raw=read(&package.join("previa-manifesto.json"),16*1024)?;
    let raw=raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw);
    let json=parse_json(raw).map_err(|_|Error::Manifest)?;
    let field=|n|json.get(n).and_then(|x|x.as_str()).map(str::to_owned).ok_or(Error::Manifest);
    let kind=field("tipo")?;let source=field("fonte")?;let exe=field("sha256")?;
    let version=kind.strip_prefix("previa-geral-").and_then(|v|v.parse::<u16>().ok()).ok_or(Error::Manifest)?;
    if !(23..=50).contains(&version)||!hex(&source,40)||!hex(&exe,64){return Err(Error::Manifest);}
    // Focused user packages are a separate explicit version; old full
    // G43–45 manifests continue requiring all their previous identities.
    let focus_llama=if version==46{
        const FIELDS:[&str;10]=["tipo","fonte","sha256","sha256_recovery","qa_focus_only","qa_bat_native","qa_endermite_native","qa_focus_llama","atualizador","mundos"];
        let entries=json.as_obj().ok_or(Error::Manifest)?;
        if entries.len()!=FIELDS.len()||!FIELDS.iter().all(|name|entries.iter().filter(|(key,_)|key==name).count()==1)
            ||json.get("qa_focus_only").and_then(|v|v.as_bool())!=Some(true)
            ||json.get("atualizador").and_then(|v|v.as_str())!=Some("off"){return Err(Error::Manifest);}
        let llama=json.get("qa_focus_llama").and_then(|v|v.as_bool()).ok_or(Error::Manifest)?;
        if json.get("mundos").and_then(|v|v.as_f64())!=Some(if llama{4.}else{3.}){return Err(Error::Manifest);}
        llama
    }else if matches!(version,47|48|49|50){
        const FIELDS:[&str;7]=["tipo","fonte","sha256","qa_focus_only","qa_end_java","atualizador","mundos"];
        let entries=json.as_obj().ok_or(Error::Manifest)?;
        let small=version>=48;let chorus=version>=49;let scenic=version==50;
        if entries.len()!=FIELDS.len()+usize::from(small)+usize::from(chorus)+2*usize::from(scenic)||!FIELDS.iter().all(|name|entries.iter().filter(|(key,_)|key==name).count()==1)
            ||small&&(json.get("qa_end_small_islands").and_then(|v|v.as_bool())!=Some(true)||entries.iter().filter(|(k,_)|k=="qa_end_small_islands").count()!=1)
            ||!small&&json.get("qa_end_small_islands").is_some()
            ||chorus&&(json.get("qa_end_chorus").and_then(|v|v.as_bool())!=Some(true)||entries.iter().filter(|(k,_)|k=="qa_end_chorus").count()!=1)
            ||!chorus&&json.get("qa_end_chorus").is_some()
            ||scenic&&["qa_end_panorama","qa_end_local_sky"].iter().any(|&k|json.get(k).and_then(|v|v.as_bool())!=Some(true)||entries.iter().filter(|(a,_)|a==k).count()!=1)
            ||!scenic&&["qa_end_panorama","qa_end_local_sky"].iter().any(|&k|json.get(k).is_some())
            ||json.get("qa_focus_only").and_then(|v|v.as_bool())!=Some(true)
            ||json.get("qa_end_java").and_then(|v|v.as_bool())!=Some(true)
            ||json.get("atualizador").and_then(|v|v.as_str())!=Some("off")
            ||json.get("mundos").and_then(|v|v.as_f64())!=Some(1.){return Err(Error::Manifest);}
        false
    }else{
        if json.get("qa_focus_only").is_some()||json.get("qa_focus_llama").is_some()||json.get("qa_end_java").is_some()||json.get("qa_end_small_islands").is_some()||json.get("qa_end_chorus").is_some()||json.get("qa_end_panorama").is_some()||json.get("qa_end_local_sky").is_some(){return Err(Error::Manifest);}
        false
    };
    let qa_exe=match json.get("sha256_qa"){
        None=>None,
        Some(v)=>{let raw=v.as_str().ok_or(Error::Manifest)?;if !hex(raw,64)||raw.eq_ignore_ascii_case(&exe){return Err(Error::Manifest);}Some(raw.to_ascii_lowercase())}
    };
    if matches!(version,28|29|30|31|32)&&qa_exe.is_none(){return Err(Error::Manifest);}
    let perf_exe=match json.get("sha256_perf"){
        None=>None,
        Some(v)=>{let raw=v.as_str().ok_or(Error::Manifest)?;
            if !matches!(version,38|39|40|41|42|43|44|45)||!hex(raw,64)||raw.eq_ignore_ascii_case(&exe)||qa_exe.as_ref().is_some_and(|q|q.eq_ignore_ascii_case(raw)){return Err(Error::Manifest);}
            Some(raw.to_ascii_lowercase())}
    };
    let golem_repair=match json.get("qa_golem_repair") {
        None=>false,
        Some(value) if matches!(version,29|30|31|32) && qa_exe.is_some() && value.as_bool()==Some(true)=>true,
        Some(_)=>return Err(Error::Manifest),
    };
    let omen_app=match json.get("qa_omen_app") {
        None=>false,
        Some(value) if matches!(version,30|31|32) && qa_exe.is_some() && value.as_bool()==Some(true)=>true,
        Some(_)=>return Err(Error::Manifest),
    };
    let feather_room=match json.get("qa_feather_room"){
        None=>false,
        Some(value) if matches!(version,30|31|32)&&qa_exe.is_some()&&value.as_bool()==Some(true)=>true,
        Some(_)=>return Err(Error::Manifest),
    };
    let wolf_care=match json.get("qa_wolf_care"){
        None=>false,
        Some(value) if matches!(version,31|32)&&qa_exe.is_some()&&value.as_bool()==Some(true)=>true,
        Some(_)=>return Err(Error::Manifest),
    };
    let rod_room=match json.get("qa_rod_room"){
        None=>false,
        Some(value) if matches!(version,31|32)&&qa_exe.is_some()&&feather_room&&value.as_bool()==Some(true)=>true,
        Some(_)=>return Err(Error::Manifest),
    };
    let snowball_room=match json.get("qa_snowball_room"){
        None=>false,
        Some(value) if matches!(version,31|32)&&qa_exe.is_some()&&value.as_bool()==Some(true)=>true,
        Some(_)=>return Err(Error::Manifest),
    };
    let mesh_bitset_ab=match json.get("qa_mesh_bitset_ab"){
        None if json.get("malha_bitset_helper_sha256").is_none()=>false,
        Some(value) if ((matches!(version,31|32)&&qa_exe.is_some())||(matches!(version,38|39|40|41|42|43|44|45)&&perf_exe.is_some()))&&value.as_bool()==Some(true)
            &&json.get("malha_bitset_helper_sha256").and_then(|x|x.as_str()).is_some_and(|x|hex(x,64))
            &&json.get("malha_preparador_sha256").and_then(|x|x.as_str()).is_some_and(|x|hex(x,64))=>true,
        _=>return Err(Error::Manifest),
    };
    let connectivity_map_ab=match json.get("qa_connectivity_map_ab"){
        None if json.get("malha_map_helper_sha256").is_none()=>false,
        Some(value) if ((version==31&&qa_exe.is_some())||(version==37&&qa_exe.is_none()&&!mesh_bitset_ab)||(matches!(version,38|39|40|41|42|43|44|45)&&perf_exe.is_some()))
            &&value.as_bool()==Some(true)
            &&json.get("malha_map_helper_sha256").and_then(|x|x.as_str()).is_some_and(|x|hex(x,64))
            &&json.get("malha_preparador_sha256").and_then(|x|x.as_str()).is_some_and(|x|hex(x,64))=>true,
        _=>return Err(Error::Manifest),
    };
    let rod_extended_loot=match json.get("qa_rod_extended_loot"){
        None=>false,
        Some(value) if version==32&&qa_exe.is_some()&&rod_room&&value.as_bool()==Some(true)=>true,
        Some(_)=>return Err(Error::Manifest),
    };
    let wolf_absorption=match json.get("qa_wolf_absorption"){
        None=>false,
        Some(value) if version==32&&qa_exe.is_some()&&wolf_care&&value.as_bool()==Some(true)=>true,
        Some(_)=>return Err(Error::Manifest),
    };
    let trial_visual_sha=match (json.get("qa_trial_visual14"),json.get("trial_visual_manifest_sha256")){
        (None,None)=>None,
        (Some(value),Some(hash)) if version==32&&qa_exe.is_some()&&omen_app&&value.as_bool()==Some(true)
            &&hash.as_str().is_some_and(|v|hex(v,64))=>Some(hash.as_str().unwrap().to_ascii_lowercase()),
        _=>return Err(Error::Manifest),
    };
    let golem_creation_sha=match (json.get("qa_golem_creation"),json.get("golem_creation_manifest_sha256")){
        (None,None)=>None,
        (Some(value),Some(hash)) if matches!(version,37|38|39|40|41|42|43|44|45)&&qa_exe.is_none()&&value.as_bool()==Some(true)
            &&hash.as_str().is_some_and(|v|hex(v,64))=>Some(hash.as_str().unwrap().to_ascii_lowercase()),
        _=>return Err(Error::Manifest),
    };
    let bat_room=match json.get("qa_bat_native"){None=>false,Some(v) if version>=39&&v.as_bool()==Some(true)&&json.as_obj().is_some_and(|o|o.iter().filter(|(k,_)|k=="qa_bat_native").count()==1)=>true,_=>return Err(Error::Manifest)};
    let endermite_room=match json.get("qa_endermite_native"){None=>false,Some(v) if version>=39&&v.as_bool()==Some(true)&&json.as_obj().is_some_and(|o|o.iter().filter(|(k,_)|k=="qa_endermite_native").count()==1)=>true,_=>return Err(Error::Manifest)};
    if matches!(version,45|46)&&!(bat_room&&endermite_room){return Err(Error::Manifest);}
    let grindstone_room=match json.get("qa_grindstone_room"){
        None=>false,Some(v)if matches!(version,38|39|40|41|42|43|44|45)&&v.as_bool()==Some(true)=>true,_=>return Err(Error::Manifest),
    };
    let stonecutter_exe=match json.get("sha256_stonecutter"){
        None=>None,
        Some(v)=>{let raw=v.as_str().ok_or(Error::Manifest)?;
            let legacy=matches!(version,29|30|31|32)&&qa_exe.is_some();
            let dedicated=matches!(version,39|40|41|42|43|44|45);
            if !(legacy||dedicated)||!hex(raw,64)||raw.eq_ignore_ascii_case(&exe)
                ||qa_exe.as_ref().is_some_and(|q|q.eq_ignore_ascii_case(raw))
                ||perf_exe.as_ref().is_some_and(|q|q.eq_ignore_ascii_case(raw)){return Err(Error::Manifest);}
            Some(raw.to_ascii_lowercase())}
    };
    // The previous candidate's T-wide capability is intentionally not
    // accepted. R always has a distinct executable identity.
    if json.get("qa_recovery_compass").is_some(){return Err(Error::Manifest);}
    let recovery_exe=match json.get("sha256_recovery"){
        None=>None,
        Some(v)=>{let raw=v.as_str().ok_or(Error::Manifest)?;
            let collision=json.as_obj().is_none_or(|o|o.iter().filter(|(k,_)|k=="sha256_recovery").count()!=1
                ||o.iter().any(|(k,v)|(k=="sha256"||k.starts_with("sha256_"))&&k!="sha256_recovery"
                    &&v.as_str().is_some_and(|h|h.eq_ignore_ascii_case(raw))));
            if !matches!(version,40|41|42|43|44|45|46)||!hex(raw,64)||raw.eq_ignore_ascii_case(&exe)||collision{return Err(Error::Manifest);}
            Some(raw.to_ascii_lowercase())}
    };
    // Shelf L must have a separate digest; the old T-wide opt-in is not
    // accepted. Check all sha256_* identities, including future R/K fields.
    if json.get("qa_shelf_room").is_some(){return Err(Error::Manifest);}
    let shelf_exe=match json.get("sha256_shelf"){
        None=>None,
        Some(v)=>{let raw=v.as_str().ok_or(Error::Manifest)?;
            let collision=json.as_obj().is_none_or(|o|o.iter().filter(|(k,_)|k=="sha256_shelf").count()!=1
                ||o.iter().any(|(k,v)|(k=="sha256"||k.starts_with("sha256_"))&&k!="sha256_shelf"
                    &&v.as_str().is_some_and(|h|h.eq_ignore_ascii_case(raw))));
            if !matches!(version,40|41|42|43|44|45)||!hex(raw,64)||raw.eq_ignore_ascii_case(&exe)||collision{return Err(Error::Manifest);}
            Some(raw.to_ascii_lowercase())}
    };
    let light_hybrid_exe=match (json.get("sha256_light_hybrid"),json.get("light_hybrid_helper_sha256"),json.get("light_hybrid_preparador_sha256")){
        (None,None,None)=>None,
        (Some(v),Some(helper),Some(prep))=>{
            let raw=v.as_str().ok_or(Error::Manifest)?;
            let collision=json.as_obj().is_none_or(|o|o.iter().filter(|(k,_)|k=="sha256_light_hybrid").count()!=1
                ||o.iter().any(|(k,v)|(k=="sha256"||k.starts_with("sha256_"))&&k!="sha256_light_hybrid"
                    &&v.as_str().is_some_and(|h|h.eq_ignore_ascii_case(raw))));
            if !matches!(version,42|43|44|45)||!hex(raw,64)||collision||!helper.as_str().is_some_and(|h|hex(h,64))||!prep.as_str().is_some_and(|h|hex(h,64)){return Err(Error::Manifest);}
            Some(raw.to_ascii_lowercase())
        },_=>return Err(Error::Manifest)
    };
    let composter_exe=match json.get("sha256_composter"){
        None=>None,
        Some(v)=>{let raw=v.as_str().ok_or(Error::Manifest)?;
            let collision=json.as_obj().is_none_or(|o|o.iter().filter(|(k,_)|k=="sha256_composter").count()!=1
                ||o.iter().any(|(k,v)|(k=="sha256"||k.starts_with("sha256_"))&&k!="sha256_composter"
                    &&v.as_str().is_some_and(|h|h.eq_ignore_ascii_case(raw))));
            if !matches!(version,43|44|45)||!hex(raw,64)||collision{return Err(Error::Manifest);}
            Some(raw.to_ascii_lowercase())}
    };
    if matches!(version,43|44|45)&&composter_exe.is_none(){return Err(Error::Manifest);}
    let composter_dual=match json.get("qa_composter_dual"){
        None=>false,
        Some(v) if matches!(version,43|44|45)&&composter_exe.is_some()&&v.as_bool()==Some(true)&&json.as_obj().is_some_and(|o|o.iter().filter(|(k,_)|k=="qa_composter_dual").count()==1)=>true,
        _=>return Err(Error::Manifest),
    };
    if matches!(version,44|45)&&!composter_dual{return Err(Error::Manifest);}
    if version==46&&recovery_exe.is_none(){return Err(Error::Manifest);}
    Ok(Manifest{kind,version,source:source.to_ascii_lowercase(),exe:exe.to_ascii_lowercase(),qa_exe,perf_exe,golem_repair,omen_app,feather_room,wolf_care,rod_room,snowball_room,mesh_bitset_ab,connectivity_map_ab,rod_extended_loot,wolf_absorption,trial_visual_sha,golem_creation_sha,stonecutter_exe,grindstone_room,recovery_exe,shelf_exe,light_hybrid_exe,composter_exe,composter_dual,bat_room,endermite_room,focus_llama})
}
fn marker(m:&Manifest,mode:&str,relative:&str)->String{
    format!("TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo={}\nsource={}\nexe_sha256={}\nrelative={relative}",m.kind,m.source,m.hash_for_scope(mode,relative=="qa-cortador-pedra"))
}
fn expected_root(package:&Path,root:&Path,mode:&str)->Result<String,Error>{
    let leaf=match mode{"E"=>"qa-end-procedural","T"=>"qa-end-nativo","N"=>"mundo-livre","S"=>"mundo-nascentes-piloto","R"=>"qa-bussola-recuperacao","L"=>"qa-estante-entalhada","P"=>"qa-compoteira",
        "M-A"|"M-B"|"H-A"|"H-B"=>{
            let pair=root.parent().ok_or(Error::Root)?;
            if pair.parent()!=Some(package){return Err(Error::Root);}
            real(pair,true)?;
            let pair=pair.file_name().and_then(|x|x.to_str()).ok_or(Error::Root)?;
            let prefix=if matches!(mode,"H-A"|"H-B"){"reluz-ab-"}else{"malha-ab-"};
            let id=pair.strip_prefix(prefix).ok_or(Error::Root)?;
            if !hex(id,32){return Err(Error::Root);}
            let sub=if matches!(mode,"M-A"|"H-A"){"A"}else{"B"};
            if root.file_name().and_then(|x|x.to_str())!=Some(sub){return Err(Error::Root);}
            return Ok(format!("{pair}/{sub}"));
        },_=>return Err(Error::Flags)};
    if root!=package.join(leaf){return Err(Error::Root);}
    Ok(leaf.to_owned())
}
fn tree(root:&Path)->Result<(),Error>{
    // Toda saída relativa do jogo fica sob root; não apenas mundo.dvxl.
    // Recusa links/reparse, escopos enormes e profundidade inesperada.
    let mut todo=vec![(root.to_owned(),0u8)];let mut count=0usize;
    while let Some((folder,depth))=todo.pop(){
        if depth>12{return Err(Error::Tree);}
        for item in fs::read_dir(folder).map_err(|_|Error::Tree)?{
            let entry=item.map_err(|_|Error::Tree)?;
            let m=entry.path().symlink_metadata().map_err(|_|Error::Tree)?;
            if linked(&m){return Err(Error::Link);}
            count+=1;if count>32768{return Err(Error::Tree);}
            if m.is_dir(){todo.push((entry.path(),depth+1));}
            else if !m.is_file(){return Err(Error::Tree);}
        }
    }Ok(())
}
fn same_path(env:&Env,n:&str,root:&Path)->bool{
    env.path(n).is_some_and(|p|p.is_absolute()&&real(&p,true).is_ok()&&canonical(&p).is_ok_and(|p|p==root))
}
fn redstone_scope(env:&Env,root:&Path)->bool{
    cfg!(feature="qa-redstone-block")&&env.value(RSB_FLAG,"1")&&same_path(env,RSB_ROOT,root)
        &&read(&root.join("qa-redstone-block-root.txt"),64).ok().and_then(|b|text(&b).ok())
            .is_some_and(|s|s.trim()=="TECHCRAFT QA REDSTONE BLOCK ROOT 1")
        &&real(&root.join("mundos/qa-bloco-redstone"),true).is_ok()
        &&real(&root.join("mundos/qa-bloco-redstone/meta.cfg"),false).is_ok()
        &&real(&root.join("mundos/qa-bloco-redstone/mundo.dvxl"),false).is_ok()
}
fn astra_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [("qa-astra-root.txt","TECHCRAFT QA ASTRA ROOT 1\n"),("qa-end-procedural.txt","TECHCRAFT QA END PROCEDURAL 1\n")]{
        if read(&root.join(name),128)?!=expected.as_bytes(){return Err(Error::Marker);}
    }
    for slug in ["qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural"]{
        let scene=root.join("mundos").join(slug);real(&scene,true)?;
        real(&scene.join("meta.cfg"),false)?;real(&scene.join("mundo.dvxl"),false)?;
    }Ok(())
}
fn focused_t_scope(root:&Path,llama:bool)->Result<(),Error>{
    let worlds=root.join("mundos");
    let mut expected=vec![worlds.join("qa-morcego-nativo"),worlds.join("qa-endermite-nativo")];
    if llama{
        expected.push(worlds.join("qa-lhama-trela"));
        if !cfg!(feature="qa-llama-player-lead"){return Err(Error::Flags);}
        for (name,magic) in [("qa-llama-lead-root.txt",b"TECHCRAFT LLAMA LEAD ROOT 1\n".as_slice()),
            ("mundos/qa-lhama-trela/qa-llama-lead-room.txt",b"TECHCRAFT LLAMA LEAD ROOM 1\n".as_slice())]{
            if read(&root.join(name),128)?!=magic{return Err(Error::Marker);}
        }
    }else if root.join("qa-llama-lead-root.txt").symlink_metadata().is_ok(){return Err(Error::Marker);}
    for room in &expected{real(room,true)?;real(&room.join("meta.cfg"),false)?;real(&room.join("mundo.dvxl"),false)?;}
    let dirs=fs::read_dir(&worlds).map_err(|_|Error::Io)?.collect::<Result<Vec<_>,_>>().map_err(|_|Error::Io)?;
    if dirs.len()!=expected.len()||dirs.iter().any(|e|!expected.contains(&e.path())){return Err(Error::Root);}
    for old in ["qa-astra-root.txt","qa-end-procedural.txt","qa-redstone-block-root.txt"]{
        if root.join(old).symlink_metadata().is_ok(){return Err(Error::Marker);}
    }
    Ok(())
}
fn pearl_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [("qa-pearl-root.txt","TECHCRAFT QA PEARL ROOT 1\n"),
        ("mundos/qa-pearl-clock/qa-pearl-world.txt","TECHCRAFT QA PEARL ROOM 1\n")]{
        if read(&root.join(name),128)?!=expected.as_bytes(){return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-pearl-clock");
    real(&scene,true)?;real(&scene.join("meta.cfg"),false)?;real(&scene.join("mundo.dvxl"),false)?;
    Ok(())
}
fn mansion_scene_scope(root:&Path)->Result<(),Error>{
    let scene=root.join("mundos/qa-mansao-nativa");
    real(&scene,true)?;real(&scene.join("meta.cfg"),false)?;real(&scene.join("mundo.dvxl"),false)?;Ok(())
}
fn golem_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [("qa-golem-repair-root.txt","TECHCRAFT QA GOLEM REPAIR ROOT 1\n"),("mundos/qa-reparo-golem/qa-golem-repair-world.txt","TECHCRAFT QA GOLEM REPAIR WORLD 1\n")]{
        if read(&root.join(name),128)?!=expected.as_bytes(){return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-reparo-golem");real(&scene,true)?;real(&scene.join("meta.cfg"),false)?;real(&scene.join("mundo.dvxl"),false)?;Ok(())
}
fn omen_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [("qa-omen-app-root.txt","TECHCRAFT QA OMEN APP ROOT 1\n"),("mundos/qa-agouro-compartilhado/qa-omen-app-world.txt","TECHCRAFT QA OMEN APP WORLD 1\n")]{if read(&root.join(name),128)?!=expected.as_bytes(){return Err(Error::Marker);}}
    let scene=root.join("mundos/qa-agouro-compartilhado");real(&scene,true)?;real(&scene.join("meta.cfg"),false)?;real(&scene.join("mundo.dvxl"),false)?;Ok(())
}
fn feather_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [("qa-feather-root.txt",b"TECHCRAFT QA FEATHER ROOT 1\n".as_slice()),
        ("mundos/qa-feather-falling/qa-feather-room.txt",b"TECHCRAFT QA FEATHER ROOM 1\nseed=291211\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-feather-falling");real(&scene,true)?;
    for file in ["meta.cfg","mundo.dvxl","LEIA-TESTE.txt"]{real(&scene.join(file),false)?;}
    Ok(())
}
fn wolf_care_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [("qa-wolf-repair-root.txt",b"TECHCRAFT QA WOLF REPAIR ROOT 1\n".as_slice()),
        ("mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt",b"TECHCRAFT QA WOLF REPAIR WORLD 1\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-reparo-armadura-lobo");real(&scene,true)?;
    for file in ["meta.cfg","mundo.dvxl"]{real(&scene.join(file),false)?;}
    Ok(())
}
fn rod_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [("qa-rod-root.txt",b"TECHCRAFT QA ROD ROOT 1\n".as_slice()),
        ("mundos/qa-rod-fishing/qa-rod-room.txt",b"TECHCRAFT QA ROD ROOM 1\nseed=291212\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-rod-fishing");real(&scene,true)?;
    for file in ["meta.cfg","mundo.dvxl","LEIA-TESTE.txt"]{real(&scene.join(file),false)?;}
    Ok(())
}
fn snowball_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [("qa-snowball-root.txt",b"TECHCRAFT QA SNOWBALL ROOT 1\n".as_slice()),
        ("mundos/qa-bola-de-neve/qa-snowball-world.txt",b"TECHCRAFT QA SNOWBALL ROOM 1\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-bola-de-neve");real(&scene,true)?;
    for file in ["meta.cfg","mundo.dvxl"]{real(&scene.join(file),false)?;}
    Ok(())
}
fn trial_visual_scene_scope(root:&Path,manifest_sha:&str)->Result<(),Error>{
    for (name,expected) in [
        ("qa-omen-visual14-root.txt",b"TECHCRAFT QA OMEN VISUAL14 ROOT 1\n".as_slice()),
        ("mundos/qa-agouro-visual-14/qa-omen-visual14-world.txt",b"TECHCRAFT QA OMEN VISUAL14 WORLD 1\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-agouro-visual-14");real(&scene,true)?;
    for f in ["meta.cfg","mundo.dvxl"]{real(&scene.join(f),false)?;}
    let static_manifest=read(&root.join("trial-visual-manifest.sha256"),4096)?;
    if !sha256_hex(&static_manifest).eq_ignore_ascii_case(manifest_sha){return Err(Error::Manifest);}
    // Current save bytes can legitimately change after playing. Only the
    // static assembly manifest is pinned here; native owner checks the world.
    Ok(())
}
fn golem_creation_scene_scope(root:&Path,manifest_sha:&str)->Result<(),Error>{
    for (name,expected) in [
        ("qa-golem-create-root.txt",b"TECHCRAFT QA GOLEM CREATE ROOT 1\n".as_slice()),
        ("mundos/qa-criacao-golem/qa-golem-create-world.txt",b"TECHCRAFT QA GOLEM CREATE WORLD 1\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-criacao-golem");real(&scene,true)?;
    for f in ["meta.cfg","mundo.dvxl"]{real(&scene.join(f),false)?;}
    if !sha256_hex(&read(&root.join("golem-creation-manifest.sha256"),4096)?).eq_ignore_ascii_case(manifest_sha){return Err(Error::Manifest);}
    Ok(())
}
fn grindstone_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [
        ("qa-grindstone-root.txt",b"TECHCRAFT QA GRINDSTONE ROOT 1\n".as_slice()),
        ("mundos/qa-rebolo/qa-grindstone-world.txt",b"TECHCRAFT QA GRINDSTONE ROOM 1\nseed=93031\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let scene=root.join("mundos/qa-rebolo");real(&scene,true)?;
    for f in ["meta.cfg","mundo.dvxl","LEIA-TESTE.txt"]{real(&scene.join(f),false)?;}
    Ok(())
}
#[cfg(feature="qa-bat-native")]
pub(crate) fn authenticated_bat_root()->Option<&'static Path>{PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.bat_room&&b.stonecutter_jar.is_none()).map(Binding::root)}
#[cfg(feature="qa-endermite-native")]
pub(crate) fn authenticated_endermite_root()->Option<&'static Path>{PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.endermite_room&&b.stonecutter_jar.is_none()).map(Binding::root)}
#[cfg(feature="qa-grindstone-runtime")]
pub(crate) fn authenticated_grindstone_root()->Option<&'static Path>{
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T"&&b.grindstone_room&&b.stonecutter_jar.is_none()).map(Binding::root)
}
#[cfg(feature="qa-grindstone-runtime")]
pub(crate) fn grindstone_room_matches(path:&Path)->bool{
    let Some(root)=authenticated_grindstone_root()else{return false;};
    grindstone_scene_scope(root).is_ok()&&real(path,false).is_ok()
        &&path.file_name().and_then(|n|n.to_str())==Some("mundo.dvxl")
        &&path.parent().and_then(|p|canonical(p).ok()).as_ref()==Some(&root.join("mundos/qa-rebolo"))
}
fn stonecutter_scope(env:&Env,root:&Path)->bool{
    if !cfg!(feature="qa-stonecutter-runtime")||!env.value(STC_FLAG,"1")||!same_path(env,STC_ROOT,root){return false;}
    for (name,expected) in [("qa-stonecutter-root.txt","TECHCRAFT STONECUTTER QA RUNTIME 1\n"),
        ("mundos/qa-cortador-pedra/qa-stonecutter-world.txt","TECHCRAFT STONECUTTER QA ROOM 1\n")]{
        if read(&root.join(name),128).ok().as_deref()!=Some(expected.as_bytes()){return false;}
    }
    let world=root.join("mundos/qa-cortador-pedra");
    if real(&world,true).is_err()||real(&world.join("meta.cfg"),false).is_err()||real(&world.join("mundo.dvxl"),false).is_err(){return false;}
    let Ok(entries)=fs::read_dir(root.join("mundos"))else{return false;};
    let dirs:Vec<_>=entries.collect::<Result<Vec<_>,_>>().unwrap_or_default();
    dirs.len()==1&&dirs[0].path()==world
}
fn stonecutter_flags(env:&Env,root:&Path)->Result<(),Error>{
    if !env.value("TECHCRAFT_UPDATE_URL","off")||env.present("TECHCRAFT_NASCENTES_RUNTIME_SESSION")
        ||env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")||env.present("TECHCRAFT_END_NAVIO_EXIGIR")
        ||env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO")||PERF_FLAGS.iter().any(|f|env.present(f))
        ||!env.qa_keys().all(|k|matches!(k,STC_FLAG|STC_ROOT))||!stonecutter_scope(env,root){return Err(Error::Flags);}
    let jar=env.path("TECHCRAFT_JAVA_REF").filter(|p|p.is_absolute()).ok_or(Error::Flags)?;
    real(&jar,false)?;
    if jar.extension().and_then(|x|x.to_str()).is_none_or(|x|!x.eq_ignore_ascii_case("jar")){return Err(Error::Flags);}
    Ok(())
}
fn recovery_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [
        ("qa-recovery-root.txt",b"TECHCRAFT RECOVERY COMPASS QA 1\n".as_slice()),
        ("mundos/qa-bussola-recuperacao/qa-recovery-world.txt",b"TECHCRAFT RECOVERY COMPASS QA ROOM 1\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let world=root.join("mundos/qa-bussola-recuperacao");
    real(&world,true)?;real(&world.join("meta.cfg"),false)?;real(&world.join("mundo.dvxl"),false)?;
    let dirs=fs::read_dir(root.join("mundos")).map_err(|_|Error::Io)?.collect::<Result<Vec<_>,_>>().map_err(|_|Error::Io)?;
    if dirs.len()!=1||dirs[0].path()!=world{return Err(Error::Root);}
    Ok(())
}
fn recovery_flags(env:&Env,root:&Path)->Result<PathBuf,Error>{
    if !cfg!(feature="qa-recovery-compass-runtime")||!env.value(RECOVERY_FLAG,"1")||!same_path(env,RECOVERY_ROOT,root)
        ||!env.value("TECHCRAFT_UPDATE_URL","off")||env.present("TECHCRAFT_NASCENTES_RUNTIME_SESSION")
        ||env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")||env.present("TECHCRAFT_END_NAVIO_EXIGIR")||env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO")
        ||PERF_FLAGS.iter().any(|k|env.present(k))||!env.qa_keys().all(|k|matches!(k,RECOVERY_FLAG|RECOVERY_ROOT)){return Err(Error::Flags);}
    recovery_scene_scope(root)?;
    let jar=env.path("TECHCRAFT_JAVA_REF").filter(|p|p.is_absolute()).ok_or(Error::Flags)?;
    real(&jar,false)?;if jar.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){return Err(Error::Flags);}
    canonical(&jar)
}
fn shelf_scene_scope(root:&Path)->Result<(),Error>{
    for (name,expected) in [
        ("qa-estante-root.txt",b"TECHCRAFT CSQ1 TEST ROOT\n".as_slice()),
        ("mundos/qa-estante/qa-estante-world.txt",b"TECHCRAFT CSQ1 TEST ROOM\n".as_slice())]{
        if read(&root.join(name),128)?!=expected{return Err(Error::Marker);}
    }
    let room=root.join("mundos/qa-estante");
    real(&room,true)?;real(&room.join("meta.cfg"),false)?;real(&room.join("mundo.dvxl"),false)?;
    let dirs=fs::read_dir(root.join("mundos")).map_err(|_|Error::Io)?.collect::<Result<Vec<_>,_>>().map_err(|_|Error::Io)?;
    if dirs.len()!=1||dirs[0].path()!=room{return Err(Error::Root);}
    Ok(())
}
fn shelf_flags(env:&Env,root:&Path)->Result<PathBuf,Error>{
    if !cfg!(feature="qa-chiseled-bookshelf-runtime")||!env.value(SHELF_FLAG,"1")||!same_path(env,SHELF_ROOT,root)
        ||!env.value("TECHCRAFT_UPDATE_URL","off")||env.present("TECHCRAFT_NASCENTES_RUNTIME_SESSION")
        ||env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")||env.present("TECHCRAFT_END_NAVIO_EXIGIR")||env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO")
        ||PERF_FLAGS.iter().any(|k|env.present(k))||!env.qa_keys().all(|k|matches!(k,SHELF_FLAG|SHELF_ROOT)){return Err(Error::Flags);}
    shelf_scene_scope(root)?;
    let jar=env.path("TECHCRAFT_JAVA_REF").filter(|p|p.is_absolute()).ok_or(Error::Flags)?;
    real(&jar,false)?;
    if jar.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){return Err(Error::Flags);}
    canonical(&jar)
}
fn composter_flags(env:&Env,root:&Path,dual:bool)->Result<PathBuf,Error>{
    if !cfg!(feature="qa-composter-runtime")||!env.value(COMPOSTER_FLAG,"1")||!same_path(env,COMPOSTER_ROOT,root)
        ||!env.value("TECHCRAFT_UPDATE_URL","off")||env.present("TECHCRAFT_NASCENTES_RUNTIME_SESSION")
        ||env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")||env.present("TECHCRAFT_END_NAVIO_EXIGIR")||env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO")
        ||PERF_FLAGS.iter().any(|k|env.present(k))||!env.qa_keys().all(|k|matches!(k,COMPOSTER_FLAG|COMPOSTER_ROOT)){return Err(Error::Flags);}
    if dual!=cfg!(feature="qa-composter-dual-runtime"){return Err(Error::Flags);}
    let validate=|slug:&str,markers:&[(&str,&[u8])]|->Result<PathBuf,Error>{
        for &(name,marker) in markers{if read(&root.join(name),128)?!=marker{return Err(Error::Marker);}}
        let room=root.join(slug);real(&room,true)?;real(&room.join("meta.cfg"),false)?;real(&room.join("mundo.dvxl"),false)?;Ok(room)
    };
    let cps2=[("qa-compoteira-tempo-root.txt",b"TECHCRAFT CPS2 QA ROOT\n".as_slice()),("mundos/qa-compoteira-tempo/qa-compoteira-tempo-world.txt",b"TECHCRAFT CPS2 QA ROOM\n".as_slice())];
    let cps3=[("qa-compoteira-funis-root.txt",b"TECHCRAFT CPS3 QA ROOT\n".as_slice()),("mundos/qa-compoteira-funis/qa-compoteira-funis-world.txt",b"TECHCRAFT CPS3 QA ROOM\n".as_slice())];
    let mut expected=Vec::with_capacity(if dual{2}else{1});
    if dual||!cfg!(feature="qa-composter-hopper-runtime"){expected.push(validate("mundos/qa-compoteira-tempo",&cps2)?);}
    if dual||cfg!(feature="qa-composter-hopper-runtime"){expected.push(validate("mundos/qa-compoteira-funis",&cps3)?);}
    let dirs=fs::read_dir(root.join("mundos")).map_err(|_|Error::Io)?.collect::<Result<Vec<_>,_>>().map_err(|_|Error::Io)?;
    if dirs.len()!=expected.len()||dirs.iter().any(|d|!expected.contains(&d.path())){return Err(Error::Root);}
    let jar=env.path("TECHCRAFT_JAVA_REF").filter(|p|p.is_absolute()).ok_or(Error::Flags)?;
    real(&jar,false)?;if jar.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){return Err(Error::Flags);}
    canonical(&jar)
}
fn java_end_flags(env:&Env,root:&Path)->Result<PathBuf,Error>{
    if !cfg!(feature="qa-end-java-runtime")||!env.value(JAVA_END_FLAG,"1")||!same_path(env,JAVA_END_ROOT,root)
        ||!env.value("TECHCRAFT_UPDATE_URL","off")||env.present("TECHCRAFT_NASCENTES_RUNTIME_SESSION")
        ||env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")||env.present("TECHCRAFT_END_NAVIO_EXIGIR")||env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO")
        ||PERF_FLAGS.iter().any(|k|env.present(k))||!env.qa_keys().all(|k|matches!(k,JAVA_END_FLAG|JAVA_END_ROOT)){return Err(Error::Flags);}
    if read(&root.join("qa-end-java-root.txt"),128)?!=END_JAVA_ROOT_MARKER{return Err(Error::Marker);}
    let room=root.join("mundos/qa-end-java");real(&room,true)?;
    if read(&room.join("qa-end-java-world.txt"),128)?!=END_JAVA_ROOM_MARKER{return Err(Error::Marker);}
    real(&room.join("meta.cfg"),false)?;
    // The package may contain only metadata, not another user's save.
    // Once initialized, only the explicit EJW2 envelope is accepted.
    let save=room.join("mundo.dvxl");
    match save.symlink_metadata(){
        Ok(_)=>{real(&save,false)?;let mut f=fs::File::open(&save).map_err(|_|Error::Io)?;
            use std::io::Read;let mut header=[0u8;16];f.read_exact(&mut header).map_err(|_|Error::Marker)?;
            if header[..4]!=END_JAVA_SAVE_MAGIC||header[8..16]!=42u64.to_le_bytes(){return Err(Error::Marker);}}
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(_)=>return Err(Error::Path),
    }
    let dirs=fs::read_dir(root.join("mundos")).map_err(|_|Error::Io)?.collect::<Result<Vec<_>,_>>().map_err(|_|Error::Io)?;
    if dirs.len()!=1||dirs[0].path()!=room{return Err(Error::Root);}
    let jar=env.path("TECHCRAFT_JAVA_REF").filter(|p|p.is_absolute()).ok_or(Error::Flags)?;
    real(&jar,false)?;if jar.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){return Err(Error::Flags);}
    canonical(&jar)
}
fn flags(env:&Env,mode:&str,root:&Path)->Result<(),Error>{
    if !env.value("TECHCRAFT_UPDATE_URL","off")||env.present("TECHCRAFT_NASCENTES_RUNTIME_SESSION"){return Err(Error::Flags);}
    let n=env.value("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","1");
    let strict=env.value("TECHCRAFT_END_NAVIO_EXIGIR","1");
    let s=env.value("TECHCRAFT_NASCENTES_NOVO_MUNDO","1");
    let no_n=!env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")&&!env.present("TECHCRAFT_END_NAVIO_EXIGIR");
    let no_s=!env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO");
    let no_map=!env.present(MAP_CACHE_FLAG)&&!env.present(MAP_CACHE_ROOT);
    let no_bitset=!env.present(MESH_BITSET_FLAG)&&!env.present(MESH_BITSET_ROOT);
    let clean_perf=PERF_FLAGS.iter().all(|f|!env.present(f));
    let light_pair=T_LIGHT_FLAGS.iter().all(|k|!env.present(k)) ||
        (cfg!(feature="qa-light-boundary-closure")&&T_LIGHT_FLAGS.iter().all(|k|env.value(k,"1")));
    let good=match mode{
        "T"=>no_n&&no_s&&clean_perf&&light_pair&&same_path(env,T_ROOT_FLAGS[0],root)&&same_path(env,T_ROOT_FLAGS[1],root)
            &&T_ROOT_FLAGS.iter().all(|k|!env.present(k)||same_path(env,k,root))
            &&T_BOOL_FLAGS.iter().all(|k|env.value(k,"1"))
            &&(!env.present(RSB_FLAG)&&!env.present(RSB_ROOT)||redstone_scope(env,root))
            &&env.qa_keys().all(|k|T_ROOT_FLAGS.contains(&k)||T_BOOL_FLAGS.contains(&k)||T_LIGHT_FLAGS.contains(&k)||matches!(k,RSB_FLAG|RSB_ROOT)),
        "N"=>n&&strict&&no_s&&clean_perf&&env.qa_keys().next().is_none(),
        "S"=>s&&no_n&&clean_perf&&env.qa_keys().next().is_none(),
        "M-A"|"M-B"=>no_n&&no_s&&same_path(env,"TECHCRAFT_QA_MALHA_AB_ROOT",root)
            &&env.value("TECHCRAFT_QA_MALHA_AB_MODE",if mode=="M-A"{"A"}else{"B"})
            &&env.qa_keys().all(|k|matches!(k,"TECHCRAFT_QA_MALHA_AB_ROOT"|"TECHCRAFT_QA_MALHA_AB_MODE")||(mode=="M-B"&&matches!(k,MESH_BITSET_FLAG|MESH_BITSET_ROOT|MAP_CACHE_FLAG|MAP_CACHE_ROOT)))
            &&if mode=="M-A"{clean_perf&&no_bitset&&no_map}else{PERF_FLAGS.iter().all(|f|env.value(f,"1"))&&(no_bitset||mesh_bitset_scope(env,root))&&(no_map||connectivity_map_scope(env,root))&&(no_bitset||no_map)},
        "H-A"|"H-B"=>no_n&&no_s&&clean_perf&&no_map&&no_bitset
            &&same_path(env,LIGHT_HYBRID_ROOT,root)
            &&env.qa_keys().all(|k|k==LIGHT_HYBRID_ROOT)
            &&T_LIGHT_FLAGS.iter().all(|k|!env.present(k))
            &&!env.present("TEXTURAS_MINECRAFT")&&!env.present("DADOS_MINECRAFT")&&!env.present("SONS_MINECRAFT")
            &&env.0.iter().all(|(k,v)|{
                let name=k.to_string_lossy();let upper=name.to_ascii_uppercase();
                v.is_empty() || (!upper.starts_with("TECHCRAFT_")&&!matches!(upper.as_str(),"TEXTURAS_MINECRAFT"|"DADOS_MINECRAFT"|"SONS_MINECRAFT"))
                    ||matches!(name.as_ref(),MODE_ENV|ROOT_ENV|LIGHT_HYBRID_ROOT|"TECHCRAFT_JAVA_REF"|"TECHCRAFT_UPDATE_URL"|"TECHCRAFT_GERAL_PROVA_ROOT")
            }),
        _=>false,
    };
    if !good{return Err(Error::Flags);}
    let jar=env.path("TECHCRAFT_JAVA_REF").filter(|p|p.is_absolute()).ok_or(Error::Flags)?;
    real(&jar,false)?;
    if jar.extension().and_then(|x|x.to_str()).is_none_or(|x|!x.eq_ignore_ascii_case("jar")){return Err(Error::Flags);}
    Ok(())
}
fn mesh_identity(root:&Path,exe_hash:&str,env:&Env)->Result<(),Error>{
    let file=root.parent().ok_or(Error::MeshIdentity)?.join("identidade.txt");
    let raw=read(&file,4096)?;let raw=text(&raw)?;
    let mut data=HashMap::new();
    for line in raw.lines(){let (key,value)=line.split_once('=').ok_or(Error::MeshIdentity)?;
        if data.insert(key,value).is_some(){return Err(Error::MeshIdentity);}}
    let ex=data.get("exe_sha256").ok_or(Error::MeshIdentity)?;
    let ja=data.get("java_sha256").ok_or(Error::MeshIdentity)?;
    let save=data.get("save_inicial_sha256").ok_or(Error::MeshIdentity)?;
    if !ex.eq_ignore_ascii_case(exe_hash)||!hex(ja,64)||!hex(save,64){return Err(Error::MeshIdentity);}
    let jar=env.path("TECHCRAFT_JAVA_REF").ok_or(Error::MeshIdentity)?;
    if !sha256_hex(&read(&jar,MAX_HASH_FILE)?).eq_ignore_ascii_case(ja){return Err(Error::MeshIdentity);}
    let mut saves=Vec::new();
    for entry in fs::read_dir(root.join("mundos")).map_err(|_|Error::MeshIdentity)?{
        let entry=entry.map_err(|_|Error::MeshIdentity)?;
        if entry.path().is_dir(){let path=entry.path().join("mundo.dvxl");if path.exists(){saves.push(path);}}
    }
    if saves.len()!=1||!sha256_hex(&read(&saves[0],MAX_HASH_FILE)?).eq_ignore_ascii_case(save){return Err(Error::MeshIdentity);}
    Ok(())
}
fn select(exe:&Path,cwd:&Path,env:&Env)->Result<Binding,Error>{
    // Caminho legado: nem sequer lê manifesto/hashes para uso comum.
    // Flags novas incompletas são explícitas e não podem cair no legado.
    let requested=env.present(MODE_ENV)||env.present(ROOT_ENV);
    let stonecutter=env.present(STC_FLAG)||env.present(STC_ROOT);
    let recovery_flags_requested=env.present(RECOVERY_FLAG)||env.present(RECOVERY_ROOT);
    let shelf_requested=env.present(SHELF_FLAG)||env.present(SHELF_ROOT);
    let composter_requested=env.present(COMPOSTER_FLAG)||env.present(COMPOSTER_ROOT);
    let light_requested=env.present(LIGHT_HYBRID_ROOT);
    let java_end_requested=env.present(JAVA_END_FLAG)||env.present(JAVA_END_ROOT);
    let exe_dir=exe.parent().ok_or(Error::Path)?.to_owned();
    if !requested{
        if java_end_requested{return Err(Error::Flags);}
        // Promoção #153/#154: o binário com AS DUAS features é o
        // jogo normal (geração comum) e pode abrir na pasta do
        // executável como qualquer binário comum. Perfil parcial
        // (só uma feature) continua recusado fora do manifesto.
        if cfg!(feature="qa-composter-runtime")||composter_requested||cfg!(feature="qa-light-hybrid-runtime")||light_requested||cfg!(feature="qa-g38-perf-companion")||cfg!(feature="qa-chiseled-bookshelf-runtime")||(ASTRA_ANY&&!ASTRA_BOTH)||stonecutter||shelf_requested||recovery_flags_requested||env.present(MESH_BITSET_FLAG)||env.present(MESH_BITSET_ROOT)||env.present(MAP_CACHE_FLAG)||env.present(MAP_CACHE_ROOT){return Err(Error::Flags);}
        // Um modo geral antigo com flags explícitas, mas sem o novo
        // binding, não pode retornar à pasta do executável. O binário
        // comum sem flags e os lançadores independentes mantêm legado.
        let legacy_mode=env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO")||env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")
            ||env.present("TECHCRAFT_END_NAVIO_EXIGIR")||env.present("TECHCRAFT_QA_END_NATIVO_ROOT")
            ||env.present("TECHCRAFT_QA_MALHA_AB_ROOT");
        if legacy_mode&&manifest(&exe_dir).is_ok(){return Err(Error::Flags);}
        return Ok(Binding{mode:None,root:exe_dir,redstone:false,stonecutter_jar:None,omen_app:false,feather_room:false,wolf_care:false,rod_room:false,snowball_room:false,trial_visual14:false,golem_creation:false,mesh_bitset:false,grindstone_room:false,connectivity_map:false,recovery_jar:None,shelf_jar:None,composter_jar:None,composter_dual:false,bat_room:false,endermite_room:false,java_end_jar:None});
    }
    let mode=env.text(MODE_ENV).ok_or(Error::Flags)?;
    let requested_root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or(Error::Root)?;
    real(exe,false)?;real(&requested_root,true)?;real(cwd,true)?;
    if requested_root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err(Error::Root);}
    real(requested_root.parent().ok_or(Error::Root)?,true)?;
    if matches!(mode,"M-A"|"M-B"|"H-A"|"H-B"){real(requested_root.parent().and_then(Path::parent).ok_or(Error::Root)?,true)?;}
    let exe=canonical(exe)?;
    let package=exe.parent().ok_or(Error::Path)?;
    let root=canonical(&requested_root)?;
    let relative=if stonecutter{
        if !matches!(mode,"T"|"C")||root!=package.join("qa-cortador-pedra"){return Err(Error::Root);}
        "qa-cortador-pedra".to_owned()
    }else{expected_root(package,&root,mode)?};
    if canonical(cwd)?!=root{return Err(Error::Cwd);}
    let m=manifest(package)?;
    if m.version==46&&(!matches!(mode,"T"|"R")||stonecutter||env.present(RSB_FLAG)||env.present(RSB_ROOT)){return Err(Error::Flags);}
    let java_end=mode=="E";
    if java_end!=matches!(m.version,47|48|49|50)||java_end&&m.version!=END_JAVA_PREVIEW_VERSION||java_end_requested&&!java_end||java_end&&stonecutter{return Err(Error::Flags);}
    let composter=mode=="P";
    if cfg!(feature="qa-composter-runtime")!=composter||composter_requested&&!composter{return Err(Error::Flags);}
    if composter&&(!matches!(m.version,43|44|45)||m.composter_exe.is_none()||ASTRA_ANY||stonecutter||cfg!(feature="qa-g38-perf-companion")||cfg!(feature="qa-stonecutter-runtime")||cfg!(feature="qa-recovery-compass-runtime")||cfg!(feature="qa-chiseled-bookshelf-runtime")||cfg!(feature="qa-light-hybrid-runtime")){return Err(Error::Flags);}
    let light_mode=matches!(mode,"H-A"|"H-B");
    if cfg!(feature="qa-light-hybrid-runtime")!=light_mode||light_requested&&!light_mode{return Err(Error::Flags);}
    if light_mode&&(!matches!(m.version,42|43|44|45)||m.light_hybrid_exe.is_none()||!ASTRA_BOTH||stonecutter
        ||cfg!(feature="qa-g38-perf-companion")||cfg!(feature="qa-chiseled-bookshelf-runtime")
        ||cfg!(feature="qa-stonecutter-runtime")||cfg!(feature="qa-recovery-compass-runtime")){return Err(Error::Flags);}
    let recovery=mode=="R";
    if recovery_flags_requested&&!recovery{return Err(Error::Flags);}
    if recovery&&(!cfg!(feature="qa-recovery-compass-runtime")||stonecutter||ASTRA_ANY||cfg!(feature="qa-g38-perf-companion")||cfg!(feature="qa-chiseled-bookshelf-runtime")||cfg!(feature="qa-stonecutter-runtime")||m.recovery_exe.is_none()){return Err(Error::Flags);}
    let shelf=mode=="L";
    // The dedicated binary is never a normal/T/C/performance executable,
    // even if somebody copies its digest into another manifest field.
    if cfg!(feature="qa-chiseled-bookshelf-runtime")!=shelf||shelf_requested&&!shelf{return Err(Error::Flags);}
    if shelf&&(stonecutter||ASTRA_ANY||cfg!(feature="qa-g38-perf-companion")||cfg!(feature="qa-stonecutter-runtime")||cfg!(feature="qa-recovery-compass-runtime")||m.shelf_exe.is_none()){return Err(Error::Flags);}
    // CAM1/CTS1 contaminaram registro e receitas comuns quando compilados.
    // Um binário Astra só pode executar T com manifesto explícito dual;
    // o normal não pode abrir T de um manifesto dual. Legacy single segue
    // intocado quando as duas features estão ausentes.
    // Promoção #153/#154 (manifesto G33+): as duas estruturas são
    // conteúdo do jogo normal, então N e T exigem o binário com as
    // duas features (mesmo exe, ou exe QA distinto com extras, via
    // sha256_qa). Manifesto <=32 mantém a identidade dual antiga.
    if stonecutter{
        // Legacy G29-32 used mode T with a different root/capability.
        // G39/40 requires explicit C; it cannot impersonate promoted T/N or K.
        let old=matches!(m.version,29|30|31|32)&&mode=="T";
        let modern=matches!(m.version,39|40|41|42|43|44|45)&&mode=="C";
        if !cfg!(feature="qa-stonecutter-runtime")||ASTRA_ANY||!(old||modern)||m.stonecutter_exe.is_none(){return Err(Error::Flags);}
    }
    // G37 comparator has its own non-Astra executable + manifest. Never let
    // this dedicated identity masquerade as G37 N/T or another scope.
    if m.version==37&&m.connectivity_map_ab&&(ASTRA_ANY||mode!="M-B"||stonecutter){return Err(Error::Flags);}
    // G38 separates QA performance from the promoted normal executable.
    // The companion is unusable outside S/M and cannot impersonate legacy,
    // standalone, N/T, or an Astra-feature executable.
    let perf_mode=matches!(mode,"S"|"M-A"|"M-B");
    let wants_perf=matches!(m.version,38|39|40|41|42|43|44|45)&&perf_mode&&m.perf_exe.is_some();
    if cfg!(feature="qa-g38-perf-companion")!=wants_perf || (matches!(m.version,38|39|40|41|42|43|44|45)&&perf_mode&&!wants_perf) || (wants_perf&&ASTRA_ANY){return Err(Error::Flags);}
    let promoted=m.version>=33;
    let wants_astra=if promoted{mode=="T"&&!stonecutter}else{mode=="T"&&m.qa_exe.is_some()&&!stonecutter};
    // S/M-A/M-B são identidades próprias sem as features Astra:
    // mantêm a regra antiga mesmo em manifesto promovido.
    if promoted&&matches!(mode,"N"|"T"|"H-A"|"H-B"|"E"){
        if !ASTRA_BOTH{return Err(Error::Flags);}
    }else if wants_astra!=ASTRA_ANY || (wants_astra&&!ASTRA_BOTH){return Err(Error::Flags);}
    if sha256_hex(&read(&exe,MAX_HASH_FILE)?)!=m.hash_for_scope(mode,stonecutter){return Err(Error::Manifest);}
    real(&root.join("mundos"),true)?;
    if text(&read(&root.join("atualizador.txt"),64)?)?.trim()!="off"{return Err(Error::Updater);}
    let found=text(&read(&root.join(ROOT_MARKER),1024)?)?;
    if found.strip_suffix('\n').unwrap_or(&found)!=marker(&m,mode,&relative){return Err(Error::Marker);}
    tree(&root)?;
    if wants_astra{
        if matches!(m.kind.as_str(),"previa-geral-30"|"previa-geral-31"|"previa-geral-32")&&m.feather_room!=cfg!(feature="qa-feather-runtime-room"){return Err(Error::Flags);}
        if m.feather_room{feather_scene_scope(&root)?;}
        if matches!(m.kind.as_str(),"previa-geral-31"|"previa-geral-32"){
            let repair=cfg!(feature="qa-wolf-armor-repair");let health=cfg!(feature="qa-wolf-health-care");
            if repair!=health||m.wolf_care!=(repair&&health){return Err(Error::Flags);}
            if m.wolf_care{wolf_care_scene_scope(&root)?;}
        }
        if matches!(m.kind.as_str(),"previa-geral-31"|"previa-geral-32")&&m.rod_room!=cfg!(feature="qa-rod-runtime-room"){return Err(Error::Flags);}
        if m.rod_room{
            let junk=cfg!(feature="qa-rod-junk-damage");let treasure=cfg!(feature="qa-rod-treasure");
            if junk!=treasure||m.rod_extended_loot!=(junk&&treasure){return Err(Error::Flags);}
            rod_scene_scope(&root)?;
        }
        if m.wolf_care&&m.wolf_absorption!=cfg!(feature="qa-wolf-armor-absorb"){return Err(Error::Flags);}
        if let Some(hash)=m.trial_visual_sha.as_deref(){
            if !cfg!(feature="qa-trial-vault-origin"){return Err(Error::Flags);}
            trial_visual_scene_scope(&root,hash)?;
        }
        if let Some(hash)=m.golem_creation_sha.as_deref(){
            if !cfg!(feature="qa-golem-created-repair"){return Err(Error::Flags);}
            golem_creation_scene_scope(&root,hash)?;
            // Independent G37 room preserves the old repair room as a control.
            golem_scene_scope(&root)?;
        }
        if matches!(m.kind.as_str(),"previa-geral-31"|"previa-geral-32")&&m.snowball_room!=cfg!(feature="qa-player-snowball-runtime"){return Err(Error::Flags);}
        if m.snowball_room{snowball_scene_scope(&root)?;}
        if m.version==46{focused_t_scope(&root,m.focus_llama)?;}else{astra_scope(&root)?;}
        if matches!(m.kind.as_str(),"previa-geral-28"|"previa-geral-29"|"previa-geral-30"|"previa-geral-31"|"previa-geral-32"){
            if !cfg!(feature="qa-pearl-runtime"){return Err(Error::Flags);}
            pearl_scope(&root)?;
        }
        if matches!(m.kind.as_str(),"previa-geral-29"|"previa-geral-30"|"previa-geral-31"|"previa-geral-32"){
            mansion_scene_scope(&root)?;
            if m.golem_repair != cfg!(feature="qa-golem-repair") {return Err(Error::Flags);}
            if m.golem_repair {golem_scene_scope(&root)?;}
            if m.omen_app != cfg!(feature="qa-omen-app") {return Err(Error::Flags);}
            if m.omen_app {omen_scene_scope(&root)?;}
        }
    }
    let bat_room=mode=="T"&&!stonecutter&&m.bat_room;
    if bat_room{
        if !cfg!(feature="qa-bat-native"){return Err(Error::Flags);}
        for (name,magic) in [("qa-bat-root.txt",b"TECHCRAFT BAT QA ROOT 1
".as_slice()),("mundos/qa-morcego-nativo/qa-bat-world.txt",b"TECHCRAFT BAT QA ROOM 1
".as_slice())]{
            if read(&root.join(name),128)?!=magic{return Err(Error::Marker);}
        }
        let room=root.join("mundos/qa-morcego-nativo");real(&room,true)?;real(&room.join("meta.cfg"),false)?;real(&room.join("mundo.dvxl"),false)?;
    }
    let endermite_room=mode=="T"&&!stonecutter&&m.endermite_room;
    if endermite_room{
        if !cfg!(feature="qa-endermite-native"){return Err(Error::Flags);}
        for (name,magic) in [("qa-endermite-root.txt",b"TECHCRAFT ENDERMITE QA ROOT 1
".as_slice()),("mundos/qa-endermite-nativo/qa-endermite-world.txt",b"TECHCRAFT ENDERMITE QA ROOM 1
".as_slice())]{
            if read(&root.join(name),128)?!=magic{return Err(Error::Marker);}
        }
        let room=root.join("mundos/qa-endermite-nativo");real(&room,true)?;real(&room.join("meta.cfg"),false)?;real(&room.join("mundo.dvxl"),false)?;
    }
    let grindstone_room=mode=="T"&&!stonecutter&&m.grindstone_room;
    if grindstone_room{
        if !cfg!(feature="qa-grindstone-runtime"){return Err(Error::Flags);}
        grindstone_scene_scope(&root)?;
    }
    let recovery_jar=if recovery{Some(recovery_flags(env,&root)?)}else{None};
    let shelf_jar=if shelf{Some(shelf_flags(env,&root)?)}else{None};
    let composter_jar=if composter{Some(composter_flags(env,&root,m.composter_dual)?)}else{None};
    let java_end_jar=if java_end{Some(java_end_flags(env,&root)?)}else{None};
    if stonecutter{stonecutter_flags(env,&root)?;}else if !shelf&&!recovery&&!composter&&!java_end{flags(env,mode,&root)?;}
    if matches!(mode,"M-A"|"M-B"){mesh_identity(&root,m.hash_for_mode(mode),env)?;}
    if light_mode{
        mesh_identity(&root,m.hash_for_mode(mode),env)?;
        if read(&root.join(LIGHT_HYBRID_MARKER),128)?!=b"TECHCRAFT QA LIGHT HYBRID ROOT 1
"
            ||root.join(LIGHT_HYBRID_REPORT).symlink_metadata().is_ok(){return Err(Error::Marker);}
        #[cfg(feature="qa-light-hybrid-runtime")]
        crate::mesh_ab_scene::checked_root(&root).map_err(|_|Error::Marker)?;
        #[cfg(not(feature="qa-light-hybrid-runtime"))]
        return Err(Error::Flags);
    }
    let mesh_bitset=mode=="M-B"&&mesh_bitset_scope(env,&root);
    if mesh_bitset&&!m.mesh_bitset_ab{return Err(Error::Flags);}
    let connectivity_map=mode=="M-B"&&connectivity_map_scope(env,&root);
    if connectivity_map&&(!m.connectivity_map_ab||mesh_bitset){return Err(Error::Flags);}
    let redstone=mode=="T"&&!stonecutter&&redstone_scope(env,&root);
    let stonecutter_jar=if stonecutter{Some(canonical(&env.path("TECHCRAFT_JAVA_REF").ok_or(Error::Flags)?)?)}else{None};
    let omen_app=wants_astra&&m.omen_app&&cfg!(feature="qa-omen-app");
    let feather_room=wants_astra&&m.feather_room&&cfg!(feature="qa-feather-runtime-room");
    let wolf_care=wants_astra&&m.wolf_care&&cfg!(feature="qa-wolf-armor-repair")&&cfg!(feature="qa-wolf-health-care");
    let rod_room=wants_astra&&m.rod_room&&cfg!(feature="qa-rod-runtime-room");
    let snowball_room=wants_astra&&m.snowball_room&&cfg!(feature="qa-player-snowball-runtime");
    let trial_visual14=wants_astra&&m.trial_visual_sha.is_some()&&cfg!(feature="qa-trial-vault-origin");
    let golem_creation=wants_astra&&m.golem_creation_sha.is_some()&&cfg!(feature="qa-golem-created-repair");
    Ok(Binding{mode:Some(mode.to_owned()),root,redstone,stonecutter_jar,omen_app,feather_room,wolf_care,rod_room,snowball_room,trial_visual14,golem_creation,mesh_bitset,grindstone_room,connectivity_map,recovery_jar,shelf_jar,composter_jar,composter_dual:composter&&m.composter_dual,bat_room,endermite_room,java_end_jar})
}
pub fn select_process()->Result<Binding,Error>{
    select(&std::env::current_exe().map_err(|_|Error::Path)?,&std::env::current_dir().map_err(|_|Error::Path)?,&Env::process())
}

/// Read-only End catalog preflight for the promoted normal executable,
/// before the optional N root exists. Partial Astra, companion, C/R/L
/// binaries and scopes remain refused. No marker/root/save is created.
fn local_jar_for_end_catalog(env:&Env)->Result<PathBuf,Error>{
    let p=env.path("TECHCRAFT_JAVA_REF").filter(|p|p.is_absolute()).ok_or(Error::Flags)?;
    real(&p,false)?;if p.extension().and_then(|x|x.to_str()).is_none_or(|x|!x.eq_ignore_ascii_case("jar")){return Err(Error::Flags);}canonical(&p)
}
fn promoted_end_catalog_preflight(exe:&Path,jar:&Path,env:&Env)->Result<(),Error>{
    if !ASTRA_BOTH||!cfg!(feature="experimental-end-new-world")||cfg!(feature="qa-g38-perf-companion")||cfg!(feature="qa-stonecutter-runtime")||cfg!(feature="qa-recovery-compass-runtime")||cfg!(feature="qa-chiseled-bookshelf-runtime")||cfg!(feature="qa-light-hybrid-runtime")||cfg!(feature="qa-composter-runtime"){return Err(Error::Flags);}
    if env.present(MODE_ENV)||env.present(ROOT_ENV)||env.qa_keys().next().is_some()||PERF_FLAGS.iter().any(|f|env.present(f))||env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO")||env.present("TECHCRAFT_NASCENTES_RUNTIME_SESSION")||!env.value("TECHCRAFT_UPDATE_URL","off")||!env.value("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","1")||!env.value("TECHCRAFT_END_NAVIO_EXIGIR","1"){return Err(Error::Flags);}
    real(exe,false)?;let exe=canonical(exe)?;let package=exe.parent().ok_or(Error::Path)?;let m=manifest(package)?;
    if m.version<33||m.version==46||sha256_hex(&read(&exe,MAX_HASH_FILE)?)!=m.exe{return Err(Error::Manifest);}
    if text(&read(&package.join("atualizador.txt"),64)?)?.trim()!="off"{return Err(Error::Updater);}
    let reference=local_jar_for_end_catalog(env)?;
    if !jar.is_absolute(){return Err(Error::Flags);}real(jar,false)?;
    if canonical(jar)?!=reference{return Err(Error::Flags);}
    Ok(())
}
/// Used only by the CLI catalog check when both formerly QA structure
/// features are compiled into the promoted normal binary.
pub fn promoted_end_catalog_preflight_allowed(jar:&Path)->bool{
    std::env::current_exe().ok().is_some_and(|exe|promoted_end_catalog_preflight(&exe,jar,&Env::process()).is_ok())
}

/// Diagnostic only: exercise the same catalog and crafting code as App.
/// No registry changes, save writes, on-frame calls, or external inputs.
#[doc(hidden)]
pub fn astra_profile_probe()->(usize,usize,usize,u16){
    use crate::{hud::{creative_tab_offers,CreativeTab,CreativeOffer},item::{ItemRegistry,ItemStack,ItemId,ITEM_COPPER_PLATE,ITEM_STONE_BRICKS},crafting::{recipes,CraftingGrid},block::{BlockRegistry,BlockId}};
    let items=ItemRegistry::new();let offers=creative_tab_offers(&items,CreativeTab::Search,"",&str::trim);
    let cam=offers.iter().filter(|o|matches!(o,CreativeOffer::Item(id) if (1000..=1085).contains(&id.0)||(1100..=1105).contains(&id.0))).count();
    let cts=offers.iter().filter(|o|matches!(o,CreativeOffer::Item(id) if (3100..=3105).contains(&id.0))).count();
    let books=offers.iter().filter(|o|matches!(o,CreativeOffer::Book(e,_) if e.translation_key().starts_with("techcraft."))).count();
    let blocks=BlockRegistry::new();
    assert_eq!(blocks.get(BlockId(1000)).drop,if cfg!(feature="qa-camaras"){Some((ItemId(1000),1,1))}else{None});
    assert_eq!(blocks.get(BlockId(3102)).drop,if cfg!(feature="qa-cidade-ancestral"){Some((ItemId(3102),1,1))}else{None});
    let mut grid=CraftingGrid::new(2,2);grid.cells[0]=Some(ItemStack::new(&items,ITEM_COPPER_PLATE,1));grid.cells[1]=Some(ItemStack::new(&items,ITEM_STONE_BRICKS,1));
    let result=grid.craft_once(&recipes(),&items).map_or(0,|s|s.item.0);
    assert_eq!((cam,cts,books,result),(
        // One legacy rod alias is no longer offered.
        if cfg!(feature="qa-camaras"){64}else{0},if cfg!(feature="qa-cidade-ancestral"){6}else{0},
        12*usize::from(cfg!(feature="qa-camaras"))+3*usize::from(cfg!(feature="qa-cidade-ancestral"))+12*usize::from(cfg!(feature="qa-tridente")),if cfg!(feature="qa-camaras"){1000}else{0}));
    if result!=0{assert!(grid.cells.iter().all(Option::is_none));}
    else{assert_eq!(grid.cells.iter().flatten().count(),2);}
    (cam,cts,books,result)
}

#[cfg(test)]
#[test]
fn astra_runtime_registry_catalog_and_craft_probe(){
    let (cam,cts,books,recipe)=astra_profile_probe();
    println!("ASTRA_PROFILE_PROBE cam={cam} cts={cts} books={books} recipe={recipe}");
}


#[cfg(test)]
#[test]
fn geral28_pearl_scope_exact_and_legacy_manifest(){
    use std::time::{SystemTime,UNIX_EPOCH};
    let root=std::env::temp_dir().join(format!("tc-geral28-scope-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("mundos/qa-pearl-clock")).unwrap();
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());
    let man=root.join("previa-manifesto.json");let sha="a".repeat(64);let source="b".repeat(40);let qa="c".repeat(64);
    let write_manifest=|version:u16,dual:bool|{
        let json=if dual{format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{source}","sha256":"{sha}","sha256_qa":"{qa}"}}"#)}
            else{format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{source}","sha256":"{sha}"}}"#)};
        std::fs::write(&man,json).unwrap();
    };
    write_manifest(27,false);assert!(manifest(&root).is_ok());
    write_manifest(28,false);assert!(matches!(manifest(&root),Err(Error::Manifest)));
    write_manifest(28,true);assert!(manifest(&root).is_ok());
    let scene=root.join("mundos/qa-pearl-clock");
    assert!(pearl_scope(&root).is_err());
    std::fs::write(root.join("qa-pearl-root.txt"),b"TECHCRAFT QA PEARL ROOT 1\n").unwrap();
    std::fs::write(scene.join("qa-pearl-world.txt"),b"TECHCRAFT QA PEARL ROOM 1\n").unwrap();
    std::fs::write(scene.join("meta.cfg"),b"fixture").unwrap();std::fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
    assert!(pearl_scope(&root).is_ok());
    std::fs::write(scene.join("qa-pearl-world.txt"),b"TECHCRAFT QA PEARL ROOM 1").unwrap();
    assert!(matches!(pearl_scope(&root),Err(Error::Marker)));
    std::fs::write(scene.join("qa-pearl-world.txt"),b"TECHCRAFT QA PEARL ROOM 1\n").unwrap();
    std::fs::remove_file(scene.join("mundo.dvxl")).unwrap();assert!(pearl_scope(&root).is_err());
    println!("GERAL28_PEARL_SCOPE_OK legacy27=1 dual_required=1 markers=2 missing_refused=2 wrong_marker=1");
}

#[cfg(all(test,feature="qa-stonecutter-runtime"))]
#[test]
fn geral29_stonecutter_third_identity_and_exact_room(){
    let root=std::env::temp_dir().join(format!("tc-stc-g29-auth-{}",std::process::id()));
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fs::create_dir(&root).unwrap();let _clean=Clean(root.clone());let root=root.canonicalize().unwrap();
    let world=root.join("mundos/qa-cortador-pedra");fs::create_dir_all(&world).unwrap();
    fs::write(world.join("meta.cfg"),b"fixture").unwrap();fs::write(world.join("mundo.dvxl"),b"fixture").unwrap();
    fs::write(root.join("qa-stonecutter-root.txt"),b"TECHCRAFT STONECUTTER QA RUNTIME 1\n").unwrap();
    fs::write(world.join("qa-stonecutter-world.txt"),b"TECHCRAFT STONECUTTER QA ROOM 1\n").unwrap();
    let mk=|flag:Option<&str>,path:Option<&Path>|{
        let mut env=HashMap::new();if let Some(v)=flag{env.insert(OsString::from(STC_FLAG),OsString::from(v));}
        if let Some(v)=path{env.insert(OsString::from(STC_ROOT),v.as_os_str().to_owned());}Env(env)
    };
    assert!(stonecutter_scope(&mk(Some("1"),Some(&root)),&root));
    for env in [mk(None,Some(&root)),mk(Some("1"),None),mk(Some("0"),Some(&root)),mk(Some("1"),Some(&world))]{assert!(!stonecutter_scope(&env,&root));}
    fs::create_dir(root.join("mundos/other")).unwrap();assert!(!stonecutter_scope(&mk(Some("1"),Some(&root)),&root));fs::remove_dir(root.join("mundos/other")).unwrap();
    fs::remove_file(world.join("qa-stonecutter-world.txt")).unwrap();assert!(!stonecutter_scope(&mk(Some("1"),Some(&root)),&root));
    let man=root.join("previa-manifesto.json");let sha="a".repeat(64);let source="b".repeat(40);let qa="c".repeat(64);let stc="d".repeat(64);
    let write=|version:u16,dual:bool,third:&str|{
        let mut json=format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{source}","sha256":"{sha}""#);
        if dual{json.push_str(&format!(r#","sha256_qa":"{qa}""#));}
        json.push_str(&format!(r#","sha256_stonecutter":"{third}"}}"#));fs::write(&man,json).unwrap();
    };
    for (v,d,h) in [(28,true,stc.as_str()),(29,false,stc.as_str()),(29,true,qa.as_str()),(29,true,sha.as_str())]{write(v,d,h);assert!(manifest(&root).is_err());}
    write(29,true,&stc);let m=manifest(&root).unwrap();
    assert_eq!(m.hash_for_scope("T",false),qa);assert_eq!(m.hash_for_scope("T",true),stc);assert_eq!(m.hash_for_scope("N",false),sha);
    println!("GERAL29_STONECUTTER_AUTH_OK third=1 old_dual=1 version_refused=1 no_dual_refused=1 duplicate_refused=2 pair_refused=4 extra_world_refused=1 scene_marker_refused=1");
    for (dual,h) in [(false,stc.as_str()),(true,qa.as_str()),(true,sha.as_str())]{write(30,dual,h);assert!(manifest(&root).is_err());}
    write(30,true,&stc);let m=manifest(&root).unwrap();
    assert_eq!(m.hash_for_scope("T",true),stc);assert_eq!(m.hash_for_scope("T",false),qa);assert_eq!(m.hash_for_scope("N",false),sha);
    println!("GERAL30_STONECUTTER_AUTH_OK new_version=1 third=1 no_dual_refused=1 duplicate_refused=2");
}

#[cfg(test)]
#[test]
fn geral29_mansion_scope_exact_retains_pearl_and_dual_identity(){
    use std::time::{SystemTime,UNIX_EPOCH};
    let root=std::env::temp_dir().join(format!("tc-geral29-scope-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("mundos/qa-pearl-clock")).unwrap();
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());let man=root.join("previa-manifesto.json");
    let sha="a".repeat(64);let source="b".repeat(40);let qa="c".repeat(64);
    std::fs::write(&man,format!(r#"{{"tipo":"previa-geral-29","fonte":"{source}","sha256":"{sha}"}}"#)).unwrap();
    assert!(matches!(manifest(&root),Err(Error::Manifest)));
    std::fs::write(&man,format!(r#"{{"tipo":"previa-geral-29","fonte":"{source}","sha256":"{sha}","sha256_qa":"{qa}"}}"#)).unwrap();
    assert!(manifest(&root).is_ok());
    let mansion=root.join("mundos/qa-mansao-nativa");assert!(mansion_scene_scope(&root).is_err());
    std::fs::create_dir_all(&mansion).unwrap();std::fs::write(mansion.join("meta.cfg"),b"fixture").unwrap();
    assert!(mansion_scene_scope(&root).is_err());std::fs::write(mansion.join("mundo.dvxl"),b"fixture").unwrap();
    assert!(mansion_scene_scope(&root).is_ok());assert!(pearl_scope(&root).is_err());
    let pearl=root.join("mundos/qa-pearl-clock");std::fs::write(root.join("qa-pearl-root.txt"),b"TECHCRAFT QA PEARL ROOT 1\n").unwrap();
    std::fs::write(pearl.join("qa-pearl-world.txt"),b"TECHCRAFT QA PEARL ROOM 1\n").unwrap();
    std::fs::write(pearl.join("meta.cfg"),b"fixture").unwrap();std::fs::write(pearl.join("mundo.dvxl"),b"fixture").unwrap();
    assert!(pearl_scope(&root).is_ok());assert!(mansion_scene_scope(&root).is_ok());
    std::fs::remove_file(mansion.join("meta.cfg")).unwrap();assert!(mansion_scene_scope(&root).is_err());
    println!("GERAL29_MANSION_SCOPE_OK dual_required=1 mansion_required=1 missing_refused=3 pearl_preserved=1");
}

#[cfg(test)]
#[test]
fn geral29_golem_capability_requires_exact_manifest_and_scene(){
    use std::time::{SystemTime,UNIX_EPOCH};
    let root=std::env::temp_dir().join(format!("tc-g29-golem-cap-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("mundos/qa-reparo-golem")).unwrap();
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());let manifest_path=root.join("previa-manifesto.json");
    let sha="a".repeat(64);let source="b".repeat(40);let qa="c".repeat(64);
    let write=|version:u16,value:&str|std::fs::write(&manifest_path,format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{source}","sha256":"{sha}","sha256_qa":"{qa}"{value}}}"#)).unwrap();
    write(28,",\"qa_golem_repair\":true");assert!(matches!(manifest(&root),Err(Error::Manifest)));
    write(29,",\"qa_golem_repair\":false");assert!(matches!(manifest(&root),Err(Error::Manifest)));
    write(29,",\"qa_golem_repair\":\"true\"");assert!(matches!(manifest(&root),Err(Error::Manifest)));
    write(29,"");assert!(!manifest(&root).unwrap().golem_repair);
    write(29,",\"qa_golem_repair\":true");assert!(manifest(&root).unwrap().golem_repair);
    let scene=root.join("mundos/qa-reparo-golem");assert!(golem_scene_scope(&root).is_err());
    std::fs::write(root.join("qa-golem-repair-root.txt"),b"TECHCRAFT QA GOLEM REPAIR ROOT 1\n").unwrap();
    std::fs::write(scene.join("qa-golem-repair-world.txt"),b"TECHCRAFT QA GOLEM REPAIR WORLD 1\n").unwrap();
    std::fs::write(scene.join("meta.cfg"),b"fixture").unwrap();std::fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
    assert!(golem_scene_scope(&root).is_ok());std::fs::write(scene.join("qa-golem-repair-world.txt"),b"TECHCRAFT QA GOLEM REPAIR WORLD 1").unwrap();
    assert!(matches!(golem_scene_scope(&root),Err(Error::Marker)));
    println!("GERAL29_GOLEM_CAPABILITY_OK manifest_refused=3 optional_off=1 exact_markers=2 wrong_marker_refused=1");
}

/// Test-only synthetic package. Exercises the actual T selector (exe hash,
/// root marker, exact flags/tree) without touching the process OnceLock.
#[cfg(all(test,feature="qa-omen-app"))]
pub(crate) fn omen_test_binding(package:&Path,root:&Path)->Result<Binding,Error>{
    let exe=package.join("techcraft-test.exe");let code=b"synthetic test exe";let digest=sha256_hex(code);
    let m=Manifest{kind:"previa-geral-27".into(),version:27,source:"1234567890abcdef1234567890abcdef12345678".into(),exe:"a".repeat(64),qa_exe:Some(digest),perf_exe:None,golem_repair:false,omen_app:false,feather_room:false,wolf_care:false,rod_room:false,snowball_room:false,mesh_bitset_ab:false,connectivity_map_ab:false,rod_extended_loot:false,wolf_absorption:false,trial_visual_sha:None,golem_creation_sha:None,stonecutter_exe:None,grindstone_room:false,recovery_exe:None,shelf_exe:None,light_hybrid_exe:None,composter_exe:None,composter_dual:false,bat_room:false,endermite_room:false,focus_llama:false};
    fs::write(&exe,code).map_err(|_|Error::Io)?;
    fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"{}","fonte":"{}","sha256":"{}","sha256_qa":"{}"}}"#,m.kind,m.source,m.exe,m.hash_for_mode("T"))).map_err(|_|Error::Io)?;
    for (name,contents) in [("qa-astra-root.txt","TECHCRAFT QA ASTRA ROOT 1\n"),("qa-end-procedural.txt","TECHCRAFT QA END PROCEDURAL 1\n")]{fs::write(root.join(name),contents).map_err(|_|Error::Io)?;}
    for slug in ["qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural"]{let scene=root.join("mundos").join(slug);fs::create_dir_all(&scene).map_err(|_|Error::Io)?;for file in ["meta.cfg","mundo.dvxl"]{fs::write(scene.join(file),b"selector fixture only").map_err(|_|Error::Io)?;}}
    fs::write(root.join(ROOT_MARKER),marker(&m,"T","qa-end-nativo")).map_err(|_|Error::Io)?;
    fs::write(root.join("atualizador.txt"),"off").map_err(|_|Error::Io)?;
    let mut e=HashMap::new();e.insert(MODE_ENV.into(),"T".into());e.insert(ROOT_ENV.into(),root.as_os_str().into());e.insert("TECHCRAFT_UPDATE_URL".into(),"off".into());
    for k in T_ROOT_FLAGS.iter().take(2){e.insert((*k).into(),root.as_os_str().into());}
    for k in T_BOOL_FLAGS{e.insert(k.into(),"1".into());}
    // Selector checks only the absolute real .jar path. No local catalog
    // decode or third-party asset is part of this synthetic package.
    let jar=package.join("fixture.jar");fs::write(&jar,b"synthetic path only").map_err(|_|Error::Io)?;
    e.insert("TECHCRAFT_JAVA_REF".into(),jar.as_os_str().into());
    let binding=select(&exe,root,&Env(e))?;
    // This legacy T binding exists only to unit-test the injected fixture
    // path; it must never grant the real process Omen capability.
    assert!(!binding.omen_app);
    Ok(binding)
}

#[cfg(test)]
#[test]
fn geral30_omen_capability_requires_exact_manifest_and_scene(){
    use std::time::{SystemTime,UNIX_EPOCH};
    let root=std::env::temp_dir().join(format!("tc-g30-omen-cap-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("mundos/qa-agouro-compartilhado")).unwrap();
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());let manifest_path=root.join("previa-manifesto.json");
    let sha="a".repeat(64);let source="b".repeat(40);let qa="c".repeat(64);
    let write=|version:u16,value:&str|std::fs::write(&manifest_path,format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{source}","sha256":"{sha}","sha256_qa":"{qa}"{value}}}"#)).unwrap();
    write(27,",\"qa_omen_app\":true");assert!(matches!(manifest(&root),Err(Error::Manifest)));
    write(29,",\"qa_omen_app\":true");assert!(matches!(manifest(&root),Err(Error::Manifest)));
    write(30,",\"qa_omen_app\":false");assert!(matches!(manifest(&root),Err(Error::Manifest)));
    write(30,",\"qa_omen_app\":\"true\"");assert!(matches!(manifest(&root),Err(Error::Manifest)));
    write(30,"");assert!(!manifest(&root).unwrap().omen_app);
    write(30,",\"qa_omen_app\":true,\"qa_golem_repair\":true");let m=manifest(&root).unwrap();assert!(m.omen_app&&m.golem_repair);
    write(30,&format!(",\"qa_omen_app\":true,\"qa_golem_repair\":true,\"sha256_stonecutter\":\"{}\"", "d".repeat(64)));
    let m=manifest(&root).unwrap();assert!(m.omen_app&&m.golem_repair&&m.stonecutter_exe.as_deref()==Some("d".repeat(64).as_str()));
    let scene=root.join("mundos/qa-agouro-compartilhado");assert!(omen_scene_scope(&root).is_err());
    std::fs::write(root.join("qa-omen-app-root.txt"),b"TECHCRAFT QA OMEN APP ROOT 1\n").unwrap();
    std::fs::write(scene.join("qa-omen-app-world.txt"),b"TECHCRAFT QA OMEN APP WORLD 1\n").unwrap();
    std::fs::write(scene.join("meta.cfg"),b"fixture").unwrap();std::fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
    assert!(omen_scene_scope(&root).is_ok());std::fs::write(scene.join("qa-omen-app-world.txt"),b"TECHCRAFT QA OMEN APP WORLD 1").unwrap();
    assert!(matches!(omen_scene_scope(&root),Err(Error::Marker)));
    println!("GERAL30_OMEN_CAPABILITY_OK manifest_refused=4 optional_off=1 independent_golem=1 independent_stonecutter=1 exact_markers=2 wrong_marker_refused=1");
}

#[cfg(test)]
#[test]
fn geral30_feather_capability_exact_and_other_identities(){
    let root=std::env::temp_dir().join(format!("tc-g30-feather-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(root.join("mundos/qa-feather-falling")).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());
    let path=root.join("previa-manifesto.json");
    let n="a".repeat(64);let q="b".repeat(64);let c="c".repeat(64);let src="d".repeat(40);
    let write=|v:u16,dual:bool,extra:&str|{
        let qa=if dual{format!(",\"sha256_qa\":\"{q}\"")}else{String::new()};
        fs::write(&path,format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{src}","sha256":"{n}"{qa}{extra}}}"#)).unwrap();
    };
    for (v,d,extra) in [(29,true,",\"qa_feather_room\":true"),(30,false,",\"qa_feather_room\":true"),(30,true,",\"qa_feather_room\":false"),(30,true,",\"qa_feather_room\":\"true\"")]{write(v,d,extra);assert!(matches!(manifest(&root),Err(Error::Manifest)));}
    write(30,true,"");assert!(!manifest(&root).unwrap().feather_room);
    write(30,true,&format!(",\"qa_feather_room\":true,\"qa_golem_repair\":true,\"qa_omen_app\":true,\"sha256_stonecutter\":\"{c}\""));
    let m=manifest(&root).unwrap();assert!(m.feather_room&&m.golem_repair&&m.omen_app);
    assert_eq!(m.hash_for_scope("T",false),q);assert_eq!(m.hash_for_scope("T",true),c);
    for mode in ["N","S","M-A","M-B"]{assert_eq!(m.hash_for_scope(mode,false),n);}
    assert!(feather_scene_scope(&root).is_err());let scene=root.join("mundos/qa-feather-falling");
    fs::write(root.join("qa-feather-root.txt"),b"TECHCRAFT QA FEATHER ROOT 1\n").unwrap();
    fs::write(scene.join("qa-feather-room.txt"),b"TECHCRAFT QA FEATHER ROOM 1\nseed=291211\n").unwrap();
    for f in ["meta.cfg","mundo.dvxl","LEIA-TESTE.txt"]{assert!(feather_scene_scope(&root).is_err());fs::write(scene.join(f),b"fixture").unwrap();}
    assert!(feather_scene_scope(&root).is_ok());
    fs::write(scene.join("qa-feather-room.txt"),b"TECHCRAFT QA FEATHER ROOM 1\nseed=291212\n").unwrap();
    assert!(matches!(feather_scene_scope(&root),Err(Error::Marker)));
    println!("GERAL30_FEATHER_CAPABILITY_OK manifest_refused=4 optional_off=1 golem_omen_preserved=2 other_identities=5 missing_files=4 wrong_seed=1");
}

#[cfg(all(test,not(feature="qa-camaras"),not(feature="qa-cidade-ancestral")))]
#[test]
fn geral30_feather_off_real_selector_never_grants_normal_or_c(){
    let package=std::env::temp_dir().join(format!("tc-g30-feather-off-{}",std::process::id()));
    fs::create_dir(&package).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());let p=package.canonicalize().unwrap();
    let exe=p.join("TechCraft-Visual-B.exe");fs::write(&exe,b"normal identity probe").unwrap();
    let stc=p.join("TechCraft-Stonecutter.exe");fs::write(&stc,b"third identity probe").unwrap();
    let n=sha256_hex(b"normal identity probe");let q=sha256_hex(b"qa identity probe");let c=sha256_hex(b"third identity probe");let src="d".repeat(40);
    fs::write(p.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-30","fonte":"{src}","sha256":"{n}","sha256_qa":"{q}","sha256_stonecutter":"{c}","qa_feather_room":true,"qa_omen_app":true,"qa_golem_repair":true}}"#)).unwrap();
    let m=manifest(&p).unwrap();let jar=p.join("fixture.jar");fs::write(&jar,b"identity path only").unwrap();
    let nr=p.join("mundo-livre");fs::create_dir_all(nr.join("mundos")).unwrap();
    fs::write(nr.join("atualizador.txt"),"off").unwrap();fs::write(nr.join(ROOT_MARKER),marker(&m,"N","mundo-livre")).unwrap();
    let mut e=HashMap::new();e.insert(MODE_ENV.into(),"N".into());e.insert(ROOT_ENV.into(),nr.as_os_str().into());
    e.insert("TECHCRAFT_UPDATE_URL".into(),"off".into());e.insert("TECHCRAFT_JAVA_REF".into(),jar.as_os_str().into());
    e.insert("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS".into(),"1".into());e.insert("TECHCRAFT_END_NAVIO_EXIGIR".into(),"1".into());
    // The actual selector returns a valid ordinary binding even when the
    // package has the optional T capability: it cannot be copied into N.
    let b=select(&exe,&nr,&Env(e)).unwrap();assert!(!b.feather_room&&!b.rod_room&&!b.omen_app&&b.stonecutter_jar.is_none());
    assert!(!select(&exe,&p,&Env(HashMap::new())).unwrap().feather_room);
    #[cfg(feature="qa-stonecutter-runtime")]
    {
        let cr=p.join("qa-cortador-pedra");let scene=cr.join("mundos/qa-cortador-pedra");fs::create_dir_all(&scene).unwrap();
        fs::write(scene.join("meta.cfg"),b"fixture").unwrap();fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
        fs::write(cr.join("atualizador.txt"),"off").unwrap();fs::write(cr.join(ROOT_MARKER),marker(&m,"T","qa-cortador-pedra")).unwrap();
        fs::write(cr.join("qa-stonecutter-root.txt"),b"TECHCRAFT STONECUTTER QA RUNTIME 1\n").unwrap();
        fs::write(scene.join("qa-stonecutter-world.txt"),b"TECHCRAFT STONECUTTER QA ROOM 1\n").unwrap();
        let mut e=HashMap::new();e.insert(MODE_ENV.into(),"T".into());e.insert(ROOT_ENV.into(),cr.as_os_str().into());
        e.insert("TECHCRAFT_UPDATE_URL".into(),"off".into());e.insert("TECHCRAFT_JAVA_REF".into(),jar.as_os_str().into());
        e.insert(STC_FLAG.into(),"1".into());e.insert(STC_ROOT.into(),cr.as_os_str().into());
        let b=select(&stc,&cr,&Env(e)).unwrap();assert!(!b.feather_room&&!b.rod_room&&!b.omen_app&&b.stonecutter_jar.is_some());
    }
    println!("GERAL30_FEATHER_OTHER_SCOPE_OK normal=1 N=1 C={}",usize::from(cfg!(feature="qa-stonecutter-runtime")));
}

#[cfg(test)]
#[test]
fn geral31_wolf_care_capability_and_prior_identities_exact(){
    let root=std::env::temp_dir().join(format!("tc-g31-wolf-cap-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let scene=root.join("mundos/qa-reparo-armadura-lobo");fs::create_dir_all(&scene).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());
    let path=root.join("previa-manifesto.json");let n="a".repeat(64);let q="b".repeat(64);let c="c".repeat(64);let src="d".repeat(40);
    let write=|v:u16,dual:bool,extra:&str|{
        let qa=if dual{format!(",\"sha256_qa\":\"{q}\"")}else{String::new()};
        fs::write(&path,format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{src}","sha256":"{n}"{qa}{extra}}}"#)).unwrap();
    };
    for (v,d,extra) in [(29,true,",\"qa_wolf_care\":true"),(30,true,",\"qa_wolf_care\":true"),
        (31,false,",\"qa_wolf_care\":true"),(31,true,",\"qa_wolf_care\":false"),
        (31,true,",\"qa_wolf_care\":\"true\"")]{write(v,d,extra);assert!(matches!(manifest(&root),Err(Error::Manifest)));}
    write(31,true,"");assert!(!manifest(&root).unwrap().wolf_care);
    write(31,true,&format!(",\"qa_wolf_care\":true,\"qa_golem_repair\":true,\"qa_omen_app\":true,\"qa_feather_room\":true,\"sha256_stonecutter\":\"{c}\""));
    let m=manifest(&root).unwrap();assert!(m.wolf_care&&m.golem_repair&&m.omen_app&&m.feather_room);
    assert_eq!(m.hash_for_scope("T",false),q);assert_eq!(m.hash_for_scope("T",true),c);
    for mode in ["N","S","M-A","M-B"]{assert_eq!(m.hash_for_scope(mode,false),n);}
    assert!(wolf_care_scene_scope(&root).is_err());
    fs::write(root.join("qa-wolf-repair-root.txt"),b"TECHCRAFT QA WOLF REPAIR ROOT 1\n").unwrap();
    assert!(wolf_care_scene_scope(&root).is_err());
    fs::write(scene.join("qa-wolf-repair-world.txt"),b"TECHCRAFT QA WOLF REPAIR WORLD 1\n").unwrap();
    for f in ["meta.cfg","mundo.dvxl"]{assert!(wolf_care_scene_scope(&root).is_err());fs::write(scene.join(f),b"fixture").unwrap();}
    assert!(wolf_care_scene_scope(&root).is_ok());
    fs::write(scene.join("qa-wolf-repair-world.txt"),b"TECHCRAFT QA WOLF REPAIR WORLD 1").unwrap();
    assert!(matches!(wolf_care_scene_scope(&root),Err(Error::Marker)));
    println!("GERAL31_WOLF_CAPABILITY_OK manifest_refused=5 optional_off=1 prior_caps=3 other_identities=5 missing_files=4 wrong_marker=1");
}

#[cfg(all(test,not(feature="qa-camaras"),not(feature="qa-cidade-ancestral")))]
#[test]
fn geral31_wolf_off_real_selector_never_grants_normal_or_c(){ordinary_t_caps_off(31);}
#[cfg(all(test,not(feature="qa-camaras"),not(feature="qa-cidade-ancestral")))]
#[test]
fn geral32_extended_off_real_selector_never_grants_normal_or_c(){ordinary_t_caps_off(32);}
#[cfg(all(test,not(feature="qa-camaras"),not(feature="qa-cidade-ancestral")))]
fn ordinary_t_caps_off(version:u16){

    let package=std::env::temp_dir().join(format!("tc-g{version}-wolf-off-{}",std::process::id()));
    fs::create_dir(&package).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());let p=package.canonicalize().unwrap();
    let exe=p.join("TechCraft-Visual-B.exe");fs::write(&exe,b"normal identity probe").unwrap();
    let stc=p.join("TechCraft-Stonecutter.exe");fs::write(&stc,b"third identity probe").unwrap();
    let n=sha256_hex(b"normal identity probe");let q=sha256_hex(b"qa identity probe");let c=sha256_hex(b"third identity probe");let src="d".repeat(40);
    let new_caps=if version==32{r#","qa_rod_extended_loot":true,"qa_wolf_absorption":true"#}else{""};
    fs::write(p.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{src}","sha256":"{n}","sha256_qa":"{q}","sha256_stonecutter":"{c}","qa_feather_room":true,"qa_omen_app":true,"qa_golem_repair":true,"qa_wolf_care":true,"qa_rod_room":true,"qa_snowball_room":true{new_caps}}}"#)).unwrap();
    let m=manifest(&p).unwrap();let jar=p.join("fixture.jar");fs::write(&jar,b"identity path only").unwrap();
    let nr=p.join("mundo-livre");fs::create_dir_all(nr.join("mundos")).unwrap();
    fs::write(nr.join("atualizador.txt"),"off").unwrap();fs::write(nr.join(ROOT_MARKER),marker(&m,"N","mundo-livre")).unwrap();
    let mut e=HashMap::new();e.insert(MODE_ENV.into(),"N".into());e.insert(ROOT_ENV.into(),nr.as_os_str().into());
    e.insert("TECHCRAFT_UPDATE_URL".into(),"off".into());e.insert("TECHCRAFT_JAVA_REF".into(),jar.as_os_str().into());
    e.insert("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS".into(),"1".into());e.insert("TECHCRAFT_END_NAVIO_EXIGIR".into(),"1".into());
    // The actual selector returns a valid ordinary binding even when the
    // package has the optional T capability: it cannot be copied into N.
    let b=select(&exe,&nr,&Env(e)).unwrap();assert!(!b.wolf_care&&!b.rod_room&&!b.snowball_room&&!b.feather_room&&!b.omen_app&&b.stonecutter_jar.is_none());
    assert!(!select(&exe,&p,&Env(HashMap::new())).unwrap().wolf_care);
    #[cfg(feature="qa-stonecutter-runtime")]
    {
        let cr=p.join("qa-cortador-pedra");let scene=cr.join("mundos/qa-cortador-pedra");fs::create_dir_all(&scene).unwrap();
        fs::write(scene.join("meta.cfg"),b"fixture").unwrap();fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
        fs::write(cr.join("atualizador.txt"),"off").unwrap();fs::write(cr.join(ROOT_MARKER),marker(&m,"T","qa-cortador-pedra")).unwrap();
        fs::write(cr.join("qa-stonecutter-root.txt"),b"TECHCRAFT STONECUTTER QA RUNTIME 1\n").unwrap();
        fs::write(scene.join("qa-stonecutter-world.txt"),b"TECHCRAFT STONECUTTER QA ROOM 1\n").unwrap();
        let mut e=HashMap::new();e.insert(MODE_ENV.into(),"T".into());e.insert(ROOT_ENV.into(),cr.as_os_str().into());
        e.insert("TECHCRAFT_UPDATE_URL".into(),"off".into());e.insert("TECHCRAFT_JAVA_REF".into(),jar.as_os_str().into());
        e.insert(STC_FLAG.into(),"1".into());e.insert(STC_ROOT.into(),cr.as_os_str().into());
        let b=select(&stc,&cr,&Env(e)).unwrap();assert!(!b.wolf_care&&!b.rod_room&&!b.snowball_room&&!b.feather_room&&!b.omen_app&&b.stonecutter_jar.is_some());
    }
    if version==31{println!("GERAL31_WOLF_OTHER_SCOPE_OK normal=1 N=1 C={}",usize::from(cfg!(feature="qa-stonecutter-runtime")));}
    else{println!("GERAL32_EXTENDED_OTHER_SCOPE_OK normal=1 N=1 C={}",usize::from(cfg!(feature="qa-stonecutter-runtime")));}
}

#[cfg(test)]
#[test]
fn rod_runtime_capability_exact_scope(){
    let root=std::env::temp_dir().join(format!("tc-rod-scope-{}",std::process::id()));
    fs::create_dir_all(root.join("mundos/qa-rod-fishing")).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());let path=root.join("previa-manifesto.json");
    let n="a".repeat(64);let q="b".repeat(64);let src="c".repeat(40);
    let write=|v:u16,extra:&str|fs::write(&path,format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{src}","sha256":"{n}","sha256_qa":"{q}"{extra}}}"#)).unwrap();
    for (v,extra) in [(29,",\"qa_rod_room\":true"),(30,",\"qa_feather_room\":true,\"qa_rod_room\":true"),(31,",\"qa_rod_room\":true"),(31,",\"qa_feather_room\":true,\"qa_rod_room\":false"),(31,",\"qa_feather_room\":true,\"qa_rod_room\":\"true\"")]{write(v,extra);assert!(matches!(manifest(&root),Err(Error::Manifest)));}
    write(31,",\"qa_feather_room\":true");assert!(!manifest(&root).unwrap().rod_room);
    write(31,",\"qa_feather_room\":true,\"qa_rod_room\":true");let m=manifest(&root).unwrap();assert!(m.rod_room&&m.feather_room);
    let scene=root.join("mundos/qa-rod-fishing");assert!(rod_scene_scope(&root).is_err());
    fs::write(root.join("qa-rod-root.txt"),b"TECHCRAFT QA ROD ROOT 1\n").unwrap();
    fs::write(scene.join("qa-rod-room.txt"),b"TECHCRAFT QA ROD ROOM 1\nseed=291212\n").unwrap();
    for name in ["meta.cfg","mundo.dvxl","LEIA-TESTE.txt"]{assert!(rod_scene_scope(&root).is_err());fs::write(scene.join(name),b"fixture").unwrap();}
    assert!(rod_scene_scope(&root).is_ok());assert!(feather_scene_scope(&root).is_err());
    fs::write(scene.join("qa-rod-room.txt"),b"TECHCRAFT QA ROD ROOM 1\nseed=291211\n").unwrap();
    assert!(matches!(rod_scene_scope(&root),Err(Error::Marker)));
    println!("ROD_RUNTIME_CAPABILITY_OK manifest_refused=5 optional_off=1 marker_scope=1 missing_files=4 wrong_seed=1");
}

#[cfg(test)]
#[test]
fn ordered_bitset_scope_exact(){
    let root=std::env::temp_dir().join(format!("tc-bitset-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&root).unwrap();
    let root=canonical(&root).unwrap(); // same contract as select(), incl. Windows volume prefix
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());
    let jar=root.join("control.jar");fs::write(&jar,b"fixture").unwrap();
    let mut env=Env(HashMap::new());
    let set=|env:&mut Env,k:&str,v:OsString|{env.0.insert(k.into(),v);};
    set(&mut env,"TECHCRAFT_UPDATE_URL","off".into());
    set(&mut env,"TECHCRAFT_JAVA_REF",jar.into_os_string());
    set(&mut env,"TECHCRAFT_QA_MALHA_AB_ROOT",root.clone().into_os_string());
    set(&mut env,"TECHCRAFT_QA_MALHA_AB_MODE","B".into());
    for f in PERF_FLAGS{set(&mut env,f,"1".into());}
    assert!(flags(&env,"M-B",&root).is_ok());
    set(&mut env,MESH_BITSET_FLAG,"1".into());
    assert!(flags(&env,"M-B",&root).is_err());
    set(&mut env,MESH_BITSET_ROOT,root.clone().into_os_string());
    assert!(flags(&env,"M-B",&root).is_err());
    fs::write(root.join("qa-mesh-bitset-root.txt"),b"TECHCRAFT QA MESH BITSET ROOT 1").unwrap();
    assert!(flags(&env,"M-B",&root).is_err());
    fs::write(root.join("qa-mesh-bitset-root.txt"),b"TECHCRAFT QA MESH BITSET ROOT 1\n").unwrap();
    assert_eq!(flags(&env,"M-B",&root).is_ok(),cfg!(feature="qa-mesh-ordered-bitset"));
    for mode in ["M-A","T","N","S"]{assert!(flags(&env,mode,&root).is_err());}
    set(&mut env,MESH_BITSET_ROOT,root.join("missing").into_os_string());assert!(flags(&env,"M-B",&root).is_err());
    set(&mut env,MESH_BITSET_ROOT,root.clone().into_os_string());set(&mut env,MESH_BITSET_FLAG,"0".into());assert!(flags(&env,"M-B",&root).is_err());
    assert!(select(&root.join("unused.exe"),&root,&env).is_err());
    println!("MESH_BITSET_SCOPE_TEST_OK feature={} invalid=10 baseline=1",u8::from(cfg!(feature="qa-mesh-ordered-bitset")));
}

#[cfg(test)]
#[test]
fn geral31_mesh_bitset_manifest_capability(){
    let package=std::env::temp_dir().join(format!("tc-g31-bitset-cap-{}",std::process::id()));
    fs::create_dir(&package).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());
    let n="a".repeat(64);let q="b".repeat(64);let h="c".repeat(64);let p="d".repeat(64);let source="e".repeat(40);
    let write=|v:u16,extra:&str|fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{source}","sha256":"{n}","sha256_qa":"{q}"{extra}}}"#)).unwrap();
    let caps=format!(",\"qa_mesh_bitset_ab\":true,\"malha_bitset_helper_sha256\":\"{h}\",\"malha_preparador_sha256\":\"{p}\"");
    write(30,&caps);assert!(manifest(&package).is_err());
    write(31,"");assert!(!manifest(&package).unwrap().mesh_bitset_ab);
    write(31,",\"qa_mesh_bitset_ab\":true");assert!(manifest(&package).is_err());
    write(31,&format!(",\"malha_bitset_helper_sha256\":\"{h}\""));assert!(manifest(&package).is_err());
    write(31,&caps.replace(":true",":false"));assert!(manifest(&package).is_err());
    write(31,&caps);assert!(manifest(&package).unwrap().mesh_bitset_ab);
    println!("GERAL31_BITSET_CAPABILITY_OK earlier_refused=1 absent_off=1 malformed_refused=3 explicit=1");
}

#[cfg(test)]
#[test]
fn geral31_connectivity_map_scope_exclusive(){
    let root=std::env::temp_dir().join(format!("tc-map-cache-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&root).unwrap();let root=canonical(&root).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());let jar=root.join("control.jar");fs::write(&jar,b"fixture").unwrap();
    let mut env=Env(HashMap::new());let set=|env:&mut Env,k:&str,v:OsString|{env.0.insert(k.into(),v);};
    set(&mut env,"TECHCRAFT_UPDATE_URL","off".into());set(&mut env,"TECHCRAFT_JAVA_REF",jar.into_os_string());
    set(&mut env,"TECHCRAFT_QA_MALHA_AB_ROOT",root.clone().into_os_string());set(&mut env,"TECHCRAFT_QA_MALHA_AB_MODE","B".into());
    for f in PERF_FLAGS{set(&mut env,f,"1".into());}assert!(flags(&env,"M-B",&root).is_ok());
    set(&mut env,MAP_CACHE_FLAG,"1".into());assert!(flags(&env,"M-B",&root).is_err());
    set(&mut env,MAP_CACHE_ROOT,root.clone().into_os_string());assert!(flags(&env,"M-B",&root).is_err());
    fs::write(root.join("qa-connectivity-map-root.txt"),b"TECHCRAFT QA CONNECTIVITY MAP ROOT 1").unwrap();assert!(flags(&env,"M-B",&root).is_err());
    fs::write(root.join("qa-connectivity-map-root.txt"),b"TECHCRAFT QA CONNECTIVITY MAP ROOT 1\n").unwrap();
    assert_eq!(flags(&env,"M-B",&root).is_ok(),cfg!(feature="qa-connectivity-map-retention"));
    for mode in ["M-A","T","N","S"]{assert!(flags(&env,mode,&root).is_err());}
    set(&mut env,MESH_BITSET_FLAG,"1".into());set(&mut env,MESH_BITSET_ROOT,root.clone().into_os_string());
    fs::write(root.join("qa-mesh-bitset-root.txt"),b"TECHCRAFT QA MESH BITSET ROOT 1\n").unwrap();
    assert!(flags(&env,"M-B",&root).is_err());assert!(select(&root.join("unused.exe"),&root,&env).is_err());
    env.0.remove(std::ffi::OsStr::new(MESH_BITSET_FLAG));env.0.remove(std::ffi::OsStr::new(MESH_BITSET_ROOT));
    set(&mut env,MAP_CACHE_ROOT,root.join("missing").into_os_string());assert!(flags(&env,"M-B",&root).is_err());
    let n="a".repeat(64);let q="b".repeat(64);let h="c".repeat(64);let p="d".repeat(64);let source="e".repeat(40);
    let write=|v:u16,extra:&str|fs::write(root.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{source}","sha256":"{n}","sha256_qa":"{q}"{extra}}}"#)).unwrap();
    let caps=format!(",\"qa_connectivity_map_ab\":true,\"malha_map_helper_sha256\":\"{h}\",\"malha_preparador_sha256\":\"{p}\"");
    write(30,&caps);assert!(manifest(&root).is_err());write(31,"");assert!(!manifest(&root).unwrap().connectivity_map_ab);
    write(31,",\"qa_connectivity_map_ab\":true");assert!(manifest(&root).is_err());
    write(31,&caps);assert!(manifest(&root).unwrap().connectivity_map_ab);
    // Dedicated G37 QA manifest is single identity, never old dual.
    let write37=|extra:&str|fs::write(root.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-37","fonte":"{source}","sha256":"{n}"{extra}}}"#)).unwrap();
    write(37,&caps);assert!(manifest(&root).is_err());write37("");assert!(!manifest(&root).unwrap().connectivity_map_ab);
    write37(",\"qa_connectivity_map_ab\":true");assert!(manifest(&root).is_err());
    write37(&caps);assert!(manifest(&root).unwrap().connectivity_map_ab);
    println!("CONNECTIVITY_MAP_SCOPE_TEST_OK feature={} mutual_refused=1 legacy=1 marker=1 capability=1",u8::from(cfg!(feature="qa-connectivity-map-retention")));
}

#[cfg(test)]
#[test]
fn geral32_extended_loot_absorb_manifest_requires_parent(){
    let p=std::env::temp_dir().join(format!("tc-g32-extended-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&p).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _g=Guard(p.clone());
    let n="a".repeat(64);let q="b".repeat(64);let c="c".repeat(64);let src="d".repeat(40);
    let write=|version:u16,extra:&str|fs::write(p.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{src}","sha256":"{n}","sha256_qa":"{q}","sha256_stonecutter":"{c}"{extra}}}"#)).unwrap();
    let parents=r#","qa_feather_room":true,"qa_rod_room":true,"qa_wolf_care":true,"qa_snowball_room":true,"qa_golem_repair":true,"qa_omen_app":true"#;
    let extra=r#","qa_rod_extended_loot":true,"qa_wolf_absorption":true"#;
    write(31,&format!("{parents}{extra}"));assert!(manifest(&p).is_err());
    write(32,extra);assert!(manifest(&p).is_err());
    write(32,&format!("{parents}{}",r#","qa_rod_extended_loot":false"#));assert!(manifest(&p).is_err());
    write(32,&format!("{parents}{}",r#","qa_wolf_absorption":"true""#));assert!(manifest(&p).is_err());
    write(33,&format!("{parents}{extra}"));assert!(manifest(&p).is_err());
    write(32,parents);let m=manifest(&p).unwrap();assert!(!m.rod_extended_loot&&!m.wolf_absorption);
    write(32,&format!("{parents}{extra}"));let m=manifest(&p).unwrap();
    assert!(m.rod_extended_loot&&m.wolf_absorption&&m.rod_room&&m.wolf_care&&m.snowball_room&&m.feather_room&&m.omen_app&&m.golem_repair);
    assert_eq!(m.hash_for_scope("T",false),q);assert_eq!(m.hash_for_scope("T",true),c);
    for mode in ["N","S","M-A","M-B"]{assert_eq!(m.hash_for_scope(mode,false),n);}
    println!("GERAL32_EXTENDED_CAPABILITY_OK old_refused=1 future_refused=1 parent_refused=1 malformed_refused=2 optional_off=1 previous_caps=6 binary_identities=3");
}

#[cfg(test)]
#[test]
fn geral32_trial_visual_explicit_manifest_and_scene_hash(){
    let p=std::env::temp_dir().join(format!("tc-g32-trial-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let scene=p.join("mundos/qa-agouro-visual-14");fs::create_dir_all(&scene).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _g=Guard(p.clone());
    let n="a".repeat(64);let q="b".repeat(64);let src="c".repeat(40);
    let bytes=b"static fixture manifest";let h=sha256_hex(bytes);
    let write=|v:u16,extra:&str|fs::write(p.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{src}","sha256":"{n}","sha256_qa":"{q}"{extra}}}"#)).unwrap();
    let parent=r#","qa_omen_app":true"#;
    let caps=format!(r#","qa_trial_visual14":true,"trial_visual_manifest_sha256":"{h}""#);
    write(31,&format!("{parent}{caps}"));assert!(manifest(&p).is_err());
    write(32,&caps);assert!(manifest(&p).is_err());
    write(32,&format!("{parent}{}",r#","qa_trial_visual14":true"#));assert!(manifest(&p).is_err());
    write(32,&format!("{parent}{}",caps.replace(":true",":false")));assert!(manifest(&p).is_err());
    write(32,parent);assert!(manifest(&p).unwrap().trial_visual_sha.is_none());
    write(32,&format!("{parent}{caps}"));assert_eq!(manifest(&p).unwrap().trial_visual_sha.as_deref(),Some(h.as_str()));
    assert!(trial_visual_scene_scope(&p,&h).is_err());
    fs::write(p.join("qa-omen-visual14-root.txt"),b"TECHCRAFT QA OMEN VISUAL14 ROOT 1\n").unwrap();
    fs::write(scene.join("qa-omen-visual14-world.txt"),b"TECHCRAFT QA OMEN VISUAL14 WORLD 1\n").unwrap();
    fs::write(scene.join("meta.cfg"),b"fixture").unwrap();fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
    fs::write(p.join("trial-visual-manifest.sha256"),bytes).unwrap();
    assert!(trial_visual_scene_scope(&p,&h).is_ok());
    fs::write(scene.join("mundo.dvxl"),b"edited native fixture").unwrap();
    assert!(trial_visual_scene_scope(&p,&h).is_ok());
    fs::write(p.join("trial-visual-manifest.sha256"),b"changed").unwrap();
    assert!(matches!(trial_visual_scene_scope(&p,&h),Err(Error::Manifest)));
    println!("GERAL32_TRIAL_VISUAL_CAP_OK old_refused=1 parent_refused=1 malformed_refused=2 optional_off=1 exact_markers=2 static_hash=1 mutable_save=1 tampered_hash_refused=1");
}

/// Promoção #153/#154: manifesto G33+ aceita o binário com as duas
/// features nos modos N e T (mesmo exe, sem sha256_qa); manifesto
/// antigo mantém a recusa do binário Astra no modo N.
#[cfg(all(test,feature="qa-camaras",feature="qa-cidade-ancestral"))]
#[test]
fn geral33_promovido_mesmo_exe_n_e_t(){
    let package=std::env::temp_dir().join(format!("tc-g33-promovido-{}",std::process::id()));
    fs::create_dir(&package).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());let p=package.canonicalize().unwrap();
    let exe=p.join("TechCraft.exe");fs::write(&exe,b"promoted identity probe").unwrap();
    let n=sha256_hex(b"promoted identity probe");let src="d".repeat(40);
    let jar=p.join("fixture.jar");fs::write(&jar,b"identity path only").unwrap();
    // Modo N, manifesto G35 sem sha256_qa.
    fs::write(p.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-35","fonte":"{src}","sha256":"{n}"}}"#)).unwrap();
    let m=manifest(&p).unwrap();assert_eq!(m.version,35);
    let nr=p.join("mundo-livre");fs::create_dir_all(nr.join("mundos")).unwrap();
    fs::write(nr.join("atualizador.txt"),"off").unwrap();fs::write(nr.join(ROOT_MARKER),marker(&m,"N","mundo-livre")).unwrap();
    let mut e=HashMap::new();e.insert(MODE_ENV.into(),"N".into());e.insert(ROOT_ENV.into(),nr.as_os_str().into());
    e.insert("TECHCRAFT_UPDATE_URL".into(),"off".into());e.insert("TECHCRAFT_JAVA_REF".into(),jar.as_os_str().into());
    e.insert("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS".into(),"1".into());e.insert("TECHCRAFT_END_NAVIO_EXIGIR".into(),"1".into());
    assert_eq!(select(&exe,&nr,&Env(e)).unwrap().mode(),"N");
    // Standalone (sem env) também abre: é o jogo normal.
    assert!(select(&exe,&p,&Env(HashMap::new())).is_ok());
    // Modo T com o mesmo exe e as cenas Astra presentes.
    let tr=p.join("qa-end-nativo");
    for slug in ["qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural"]{
        let scene=tr.join("mundos").join(slug);fs::create_dir_all(&scene).unwrap();
        fs::write(scene.join("meta.cfg"),b"fixture").unwrap();fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
    }
    fs::write(tr.join("qa-astra-root.txt"),b"TECHCRAFT QA ASTRA ROOT 1\n").unwrap();
    fs::write(tr.join("qa-end-procedural.txt"),b"TECHCRAFT QA END PROCEDURAL 1\n").unwrap();
    fs::write(tr.join("atualizador.txt"),"off").unwrap();fs::write(tr.join(ROOT_MARKER),marker(&m,"T","qa-end-nativo")).unwrap();
    let mut e=HashMap::new();e.insert(MODE_ENV.into(),"T".into());e.insert(ROOT_ENV.into(),tr.as_os_str().into());
    e.insert("TECHCRAFT_UPDATE_URL".into(),"off".into());e.insert("TECHCRAFT_JAVA_REF".into(),jar.as_os_str().into());
    for k in T_ROOT_FLAGS.iter().take(2){e.insert((*k).into(),tr.as_os_str().into());}
    for k in T_BOOL_FLAGS{e.insert(k.into(),"1".into());}
    assert_eq!(select(&exe,&tr,&Env(e)).unwrap().mode(),"T");
    // Manifesto antigo (G32 dual) continua recusando este binário no N.
    let q="c".repeat(64);
    fs::write(p.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-32","fonte":"{src}","sha256":"{n}","sha256_qa":"{q}"}}"#)).unwrap();
    let m32=manifest(&p).unwrap();
    fs::write(nr.join(ROOT_MARKER),marker(&m32,"N","mundo-livre")).unwrap();
    let mut e=HashMap::new();e.insert(MODE_ENV.into(),"N".into());e.insert(ROOT_ENV.into(),nr.as_os_str().into());
    e.insert("TECHCRAFT_UPDATE_URL".into(),"off".into());e.insert("TECHCRAFT_JAVA_REF".into(),jar.as_os_str().into());
    e.insert("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS".into(),"1".into());e.insert("TECHCRAFT_END_NAVIO_EXIGIR".into(),"1".into());
    assert!(select(&exe,&nr,&Env(e)).is_err());
    println!("GERAL33_PROMOVIDO_OK N=1 T=1 standalone=1 legado32_recusa_N=1");
}

#[cfg(test)]
#[test]
fn geral37_golem_creation_explicit_manifest_and_scene_hash(){
    let p=std::env::temp_dir().join(format!("tc-g37-created-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let scene=p.join("mundos/qa-criacao-golem");fs::create_dir_all(&scene).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _g=Guard(p.clone());
    let n="a".repeat(64);let src="c".repeat(40);
    let bytes=b"static golem fixture manifest";let h=sha256_hex(bytes);
    let write=|v:u16,extra:&str|fs::write(p.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{src}","sha256":"{n}"{extra}}}"#)).unwrap();
    let parent="";
    let caps=format!(r#","qa_golem_creation":true,"golem_creation_manifest_sha256":"{h}""#);
    write(36,&format!("{parent}{caps}"));assert!(manifest(&p).is_err());
    write(37,&format!(r#"{},"sha256_qa":"{}""#,caps,"b".repeat(64)));assert!(manifest(&p).is_err());
    write(37,&format!("{parent}{}",r#","qa_golem_creation":true"#));assert!(manifest(&p).is_err());
    write(37,&format!("{parent}{}",caps.replace(":true",":false")));assert!(manifest(&p).is_err());
    write(37,parent);assert!(manifest(&p).unwrap().golem_creation_sha.is_none());
    write(37,&format!("{parent}{caps}"));assert_eq!(manifest(&p).unwrap().golem_creation_sha.as_deref(),Some(h.as_str()));
    write(38,&format!(r#"{caps},"qa_grindstone_room":true"#));
    let shared=manifest(&p).unwrap();assert_eq!(shared.golem_creation_sha.as_deref(),Some(h.as_str()));assert!(shared.grindstone_room);
    write(38,&format!(r#"{caps},"sha256_qa":"{}""#,"b".repeat(64)));assert!(manifest(&p).is_err());
    write(38,"");assert!(manifest(&p).unwrap().golem_creation_sha.is_none());

    assert!(golem_creation_scene_scope(&p,&h).is_err());
    fs::write(p.join("qa-golem-create-root.txt"),b"TECHCRAFT QA GOLEM CREATE ROOT 1\n").unwrap();
    fs::write(scene.join("qa-golem-create-world.txt"),b"TECHCRAFT QA GOLEM CREATE WORLD 1\n").unwrap();
    fs::write(scene.join("meta.cfg"),b"fixture").unwrap();fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
    fs::write(p.join("golem-creation-manifest.sha256"),bytes).unwrap();
    assert!(golem_creation_scene_scope(&p,&h).is_ok());
    fs::write(scene.join("mundo.dvxl"),b"edited native fixture").unwrap();
    assert!(golem_creation_scene_scope(&p,&h).is_ok());
    fs::write(p.join("golem-creation-manifest.sha256"),b"changed").unwrap();
    assert!(matches!(golem_creation_scene_scope(&p,&h),Err(Error::Manifest)));
    println!("GERAL37_GOLEM_CREATION_CAP_OK old_refused=1 dual_refused=1 malformed_refused=2 optional_off=1 exact_markers=2 static_hash=1 mutable_save=1 tampered_hash_refused=1");
}

#[cfg(test)]
#[test]
fn geral37_connectivity_map_dedicated_identity(){
    let root=std::env::temp_dir().join(format!("tc-map-g37-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&root).unwrap();let package=canonical(&root).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());
    let exe=package.join("test.exe");let jar=package.join("fixture.jar");
    fs::write(&exe,b"dedicated QA identity").unwrap();fs::write(&jar,b"fixture hash only").unwrap();
    let n=sha256_hex(b"dedicated QA identity");let j=sha256_hex(b"fixture hash only");let d="c".repeat(64);let src="e".repeat(40);
    let save=sha256_hex(b"disposable save");
    fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-37","fonte":"{src}","sha256":"{n}","qa_connectivity_map_ab":true,"malha_map_helper_sha256":"{d}","malha_preparador_sha256":"{d}"}}"#)).unwrap();
    let pair=package.join(format!("malha-ab-{}","a".repeat(32)));let b=pair.join("B");
    fs::create_dir_all(b.join("mundos/fixture")).unwrap();
    fs::write(b.join("mundos/fixture/mundo.dvxl"),b"disposable save").unwrap();
    fs::write(b.join("atualizador.txt"),"off").unwrap();
    fs::write(pair.join("identidade.txt"),format!("exe_sha256={n}\njava_sha256={j}\nsave_inicial_sha256={save}\n")).unwrap();
    let m=manifest(&package).unwrap();let rel=expected_root(&package,&b,"M-B").unwrap();
    fs::write(b.join(ROOT_MARKER),marker(&m,"M-B",&rel)).unwrap();
    let set=|e:&mut Env,k:&str,v:OsString|{e.0.insert(k.into(),v);};
    let mut e=Env(HashMap::new());
    set(&mut e,MODE_ENV,"M-B".into());set(&mut e,ROOT_ENV,b.clone().into_os_string());
    set(&mut e,"TECHCRAFT_UPDATE_URL","off".into());set(&mut e,"TECHCRAFT_JAVA_REF",jar.clone().into_os_string());
    set(&mut e,"TECHCRAFT_QA_MALHA_AB_ROOT",b.clone().into_os_string());set(&mut e,"TECHCRAFT_QA_MALHA_AB_MODE","B".into());
    for f in PERF_FLAGS{set(&mut e,f,"1".into());}
    if ASTRA_ANY||cfg!(feature="qa-g38-perf-companion"){assert_eq!(select(&exe,&b,&e).unwrap_err(),Error::Flags);}
    else{assert!(!select(&exe,&b,&e).unwrap().connectivity_map);}
    set(&mut e,MAP_CACHE_FLAG,"1".into());set(&mut e,MAP_CACHE_ROOT,b.clone().into_os_string());
    fs::write(b.join("qa-connectivity-map-root.txt"),b"TECHCRAFT QA CONNECTIVITY MAP ROOT 1\n").unwrap();
    assert_eq!(select(&exe,&b,&e).is_ok_and(|b|b.connectivity_map),!ASTRA_ANY&&!cfg!(feature="qa-g38-perf-companion")&&cfg!(feature="qa-connectivity-map-retention"));
    // Wrong mode has an otherwise valid package/root pair; manifest
    // refuses BEFORE interpreting any other flags or loading worlds.
    for (mode,leaf) in [("N","mundo-livre"),("T","qa-end-nativo"),("S","mundo-nascentes-piloto"),("M-A","A")]{
        let r=if mode=="M-A"{pair.join(leaf)}else{package.join(leaf)};
        fs::create_dir_all(r.join("mundos")).unwrap();
        let rel=expected_root(&package,&r,mode).unwrap();
        fs::write(r.join(ROOT_MARKER),marker(&m,mode,&rel)).unwrap();fs::write(r.join("atualizador.txt"),"off").unwrap();
        let mut other=Env(HashMap::new());set(&mut other,MODE_ENV,mode.into());set(&mut other,ROOT_ENV,r.clone().into_os_string());
        assert_eq!(select(&exe,&r,&other).unwrap_err(),Error::Flags);
    }
    println!("CONNECTIVITY_MAP_G37_IDENTITY_OK feature={} astra={} dedicated=1 modes_refused=4",u8::from(cfg!(feature="qa-connectivity-map-retention")),u8::from(ASTRA_ANY));
}

#[cfg(test)]
#[test]
fn grindstone_g38_optional_capability(){
    let tmp=std::env::temp_dir().join(format!("tc-grindstone-g38-cap-{}",std::process::id()));
    fs::create_dir(&tmp).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(tmp.clone());let root=tmp.canonicalize().unwrap();
    let n="a".repeat(64);let src="b".repeat(40);
    let write=|v:u16,extra:&str|fs::write(root.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{src}","sha256":"{n}"{extra}}}"#)).unwrap();
    for(v,extra)in [(37,",\"qa_grindstone_room\":true"),(38,",\"qa_grindstone_room\":false"),(38,",\"qa_grindstone_room\":\"true\"")]{write(v,extra);assert!(manifest(&root).is_err());}
    write(38,"");assert!(!manifest(&root).unwrap().grindstone_room);
    write(38,",\"qa_grindstone_room\":true");assert!(manifest(&root).unwrap().grindstone_room);
    assert!(grindstone_scene_scope(&root).is_err());
    println!("GRINDSTONE_G38_CAP_OK invalid_manifest=3 optional_off=1 valid=1 missing_room=1");
}

#[cfg(test)]
#[test]
fn geral38_perf_companion_identity(){perf_companion_identity(38);}

#[cfg(test)]
#[test]
fn geral39_perf_companion_identity(){perf_companion_identity(39);}
#[cfg(test)]
#[test]
fn geral40_perf_companion_identity(){perf_companion_identity(40);}

#[cfg(test)]
#[test]
fn geral41_perf_companion_identity(){perf_companion_identity(41);}
#[cfg(test)]
#[test]
fn geral42_perf_companion_identity(){perf_companion_identity(42);}

#[cfg(test)]
fn perf_companion_identity(version:u16){
    // Windows clock granularity can return the same timestamp to parallel
    // G38–G42 tests in one process. Bind the version and monotonic nonce;
    // create_dir must refuse a collision, never reuse another fixture.
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let nonce=NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
    let temp=std::env::temp_dir().join(format!("tc-perf-g{version}-{}-{nonce}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&temp).unwrap();let package=canonical(&temp).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());
    let normal=package.join("normal.exe");let perf=package.join("TechCraft-Perf.exe");let jar=package.join("fixture.jar");
    fs::write(&normal,b"promoted normal").unwrap();fs::write(&perf,b"isolated companion").unwrap();fs::write(&jar,b"fixture hash only").unwrap();
    let n=sha256_hex(b"promoted normal");let ph=sha256_hex(b"isolated companion");let j=sha256_hex(b"fixture hash only");
    let src="e".repeat(40);let h="c".repeat(64);let save=sha256_hex(b"disposable save");
    let write=|version:u16,extra:&str|fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{src}","sha256":"{n}"{extra}}}"#)).unwrap();
    let map=format!(",\"qa_connectivity_map_ab\":true,\"malha_map_helper_sha256\":\"{h}\"");
    let bit=format!(",\"qa_mesh_bitset_ab\":true,\"malha_bitset_helper_sha256\":\"{h}\"");
    let helper=format!(",\"malha_preparador_sha256\":\"{h}\"");
    let caps=format!("{map}{bit}{helper}");
    let ph_cap=format!(",\"sha256_perf\":\"{ph}\"");
    write(version,"");assert!(manifest(&package).unwrap().perf_exe.is_none());
    for bad in [caps.clone(),format!(",\"sha256_perf\":\"{n}\""),format!(",\"sha256_qa\":\"{ph}\"{ph_cap}"),",\"sha256_perf\":true".to_owned(),",\"sha256_perf\":\"bad\"".to_owned()]{
        write(version,&bad);assert!(matches!(manifest(&package),Err(Error::Manifest)));
    }
    write(37,&ph_cap);assert!(matches!(manifest(&package),Err(Error::Manifest)));
    write(31,&format!(",\"sha256_qa\":\"{h}\"{ph_cap}"));assert!(matches!(manifest(&package),Err(Error::Manifest)));
    write(version,&format!("{ph_cap}{caps}"));let m=manifest(&package).unwrap();
    assert!(m.mesh_bitset_ab&&m.connectivity_map_ab);assert_eq!(m.perf_exe.as_deref(),Some(ph.as_str()));
    for mode in ["N","T"]{assert_eq!(m.hash_for_mode(mode),n);}
    for mode in ["S","M-A","M-B"]{assert_eq!(m.hash_for_mode(mode),ph);}
    let pair=package.join(format!("malha-ab-{}","a".repeat(32)));let b=pair.join("B");let a=pair.join("A");
    fs::create_dir_all(&pair).unwrap();fs::write(pair.join("identidade.txt"),format!("exe_sha256={ph}\njava_sha256={j}\nsave_inicial_sha256={save}\n")).unwrap();
    let make=|mode:&str,r:&Path|{
        fs::create_dir_all(r.join("mundos/fixture")).unwrap();fs::write(r.join("mundos/fixture/mundo.dvxl"),b"disposable save").unwrap();
        fs::write(r.join("atualizador.txt"),"off").unwrap();
        let relative=expected_root(&package,r,mode).unwrap();fs::write(r.join(ROOT_MARKER),marker(&m,mode,&relative)).unwrap();
    };
    let set=|e:&mut Env,k:&str,v:OsString|{e.0.insert(k.into(),v);};
    let env_for=|mode:&str,r:&Path|{
        let mut e=Env(HashMap::new());set(&mut e,MODE_ENV,mode.into());set(&mut e,ROOT_ENV,r.as_os_str().into());
        set(&mut e,"TECHCRAFT_UPDATE_URL","off".into());set(&mut e,"TECHCRAFT_JAVA_REF",jar.as_os_str().into());
        match mode{
            "S"=>{set(&mut e,"TECHCRAFT_NASCENTES_NOVO_MUNDO","1".into());}
            "M-A"|"M-B"=>{set(&mut e,"TECHCRAFT_QA_MALHA_AB_ROOT",r.as_os_str().into());set(&mut e,"TECHCRAFT_QA_MALHA_AB_MODE",if mode=="M-A"{"A".into()}else{"B".into()});
                if mode=="M-B"{for f in PERF_FLAGS{set(&mut e,f,"1".into());}}
            }
            "N"=>{set(&mut e,"TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","1".into());set(&mut e,"TECHCRAFT_END_NAVIO_EXIGIR","1".into());}
            "T"=>{for k in T_ROOT_FLAGS.iter().take(2){set(&mut e,k,r.as_os_str().into());}for k in T_BOOL_FLAGS{set(&mut e,k,"1".into());}}
            _=>unreachable!()
        }e
    };
    let perf_ok=cfg!(feature="qa-g38-perf-companion")&&!ASTRA_ANY;
    let normal_ok=ASTRA_BOTH&&!cfg!(feature="qa-g38-perf-companion");
    for (mode,r) in [("S",package.join("mundo-nascentes-piloto")),("M-A",a),("M-B",b.clone())]{
        make(mode,&r);let e=env_for(mode,&r);
        assert_eq!(select(&perf,&r,&e).is_ok_and(|binding|binding.mode()==mode&&!binding.connectivity_map&&!binding.mesh_bitset),perf_ok);
        assert!(select(&normal,&r,&e).is_err());
    }
    let nr=package.join("mundo-livre");let tr=package.join("qa-end-nativo");
    make("N",&nr);make("T",&tr);
    for slug in ["qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural"]{
        let scene=tr.join("mundos").join(slug);fs::create_dir_all(&scene).unwrap();fs::write(scene.join("meta.cfg"),b"fixture").unwrap();fs::write(scene.join("mundo.dvxl"),b"fixture").unwrap();
    }
    fs::write(tr.join("qa-astra-root.txt"),b"TECHCRAFT QA ASTRA ROOT 1\n").unwrap();fs::write(tr.join("qa-end-procedural.txt"),b"TECHCRAFT QA END PROCEDURAL 1\n").unwrap();
    for (mode,r) in [("N",nr),("T",tr)]{
        let e=env_for(mode,&r);assert_eq!(select(&normal,&r,&e).is_ok(),normal_ok);assert!(select(&perf,&r,&e).is_err());
    }
    // Companion compilation forbids implicit normal launch even with no QA flags.
    assert_eq!(select(&perf,&package,&Env(HashMap::new())).is_err(),cfg!(feature="qa-g38-perf-companion")||(ASTRA_ANY&&!ASTRA_BOTH));
    let mut e=env_for("M-B",&b);
    set(&mut e,MAP_CACHE_FLAG,"1".into());set(&mut e,MAP_CACHE_ROOT,b.clone().into_os_string());
    fs::write(b.join("qa-connectivity-map-root.txt"),b"TECHCRAFT QA CONNECTIVITY MAP ROOT 1\n").unwrap();
    assert_eq!(select(&perf,&b,&e).is_ok_and(|binding|binding.connectivity_map&&!binding.mesh_bitset),perf_ok);
    set(&mut e,MESH_BITSET_FLAG,"1".into());set(&mut e,MESH_BITSET_ROOT,b.clone().into_os_string());
    fs::write(b.join("qa-mesh-bitset-root.txt"),b"TECHCRAFT QA MESH BITSET ROOT 1\n").unwrap();
    assert!(select(&perf,&b,&e).is_err());
    e.0.remove(std::ffi::OsStr::new(MAP_CACHE_FLAG));e.0.remove(std::ffi::OsStr::new(MAP_CACHE_ROOT));
    assert_eq!(select(&perf,&b,&e).is_ok_and(|binding|binding.mesh_bitset&&!binding.connectivity_map),perf_ok);
    if matches!(version,39|40|41|42|43){
        let stc="f".repeat(64);
        let both=format!(r#"{ph_cap}{caps},"qa_golem_creation":true,"golem_creation_manifest_sha256":"{h}","qa_grindstone_room":true,"sha256_stonecutter":"{stc}""#);
        write(version,&both);let both=manifest(&package).unwrap();
        assert_eq!(both.golem_creation_sha.as_deref(),Some(h.as_str()));assert!(both.grindstone_room);
        assert_eq!(both.stonecutter_exe.as_deref(),Some(stc.as_str()));
        // Golem/Rebolo capabilities do not grant any capability to the
        // performance identity, even when both manifests are present.
        let mut base=env_for("M-B",&b);
        let binding=select(&perf,&b,&base);
        assert_eq!(binding.is_ok_and(|x|!x.golem_creation&&!x.grindstone_room&&!x.mesh_bitset&&!x.connectivity_map),perf_ok);
        set(&mut base,MAP_CACHE_FLAG,"1".into());set(&mut base,MAP_CACHE_ROOT,b.as_os_str().into());
        assert_eq!(select(&perf,&b,&base).is_ok_and(|x|x.connectivity_map&&!x.golem_creation&&!x.grindstone_room),perf_ok);
        // G42 is now explicitly supported; the next unknown version remains refused.
        write(43,&format!(r#"{ph_cap}{caps}"#));assert!(manifest(&package).is_err());
        println!("G39_SHARED_CAPS_OK golem=1 grindstone=1 perf_isolated=1 future_version_refused=1");
    }
    // Missing companion declaration cannot fall through to old ordinary identity.
    write(version,"");assert!(select(&perf,&b,&e).is_err());assert!(select(&normal,&b,&e).is_err());
    println!("G{version}_PERF_IDENTITY_OK companion={} astra={} perf_modes={} normal_modes={} mutual_refused=1 invalid_manifest=7 hash_separated=1",u8::from(cfg!(feature="qa-g38-perf-companion")),u8::from(ASTRA_ANY),if perf_ok{3}else{0},if normal_ok{2}else{0});
}

#[test]
fn geral39_stonecutter_dedicated_mode_isolation(){
    let temp=std::env::temp_dir().join(format!("tc-stc-g39-auth-{}",std::process::id()));
    fs::create_dir(&temp).unwrap();let package=canonical(&temp).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());
    let normal=package.join("normal.exe");let perf=package.join("perf.exe");let c=package.join("c.exe");let legacy_qa=package.join("oldqa.exe");let jar=package.join("fixture.jar");
    for(p,b)in [(&normal,b"normal".as_slice()),(&perf,b"performance".as_slice()),(&c,b"cutter".as_slice()),(&legacy_qa,b"legacy".as_slice()),(&jar,b"synthetic selector".as_slice())]{fs::write(p,b).unwrap();}
    let n=sha256_hex(b"normal");let p=sha256_hex(b"performance");let ch=sha256_hex(b"cutter");let q=sha256_hex(b"legacy");let src="d".repeat(40);let h="e".repeat(64);
    let root=package.join("qa-cortador-pedra");let room=root.join("mundos/qa-cortador-pedra");
    fs::create_dir_all(&room).unwrap();
    for (file,b)in [("meta.cfg",b"fixture".as_slice()),("mundo.dvxl",b"fixture".as_slice()),("qa-stonecutter-world.txt",b"TECHCRAFT STONECUTTER QA ROOM 1\n".as_slice())]{fs::write(room.join(file),b).unwrap();}
    fs::write(root.join("qa-stonecutter-root.txt"),b"TECHCRAFT STONECUTTER QA RUNTIME 1\n").unwrap();fs::write(root.join("atualizador.txt"),b"off").unwrap();
    let write=|version:u16,extras:&str|{
        fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{src}","sha256":"{n}"{extras}}}"#)).unwrap();
    };
    let env=|mode:&str|{
        let rows=[(MODE_ENV,OsString::from(mode)),(ROOT_ENV,root.as_os_str().into()),(STC_FLAG,"1".into()),(STC_ROOT,root.as_os_str().into()),("TECHCRAFT_UPDATE_URL","off".into()),("TECHCRAFT_JAVA_REF",jar.as_os_str().into())];
        Env(rows.into_iter().map(|(k,v)|(k.into(),v)).collect())
    };
    let enabled=cfg!(feature="qa-stonecutter-runtime")&&!ASTRA_ANY&&!cfg!(feature="qa-g38-perf-companion");
    let modern=format!(r#","sha256_perf":"{p}","sha256_stonecutter":"{ch}","qa_grindstone_room":true,"qa_golem_creation":true,"golem_creation_manifest_sha256":"{h}","qa_connectivity_map_ab":true,"malha_map_helper_sha256":"{h}","malha_preparador_sha256":"{h}""#);
    for version in [39,40,41]{
        write(version,&modern);let m=manifest(&package).unwrap();
        fs::write(root.join(ROOT_MARKER),marker(&m,"C","qa-cortador-pedra")).unwrap();
        assert_eq!(select(&c,&root,&env("C")).is_ok_and(|b|b.mode()=="C"&&b.stonecutter_jar.is_some()&&!b.grindstone_room&&!b.golem_creation&&!b.connectivity_map&&!b.mesh_bitset),enabled);
        assert!(select(&normal,&root,&env("C")).is_err());assert!(select(&perf,&root,&env("C")).is_err());
        assert!(select(&c,&root,&env("T")).is_err());
        let mut off=env("C");off.0.remove(std::ffi::OsStr::new(STC_FLAG));assert!(select(&c,&root,&off).is_err());
        for hash in [&n,&p]{
            write(version,&format!(r#","sha256_perf":"{p}","sha256_stonecutter":"{hash}""#));
            assert!(manifest(&package).is_err());
        }
    }
    write(31,&format!(r#","sha256_qa":"{q}","sha256_stonecutter":"{ch}""#));
    let m=manifest(&package).unwrap();fs::write(root.join(ROOT_MARKER),marker(&m,"T","qa-cortador-pedra")).unwrap();
    assert_eq!(select(&c,&root,&env("T")).is_ok_and(|b|b.mode()=="T"&&b.stonecutter_jar.is_some()),enabled);
    assert!(select(&c,&root,&env("C")).is_err());
    write(38,&format!(r#","sha256_stonecutter":"{ch}""#));assert!(manifest(&package).is_err());
    println!("STONECUTTER_G39_IDENTITY_OK C_39_40_41={} legacy_T={} swapped_refused=6 wrong_mode_refused=4 missing_flag_refused=3 duplicate_refused=6 v38_refused=1",3*usize::from(enabled),usize::from(enabled));
}

#[test]
fn g40_recovery_launch_scope(){
    let tmp=std::env::temp_dir().join(format!("tc-recovery-r-selector-{}",std::process::id()));
    fs::create_dir(&tmp).unwrap();let package=canonical(&tmp).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());
    let n=package.join("normal.exe");let p=package.join("perf.exe");let c=package.join("c.exe");let r=package.join("r.exe");let jar=package.join("local.jar");
    for(path,b)in [(&n,b"normal".as_slice()),(&p,b"performance".as_slice()),(&c,b"cutter".as_slice()),(&r,b"recovery".as_slice()),(&jar,b"synthetic path".as_slice())]{fs::write(path,b).unwrap();}
    let nh=sha256_hex(b"normal");let ph=sha256_hex(b"performance");let ch=sha256_hex(b"cutter");let rh=sha256_hex(b"recovery");let src="d".repeat(40);
    let root=package.join("qa-bussola-recuperacao");let world=root.join("mundos/qa-bussola-recuperacao");
    fs::create_dir_all(&world).unwrap();fs::write(world.join("meta.cfg"),b"fixture").unwrap();fs::write(world.join("mundo.dvxl"),b"fixture").unwrap();
    fs::write(root.join("atualizador.txt"),b"off").unwrap();fs::write(root.join("qa-recovery-root.txt"),b"TECHCRAFT RECOVERY COMPASS QA 1\n").unwrap();
    fs::write(world.join("qa-recovery-world.txt"),b"TECHCRAFT RECOVERY COMPASS QA ROOM 1\n").unwrap();
    let write=|version:u16,rhash:&str|{
        fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{src}","sha256":"{nh}","sha256_perf":"{ph}","sha256_stonecutter":"{ch}","sha256_recovery":"{rhash}"}}"#)).unwrap();
    };
    let env=|mode:&str|{
        Env([(MODE_ENV,OsString::from(mode)),(ROOT_ENV,root.as_os_str().into()),(RECOVERY_FLAG,"1".into()),(RECOVERY_ROOT,root.as_os_str().into()),("TECHCRAFT_UPDATE_URL","off".into()),("TECHCRAFT_JAVA_REF",jar.as_os_str().into())].into_iter().map(|(k,v)|(k.into(),v)).collect())
    };
    let enabled=cfg!(feature="qa-recovery-compass-runtime")&&!ASTRA_ANY&&!cfg!(feature="qa-g38-perf-companion")&&!cfg!(feature="qa-chiseled-bookshelf-runtime")&&!cfg!(feature="qa-stonecutter-runtime");
    for version in [40,41]{
        write(version,&rh);let m=manifest(&package).unwrap();
        fs::write(root.join(ROOT_MARKER),marker(&m,"R","qa-bussola-recuperacao")).unwrap();
        assert_eq!(select(&r,&root,&env("R")).is_ok_and(|b|b.mode()=="R"&&b.recovery_jar.is_some()&&b.stonecutter_jar.is_none()&&!b.grindstone_room&&!b.golem_creation&&!b.connectivity_map&&!b.mesh_bitset),enabled);
        for other in [&n,&p,&c]{assert!(select(other,&root,&env("R")).is_err());}
        for mode in ["T","C","N","M-B"]{assert!(select(&r,&root,&env(mode)).is_err());}
        let mut missing=env("R");missing.0.remove(std::ffi::OsStr::new(RECOVERY_FLAG));assert!(select(&r,&root,&missing).is_err());
        let mut crossed=env("R");crossed.0.insert(STC_FLAG.into(),"1".into());assert!(select(&r,&root,&crossed).is_err());
        for duplicate in [&nh,&ph,&ch]{write(version,duplicate);assert!(manifest(&package).is_err());}
    }
    write(41,&rh);
    let mfpath=package.join("previa-manifesto.json");let base=fs::read_to_string(&mfpath).unwrap();
    let lh=sha256_hex(b"shelf independent");let combined=format!(r#"{},"sha256_shelf":"{lh}"}}"#,base.strip_suffix('}').unwrap());
    fs::write(&mfpath,&combined).unwrap();let m=manifest(&package).unwrap();assert_eq!(m.hash_for_mode("L"),lh);assert_eq!(m.hash_for_mode("R"),rh);
    fs::write(root.join(ROOT_MARKER),marker(&m,"R","qa-bussola-recuperacao")).unwrap();
    assert_eq!(select(&r,&root,&env("R")).is_ok_and(|b|b.recovery_jar.is_some()&&b.shelf_jar.is_none()),enabled);
    let mut cross=env("R");cross.0.insert(SHELF_FLAG.into(),"1".into());assert!(select(&r,&root,&cross).is_err());
    fs::write(&mfpath,combined.replace(&lh,&rh)).unwrap();assert!(manifest(&package).is_err());
    for key in ["sha256_recovery","sha256_k"]{
        fs::write(&mfpath,format!(r#"{},"{key}":"{rh}"}}"#,combined.strip_suffix('}').unwrap())).unwrap();assert!(manifest(&package).is_err());
    }
    println!("G41_R_L_HASH_SEPARATION_OK mode=R cross_flag_refused=1 duplicate_refused=1");
    write(39,&rh);assert!(manifest(&package).is_err());
    write(40,&rh);
    let manifest_path=package.join("previa-manifesto.json");let data=fs::read_to_string(&manifest_path).unwrap();
    fs::write(&manifest_path,data.replace("\",\"sha256_recovery\"","\",\"qa_recovery_compass\":true,\"sha256_recovery\"")).unwrap();assert!(manifest(&package).is_err());
    println!("RECOVERY_R_SELECTOR_OK modern={} swapped_refused=6 cross_mode_refused=8 missing_flag_refused=2 c_cross_refused=2 duplicate_refused=6 old_t_cap_refused=1",2*usize::from(enabled));
}

#[cfg(test)]
#[test]
fn chiseled_bookshelf_g40_l_dedicated_identity(){
    let tmp=std::env::temp_dir().join(format!("tc-g40-shelf-auth-{}",std::process::id()));
    fs::create_dir(&tmp).unwrap();let package=canonical(&tmp).unwrap();
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _c=Clean(package.clone());let exe=package.join("shelf.exe");let normal=package.join("normal.exe");
    fs::write(&exe,b"shelf fixture").unwrap();fs::write(&normal,b"normal").unwrap();
    let sh=sha256_hex(b"shelf fixture");let nh=sha256_hex(b"normal");let ph="b".repeat(64);let ch="c".repeat(64);let kh="d".repeat(64);let src="e".repeat(40);
    let root=package.join("qa-estante-entalhada");let room=root.join("mundos/qa-estante");fs::create_dir_all(&room).unwrap();
    fs::write(root.join("atualizador.txt"),b"off").unwrap();
    fs::write(root.join("qa-estante-root.txt"),b"TECHCRAFT CSQ1 TEST ROOT\n").unwrap();
    fs::write(room.join("qa-estante-world.txt"),b"TECHCRAFT CSQ1 TEST ROOM\n").unwrap();
    fs::write(room.join("meta.cfg"),b"fixture").unwrap();fs::write(room.join("mundo.dvxl"),b"fixture").unwrap();
    let jar=package.join("fixture.jar");fs::write(&jar,b"fixture").unwrap();
    let write=|v:u16,shelf:Option<&str>,extra:&str|{
        let cap=shelf.map_or(String::new(),|h|format!(r#","sha256_shelf":"{h}""#));
        fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{src}","sha256":"{nh}","sha256_perf":"{ph}","sha256_stonecutter":"{ch}"{cap}{extra}}}"#)).unwrap();
    };
    write(39,Some(&sh),"");assert!(manifest(&package).is_err());
    write(40,None,"");assert!(manifest(&package).unwrap().shelf_exe.is_none());
    for h in [&nh,&ph,&ch]{write(40,Some(h),"");assert!(manifest(&package).is_err());}
    write(40,Some(&sh),&format!(r#","sha256_recovery":"{sh}""#));assert!(manifest(&package).is_err());
    write(40,Some(&sh),&format!(r#","sha256_k":"{sh}""#));assert!(manifest(&package).is_err());
    write(40,Some(&sh),&format!(r#","sha256_shelf":"{kh}""#));assert!(manifest(&package).is_err());
    write(40,Some(&sh),r#","qa_shelf_room":true"#);assert!(manifest(&package).is_err());
    let rh=sha256_hex(b"recovery independent");
    write(41,Some(&sh),&format!(r#","sha256_k":"{kh}","sha256_recovery":"{rh}""#));
    let m=manifest(&package).unwrap();assert_eq!(m.hash_for_mode("L"),sh);assert_eq!(m.hash_for_mode("R"),rh);assert_eq!(m.hash_for_mode("N"),nh);assert_eq!(m.hash_for_mode("T"),nh);assert_eq!(m.hash_for_mode("M-B"),ph);assert_eq!(m.hash_for_scope("C",true),ch);
    fs::write(root.join(ROOT_MARKER),marker(&m,"L","qa-estante-entalhada")).unwrap();
    let mut env=Env(HashMap::new());let set=|e:&mut Env,k:&str,v:OsString|{e.0.insert(k.into(),v);};
    set(&mut env,MODE_ENV,"L".into());set(&mut env,ROOT_ENV,root.as_os_str().into());set(&mut env,SHELF_FLAG,"1".into());
    set(&mut env,SHELF_ROOT,root.as_os_str().into());set(&mut env,"TECHCRAFT_UPDATE_URL","off".into());set(&mut env,"TECHCRAFT_JAVA_REF",jar.as_os_str().into());
    let enabled=cfg!(feature="qa-chiseled-bookshelf-runtime")&&!ASTRA_ANY&&!cfg!(feature="qa-stonecutter-runtime")&&!cfg!(feature="qa-g38-perf-companion")&&!cfg!(feature="qa-recovery-compass-runtime");
    assert_eq!(select(&exe,&root,&env).is_ok_and(|b|b.mode()=="L"&&b.shelf_jar.is_some()&&b.stonecutter_jar.is_none()&&!b.golem_creation&&!b.grindstone_room&&!b.mesh_bitset&&!b.connectivity_map),enabled);
    assert!(select(&normal,&root,&env).is_err());
    let mut cross=Env(env.0.clone());set(&mut cross,RECOVERY_FLAG,"1".into());assert!(select(&exe,&root,&cross).is_err());
    println!("G41_R_L_HASH_SEPARATION_OK mode=L cross_flag_refused=1 exact_l=1");
    let mut invalid=Env(env.0.clone());invalid.0.remove(std::ffi::OsStr::new(SHELF_FLAG));assert!(select(&exe,&root,&invalid).is_err());
    let mut invalid=Env(env.0.clone());set(&mut invalid,STC_FLAG,"1".into());assert!(select(&exe,&root,&invalid).is_err());
    fs::create_dir(root.join("mundos/other")).unwrap();assert!(select(&exe,&root,&env).is_err());fs::remove_dir(root.join("mundos/other")).unwrap();
    fs::write(room.join("qa-estante-world.txt"),b"wrong").unwrap();assert!(select(&exe,&root,&env).is_err());
    println!("SHELF_L_IDENTITY_OK enabled={} old39_refused=1 no_manifest_off=1 collisions=5 duplicate_digest_field_refused=1 old_t_cap_refused=1 other_hashes_preserved=4 mixed_c_refused=1 extra_world_refused=1 marker_refused=1",u8::from(enabled));
}

#[cfg(test)]
#[test]
fn g42_promoted_end_catalog_preflight_scope_no_writes(){
    use std::time::{SystemTime,UNIX_EPOCH};
    let root=std::env::temp_dir().join(format!("tc-g42-end-catalog-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _g=Guard(root.clone());
    let exe=root.join("TechCraft.exe");let jar=root.join("java-local.jar");let other=root.join("other.jar");let raw=b"test exe identity";fs::write(&exe,raw).unwrap();fs::write(&jar,b"local catalog fixture").unwrap();fs::write(&other,b"other").unwrap();fs::write(root.join("atualizador.txt"),b"off\n").unwrap();
    let manifest_path=root.join("previa-manifesto.json");let normal=sha256_hex(raw);let manifest=format!(r#"{{"tipo":"previa-geral-41","fonte":"{}","sha256":"{}"}}"#,"a".repeat(40),normal);fs::write(&manifest_path,&manifest).unwrap();
    let mut env=Env(HashMap::new());for (k,v) in [("TECHCRAFT_UPDATE_URL",OsString::from("off")),("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS",OsString::from("1")),("TECHCRAFT_END_NAVIO_EXIGIR",OsString::from("1")),("TECHCRAFT_JAVA_REF",jar.as_os_str().into())]{env.0.insert(k.into(),v);}
    let allowed=ASTRA_BOTH&&cfg!(feature="experimental-end-new-world")&&!cfg!(feature="qa-g38-perf-companion")&&!cfg!(feature="qa-stonecutter-runtime")&&!cfg!(feature="qa-recovery-compass-runtime")&&!cfg!(feature="qa-chiseled-bookshelf-runtime")&&!cfg!(feature="qa-light-hybrid-runtime");
    assert_eq!(promoted_end_catalog_preflight(&exe,&jar,&env).is_ok(),allowed);
    let baseline=env.0.clone();for key in [MODE_ENV,ROOT_ENV,"TECHCRAFT_QA_PHANTOM_TIMING","TECHCRAFT_PERF_HUD_EXATO","TECHCRAFT_NASCENTES_NOVO_MUNDO","TECHCRAFT_NASCENTES_RUNTIME_SESSION"]{env.0=baseline.clone();env.0.insert(key.into(),"1".into());assert!(promoted_end_catalog_preflight(&exe,&jar,&env).is_err());}
    env.0=baseline;assert!(promoted_end_catalog_preflight(&exe,&other,&env).is_err());fs::write(&exe,b"changed").unwrap();assert!(promoted_end_catalog_preflight(&exe,&jar,&env).is_err());fs::write(&exe,raw).unwrap();fs::write(root.join("atualizador.txt"),b"on").unwrap();assert!(promoted_end_catalog_preflight(&exe,&jar,&env).is_err());fs::write(root.join("atualizador.txt"),b"off\n").unwrap();
    assert!(!root.join("mundo-livre").exists()&&!root.join("jogo.log").exists());assert_eq!(fs::read(&exe).unwrap(),raw);assert_eq!(fs::read(&manifest_path).unwrap(),manifest.as_bytes());
    println!("END_N_PROMOTED_PREFLIGHT_SCOPE_OK allowed={} mixed_refused=6 wrong_jar=1 tampered_exe=1 updater=1 root_created=0 log=0",u8::from(allowed));
}

#[cfg(test)]
#[test]
fn geral42_light_hybrid_identity_scope(){
    use std::time::{SystemTime,UNIX_EPOCH};
    let package=std::env::temp_dir().join(format!("tc-H-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&package).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());
    let normal=package.join("TechCraft.exe");fs::write(&normal,b"normal").unwrap();
    let exe=package.join("TechCraft-LightHybrid.exe");fs::write(&exe,b"hybrid").unwrap();
    let jar=package.join("local.jar");fs::write(&jar,b"synthetic no assets").unwrap();
    let normal_sha=sha256_hex(b"normal");let h_sha=sha256_hex(b"hybrid");let jar_sha=sha256_hex(b"synthetic no assets");
    let path=package.join("previa-manifesto.json");
    let full=|v:u16,h:&str,helper:&str,prep:&str|format!(r#"{{"tipo":"previa-geral-{v}","fonte":"{}","sha256":"{normal_sha}","sha256_perf":"{}","sha256_light_hybrid":"{h}","light_hybrid_helper_sha256":"{helper}","light_hybrid_preparador_sha256":"{prep}"}}"#,"b".repeat(40),"c".repeat(64));
    let valid=full(42,&h_sha,&"d".repeat(64),&"e".repeat(64));
    for bad in [full(41,&h_sha,&"d".repeat(64),&"e".repeat(64)),full(42,&normal_sha,&"d".repeat(64),&"e".repeat(64)),
        full(42,&"c".repeat(64),&"d".repeat(64),&"e".repeat(64)),full(42,&h_sha,"bad",&"e".repeat(64)),
        valid.replace("light_hybrid_preparador_sha256","unrelated_preparador_sha256")]{
        fs::write(&path,bad).unwrap();assert!(manifest(&package).is_err());
    }
    fs::write(&path,&valid).unwrap();let m=manifest(&package).unwrap();
    assert_eq!(m.hash_for_mode("H-A"),h_sha);assert_eq!(m.hash_for_mode("H-B"),h_sha);
    assert_eq!(m.hash_for_mode("M-B"),"c".repeat(64));assert_eq!(m.hash_for_mode("N"),normal_sha);
    let pair=package.join(format!("reluz-ab-{}","1".repeat(32)));fs::create_dir(&pair).unwrap();
    let a=pair.join("A");
    #[cfg(feature="qa-light-hybrid-runtime")]
    let relative_save={
        crate::mesh_ab_scene::prepare_fresh(&a).unwrap();
        let (canonical_root,entry)=crate::mesh_ab_scene::checked_root(&a).unwrap();
        entry.save_path.strip_prefix(&canonical_root).unwrap().to_owned()
    };
    #[cfg(not(feature="qa-light-hybrid-runtime"))]
    let relative_save={
        // The feature-off proof never imports the renderer/scene module.
        // A valid digest and root topology are still insufficient.
        let rel=PathBuf::from("mundos/synthetic/mundo.dvxl");
        fs::create_dir_all(a.join("mundos/synthetic")).unwrap();
        fs::write(a.join(&rel),b"synthetic save").unwrap();
        fs::write(a.join("atualizador.txt"),b"off\n").unwrap();
        rel
    };
    fn copy(src:&Path,dst:&Path){fs::create_dir(dst).unwrap();for f in fs::read_dir(src).unwrap(){let f=f.unwrap();let p=dst.join(f.file_name());if f.path().is_dir(){copy(&f.path(),&p)}else{fs::copy(f.path(),p).unwrap();}}}
    let b=pair.join("B");copy(&a,&b);
    let initial=fs::read(a.join(&relative_save)).unwrap();
    let save_sha=sha256_hex(&initial);
    fs::write(pair.join("identidade.txt"),format!("save_inicial_sha256={save_sha}\nexe_sha256={h_sha}\njava_sha256={jar_sha}\n")).unwrap();
    let enabled=cfg!(feature="qa-light-hybrid-runtime")&&ASTRA_BOTH&&!cfg!(feature="qa-g38-perf-companion");
    for (root,mode,sub) in [(&a,"H-A","A"),(&b,"H-B","B")]{
        fs::write(root.join(LIGHT_HYBRID_MARKER),b"TECHCRAFT QA LIGHT HYBRID ROOT 1\n").unwrap();
        let rel=format!("reluz-ab-{}/{sub}","1".repeat(32));
        fs::write(root.join(ROOT_MARKER),marker(&m,mode,&rel)).unwrap();
        let values=[(MODE_ENV,mode.into()),(ROOT_ENV,root.as_os_str().to_os_string()),(LIGHT_HYBRID_ROOT,root.as_os_str().to_os_string()),("TECHCRAFT_JAVA_REF",jar.as_os_str().to_os_string()),("TECHCRAFT_UPDATE_URL","off".into())];
        let mut env=Env(values.into_iter().map(|(k,v)|(k.into(),v)).collect());
        let result=select(&exe,root,&env);
        assert_eq!(result.is_ok(),enabled,"{mode}: {result:?}");
        if let Ok(binding)=result{assert_eq!(binding.mode(),mode);assert!(!binding.mesh_bitset&&!binding.connectivity_map);}
        assert!(select(&normal,root,&env).is_err());
        for key in [MAP_CACHE_FLAG,MESH_BITSET_FLAG,PERF_FLAGS[0],T_LIGHT_FLAGS[0],"TECHCRAFT_SNAPSHOT_ANTIGO","texturas_minecraft","techcraft_qa_light_closure"]{
            env.0.insert(key.into(),"1".into());assert!(select(&exe,root,&env).is_err(),"{key}");env.0.remove(std::ffi::OsStr::new(key));
        }
        let wrong=if mode=="H-A"{"H-B"}else{"H-A"};
        env.0.insert(MODE_ENV.into(),wrong.into());assert!(select(&exe,root,&env).is_err());env.0.insert(MODE_ENV.into(),mode.into());
        fs::write(root.join(LIGHT_HYBRID_REPORT),b"used").unwrap();assert!(select(&exe,root,&env).is_err());fs::remove_file(root.join(LIGHT_HYBRID_REPORT)).unwrap();
        fs::write(root.join(LIGHT_HYBRID_MARKER),b"wrong").unwrap();assert!(select(&exe,root,&env).is_err());fs::write(root.join(LIGHT_HYBRID_MARKER),b"TECHCRAFT QA LIGHT HYBRID ROOT 1\n").unwrap();
        fs::write(&jar,b"changed").unwrap();assert!(select(&exe,root,&env).is_err());fs::write(&jar,b"synthetic no assets").unwrap();
        assert_eq!(fs::read(root.join(&relative_save)).unwrap(),initial);
    }
    if enabled{assert!(select(&exe,&package,&Env(HashMap::new())).is_err());}
    println!("G42_LIGHT_HYBRID_IDENTITY_OK runtime={} roots=2 manifest_refused=5 mixed_refused=14 wrong_mode=2 reused=2 marker=2 jar=2 writes=0",u8::from(enabled));
}

#[cfg(test)]
#[test]
fn g42_six_executable_manifest_distinct_profiles(){
    use std::time::{SystemTime,UNIX_EPOCH};let root=std::env::temp_dir().join(format!("tc-g42-six-identities-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _g=Guard(root.clone());
    let n="1".repeat(64);let k="2".repeat(64);let c="3".repeat(64);let r="4".repeat(64);let l="5".repeat(64);let h="6".repeat(64);let helper="7".repeat(64);let prep="8".repeat(64);let source="a".repeat(40);
    let content=|version:u16,light:&str|format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{source}","sha256":"{n}","sha256_perf":"{k}","sha256_stonecutter":"{c}","sha256_recovery":"{r}","sha256_shelf":"{l}","sha256_light_hybrid":"{light}","light_hybrid_helper_sha256":"{helper}","light_hybrid_preparador_sha256":"{prep}"}}"#);
    let path=root.join("previa-manifesto.json");fs::write(&path,content(42,&h)).unwrap();let m=manifest(&root).unwrap();
    for (mode,hash) in [("N",&n),("T",&n),("S",&k),("M-A",&k),("M-B",&k),("R",&r),("L",&l),("H-A",&h),("H-B",&h)]{assert_eq!(m.hash_for_mode(mode),hash);}
    assert_eq!(m.hash_for_scope("C",true),&c);
    for other in [&n,&k,&c,&r,&l]{fs::write(&path,content(42,other)).unwrap();assert!(manifest(&root).is_err());}
    fs::write(&path,content(41,&h)).unwrap();assert!(manifest(&root).is_err());
    println!("G42_SIX_MANIFEST_OK identities=6 mode_hashes=10 h_collisions_refused=5 old41_h_refused=1");
}

#[cfg(test)]
#[test]
fn g43_seven_manifest_composter_scope(){
    use std::time::{SystemTime,UNIX_EPOCH};
    let package=std::env::temp_dir().join(format!("tc-g43-seven-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&package).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _g=Guard(package.clone());
    let root=package.join("qa-compoteira");
    let (slug,root_name,room_name,root_bytes,room_bytes,fake)=if cfg!(feature="qa-composter-hopper-runtime"){("qa-compoteira-funis","qa-compoteira-funis-root.txt","qa-compoteira-funis-world.txt",b"TECHCRAFT CPS3 QA ROOT\n".as_slice(),b"TECHCRAFT CPS3 QA ROOM\n".as_slice(),b"CPS3 fake".as_slice())}else{("qa-compoteira-tempo","qa-compoteira-tempo-root.txt","qa-compoteira-tempo-world.txt",b"TECHCRAFT CPS2 QA ROOT\n".as_slice(),b"TECHCRAFT CPS2 QA ROOM\n".as_slice(),b"CPS2 fake".as_slice())};let world=root.join("mundos").join(slug);fs::create_dir_all(&world).unwrap();
    let pexe=package.join("p.exe");let normal=package.join("n.exe");fs::write(&pexe,b"dedicated P fake executable").unwrap();fs::write(&normal,b"N fake executable").unwrap();
    let p=sha256_hex(&fs::read(&pexe).unwrap());let n=sha256_hex(&fs::read(&normal).unwrap());let k="2".repeat(64);let c="3".repeat(64);let r="4".repeat(64);let l="5".repeat(64);let h="6".repeat(64);let helper="7".repeat(64);let prep="8".repeat(64);let source="a".repeat(40);
    let content=|version:u16,composter:&str|format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{source}","sha256":"{n}","sha256_perf":"{k}","sha256_stonecutter":"{c}","sha256_recovery":"{r}","sha256_shelf":"{l}","sha256_light_hybrid":"{h}","light_hybrid_helper_sha256":"{helper}","light_hybrid_preparador_sha256":"{prep}","sha256_composter":"{composter}"}}"#);
    let mf=package.join("previa-manifesto.json");fs::write(&mf,content(43,&p)).unwrap();let m=manifest(&package).unwrap();
    for (mode,hash) in [("N",&n),("T",&n),("S",&k),("M-B",&k),("R",&r),("L",&l),("H-A",&h),("H-B",&h),("P",&p)]{assert_eq!(m.hash_for_mode(mode),hash);}assert_eq!(m.hash_for_scope("C",true),c);
    for other in [&n,&k,&c,&r,&l,&h]{fs::write(&mf,content(43,other)).unwrap();assert!(manifest(&package).is_err());}
    fs::write(&mf,content(42,&p)).unwrap();assert!(manifest(&package).is_err());fs::write(&mf,content(44,&p)).unwrap();assert!(manifest(&package).is_err());fs::write(&mf,content(43,&p)).unwrap();
    fs::write(root.join(ROOT_MARKER),marker(&m,"P","qa-compoteira")).unwrap();fs::write(root.join("atualizador.txt"),b"off").unwrap();
    fs::write(root.join(root_name),root_bytes).unwrap();fs::write(world.join(room_name),room_bytes).unwrap();fs::write(world.join("meta.cfg"),b"meta").unwrap();fs::write(world.join("mundo.dvxl"),fake).unwrap();
    let jar=package.join("local.jar");fs::write(&jar,b"synthetic no assets").unwrap();
    let values=[(MODE_ENV,"P".into()),(ROOT_ENV,root.as_os_str().to_os_string()),(COMPOSTER_ROOT,root.as_os_str().to_os_string()),(COMPOSTER_FLAG,"1".into()),("TECHCRAFT_JAVA_REF",jar.as_os_str().to_os_string()),("TECHCRAFT_UPDATE_URL","off".into())];
    let mut env=Env(values.into_iter().map(|(k,v)|(k.into(),v)).collect());
    let allowed=cfg!(feature="qa-composter-runtime")&&!cfg!(feature="qa-composter-dual-runtime")&&!ASTRA_ANY&&!cfg!(feature="qa-g38-perf-companion")&&!cfg!(feature="qa-stonecutter-runtime")&&!cfg!(feature="qa-recovery-compass-runtime")&&!cfg!(feature="qa-chiseled-bookshelf-runtime")&&!cfg!(feature="qa-light-hybrid-runtime");
    let binding=select(&pexe,&root,&env);assert_eq!(binding.is_ok(),allowed,"P binding {binding:?}");
    if let Ok(b)=binding{assert_eq!(b.mode(),"P");assert!(b.composter_jar.is_some());assert!(b.shelf_jar.is_none());}
    assert!(select(&normal,&root,&env).is_err());for key in [SHELF_FLAG,RECOVERY_FLAG,STC_FLAG,MAP_CACHE_FLAG,LIGHT_HYBRID_ROOT,PERF_FLAGS[0]]{env.0.insert(key.into(),"1".into());assert!(select(&pexe,&root,&env).is_err());env.0.remove(std::ffi::OsStr::new(key));}
    env.0.remove(std::ffi::OsStr::new(COMPOSTER_FLAG));assert!(select(&pexe,&root,&env).is_err());env.0.insert(COMPOSTER_FLAG.into(),"1".into());
    fs::write(root.join(root_name),b"wrong").unwrap();assert!(select(&pexe,&root,&env).is_err());fs::write(root.join(root_name),root_bytes).unwrap();
    fs::create_dir(root.join("mundos/extra")).unwrap();assert!(select(&pexe,&root,&env).is_err());
    assert_eq!(fs::read(world.join("mundo.dvxl")).unwrap(),fake);
    println!("G43_SEVEN_MANIFEST_OK identities=7 modes=10 collision_refused=6 version_refused=2 mixed_refused=6 exclusive_P={} bytes_unchanged=1",u8::from(allowed));
}

#[cfg(test)]
#[test]
fn g43_composter_dual_explicit_capability_scope(){
    let tmp=std::env::temp_dir().join(format!("tc-g43-composter-dual-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&tmp).unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());let package=canonical(&tmp).unwrap();let root=package.join("qa-compoteira");fs::create_dir_all(root.join("mundos")).unwrap();
    let normal=package.join("n.exe");let p=package.join("p.exe");fs::write(&normal,b"test normal").unwrap();fs::write(&p,b"test dual P").unwrap();
    let n=sha256_hex(b"test normal");let h=sha256_hex(b"test dual P");let source="b".repeat(40);
    let write=|extra:&str|fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-43","fonte":"{source}","sha256":"{n}","sha256_composter":"{h}"{extra}}}"#)).unwrap();
    for bad in [",\"qa_composter_dual\":false",",\"qa_composter_dual\":\"true\"",",\"qa_composter_dual\":true,\"qa_composter_dual\":true"]{write(bad);assert!(manifest(&package).is_err());}
    write(",\"qa_composter_dual\":true");let m=manifest(&package).unwrap();assert!(m.composter_dual);
    fs::write(root.join(ROOT_MARKER),marker(&m,"P","qa-compoteira")).unwrap();fs::write(root.join("atualizador.txt"),b"off").unwrap();
    for (slug,rm,wm,rootbytes,worldbytes) in [("qa-compoteira-tempo","qa-compoteira-tempo-root.txt","qa-compoteira-tempo-world.txt",b"TECHCRAFT CPS2 QA ROOT\n".as_slice(),b"TECHCRAFT CPS2 QA ROOM\n".as_slice()),("qa-compoteira-funis","qa-compoteira-funis-root.txt","qa-compoteira-funis-world.txt",b"TECHCRAFT CPS3 QA ROOT\n".as_slice(),b"TECHCRAFT CPS3 QA ROOM\n".as_slice())]{
        let dir=root.join("mundos").join(slug);fs::create_dir(&dir).unwrap();fs::write(root.join(rm),rootbytes).unwrap();fs::write(dir.join(wm),worldbytes).unwrap();fs::write(dir.join("meta.cfg"),b"fixture").unwrap();fs::write(dir.join("mundo.dvxl"),slug).unwrap();
    }
    let jar=package.join("local.jar");fs::write(&jar,b"fixture only").unwrap();
    let values=[(MODE_ENV,"P".into()),(ROOT_ENV,root.as_os_str().to_os_string()),(COMPOSTER_ROOT,root.as_os_str().to_os_string()),(COMPOSTER_FLAG,"1".into()),("TECHCRAFT_JAVA_REF",jar.as_os_str().to_os_string()),("TECHCRAFT_UPDATE_URL","off".into())];
    let env=Env(values.into_iter().map(|(k,v)|(k.into(),v)).collect());
    let permitted=cfg!(feature="qa-composter-dual-runtime")&&!ASTRA_ANY&&!cfg!(feature="qa-g38-perf-companion")&&!cfg!(feature="qa-stonecutter-runtime")&&!cfg!(feature="qa-recovery-compass-runtime")&&!cfg!(feature="qa-chiseled-bookshelf-runtime")&&!cfg!(feature="qa-light-hybrid-runtime");
    let b=select(&p,&root,&env);assert_eq!(b.is_ok(),permitted);if let Ok(b)=b{assert!(b.composter_dual);}
    assert!(select(&normal,&root,&env).is_err());write("");assert!(select(&p,&root,&env).is_err());write(",\"qa_composter_dual\":true");
    let x=root.join("qa-compoteira-tempo-root.txt");fs::write(&x,b"wrong").unwrap();assert!(select(&p,&root,&env).is_err());fs::write(&x,b"TECHCRAFT CPS2 QA ROOT\n").unwrap();
    fs::create_dir(root.join("mundos/other")).unwrap();assert!(select(&p,&root,&env).is_err());fs::remove_dir(root.join("mundos/other")).unwrap();
    let cps3=root.join("mundos/qa-compoteira-funis");let moved=root.join("cps3-outside");fs::rename(&cps3,&moved).unwrap();assert!(select(&p,&root,&env).is_err());fs::rename(&moved,&cps3).unwrap();
    assert_eq!(fs::read(cps3.join("mundo.dvxl")).unwrap(),b"qa-compoteira-funis");assert_eq!(fs::read(root.join("mundos/qa-compoteira-tempo/mundo.dvxl")).unwrap(),b"qa-compoteira-tempo");
    println!("COMPOSTER_DUAL_CAPABILITY_OK explicit={} invalid_bool=3 missing_flag_refused=1 missing_marker_refused=1 extra_world_refused=1 missing_world_refused=1 native_unchanged=2",u8::from(permitted));
}

#[cfg(test)]
#[test]
fn g44_composter_dual_manifest_identity_all_profiles(){
    let tmp=std::env::temp_dir().join(format!("tc-g44-manifest-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&tmp).unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());let package=canonical(&tmp).unwrap();let root=package.join("qa-compoteira");fs::create_dir_all(root.join("mundos")).unwrap();
    let normal=package.join("n.exe");let p=package.join("p.exe");fs::write(&normal,b"g44 normal").unwrap();fs::write(&p,b"g44 P dual").unwrap();
    let n=sha256_hex(b"g44 normal");let pd=sha256_hex(b"g44 P dual");let k="2".repeat(64);let c="3".repeat(64);let r="4".repeat(64);let l="5".repeat(64);let h="6".repeat(64);let helper="7".repeat(64);let prep="8".repeat(64);let source="a".repeat(40);
    let write=|version:u16,dual:&str|fs::write(package.join("previa-manifesto.json"),format!(r#"{{"tipo":"previa-geral-{version}","fonte":"{source}","sha256":"{n}","sha256_perf":"{k}","sha256_stonecutter":"{c}","sha256_recovery":"{r}","sha256_shelf":"{l}","sha256_light_hybrid":"{h}","light_hybrid_helper_sha256":"{helper}","light_hybrid_preparador_sha256":"{prep}","sha256_composter":"{pd}"{dual}}}"#)).unwrap();
    write(44,"");assert!(manifest(&package).is_err());write(45,",\"qa_composter_dual\":true");assert!(manifest(&package).is_err());
    write(45,",\"qa_composter_dual\":true,\"qa_bat_native\":true");assert!(manifest(&package).is_err());
    write(45,",\"qa_composter_dual\":true,\"qa_bat_native\":true,\"qa_endermite_native\":true");let g45=manifest(&package).unwrap();
    assert!(g45.bat_room&&g45.endermite_room&&g45.composter_dual);
    for (mode,hash) in [("N",&n),("T",&n),("S",&k),("M-B",&k),("R",&r),("L",&l),("H-A",&h),("H-B",&h),("P",&pd)]{assert_eq!(g45.hash_for_mode(mode),hash);}
    write(46,",\"qa_composter_dual\":true,\"qa_bat_native\":true,\"qa_endermite_native\":true");assert!(manifest(&package).is_err());
    println!("G45_FAUNA_MANIFEST_OK identities=7 both_explicit=1 missing_refused=1 future_refused=1");
    write(44,",\"qa_composter_dual\":true");let m=manifest(&package).unwrap();assert!(m.composter_dual);
    for (mode,hash) in [("N",&n),("T",&n),("S",&k),("M-B",&k),("R",&r),("L",&l),("H-A",&h),("H-B",&h),("P",&pd)]{assert_eq!(m.hash_for_mode(mode),hash);}assert_eq!(m.hash_for_scope("C",true),c);
    fs::write(root.join(ROOT_MARKER),marker(&m,"P","qa-compoteira")).unwrap();fs::write(root.join("atualizador.txt"),b"off").unwrap();
    for (slug,rm,wm,rb,wb) in [("qa-compoteira-tempo","qa-compoteira-tempo-root.txt","qa-compoteira-tempo-world.txt",b"TECHCRAFT CPS2 QA ROOT\n".as_slice(),b"TECHCRAFT CPS2 QA ROOM\n".as_slice()),("qa-compoteira-funis","qa-compoteira-funis-root.txt","qa-compoteira-funis-world.txt",b"TECHCRAFT CPS3 QA ROOT\n".as_slice(),b"TECHCRAFT CPS3 QA ROOM\n".as_slice())]{
        let dir=root.join("mundos").join(slug);fs::create_dir(&dir).unwrap();fs::write(root.join(rm),rb).unwrap();fs::write(dir.join(wm),wb).unwrap();fs::write(dir.join("meta.cfg"),b"fixture").unwrap();fs::write(dir.join("mundo.dvxl"),slug).unwrap();
    }
    let jar=package.join("local.jar");fs::write(&jar,b"fixture no assets").unwrap();
    let values=[(MODE_ENV,"P".into()),(ROOT_ENV,root.as_os_str().to_os_string()),(COMPOSTER_ROOT,root.as_os_str().to_os_string()),(COMPOSTER_FLAG,"1".into()),("TECHCRAFT_JAVA_REF",jar.as_os_str().to_os_string()),("TECHCRAFT_UPDATE_URL","off".into())];
    let env=Env(values.into_iter().map(|(k,v)|(k.into(),v)).collect());
    let allowed=cfg!(feature="qa-composter-dual-runtime")&&!ASTRA_ANY&&!cfg!(feature="qa-g38-perf-companion")&&!cfg!(feature="qa-stonecutter-runtime")&&!cfg!(feature="qa-recovery-compass-runtime")&&!cfg!(feature="qa-chiseled-bookshelf-runtime")&&!cfg!(feature="qa-light-hybrid-runtime");
    assert_eq!(select(&p,&root,&env).is_ok(),allowed);assert!(select(&normal,&root,&env).is_err());
    println!("G44_COMPOSTER_DUAL_MANIFEST_OK identities=7 modes=10 dual_scope={} missing_capability_refused=1 future_refused=1",u8::from(allowed));
}

#[cfg(test)]
#[test]
fn g46_focus_manifest_excludes_approved_profiles_and_worlds(){
    let tmp=std::env::temp_dir().join(format!("tc-g46-focus-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&tmp).unwrap();
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());
    let package=canonical(&tmp).unwrap();
    let file=package.join("previa-manifesto.json");
    let core=format!("{{\"tipo\":\"previa-geral-46\",\"fonte\":\"{}\",\"sha256\":\"{}\",\"sha256_recovery\":\"{}\",\"qa_focus_only\":true,\"qa_bat_native\":true,\"qa_endermite_native\":true,\"qa_focus_llama\":false,\"atualizador\":\"off\",\"mundos\":3}}","1".repeat(40),"a".repeat(64),"b".repeat(64));
    fs::write(&file,&core).unwrap();let m=manifest(&package).unwrap();
    assert_eq!(m.version,46);assert!(m.bat_room&&m.endermite_room&&!m.focus_llama);
    assert!(m.composter_exe.is_none()&&m.shelf_exe.is_none()&&m.stonecutter_exe.is_none()&&m.perf_exe.is_none());
    for bad in [
        core.replace("\"qa_focus_only\":true","\"qa_focus_only\":false"),
        core.replace("\"qa_bat_native\":true","\"qa_bat_native\":false"),
        core.replace("\"mundos\":3","\"mundos\":17"),
        core.replace("\"mundos\":3","\"mundos\":3,\"sha256_composter\":\"cccc\""),
        core.replace("\"mundos\":3","\"mundos\":3,\"qa_focus_only\":true"),
        core.replace("previa-geral-46","previa-geral-45"),
    ]{fs::write(&file,bad).unwrap();assert!(manifest(&package).is_err());}
    fs::write(&file,core.replace("\"qa_focus_llama\":false","\"qa_focus_llama\":true").replace("\"mundos\":3","\"mundos\":4")).unwrap();
    assert!(manifest(&package).unwrap().focus_llama);
    fs::write(&file,&core).unwrap();
    let root=package.join("qa-end-nativo");fs::create_dir_all(root.join("mundos")).unwrap();
    for name in ["qa-morcego-nativo","qa-endermite-nativo"]{
        let d=root.join("mundos").join(name);fs::create_dir(&d).unwrap();
        fs::write(d.join("meta.cfg"),b"fixture").unwrap();fs::write(d.join("mundo.dvxl"),b"fixture").unwrap();
    }
    assert!(focused_t_scope(&root,false).is_ok());
    fs::create_dir(root.join("mundos/qa-compoteira-tempo")).unwrap();assert!(focused_t_scope(&root,false).is_err());fs::remove_dir(root.join("mundos/qa-compoteira-tempo")).unwrap();
    fs::write(root.join("qa-astra-root.txt"),b"old").unwrap();assert!(focused_t_scope(&root,false).is_err());fs::remove_file(root.join("qa-astra-root.txt")).unwrap();
    fs::write(root.join("qa-llama-lead-root.txt"),b"old").unwrap();assert!(focused_t_scope(&root,false).is_err());fs::remove_file(root.join("qa-llama-lead-root.txt")).unwrap();
    assert!(focused_t_scope(&root,false).is_ok());
    println!("G46_FOCUS_MANIFEST_OK identities=2 new_rooms_only=1 approved_profiles_refused=1 invalid_manifests=6 extra_world_refused=1 old_markers_refused=2 optional_llama=1");
}

#[cfg(all(test,feature="qa-end-java-runtime",feature="qa-camaras",feature="qa-cidade-ancestral"))]
#[test]
fn g47_end_java_only_signed_focus_scope(){
    let tmp=std::env::temp_dir().join(format!("tc-g47-end-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&tmp).unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _clean=Clean(tmp.clone());
    let package=canonical(&tmp).unwrap();let exe=package.join("TechCraft.exe");fs::write(&exe,b"fixture executable").unwrap();
    let digest=sha256_hex(b"fixture executable");
    let version=END_JAVA_PREVIEW_VERSION;
    let extra=if version==50{",\"qa_end_small_islands\":true,\"qa_end_chorus\":true,\"qa_end_panorama\":true,\"qa_end_local_sky\":true"}else if version==49{",\"qa_end_small_islands\":true,\"qa_end_chorus\":true"}else if version==48{",\"qa_end_small_islands\":true"}else{""};
    let core=format!("{{\"tipo\":\"previa-geral-{version}\",\"fonte\":\"{}\",\"sha256\":\"{digest}\",\"qa_focus_only\":true,\"qa_end_java\":true,\"atualizador\":\"off\",\"mundos\":1{extra}}}","1".repeat(40));
    let manifest_path=package.join("previa-manifesto.json");fs::write(&manifest_path,&core).unwrap();
    let m=manifest(&package).unwrap();assert_eq!(m.version,version);assert!(!m.bat_room&&!m.endermite_room&&!m.focus_llama&&m.recovery_exe.is_none());
    for bad in [
        core.replace("\"qa_end_java\":true","\"qa_end_java\":false"),
        core.replace("\"mundos\":1","\"mundos\":4"),
        core.replace("\"mundos\":1","\"mundos\":1,\"qa_bat_native\":true"),
        core.replace("\"mundos\":1","\"mundos\":1,\"qa_end_java\":true"),
        core.replace(&format!("previa-geral-{version}"),"previa-geral-46")
    ]{fs::write(&manifest_path,bad).unwrap();assert!(manifest(&package).is_err());}
    fs::write(&manifest_path,&core).unwrap();
    let root=package.join("qa-end-procedural");let room=root.join("mundos/qa-end-java");fs::create_dir_all(&room).unwrap();
    fs::write(root.join("atualizador.txt"),b"off").unwrap();fs::write(root.join(ROOT_MARKER),marker(&m,"E","qa-end-procedural")).unwrap();
    fs::write(root.join("qa-end-java-root.txt"),END_JAVA_ROOT_MARKER).unwrap();
    fs::write(room.join("qa-end-java-world.txt"),END_JAVA_ROOM_MARKER).unwrap();
    fs::write(room.join("meta.cfg"),b"fixture").unwrap();
    let jar=package.join("synthetic.jar");fs::write(&jar,b"fixture only").unwrap();
    let make=||Env([
        (MODE_ENV.into(),"E".into()),(ROOT_ENV.into(),root.clone().into_os_string()),
        (JAVA_END_FLAG.into(),"1".into()),(JAVA_END_ROOT.into(),root.clone().into_os_string()),
        ("TECHCRAFT_JAVA_REF".into(),jar.clone().into_os_string()),("TECHCRAFT_UPDATE_URL".into(),"off".into())
    ].into_iter().collect());
    let b=select(&exe,&root,&make()).unwrap();assert_eq!(b.mode(),"E");assert_eq!(b.java_end_jar.as_deref(),Some(jar.as_path()));
    let ordinary=select(&exe,&package,&Env(HashMap::new())).unwrap();assert!(ordinary.java_end_jar.is_none());
    let mut bad=make();bad.0.remove(&OsString::from(MODE_ENV));bad.0.remove(&OsString::from(ROOT_ENV));assert!(select(&exe,&package,&bad).is_err());
    let mut bad=make();bad.0.insert("TECHCRAFT_QA_BAT_ROOT".into(),root.clone().into_os_string());assert!(select(&exe,&root,&bad).is_err());
    fs::create_dir(root.join("mundos/qa-morcego-nativo")).unwrap();assert!(select(&exe,&root,&make()).is_err());fs::remove_dir(root.join("mundos/qa-morcego-nativo")).unwrap();
    fs::write(room.join("mundo.dvxl"),b"DVXL ordinary fixture").unwrap();assert!(select(&exe,&root,&make()).is_err());
    fs::remove_file(room.join("mundo.dvxl")).unwrap();assert!(select(&exe,&root,&make()).is_ok());
    let mut header=END_JAVA_SAVE_MAGIC.to_vec();header.extend([1,0,0,0]);header.extend(43u64.to_le_bytes());
    fs::write(room.join("mundo.dvxl"),&header).unwrap();assert!(select(&exe,&root,&make()).is_err());
    header[8..16].copy_from_slice(&42u64.to_le_bytes());fs::write(room.join("mundo.dvxl"),&header).unwrap();
    assert!(select(&exe,&root,&make()).is_ok()); // full CRC/source check happens in archive open
    let old_magic=if version==47{b"EJW3"}else if version==48{b"EJW2"}else{b"EJW3"};header[..4].copy_from_slice(old_magic);
    fs::write(room.join("mundo.dvxl"),&header).unwrap();assert!(select(&exe,&root,&make()).is_err());
    fs::remove_file(room.join("mundo.dvxl")).unwrap();
    if version==48{
        let old_manifest=core.replace(",\"qa_end_small_islands\":true","").replace("previa-geral-48","previa-geral-47");
        fs::write(&manifest_path,old_manifest).unwrap();assert!(manifest(&package).is_ok());assert!(select(&exe,&root,&make()).is_err());fs::write(&manifest_path,&core).unwrap();
        let missing=core.replace(",\"qa_end_small_islands\":true","");fs::write(&manifest_path,missing).unwrap();assert!(manifest(&package).is_err());fs::write(&manifest_path,&core).unwrap();
    }
    if version==49{
        let old=core.replace(",\"qa_end_chorus\":true","").replace("previa-geral-49","previa-geral-48");
        fs::write(&manifest_path,old).unwrap();assert!(manifest(&package).is_ok());assert!(select(&exe,&root,&make()).is_err());
        fs::write(&manifest_path,&core).unwrap();
        let missing=core.replace(",\"qa_end_chorus\":true","");fs::write(&manifest_path,missing).unwrap();assert!(manifest(&package).is_err());fs::write(&manifest_path,&core).unwrap();
    }
    if version==50{
        let old=core.replace(",\"qa_end_panorama\":true","").replace(",\"qa_end_local_sky\":true","").replace("previa-geral-50","previa-geral-49");
        fs::write(&manifest_path,old).unwrap();assert!(manifest(&package).is_ok());assert!(select(&exe,&root,&make()).is_err());
        for field in ["qa_end_panorama","qa_end_local_sky"]{
            let missing=core.replace(&format!(",\"{field}\":true"),"");
            fs::write(&manifest_path,missing).unwrap();assert!(manifest(&package).is_err());
        }
        fs::write(&manifest_path,&core).unwrap();
    }
    assert!(select(&exe,&package,&make()).is_err());
    println!("END_JAVA_FOCUSED_SCOPE_OK version={version} identities=1 rooms=1 fresh_or_signed_archive=1 approved_room_refused=1 legacy_save_refused=1 wrong_seed_refused=1 mixed_flags_refused=1 normal_off=1 invalid_manifests=5");
}

#[cfg(feature="qa-cartography-graphics-capability")]
pub mod map_graphics;

#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly",feature="qa-cartography-app-transaction",feature="qa-cartography-app-craft",feature="qa-cartography-app-exploration",feature="qa-cartography-app-live",feature="qa-cartography-app-live-craft"))]
pub mod map_runtime;

#[cfg(feature="qa-cartography-table-native-app")] pub mod cartography_table_native;
