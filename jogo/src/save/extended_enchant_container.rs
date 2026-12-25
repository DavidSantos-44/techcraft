//! XEN2 native chest/barrel and anvil sidecar. No World clone: only a
//! dimension's container map that carries an extended enchant is copied.
//! XEN1 player claims remain a separately checked inner envelope. Other
//! world contexts (including drops) are still refused, not flattened.
use super::*;
use crate::{extended_enchant::ExtendedEnchantments,item::ItemRegistry};
use super::extended_enchant_player::{valid,core_of,core_digest,digest};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"XEN2");
const HEADER:usize=4+4+4+2+64;
const KEY:usize=16;
const ROW:usize=KEY+8+64;
const CAP:usize=8192;

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
struct Key{dim:u8,kind:u8,xyz:[i32;3],slot:u16}
impl Key{
    fn at(d:Dimension,kind:u8,p:IVec3,slot:u16)->Self{Self{dim:d.id(),kind,xyz:[p.x,p.y,p.z],slot}}
    fn pos(self)->IVec3{IVec3::new(self.xyz[0],self.xyz[1],self.xyz[2])}
    fn encode(self,out:&mut Vec<u8>){out.extend([self.dim,self.kind]);for x in self.xyz{out.extend(x.to_le_bytes());}out.extend(self.slot.to_le_bytes());}
    fn decode(b:&[u8])->Option<Self>{
        let key=Self{dim:b[0],kind:b[1],xyz:std::array::from_fn(|i|i32::from_le_bytes(b[2+i*4..6+i*4].try_into().unwrap())),slot:u16::from_le_bytes(b[14..16].try_into().unwrap())};
        if key.dim>=3{return None;}
        #[cfg(feature="qa-extended-enchant-drop-save")]
        if key.kind==2{return (key.xyz==[0;3]).then_some(key);}
        if !matches!((key.kind,key.slot),(0,0..=26)|(1,0..=1)){return None;}
        Some(key)
    }
}
#[derive(Clone,Debug)]
pub(super) struct Claim{key:Key,extra:ExtendedEnchantments,core:[u8;64]}
#[derive(Default)]
pub(super) struct DimensionProjection{
    chests:Option<HashMap<IVec3,ChestState>>,
    anvils:Option<HashMap<IVec3,AnvilState>>,
    #[cfg(feature="qa-extended-enchant-drop-save")]
    drops:Option<Vec<crate::drops::DroppedItem>>,
}
impl DimensionProjection{
    pub(super) fn extras<'a>(&'a self,e:&'a SaveExtras<'a>)->SaveExtras<'a>{
        SaveExtras{furnaces:e.furnaces,chests:self.chests.as_ref().unwrap_or(e.chests),button_timers:e.button_timers,
            enchanting:e.enchanting,anvils:self.anvils.as_ref().unwrap_or(e.anvils),tech:e.tech,
            village:e.village.as_ref().map(|v|VillageSave{state:v.state,mobs:v.mobs}),endgame:e.endgame,structures:e.structures,brewing:e.brewing,wither:e.wither,beacons:e.beacons}
    }
}
pub(super) struct Projection{dims:[DimensionProjection;3],pub rows:Vec<Claim>}
impl Projection{
    pub fn dim(&self,d:Dimension)->&DimensionProjection{&self.dims[d.id()as usize]}
    #[cfg(feature="qa-extended-enchant-drop-save")]
    pub(super) fn drops(&self,d:Dimension)->Option<&[crate::drops::DroppedItem]>{self.dim(d).drops.as_deref()}
}
fn typed(s:Option<ItemStack>)->bool{s.is_some_and(|s|!s.enchants.extended().is_empty())}
fn chest_has(map:&HashMap<IVec3,ChestState>)->bool{map.values().any(|c|c.slots.into_iter().any(typed))}
fn anvil_has(map:&HashMap<IVec3,AnvilState>)->bool{map.values().any(|a|typed(a.left)||typed(a.right))}
pub(super) fn has_claims(w:&World,e:&SaveExtras,others:&[(&World,&SaveExtras)])->bool{
    #[cfg(feature="qa-extended-enchant-drop-save")]
    if std::iter::once(w).chain(others.iter().map(|(w,_)|*w)).any(|w|w.drop_records().iter().any(|d|typed(Some(d.stack)))){return true;}
    #[cfg(not(feature="qa-extended-enchant-drop-save"))]
    let _=w;
    std::iter::once(e).chain(others.iter().map(|(_,e)|*e)).any(|e|chest_has(e.chests)||anvil_has(e.anvils))
}
fn project_slot(key:Key,slot:&mut Option<ItemStack>,r:&ItemRegistry,out:&mut Vec<Claim>)->Result<(),SaveError>{
    let Some(s)=slot.filter(|&s|typed(Some(s)))else{return Ok(());};
    if !valid(s,r)||out.len()>=CAP{return Err(SaveError::CorruptChunk);}
    let core=core_of(s);out.push(Claim{key,extra:s.enchants.extended(),core:core_digest(core)});*slot=Some(core);Ok(())
}
fn valid_location(w:&World,key:Key)->bool{
    #[cfg(feature="qa-extended-enchant-drop-save")]
    if key.kind==2{return true;}
    let p=key.pos();
    if !w.is_resident(p){return true;} // archived inactive chunk retains native container state
    let id=w.get_block(p);
    match key.kind{
        0=>crate::block::is_chest(id)||crate::barrel::is_barrel(id),
        1=>crate::block::is_anvil(id),
        _=>false
    }
}
pub(super) fn project(w:&World,e:&SaveExtras,others:&[(&World,&SaveExtras)])->Result<Projection,SaveError>{
    let r=ItemRegistry::new();let mut p=Projection{dims:std::array::from_fn(|_|DimensionProjection::default()),rows:Vec::new()};
    let mut seen=[false;3];
    for (w,e) in std::iter::once((w,e)).chain(others.iter().copied()){
        let dim=w.dimension;let id=dim.id()as usize;
        if std::mem::replace(&mut seen[id],true){return Err(SaveError::CorruptChunk);}
        let d=&mut p.dims[id];
        if chest_has(e.chests){
            let mut map=e.chests.clone();
            for (&pos,c) in &mut map{
                for (i,s) in c.slots.iter_mut().enumerate(){
                    if !typed(*s){continue;}
                    let k=Key::at(dim,0,pos,i as u16);
                    if !valid_location(w,k){return Err(SaveError::CorruptChunk);}project_slot(k,s,&r,&mut p.rows)?;
                }
            }
            d.chests=Some(map);
        }
        #[cfg(feature="qa-extended-enchant-drop-save")]
        if w.drop_records().iter().any(|d|typed(Some(d.stack))){
            let mut rows=w.drop_records().to_vec();
            for (i,drop) in rows.iter_mut().enumerate(){
                let s=drop.stack;if !typed(Some(s)){continue;}
                if !valid_ground_stack(s,&r)||p.rows.len()>=CAP{return Err(SaveError::CorruptChunk);}
                let key=Key::at(dim,2,IVec3::new(0,0,0),u16::try_from(i).map_err(|_|SaveError::CorruptChunk)?);
                let extra=s.enchants.extended();drop.stack=core_of(s);
                p.rows.push(Claim{key,extra,core:ground_digest(drop)});
            }
            crate::drops::validate_archive(&rows,&r).map_err(|_|SaveError::CorruptChunk)?;
            d.drops=Some(rows);
        }
        if anvil_has(e.anvils){
            let mut map=e.anvils.clone();
            for (&pos,a) in &mut map{
                for (i,s) in [&mut a.left,&mut a.right].into_iter().enumerate(){
                    if !typed(*s){continue;}
                    let k=Key::at(dim,1,pos,i as u16);
                    if !valid_location(w,k){return Err(SaveError::CorruptChunk);}project_slot(k,s,&r,&mut p.rows)?;
                }
            }
            d.anvils=Some(map);
        }
    }
    p.rows.sort_unstable_by_key(|r|r.key);if p.rows.windows(2).any(|w|w[0].key==w[1].key){return Err(SaveError::CorruptChunk);}
    Ok(p)
}
pub(super) fn wrap(inner:Vec<u8>,rows:&[Claim])->Result<Vec<u8>,SaveError>{
    if inner.is_empty()||save_version_of(&inner).is_none_or(|v|v==VERSION)||rows.is_empty()||rows.len()>CAP||rows.windows(2).any(|v|v[0].key>=v[1].key){return Err(SaveError::CorruptChunk);}
    let size=u32::try_from(inner.len()).map_err(|_|SaveError::CorruptChunk)?;
    let mut out=Vec::with_capacity(HEADER+inner.len()+rows.len()*ROW+4);
    out.extend_from_slice(MAGIC);out.extend(VERSION.to_le_bytes());out.extend(size.to_le_bytes());out.extend((rows.len()as u16).to_le_bytes());out.extend(digest(&inner));out.extend(inner);
    for row in rows{row.key.encode(&mut out);out.extend(row.extra.encode());out.extend(row.core);}
    out.extend(crc32(&out).to_le_bytes());Ok(out)
}
#[cfg(feature="qa-extended-enchant-drop-save")]
pub(super) fn valid_ground_stack(s:ItemStack,r:&ItemRegistry)->bool{
    // Trim-bearing dropped equipment is still refused until the native
    // trim/ground validators participate in this projection.
    s.trim.is_none()&&valid(s,r)
}
#[cfg(feature="qa-extended-enchant-drop-save")]
fn ground_digest(d:&crate::drops::DroppedItem)->[u8;64]{let mut b=Vec::with_capacity(80);write_drop(&mut b,d);digest(&b)}
fn restore_slot(slot:&mut Option<ItemStack>,extra:ExtendedEnchantments,hash:&[u8],r:&ItemRegistry)->Result<(),SaveError>{
    let core=slot.ok_or(SaveError::CorruptChunk)?;
    if typed(Some(core))||!crate::item::persistable_stack(core,r)||core_digest(core)!=hash{return Err(SaveError::CorruptChunk);}
    let enchants=core.enchants.restore_extended(extra).ok_or(SaveError::CorruptChunk)?;
    let stack=ItemStack{enchants,..core};if !valid(stack,r){return Err(SaveError::CorruptChunk);}*slot=Some(stack);Ok(())
}
pub(super) fn open(data:&[u8])->Result<SaveGame,SaveError>{
    if data.len()<HEADER+ROW+4||save_version_of(data)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let end=data.len()-4;if crc32(&data[..end]).to_le_bytes()!=data[end..]{return Err(SaveError::ChecksumMismatch);}
    let size=u32::from_le_bytes(data[8..12].try_into().unwrap())as usize;let count=u16::from_le_bytes(data[12..14].try_into().unwrap())as usize;
    if count==0||count>CAP{return Err(SaveError::CorruptChunk);}
    let inner_end=HEADER.checked_add(size).ok_or(SaveError::CorruptChunk)?;
    if inner_end.checked_add(count*ROW)!=Some(end){return Err(SaveError::CorruptChunk);}
    let inner=&data[HEADER..inner_end];if save_version_of(inner).is_none_or(|v|v==VERSION)||digest(inner)!=data[14..HEADER]{return Err(SaveError::CorruptChunk);}
    let mut g=game_from_bytes(inner)?;let r=ItemRegistry::new();let mut last=None;
    for row in data[inner_end..end].chunks_exact(ROW){
        let key=Key::decode(&row[..KEY]).ok_or(SaveError::CorruptChunk)?;
        if last.is_some_and(|v|v>=key){return Err(SaveError::CorruptChunk);}last=Some(key);
        let extra=ExtendedEnchantments::decode(row[KEY..KEY+8].try_into().unwrap()).ok_or(SaveError::CorruptChunk)?;
        let (w,chests,anvils)=if g.world.dimension.id()==key.dim{(&mut g.world,&mut g.chests,&mut g.anvils)}else{
            let d=g.others.iter_mut().find(|d|d.world.dimension.id()==key.dim).ok_or(SaveError::CorruptChunk)?;
            (&mut d.world,&mut d.chests,&mut d.anvils)
        };
        if !valid_location(w,key){return Err(SaveError::CorruptChunk);}
        #[cfg(feature="qa-extended-enchant-drop-save")]
        if key.kind==2{
            let drop=w.extended_drop_rows_mut().get_mut(key.slot as usize).ok_or(SaveError::CorruptChunk)?;
            let s=drop.stack;
            if typed(Some(s))||!crate::item::persistable_stack(s,&r)||ground_digest(drop)!=row[KEY+8..ROW]{return Err(SaveError::CorruptChunk);}
            let enchants=s.enchants.restore_extended(extra).ok_or(SaveError::CorruptChunk)?;
            let stack=ItemStack{enchants,..s};if !valid_ground_stack(stack,&r){return Err(SaveError::CorruptChunk);}drop.stack=stack;
            continue;
        }
        let slot=match key.kind{
            0=>chests.get_mut(&key.pos()).and_then(|c|c.slots.get_mut(key.slot as usize)),
            1=>anvils.get_mut(&key.pos()).map(|a|if key.slot==0{&mut a.left}else{&mut a.right}),
            _=>None,
        }.ok_or(SaveError::CorruptChunk)?;
        restore_slot(slot,extra,&row[KEY+8..ROW],&r)?;
    }
    g.versao=VERSION;Ok(g)
}

#[cfg(test)]
fn fixture(r:&ItemRegistry,id:ItemId)->ItemStack{
    let mut s=ItemStack::new(r,id,1);
    let mut extra=ExtendedEnchantments::EMPTY;extra.set(crate::extended_enchant::ExtendedKind::Mending,1);
    s.enchants.set_extended_fixture(extra);s
}
#[cfg(test)]
#[test]
fn extended_enchant_container_save_dimension_chests_anvil_and_strict_keys(){
    use crate::item::{ITEM_DIAMOND_PICKAXE,ITEM_IRON_BOOTS,ITEM_ENCHANTED_BOOK};
    let r=ItemRegistry::new();let mut w=World::new(73);let mut nether=World::new_dimension(73,Dimension::Infernal);
    let at=IVec3::new(4,150,8);let av=IVec3::new(5,150,8);let np=IVec3::new(-4,80,14);
    w.set_block_quiet(at,crate::block::CHEST);w.set_block_quiet(av,crate::block::ANVIL);nether.set_block_quiet(np,crate::block::CHEST);
    let mut pick=fixture(&r,ITEM_DIAMOND_PICKAXE);pick.durability=Some(700);let boots=fixture(&r,ITEM_IRON_BOOTS);let book=fixture(&r,ITEM_ENCHANTED_BOOK);
    let mut c=ChestState::new();c.slots[5]=Some(pick);
    let mut nc=ChestState::new();nc.slots[26]=Some(boots);
    let ch=HashMap::from([(at,c)]);let nch=HashMap::from([(np,nc)]);
    let avs=HashMap::from([(av,AnvilState{left:Some(pick),right:Some(book),rename:String::new()})]);let na=HashMap::new();
    let (f,b,e)=(HashMap::new(),HashMap::new(),HashMap::new());
    let active=SaveExtras{furnaces:&f,chests:&ch,button_timers:&b,enchanting:&e,anvils:&avs,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let inactive=SaveExtras{furnaces:&f,chests:&nch,button_timers:&b,enchanting:&e,anvils:&na,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let mut sv=crate::survival::SurvivalState::new();sv.inventory.slots[0]=Some(book);
    let p=PlayerSave::new(Vec3::new(7.5,150.,8.5),0.,0.,Vec3::new(7.5,150.,8.5),sv);
    let others=[(&nether,&inactive)];
    let projected=project(&w,&active,&others).unwrap();assert_eq!(projected.rows.len(),4);
    let a=projected.dim(w.dimension).extras(&active);let n=projected.dim(nether.dimension).extras(&inactive);
    let inner=game_to_bytes_dimensions(73,&w,Some(&p),&a,&[(&nether,&n)]);
    assert_eq!(save_version_of(&inner),Some(super::extended_enchant_player::VERSION));
    let b=game_to_bytes_dimensions(73,&w,Some(&p),&active,&others);assert_eq!(save_version_of(&b),Some(VERSION));assert_eq!(&b[HEADER..HEADER+inner.len()],inner.as_slice());
    let g=game_from_bytes(&b).unwrap();assert_eq!(g.player.unwrap().survival.inventory.slots[0],Some(book));
    assert_eq!(g.chests[&at].slots[5],Some(pick));assert_eq!((g.anvils[&av].left,g.anvils[&av].right),(Some(pick),Some(book)));
    assert_eq!(g.others.iter().find(|d|d.world.dimension==Dimension::Infernal).unwrap().chests[&np].slots[26],Some(boots));
    let first=HEADER+inner.len();
    for case in 0..6{
        let mut bad=b.clone();match case{
            0=>bad[first]=255,
            1=>bad[first+1]=9,
            2=>bad[first+14]=99,
            3=>{let key=bad[first..first+KEY].to_vec();bad[first+ROW..first+ROW+KEY].copy_from_slice(&key);},
            4=>bad[first+KEY+7]|=0x80,
            _=>bad[first+KEY+8]^=1,
        }
        let end=bad.len()-4;let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err(),"forgery {case}");
    }
    // Unsupported container remains explicit refusal rather than a dropped claim.
    let mut unsupported=crate::enchant::EnchantingState::new();unsupported.item=Some(book);
    let enc=HashMap::from([(IVec3::new(7,150,7),unsupported)]);
    let invalid=SaveExtras{enchanting:&enc,..active};
    assert!(game_to_bytes_dimensions(73,&w,Some(&p),&invalid,&others).is_empty());
    if let Some(path)=std::env::var_os("TECHCRAFT_XEN2_WITNESS"){std::fs::write(path,&b).unwrap();}
    println!("EXTENDED_ENCHANT_CONTAINER_SAVE_OK active_chest=1 inactive_chest=1 anvil_slots=2 player_nested=1 exact_inner=1 crc_valid_forgeries=6 unsupported_refused=1");
}

#[cfg(all(test,feature="qa-extended-enchant-drop-save"))]
#[test]
fn extended_enchant_drop_save_native_active_inactive_ground_state_exact_and_refusals(){
    use crate::{item::{ITEM_DIAMOND_PICKAXE,ITEM_ENCHANTED_BOOK},drops::DroppedItem};
    let r=ItemRegistry::new();let mut w=World::new(73);let mut n=World::new_dimension(73,Dimension::Infernal);
    let mut pick=fixture(&r,ITEM_DIAMOND_PICKAXE);pick.durability=Some(500);let book=fixture(&r,ITEM_ENCHANTED_BOOK);
    let mut a=DroppedItem::new(pick,Vec3::new(7.25,150.75,-3.5),Vec3::new(0.25,0.5,-0.5));a.age=27.25;a.pickup_delay=0.75;
    let mut b=DroppedItem::new(book,Vec3::new(-5.75,79.5,3.5),Vec3::new(0.,1.25,0.5));b.age=19.5;b.pickup_delay=0.2;
    let mut c=b;c.pos.x+=2.;c.age+=0.5;
    w.set_drop_records(&[a],&r).unwrap();n.set_drop_records(&[b,c],&r).unwrap();
    let(f,ch,bt,e,av)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&bt,enchanting:&e,anvils:&av,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let p=crate::survival::SurvivalState::new();let pos=Vec3::new(7.5,150.,8.5);let p=PlayerSave::new(pos,0.,0.,pos,p);
    let data=game_to_bytes_dimensions(73,&w,Some(&p),&extras,&[(&n,&extras)]);assert_eq!(save_version_of(&data),Some(VERSION));
    // Construct independent native legacy worlds with only the metadata
    // removed. Ground positions, velocities and age/pickup ticks exact.
    let mut w0=World::new(73);let mut n0=World::new_dimension(73,Dimension::Infernal);
    let strip=|mut d:DroppedItem|{d.stack=core_of(d.stack);d};
    w0.set_drop_records(&[strip(a)],&r).unwrap();n0.set_drop_records(&[strip(b),strip(c)],&r).unwrap();
    let inner=game_to_bytes_dimensions(73,&w0,Some(&p),&extras,&[(&n0,&extras)]);assert_eq!(&data[HEADER..HEADER+inner.len()],inner.as_slice());
    let game=game_from_bytes(&data).unwrap();assert_eq!(game.world.drop_records(),&[a]);assert_eq!(game.others.iter().find(|d|d.world.dimension==Dimension::Infernal).unwrap().world.drop_records(),&[b,c]);
    let first=HEADER+inner.len();
    for case in 0..5{
        let mut bad=data.clone();
        match case{
            0=>bad[first+2]=1, // noncanonical ground key position
            1=>bad[first+14]=5, // wrong row index
            2=>bad[first+1]=1, // forged anvil key
            3=>bad[first+KEY+7]|=0x80,
            _=>{let hash=bad[first+ROW+KEY+8..first+2*ROW].to_vec();bad[first+KEY+8..first+ROW].copy_from_slice(&hash);}
        }
        let e=bad.len()-4;let crc=crc32(&bad[..e]).to_le_bytes();bad[e..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err(),"forgery {case}");
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_XEN2_DROP_WITNESS"){std::fs::write(path,&data).unwrap();}
    println!("EXTENDED_ENCHANT_DROP_SAVE_OK active=1 inactive=2 identical_core_different_ground=1 exact_inner=1 crc_valid_forgeries=5");
}

#[cfg(all(test,feature="qa-mending-native-rod-save"))]
#[test]
fn mending_native_rod_save_world_chest_and_ground_exact(){
    use crate::{item::ITEM_FISHING_ROD,enchant::Enchantment,extended_enchant::ExtendedKind,drops::DroppedItem};
    let r=ItemRegistry::new();let mut s=fixture(&r,ITEM_FISHING_ROD);let mut ext=s.enchants.extended();ext.set(ExtendedKind::LuckOfTheSea,3);ext.set(ExtendedKind::Lure,2);s.enchants.set_extended_fixture(ext);s.enchants.set(Enchantment::Unbreaking,3);s.durability=Some(5);
    let mut w=World::new(73);let at=IVec3::new(4,150,8);w.set_block_quiet(at,crate::block::CHEST);
    let mut c=ChestState::new();c.slots[4]=Some(s);let ch=HashMap::from([(at,c)]);
    let mut ground=DroppedItem::new(s,Vec3::new(7.25,150.75,-3.5),Vec3::new(0.25,0.5,-0.5));ground.age=27.25;ground.pickup_delay=0.75;
    w.set_drop_records(&[ground],&r).unwrap();
    let(f,bt,e,av)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&bt,enchanting:&e,anvils:&av,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let mut p=crate::survival::SurvivalState::new();p.inventory.slots[4]=Some(s);let pos=Vec3::new(7.5,150.,8.5);let p=PlayerSave::new(pos,0.,0.,pos,p);
    let data=game_to_bytes_dimensions(73,&w,Some(&p),&extras,&[]);assert_eq!(save_version_of(&data),Some(VERSION));
    let game=game_from_bytes(&data).unwrap();assert_eq!(game.world.drop_records(),&[ground]);assert_eq!(game.chests[&at].slots[4],Some(s));assert_eq!(game.player.unwrap(),p);
    // Exact mixed metadata survives native pickup and repairing the selected
    // rod. Only the durability changes; the enchantment set is unchanged.
    let mut slots=[Some(s),None,None,None,None,None];let out=crate::mending::repair_orb(3,&mut slots,&r,||0).unwrap();assert_eq!(out.xp_remaining,0);assert_eq!(slots[0].unwrap().durability,Some(11));assert_eq!(slots[0].unwrap().enchants,s.enchants);
    println!("MENDING_NATIVE_ROD_SAVE_WORLD_EXACT chest=1 ground=1 player=1 repair=6 all_metadata=1");
}
