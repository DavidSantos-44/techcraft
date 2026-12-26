//! Candidate periodic adult scute countdown. Java 1.21.1 source
//! interval is one exclusive 6000 draw added to 6000 ticks.
//! Explicit selected body and caller-owned completed active tick/draw;
//! no production scheduler, ambient RNG, or save-version promotion.
//! The typed ASC1 envelope is a codec proof, not yet a DVXL section.
use crate::{armadillo::CAP,drops::{DroppedItem,DROP_ARCHIVE_LIMIT,validate_archive},
    item::{ItemRegistry,ItemStack,ITEM_ARMADILLO_SCUTE},math::Vec3,
    mobs::{Mob,MobKind},slime_spawn::NaturalDraws};

pub const MIN_TICKS:u16=6000;
pub const DRAW_BOUND:u32=6000;
pub const MAX_TICKS:u16=11999;
pub fn interval(draw:u32)->Option<u16>{
    (draw<DRAW_BOUND).then(||MIN_TICKS+draw as u16)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Record{pub id:u64,pub remaining:u16}
impl Record{
    fn valid(self)->bool{self.id!=0&&(1..=MAX_TICKS).contains(&self.remaining)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Tick{Dormant,Counting,Shed}
impl Record{
    pub fn begin(body:&Mob,rng:&mut impl NaturalDraws)->Option<Self>{
        if !eligible_body(body){return None;}
        let remaining=interval(rng.bounded(DRAW_BOUND)?)?;
        Some(Self{id:body.id,remaining})
    }
    /// A missing capacity/catalog/RNG input refuses the terminal step
    /// without publishing a drop or changing the countdown. The
    /// archive capacity guard is TechCraft safety, not a Java gamerule.
    pub fn tick(&mut self,body:&Mob,active:bool,items:&ItemRegistry,drops:&mut Vec<DroppedItem>,rng:&mut impl NaturalDraws)->Option<Tick>{
        if !self.valid()||self.id!=body.id||body.kind!=MobKind::Armadillo||!body.armadillo_source_threat_selected()
            ||body.eco_id.is_some()||!body.health.is_finite(){return None;}
        if !active||body.health<=0.||body.is_juvenile(){return Some(Tick::Dormant);}
        if self.remaining>1{
            self.remaining-=1;return Some(Tick::Counting);
        }
        if drops.len()>=DROP_ARCHIVE_LIMIT||validate_archive(drops,items).is_err(){return None;}
        let stack=ItemStack::new(items,ITEM_ARMADILLO_SCUTE,1);
        // Existing entity-item ground carrier; no Java trajectory or
        // sound parity claim in this countdown proof.
        let drop=DroppedItem::new(stack,body.pos+Vec3::new(0.,0.35,0.),Vec3::new(0.,1.4,0.));
        validate_archive(std::slice::from_ref(&drop),items).ok()?;
        let next=interval(rng.bounded(DRAW_BOUND)?)?;
        drops.push(drop);self.remaining=next;Some(Tick::Shed)
    }
}
fn eligible_body(m:&Mob)->bool{
    m.kind==MobKind::Armadillo&&m.armadillo_source_threat_selected()&&m.eco_id.is_none()&&m.id!=0&&m.health.is_finite()&&m.health>0.
}
pub fn encode(rows:&[Record])->Option<Vec<u8>>{
    if rows.len()>CAP||rows.iter().any(|r|!r.valid()){return None;}
    let mut sorted=rows.to_vec();sorted.sort_unstable_by_key(|r|r.id);
    if sorted.windows(2).any(|w|w[0].id==w[1].id){return None;}
    let mut out=Vec::with_capacity(6+sorted.len()*10);
    out.extend_from_slice(b"ASC1");out.extend_from_slice(&(sorted.len()as u16).to_le_bytes());
    for r in sorted{out.extend_from_slice(&r.id.to_le_bytes());out.extend_from_slice(&r.remaining.to_le_bytes());}
    Some(out)
}
pub fn decode(data:&[u8])->Option<Vec<Record>>{
    if data.get(..4)?!=b"ASC1"{return None;}
    let count=u16::from_le_bytes(data.get(4..6)?.try_into().ok()?)as usize;
    if count>CAP||data.len()!=6+10*count{return None;}
    let mut rows=Vec::with_capacity(count);
    for b in data[6..].chunks_exact(10){
        let r=Record{id:u64::from_le_bytes(b[..8].try_into().ok()?),remaining:u16::from_le_bytes(b[8..10].try_into().ok()?)};
        if !r.valid()||rows.last().is_some_and(|p:&Record|p.id>=r.id){return None;}
        rows.push(r);
    }
    Some(rows)
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::GRASS,math::IVec3,world::World};
    struct Script{draws:Vec<u32>,bounds:Vec<u32>}
    impl NaturalDraws for Script{
        fn unit(&mut self)->Option<f32>{panic!("no float draw for scute time")}
        fn bounded(&mut self,b:u32)->Option<u32>{self.bounds.push(b);if self.draws.is_empty(){None}else{Some(self.draws.remove(0))}}
    }
    #[test]
    fn armadillo_scute_exact_countdown_and_atomic_ground(){
        for draw in 0..6000{assert_eq!(interval(draw),Some(6000+draw as u16));}
        assert_eq!(interval(6000),None);assert_eq!(interval(u32::MAX),None);
        let items=ItemRegistry::new();let p=Vec3::new(8.5,150.,8.5);
        let mut w=World::new(120);for x in 4..=12{for z in 4..=12{
            w.set_block_quiet(IVec3::new(x,149,z),GRASS);
            for y in 150..154{w.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
        }}
        let mut body=Mob::new(MobKind::Armadillo,p,901);
        let mut rng=Script{draws:vec![0,5999,7],bounds:vec![]};
        assert!(Record::begin(&body,&mut rng).is_none());assert!(rng.bounds.is_empty());
        assert!(body.select_armadillo_source_threat_qa());body.make_juvenile();
        let mut clock=Record::begin(&body,&mut rng).unwrap();assert_eq!(clock.remaining,MIN_TICKS);
        let mut ground=Vec::new();
        for _ in 0..100{assert_eq!(clock.tick(&body,true,&items,&mut ground,&mut rng),Some(Tick::Dormant));}
        assert_eq!(clock.remaining,MIN_TICKS);assert_eq!(rng.bounds,vec![6000]);
        let mut grown=Mob::new(MobKind::Armadillo,p,901);assert!(grown.select_armadillo_source_threat_qa());
        for _ in 0..50{assert_eq!(clock.tick(&grown,false,&items,&mut ground,&mut rng),Some(Tick::Dormant));}
        assert_eq!(clock.remaining,6000);
        for _ in 0..5999{assert_eq!(clock.tick(&grown,true,&items,&mut ground,&mut rng),Some(Tick::Counting));}
        assert_eq!(clock.remaining,1);assert!(ground.is_empty());assert_eq!(rng.bounds.len(),1);
        let encoded=encode(&[clock]).unwrap();assert_eq!(encoded.len(),16);assert_eq!(&encoded[..4],b"ASC1");
        let mut cold=decode(&encoded).unwrap()[0];assert_eq!(cold,clock);
        // A rolled adult keeps the same periodic timer; do not make
        // shell pose another undocumented gate.
        let mut mobs=[grown];crate::armadillo::update_threats(&mut mobs,&w,p,true,0.05);
        assert!(mobs[0].armadillo_rolled());
        let filler=DroppedItem::new(ItemStack::new(&items,crate::item::ITEM_DIRT,1),p,Vec3::ZERO);
        let mut full=vec![filler;DROP_ARCHIVE_LIMIT];
        assert!(cold.tick(&mobs[0],true,&items,&mut full,&mut rng).is_none());
        assert_eq!(cold.remaining,1);assert_eq!(full.len(),DROP_ARCHIVE_LIMIT);assert_eq!(rng.bounds.len(),1);
        full.pop();assert_eq!(cold.tick(&mobs[0],true,&items,&mut full,&mut rng),Some(Tick::Shed));
        assert_eq!(cold.remaining,11999);assert_eq!(full.len(),DROP_ARCHIVE_LIMIT);
        assert_eq!(full.last().unwrap().stack.item,ITEM_ARMADILLO_SCUTE);assert_eq!(full.last().unwrap().stack.count,1);
        assert_eq!(rng.bounds,vec![6000,6000]);assert_eq!(rng.draws,vec![7]);
        assert_eq!(cold.tick(&mobs[0],true,&items,&mut full,&mut rng),Some(Tick::Counting));
        assert_eq!(cold.remaining,11998);assert_eq!(full.iter().filter(|d|d.stack.item==ITEM_ARMADILLO_SCUTE).count(),1);
        let bad=Record{id:901,remaining:1};let mut bad_rng=Script{draws:vec![6000],bounds:vec![]};
        let mut bad_clock=bad;assert!(bad_clock.tick(&mobs[0],true,&items,&mut ground,&mut bad_rng).is_none());
        assert_eq!(bad_clock,bad);assert!(ground.is_empty());
        assert!(encode(&[clock,clock]).is_none());
        assert!(encode(&[Record{remaining:0,..clock}]).is_none());
        assert!(encode(&[Record{remaining:12000,..clock}]).is_none());
        let mut wrong=encoded.clone();wrong.push(0);assert!(decode(&wrong).is_none());
        let changed=encode(&[Record{id:903,..clock},clock]).unwrap();
        assert_eq!(decode(&changed).unwrap(),vec![clock,Record{id:903,..clock}]);
        println!("ARMADILLO_SCUTE_COUNTDOWN_OK interval_cases=6000 adult_only=1 dormant=1 due_exact=6000 rolled_allowed=1 pending_cold=1 capacity_atomic=1 malformed_rng_atomic=1 one_drop=1 reset_max=11999 asc1_codec=1 no_normal_activation=1");
    }
}
