//! Selected player-held native rider bow. Source facts 52032525656 and
//! 52033593169: integer charge, velocity, base damage, enchantment
//! effects and intangible (creative/ordinary Infinity) ammunition.
//! This does not rewrite the already-approved ordinary legacy bow.
use crate::{endgame::{Projectile,ProjectileKind,ProjectileOrigin},horse::skeleton_equipment::{Gear,Kind,Levels},item::{ItemId,ItemStack,ITEM_ARROW},math::Vec3};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct PlayerGearArrow{
    pub power:u8,pub punch:u8,pub fire_ticks:u16,pub critical:bool,pub intangible:bool,pub phase:u32,pub rng:u64,pub ammo:ItemStack,
}
impl PlayerGearArrow{
    pub(crate) fn valid(self)->bool{self.power<=5&&self.punch<=2&&self.fire_ticks<=2000&&self.phase<1_000_000_000
        &&self.ammo.count==1&&crate::tipped_arrow::is_ammo(self.ammo.item)&&self.ammo.durability.is_none()&&self.ammo.components.is_empty()
        &&self.ammo.shulker_box.is_none()&&self.ammo.hive_payload.is_none()&&self.ammo.fish_bucket_health.is_none()&&self.ammo.trim.is_none()}
    pub(crate) fn fits(self,p:&Projectile)->bool{
        self.valid()&&p.kind==ProjectileKind::PlayerArrow&&p.origin==ProjectileOrigin::Player&&p.damage==2.
            &&p.item.is_none()&&p.arrow_pickup.is_none()&&p.recoverable!=self.intangible&&(!p.creative_owner||self.intangible)
            &&p.arrow_effect==crate::tipped_arrow::effect(self.ammo.item)&&(!self.intangible||p.creative_owner||self.ammo.item==ITEM_ARROW)
    }
    /// Java applies Power to frozen arrow base, then speed in blocks/tick,
    /// ceil; critical adds one bounded draw from 0 through base/2+1.
    pub(crate) fn impact_damage(&mut self,speed_per_second:f32)->f32{
        if !speed_per_second.is_finite()||speed_per_second<=0.{return 0.}
        let base=(((f64::from(speed_per_second)/20.)*(2.+0.5*f64::from(self.power))).ceil().clamp(0.,i32::MAX as f64))as u64;
        let bonus=if self.critical{bounded(&mut self.rng,(base/2+2)as u32)as u64}else{0};
        (base+bonus).min(i32::MAX as u64)as f32
    }
    pub(crate) fn knockback_per_second(self,resistance:f32)->f32{f32::from(self.punch)*12.*(1.-resistance.clamp(0.,1.))}
}
pub(crate) fn next(rng:&mut u64)->u64{
    *rng=rng.wrapping_add(0x9e3779b97f4a7c15);let mut z=*rng;z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^(z>>31)
}
pub(crate) fn unit(rng:&mut u64)->f64{(next(rng)>>11)as f64/9007199254740992.}
fn bounded(rng:&mut u64,bound:u32)->u32{
    let bound=u64::from(bound);let limit=u64::MAX-u64::MAX%bound;
    loop{let n=next(rng);if n<limit{return (n%bound)as u32}}
}
pub(crate) fn charge_power(ticks:u32)->f32{
    let t=ticks as f32/20.;((t*t+t*2.)/3.).min(1.)
}
/// Source Infinity is an ammo-use modifier for the ordinary arrow only.
/// A survival user still must have an arrow present to start drawing.
pub(crate) fn intangible(levels:Levels,ammo:ItemId,creative:bool)->bool{
    creative||(levels.level(Kind::Infinity)>0&&ammo==ITEM_ARROW)
}
pub(crate) fn wear_bow(levels:Levels,random:f64)->Option<bool>{
    if !(0.0..1.0).contains(&random)||!levels.valid(Gear::Bow){return None}
    let level=f64::from(levels.level(Kind::Unbreaking));Some(random>=level/(level+1.))
}
fn triangle(draw:&mut impl FnMut()->f64)->Option<f64>{
    let a=draw();let b=draw();if !(0.0..1.0).contains(&a)||!(0.0..1.0).contains(&b){return None}Some(0.0172275*(a-b))
}
/// Actual source player shot speed 3 blocks/tick at full draw, independent
/// source spread and actual shooter delta movement. No claim of Java seed
/// parity; selected RNG is independent and archived for critical impact.
pub(crate) fn shot(eye:Vec3,look:Vec3,motion:Vec3,on_ground:bool,ticks:u32,levels:Levels,ammo:ItemStack,
    creative:bool,seed:u64,mut draw:impl FnMut()->f64)->Option<Projectile>{
    let charge=charge_power(ticks);
    if charge<0.1||!levels.valid(Gear::Bow)||!crate::tipped_arrow::is_ammo(ammo.item)||ammo.count==0
        ||![eye.x,eye.y,eye.z,look.x,look.y,look.z,motion.x,motion.y,motion.z].into_iter().all(f32::is_finite){return None}
    let len=f64::from(look.x).hypot(f64::from(look.y)).hypot(f64::from(look.z));if len<=1e-9{return None}
    let speed=f64::from(charge*3.)*20.;
    let mut v=[0.;3];for(i,x)in [look.x,look.y,look.z].into_iter().enumerate(){v[i]=(f64::from(x)/len+triangle(&mut draw)?)*speed;}
    let vel=Vec3::new(v[0]as f32+motion.x,v[1]as f32+if on_ground{0.}else{motion.y},v[2]as f32+motion.z);
    let intangible=intangible(levels,ammo.item,creative);
    let meta=PlayerGearArrow{power:levels.level(Kind::Power),punch:levels.level(Kind::Punch),fire_ticks:if levels.level(Kind::Flame)>0{2000}else{0},
        critical:charge==1.,intangible,phase:0,rng:seed,ammo:ItemStack{count:1,..ammo}};
    // BowItem's arrow origin is eye height minus 0.1.
    let mut p=Projectile::new(ProjectileKind::PlayerArrow,eye-Vec3::new(0.,0.1,0.),vel,2.).with_origin(ProjectileOrigin::Player);
    p.lifetime=3600.; // bounded native in-flight archive; in-ground lifecycle separate.
    p.creative_owner=creative;p.recoverable=!intangible;p.arrow_effect=crate::tipped_arrow::effect(ammo.item);
    // Exact ammo is owned by the selected profile, not the legacy dispenser-only PAC1.
    p.player_gear_arrow=Some(meta);
    meta.fits(&p).then_some(p)
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{item::{ItemRegistry,ITEM_BOW},math::IVec3};
    fn levels()->Levels{let mut b=[0;11];for (k,n)in[(Kind::Power,5),(Kind::Punch,2),(Kind::Flame,1),(Kind::Infinity,1),(Kind::Unbreaking,3)]{b[k as usize]=n;}
        Levels::from_bytes(Gear::Bow,b).unwrap()}
    #[test]fn skeleton_trap_player_gear_arrow_charge_motion_crit_and_infinity(){
        let items=ItemRegistry::new();let a=ItemStack::new(&items,ITEM_ARROW,1);let l=levels();
        let from=Vec3::new(8.5,230.,8.5);assert!(shot(from,Vec3::new(1.,0.,0.),Vec3::ZERO,true,2,l,a,false,11,||0.5).is_none());
        let p=shot(from,Vec3::new(1.,0.,0.),Vec3::new(2.,3.,1.),true,20,l,a,false,111,||0.5).unwrap();
        assert_eq!(p.pos,from-Vec3::new(0.,0.1,0.));assert_eq!(p.vel,Vec3::new(62.,0.,1.));assert!(!p.recoverable);
        let mut m=p.player_gear_arrow.unwrap();assert_eq!(m.fire_ticks,2000);assert!(m.critical);assert_eq!(m.knockback_per_second(0.),24.);
        let mut basic=m;basic.critical=false;assert_eq!(basic.impact_damage(60.),14.);
        let n=m.impact_damage(60.);assert!((14.0..=22.0).contains(&n));
        let spectral=ItemStack::new(&items,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,2);
        let s=shot(from,Vec3::new(1.,0.,0.),Vec3::new(2.,3.,1.),false,20,l,spectral,false,112,||0.5).unwrap();
        assert_eq!(s.vel.y,3.);assert!(s.recoverable);assert_eq!(s.player_gear_arrow.unwrap().ammo.item,spectral.item);assert!(s.arrow_pickup.is_none());
        assert_eq!(wear_bow(l,0.749),Some(false));assert_eq!(wear_bow(l,0.75),Some(true));assert_eq!(ITEM_BOW, Gear::Bow.item());
        println!("SKELETON_TRAP_PLAYER_GEAR_SHOT_OK source_charge=1 velocity3=1 inherited_motion=1 critical_bounded=1 infinity_normal_only=1");
    }
    #[test]fn skeleton_trap_player_gear_arrow_actual_twenty_hz_sweep(){
        let items=ItemRegistry::new();let from=Vec3::new(8.5,230.,8.5);let dir=Vec3::new(1.,0.,0.);
        let mut world=crate::world::World::new(956);world.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        for x in 4..15{for z in 4..15{for y in 225..235{world.set_block_quiet(IVec3::new(x,y,z),if y==225{crate::block::STONE}else{crate::block::AIR});}}}
        let p=shot(from,dir,Vec3::ZERO,true,20,levels(),ItemStack::new(&items,ITEM_ARROW,1),false,31,||0.5).unwrap();
        let mut a=p;let mut b=p;
        assert_eq!(crate::bow::step_player_arrow(&mut a,&world,&[],0.02),crate::bow::ArrowEvent::Flying);assert_eq!(a.pos,p.pos);
        assert_eq!(crate::bow::step_player_arrow(&mut a,&world,&[],0.03),crate::bow::ArrowEvent::Flying);
        assert_eq!(crate::bow::step_player_arrow(&mut b,&world,&[],0.05),crate::bow::ArrowEvent::Flying);assert_eq!(a,b);
        assert!((a.pos.x-p.pos.x-3.).abs()<1e-5);assert!((a.vel.x-59.4).abs()<1e-4);assert_eq!(a.vel.y,-1.);
        assert_eq!(a.player_gear_arrow.unwrap().fire_ticks,1999);
        println!("SKELETON_TRAP_PLAYER_GEAR_SWEEP_OK split_exact=1 actual_native_voxel=1 air99=1 gravity05=1");
    }
}
