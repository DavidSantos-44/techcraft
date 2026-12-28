//! Read-only diagnostic scope. Not a game capability or a general launch mode.
//! The companion only accepts one owned, pristine ordinary world.
use std::{fs,path::{Path,PathBuf}};

pub const SEED:u64=82_820_601;
pub const NAME:&str="Desempenho - sala densa";
pub const ROOT:&str="qa-dense-draw-profile";
pub const EXE:&str=if cfg!(windows){"TechCraft-Perf-QA.exe"}else{"TechCraft-Perf-QA"};
pub const MANIFEST:&str="qa-dense-draw-manifest.txt";
pub const REPORT:&str="resultado-draw.txt";
pub const SETTINGS:&str="configuracoes.cfg";
pub const ARG_A:&str="--techcraft-qa-dense-draw-a";
pub const ARG_B:&str="--techcraft-qa-dense-draw-b";
const BASE:&str="5221573605ecaed7bea28852e49616f0ee2867bf";
pub const WOLVES:usize=40;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Mode{A,B}
impl Mode{pub fn label(self)->&'static str{match self{Self::A=>"A",Self::B=>"B"}}}
#[cfg(feature="qa-dense-draw-profile")]
#[derive(Clone,Debug)]
pub struct Scope{pub mode:Mode,pub root:PathBuf,pub save:PathBuf,pub world_sha:String,pub settings_sha:String,pub meta_sha:String}
#[cfg(feature="qa-dense-draw-profile")]
static SCOPE:std::sync::OnceLock<Scope>=std::sync::OnceLock::new();
#[cfg(feature="qa-dense-draw-profile")]
pub fn scope()->Option<&'static Scope>{SCOPE.get()}

fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=fs::symlink_metadata(path)else{return false;};
    if m.file_type().is_symlink()||(dir&&!m.is_dir())||(!dir&&!m.is_file()){return false;}
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    true
}
pub fn digest(path:&Path)->Result<String,String>{
    if !real(path,false){return Err("arquivo não regular".into());}
    let bytes=fs::read(path).map_err(|e|e.to_string())?;
    Ok(crate::updater::sha256_hex(&bytes))
}
fn checked_world(root:&Path)->Result<crate::shell::WorldEntry,String>{
    let worlds=root.join("mundos");
    if !real(&worlds,true){return Err("pasta de mundos não regular".into());}
    let mut dirs=fs::read_dir(&worlds).map_err(|e|e.to_string())?;
    let path=dirs.next().ok_or("mundo ausente")?.map_err(|e|e.to_string())?.path();
    if dirs.next().is_some()||!real(&path,true){return Err("esperado só um mundo descartável".into());}
    let mut entries=crate::shell::list_worlds(&worlds);
    let e=entries.pop().ok_or("mundo inválido")?;
    if !entries.is_empty()||e.name!=NAME||e.seed!=Some(SEED)||e.dir!=path||!real(&e.save_path,false)||!real(&path.join("meta.cfg"),false){
        return Err("identidade do mundo inválida".into());
    }
    let mut files:Vec<_>=fs::read_dir(&path).map_err(|e|e.to_string())?.map(|r|r.map(|e|e.file_name())).collect::<Result<_,_>>().map_err(|e|e.to_string())?;
    files.sort();
    if files!=[std::ffi::OsString::from("meta.cfg"),std::ffi::OsString::from("mundo.dvxl")]{return Err("arquivos de mundo extras".into());}
    Ok(e)
}
fn manifest(root:&Path,exe:&Path,e:&crate::shell::WorldEntry)->Result<String,String>{
    Ok(format!("TECHCRAFT_DENSE_DRAW_1\nbase={BASE}\nexe_sha256={}\nsave_sha256={}\nmeta_sha256={}\nsettings_sha256={}\n",
        digest(exe)?,digest(&e.save_path)?,digest(&e.dir.join("meta.cfg"))?,digest(&root.join(SETTINGS))?))
}
/// This is deliberately called before main's logging/ordinary select_process.
#[cfg(feature="qa-dense-draw-profile")]
pub fn bind(args:&[std::ffi::OsString])->Result<(),String>{
    let mode=match args{[a] if a==ARG_A=>Mode::A,[a] if a==ARG_B=>Mode::B,_=>return Err("argumentos A/B exatos obrigatórios".into())};
    // No general modes, experimental overrides or unrelated QA environments.
    for (k,v) in std::env::vars_os(){
        let k=k.to_string_lossy().to_ascii_uppercase();
        if !v.is_empty()&&k.starts_with("TECHCRAFT_")&&!(k=="TECHCRAFT_UPDATE_URL"&&v=="off"){
            return Err("variável TECHCRAFT não permitida nesta raiz".into());
        }
    }
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let root=exe.parent().ok_or("diretório do executável ausente")?;
    let cwd=std::env::current_dir().map_err(|e|e.to_string())?;
    if exe.file_name().and_then(|x|x.to_str())!=Some(EXE)||root.file_name().and_then(|x|x.to_str())!=Some(ROOT)
        ||!real(root,true)||!real(&exe,false)||!real(&cwd,true)||fs::canonicalize(root).ok()!=fs::canonicalize(&cwd).ok(){
        return Err("executável/raiz/cwd incompatíveis".into());
    }
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    let off=root.join("atualizador.txt");
    if !real(&off,false)||fs::read_to_string(&off).ok().as_deref().map(str::trim)!=Some("off"){return Err("atualizador exige off".into());}
    if fs::symlink_metadata(root.join(REPORT)).is_ok(){return Err("resultado já existe; use uma cópia nova".into());}
    let e=checked_world(&root)?;
    let mf=root.join(MANIFEST);
    if !real(&mf,false)||fs::metadata(&mf).map_err(|e|e.to_string())?.len()>4096||fs::read_to_string(&mf).map_err(|e|e.to_string())?!=manifest(&root,&exe,&e)?{
        return Err("manifesto ou bytes iniciais divergentes".into());
    }
    let settings=crate::shell::Settings::load(&root.join(SETTINGS));
    if settings.preset!=crate::perf::GraphicsPreset::Bonito||settings.radius!=6||settings.fullscreen||settings.fov_deg!=75.{
        return Err("configuração inicial inválida".into());
    }
    let loaded=crate::save::load_game(&e.save_path).map_err(|e|e.to_string())?;
    if loaded.base_seed!=SEED||loaded.dimension!=crate::dimension::Dimension::Overworld||loaded.world.wolf_records().len()!=WOLVES
        ||!loaded.world.wolf_records().iter().all(|r|r.tamed&&r.sitting&&r.health==crate::wolf::TAMED_HEALTH){
        return Err("estado ordinário inicial inválido".into());
    }
    SCOPE.set(Scope{mode,root:root.clone(),save:e.save_path.clone(),world_sha:digest(&e.save_path)?,settings_sha:digest(&root.join(SETTINGS))?,meta_sha:digest(&e.dir.join("meta.cfg"))?}).map_err(|_|"escopo já autenticado".to_owned())
}

#[cfg(all(feature="qa-dense-draw-author",debug_assertions))]
pub fn prepare(root:&Path,exe:&Path)->Result<(),String>{
    use crate::{block::{AIR,GRASS},chunk::ChunkPos,math::{IVec3,Vec3},save::{self,PlayerSave},world::World,
        native_world_clock::{self,Clock},survival::{GameMode,SurvivalState},wolf::WolfRecord};
    use std::collections::HashMap;
    if !root.is_absolute()||root.file_name().and_then(|v|v.to_str())!=Some(ROOT)||!real(exe,false){return Err("informe raiz nova absoluta e executável dedicado regular".into());}
    fs::create_dir(root).map_err(|e|e.to_string())?;
    let target=root.join(EXE);
    fs::copy(exe,&target).map_err(|e|e.to_string())?;
    let mut world=World::new(SEED);let cp=ChunkPos::new(0,0);world.generate_area(cp,2);
    // Actual generated backdrop plus one ordinary elevated clearing.
    let y=(-10..=10).flat_map(|x|(-24..=9).map(move|z|crate::generation::terrain_height(SEED,x,z))).max().unwrap()+2;
    for x in -10..=10{for z in -24..=9{world.set_block_quiet(IVec3::new(x,y-1,z),GRASS);
        for h in y..=y+4{world.set_block_quiet(IVec3::new(x,h,z),AIR);}
    }}
    world.relight_area(cp);
    let wolves:Vec<_>=(0..WOLVES).map(|i|{
        let x=(i%8)as f32*2.-7.;let z=-9.-(i/8)as f32*3.;
        WolfRecord{id:901+2*i as u64,rng:20261+2*i as u64,pos:Vec3::new(x+0.5,y as f32,z+0.5),yaw:std::f32::consts::PI,
            health:crate::wolf::TAMED_HEALTH,anger:0.,tamed:true,sitting:true,
            collar:crate::dye_palette::DyeColor::ALL[i%16],variant:crate::wolf_variant::WolfVariant::ALL[i%crate::wolf_variant::WolfVariant::ALL.len()],armor:None}
    }).collect();
    if !world.set_wolf_records(&wolves){return Err("registros de lobo inválidos".into());}
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"relógio inválido")?;
    if !native_world_clock::prepare_ordinary_preview(&mut world,clock){return Err("relógio não instalado".into());}
    let mut survival=SurvivalState::new();survival.mode=GameMode::Creative;
    let pos=Vec3::new(0.5,y as f32,8.5);
    let player=PlayerSave::new(pos,0.,-0.08,pos,survival);
    let e=crate::shell::create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Creative.name()).map_err(|e|e.to_string())?;
    save::save_game(&world,&player,&HashMap::new(),&e.save_path).map_err(|e|e.to_string())?;
    let cold=save::load_game(&e.save_path).map_err(|e|e.to_string())?;
    if cold.world.wolf_records()!=wolves.as_slice()||native_world_clock::archived(&cold.world)!=Some(clock)||cold.player.as_ref()!=Some(&player){return Err("estado frio divergiu".into());}
    let settings=crate::shell::Settings::default();
    settings.save(&root.join(SETTINGS));
    fs::write(root.join("atualizador.txt"),"off\n").map_err(|e|e.to_string())?;
    let e=checked_world(root)?;
    fs::write(root.join(MANIFEST),manifest(root,&target,&e)?).map_err(|e|e.to_string())?;
    println!("DENSE_DRAW_AUTHOR_OK seed={SEED} wolves={} save_sha256={} settings_sha256={}",wolves.len(),digest(&e.save_path)?,digest(&root.join(SETTINGS))?);
    Ok(())
}
