//! Test-only value carrier. No mutation of ItemStack, global IDs, DVXL,
//! existing profiles, UI, or gameplay. Values move as a pair; a raw legacy
//! slot is only a frozen private projection and cannot preserve them.
use super::*;
use std::{collections::BTreeMap,num::NonZeroU8};
use crate::{item::{self,ArmorSlot,ItemId,ItemName,ItemRegistry,ItemStack,ITEM_FISHING_ROD,
    ITEM_IRON_BOOTS,ITEM_SHULKER_BOX,ITEM_BEE_NEST,ITEM_COD_BUCKET},
    enchant::Enchantment,camara_desafio::PRESSAGIO,updater::sha256_hex};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Level<const MAX:u8>(NonZeroU8);
impl<const MAX:u8> Level<MAX>{
    fn new(n:u8)->Option<Self>{(n<=MAX).then(||NonZeroU8::new(n)).flatten().map(Self)}
    fn get(self)->u8{self.0.get()}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Component {
    Plain,
    Feather(Level<4>),
    Rod{luck:Option<Level<3>>,lure:Option<Level<3>>},
    Ominous(Level<5>),
}
impl Component{
    fn write(self,b:&mut Vec<u8>){
        match self{
            Self::Plain=>b.push(0),
            Self::Feather(n)=>b.extend([1,n.get()]),
            Self::Rod{luck,lure}=>b.extend([2,luck.map_or(0,Level::get),lure.map_or(0,Level::get)]),
            // Java amplifier is 0..4, not displayed level 1..5.
            Self::Ominous(n)=>b.extend([3,n.get()-1]),
        }
    }
    fn read(r:&mut Reader<'_>)->Option<Self>{
        fn optional(n:u8)->Option<Option<Level<3>>>{if n==0{Some(None)}else{Some(Some(Level::new(n)?))}}
        Some(match r.u8().ok()?{
            0=>Self::Plain,1=>Self::Feather(Level::new(r.u8().ok()?)?),
            2=>Self::Rod{luck:optional(r.u8().ok()?)?,lure:optional(r.u8().ok()?)?},
            3=>Self::Ominous(Level::new(r.u8().ok()?.checked_add(1)?)?),
            _=>return None,
        })
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct TypedStack { core:ItemStack, component:Component }
impl TypedStack{
    fn new(core:ItemStack,component:Component,r:&ItemRegistry)->Option<Self>{
        let s=Self{core,component};s.valid(r).then_some(s)
    }
    fn valid(self,r:&ItemRegistry)->bool{
        let s=self.core;
        if !item::persistable_stack(s,r)||s.shulker_box.is_some()||s.item==ITEM_SHULKER_BOX
            ||s.hive_payload.is_some()||s.fish_bucket_health.is_some()||s.trim.is_some(){return false;}
        match self.component{
            Component::Plain=>s.item!=PRESSAGIO,
            Component::Feather(_)=>s.count==1&&s.durability.is_some()
                &&r.get(s.item).and_then(|d|d.armor).is_some_and(|a|a.slot==ArmorSlot::Boots)
                &&s.enchants.iter().all(|(e,_)|matches!(e,Enchantment::Protection|Enchantment::Unbreaking)),
            Component::Rod{luck,lure}=>s.item==ITEM_FISHING_ROD&&s.count==1&&s.durability.is_some()
                &&(luck.is_some()||lure.is_some())&&s.enchants.iter().all(|(e,_)|e==Enchantment::Unbreaking),
            Component::Ominous(_)=>s.item==PRESSAGIO&&s.durability.is_none()&&s.enchants.is_empty(),
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
enum Carrier {
    Inventory(u16),
    Chest{dim:u8,x:i32,y:i32,z:i32,slot:u8},
    Drop{dim:u8,row:u16},
    Machine{dim:u8,x:i32,y:i32,z:i32,slot:u8},
    Unsupported(&'static str),
}
impl Carrier{
    fn supported(self)->bool{!matches!(self,Self::Unsupported(_))}
    fn write(self,b:&mut Vec<u8>)->Option<()>{
        match self{
            Self::Inventory(slot)=>{b.push(0);b.extend(slot.to_le_bytes());},
            Self::Chest{dim,x,y,z,slot}|Self::Machine{dim,x,y,z,slot}=>{
                b.extend([if matches!(self,Self::Chest{..}){1}else{3},dim]);
                for v in [x,y,z]{b.extend(v.to_le_bytes());}b.push(slot);
            },
            Self::Drop{dim,row}=>{b.extend([2,dim]);b.extend(row.to_le_bytes());},
            Self::Unsupported(_)=>return None,
        }Some(())
    }
    fn read(r:&mut Reader<'_>)->Option<Self>{
        let tag=r.u8().ok()?;
        Some(match tag{
            0=>Self::Inventory(r.u16().ok()?),
            1|3=>{
                let dim=r.u8().ok()?;let x=r.i32().ok()?;let y=r.i32().ok()?;let z=r.i32().ok()?;let slot=r.u8().ok()?;
                if tag==1{Self::Chest{dim,x,y,z,slot}}else{Self::Machine{dim,x,y,z,slot}}
            },
            2=>Self::Drop{dim:r.u8().ok()?,row:r.u16().ok()?},
            _=>return None,
        })
    }
}
/// Only the private transaction moves the complete value. The ordinary
/// core can_merge is deliberately not enough (e.g. Omen I versus V).
fn transfer(src_path:Carrier,dst_path:Carrier,src:&mut Option<TypedStack>,dst:&mut Option<TypedStack>,n:u8,r:&ItemRegistry)->bool{
    if !src_path.supported()||!dst_path.supported()||src_path==dst_path||n==0{return false;}
    let Some(mut a)=*src else{return false;};if !a.valid(r)||n>a.core.count{return false;}
    let mut part=a;part.core.count=n;
    let next=if let Some(mut b)=*dst{
        if !b.valid(r)||a.component!=b.component||!b.core.can_merge(&part.core,r)
            ||n>r.max_stack(b.core.item)-b.core.count{return false;}
        b.core.count+=n;b
    }else{part};
    a.core.count-=n;
    *src=(a.core.count>0).then_some(a);*dst=Some(next);true
}

const MAGIC:&[u8]=b"ITEM-COMPONENT-PRIVATE-QA";
fn dimension<'a>(g:&'a SaveGame,dim:u8)->Option<(&'a World,&'a HashMap<IVec3,ChestState>)>{
    if g.dimension.id()==dim{Some((&g.world,&g.chests))}
    else{g.others.iter().find(|d|d.dimension.id()==dim).map(|d|(&d.world,&d.chests))}
}
/// Drop row identity is safe only within an immutable exact snapshot.
/// No stable gameplay drop identity exists yet.
fn native_slot(g:&SaveGame,path:Carrier)->Option<ItemStack>{
    match path{
        Carrier::Inventory(slot)=>*g.player.as_ref()?.survival.inventory.slots.get(slot as usize)?,
        Carrier::Chest{dim,x,y,z,slot}=>{
            let (w,c)=dimension(g,dim)?;let p=IVec3::new(x,y,z);
            if !(crate::block::is_chest(w.get_block(p))||crate::barrel::is_barrel(w.get_block(p))){return None;}
            *c.get(&p)?.slots.get(slot as usize)?
        }
        Carrier::Drop{dim,row}=>Some(dimension(g,dim)?.0.drop_records().get(row as usize)?.stack),
        Carrier::Machine{dim,x,y,z,slot}=>{
            let (w,_)=dimension(g,dim)?;let p=IVec3::new(x,y,z);
            if !w.is_resident(p)||crate::dispenser::state(w.get_block(p)).is_none(){return None;}
            *w.dispensers.inventories.get(&p)?.slots.get(slot as usize)?
        }
        Carrier::Unsupported(_)=>None,
    }
}
fn write_row(b:&mut Vec<u8>,path:Carrier,s:TypedStack)->Option<()>{
    path.write(b)?;
    let mut slot=Vec::new();write_slot(&mut slot,Some(s.core));
    b.extend(u16::try_from(slot.len()).ok()?.to_le_bytes());b.extend(slot);
    s.component.write(b);Some(())
}
fn encode_private(native:&[u8],rows:&BTreeMap<Carrier,TypedStack>,r:&ItemRegistry)->Option<Vec<u8>>{
    if rows.is_empty()||rows.len()>64{return None;}
    let g=game_from_bytes(native).ok()?;
    let mut out=MAGIC.to_vec();out.extend(sha256_hex(native).as_bytes());out.extend((rows.len()as u16).to_le_bytes());
    for (&path,&s) in rows{
        if !s.valid(r)||s.component==Component::Plain||native_slot(&g,path)!=Some(s.core){return None;}
        write_row(&mut out,path,s)?;
    }
    let crc=crc32(&out);out.extend(crc.to_le_bytes());Some(out)
}
/// The digest is held by the calling disposable QA fixture. It is not
/// a global signature, not a new native version, and never optional.
fn open_private(native:&[u8],side:&[u8],expected_digest:&str,r:&ItemRegistry)->Option<BTreeMap<Carrier,TypedStack>>{
    if side.len()<MAGIC.len()+64+2+4||side.len()>64*1024||sha256_hex(side)!=expected_digest{return None;}
    let(body,tag)=side.split_at(side.len()-4);if crc32(body).to_le_bytes()!=tag{return None;}
    let mut rd=Reader{data:body,at:0};
    if rd.take(MAGIC.len()).ok()?!=MAGIC||rd.take(64).ok()?!=sha256_hex(native).as_bytes(){return None;}
    let count=rd.u16().ok()? as usize;if !(1..=64).contains(&count){return None;}
    let g=game_from_bytes(native).ok()?;
    let mut rows=BTreeMap::new();let mut previous=None;
    for _ in 0..count{
        let path=Carrier::read(&mut rd)?;
        if previous.is_some_and(|p|p>=path){return None;}previous=Some(path);
        let len=rd.u16().ok()? as usize;if !(10..=265).contains(&len){return None;}
        let slot=rd.take(len).ok()?;let mut sr=Reader{data:slot,at:0};
        let core=sr.slot(5).ok()??;
        let mut canon=Vec::new();write_slot(&mut canon,Some(core));
        if sr.at!=slot.len()||canon!=slot||native_slot(&g,path)!=Some(core){return None;}
        let val=TypedStack::new(core,Component::read(&mut rd)?,r)?;
        if val.component==Component::Plain||rows.insert(path,val).is_some(){return None;}
    }
    if rd.at!=body.len()||encode_private(native,&rows,r)?.as_slice()!=side{return None;}
    Some(rows)
}

fn fixture_values(r:&ItemRegistry)->Vec<TypedStack>{
    let mut boots=ItemStack::new(r,ITEM_IRON_BOOTS,1);boots.name=ItemName::new("QA botas");boots.durability=Some(77);
    boots.enchants.set(Enchantment::Protection,2);
    let mut rod=ItemStack::new(r,ITEM_FISHING_ROD,1);rod.name=ItemName::new("QA vara");rod.durability=Some(45);
    rod.enchants.set(Enchantment::Unbreaking,2);
    let bottle=ItemStack::new(r,PRESSAGIO,12);
    let mut v=Vec::new();
    for n in 1..=4{v.push(TypedStack::new(boots,Component::Feather(Level::new(n).unwrap()),r).unwrap());}
    for l in 0..=3{for u in 0..=3{if l+u!=0{
        v.push(TypedStack::new(rod,Component::Rod{luck:Level::new(l),lure:Level::new(u)},r).unwrap());
    }}}
    for n in 1..=5{v.push(TypedStack::new(bottle,Component::Ominous(Level::new(n).unwrap()),r).unwrap());}
    v
}

#[test]
fn item_component_qa_levels_and_atomic_movement(){
    fn copy_eq<T:Copy+Eq>(){}copy_eq::<ItemStack>();copy_eq::<TypedStack>();
    // The combined QA feature profile has extra existing EnchantSet
    // entries; compare its actual unchanged field layout, not a default
    // 48-byte assertion from another build profile.
    #[allow(dead_code)]
    struct ExistingLayout {
        item:ItemId,count:u8,durability:Option<u16>,enchants:crate::enchant::EnchantSet,
        name:Option<ItemName>,trim:Option<crate::ferraria::Trim>,
        shulker_box:Option<crate::shulker_box::BoxId>,hive_payload:Option<crate::hive_bundle::HiveBundleId>,
        fish_bucket_health:Option<crate::cod::BucketFishHealth>,
    }
    assert_eq!(std::mem::size_of::<ItemStack>(),std::mem::size_of::<ExistingLayout>());
    for n in [0,5]{assert!(Level::<4>::new(n).is_none());}
    for n in [0,4]{assert!(Level::<3>::new(n).is_none());}
    for n in [0,6]{assert!(Level::<5>::new(n).is_none());}
    let r=ItemRegistry::new();assert_eq!(r.max_stack(PRESSAGIO),64);
    let values=fixture_values(&r);assert_eq!(values.len(),24);
    for (i,v) in values.iter().enumerate(){assert!(!values[..i].contains(v));assert!(v.valid(&r));}
    let p=Carrier::Inventory(0);let q=Carrier::Chest{dim:0,x:4,y:150,z:4,slot:0};
    let d=Carrier::Drop{dim:0,row:0};let m=Carrier::Machine{dim:0,x:5,y:150,z:4,slot:0};
    for &v in &values{
        let mut a=Some(v);let mut b=None;let mut c=None;
        assert!(transfer(p,q,&mut a,&mut b,v.core.count,&r));assert_eq!((a,b),(None,Some(v)));
        assert!(transfer(q,d,&mut b,&mut c,v.core.count,&r));assert_eq!((b,c),(None,Some(v)));
        assert!(transfer(d,m,&mut c,&mut a,v.core.count,&r));assert_eq!((c,a),(None,Some(v)));
        assert!(transfer(m,p,&mut a,&mut b,v.core.count,&r));assert_eq!((a,b),(None,Some(v)));
    }
    let (one,five)=(values[19],values[23]);assert_eq!(one.core,five.core);
    // Raw equality/merge would collapse the two different amplifiers.
    assert!(one.core.can_merge(&five.core,&r));assert_ne!(one,five);
    let mut a=Some(one);let mut b=Some(five);let before=(a,b);
    assert!(!transfer(p,q,&mut a,&mut b,1,&r));assert_eq!((a,b),before);
    b=None;assert!(transfer(p,q,&mut a,&mut b,4,&r));
    assert_eq!((a.unwrap().core.count,b.unwrap().core.count),(8,4));
    assert_eq!(a.unwrap().component,b.unwrap().component);
    assert!(transfer(q,p,&mut b,&mut a,4,&r));assert_eq!((a,b),(Some(one),None));
    b=Some(TypedStack{core:ItemStack{count:63,..one.core},..one});let before=(a,b);
    assert!(!transfer(p,q,&mut a,&mut b,2,&r));assert_eq!((a,b),before);
    for name in ["offhand","armor","ender","furnace","shulker","hopper_tail","tech","allay","fox","villager","arrow","frame","campfire","anvil","brewing"]{
        assert!(!transfer(p,Carrier::Unsupported(name),&mut a,&mut b,1,&r));assert_eq!((a,b),before);
    }
    // No optional/nested profile composition is inferred.
    let mut boots=values[0].core;boots.trim=crate::ferraria::Trim::new(0,0);
    assert!(TypedStack::new(boots,values[0].component,&r).is_none());
    let mut hive=ItemStack::new(&r,ITEM_BEE_NEST,1);hive.hive_payload=crate::hive_bundle::HiveBundleId::new(1);
    let mut fish=ItemStack::new(&r,ITEM_COD_BUCKET,1);fish.fish_bucket_health=crate::cod::BucketFishHealth::new(2);
    for core in [hive,fish,ItemStack::new(&r,ITEM_SHULKER_BOX,1)]{assert!(TypedStack::new(core,Component::Plain,&r).is_none());}
    assert!(TypedStack::new(one.core,Component::Plain,&r).is_none());
    assert!(TypedStack::new(values[0].core,Component::Ominous(Level::new(1).unwrap()),&r).is_none());
    assert!(TypedStack::new(values[0].core,Component::Rod{luck:None,lure:None},&r).is_none());
    println!("ITEM_COMPONENT_VALUE_QA_OK feather=4 rod=15 omen=5 transfers=96 merge=1 split=1 distinct_refused=1 cap_refused=1 unsupported=15 optional_refused=4 legacy_stack={} typed_size={}",std::mem::size_of::<ItemStack>(),std::mem::size_of::<TypedStack>());
}

#[test]
fn item_component_qa_native_projection_and_private_reopen(){
    use crate::{block::{CHEST},drops::DroppedItem,dispenser::{self,Kind,State},math::Vec3};
    let r=ItemRegistry::new();let values=fixture_values(&r);let mut w=World::new(7312);
    let cp=IVec3::new(4,150,4);let mp=IVec3::new(5,150,4);
    w.set_block_quiet(cp,CHEST);w.set_block_quiet(mp,dispenser::block(State{kind:Kind::Dropper,facing:0,triggered:false}));
    let mut chest=ChestState::new();let mut s=crate::survival::SurvivalState::new();let mut drops=Vec::new();
    let mut rows=BTreeMap::new();let dim=w.dimension.id();
    for (i,&v) in values.iter().enumerate(){
        let slot=(i/4) as u8;
        let key=match i%4{
            0=>{s.inventory.slots[slot as usize]=Some(v.core);Carrier::Inventory(slot as u16)}
            1=>{chest.slots[slot as usize]=Some(v.core);Carrier::Chest{dim,x:cp.x,y:cp.y,z:cp.z,slot}}
            2=>{drops.push(DroppedItem::new(v.core,Vec3::new(4.5+0.01*f32::from(slot),151.,6.5),Vec3::ZERO));Carrier::Drop{dim,row:slot as u16}}
            _=>{w.dispensers.inventories.get_mut(&mp).unwrap().slots[slot as usize]=Some(v.core);Carrier::Machine{dim,x:mp.x,y:mp.y,z:mp.z,slot}}
        };assert!(rows.insert(key,v).is_none());
    }
    w.set_drop_records(&drops,&r).unwrap();
    let f=HashMap::new();let c=HashMap::from([(cp,chest)]);let t=HashMap::new();let e=HashMap::new();let a=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let feet=Vec3::new(4.5,151.,5.5);let player=PlayerSave::new(feet,0.,0.,feet,s);
    let native=game_to_bytes_extras(&w,Some(&player),&extras);
    assert_eq!(save_version_of(&native),Some(camaras::VERSION)); // existing QA Omen ID, no new version
    let side=encode_private(&native,&rows,&r).unwrap();let digest=sha256_hex(&side);
    let root=std::env::temp_dir().join(format!("tc-item-component-private-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());let base_path=root.join("private-projection.qa");let row_path=root.join("components.qa");
    std::fs::write(&base_path,&native).unwrap();std::fs::write(&row_path,&side).unwrap();
    for _ in 0..2{
        let b=std::fs::read(&base_path).unwrap();let c=std::fs::read(&row_path).unwrap();
        let reopened=open_private(&b,&c,&digest,&r).unwrap();
        assert_eq!(reopened,rows);assert_eq!(encode_private(&b,&reopened,&r).unwrap(),side);
    }
    assert!(open_private(&native,&[],&digest,&r).is_none());
    let mut changed=native.clone();changed[12]^=1;
    assert!(open_private(&changed,&side,&digest,&r).is_none());
    let mut bad=side.clone();let end=bad.len()-1;bad[end]^=1;
    assert!(open_private(&native,&bad,&sha256_hex(&bad),&r).is_none());
    // Last row is Machine slot5, Omen V, stored amplifier4.
    let mut bad=side[..side.len()-4].to_vec();let i=bad.len()-1;assert_eq!(bad[i],4);bad[i]=5;
    let crc=crc32(&bad);bad.extend(crc.to_le_bytes());
    assert!(open_private(&native,&bad,&sha256_hex(&bad),&r).is_none());
    // A canonical-looking, valid-CRC changed value cannot replace the
    // fixture's independently held digest (even if native bits match).
    let mut forged=side[..side.len()-4].to_vec();let i=forged.len()-1;forged[i]=3;
    let crc=crc32(&forged);forged.extend(crc.to_le_bytes());
    assert!(open_private(&native,&forged,&digest,&r).is_none());
    let mut duplicate=side[..side.len()-4].to_vec();
    let (&path,&value)=rows.iter().next().unwrap();write_row(&mut duplicate,path,value).unwrap();
    let at=MAGIC.len()+64;duplicate[at..at+2].copy_from_slice(&(25u16).to_le_bytes());
    let crc=crc32(&duplicate);duplicate.extend(crc.to_le_bytes());
    assert!(open_private(&native,&duplicate,&sha256_hex(&duplicate),&r).is_none());
    let mut wrong=rows.clone();wrong.insert(Carrier::Unsupported("shulker"),values[0]);
    assert!(encode_private(&native,&wrong,&r).is_none());wrong.remove(&Carrier::Unsupported("shulker"));
    wrong.insert(Carrier::Inventory(35),values[0]);assert!(encode_private(&native,&wrong,&r).is_none());
    let mut wrong=rows.clone();wrong.insert(Carrier::Drop{dim:99,row:0},values[0]);
    assert!(encode_private(&native,&wrong,&r).is_none());
    assert_eq!(std::fs::read(&base_path).unwrap(),native);assert_eq!(std::fs::read(&row_path).unwrap(),side);
    println!("ITEM_COMPONENT_PRIVATE_QA_OK inventory=6 chest=6 drop=6 dpt1=6 rows=24 reopens=2 exact=1 missing_sidecar=1 wrong_native=1 bad_crc=1 invalid_level_crc=1 changed_digest=1 duplicate_crc=1 unsupported=1 wrong_slot=1 wrong_dimension=1 source_unchanged=2 new_dvxl=0");
}
