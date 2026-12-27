//! Dedicated EGE1 signed equine egg lab. Owns true EQC1/HLF1 body rows,
//! exact canonical equine egg stacks, persisted use counter. Never shares
//! generic SEG1 farm, SPS2 cages, MYC1 or other signed equine scenes.
use super::*;
use crate::{equine_cargo::Species,horse_breeding::Life,horse::HorseId};
pub(crate) const VERSION:u32=u32::from_le_bytes(*b"EGE1");
pub(super) const ORIGIN_VERSION:u32=u32::from_le_bytes(*b"EQE1");
const ORIGIN_FOOT:&[u8;4]=b"EQEF";
pub(crate) const SEED:u64=9876511;
const FOOT:&[u8;4]=b"EGEF";
const PREFIX:u32=0xe1510000;
const MAX_COUNTER:u64=65535;
const MAX:usize=2*1024*1024;
fn err()->SaveError{SaveError::CorruptChunk}
pub(crate) fn minted_id(counter:u64)->Option<HorseId>{if (1..=MAX_COUNTER).contains(&counter){Some(PREFIX+counter as u32)}else{None}}
fn minted(id:HorseId,counter:u64)->bool{id.checked_sub(PREFIX).is_some_and(|d|d>0&&u64::from(d)<=counter&&u64::from(d)<=MAX_COUNTER)}
fn egg(s:ItemStack)->bool{s.item==crate::spawn_egg::SKELETON_HORSE}
fn live_dim(w:&World,e:&SaveExtras<'_>,out:&mut Vec<ItemStack>){spawn_egg_profile::collect_dim(w,&VanillaSavedSlots::from(e),e.tech,e.village.as_ref().map_or(&[],|v|v.mobs),e.endgame,out,egg)}
fn loaded_dim(w:&World,slots:VanillaSavedSlots<'_>,t:&TechState,mobs:&[Mob],end:&EndgameState,out:&mut Vec<ItemStack>){spawn_egg_profile::collect_dim(w,&slots,Some(t),mobs,Some(end),out,egg)}
fn live(p:Option<&PlayerSave>,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->(Vec<ItemStack>,bool){
    let mut items=Vec::new();if let Some(p)=p{collect_survival_component_claims(&p.survival,&mut items,egg)}
    live_dim(w,e,&mut items);let mut foreign=false;
    for (d,x) in others{let mut i=Vec::new();live_dim(d,x,&mut i);foreign|=!i.is_empty();}
    (items,foreign)
}
fn loaded(g:&SaveGame)->(Vec<ItemStack>,bool){
    let mut items=Vec::new();if let Some(p)=g.player.as_ref(){collect_survival_component_claims(&p.survival,&mut items,egg)}
    let slots=VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)};
    loaded_dim(&g.world,slots,&g.tech,&g.village_mobs,&g.endgame,&mut items);
    let mut foreign=false;for d in &g.others{let mut i=Vec::new();let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        loaded_dim(&d.world,slots,&d.tech,&d.village_mobs,&d.endgame,&mut i);foreign|=!i.is_empty();}
    (items,foreign)
}
fn non_equine_empty(w:&World)->bool{
    w.farm_records().is_empty()&&w.squid_records().is_empty()&&w.wolf_records().is_empty()&&w.armadillo_records().is_empty()&&w.witch_records().is_empty()&&w.slime_records().is_empty()&&w.husk_records().is_empty()&&w.cave_spider_records().is_empty()&&w.stray_records().is_empty()
    &&{#[cfg(feature="qa-parrot-archive")] {w.parrot_records().is_empty()} #[cfg(not(feature="qa-parrot-archive"))] {true}}
    &&{#[cfg(feature="qa-ocelot-profile")] {w.ocelot_records().is_empty()} #[cfg(not(feature="qa-ocelot-profile"))] {true}}
    &&{#[cfg(feature="qa-ocelot-breed-profile")] {w.ocelot_lifecycles().is_empty()} #[cfg(not(feature="qa-ocelot-breed-profile"))] {true}}
    &&{#[cfg(feature="qa-goat-cooldown-profile")] {w.goat_cooldowns.is_empty()} #[cfg(not(feature="qa-goat-cooldown-profile"))] {true}}
    &&{#[cfg(feature="qa-goat-ram-memory-profile")] {w.goat_ram_memories.is_empty()} #[cfg(not(feature="qa-goat-ram-memory-profile"))] {true}}
    &&{#[cfg(feature="qa-skeleton-trap-gear-profile")] {w.skeleton_gear_archive().is_empty()} #[cfg(not(feature="qa-skeleton-trap-gear-profile"))] {true}}
}
fn empty_foreign(w:&World)->bool{w.chunk_count()==0&&w.horse_records().is_empty()&&w.equine_archive().is_empty()&&w.horse_life_archive().is_none()&&non_equine_empty(w)}
fn world_scope(w:&World,p:&PlayerSave)->bool{
    let seq=p.survival.use_counter;
    if w.seed!=SEED||w.dimension!=Dimension::Overworld||w.native_clock.is_none()||seq>MAX_COUNTER
        ||!non_equine_empty(w){return false}
    let body=w.horse_records();let variant=w.equine_archive();let life=w.horse_life_archive();
    let alive=body.iter().filter(|b|b.health>0.).count();
    crate::horse::validate_records(body)&&body.iter().all(|b|minted(b.id,seq)&&!b.tamed&&!b.saddled&&b.armor.is_none()&&b.health<=15.)
        &&variant.len()==alive&&variant.iter().all(|r|r.species==Species::Skeleton&&r.cargo.is_none()&&body.iter().any(|b|b.id==r.id&&b.health>0.))
        &&match life{None=>alive==0,Some(a)=>alive>0&&a.records.len()==alive&&a.valid(body)&&a.records.iter().all(|r|r.life==Life::default()&&r.attributes.health==15.&&r.attributes.movement_speed==0.20000000298023224&&variant.iter().any(|v|v.id==r.id))}
}
pub(crate) fn valid_scope(g:&SaveGame)->bool{
    g.base_seed==SEED&&g.dimension==Dimension::Overworld&&g.player.as_ref().is_some_and(|p|world_scope(&g.world,p))
        &&g.village_mobs.is_empty()
        &&{#[cfg(feature="qa-parrot-shoulder-profile")] {g.player.as_ref().is_some_and(|p|p.parrot_shoulders.slots.iter().all(Option::is_none))} #[cfg(not(feature="qa-parrot-shoulder-profile"))] {true}}
        &&g.others.iter().all(|d|empty_foreign(&d.world)&&d.village_mobs.is_empty())
        &&!spawn_egg_profile::has_claims(g)
        &&{#[cfg(feature="qa-creeper-egg-direct")] {!creeper_egg_profile::has_claims(g)} #[cfg(not(feature="qa-creeper-egg-direct"))] {true}}
        &&{#[cfg(feature="qa-spawn-egg-spawner-profile")] {!egg_spawner_profile::has_claims(g)} #[cfg(not(feature="qa-spawn-egg-spawner-profile"))] {true}}
        &&{#[cfg(feature="qa-mycelium-native")] {!mycelium_profile::has_claims(g)} #[cfg(not(feature="qa-mycelium-native"))] {true}}
        &&{#[cfg(feature="qa-skeleton-trap-profile")] {g.world.skeleton_trap_archive().is_empty()} #[cfg(not(feature="qa-skeleton-trap-profile"))] {true}}
}
pub(super) fn has_claims(g:&SaveGame)->bool{
    let(i,foreign)=loaded(g);foreign||!i.is_empty()||((g.world.seed==SEED&&!g.world.equine_archive().is_empty())||g.others.iter().any(|d|d.world.seed==SEED&&!d.world.equine_archive().is_empty()))
}
fn origin_witness(w:&World,p:&PlayerSave)->Result<Vec<u8>,SaveError>{
    if !world_scope(w,p){return Err(err())}
    let mut bytes=SEED.to_le_bytes().to_vec();bytes.extend(p.survival.use_counter.to_le_bytes());
    let mut rows:Vec<_>=w.horse_records().iter().map(|b|(b.id,b.health>0.)).collect();rows.sort_unstable();
    bytes.extend((rows.len()as u32).to_le_bytes());for(id,live)in rows{bytes.extend(id.to_le_bytes());bytes.push(u8::from(live));bytes.push(Species::Skeleton.code());}
    Ok(bytes)
}
fn witness(items:&[ItemStack],w:&World,p:&PlayerSave)->Result<Vec<u8>,SaveError>{
    if !world_scope(w,p)||items.iter().any(|s|!crate::spawn_egg_farm::plain(*s)){return Err(err())}
    #[cfg(feature="qa-item-components-live")] if items.iter().any(|s|!s.components.is_empty()){return Err(err())}
    let mut bytes=spawn_egg_profile::stack_bytes(items)?;
    bytes.extend(origin_witness(w,p)?);
    if bytes.len()>MAX{return Err(err())}Ok(bytes)
}
thread_local!{static ROOM_WRITE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};static INNER:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};static ORIGIN_OWNER:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(crate) struct RoomWriter;
impl Drop for RoomWriter{fn drop(&mut self){ROOM_WRITE.with(|c|c.set(false));}}
// Caller is the exact signed App path or a fresh stage fixture only.
pub(crate) fn begin_room_write()->Option<RoomWriter>{ROOM_WRITE.with(|c|if c.get(){None}else{c.set(true);Some(RoomWriter)})}
pub(super) fn decoding_inner()->bool{INNER.with(|c|c.get())}
pub(super) fn origin_owned()->bool{decoding_inner()&&ORIGIN_OWNER.with(|c|c.get())}
struct OriginOwner;impl Drop for OriginOwner{fn drop(&mut self){ORIGIN_OWNER.with(|c|c.set(false));}}
pub(super) struct Inner;
impl Drop for Inner{fn drop(&mut self){INNER.with(|c|c.set(false));}}
pub(super) fn begin_writer_inner(w:&World,p:Option<&PlayerSave>,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Result<Option<Inner>,SaveError>{
    let(items,foreign)=live(p,w,e,others);let requested=ROOM_WRITE.with(|c|c.get());
    if !requested{if foreign||!items.is_empty()||(w.seed==SEED&&!w.equine_archive().is_empty())||others.iter().any(|(d,_)|d.seed==SEED&&!d.equine_archive().is_empty()){return Err(err())}return Ok(None)}
    let p=p.ok_or_else(err)?;
    if packed||foreign||decoding_inner()||others.iter().any(|(x,_)|!empty_foreign(x))||witness(&items,w,p).is_err(){return Err(err())}
    INNER.with(|c|c.set(true));Ok(Some(Inner))
}
fn inner_allowed(inner:u32,has_equines:bool)->bool{
    if has_equines{return inner==equine_cargo_profile::VERSION}
    let allowed=inner==native_clock_profile::VERSION;
    #[cfg(feature="qa-slime-occupation-native")] let allowed=allowed||inner==occupation_profile::VERSION;
    allowed
}
fn seal(mut base:Vec<u8>,version:u32,foot:&[u8;4],payload:&[u8])->Option<Vec<u8>>{
    let inner=save_version_of(&base)?;
    if base.len()<12||payload.len()>MAX{return None}
    base.truncate(base.len()-4);base.extend(payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(foot);
    base[4..8].copy_from_slice(&version.to_le_bytes());base.extend(crc32(&base).to_le_bytes());Some(base)
}
fn unseal<'a>(bytes:&'a[u8],version:u32,foot:&[u8;4])->Result<(Vec<u8>,u32,&'a[u8]),SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(version){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=foot{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>MAX||inner==version||!supported_disk_version(inner){return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    Ok((base,inner,&bytes[start..f]))
}
pub(super) fn wrap(base:Vec<u8>,w:&World,p:Option<&PlayerSave>,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Vec<u8>{
    if base.is_empty(){return base}
    if !ROOM_WRITE.with(|c|c.get()){return base}
    let(items,foreign)=live(p,w,e,others);let Some(p)=p else{return Vec::new()};
    if packed||foreign||others.iter().any(|(x,_)|!empty_foreign(x)){return Vec::new()}
    let Ok(payload)=witness(&items,w,p)else{return Vec::new()};
    let Some(inner)=save_version_of(&base).filter(|v|supported_disk_version(*v))else{return Vec::new()};
    if !inner_allowed(inner,!w.equine_archive().is_empty()){return Vec::new()}
    // Positive EQE1 typed origin is separate from EGE1 item ownership.
    // Stripping only the outer EGE1 leaves an unknown (historical) or
    // unowned (current) origin profile, never ordinary EQC1 bytes.
    let Ok(origin)=origin_witness(w,p)else{return Vec::new()};
    let Some(base)=seal(base,ORIGIN_VERSION,ORIGIN_FOOT,&origin)else{return Vec::new()};
    let Some(base)=seal(base,VERSION,FOOT,&payload)else{return Vec::new()};
    if game_from_bytes(&base).is_err(){return Vec::new()}base
}
pub(super) fn open_origin(bytes:&[u8])->Result<SaveGame,SaveError>{
    if !origin_owned(){return Err(err())}
    let(base,inner,payload)=unseal(bytes,ORIGIN_VERSION,ORIGIN_FOOT)?;
    if inner==VERSION||inner==ORIGIN_VERSION{return Err(err())}
    // Consume the outer authority while decoding the existing native
    // EQC1/clock body; a hidden second EQE1 cannot borrow the permit.
    ORIGIN_OWNER.with(|c|c.set(false));
    let game=game_from_bytes(&base);
    ORIGIN_OWNER.with(|c|c.set(true));
    let mut g=game?;
    if !valid_scope(&g)||!inner_allowed(inner,!g.world.equine_archive().is_empty())
        ||origin_witness(&g.world,g.player.as_ref().ok_or_else(err)?)?.as_slice()!=payload{return Err(err())}
    g.versao=ORIGIN_VERSION;Ok(g)
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if decoding_inner(){return Err(err())}
    let(base,inner,payload)=unseal(bytes,VERSION,FOOT)?;
    if inner!=ORIGIN_VERSION{return Err(err())}
    INNER.with(|c|c.set(true));let _reset=Inner;
    ORIGIN_OWNER.with(|c|c.set(true));let _owner=OriginOwner;
    let mut g=game_from_bytes(&base)?;if !valid_scope(&g){return Err(err())}
    let(items,foreign)=loaded(&g);if foreign||witness(&items,&g.world,g.player.as_ref().ok_or_else(err)?)?.as_slice()!=payload{return Err(err())}
    g.versao=VERSION;Ok(g)
}
pub(crate) fn header(path:&std::path::Path)->bool{
    let mut b=[0;8];std::fs::File::open(path).and_then(|mut f|std::io::Read::read_exact(&mut f,&mut b)).is_ok()&&save_version_of(&b)==Some(VERSION)
}
