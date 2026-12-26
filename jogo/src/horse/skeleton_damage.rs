//! Selected native skeleton trap damage cooldown arithmetic. Factual
//! source 52027226485: invulnerableTime>10, lastHurt comparison/difference,
//! normal hit stores lastHurt and resets to 20, initial trigger sets 60
//! on the four new riders and three newly created mounts. Not immunity.
use super::*;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct DamageWindow{ticks:u16,last:f32}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Hit{pub amount:f32,pub full:bool}
impl DamageWindow{
    pub(crate) fn ready()->Self{Self{ticks:0,last:0.}}
    pub(crate) fn initial()->Self{Self{ticks:60,last:0.}}
    pub(crate) fn ticks(self)->u16{self.ticks}
    pub(crate) fn advance(&mut self){self.ticks=self.ticks.saturating_sub(1);}
    pub(crate) fn hit(&mut self,amount:f32,bypass_cooldown:bool)->Option<Hit>{
        if !amount.is_finite()||amount<=0.{return None}
        if self.ticks>10&&!bypass_cooldown{
            if amount<=self.last{return None}
            let delta=amount-self.last;self.last=amount;return Some(Hit{amount:delta,full:false})
        }
        self.last=amount;self.ticks=20;Some(Hit{amount,full:true})
    }
}
impl HorseFleet{
    pub(crate) fn advance_skeleton_damage_windows(&mut self,w:&World,mobs:&mut [crate::mobs::Mob],mut active:impl FnMut(Vec3)->bool){
        let rows=&self.rows;
        self.trap_damage.retain(|id,window|{
            let Some(b)=rows.iter().find(|b|b.id==*id&&b.health>0.)else{return false;};
            if w.is_resident(b.pos.block_pos())&&active(b.pos){window.advance();}true
        });
        for m in mobs{
            if m.health>0.&&w.is_resident(m.pos.block_pos())&&active(m.pos){if let Some(v)=&mut m.trap_damage{v.advance();}}
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{equine_cargo::Species,horse_breeding::{Record,Life,Phenotype,Attributes},mobs::{Mob,MobKind}};
    #[test]fn skeleton_trap_damage_window_source_delta_and_bypass(){
        let mut w=DamageWindow::initial();assert_eq!(w.ticks(),60);
        assert_eq!(w.hit(4.,false),Some(Hit{amount:4.,full:false}));assert_eq!(w.hit(4.,false),None);
        assert_eq!(w.hit(6.,false),Some(Hit{amount:2.,full:false}));assert_eq!(w.ticks(),60);
        for _ in 0..49{w.advance();}assert_eq!(w.ticks(),11);assert_eq!(w.hit(5.,false),None);
        w.advance();assert_eq!(w.ticks(),10);assert_eq!(w.hit(5.,false),Some(Hit{amount:5.,full:true}));assert_eq!(w.ticks(),20);
        assert_eq!(w.hit(2.,true),Some(Hit{amount:2.,full:true}));assert_eq!(w.hit(3.,false),Some(Hit{amount:1.,full:false}));
        println!("SKELETON_TRAP_DAMAGE_WINDOW_OK initial60_not_immune=1 delta=1 threshold10=1 reset20=1 bypass=1");
    }
    #[test]fn skeleton_trap_damage_actual_native_mount_and_rider(){
        let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(11);
        for x in 5..14{for z in 5..14{for y in 229..235{w.set_block_quiet(IVec3::new(x,y,z),if y==229{crate::block::STONE}else{crate::block::AIR});}}}
        let mut f=HorseFleet::new(11);let rec=Record{id:81,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:15.,jump_strength:0.6,movement_speed:0.20000000298023224}};
        f.arm_selected_skeleton_trap(81,p,rec,0).unwrap();let mut mobs=Vec::new();f.commit_selected_skeleton_trap(81,&w,&mut mobs,4,||0.5).unwrap();
        assert!(f.equine(82).is_some_and(|v|v.species()==Species::Skeleton));assert_eq!(f.trap_damage[&81].ticks(),0);assert_eq!(f.trap_damage[&82].ticks(),60);
        assert!(f.hurt(82,4.,true).is_none());assert!(f.hurt(82,4.,true).is_none());assert!(f.hurt(82,5.5,true).is_none());
        assert_eq!(f.records()[1].health,9.5);
        assert!(!mobs[0].hurt(4.,Vec3::new(1.,0.,0.)));assert!(!mobs[0].hurt(4.,Vec3::new(1.,0.,0.)));assert!(!mobs[0].hurt(6.,Vec3::new(1.,0.,0.)));
        assert_eq!(mobs[0].health,14.);assert_eq!(mobs[0].vel,Vec3::ZERO);
        for _ in 0..5{f.advance_skeleton_damage_windows(&w,&mut mobs,|_|false);}assert_eq!(mobs[0].trap_damage.unwrap().ticks(),60);
        for _ in 0..50{f.advance_skeleton_damage_windows(&w,&mut mobs,|_|true);}assert_eq!(mobs[0].trap_damage.unwrap().ticks(),10);
        assert!(!mobs[0].hurt(4.,Vec3::new(1.,0.,0.)));assert_eq!(mobs[0].health,10.);assert!(mobs[0].vel.length()>0.);
        // Ordinary skeleton retains its historical direct damage behavior.
        let mut ordinary=Mob::new(MobKind::Skeleton,p,937);ordinary.hurt(4.,Vec3::ZERO);ordinary.hurt(4.,Vec3::ZERO);assert_eq!(ordinary.health,12.);
        println!("SKELETON_TRAP_DAMAGE_NATIVE_OK actual_mount=1 actual_rider=1 delta_fraction=1 no_delta_knockback=1 remote_frozen=1 legacy_unchanged=1");
    }
}
