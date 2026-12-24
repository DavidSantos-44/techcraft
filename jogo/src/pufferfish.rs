//! Estado de inchaço e contato do baiacu, referência Java 1.21.1.
//! Sem segundo spawner/frota. Contadores de objetivo transitórios,
//! PuffState persistido; balde leva só os componentes comuns de peixe.
use crate::{math::{Aabb,Vec3},mobs::MobKind,shell::Difficulty};

#[repr(u8)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum PuffState {#[default] Small=0,Medium=1,Full=2}
impl PuffState{
    pub fn from_id(n:u8)->Option<Self>{match n{0=>Some(Self::Small),1=>Some(Self::Medium),2=>Some(Self::Full),_=>None}}
    pub fn scale(self)->f32{match self{Self::Small=>0.5,Self::Medium=>0.7,Self::Full=>1.0}}
    pub fn body(self)->(f32,f32){(0.35*self.scale(),0.7*self.scale())}
    pub fn sting(self)->Option<(f32,u32)>{match self{Self::Small=>None,Self::Medium=>Some((2.,60)),Self::Full=>Some((3.,120))}}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct PuffClock{inflate:u16,deflate:u16}
impl PuffClock{
    pub fn tick(&mut self,state:&mut PuffState,threat:bool){
        if threat{
            if self.inflate==0{self.inflate=1;self.deflate=0;}
            if *state==PuffState::Small{*state=PuffState::Medium;}
            else if self.inflate>40&&*state==PuffState::Medium{*state=PuffState::Full;}
            self.inflate=self.inflate.saturating_add(1);
        }else{
            self.inflate=0;
            if *state!=PuffState::Small{
                if self.deflate>60&&*state==PuffState::Full{*state=PuffState::Medium;}
                else if self.deflate>100&&*state==PuffState::Medium{*state=PuffState::Small;}
                self.deflate=self.deflate.saturating_add(1);
            }
        }
    }
}
/// Recorte do cooldown Java aplicado entre picadas de baiacu.
/// Outros tipos de dano ainda têm seu próprio caminho no TechCraft.
#[derive(Clone,Copy,Debug,Default)]
pub struct StingCooldown{remaining:u8,last:f32}
impl StingCooldown{
    pub fn tick(&mut self){self.remaining=self.remaining.saturating_sub(1);}
    pub fn expired(self)->bool{self.remaining==0}
    pub fn accept(&mut self,raw:f32)->Option<f32>{
        if !raw.is_finite()||raw<=0.{return None;}
        if self.remaining>10{
            if raw<=self.last{return None;}
            let delta=raw-self.last;self.last=raw;Some(delta)
        }else{self.last=raw;self.remaining=20;Some(raw)}
    }
}
pub fn player_damage(raw:f32,difficulty:Difficulty)->f32{
    match difficulty{Difficulty::Peaceful=>0.,Difficulty::Easy=>(raw*0.5+1.).min(raw),Difficulty::Normal=>raw,Difficulty::Hard=>raw*1.5}
}
pub fn mob_scary(kind:MobKind)->bool{
    // A lista Java 1.21.1 not_scary_for_pufferfish inclui squid/glow
    // squid e outras entidades aquáticas ainda não nesta tabela.
    !matches!(kind,MobKind::Squid|MobKind::GlowSquid)
}
pub fn mob_poisonable(kind:MobKind)->bool{
    // ignores_poison_and_regen=#undead; Spider.canBeAffected adds
    // its own poison immunity. Only types currently represented.
    !matches!(kind,MobKind::Zombie|MobKind::PigZombie|MobKind::Skeleton|MobKind::WitherSkeleton|MobKind::Spider)
}
pub fn inflate(a:Aabb,by:Vec3)->Aabb{Aabb{min:a.min-by,max:a.max+by}}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn puffer_state_thresholds_reset_and_damage(){
        let mut s=PuffState::Small;let mut c=PuffClock::default();
        c.tick(&mut s,true);assert_eq!(s,PuffState::Medium);
        for _ in 0..39{c.tick(&mut s,true);}assert_eq!(s,PuffState::Medium);
        c.tick(&mut s,true);assert_eq!(s,PuffState::Full);
        for _ in 0..61{c.tick(&mut s,false);}assert_eq!(s,PuffState::Full);
        c.tick(&mut s,false);assert_eq!(s,PuffState::Medium);
        for _ in 0..39{c.tick(&mut s,false);}assert_eq!(s,PuffState::Medium);
        c.tick(&mut s,false);assert_eq!(s,PuffState::Small);
        let mut c=PuffClock::default();let mut s=PuffState::Full;for _ in 0..62{c.tick(&mut s,false);}assert_eq!(s,PuffState::Medium);
        assert_eq!(PuffState::Small.sting(),None);assert_eq!(PuffState::Medium.sting(),Some((2.,60)));assert_eq!(PuffState::Full.sting(),Some((3.,120)));
        assert!(!mob_scary(MobKind::Squid)&&!mob_scary(MobKind::GlowSquid)&&mob_scary(MobKind::Pig));
        assert!(!mob_poisonable(MobKind::Zombie)&&!mob_poisonable(MobKind::Spider)&&mob_poisonable(MobKind::Pig));
        let mut gate=StingCooldown::default();assert_eq!(gate.accept(2.),Some(2.));assert_eq!(gate.accept(2.),None);
        gate.tick();assert_eq!(gate.accept(3.),Some(1.));for _ in 0..9{gate.tick();}assert_eq!(gate.accept(3.),Some(3.));
        assert_eq!(player_damage(3.,Difficulty::Easy),2.5);assert_eq!(player_damage(3.,Difficulty::Hard),4.5);
        println!("PUFFER_RULE_OK inflate=1 full=41 deflate_mid=62 small=102 poison=60_120 damage=2_3 cooldown=10");
    }
}
