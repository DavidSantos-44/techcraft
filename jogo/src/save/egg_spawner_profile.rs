//! SPS2 ties actual configured cage voxels to exact source-default state
//! rows. No hidden legacy blaze/dungeon alias or unscoped block decoding.
use super::*;
use crate::egg_spawner_clock::Clock;
pub(crate) const VERSION:u32=u32::from_le_bytes(*b"SPS2");
const FOOT:&[u8;4]=b"SPSF";
const ROW:usize=28;
fn err()->SaveError{SaveError::CorruptChunk}
fn positive(w:&World)->bool{!w.egg_spawner_clocks.is_empty()||w.egg_spawner_voxels().is_none_or(|v|!v.is_empty())}
pub(super) fn has_claims(g:&SaveGame)->bool{positive(&g.world)||g.others.iter().any(|d|positive(&d.world))}
pub(super) fn wrap(mut base:Vec<u8>,w:&World,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Vec<u8>{
    if base.is_empty(){return base}
    if others.iter().any(|(other,_)|positive(other)){return Vec::new()}
    if !positive(w){return base}
    if packed||w.seed!=spawn_egg_profile::SEED||w.dimension!=Dimension::Overworld||!w.egg_spawner_valid(){return Vec::new()}
    let count=w.egg_spawner_clocks.len();if !(1..=World::EGG_SPAWNER_CAP).contains(&count){return Vec::new()}
    let Some(inner)=save_version_of(&base).filter(|&v|v!=VERSION&&supported_disk_version(v))else{return Vec::new()};
    let mut payload=Vec::with_capacity(4+count*ROW);payload.extend((count as u32).to_le_bytes());
    for clock in w.egg_spawner_clocks.values(){let Some(row)=clock.bytes(w)else{return Vec::new()};payload.extend(row);}
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len() as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    if game_from_bytes(&base).is_err(){return Vec::new()}base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn decoding_inner()->bool{READING.with(|c|c.get())}
/// During known valid writer construction, inner profiles may round-trip
/// their data before SPS2 is attached. The guard is dropped before sealing;
/// the final SPS2 open must pass the full exact voxel/clock validation.
pub(super) struct WriterInner;
impl Drop for WriterInner{fn drop(&mut self){READING.with(|c|c.set(false));}}
pub(super) fn begin_writer_inner(w:&World,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Result<Option<WriterInner>,SaveError>{
    if others.iter().any(|(w,_)|positive(w)){return Err(err())}
    if !positive(w){return Ok(None)}
    if decoding_inner()||packed||w.seed!=spawn_egg_profile::SEED||w.dimension!=Dimension::Overworld||!w.egg_spawner_valid(){return Err(err())}
    READING.with(|c|c.set(true));Ok(Some(WriterInner))
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if decoding_inner()||bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>4+World::EGG_SPAWNER_CAP*ROW||inner==VERSION||!supported_disk_version(inner){return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|c|c.set(false));}}
    READING.with(|c|c.set(true));let _reset=Reset;
    let mut game=game_from_bytes(&base)?;
    if game.base_seed!=spawn_egg_profile::SEED||game.world.seed!=spawn_egg_profile::SEED||game.dimension!=Dimension::Overworld||game.others.iter().any(|d|positive(&d.world)){return Err(err())}
    // Egg stacks and body rows, when present, must remain wrapped by SEG1
    // inside SPS2. An arbitrary native inner cannot conceal those claims.
    if spawn_egg_profile::has_claims(&game)&&inner!=spawn_egg_profile::VERSION{return Err(err())}
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()?as usize;
    if !(1..=World::EGG_SPAWNER_CAP).contains(&count)||n!=4+count*ROW{return Err(err())}
    let mut rows=Vec::with_capacity(count);let mut prev=None;
    for _ in 0..count{let c=Clock::from_bytes(&game.world,r.take(ROW)?).ok_or_else(err)?;let k=World::egg_spawner_key(c.anchor);
        if prev.is_some_and(|p|p>=k){return Err(err())}prev=Some(k);rows.push(c);}
    if r.at!=n||!game.world.set_egg_spawner_clocks(&rows)||!game.world.egg_spawner_valid(){return Err(err())}
    game.versao=VERSION;Ok(game)
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{self,EGG_CONFIGURED_SPAWNER},chunk::{Chunk,ChunkPos},spawn_egg,item::ItemRegistry,math::Vec3};
    fn strip(bytes:&[u8])->Vec<u8>{
        let f=bytes.len()-16;let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let mut inner=bytes[..f-n].to_vec();inner[4..8].copy_from_slice(&bytes[f+4..f+8]);inner.extend(crc32(&inner).to_le_bytes());inner
    }
    #[test]fn spawn_egg_spawner_profile_actual_marker_state_and_nested_seg(){
        let reg=ItemRegistry::new();let mut w=World::new(spawn_egg_profile::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let a=IVec3::new(8,220,8);let b=IVec3::new(10,220,8);assert!(w.place_egg_spawner_qa(a,0));assert!(w.place_egg_spawner_qa(b,0));assert!(!w.place_egg_spawner_qa(a,0));
        let p=Vec3::new(8.5,220.,10.5);let mut st=SurvivalState::new();st.inventory.slots[0]=Some(ItemStack::new(&reg,spawn_egg::COW,3));
        let key=World::egg_spawner_key(a);let mut c=w.egg_spawner_clocks[&key];c.remaining=7;c.last_tick=13;
        assert!(c.configure(&w,&mut st.inventory,GameMode::Survival));w.egg_spawner_clocks.insert(key,c);assert_eq!(st.inventory.held().unwrap().count,2);assert_eq!(c.remaining,7);
        let p=PlayerSave::new(p,0.,0.,p,st);
        assert!(w.egg_spawner_valid());let raw=game_to_bytes(&w,Some(&p),&HashMap::new());assert_eq!(save_version_of(&raw),Some(VERSION));assert_eq!(save_version_of(&strip(&raw)),Some(spawn_egg_profile::VERSION));assert!(game_from_bytes(&strip(&raw)).is_err());
        let mut g=game_from_bytes(&raw).unwrap();assert_eq!(g.world.egg_spawner_clocks,w.egg_spawner_clocks);assert_eq!(g.player.as_ref().unwrap().survival.inventory.held(),p.survival.inventory.held());
        assert_eq!(g.world.get_block(a),EGG_CONFIGURED_SPAWNER);assert_eq!(g.world.get_block(b),EGG_CONFIGURED_SPAWNER);
        g.world.set_block_quiet(a,block::AIR);assert_eq!(g.world.egg_spawner_clocks.len(),1);assert!(g.world.egg_spawner_valid());
        let broken=game_to_bytes(&g.world,g.player.as_ref(),&HashMap::new());let g2=game_from_bytes(&broken).unwrap();assert_eq!(g2.world.egg_spawner_clocks.len(),1);assert!(g2.world.egg_spawner_valid());
        g.world.set_block_quiet(b,block::AIR);assert!(g.world.egg_spawner_clocks.is_empty());let clear=game_to_bytes(&g.world,g.player.as_ref(),&HashMap::new());assert_eq!(save_version_of(&clear),Some(spawn_egg_profile::VERSION));
        g.world.set_block_quiet(a,EGG_CONFIGURED_SPAWNER);assert!(!g.world.egg_spawner_valid());assert!(game_to_bytes(&g.world,g.player.as_ref(),&HashMap::new()).is_empty());
        let mut bad=raw.clone();let f=bad.len()-16;let n=u32::from_le_bytes(bad[f..f+4].try_into().unwrap())as usize;let start=f-n;let old=bad[start+4..start+4+ROW].to_vec();bad[start+4+ROW..start+4+2*ROW].copy_from_slice(&old);let end=bad.len()-4;let crc=crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err());
        if let Some(path)=std::env::var_os("TECHCRAFT_SPS2_WITNESS"){std::fs::write(path,&raw).unwrap();}
        println!("SPAWN_EGG_SPAWNER_PROFILE_OK real_cages=2 nested_SEG1=1 delay7_clock13_cold=1 exact_voxels=1 stale_or_duplicate_refused=1 stripped_refused=1 removed=1");
    }
}
