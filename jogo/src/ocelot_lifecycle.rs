//! Positive lifecycle state only; source Age/ForcedAge/InLove/LoveCause
//! are persisted, forced-particle timer and tickCount are transient.
//! The local offline actor identity is not a Java UUID or an owner.
use crate::{mobs::{Mob,MobKind},ocelot_breed::Lifecycle};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Record{pub id:u64,pub age:i32,pub forced_age:i32,pub love:u16,pub cause:Option<u64>}
impl Record{
    pub(crate) fn state(self)->Lifecycle{Lifecycle{age:self.age,forced_age:self.forced_age,love:self.love,cause:self.cause,force_timer:0}}
}
pub(crate) fn valid(rows:&[Record])->bool{
    let mut ids=std::collections::HashSet::new();rows.len()<=256&&rows.iter().all(|r|r.id&1==1&&r.id&(1u64<<63)==0&&ids.insert(r.id)&&r.state().valid()&&r.state().has_persistent_state())
}
pub(crate) fn snapshot(mobs:&[Mob])->Vec<Record>{
    let mut rows:Vec<_>=mobs.iter().filter(|m|m.kind==MobKind::Ocelot&&m.health>0.&&m.ocelot_reproduction.has_persistent_state())
        .map(|m|{let s=m.ocelot_reproduction;Record{id:m.id,age:s.age,forced_age:s.forced_age,love:s.love,cause:s.cause}}).collect();rows.sort_unstable_by_key(|r|r.id);rows
}
pub(crate) fn restore(mobs:&mut [Mob],rows:&[Record])->bool{
    if !valid(rows)||rows.iter().any(|r|mobs.iter().filter(|m|m.id==r.id&&m.kind==MobKind::Ocelot&&!m.ocelot_reproduction.has_persistent_state()).count()!=1
        ||mobs.iter().filter(|m|m.id==r.id).count()!=1){return false;}
    for r in rows{mobs.iter_mut().find(|m|m.id==r.id).unwrap().ocelot_reproduction=r.state();}true
}
