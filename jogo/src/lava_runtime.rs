//! Authenticated process-scoped Nether lava QA. No env flag alone can
//! enlarge the registry or activate a world. Never used by ordinary App.
use std::{path::{Path,PathBuf},sync::OnceLock,fs,io::Write};
use crate::{block::{self,BlockId,LAVA,STONE,FluidKind},dimension::Dimension,math::{IVec3,Vec3},
    save::{self,SaveError,SaveGame,SAVE_VERSION_NETHER_LAVA},world::World};
pub const ROOT_MARKER:&str="qa-lava-v113-root.txt";
pub const WORLD_MARKER:&str="qa-lava-v113-world.txt";
pub const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA LAVA V113 ROOT 1\n";
pub const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA LAVA V113 WORLD 1\n";
pub const SLUG:&str="qa-lava-nether-v113";
pub const SEED:u64=113975981;
static ROOT:OnceLock<Option<PathBuf>>=OnceLock::new();

pub const fn extended(id:BlockId)->bool{(id.0>=975)&&(id.0<=981)}
fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,magic:&[u8])->bool{
    real(path,false)&&fs::metadata(path).is_ok_and(|m|m.len()==magic.len()as u64)&&fs::read(path).ok().as_deref()==Some(magic)
}
fn root()->Option<&'static Path>{
    ROOT.get_or_init(||crate::launch_root::authenticated_general_root("T")
        .filter(|_|crate::launch_root::authenticated_lava_scope())
        .filter(|r|real(r,true)&&marker(&r.join(ROOT_MARKER),ROOT_MAGIC))
        .map(Path::to_owned)).as_deref()
}
/// First initialization freezes the process. Early unbound registry access
/// fails closed even if a binding is installed later; no table can flip.
pub fn enabled()->bool{root().is_some()}
fn live_root()->Option<&'static Path>{
    root().filter(|r|real(r,true)&&marker(&r.join(ROOT_MARKER),ROOT_MAGIC))
}
fn expected(root:&Path)->PathBuf{root.join("mundos").join(SLUG).join(crate::shell::WORLD_SAVE_FILE)}
pub fn is_signed_path(path:&Path)->bool{
    let Some(r)=live_root()else{return false;};
    let p=expected(r);let dir=p.parent().expect("QA world directory");
    real(&r.join("mundos"),true)&&real(dir,true)&&real(&p,false)&&
        marker(&dir.join(WORLD_MARKER),WORLD_MAGIC)&&
        p.canonicalize().ok().zip(path.canonicalize().ok()).is_some_and(|(a,b)|a==b)&&real(path,false)
}
/// The App can discover only the already authenticated dedicated scene.
pub fn signed_scene_path()->Option<PathBuf>{
    let p=expected(live_root()?);is_signed_path(&p).then_some(p)
}
pub(crate) fn marked_game(g:&SaveGame)->bool{
    std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)).any(World::nether_lava_qa)
}
pub(crate) fn validate_game(g:&SaveGame)->Result<(),SaveError>{
    if !enabled()||g.versao!=SAVE_VERSION_NETHER_LAVA||g.base_seed!=SEED||g.player.is_none(){return Err(SaveError::CorruptChunk);}
    let mut worlds=std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world));
    if worlds.by_ref().filter(|w|w.nether_lava_qa()&&w.dimension==Dimension::Infernal).count()!=1{return Err(SaveError::CorruptChunk);}
    Ok(())
}
// Keep each validation decode in its own frame. In debug builds the
// return place for SaveGame is otherwise reserved once per call site.
#[inline(never)]
pub(crate) fn validate_bytes(bytes:&[u8])->Result<(),SaveError>{
    let game=save::game_from_bytes(bytes)?;
    validate_game(&game)
}
pub struct Session{path:PathBuf}
impl Session{
    pub fn open(path:&Path)->Result<(Self,SaveGame),SaveError>{
        if !is_signed_path(path){return Err(SaveError::CorruptChunk);}
        let bytes=fs::read(path)?;let g=save::game_from_bytes(&bytes)?;validate_game(&g)?;
        Ok((Self{path:path.canonicalize()?},g))
    }
    pub fn persist(&self,path:&Path,bytes:&[u8])->Result<(),SaveError>{
        if !is_signed_path(path)||path.canonicalize()?!=self.path{return Err(SaveError::CorruptChunk);}
        // Refuse if the on-disk source changed to a different world or
        // format. Marker loss also denies update before calling writer.
        validate_bytes(&fs::read(path)?)?;
        validate_bytes(bytes)?;
        save::write_lava_qa(path,bytes)
    }
}
fn encode(w:&World,player:&save::PlayerSave)->Vec<u8>{
    use std::collections::HashMap;
    let f=HashMap::new();let c=HashMap::new();let b=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extras=save::SaveExtras{furnaces:&f,chests:&c,button_timers:&b,enchanting:&e,anvils:&a,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let surface=World::new(SEED);let end=World::new_dimension(SEED,Dimension::Final);
    save::game_to_bytes_dimensions(SEED,w,Some(player),&extras,&[(&surface,&extras),(&end,&extras)])
}
pub const SOURCE:IVec3=IVec3{x:8,y:100,z:8};
fn fixture()->(World,save::PlayerSave){
    let mut w=World::new_dimension(SEED,Dimension::Infernal);assert!(w.enable_nether_lava_qa());
    // Simple contained platform; place source with the supplied bucket.
    for x in -1..=17{for z in 0..=16{w.set_block_quiet(IVec3::new(x,99,z),STONE);}}
    let mut state=crate::survival::SurvivalState::new();
    state.inventory.slots[0]=Some(crate::item::ItemStack::new(&crate::item::ItemRegistry::new(),crate::item::ITEM_LAVA_BUCKET,1));
    for x in 6..=10{for z in 11..=12{w.set_block_quiet(IVec3::new(x,100,z),STONE);}}
    let pos=Vec3::new(8.5,101.,11.5);
    (w,save::PlayerSave::new(pos,0.,-0.24,pos,state))
}
/// New fixture only, via executable authenticated as T. No overwrite.
#[cfg(test)]
fn prepare_scene()->Result<(),SaveError>{
    let r=live_root().ok_or(SaveError::CorruptChunk)?;
    if expected(r).parent().expect("fixture directory").exists(){return Err(SaveError::CorruptChunk);}
    let(w,p)=fixture();let bytes=encode(&w,&p);validate_game(&save::game_from_bytes(&bytes)?)?;
    let entry=crate::shell::create_world_entry(&r.join("mundos"),"QA lava Nether V113",SEED,crate::survival::GameMode::Survival.name())?;
    if entry.slug!=SLUG||entry.save_path!=expected(r){return Err(SaveError::CorruptChunk);}
    let mut mark=fs::OpenOptions::new().write(true).create_new(true).open(entry.dir.join(WORLD_MARKER))?;
    mark.write_all(WORLD_MAGIC)?;mark.sync_all()?;
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&entry.save_path)?;
    file.write_all(&bytes)?;file.sync_all()?;
    assert!(is_signed_path(&entry.save_path));println!("LAVA_RUNTIME_PREPARE_OK seed={SEED} V113=1 marked=1");
    Ok(())
}
fn reseal(mut b:Vec<u8>)->Vec<u8>{
    let tail=b.len()-4;let crc=crate::texpack::crc32(&b[..tail]);b[tail..].copy_from_slice(&crc.to_le_bytes());b
}
fn negative_profile(b:&[u8]){
    let f=b.len()-16;let start=f-u32::from_le_bytes(b[f..f+4].try_into().unwrap())as usize;
    assert!(start+37<f);
    let bad=|v:Vec<u8>|assert!(save::game_from_bytes(&v).is_err());
    let mut v=b.to_vec();v[start+4]=Dimension::Overworld.id();bad(reseal(v));
    let mut v=b.to_vec();v[start+21..start+23].copy_from_slice(&982u16.to_le_bytes());bad(reseal(v));
    let mut v=b.to_vec();let row=v[start+9..start+23].to_vec();v[start+23..start+37].copy_from_slice(&row);bad(reseal(v));
    let mut v=b.to_vec();v[start+9..start+13].copy_from_slice(&i32::MAX.to_le_bytes());bad(reseal(v));
    let mut v=b.to_vec();v[start+5..start+9].copy_from_slice(&0u32.to_le_bytes());bad(reseal(v));
    let mut v=b.to_vec();v[f+4..f+8].copy_from_slice(&113u32.to_le_bytes());bad(reseal(v));
    let mut v=b.to_vec();v[start+12]^=1;bad(v);
    bad(b[..b.len()-1].to_vec());
}
/// Real executable diagnostic, no render/asset or user-world access.
pub fn process_probe()->Result<(),SaveError>{
    let on=enabled();
    let redstone=crate::block::qa_redstone_block_enabled();
    legacy_probe(on,redstone)?;
    let candidate=std::env::current_dir()?.join("mundos").join(SLUG).join(crate::shell::WORLD_SAVE_FILE);
    if candidate.is_file(){
        let before=fs::read(&candidate)?;
        // Ordinary reader always refuses V113 even inside authenticated T.
        assert!(save::load_game(&candidate).is_err());
        if !on{
            assert!(save::game_from_bytes(&before).is_err());assert!(Session::open(&candidate).is_err());
            assert_eq!(fs::read(&candidate)?,before);
            println!("LAVA_RUNTIME_OUTSIDE_T_OK raw=1 standalone=1 session=1 unchanged=1");
        }else if is_signed_path(&candidate){
            let(session,flowing)=pour_probe(&candidate,&before,redstone)?;
            collect_probe(&candidate,&session,&flowing)?;
        }else{
            assert!(Session::open(&candidate).is_err());assert_eq!(fs::read(&candidate)?,before);
            println!("LAVA_RUNTIME_WORLD_MARKER_REFUSED unchanged=1");
        }
    }
    Ok(())
}

// These phases intentionally occupy separate stack frames. The real
// executable keeps its default Windows stack, like the interactive App.
#[inline(never)]
fn legacy_probe(on:bool,redstone:bool)->Result<(),SaveError>{
    let reg=block::BlockRegistry::new();
    assert_eq!(reg.len(),if on{982}else if redstone{947}else{941});
    for raw in 975..=981{
        let id=BlockId(raw);assert_eq!(block::fluid_info(id).is_some(),on);
        assert_eq!(block::is_full_cube(id),!on);
        if on{
            assert_eq!(reg.get(id).emission,15);
            let height=(982-raw)as f32/9.;
            assert_eq!(block::fluid_height(id),Some(height));
            assert_eq!(block::shape_boxes(id),vec![([0.,0.,0.],[1.,height,1.])]);
        }else{assert_eq!(block::fluid_height(id),None);}
    }
    println!("LAVA_G25_SHAPE_SCOPE_OK on={} levels=7 non_cube={}",on as u8,if on{7}else{0});
    let mut normal=World::new_dimension(SEED,Dimension::Infernal);
    let p=SOURCE;
    assert_eq!(normal.set_block_quiet(p,BlockId(975)),BlockId::AIR);
    assert_eq!(normal.get_block(p),BlockId::AIR);assert_eq!(normal.chunk_count(),0);
    let cp=crate::chunk::ChunkPos::new(0,0);let mut chunk=crate::chunk::Chunk::new(cp);
    chunk.set(8,100,8,BlockId(975));
    assert_eq!(chunk.get(8,100,8)==BlockId(975),on);
    let emission=chunk.section_summaries()[100/16].emissive;assert_eq!(emission,if on{1}else{0});
    if on{normal.insert_chunk(chunk);assert_eq!(normal.chunk_count(),0);}
    // Same real legacy solver in both process modes; compare full DVXL SHA.
    for x in -1..=17{for z in 0..=16{normal.set_block_quiet(IVec3::new(x,99,z),STONE);}}
    normal.set_block_quiet(SOURCE,LAVA);
    let mut legacy=crate::fluid::FluidSystem::new();legacy.notify(SOURCE);
    for _ in 0..180{legacy.tick(&mut normal,0.05);}
    assert!(block::is_lava(normal.get_block(SOURCE+IVec3::new(3,0,0))));
    assert!(normal.get_block(SOURCE+IVec3::new(4,0,0)).is_air());
    let old=save::world_to_bytes(&normal);
    assert_eq!(save::save_version_of(&old),Some(16));assert!(save::world_from_bytes(&old).is_ok());
    println!("LAVA_RUNTIME_SCOPE_OK on={} registry={} classify={} legacy_version=16 raw_normal=refused",on as u8,reg.len(),emission);
    println!("LAVA_RUNTIME_LEGACY_BYTES len={} sha256={}",old.len(),crate::updater::sha256_hex(&old));
    let mut raw=World::new(SEED);raw.set_block_quiet(IVec3::new(1,1,1),STONE);
    let mut forged=save::world_to_bytes(&raw);
    let mut needle=1u32.to_le_bytes().to_vec();needle.extend_from_slice(&STONE.0.to_le_bytes());
    let hits:Vec<_>=forged.windows(6).enumerate().filter_map(|(i,row)|(row==needle).then_some(i)).collect();
    assert_eq!(hits.len(),1);
    for raw in [946u16,975,981,982,u16::MAX]{
        forged[hits[0]+4..hits[0]+6].copy_from_slice(&raw.to_le_bytes());
        let tail=forged.len()-4;let crc=crate::texpack::crc32(&forged[..tail]);forged[tail..].copy_from_slice(&crc.to_le_bytes());
        assert!(save::game_from_bytes(&forged).is_err());
    }
    let mut dense=vec![BlockId::AIR;crate::chunk::Chunk::volume()];dense[1]=BlockId(975);
    assert_eq!(crate::chunk::Chunk::from_blocks(cp,dense).is_some(),on);
    println!("LAVA_RUNTIME_RAW_RLE_REFUSED raw=5 dense_off=1");
    Ok(())
}

#[inline(never)]
fn pour_probe(candidate:&Path,before:&[u8],redstone:bool)->Result<(Session,Vec<u8>),SaveError>{
    println!("LAVA_RUNTIME_PHASE begin=pour_open");
    let(session,mut g)=Session::open(candidate)?;
    println!("LAVA_RUNTIME_PHASE_OK phase=pour_open");
    assert!(g.world.nether_lava_qa());
    assert!(save::save_world(&g.world,candidate).is_err());
    assert!(save::save_world(&World::new(SEED),candidate).is_err());assert_eq!(fs::read(candidate)?,before);
    let mut player=g.player.take().ok_or(SaveError::CorruptChunk)?;
    let items=crate::item::ItemRegistry::new();
    let action=crate::bucket::use_selected(&mut g.world,&mut player.survival.inventory,&items,player.survival.mode,crate::bucket::BucketAction::Pour(SOURCE))
        .ok_or(SaveError::CorruptChunk)?;
    assert_eq!(action.changed,Some(SOURCE));assert_eq!(g.world.get_block(SOURCE),LAVA);
    assert_eq!(player.survival.inventory.held().unwrap().item,crate::item::ITEM_BUCKET);
    let mut f=crate::fluid::FluidSystem::new();f.notify(SOURCE);
    for _ in 0..240{f.tick(&mut g.world,0.05);}
    for i in 1..=7{let id=g.world.get_block(SOURCE+IVec3::new(i,0,0));assert_eq!(id.0,974+i as u16);assert_eq!(block::fluid_info(id),Some((FluidKind::Lava,i as u8,false)));}
    assert!(g.world.get_block(SOURCE+IVec3::new(8,0,0)).is_air());
    let flowing=encode(&g.world,&player);negative_profile(&flowing);
    println!("LAVA_RUNTIME_PHASE_OK phase=flow_encode_and_negatives");
    // Both authenticated capabilities can coexist, but each
    // certificate remains mandatory. V113 wraps V111, never
    // the reverse; same IDs and stack survive actual disk save.
    if redstone{mixed_probe(candidate,before,&session,&mut g,&mut player,&items,&flowing)?;}
    let mut wrong_seed=flowing.clone();wrong_seed[8..16].copy_from_slice(&(SEED+1).to_le_bytes());
    assert!(session.persist(candidate,&reseal(wrong_seed)).is_err());
    let other=candidate.with_file_name("not-world.dvxl");
    assert!(session.persist(&other,&flowing).is_err());assert!(!other.exists());
    assert_eq!(fs::read(candidate)?,before);
    println!("LAVA_RUNTIME_CODEC_REJECT_OK footer=8 foreign_seed=1 wrong_path=1 downgrade=1 unchanged=1");
    Ok((session,flowing))
}

#[inline(never)]
fn mixed_probe(candidate:&Path,before:&[u8],session:&Session,g:&mut SaveGame,player:&mut save::PlayerSave,items:&crate::item::ItemRegistry,flowing:&[u8])->Result<(),SaveError>{
    use crate::{block::REDSTONE_BLOCK,item::{ITEM_REDSTONE_BLOCK,ItemStack}};
    let at=IVec3::new(1,100,1);
    assert!(g.world.get_block(at).is_air());
    g.world.set_block_quiet(at,REDSTONE_BLOCK);
    let stack=ItemStack::new(items,ITEM_REDSTONE_BLOCK,2);
    player.survival.inventory.slots[1]=Some(stack);
    let mixed=encode(&g.world,player);
    assert_eq!(save::save_version_of(&mixed),Some(113));
    let f=mixed.len()-16;assert_eq!(u32::from_le_bytes(mixed[f+4..f+8].try_into().unwrap()),111);
    session.persist(candidate,&mixed)?;
    let(_,got)=Session::open(candidate)?;
    assert_eq!(got.world.get_block(at),REDSTONE_BLOCK);
    assert_eq!(got.world.get_block(SOURCE+IVec3::new(7,0,0)),BlockId(981));
    assert_eq!(got.player.as_ref().unwrap().survival.inventory.slots[1],Some(stack));
    assert_eq!(encode(&got.world,got.player.as_ref().unwrap()),mixed);
    // The opposite certificate order is not supported.
    let inner_start=f-u32::from_le_bytes(mixed[f..f+4].try_into().unwrap())as usize;
    let inner_footer=inner_start-12;let inner_payload=inner_footer-21;
    let mut reverse=mixed[..mixed.len()-4].to_vec();
    reverse.extend_from_slice(&mixed[inner_payload..inner_start]);
    let tail=reverse.len();reverse[tail-8..tail-4].copy_from_slice(&113u32.to_le_bytes());
    reverse[4..8].copy_from_slice(&111u32.to_le_bytes());reverse.extend_from_slice(&0u32.to_le_bytes());
    assert!(save::game_from_bytes(&reseal(reverse)).is_err());
    // Emit only synthetic test bytes, never a personal save.
    let hex:String=mixed.iter().map(|b|format!("{b:02x}")).collect();
    println!("LAVA_V113_V111_MIXED_HEX {hex}");
    session.persist(candidate,before)?;
    g.world.set_block_quiet(at,BlockId::AIR);player.survival.inventory.slots[1]=None;
    assert_eq!(encode(&g.world,player),flowing);
    println!("LAVA_V113_V111_MIXED_OK outer=113 inner=111 block=946 item=970 lava=981 reopen=1 exact=1 reverse_refused=1");
    Ok(())
}

#[inline(never)]
fn collect_probe(candidate:&Path,session:&Session,flowing:&[u8])->Result<(),SaveError>{
    session.persist(candidate,flowing)?;
    println!("LAVA_RUNTIME_PHASE begin=flow_reopen");
    let(session,mut back)=Session::open(candidate)?;
    println!("LAVA_RUNTIME_PHASE_OK phase=flow_reopen");assert!(back.world.nether_lava_qa());assert_eq!(back.world.get_block(SOURCE+IVec3::new(7,0,0)),BlockId(981));
    let mut player=back.player.take().ok_or(SaveError::CorruptChunk)?;
    let items=crate::item::ItemRegistry::new();
    let action=crate::bucket::use_selected(&mut back.world,&mut player.survival.inventory,&items,player.survival.mode,crate::bucket::BucketAction::Collect(SOURCE)).ok_or(SaveError::CorruptChunk)?;
    assert_eq!(action.changed,Some(SOURCE));let mut f=crate::fluid::FluidSystem::new();f.notify(SOURCE);
    for pos in back.world.chunk_positions(){f.notify_reopened_chunk_interior(&back.world,pos);}
    for _ in 0..600{f.tick(&mut back.world,0.05);}
    for i in 0..=8{assert!(back.world.get_block(SOURCE+IVec3::new(i,0,0)).is_air());}
    session.persist(candidate,&encode(&back.world,&player))?;
    drop(back);
    verify_dry(candidate)?;
    println!("LAVA_RUNTIME_SESSION_OK bucket=2 levels=7 reopens=2 dry=1 marker=1 ordinary_refused=1");
    Ok(())
}
#[inline(never)]
fn verify_dry(candidate:&Path)->Result<(),SaveError>{
    let(_,last)=Session::open(candidate)?;
    assert!(last.world.nether_lava_qa());assert!(last.world.get_block(SOURCE).is_air());
    assert_eq!(last.player.unwrap().survival.inventory.held().unwrap().item,crate::item::ITEM_LAVA_BUCKET);
    println!("LAVA_RUNTIME_PHASE_OK phase=dry_reopen version=113");
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore="requires a new disposable TECHCRAFT_TEST_LAVA_PREP_ROOT"]
fn lava_v113_prepare_disposable_scene(){
    let r=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_LAVA_PREP_ROOT").expect("explicit fresh QA path"));
    assert!(r.is_absolute()&&!r.exists());
    fs::create_dir(&r).unwrap();
    fs::create_dir(r.join("mundos")).unwrap();
    fs::write(r.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
    ROOT.set(Some(r.canonicalize().unwrap())).expect("scope must not have initialized");
    prepare_scene().unwrap();
    let p=expected(root().unwrap());let before=fs::read(&p).unwrap();
    let(_,g)=Session::open(&p).unwrap();validate_game(&g).unwrap();
    assert_eq!(fs::read(&p).unwrap(),before);
    println!("LAVA_V113_STAGE_OK files=4 v113=1 signed_root=1 signed_world=1 reopened=1 source_unchanged=1");
}
