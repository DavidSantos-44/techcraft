//! MLC exclusive private live App authority. No ordinary launch or general save authority.
use super::super::*;
use super::RegistryPermit;
use crate::{cartography_core::MapStore,cartography_item_carrier::MapItemIds,item::ItemRegistry,
    save::{self,cartography_native_qa as carrier}};
pub const ARG:&str="--techcraft-map-app-live-craft";
const MODE:&str="MLC";
const LEAF:&str="qa-map-app-live-craft";
const FLAG:&str="TECHCRAFT_QA_MAP_APP_LIVE_CRAFT";
const MANIFEST:&str="map-app-live-craft-manifest.txt";
const ROOT_MARK:&str="qa-map-app-live-craft-root.txt";
const ROOM_MARK:&str="qa-map-app-live-craft-room.txt";
const ROOM_BYTES:&[u8]=b"TECHCRAFT MAP APP LIVE CRAFT ROOM 1\nseed=815431\nscoped native live craft corridor\n";
const MAX_SAVE:u64=64*1024*1024;
#[derive(Clone,Debug,PartialEq,Eq)]
struct Identity{exe:PathBuf,root:PathBuf,save:PathBuf,source:String,exe_sha:String,initial_sha:String,capture:bool}
pub struct Capability{identity:Identity,observed_sha:String,capture:bool,stage:u8}
pub(crate) struct NativeLoaded{pub(crate) game:save::SaveGame,pub(crate) maps:MapStore,pub(crate) registry:ItemRegistry,pub(crate) ids:MapItemIds}
fn exact_children(path:&Path,names:&[&str])->Result<(),Error>{
    let mut entries=fs::read_dir(path).map_err(|_|Error::Tree)?.map(|e|e.map(|v|v.file_name())).collect::<Result<Vec<_>,_>>().map_err(|_|Error::Tree)?;
    entries.sort();let mut expected=names.iter().map(|n|OsString::from(*n)).collect::<Vec<_>>();expected.sort();
    if entries!=expected{return Err(Error::Tree);}Ok(())
}
fn identity(exe:&Path,cwd:&Path,env:&Env,owned_temp:bool)->Result<Identity,Error>{
    if !env.value(MODE_ENV,MODE)||!env.value(FLAG,"1")||!env.value("TECHCRAFT_UPDATE_URL","off")
        ||!["TEXTURAS_MINECRAFT","DADOS_MINECRAFT","SONS_MINECRAFT"].iter().all(|n|env.value(n,"off"))
        ||env.qa_keys().any(|k|k!=FLAG)||PERF_FLAGS.iter().any(|f|env.present(f))||env.present("TECHCRAFT_ECOSSISTEMA")
        ||["TECHCRAFT_JAVA_REF","TECHCRAFT_NASCENTES_NOVO_MUNDO","TECHCRAFT_NASCENTES_RUNTIME_SESSION","TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","TECHCRAFT_END_NAVIO_EXIGIR","TECHCRAFT_MEDIR_SNAPSHOT","TECHCRAFT_SNAPSHOT_ANTIGO","TECHCRAFT_MALHA_LUZ_ANTIGA"].iter().any(|n|env.present(n)){return Err(Error::Flags);}
    let root=env.path(ROOT_ENV).filter(|p|p.is_absolute()).ok_or(Error::Root)?;
    if root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err(Error::Root);}
    real(exe,false)?;real(cwd,true)?;real(&root,true)?;real(root.parent().ok_or(Error::Root)?,true)?;
    let exe=canonical(exe)?;let root=canonical(&root)?;let package=exe.parent().ok_or(Error::Root)?;
    if root!=package.join(LEAF)||canonical(cwd)?!=root{return Err(Error::Root);}
    let worlds=root.join("mundos");let room=worlds.join(LEAF);let save=room.join("mundo.dvxl");
    real(&worlds,true)?;real(&room,true)?;real(&save,false)?;
    exact_children(&root,&[ROOT_MARK,"mundos"])?;exact_children(&worlds,&[LEAF])?;if owned_temp{exact_children(&room,&[ROOM_MARK,"mundo.dvxl","mundo.mlc-tmp"])?;real(&room.join("mundo.mlc-tmp"),false)?;}else{exact_children(&room,&[ROOM_MARK,"mundo.dvxl"])?;}
    if canonical(&save)?!=save||read(&room.join(ROOM_MARK),256)?!=ROOM_BYTES{return Err(Error::Marker);}
    let manifest=read(&package.join(MANIFEST),1024)?;let string=std::str::from_utf8(&manifest).map_err(|_|Error::Manifest)?;
    let lines=string.split_terminator('\n').collect::<Vec<_>>();
    if lines.len()!=6||lines[0]!="TECHCRAFT MAP APP LIVE CRAFT MANIFEST 1"||lines[4]!="seed=815431"||lines[5]!="updater=off"{return Err(Error::Manifest);}
    let value=|i:usize,k:&str,n|lines[i].strip_prefix(k).filter(|v|hex(v,n)&&v.bytes().all(|b|!b.is_ascii_uppercase())).map(str::to_owned).ok_or(Error::Manifest);
    let source=value(1,"source=",40)?;let exe_sha=value(2,"exe_sha256=",64)?;let initial_sha=value(3,"initial_sha256=",64)?;
    let expected=format!("TECHCRAFT MAP APP LIVE CRAFT MANIFEST 1\nsource={source}\nexe_sha256={exe_sha}\ninitial_sha256={initial_sha}\nseed=815431\nupdater=off\n");
    if manifest!=expected.as_bytes()||sha256_hex(&read(&exe,MAX_HASH_FILE)?)!=exe_sha{return Err(Error::Manifest);}
    if read(&package.join("atualizador.txt"),64)?!=b"off\n"{return Err(Error::Updater);}
    let marker=format!("TECHCRAFT MAP APP LIVE CRAFT ROOT 1\nmode=MLC\nsource={source}\nexe_sha256={exe_sha}\ninitial_sha256={initial_sha}\nseed=815431\nrelative={LEAF}\n");
    if read(&root.join(ROOT_MARK),1024)?!=marker.as_bytes(){return Err(Error::Marker);}
    let capture=if env.value("TECHCRAFT_MAP_LIVE_CRAFT_CAPTURE","1"){true}else if env.value("TECHCRAFT_MAP_LIVE_CRAFT_CAPTURE","0"){false}else{return Err(Error::Flags);};
    Ok(Identity{exe,root,save,source,exe_sha,initial_sha,capture})
}

fn registry()->Result<(ItemRegistry,MapItemIds,RegistryPermit),Error>{
    if ItemRegistry::new().ids().any(|id|matches!(id.0,65000..=65002)){return Err(Error::Marker);}
    let permit=RegistryPermit{_private:()};let(registry,ids)=ItemRegistry::cartography_runtime_registry(&permit);
    Ok((registry,ids,permit))
}
fn decode(bytes:&[u8])->Result<NativeLoaded,Error>{
    let(registry,ids,permit)=registry()?;
    let loaded=carrier::mlc_open(bytes,&registry,ids,&permit).map_err(|_|Error::Marker)?;
    if !loaded.live_drops.is_empty()||loaded.game.base_seed!=815431{return Err(Error::Marker);}
    Ok(NativeLoaded{game:loaded.game,maps:loaded.maps,registry,ids})
}
fn checked_initial()->Result<String,Error>{let(r,i,p)=registry()?;let(_,_,b,_)=carrier::mlc_author_fixture(&r,i,&p).map_err(|_|Error::Marker)?;Ok(sha256_hex(&b))}
pub fn validate_process()->Result<Capability,Error>{
    let identity=identity(&std::env::current_exe().map_err(|_|Error::Path)?,&std::env::current_dir().map_err(|_|Error::Cwd)?,&Env::process(),false)?;
    if identity.initial_sha!=checked_initial()?{return Err(Error::Manifest);}
    let bytes=read(&identity.save,MAX_SAVE)?;let observed_sha=sha256_hex(&bytes);
    let loaded=decode(&bytes)?;
    let stage=carrier::mlc_stage(&loaded.game.player.as_ref().ok_or(Error::Marker)?.survival.inventory,&loaded.maps,&loaded.registry,loaded.ids).map_err(|_|Error::Marker)?;
    let capture=identity.capture;
    let cap=Capability{identity,observed_sha,capture,stage};cap.recheck(false)?;Ok(cap)
}
impl Capability{
    pub(crate) fn recheck(&self,temp:bool)->Result<(),Error>{
        let identity=identity(&self.identity.exe,&std::env::current_dir().map_err(|_|Error::Cwd)?,&Env::process(),temp)?;
        if identity!=self.identity||sha256_hex(&read(&identity.save,MAX_SAVE)?)!=self.observed_sha{return Err(Error::Marker);}Ok(())
    }
    pub(crate) fn source(&self)->&str{&self.identity.source}
    pub(crate) fn root(&self)->&Path{&self.identity.root}
    pub(crate) fn digest(&self)->&str{&self.observed_sha}
    pub(crate) fn capture(&self)->bool{self.capture}
    pub(crate) fn stage(&self)->u8{self.stage}
    pub(crate) fn path(&self)->&Path{&self.identity.save}
    pub(crate) fn entry(&self)->crate::shell::WorldEntry{crate::shell::WorldEntry{name:"QA Mapa Vivo Fabricacao".into(),slug:LEAF.into(),dir:self.identity.save.parent().unwrap().to_path_buf(),save_path:self.identity.save.clone(),seed:Some(815431),mode:Some("sobrevivencia".into()),size_bytes:fs::metadata(&self.identity.save).map(|m|m.len()).unwrap_or(0),modified_unix:None}}
    pub(crate) fn load(&self)->Result<NativeLoaded,Error>{self.recheck(false)?;let b=read(&self.identity.save,MAX_SAVE)?;decode(&b)}
    // Only the actual scoped native SaveAndTitle/close owns this method. A single
    // native file replacement is the commit point. No remove+rename fallback,
    // no destructive rollback after replacement, no power-loss guarantee.
    pub(crate) fn commit(&mut self,bytes:&[u8])->Result<(),String>{
        use std::io::Write;
        self.recheck(false).map_err(|e|format!("PRE_RENAME stale {e:?}"))?;
        let loaded=decode(bytes).map_err(|e|format!("PRE_RENAME candidate {e:?}"))?;
        let prior=decode(&read(&self.identity.save,MAX_SAVE).map_err(|e|format!("PRE_RENAME prior {e:?}"))?).map_err(|e|format!("PRE_RENAME prior decode {e:?}"))?;
        let next_stage=validate_change(&prior,&loaded,self.stage)?;
        let next_sha=sha256_hex(bytes);
        let temp=self.identity.save.with_extension("mlc-tmp");
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|format!("PRE_RENAME temp {e}"))?;
        let result=(||{f.write_all(bytes).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;drop(f);
            self.recheck(true).map_err(|e|format!("stale {e:?}"))?;
            if read(&temp,MAX_SAVE).map_err(|e|format!("{e:?}"))?!=bytes{return Err("temp bytes changed".into());}
            fs::rename(&temp,&self.identity.save).map_err(|e|e.to_string())?;Ok::<(),String>(())
        })();
        if let Err(e)=result{if real(&temp,false).is_ok()&&read(&temp,MAX_SAVE).is_ok_and(|b|b==bytes){let _=fs::remove_file(&temp);}return Err(format!("PRE_RENAME {e}"));}
        // After atomic replacement we must not attempt to recover the old file.
        // On Unix sync the directory entry; Windows std::fs::rename is the
        // same-directory OS replacement, verified by cold exact readers.
        #[cfg(unix)]
        fs::File::open(self.identity.save.parent().unwrap()).and_then(|f|f.sync_all()).map_err(|e|format!("POST_RENAME directory sync {e}"))?;
        let saved=read(&self.identity.save,MAX_SAVE).map_err(|e|format!("POST_RENAME read {e:?}"))?;
        let cold=decode(&saved).map_err(|e|format!("POST_RENAME native {e:?}"))?;
        if saved!=bytes||cold.maps!=loaded.maps||cold.game.world.native_clock!=loaded.game.world.native_clock||cold.game.player!=loaded.game.player{return Err("POST_RENAME cold mismatch".into());}
        self.observed_sha=next_sha;self.stage=next_stage;
        self.recheck(false).map_err(|e|format!("POST_RENAME scope {e:?}"))?;Ok(())
    }
}
fn validate_change(prior:&NativeLoaded,loaded:&NativeLoaded,expected_stage:u8)->Result<u8,String>{
        let old=prior.game.world.native_clock.ok_or("PRE_RENAME old clock")?;
        let next=loaded.game.world.native_clock.ok_or("PRE_RENAME new clock")?;
        let prior_stage=carrier::mlc_stage(&prior.game.player.as_ref().ok_or("PRE_RENAME prior player")?.survival.inventory,&prior.maps,&prior.registry,prior.ids).map_err(|_|"PRE_RENAME prior stage")?;
        let next_stage=carrier::mlc_stage(&loaded.game.player.as_ref().ok_or("PRE_RENAME next player")?.survival.inventory,&loaded.maps,&loaded.registry,loaded.ids).map_err(|_|"PRE_RENAME next stage")?;
        if prior_stage!=expected_stage||next_stage<prior_stage||next_stage>prior_stage+1
            ||next.simulated_ticks()<old.simulated_ticks()||next.day_ticks()<old.day_ticks(){return Err("PRE_RENAME nonmonotonic stage or clock".into());}
        if prior_stage==2{
            let id=prior.maps.id_from_value(0).ok_or("PRE_RENAME old map")?;
            let old_pixels=prior.maps.get(id).ok_or("PRE_RENAME old pixels")?.colors();
            let new_pixels=loaded.maps.get(id).ok_or("PRE_RENAME new pixels")?.colors();
            if old_pixels.iter().zip(new_pixels).any(|(&a,&b)|a!=0&&a!=b){return Err("PRE_RENAME nonmonotonic map".into());}
        }
        Ok(next_stage)
}
pub fn run_app(cap:Capability)->Result<(),String>{crate::render::map_app_readonly::run(cap)}
#[cfg(test)]
pub(crate) fn author_registry()->Result<(ItemRegistry,MapItemIds,RegistryPermit),Error>{registry()}
pub fn author_witness(kind:&str)->Result<Vec<u8>,String>{
    let(r,i,p)=registry().map_err(|e|format!("{e:?}"))?;
    let(plain,n,b,s)=carrier::mlc_author_fixture(&r,i,&p).map_err(|e|format!("{e:?}"))?;
    match kind{"plain"=>Ok(plain),"native"=>Ok(n),"outer"=>Ok(b),"stripped"=>Ok(s),_=>Err("single disposable witness only".into())}
}
pub fn inspect_witness(kind:&str,bytes:&[u8])->Result<Vec<u8>,String>{
    let(r,i,p)=registry().map_err(|e|format!("{e:?}"))?;
    let(n,s)=carrier::mlc_witnesses(bytes,&r,i,&p).map_err(|e|format!("{e:?}"))?;
    match kind{"native"=>Ok(n),"stripped"=>Ok(s),_=>Err("validated MLC projection only".into())}
}

#[cfg(test)]
#[test]
fn mlc_stage_transition_refusal_and_native_projection(){
    use crate::item::{ItemStack,ITEM_PAPER};
    use crate::cartography_item_carrier::{self as native,MapHand,MapDelivery,EmptyMapUse};
    use std::collections::HashMap;
    let initial=author_witness("outer").unwrap();let a=decode(&initial).unwrap();
    let mut p=a.game.player.as_ref().unwrap().clone();let mut maps=MapStore::default();
    let mut stage_bytes=Vec::new();
    // Test-only states for transition/codec refusal, never App or GUI admission.
    p.survival.inventory.slots[0]=Some(ItemStack::new(&a.registry,a.ids.empty,1));p.survival.inventory.slots[2]=None;
    for stage in [1u8,2]{
        if stage==2{
            let mut off=None;
            assert!(matches!(native::use_empty_map(&mut maps,&a.registry,a.ids,&mut p.survival.inventory,&mut off,MapHand::Main,false,false,-63,2,crate::dimension::Dimension::Overworld).unwrap(),EmptyMapUse::ServerConsume{map_id,delivery:MapDelivery::Hand}if map_id.value()==0));
        }
        let projection=carrier::mlc_project(&a.game.world,&p,&HashMap::new(),&[],&maps,&a.registry,a.ids).unwrap();
        let raw=save::game_to_bytes(&a.game.world,Some(&projection.player),&HashMap::new());
        let outer=projection.encode_live(&raw,&maps,&a.registry,a.ids).unwrap();
        let reopened=decode(&outer).unwrap();
        assert_eq!(reopened.game.player.as_ref(),Some(&p));assert_eq!(reopened.maps,maps);
        let stripped=carrier::stripped_projection(&outer).unwrap();
        assert!(save::game_from_bytes(&outer).is_err()&&save::game_from_bytes(&stripped).is_err());
        stage_bytes.push(outer);
    }
    let b=decode(&stage_bytes[0]).unwrap();let c=decode(&stage_bytes[1]).unwrap();
    assert_eq!(validate_change(&a,&a,0).unwrap(),0);
    assert_eq!(validate_change(&a,&b,0).unwrap(),1);
    assert_eq!(validate_change(&b,&c,1).unwrap(),2);
    assert_eq!(validate_change(&c,&c,2).unwrap(),2);
    assert!(validate_change(&a,&c,0).is_err()&&validate_change(&b,&a,1).is_err()&&validate_change(&c,&b,2).is_err()&&validate_change(&c,&a,2).is_err()&&validate_change(&a,&b,1).is_err());
    let mut wrong=p.clone();wrong.survival.inventory.slots[2]=Some(ItemStack::new(&a.registry,ITEM_PAPER,1));
    assert!(carrier::mlc_project(&a.game.world,&wrong,&HashMap::new(),&[],&maps,&a.registry,a.ids).is_err());
    println!("MLC_STAGE_CODEC_OK canonical=3 atomic_transition_guard=1 skip_reverse_stale_refused=5 extra_stock_refused=1 ordinary_outer_stripped_refused=4");
}
