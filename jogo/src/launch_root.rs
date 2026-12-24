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
const RSB_FLAG:&str="TECHCRAFT_QA_REDSTONE_BLOCK";
const RSB_ROOT:&str="TECHCRAFT_QA_REDSTONE_BLOCK_ROOT";
const STC_FLAG:&str="TECHCRAFT_QA_STONECUTTER";
const STC_ROOT:&str="TECHCRAFT_QA_STONECUTTER_ROOT";
const T_LIGHT_FLAGS:[&str;2]=["TECHCRAFT_QA_LIGHT_CLOSURE","TECHCRAFT_QA_DIRECT_SKY"];
const T_BOOL_FLAGS:[&str;3]=["TECHCRAFT_QA_PHANTOM_TIMING","TECHCRAFT_QA_PHANTOM_NATURAL","TECHCRAFT_QA_ICONES"];

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Binding{mode:Option<String>,root:PathBuf,redstone:bool,stonecutter_jar:Option<PathBuf>}
impl Binding{
    pub fn root(&self)->&Path{&self.root}
    pub fn mode(&self)->&str{self.mode.as_deref().unwrap_or("normal")}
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
    PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()==mode).map(Binding::root)
}
/// Immutable permission captured only by select() after all checks.
pub fn authenticated_stonecutter_scope()->Option<(&'static Path,&'static Path)>{
    let binding=PROCESS_BINDING.get().filter(|b|b.is_general()&&b.mode()=="T")?;
    Some((binding.root(),binding.stonecutter_jar.as_deref()?))
}
pub fn authenticated_redstone_scope()->bool{
    PROCESS_BINDING.get().is_some_and(|b|b.mode()=="T"&&b.redstone)
}
/// Tests and purpose-built headless examples can opt in without the
/// game main. Once main installs a binding, only authenticated T may
/// read the light diagnostic flags; inherited normal-mode flags are off.
#[cfg(feature="qa-light-boundary-closure")]
pub(crate) fn permits_light_qa_in_process()->bool{
    PROCESS_BINDING.get().map_or(true, |b|b.is_general()&&b.mode()=="T")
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
struct Manifest{kind:String,source:String,exe:String}
fn manifest(package:&Path)->Result<Manifest,Error>{
    let raw=read(&package.join("previa-manifesto.json"),16*1024)?;
    let raw=raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw);
    let json=parse_json(raw).map_err(|_|Error::Manifest)?;
    let field=|n|json.get(n).and_then(|x|x.as_str()).map(str::to_owned).ok_or(Error::Manifest);
    let kind=field("tipo")?;let source=field("fonte")?;let exe=field("sha256")?;
    let version=kind.strip_prefix("previa-geral-").and_then(|v|v.parse::<u16>().ok()).ok_or(Error::Manifest)?;
    if version<23||!hex(&source,40)||!hex(&exe,64){return Err(Error::Manifest);}
    Ok(Manifest{kind,source:source.to_ascii_lowercase(),exe:exe.to_ascii_lowercase()})
}
fn marker(m:&Manifest,mode:&str,relative:&str)->String{
    format!("TECHCRAFT GERAL ROOT 1\nmode={mode}\ntipo={}\nsource={}\nexe_sha256={}\nrelative={relative}",m.kind,m.source,m.exe)
}
fn expected_root(package:&Path,root:&Path,mode:&str)->Result<String,Error>{
    let leaf=match mode{"T"=>"qa-end-nativo","N"=>"mundo-livre","S"=>"mundo-nascentes-piloto",
        "M-A"|"M-B"=>{
            let pair=root.parent().ok_or(Error::Root)?;
            if pair.parent()!=Some(package){return Err(Error::Root);}
            real(pair,true)?;
            let pair=pair.file_name().and_then(|x|x.to_str()).ok_or(Error::Root)?;
            let id=pair.strip_prefix("malha-ab-").ok_or(Error::Root)?;
            if !hex(id,32){return Err(Error::Root);}
            let sub=if mode=="M-A"{"A"}else{"B"};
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
fn stonecutter_scope(env:&Env,root:&Path)->bool{
    if !cfg!(feature="qa-stonecutter-runtime")||!env.value(STC_FLAG,"1")||!same_path(env,STC_ROOT,root)
        ||!read(&root.join("qa-stonecutter-root.txt"),128).ok().and_then(|b|text(&b).ok()).is_some_and(|s|s.trim()=="TECHCRAFT STONECUTTER QA RUNTIME 1"){return false;}
    // Exclusive disposable T root: no neighboring world can see the
    // process-wide experimental registry. New-world creation is blocked
    // by the App while this capability is installed.
    let world=root.join("mundos/qa-cortador-pedra");
    if real(&world,true).is_err()||real(&world.join("meta.cfg"),false).is_err()||real(&world.join("mundo.dvxl"),false).is_err(){return false;}
    let Ok(entries)=fs::read_dir(root.join("mundos"))else{return false;};
    let dirs:Vec<_>=entries.collect::<Result<Vec<_>,_>>().unwrap_or_default();
    dirs.len()==1&&dirs[0].path()==world
}
fn flags(env:&Env,mode:&str,root:&Path)->Result<(),Error>{
    if !env.value("TECHCRAFT_UPDATE_URL","off")||env.present("TECHCRAFT_NASCENTES_RUNTIME_SESSION"){return Err(Error::Flags);}
    let n=env.value("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","1");
    let strict=env.value("TECHCRAFT_END_NAVIO_EXIGIR","1");
    let s=env.value("TECHCRAFT_NASCENTES_NOVO_MUNDO","1");
    let no_n=!env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")&&!env.present("TECHCRAFT_END_NAVIO_EXIGIR");
    let no_s=!env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO");
    let clean_perf=PERF_FLAGS.iter().all(|f|!env.present(f));
    let light_pair=T_LIGHT_FLAGS.iter().all(|k|!env.present(k)) ||
        (cfg!(feature="qa-light-boundary-closure")&&T_LIGHT_FLAGS.iter().all(|k|env.value(k,"1")));
    let good=match mode{
        "T"=>no_n&&no_s&&clean_perf&&light_pair&&same_path(env,T_ROOT_FLAGS[0],root)&&same_path(env,T_ROOT_FLAGS[1],root)
            &&T_ROOT_FLAGS.iter().all(|k|!env.present(k)||same_path(env,k,root))
            &&T_BOOL_FLAGS.iter().all(|k|env.value(k,"1"))
            &&(!env.present(RSB_FLAG)&&!env.present(RSB_ROOT)||redstone_scope(env,root))
            &&(!env.present(STC_FLAG)&&!env.present(STC_ROOT)||stonecutter_scope(env,root))
            &&env.qa_keys().all(|k|T_ROOT_FLAGS.contains(&k)||T_BOOL_FLAGS.contains(&k)||T_LIGHT_FLAGS.contains(&k)||matches!(k,RSB_FLAG|RSB_ROOT|STC_FLAG|STC_ROOT)),
        "N"=>n&&strict&&no_s&&clean_perf&&env.qa_keys().next().is_none(),
        "S"=>s&&no_n&&clean_perf&&env.qa_keys().next().is_none(),
        "M-A"|"M-B"=>no_n&&no_s&&same_path(env,"TECHCRAFT_QA_MALHA_AB_ROOT",root)
            &&env.value("TECHCRAFT_QA_MALHA_AB_MODE",if mode=="M-A"{"A"}else{"B"})
            &&env.qa_keys().all(|k|matches!(k,"TECHCRAFT_QA_MALHA_AB_ROOT"|"TECHCRAFT_QA_MALHA_AB_MODE"))
            &&if mode=="M-A"{clean_perf}else{PERF_FLAGS.iter().all(|f|env.value(f,"1"))},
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
    let exe_dir=exe.parent().ok_or(Error::Path)?.to_owned();
    if !requested{
        if env.present(STC_FLAG)||env.present(STC_ROOT){return Err(Error::Flags);}
        // Um modo geral antigo com flags explícitas, mas sem o novo
        // binding, não pode retornar à pasta do executável. O binário
        // comum sem flags e os lançadores independentes mantêm legado.
        let legacy_mode=env.present("TECHCRAFT_NASCENTES_NOVO_MUNDO")||env.present("TECHCRAFT_END_NAVIO_NOVOS_MUNDOS")
            ||env.present("TECHCRAFT_END_NAVIO_EXIGIR")||env.present("TECHCRAFT_QA_END_NATIVO_ROOT")
            ||env.present("TECHCRAFT_QA_MALHA_AB_ROOT");
        if legacy_mode&&manifest(&exe_dir).is_ok(){return Err(Error::Flags);}
        return Ok(Binding{mode:None,root:exe_dir,redstone:false,stonecutter_jar:None});
    }
    let mode=env.text(MODE_ENV).ok_or(Error::Flags)?;
    let requested_root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or(Error::Root)?;
    real(exe,false)?;real(&requested_root,true)?;real(cwd,true)?;
    if requested_root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err(Error::Root);}
    real(requested_root.parent().ok_or(Error::Root)?,true)?;
    if matches!(mode,"M-A"|"M-B"){real(requested_root.parent().and_then(Path::parent).ok_or(Error::Root)?,true)?;}
    let exe=canonical(exe)?;
    let package=exe.parent().ok_or(Error::Path)?;
    let root=canonical(&requested_root)?;
    let relative=expected_root(package,&root,mode)?;
    if canonical(cwd)?!=root{return Err(Error::Cwd);}
    let m=manifest(package)?;
    if sha256_hex(&read(&exe,MAX_HASH_FILE)?)!=m.exe{return Err(Error::Manifest);}
    real(&root.join("mundos"),true)?;
    if text(&read(&root.join("atualizador.txt"),64)?)?.trim()!="off"{return Err(Error::Updater);}
    let found=text(&read(&root.join(ROOT_MARKER),1024)?)?;
    if found.strip_suffix('\n').unwrap_or(&found)!=marker(&m,mode,&relative){return Err(Error::Marker);}
    tree(&root)?;
    flags(env,mode,&root)?;
    if matches!(mode,"M-A"|"M-B"){mesh_identity(&root,&m.exe,env)?;}
    let redstone=mode=="T"&&redstone_scope(env,&root);
    let stonecutter_jar=if mode=="T"&&stonecutter_scope(env,&root){Some(canonical(&env.path("TECHCRAFT_JAVA_REF").ok_or(Error::Flags)?)?)}else{None};
    Ok(Binding{mode:Some(mode.to_owned()),root,redstone,stonecutter_jar})
}
pub fn select_process()->Result<Binding,Error>{
    select(&std::env::current_exe().map_err(|_|Error::Path)?,&std::env::current_dir().map_err(|_|Error::Path)?,&Env::process())
}

#[cfg(all(test,feature="qa-stonecutter-runtime"))]
#[test]
fn stonecutter_scope_only_exact_root_and_pair(){
    let root=std::env::temp_dir().join(format!("tc-stc-auth-{}",std::process::id()));
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    fs::create_dir(&root).unwrap();let _clean=Clean(root.clone());let root=root.canonicalize().unwrap();
    let world=root.join("mundos/qa-cortador-pedra");fs::create_dir_all(&world).unwrap();
    fs::write(world.join("meta.cfg"),b"fixture").unwrap();fs::write(world.join("mundo.dvxl"),b"fixture").unwrap();
    fs::write(root.join("qa-stonecutter-root.txt"),b"TECHCRAFT STONECUTTER QA RUNTIME 1").unwrap();
    let mk=|flag:Option<&str>,path:Option<&Path>|{
        let mut env=HashMap::new();if let Some(v)=flag{env.insert(OsString::from(STC_FLAG),OsString::from(v));}
        if let Some(v)=path{env.insert(OsString::from(STC_ROOT),v.as_os_str().to_owned());}Env(env)
    };
    assert!(stonecutter_scope(&mk(Some("1"),Some(&root)),&root));
    for env in [mk(None,Some(&root)),mk(Some("1"),None),mk(Some("0"),Some(&root)),mk(Some("1"),Some(&world))]{assert!(!stonecutter_scope(&env,&root));}
    fs::create_dir(root.join("mundos/other")).unwrap();assert!(!stonecutter_scope(&mk(Some("1"),Some(&root)),&root));fs::remove_dir(root.join("mundos/other")).unwrap();
    fs::remove_file(root.join("qa-stonecutter-root.txt")).unwrap();assert!(!stonecutter_scope(&mk(Some("1"),Some(&root)),&root));
    println!("STONECUTTER_AUTH_SCOPE_OK exact=1 half_wrong=4 extra=1 missing_marker=1");
}
