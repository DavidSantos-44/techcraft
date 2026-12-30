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
pub struct Capability{identity:Identity,permit:Permit,#[cfg(feature="qa-cartography-table-native-durable")] durable:Option<DurableLease>}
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
    let cap=Capability{identity:id,permit:Permit{_private:()},#[cfg(feature="qa-cartography-table-native-durable")] durable:None};cap.recheck()?;
    Ok(cap)
}
impl Capability{
    pub(crate) fn recheck(&self)->Result<(),String>{
        #[cfg(feature="qa-cartography-table-native-durable")]
        if self.durable.is_some(){return self.mcd_recheck(false);}
        let now=identity(&self.identity.exe,&std::env::current_dir().map_err(|e|e.to_string())?,&Env::process())?;
        if now!=self.identity{return Err("MCT stale identity".into());}Ok(())
    }
    pub(crate) fn load(&self)->Result<table::Initial,String>{
        self.recheck()?;
        #[cfg(feature="qa-cartography-table-native-durable")]
        if self.durable.is_some(){return Ok(table::durable_open(&read(&self.identity.root.join(MCD_SAVE),MAX).map_err(err)?,&self.permit)?.initial);}
        table::open_exact(&read(&self.identity.root.join(PRISTINE),MAX).map_err(err)?,&self.permit)
    }
    pub(crate) fn permit(&self)->&Permit{&self.permit}
    pub(crate) fn root(&self)->&Path{&self.identity.root}
    pub(crate) fn source(&self)->&str{&self.identity.source}
    pub(crate) fn input_sha(&self)->&str{&self.identity.input_sha}
}
pub fn run_app(cap:Capability)->Result<(),String>{crate::render::cartography_table_native_app::run(cap)}


#[cfg(feature="qa-cartography-table-native-durable")]
pub const MCD_ARG:&str="--techcraft-cartography-table-native-durable";
#[cfg(feature="qa-cartography-table-native-durable")]
const MCD_LEAF:&str="qa-cartography-table-native-durable";
#[cfg(feature="qa-cartography-table-native-durable")]
const MCD_FLAG:&str="TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_DURABLE";
#[cfg(feature="qa-cartography-table-native-durable")]
const MCD_MANIFEST:&str="cartography-table-native-durable-manifest.txt";
#[cfg(feature="qa-cartography-table-native-durable")]
const MCD_MARK:&str="qa-cartography-table-native-durable-root.txt";
#[cfg(feature="qa-cartography-table-native-durable")]
const MCD_SAVE:&str="mundo.mctd";
#[cfg(feature="qa-cartography-table-native-durable")]
const MCD_TEMP:&str="mundo.mctd-tmp";
#[cfg(feature="qa-cartography-table-native-durable")]
struct DurableLease{initial_sha:String,observed_sha:String,stage:u8}
#[cfg(feature="qa-cartography-table-native-durable")]
fn mcd_identity(exe:&Path,cwd:&Path,env:&Env,owned_temp:bool)->Result<(Identity,String),String>{
    if !(env.value(MODE_ENV,"MCD")&&env.value(MCD_FLAG,"1")&&env.value("TECHCRAFT_UPDATE_URL","off")
        &&["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT"].iter().all(|n|env.value(n,"off"))
        &&!env.present("MINECRAFT_HOME")
        &&env.0.iter().all(|(k,v)|v.is_empty()||!k.to_string_lossy().to_ascii_uppercase().starts_with("TECHCRAFT_")
            ||matches!(k.to_str(),Some(MODE_ENV|ROOT_ENV|MCD_FLAG|"TECHCRAFT_UPDATE_URL")))){return Err("MCD private launch flags".into());}
    let root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or("MCD absolute root required")?;
    if root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err("MCD unsafe root".into());}
    real(exe,false).map_err(err)?;real(cwd,true).map_err(err)?;real(&root,true).map_err(err)?;real(root.parent().ok_or("MCD root parent")?,true).map_err(err)?;
    let exe=canonical(exe).map_err(err)?;let root=canonical(&root).map_err(err)?;let package=exe.parent().ok_or("MCD package")?;
    if root!=package.join(MCD_LEAF)||canonical(cwd).map_err(err)?!=root{return Err("MCD private cwd/root mismatch".into());}
    if owned_temp{exact_dir(&root,&[MCD_MARK,PRISTINE,MCD_SAVE,MCD_TEMP])?;real(&root.join(MCD_TEMP),false).map_err(err)?;}
    else{exact_dir(&root,&[MCD_MARK,PRISTINE,MCD_SAVE])?;}
    let manifest=read(&package.join(MCD_MANIFEST),1024).map_err(err)?;
    let text=std::str::from_utf8(&manifest).map_err(|_|"MCD manifest UTF8")?;
    let lines=text.split_terminator('\n').collect::<Vec<_>>();
    if lines.len()!=7||lines[0]!="TECHCRAFT MCD DURABLE MANIFEST 2"||lines[5]!="seed=815432"||lines[6]!="updater=off"{return Err("MCD manifest schema".into());}
    let value=|i:usize,k:&str,n|lines[i].strip_prefix(k).filter(|v|hex(v,n)&&v.bytes().all(|b|!b.is_ascii_uppercase())).map(str::to_owned).ok_or("MCD manifest field".to_string());
    let source=value(1,"source=",40)?;let exe_sha=value(2,"exe_sha256=",64)?;let input_sha=value(3,"pristine_sha256=",64)?;let initial_sha=value(4,"initial_sha256=",64)?;
    let m=format!("TECHCRAFT MCD DURABLE MANIFEST 2\nsource={source}\nexe_sha256={exe_sha}\npristine_sha256={input_sha}\ninitial_sha256={initial_sha}\nseed=815432\nupdater=off\n");
    if manifest!=m.as_bytes()||sha256_hex(&read(&exe,MAX_HASH_FILE).map_err(err)?)!=exe_sha||read(&package.join("atualizador.txt"),64).map_err(err)?!=b"off\n"{return Err("MCD manifest identity".into());}
    let mark=format!("TECHCRAFT MCD DURABLE ROOT 2\nmode=MCD\nsource={source}\nexe_sha256={exe_sha}\npristine_sha256={input_sha}\ninitial_sha256={initial_sha}\nseed=815432\nrelative={MCD_LEAF}\n");
    if read(&root.join(MCD_MARK),1024).map_err(err)?!=mark.as_bytes()||sha256_hex(&read(&root.join(PRISTINE),MAX).map_err(err)?)!=input_sha{return Err("MCD stale root/pristine".into());}
    Ok((Identity{exe,root,source,exe_sha,input_sha},initial_sha))
}
#[cfg(feature="qa-cartography-table-native-durable")]
pub fn validate_durable_process()->Result<Capability,String>{
    let (id,initial_sha)=mcd_identity(&std::env::current_exe().map_err(|e|e.to_string())?,&std::env::current_dir().map_err(|e|e.to_string())?,&Env::process(),false)?;
    if id.input_sha!=sha256_hex(&table::author("outer")?)||initial_sha!=sha256_hex(&table::author("durable-initial")?){return Err("MCD canonical authored identity".into());}
    let permit=Permit{_private:()};
    let bytes=read(&id.root.join(MCD_SAVE),MAX).map_err(err)?;
    let stage=table::durable_open(&bytes,&permit)?.stage;
    let observed_sha=sha256_hex(&bytes);
    if stage==0&&observed_sha!=initial_sha{return Err("MCD stage A exact identity".into());}
    let cap=Capability{identity:id,permit,durable:Some(DurableLease{initial_sha,observed_sha,stage})};cap.recheck()?;Ok(cap)
}
#[cfg(feature="qa-cartography-table-native-durable")]
impl Capability{
    pub(crate) fn is_durable(&self)->bool{self.durable.is_some()}
    pub(crate) fn durable_stage(&self)->u8{self.durable.as_ref().map_or(0,|d|d.stage)}
    pub(crate) fn durable_digest(&self)->Option<&str>{self.durable.as_ref().map(|d|d.observed_sha.as_str())}
    fn mcd_recheck(&self,owned_temp:bool)->Result<(),String>{
        let d=self.durable.as_ref().ok_or("MCD missing lease")?;
        let (now,initial)=mcd_identity(&self.identity.exe,&std::env::current_dir().map_err(|e|e.to_string())?,&Env::process(),owned_temp)?;
        if now!=self.identity||initial!=d.initial_sha{return Err("MCD stale identity".into());}
        let bytes=read(&self.identity.root.join(MCD_SAVE),MAX).map_err(err)?;
        if sha256_hex(&bytes)!=d.observed_sha{return Err("MCD stale saved stage".into());}
        Ok(())
    }
    pub(crate) fn durable_commit(&mut self,plain:&[u8],receipt:&table::DurableReceipt)->Result<(),String>{
        use std::io::Write;
        self.mcd_recheck(false).map_err(|e|format!("PRE_RENAME stale {e}"))?;
        let d=self.durable.as_ref().ok_or("PRE_RENAME missing MCD lease")?;
        if d.stage!=0||d.observed_sha!=d.initial_sha{return Err("PRE_RENAME MCD replay or noninitial stage".into());}
        let bytes=table::durable_committed_bytes(plain,receipt,&d.observed_sha)?;
        if table::durable_open(&bytes,&self.permit)?.stage!=1{return Err("PRE_RENAME MCD candidate stage".into());}
        let next_sha=sha256_hex(&bytes);
        let target=self.identity.root.join(MCD_SAVE);let temp=self.identity.root.join(MCD_TEMP);
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|format!("PRE_RENAME temp {e}"))?;
        let result=(||{f.write_all(&bytes).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;drop(f);
            self.mcd_recheck(true)?;
            if read(&temp,MAX).map_err(err)?!=bytes{return Err("MCD foreign temp bytes".into());}
            if table::durable_open(&bytes,&self.permit)?.stage!=1{return Err("MCD native temp decode".into());}
            fs::rename(&temp,&target).map_err(|e|e.to_string())?;Ok::<(),String>(())
        })();
        if let Err(e)=result{if real(&temp,false).is_ok()&&read(&temp,MAX).is_ok_and(|b|b==bytes){let _=fs::remove_file(&temp);}return Err(format!("PRE_RENAME {e}"));}
        #[cfg(unix)]
        fs::File::open(&self.identity.root).and_then(|f|f.sync_all()).map_err(|e|format!("POST_RENAME directory sync {e}"))?;
        let actual=read(&target,MAX).map_err(|e|format!("POST_RENAME {e:?}"))?;
        if actual!=bytes||table::durable_open(&actual,&self.permit).map_err(|e|format!("POST_RENAME native cold {e}"))?.stage!=1{return Err("POST_RENAME MCD native cold mismatch".into());}
        let d=self.durable.as_mut().ok_or("POST_RENAME missing lease")?;d.observed_sha=next_sha;d.stage=1;
        self.mcd_recheck(false).map_err(|e|format!("POST_RENAME {e}"))?;Ok(())
    }
}

#[cfg(feature="qa-cartography-table-native-zoom")]
#[path="cartography_table_zoom.rs"]
pub mod zoom;
