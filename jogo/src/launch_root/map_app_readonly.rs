//! MGA distinct read-only App authority. Intentional import of exactly the
//! previously proven MGR envelope, not authority in its original root.
use super::super::*;
use super::RegistryPermit;
use crate::{cartography_core::MapStore,cartography_item_carrier::MapItemIds,item::ItemRegistry,
    save::{self,cartography_native_qa as carrier}};
pub const ARG:&str="--techcraft-map-app-readonly";
const MODE:&str="MGA";
const LEAF:&str="qa-map-app-readonly";
const FLAG:&str="TECHCRAFT_QA_MAP_APP_READONLY";
const MANIFEST:&str="map-app-readonly-manifest.txt";
const ROOT_MARK:&str="qa-map-app-readonly-root.txt";
const ROOM_MARK:&str="qa-map-app-readonly-room.txt";
const ROOM_BYTES:&[u8]=b"TECHCRAFT MAP APP READONLY ROOM 1\nseed=815426\nexact MGR import\n";
pub(crate) const IMPORT_SHA:&str="89e4f81f81943b9bda35d3b305241445b73e7a98385f752cd1f8721daed9ac27";
const MAX_SAVE:u64=64*1024*1024;
#[derive(Clone,Debug,PartialEq,Eq)]
struct Identity{exe:PathBuf,root:PathBuf,save:PathBuf,source:String,exe_sha:String}
pub struct Capability{identity:Identity,observed_sha:String}
pub(crate) struct NativeLoaded{pub(crate) game:save::SaveGame,pub(crate) maps:MapStore,pub(crate) registry:ItemRegistry,pub(crate) ids:MapItemIds}
fn exact_children(path:&Path,names:&[&str])->Result<(),Error>{
    let mut entries=fs::read_dir(path).map_err(|_|Error::Tree)?.map(|e|e.map(|v|v.file_name())).collect::<Result<Vec<_>,_>>().map_err(|_|Error::Tree)?;
    entries.sort();let mut expected=names.iter().map(|n|OsString::from(*n)).collect::<Vec<_>>();expected.sort();
    if entries!=expected{return Err(Error::Tree);}Ok(())
}
fn identity(exe:&Path,cwd:&Path,env:&Env)->Result<Identity,Error>{
    if !env.value(MODE_ENV,MODE)||!env.value(FLAG,"1")||!env.value("TECHCRAFT_UPDATE_URL","off")
        ||!["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT"].iter().all(|n|env.value(n,"off"))
        ||env.qa_keys().any(|k|k!=FLAG)||PERF_FLAGS.iter().any(|f|env.present(f))
        ||["TECHCRAFT_JAVA_REF","TECHCRAFT_NASCENTES_NOVO_MUNDO","TECHCRAFT_NASCENTES_RUNTIME_SESSION","TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","TECHCRAFT_END_NAVIO_EXIGIR","TECHCRAFT_MEDIR_SNAPSHOT","TECHCRAFT_SNAPSHOT_ANTIGO","TECHCRAFT_MALHA_LUZ_ANTIGA"].iter().any(|n|env.present(n)){return Err(Error::Flags);}
    let root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or(Error::Root)?;
    if root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err(Error::Root);}
    real(exe,false)?;real(cwd,true)?;real(&root,true)?;real(root.parent().ok_or(Error::Root)?,true)?;
    let exe=canonical(exe)?;let root=canonical(&root)?;let package=exe.parent().ok_or(Error::Root)?;
    if root!=package.join(LEAF)||canonical(cwd)?!=root{return Err(Error::Root);}
    let worlds=root.join("mundos");let room=worlds.join(LEAF);let save=room.join("mundo.dvxl");
    real(&worlds,true)?;real(&room,true)?;real(&save,false)?;
    exact_children(&root,&[ROOT_MARK,"mundos"])?;exact_children(&worlds,&[LEAF])?;exact_children(&room,&[ROOM_MARK,"mundo.dvxl"])?;
    if canonical(&save)?!=save||read(&room.join(ROOM_MARK),256)?!=ROOM_BYTES{return Err(Error::Marker);}
    let manifest=read(&package.join(MANIFEST),1024)?;let string=std::str::from_utf8(&manifest).map_err(|_|Error::Manifest)?;
    let lines=string.split_terminator('\n').collect::<Vec<_>>();
    if lines.len()!=6||lines[0]!="TECHCRAFT MAP APP READONLY MANIFEST 1"||lines[3]!=format!("import_sha256={IMPORT_SHA}")||lines[4]!="seed=815426"||lines[5]!="updater=off"{return Err(Error::Manifest);}
    let value=|i:usize,k:&str,n|lines[i].strip_prefix(k).filter(|v|hex(v,n)&&v.bytes().all(|b|!b.is_ascii_uppercase())).map(str::to_owned).ok_or(Error::Manifest);
    let source=value(1,"source=",40)?;let exe_sha=value(2,"exe_sha256=",64)?;
    let expected=format!("TECHCRAFT MAP APP READONLY MANIFEST 1\nsource={source}\nexe_sha256={exe_sha}\nimport_sha256={IMPORT_SHA}\nseed=815426\nupdater=off\n");
    if manifest!=expected.as_bytes()||sha256_hex(&read(&exe,MAX_HASH_FILE)?)!=exe_sha{return Err(Error::Manifest);}
    if read(&package.join("atualizador.txt"),64)?!=b"off\n"{return Err(Error::Updater);}
    let marker=format!("TECHCRAFT MAP APP READONLY ROOT 1\nmode=MGA\nsource={source}\nexe_sha256={exe_sha}\nimport_sha256={IMPORT_SHA}\nseed=815426\nrelative={LEAF}\n");
    if read(&root.join(ROOT_MARK),1024)?!=marker.as_bytes(){return Err(Error::Marker);}
    Ok(Identity{exe,root,save,source,exe_sha})
}
fn decode(bytes:&[u8])->Result<NativeLoaded,Error>{
    if sha256_hex(bytes)!=IMPORT_SHA||!bytes.starts_with(b"MCQ2"){return Err(Error::Marker);}
    if ItemRegistry::new().ids().any(|id|matches!(id.0,65000..=65002)){return Err(Error::Marker);}
    // Only called after validated static/dynamic scope; old MGR carrier is
    // an intentional fixed byte import, never its original root authority.
    let permit=RegistryPermit{_private:()};let(registry,ids)=ItemRegistry::cartography_runtime_registry(&permit);
    let loaded=carrier::graphics_open(bytes,&registry,ids,&permit).map_err(|_|Error::Marker)?;
    if !loaded.live_drops.is_empty()||loaded.game.base_seed!=815426{return Err(Error::Marker);}
    Ok(NativeLoaded{game:loaded.game,maps:loaded.maps,registry,ids})
}
pub fn validate_process()->Result<Capability,Error>{
    let identity=identity(&std::env::current_exe().map_err(|_|Error::Path)?,&std::env::current_dir().map_err(|_|Error::Cwd)?,&Env::process())?;
    let bytes=read(&identity.save,MAX_SAVE)?;let observed_sha=sha256_hex(&bytes);
    decode(&bytes)?;let cap=Capability{identity,observed_sha};cap.recheck()?;Ok(cap)
}
impl Capability{
    pub(crate) fn recheck(&self)->Result<(),Error>{
        let identity=identity(&self.identity.exe,&std::env::current_dir().map_err(|_|Error::Cwd)?,&Env::process())?;
        if identity!=self.identity||self.observed_sha!=IMPORT_SHA||sha256_hex(&read(&identity.save,MAX_SAVE)?)!=self.observed_sha{return Err(Error::Marker);}Ok(())
    }
    pub(crate) fn source(&self)->&str{&self.identity.source}
    pub(crate) fn root(&self)->&Path{&self.identity.root}
    pub(crate) fn load(&self)->Result<NativeLoaded,Error>{self.recheck()?;let b=read(&self.identity.save,MAX_SAVE)?;decode(&b)}
    pub(crate) fn check_snapshot(&self,world:&crate::world::World,player:&save::PlayerSave,chests:&HashMap<crate::math::IVec3,crate::storage::ChestState>,drops:&[crate::drops::DroppedItem],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<(),Error>{
        self.recheck()?;
        let encoded=carrier::graphics_readonly_snapshot(world,player,chests,drops,maps,registry,ids).map_err(|_|Error::Marker)?;
        if sha256_hex(&encoded)!=self.observed_sha||encoded!=read(&self.identity.save,MAX_SAVE)?{return Err(Error::Marker);}Ok(())
    }
}
pub fn run_app(cap:Capability)->Result<(),String>{crate::render::map_app_readonly::run(cap)}
