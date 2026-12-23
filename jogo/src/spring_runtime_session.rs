//! QA de processo real: escopo isolado, nunca App/menu/mundo comum.
use crate::{chunk::{Chunk,ChunkPos},jobs::{GenerationPool,StreamGeneration},
    spring_runtime::{Identity,Event,PROVIDER_RECIPE},spring_pilot::{prepare_new_world,Producer},
    world::World,updater::sha256_hex,math::IVec3,block::{STONE,DIRT}};
use std::{fs,path::{Path,PathBuf},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
pub const ROOT_NAME:&str="mundo-nascentes-runtime-piloto";
pub const FLAG:&str="TECHCRAFT_NASCENTES_RUNTIME_SESSION";
const MARKER_NAME:&str="runtime-nascentes.qa";
const MAX_EXE_BYTES:u64=128*1024*1024;
#[derive(Debug,PartialEq,Eq)]
pub enum ScopeError{Flags,Path,Links,Updater,Marker,Occupied,Io,Changed}
#[derive(Debug,PartialEq,Eq)]
pub enum ProbeError{Scope(ScopeError),Preparation,Identity,Channel,Timeout,Proof,WrongEvent,Abort}
impl From<ScopeError> for ProbeError{fn from(e:ScopeError)->Self{Self::Scope(e)}}
#[derive(Clone,Copy)]
struct Flags{pilot:bool,probe:bool,updater_off:bool,conflicting:bool}
impl Flags{
    fn process()->Self{
        let on=|name|std::env::var_os(name).as_deref()==Some(std::ffi::OsStr::new("1"));
        Self{pilot:on("TECHCRAFT_NASCENTES_NOVO_MUNDO"),probe:on(FLAG),
            updater_off:std::env::var_os("TECHCRAFT_UPDATE_URL").as_deref()==Some(std::ffi::OsStr::new("off")),
            conflicting:std::env::vars_os().any(|(k,v)|k.to_string_lossy().starts_with("TECHCRAFT_QA_")&&!v.is_empty())
            ||["TECHCRAFT_END_NAVIO_NOVOS_MUNDOS","TECHCRAFT_END_NAVIO_EXIGIR"].iter().any(|k|std::env::var_os(k).is_some_and(|v|!v.is_empty()))}
    }
    fn valid(self)->bool{self.pilot&&self.probe&&self.updater_off&&!self.conflicting}
}
fn linked(m:&fs::Metadata)->bool{
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;m.file_type().is_symlink()||m.file_attributes()&0x400!=0}
    #[cfg(not(windows))]{m.file_type().is_symlink()}
}
fn real(path:&Path,dir:bool)->Result<(),ScopeError>{
    let m=path.symlink_metadata().map_err(|_|ScopeError::Path)?;
    if linked(&m){return Err(ScopeError::Links);}
    if (dir&&!m.is_dir())||(!dir&&!m.is_file()){return Err(ScopeError::Path);}Ok(())
}
fn read_small(path:&Path,max:u64)->Result<Vec<u8>,ScopeError>{
    real(path,false)?;
    if fs::metadata(path).map_err(|_|ScopeError::Io)?.len()>max{return Err(ScopeError::Path);}
    let bytes=fs::read(path).map_err(|_|ScopeError::Io)?;
    if bytes.len()as u64>max{return Err(ScopeError::Path);}Ok(bytes)
}
fn marker_text(exe_digest:&str)->String{
    format!("TC_SPRING_RUNTIME_VOLATILE_V1\nrecipe={}\nexe_sha256={exe_digest}",std::str::from_utf8(&PROVIDER_RECIPE).unwrap())
}
fn marker_normalized(raw:&[u8])->Result<String,ScopeError>{
    let s=std::str::from_utf8(raw).map_err(|_|ScopeError::Marker)?.replace("\r\n","\n");
    Ok(s.strip_suffix('\n').unwrap_or(&s).to_owned())
}
struct Scope{exe:PathBuf,root:PathBuf,worlds:PathBuf,marker:Vec<u8>,exe_digest:String}
impl Scope{
    fn validate(exe:&Path,cwd:&Path,flags:Flags)->Result<Self,ScopeError>{
        if !flags.valid(){return Err(ScopeError::Flags);}
        real(exe,false)?;real(cwd,true)?;
        let exe=exe.canonicalize().map_err(|_|ScopeError::Path)?;
        let package=exe.parent().ok_or(ScopeError::Path)?;
        let root=package.join(ROOT_NAME);real(&root,true)?;
        if cwd.canonicalize().map_err(|_|ScopeError::Path)?!=root.canonicalize().map_err(|_|ScopeError::Path)?{return Err(ScopeError::Path);}
        let worlds=root.join("mundos");real(&worlds,true)?;
        if worlds.canonicalize().map_err(|_|ScopeError::Path)?!=root.canonicalize().map_err(|_|ScopeError::Path)?.join("mundos"){return Err(ScopeError::Links);}
        if fs::read_dir(&worlds).map_err(|_|ScopeError::Io)?.next().is_some(){return Err(ScopeError::Occupied);}
        let updater=read_small(&root.join("atualizador.txt"),64)?;
        if std::str::from_utf8(&updater).map_err(|_|ScopeError::Updater)?.trim()!="off"{return Err(ScopeError::Updater);}
        let marker=read_small(&root.join(MARKER_NAME),512)?;
        let exe_digest=sha256_hex(&read_small(&exe,MAX_EXE_BYTES)?);
        if marker_normalized(&marker)?!=marker_text(&exe_digest){return Err(ScopeError::Marker);}
        Ok(Self{exe,root,worlds,marker,exe_digest})
    }
    fn from_process()->Result<Self,ScopeError>{
        Self::validate(&std::env::current_exe().map_err(|_|ScopeError::Path)?,
            &std::env::current_dir().map_err(|_|ScopeError::Path)?,Flags::process())
    }
    fn recheck(&self)->Result<(),ScopeError>{
        let other=Self::from_process()?;
        if self.exe!=other.exe||self.root!=other.root||self.worlds!=other.worlds
            ||self.marker!=other.marker||self.exe_digest!=other.exe_digest{return Err(ScopeError::Changed);}
        Ok(())
    }
}
fn session_identity(scope:&Scope,seed:u64)->Result<Identity,ProbeError>{
    let time=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|ProbeError::Identity)?.as_nanos();
    let bytes=format!("{}|{}|{}|{time}|{seed}",scope.root.display(),scope.exe_digest,std::process::id());
    let digest=sha256_hex(bytes.as_bytes());
    let world=u128::from_str_radix(&digest[..32],16).map_err(|_|ProbeError::Identity)?;
    if world==0{return Err(ProbeError::Identity);}
    Ok(Identity{world,seed,profile_epoch:1,recipe:PROVIDER_RECIPE})
}
fn wait_event(pool:&mut GenerationPool,deadline:Instant)->Result<Event,ProbeError>{
    loop{
        if Instant::now()>=deadline{return Err(ProbeError::Timeout);}
        if let Some(event)=pool.try_recv_stream(){return match event{
            StreamGeneration::Spring(e)=>Ok(e),StreamGeneration::Standard(..)=>Err(ProbeError::WrongEvent)
        };}
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn submit(pool:&mut GenerationPool,seed:u64,pos:ChunkPos,deadline:Instant)->Result<Event,ProbeError>{
    if pool.submit_spring(seed,pos)!=Some(true){return Err(ProbeError::Channel);}
    wait_event(pool,deadline)
}
fn ready(event:Event,pos:ChunkPos)->Result<Chunk,ProbeError>{
    match event{Event::Ready(c)if c.pos==pos=>Ok(c),_=>Err(ProbeError::WrongEvent)}
}
fn same(a:&Chunk,b:&Chunk)->bool{
    a.pos==b.pos&&a.blocks()==b.blocks()&&a.sky_light()==b.sky_light()&&a.block_light()==b.block_light()
}
pub fn run_process_probe(seed:u64,abort:bool)->Result<(),ProbeError>{
    let scope=Scope::from_process()?;
    let identity=session_identity(&scope,seed)?;
    let initial=prepare_new_world(seed).map_err(|_|ProbeError::Preparation)?;
    scope.recheck()?;
    let spawn=initial.spawn();let center=ChunkPos::from_world(spawn.0,spawn.2);
    let east=center.offset(5,0);let west=center.offset(-5,0);
    let expected=initial.initial_chunks().iter().find(|c|c.pos==center).ok_or(ProbeError::Preparation)?.clone();
    let (producer,first)=Producer::new(identity,initial).ok_or(ProbeError::Proof)?;
    let (mut pool,publisher)=GenerationPool::with_runtime_probe(first,1,producer.demand(),center,east).ok_or(ProbeError::Channel)?;
    let mut world=World::new(seed);let deadline=Instant::now()+Duration::from_secs(180);
    let first=ready(submit(&mut pool,seed,center,deadline)?,center)?;
    if !same(&first,&expected)||!world.insert_generated_chunk(first){return Err(ProbeError::WrongEvent);}
    if !matches!(submit(&mut pool,seed,west,deadline)?,Event::Veto(p)if p==west){return Err(ProbeError::WrongEvent);}
    if !matches!(submit(&mut pool,seed,east,deadline)?,Event::Pending(p)if p==east)||world.contains_chunk(east){return Err(ProbeError::WrongEvent);}
    if abort{
        producer.cancel();
        if producer.take(identity).is_some()||world.contains_chunk(east){return Err(ProbeError::Abort);}
        drop(pool);drop(producer);scope.recheck()?;
        println!("SPRING_S2_PROCESS_ABORT_OK ready=1 pending=1 veto=1 cancelled=1 no_files=1");return Ok(());
    }
    let produced=loop{
        if Instant::now()>=deadline{return Err(ProbeError::Timeout);}
        if let Some(produced)=producer.take(identity){break produced;}
        std::thread::sleep(Duration::from_millis(5));
    };
    scope.recheck()?;
    if !produced.publish(&publisher)||!matches!(wait_event(&mut pool,deadline)?,Event::Published){return Err(ProbeError::Proof);}
    let next=submit(&mut pool,seed,east,deadline)?;
    if !produced.ready{
        if !matches!(next,Event::Veto(p)if p==east)||world.contains_chunk(east){return Err(ProbeError::WrongEvent);}
        scope.recheck()?;println!("SPRING_S2_PROCESS_VETO_OK ready=1 pending=1 veto=2 fallback=0 no_files=1");return Ok(());
    }
    let next=ready(next,east)?;let cold=next.clone();
    if !world.insert_generated_chunk(next)||world.remove_chunk(east).is_none(){return Err(ProbeError::WrongEvent);}
    let next=ready(submit(&mut pool,seed,east,deadline)?,east)?;
    if !same(&next,&cold)||!world.insert_generated_chunk(next){return Err(ProbeError::WrongEvent);}
    let (x,z)=center.origin();let edited=IVec3::new(x+8,250,z+8);
    let replacement=if world.get_block(edited)==STONE{DIRT}else{STONE};
    world.set_block_quiet(edited,replacement);
    let again=ready(submit(&mut pool,seed,center,deadline)?,center)?;
    if world.insert_generated_chunk(again)||world.get_block(edited)!=replacement||world.contains_chunk(west)||world.chunk_count()!=2
        ||pool.in_flight()!=0||producer.stats().0!=1{return Err(ProbeError::WrongEvent);}
    drop(pool);drop(producer);scope.recheck()?;
    println!("SPRING_S2_PROCESS_OK ready=2 pending=1 veto=1 cold_exact=1 edit_wins=1 proof_jobs=1 chunks=2 fallback=0 no_files=1 probe_ms={:.3}",produced.proof_ms);
    Ok(())
}

// Processo S3: identidade esperada fora do envelope, slot descartável
// criado uma vez; reaberturas são leituras e reprovam pending interrompido.
#[cfg(feature="qa-spring-runtime-persistence")]
pub fn run_persistence_probe(seed:u64,world_id:u128,operation:&str)->Result<(),String>{
    use crate::{block::{AIR,WATER,DEEPSLATE},spring_pilot::Restore};
    use std::io::Write;
    let scope=Scope::from_process().map_err(|e|format!("Scope({e:?})"))?;
    let identity=Identity{world:world_id,seed,profile_epoch:1,recipe:PROVIDER_RECIPE};
    let advance=matches!(operation,"advance-full"|"abort-advance-full");
    let advanced=operation=="restore-advanced";
    let full=matches!(operation,"create-full"|"restore-full")||advance||advanced;
    if world_id==0||!(full||matches!(operation,"create"|"restore")){return Err("Identity".into());}
    let id_file=scope.root.join("runtime-world.id");
    let flavor=if full{"TC_SPRING_RUNTIME_PERSIST_FULL_V1"}else{"TC_SPRING_RUNTIME_PERSIST_V1"};
    let expected=format!("{flavor}\nrecipe={}\nexe_sha256={}\nworld={world_id:032x}\nseed={seed}\nepoch=1",std::str::from_utf8(&PROVIDER_RECIPE).unwrap(),scope.exe_digest);
    let slot=scope.root.join(if full{"world.full.spr3"}else{"world.spr3"});
    let pending=scope.root.join(if full{"world.full.spr3.pending"}else{"world.spr3.pending"});
    let recheck=||->Result<(),String>{
        scope.recheck().map_err(|e|format!("Scope({e:?})"))?;
        let raw=read_small(&id_file,512).map_err(|e|format!("Identity({e:?})"))?;
        if marker_normalized(&raw).map_err(|_|"Identity".to_owned())?!=expected{return Err("Identity".into());}Ok(())
    };
    recheck()?;
    let absent=|p:&Path|matches!(p.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound);
    if !absent(&pending){return Err("Pending".into());}
    let deadline=Instant::now()+Duration::from_secs(180);
    if matches!(operation,"create"|"create-full"){
        if !absent(&slot){return Err("Occupied".into());}
        let initial=prepare_new_world(seed).map_err(|_|"Preparation".to_owned())?;
        let sources:Vec<_>=initial.written_blocks().iter().filter_map(|&(x,y,z,b,a)|
            (matches!(b,STONE|DEEPSLATE)&&a==WATER).then_some(IVec3::new(x,y,z))).collect();
        if sources.is_empty(){return Err("NoSources".into());}
        let spawn=initial.spawn();let center=ChunkPos::from_world(spawn.0,spawn.2);let east=center.offset(5,0);
        let mut world=World::new(seed);
        for chunk in initial.initial_chunks(){if !world.insert_generated_chunk(chunk.clone()){return Err("Initial".into());}}
        for &p in &sources{if world.set_block(p,AIR)!=WATER{return Err("Edit".into());}}
        let (producer,first)=Producer::new(identity,initial).ok_or("Producer")?;
        let (mut pool,publisher)=GenerationPool::with_runtime_probe(first,1,producer.demand(),center,east).ok_or("Pool")?;
        if !matches!(submit(&mut pool,seed,east,deadline).map_err(|_|"Request")?,Event::Pending(p)if p==east){return Err("PendingEvent".into());}
        let produced=loop{if Instant::now()>=deadline{return Err("Timeout".into());}
            if let Some(result)=producer.take(identity){break result;}std::thread::sleep(Duration::from_millis(5));};
        if !produced.ready||!produced.publish(&publisher)||!matches!(wait_event(&mut pool,deadline).map_err(|_|"Publish")?,Event::Published){return Err("Proof".into());}
        if sources.iter().any(|&p|world.get_block(p)!=AIR)||world.contains_chunk(east){return Err("Precedence".into());}
        let raw=if full{
            let payload=full_fixture(&mut world,spawn)?;
            let hash=sha256_hex(&payload);
            let bytes=produced.pack_full_game(&payload).ok_or("FullPack")?;
            println!("SPRING_S4_PAYLOAD_CREATED bytes={} sha256={hash}",payload.len());
            bytes
        }else{produced.pack(&world).ok_or("Pack")?};
        drop(pool);drop(producer);recheck()?;
        if !absent(&slot)||!absent(&pending){return Err("Occupied".into());}
        let mut fd=fs::OpenOptions::new().write(true).create_new(true).open(&pending).map_err(|_|"Pending")?;
        fd.write_all(&raw).and_then(|_|fd.sync_all()).map_err(|_|"Write")?;drop(fd);
        recheck()?;
        // Um único writer cooperativo; não é proteção contra writer hostil.
        if !absent(&slot){return Err("Occupied".into());}
        fs::rename(&pending,&slot).map_err(|_|"Publish")?;
        recheck()?;
        println!("SPRING_S3_CREATE_OK sources_removed={} pending=1 ready=1 bytes={} sha256={} worlds_empty=1 proof_ms={:.3}",sources.len(),raw.len(),sha256_hex(&raw),produced.proof_ms);
        return Ok(());
    }
    let raw=read_small(&slot,34*1024*1024).map_err(|e|format!("Slot({e:?})"))?;
    let digest=sha256_hex(&raw);
    let mut restore=Restore::start(raw.clone(),identity).map_err(|e|format!("Restore({e:?})"))?;
    let mut restored=loop{if Instant::now()>=deadline{restore.cancel();return Err("Timeout".into());}
        if let Some(result)=restore.take(identity){break result.map_err(|e|format!("Restore({e:?})"))?;}
        std::thread::sleep(Duration::from_millis(5));};
    recheck()?;
    let mut full_game=None;
    if full{
        let payload=restored.verified_game_payload(&raw).ok_or("FullPayload")?;
        let game=crate::save::game_from_bytes(payload).map_err(|_|"FullDecode")?;
        verify_full_fixture(&game,seed,advanced)?;
        if crate::save::world_to_bytes(&game.world)!=crate::save::world_to_bytes(&restored.world){return Err("FullWorld".into());}
        println!("SPRING_S4_PAYLOAD_REOPEN_OK player=1 inventory=2 exp={} drops=1 orbs=1 inactive=2 discovery=1 bytes={} sha256={}",if advanced{30}else{27},payload.len(),sha256_hex(payload));
        full_game=Some(game);
    }else if restored.pack().as_ref()!=Some(&raw){return Err("ReopenBytes".into());}
    let center=restored.center();let east=center.offset(5,0);let west=center.offset(-5,0);
    let mut lane=restored.bounded_lane(identity,2).ok_or("Lane")?;
    let mut receive=|pos|->Result<Event,String>{
        if !lane.submit(seed,pos){return Err("Request".into());}
        loop{if Instant::now()>=deadline{return Err("Timeout".into());}
            if let Some(event)=lane.poll(){return Ok(event);}std::thread::sleep(Duration::from_millis(1));}
    };
    let mut removed=0;let mut removed_positions=Vec::new();
    let mut fluid=(advance||advanced).then(crate::fluid::FluidSystem::new);
    for dz in -2..=2{for dx in -2..=2{
        let pos=center.offset(dx,dz);
        let chunk=ready(receive(pos)?,pos).map_err(|_|"Ready")?;
        if restored.world.contains_chunk(pos){
            let natural=crate::generation::generate_chunk(seed,pos);
            let (ox,oz)=pos.origin();let n=crate::chunk::CHUNK_SIZE as usize;
            for (i,(&b,&a)) in natural.blocks().iter().zip(chunk.blocks()).enumerate(){
                if matches!(b,STONE|DEEPSLATE)&&a==WATER{
                    let p=IVec3::new(ox+(i%n)as i32,(i/(n*n))as i32,oz+(i/n%n)as i32);
                    if if advanced{crate::block::is_water(restored.world.get_block(p))}else{restored.world.get_block(p)!=AIR}{return Err("SourceResurrected".into());}
                    removed+=1;removed_positions.push(p);
                }
            }
        }
        let exists=restored.world.contains_chunk(pos);
        if restored.world.insert_generated_chunk(chunk)==exists{return Err("Precedence".into());}
        if let Some(fluid)=&mut fluid{
            if exists{fluid.notify_reopened_chunk_interior(&restored.world,pos);}
            fluid.notify_primed_chunk_border(&restored.world,pos);
        }
    }}
    if removed==0{return Err("NoEdits".into());}
    if advance||advanced{
        let fluid=fluid.as_mut().ok_or("Fluid")?;
        let mut arrived=0;let mut blocked=0;
        for dz in -2..=2{for dx in -2..=2{
            let pos=east.offset(dx,dz);let chunk=ready(receive(pos)?,pos).map_err(|_|"Ready")?;
            if restored.world.insert_generated_chunk(chunk){arrived+=1;}else{
                blocked+=1;fluid.notify_reopened_chunk_interior(&restored.world,pos);
            }
            fluid.notify_primed_chunk_border(&restored.world,pos);
        }}
        if restored.world.chunk_count()!=50||arrived+blocked!=25||!matches!(receive(west)?,Event::Veto(p)if p==west){return Err("AdvanceRegion".into());}
        let mut ticks=0;
        for _ in 0..1200{ticks+=1;fluid.tick(&mut restored.world,0.05);fluid.process_light(&mut restored.world,Some(center));
            if fluid.spring_probe_quiescent()&&fluid.light_backlog()==0{break;}}
        if !fluid.spring_probe_quiescent()||fluid.light_backlog()!=0
            ||removed_positions.iter().any(|&p|crate::block::is_water(restored.world.get_block(p))){return Err("Drain".into());}
        let (ox,oz)=east.origin();let edit=IVec3::new(ox+8,210,oz+8);
        if advanced{
            if restored.world.get_block(edit)!=crate::block::GLOWSTONE{return Err("AdvanceEdit".into());}
            recheck()?;
            if !absent(&pending)||read_small(&slot,34*1024*1024).map_err(|_|"Read")?!=raw{return Err("SlotChanged".into());}
            println!("SPRING_S5_RESTORE_ADVANCED_OK dry={removed} ticks={ticks} east_edit=1 exp=30 slot_exact=1 worlds_empty=1 sha256={digest}");
            return Ok(());
        }
        if restored.world.get_block(edit)==crate::block::GLOWSTONE{return Err("AlreadyEdited".into());}
        restored.world.set_block(edit,crate::block::GLOWSTONE);
        let mut game=full_game.take().ok_or("FullGame")?;
        game.world=std::mem::replace(&mut restored.world,World::new(seed));
        let player=game.player.as_mut().ok_or("Player")?;
        advance_player(player)?;
        let payload=encode_loaded_game(&game)?;
        let next=restored.repack_full_game(&payload).ok_or("Repack")?;
        if next==raw{return Err("Unchanged".into());}
        let decoded=crate::save::game_from_bytes(&payload).map_err(|_|"DecodeNext")?;
        verify_full_fixture(&decoded,seed,true)?;
        if decoded.world.get_block(edit)!=crate::block::GLOWSTONE{return Err("EditLost".into());}
        recheck()?;
        if !absent(&pending)||read_small(&slot,34*1024*1024).map_err(|_|"Read")?!=raw{return Err("SlotChanged".into());}
        let mut fd=fs::OpenOptions::new().write(true).create_new(true).open(&pending).map_err(|_|"Pending")?;
        fd.write_all(&next).and_then(|_|fd.sync_all()).map_err(|_|"Write")?;drop(fd);
        recheck()?;
        if read_small(&pending,34*1024*1024).map_err(|_|"ReadPending")?!=next
            ||read_small(&slot,34*1024*1024).map_err(|_|"Read")?!=raw{return Err("SlotChanged".into());}
        if operation=="abort-advance-full"{
            println!("SPRING_S5_ABORT_UPDATE_OK old_exact=1 pending=1 dry={removed} ticks={ticks} worlds_empty=1");
            return Ok(());
        }
        // Único writer cooperativo; substitui documento completo de uma vez.
        // Falha antes de rename nunca publica estado parcial; pending fica.
        fs::rename(&pending,&slot).map_err(|_|"Update")?;
        recheck()?;
        if !absent(&pending)||read_small(&slot,34*1024*1024).map_err(|_|"Read")?!=next{return Err("PublishChanged".into());}
        println!("SPRING_S5_UPDATE_OK dry={removed} ticks={ticks} east_edit=1 exp=30 old_sha256={digest} new_sha256={} worlds_empty=1",sha256_hex(&next));
        return Ok(());
    }
    let cold=ready(receive(east)?,east).map_err(|_|"Ready")?;
    if restored.world.contains_chunk(east)||!restored.world.insert_generated_chunk(cold.clone()){return Err("Cold".into());}
    restored.world.remove_chunk(east).ok_or("Cold")?;
    let again=ready(receive(east)?,east).map_err(|_|"Ready")?;
    if !same(&again,&cold)||!matches!(receive(west)?,Event::Veto(p)if p==west)||restored.world.contains_chunk(west){return Err("ColdOrVeto".into());}
    recheck()?;
    if !absent(&pending)||read_small(&slot,34*1024*1024).map_err(|_|"Read")?!=raw{return Err("SlotChanged".into());}
    println!("SPRING_S3_RESTORE_OK sources_removed={removed} cold_exact=1 veto=1 slot_unchanged=1 worlds_empty=1 sha256={digest} proof_ms={:.3}",restored.proof_ms);
    Ok(())
}

// Controle de save COMPLETO, sem janela: usa exatamente o encoder principal
// do App (inclui progresso e footers), não a projeção world_to_bytes.
// As dimensões inativas são fixtures de conteúdo, não teste de teleporte.
#[cfg(feature="qa-spring-runtime-persistence")]
fn full_player(spawn:(i32,i32,i32))->crate::save::PlayerSave{
    use crate::{item::{ItemRegistry,ItemStack,ItemName,ITEM_IRON_SWORD,ITEM_BREAD},math::Vec3,survival::SurvivalState};
    let reg=ItemRegistry::new();let mut survival=SurvivalState::new();
    let mut sword=ItemStack::new(&reg,ITEM_IRON_SWORD,1);sword.durability=Some(17);sword.name=ItemName::new("S4 controle");
    survival.inventory.slots[2]=Some(sword);
    survival.inventory.slots[14]=Some(ItemStack::new(&reg,ITEM_BREAD,7));
    survival.inventory.set_selected(2);survival.experience.add(27);survival.health=17.;survival.hunger=13.;survival.saturation=3.;
    let pos=Vec3::new(spawn.0 as f32+0.5,spawn.1 as f32,spawn.2 as f32+0.5);
    crate::save::PlayerSave::new(pos,1.25,-0.2,pos,survival)
}
#[cfg(feature="qa-spring-runtime-persistence")]
fn full_discovery()->crate::vanilla_data::recipe_discovery::DiscoverySave{
    use std::collections::{BTreeMap,BTreeSet};
    crate::vanilla_data::recipe_discovery::DiscoverySave{known:BTreeSet::from(["minecraft:stick".into()]),
        criteria:BTreeMap::from([("minecraft:recipes/misc/stick".into(),BTreeSet::from(["has_planks".into()]))])}
}
#[cfg(feature="qa-spring-runtime-persistence")]
fn full_fixture(world:&mut World,spawn:(i32,i32,i32))->Result<Vec<u8>,String>{
    use crate::{dimension::Dimension,block::{NETHERRACK,OBSIDIAN},item::{ItemRegistry,ITEM_APPLE,ItemStack},
        drops::{DroppedItem,XpOrb},math::Vec3,save::SaveExtras};
    use std::collections::HashMap;
    let player=full_player(spawn);let reg=ItemRegistry::new();
    let pos=player.pos+Vec3::new(2.,0.,0.);
    let drop=DroppedItem::new(ItemStack::new(&reg,ITEM_APPLE,3),pos,Vec3::ZERO);
    world.set_drop_records(&[drop],&reg).map_err(|_|"Drop")?;
    world.set_orb_records(&[XpOrb::new(7,pos)],).map_err(|_|"Orb")?;
    let mut nether=World::new_dimension(world.seed,Dimension::Infernal);
    let mut end=World::new_dimension(world.seed,Dimension::Final);
    nether.set_block_quiet(IVec3::new(4,100,6),NETHERRACK);
    end.set_block_quiet(IVec3::new(6,100,4),OBSIDIAN);
    let furnaces=HashMap::new();let chests=HashMap::new();let buttons=HashMap::new();
    let enchanting=HashMap::new();let anvils=HashMap::new();
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    crate::save::game_to_bytes_with_discoveries(world.seed,world,&player,&extras,&[(&nether,&extras),(&end,&extras)],
        &crate::weather::Weather::new(world.seed),None,&full_discovery()).map_err(|_|"FullEncode".into())
}
#[cfg(feature="qa-spring-runtime-persistence")]
fn verify_full_fixture(game:&crate::save::SaveGame,seed:u64,advanced:bool)->Result<(),String>{
    use crate::{dimension::Dimension,block::{NETHERRACK,OBSIDIAN},item::ITEM_APPLE,math::Vec3};
    let spawn=crate::generation::find_dry_spawn(seed).ok_or("Spawn")?;
    let mut player=full_player(spawn);
    if advanced{advance_player(&mut player)?;}
    if game.base_seed!=seed||game.dimension!=Dimension::Overworld||game.player.as_ref()!=Some(&player)
        ||game.recipe_discovery!=full_discovery()||game.others.len()!=2{return Err("FullPlayer".into());}
    let nether=game.others.iter().find(|d|d.dimension==Dimension::Infernal).ok_or("Nether")?;
    let end=game.others.iter().find(|d|d.dimension==Dimension::Final).ok_or("End")?;
    if nether.world.get_block(IVec3::new(4,100,6))!=NETHERRACK||end.world.get_block(IVec3::new(6,100,4))!=OBSIDIAN{return Err("FullDimensions".into());}
    let drops=game.world.drop_records();let orbs=game.world.orb_records();let pos=player.pos+Vec3::new(2.,0.,0.);
    if drops.len()!=1||drops[0].stack.item!=ITEM_APPLE||drops[0].stack.count!=3||drops[0].pos!=pos
        ||orbs.len()!=1||orbs[0].amount!=7||orbs[0].pos!=pos{return Err("FullGround".into());}
    Ok(())
}

#[cfg(feature="qa-spring-runtime-persistence")]
fn advance_player(player:&mut crate::save::PlayerSave)->Result<(),String>{
    use crate::item::ITEM_BREAD;
    let bread=player.survival.inventory.slots[14].as_mut().ok_or("Bread")?;
    if bread.item!=ITEM_BREAD||bread.count!=7||player.survival.experience.total!=27{return Err("PriorPlayer".into());}
    bread.count-=1;player.survival.experience.add(3);Ok(())
}
#[cfg(feature="qa-spring-runtime-persistence")]
fn encode_loaded_game(game:&crate::save::SaveGame)->Result<Vec<u8>,String>{
    use crate::save::{SaveExtras,VillageSave};
    let player=game.player.as_ref().ok_or("Player")?;
    let extras=SaveExtras{furnaces:&game.furnaces,chests:&game.chests,button_timers:&game.button_timers,
        enchanting:&game.enchanting,anvils:&game.anvils,tech:Some(&game.tech),
        village:Some(VillageSave{state:&game.village_state,mobs:&game.village_mobs}),
        endgame:Some(&game.endgame),structures:Some(&game.structures),brewing:Some(&game.brewing),
        wither:game.wither.as_ref(),beacons:Some(&game.beacons)};
    let other_extras:Vec<_>=game.others.iter().map(|d|SaveExtras{furnaces:&d.furnaces,chests:&d.chests,
        button_timers:&d.button_timers,enchanting:&d.enchanting,anvils:&d.anvils,tech:Some(&d.tech),
        village:Some(VillageSave{state:&d.village_state,mobs:&d.village_mobs}),endgame:Some(&d.endgame),
        structures:Some(&d.structures),brewing:Some(&d.brewing),wither:d.wither.as_ref(),beacons:Some(&d.beacons)}).collect();
    let others:Vec<_>=game.others.iter().zip(&other_extras).map(|(d,e)|(&d.world,e)).collect();
    crate::save::game_to_bytes_with_discoveries(game.base_seed,&game.world,player,&extras,&others,
        &game.weather,game.ecossistema.as_deref(),&game.recipe_discovery).map_err(|_|"FullEncode".into())
}
