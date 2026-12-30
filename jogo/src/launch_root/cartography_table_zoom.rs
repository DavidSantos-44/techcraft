//! Exclusive exact MCZ root, immutable physical MCD B witness and one atomic
//! native MCQ2 transaction. No normal launch/save authority.
use super::*;
use crate::save::cartography_native_qa as carrier;
pub const ARG:&str="--techcraft-cartography-table-native-zoom";
const LEAF:&str="qa-cartography-table-native-zoom";
const FLAG:&str="TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_ZOOM";
const MANIFEST:&str="cartography-table-native-zoom-manifest.txt";
const MARK:&str="qa-cartography-table-native-zoom-root.txt";
const WITNESS:&str="table-witness.mctd";
const SAVE:&str="mundo.mcz";
const TEMP:&str="mundo.mcz-tmp";
pub struct Capability{identity:Identity,permit:Permit,initial_sha:String,observed_sha:String,stage:u8}
fn zoom_identity(exe:&Path,cwd:&Path,env:&Env,owned_temp:bool)->Result<(Identity,String),String>{
    if !(env.value(MODE_ENV,"MCZ")&&env.value(FLAG,"1")&&env.value("TECHCRAFT_UPDATE_URL","off")
        &&["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT"].iter().all(|n|env.value(n,"off"))
        &&!env.present("MINECRAFT_HOME")&&env.0.iter().all(|(k,v)|v.is_empty()||!k.to_string_lossy().to_ascii_uppercase().starts_with("TECHCRAFT_")
            ||matches!(k.to_str(),Some(MODE_ENV|ROOT_ENV|FLAG|"TECHCRAFT_UPDATE_URL")))){return Err("MCZ private flags".into());}
    let root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or("MCZ absolute root")?;
    if root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err("MCZ unsafe root".into());}
    real(exe,false).map_err(err)?;real(cwd,true).map_err(err)?;real(&root,true).map_err(err)?;real(root.parent().ok_or("MCZ root parent")?,true).map_err(err)?;
    let exe=canonical(exe).map_err(err)?;let root=canonical(&root).map_err(err)?;let package=exe.parent().ok_or("MCZ package")?;
    if root!=package.join(LEAF)||canonical(cwd).map_err(err)?!=root{return Err("MCZ cwd/root mismatch".into());}
    if owned_temp{exact_dir(&root,&[MARK,WITNESS,SAVE,TEMP])?;real(&root.join(TEMP),false).map_err(err)?;}else{exact_dir(&root,&[MARK,WITNESS,SAVE])?;}
    let manifest=read(&package.join(MANIFEST),1024).map_err(err)?;
    let text=std::str::from_utf8(&manifest).map_err(|_|"MCZ manifest UTF8")?;let lines=text.split_terminator('\n').collect::<Vec<_>>();
    if lines.len()!=7||lines[0]!="TECHCRAFT MCZ ZOOM MANIFEST 1"||lines[5]!="seed=815432"||lines[6]!="updater=off"{return Err("MCZ manifest schema".into());}
    let value=|i:usize,k:&str,n|lines[i].strip_prefix(k).filter(|v|hex(v,n)&&v.bytes().all(|b|!b.is_ascii_uppercase())).map(str::to_owned).ok_or("MCZ manifest field".to_string());
    let source=value(1,"source=",40)?;let exe_sha=value(2,"exe_sha256=",64)?;let input_sha=value(3,"table_witness_sha256=",64)?;let initial_sha=value(4,"initial_sha256=",64)?;
    let expected=format!("TECHCRAFT MCZ ZOOM MANIFEST 1\nsource={source}\nexe_sha256={exe_sha}\ntable_witness_sha256={input_sha}\ninitial_sha256={initial_sha}\nseed=815432\nupdater=off\n");
    if manifest!=expected.as_bytes()||input_sha!=carrier::MCZ_TABLE_SHA||initial_sha!=carrier::MCZ_INITIAL_SHA
        ||sha256_hex(&read(&exe,MAX_HASH_FILE).map_err(err)?)!=exe_sha||read(&package.join("atualizador.txt"),64).map_err(err)?!=b"off\n"{return Err("MCZ manifest identity".into());}
    let mark=format!("TECHCRAFT MCZ ZOOM ROOT 1\nmode=MCZ\nsource={source}\nexe_sha256={exe_sha}\ntable_witness_sha256={input_sha}\ninitial_sha256={initial_sha}\nseed=815432\nrelative={LEAF}\n");
    if read(&root.join(MARK),1024).map_err(err)?!=mark.as_bytes()||sha256_hex(&read(&root.join(WITNESS),MAX).map_err(err)?)!=input_sha{return Err("MCZ stale immutable table witness/root".into());}
    Ok((Identity{exe,root,source,exe_sha,input_sha},initial_sha))
}
pub fn validate_process()->Result<Capability,String>{
    let(id,initial_sha)=zoom_identity(&std::env::current_exe().map_err(|e|e.to_string())?,&std::env::current_dir().map_err(|e|e.to_string())?,&Env::process(),false)?;
    let permit=Permit{_private:()};let witness=read(&id.root.join(WITNESS),MAX).map_err(err)?;
    let bytes=read(&id.root.join(SAVE),MAX).map_err(err)?;
    let stage=carrier::mcz_open(&bytes,&witness,&permit).map_err(|e|e.to_string())?.stage;
    let observed_sha=sha256_hex(&bytes);
    if stage==0&&observed_sha!=initial_sha{return Err("MCZ initial exact bytes".into());}
    let cap=Capability{identity:id,permit,initial_sha,observed_sha,stage};cap.recheck()?;Ok(cap)
}
impl Capability{
    fn strict(&self,owned_temp:bool)->Result<(),String>{
        let(now,initial)=zoom_identity(&self.identity.exe,&std::env::current_dir().map_err(|e|e.to_string())?,&Env::process(),owned_temp)?;
        if now!=self.identity||initial!=self.initial_sha{return Err("MCZ stale identity".into());}
        if sha256_hex(&read(&self.identity.root.join(SAVE),MAX).map_err(err)?)!=self.observed_sha{return Err("MCZ stale native map state".into());}Ok(())
    }
    pub(crate) fn recheck(&self)->Result<(),String>{self.strict(false)}
    pub(crate) fn load(&self)->Result<carrier::ZoomLoaded,String>{
        self.recheck()?;let w=read(&self.identity.root.join(WITNESS),MAX).map_err(err)?;
        carrier::mcz_open(&read(&self.identity.root.join(SAVE),MAX).map_err(err)?,&w,&self.permit).map_err(|e|e.to_string())
    }
    pub(crate) fn permit(&self)->&Permit{&self.permit}
    pub(crate) fn root(&self)->&Path{&self.identity.root}
    pub(crate) fn source(&self)->&str{&self.identity.source}
    pub(crate) fn stage(&self)->u8{self.stage}
    pub(crate) fn digest(&self)->&str{&self.observed_sha}
    pub(crate) fn commit(&mut self,bytes:&[u8])->Result<(),String>{
        use std::io::Write;
        self.strict(false).map_err(|e|format!("PRE_RENAME {e}"))?;
        if self.stage!=0||self.observed_sha!=self.initial_sha{return Err("PRE_RENAME MCZ replay".into());}
        let w=read(&self.identity.root.join(WITNESS),MAX).map_err(err)?;
        if carrier::mcz_open(bytes,&w,&self.permit).map_err(|e|e.to_string())?.stage!=1{return Err("PRE_RENAME MCZ candidate".into());}
        let target=self.identity.root.join(SAVE);let temp=self.identity.root.join(TEMP);
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|format!("PRE_RENAME temp {e}"))?;
        let result=(||{f.write_all(bytes).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;drop(f);
            self.strict(true)?;
            if read(&temp,MAX).map_err(err)?!=bytes||carrier::mcz_open(bytes,&w,&self.permit).map_err(|e|e.to_string())?.stage!=1{return Err("MCZ foreign temp/native decode".into());}
            fs::rename(&temp,&target).map_err(|e|e.to_string())?;Ok::<(),String>(())
        })();
        if let Err(e)=result{if real(&temp,false).is_ok()&&read(&temp,MAX).is_ok_and(|v|v==bytes){let _=fs::remove_file(&temp);}return Err(format!("PRE_RENAME {e}"));}
        #[cfg(unix)]fs::File::open(&self.identity.root).and_then(|f|f.sync_all()).map_err(|e|format!("POST_RENAME dir sync {e}"))?;
        let actual=read(&target,MAX).map_err(|e|format!("POST_RENAME {e:?}"))?;
        if actual!=bytes||carrier::mcz_open(&actual,&w,&self.permit).map_err(|e|format!("POST_RENAME native cold {e}"))?.stage!=1{return Err("POST_RENAME MCZ native cold mismatch".into());}
        self.observed_sha=sha256_hex(&actual);self.stage=1;self.strict(false).map_err(|e|format!("POST_RENAME {e}"))?;Ok(())
    }
}
pub fn run_app(cap:Capability)->Result<(),String>{crate::render::cartography_table_zoom_app::run(cap)}
pub fn author_initial(witness:&Path)->Result<Vec<u8>,String>{
    let bytes=read(witness,MAX).map_err(err)?;carrier::mcz_author(&bytes,&Permit{_private:()}).map_err(|e|e.to_string())
}
pub fn inspect(kind:&str,witness:&Path,path:&Path)->Result<Vec<u8>,String>{
    let w=read(witness,MAX).map_err(err)?;let b=read(path,MAX).map_err(err)?;
    let(n,m)=carrier::mcz_witnesses(&b,&w,&Permit{_private:()}).map_err(|e|e.to_string())?;
    match kind{"native"=>Ok(n),"marked"=>Ok(m),_=>Err("MCZ inspect witness kind".into())}
}
