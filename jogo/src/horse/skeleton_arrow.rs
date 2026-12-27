//! Selected source mob bow arithmetic, spread, actual native voxel sweep.
//! Source facts 52029397438, 52028295564. No ordinary arrow changes.
use crate::{endgame::{Projectile,ProjectileKind,ProjectileOrigin},math::Vec3,mobs::MobKind,horse::skeleton_equipment::{Levels,Kind}};
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct TrapArrow{pub base:f64,pub power:u8,pub punch:u8,pub flame:bool,pub phase:u32}
impl TrapArrow{
    pub(crate) fn valid(self)->bool{self.base.is_finite()&&(0.0..=16.0).contains(&self.base)&&self.power<=5&&self.punch<=2&&self.phase<1_000_000_000}
    pub(crate) fn fits(self,p:&Projectile)->bool{
        self.valid()&&p.kind==ProjectileKind::SkeletonArrow&&matches!(p.origin,ProjectileOrigin::Mob{kind:MobKind::Skeleton,id} if id>0&&id&1==1)
            &&!p.recoverable&&!p.creative_owner&&p.item.is_none()&&p.arrow_effect.is_none()&&p.arrow_pickup.is_none()&&p.damage==self.base as f32
    }
    pub(crate) fn impact_damage(self,speed_per_second:f32)->f32{
        if !speed_per_second.is_finite()||speed_per_second<=0.{return 0.}
        ((f64::from(speed_per_second)/20.)*(self.base+0.5*f64::from(self.power))).ceil().clamp(0.,i32::MAX as f64)as f32
    }
    pub(crate) fn knockback_per_second(self,resistance:f32)->f32{f32::from(self.punch)*12.*(1.-resistance.clamp(0.,1.))}
}
fn triangle(draw:&mut impl FnMut()->f64,mean:f64,span:f64)->Option<f64>{
    let a=draw();let b=draw();if !(0.0..1.0).contains(&a)||!(0.0..1.0).contains(&b){return None}Some(mean+span*(a-b))
}
pub(crate) fn native_shot(owner:u64,from:Vec3,feet:Vec3,target_height:f32,charge:f32,difficulty:u8,levels:Levels,mut unit:impl FnMut()->f64)->Option<Projectile>{
    if owner==0||owner&1==0||difficulty>3||!(0.0..=1.0).contains(&charge)||!target_height.is_finite()||target_height<=0.||!levels.valid(crate::horse::skeleton_equipment::Gear::Bow){return None}
    let base=f64::from(charge*2.0_f32)+triangle(&mut unit,0.57425,f64::from(difficulty)*0.11)?;
    let delta=feet-from;let horizontal=delta.x.hypot(delta.z)as f64;let aim=[f64::from(delta.x),f64::from(delta.y)+f64::from(target_height)/3.+horizontal*0.2,f64::from(delta.z)];
    let len=(aim[0]*aim[0]+aim[1]*aim[1]+aim[2]*aim[2]).sqrt();if !len.is_finite()||len<1e-9{return None}
    let spread=0.0172275*f64::from(14-4*difficulty);let mut v=[0.;3];for i in 0..3{v[i]=(aim[i]/len+triangle(&mut unit,0.,spread)?)*f64::from(1.6_f32)*20.;}
    let meta=TrapArrow{base,power:levels.level(Kind::Power),punch:levels.level(Kind::Punch),flame:levels.level(Kind::Flame)>0,phase:0};
    let mut p=Projectile::new(ProjectileKind::SkeletonArrow,from,Vec3::new(v[0]as f32,v[1]as f32,v[2]as f32),base as f32).with_origin(ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:owner});p.trap_arrow=Some(meta);
    meta.fits(&p).then_some(p)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn skeleton_trap_arrow_source_base_spread_damage_and_punch(){
        let mut b=[0u8;11];b[Kind::Power as usize]=3;b[Kind::Punch as usize]=2;b[Kind::Flame as usize]=1;
        let l=Levels::from_bytes(crate::horse::skeleton_equipment::Gear::Bow,b).unwrap();
        let mut draws=[0.75,0.25,0.5,0.5,0.5,0.5,0.5,0.5].into_iter();
        let p=native_shot(81,Vec3::ZERO,Vec3::new(10.,0.,0.),1.8,1.,2,l,||draws.next().unwrap()).unwrap();
        let m=p.trap_arrow.unwrap();assert!(draws.next().is_none());assert!((m.base-2.68425).abs()<1e-9);
        assert!((p.vel.length()-32.).abs()<1e-5);assert_eq!(m.impact_damage(p.vel.length()),7.);assert_eq!(m.knockback_per_second(0.),24.);assert!(m.flame);
        assert_eq!(m.knockback_per_second(0.5),12.);
        println!("SKELETON_TRAP_ARROW_SOURCE_OK base_triangle=1 spread_order=1 speed1_6=1 impact_ceil=1 power_half_per_level=1 punch0_6=1 flame=1");
    }
    #[test]fn skeleton_trap_arrow_actual_native_ticks_and_legacy_deflect(){
        let mut w=crate::world::World::new(11);let from=Vec3::new(8.5,230.,8.5);
        w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        for x in 4..15{for z in 4..15{for y in 225..235{w.set_block_quiet(crate::math::IVec3::new(x,y,z),if y==225{crate::block::STONE}else{crate::block::AIR});}}}
        assert!(w.is_resident(from.block_pos()));
        let l=Levels::default();let p=native_shot(81,from,from+Vec3::new(5.,0.,0.),1.8,1.,2,l,||0.5).unwrap();
        let mut a=p;let mut b=p;let ev=crate::endgame::step_projectile(&mut a,&w,Vec3::ZERO,false,0.02);assert_eq!(ev,crate::endgame::ProjectileEvent::Flying);assert_eq!(a.pos,from);
        assert_eq!(crate::endgame::step_projectile(&mut a,&w,Vec3::ZERO,false,0.03),crate::endgame::ProjectileEvent::Flying);assert_eq!(crate::endgame::step_projectile(&mut b,&w,Vec3::ZERO,false,0.05),crate::endgame::ProjectileEvent::Flying);assert_eq!(a,b);
        assert!((a.vel.y-(p.vel.y*0.99-1.)).abs()<1e-5,"actual y={} expected={} pos={:?} fluid={}",a.vel.y,p.vel.y*0.99-1.,a.pos,crate::fluid::water_contains_point(&w,a.pos));assert!(a.pos.x>from.x+1.);
        assert!(a.deflect_skeleton_arrow());assert!(a.trap_arrow.is_none());assert_eq!(a.kind,ProjectileKind::PlayerArrow);
        println!("SKELETON_TRAP_ARROW_TICK_OK actual_sweep=1 split_exact=1 source_drag_gravity=1 legacy_deflect_clear=1");
    }
}
