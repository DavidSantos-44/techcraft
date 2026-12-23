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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Impact {
    Discard,
    OwnerTeleport{destination:Vec3d,retained_motion:Vec3d,raw_fall_damage:f32,reset_fall:bool},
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
