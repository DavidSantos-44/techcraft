//! Test-only signed headless room, no global save version or block registration.
//! Raw IDs are legal only within the checked private CSQ1 reader.
use std::{cell::Cell,path::Path};
use crate::{block::BlockId,chiseled_bookshelf::Shelf,dimension::Dimension,
    enchant::EnchantSet,item::{ItemId,ItemName,ItemRegistry,ItemStack,ITEM_BOOK,ITEM_ENCHANTED_BOOK},
    math::IVec3,save::SaveGame,survival::GameMode,world::World};
pub const SEED:u64=380021;
pub const POS:IVec3=IVec3::new(8,150,8);
pub const FIRST:u16=3800;
pub const LAST:u16=4055;
const ROOT_MARKER:&[u8]=b"TECHCRAFT CSQ1 TEST ROOT\n";
const WORLD_MARKER:&[u8]=b"TECHCRAFT CSQ1 TEST ROOM\n";
thread_local!{static READ:Cell<bool>=const{Cell::new(false)};}
pub fn private_read()->bool{READ.with(Cell::get)}
fn with_read<T>(f:impl FnOnce()->T)->T{
    struct Guard;impl Drop for Guard{fn drop(&mut self){READ.with(|v|v.set(false));}}
    assert!(!private_read());READ.with(|v|v.set(true));let _guard=Guard;f()
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct State{pub facing:u8,pub shelf:Shelf}
impl State{
    pub fn id(&self)->BlockId{
        BlockId(FIRST+u16::from(self.facing)*64+self.shelf.slots().iter().enumerate().fold(0,|m,(i,s)|m|((s.is_some() as u16)<<i)))
    }
    pub fn analog_at(&self,world:&World,p:IVec3)->Option<u8>{
        (p==POS&&world.dimension==Dimension::Overworld&&world.seed==SEED&&world.get_block(p)==self.id())
            .then_some(self.shelf.comparator_after_interaction().unwrap_or(0))
    }
    pub fn valid_cell(&self,world:&World)->bool{self.facing<4&&self.analog_at(world,POS).is_some()}
    pub fn valid(&self,world:&World)->bool{self.valid_cell(world)&&raw_count(world)==1}
}
fn raw_count(w:&World)->usize{
    w.chunks().flat_map(|c|c.blocks()).filter(|id|(FIRST..=LAST).contains(&id.0)).count()
}
pub fn matches(root:&Path,path:&Path)->bool{
    let Ok(root)=root.canonicalize()else{return false;};
    let want=root.join("mundos/qa-estante/mundo.dvxl");
    let Some(dir)=path.parent()else{return false;};
    if path.file_name()!=want.file_name()||dir.canonicalize().ok().as_deref()!=want.parent(){return false;}
    if path.exists()&&path.canonicalize().ok().as_deref()!=Some(want.as_path()){return false;}
    std::fs::read(root.join("qa-estante-root.txt")).ok().as_deref()==Some(ROOT_MARKER)
    &&std::fs::read(dir.join("qa-estante-world.txt")).ok().as_deref()==Some(WORLD_MARKER)
}
#[cfg(test)]
pub fn sign(root:&Path)->std::path::PathBuf{
    let dir=root.join("mundos/qa-estante");std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(root.join("qa-estante-root.txt"),ROOT_MARKER).unwrap();
    std::fs::write(dir.join("qa-estante-world.txt"),WORLD_MARKER).unwrap();
    dir.join("mundo.dvxl")
}
fn book(s:ItemStack)->bool{
    matches!(s.item,ITEM_BOOK|ITEM_ENCHANTED_BOOK)&&s.count==1&&s.durability.is_none()
        &&s.trim.is_none()&&s.shulker_box.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()
        &&(s.item!=ITEM_BOOK||s.enchants.is_empty())
        &&{
            #[cfg(feature="qa-item-components-live")] {s.components.is_empty()}
            #[cfg(not(feature="qa-item-components-live"))] {true}
        }
}
fn take<'a>(b:&mut &'a[u8],n:usize)->Option<&'a[u8]>{let (a,r)=b.split_at_checked(n)?;*b=r;Some(a)}
fn byte(b:&mut &[u8])->Option<u8>{Some(take(b,1)?[0])}
fn encode(inner:&[u8],state:&State,items:&ItemRegistry)->Option<Vec<u8>>{
    if state.facing>=4||Shelf::checked(*state.shelf.slots(),state.shelf.last_slot().map(|i|i as u8),items).is_none(){return None;}
    let mut out=b"CSQ1".to_vec();out.extend_from_slice(&(u32::try_from(inner.len()).ok()?).to_le_bytes());out.extend_from_slice(inner);
    // Position is explicit even though scope admits one known cell.
    for coord in [POS.x,POS.y,POS.z]{out.extend_from_slice(&coord.to_le_bytes());}
    out.extend_from_slice(&state.id().0.to_le_bytes());out.push(state.shelf.last_slot().map_or(255,|i|i as u8));
    for &slot in state.shelf.slots(){
        let Some(s)=slot else{out.push(0);continue;};
        if !book(s){return None;}out.push(1);out.extend_from_slice(&s.item.0.to_le_bytes());out.extend_from_slice(&s.enchants.pack().to_le_bytes());
        let name=s.name.map(|n|n.as_str().as_bytes().to_vec()).unwrap_or_default();out.push(name.len().try_into().ok()?);out.extend_from_slice(&name);
    }
    out.extend_from_slice(&crate::texpack::crc32(&out).to_le_bytes());Some(out)
}
fn decode(bytes:&[u8],items:&ItemRegistry)->Option<SaveGame>{
    let (mut b,crc)=bytes.split_at_checked(bytes.len().checked_sub(4)?)?;
    if crate::texpack::crc32(b)!=u32::from_le_bytes(crc.try_into().ok()?){return None;}
    if take(&mut b,4)?!=b"CSQ1"{return None;}
    let n=u32::from_le_bytes(take(&mut b,4)?.try_into().ok()?) as usize;
    let inner=take(&mut b,n)?;
    for coord in [POS.x,POS.y,POS.z]{if i32::from_le_bytes(take(&mut b,4)?.try_into().ok()?)!=coord{return None;}}
    let id=u16::from_le_bytes(take(&mut b,2)?.try_into().ok()?);
    if !(FIRST..=LAST).contains(&id){return None;}
    let facing=((id-FIRST)/64) as u8;
    let last=match byte(&mut b)?{255=>None,n@0..=5=>Some(n),_=>return None};
    let mut slots=[None;6];
    for dst in &mut slots{
        match byte(&mut b)?{0=>continue,1=>{},_=>return None}
        let item=ItemId(u16::from_le_bytes(take(&mut b,2)?.try_into().ok()?));
        let packed=u32::from_le_bytes(take(&mut b,4)?.try_into().ok()?);let enchants=EnchantSet::unpack(packed);if enchants.pack()!=packed{return None;}
        let len=byte(&mut b)? as usize;let name_bytes=take(&mut b,len)?;
        let name=if len==0{None}else{let n=ItemName::new(std::str::from_utf8(name_bytes).ok()?)?;if n.as_str().as_bytes()!=name_bytes{return None;}Some(n)};
        let s=ItemStack{name,enchants,..ItemStack::new(items,item,1)};if !book(s){return None;}*dst=Some(s);
    }
    if !b.is_empty(){return None;}
    let state=State{facing,shelf:Shelf::checked(slots,last,items)?};
    if state.id().0!=id||encode(inner,&state,items)?.as_slice()!=bytes{return None;}
    let mut game=with_read(||crate::save::game_from_bytes(inner)).ok()?;
    if game.base_seed!=SEED||!state.valid(&game.world)||game.others.iter().any(|d|raw_count(&d.world)!=0)
        ||!game.player.as_ref().is_some_and(|p|p.survival.mode==GameMode::Survival){return None;}
    game.world.qa_shelf=Some(state);Some(game)
}
pub fn open(root:&Path,path:&Path,items:&ItemRegistry)->Result<SaveGame,String>{
    if !matches(root,path){return Err("unsigned CSQ1 room".into());}
    let bytes=std::fs::read(path).map_err(|e|e.to_string())?;
    decode(&bytes,items).ok_or_else(||"invalid CSQ1 room".into())
}
pub fn persist(root:&Path,path:&Path,inner:&[u8],state:&State,items:&ItemRegistry)->Result<(),String>{
    if !matches(root,path){return Err("unsigned CSQ1 room".into());}
    let bytes=encode(inner,state,items).ok_or("invalid CSQ1 state")?;
    decode(&bytes,items).ok_or("invalid CSQ1 snapshot")?;
    if path.exists(){open(root,path,items)?;}
    let tmp=path.with_extension("csq-tmp");
    std::fs::write(&tmp,&bytes).map_err(|e|e.to_string())?;
    std::fs::rename(&tmp,path).map_err(|e|e.to_string())
}

// Diagnostic carrier; no ordinary App, registry, loader or CSQ1 changes.
#[cfg(any(all(test,feature="qa-chiseled-bookshelf-multi-carrier"),feature="qa-chiseled-bookshelf-multi-lifecycle"))]
#[path="chiseled_bookshelf_multi_qa.rs"]
pub(crate) mod multi_qa;
