//! Isolated normal direct-egg authority core, Phase A. No App binding,
//! persistent representation, native ID allocation or registry expansion.
//! All actual identity/slot observations must come from a future audited
//! complete owner index. This module does not establish that index.
use std::collections::{BTreeMap,BTreeSet};
use crate::{dimension::Dimension,equine_cargo::Species as HorseSpecies,mobs::MobKind,
    item::{ItemId,ItemRegistry,ItemStack},spawn_egg};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub(crate) struct Instance(u128);
impl Instance{pub(crate) fn from_observed(value:u128)->Option<Self>{(value!=0).then_some(Self(value))}
    pub(crate) fn raw(self)->u128{self.0}}
/// Explicit observation by the future trusted ordinary-world authority.
/// A seed, path, catalog item or arbitrary saved claim cannot create it.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Scope{Ordinary(Instance),SignedQa,Unverified}
impl Scope{fn instance(self)->Result<Instance,Rejected>{match self{Self::Ordinary(v)=>Ok(v),_=>Err(Rejected::Scope)}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub(crate) enum Key{Mob(u64),Horse(u32)}
impl Key{
    fn valid(self)->bool{match self{Self::Mob(v)=>v>0&&v&1==1&&v<=u64::MAX>>1,Self::Horse(v)=>v>0}}
    // Observed legacy identities can be even or full-width; they are
    // occupancy/reservations, never new source-issued candidate keys.
    fn observed_valid(self)->bool{match self{Self::Mob(v)=>v>0,Self::Horse(v)=>v>0}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Kind{Mob(MobKind),Horse(HorseSpecies),HorseOrdinary}
impl Kind{
    fn fits(self,key:Key)->bool{matches!((self,key),(Self::Mob(_),Key::Mob(_))|(Self::Horse(_)|Self::HorseOrdinary,Key::Horse(_)))}
    fn common(self)->bool{matches!(self,Self::Mob(MobKind::Chicken|MobKind::Cow|MobKind::Pig|MobKind::Rabbit|MobKind::Sheep))}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Marker{pub instance:Instance,pub token:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Body{
    pub key:Key,pub dimension:Dimension,pub kind:Kind,
    pub alive:bool,pub farm_row:bool,pub marker:Option<Marker>,
}
impl Body{
    fn valid(self)->bool{self.key.observed_valid()&&self.kind.fits(self.key)&&(!self.farm_row||matches!(self.key,Key::Mob(_)))
        &&self.marker.is_none_or(|m|m.token>0&&self.key.valid())}
}
/// Positive completeness is deliberately an input contract, not inferred
/// from the number of rows, active chunks, or a spawn egg's seed.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Coverage{AllOwners,MobOwners,Incomplete}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
struct Count{mob:usize,farm:usize,horse:usize}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Census{
    instance:Instance,epoch:u64,coverage:Coverage,bodies:BTreeMap<Key,Body>,count:[Count;3],
}
impl Census{
    pub(crate) fn observed(scope:Scope,coverage:Coverage,epoch:u64,rows:impl IntoIterator<Item=Body>)->Result<Self,Rejected>{
        let instance=scope.instance()?;
        if coverage==Coverage::Incomplete{return Err(Rejected::Incomplete)}
        let mut bodies=BTreeMap::new();let mut count=[Count::default();3];let mut tokens=BTreeSet::new();
        for b in rows{
            if !b.valid(){return Err(Rejected::Identity)}
            if bodies.insert(b.key,b).is_some(){return Err(Rejected::Duplicate)}
            if let Some(m)=b.marker{
                if m.instance!=instance{return Err(Rejected::Scope)}
                if !tokens.insert(m.token){return Err(Rejected::Duplicate)}
            }
            let s=&mut count[b.dimension.id()as usize];
            // Include cold/dead rows conservatively until actual owner
            // releases the native key/slot. Never infer absence from death.
            match b.key{
                Key::Mob(_)=>{s.mob=s.mob.checked_add(1).ok_or(Rejected::Capacity)?;
                    if b.farm_row{s.farm=s.farm.checked_add(1).ok_or(Rejected::Capacity)?;}},
                Key::Horse(_)=>s.horse=s.horse.checked_add(1).ok_or(Rejected::Capacity)?,
            }
        }
        Ok(Self{instance,epoch,coverage,bodies,count})
    }
}
/// Caller-selected test/adapter bounds only. No production limits chosen.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Limits{
    pub token_limit:u64,pub history_limit:usize,pub live_limit:usize,pub stack_limit:usize,
    pub mob_per_dim:[usize;3],pub farm_per_dim:[usize;3],pub horse_per_dim:[usize;3],
}
impl Limits{
    fn valid(self)->bool{
        self.token_limit>0&&self.history_limit>0&&self.live_limit>0
            &&self.live_limit<=self.history_limit&&self.live_limit<=3*crate::farm_save::CAP
            &&self.stack_limit<=4096
            &&self.farm_per_dim.into_iter().all(|v|v<=crate::farm_save::CAP)
            &&self.horse_per_dim.into_iter().all(|v|v<=crate::horse::CAP)
    }
    fn fits(self,c:&Census)->bool{c.count.iter().enumerate().all(|(i,v)|v.mob<=self.mob_per_dim[i]&&v.farm<=self.farm_per_dim[i]&&(c.coverage==Coverage::MobOwners||v.horse<=self.horse_per_dim[i]))}
    fn farm_room(self,c:&Census,d:Dimension)->bool{
        let i=d.id()as usize;c.count[i].mob<self.mob_per_dim[i]&&c.count[i].farm<self.farm_per_dim[i]
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Rejected{Scope,Incomplete,Identity,Duplicate,AlreadyIssued,Capacity,Exhausted,Unsupported,Stack,Claim,Stale,NotDead}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) struct StackClaim{pub item:ItemId,pub count:u8}
fn selected(item:ItemId)->Option<Kind>{
    let egg=spawn_egg::by_item(item)?;
    let kind=Kind::Mob(egg.kind);
    kind.common().then_some(kind)
}
/// Exact complete multiset of already-observed plain selected stacks.
/// This does not authorize their acquisition/transfer or grant a body.
pub(crate) fn stack_claims(coverage:Coverage,items:&ItemRegistry,stacks:impl IntoIterator<Item=ItemStack>,limit:usize)->Result<Vec<StackClaim>,Rejected>{
    if coverage!=Coverage::AllOwners{return Err(Rejected::Incomplete)}
    let mut v=Vec::new();
    for s in stacks{
        if spawn_egg::catalog_by_item(s.item).is_none(){continue}
        if selected(s.item).is_none(){return Err(Rejected::Unsupported)}
        if !(1..=64).contains(&s.count)||s!=ItemStack::new(items,s.item,s.count)||!crate::item::persistable_stack(s,items){return Err(Rejected::Stack)}
        if v.len()>=limit{return Err(Rejected::Capacity)}
        v.push(StackClaim{item:s.item,count:s.count});
    }
    v.sort_unstable();Ok(v)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Claim{pub token:u64,pub key:Key,pub dimension:Dimension,pub kind:Kind}
impl Claim{
    fn matches(self,b:Body,instance:Instance)->bool{
        self.key==b.key&&self.dimension==b.dimension&&self.kind==b.kind
            &&b.farm_row&&b.marker==Some(Marker{instance,token:self.token})
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Issued{pub token:u64,pub key:Key}
/// In-memory checkpoint only, not a save schema. Bounded key history
/// proves no native ID reuse before a globally enforced injective domain
/// exists. A later proven namespace may eliminate that history.
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Snapshot{
    pub instance:Instance,pub highwater:u64,pub issued:Vec<Issued>,
    pub live:Vec<Claim>,pub items:Vec<StackClaim>,
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Authority{
    instance:Instance,limits:Limits,highwater:u64,revision:u64,
    issued:BTreeMap<u64,Key>,used:BTreeSet<Key>,live:BTreeMap<u64,Claim>,
    compact:bool,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Prepared{
    instance:Instance,revision:u64,epoch:u64,claim:Claim,
}
impl Prepared{
    pub(crate) fn claim(&self)->Claim{self.claim}
    pub(crate) fn marker(&self)->Marker{Marker{instance:self.instance,token:self.claim.token}}
}
impl Authority{
    pub(crate) fn fresh(scope:Scope,limits:Limits,c:&Census,items:&ItemRegistry,coverage:Coverage,stacks:impl IntoIterator<Item=ItemStack>)->Result<Self,Rejected>{
        let instance=scope.instance()?;
        if !stack_claims(coverage,items,stacks,limits.stack_limit)?.is_empty(){return Err(Rejected::Stack)}
        Self::restore(scope,limits,c,Snapshot{instance,highwater:0,issued:vec![],live:vec![],items:vec![]},items,coverage,[])
    }
    pub(crate) fn restore(scope:Scope,limits:Limits,c:&Census,s:Snapshot,items:&ItemRegistry,coverage:Coverage,stacks:impl IntoIterator<Item=ItemStack>)->Result<Self,Rejected>{
        Self::restore_policy(scope,limits,c,s,items,coverage,stacks,false)
    }
    /// Compact durable policy: retired tokens remain unavailable through
    /// highwater; only current live native keys are retained. Raw keys
    /// may be reused only after the current owner census is truly free.
    pub(crate) fn fresh_compact(scope:Scope,limits:Limits,c:&Census,items:&ItemRegistry)->Result<Self,Rejected>{
        let instance=scope.instance()?;
        Self::restore_compact(scope,limits,c,Snapshot{instance,highwater:0,issued:vec![],live:vec![],items:vec![]},items,Coverage::AllOwners,[])
    }
    pub(crate) fn restore_compact(scope:Scope,limits:Limits,c:&Census,s:Snapshot,items:&ItemRegistry,coverage:Coverage,stacks:impl IntoIterator<Item=ItemStack>)->Result<Self,Rejected>{
        Self::restore_policy(scope,limits,c,s,items,coverage,stacks,true)
    }
    fn restore_policy(scope:Scope,limits:Limits,c:&Census,s:Snapshot,items:&ItemRegistry,coverage:Coverage,stacks:impl IntoIterator<Item=ItemStack>,compact:bool)->Result<Self,Rejected>{
        let instance=scope.instance()?;
        if instance!=s.instance||instance!=c.instance{return Err(Rejected::Scope)}
        if !limits.valid()||!limits.fits(c)||s.highwater>limits.token_limit||s.issued.len()>limits.history_limit||s.live.len()>limits.live_limit{return Err(Rejected::Capacity)}
        if (!compact&&u64::try_from(s.issued.len()).ok()!=Some(s.highwater))||(compact&&s.issued.len()!=s.live.len()){return Err(Rejected::Claim)}
        if s.items!=stack_claims(coverage,items,stacks,limits.stack_limit)?{return Err(Rejected::Stack)}
        let mut issued=BTreeMap::new();let mut used=BTreeSet::new();
        let mut prior=0;
        for (i,r) in s.issued.into_iter().enumerate(){
            if ((!compact&&r.token!=i as u64+1)||(compact&&(r.token<=prior||r.token>s.highwater)))||!r.key.valid()||!matches!(r.key,Key::Mob(_)){return Err(Rejected::Claim)}
            prior=r.token;
            if !used.insert(r.key){return Err(Rejected::Duplicate)}
            issued.insert(r.token,r.key);
        }
        let mut live=BTreeMap::new();let mut prev=0;
        for r in s.live{
            if r.token<=prev||issued.get(&r.token)!=Some(&r.key)||!r.kind.common()||!r.kind.fits(r.key){return Err(Rejected::Claim)}
            prev=r.token;live.insert(r.token,r);
        }
        let a=Self{instance,limits,highwater:s.highwater,revision:0,issued,used,live,compact};
        a.check(c,None)?;Ok(a)
    }
    /// Check canonical marker/body ownership, including no extra claims.
    /// Dead positive is admitted only for the one explicit retirement.
    fn check(&self,c:&Census,retiring:Option<u64>)->Result<(),Rejected>{
        if c.instance!=self.instance{return Err(Rejected::Scope)}
        if !self.limits.fits(c){return Err(Rejected::Capacity)}
        let mut seen=BTreeSet::new();
        for b in c.bodies.values().copied(){
            if let Some(m)=b.marker{
                let claim=self.live.get(&m.token).ok_or(Rejected::Claim)?;
                if !claim.matches(b,self.instance)||b.alive==(retiring==Some(m.token)){return Err(Rejected::Claim)}
                seen.insert(m.token);
            }else if self.used.contains(&b.key){
                // A native key once admitted cannot return unmarked,
                // even after its old body died. Future global providers
                // must enforce this against natural and other producers.
                return Err(Rejected::AlreadyIssued)
            }
        }
        if seen.len()!=self.live.len(){return Err(Rejected::Claim)}
        Ok(())
    }
    pub(crate) fn checkpoint(&self,c:&Census,items:&ItemRegistry,coverage:Coverage,stacks:impl IntoIterator<Item=ItemStack>)->Result<Snapshot,Rejected>{
        self.check(c,None)?;
        let items=stack_claims(coverage,items,stacks,self.limits.stack_limit)?;
        Ok(Snapshot{instance:self.instance,highwater:self.highwater,
            issued:self.issued.iter().map(|(&token,&key)|Issued{token,key}).collect(),
            live:self.live.values().copied().collect(),items})
    }
    /// Candidate key supplied externally, never minted here.
    pub(crate) fn prepare(&self,scope:Scope,c:&Census,item:ItemId,key:Key,dimension:Dimension)->Result<Prepared,Rejected>{
        if scope.instance()?!=self.instance{return Err(Rejected::Scope)}
        self.check(c,None)?;
        let kind=selected(item).ok_or(Rejected::Unsupported)?;
        if !key.valid()||!kind.fits(key){return Err(Rejected::Identity)}
        if self.used.contains(&key){return Err(Rejected::AlreadyIssued)}
        if c.bodies.contains_key(&key){return Err(Rejected::Duplicate)}
        if self.live.len()>=self.limits.live_limit||!self.limits.farm_room(c,dimension){return Err(Rejected::Capacity)}
        if self.issued.len()>=self.limits.history_limit{return Err(Rejected::Exhausted)}
        let token=self.highwater.checked_add(1).filter(|&t|t<=self.limits.token_limit).ok_or(Rejected::Exhausted)?;
        Ok(Prepared{instance:self.instance,revision:self.revision,epoch:c.epoch,claim:Claim{token,key,dimension,kind}})
    }
    /// Actual body/debit transaction is not implemented here. This
    /// authorizes only the matching prepared origin claim, after future
    /// adapter has prepared actual body with this marker, before commit.
    pub(crate) fn commit(&mut self,c:&Census,p:Prepared,prepared_body:Body)->Result<Claim,Rejected>{
        if p.instance!=self.instance||p.revision!=self.revision||p.epoch!=c.epoch||self.highwater.checked_add(1)!=Some(p.claim.token){return Err(Rejected::Stale)}
        self.check(c,None)?;
        if !prepared_body.valid()||!prepared_body.alive||!p.claim.matches(prepared_body,self.instance){return Err(Rejected::Claim)}
        if self.used.contains(&p.claim.key){return Err(Rejected::AlreadyIssued)}
        if c.bodies.contains_key(&p.claim.key){return Err(Rejected::Duplicate)}
        if self.live.len()>=self.limits.live_limit||!self.limits.farm_room(c,p.claim.dimension){return Err(Rejected::Capacity)}
        if self.issued.len()>=self.limits.history_limit||p.claim.token>self.limits.token_limit{return Err(Rejected::Exhausted)}
        let rev=self.revision.checked_add(1).ok_or(Rejected::Exhausted)?;
        self.issued.insert(p.claim.token,p.claim.key);self.used.insert(p.claim.key);
        self.live.insert(p.claim.token,p.claim);self.highwater=p.claim.token;self.revision=rev;
        Ok(p.claim)
    }
    pub(crate) fn retire(&mut self,c:&Census,token:u64)->Result<Claim,Rejected>{
        let claim=*self.live.get(&token).ok_or(Rejected::Claim)?;
        let b=c.bodies.get(&claim.key).copied().ok_or(Rejected::NotDead)?;
        if b.alive{return Err(Rejected::NotDead)}
        self.check(c,Some(token))?;
        let rev=self.revision.checked_add(1).ok_or(Rejected::Exhausted)?;
        self.live.remove(&token);
        if self.compact{self.issued.remove(&token);self.used.remove(&claim.key);}
        self.revision=rev; // highwater always preserved; full policy retains history
        Ok(claim)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{math::Vec3,mobs::Mob,horse::HorseRecord};
    fn scope(n:u64)->Scope{Scope::Ordinary(Instance::from_observed(u128::from(n)).unwrap())}
    fn limits()->Limits{Limits{token_limit:8,history_limit:8,live_limit:4,stack_limit:8,mob_per_dim:[8;3],farm_per_dim:[4;3],horse_per_dim:[4;3]}}
    fn observed(s:Scope,e:u64,b:impl IntoIterator<Item=Body>)->Census{Census::observed(s,Coverage::AllOwners,e,b).unwrap()}
    fn mb(m:&Mob,dimension:Dimension,farm_row:bool,marker:Option<Marker>)->Body{
        Body{key:Key::Mob(m.id),dimension,kind:Kind::Mob(m.kind),alive:m.health>0.,farm_row,marker}
    }
    fn hb(h:&HorseRecord,dimension:Dimension)->Body{Body{key:Key::Horse(h.id),dimension,kind:Kind::Horse(HorseSpecies::Skeleton),alive:h.health>0.,farm_row:false,marker:None}}
    fn actual(kind:MobKind,id:u64)->Mob{Mob::new(kind,Vec3::new(5.5,220.,5.5),id)}
    #[test]
    fn normal_egg_origin_core_namespace_and_native_capacity(){
        let s=scope(1);let reg=ItemRegistry::new();let d=Dimension::Overworld;
        assert_eq!(actual(MobKind::Cow,50).id,actual(MobKind::Cow,51).id);
        assert_eq!(actual(MobKind::Cow,(1u64<<63)|51).id,51); // actual native normalization
        let m=actual(MobKind::Cow,51);let b=mb(&m,Dimension::Infernal,false,None);
        let h=HorseRecord{id:51,pos:m.pos,yaw:0.,temper:0,tamed:false,saddled:false,health:15.,armor:None};
        let horse=hb(&h,d);
        let c=observed(s,1,[b,horse]);assert_eq!(c.bodies.len(),2); // typed domains
        assert_eq!(Census::observed(s,Coverage::Incomplete,1,[b]),Err(Rejected::Incomplete));
        assert_eq!(Census::observed(Scope::SignedQa,Coverage::AllOwners,1,[b]),Err(Rejected::Scope));
        assert_eq!(Census::observed(s,Coverage::AllOwners,1,[b,Body{dimension:Dimension::Final,..b}]),Err(Rejected::Duplicate));
        let even=observed(s,1,[Body{key:Key::Mob(50),..b}]);assert_eq!(even.bodies.len(),1);
        assert_eq!(Census::observed(s,Coverage::AllOwners,1,[Body{key:Key::Mob(0),..b}]),Err(Rejected::Identity));
        assert_eq!(Census::observed(s,Coverage::AllOwners,1,[Body{key:Key::Mob(50),marker:Some(Marker{instance:s.instance().unwrap(),token:1}),..b}]),Err(Rejected::Identity));
        let a=Authority::fresh(s,limits(),&c,&reg,Coverage::AllOwners,[]).unwrap();
        assert_eq!(a.prepare(s,&c,spawn_egg::COW,Key::Mob(51),d),Err(Rejected::Duplicate)); // cold other dimension
        assert_eq!(a.prepare(s,&c,spawn_egg::COW,Key::Horse(51),d),Err(Rejected::Identity));
        assert_eq!(a.prepare(s,&c,spawn_egg::COW,Key::Mob(50),d),Err(Rejected::Identity));
        #[cfg(feature="qa-creeper-egg-direct")] assert_eq!(a.prepare(s,&c,spawn_egg::CREEPER,Key::Mob(53),d),Err(Rejected::Unsupported));
        #[cfg(feature="qa-skeleton-egg-app")] assert_eq!(a.prepare(s,&c,spawn_egg::SKELETON_HORSE,Key::Horse(53),d),Err(Rejected::Unsupported));
        assert_eq!(a.prepare(scope(2),&c,spawn_egg::COW,Key::Mob(53),d),Err(Rejected::Scope));
        let mut occupied=actual(MobKind::Cow,55);occupied.farm_kept=true;
        let all=observed(s,1,[b,horse,mb(&occupied,d,true,None)]);
        let mut l=limits();l.farm_per_dim[0]=1;
        let bounded=Authority::fresh(s,l,&all,&reg,Coverage::AllOwners,[]).unwrap();
        assert_eq!(bounded.prepare(s,&all,spawn_egg::PIG,Key::Mob(57),d),Err(Rejected::Capacity));
        l=limits();l.mob_per_dim[0]=1;
        let bounded=Authority::fresh(s,l,&all,&reg,Coverage::AllOwners,[]).unwrap();
        assert_eq!(bounded.prepare(s,&all,spawn_egg::PIG,Key::Mob(57),d),Err(Rejected::Capacity));
        l=limits();l.farm_per_dim[0]=crate::farm_save::CAP+1;
        assert_eq!(Authority::fresh(s,l,&all,&reg,Coverage::AllOwners,[]),Err(Rejected::Capacity));
        l=limits();l.horse_per_dim[0]=crate::horse::CAP+1;
        assert_eq!(Authority::fresh(s,l,&all,&reg,Coverage::AllOwners,[]),Err(Rejected::Capacity));
        println!("NORMAL_EGG_CORE_NAMESPACE_OK actual_mob_alias=2 typed_domains=2 incomplete_refused=1 cross_dimension_duplicate=1 unsupported=2 farm_mob_bounds=2 native_cap_refused=2 no_id_allocation=1");
    }
    #[test]
    fn normal_egg_origin_core_transaction_snapshot_and_retirement(){
        let s=scope(1);let reg=ItemRegistry::new();let d=Dimension::Overworld;
        let c=observed(s,7,[]);
        let mut a=Authority::fresh(s,limits(),&c,&reg,Coverage::AllOwners,[]).unwrap();
        let original=a.clone();
        let p=a.prepare(s,&c,spawn_egg::SHEEP,Key::Mob(71),d).unwrap();
        let body=mb(&actual(MobKind::Sheep,71),d,true,Some(p.marker()));
        let later=observed(s,8,[]);
        assert_eq!(a.commit(&later,p,body),Err(Rejected::Stale));
        assert_eq!(a.commit(&c,p,Body{kind:Kind::Mob(MobKind::Cow),..body}),Err(Rejected::Claim));
        assert_eq!(a.commit(&c,p,Body{marker:None,..body}),Err(Rejected::Claim));
        assert_eq!(a.commit(&c,p,Body{dimension:Dimension::Final,..body}),Err(Rejected::Claim));
        assert_eq!(a,original);
        assert_eq!(a.commit(&c,p,body),Ok(p.claim()));
        assert_eq!(a.commit(&c,p,body),Err(Rejected::Stale));
        let now=observed(s,8,[body]);
        let stacks=[ItemStack::new(&reg,spawn_egg::PIG,2),ItemStack::new(&reg,spawn_egg::SHEEP,1)];
        let snap=a.checkpoint(&now,&reg,Coverage::AllOwners,stacks).unwrap();
        assert_eq!(snap.highwater,1);assert_eq!(snap.live,vec![p.claim()]);
        let mut reversed=stacks;reversed.reverse();
        let restored=Authority::restore(s,limits(),&now,snap.clone(),&reg,Coverage::AllOwners,reversed).unwrap();
        assert_eq!(restored.checkpoint(&now,&reg,Coverage::AllOwners,stacks).unwrap(),snap);
        assert!(Authority::restore(scope(2),limits(),&now,snap.clone(),&reg,Coverage::AllOwners,stacks).is_err());
        assert!(Authority::restore(s,limits(),&now,snap.clone(),&reg,Coverage::AllOwners,[]).is_err());
        assert!(a.checkpoint(&observed(s,9,[]),&reg,Coverage::AllOwners,stacks).is_err()); // marker missing
        let extra=mb(&actual(MobKind::Pig,73),d,true,Some(Marker{instance:s.instance().unwrap(),token:2}));
        assert!(a.checkpoint(&observed(s,9,[body,extra]),&reg,Coverage::AllOwners,stacks).is_err()); // extra origin
        assert_eq!(a.retire(&now,1),Err(Rejected::NotDead));
        let dead=observed(s,10,[Body{alive:false,..body}]);
        assert_eq!(a.retire(&dead,1),Ok(p.claim()));assert_eq!(a.retire(&dead,1),Err(Rejected::Claim));
        let empty=observed(s,11,[]);
        let zero=a.checkpoint(&empty,&reg,Coverage::AllOwners,[]).unwrap();
        assert_eq!(zero.highwater,1);assert!(zero.live.is_empty());assert_eq!(zero.issued,vec![Issued{token:1,key:Key::Mob(71)}]);
        let again=Authority::restore(s,limits(),&empty,zero.clone(),&reg,Coverage::AllOwners,[]).unwrap();
        assert_eq!(again.prepare(s,&empty,spawn_egg::COW,Key::Mob(71),d),Err(Rejected::AlreadyIssued));
        assert_eq!(again.prepare(s,&empty,spawn_egg::COW,Key::Mob(73),d).unwrap().claim().token,2);
        let mut lost=zero.clone();lost.issued.clear();assert!(Authority::restore(s,limits(),&empty,lost,&reg,Coverage::AllOwners,[]).is_err());
        let mut lim=limits();lim.token_limit=1;
        let cap=Authority::restore(s,lim,&empty,zero.clone(),&reg,Coverage::AllOwners,[]).unwrap();
        assert_eq!(cap.prepare(s,&empty,spawn_egg::COW,Key::Mob(75),d),Err(Rejected::Exhausted));
        let mut hist=limits();hist.history_limit=1;hist.live_limit=1;
        let cap=Authority::restore(s,hist,&empty,zero,&reg,Coverage::AllOwners,[]).unwrap();
        assert_eq!(cap.prepare(s,&empty,spawn_egg::COW,Key::Mob(75),d),Err(Rejected::Exhausted));
        println!("NORMAL_EGG_CORE_TRANSACTION_OK stale_wrong_body_refused=4 exact_cold_model=1 extra_missing_claim_refused=2 actual_dead_marker_retire=1 zero_claim_highwater=1 key_token_nonreuse=1 counter_history_exhaustion=2 no_serialization=1");
    }
    #[test]
    fn normal_egg_origin_core_stack_claims_and_scope(){
        let s=scope(1);let reg=ItemRegistry::new();let c=observed(s,0,[]);
        let five=[spawn_egg::CHICKEN,spawn_egg::COW,spawn_egg::PIG,spawn_egg::RABBIT,spawn_egg::SHEEP];
        let items=five.map(|id|ItemStack::new(&reg,id,2));
        assert_eq!(stack_claims(Coverage::AllOwners,&reg,items,5).unwrap().len(),5);
        assert_eq!(stack_claims(Coverage::Incomplete,&reg,items,5),Err(Rejected::Incomplete));
        assert_eq!(stack_claims(Coverage::AllOwners,&reg,items,4),Err(Rejected::Capacity));
        #[cfg(feature="qa-skeleton-egg-app")] assert_eq!(stack_claims(Coverage::AllOwners,&reg,[ItemStack::new(&reg,spawn_egg::SKELETON_HORSE,1)],8),Err(Rejected::Unsupported));
        let mut malformed=items[0];malformed.count=65;
        assert_eq!(stack_claims(Coverage::AllOwners,&reg,[malformed],8),Err(Rejected::Stack));
        assert_eq!(Authority::fresh(s,limits(),&c,&reg,Coverage::AllOwners,items),Err(Rejected::Stack));
        assert_eq!(Authority::fresh(Scope::SignedQa,limits(),&c,&reg,Coverage::AllOwners,[]),Err(Rejected::Scope));
        assert_eq!(Authority::fresh(Scope::Unverified,limits(),&c,&reg,Coverage::AllOwners,[]),Err(Rejected::Scope));
        let a=Authority::fresh(s,limits(),&c,&reg,Coverage::AllOwners,[]).unwrap();
        let valid=a.checkpoint(&c,&reg,Coverage::AllOwners,items).unwrap();assert_eq!(valid.items.len(),5);
        let mut extra=valid.clone();extra.items.push(extra.items[0]);
        assert!(Authority::restore(s,limits(),&c,extra,&reg,Coverage::AllOwners,items).is_err());
        assert!(Authority::restore(s,limits(),&c,valid,&reg,Coverage::AllOwners,[]).is_err());
        println!("NORMAL_EGG_CORE_STACK_SCOPE_OK source_allowlist=5 complete_multiset=1 unsupported_malformed_refused=2 unauthorized_activation_refused=3 no_stack_grant=1");
    }
}
