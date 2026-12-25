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
        if key.dim>=3||!matches!((key.kind,key.slot),(0,0..=26)|(1,0..=1)){return None;}
        Some(key)
    }
}
#[derive(Clone,Debug)]
pub(super) struct Claim{key:Key,extra:ExtendedEnchantments,core:[u8;64]}
#[derive(Default)]
pub(super) struct DimensionProjection{
    chests:Option<HashMap<IVec3,ChestState>>,
    anvils:Option<HashMap<IVec3,AnvilState>>,
}
impl DimensionProjection{
    pub(super) fn extras<'a>(&'a self,e:&'a SaveExtras<'a>)->SaveExtras<'a>{
        SaveExtras{furnaces:e.furnaces,chests:self.chests.as_ref().unwrap_or(e.chests),button_timers:e.button_timers,
            enchanting:e.enchanting,anvils:self.anvils.as_ref().unwrap_or(e.anvils),tech:e.tech,
            village:e.village.as_ref().map(|v|VillageSave{state:v.state,mobs:v.mobs}),endgame:e.endgame,structures:e.structures,brewing:e.brewing,wither:e.wither,beacons:e.beacons}
    }
}
pub(super) struct Projection{dims:[DimensionProjection;3],pub rows:Vec<Claim>}
impl Projection{pub fn dim(&self,d:Dimension)->&DimensionProjection{&self.dims[d.id()as usize]}}
fn typed(s:Option<ItemStack>)->bool{s.is_some_and(|s|!s.enchants.extended().is_empty())}
fn chest_has(map:&HashMap<IVec3,ChestState>)->bool{map.values().any(|c|c.slots.into_iter().any(typed))}
fn anvil_has(map:&HashMap<IVec3,AnvilState>)->bool{map.values().any(|a|typed(a.left)||typed(a.right))}
pub(super) fn has_claims(e:&SaveExtras,others:&[(&World,&SaveExtras)])->bool{
    std::iter::once(e).chain(others.iter().map(|(_,e)|*e)).any(|e|chest_has(e.chests)||anvil_has(e.anvils))
}
fn project_slot(key:Key,slot:&mut Option<ItemStack>,r:&ItemRegistry,out:&mut Vec<Claim>)->Result<(),SaveError>{
    let Some(s)=slot.filter(|&s|typed(Some(s)))else{return Ok(());};
    if !valid(s,r)||out.len()>=CAP{return Err(SaveError::CorruptChunk);}
    let core=core_of(s);out.push(Claim{key,extra:s.enchants.extended(),core:core_digest(core)});*slot=Some(core);Ok(())
}
fn valid_location(w:&World,key:Key)->bool{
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
        let (w,chests,anvils)=if g.world.dimension.id()==key.dim{(&g.world,&mut g.chests,&mut g.anvils)}else{
            let d=g.others.iter_mut().find(|d|d.world.dimension.id()==key.dim).ok_or(SaveError::CorruptChunk)?;
            (&d.world,&mut d.chests,&mut d.anvils)
        };
        if !valid_location(w,key){return Err(SaveError::CorruptChunk);}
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
