//! Headless authenticated regional-clock prototype. No App, generator,
//! normal save, global version, frame-derived clock or natural spawns.
use crate::{chunk::ChunkPos,dimension::Dimension,phantom_attempt::{self as java,JavaWorldClock,JavaChunkOccupation},
    texpack::crc32,updater::sha256_hex,world::World};
use std::{path::{Path,PathBuf},fs,io::Write};

const ROOT_MARKER:&str="qa-regional-clock-root.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA REGIONAL CLOCK ROOT 1\n";
const SCENE:&str="qa-regional-clock-prototype";
const SCENE_MARKER:&str="regional-clock-world.txt";
const SCENE_MAGIC:&[u8]=b"TECHCRAFT QA REGIONAL CLOCK IMMUTABLE WORLD 1\n";
const NATIVE:&str="source.dvxl";
const START:&str="clock-0.rtc";
const NEXT:&str="clock-1.rtc";
const SEED:u64=0x524547494f4e414c;
const MAGIC:&[u8;8]=b"TCREGC01";
const MAX_NATIVE:u64=16*1024*1024;
const MAX_ROWS:usize=4096;
const MAX_DIM_BYTES:usize=20+MAX_ROWS*16;
const HEADER:usize=8+8+64+64+8+8;
const MAX_WIRE:usize=HEADER+3*(4+MAX_DIM_BYTES)+4;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Scope,Existing,Io,Identity,Wire,Clock}
/// One shared completed-frame authority. Both consumers use this pure plan,
/// then commit the returned remainder with their own atomic persisted state.
pub(crate) const FRAME_UNIT:u64=1_000_000_000;
const FRAME_SNAP:u64=256;
const FRAME_MAX_DT:f32=0.25;
pub(crate) fn valid_frame_remainder(remainder:u32)->bool{u64::from(remainder)<FRAME_UNIT}
pub(crate) fn plan_completed_frame(remainder:u32,dt:f32)->Result<(u8,u32),Error>{
    if !valid_frame_remainder(remainder)||!dt.is_finite()||!(0.0..=FRAME_MAX_DT).contains(&dt){return Err(Error::Clock);}
    if dt==0.0{return Ok((0,remainder));}
    let units=(f64::from(dt)*20.0*FRAME_UNIT as f64).round()as u64;
    let total=u64::from(remainder)+units;
    let mut ticks=total/FRAME_UNIT;let mut rest=total%FRAME_UNIT;
    if rest>=FRAME_UNIT-FRAME_SNAP{ticks+=1;rest=0;}
    else if ticks!=0&&rest<=FRAME_SNAP{rest=0;}
    if ticks>5{return Err(Error::Clock);}
    Ok((ticks as u8,rest as u32))
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Clock{
    global:JavaWorldClock,
    // Some history means complete evidence since NEW creation. None means
    // unknown forever until a separately authenticated migration is designed.
    occupied:[Option<JavaChunkOccupation>;3],
}
impl Clock{
    fn fresh()->Self{Self{global:JavaWorldClock::default(),occupied:std::array::from_fn(|_|Some(JavaChunkOccupation::default()))}}
    fn can_tick(&self,daylight:bool)->bool{
        self.global.simulated_ticks()!=u64::MAX&&(!daylight||self.global.day_ticks()!=u64::MAX)
    }
    /// One caller-authorized completed server tick (50 ms logical time).
    /// No real frame/world scheduler has been proven here: deliberately
    /// invalidate occupation even when the chunk happens to be resident.
    fn completed_tick_unknown_chunks(&mut self,daylight:bool)->Result<(),Error>{
        if !self.can_tick(daylight){return Err(Error::Clock);}
        self.global.advance(1,daylight);
        for state in &mut self.occupied{*state=None;}
        Ok(())
    }
    /// A confirmed sleep/daylight transition changes only day time,
    /// not server ticks or chunk occupation. The caller is the authority
    /// that a vanilla sleep was accepted; the prototype does not infer it.
    fn sleep_accepted(&mut self,daylight:bool)->Result<(),Error>{
        if daylight&&self.global.day_ticks().checked_add(24_000-self.global.day_ticks()%24_000).is_none(){return Err(Error::Clock);}
        self.global.skip_to_next_morning(daylight);Ok(())
    }
    fn phase(&self)->u8{((self.global.day_ticks()/24_000)%8)as u8}
    fn moon_brightness(&self)->f32{self.phase().abs_diff(4)as f32*0.25}
    fn inhabited(&self,dimension:Dimension,chunk:ChunkPos)->Option<u64>{self.occupied[dimension.id() as usize].as_ref()?.at(chunk,true)}
    fn regional_loaded(&self,difficulty:crate::shell::Difficulty,dimension:Dimension,chunk:ChunkPos)->Option<f32>{
        let occ=self.inhabited(dimension,chunk)?;
        Some(java::java_regional_difficulty_at(difficulty,self.global.day_ticks(),Some(occ)))
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Identity{seed:u64,native:[u8;64],scope:[u8;64]}
fn digest(data:&[u8])->[u8;64]{sha256_hex(data).as_bytes().try_into().expect("SHA256 hex length")}
fn encode(id:&Identity,clock:&Clock)->Result<Vec<u8>,Error>{
    let mut bytes=Vec::new();bytes.extend_from_slice(MAGIC);bytes.extend_from_slice(&id.seed.to_le_bytes());
    bytes.extend_from_slice(&id.native);bytes.extend_from_slice(&id.scope);
    bytes.extend_from_slice(&clock.global.day_ticks().to_le_bytes());bytes.extend_from_slice(&clock.global.simulated_ticks().to_le_bytes());
    for dim in &clock.occupied{
        let payload=match dim{None=>Vec::new(),Some(history)=>{
            let rows=history.records();if rows.len()>MAX_ROWS{return Err(Error::Wire);}
            java::encode_java_world_timing(clock.global,history).ok_or(Error::Wire)?
        }};
        bytes.extend_from_slice(&(payload.len()as u32).to_le_bytes());bytes.extend(payload);
    }
    let crc=crc32(&bytes);bytes.extend_from_slice(&crc.to_le_bytes());Ok(bytes)
}
fn decode(id:&Identity,bytes:&[u8])->Result<Clock,Error>{
    if !(HEADER+3*4+4..=MAX_WIRE).contains(&bytes.len())||bytes.get(..8)!=Some(MAGIC.as_slice()){return Err(Error::Wire);}
    let limit=bytes.len()-4;if crc32(&bytes[..limit])!=u32::from_le_bytes(bytes[limit..].try_into().unwrap()){return Err(Error::Wire);}
    if bytes[8..16]!=id.seed.to_le_bytes()||bytes[16..80]!=id.native||bytes[80..144]!=id.scope{return Err(Error::Identity);}
    let clock=JavaWorldClock::from_ticks(u64::from_le_bytes(bytes[144..152].try_into().unwrap()),u64::from_le_bytes(bytes[152..160].try_into().unwrap()));
    let mut occupied=[None,None,None];let mut at=HEADER;
    for dim in &mut occupied{
        let end=at.checked_add(4).ok_or(Error::Wire)?;let len=u32::from_le_bytes(bytes.get(at..end).ok_or(Error::Wire)?.try_into().unwrap())as usize;at=end;
        if len>MAX_DIM_BYTES{return Err(Error::Wire);}let end=at.checked_add(len).ok_or(Error::Wire)?;
        if end>limit{return Err(Error::Wire);}
        if len!=0{
            let (inner,history)=java::decode_java_world_timing(&bytes[at..end]).ok_or(Error::Wire)?;
            if inner!=clock{return Err(Error::Wire);}*dim=Some(history);
        }
        at=end;
    }
    if at!=limit{return Err(Error::Wire);}
    Ok(Clock{global:clock,occupied})
}

fn real(path:&Path,dir:bool)->bool{
    let Ok(meta)=path.symlink_metadata()else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return false;}}
    !meta.file_type().is_symlink()&&if dir{meta.is_dir()}else{meta.is_file()}
}
fn read_capped(path:&Path,cap:u64)->Result<Vec<u8>,Error>{
    if !real(path,false)||fs::metadata(path).map_err(|_|Error::Io)?.len()>cap{return Err(Error::Scope);}
    let bytes=fs::read(path).map_err(|_|Error::Io)?;if bytes.len()as u64>cap{return Err(Error::Scope);}Ok(bytes)
}
fn write_once(path:&Path,data:&[u8])->Result<(),Error>{
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|
        if e.kind()==std::io::ErrorKind::AlreadyExists{Error::Existing}else{Error::Io})?;
    if file.write_all(data).and_then(|_|file.sync_all()).is_err(){drop(file);let _=fs::remove_file(path);return Err(Error::Io);}Ok(())
}
struct Scope{root:PathBuf,dir:PathBuf}
impl Scope{
    /// Production caller uses authenticated_general_root("T") only.
    /// Private tests may exercise the same path checks in fixtures.
    fn checked(root:&Path)->Result<Self,Error>{
        if !root.is_absolute()||!real(root,true){return Err(Error::Scope);}
        let root=root.canonicalize().map_err(|_|Error::Scope)?;
        if read_capped(&root.join(ROOT_MARKER),128)?!=ROOT_MAGIC{return Err(Error::Scope);}
        let dir=root.join(SCENE);Ok(Self{root,dir})
    }
    fn identity(&self)->Result<Identity,Error>{
        if !real(&self.dir,true)||self.dir.canonicalize().map_err(|_|Error::Scope)?!=self.dir
            ||read_capped(&self.dir.join(SCENE_MARKER),128)?!=SCENE_MAGIC{return Err(Error::Scope);}
        let native=read_capped(&self.dir.join(NATIVE),MAX_NATIVE)?;
        let world=crate::save::world_from_bytes(&native).map_err(|_|Error::Identity)?;
        if world.seed!=SEED||world.dimension!=Dimension::Overworld{return Err(Error::Identity);}
        let scope=digest(self.root.to_str().ok_or(Error::Scope)?.as_bytes());
        Ok(Identity{seed:SEED,native:digest(&native),scope})
    }
    fn create(&self)->Result<Clock,Error>{
        // Entire directory must be new; interrupted preparation is not a
        // reason to initialize a clock against an existing native save.
        fs::create_dir(&self.dir).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{Error::Existing}else{Error::Io})?;
        write_once(&self.dir.join(SCENE_MARKER),SCENE_MAGIC)?;
        crate::save::save_world(&World::new(SEED),&self.dir.join(NATIVE)).map_err(|_|Error::Io)?;
        let identity=self.identity()?;let clock=Clock::fresh();write_once(&self.dir.join(START),&encode(&identity,&clock)?)?;Ok(clock)
    }
    fn open(&self,name:&str)->Result<Clock,Error>{
        if !matches!(name,START|NEXT){return Err(Error::Scope);}
        let id=self.identity()?;let clock=decode(&id,&read_capped(&self.dir.join(name),MAX_WIRE as u64)?)?;
        // Only two immutable checkpoints exist in this fixture. An otherwise
        // valid, re-CRC'd capsule must not invent a different history.
        let valid=match name{START=>clock==Clock::fresh(),NEXT=>
            clock.global==JavaWorldClock::from_ticks(48_000,37_003)&&clock.occupied.iter().all(Option::is_none),_=>false};
        valid.then_some(clock).ok_or(Error::Identity)
    }
    fn demonstrate(&self)->Result<Clock,Error>{
        let clock=self.open(START)?;if clock!=Clock::fresh(){return Err(Error::Identity);}
        if self.dir.join(NEXT).symlink_metadata().is_ok(){return Err(Error::Existing);}
        let mut clock=clock;
        // Deterministic completed-tick fixture, NOT actual game simulation.
        for _ in 0..13_000{clock.completed_tick_unknown_chunks(true)?;}
        clock.sleep_accepted(true)?;
        for _ in 0..3{clock.completed_tick_unknown_chunks(false)?;}
        for _ in 0..24_000{clock.completed_tick_unknown_chunks(true)?;}
        let id=self.identity()?;write_once(&self.dir.join(NEXT),&encode(&id,&clock)?)?;Ok(clock)
    }
}
/// Public QA entry only. It has no connection to App updates or save
/// readers, no arbitrary path argument, and cannot open an existing world.
pub fn run_authenticated(command:&str)->Result<String,Error>{
    let root=crate::launch_root::authenticated_general_root("T").ok_or(Error::Scope)?;
    let scope=Scope::checked(root)?;
    let clock=match command{"create"=>scope.create()?,"demo"=>scope.demonstrate()?,"reopen"=>scope.open(NEXT)?,_=>return Err(Error::Scope)};
    let unknown=clock.occupied.iter().filter(|s|s.is_none()).count();
    Ok(format!("REGIONAL_CLOCK_PROCESS_OK command={command} day={} simulated={} phase={} moon={} unknown_dimensions={} native_immutable=1",clock.global.day_ticks(),clock.global.simulated_ticks(),clock.phase(),clock.moon_brightness(),unknown))
}

// Complete eligible-chunk witnesses are deliberately NOT constructible in
// runtime. This adapter only tests the previously verified Java rule and
// per-dimension storage against synthetic lists, without admitting chunks.
#[cfg(test)]
mod tests{
    use super::*;
    use crate::shell::Difficulty;
    #[derive(Clone,Copy)]struct Claim{pos:ChunkPos,in_spawn_list:bool,allowed:bool}
    struct Fixture<'a>{claims:&'a [Claim],players:&'a [[f64;2]]}
    impl Clock{
        fn tick_fixture(&mut self,daylight:bool,dimensions:[Option<Fixture<'_>>;3])->Result<(),Error>{
            if !self.can_tick(daylight){return Err(Error::Clock);}
            for f in dimensions.iter().flatten(){
                if f.players.iter().flatten().any(|v|!v.is_finite()){return Err(Error::Identity);}
                let mut rows=f.claims.iter().map(|c|(c.pos.x,c.pos.z)).collect::<Vec<_>>();rows.sort_unstable();
                if rows.windows(2).any(|x|x[0]==x[1]){return Err(Error::Identity);}
            }
            self.global.advance(1,daylight);
            for (idx,fixture) in dimensions.into_iter().enumerate(){
                let Some(f)=fixture else{self.occupied[idx]=None;continue;};
                if let Some(history)=self.occupied[idx].as_mut(){
                    for c in f.claims{history.record(1,c.pos,c.in_spawn_list,c.allowed,f.players.iter().copied());}
                }
            }
            Ok(())
        }
    }
    fn fixture<'a>(claims:&'a [Claim],players:&'a [[f64;2]])->Option<Fixture<'a>>{Some(Fixture{claims,players})}
    fn id()->Identity{Identity{seed:SEED,native:digest(b"synthetic native"),scope:digest(b"synthetic scope")}}
    #[test]
    fn regional_clock_global_20hz_day_moon_and_overflow(){
        let mut clock=Clock::fresh();let origin=clock.clone();assert_eq!(clock,origin); // no authorized tick => paused
        for (phase,brightness) in [1.0,0.75,0.5,0.25,0.0,0.25,0.5,0.75].into_iter().enumerate(){
            assert_eq!(clock.phase(),phase as u8);assert_eq!(clock.moon_brightness(),brightness);
            for _ in 0..24_000{clock.completed_tick_unknown_chunks(true).unwrap();}
        }
        assert_eq!(clock.global.day_ticks(),192_000);assert_eq!(clock.global.simulated_ticks(),192_000);assert_eq!(clock.phase(),0);
        for _ in 0..20{clock.completed_tick_unknown_chunks(false).unwrap();}
        assert_eq!(clock.global.day_ticks(),192_000);assert_eq!(clock.global.simulated_ticks(),192_020);
        clock.sleep_accepted(false).unwrap();assert_eq!(clock.global.day_ticks(),192_000);
        clock.sleep_accepted(true).unwrap();assert_eq!(clock.global.day_ticks(),216_000);assert_eq!(clock.global.simulated_ticks(),192_020);
        assert!(Dimension::ALL.into_iter().all(|d|clock.inhabited(d,ChunkPos::new(0,0)).is_none()));
        let mut exhausted=Clock{global:JavaWorldClock::from_ticks(u64::MAX,u64::MAX),occupied:[None,None,None]};let before=exhausted.clone();
        assert_eq!(exhausted.completed_tick_unknown_chunks(true),Err(Error::Clock));assert_eq!(exhausted.sleep_accepted(true),Err(Error::Clock));assert_eq!(exhausted,before);
        println!("REGIONAL_CLOCK_GLOBAL_OK tick20hz=1 day24000=1 moon_phases=8 simulated=192020 sleep_only_day=1 daylight_off=1 unknown_dimensions=3 overflow=2");
    }
    #[test]
    fn regional_clock_fixture_eligibility_and_history_refusal(){
        let p=ChunkPos::new(0,0);let q=ChunkPos::new(1,0);let r=ChunkPos::new(2,0);
        let claims=[Claim{pos:p,in_spawn_list:true,allowed:true},Claim{pos:q,in_spawn_list:false,allowed:true},Claim{pos:r,in_spawn_list:true,allowed:false}];
        let mut clock=Clock::fresh();let close=[[8.,8.],[8.,9.]];
        let empty=||fixture(&[],&[]);
        clock.tick_fixture(true,[fixture(&claims,&close),empty(),empty()]).unwrap();
        assert_eq!(clock.inhabited(Dimension::Overworld,p),Some(1));assert_eq!(clock.inhabited(Dimension::Overworld,q),Some(0));assert_eq!(clock.inhabited(Dimension::Overworld,r),Some(0));
        // Exactly 128 horizontal: excluded. Just inside: admitted in Nether,
        // independent of identical Overworld x/z and without double-counting.
        clock.tick_fixture(true,[fixture(&claims,&[[136.,8.]]),fixture(&claims,&[[135.999,8.]]),empty()]).unwrap();
        assert_eq!(clock.inhabited(Dimension::Overworld,p),Some(1));assert_eq!(clock.inhabited(Dimension::Infernal,p),Some(1));assert_eq!(clock.inhabited(Dimension::Final,p),Some(0));
        let before=clock.clone();let duplicate=[claims[0],claims[0]];
        assert_eq!(clock.tick_fixture(true,[fixture(&duplicate,&close),empty(),empty()]),Err(Error::Identity));assert_eq!(clock,before);
        assert_eq!(clock.tick_fixture(true,[fixture(&claims,&[[f64::NAN,8.]]),empty(),empty()]),Err(Error::Identity));assert_eq!(clock,before);
        clock.tick_fixture(false,[None,fixture(&claims,&close),empty()]).unwrap();
        assert_eq!(clock.inhabited(Dimension::Overworld,p),None);assert_eq!(clock.inhabited(Dimension::Infernal,p),Some(2));
        clock.tick_fixture(true,[fixture(&claims,&close),empty(),empty()]).unwrap();
        assert_eq!(clock.inhabited(Dimension::Overworld,p),None);assert_eq!(clock.regional_loaded(Difficulty::Normal,Dimension::Overworld,p),None);
        assert!(clock.regional_loaded(Difficulty::Normal,Dimension::Infernal,p).is_some());
        let bytes=encode(&id(),&clock).unwrap();assert_eq!(decode(&id(),&bytes).unwrap(),clock);
        println!("REGIONAL_CLOCK_SYNTHETIC_ELIGIBILITY_OK dimensions=3 strict128=1 players_no_double=1 spawn_list=1 allowed=1 malformed=2 lost_history_irrecoverable=1 runtime_admission=0");
    }
    fn crc_fix(bytes:&mut [u8]){let n=bytes.len()-4;let crc=crc32(&bytes[..n]);bytes[n..].copy_from_slice(&crc.to_le_bytes());}
    #[test]
    fn regional_clock_capsule_strict_roundtrips_and_rejections(){
        let mut clock=Clock::fresh();clock.completed_tick_unknown_chunks(true).unwrap();let identity=id();
        let bytes=encode(&identity,&clock).unwrap();assert_eq!(decode(&identity,&bytes),Ok(clock.clone()));assert_eq!(encode(&identity,&decode(&identity,&bytes).unwrap()).unwrap(),bytes);
        for offset in [0,8,16,80,160]{let mut bad=bytes.clone();bad[offset]^=1;crc_fix(&mut bad);assert!(decode(&identity,&bad).is_err());}
        let mut bad=bytes.clone();bad[145]^=1;assert_eq!(decode(&identity,&bad),Err(Error::Wire));
        assert!(decode(&identity,&bytes[..bytes.len()-1]).is_err());let mut bad=bytes.clone();bad.extend([0]);assert!(decode(&identity,&bad).is_err());
        let mut wrong=identity.clone();wrong.scope[0]^=1;assert_eq!(decode(&wrong,&bytes),Err(Error::Identity));
        let mut wrong=identity.clone();wrong.native[0]^=1;assert_eq!(decode(&wrong,&bytes),Err(Error::Identity));
        // Known-map payload includes the shared clock. A re-CRC'd mismatch
        // must fail and not silently restore another dimension's age.
        let fresh=encode(&identity,&Clock::fresh()).unwrap();let mut bad=fresh.clone();bad[164]^=1;crc_fix(&mut bad);assert_eq!(decode(&identity,&bad),Err(Error::Wire));
        let mut bad=fresh.clone();bad[160..164].copy_from_slice(&((MAX_DIM_BYTES as u32)+1).to_le_bytes());crc_fix(&mut bad);assert_eq!(decode(&identity,&bad),Err(Error::Wire));
        println!("REGIONAL_CLOCK_WIRE_OK exact_roundtrip=1 refusals=12 source_scope_bound=1 shared_clock_checked=1 no_new_dvxl_version=1");
    }
    #[test]
    fn regional_clock_scope_private_fixture_refuses_wrong_native_and_forged_checkpoint(){
        let root=std::env::temp_dir().join(format!("tc-regional-clock-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        assert!(Scope::checked(&root).is_err());write_once(&root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
        let dir=root.join(SCENE);fs::create_dir(&dir).unwrap(); // extant world dir cannot obtain fresh clock
        let scope=Scope::checked(&root).unwrap();assert_eq!(scope.create(),Err(Error::Existing));fs::remove_dir(&dir).unwrap();
        assert_eq!(scope.create(),Ok(Clock::fresh()));let native=fs::read(dir.join(NATIVE)).unwrap();let start=fs::read(dir.join(START)).unwrap();
        assert_eq!(scope.create(),Err(Error::Existing));assert_eq!(scope.demonstrate().unwrap().global,JavaWorldClock::from_ticks(48_000,37_003));
        let original=fs::read(dir.join(NEXT)).unwrap();assert_eq!(scope.demonstrate(),Err(Error::Existing));
        assert_eq!(scope.open(NEXT).unwrap().global,JavaWorldClock::from_ticks(48_000,37_003));
        // Well-formed but different tick state, including fresh valid CRC.
        let mut forged=scope.open(NEXT).unwrap();forged.completed_tick_unknown_chunks(true).unwrap();
        fs::write(dir.join(NEXT),encode(&scope.identity().unwrap(),&forged).unwrap()).unwrap();
        assert_eq!(scope.open(NEXT),Err(Error::Identity));fs::write(dir.join(NEXT),&original).unwrap();
        // Same seed, valid native world, different terrain: the digest binds
        // the actual source, not merely the seed or marker.
        let mut changed=World::new(SEED);changed.set_block_quiet(crate::math::IVec3::new(8,150,8),crate::block::STONE);
        let changed_bytes=crate::save::world_to_bytes(&changed);assert_ne!(changed_bytes,native);
        fs::write(dir.join(NATIVE),&changed_bytes).unwrap();assert_eq!(scope.open(NEXT),Err(Error::Identity));
        fs::write(dir.join(NATIVE),&native).unwrap();assert_eq!(scope.open(NEXT).unwrap().global,JavaWorldClock::from_ticks(48_000,37_003));
        assert_eq!(fs::read(dir.join(START)).unwrap(),start);assert_eq!(fs::read(dir.join(NEXT)).unwrap(),original);
        fs::remove_dir_all(root).unwrap();
        println!("REGIONAL_CLOCK_SCOPE_FIXTURE_OK existing_refused=2 duplicate_demo=1 wrong_marker=1 same_seed_different_native=1 valid_crc_invented_history=1 native_source_restored=1");
    }
    #[test]
    fn regional_clock_cost_diagnostic_no_frame_claim(){
        let mut measurements=Vec::new();let mut clock=Clock::fresh();
        for _ in 0..31{let now=std::time::Instant::now();for _ in 0..20_000{std::hint::black_box(&mut clock).completed_tick_unknown_chunks(true).unwrap();}
            measurements.push(now.elapsed().as_nanos() as f64/20_000.);}
        assert_eq!(clock.global.simulated_ticks(),620_000);measurements.sort_by(|a,b|a.total_cmp(b));
        println!("REGIONAL_CLOCK_CPU_PROXY_OK ticks=620000 batches=31 p50_ns={:.2} p95_ns={:.2} fps_claim=0",measurements[15],measurements[29]);
    }
}

/// The bridge owns a logical clock for one signed App world only. It
/// does not claim that the other frame-driven subsystems completed Java
/// server ticks; it is a future owner candidate, not their scheduler.
#[cfg(feature="render")]
pub(crate) mod app{
    use super::*;
    pub const SEED:u64=910122;
    pub const SLUG:&str="qa-relogio-regional-app";
    pub const ROOT_MARKER:&str="qa-regional-app-root.txt";
    pub const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA REGIONAL APP ROOT 1\n";
    const WORLD_MARKER:&str="qa-regional-app-world.txt";
    const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA REGIONAL APP NEW WORLD 1\n";
    const CAPSULE:&str="regional-app.rtc";
    const CAPSULE_TMP:&str="regional-app.rtc.tmp";
    const NATIVE_TMP:&str="regional-app.rollback.tmp";
    const APP_MAGIC:&[u8;8]=b"TCREGAPP";
    const MAX_SAVE:u64=64*1024*1024; // isolated QA only, never frame IO
    #[derive(Clone,Debug,PartialEq,Eq)]
    struct Snapshot{clock:Clock,remainder:u32}
    impl Snapshot{
        fn fresh()->Self{Self{clock:Clock::fresh(),remainder:0}}
        fn frame(&mut self,dt:f32)->Result<u8,Error>{
            let (ticks,rest)=plan_completed_frame(self.remainder,dt)?;
            let count=u64::from(ticks);
            if self.clock.global.simulated_ticks().checked_add(count).is_none()
                ||self.clock.global.day_ticks().checked_add(count).is_none(){return Err(Error::Clock);}
            for _ in 0..ticks{self.clock.completed_tick_unknown_chunks(true)?;}
            self.remainder=rest;Ok(ticks)
        }
        fn sleep(&mut self)->Result<(),Error>{self.clock.sleep_accepted(true)}
        fn valid(&self)->bool{
            let sim=self.clock.global.simulated_ticks();let day=self.clock.global.day_ticks();
            valid_frame_remainder(self.remainder)&&day>=sim&&if sim==0{
                self.clock.occupied.iter().all(|h|h.as_ref().is_some_and(|h|h.records().is_empty()))
            }else{self.clock.occupied.iter().all(Option::is_none)}
        }
    }
    fn pack(id:&Identity,s:&Snapshot)->Result<Vec<u8>,Error>{
        if !s.valid(){return Err(Error::Wire);}
        let inner=encode(id,&s.clock)?;let mut out=Vec::with_capacity(16+inner.len()+4);
        out.extend_from_slice(APP_MAGIC);out.extend_from_slice(&s.remainder.to_le_bytes());out.extend_from_slice(&(inner.len()as u32).to_le_bytes());out.extend(inner);
        let crc=crc32(&out);out.extend_from_slice(&crc.to_le_bytes());Ok(out)
    }
    fn unpack(id:&Identity,raw:&[u8])->Result<Snapshot,Error>{
        if !(20..=MAX_WIRE+20).contains(&raw.len())||raw.get(..8)!=Some(APP_MAGIC.as_slice()){return Err(Error::Wire);}
        let n=raw.len()-4;if crc32(&raw[..n])!=u32::from_le_bytes(raw[n..].try_into().unwrap()){return Err(Error::Wire);}
        let rem=u32::from_le_bytes(raw[8..12].try_into().unwrap());let count=u32::from_le_bytes(raw[12..16].try_into().unwrap())as usize;
        if count!=n-16{return Err(Error::Wire);}
        let snap=Snapshot{clock:decode(id,&raw[16..n])?,remainder:rem};snap.valid().then_some(snap).ok_or(Error::Wire)
    }
    fn replace(path:&Path,tmp:&Path,bytes:&[u8])->Result<(),Error>{
        write_once(tmp,bytes)?;
        if fs::rename(tmp,path).is_err(){let _=fs::remove_file(tmp);return Err(Error::Io);}Ok(())
    }
    fn checked(root:&Path,path:&Path)->Result<PathBuf,Error>{
        if !root.is_absolute()||!real(root,true)||read_capped(&root.join(ROOT_MARKER),128)?!=ROOT_MAGIC{return Err(Error::Scope);}
        let root=root.canonicalize().map_err(|_|Error::Scope)?;let worlds=root.join("mundos");let dir=worlds.join(SLUG);
        let actual=path.parent().ok_or(Error::Scope)?;
        if path.file_name().and_then(|s|s.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)||!real(&worlds,true)||!real(&dir,true)||!real(actual,true)
            ||actual.canonicalize().map_err(|_|Error::Scope)?!=dir{return Err(Error::Scope);}
        Ok(dir)
    }
    fn identity(dir:&Path,native:&[u8])->Result<Identity,Error>{
        let loaded=crate::save::game_from_bytes(native).map_err(|_|Error::Identity)?;
        if loaded.base_seed!=SEED||loaded.player.is_none()||loaded.world.seed!=loaded.world.dimension.seed_for(SEED){return Err(Error::Identity);}
        Ok(Identity{seed:SEED,native:digest(native),scope:digest(dir.to_str().ok_or(Error::Scope)?.as_bytes())})
    }
    pub(crate) struct Session{root:PathBuf,dir:PathBuf,path:PathBuf,snapshot:Snapshot,last:Option<([u8;64],[u8;64])>,valid:bool}
    impl Session{
        pub(crate) fn begin(root:&Path,path:&Path)->Result<Self,Error>{
            let dir=checked(root,path)?;
            if path.symlink_metadata().is_ok()||dir.join(CAPSULE).symlink_metadata().is_ok()||dir.join(CAPSULE_TMP).symlink_metadata().is_ok(){return Err(Error::Existing);}
            write_once(&dir.join(WORLD_MARKER),WORLD_MAGIC)?;
            Ok(Self{root:root.to_owned(),dir,path:path.to_owned(),snapshot:Snapshot::fresh(),last:None,valid:true})
        }
        pub(crate) fn open(root:&Path,path:&Path)->Result<Self,Error>{
            let dir=checked(root,path)?;
            if read_capped(&dir.join(WORLD_MARKER),128)?!=WORLD_MAGIC{return Err(Error::Scope);}
            if dir.join(CAPSULE_TMP).symlink_metadata().is_ok()||dir.join(NATIVE_TMP).symlink_metadata().is_ok(){return Err(Error::Existing);}
            let native=read_capped(path,MAX_SAVE)?;let id=identity(&dir,&native)?;let bytes=read_capped(&dir.join(CAPSULE),(MAX_WIRE+20)as u64)?;
            let snapshot=unpack(&id,&bytes)?;let last=Some((id.native,digest(&bytes)));
            Ok(Self{root:root.to_owned(),dir,path:path.to_owned(),snapshot,last,valid:true})
        }
        pub(crate) fn matches(&self,path:&Path,base_seed:u64,world:&World)->bool{
            self.path==path&&SEED==base_seed&&world.seed==world.dimension.seed_for(SEED)
        }
        pub(crate) fn completed_frame(&mut self,dt:f32)->Result<u8,Error>{
            if !self.valid{return Err(Error::Clock);}
            let result=self.snapshot.frame(dt);if result.is_err(){self.valid=false;}result
        }
        pub(crate) fn accepted_sleep(&mut self){if self.valid&&self.snapshot.sleep().is_err(){self.valid=false;}}
        pub(crate) fn preflight(&self)->Result<Option<Vec<u8>>,Error>{
            if !self.valid||checked(&self.root,&self.path)?!=self.dir||read_capped(&self.dir.join(WORLD_MARKER),128)?!=WORLD_MAGIC{return Err(Error::Scope);}
            if self.dir.join(CAPSULE_TMP).symlink_metadata().is_ok()||self.dir.join(NATIVE_TMP).symlink_metadata().is_ok(){return Err(Error::Existing);}
            match self.last{
                None=>{if self.path.symlink_metadata().is_ok()||self.dir.join(CAPSULE).symlink_metadata().is_ok(){return Err(Error::Existing);}Ok(None)}
                Some((native_hash,cap_hash))=>{
                    let native=read_capped(&self.path,MAX_SAVE)?;let capsule=read_capped(&self.dir.join(CAPSULE),(MAX_WIRE+20)as u64)?;
                    if digest(&native)!=native_hash||digest(&capsule)!=cap_hash{return Err(Error::Identity);}Ok(Some(native))
                }
            }
        }
        /// The normal save writer has succeeded. Commit the matching
        /// sidecar atomically; on a detected failure, attempt restoration
        /// of the previous exact native bytes. A power loss between files
        /// remains fail-closed at reopen, never reconstructed from the day.
        pub(crate) fn after_native(&mut self,previous:Option<Vec<u8>>)->Result<(),Error>{
            let result=(||{
                let native=read_capped(&self.path,MAX_SAVE)?;let id=identity(&self.dir,&native)?;
                let capsule=pack(&id,&self.snapshot)?;replace(&self.dir.join(CAPSULE),&self.dir.join(CAPSULE_TMP),&capsule)?;
                self.last=Some((id.native,digest(&capsule)));Ok(())
            })();
            if result.is_err(){self.valid=false;
                if let Some(bytes)=previous{replace(&self.path,&self.dir.join(NATIVE_TMP),&bytes)?;}
            }
            result
        }
        #[cfg(test)]pub(crate) fn stats(&self)->(u64,u64,u32,u8,f32,usize){(
            self.snapshot.clock.global.day_ticks(),self.snapshot.clock.global.simulated_ticks(),self.snapshot.remainder,
            self.snapshot.clock.phase(),self.snapshot.clock.moon_brightness(),self.snapshot.clock.occupied.iter().filter(|h|h.is_none()).count())}
    }
    #[cfg(test)]
    #[test]
    fn regional_app_checkpoint_detected_sidecar_failure_restores_prior_native(){
        use crate::{math::Vec3,save::PlayerSave,survival::SurvivalState};
        let root=std::env::temp_dir().join(format!("tc-regional-app-rollback-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();write_once(&root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA relogio regional app",SEED,"Survival").unwrap();
        let mut session=Session::begin(&root,&entry.save_path).unwrap();let world=World::new(SEED);let pos=Vec3::new(8.5,150.,8.5);
        let mut player=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
        let prev=session.preflight().unwrap();assert!(prev.is_none());
        crate::save::save_game(&world,&player,&Default::default(),&entry.save_path).unwrap();session.after_native(prev).unwrap();
        let first_native=fs::read(&entry.save_path).unwrap();let first_capsule=fs::read(entry.dir.join(CAPSULE)).unwrap();
        session.completed_frame(0.05).unwrap();let previous=session.preflight().unwrap();assert_eq!(previous.as_deref(),Some(first_native.as_slice()));
        player.survival.hunger=7.;crate::save::save_game(&world,&player,&Default::default(),&entry.save_path).unwrap();assert_ne!(fs::read(&entry.save_path).unwrap(),first_native);
        // Simulate the detected conflict between native commit and capsule rename.
        write_once(&entry.dir.join(CAPSULE_TMP),b"injected conflict").unwrap();
        assert_eq!(session.after_native(previous),Err(Error::Existing));assert!(!session.valid);
        assert_eq!(fs::read(&entry.save_path).unwrap(),first_native);assert_eq!(fs::read(entry.dir.join(CAPSULE)).unwrap(),first_capsule);
        assert_eq!(fs::read(entry.dir.join(CAPSULE_TMP)).unwrap(),b"injected conflict");
        assert!(Session::open(&root,&entry.save_path).is_err());fs::remove_file(entry.dir.join(CAPSULE_TMP)).unwrap();
        let reopened=Session::open(&root,&entry.save_path).unwrap();assert_eq!(reopened.stats(),(0,0,0,0,1.,0));
        assert_eq!(fs::read(&entry.save_path).unwrap(),first_native);assert_eq!(fs::read(entry.dir.join(CAPSULE)).unwrap(),first_capsule);fs::remove_dir_all(root).unwrap();
        println!("REGIONAL_APP_ROLLBACK_OK detected_failure=1 native_restored=1 capsule_preserved=1 temp_conflict_preserved=1 reopened_prior=1");
    }
    #[cfg(test)]
    #[test]
    fn regional_app_clock_partition_and_fraction_policy(){
        let mut a=Snapshot::fresh();let mut b=Snapshot::fresh();
        for _ in 0..20{a.frame(0.05).unwrap();}for _ in 0..60{b.frame(1.0/60.0).unwrap();}
        assert_eq!(a,b);assert_eq!(a.clock.global.simulated_ticks(),20);assert_eq!(a.remainder,0);
        let mut c=Snapshot::fresh();assert_eq!(c.frame(0.025),Ok(0));assert_eq!(c.remainder,500000007);
        let id=Identity{seed:SEED,native:digest(b"native"),scope:digest(b"scope")};assert_eq!(unpack(&id,&pack(&id,&c).unwrap()).unwrap(),c);
        c.frame(0.025).unwrap();assert_eq!(c.clock.global.simulated_ticks(),1);assert_eq!(c.remainder,0);
        let before=c.clone();for dt in [f32::NAN,-0.01,0.251]{assert_eq!(c.frame(dt),Err(Error::Clock));assert_eq!(c,before);}
        assert_eq!(c.frame(0.25),Ok(5));assert_eq!(c.clock.global.simulated_ticks(),6);
        println!("REGIONAL_APP_PARTITION_CORE_OK frame20=20 frame60=20 fractional_reopen=1 invalid_dt=3 max_batch=5");
    }
}
