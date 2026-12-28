//! Cow-only authority schema probe. No App route; private fixture gate.
use super::*;
use crate::{farm_save::{self,FarmExtra,FarmRecord},mobs::MobKind};
use std::cell::Cell;
thread_local!{static FIXTURE:Cell<bool>=const{Cell::new(false)};static INNER:Cell<bool>=const{Cell::new(false)};}
pub(crate) const VERSION:u32=u32::from_le_bytes(*b"NEO1");
const FOOTER:&[u8;4]=b"NEO2";
const MAX_CLAIMS:usize=3*farm_save::CAP;
pub(crate) fn fixture_access()->bool{FIXTURE.with(Cell::get)}
pub(crate) fn decoding_inner()->bool{INNER.with(Cell::get)}
struct Flag(&'static std::thread::LocalKey<Cell<bool>>);
impl Drop for Flag{fn drop(&mut self){self.0.with(|v|v.set(false));}}
fn begin(key:&'static std::thread::LocalKey<Cell<bool>>)->Result<Flag,SaveError>{
    if key.with(|v|v.replace(true)){return Err(SaveError::CorruptChunk)}Ok(Flag(key))
}
#[cfg(any(test,feature="qa-normal-cow-playable-room"))]
fn fixture()->Result<Flag,SaveError>{begin(&FIXTURE)}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
struct Claim{token:u64,dimension:u8,id:u64}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Ledger{instance:u128,highwater:u64,claims:Vec<Claim>,
    #[cfg(feature="qa-normal-egg-pending-stock")] pending:Option<PendingStock>,
}
#[cfg(feature="qa-normal-egg-pending-stock")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct PendingStock{holder:u8,slot:u8}
#[cfg(feature="qa-normal-egg-pending-stock")]
impl PendingStock{
    const ONE:Self=Self{holder:1,slot:0};
    fn stack()->ItemStack{ItemStack::new(&ItemRegistry::new(),crate::spawn_egg::COW,1)}
    fn slot_bytes()->Vec<u8>{let mut out=Vec::new();write_slot(&mut out,Some(Self::stack()));out}
}
#[cfg(feature="qa-normal-egg-pending-stock")]
thread_local!{static PENDING_READ:Cell<Option<u128>>=const{Cell::new(None)};static PENDING_WRITE:Cell<Option<u128>>=const{Cell::new(None)};}
#[cfg(feature="qa-normal-egg-pending-stock")]
pub(super) struct PendingGuard(&'static std::thread::LocalKey<Cell<Option<u128>>>);
#[cfg(feature="qa-normal-egg-pending-stock")]
impl Drop for PendingGuard{fn drop(&mut self){self.0.with(|v|v.set(None));}}
#[cfg(feature="qa-normal-egg-pending-stock")]
fn begin_pending(key:&'static std::thread::LocalKey<Cell<Option<u128>>>,instance:u128)->Result<PendingGuard,SaveError>{
    if !fixture_access()||instance==0||key.with(|v|v.get().is_some()){return Err(SaveError::CorruptChunk)}
    key.with(|v|v.set(Some(instance)));Ok(PendingGuard(key))
}
#[cfg(feature="qa-normal-egg-pending-stock")]
pub(super) fn pending_write_instance()->Option<u128>{if fixture_access(){PENDING_WRITE.with(Cell::get)}else{None}}
#[cfg(feature="qa-normal-egg-pending-stock")]
pub(super) fn exact_pending_inner(g:&SaveGame)->bool{
    if !fixture_access()||!decoding_inner(){return false}
    let Some(instance)=PENDING_READ.with(Cell::get)else{return false};
    let Some(w)=std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)).find(|w|w.dimension==Dimension::Overworld)else{return false};
    let Ok((rows,anchor,size))=farm_save::decode_normal(w.farm_archive())else{return false};
    rows.is_empty()&&anchor==Some(instance)&&size==w.farm_archive().len()
        &&super::spawn_egg_profile::exact_pending_stock(g,PendingStock::stack())
}
#[cfg(feature="qa-normal-egg-pending-stock")]
pub(crate) fn pending_world_eligible(w:&World,t:&TechState)->bool{super::spawn_egg_profile::pending_world_empty(w)&&super::spawn_egg_profile::pending_tech_empty(t)}
impl Ledger{
    fn validate(&self)->Result<(),SaveError>{
        if crate::normal_egg_origin_core::Instance::from_observed(self.instance).is_none()||self.claims.len()>MAX_CLAIMS{return Err(SaveError::CorruptChunk)}
        #[cfg(feature="qa-normal-egg-pending-stock")]
        if self.pending.is_some_and(|p|p!=PendingStock::ONE||self.highwater!=0||!self.claims.is_empty()){return Err(SaveError::CorruptChunk)}
        let mut ids=std::collections::BTreeSet::new();let mut prior=0;
        for c in &self.claims{
            if c.token<=prior||c.token>self.highwater||c.id==0||c.id&1==0||c.id>u64::MAX>>1
                ||Dimension::from_id(c.dimension).is_none()||!ids.insert(c.id){return Err(SaveError::CorruptChunk)}
            prior=c.token;
        }
        Ok(())
    }
    fn bytes(&self)->Result<Vec<u8>,SaveError>{
        self.validate()?;
        let mut out=Vec::with_capacity(26+17*self.claims.len());
        out.extend(self.instance.to_le_bytes());out.extend(self.highwater.to_le_bytes());
        out.extend((self.claims.len() as u16).to_le_bytes());
        for c in &self.claims{out.extend(c.token.to_le_bytes());out.push(c.dimension);out.extend(c.id.to_le_bytes());}
        #[cfg(feature="qa-normal-egg-pending-stock")]
        if let Some(p)=self.pending{let slot=PendingStock::slot_bytes();out.push(p.holder);out.push(p.slot);out.extend((slot.len() as u16).to_le_bytes());out.extend(slot);}
        Ok(out)
    }
    fn from_bytes(data:&[u8])->Result<Self,SaveError>{
        let mut r=Reader{data,at:0};
        let instance=u128::from_le_bytes(r.take(16)?.try_into().unwrap());
        let highwater=u64::from_le_bytes(r.take(8)?.try_into().unwrap());
        let n=r.u16()? as usize;if n>MAX_CLAIMS||data.len()<26+17*n{return Err(SaveError::CorruptChunk)}
        #[cfg(not(feature="qa-normal-egg-pending-stock"))]
        if data.len()!=26+17*n{return Err(SaveError::CorruptChunk)}
        let mut claims=Vec::with_capacity(n);
        for _ in 0..n{let token=u64::from_le_bytes(r.take(8)?.try_into().unwrap());let dimension=r.u8()?;let id=u64::from_le_bytes(r.take(8)?.try_into().unwrap());
            claims.push(Claim{token,dimension,id})}
        #[cfg(feature="qa-normal-egg-pending-stock")]
        let pending=if r.at==data.len(){None}else{
            let holder=r.u8()?;let slot=r.u8()?;let n=r.u16()? as usize;
            let expected=PendingStock::slot_bytes();
            if n!=expected.len()||r.take(n)?!=expected.as_slice()||r.at!=data.len(){return Err(SaveError::CorruptChunk)}
            Some(PendingStock{holder,slot})
        };
        let v=Self{instance,highwater,claims,#[cfg(feature="qa-normal-egg-pending-stock")] pending};v.validate()?;Ok(v)
    }
}
pub(crate) fn has_schema(g:&SaveGame)->bool{
    std::iter::once(&g.world).chain(g.others.iter().map(|s|&s.world)).any(|w|farm_save::normal_header(w.farm_archive()))
}
fn validate(g:&SaveGame,ledger:&Ledger)->Result<(),SaveError>{
    ledger.validate()?;
    if g.player.is_none()||g.ecossistema.is_some(){return Err(SaveError::CorruptChunk)}
    #[cfg(feature="qa-normal-egg-pending-stock")]
    if ledger.pending.is_some()&&!super::spawn_egg_profile::exact_pending_stock(g,PendingStock::stack()){return Err(SaveError::CorruptChunk)}
    #[cfg(feature="qa-normal-egg-pending-stock")]
    if ledger.pending.is_none()&&super::spawn_egg_profile::has_claims(g){return Err(SaveError::CorruptChunk)}
    validate_body_rows(g,ledger)
}
// Shared exact native body projection; no change to existing NEO1
// pending-stock rules or FARM format.
fn validate_body_rows(g:&SaveGame,ledger:&Ledger)->Result<(),SaveError>{
    let mut dimensions=std::collections::BTreeSet::new();
    let mut native_ids=std::collections::BTreeSet::new();let mut found=Vec::new();
    let mut anchor_count=0;
    for w in std::iter::once(&g.world).chain(g.others.iter().map(|s|&s.world)){
        if !dimensions.insert(w.dimension.id())||w.seed!=w.dimension.seed_for(g.base_seed){return Err(SaveError::CorruptChunk)}
        if farm_save::normal_header(w.farm_archive()){
            let (rows,anchor,size)=farm_save::decode_normal(w.farm_archive()).map_err(|_|SaveError::CorruptChunk)?;
            if size!=w.farm_archive().len(){return Err(SaveError::CorruptChunk)}
            if let Some(instance)=anchor{
                if w.dimension!=Dimension::Overworld||instance!=ledger.instance{return Err(SaveError::CorruptChunk)}
                anchor_count+=1
            }
            for row in rows{
                if !native_ids.insert(row.id){return Err(SaveError::CorruptChunk)}
                if let Some(FarmExtra::NormalEggCow{instance,token})=row.extra{
                    if instance!=ledger.instance||row.kind!=MobKind::Cow{return Err(SaveError::CorruptChunk)}
                    found.push(Claim{token,dimension:w.dimension.id(),id:row.id});
                }
            }
        }else{
            for row in w.farm_records(){if !native_ids.insert(row.id){return Err(SaveError::CorruptChunk)}}
        }
    }
    found.sort_unstable();
    if anchor_count!=1||dimensions.len()!=3||found!=ledger.claims{return Err(SaveError::CorruptChunk)}
    Ok(())
}
fn split(data:&[u8])->Result<(Vec<u8>,Ledger),SaveError>{
    if save_version_of(data)!=Some(VERSION)||data.len()<8+4+12+26{return Err(SaveError::CorruptChunk)}
    let (body,check)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(check.try_into().unwrap()){return Err(SaveError::ChecksumMismatch)}
    let foot=body.len()-12;if &body[foot+8..]!=FOOTER{return Err(SaveError::CorruptChunk)}
    let len=u32::from_le_bytes(body[foot..foot+4].try_into().unwrap())as usize;
    let version=u32::from_le_bytes(body[foot+4..foot+8].try_into().unwrap());
    if version==VERSION||!(26..=26+17*MAX_CLAIMS).contains(&len){return Err(SaveError::CorruptChunk)}
    let start=foot.checked_sub(len).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let ledger=Ledger::from_bytes(&body[start..foot])?;
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&version.to_le_bytes());
    let check=crc32(&base);base.extend(check.to_le_bytes());Ok((base,ledger))
}
fn raw_wrap(base:&[u8],ledger:&Ledger)->Result<Vec<u8>,SaveError>{
    let old=save_version_of(base).filter(|&v|v!=VERSION).ok_or(SaveError::CorruptChunk)?;
    if base.len()<12||crc32(&base[..base.len()-4])!=u32::from_le_bytes(base[base.len()-4..].try_into().unwrap()){return Err(SaveError::CorruptChunk)}
    let payload=ledger.bytes()?;
    let mut out=base[..base.len()-4].to_vec();out[4..8].copy_from_slice(&VERSION.to_le_bytes());
    out.extend(&payload);out.extend((payload.len() as u32).to_le_bytes());out.extend(old.to_le_bytes());out.extend(FOOTER);
    let check=crc32(&out);out.extend(check.to_le_bytes());Ok(out)
}
fn read_owned(data:&[u8])->Result<(SaveGame,Ledger),SaveError>{
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    if finalized::scope_instance().is_some(){return Err(SaveError::CorruptChunk)}
    if !fixture_access()||decoding_inner(){return Err(SaveError::CorruptChunk)}
    let (base,ledger)=split(data)?;
    let _inner=begin(&INNER)?;
    #[cfg(feature="qa-normal-egg-pending-stock")]
    let _pending=if ledger.pending.is_some(){Some(begin_pending(&PENDING_READ,ledger.instance)?)}else{None};
    let mut g=game_from_bytes(&base)?;validate(&g,&ledger)?;
    if raw_wrap(&base,&ledger)?!=data{return Err(SaveError::CorruptChunk)}
    g.versao=VERSION;Ok((g,ledger))
}
pub(crate) fn decode(data:&[u8])->Result<SaveGame,SaveError>{
    let (g,l)=read_owned(data)?;
    #[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
    if app_fixture_active()&&app_fixture_instance()!=Some(l.instance){return Err(SaveError::CorruptChunk)}
    #[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-pending-stock"))]
    if app_fixture_active()&&app_fixture_pending_mode()&&l.highwater==0&&l.pending.is_none(){return Err(SaveError::CorruptChunk)}
    Ok(g)
}
#[cfg(any(test,feature="qa-normal-cow-playable-room"))]
fn wrap(base:&[u8],ledger:&Ledger)->Result<Vec<u8>,SaveError>{
    let out=raw_wrap(base,ledger)?;read_owned(&out)?;Ok(out)
}
#[cfg(any(test,feature="qa-normal-cow-playable-room"))]
fn persist(path:&Path,base:&[u8],ledger:&Ledger)->Result<(),SaveError>{
    let bytes=wrap(base,ledger)?;
    checked_save_write_in_scope(path,&bytes,&[VERSION])
}

#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
use crate::normal_egg_origin_core as origin;
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
struct AppFixture{path:std::path::PathBuf,instance:u128,ledger:Option<Ledger>,
    #[cfg(feature="qa-normal-egg-pending-stock")] pending_mode:bool,
    #[cfg(feature="qa-normal-cow-playable-room")] playable:bool,
}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
thread_local!{static APP_FIXTURE:std::cell::RefCell<Option<AppFixture>>=const{std::cell::RefCell::new(None)};}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
pub(crate) struct AppFixtureGuard{_flag:Flag}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
impl Drop for AppFixtureGuard{fn drop(&mut self){APP_FIXTURE.with(|v|*v.borrow_mut()=None);}}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
fn begin_app_fixture_internal(path:&Path,instance:u128)->Result<AppFixtureGuard,SaveError>{
    let _flag=fixture()?;
    if instance==0||!path.is_absolute()||!path.is_file(){return Err(SaveError::CorruptChunk)}
    let path=path.canonicalize()?;
    APP_FIXTURE.with(|v|*v.borrow_mut()=Some(AppFixture{path,instance,ledger:None,#[cfg(feature="qa-normal-egg-pending-stock")] pending_mode:false,
        #[cfg(feature="qa-normal-cow-playable-room")] playable:false}));
    Ok(AppFixtureGuard{_flag})
}
#[cfg(all(test,feature="qa-normal-egg-cow-fixture"))]
pub(crate) fn begin_app_fixture(path:&Path,instance:u128)->Result<AppFixtureGuard,SaveError>{begin_app_fixture_internal(path,instance)}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
pub(crate) fn app_fixture_active()->bool{fixture_access()&&APP_FIXTURE.with(|v|v.borrow().is_some())}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
pub(crate) fn app_fixture_instance()->Option<u128>{APP_FIXTURE.with(|v|v.borrow().as_ref().map(|s|s.instance))}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
pub(crate) fn app_fixture_owns(path:&Path)->bool{
    app_fixture_active()&&path.canonicalize().ok().is_some_and(|path|APP_FIXTURE.with(|v|v.borrow().as_ref().is_some_and(|s|s.path==path)))
}
pub(crate) fn header(path:&Path)->bool{
    let Ok(mut f)=std::fs::File::open(path)else{return false};let mut raw=[0u8;8];
    std::io::Read::read_exact(&mut f,&mut raw).is_ok()&&save_version_of(&raw)==Some(VERSION)
}
#[cfg(all(test,feature="qa-normal-egg-pending-stock"))]
pub(crate) fn begin_pending_app_fixture(path:&Path,instance:u128)->Result<AppFixtureGuard,SaveError>{
    let scope=begin_app_fixture(path,instance)?;
    APP_FIXTURE.with(|v|v.borrow_mut().as_mut().unwrap().pending_mode=true);Ok(scope)
}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-pending-stock"))]
pub(crate) fn app_fixture_pending_mode()->bool{APP_FIXTURE.with(|v|v.borrow().as_ref().is_some_and(|s|s.pending_mode))}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-pending-stock"))]
pub(super) fn app_fixture_pending_writer(path:&Path)->Result<Option<PendingGuard>,SaveError>{
    if !app_fixture_active(){return Ok(None)}
    if !app_fixture_owns(path){return Err(SaveError::CorruptChunk)}
    let instance=APP_FIXTURE.with(|v|v.borrow().as_ref().and_then(|s|s.ledger.as_ref()).and_then(|l|l.pending.map(|_|l.instance)));
    instance.map(|i|begin_pending(&PENDING_WRITE,i)).transpose()
}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
pub(crate) fn app_fixture_read(path:&Path)->Result<origin::Snapshot,SaveError>{
    if !app_fixture_owns(path){return Err(SaveError::CorruptChunk)}
    let (_,l)=read_owned(&std::fs::read(path)?)?;
    if app_fixture_instance()!=Some(l.instance){return Err(SaveError::CorruptChunk)}
    let instance=origin::Instance::from_observed(l.instance).ok_or(SaveError::CorruptChunk)?;
    let claims:Vec<_>=l.claims.iter().map(|c|origin::Claim{token:c.token,key:origin::Key::Mob(c.id),dimension:Dimension::from_id(c.dimension).unwrap(),kind:origin::Kind::Mob(MobKind::Cow)}).collect();
    let issued=claims.iter().map(|c|origin::Issued{token:c.token,key:c.key}).collect();
    #[cfg(feature="qa-normal-egg-pending-stock")]
    let items=if l.pending.is_some(){
        if !app_fixture_pending_mode(){return Err(SaveError::CorruptChunk)}
        vec![origin::StackClaim{item:crate::spawn_egg::COW,count:1}]
    }else{
        if app_fixture_pending_mode()&&l.highwater==0{return Err(SaveError::CorruptChunk)}
        Vec::new()
    };
    #[cfg(not(feature="qa-normal-egg-pending-stock"))]
    let items=Vec::new();
    Ok(origin::Snapshot{instance,highwater:l.highwater,issued,live:claims,items})
}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
pub(crate) fn app_fixture_set_snapshot(path:&Path,s:&origin::Snapshot)->Result<(),SaveError>{
    if !app_fixture_owns(path)||app_fixture_instance()!=Some(s.instance.raw())||s.issued.len()!=s.live.len(){return Err(SaveError::CorruptChunk)}
    #[cfg(not(feature="qa-normal-egg-pending-stock"))]
    if !s.items.is_empty(){return Err(SaveError::CorruptChunk)}
    #[cfg(feature="qa-normal-egg-pending-stock")]
    let pending=if s.items.is_empty(){None}else{
        if !app_fixture_pending_mode()||s.items!=[origin::StackClaim{item:crate::spawn_egg::COW,count:1}]{return Err(SaveError::CorruptChunk)}
        Some(PendingStock::ONE)
    };
    let mut claims=Vec::with_capacity(s.live.len());
    for (c,i) in s.live.iter().zip(&s.issued){
        let origin::Key::Mob(id)=c.key else{return Err(SaveError::CorruptChunk)};
        if c.kind!=origin::Kind::Mob(MobKind::Cow)||c.token!=i.token||c.key!=i.key{return Err(SaveError::CorruptChunk)}
        claims.push(Claim{token:c.token,dimension:c.dimension.id(),id});
    }
    #[cfg(feature="qa-normal-egg-pending-stock")]
    if app_fixture_pending_mode()&&s.highwater==0&&pending.is_none(){return Err(SaveError::CorruptChunk)}
    let ledger=Ledger{instance:s.instance.raw(),highwater:s.highwater,claims,#[cfg(feature="qa-normal-egg-pending-stock")] pending};ledger.validate()?;
    APP_FIXTURE.with(|v|v.borrow_mut().as_mut().unwrap().ledger=Some(ledger));Ok(())
}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
pub(crate) fn app_fixture_persist(path:&Path,base:&[u8])->Result<(),SaveError>{
    if !app_fixture_owns(path){return Err(SaveError::CorruptChunk)}
    let ledger=APP_FIXTURE.with(|v|v.borrow().as_ref().and_then(|s|s.ledger.clone())).ok_or(SaveError::CorruptChunk)?;
    persist(path,base,&ledger)
}
#[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
pub(crate) fn app_fixture_stripped(path:&Path)->Result<Vec<u8>,SaveError>{
    if !app_fixture_owns(path){return Err(SaveError::CorruptChunk)}
    Ok(split(&std::fs::read(path)?)?.0)
}


#[cfg(feature="qa-normal-cow-playable-room")]
pub(crate) fn app_fixture_playable()->bool{app_fixture_active()&&APP_FIXTURE.with(|v|v.borrow().as_ref().is_some_and(|s|s.playable))}
#[cfg(feature="qa-normal-cow-playable-room")]
pub(crate) fn begin_playable_app_fixture(cap:&crate::render::normal_cow_playable::RoomCapability)->Result<AppFixtureGuard,SaveError>{
    if cap.preparing(){return Err(SaveError::CorruptChunk)}
    let guard=begin_app_fixture_internal(cap.path(),cap.instance())?;
    APP_FIXTURE.with(|v|{let mut v=v.borrow_mut();let s=v.as_mut().unwrap();s.pending_mode=true;s.playable=true;});
    let (g,l)=read_owned(&std::fs::read(cap.path())?)?;
    if g.base_seed!=cap.seed()||g.dimension!=Dimension::Overworld||l.instance!=cap.instance()
        ||g.player.as_ref().is_none_or(|p|p.survival.mode!=GameMode::Survival||p.survival.is_dead())
        ||g.ecossistema.is_some()||(l.highwater==0&&l.pending.is_none()){return Err(SaveError::CorruptChunk)}
    // Actual room must not import a regional/native world clock.
    #[cfg(feature="qa-native-world-clock")]
    if std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)).any(|w|w.native_clock.is_some()){return Err(SaveError::CorruptChunk)}
    Ok(guard)
}
#[cfg(feature="qa-normal-cow-playable-room")]
pub(crate) fn prepare_playable_pending(cap:&crate::render::normal_cow_playable::RoomCapability,world:&mut World,player:&PlayerSave,others:&[(&World,&SaveExtras<'_>)],extras:&SaveExtras<'_>)->Result<Vec<u8>,SaveError>{
    if !cap.preparing()||cap.path().exists()||world.seed!=cap.seed()||world.dimension!=Dimension::Overworld||!world.farm_records().is_empty(){return Err(SaveError::CorruptChunk)}
    let _scope=fixture()?;
    world.set_normal_egg_farm_schema(&[],Some(cap.instance())).map_err(|_|SaveError::CorruptChunk)?;
    let ledger=Ledger{instance:cap.instance(),highwater:0,claims:Vec::new(),pending:Some(PendingStock::ONE)};
    let _writer=begin_pending(&PENDING_WRITE,cap.instance())?;
    let base=game_to_bytes_with_discoveries(cap.seed(),world,player,extras,others,&Weather::new(cap.seed()),None,&Default::default())?;
    wrap(&base,&ledger)
}

#[cfg(test)]
mod tests{
    use super::*;
    const INSTANCE:u128=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
    fn cow(id:u64,marker:Option<(u128,u64)>)->FarmRecord{
        FarmRecord{id,kind:MobKind::Cow,pos:Vec3::new(4.5,220.,4.5),yaw:0.,health:7.,juvenile_ticks:0,cooldown_ticks:0,
            sheared:false,wool_color:crate::dye_palette::DyeColor::White,egg_seconds_left:None,
            extra:marker.map(|(instance,token)|FarmExtra::NormalEggCow{instance,token})}
    }
    fn base(anchor:Option<u128>,live:Option<(u128,u64)>,dim:Dimension)->Vec<u8>{
        let seed=197;let mut ow=World::new(seed);let mut nether=World::new_dimension(seed,Dimension::Infernal);let end=World::new_dimension(seed,Dimension::Final);
        let mut rows=vec![cow(81,None)];
        if dim==Dimension::Overworld{if let Some(m)=live{rows.push(cow(313,Some(m)));}}
        if anchor.is_some()||dim==Dimension::Overworld&&live.is_some(){ow.set_normal_egg_farm_schema(&rows,anchor).unwrap();}
        else{ow.set_farm_records(&rows).unwrap();}
        if dim==Dimension::Infernal{if let Some(m)=live{nether.set_normal_egg_farm_schema(&[cow(313,Some(m))],None).unwrap();}}
        let p=PlayerSave::new(Vec3::new(4.5,220.,4.5),0.,0.,Vec3::new(4.5,220.,4.5),SurvivalState::new());
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_with_discoveries(seed,&ow,&p,&extras,&[(&nether,&extras),(&end,&extras)],&Weather::new(seed),None,&Default::default()).unwrap()
    }
    fn empty_base()->Vec<u8>{
        let seed=197;let mut ow=World::new(seed);let nether=World::new_dimension(seed,Dimension::Infernal);let end=World::new_dimension(seed,Dimension::Final);
        ow.set_normal_egg_farm_schema(&[],Some(INSTANCE)).unwrap();
        let p=PlayerSave::new(Vec3::new(4.5,220.,4.5),0.,0.,Vec3::new(4.5,220.,4.5),SurvivalState::new());
        let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_with_discoveries(seed,&ow,&p,&extras,&[(&nether,&extras),(&end,&extras)],&Weather::new(seed),None,&Default::default()).unwrap()
    }
    fn ledger(token:Option<u64>,dim:Dimension)->Ledger{
        Ledger{instance:INSTANCE,highwater:9,claims:token.into_iter().map(|token|Claim{token,dimension:dim.id(),id:313}).collect(),#[cfg(feature="qa-normal-egg-pending-stock")] pending:None}
    }
    fn export(name:&str,data:&[u8]){
        if let Some(root)=std::env::var_os("TC_NORMAL_EGG_SCHEMA_EXPORT"){
            let root=std::path::PathBuf::from(root);std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join(name),data).unwrap()
        }
    }
    #[test]
    fn normal_egg_schema_actual_save_cold_and_zero_claim(){
        let scope=fixture().unwrap();
        let old=base(None,None,Dimension::Overworld);assert!(game_from_bytes(&old).is_ok());
        let bare=base(Some(INSTANCE),Some((INSTANCE,9)),Dimension::Overworld);
        let l=ledger(Some(9),Dimension::Overworld);
        let full=wrap(&bare,&l).unwrap();
        assert!(game_from_bytes(&bare).is_err()); // fixture alone not inner authority
        let (g,loaded)=read_owned(&full).unwrap();assert_eq!(loaded,l);
        assert!(g.world.farm_records().iter().any(|r|r.extra==Some(FarmExtra::NormalEggCow{instance:INSTANCE,token:9})));
        let mut restored=Vec::new();farm_save::restore(&mut restored,&g.world.farm_records(),0);
        assert!(restored.iter().all(|m|m.id!=313));assert!(restored.iter().any(|m|m.id==81)); // no fake normal body
        // Actual save writer and cold reader. Schema-only record transfer
        // and retirement, not an active App body or gameplay transition.
        let root=std::env::temp_dir().join(format!("tc-neo-schema-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
        struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root);
        persist(&path,&bare,&l).unwrap();assert_eq!(std::fs::read(&path).unwrap(),full);
        assert_eq!(load_game(&path).unwrap().world.farm_records().iter().filter(|r|r.id==313).count(),1);
        let moved=base(Some(INSTANCE),Some((INSTANCE,9)),Dimension::Infernal);let lm=ledger(Some(9),Dimension::Infernal);
        persist(&path,&moved,&lm).unwrap();
        let gm=load_game(&path).unwrap();assert!(!gm.world.farm_records().iter().any(|r|r.id==313));
        assert!(gm.others.iter().find(|d|d.dimension==Dimension::Infernal).unwrap().world.farm_records().iter().any(|r|r.id==313));
        let zero=base(Some(INSTANCE),None,Dimension::Overworld);let z=ledger(None,Dimension::Overworld);
        assert_eq!(z.highwater,9);let wrapped_zero=wrap(&zero,&z).unwrap();
        persist(&path,&zero,&z).unwrap();
        let (gz,back)=read_owned(&std::fs::read(&path).unwrap()).unwrap();assert_eq!(back,z);
        assert!(has_schema(&gz));assert!(!gz.world.farm_records().iter().any(|r|r.id==313));
        assert!(game_from_bytes(&zero).is_err());
        let mut empty=World::new(197);empty.set_normal_egg_farm_schema(&[],Some(INSTANCE)).unwrap();
        let (rows,anchor,_)=farm_save::decode_normal(empty.farm_archive()).unwrap();assert!(rows.is_empty());assert_eq!(anchor,Some(INSTANCE));
        assert!(empty.set_farm_records(&[]).is_err()); // no destructive ordinary rewrite
        let empty_bare=empty_base();let empty_full=wrap(&empty_bare,&z).unwrap();
        let empty_cold=read_owned(&empty_full).unwrap().0;assert!(empty_cold.world.farm_records().is_empty());
        assert!(game_from_bytes(&empty_bare).is_err());
        export("outer-empty.dvxl",&empty_full);export("stripped-empty.dvxl",&empty_bare);
        export("old-positive.dvxl",&old);export("outer-live.dvxl",&full);export("stripped-live.dvxl",&bare);
        export("outer-zero.dvxl",&wrapped_zero);export("stripped-zero.dvxl",&zero);
        drop(scope);assert!(game_from_bytes(&full).is_err());assert!(game_from_bytes(&wrapped_zero).is_err());
        assert!(game_from_bytes(&old).is_ok());
        println!("NORMAL_EGG_SCHEMA_COLD_OK actual_serializer=1 actual_atomic_writer=3 actual_cold_reader=3 native_row=1 moved_dimension_record=1 zero_claim_highwater=1 empty_anchor_no_fake_body=1 bare_refused=3 unscoped_outer_refused=2 old_positive=1");
    }
    #[test]
    fn normal_egg_schema_invalid_ledger_and_stripped_tag_atomic(){
        let _scope=fixture().unwrap();
        let bare=base(Some(INSTANCE),Some((INSTANCE,9)),Dimension::Overworld);let l=ledger(Some(9),Dimension::Overworld);
        let mut bad=l.clone();bad.instance+=1;assert!(wrap(&bare,&bad).is_err());
        let mut bad=l.clone();bad.highwater=8;assert!(wrap(&bare,&bad).is_err());
        let mut bad=l.clone();bad.claims[0].dimension=Dimension::Infernal.id();assert!(wrap(&bare,&bad).is_err());
        let mut bad=l.clone();bad.claims[0].id=315;assert!(wrap(&bare,&bad).is_err());
        let mut bad=l.clone();bad.claims.push(bad.claims[0]);assert!(wrap(&bare,&bad).is_err());
        assert!(wrap(&bare,&ledger(None,Dimension::Overworld)).is_err());
        assert!(wrap(&base(None,Some((INSTANCE,9)),Dimension::Overworld),&l).is_err());
        assert!(wrap(&base(Some(INSTANCE),Some((INSTANCE+1,9)),Dimension::Overworld),&l).is_err());
        let row=cow(313,Some((INSTANCE,9)));
        assert!(farm_save::encode(&[row]).is_err());
        let marked=farm_save::encode_normal(&[row],None).unwrap();
        assert!(farm_save::decode(&marked[24..]).is_err()); // tag13 without FAR7
        assert!(farm_save::encode_normal(&[],None).is_err());
        assert!(farm_save::encode_normal(&[],Some(0)).is_err());
        let full=wrap(&bare,&l).unwrap();let mut broken=full.clone();let n=broken.len();broken[n-5]^=1;
        assert!(read_owned(&broken).is_err());
        let root=std::env::temp_dir().join(format!("tc-neo-schema-negative-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&root);std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
        persist(&path,&bare,&l).unwrap();let prior=std::fs::read(&path).unwrap();
        assert!(persist(&path,&bare,&bad).is_err());assert_eq!(std::fs::read(&path).unwrap(),prior);
        std::fs::remove_dir_all(&root).unwrap();
        export("tag13-only.bin",&marked[24..]);
        println!("NORMAL_EGG_SCHEMA_REFUSALS_OK foreign_missing_wrong_duplicate_highwater=8 bare_tag13=1 empty_no_anchor=1 zero_instance=1 crc=1 prior_file_unchanged=1");
    }
    #[cfg(feature="qa-normal-egg-pending-stock")]
    fn pending_base(case:u8,writer:bool)->Vec<u8>{
        let seed=197;let mut ow=World::new(seed);let mut nether=World::new_dimension(seed,Dimension::Infernal);let end=World::new_dimension(seed,Dimension::Final);
        ow.set_normal_egg_farm_schema(&[],Some(INSTANCE)).unwrap();
        let reg=ItemRegistry::new();let stock=PendingStock::stack();
        let mut player=SurvivalState::new();player.inventory.slots[0]=Some(stock);
        let (f,mut c,t,e,a,mut foreign)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let mut tech=TechState::new();
        match case{
            0=>{},
            1=>{player.inventory.slots[0]=None;player.inventory.slots[1]=Some(stock);},
            2=>player.inventory.slots[1]=Some(stock),
            3=>player.inventory.slots[0]=Some(ItemStack::new(&reg,crate::spawn_egg::COW,2)),
            4=>{player.inventory.slots[0]=None;player.set_offhand(Some(stock),&reg).unwrap();},
            5=>{player.inventory.slots[0]=None;let mut chest=ChestState::new();chest.slots[0]=Some(stock);ow.set_block_quiet(IVec3::new(5,220,4),crate::block::CHEST);c.insert(IVec3::new(5,220,4),chest);},
            6=>{player.inventory.slots[0]=None;ow.set_drop_records(&[crate::drops::DroppedItem::new(stock,Vec3::new(4.5,220.,4.5),Vec3::ZERO)],&reg).unwrap();},
            7=>{ow.set_block_quiet(IVec3::new(8,220,4),crate::block::STORAGE_DRIVE);tech.digital.ensure_drive(IVec3::new(8,220,4));},
            8=>{let mut chest=ChestState::new();chest.slots[0]=Some(stock);nether.set_block_quiet(IVec3::new(5,220,4),crate::block::CHEST);foreign.insert(IVec3::new(5,220,4),chest);},
            9=>player.inventory.slots[0]=None,
            10=>player.inventory.slots[0]=Some(ItemStack::new(&reg,crate::spawn_egg::PIG,1)),
            11=>{ow.set_normal_egg_farm_schema(&[cow(81,None)],Some(INSTANCE)).unwrap();},
            _=>unreachable!()
        }
        let p=PlayerSave::new(Vec3::new(4.5,220.,4.5),0.,0.,Vec3::new(4.5,220.,4.5),player);
        let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let other=SaveExtras{furnaces:&f,chests:&foreign,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let clean=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let others=[(&nether,&other),(&end,&clean)];
        if writer{
            let _writer=begin_pending(&PENDING_WRITE,INSTANCE).unwrap();
            game_to_bytes_with_discoveries(seed,&ow,&p,&extras,&others,&Weather::new(seed),None,&Default::default()).unwrap_or_default()
        }else{
            // Negative fixture only: native body serializer without the
            // pending/SEG1 writer, to exercise independent reader refusal.
            game_to_bytes_body(seed,&ow,Some(&p),&extras,&others,&Weather::new(seed),None,None,true)
        }
    }
    #[cfg(feature="qa-normal-egg-pending-stock")]
    #[test]
    fn normal_egg_pending_schema_exact_suffix_and_holder_refusals(){
        let _scope=fixture().unwrap();
        let l=Ledger{instance:INSTANCE,highwater:0,claims:vec![],pending:Some(PendingStock::ONE)};
        let old=Ledger{pending:None,..l.clone()};
        assert_eq!(old.bytes().unwrap().len(),26);
        let wire=l.bytes().unwrap();assert_eq!(&wire[..26],old.bytes().unwrap().as_slice());
        assert_eq!(Ledger::from_bytes(&wire).unwrap(),l);
        let base=pending_base(0,true);assert!(!base.is_empty());
        let full=wrap(&base,&l).unwrap();let (g,loaded)=read_owned(&full).unwrap();assert_eq!(loaded,l);
        assert_eq!(g.player.unwrap().survival.inventory.slots[0],Some(PendingStock::stack()));
        assert!(game_from_bytes(&base).is_err());assert!(raw_wrap(&base,&old).and_then(|b|read_owned(&b).map(|_|())).is_err());
        for case in 1..=11{
            assert!(pending_base(case,true).is_empty(),"writer accepted {case}");
            let raw=pending_base(case,false);
            let invalid=raw_wrap(&raw,&l).unwrap();
            assert!(read_owned(&invalid).is_err(),"reader accepted {case}");
        }
        let high=Ledger{highwater:1,..l.clone()};assert!(high.bytes().is_err());
        let live=Ledger{highwater:1,claims:vec![Claim{token:1,dimension:Dimension::Overworld.id(),id:313}],..l.clone()};assert!(live.bytes().is_err());
        let bad=Ledger{pending:Some(PendingStock{holder:2,slot:0}),..l.clone()};assert!(bad.bytes().is_err());
        let bad=Ledger{pending:Some(PendingStock{holder:1,slot:1}),..l.clone()};assert!(bad.bytes().is_err());
        let mut malformed=wire.clone();malformed[26]=2;assert!(Ledger::from_bytes(&malformed).is_err());
        let mut malformed=wire.clone();malformed[27]=1;assert!(Ledger::from_bytes(&malformed).is_err());
        let mut malformed=wire.clone();*malformed.last_mut().unwrap()^=1;assert!(Ledger::from_bytes(&malformed).is_err());
        let mut trailing=wire;trailing.push(0);assert!(Ledger::from_bytes(&trailing).is_err());
        println!("NORMAL_EGG_PENDING_SCHEMA_OK canonical_one_suffix=1 legacy_prefix_exact=1 exact_owned_inner=1 writer_reader_11_refusals=1 bare_and_no_claim_refused=1 post_token1_live_refused=2 malformed_holder_slot_stack_trailing_refused=4");
    }

}

#[cfg(feature="qa-normal-egg-holder-schema")]
#[path="normal_egg_holder_profile.rs"] pub(super) mod holder;
#[cfg(all(test,feature="qa-normal-egg-holder-schema"))]
include!("../../qa/normal_egg_holder_legacy_control.rs");

#[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
pub(crate) use holder::{B3bPlace,B3bWitness,B3bScope,B3bCommit,b3b_scope,b3b_read,b3b_strip,b3b_refusal_controls,b3b_persist_actual};

#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
pub(crate) use holder::finalized;
