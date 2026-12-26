//! Pure, QA-only Java 1.21.1 pearl contract. Position uses blocks and
//! motion blocks per *game tick* (20 Hz), not render-frame seconds.
//! No projectile registry, save version, World/App call, or RNG code from
//! Java. The caller must provide the verified collision and medium.
pub const LAUNCH_SPEED: f64 = 1.5;
pub const INACCURACY: f64 = 1.0;
pub const TRIANGLE_SCALE: f64 = 0.0172275;
pub const GRAVITY: f64 = 0.03;
pub const AIR_DRAG: f64 = 0.99_f32 as f64;
pub const WATER_DRAG: f64 = 0.8_f32 as f64;
pub const RAW_FALL_DAMAGE: f32 = 5.0;
pub const COOLDOWN_TICKS: u8 = 20;
pub type Vec3d = [f64;3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub position: Vec3d,
    pub motion: Vec3d,
}
impl Flight {
    pub fn new(position: Vec3d, motion: Vec3d) -> Option<Self> {
        position.iter().chain(motion.iter()).all(|v| v.is_finite())
            .then_some(Self{position,motion})
    }

    /// The launch caller supplies the look vector (Java yaw/pitch
    /// trig is an independent concern), six independent doubles in
    /// [0,1), and owner movement in blocks per tick. Normalize once,
    /// then add triangular deviation, multiply by speed, and inherit
    /// x/z owner motion; y is inherited only when not grounded.
    /// No RNG sequence or lookup-table trig equivalence is claimed.
    pub fn launch(position:Vec3d, direction:Vec3d, samples:[f64;6],
        owner_motion:Vec3d, grounded:bool)->Option<Self>{
        if !direction.iter().chain(owner_motion.iter()).all(|v|v.is_finite())
            || !samples.iter().all(|v|(0.0..1.0).contains(v)){return None;}
        let length=(direction[0]*direction[0]+direction[1]*direction[1]+direction[2]*direction[2]).sqrt();
        if !length.is_finite()||length<1e-4{return None;}
        let mut motion=[0.;3];
        for i in 0..3{
            let noise=(TRIANGLE_SCALE*INACCURACY)*(samples[2*i]-samples[2*i+1]);
            let own=if i==1&&grounded{0.}else{owner_motion[i]};
            motion[i]=(direction[i]/length+noise)*LAUNCH_SPEED+own;
        }
        Self::new(position,motion)
    }

    /// No collision on this game tick. The swept segment ends at
    /// position + old motion; drag and gravity affect the next tick.
    /// The medium is queried at the current projectile position.
    pub fn advance_clear(self, in_water: bool) -> Option<Self> {
        let drag=if in_water{WATER_DRAG}else{AIR_DRAG};
        let next=[self.position[0]+self.motion[0],self.position[1]+self.motion[1],
            self.position[2]+self.motion[2]];
        let motion=[self.motion[0]*drag,self.motion[1]*drag-GRAVITY,self.motion[2]*drag];
        Self::new(next,motion)
    }

    /// A confirmed hit resolves from the pearl's pre-movement position,
    /// not the endpoint of the swept segment or the impacted block center.
    /// Damage is a raw fall-source amount; actual armor/enchantment,
    /// Resistance, absorption and gamemode reductions belong to the owner.
    pub fn impact(self, owner_valid: bool, owner_motion: Vec3d) -> Impact {
        if !owner_valid || !owner_motion.iter().all(|v|v.is_finite()) {
            return Impact::Discard;
        }
        Impact::OwnerTeleport{destination:self.position, retained_motion:owner_motion,
            raw_fall_damage:RAW_FALL_DAMAGE, reset_fall:true}
    }

    /// A resolved gateway transition moves the pearl, not its owner.
    /// Destination search and portal cadence must be supplied by the
    /// gateway system; there is no owner damage on this event itself.
    pub fn gateway(self, destination: Vec3d) -> Option<Self> {
        Self::new(destination,[0.0,-1.0,0.0])
    }
}

/// Only the block part of the swept old-motion segment. Entity and
/// hanging-item candidates need separate arbitration before resolving
/// contact. No chunk is loaded or treated as a physical wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BlockSegment {
    Clear,
    Block(crate::raycast::RayHit),
    Gateway(crate::raycast::RayHit),
    Missing(crate::math::IVec3),
    Invalid,
}
pub fn block_segment(world:&crate::world::World, flight:Flight)->BlockSegment{
    use crate::math::Vec3;
    let origin=Vec3::new(flight.position[0] as f32,flight.position[1] as f32,flight.position[2] as f32);
    let delta=Vec3::new(flight.motion[0] as f32,flight.motion[1] as f32,flight.motion[2] as f32);
    let distance=delta.length();
    if !crate::vehicle::finite(origin)||!crate::vehicle::finite(delta)||!distance.is_finite(){
        return BlockSegment::Invalid;
    }
    if !world.is_resident(origin.block_pos()){return BlockSegment::Missing(origin.block_pos());}
    if distance<1e-6{return BlockSegment::Clear;}
    let Some(hit)=crate::raycast::raycast_pearl_kinematics_block(world,origin,delta*(1.0/distance),distance)else{
        return BlockSegment::Clear;
    };
    if !world.is_resident(hit.block){return BlockSegment::Missing(hit.block);}
    if hit.id==crate::block::END_GATEWAY {BlockSegment::Gateway(hit)}else{BlockSegment::Block(hit)}
}

/// Non-mutating arbitration of the actual resident TechCraft terrain,
/// ordinary mob AABBs and hanging geometry. This is an engine contact
/// adapter, not a claim that every Java entity is pickable or has this
/// hit margin. The owner is not in the mob list. Special entities and
/// portal transitions are deliberately not resolved by this adapter.
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum SegmentContact {
    Clear(Flight),
    Block(crate::raycast::RayHit),
    Gateway(crate::raycast::RayHit),
    Mob(u64),
    Hanging(crate::painting::HangingTarget),
    Pending(crate::math::IVec3),
    Invalid,
}
pub fn resident_contact(world:&crate::world::World, flight:Flight,
    mobs:&[crate::mobs::Mob])->SegmentContact{
    use crate::math::Vec3;
    let origin=Vec3::new(flight.position[0] as f32,flight.position[1] as f32,flight.position[2] as f32);
    let delta=Vec3::new(flight.motion[0] as f32,flight.motion[1] as f32,flight.motion[2] as f32);
    let distance=delta.length();
    if !crate::vehicle::finite(origin)||!crate::vehicle::finite(delta)||!distance.is_finite(){
        return SegmentContact::Invalid;
    }
    if !world.is_resident(origin.block_pos()){return SegmentContact::Pending(origin.block_pos());}
    let advance=|| flight.advance_clear(crate::block::is_water(world.get_block(origin.block_pos())))
        .map_or(SegmentContact::Invalid,SegmentContact::Clear);
    if distance<1e-6{return advance();}
    let direction=delta*(1./distance);
    let block=crate::raycast::raycast_pearl_kinematics_block(world,origin,direction,distance);
    let cutoff=block.map_or(distance,|hit|hit.distance);
    // A candidate strictly before the block/unknown boundary is known
    // even when later cells are absent. Never create a terminal contact
    // at the absent boundary itself.
    let hanging=world.projectile_hanging_hit(origin,direction,cutoff)
        .filter(|(_,d)|block.is_none()||*d<cutoff);
    let limit=hanging.map_or(cutoff,|(_,d)|d);
    let terminal=block.is_some()||hanging.is_some();
    let mob=mobs.iter()
        .filter(|m|m.health.is_finite()&&m.health>0.&&crate::vehicle::finite(m.pos)
            &&world.is_resident(m.pos.block_pos()))
        .filter_map(|m|crate::endgame::ray_hit_aabb(m.aabb(),origin,direction,limit)
            .filter(|d|d.is_finite()&&(!terminal||*d<limit)).map(|d|(m.id,d)))
        .min_by(|a,b|a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    if let Some((id,_))=mob{return SegmentContact::Mob(id);}
    if let Some((target,_))=hanging{return SegmentContact::Hanging(target);}
    match block {
        Some(hit) if !world.is_resident(hit.block)=>SegmentContact::Pending(hit.block),
        Some(hit) if hit.id==crate::block::END_GATEWAY=>SegmentContact::Gateway(hit),
        Some(hit)=>SegmentContact::Block(hit),
        None=>advance(),
    }
}

/// EndPortalBlock shape in Java 1.21.1 is y 6/16..12/16, and
/// the pearl has a 0.25 x 0.25 body. Check current body before its
/// movement, after a non-terminal ray; this is NOT a swept impact.
#[cfg(feature="qa-pearl-end-transit-native")]
pub(crate) fn end_portal_contact(w:&crate::world::World,f:Flight)->bool{
    use crate::math::IVec3;
    let p=f.position;
    if !p.iter().all(|v|v.is_finite()){return false;}
    let min=[p[0]-0.125,p[1],p[2]-0.125];let max=[p[0]+0.125,p[1]+0.25,p[2]+0.125];
    for z in min[2].floor()as i32..=max[2].floor()as i32{for y in min[1].floor()as i32..=max[1].floor()as i32{for x in min[0].floor()as i32..=max[0].floor()as i32{
        let b=IVec3::new(x,y,z);
        if w.is_resident(b)&&w.get_block(b)==crate::block::FINAL_PORTAL&&
            min[0]<f64::from(x)+1.&&max[0]>f64::from(x)&&min[2]<f64::from(z)+1.&&max[2]>f64::from(z)&&
            min[1]<f64::from(y)+0.75&&max[1]>f64::from(y)+0.375{return true;}
    }}}
    false
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Impact {
    Discard,
    OwnerTeleport{destination:Vec3d,retained_motion:Vec3d,raw_fall_damage:f32,reset_fall:bool},
}

/// Result of the fall-source damage stage only. Owner travel is already
/// planned separately; refusing damage must not cancel a valid teleport.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct FallDamage {
    pub admitted_raw:f32,
    pub reduced:f32,
    pub absorbed:f32,
    pub health_lost:f32,
    pub died:bool,
}

/// Headless fall-source QA. Protection is read from equipped stacks.
/// Feather Falling is an explicit verified input for the future boots
/// adapter, not a hidden enchantment nibble; no new registry or save
/// interpretation. Fall bypasses base armor/wear, not the hit window,
/// Resistance, protection effects or absorption.
pub fn apply_fall_damage_qa(s:&mut crate::survival::SurvivalState,
    window:&mut crate::damage_window::DamageWindow,raw:f32,feather_falling:u8)
    ->Option<FallDamage>{
    use crate::{alchemy::EffectKind,damage_window::Admission,enchant::Enchantment};
    if feather_falling>4||!raw.is_finite()||raw<=0.||s.mode.is_creative()||s.is_dead(){return None;}
    let admission=window.admit(raw,false)?;
    let admitted_raw=match admission{Admission::Full(v)|Admission::Difference(v)=>v};
    let resistance=s.effects.amplifier(EffectKind::Resistance).map_or(25i32,|a|(25-5*(i32::from(a)+1)).max(0));
    let resist=admitted_raw*(resistance as f32)/25.;
    let epf=s.armor.iter().flatten().map(|stack|u32::from(stack.enchants.level(Enchantment::Protection)))
        .sum::<u32>()+3*u32::from(feather_falling);
    let reduced=resist*(1.-(epf.min(20) as f32)/25.);
    let health=s.health;let absorption=s.absorption();
    let died=s.damage(reduced);
    Some(FallDamage{admitted_raw,reduced,absorbed:absorption-s.absorption(),health_lost:health-s.health,died})
}

// Player item cooldown is session-transient, not a save field.
#[derive(Default,Clone,Copy,Debug,PartialEq,Eq)]
pub struct Cooldown(u8);
impl Cooldown{
    pub fn ready(self)->bool{self.0==0}
    pub fn start(&mut self)->bool{
        if !self.ready(){return false;}
        self.0=COOLDOWN_TICKS;true
    }
    pub fn tick(&mut self){self.0=self.0.saturating_sub(1);}
    pub fn remaining(self)->u8{self.0}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block_segment_respects_slab_fluid_gateway_and_missing_chunk(){
        use crate::{block::{AIR, STONE, STONE_SLAB_BOTTOM, WATER, WATER_FLOWING, END_GATEWAY},
            chunk::{Chunk,ChunkPos},dimension::Dimension,math::IVec3,world::World};
        let mut world=World::new_dimension(44,Dimension::Final);
        world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let cell=IVec3::new(4,80,4);
        world.set_block_quiet(cell,STONE_SLAB_BOTTOM);
        let low=Flight::new([3.25,80.25,4.5],[1.5,0.,0.]).unwrap();
        let high=Flight::new([3.25,80.75,4.5],[1.5,0.,0.]).unwrap();
        assert!(matches!(block_segment(&world,low),BlockSegment::Block(hit) if hit.block==cell));
        assert_eq!(block_segment(&world,high),BlockSegment::Clear);
        for fluid in [WATER,WATER_FLOWING] {
            world.set_block_quiet(cell,fluid);
            assert_eq!(block_segment(&world,low),BlockSegment::Clear);
        }
        world.set_block_quiet(cell,END_GATEWAY);
        assert!(matches!(block_segment(&world,high),BlockSegment::Gateway(hit) if hit.block==cell));
        world.set_block_quiet(IVec3::new(3,80,4),STONE);
        assert!(matches!(block_segment(&world,high),BlockSegment::Block(hit) if hit.block==IVec3::new(3,80,4)));
        world.set_block_quiet(IVec3::new(3,80,4),AIR);
        let boundary=Flight::new([15.5,80.75,4.5],[1.5,0.,0.]).unwrap();
        assert_eq!(block_segment(&world,boundary),BlockSegment::Missing(IVec3::new(16,80,4)));
        assert_eq!(block_segment(&world,Flight::new([16.5,80.75,4.5],[0.,0.,0.]).unwrap()),
            BlockSegment::Missing(IVec3::new(16,80,4)));
        assert_eq!(block_segment(&world,Flight::new([3.25,80.75,4.5],[0.,0.,0.]).unwrap()),BlockSegment::Clear);
        assert!(matches!(low.impact(true,[0.;3]),Impact::OwnerTeleport{destination,..} if destination==low.position));
        println!("PEARL_BLOCK_SEGMENT_QA_OK slab_pass=1 slab_hit=1 water_pass=2 gateway=1 prior_wall=1 missing=2 stationary=1");
    }

    #[test]
    fn resident_contact_orders_geometry_without_mutating_owner_or_targets(){
        use crate::{block::{AIR,STONE,WATER,END_GATEWAY},chunk::{Chunk,ChunkPos},
            dimension::Dimension,math::{IVec3,Vec3},world::World,
            mobs::{Mob,MobKind},item_frame::ItemFrame,painting::HangingTarget};
        let mut w=World::new_dimension(44,Dimension::Final);
        w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let p=Flight::new([2.5,80.5,4.5],[8.,0.,0.]).unwrap();
        let a=Mob::new(MobKind::Cow,Vec3::new(4.5,80.,4.5),41);
        let b=Mob::new(MobKind::Cow,Vec3::new(7.5,80.,4.5),43);
        let health=(a.health,b.health);
        let mut dead=Mob::new(MobKind::Cow,Vec3::new(3.5,80.,4.5),45);
        dead.health=0.;
        assert_eq!(resident_contact(&w,p,&[b.clone(),dead,a.clone()]),SegmentContact::Mob(a.id));
        let wall=IVec3::new(6,80,4);
        w.set_block_quiet(wall,STONE);
        assert_eq!(resident_contact(&w,p,&[b.clone(),a.clone()]),SegmentContact::Mob(a.id));
        assert!(matches!(resident_contact(&w,p,&[b.clone()]),SegmentContact::Block(h) if h.block==wall));
        w.set_block_quiet(wall,END_GATEWAY);
        assert!(matches!(resident_contact(&w,p,&[b.clone()]),SegmentContact::Gateway(h) if h.block==wall));
        w.set_block_quiet(wall,STONE);
        let frame=ItemFrame::placed(IVec3::new(5,80,4),IVec3::new(-1,0,0)).unwrap();
        assert!(w.place_item_frame(frame));
        assert_eq!(resident_contact(&w,p,&[b.clone()]),SegmentContact::Hanging(HangingTarget::Frame(frame)));
        assert_eq!(resident_contact(&w,p,&[a.clone()]),SegmentContact::Mob(a.id));
        assert_eq!(w.item_frames(),&[frame]);assert_eq!((a.health,b.health),health);
        w.set_block_quiet(wall,AIR);
        let p=Flight::new([14.5,80.5,4.5],[3.,0.,0.]).unwrap();
        let edge=Mob::new(MobKind::Cow,Vec3::new(15.25,80.,4.5),47);
        let unloaded=Mob::new(MobKind::Cow,Vec3::new(16.25,80.,4.5),49);
        assert_eq!(resident_contact(&w,p,&[unloaded.clone()]),SegmentContact::Pending(IVec3::new(16,80,4)));
        assert_eq!(resident_contact(&w,p,&[unloaded,edge.clone()]),SegmentContact::Mob(edge.id));
        let wet=Flight::new([8.5,80.5,2.5],[1.5,0.,0.]).unwrap();
        w.set_block_quiet(IVec3::new(8,80,2),WATER);
        assert_eq!(resident_contact(&w,wet,&[]),SegmentContact::Clear(wet.advance_clear(true).unwrap()));
        w.set_block_quiet(IVec3::new(8,80,2),AIR);
        assert_eq!(resident_contact(&w,wet,&[]),SegmentContact::Clear(wet.advance_clear(false).unwrap()));
        println!("PEARL_RESIDENT_CONTACT_QA_OK mob_before_wall=1 wall_before_mob=1 gateway=1 frame=2 pending=1 resident_before_gap=1 media=2 mutation=0");
    }

    #[test]
    fn fall_bypasses_wear_but_not_resistance_protection_absorption_or_window(){
        use crate::{alchemy::EffectKind,damage_window::DamageWindow,enchant::Enchantment,
            item::{ItemRegistry,ItemStack,ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE},survival::{SurvivalState,GameMode}};
        let reg=ItemRegistry::new();
        let plain=ItemStack::new(&reg,ITEM_IRON_HELMET,1);
        let mut s=SurvivalState::new();s.armor[0]=Some(plain);
        let mut window=DamageWindow::default();
        let h=apply_fall_damage_qa(&mut s,&mut window,5.,0).unwrap();
        assert_eq!((h.admitted_raw,h.reduced,h.health_lost),(5.,5.,5.));
        assert_eq!(s.armor[0],Some(plain));assert_eq!(s.health,15.);
        assert!(apply_fall_damage_qa(&mut s,&mut window,5.,0).is_none());assert_eq!(s.health,15.);
        let h=apply_fall_damage_qa(&mut s,&mut window,8.,0).unwrap();
        assert_eq!((h.admitted_raw,h.health_lost),(3.,3.));assert_eq!(window.remaining(),20);
        for _ in 0..10{window.tick();}
        assert_eq!(apply_fall_damage_qa(&mut s,&mut window,2.,0).unwrap().admitted_raw,2.);
        let mut s=SurvivalState::new();
        let mut enchanted=plain;enchanted.enchants.set(Enchantment::Protection,4);
        let mut chest=ItemStack::new(&reg,ITEM_IRON_CHESTPLATE,1);chest.enchants.set(Enchantment::Protection,4);
        s.armor[0]=Some(enchanted);s.armor[1]=Some(chest);
        s.effects.apply(EffectKind::Resistance,0,30.);
        s.effects.apply(EffectKind::Absorption,0,30.);
        assert!(s.restore_absorption(0.5));
        let mut window=DamageWindow::default();
        let hit=apply_fall_damage_qa(&mut s,&mut window,5.,4).unwrap();
        let expected=(5.*20./25.)*(1.-20./25.);
        assert_eq!(hit.reduced,expected);assert!((hit.absorbed-0.5).abs()<1e-5);
        assert!((hit.health_lost-(expected-0.5)).abs()<1e-5);
        assert_eq!(s.armor[0],Some(enchanted));assert_eq!(s.armor[1],Some(chest));
        assert_eq!(s.absorption(),0.);assert_eq!(s.use_counter,0);
        let mut creative=SurvivalState::new();creative.mode=GameMode::Creative;
        let mut fresh=DamageWindow::default();assert!(apply_fall_damage_qa(&mut creative,&mut fresh,5.,0).is_none());
        assert_eq!(fresh.remaining(),0);assert_eq!(creative.health,20.);
        assert!(apply_fall_damage_qa(&mut creative,&mut fresh,5.,5).is_none());
        println!("PEARL_FALL_DAMAGE_QA_OK raw=5 armor_wear=0 window=20/10 resistance=1 epf_cap=20 absorb=1 creative_off=1");
    }

    #[test]
    fn impact_is_pre_movement_and_owner_state_is_not_fabricated(){
        let p=Flight::new([10.0,80.0,3.0],[1.5,-0.3,0.0]).unwrap();
        let motion=[-0.2,0.15,0.4];
        assert_eq!(p.impact(false,motion),Impact::Discard);
        assert_eq!(p.impact(true,[f64::NAN,0.,0.]),Impact::Discard);
        assert_eq!(p.impact(true,motion),Impact::OwnerTeleport{destination:[10.0,80.0,3.0],
            retained_motion:motion,raw_fall_damage:5.0,reset_fall:true});
        assert!(Flight::new([f64::INFINITY,0.,0.],[0.,0.,0.]).is_none());
        let far=p.gateway([1000.5,75.0,-60.5]).unwrap();
        assert_eq!(far.motion,[0.,-1.,0.]);
        assert_eq!(far.position,[1000.5,75.0,-60.5]);
        assert_eq!(far.impact(true,motion),Impact::OwnerTeleport{destination:far.position,
            retained_motion:motion,raw_fall_damage:5.0,reset_fall:true});
        assert!(p.gateway([0.,f64::NAN,0.]).is_none());
        println!("PEARL_JAVA_IMPACT_CORE_OK pre_move=1 invalid_owner=2 gateway_pearl_only=1 damage=5");
    }
    #[test]
    fn launch_normalizes_before_noise_and_inherits_grounded_motion(){
        let samples=[0.9,0.1,0.2,0.8,0.5,0.5];
        let own=[0.1,-0.07,-0.25];
        let ground=Flight::launch([1.,2.,3.],[0.,0.,2.],samples,own,true).unwrap();
        let air=Flight::launch([1.,2.,3.],[0.,0.,2.],samples,own,false).unwrap();
        let a=TRIANGLE_SCALE*(samples[0]-samples[1])*LAUNCH_SPEED;
        let b=TRIANGLE_SCALE*(samples[2]-samples[3])*LAUNCH_SPEED;
        assert_eq!(ground.motion,[a+own[0],b,LAUNCH_SPEED+own[2]]);
        assert_eq!(air.motion,[a+own[0],b+own[1],LAUNCH_SPEED+own[2]]);
        let no_owner=Flight::launch([0.;3],[1.,0.,0.],[0.5;6],[0.;3],false).unwrap();
        assert_eq!(no_owner.motion,[1.5,0.,0.]);
        let noisy=Flight::launch([0.;3],[0.,0.,1.],samples,[0.;3],true).unwrap();
        assert_eq!(noisy.motion,[a,b,1.5]); // no post-noise normalization
        assert!(Flight::launch([0.;3],[0.;3],samples,own,true).is_none());
        assert!(Flight::launch([0.;3],[1.,0.,0.],[1.;6],own,true).is_none());
        println!("PEARL_JAVA_LAUNCH_CORE_OK speed=1.5 triangle=0.0172275 ground_y=0 airborne_y=1 normalized_once=1");
    }

    #[test]
    fn dry_and_wet_use_old_motion_then_drag_then_gravity(){
        let p=Flight::new([1.,10.,3.],[1.5,0.5,-0.25]).unwrap();
        let air=p.advance_clear(false).unwrap();
        let water=p.advance_clear(true).unwrap();
        assert_eq!(air.position,[2.5,10.5,2.75]);
        assert_eq!(air.position,water.position);
        assert_eq!(air.motion,[1.5*AIR_DRAG,0.5*AIR_DRAG-GRAVITY,-0.25*AIR_DRAG]);
        assert_eq!(water.motion,[1.5*WATER_DRAG,0.5*WATER_DRAG-GRAVITY,-0.25*WATER_DRAG]);
        assert_ne!(AIR_DRAG,0.99_f64);
        assert_ne!(WATER_DRAG,0.8_f64);
        // No synthetic expiry: the pure planner can advance beyond the
        // previous engine's 5 s limit; lifetime/void ownership policy is
        // supplied by the outer system, which remains unchanged.
        let long=(0..120).fold(p,|v,_|v.advance_clear(false).unwrap());
        assert!(long.motion[1]<0.&&long.position[1]<p.position[1]);
        assert!(Flight::new([f64::MAX,0.,0.],[f64::MAX,0.,0.]).unwrap().advance_clear(false).is_none());
        println!("PEARL_JAVA_FREE_TICK_CORE_OK dry=1 water=1 gravity=0.03 old_motion=1 beyond100ticks=1");
    }

    #[test]
    fn cooldown_is_twenty_ticks_no_refresh_on_refusal(){
        let mut c=Cooldown::default();assert!(c.ready());assert!(c.start());
        for i in 0..20 {
            assert_eq!(c.remaining(),20-i);assert!(!c.start());
            c.tick();
        }
        assert!(c.ready());c.tick();assert!(c.start());assert_eq!(c.remaining(),20);
        println!("PEARL_JAVA_COOLDOWN_CORE_OK ticks=20 no_refresh=20");
    }
}
