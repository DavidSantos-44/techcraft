//! MCQ1 experimental native envelope. TEST ONLY: no item registration,
//! runtime selector, migration, or production save path. Native DVXL has
//! empty claimed destinations, never a fake paper/item/map ID placeholder.
use super::*;
use crate::{cartography_core::MapStore,cartography_item_carrier::MapItemIds, drops::{DroppedItem,DROP_ARCHIVE_LIMIT,ground_state_valid},
    item::{ItemComponents,ItemRegistry,ItemStack,persistable_stack},updater::sha256_hex};
use std::{collections::BTreeMap,fs,io::Write,num::NonZeroU8,path::{Path,PathBuf}};

const MAGIC:&[u8;4]=b"MCQ1";
const SEED:u64=424201;
const MAX_FILE:usize=64*1024*1024;
const MAX_MAPS_BYTES:usize=9*1024*1024;
const MAX_ROWS:usize=1024;
const MARK:IVec3=IVec3::new(1,149,1);
const CHEST_AT:IVec3=IVec3::new(5,150,5);
const SCOPE_MARK:&[u8]=b"TECHCRAFT MCQ1 DISPOSABLE TEST ONLY\n";
pub(crate) const APP_SEED:u64=434302;
pub(crate) const APP_SLUG:&str="qa-map-persist";
pub(crate) const APP_ROOT_MARK:&[u8]=b"TECHCRAFT MCQ1 APP DISPOSABLE ROOT 1\n";
pub(crate) const APP_WORLD_MARK:&[u8]=b"TECHCRAFT MCQ1 APP DISPOSABLE ROOM 1\nseed=434302\n";
pub(crate) const APP_CHEST:IVec3=IVec3::new(6,150,5);
pub(crate) const APP_MARK:[(IVec3,crate::block::BlockId);3]=[
    (IVec3::new(1,149,1),crate::block::STONE),
    (IVec3::new(2,149,1),crate::block::SAND),
    (IVec3::new(3,149,1),crate::block::DEEPSLATE)];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Scope{Technical,App}
impl Scope{
    fn seed(self)->u64{match self{Self::Technical=>SEED,Self::App=>APP_SEED}}
    fn world(self,w:&World)->bool{match self{Self::Technical=>scope(w),Self::App=>app_world_scope(w)}}
}
pub(crate) fn app_world_scope(w:&World)->bool{
    w.seed==APP_SEED&&w.dimension==Dimension::Overworld&&APP_MARK.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}

fn invalid()->SaveError{SaveError::CorruptChunk}
fn scope(world:&World)->bool{
    world.seed==SEED&&world.dimension==Dimension::Overworld&&world.is_resident(MARK)&&world.get_block(MARK)==crate::block::GOLD_BLOCK
}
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
// legacy filled claims retain their exact tag-4 encoding.
fn claim_payload(s:ItemStack,store:&MapStore,registry:&ItemRegistry,ids:MapItemIds,scope:Scope)->Result<[u8;4],SaveError>{
    if scope==Scope::App&&s.item==ids.empty{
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
        if s.components.is_empty()&&!(scope==Scope::App&&s.item==ids.empty){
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
    let mut claims=Vec::new();
    collect_survival_component_claims(&p.survival,&mut claims,|s|reserved(s.item)||!s.components.is_empty());
    let slots=VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)};
    dimension_component_claims(&g.world,&slots,Some(&g.tech),None,&mut claims,|s|reserved(s.item)||!s.components.is_empty(),true);
    if !claims.is_empty()||(65000u16..=65002).any(|id|tech_references_item(&g.tech,ItemId(id))||!no_reserved_extra_claims(&g.world,id,1..=0)){return false;}
    // This carrier explicitly certifies only the active overworld. Native
    // other dimensions created by this snapshot contain no map claims.
    for d in &g.others{
        let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        dimension_component_claims(&d.world,&slots,Some(&d.tech),None,&mut claims,|s|reserved(s.item)||!s.components.is_empty(),true);
        if !claims.is_empty()||(65000u16..=65002).any(|id|tech_references_item(&d.tech,ItemId(id))||!no_reserved_extra_claims(&d.world,id,1..=0)){return false;}
    }true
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
#[cfg(test)]
fn row_bytes(rows:&Rows,maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<(Vec<u8>,Vec<u8>),SaveError>{
    row_bytes_for(rows,maps,registry,ids,Scope::Technical)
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
const HEAD:usize=4+5*4+2+2+4*64;
fn frame(native:&[u8],store:&[u8],keys:&[u8],raw:&[u8],n:usize,nrows:usize,total:usize)->Result<Vec<u8>,SaveError>{
    if native.len()>MAX_FILE||store.len()>MAX_MAPS_BYTES||n>MAX_ROWS||nrows>MAX_ROWS||total>DROP_ARCHIVE_LIMIT{return Err(invalid());}
    let mut b=Vec::new();b.extend(MAGIC);
    for v in [native.len(),store.len(),keys.len(),raw.len(),total]{b.extend(u32::try_from(v).map_err(|_|invalid())?.to_le_bytes());}
    b.extend((n as u16).to_le_bytes());b.extend((nrows as u16).to_le_bytes());
    for v in [native,store,keys,raw]{b.extend(sha256_hex(v).as_bytes());}
    for v in [native,store,keys,raw]{b.extend(v);}
    let sum=crc32(&b);b.extend(sum.to_le_bytes());if b.len()>MAX_FILE{return Err(invalid());}Ok(b)
}
fn encode(native:&[u8],maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
    encode_for(native,maps,rows,total,registry,ids,Scope::Technical)
}
fn encode_for(native:&[u8],maps:&MapStore,rows:&Rows,total:usize,registry:&ItemRegistry,ids:MapItemIds,scope:Scope)->Result<Vec<u8>,SaveError>{
    validate_for(native,maps,rows,total,registry,ids,scope)?;
    let m=maps.encode();let(keys,raw)=row_bytes_for(rows,maps,registry,ids,scope)?;
    frame(native,&m,&keys,&raw,rows.len(),rows.len(),total)
}
fn decode(b:&[u8],registry:&ItemRegistry,ids:MapItemIds)->Result<Loaded,SaveError>{decode_for(b,registry,ids,Scope::Technical)}
fn decode_for(b:&[u8],registry:&ItemRegistry,ids:MapItemIds,scope:Scope)->Result<Loaded,SaveError>{
    if b.len()<HEAD+4||b.len()>MAX_FILE{return Err(invalid());}
    let(body,tail)=b.split_at(b.len()-4);if crc32(body).to_le_bytes()!=tail{return Err(SaveError::ChecksumMismatch);}
    let mut r=Reader{data:body,at:0};if r.take(4)?!=MAGIC{return Err(SaveError::BadMagic);}
    let native_len=r.u32()?as usize;let map_len=r.u32()?as usize;let key_len=r.u32()?as usize;let raw_len=r.u32()?as usize;let total=r.u32()?as usize;
    let n=r.u16()?as usize;let nrows=r.u16()?as usize;
    if n>MAX_ROWS||nrows!=n||map_len>MAX_MAPS_BYTES||total>DROP_ARCHIVE_LIMIT||key_len>MAX_ROWS*15||raw_len>MAX_ROWS*52{return Err(invalid());}
    let mut hashes=Vec::new();for _ in 0..4{hashes.push(r.take(64)?);}
    let native=r.take(native_len)?;let store=r.take(map_len)?;let keys=r.take(key_len)?;let raw=r.take(raw_len)?;
    if r.at!=body.len()||[native,store,keys,raw].into_iter().zip(hashes).any(|(v,h)|sha256_hex(v).as_bytes()!=h){return Err(invalid());}
    let maps=MapStore::decode(store).map_err(|_|invalid())?;if maps.encode()!=store{return Err(invalid());}
    let mut k=Reader{data:keys,at:0};let mut claimed=Vec::new();
    for _ in 0..n{let key=Key::read(&mut k)?;if claimed.last().is_some_and(|old|*old>=key){return Err(invalid());}claimed.push(key);}
    if k.at!=keys.len(){return Err(invalid());}
    let mut r=Reader{data:raw,at:0};let mut rows=Rows::new();
    for key in claimed{
        if Key::read(&mut r)?!=key{return Err(invalid());}
        let payload:[u8;4]=r.take(4)?.try_into().map_err(|_|invalid())?;
        let count=NonZeroU8::new(r.u8()?).ok_or_else(invalid)?;
        let stack=if payload==[0;4]&&scope==Scope::App{
            ItemStack::new(registry,ids.empty,count.get())
        }else{
            if payload[0]!=4{return Err(invalid());}
            let id=maps.id_from_value(u32::from_le_bytes([payload[1],payload[2],payload[3],0])).ok_or_else(invalid)?;
            ids.filled_stack(id,count,&maps,registry).map_err(|_|invalid())?
        };
        if claim_payload(stack,&maps,registry,ids,scope)?!=payload||stack.count!=count.get(){return Err(invalid());}
        let drop=if matches!(key,Key::Drop{..}){let(pos,vel,age,pickup_delay)=read_ground_state(&mut r)?;Some(DroppedItem{stack,pos,vel,age,pickup_delay})}else{None};
        if rows.insert(key,Row{stack,drop}).is_some(){return Err(invalid());}
    }
    if r.at!=raw.len(){return Err(invalid());}
    let(game,live_drops)=validate_for(native,&maps,&rows,total,registry,ids,scope)?;
    if encode_for(native,&maps,&rows,total,registry,ids,scope)?.as_slice()!=b{return Err(invalid());}
    Ok(Loaded{native:native.to_vec(),game,maps,live_drops,rows,total_drops:total})
}

/// Simulates the App-owned live drop snapshot without ever inserting a typed
/// claim into the native archive. Original world archive must be empty.
/// Guard removes the temporary ordinary archive even if encoding fails.
struct DropProjection<'a>(&'a mut World);
impl Drop for DropProjection<'_>{fn drop(&mut self){self.0.take_drop_records();}}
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
        encode_for(native,maps,&self.rows,self.source_drops.len(),registry,ids,Scope::App)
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
        if d.stack.components.is_empty()&&!(scope==Scope::App&&d.stack.item==ids.empty){if !safe_ordinary(d.stack,&normal){return Err(invalid());}ordinary.push(d);}
        else{claim_payload(d.stack,maps,registry,ids,scope)?;rows.insert(Key::Drop{dim:world.dimension.id(),row:i as u16},Row{stack:d.stack,drop:Some(d)});}
    }
    if rows.len()>MAX_ROWS{return Err(invalid());}
    Ok(AppProjection{player:p,chests:projected_chests,ordinary_drops:ordinary,rows,source_player:player.clone(),source_chests:chests.clone(),source_drops:live.to_vec()})
}
fn snapshot(world:&mut World,player:&PlayerSave,chests:&HashMap<IVec3,ChestState>,live:&[DroppedItem],maps:&MapStore,registry:&ItemRegistry,ids:MapItemIds)->Result<Vec<u8>,SaveError>{
    if !scope(world)||!world.drop_records().is_empty(){return Err(invalid());}
    let projection=project_claims(world,player,chests,live,maps,registry,ids,Scope::Technical)?;
    world.set_drop_records(&projection.ordinary_drops,&ItemRegistry::new()).map_err(|_|invalid())?;
    let guard=DropProjection(world);
    let(furnaces,button_timers,enchanting,anvils)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&furnaces,chests:&projection.chests,button_timers:&button_timers,enchanting:&enchanting,anvils:&anvils,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let native=game_to_bytes_extras(guard.0,Some(&projection.player),&extras);
    encode(&native,maps,&projection.rows,live.len(),registry,ids)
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
        ||file.canonicalize().ok()?.as_path()!=file||!marker(&root.join("qa-map-persist-root.txt"),APP_ROOT_MARK)
        ||!marker(&room.join("qa-map-persist-world.txt"),APP_WORLD_MARK){return None;}
    let entries=fs::read_dir(&worlds).ok()?.collect::<Result<Vec<_>,_>>().ok()?;
    (entries.len()==1&&entries[0].path()==room).then_some(file)
}
/// Test-created root only, never a normal game directory.
struct Session{root:PathBuf,path:PathBuf,old_hash:String,scope:Scope}
impl Session{
    fn path(root:&Path,scope:Scope)->Option<PathBuf>{
        if scope==Scope::App{return app_room_path(root);}
        let file=root.join("mundo.dvxl");
        if !root.is_absolute()||!real(root,true)||root.canonicalize().ok()?.as_path()!=root||!real(&file,false)
            ||file.canonicalize().ok()?.as_path()!=file||!marker(&root.join("mcq1-test-root.txt"),SCOPE_MARK){return None;}
        Some(file)
    }
    fn read(path:&Path)->Result<Vec<u8>,SaveError>{
        if !real(path,false)||fs::metadata(path)?.len()>MAX_FILE as u64{return Err(invalid());}
        let b=fs::read(path)?;if b.len()>MAX_FILE{return Err(invalid());}Ok(b)
    }
    fn authorize(root:&Path)->Result<Self,SaveError>{Self::authorize_for(root,Scope::Technical)}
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
        if game_from_bytes(bytes).is_ok(){return Err(invalid());}
        let temp=self.path.with_extension("mcq1-tmp");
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

fn fixture_world()->World{
    let mut w=World::new(SEED);
    w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
    w.set_block_quiet(MARK,crate::block::GOLD_BLOCK);
    w.set_block_quiet(CHEST_AT,crate::block::CHEST);w
}
fn fixture_player()->PlayerSave{
    let reg=ItemRegistry::new();let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,7));
    let pos=Vec3::new(2.5,150.,2.5);PlayerSave::new(pos,0.,0.,pos,state)
}
fn fixture_drop(stack:ItemStack,row:usize)->DroppedItem{
    DroppedItem{stack,pos:Vec3::new(3.5+row as f32,150.,4.5),vel:Vec3::new(-0.0,1.25,-0.5),age:0.5+row as f32,pickup_delay:0.25}
}
#[test]
fn cartography_native_mcq1_real_projection_bijection_and_atomic_file(){
    let(mut world,mut player)=(fixture_world(),fixture_player());
    let(reg,ids)=ItemRegistry::cartography_test_registry();let normal=ItemRegistry::new();
    assert!((65000..=65002).all(|x|normal.get(ItemId(x)).is_none()));
    let mut maps=MapStore::default();
    let a=maps.create_empty_map_at(-65,64,Dimension::Overworld).unwrap();
    let b=maps.create_empty_map_at(64,-65,Dimension::Infernal).unwrap();
    let unused=maps.create_empty_map_at(0,0,Dimension::Final).unwrap();
    maps.update_color(a,Dimension::Overworld,9,11,47).unwrap();
    maps.update_color(b,Dimension::Infernal,31,19,113).unwrap();
    let stack=|id,n|ids.filled_stack(id,NonZeroU8::new(n).unwrap(),&maps,&reg).unwrap();
    let map_a=stack(a,3);let map_b=stack(b,2);let copy_a=stack(a,1);
    // Actual player inventory, actual offhand, two distinct chest identities,
    // ordinary+typed ground records interleaved in original live order.
    player.survival.inventory.slots[2]=Some(map_a);
    *player.survival.offhand_slot_mut()=Some(map_b);
    let mut chest=ChestState::new();chest.slots[1]=Some(copy_a);chest.slots[5]=Some(map_b);
    chest.slots[0]=Some(ItemStack::new(&normal,crate::item::ITEM_STONE,4));
    let chests=HashMap::from([(CHEST_AT,chest)]);
    let live=[fixture_drop(ItemStack::new(&normal,crate::item::ITEM_STONE,2),0),fixture_drop(copy_a,1),
        fixture_drop(ItemStack::new(&normal,crate::item::ITEM_STONE,1),2),fixture_drop(map_b,3)];
    let oldplayer=player.clone();let oldchests=chests.clone();let oldmaps=maps.encode();
    let bytes=snapshot(&mut world,&player,&chests,&live,&maps,&reg,ids).unwrap();
    assert!(world.drop_records().is_empty());assert_eq!(player,oldplayer);assert_eq!(chests,oldchests);assert_eq!(maps.encode(),oldmaps);
    assert!(game_from_bytes(&bytes).is_err());
    let mut decoded=decode(&bytes,&reg,ids).unwrap();
    assert_eq!(decoded.rows.len(),6);assert_eq!(decoded.total_drops,4);assert_eq!(decoded.maps,maps);
    assert_eq!(decoded.game.player.as_ref().unwrap().survival.inventory.slots,player.survival.inventory.slots);
    assert_eq!(decoded.game.player.as_ref().unwrap().survival.offhand(),player.survival.offhand());
    assert_eq!(decoded.game.chests,chests);assert_eq!(decoded.live_drops,live);assert_eq!(decoded.live_drops[1].vel.x.to_bits(),(-0.0f32).to_bits());
    assert!(decoded.maps.get(unused).is_some());assert!(decoded.game.world.drop_records().is_empty());
    let ordinary=game_from_bytes(&decoded.native).unwrap();
    assert_eq!(ordinary.player.as_ref().unwrap().survival.inventory.slots[0],player.survival.inventory.slots[0]);
    assert_eq!(ordinary.player.as_ref().unwrap().survival.inventory.slots[2],None);assert_eq!(ordinary.player.as_ref().unwrap().survival.offhand(),None);
    assert_eq!(ordinary.chests[&CHEST_AT].slots[1],None);assert_eq!(ordinary.chests[&CHEST_AT].slots[5],None);
    assert_eq!(ordinary.chests[&CHEST_AT].slots[0],chests[&CHEST_AT].slots[0]);assert_eq!(ordinary.world.drop_records(),&[live[0],live[2]]);
    // Exact DVXL projection independently produced by ordinary APIs.
    let mut baseline=fixture_world();baseline.set_drop_records(&[live[0],live[2]],&normal).unwrap();
    let mut basechest=ChestState::new();basechest.slots[0]=chests[&CHEST_AT].slots[0];
    let basechests=HashMap::from([(CHEST_AT,basechest)]);
    let(furnaces,button_timers,enchanting,anvils)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let e=SaveExtras{furnaces:&furnaces,chests:&basechests,button_timers:&button_timers,enchanting:&enchanting,anvils:&anvils,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let baseline_native=game_to_bytes_extras(&baseline,Some(&fixture_player()),&e);
    assert_eq!(decoded.native,baseline_native);
    assert_eq!(snapshot(&mut decoded.game.world,decoded.game.player.as_ref().unwrap(),&decoded.game.chests,&decoded.live_drops,&decoded.maps,&reg,ids).unwrap(),bytes);
    // Ordinary save refuses the live typed claims rather than reducing a map
    // to a bare item; unsupported armor and a raw fixture ID refuse before write.
    assert!(game_to_bytes(&world,Some(&player),&Default::default()).is_empty());
    let mut badplayer=player.clone();badplayer.survival.armor[0]=Some(map_a);
    assert!(snapshot(&mut world,&badplayer,&chests,&live,&maps,&reg,ids).is_err());
    badplayer=player.clone();badplayer.survival.inventory.slots[4]=Some(ItemStack::new(&reg,ids.empty,1));
    assert!(snapshot(&mut world,&badplayer,&chests,&live,&maps,&reg,ids).is_err());
    let mut badlive=live;badlive[1].vel.x=f32::NAN;
    assert!(snapshot(&mut world,&player,&chests,&badlive,&maps,&reg,ids).is_err());assert!(world.drop_records().is_empty());
    let wrong_maps=MapStore::default();assert!(snapshot(&mut world,&player,&chests,&live,&wrong_maps,&reg,ids).is_err());
    // Semantic corruption tests recalculate both SHA sections and outer CRC;
    // only true claims/row/location/store checks can reject them.
    let(keys,raw)=row_bytes(&decoded.rows,&maps,&reg,ids).unwrap();let store=maps.encode();
    let n=decoded.rows.len();let make=|k:&[u8],r:&[u8],nkeys,nrows,total|frame(&decoded.native,&store,k,r,nkeys,nrows,total).unwrap();
    let mut cases=Vec::new();
    cases.push(make(&keys,&raw,n,n-1,4)); // missing typed row count
    cases.push(make(&keys,&raw[..raw.len()-1],n,n,4)); // row body truncated
    let mut wrong=raw.clone();wrong[3]=3;cases.push(make(&keys,&wrong,n,n,4)); // map component tag
    let mut wrong=raw.clone();wrong[4]=255;cases.push(make(&keys,&wrong,n,n,4)); // unknown map ID
    let mut wrong=raw.clone();wrong[7]=0;cases.push(make(&keys,&wrong,n,n,4)); // count zero
    let mut wrong=raw.clone();wrong[7]=65;cases.push(make(&keys,&wrong,n,n,4)); // count beyond stack
    let mut wrong=keys.clone();wrong[1]=0;cases.push(make(&wrong,&raw,n,n,4)); // manifest key differs row
    let mut wrong=keys.clone();wrong.extend_from_slice(&keys[..3]);cases.push(make(&wrong,&raw,n+1,n+1,4)); // duplicate/out-of-order
    cases.push(make(&keys,&raw,n,n,3)); // drop original index OOB
    let mut wrong=store.clone();wrong[31]^=1;cases.push(frame(&decoded.native,&wrong,&keys,&raw,n,n,4).unwrap()); // MPC2 inner CRC
    let mut wrong=bytes.clone();wrong[28]^=1;let end=wrong.len()-4;let crc=crc32(&wrong[..end]);wrong[end..].copy_from_slice(&crc.to_le_bytes());cases.push(wrong); // SHA altered
    let mut wrong=bytes.clone();wrong.push(0);cases.push(wrong); // outer CRC/length
    let mut invalid_rows=decoded.rows.clone();let v=invalid_rows.remove(&Key::Inventory(2)).unwrap();invalid_rows.insert(Key::Inventory(0),v);
    let(k,r)=row_bytes(&invalid_rows,&maps,&reg,ids).unwrap();cases.push(make(&k,&r,n,n,4)); // occupied inventory destination
    let mut invalid_rows=decoded.rows.clone();let old=Key::Chest{dim:0,pos:[5,150,5],slot:1};let v=invalid_rows.remove(&old).unwrap();
    invalid_rows.insert(Key::Chest{dim:1,pos:[5,150,5],slot:1},v);
    let(k,r)=row_bytes(&invalid_rows,&maps,&reg,ids).unwrap();cases.push(make(&k,&r,n,n,4)); // other dimension
    let mut invalid_rows=decoded.rows.clone();let v=invalid_rows.remove(&old).unwrap();invalid_rows.insert(Key::Chest{dim:0,pos:[6,150,5],slot:1},v);
    let(k,r)=row_bytes(&invalid_rows,&maps,&reg,ids).unwrap();cases.push(make(&k,&r,n,n,4)); // absent chest
    let mut invalid_rows=decoded.rows.clone();invalid_rows.remove(&old);
    let(_,r)=row_bytes(&invalid_rows,&maps,&reg,ids).unwrap();cases.push(make(&keys,&r,n,n,4)); // missing keyed row
    let mut invalid_rows=decoded.rows.clone();invalid_rows.get_mut(&Key::Drop{dim:0,row:1}).unwrap().drop.as_mut().unwrap().age=f32::NAN;
    let(k,r)=row_bytes(&invalid_rows,&maps,&reg,ids).unwrap();cases.push(make(&k,&r,n,n,4)); // malformed physical state
    let mut forged=fixture_player();forged.survival.inventory.slots[4]=Some(ItemStack::new(&reg,ids.filled,1));
    let forged_native=game_to_bytes_extras(&baseline,Some(&forged),&e);
    // The ordinary writer may not validate every historical inventory ID.
    // Regardless, it cannot become a private map placeholder inside MCQ1.
    cases.push(frame(&forged_native,&store,&keys,&raw,n,n,4).unwrap());
    let mut wrong_world=fixture_world();wrong_world.set_block_quiet(MARK,crate::block::STONE);
    wrong_world.set_drop_records(&[live[0],live[2]],&normal).unwrap();
    let wrong_native=game_to_bytes_extras(&wrong_world,Some(&fixture_player()),&e);
    cases.push(frame(&wrong_native,&store,&keys,&raw,n,n,4).unwrap());
    for(i,c)in cases.iter().enumerate(){assert!(decode(c,&reg,ids).is_err(),"corruption {i} accepted");}
    // Exact scope fixture + old-hash compare and create_new temporary file;
    // no user save or arbitrary filesystem destination is involved.
    let root=std::env::temp_dir().join(format!("tc-mcq1-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _guard=Clean(root.clone());
    let path=root.join("mundo.dvxl");fs::write(&path,&baseline_native).unwrap();
    assert!(Session::authorize(&root).is_err());fs::write(root.join("mcq1-test-root.txt"),SCOPE_MARK).unwrap();
    let stale=Session::authorize(&root).unwrap();let session=Session::authorize(&root).unwrap();
    let temp=path.with_extension("mcq1-tmp");fs::write(&temp,b"already occupied").unwrap();
    assert!(session.persist(&bytes,&reg,ids).is_err());assert_eq!(fs::read(&path).unwrap(),baseline_native);assert_eq!(fs::read(&temp).unwrap(),b"already occupied");fs::remove_file(temp).unwrap();
    assert!(session.persist(&cases[0],&reg,ids).is_err());assert_eq!(fs::read(&path).unwrap(),baseline_native);
    session.persist(&bytes,&reg,ids).unwrap();assert_eq!(fs::read(&path).unwrap(),bytes);assert!(load_game(&path).is_err());
    assert!(stale.persist(&bytes,&reg,ids).is_err());assert_eq!(fs::read(&path).unwrap(),bytes);
    let again=Session::authorize(&root).unwrap();again.persist(&bytes,&reg,ids).unwrap();assert_eq!(fs::read(&path).unwrap(),bytes);
    if let Some(out)=std::env::var_os("TECHCRAFT_QA_MCQ1_OUT"){
        let out=PathBuf::from(out);assert!(out.is_absolute()&&!out.exists());let mut f=fs::OpenOptions::new().create_new(true).write(true).open(out).unwrap();f.write_all(&bytes).unwrap();
    }
    println!("CARTOGRAPHY_MCQ1_NATIVE_OK rows=6 inventory=1 offhand=1 chest=2 drops=2 ordinary_drops=2 order=1 maps=3 unused_map=1 native_sha={} native_bytes={} envelope_bytes={} malformed={} source_unchanged=1 no_placeholder=1 stale_refused=1 native_refused=1 twice_reopened=1",sha256_hex(&baseline_native),baseline_native.len(),bytes.len(),cases.len());
}

#[test]
fn cartography_native_mcq1_blank_claim_canonical_corruption(){
    let(reg,ids)=ItemRegistry::cartography_test_registry();
    let mut w=World::new(APP_SEED);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
    for &(at,block) in &APP_MARK{w.set_block_quiet(at,block);}
    let p=fixture_player();let native=game_to_bytes(&w,Some(&p),&HashMap::new());
    let maps=MapStore::default();let mut rows=Rows::new();
    let blank=ItemStack::new(&reg,ids.empty,64);
    rows.insert(Key::Inventory(1),Row{stack:blank,drop:None});
    let(k,r)=row_bytes_for(&rows,&maps,&reg,ids,Scope::App).unwrap();
    assert_eq!(r,[0,1,0,0,0,0,0,64]); // key then tag0 and count
    assert!(row_bytes_for(&rows,&maps,&reg,ids,Scope::Technical).is_err());
    let b=encode_for(&native,&maps,&rows,0,&reg,ids,Scope::App).unwrap();
    let restored=decode_for(&b,&reg,ids,Scope::App).unwrap();assert_eq!(restored.game.player.unwrap().survival.inventory.slots[1],Some(blank));
    assert!(restored.maps.is_empty());assert!(decode(&b,&reg,ids).is_err());assert!(game_from_bytes(&b).is_err());
    let mut count=0;for (index,value)in [(3,1),(3,4),(4,1),(5,1),(6,1),(7,0),(7,65)]{
        let mut bad=r.clone();bad[index]=value;let framed=frame(&native,&maps.encode(),&k,&bad,1,1,0).unwrap();
        assert!(decode_for(&framed,&reg,ids,Scope::App).is_err());count+=1;
    }
    let mut forged=rows.clone();let claim=forged.remove(&Key::Inventory(1)).unwrap();forged.insert(Key::Inventory(0),claim);
    let(k2,r2)=row_bytes_for(&forged,&maps,&reg,ids,Scope::App).unwrap();
    assert!(decode_for(&frame(&native,&maps.encode(),&k2,&r2,1,1,0).unwrap(),&reg,ids,Scope::App).is_err());count+=1;
    println!("CARTOGRAPHY_MCQ1_BLANK_CANONICAL_OK explicit_tag0=1 no_mapid=1 technical_refused=1 ordinary_refused=1 malformed={count}");
}
