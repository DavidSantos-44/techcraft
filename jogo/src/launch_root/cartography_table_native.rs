//! MCT exact transient-only process authority, outside normal launch binding.
use super::*;
use crate::cartography_table_native as table;
pub const ARG:&str="--techcraft-cartography-table-native";
const MODE:&str="MCT";
const LEAF:&str="qa-cartography-table-native";
const FLAG:&str="TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE";
const MANIFEST:&str="cartography-table-native-manifest.txt";
const ROOT_MARK:&str="qa-cartography-table-native-root.txt";
const PRISTINE:&str="pristine.mct";
const MAX:u64=64*1024*1024;
pub(crate) struct Permit{_private:()}
#[cfg(test)]pub(crate) fn test_permit()->Permit{Permit{_private:()}}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Identity{exe:PathBuf,root:PathBuf,source:String,exe_sha:String,input_sha:String}
pub struct Capability{identity:Identity,permit:Permit}
fn err(e:Error)->String{format!("{e:?}")}
fn exact_dir(path:&Path,names:&[&str])->Result<(),String>{
    real(path,true).map_err(err)?;
    let mut entries=fs::read_dir(path).map_err(|e|e.to_string())?.map(|e|e.map(|e|e.file_name())).collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    let mut expected=names.iter().map(|n|OsString::from(*n)).collect::<Vec<_>>();entries.sort();expected.sort();
    if entries!=expected{return Err("MCT unexpected root entries".into());}Ok(())
}
fn valid_env(env:&Env)->bool{
    env.value(MODE_ENV,MODE)&&env.value(FLAG,"1")&&env.value("TECHCRAFT_UPDATE_URL","off")
        &&["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT"].iter().all(|n|env.value(n,"off"))
        &&!env.present("MINECRAFT_HOME")
        &&env.0.iter().all(|(k,v)|v.is_empty()||!k.to_string_lossy().to_ascii_uppercase().starts_with("TECHCRAFT_")
            ||matches!(k.to_str(),Some(MODE_ENV|ROOT_ENV|FLAG|"TECHCRAFT_UPDATE_URL")))
}
fn identity(exe:&Path,cwd:&Path,env:&Env)->Result<Identity,String>{
    if !valid_env(env){return Err("MCT private launch flags".into());}
    let root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or("MCT absolute root required")?;
    if root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err("MCT unsafe root".into());}
    real(exe,false).map_err(err)?;real(cwd,true).map_err(err)?;real(&root,true).map_err(err)?;real(root.parent().ok_or("MCT root parent")?,true).map_err(err)?;
    let exe=canonical(exe).map_err(err)?;let root=canonical(&root).map_err(err)?;let package=exe.parent().ok_or("MCT package")?;
    if root!=package.join(LEAF)||canonical(cwd).map_err(err)?!=root{return Err("MCT private cwd/root mismatch".into());}
    exact_dir(&root,&[ROOT_MARK,PRISTINE])?;
    let manifest=read(&package.join(MANIFEST),1024).map_err(err)?;
    let text=std::str::from_utf8(&manifest).map_err(|_|"MCT manifest UTF8")?;
    let lines=text.split_terminator('\n').collect::<Vec<_>>();
    if lines.len()!=6||lines[0]!="TECHCRAFT MCT TRANSIENT MANIFEST 1"||lines[4]!="seed=815432"||lines[5]!="updater=off"{return Err("MCT manifest schema".into());}
    let value=|i:usize,k:&str,n|lines[i].strip_prefix(k).filter(|v|hex(v,n)&&v.bytes().all(|b|!b.is_ascii_uppercase())).map(str::to_owned).ok_or("MCT manifest field".to_string());
    let source=value(1,"source=",40)?;let exe_sha=value(2,"exe_sha256=",64)?;let input_sha=value(3,"initial_sha256=",64)?;
    let canonical_manifest=format!("TECHCRAFT MCT TRANSIENT MANIFEST 1\nsource={source}\nexe_sha256={exe_sha}\ninitial_sha256={input_sha}\nseed=815432\nupdater=off\n");
    if manifest!=canonical_manifest.as_bytes()||sha256_hex(&read(&exe,MAX_HASH_FILE).map_err(err)?)!=exe_sha{return Err("MCT manifest identity".into());}
    if read(&package.join("atualizador.txt"),64).map_err(err)?!=b"off\n"{return Err("MCT updater identity".into());}
    let marker=format!("TECHCRAFT MCT TRANSIENT ROOT 1\nmode=MCT\nsource={source}\nexe_sha256={exe_sha}\ninitial_sha256={input_sha}\nseed=815432\nrelative={LEAF}\n");
    if read(&root.join(ROOT_MARK),1024).map_err(err)?!=marker.as_bytes()||sha256_hex(&read(&root.join(PRISTINE),MAX).map_err(err)?)!=input_sha{return Err("MCT stale root/input".into());}
    Ok(Identity{exe,root,source,exe_sha,input_sha})
}
pub fn validate_process()->Result<Capability,String>{
    let id=identity(&std::env::current_exe().map_err(|e|e.to_string())?,&std::env::current_dir().map_err(|e|e.to_string())?,&Env::process())?;
    if id.input_sha!=sha256_hex(&table::author("outer")?){return Err("MCT author pristine mismatch".into());}
    let cap=Capability{identity:id,permit:Permit{_private:()}};cap.recheck()?;
    Ok(cap)
}
impl Capability{
    pub(crate) fn recheck(&self)->Result<(),String>{
        let now=identity(&self.identity.exe,&std::env::current_dir().map_err(|e|e.to_string())?,&Env::process())?;
        if now!=self.identity{return Err("MCT stale identity".into());}Ok(())
    }
    pub(crate) fn load(&self)->Result<table::Initial,String>{
        self.recheck()?;table::open_exact(&read(&self.identity.root.join(PRISTINE),MAX).map_err(err)?,&self.permit)
    }
    pub(crate) fn permit(&self)->&Permit{&self.permit}
    pub(crate) fn root(&self)->&Path{&self.identity.root}
    pub(crate) fn source(&self)->&str{&self.identity.source}
    pub(crate) fn input_sha(&self)->&str{&self.identity.input_sha}
}
pub fn run_app(cap:Capability)->Result<(),String>{crate::render::cartography_table_native_app::run(cap)}
