//! Narrow signed QA path: real splash magic against player and one
//! persistent Witch. Other sources/entities retain the existing motor.
use crate::{alchemy::{EffectKind,InstantOutcome,InstantSource},damage_window::{Admission,DamageWindow},endgame::ProjectileOrigin,mobs::{Mob,MobKind},survival::SurvivalState,math::{IVec3,Vec3},world::World,block::{BlockId,GOLD_BLOCK,EMERALD_BLOCK,DIAMOND_BLOCK}};
pub const SEED:u64=910109;
pub const WITCH_ID:u64=91010901;
const MARKERS:[(IVec3,BlockId);3]=[(IVec3::new(1,141,1),GOLD_BLOCK),(IVec3::new(2,141,1),EMERALD_BLOCK),(IVec3::new(3,141,1),DIAMOND_BLOCK)];
pub fn mark(w:&mut World){assert_eq!(w.seed,SEED);for(p,b)in MARKERS{w.set_block_quiet(p,b);}}
pub fn scope(w:&World)->bool{w.seed==SEED&&w.dimension==crate::dimension::Dimension::Overworld&&MARKERS.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)}
#[derive(Clone,Copy,Debug,Default)]
pub struct Trial{pub player:DamageWindow,pub witch:DamageWindow,clock:f32,credit:u8}
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub struct Report{pub admitted:bool,pub applied:f32,pub died:bool,pub player_credit:bool,pub player_cause:bool}
fn amount(a:Admission)->f32{match a{Admission::Full(v)|Admission::Difference(v)=>v}}
pub fn resistance(amount:f32,amp:Option<u8>)->f32{
    let Some(amp)=amp else{return amount;};
    (amount*(25-5*(i32::from(amp)+1)) as f32/25.).max(0.)
}
fn protection(amount:f32,epf:u32)->f32{amount*(1.-epf.min(20) as f32/25.)}
fn player_owner(source:InstantSource)->bool{source==InstantSource::IndirectMagic{owner:ProjectileOrigin::Player}}
impl Trial{
    pub fn tick(&mut self,dt:f32){
        if !dt.is_finite()||dt<=0.{return;}self.clock+=dt.min(0.25);
        while self.clock+1e-6>=0.05{self.clock=(self.clock-0.05).max(0.);self.player.tick();self.witch.tick();self.credit=self.credit.saturating_sub(1);}
    }
    pub fn apply_player(&mut self,s:&mut SurvivalState,outcome:InstantOutcome)->Report{
        if s.mode.is_creative()||s.is_dead(){return Report::default();}
        if let InstantOutcome::Heal(n)=outcome{s.health=(s.health+n).min(crate::survival::MAX_HEALTH);return Report::default();}
        let Some(hit)=self.player.admit_magic(outcome)else{return Report::default();};
        let epf=s.armor.iter().flatten().map(|a|u32::from(a.enchants.level(crate::enchant::Enchantment::Protection))).sum();
        let applied=protection(resistance(amount(hit.admission),s.effects.amplifier(EffectKind::Resistance)),epf);
        let died=s.damage(applied);Report{admitted:true,applied,died,..Report::default()}
    }
    pub fn apply_witch(&mut self,m:&mut Mob,outcome:InstantOutcome)->Report{
        if m.kind!=MobKind::Witch||m.id!=WITCH_ID||m.health<=0.{return Report::default();}
        if let InstantOutcome::Heal(n)=outcome{m.health=(m.health+n).min(m.def().max_health);return Report::default();}
        let Some(hit)=self.witch.admit_magic(outcome)else{return Report::default();};
        let player_cause=player_owner(hit.source);
        if player_cause{self.credit=100;}
        let own=matches!(hit.source,InstantSource::IndirectMagic{owner:ProjectileOrigin::Mob{kind:MobKind::Witch,id}} if id==m.id);
        let applied=if own{0.}else{resistance(amount(hit.admission),m.effects.amplifier(EffectKind::Resistance))*0.15};
        let died=m.hurt(applied,Vec3::ZERO);
        Report{admitted:true,applied,died,player_credit:self.credit>0,player_cause}
    }
}
#[cfg(test)]
#[test]
fn magic_qa_player_witch_core(){
    use crate::alchemy::{EffectKind::Harming,instant_outcome};
    let src=InstantSource::IndirectMagic{owner:ProjectileOrigin::Player};
    let outcome=|level|instant_outcome(Harming,level,1.,false,src).unwrap();
    let mut p=SurvivalState::new();p.effects.apply(EffectKind::Resistance,0,10.);
    let mut t=Trial::default();let first=t.apply_player(&mut p,outcome(0));
    assert!((first.applied-4.8).abs()<1e-5);assert_eq!(t.apply_player(&mut p,outcome(0)),Report::default());
    let second=t.apply_player(&mut p,outcome(1));assert!((second.applied-4.8).abs()<1e-5);
    for _ in 0..10{t.tick(0.05);}assert!((t.apply_player(&mut p,outcome(0)).applied-4.8).abs()<1e-5);
    let mut w=Mob::new(MobKind::Witch,Vec3::ZERO,WITCH_ID);
    let r=t.apply_witch(&mut w,outcome(1));assert!((r.applied-1.8).abs()<1e-5&&r.player_credit&&r.player_cause);
    for _ in 0..10{t.tick(0.05);}
    let unknown=instant_outcome(Harming,0,1.,false,InstantSource::IndirectMagic{owner:ProjectileOrigin::Unknown}).unwrap();
    let r=t.apply_witch(&mut w,unknown);assert!((r.applied-0.9).abs()<1e-5&&r.player_credit&&!r.player_cause);
    for _ in 0..100{t.tick(0.05);}assert!(!t.apply_witch(&mut w,unknown).player_credit);
    println!("MAGIC_QA_CORE_OK resistance=4.8 difference=4.8 witch=1.8 credit100=1 unknown=1");
}
