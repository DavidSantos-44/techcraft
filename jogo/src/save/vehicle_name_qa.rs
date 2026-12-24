//! QA-only names for the existing boat/cart fleets. TVN1 is a private
//! envelope, not a DVXL version, and never accepted by the normal codec.
use super::*;
use std::{collections::BTreeMap,path::{Path,PathBuf}};
use crate::{boat::{BoatFleet,BoatHit,BoatId},minecart::{CartFleet,CartRecord,CartId},item::{ITEM_OAK_BOAT,ITEM_MINECART}};
const MAGIC_QA:&[u8;4]=b"TVN1";
const FOOT:&[u8;4]=b"TVNF";
const MAX_ROWS:usize=(crate::boat::MAX_BOATS+crate::minecart::CAP)*3;
const MAX_FILE:u64=256*1024*1024;
pub(crate) const SEED:u64=910121;
pub(crate) const SLUG:&str="qa-nomes-veiculos";
const ROOT_MARKER:&str="qa-vehicle-names-root.txt";
const WORLD_MARKER:&str="qa-vehicle-names-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA VEHICLE NAMES ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA VEHICLE NAMES WORLD 1\n";
const MARKERS:[(IVec3,BlockId);3]=[(IVec3::new(1,147,1),crate::block::GOLD_BLOCK),
    (IVec3::new(2,147,1),crate::block::EMERALD_BLOCK),(IVec3::new(3,147,1),crate::block::DIAMOND_BLOCK)];
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) enum Kind{Boat,Cart}
impl Kind{
    fn code(self)->u8{match self{Self::Boat=>0,Self::Cart=>1}}
    fn from_code(v:u8)->Option<Self>{match v{0=>Some(Self::Boat),1=>Some(Self::Cart),_=>None}}
    fn item(self)->ItemId{match self{Self::Boat=>ITEM_OAK_BOAT,Self::Cart=>ITEM_MINECART}}
    fn from_item(id:ItemId)->Option<Self>{match id{ITEM_OAK_BOAT=>Some(Self::Boat),ITEM_MINECART=>Some(Self::Cart),_=>None}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) struct Key{dim:u8,kind:Kind,id:u32}
impl Key{
    pub(crate) fn new(dim:Dimension,kind:Kind,id:u32)->Self{Self{dim:dim.id(),kind,id}}
    fn valid(self)->bool{Dimension::from_id(self.dim).is_some()&&self.id!=0}
}
fn item(kind:Kind,name:Option<ItemName>,reg:&ItemRegistry)->ItemStack{ItemStack{name,..ItemStack::new(reg,kind.item(),1)}}
fn canonical(stack:ItemStack,kind:Kind,reg:&ItemRegistry)->bool{
    stack==item(kind,stack.name,reg)&&crate::item::persistable_stack(stack,reg)
}
fn held(inventory:&Inventory,kind:Kind,reg:&ItemRegistry)->Option<ItemStack>{
    let stack=inventory.slots.get(inventory.selected).copied().flatten()?;
    canonical(stack,kind,reg).then_some(stack)
}
type Footprint=BTreeMap<(Kind,String),i32>;
fn delta(map:&mut Footprint,kind:Kind,name:ItemName,n:i32){
    let key=(kind,name.as_str().to_owned());
    let entry=map.entry(key.clone()).or_default();*entry+=n;if *entry==0{map.remove(&key);}
}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub(crate) struct Ledger{
    names:BTreeMap<Key,ItemName>,
    // Creative deliberately creates/removes entities without consuming or
    // producing inventory. Net deltas are discarded only after valid save.
    creative:Footprint,
}
impl Ledger{
    pub(crate) fn name(&self,key:Key)->Option<ItemName>{self.names.get(&key).copied()}
    fn bind(&mut self,key:Key,stack:ItemStack,inventory:&mut Inventory,creative:bool)->bool{
        // The validated selected stack cannot change during synchronous
        // Fleet::place. Rollback is still explicit if consume ever fails.
        if self.names.contains_key(&key)||!key.valid()||inventory.slots.get(inventory.selected).copied().flatten()!=Some(stack){return false;}
        if !creative&&!inventory.consume_from(inventory.selected,1){return false;}
        if let Some(name)=stack.name{
            self.names.insert(key,name);if creative{delta(&mut self.creative,key.kind,name,1);}
        }
        true
    }
    pub(crate) fn place_boat(&mut self,w:&World,fleet:&mut BoatFleet,inventory:&mut Inventory,creative:bool,aim:Vec3,yaw:f32,reg:&ItemRegistry)->Option<BoatId>{
        let stack=held(inventory,Kind::Boat,reg)?;let id=fleet.place(w,aim,yaw)?;
        if !self.bind(Key::new(w.dimension,Kind::Boat,id),stack,inventory,creative){fleet.remove(id);return None;}Some(id)
    }
    pub(crate) fn place_cart(&mut self,w:&World,fleet:&mut CartFleet,inventory:&mut Inventory,creative:bool,cell:IVec3,yaw:f32,reg:&ItemRegistry)->Option<CartId>{
        let stack=held(inventory,Kind::Cart,reg)?;let id=fleet.place(w,cell,yaw)?;
        if !self.bind(Key::new(w.dimension,Kind::Cart,id),stack,inventory,creative){fleet.remove(id);return None;}Some(id)
    }
    /// Machine-owned stack; unlike player placement there is no
    /// Creative exemption. The caller consumes the already selected
    /// slot only on success. Preflight identity before creating entity.
    #[cfg(feature="qa-minecart-dispenser")]
    pub(crate) fn machine_cart_supported(stack:ItemStack,reg:&ItemRegistry)->bool{
        canonical(stack,Kind::Cart,reg)
    }
    #[cfg(feature="qa-minecart-dispenser")]
    pub(crate) fn dispense_cart(&mut self,w:&World,fleet:&mut CartFleet,stack:ItemStack,rail:IVec3,pos:Vec3,reg:&ItemRegistry)->Option<CartId>{
        if !Self::machine_cart_supported(stack,reg){return None;}
        let expected=fleet.next_id_for_named_qa();let key=Key::new(w.dimension,Kind::Cart,expected);
        if !key.valid()||self.names.contains_key(&key){return None;}
        let id=fleet.dispense_at_qa(w,rail,pos)?;
        assert_eq!(id,expected,"synchronous fleet ID must not change");
        if let Some(name)=stack.name{self.names.insert(key,name);}
        Some(id)
    }
    fn recover(&mut self,key:Key,creative:bool,reg:&ItemRegistry)->Option<ItemStack>{
        let name=self.names.remove(&key);
        if creative{if let Some(name)=name{delta(&mut self.creative,key.kind,name,-1);}None}else{Some(item(key.kind,name,reg))}
    }
    pub(crate) fn hit_boat(&mut self,dim:Dimension,fleet:&mut BoatFleet,id:BoatId,damage:f32,creative:bool,reg:&ItemRegistry)->(BoatHit,Option<ItemStack>){
        let hit=fleet.hit(id,damage,creative);
        let result=match hit{BoatHit::Broken(row)=>self.recover(Key::new(dim,Kind::Boat,row.id),creative,reg),_=>None};
        (hit,result)
    }
    pub(crate) fn break_cart(&mut self,dim:Dimension,fleet:&mut CartFleet,id:CartId,creative:bool,reg:&ItemRegistry)->Option<(CartRecord,Option<ItemStack>)>{
        let removed=fleet.remove(id)?;Some((removed,self.recover(Key::new(dim,Kind::Cart,removed.id),creative,reg)))
    }
}
fn world_for(game:&SaveGame,dim:u8)->Option<&World>{
    if game.world.dimension.id()==dim{Some(&game.world)}else{game.others.iter().find(|d|d.dimension.id()==dim).map(|d|&d.world)}
}
fn live(game:&SaveGame,key:Key)->bool{
    if !key.valid(){return false;}
    world_for(game,key.dim).is_some_and(|w|match key.kind{
        Kind::Boat=>w.boat_records().iter().any(|r|r.id==key.id),
        Kind::Cart=>w.cart_records().iter().any(|r|r.id==key.id),
    })
}
fn scene(game:&SaveGame)->bool{
    let Some(w)=world_for(game,Dimension::Overworld.id())else{return false;};
    game.base_seed==SEED&&w.seed==SEED&&game.player.is_some()&&
        MARKERS.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)&&
        game.others.len()==2&&Dimension::ALL.iter().all(|dim|usize::from(game.world.dimension==*dim)+game.others.iter().filter(|d|d.dimension==*dim).count()==1)
}
fn named_item(s:ItemStack)->bool{Kind::from_item(s.item).is_some()&&s.name.is_some()}
fn footprint(game:&SaveGame,ledger:&Ledger)->Result<Footprint,SaveError>{
    let mut out=Footprint::new();let reg=ItemRegistry::new();
    for stack in fish_bucket_profile::loaded_claims(game,named_item){
        let kind=Kind::from_item(stack.item).ok_or(SaveError::CorruptChunk)?;
        if !canonical(stack,kind,&reg){return Err(SaveError::CorruptChunk);}
        delta(&mut out,kind,stack.name.ok_or(SaveError::CorruptChunk)?,1);
    }
    for (&key,&name)in &ledger.names{
        if !live(game,key){return Err(SaveError::CorruptChunk);}
        delta(&mut out,key.kind,name,1);
    }
    Ok(out)
}
fn check(base:&[u8],names:&Ledger)->Result<SaveGame,SaveError>{
    if base.len()as u64>MAX_FILE{return Err(SaveError::CorruptChunk);}
    let g=game_from_bytes(base)?;
    if !scene(&g)||names.names.len()>MAX_ROWS{return Err(SaveError::CorruptChunk);}
    footprint(&g,names)?;Ok(g)
}
/// TVN1 stores the full original DVXL unchanged (including its checksum).
/// Empty name ledger returns inner bytes exactly; no global version number.
fn wrap(base:Vec<u8>,ledger:&Ledger)->Result<Vec<u8>,SaveError>{
    check(&base,ledger)?;
    if ledger.names.is_empty(){return Ok(base);}
    let mut out=MAGIC_QA.to_vec();out.extend(u32::try_from(base.len()).map_err(|_|SaveError::CorruptChunk)?.to_le_bytes());
    out.extend((ledger.names.len()as u32).to_le_bytes());out.extend(base);
    for (&key,&name)in &ledger.names{
        out.push(key.dim);out.push(key.kind.code());out.extend(key.id.to_le_bytes());out.push(name.as_str().len()as u8);out.extend(name.as_str().as_bytes());
    }
    out.extend(FOOT);out.extend(crc32(&out).to_le_bytes());
    if out.len()as u64>MAX_FILE{return Err(SaveError::CorruptChunk);}Ok(out)
}
pub(crate) struct Loaded{pub game:SaveGame,pub ledger:Ledger,pub base:Vec<u8>}
fn open(data:&[u8])->Result<Loaded,SaveError>{
    if data.len()as u64>MAX_FILE{return Err(SaveError::CorruptChunk);}
    if !data.starts_with(MAGIC_QA){let ledger=Ledger::default();return Ok(Loaded{game:check(data,&ledger)?,ledger,base:data.to_vec()});}
    if data.len()<12+4+4{return Err(SaveError::Truncated);}
    let(body,crc)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(crc.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let mut r=Reader{data:body,at:0};if r.take(4)?!=MAGIC_QA{return Err(SaveError::CorruptChunk);}
    let len=r.u32()?as usize;let count=r.u32()?as usize;
    if !(1..=MAX_ROWS).contains(&count)||len<12{return Err(SaveError::CorruptChunk);}
    let base=r.take(len)?.to_vec();let mut ledger=Ledger::default();let mut previous=None;
    for _ in 0..count{
        let key=Key{dim:r.u8()?,kind:Kind::from_code(r.u8()?).ok_or(SaveError::CorruptChunk)?,id:r.u32()?};
        let n=r.u8()?as usize;
        if !(1..=crate::item::ITEM_NAME_BYTES).contains(&n){return Err(SaveError::CorruptChunk);}
        let raw=r.take(n)?;let text=std::str::from_utf8(raw).map_err(|_|SaveError::CorruptChunk)?;
        let name=ItemName::new(text).filter(|name|name.as_str()==text).ok_or(SaveError::CorruptChunk)?;
        if !key.valid()||previous.is_some_and(|old|old>=key){return Err(SaveError::CorruptChunk);}previous=Some(key);
        ledger.names.insert(key,name);
    }
    if r.take(4)?!=FOOT||r.at!=body.len(){return Err(SaveError::CorruptChunk);}
    let game=check(&base,&ledger)?;
    if wrap(base.clone(),&ledger)?!=data{return Err(SaveError::CorruptChunk);}
    Ok(Loaded{game,ledger,base})
}
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,bytes:&[u8])->bool{real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==bytes.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(bytes)}
pub(crate) struct Scope{root:PathBuf,path:PathBuf}
impl Scope{
    fn for_root(root:&Path,path:&Path)->Option<Self>{
        let dir=root.join("mundos").join(SLUG);let expected=dir.join(crate::shell::WORLD_SAVE_FILE);
        if !real(root,true)||!real(&root.join("mundos"),true)||!real(&dir,true)||!real(path,false)
            ||!marker(&root.join(ROOT_MARKER),ROOT_MAGIC)||!marker(&dir.join(WORLD_MARKER),WORLD_MAGIC){return None;}
        let actual=path.canonicalize().ok()?;
        if expected.canonicalize().ok()?!=actual{return None;}
        Some(Self{root:root.canonicalize().ok()?,path:actual})
    }
    pub(crate) fn authenticated(path:&Path)->Option<Self>{Self::for_root(crate::launch_root::authenticated_general_root("T")?,path)}
    #[cfg(test)]pub(crate) fn test_root(root:&Path,path:&Path)->Option<Self>{Self::for_root(root,path)}
    pub(crate) fn matches(&self,path:&Path)->bool{path.canonicalize().ok().as_ref()==Some(&self.path)&&self.recheck().is_ok()}
    fn recheck(&self)->Result<(),SaveError>{Self::for_root(&self.root,&self.path).map(|_|()).ok_or(SaveError::CorruptChunk)}
}
fn read_scoped(scope:&Scope)->Result<Vec<u8>,SaveError>{
    scope.recheck()?;if std::fs::metadata(&scope.path)?.len()>MAX_FILE{return Err(SaveError::CorruptChunk);}
    let bytes=std::fs::read(&scope.path)?;if bytes.len()as u64>MAX_FILE{return Err(SaveError::CorruptChunk);}Ok(bytes)
}
pub(crate) fn load(scope:&Scope)->Result<Loaded,SaveError>{open(&read_scoped(scope)?)}
/// No name may change on a still-existing vehicle; multiplicity of the
/// complete named-item footprint is preserved except explicit Creative
/// events from real fleet transitions. No silent missing or duplicate drop.
pub(crate) fn write(scope:&Scope,base:Vec<u8>,ledger:&mut Ledger)->Result<(),SaveError>{
    let old_bytes=read_scoped(scope)?;let old=open(&old_bytes)?;let bytes=wrap(base,ledger)?;let next=open(&bytes)?;
    for (&key,&name)in &old.ledger.names{
        if live(&next.game,key)&&ledger.name(key)!=Some(name){return Err(SaveError::CorruptChunk);}
    }
    let mut expected=footprint(&old.game,&old.ledger)?;
    for (key,n)in &ledger.creative{
        let value=expected.entry(key.clone()).or_default();*value+=n;
        if *value<0{return Err(SaveError::CorruptChunk);}if *value==0{expected.remove(key);}
    }
    if expected!=footprint(&next.game,&next.ledger)?{return Err(SaveError::CorruptChunk);}
    // The normal DVXL writer cannot accept TVN1 by construction. Reuse
    // its identical atomic replace step only after this custom validation.
    let tmp=scope.path.with_extension("tmp");if tmp.symlink_metadata().is_ok(){return Err(SaveError::CorruptChunk);}
    if !old_bytes.starts_with(MAGIC_QA)&&bytes.starts_with(MAGIC_QA){
        use std::io::Write;
        let backup=scope.path.with_extension("vehicle-names-original.dvxl.bak");
        if backup.symlink_metadata().is_ok(){
            if !real(&backup,false)||std::fs::metadata(&backup)?.len()>MAX_FILE{return Err(SaveError::CorruptChunk);}
            let saved=std::fs::read(&backup)?;if saved.starts_with(MAGIC_QA){return Err(SaveError::CorruptChunk);}check(&saved,&Ledger::default())?;
        }else{
            let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&backup)?;
            if let Err(e)=file.write_all(&old_bytes).and_then(|_|file.sync_all()){
                drop(file);let _=std::fs::remove_file(&backup);return Err(e.into());
            }
        }
    }
    if read_scoped(scope)?!=old_bytes{return Err(SaveError::CorruptChunk);}
    atomic_save_replace(&scope.path,&bytes)?;
    ledger.creative.clear();Ok(())
}

#[cfg(test)]
pub(crate) fn fixture_world(dim:Dimension)->World{
    let mut w=World::new_dimension(SEED,dim);
    if dim==Dimension::Overworld{
        for(p,b)in MARKERS{w.set_block_quiet(p,b);}
        for x in 2..11{for z in 2..10{
            w.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
            w.set_block_quiet(IVec3::new(x,150,z),crate::block::WATER);
        }}
        for z in [4,9]{w.set_block_quiet(IVec3::new(12,149,z),crate::block::STONE);w.set_block_quiet(IVec3::new(12,150,z),crate::block::RAIL);}
    }else if dim==Dimension::Infernal{
        w.set_block_quiet(IVec3::new(5,149,5),crate::block::STONE);w.set_block_quiet(IVec3::new(5,150,5),crate::block::RAIL);
    }
    w
}
#[cfg(test)]
#[test]
fn vehicle_names_fleets_native_snapshot_roundtrip_and_no_loss(){
    use crate::drops::DroppedItem;
    let root=std::env::temp_dir().join(format!("tc-vehicle-names-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA nomes veiculos",SEED,GameMode::Survival.name()).unwrap();
    let path=&entry.save_path;assert_eq!(entry.slug,SLUG);
    let mut w=fixture_world(Dimension::Overworld);let mut nether=fixture_world(Dimension::Infernal);let end=fixture_world(Dimension::Final);
    let reg=ItemRegistry::new();
    let named=|kind,text|item(kind,ItemName::new(text),&reg);
    let boat=named(Kind::Boat,"Mesmo");let cart=named(Kind::Cart,"Carrinho");let other=named(Kind::Cart,"Outro");let creative=named(Kind::Boat,"Criativo");
    let mut s=SurvivalState::new();s.inventory.slots.fill(None);s.inventory.slots[0]=Some(boat);s.inventory.slots[1]=Some(boat);s.inventory.slots[2]=Some(cart);s.inventory.slots[3]=Some(other);s.inventory.slots[4]=Some(creative);
    let pos=Vec3::new(2.5,151.,2.5);
    let empty=HashMap::new();let buttons=HashMap::new();let ench=HashMap::new();let anvils=HashMap::new();let chests=HashMap::new();
    let extras=SaveExtras{furnaces:&empty,chests:&chests,button_timers:&buttons,enchanting:&ench,anvils:&anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let snapshot=|w:&World,n:&World,s:&SurvivalState|{
        game_to_bytes_dimensions(SEED,w,Some(&PlayerSave::new(pos,0.,0.,pos,s.clone())),&extras,&[(n,&extras),(&end,&extras)])
    };
    let initial=snapshot(&w,&nether,&s);std::fs::write(path,&initial).unwrap();
    assert!(Scope::authenticated(path).is_none());assert!(Scope::test_root(&root,path).is_none());
    std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
    let scope=Scope::test_root(&root,path).unwrap();let mut ledger=Ledger::default();
    assert_eq!(wrap(initial.clone(),&ledger).unwrap(),initial);
    let mut boats=BoatFleet::default();let mut carts=CartFleet::default();let mut nc=CartFleet::default();
    let aim=Vec3::new(4.5,151.,4.5);let b1=ledger.place_boat(&w,&mut boats,&mut s.inventory,false,aim,0.,&reg).unwrap();assert_eq!(b1,1);assert!(s.inventory.slots[0].is_none());
    s.inventory.selected=1;assert!(ledger.place_boat(&w,&mut boats,&mut s.inventory,false,aim,0.,&reg).is_none());assert_eq!(s.inventory.slots[1],Some(boat));
    let b2=ledger.place_boat(&w,&mut boats,&mut s.inventory,false,Vec3::new(8.5,151.,4.5),0.,&reg).unwrap();assert_eq!(b2,2);
    s.inventory.selected=2;let c1=ledger.place_cart(&w,&mut carts,&mut s.inventory,false,IVec3::new(12,150,4),0.,&reg).unwrap();assert_eq!(c1,1);
    s.inventory.selected=3;let n1=ledger.place_cart(&nether,&mut nc,&mut s.inventory,false,IVec3::new(5,150,5),0.,&reg).unwrap();assert_eq!(n1,1);
    s.inventory.selected=4;let b3=ledger.place_boat(&w,&mut boats,&mut s.inventory,true,Vec3::new(8.5,151.,8.5),0.,&reg).unwrap();assert_eq!(b3,3);assert_eq!(s.inventory.slots[4],Some(creative));
    let bw1=Key::new(Dimension::Overworld,Kind::Boat,b1);let bw2=Key::new(Dimension::Overworld,Kind::Boat,b2);
    let cw1=Key::new(Dimension::Overworld,Kind::Cart,c1);let cn1=Key::new(Dimension::Infernal,Kind::Cart,n1);let bw3=Key::new(Dimension::Overworld,Kind::Boat,b3);
    assert_eq!(ledger.name(bw1),boat.name);assert_eq!(ledger.name(bw2),boat.name);assert_eq!(ledger.name(cw1),cart.name);assert_eq!(ledger.name(cn1),other.name);assert_eq!(ledger.name(bw3),creative.name);
    let archive=|w:&mut World,n:&mut World,b:&BoatFleet,c:&CartFleet,nc:&CartFleet|{
        w.set_boat_records(&b.records().collect::<Vec<_>>()).unwrap();
        assert!(w.set_cart_records(&c.records().collect::<Vec<_>>()));assert!(n.set_cart_records(&nc.records().collect::<Vec<_>>()));
    };
    archive(&mut w,&mut nether,&boats,&carts,&nc);
    let base=snapshot(&w,&nether,&s);write(&scope,base.clone(),&mut ledger).unwrap();assert!(ledger.creative.is_empty());
    let first=std::fs::read(path).unwrap();assert!(first.starts_with(MAGIC_QA));assert!(game_from_bytes(&first).is_err());
    assert!(save_game(&w,&PlayerSave::new(pos,0.,0.,pos,s.clone()),&empty,path).is_err());assert_eq!(std::fs::read(path).unwrap(),first);
    let mut lost=ledger.clone();lost.names.remove(&bw2);assert!(write(&scope,base.clone(),&mut lost).is_err());
    let mut duplicate=s.clone();duplicate.inventory.slots[5]=Some(boat);assert!(write(&scope,snapshot(&w,&nether,&duplicate),&mut ledger).is_err());
    let mut reopened=load(&scope).unwrap();assert_eq!(reopened.base,base);assert_eq!(reopened.ledger,ledger);
    assert!(boats.restore(reopened.game.world.boat_records()));assert!(carts.restore(reopened.game.world.cart_records()));assert!(nc.restore(world_for(&reopened.game,1).unwrap().cart_records()));
    let mut ledger=reopened.ledger;let mut player=reopened.game.player.take().unwrap();let mut w=reopened.game.world;let mut nether=reopened.game.others.into_iter().find(|d|d.dimension==Dimension::Infernal).unwrap().world;
    let (hit,drop)=ledger.hit_boat(Dimension::Overworld,&mut boats,b1,2.,false,&reg);assert_eq!(hit,BoatHit::Hit);assert!(drop.is_none());
    let (hit,drop)=ledger.hit_boat(Dimension::Overworld,&mut boats,b1,3.,false,&reg);
    let BoatHit::Broken(row)=hit else{panic!("casco não quebrou")};assert_eq!(drop,Some(boat));
    let mut drops=vec![DroppedItem::new(drop.unwrap(),row.pos+Vec3::new(0.,0.45,0.),Vec3::ZERO)];
    assert_eq!(ledger.hit_boat(Dimension::Overworld,&mut boats,b1,5.,false,&reg),(BoatHit::Ignored,None));
    let (row,drop)=ledger.break_cart(Dimension::Overworld,&mut carts,c1,false,&reg).unwrap();assert_eq!(drop,Some(cart));drops.push(DroppedItem::new(drop.unwrap(),row.pos+Vec3::new(0.,0.41,0.),Vec3::ZERO));
    assert!(ledger.break_cart(Dimension::Overworld,&mut carts,c1,false,&reg).is_none());assert_eq!(ledger.name(cn1),other.name);
    let (hit,drop)=ledger.hit_boat(Dimension::Overworld,&mut boats,b3,0.,true,&reg);assert!(matches!(hit,BoatHit::Broken(_)));assert!(drop.is_none());assert_eq!(player.survival.inventory.slots[4],Some(creative));
    archive(&mut w,&mut nether,&boats,&carts,&nc);
    assert!(write(&scope,snapshot(&w,&nether,&player.survival),&mut ledger).is_err()); // missing actual drops
    w.set_drop_records(&drops,&reg).unwrap();let next=snapshot(&w,&nether,&player.survival);
    write(&scope,next.clone(),&mut ledger).unwrap();let second=std::fs::read(path).unwrap();
    let final_load=load(&scope).unwrap();assert_eq!(final_load.base,next);assert_eq!(final_load.ledger,ledger);
    assert_eq!(final_load.ledger.name(bw2),boat.name);assert_eq!(final_load.ledger.name(cn1),other.name);
    let actual:Vec<_>=final_load.game.world.drop_records().iter().map(|d|d.stack).collect();
    assert_eq!(actual.iter().filter(|&&s|s==boat).count(),1);assert_eq!(actual.iter().filter(|&&s|s==cart).count(),1);
    assert_eq!(wrap(final_load.base.clone(),&ledger).unwrap(),second);
    // CRC recomputation does not rescue a wrong kind, id, dimension, name
    // length, duplicate/out-of-order row or missing footer.
    let start=12+next.len();
    let fix=|mut b:Vec<u8>|{b.truncate(b.len()-4);b.extend(crc32(&b).to_le_bytes());b};
    for i in [4,8,start,start+1,start+2,start+6,second.len()-8]{
        let mut bad=second.clone();bad[i]^=0x80;assert!(open(&fix(bad)).is_err(),"offset {i}");
    }
    let mut dup=second.clone();let second_row=start+7+usize::from(second[start+6]);dup[second_row..second_row+6].copy_from_slice(&second[start..start+6]);assert!(open(&fix(dup)).is_err());
    let other_path=entry.dir.join("wrong.dvxl");std::fs::write(&other_path,&second).unwrap();assert!(Scope::test_root(&root,&other_path).is_none());
    let backup=path.with_extension("vehicle-names-original.dvxl.bak");assert_eq!(std::fs::read(backup).unwrap(),initial);
    assert_eq!(std::fs::read(path).unwrap(),second);
    println!("VEHICLE_NAMES_QA_CORE_OK reopens=2 identical_boats=2 kind_namespace=1 dimension_namespace=1 blocked_place=1 survival_drops=2 creative_keep_no_drop=1 no_loss_dupe=3 repeat_break_refused=2 corrupt=8 original_backup=1 normal_refused=2 empty_exact=1");
}
