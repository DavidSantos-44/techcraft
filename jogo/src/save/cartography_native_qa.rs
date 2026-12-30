//! Detached map-only test carrier: integrity-bound MCQ2, guarded projection origin, no normal reader/registration.
use super::*;
use crate::{cartography_core::MapStore,cartography_item_carrier::MapItemIds, drops::{DroppedItem,DROP_ARCHIVE_LIMIT,ground_state_valid},
    item::{ItemComponents,ItemRegistry,ItemStack,persistable_stack},updater::sha256_hex};
use std::{collections::BTreeMap,fs,io::Write,num::NonZeroU8,path::{Path,PathBuf}};

const MAGIC:&[u8;4]=b"MCQ2";
pub(crate) const ORIGIN_VERSION:u32=u32::from_le_bytes(*b"MQO2");
const MAX_FILE:usize=64*1024*1024;
const MAX_MAPS_BYTES:usize=9*1024*1024;
const MAX_ROWS:usize=1024;
pub(crate) const APP_SEED:u64=815424;
pub(crate) const APP_SLUG:&str="qa-map2-persist";
pub(crate) const APP_ROOT_MARK:&[u8]=b"TECHCRAFT MCQ2 APP DISPOSABLE ROOT 1\n";
pub(crate) const APP_WORLD_MARK:&[u8]=b"TECHCRAFT MCQ2 APP DISPOSABLE ROOM 1\nseed=815424\n";
pub(crate) const APP_CHEST:IVec3=IVec3::new(6,150,5);
pub(crate) const APP_MARK:[(IVec3,crate::block::BlockId);3]=[
    (IVec3::new(1,149,1),crate::block::STONE),
    (IVec3::new(2,149,1),crate::block::SAND),
    (IVec3::new(3,149,1),crate::block::DEEPSLATE)];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Scope{App,#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))] GraphicsRuntime,#[cfg(feature="qa-cartography-app-transaction")] GraphicsTransaction,#[cfg(feature="qa-cartography-app-craft")] GraphicsCraft,#[cfg(feature="qa-cartography-app-exploration")] GraphicsExploration,#[cfg(feature="qa-cartography-app-live")] GraphicsLive,#[cfg(feature="qa-cartography-app-live-craft")] GraphicsLiveCraft,#[cfg(feature="qa-cartography-table-native-zoom")] GraphicsNativeTableZoom}
impl Scope{
    fn seed(self)->u64{match self{Self::App=>APP_SEED,#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]Self::GraphicsRuntime=>GRAPHICS_SEED,#[cfg(feature="qa-cartography-app-transaction")]Self::GraphicsTransaction=>TX_SEED,#[cfg(feature="qa-cartography-app-craft")]Self::GraphicsCraft=>MC_SEED,#[cfg(feature="qa-cartography-app-exploration")]Self::GraphicsExploration=>ME_SEED,#[cfg(feature="qa-cartography-app-live")]Self::GraphicsLive=>ML_SEED,#[cfg(feature="qa-cartography-app-live-craft")]Self::GraphicsLiveCraft=>MLC_SEED,#[cfg(feature="qa-cartography-table-native-zoom")]Self::GraphicsNativeTableZoom=>crate::cartography_table_native::SEED}}
    fn world(self,w:&World)->bool{match self{Self::App=>app_world_scope(w),#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]Self::GraphicsRuntime=>graphics_world_scope(w),#[cfg(feature="qa-cartography-app-transaction")]Self::GraphicsTransaction=>tx_world_scope(w),#[cfg(feature="qa-cartography-app-craft")]Self::GraphicsCraft=>mc_world_scope(w),#[cfg(feature="qa-cartography-app-exploration")]Self::GraphicsExploration=>me_world_scope(w),#[cfg(feature="qa-cartography-app-live")]Self::GraphicsLive=>ml_world_scope(w),#[cfg(feature="qa-cartography-app-live-craft")]Self::GraphicsLiveCraft=>mlc_world_scope(w),#[cfg(feature="qa-cartography-table-native-zoom")]Self::GraphicsNativeTableZoom=>crate::cartography_table_native::world_shape(w,false)}}
}
pub(crate) fn app_world_scope(w:&World)->bool{
    w.seed==APP_SEED&&w.dimension==Dimension::Overworld&&APP_MARK.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}

fn invalid()->SaveError{SaveError::CorruptChunk}
fn reserved(id:ItemId)->bool{matches!(id.0,65000..=65002)}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
enum Key{
    Inventory(u16),Offhand,Chest{dim:u8,pos:[i32;3],slot:u8},Drop{dim:u8,row:u16},
}
impl Key{
    fn write(self,out:&mut Vec<u8>){match self{
        Self::Inventory(i)=>{out.push(0);out.extend(i.to_le_bytes());},
        Self::Offhand=>out.push(1),
        Self::Chest{dim,pos,slot}=>{out.extend([2,dim]);for i in pos{out.extend(i.to_le_bytes());}out.push(slot);},
        Self::Drop{dim,row}=>{out.extend([3,dim]);out.extend(row.to_le_bytes());},
    }}
    fn read(r:&mut Reader<'_>)->Result<Self,SaveError>{Ok(match r.u8()?{
        0=>Self::Inventory(r.u16()?),1=>Self::Offhand,
        2=>Self::Chest{dim:r.u8()?,pos:[r.i32()?,r.i32()?,r.i32()?],slot:r.u8()?},
        3=>Self::Drop{dim:r.u8()?,row:r.u16()?},_=>return Err(invalid()),
    })}
}
#[derive(Clone,Copy,Debug,PartialEq)]
struct Row{stack:ItemStack,drop:Option<DroppedItem>}
type Rows=BTreeMap<Key,Row>;
struct Loaded{native:Vec<u8>,game:SaveGame,maps:MapStore,live_drops:Vec<DroppedItem>,rows:Rows,total_drops:usize}
fn canonical_map(s:ItemStack,store:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<[u8;4],SaveError>{
    let b=s.components.map_payload().ok_or_else(invalid)?;
    let core=ItemStack{components:ItemComponents::EMPTY,..s};
    if ItemComponents::restore_map(core,b,ids.filled,registry,store)!=Some(s){return Err(invalid());}
    Ok(b)
}
// App-only, explicit blank claim. A blank never has a MapStore ID;
// filled claims use the independently isolated test tag 6.
fn blank_allowed(scope:Scope)->bool{
    if scope==Scope::App{return true;}
    #[cfg(feature="qa-cartography-app-craft")]
    if scope==Scope::GraphicsCraft{return true;}
    #[cfg(feature="qa-cartography-app-live-craft")]
    if scope==Scope::GraphicsLiveCraft{return true;}
    false
}
fn claim_payload(s:ItemStack,store:&MapStore,registry:&ItemRegistry,ids:MapItemIds,scope:Scope)->Result<[u8;4],SaveError>{
    if blank_allowed(scope)&&s.item==ids.empty{
        if !persistable_stack(s,registry)||s!=ItemStack::new(registry,ids.empty,s.count){return Err(invalid());}
        return Ok([0;4]);
    }
    canonical_map(s,store,registry,ids)
}
fn safe_ordinary(s:ItemStack,ordinary:&ItemRegistry)->bool{
    !reserved(s.item)&&persistable_stack(s,ordinary)
}
fn extract_slot(slot:&mut Option<ItemStack>,key:Key,rows:&mut Rows,maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds,ordinary:&ItemRegistry,scope:Scope)->Result<(),SaveError>{
    if let Some(s)=*slot{
        if s.components.is_empty()&&!(blank_allowed(scope)&&s.item==ids.empty){
            if !safe_ordinary(s,ordinary){return Err(invalid());}
        }else{
            claim_payload(s,maps,registry,ids,scope)?;
            if rows.insert(key,Row{stack:s,drop:None}).is_some(){return Err(invalid());}
            *slot=None;
        }
    }Ok(())
}
fn no_private_native(g:&SaveGame,native:&[u8])->bool{
    // Conservative extra guard in this *technical fixture only*: if native
    // bytes contain a reserved fixture ID in any representation (even an
    // incidental two-byte collision), refuse. We do not teach the ordinary
    // loader a new ID or weaken its stack validations. A general runtime
    // will need structural audited registration instead of this filter.
    if (65000u16..=65002).any(|id|native.windows(2).any(|w|w==id.to_le_bytes())){return false;}
    let Some(p)=&g.player else{return false;};
    let ordinary=ItemRegistry::new();
    let mut all=Vec::new();collect_survival_component_claims(&p.survival,&mut all,|_|true);
    let mut claims=Vec::new();
    collect_survival_component_claims(&p.survival,&mut claims,|s|reserved(s.item)||!s.components.is_empty());
    let slots=VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)};
    dimension_component_claims(&g.world,&slots,Some(&g.tech),None,&mut claims,|s|reserved(s.item)||!s.components.is_empty(),true);
    dimension_component_claims(&g.world,&slots,Some(&g.tech),None,&mut all,|_|true,true);if !ordinary_extra_slots(&g.world,&g.tech,&g.village_mobs,&g.endgame,&mut all){return false;}
    if !claims.is_empty()||(65000u16..=65002).any(|id|tech_references_item(&g.tech,ItemId(id))||!no_reserved_extra_claims(&g.world,id,1..=0)){return false;}
    // This carrier explicitly certifies only the active overworld. Native
    // other dimensions created by this snapshot contain no map claims.
    for d in &g.others{
        let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        dimension_component_claims(&d.world,&slots,Some(&d.tech),None,&mut claims,|s|reserved(s.item)||!s.components.is_empty(),true);
        dimension_component_claims(&d.world,&slots,Some(&d.tech),None,&mut all,|_|true,true);if !ordinary_extra_slots(&d.world,&d.tech,&d.village_mobs,&d.endgame,&mut all){return false;}
        if !claims.is_empty()||(65000u16..=65002).any(|id|tech_references_item(&d.tech,ItemId(id))||!no_reserved_extra_claims(&d.world,id,1..=0)){return false;}
    }all.into_iter().all(|s|safe_ordinary(s,&ordinary))
}
fn ordinary_extra_slots(w:&World,t:&TechState,mobs:&[Mob],end:&EndgameState,out:&mut Vec<ItemStack>)->bool{
    // Room-only carrier does not admit any tech machine/digital/kinetic state.
    let empty=TechState::default();if !t.machines.is_empty()||!t.conduits.is_empty()||t.digital!=empty.digital||t.kinetic!=empty.kinetic{return false;}
    for stand in w.armor_stands(){for &s in &stand.armor{push_component_claim(out,s,|_|true);}}
    for row in w.wolf_records(){push_component_claim(out,row.armor,|_|true);}
    for row in w.farm_records(){match row.extra{
        Some(crate::farm_save::FarmExtra::Allay{given,carry})=>{push_component_claim(out,given,|_|true);push_component_claim(out,carry,|_|true);}
        Some(crate::farm_save::FarmExtra::Fox{held,..})=>push_component_claim(out,held,|_|true),_=>{}
    }}
    if let Some(farm)=&w.villager_farm{for inv in farm.inventories.values(){for &s in &inv.slots{push_component_claim(out,s,|_|true);}}}
    for mob in mobs{for s in [mob.allay_given(),mob.allay_carry(),mob.fox_held(),mob.wolf_armor()]{push_component_claim(out,s,|_|true);}}
    for projectile in &end.projectiles{push_component_claim(out,projectile.arrow_pickup,|_|true);}
    true
}
fn destination(g:&mut SaveGame,key:Key)->Option<&mut Option<ItemStack>>{
    match key{
        Key::Inventory(i)=>g.player.as_mut()?.survival.inventory.slots.get_mut(i as usize),
        Key::Offhand=>Some(g.player.as_mut()?.survival.offhand_slot_mut()),
        Key::Chest{dim,pos:[x,y,z],slot} if dim==g.dimension.id()=>{
            let p=IVec3::new(x,y,z);
            if !g.world.is_resident(p)||!crate::block::is_chest(g.world.get_block(p)){return None;}
            g.chests.get_mut(&p)?.slots.get_mut(slot as usize)
        },
        _=>None,
    }
}
fn validate_for(native:&[u8],maps:&MapStore,rows:&Rows,total_drops:usize,registry:&ItemRegistry,ids:MapItemIds,expected:Scope)->Result<(SaveGame,Vec<DroppedItem>),SaveError>{
    if native.len()>MAX_FILE||!native.starts_with(b"DVXL")||rows.len()>MAX_ROWS||total_drops>DROP_ARCHIVE_LIMIT{return Err(invalid());}
    let mut g=game_from_bytes(native)?;
    #[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]
    if expected==Scope::GraphicsRuntime{
        // Exact immutable scope-only shell: one selected filled-map claim,
        // no blanks, transient panes, arbitrary world, ground state or writes.
        if native!=graphics_native_shell().as_slice()||maps.len()!=1||rows.len()!=1||total_drops!=0{return Err(invalid());}
        let Some(row)=rows.get(&Key::Inventory(0))else{return Err(invalid());};
        if row.stack.item!=ids.filled||row.stack.count!=1||row.drop.is_some(){return Err(invalid());}
        let id=maps.id_from_value(0).ok_or_else(invalid)?;let map=maps.get(id).ok_or_else(invalid)?;
        if map.locked()||map.spec()!=crate::cartography_core::MapSpec::from_position(4.,4.,Dimension::Overworld,0).map_err(|_|invalid())?||map.tracking()!=crate::cartography_core::MapTracking::ORDINARY{return Err(invalid());}
    }
    #[cfg(feature="qa-cartography-app-transaction")]
    if expected==Scope::GraphicsTransaction{tx_validate(native,maps,rows,total_drops,registry,ids)?;}
    #[cfg(feature="qa-cartography-app-craft")]
    if expected==Scope::GraphicsCraft{mc_validate(native,maps,rows,total_drops,registry,ids)?;}
    #[cfg(feature="qa-cartography-app-exploration")]
    if expected==Scope::GraphicsExploration{me_validate(native,maps,rows,total_drops,registry,ids)?;}
    #[cfg(feature="qa-cartography-app-live")]
    if expected==Scope::GraphicsLive{ml_validate(&g,maps,rows,total_drops,registry,ids)?;}
    #[cfg(feature="qa-cartography-app-live-craft")]
    if expected==Scope::GraphicsLiveCraft{mlc_validate(&g,maps,rows,total_drops,registry,ids)?;}
    #[cfg(feature="qa-cartography-table-native-zoom")]
    if expected==Scope::GraphicsNativeTableZoom{mcz_validate(native,maps,rows,total_drops,registry,ids)?;}
    if g.base_seed!=expected.seed()||!expected.world(&g.world)||g.dimension!=Dimension::Overworld||!no_private_native(&g,native){return Err(invalid());}
    let mut private_drops=BTreeMap::new();
    for(&key,row) in rows{
        claim_payload(row.stack,maps,registry,ids,expected)?;
        match key{
            Key::Drop{dim,row:index}=>{
                if dim!=g.dimension.id()||index as usize>=total_drops{return Err(invalid());}
                let drop=row.drop.ok_or_else(invalid)?;
                if drop.stack!=row.stack||!ground_state_valid(drop.pos,drop.vel,drop.age,drop.pickup_delay)||private_drops.insert(index as usize,drop).is_some(){return Err(invalid());}
            },
            _=>{
                if row.drop.is_some(){return Err(invalid());}
                let dst=destination(&mut g,key).filter(|s|s.is_none()).ok_or_else(invalid)?;
                *dst=Some(row.stack);
            }
        }
    }
    let mut ordinary=g.world.take_drop_records().into_iter();
    if ordinary.len()+private_drops.len()!=total_drops{return Err(invalid());}
    let mut live=Vec::with_capacity(total_drops);
    for i in 0..total_drops{live.push(match private_drops.remove(&i){Some(d)=>d,None=>ordinary.next().ok_or_else(invalid)?});}
    if ordinary.next().is_some()||!private_drops.is_empty(){return Err(invalid());}
    Ok((g,live))
}
fn row_bytes_for(rows:&Rows,maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds,scope:Scope)->Result<(Vec<u8>,Vec<u8>),SaveError>{
    let mut keys=Vec::new();let mut raw=Vec::new();
    for(&key,row)in rows{
        key.write(&mut keys);key.write(&mut raw);
        raw.extend(claim_payload(row.stack,maps,registry,ids,scope)?);raw.push(row.stack.count);
        if let Some(d)=row.drop{for v in [d.pos.x,d.pos.y,d.pos.z,d.vel.x,d.vel.y,d.vel.z,d.age,d.pickup_delay]{raw.extend(v.to_bits().to_le_bytes());}}
    }
    Ok((keys,raw))
}
// All physical contents and store are integrity-bound together, not two
// independently published files. Claims list is independent of typed rows.
const HEAD:usize=4+5*4+2+2+4+4*64;
fn rewrite_projection(native:&[u8],from:u32,to:u32)->Result<Vec<u8>,SaveError>{
    if native.len()<12||save_version_of(native)!=Some(from)||crc32(&native[..native.len()-4]).to_le_bytes()!=native[native.len()-4..]{return Err(invalid());}
    let mut out=native.to_vec();out[4..8].copy_from_slice(&to.to_le_bytes());let end=out.len()-4;let sum=crc32(&out[..end]);out[end..].copy_from_slice(&sum.to_le_bytes());Ok(out)
}
pub(crate) fn stripped_projection(b:&[u8])->Result<Vec<u8>,SaveError>{
    if b.len()<HEAD+4||&b[..4]!=MAGIC{return Err(invalid());}let n=u32::from_le_bytes(b[4..8].try_into().unwrap())as usize;
    let end=HEAD.checked_add(n).ok_or_else(invalid)?;let native=b.get(HEAD..end).ok_or_else(invalid)?;
    if save_version_of(native)!=Some(ORIGIN_VERSION){return Err(invalid());}Ok(native.to_vec())
}
fn frame(native:&[u8],store:&[u8],keys:&[u8],raw:&[u8],n:usize,nrows:usize,total:usize)->Result<Vec<u8>,SaveError>{
    let original=save_version_of(native).ok_or_else(invalid)?;
    if original==ORIGIN_VERSION||supported_disk_version(ORIGIN_VERSION)||supported_outer_save_version(ORIGIN_VERSION){return Err(invalid());}
    let sealed=rewrite_projection(native,original,ORIGIN_VERSION)?;
    if game_from_bytes(&sealed).is_ok(){return Err(invalid());}let native=sealed.as_slice();
    if native.len()>MAX_FILE||store.len()>MAX_MAPS_BYTES||n>MAX_ROWS||nrows>MAX_ROWS||total>DROP_ARCHIVE_LIMIT{return Err(invalid());}
    let mut b=Vec::new();b.extend(MAGIC);
    for v in [native.len(),store.len(),keys.len(),raw.len(),total]{b.extend(u32::try_from(v).map_err(|_|invalid())?.to_le_bytes());}
    b.extend((n as u16).to_le_bytes());b.extend((nrows as u16).to_le_bytes());b.extend(original.to_le_bytes());
    for v in [native,store,keys,raw]{b.extend(sha256_hex(v).as_bytes());}
    for v in [native,store,keys,raw]{b.extend(v);}
    let sum=crc32(&b);b.extend(sum.to_le_bytes());if b.len()>MAX_FILE{return Err(invalid());}Ok(b)
}
fn encode_for(native:&[u8],maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds,scope:Scope)->Result<Vec<u8>,SaveError>{
    validate_for(native,maps,rows,total,registry,ids,scope)?;
    let m=maps.encode();let(keys,raw)=row_bytes_for(rows,maps,registry,ids,scope)?;
    frame(native,&m,&keys,&raw,rows.len(),rows.len(),total)
}
fn decode_for(b:&[u8],registry:&ItemRegistry,ids:MapItemIds,scope:Scope)->Result<Loaded,SaveError>{
    if b.len()<HEAD+4||b.len()>MAX_FILE{return Err(invalid());}
    let(body,tail)=b.split_at(b.len()-4);if crc32(body).to_le_bytes()!=tail{return Err(SaveError::ChecksumMismatch);}
    let mut r=Reader{data:body,at:0};if r.take(4)?!=MAGIC{return Err(SaveError::BadMagic);}
    let native_len=r.u32()?as usize;let map_len=r.u32()?as usize;let key_len=r.u32()?as usize;let raw_len=r.u32()?as usize;let total=r.u32()?as usize;
    let n=r.u16()?as usize;let nrows=r.u16()?as usize;let original=r.u32()?;
    if n>MAX_ROWS||nrows!=n||map_len>MAX_MAPS_BYTES||total>DROP_ARCHIVE_LIMIT||key_len>MAX_ROWS*15||raw_len>MAX_ROWS*52{return Err(invalid());}
    let mut hashes=Vec::new();for _ in 0..4{hashes.push(r.take(64)?);}
    let native=r.take(native_len)?;let store=r.take(map_len)?;let keys=r.take(key_len)?;let raw=r.take(raw_len)?;
    if r.at!=body.len()||[native,store,keys,raw].into_iter().zip(hashes).any(|(v,h)|sha256_hex(v).as_bytes()!=h){return Err(invalid());}
    if original==ORIGIN_VERSION||supported_disk_version(ORIGIN_VERSION)||supported_outer_save_version(ORIGIN_VERSION)||game_from_bytes(native).is_ok(){return Err(invalid());}
    let native=rewrite_projection(native,ORIGIN_VERSION,original)?;
    let maps=MapStore::decode(store).map_err(|_|invalid())?;if maps.encode()!=store{return Err(invalid());}
    let mut k=Reader{data:keys,at:0};let mut claimed=Vec::new();
    for _ in 0..n{let key=Key::read(&mut k)?;if claimed.last().is_some_and(|old|*old>=key){return Err(invalid());}claimed.push(key);}
    if k.at!=keys.len(){return Err(invalid());}
    let mut r=Reader{data:raw,at:0};let mut rows=Rows::new();
    for key in claimed{
        if Key::read(&mut r)?!=key{return Err(invalid());}
        let payload:[u8;4]=r.take(4)?.try_into().map_err(|_|invalid())?;
        let count=NonZeroU8::new(r.u8()?).ok_or_else(invalid)?;
        let stack=if payload==[0;4]&&blank_allowed(scope){
            ItemStack::new(registry,ids.empty,count.get())
        }else{
            if payload[0]!=6{return Err(invalid());}
            let id=maps.id_from_value(u32::from_le_bytes([payload[1],payload[2],payload[3],0])).ok_or_else(invalid)?;
            ids.filled_stack(id,count,&maps,registry).map_err(|_|invalid())?
        };
        if claim_payload(stack,&maps,registry,ids,scope)?!=payload||stack.count!=count.get(){return Err(invalid());}
        let drop=if matches!(key,Key::Drop{..}){let(pos,vel,age,pickup_delay)=read_ground_state(&mut r)?;Some(DroppedItem{stack,pos,vel,age,pickup_delay})}else{None};
        if rows.insert(key,Row{stack,drop}).is_some(){return Err(invalid());}
    }
    if r.at!=raw.len(){return Err(invalid());}
    let(game,live_drops)=validate_for(&native,&maps,&rows,total,registry,ids,scope)?;
    if encode_for(&native,&maps,&rows,total,registry,ids,scope)?.as_slice()!=b{return Err(invalid());}
    Ok(Loaded{native,game,maps,live_drops,rows,total_drops:total})
}

/// App snapshot projection: only admitted live slots/ground claims removed;
/// full ordinary App native extras are preserved by its existing writer.
pub(crate) struct AppProjection{
    pub(crate) player:PlayerSave,pub(crate) chests:HashMap<IVec3,ChestState>,
    pub(crate) ordinary_drops:Vec<DroppedItem>,
    rows:Rows,source_player:PlayerSave,source_chests:HashMap<IVec3,ChestState>,source_drops:Vec<DroppedItem>,
}
pub(crate) fn drop_bits_equal(a:&DroppedItem,b:&DroppedItem)->bool{
    a.stack==b.stack&&[a.pos.x,a.pos.y,a.pos.z,a.vel.x,a.vel.y,a.vel.z,a.age,a.pickup_delay].into_iter()
        .zip([b.pos.x,b.pos.y,b.pos.z,b.vel.x,b.vel.y,b.vel.z,b.age,b.pickup_delay]).all(|(x,y)|x.to_bits()==y.to_bits())
}
impl AppProjection{
    pub(crate) fn matches_live(&self,player:&PlayerSave,chests:&HashMap<IVec3,ChestState>,drops:&[DroppedItem])->bool{
        &self.source_player==player&&&self.source_chests==chests&&self.source_drops.len()==drops.len()
            &&self.source_drops.iter().zip(drops).all(|(a,b)|drop_bits_equal(a,b))
    }
    pub(crate) fn encode_app(&self,native:&[u8],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
        let out=encode_for(native,maps,&self.rows,self.source_drops.len(),registry,ids,Scope::App)?;
        let loaded=decode_for(&out,registry,ids,Scope::App)?;
        if !self.matches_live(loaded.game.player.as_ref().ok_or_else(invalid)?,&loaded.game.chests,&loaded.live_drops)||loaded.maps!=*maps{return Err(invalid());}Ok(out)
    }
}
pub(crate) fn project_app(world:&World,player:&PlayerSave,chests:&HashMap<IVec3,ChestState>,live:&[DroppedItem],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<AppProjection,SaveError>{
    if !app_world_scope(world){return Err(invalid());}
    project_claims(world,player,chests,live,maps,registry,ids,Scope::App)
}
fn project_claims(world:&World,player:&PlayerSave,chests:&HashMap<IVec3,ChestState>,live:&[DroppedItem],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds,scope:Scope)->Result<AppProjection,SaveError>{
    if live.len()>DROP_ARCHIVE_LIMIT{return Err(invalid());}
    let normal=ItemRegistry::new();let mut p=player.clone();let mut projected_chests=chests.clone();let mut rows=Rows::new();
    for(i,slot)in p.survival.inventory.slots.iter_mut().enumerate(){extract_slot(slot,Key::Inventory(i as u16),&mut rows,maps,registry,ids,&normal,scope)?;}
    extract_slot(p.survival.offhand_slot_mut(),Key::Offhand,&mut rows,maps,registry,ids,&normal,scope)?;
    for(pos,c)in &mut projected_chests{
        for(i,slot)in c.slots.iter_mut().enumerate(){extract_slot(slot,Key::Chest{dim:world.dimension.id(),pos:[pos.x,pos.y,pos.z],slot:i as u8},&mut rows,maps,registry,ids,&normal,scope)?;}
    }
    let mut ordinary=Vec::new();
    for(i,d)in live.iter().copied().enumerate(){
        if !ground_state_valid(d.pos,d.vel,d.age,d.pickup_delay){return Err(invalid());}
        if d.stack.components.is_empty()&&!(blank_allowed(scope)&&d.stack.item==ids.empty){if !safe_ordinary(d.stack,&normal){return Err(invalid());}ordinary.push(d);}
        else{claim_payload(d.stack,maps,registry,ids,scope)?;rows.insert(Key::Drop{dim:world.dimension.id(),row:i as u16},Row{stack:d.stack,drop:Some(d)});}
    }
    if rows.len()>MAX_ROWS{return Err(invalid());}
    Ok(AppProjection{player:p,chests:projected_chests,ordinary_drops:ordinary,rows,source_player:player.clone(),source_chests:chests.clone(),source_drops:live.to_vec()})
}
fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,expected:&[u8])->bool{
    real(path,false)&&path.metadata().is_ok_and(|m|m.len()==expected.len()as u64)&&fs::read(path).ok().as_deref()==Some(expected)
}
pub(crate) fn app_room_path(root:&Path)->Option<PathBuf>{
    let worlds=root.join("mundos");let room=worlds.join(APP_SLUG);let file=room.join("mundo.dvxl");
    if !root.is_absolute()||!real(root,true)||root.canonicalize().ok()?.as_path()!=root||!real(&worlds,true)||!real(&room,true)||!real(&file,false)
        ||file.canonicalize().ok()?.as_path()!=file||!marker(&root.join("qa-map2-persist-root.txt"),APP_ROOT_MARK)
        ||!marker(&room.join("qa-map2-persist-world.txt"),APP_WORLD_MARK){return None;}
    let entries=fs::read_dir(&worlds).ok()?.collect::<Result<Vec<_>,_>>().ok()?;
    (entries.len()==1&&entries[0].path()==room).then_some(file)
}
/// Test-created root only, never a normal game directory.
struct Session{root:PathBuf,path:PathBuf,old_hash:String,scope:Scope}
impl Session{
    fn path(root:&Path,scope:Scope)->Option<PathBuf>{
        match scope{Scope::App=>app_room_path(root),#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]Scope::GraphicsRuntime=>None,#[cfg(feature="qa-cartography-app-transaction")]Scope::GraphicsTransaction=>None,#[cfg(feature="qa-cartography-app-craft")]Scope::GraphicsCraft=>None,#[cfg(feature="qa-cartography-app-exploration")]Scope::GraphicsExploration=>None,#[cfg(feature="qa-cartography-app-live")]Scope::GraphicsLive=>None,#[cfg(feature="qa-cartography-app-live-craft")]Scope::GraphicsLiveCraft=>None,#[cfg(feature="qa-cartography-table-native-zoom")]Scope::GraphicsNativeTableZoom=>None}
    }
    fn read(path:&Path)->Result<Vec<u8>,SaveError>{
        if !real(path,false)||fs::metadata(path)?.len()>MAX_FILE as u64{return Err(invalid());}
        let b=fs::read(path)?;if b.len()>MAX_FILE{return Err(invalid());}Ok(b)
    }
    fn authorize_for(root:&Path,scope:Scope)->Result<Self,SaveError>{
        let path=Self::path(root,scope).ok_or_else(invalid)?;let old_hash=sha256_hex(&Self::read(&path)?);Ok(Self{root:root.to_path_buf(),path,old_hash,scope})
    }
    fn persist(&self,bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds)->Result<(),SaveError>{
        let old=Self::read(&self.path)?;
        if Self::path(&self.root,self.scope).as_ref()!=Some(&self.path)||sha256_hex(&old)!=self.old_hash{return Err(invalid());}
        if old.starts_with(MAGIC){decode_for(&old,registry,ids,self.scope)?;}else{
            let g=game_from_bytes(&old)?;if !self.scope.world(&g.world)||!no_private_native(&g,&old){return Err(invalid());}
        }
        decode_for(bytes,registry,ids,self.scope)?;
        if game_from_bytes(bytes).is_ok()||game_from_bytes(&stripped_projection(bytes)?).is_ok(){return Err(invalid());}
        let temp=self.path.with_extension("mcq2-tmp");
        let mut f=fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        let result=(||{
            f.write_all(bytes)?;f.sync_all()?;drop(f);
            if Self::path(&self.root,self.scope).as_ref()!=Some(&self.path)||sha256_hex(&Self::read(&self.path)?)!=self.old_hash{return Err(invalid());}
            fs::rename(&temp,&self.path)?;Ok(())
        })();
        if result.is_err(){let _=fs::remove_file(&temp);}result
    }
}
pub(crate) struct AppLoaded{pub(crate) game:SaveGame,pub(crate) maps:MapStore,pub(crate) live_drops:Vec<DroppedItem>}
pub(crate) fn app_open(root:&Path,path:&Path,old_sha:&str,registry:&ItemRegistry,ids:MapItemIds)->Result<AppLoaded,SaveError>{
    let session=Session::authorize_for(root,Scope::App)?;
    if session.path!=path||session.old_hash!=old_sha{return Err(invalid());}
    let bytes=Session::read(path)?;
    if sha256_hex(&bytes)!=old_sha{return Err(invalid());}
    if bytes.starts_with(MAGIC){
        let loaded=decode_for(&bytes,registry,ids,Scope::App)?;
        Ok(AppLoaded{game:loaded.game,maps:loaded.maps,live_drops:loaded.live_drops})
    }else{
        let mut game=game_from_bytes(&bytes)?;
        if game.base_seed!=APP_SEED||!app_world_scope(&game.world)||!no_private_native(&game,&bytes){return Err(invalid());}
        let live_drops=game.world.take_drop_records();
        Ok(AppLoaded{game,maps:MapStore::default(),live_drops})
    }
}
pub(crate) fn app_persist(root:&Path,path:&Path,old_sha:&str,bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds)->Result<String,SaveError>{
    let session=Session::authorize_for(root,Scope::App)?;
    if session.path!=path||session.old_hash!=old_sha{return Err(invalid());}
    session.persist(bytes,registry,ids)?;
    Ok(sha256_hex(bytes))
}


// MGR is a *different* scoped reader. The old App scope cannot open,
// authorize or persist these bytes; no runtime writer is exposed.
#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]
pub(crate) const GRAPHICS_SEED:u64=815426;
#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]
const GRAPHICS_MARK:[(IVec3,crate::block::BlockId);3]=[
    (IVec3::new(1,149,1),crate::block::STONE),
    (IVec3::new(2,149,1),crate::block::SAND),
    (IVec3::new(3,149,1),crate::block::DEEPSLATE)];
#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]
fn graphics_world_scope(w:&World)->bool{
    w.seed==GRAPHICS_SEED&&w.dimension==Dimension::Overworld&&w.chunk_count()==1
        &&GRAPHICS_MARK.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}
#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]
fn graphics_native_shell()->Vec<u8>{
    let mut w=World::new(GRAPHICS_SEED);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{w.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for (p,b) in GRAPHICS_MARK{w.set_block_quiet(p,b);}
    let normal=ItemRegistry::new();let mut state=crate::survival::SurvivalState::new();
    state.inventory.slots[1]=Some(ItemStack::new(&normal,crate::item::ITEM_PAPER,8));
    state.inventory.slots[2]=Some(ItemStack::new(&normal,crate::item::ITEM_COMPASS,1));
    let p=crate::math::Vec3::new(4.5,150.,4.5);
    game_to_bytes(&w,Some(&PlayerSave::new(p,0.,0.,p,state)),&HashMap::new())
}
#[cfg(any(feature="qa-cartography-graphics-runtime",feature="qa-cartography-app-readonly"))]
pub(crate) fn graphics_open(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,_permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<AppLoaded,SaveError>{
    // No ordinary DVXL bootstrap; reciprocal old scoped reader rejects.
    if !bytes.starts_with(MAGIC)||decode_for(bytes,registry,ids,Scope::App).is_ok(){return Err(invalid());}
    let loaded=decode_for(bytes,registry,ids,Scope::GraphicsRuntime)?;
    if game_from_bytes(bytes).is_ok()||game_from_bytes(&stripped_projection(bytes)?).is_ok(){return Err(invalid());}
    Ok(AppLoaded{game:loaded.game,maps:loaded.maps,live_drops:loaded.live_drops})
}
#[cfg(feature="qa-cartography-graphics-runtime")]
pub(crate) fn graphics_author_fixture(registry:&ItemRegistry,ids:MapItemIds,permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<(Vec<u8>,Vec<u8>,Vec<u8>),SaveError>{
    // Disposable author path only; never invoked by the graphics viewer.
    let native=graphics_native_shell();let mut g=game_from_bytes(&native)?;
    let mut maps=MapStore::default();let id=maps.create_empty_map_at(4,4,Dimension::Overworld).map_err(|_|invalid())?;
    for z in 0..128{for x in 0..128{
        let dx=x as i32-58;let dz=z as i32-65;let d=dx*dx+dz*dz;
        let color=if d>2600{48+((x/7+z/5)%4)as u8}else if d>2100{8+((x+z)%4)as u8}else if (x+2*z)%29<4{44+((x+z)%4)as u8}else if (x/9+z/11)%5==0{28+((x+z)%4)as u8}else{4+((x/5+z/6)%4)as u8};
        maps.update_color(id,Dimension::Overworld,x,z,color).map_err(|_|invalid())?;
    }}
    let player=g.player.as_mut().ok_or_else(invalid)?;
    let stack=ids.filled_stack(id,NonZeroU8::new(1).unwrap(),&maps,registry).map_err(|_|invalid())?;
    assert!(player.survival.inventory.slots[0].is_none());player.survival.inventory.slots[0]=Some(stack);
    let projection=project_claims(&g.world,player,&g.chests,&[],&maps,registry,ids,Scope::GraphicsRuntime)?;
    let projected=game_to_bytes(&g.world,Some(&projection.player),&g.furnaces);
    if projected!=native{return Err(invalid());}
    let outer=encode_for(&projected,&maps,&projection.rows,0,registry,ids,Scope::GraphicsRuntime)?;
    let opened=graphics_open(&outer,registry,ids,permit)?;
    if opened.game.player.as_ref()!=Some(&*player)||opened.maps!=maps||!opened.live_drops.is_empty(){return Err(invalid());}
    let stripped=stripped_projection(&outer)?;Ok((native,outer,stripped))
}

#[cfg(feature="qa-cartography-app-readonly")]
pub(crate) fn graphics_readonly_snapshot(world:&World,player:&PlayerSave,chests:&HashMap<IVec3,ChestState>,drops:&[DroppedItem],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
    // In-memory assertion helper only; no filesystem, no writer path.
    if !chests.is_empty()||!drops.is_empty()||!graphics_world_scope(world){return Err(invalid());}
    let projection=project_claims(world,player,chests,drops,maps,registry,ids,Scope::GraphicsRuntime)?;
    let native=game_to_bytes(world,Some(&projection.player),&HashMap::new());
    encode_for(&native,maps,&projection.rows,0,registry,ids,Scope::GraphicsRuntime)
}

// MGT is a different two-state, zoom-only technical authority. No ordinary,
// Map2, MGR or MGA writer or path is widened.
#[cfg(feature="qa-cartography-app-transaction")]
pub(crate) const TX_SEED:u64=815427;
#[cfg(feature="qa-cartography-app-transaction")]
pub(crate) const TX_TABLE:IVec3=IVec3::new(4,150,2);
#[cfg(feature="qa-cartography-app-transaction")]
fn tx_world_scope(w:&World)->bool{
    w.seed==TX_SEED&&w.dimension==Dimension::Overworld&&w.chunk_count()==1
    &&w.is_resident(TX_TABLE)&&w.get_block(TX_TABLE)==crate::block::CRAFTING_TABLE
    &&[(IVec3::new(1,149,1),crate::block::STONE),(IVec3::new(2,149,1),crate::block::SAND),(IVec3::new(3,149,1),crate::block::DEEPSLATE)].iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}
#[cfg(feature="qa-cartography-app-transaction")]
fn tx_native_shell(done:bool)->Vec<u8>{
    let mut w=World::new(TX_SEED);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{w.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for (p,b) in [(IVec3::new(1,149,1),crate::block::STONE),(IVec3::new(2,149,1),crate::block::SAND),(IVec3::new(3,149,1),crate::block::DEEPSLATE),(TX_TABLE,crate::block::CRAFTING_TABLE)]{w.set_block_quiet(p,b);}
    let normal=ItemRegistry::new();let mut state=crate::survival::SurvivalState::new();
    state.inventory.slots[1]=Some(ItemStack::new(&normal,crate::item::ITEM_PAPER,if done{7}else{8}));
    state.inventory.slots[2]=Some(ItemStack::new(&normal,crate::item::ITEM_COMPASS,1));
    let p=crate::math::Vec3::new(4.5,150.,4.5);
    game_to_bytes(&w,Some(&PlayerSave::new(p,0.,-0.35,p,state)),&HashMap::new())
}
#[cfg(feature="qa-cartography-app-transaction")]
fn tx_source_map()->Result<MapStore,SaveError>{
    let mut maps=MapStore::default();let id=maps.create_empty_map_at(4,4,Dimension::Overworld).map_err(|_|invalid())?;
    for z in 0..128{for x in 0..128{
        let dx=x as i32-58;let dz=z as i32-65;let d=dx*dx+dz*dz;
        let color=if d>2600{48+((x/7+z/5)%4)as u8}else if d>2100{8+((x+z)%4)as u8}else if (x+2*z)%29<4{44+((x+z)%4)as u8}else if (x/9+z/11)%5==0{28+((x+z)%4)as u8}else{4+((x/5+z/6)%4)as u8};
        maps.update_color(id,Dimension::Overworld,x,z,color).map_err(|_|invalid())?;
    }}Ok(maps)
}
#[cfg(feature="qa-cartography-app-transaction")]
fn tx_validate(native:&[u8],maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds)->Result<(),SaveError>{
    use crate::cartography_core::{CartographySlots,MapStack,MaterialStack,Material};
    let done=maps.len()==2;
    if !matches!(maps.len(),1|2)||native!=tx_native_shell(done)||rows.len()!=1||total!=0{return Err(invalid());}
    let row=rows.get(&Key::Inventory(0)).ok_or_else(invalid)?;
    let held=maps.id_from_value(u32::from(done)).ok_or_else(invalid)?;
    if row.drop.is_some()||row.stack!=ids.filled_stack(held,NonZeroU8::new(1).unwrap(),maps,registry).map_err(|_|invalid())?{return Err(invalid());}
    let mut expected=tx_source_map()?;
    if done{
        let one=NonZeroU8::new(1).unwrap();
        let mut inputs=CartographySlots{input:Some(MapStack{id:expected.id_from_value(0).unwrap(),count:one}),material:Some(MaterialStack{kind:Material::Paper,count:one})};
        let output=inputs.preview(&expected).map_err(|_|invalid())?;let mut dest=None;
        inputs.take(&mut expected,output,&mut dest,one).map_err(|_|invalid())?;
    }
    if expected.encode()!=maps.encode(){return Err(invalid());}Ok(())
}
#[cfg(feature="qa-cartography-app-transaction")]
pub(crate) fn tx_open(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,_permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<AppLoaded,SaveError>{
    if !bytes.starts_with(MAGIC)||decode_for(bytes,registry,ids,Scope::App).is_ok(){return Err(invalid());}
    let loaded=decode_for(bytes,registry,ids,Scope::GraphicsTransaction)?;
    if game_from_bytes(bytes).is_ok()||game_from_bytes(&stripped_projection(bytes)?).is_ok(){return Err(invalid());}
    Ok(AppLoaded{game:loaded.game,maps:loaded.maps,live_drops:loaded.live_drops})
}
#[cfg(feature="qa-cartography-app-transaction")]
pub(crate) fn tx_snapshot(world:&World,player:&PlayerSave,maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
    if !tx_world_scope(world){return Err(invalid());}
    let projection=project_claims(world,player,&HashMap::new(),&[],maps,registry,ids,Scope::GraphicsTransaction)?;
    let native=game_to_bytes(world,Some(&projection.player),&HashMap::new());
    encode_for(&native,maps,&projection.rows,0,registry,ids,Scope::GraphicsTransaction)
}
#[cfg(feature="qa-cartography-app-transaction")]
pub(crate) fn tx_author_fixture(registry:&ItemRegistry,ids:MapItemIds,permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<(Vec<u8>,Vec<u8>,Vec<u8>),SaveError>{
    let native=tx_native_shell(false);let mut g=game_from_bytes(&native)?;let maps=tx_source_map()?;
    let player=g.player.as_mut().ok_or_else(invalid)?;
    player.survival.inventory.slots[0]=Some(ids.filled_stack(maps.id_from_value(0).unwrap(),NonZeroU8::new(1).unwrap(),&maps,registry).map_err(|_|invalid())?);
    let outer=tx_snapshot(&g.world,player,&maps,registry,ids)?;
    let opened=tx_open(&outer,registry,ids,permit)?;
    if opened.game.player.as_ref()!=Some(&*player)||opened.maps!=maps||!opened.live_drops.is_empty(){return Err(invalid());}
    let stripped=stripped_projection(&outer)?;Ok((native,outer,stripped))
}

// MGC: exact A (materials), B (native empty map), C (activated native map).
// Same framing and existing blank claim representation as the headless App;
// old scopes never admit these different seed/room/canonical bytes.
#[cfg(feature="qa-cartography-app-craft")]
pub(crate) const MC_SEED:u64=815428;
#[cfg(feature="qa-cartography-app-craft")]
pub(crate) const MC_TABLE:IVec3=IVec3::new(4,150,2);
#[cfg(feature="qa-cartography-app-craft")]
fn mc_world_scope(w:&World)->bool{
    w.seed==MC_SEED&&w.dimension==Dimension::Overworld&&w.chunk_count()==1
    &&w.is_resident(MC_TABLE)&&w.get_block(MC_TABLE)==crate::block::CRAFTING_TABLE
    &&[(IVec3::new(1,149,1),crate::block::STONE),(IVec3::new(2,149,1),crate::block::SAND),(IVec3::new(3,149,1),crate::block::DEEPSLATE)].iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}
#[cfg(feature="qa-cartography-app-craft")]
fn mc_native_shell(stage:u8)->Vec<u8>{
    let mut w=World::new(MC_SEED);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{w.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for (p,b) in [(IVec3::new(1,149,1),crate::block::STONE),(IVec3::new(2,149,1),crate::block::SAND),(IVec3::new(3,149,1),crate::block::DEEPSLATE),(MC_TABLE,crate::block::CRAFTING_TABLE)]{w.set_block_quiet(p,b);}
    let normal=ItemRegistry::new();let mut state=crate::survival::SurvivalState::new();
    if stage==0{
        state.inventory.slots[0]=Some(ItemStack::new(&normal,crate::item::ITEM_PAPER,8));
        state.inventory.slots[1]=Some(ItemStack::new(&normal,crate::item::ITEM_COMPASS,1));
    }
    state.inventory.slots[2]=Some(ItemStack::new(&normal,crate::item::ITEM_STONE,64));
    let p=crate::math::Vec3::new(4.5,150.,4.5);
    game_to_bytes(&w,Some(&PlayerSave::new(p,0.,-0.35,p,state)),&HashMap::new())
}
#[cfg(feature="qa-cartography-app-craft")]
fn mc_validate(native:&[u8],maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds)->Result<(),SaveError>{
    if total!=0{return Err(invalid());}
    let stage=match(maps.len(),rows.len()){
        (0,0)=>0,(0,1)=>1,(1,1)=>2,_=>return Err(invalid())
    };
    if native!=mc_native_shell(stage).as_slice(){return Err(invalid());}
    if stage==0{return Ok(());}
    let row=rows.get(&Key::Inventory(0)).ok_or_else(invalid)?;
    if row.drop.is_some(){return Err(invalid());}
    if stage==1{
        if row.stack!=ItemStack::new(registry,ids.empty,1){return Err(invalid());}
    }else{
        let mut expected=MapStore::default();let id=expected.create_empty_map_at(4,4,Dimension::Overworld).map_err(|_|invalid())?;
        if expected.encode()!=maps.encode()||row.stack!=ids.filled_stack(id,NonZeroU8::new(1).unwrap(),maps,registry).map_err(|_|invalid())?{return Err(invalid());}
    }
    Ok(())
}
#[cfg(feature="qa-cartography-app-craft")]
pub(crate) fn mc_stage(game:&SaveGame,maps:&MapStore,ids:MapItemIds)->Result<u8,SaveError>{
    let player=game.player.as_ref().ok_or_else(invalid)?;
    let s=player.survival.inventory.slots[0].ok_or_else(invalid)?;
    match (maps.len(),s.item,s.count){
        (0,crate::item::ITEM_PAPER,8)=>Ok(0),
        (0,item,1)if item==ids.empty=>Ok(1),
        (1,item,1)if item==ids.filled=>Ok(2),_=>Err(invalid())
    }
}
#[cfg(feature="qa-cartography-app-craft")]
pub(crate) fn mc_open(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,_permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<AppLoaded,SaveError>{
    if !bytes.starts_with(MAGIC)||decode_for(bytes,registry,ids,Scope::App).is_ok(){return Err(invalid());}
    let loaded=decode_for(bytes,registry,ids,Scope::GraphicsCraft)?;
    if game_from_bytes(bytes).is_ok()||game_from_bytes(&stripped_projection(bytes)?).is_ok(){return Err(invalid());}
    mc_stage(&loaded.game,&loaded.maps,ids)?;
    Ok(AppLoaded{game:loaded.game,maps:loaded.maps,live_drops:loaded.live_drops})
}
#[cfg(feature="qa-cartography-app-craft")]
pub(crate) fn mc_snapshot(world:&World,player:&PlayerSave,maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
    if !mc_world_scope(world){return Err(invalid());}
    let projection=project_claims(world,player,&HashMap::new(),&[],maps,registry,ids,Scope::GraphicsCraft)?;
    let native=game_to_bytes(world,Some(&projection.player),&HashMap::new());
    encode_for(&native,maps,&projection.rows,0,registry,ids,Scope::GraphicsCraft)
}
#[cfg(feature="qa-cartography-app-craft")]
pub(crate) fn mc_author_fixture(registry:&ItemRegistry,ids:MapItemIds,permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<(Vec<u8>,Vec<u8>,Vec<u8>),SaveError>{
    let native=mc_native_shell(0);let g=game_from_bytes(&native)?;let maps=MapStore::default();
    let player=g.player.as_ref().ok_or_else(invalid)?;
    let outer=mc_snapshot(&g.world,player,&maps,registry,ids)?;
    let opened=mc_open(&outer,registry,ids,permit)?;
    if opened.game.player.as_ref()!=Some(player)||opened.maps!=maps||!opened.live_drops.is_empty(){return Err(invalid());}
    let stripped=stripped_projection(&outer)?;Ok((native,outer,stripped))
}

// MGE exact known-resident raster fixture. No new claim representation,
// ordinary palette fallback, arbitrary world or persisted tracker counter.
#[cfg(feature="qa-cartography-app-exploration")]
pub(crate) const ME_SEED:u64=815429;
#[cfg(feature="qa-cartography-app-exploration")]
fn me_world_scope(w:&World)->bool{
    w.seed==ME_SEED&&w.dimension==Dimension::Overworld&&w.chunk_count()==4
    &&[(IVec3::new(0,149,0),crate::block::GRASS),(IVec3::new(8,149,0),crate::block::SAND),
        (IVec3::new(16,149,0),crate::block::STONE),(IVec3::new(24,149,0),crate::block::DEEPSLATE),
        (IVec3::new(10,151,17),crate::block::WATER),(IVec3::new(4,150,8),crate::block::GLASS),
        (IVec3::new(5,150,5),crate::block::CRAFTING_TABLE)].iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}
#[cfg(feature="qa-cartography-app-exploration")]
fn me_native_shell()->Vec<u8>{
    use crate::{block,chunk::{Chunk,ChunkPos}};
    let mut w=World::new(ME_SEED);
    for cx in 0..2{for cz in 0..2{
        let mut c=Chunk::new(ChunkPos::new(cx,cz));
        for lx in 0..16{for lz in 0..16{
            let x=cx*16+lx;let z=cz*16+lz;
            c.set(lx,149,lz,match x{0..=7=>block::GRASS,8..=15=>block::SAND,16..=23=>block::STONE,_=>block::DEEPSLATE});
            if(8..16).contains(&x)&&(16..24).contains(&z){c.set(lx,150,lz,block::WATER);c.set(lx,151,lz,block::WATER);}
            // Transparent glass witness away from the native player's feet.
            if(x,z)==(4,8){c.set(lx,150,lz,block::GLASS);}
            if(x,z)==(5,5){c.set(lx,150,lz,block::CRAFTING_TABLE);}
        }}
        // The native save includes edited chunks only; this explicit fixture is authored, not regenerated.
        c.edited=true;
        w.insert_chunk(c);
    }}
    let normal=ItemRegistry::new();let mut state=crate::survival::SurvivalState::new();
    state.inventory.slots[1]=Some(ItemStack::new(&normal,crate::item::ITEM_STONE,1));
    let p=crate::math::Vec3::new(4.5,150.,4.5);
    game_to_bytes(&w,Some(&PlayerSave::new(p,std::f32::consts::PI,-0.35,p,state)),&HashMap::new())
}
#[cfg(feature="qa-cartography-app-exploration")]
pub(crate) fn me_expected_maps(done:bool)->Result<MapStore,SaveError>{
    let mut maps=MapStore::default();let id=maps.create_empty_map_at(4,4,Dimension::Overworld).map_err(|_|invalid())?;
    if done{
        // Independent exact analytical 128×128 reference for this fixed
        // native shell, *not* a call to the world sampler or stripe engine.
        // Unknown craft table at x5 suppresses its entire stripe column;
        // absent chunks outside 0..32 stay zero. Flat z0 has previous
        // height zero => HIGH; subsequent NORMAL. Two-deep water HIGH,
        // returning from height151 to149 at z24 LOW. Glass descends.
        let mut pixels=Vec::new();
        for x in 0..32{if x==5{continue;}for z in 0..32{
            let base:u8=match x{0..=7=>1,8..=15=>2,16..=23=>11,_=>59};
            let value=if (8..16).contains(&x)&&(16..24).contains(&z){50}
                else if (8..16).contains(&x)&&z==24{8}
                else{base*4+if z==0{2}else{1}};
            pixels.push(((64+x)as usize,(64+z)as usize,value));
        }}
        if pixels.len()!=992||maps.update_pixel_batch(id,Dimension::Overworld,&pixels).map_err(|_|invalid())?!=992{return Err(invalid());}
    }Ok(maps)
}
#[cfg(feature="qa-cartography-app-exploration")]
pub(crate) fn me_done(maps:&MapStore)->Result<bool,SaveError>{
    let bytes=maps.encode();
    if bytes==me_expected_maps(false)?.encode(){Ok(false)}
    else if bytes==me_expected_maps(true)?.encode(){Ok(true)}else{Err(invalid())}
}
#[cfg(feature="qa-cartography-app-exploration")]
fn me_validate(native:&[u8],maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds)->Result<(),SaveError>{
    if total!=0||native!=me_native_shell().as_slice()||maps.len()!=1||rows.len()!=1{return Err(invalid());}
    me_done(maps)?;
    let row=rows.get(&Key::Inventory(0)).ok_or_else(invalid)?;
    let id=maps.id_from_value(0).ok_or_else(invalid)?;
    if row.drop.is_some()||row.stack!=ids.filled_stack(id,NonZeroU8::new(1).unwrap(),maps,registry).map_err(|_|invalid())?{return Err(invalid());}Ok(())
}
#[cfg(feature="qa-cartography-app-exploration")]
pub(crate) fn me_open(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,_permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<AppLoaded,SaveError>{
    if !bytes.starts_with(MAGIC)||decode_for(bytes,registry,ids,Scope::App).is_ok(){return Err(invalid());}
    let loaded=decode_for(bytes,registry,ids,Scope::GraphicsExploration)?;
    if game_from_bytes(bytes).is_ok()||game_from_bytes(&stripped_projection(bytes)?).is_ok(){return Err(invalid());}
    Ok(AppLoaded{game:loaded.game,maps:loaded.maps,live_drops:loaded.live_drops})
}
#[cfg(feature="qa-cartography-app-exploration")]
pub(crate) fn me_snapshot(world:&World,player:&PlayerSave,maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
    if !me_world_scope(world){return Err(invalid());}
    let projection=project_claims(world,player,&HashMap::new(),&[],maps,registry,ids,Scope::GraphicsExploration)?;
    let native=game_to_bytes(world,Some(&projection.player),&HashMap::new());
    encode_for(&native,maps,&projection.rows,0,registry,ids,Scope::GraphicsExploration)
}
#[cfg(feature="qa-cartography-app-exploration")]
pub(crate) fn me_author_fixture(registry:&ItemRegistry,ids:MapItemIds,permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<(Vec<u8>,Vec<u8>,Vec<u8>),SaveError>{
    let native=me_native_shell();let mut g=game_from_bytes(&native)?;let maps=me_expected_maps(false)?;
    let player=g.player.as_mut().ok_or_else(invalid)?;
    player.survival.inventory.slots[0]=Some(ids.filled_stack(maps.id_from_value(0).unwrap(),NonZeroU8::new(1).unwrap(),&maps,registry).map_err(|_|invalid())?);
    let outer=me_snapshot(&g.world,player,&maps,registry,ids)?;
    let opened=me_open(&outer,registry,ids,permit)?;
    if opened.game.player.as_ref()!=Some(&*player)||opened.maps!=maps||!opened.live_drops.is_empty(){return Err(invalid());}
    let stripped=stripped_projection(&outer)?;Ok((native,outer,stripped))
}

#[cfg(all(test,feature="qa-cartography-app-exploration"))]
#[test]
fn mge_exact_known_resident_fixture_independent_vector(){
    use crate::{cartography_world_sample::{sample_column,SampleError,ColumnSample},cartography_raster_tick::{RasterSteps,TickReport}};
    let native=me_native_shell();let game=game_from_bytes(&native).unwrap();let w=&game.world;
    assert_eq!(w.chunk_count(),4);
    assert_eq!(sample_column(w,4,8),Ok(ColumnSample{base_color:1,height:149,fluid_depth:0}));
    assert_eq!(sample_column(w,10,17),Ok(ColumnSample{base_color:12,height:151,fluid_depth:2}));
    assert_eq!(sample_column(w,5,5),Err(SampleError::UnknownBlock(crate::block::CRAFTING_TABLE)));
    assert_eq!(sample_column(w,-1,0),Err(SampleError::NonResident));
    let mut maps=me_expected_maps(false).unwrap();let id=maps.id_from_value(0).unwrap();let mut steps=RasterSteps::default();
    assert_eq!(steps.tick(&mut maps,id,w,4.5,4.5,false,true).unwrap(),TickReport::default());
    assert_eq!(steps.tick(&mut maps,id,w,4.5,4.5,true,false).unwrap(),TickReport::default());
    let mut changed=0;let mut unknown=0;let mut unloaded=0;
    for expected in 1..=16{
        let r=steps.tick(&mut maps,id,w,4.5,4.5,true,true).unwrap();assert!(r.stepped);assert_eq!(steps.step(id),expected);
        changed+=r.changed;unknown+=r.unresolved_columns;unloaded+=r.unloaded_pixels;
    }
    assert_eq!(changed,992);assert!(unknown>0&&unloaded>0);assert_eq!(maps.encode(),me_expected_maps(true).unwrap().encode());
    assert_eq!(w.chunk_count(),4);assert_eq!(game_to_bytes(w,game.player.as_ref(),&HashMap::new()),native);
    println!("MGE_INDEPENDENT_VECTOR_OK packed_pixels=16384 changed=992 logical_steps=16 inactive=1 client=1 water=1 glass=1 unknown_refused={unknown} nonresident={unloaded} native_chunks=4 native_bytes_exact=1");
}

#[cfg(feature="qa-cartography-app-live")]
pub(crate) const ML_SEED:u64=815430;
#[cfg(feature="qa-cartography-app-live")]
pub(crate) const ML_UNKNOWN:IVec3=IVec3::new(-58,150,11);
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_positions()->Vec<crate::chunk::ChunkPos>{(-4..=4).map(|x|crate::chunk::ChunkPos::new(x,0)).collect()}
#[cfg(feature="qa-cartography-app-live")]
fn ml_spawn()->crate::math::Vec3{crate::math::Vec3::new(-62.5,150.,2.5)}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_player_in_room(p:crate::math::Vec3)->bool{
    p.x.is_finite()&&p.y.is_finite()&&p.z.is_finite()&&(-63.0..79.0).contains(&p.x)&&(149.9..155.0).contains(&p.y)&&(1.0..15.0).contains(&p.z)
}
#[cfg(feature="qa-cartography-app-live")]
fn ml_floor(x:i32)->BlockId{if (-32..0).contains(&x){crate::block::DEEPSLATE}else{crate::block::STONE}}
#[cfg(feature="qa-cartography-app-live")]
fn ml_block(x:i32,y:i32,z:i32)->BlockId{
    use crate::block::{AIR,STONE,CRAFTING_TABLE};
    if y==148{return STONE;}if y==149{return ml_floor(x);}
    if (150..=153).contains(&y)&&(x==-64||x==79||z==0||z==15){return STONE;}
    if IVec3::new(x,y,z)==ML_UNKNOWN{return CRAFTING_TABLE;}AIR
}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_resident_scope(w:&World)->bool{
    w.seed==ML_SEED&&w.dimension==Dimension::Overworld&&w.chunk_count()==9
        &&ml_positions().into_iter().all(|p|w.chunk(p).is_some())
        &&w.get_block(ML_UNKNOWN)==crate::block::CRAFTING_TABLE
}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_world_scope(w:&World)->bool{
    if !ml_resident_scope(w){return false;}
    for cp in ml_positions(){
        let Some(c)=w.chunk(cp)else{return false;};if !c.edited{return false;}
        for y in 0..crate::chunk::WORLD_HEIGHT{for lz in 0..16{for lx in 0..16{
            if c.get(lx,y,lz)!=ml_block(cp.x*16+lx,y,lz){return false;}
        }}}
    }true
}
#[cfg(feature="qa-cartography-app-live")]
fn ml_base_maps()->Result<MapStore,SaveError>{
    let mut maps=MapStore::default();let id=maps.create_empty_map_at(4,4,Dimension::Overworld).map_err(|_|invalid())?;
    if id.value()!=0{return Err(invalid());}Ok(maps)
}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_expected_pixel(x:usize,z:usize)->u8{
    let wx=x as i32-64;let wz=z as i32-64;
    if !(-64..64).contains(&wx)||!(0..16).contains(&wz)||wx==ML_UNKNOWN.x{return 0;}
    // Independent resident geometry and source shade thresholds. First valid
    // row follows absent-height zero, perimeter top is153 vs floor149.
    if wx==-64{return 44+if wz==0{2}else{1};}
    if wz==0||wz==15{return 46;}
    let base=if ml_floor(wx)==crate::block::DEEPSLATE{59}else{11};
    base*4+if wz==1{0}else{1}
}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_maps_valid(maps:&MapStore)->bool{
    let Ok(mut check)=ml_base_maps()else{return false;};let Some(id)=maps.id_from_value(0)else{return false;};
    if maps.len()!=1{return false;}let Some(state)=maps.get(id)else{return false;};
    let mut written=Vec::new();
    for z in 0..128{for x in 0..128{
        let value=state.color(x,z).unwrap_or(0);if value==0{continue;}
        if value!=ml_expected_pixel(x,z){return false;}written.push((x,z,value));
    }}
    if check.update_pixel_batch(id,Dimension::Overworld,&written).ok()!=Some(written.len()){return false;}
    check.encode()==maps.encode()
}
#[cfg(feature="qa-cartography-app-live")]
fn ml_validate(g:&SaveGame,maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds)->Result<(),SaveError>{
    if total!=0||!ml_world_scope(&g.world)||!ml_maps_valid(maps)||rows.len()!=1||g.world.native_clock.is_none()
        ||!g.furnaces.is_empty()||!g.chests.is_empty()||!g.button_timers.is_empty()||!g.enchanting.is_empty()||!g.anvils.is_empty()
        ||!g.brewing.is_empty()||!g.village_mobs.is_empty()||g.wither.is_some()||!g.beacons.is_empty()||g.ecossistema.is_some()
        ||g.others.len()!=2{return Err(invalid());}
    let p=g.player.as_ref().ok_or_else(invalid)?;
    if !ml_player_in_room(p.pos)||p.spawn!=ml_spawn()||!p.yaw.is_finite()||!p.pitch.is_finite()
        ||p.survival.mode!=crate::survival::GameMode::Survival||p.survival.is_dead()||p.survival.inventory.selected>1
        ||p.survival.offhand().is_some(){return Err(invalid());}
    let normal=ItemRegistry::new();for(i,slot)in p.survival.inventory.slots.iter().enumerate(){
        if *slot!=if i==1{Some(ItemStack::new(&normal,crate::item::ITEM_STONE,1))}else{None}{return Err(invalid());}
    }
    let row=rows.get(&Key::Inventory(0)).ok_or_else(invalid)?;let id=maps.id_from_value(0).ok_or_else(invalid)?;
    if row.drop.is_some()||row.stack!=ids.filled_stack(id,NonZeroU8::new(1).unwrap(),maps,registry).map_err(|_|invalid())?{return Err(invalid());}
    let empty=TechState::default();
    for(d,dim)in g.others.iter().zip([Dimension::Infernal,Dimension::Final]){
        if d.dimension!=dim||d.world.dimension!=dim||d.world.seed!=dim.seed_for(ML_SEED)||d.world.chunk_count()!=0
            ||!d.furnaces.is_empty()||!d.chests.is_empty()||!d.button_timers.is_empty()||!d.enchanting.is_empty()||!d.anvils.is_empty()
            ||!d.brewing.is_empty()||!d.village_mobs.is_empty()||d.wither.is_some()||!d.beacons.is_empty()||!d.world.drop_records().is_empty()
            ||!d.tech.machines.is_empty()||!d.tech.conduits.is_empty()||d.tech.digital!=empty.digital||d.tech.kinetic!=empty.kinetic{return Err(invalid());}
    }Ok(())
}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_open(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,_permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<AppLoaded,SaveError>{
    if !bytes.starts_with(MAGIC)||decode_for(bytes,registry,ids,Scope::App).is_ok(){return Err(invalid());}
    let loaded=decode_for(bytes,registry,ids,Scope::GraphicsLive)?;
    if game_from_bytes(bytes).is_ok()||game_from_bytes(&stripped_projection(bytes)?).is_ok(){return Err(invalid());}
    Ok(AppLoaded{game:loaded.game,maps:loaded.maps,live_drops:loaded.live_drops})
}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_project(world:&World,player:&PlayerSave,chests:&HashMap<IVec3,ChestState>,live:&[DroppedItem],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<AppProjection,SaveError>{
    if !ml_world_scope(world)||!chests.is_empty()||!live.is_empty()||!ml_maps_valid(maps){return Err(invalid());}
    project_claims(world,player,chests,live,maps,registry,ids,Scope::GraphicsLive)
}
#[cfg(feature="qa-cartography-app-live")]
impl AppProjection{
    pub(crate) fn encode_live(&self,native:&[u8],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
        let out=encode_for(native,maps,&self.rows,self.source_drops.len(),registry,ids,Scope::GraphicsLive)?;
        let loaded=decode_for(&out,registry,ids,Scope::GraphicsLive)?;
        if loaded.native!=native||!self.matches_live(loaded.game.player.as_ref().ok_or_else(invalid)?,&loaded.game.chests,&loaded.live_drops)||loaded.maps!=*maps{return Err(invalid());}Ok(out)
    }
}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_witnesses(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,_permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<(Vec<u8>,Vec<u8>),SaveError>{
    let loaded=decode_for(bytes,registry,ids,Scope::GraphicsLive)?;Ok((loaded.native,stripped_projection(bytes)?))
}
#[cfg(feature="qa-cartography-app-live")]
pub(crate) fn ml_author_fixture(registry:&ItemRegistry,ids:MapItemIds,permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<(Vec<u8>,Vec<u8>,Vec<u8>,Vec<u8>),SaveError>{
    let mut w=World::new(ML_SEED);
    for cp in ml_positions(){
        let mut c=crate::chunk::Chunk::new(cp);
        for y in 148..=153{for z in 0..16{for x in 0..16{c.set(x,y,z,ml_block(cp.x*16+x,y,z));}}}
        c.edited=true;w.insert_chunk(c);
    }
    let normal=ItemRegistry::new();let mut state=crate::survival::SurvivalState::new();
    state.inventory.slots[1]=Some(ItemStack::new(&normal,crate::item::ITEM_STONE,1));
    let p=ml_spawn();let player=PlayerSave::new(p,-std::f32::consts::FRAC_PI_2,0.,p,state);
    let plain=game_to_bytes(&w,Some(&player),&HashMap::new());
    w.native_clock=Some(crate::native_world_clock::Clock::from_parts(6000,0,0,true).map_err(|_|invalid())?);
    let native=game_to_bytes(&w,Some(&player),&HashMap::new());
    let g=game_from_bytes(&native)?;let maps=ml_base_maps()?;
    let mut live=g.player.clone().ok_or_else(invalid)?;
    live.survival.inventory.slots[0]=Some(ids.filled_stack(maps.id_from_value(0).unwrap(),NonZeroU8::new(1).unwrap(),&maps,registry).map_err(|_|invalid())?);
    let projection=ml_project(&g.world,&live,&HashMap::new(),&[],&maps,registry,ids)?;
    let outer=projection.encode_live(&native,&maps,registry,ids)?;
    let loaded=ml_open(&outer,registry,ids,permit)?;
    if loaded.maps!=maps||loaded.game.player.as_ref()!=Some(&live){return Err(invalid());}
    let stripped=stripped_projection(&outer)?;Ok((plain,native,outer,stripped))
}

#[cfg(all(test,feature="qa-cartography-app-live"))]
#[test]
fn mgl_native_corridor_independent_motion_and_unknown(){
    let (reg,ids,permit)=crate::launch_root::map_runtime::app_live::author_registry().unwrap();
    let(_,native,outer,_)=ml_author_fixture(&reg,ids,&permit).unwrap();
    let loaded=ml_open(&outer,&reg,ids,&permit).unwrap();let w=&loaded.game.world;assert!(ml_world_scope(w));
    let mut maps=loaded.maps;let id=maps.id_from_value(0).unwrap();let mut raster=crate::cartography_raster_tick::RasterSteps::default();
    let mut unknown=0;let mut unloaded=0;
    for _ in 0..16{let report=raster.tick(&mut maps,id,w,-62.5,2.5,true,true).unwrap();unknown+=report.unresolved_columns;unloaded+=report.unloaded_pixels;}
    assert!(unknown>0&&unloaded>0);assert!(ml_maps_valid(&maps));assert_eq!(maps.get(id).unwrap().color(127,79),Some(0));
    for _ in 0..16{raster.tick(&mut maps,id,w,-60.5,2.5,true,true).unwrap();}
    assert!(ml_maps_valid(&maps));assert_eq!(maps.get(id).unwrap().color(127,79),Some(46));
    assert_eq!(maps.get(id).unwrap().color(6,75),Some(0));
    let before=maps.encode();assert!(!raster.tick(&mut maps,id,w,-60.5,2.5,false,true).unwrap().stepped);assert_eq!(raster.step(id),32);assert_eq!(maps.encode(),before);
    assert_eq!(ml_witnesses(&outer,&reg,ids,&permit).unwrap().0,native);assert_eq!(w.chunk_count(),9);
    println!("MGL_CORRIDOR_REFERENCE_OK resident=9 far_before=0 far_after=46 unknown_refused={unknown} nonresident={unloaded} inactive=1 native_exact=1");
}

// MLC separate native gate: no change to MGL geometry or authority.
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) const MLC_SEED:u64=815431;
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) const MLC_TABLE:IVec3=IVec3::new(-58,150,2);
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_positions()->Vec<crate::chunk::ChunkPos>{(-4..=4).map(|x|crate::chunk::ChunkPos::new(x,0)).collect()}
#[cfg(feature="qa-cartography-app-live-craft")]
fn mlc_spawn()->crate::math::Vec3{crate::math::Vec3::new(-62.5,150.,2.5)}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_player_in_room(p:crate::math::Vec3)->bool{
    p.x.is_finite()&&p.y.is_finite()&&p.z.is_finite()&&(-63.0..79.0).contains(&p.x)&&(149.9..155.0).contains(&p.y)&&(1.0..15.0).contains(&p.z)
}
#[cfg(feature="qa-cartography-app-live-craft")]
fn mlc_floor(x:i32)->BlockId{if (-32..0).contains(&x){crate::block::DEEPSLATE}else{crate::block::STONE}}
#[cfg(feature="qa-cartography-app-live-craft")]
fn mlc_block(x:i32,y:i32,z:i32)->BlockId{
    use crate::block::{AIR,STONE,CRAFTING_TABLE};
    if y==148{return STONE;}if y==149{return mlc_floor(x);}
    if (150..=153).contains(&y)&&(x==-64||x==79||z==0||z==15){return STONE;}
    if IVec3::new(x,y,z)==MLC_TABLE{return CRAFTING_TABLE;}AIR
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_resident_scope(w:&World)->bool{
    w.seed==MLC_SEED&&w.dimension==Dimension::Overworld&&w.chunk_count()==9
        &&mlc_positions().into_iter().all(|p|w.chunk(p).is_some())
        &&w.get_block(MLC_TABLE)==crate::block::CRAFTING_TABLE
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_world_scope(w:&World)->bool{
    if !mlc_resident_scope(w){return false;}
    for cp in mlc_positions(){
        let Some(c)=w.chunk(cp)else{return false;};if !c.edited{return false;}
        for y in 0..crate::chunk::WORLD_HEIGHT{for lz in 0..16{for lx in 0..16{
            if c.get(lx,y,lz)!=mlc_block(cp.x*16+lx,y,lz){return false;}
        }}}
    }true
}
#[cfg(feature="qa-cartography-app-live-craft")]
fn mlc_base_maps()->Result<MapStore,SaveError>{
    let mut maps=MapStore::default();let id=maps.create_empty_map_at(4,4,Dimension::Overworld).map_err(|_|invalid())?;
    if id.value()!=0{return Err(invalid());}Ok(maps)
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_expected_pixel(x:usize,z:usize)->u8{
    let wx=x as i32-64;let wz=z as i32-64;
    if !(-64..64).contains(&wx)||!(0..16).contains(&wz)||wx==MLC_TABLE.x{return 0;}
    // Independent resident geometry and source shade thresholds. First valid
    // row follows absent-height zero, perimeter top is153 vs floor149.
    if wx==-64{return 44+if wz==0{2}else{1};}
    if wz==0||wz==15{return 46;}
    let base=if mlc_floor(wx)==crate::block::DEEPSLATE{59}else{11};
    base*4+if wz==1{0}else{1}
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_maps_valid(maps:&MapStore)->bool{
    let Ok(mut check)=mlc_base_maps()else{return false;};let Some(id)=maps.id_from_value(0)else{return false;};
    if maps.len()!=1{return false;}let Some(state)=maps.get(id)else{return false;};
    let mut written=Vec::new();
    for z in 0..128{for x in 0..128{
        let value=state.color(x,z).unwrap_or(0);if value==0{continue;}
        if value!=mlc_expected_pixel(x,z){return false;}written.push((x,z,value));
    }}
    if check.update_pixel_batch(id,Dimension::Overworld,&written).ok()!=Some(written.len()){return false;}
    check.encode()==maps.encode()
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_stage(inv:&crate::item::Inventory,maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<u8,SaveError>{
    use crate::item::{ITEM_STONE,ITEM_PAPER,ITEM_COMPASS};
    if inv.slots[1]!=Some(ItemStack::new(registry,ITEM_STONE,1))||inv.slots.iter().skip(3).any(Option::is_some){return Err(invalid());}
    if maps.is_empty()&&inv.selected==0{
        if inv.slots[0]==Some(ItemStack::new(registry,ITEM_PAPER,8))&&inv.slots[2]==Some(ItemStack::new(registry,ITEM_COMPASS,1)){return Ok(0);}
        if inv.slots[0]==Some(ItemStack::new(registry,ids.empty,1))&&inv.slots[2].is_none(){return Ok(1);}
    }
    if inv.selected<=1&&inv.slots[2].is_none()&&mlc_maps_valid(maps){
        let id=maps.id_from_value(0).ok_or_else(invalid)?;
        if inv.slots[0]==Some(ids.filled_stack(id,NonZeroU8::new(1).unwrap(),maps,registry).map_err(|_|invalid())?){return Ok(2);}
    }
    Err(invalid())
}
#[cfg(feature="qa-cartography-app-live-craft")]
fn mlc_validate(g:&SaveGame,maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds)->Result<(),SaveError>{
    if total!=0||!mlc_world_scope(&g.world)||g.world.native_clock.is_none()
        ||!g.furnaces.is_empty()||!g.chests.is_empty()||!g.button_timers.is_empty()||!g.enchanting.is_empty()||!g.anvils.is_empty()
        ||!g.brewing.is_empty()||!g.village_mobs.is_empty()||g.wither.is_some()||!g.beacons.is_empty()||g.ecossistema.is_some()
        ||g.others.len()!=2{return Err(invalid());}
    let p=g.player.as_ref().ok_or_else(invalid)?;
    if !mlc_player_in_room(p.pos)||p.spawn!=mlc_spawn()||!p.yaw.is_finite()||!p.pitch.is_finite()
        ||p.survival.mode!=crate::survival::GameMode::Survival||p.survival.is_dead()
        ||p.survival.offhand().is_some()||p.survival.armor.iter().any(Option::is_some){return Err(invalid());}
    let mut live=p.survival.inventory.clone();
    if rows.len()>1{return Err(invalid());}
    if let Some(row)=rows.get(&Key::Inventory(0)){
        if row.drop.is_some()||live.slots[0].is_some(){return Err(invalid());}
        live.slots[0]=Some(row.stack);
    }else if !rows.is_empty(){return Err(invalid());}
    let stage=mlc_stage(&live,maps,registry,ids)?;
    if rows.len()!=usize::from(stage!=0){return Err(invalid());}
    let empty=TechState::default();
    for(d,dim)in g.others.iter().zip([Dimension::Infernal,Dimension::Final]){
        if d.dimension!=dim||d.world.dimension!=dim||d.world.seed!=dim.seed_for(MLC_SEED)||d.world.chunk_count()!=0
            ||!d.furnaces.is_empty()||!d.chests.is_empty()||!d.button_timers.is_empty()||!d.enchanting.is_empty()||!d.anvils.is_empty()
            ||!d.brewing.is_empty()||!d.village_mobs.is_empty()||d.wither.is_some()||!d.beacons.is_empty()||!d.world.drop_records().is_empty()
            ||!d.tech.machines.is_empty()||!d.tech.conduits.is_empty()||d.tech.digital!=empty.digital||d.tech.kinetic!=empty.kinetic{return Err(invalid());}
    }Ok(())
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_open(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,_permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<AppLoaded,SaveError>{
    if !bytes.starts_with(MAGIC)||decode_for(bytes,registry,ids,Scope::App).is_ok(){return Err(invalid());}
    let loaded=decode_for(bytes,registry,ids,Scope::GraphicsLiveCraft)?;
    if game_from_bytes(bytes).is_ok()||game_from_bytes(&stripped_projection(bytes)?).is_ok(){return Err(invalid());}
    Ok(AppLoaded{game:loaded.game,maps:loaded.maps,live_drops:loaded.live_drops})
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_project(world:&World,player:&PlayerSave,chests:&HashMap<IVec3,ChestState>,live:&[DroppedItem],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<AppProjection,SaveError>{
    if !mlc_world_scope(world)||!chests.is_empty()||!live.is_empty()||mlc_stage(&player.survival.inventory,maps,registry,ids).is_err(){return Err(invalid());}
    project_claims(world,player,chests,live,maps,registry,ids,Scope::GraphicsLiveCraft)
}
#[cfg(feature="qa-cartography-app-live-craft")]
impl AppProjection{
    pub(crate) fn encode_live(&self,native:&[u8],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
        let out=encode_for(native,maps,&self.rows,self.source_drops.len(),registry,ids,Scope::GraphicsLiveCraft)?;
        let loaded=decode_for(&out,registry,ids,Scope::GraphicsLiveCraft)?;
        if loaded.native!=native||!self.matches_live(loaded.game.player.as_ref().ok_or_else(invalid)?,&loaded.game.chests,&loaded.live_drops)||loaded.maps!=*maps{return Err(invalid());}Ok(out)
    }
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_witnesses(bytes:&[u8],registry:&ItemRegistry,ids:MapItemIds,_permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<(Vec<u8>,Vec<u8>),SaveError>{
    let loaded=decode_for(bytes,registry,ids,Scope::GraphicsLiveCraft)?;Ok((loaded.native,stripped_projection(bytes)?))
}
#[cfg(feature="qa-cartography-app-live-craft")]
pub(crate) fn mlc_author_fixture(registry:&ItemRegistry,ids:MapItemIds,permit:&crate::launch_root::map_runtime::RegistryPermit)->Result<(Vec<u8>,Vec<u8>,Vec<u8>,Vec<u8>),SaveError>{
    let mut w=World::new(MLC_SEED);
    for cp in mlc_positions(){
        let mut c=crate::chunk::Chunk::new(cp);
        for y in 148..=153{for z in 0..16{for x in 0..16{c.set(x,y,z,mlc_block(cp.x*16+x,y,z));}}}
        c.edited=true;w.insert_chunk(c);
    }
    let normal=ItemRegistry::new();let mut state=crate::survival::SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&normal,crate::item::ITEM_PAPER,8));
    state.inventory.slots[1]=Some(ItemStack::new(&normal,crate::item::ITEM_STONE,1));
    state.inventory.slots[2]=Some(ItemStack::new(&normal,crate::item::ITEM_COMPASS,1));
    let p=mlc_spawn();let player=PlayerSave::new(p,-std::f32::consts::FRAC_PI_2,-0.15,p,state);
    let plain=game_to_bytes(&w,Some(&player),&HashMap::new());
    w.native_clock=Some(crate::native_world_clock::Clock::from_parts(6000,0,0,true).map_err(|_|invalid())?);
    let native=game_to_bytes(&w,Some(&player),&HashMap::new());
    let g=game_from_bytes(&native)?;let maps=MapStore::default();
    let live=g.player.clone().ok_or_else(invalid)?;
    let projection=mlc_project(&g.world,&live,&HashMap::new(),&[],&maps,registry,ids)?;
    let outer=projection.encode_live(&native,&maps,registry,ids)?;
    let loaded=mlc_open(&outer,registry,ids,permit)?;
    if loaded.maps!=maps||loaded.game.player.as_ref()!=Some(&live){return Err(invalid());}
    let stripped=stripped_projection(&outer)?;Ok((plain,native,outer,stripped))
}

#[cfg(all(test,feature="qa-cartography-app-live-craft"))]
#[test]
fn mlc_native_corridor_independent_motion_and_unknown(){
    let (reg,ids,permit)=crate::launch_root::map_runtime::app_live_craft::author_registry().unwrap();
    let(_,native,outer,_)=mlc_author_fixture(&reg,ids,&permit).unwrap();
    let loaded=mlc_open(&outer,&reg,ids,&permit).unwrap();let w=&loaded.game.world;assert!(mlc_world_scope(w));
    let p=loaded.game.player.as_ref().unwrap();let mut player=crate::physics::Player::new(p.pos);player.yaw=p.yaw;player.pitch=p.pitch;
    let hit=crate::raycast::raycast(w,player.eye(),player.look_dir(),6.).expect("authored real ray");assert_eq!((hit.block,hit.id),(MLC_TABLE,crate::block::CRAFTING_TABLE));
    assert!(loaded.maps.is_empty());assert_eq!(mlc_stage(&loaded.game.player.as_ref().unwrap().survival.inventory,&loaded.maps,&reg,ids).unwrap(),0);let mut maps=mlc_base_maps().unwrap();let id=maps.id_from_value(0).unwrap();let mut raster=crate::cartography_raster_tick::RasterSteps::default();
    let mut unknown=0;let mut unloaded=0;
    for _ in 0..16{let report=raster.tick(&mut maps,id,w,-62.5,2.5,true,true).unwrap();unknown+=report.unresolved_columns;unloaded+=report.unloaded_pixels;}
    assert!(unknown>0&&unloaded>0);assert!(mlc_maps_valid(&maps));assert_eq!(maps.get(id).unwrap().color(127,79),Some(0));assert_eq!(maps.get(id).unwrap().colors().iter().filter(|&&v|v!=0).count(),2024);
    for _ in 0..16{raster.tick(&mut maps,id,w,-60.5,2.5,true,true).unwrap();}
    assert!(mlc_maps_valid(&maps));assert_eq!(maps.get(id).unwrap().color(127,79),Some(46));assert_eq!(maps.get(id).unwrap().colors().iter().filter(|&&v|v!=0).count(),2032);
    assert_eq!(maps.get(id).unwrap().color(6,75),Some(0));
    let before=maps.encode();assert!(!raster.tick(&mut maps,id,w,-60.5,2.5,false,true).unwrap().stepped);assert_eq!(raster.step(id),32);assert_eq!(maps.encode(),before);
    assert_eq!(mlc_witnesses(&outer,&reg,ids,&permit).unwrap().0,native);assert_eq!(w.chunk_count(),9);
    println!("MLC_CORRIDOR_REFERENCE_OK resident=9 far_before=0 far_after=46 unknown_refused={unknown} nonresident={unloaded} inactive=1 native_exact=1");
}


// MCZ uses the identical old MCQ2/MQO2 envelope. The native body is
// ALWAYS ordinary AIR at the one table cell; external immutable, actual
// native MCD B establishes the table carrier. No new disk tag/registry.
#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) const MCZ_TABLE_SHA:&str="dd1fcf3d1862682b9df8195c2b69e6698d220d81884ea693cdaade3818427c67";
#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) const MCZ_INITIAL_SHA:&str="2404e1cbc6f9a4ec25302f9eb472c5720f08e7e6c4e6ad34f23a057b78629b42";
#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) fn mcz_expected_maps(stage:u8)->Result<MapStore,SaveError>{
    use crate::cartography_core::{MapSpec,MapTracking};
    if stage>1{return Err(invalid());}
    let mut maps=MapStore::default();let id=maps.create_empty_map_at(5,5,Dimension::Overworld).map_err(|_|invalid())?;
    maps.update_color(id,Dimension::Overworld,63,64,4).map_err(|_|invalid())?;
    maps.update_color(id,Dimension::Overworld,64,64,46).map_err(|_|invalid())?;
    let source=maps.get(id).ok_or_else(invalid)?;
    if id.value()!=0||source.spec()!=(MapSpec{center_x:0,center_z:0,dimension:Dimension::Overworld,scale:0})||source.tracking()!=MapTracking::ORDINARY||source.locked(){return Err(invalid());}
    if stage==1{
        let result=maps.create_with_tracking(MapSpec{center_x:64,center_z:64,dimension:Dimension::Overworld,scale:1},MapTracking::ORDINARY).map_err(|_|invalid())?;
        if result.value()!=1||maps.get(result).is_none_or(|m|m.locked()||m.colors().iter().any(|&c|c!=0)){return Err(invalid());}
    }
    Ok(maps)
}
#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) fn mcz_expected_plain(stage:u8)->Result<Vec<u8>,SaveError>{
    if stage>1{return Err(invalid());}
    let baseline=crate::cartography_table_native::author("plain").map_err(|_|invalid())?;
    let mut g=game_from_bytes(&baseline)?;
    if !crate::cartography_table_native::world_shape(&g.world,false){return Err(invalid());}
    let reg=ItemRegistry::new();let player=g.player.as_mut().ok_or_else(invalid)?;
    if player.survival.inventory.slots[0].is_some()||player.survival.inventory.slots[1]!=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,1))
        ||player.survival.inventory.slots[2..].iter().any(Option::is_some){return Err(invalid());}
    player.survival.inventory.slots[2]=player.survival.inventory.slots[1];
    player.survival.inventory.slots[1]=(stage==0).then(||ItemStack::new(&reg,crate::item::ITEM_PAPER,1));
    Ok(game_to_bytes(&g.world,Some(player),&g.furnaces))
}
#[cfg(feature="qa-cartography-table-native-zoom")]
fn mcz_validate(native:&[u8],maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds)->Result<(),SaveError>{
    let stage=match maps.len(){1=>0,2=>1,_=>return Err(invalid())};
    if native!=mcz_expected_plain(stage)?.as_slice()||maps!=&mcz_expected_maps(stage)?||rows.len()!=1||total!=0{return Err(invalid());}
    let row=rows.get(&Key::Inventory(0)).ok_or_else(invalid)?;
    let id=maps.id_from_value(u32::from(stage)).ok_or_else(invalid)?;
    if row.drop.is_some()||row.stack!=ids.filled_stack(id,NonZeroU8::new(1).unwrap(),maps,registry).map_err(|_|invalid())?{return Err(invalid());}
    Ok(())
}
#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) struct ZoomLoaded{pub initial:crate::cartography_table_native::Initial,pub maps:MapStore,pub stage:u8,pub ids:MapItemIds}
#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) fn mcz_open(bytes:&[u8],witness:&[u8],permit:&crate::launch_root::cartography_table_native::Permit)->Result<ZoomLoaded,SaveError>{
    if sha256_hex(witness)!=MCZ_TABLE_SHA{return Err(invalid());}
    let placed=crate::cartography_table_native::durable_open(witness,permit).map_err(|_|invalid())?;
    if placed.stage!=1||!crate::cartography_table_native::world_shape(&placed.initial.world,true){return Err(invalid());}
    let(registry,ids)=ItemRegistry::mcz_private(permit).map_err(|_|invalid())?;
    let mut loaded=decode_for(bytes,&registry,ids,Scope::GraphicsNativeTableZoom)?;
    let stage=if loaded.maps.len()==1{0}else{1};
    if !loaded.live_drops.is_empty()||game_from_bytes(bytes).is_ok()||game_from_bytes(&stripped_projection(bytes)?).is_ok(){return Err(invalid());}
    let player=loaded.game.player.take().ok_or_else(invalid)?;
    let initial=crate::cartography_table_native::Initial{world:placed.initial.world,player,registry};
    Ok(ZoomLoaded{initial,maps:loaded.maps,stage,ids})
}
#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) fn mcz_author(witness:&[u8],permit:&crate::launch_root::cartography_table_native::Permit)->Result<Vec<u8>,SaveError>{
    if sha256_hex(witness)!=MCZ_TABLE_SHA{return Err(invalid());}
    let(reg,ids)=ItemRegistry::mcz_private(permit).map_err(|_|invalid())?;
    let maps=mcz_expected_maps(0)?;let native=mcz_expected_plain(0)?;
    let mut rows=Rows::new();let id=maps.id_from_value(0).ok_or_else(invalid)?;
    rows.insert(Key::Inventory(0),Row{stack:ids.filled_stack(id,NonZeroU8::new(1).unwrap(),&maps,&reg).map_err(|_|invalid())?,drop:None});
    let out=encode_for(&native,&maps,&rows,0,&reg,ids,Scope::GraphicsNativeTableZoom)?;
    if sha256_hex(&out)!=MCZ_INITIAL_SHA||mcz_open(&out,witness,permit)?.stage!=0{return Err(invalid());}Ok(out)
}
#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) fn mcz_project(world:&World,player:&PlayerSave,chests:&HashMap<IVec3,ChestState>,maps:&MapStore,reg:&ItemRegistry,ids:MapItemIds)->Result<AppProjection,SaveError>{
    project_claims(world,player,chests,&[],maps,reg,ids,Scope::GraphicsNativeTableZoom)
}
#[cfg(feature="qa-cartography-table-native-zoom")]
impl AppProjection{
    pub(crate) fn encode_zoom(&self,native:&[u8],maps:&MapStore,reg:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
        let out=encode_for(native,maps,&self.rows,0,reg,ids,Scope::GraphicsNativeTableZoom)?;
        let loaded=decode_for(&out,reg,ids,Scope::GraphicsNativeTableZoom)?;
        if loaded.maps!=*maps||!self.matches_live(loaded.game.player.as_ref().ok_or_else(invalid)?,&loaded.game.chests,&loaded.live_drops){return Err(invalid());}Ok(out)
    }
}

#[cfg(feature="qa-cartography-table-native-zoom")]
pub(crate) fn mcz_witnesses(bytes:&[u8],witness:&[u8],permit:&crate::launch_root::cartography_table_native::Permit)->Result<(Vec<u8>,Vec<u8>),SaveError>{
    let loaded=mcz_open(bytes,witness,permit)?;
    let(reg,ids)=ItemRegistry::mcz_private(permit).map_err(|_|invalid())?;
    let decoded=decode_for(bytes,&reg,ids,Scope::GraphicsNativeTableZoom)?;
    if decoded.maps!=loaded.maps{return Err(invalid());}Ok((decoded.native,stripped_projection(bytes)?))
}

#[cfg(all(test,feature="qa-cartography-table-native-zoom"))]
#[test]
fn mcz_independent_zoom_and_private_registry(){
    use crate::cartography_core::{CartographySlots,MapStack,MaterialStack,Material,Operation};
    let permit=crate::launch_root::cartography_table_native::test_permit();
    let ordinary=ItemRegistry::new();assert!(ordinary.get(ItemId(4206)).is_none()&&ordinary.get(ItemId(65000)).is_none()&&ordinary.get(ItemId(65001)).is_none());
    let(reg,ids)=ItemRegistry::mcz_private(&permit).unwrap();assert!(reg.get(ItemId(4206)).is_some()&&ids.filled==ItemId(65000)&&ids.empty==ItemId(65001)&&ids.glass_pane.is_none());
    let mut store=mcz_expected_maps(0).unwrap();let source=store.get(store.id_from_value(0).unwrap()).unwrap().clone();
    let one=NonZeroU8::new(1).unwrap();let mut slots=CartographySlots{input:Some(MapStack{id:store.id_from_value(0).unwrap(),count:one}),material:Some(MaterialStack{kind:Material::Paper,count:one})};
    let preview=slots.preview(&store).unwrap();assert_eq!(preview.operation,Operation::Zoom);
    let before=store.clone();let previous=slots;let mut occupied=Some(MapStack{id:store.id_from_value(0).unwrap(),count:one});
    assert!(slots.take(&mut store,preview,&mut occupied,one).is_err());assert_eq!(store,before);assert_eq!(slots,previous);
    let mut dst=None;slots.take(&mut store,preview,&mut dst,one).unwrap();assert_eq!(slots,CartographySlots::default());assert_eq!(store,mcz_expected_maps(1).unwrap());assert_eq!(store.get(store.id_from_value(0).unwrap()).unwrap(),&source);
    assert_eq!(dst.unwrap().id.value(),1);assert!(slots.take(&mut store,preview,&mut dst,one).is_err());
    for stage in 0..2{let bytes=mcz_expected_plain(stage).unwrap();let g=game_from_bytes(&bytes).unwrap();assert!(crate::cartography_table_native::world_shape(&g.world,false)&&no_private_native(&g,&bytes));assert_eq!(game_to_bytes(&g.world,g.player.as_ref(),&g.furnaces),bytes);}
    println!("MCZ_CORE_VECTOR_OK unchanged_source=1 new_map1=1 center=64,64 scale=1 blank_pixels=16384 occupied_atomic_refusal=1 replay_refused=1 ordinary_absent=3 private_ids=3");
}
#[cfg(all(test,feature="qa-cartography-table-native-zoom"))]
#[test]
#[ignore="requires actual native MCD B and MCZ actual A/B"]
fn mcz_actual_committed_reader(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_MCZ_WITNESSES").unwrap());let witness=fs::read(root.join("actual-b.mctd")).unwrap();
    assert_eq!(sha256_hex(&witness),MCZ_TABLE_SHA);
    let permit=crate::launch_root::cartography_table_native::test_permit();
    let(reg,ids)=ItemRegistry::mcz_private(&permit).unwrap();
    let mut bad=0;
    for(stage,name)in [(0,"actual-zoom-a.mcq2"),(1,"actual-zoom-b.mcq2")]{
        let path=root.join(name);let bytes=fs::read(&path).unwrap();
        let loaded=mcz_open(&bytes,&witness,&permit).unwrap();assert_eq!(loaded.stage,stage);
        assert_eq!(loaded.maps,mcz_expected_maps(stage).unwrap());
        assert!(crate::cartography_table_native::world_shape(&loaded.initial.world,true));
        let slots=&loaded.initial.player.survival.inventory.slots;
        let id=loaded.maps.id_from_value(u32::from(stage)).unwrap();assert_eq!(slots[0],Some(ids.filled_stack(id,NonZeroU8::new(1).unwrap(),&loaded.maps,&reg).unwrap()));
        assert_eq!(slots[1],(stage==0).then(||ItemStack::new(&reg,crate::item::ITEM_PAPER,1)));assert_eq!(slots[2],Some(ItemStack::new(&reg,crate::item::ITEM_STONE,1)));
        let(native,marked)=mcz_witnesses(&bytes,&witness,&permit).unwrap();assert_eq!(native,mcz_expected_plain(stage).unwrap());assert!(game_from_bytes(&bytes).is_err()&&game_from_bytes(&marked).is_err());
        assert!(decode_for(&bytes,&reg,ids,Scope::App).is_err()&&decode_for(&marked,&reg,ids,Scope::App).is_err());
        assert!(crate::cartography_table_native::open_exact(&bytes,&permit).is_err()&&crate::cartography_table_native::durable_open(&bytes,&permit).is_err());
        for i in [4,8,12,16,20,24,26,28,32,96,160,224,288,bytes.len()-5]{let mut x=bytes.clone();x[i]^=1;x.truncate(x.len()-4);x.extend(crc32(&x).to_le_bytes());assert!(mcz_open(&x,&witness,&permit).is_err());bad+=1;}
        assert_eq!(fs::read(path).unwrap(),bytes);
    }
    assert_eq!(fs::read(root.join("actual-b.mctd")).unwrap(),witness);
    println!("MCZ_ACTUAL_READER_OK a_b_exact=2 native_table=2 native_map_claims=2 old_full_marked_refused=4 ordinary_exact=2 crc_correct_refusals={bad} immutable_table=1");
}
