//! Opt-in native dry riding. Reference 20Hz normal-ground arithmetic
//! and server jump command; engine block/rider collision adapter. No
//! claim of original client meter, water travel or every block effect.
use super::*;
use crate::horse_breeding::Attributes;

#[derive(Clone,Copy,Debug,Default)]
pub(super) struct Ride{phase:f64,vel:[f64;3],pub(super) charge:u8,held:bool}
const TICK:f64=0.05;
fn power(packet:u8)->f32{if packet>=90{1.}else{0.4_f32+0.4_f32*f32::from(packet)/90.}}
fn jump_impulse(strength:f64,packet:u8,factor:f32,boost:f32)->f64{
    f64::from((strength as f32*power(packet))*factor+boost)
}
fn ridden_axes(input:RidingInput)->(f32,f32){
    let axis=|v:f32|if v.is_finite(){v.clamp(-1.,1.)}else{0.};
    let s=axis(input.side)*0.5;let f=axis(input.forward);let f=if f<=0.{f*0.25}else{f};
    let mag=(s*s+f*f).sqrt().max(1.);(s/mag,f/mag)
}
fn acceleration(speed:f64,ground:bool,friction:f32)->f64{
    f64::from(if ground{speed as f32*(0.21600002_f32/(friction*friction*friction))}else{speed as f32*0.1})
}
fn horizontal_drag(ground:bool,friction:f32)->f64{f64::from(if ground{friction*0.91_f32}else{0.91_f32})}
fn native_box(p:Vec3)->crate::math::Aabb{vehicle::body(p,1.396484375_f32*0.5,1.6)}
fn blocked_here(w:&World,p:Vec3)->bool{
    vehicle::blocked(w,native_box(p),true)||vehicle::blocked(w,vehicle::player_box(seat(p)),true)
}
fn on_ground(w:&World,p:Vec3)->bool{
    w.is_resident(p.block_pos())&&vehicle::blocked(w,native_box(p-Vec3::new(0.,0.03,0.)),false)
}
fn friction(w:&World,p:Vec3)->f32{
    // Existing normal solids, ordinary and packed ice. Other special
    // material movement factors are not claimed by this isolated stage.
    match w.get_block((p-Vec3::new(0.,0.05,0.)).block_pos()){
        crate::block::ICE|crate::estruturas_restantes::PACKED_ICE=>0.98,
        _=>0.6,
    }
}
fn jump_factor(w:&World,p:Vec3)->f32{
    if w.get_block((p-Vec3::new(0.,0.05,0.)).block_pos())==crate::block::HONEY_BLOCK{0.5}else{1.}
}
fn move_axis(w:&World,p:&mut Vec3,delta:Vec3)->bool{
    if delta==Vec3::ZERO{return true;}
    if !blocked_here(w,*p+delta){*p=*p+delta;return true;}
    // Exact local geometry with the engine's existing swept endpoint
    // binary contact adapter, not a reproduction of the original solver.
    let (mut lo,mut hi)=(0.,1.);
    for _ in 0..10{let mid=(lo+hi)*0.5;if blocked_here(w,*p+delta*mid){hi=mid;}else{lo=mid;}}
    *p=*p+delta*lo;false
}
impl HorseFleet{
    pub(super) fn tick_native_ride(&mut self,world:&World,index:usize,input:RidingInput,dt:f32,attributes:Attributes)->RidingEvent{
        let r=&mut self.native_ride;let h=&mut self.rows[index];let start=h.pos;
        r.phase+=f64::from(dt.min(0.1));let mut due=0;
        while r.phase+1e-8>=TICK{r.phase=(r.phase-TICK).max(0.);due+=1;}
        for _ in 0..due{
            let ground=on_ground(world,h.pos);let floor_friction=friction(world,h.pos);
            for v in &mut r.vel{if v.abs()<0.003{*v=0.;}}
            let (s,f)=ridden_axes(input);let (sin,cos)=h.yaw.sin_cos();
            if ground{
                if input.jump{r.charge=r.charge.saturating_add(1).min(10);}
                else if r.held{
                    // The existing timed input is mapped to a 0–100 packet;
                    // the reference client oscillating meter is separate.
                    let packet=r.charge*10;
                    r.vel[1]=jump_impulse(attributes.jump_strength,packet,jump_factor(world,h.pos),0.);
                    if f>0.{let kick=f64::from(0.4_f32*power(packet));r.vel[0]-=f64::from(sin)*kick;r.vel[2]-=f64::from(cos)*kick;}
                    r.charge=0;
                }
            }else{r.charge=0;}
            r.held=input.jump;
            let a=acceleration(attributes.movement_speed,ground,floor_friction);
            r.vel[0]+=f64::from(cos*s-sin*f)*a;r.vel[2]+=f64::from(-cos*f-sin*s)*a;
            // One completed source tick, in blocks (not seconds).
            if !move_axis(world,&mut h.pos,Vec3::new(0.,r.vel[1]as f32,0.)){r.vel[1]=0.;}
            for k in [0,2]{
                let delta=if k==0{Vec3::new(r.vel[k]as f32,0.,0.)}else{Vec3::new(0.,0.,r.vel[k]as f32)};
                let before=h.pos;
                if !move_axis(world,&mut h.pos,delta){
                    // Preserve the engine's one-block step-up behavior.
                    let raised=before+Vec3::new(0.,1.,0.);
                    if on_ground(world,before)&&!blocked_here(world,before+Vec3::new(0.,0.5,0.))
                        &&!blocked_here(world,raised)&&!blocked_here(world,raised+delta){h.pos=raised+delta;}
                    else{r.vel[k]=0.;}
                }
            }
            let drag=horizontal_drag(ground,floor_friction);r.vel[0]*=drag;r.vel[2]*=drag;
            r.vel[1]=(r.vel[1]-0.08)*f64::from(0.98_f32);
        }
        let moved=h.pos-start;let planar=Vec3::new(moved.x,0.,moved.z).length();
        self.phase=(self.phase+planar*3.4).rem_euclid(std::f32::consts::TAU);
        let max=acceleration(attributes.movement_speed,true,0.6)/(1.-horizontal_drag(true,0.6))*20.;
        self.stride=(planar/(max as f32*dt)).clamp(0.,1.);
        RidingEvent::None
    }
}
#[test]
fn horse_native_motion_server_packet_and_ground_float_order(){
    assert_eq!(power(0),0.4_f32);assert_eq!(power(45),0.6_f32);
    assert!(power(89)<0.8);assert_eq!(power(90),1.);assert_eq!(power(100),1.);
    assert_eq!(jump_impulse(0.7,90,1.,0.),f64::from(0.7_f32));
    assert_eq!(ridden_axes(RidingInput{side:1.,forward:-1.,..Default::default()}),(0.5,-0.25));
    assert_eq!(acceleration(0.225,true,0.6),f64::from(0.225_f32*(0.21600002_f32/(0.6_f32*0.6*0.6))));
    assert_eq!(acceleration(0.225,false,0.6),f64::from(0.225_f32*0.1));
    println!("HORSE_NATIVE_MOTION_CORE_OK packet90=1 backward_quarter=1 side_half=1 exact_ground=1 exact_air_speed=1 raw_jump=1");
}
#[test]
fn horse_native_motion_actual_mounted_traits_and_fixed_ticks(){
    use crate::horse_breeding::{Record,Archive,Phenotype,Life};
    let mut w=World::new(7);
    for x in 5..=12{for z in 1..=45{
        w.set_block_quiet(IVec3::new(x,210,z),crate::block::STONE);
        for y in 211..=218{w.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let test=|speed:f64,jump:f64,split:bool|{
        let mut f=HorseFleet::new(7);
        let h=HorseRecord{id:1,pos:Vec3::new(8.5,211.,35.5),yaw:0.,temper:100,tamed:true,saddled:true,health:24.,armor:None};
        assert!(f.restore(&[h]));
        assert!(f.restore_native(Some(Archive{records:vec![Record{id:1,life:Life::default(),phenotype:Phenotype{color:0,markings:0},attributes:Attributes{health:24.,jump_strength:jump,movement_speed:speed}}],phase:0.})));
        assert!(f.board(&w,1,h.pos+Vec3::new(0.,0.,1.)));
        let input=RidingInput{forward:1.,..Default::default()};
        for _ in 0..20{
            if split{f.tick(&w,input,0.02);f.tick(&w,input,0.03);}else{f.tick(&w,input,0.05);}
        }
        let distance=h.pos.z-f.records()[0].pos.z;
        // Stop horizontal velocity and test actual jump cap away from
        // the fixture edges, still using the mounted tick entry point.
        f.native_ride.vel=[0.;3];
        for _ in 0..10{f.tick(&w,RidingInput{jump:true,..Default::default()},0.05);}
        let mut peak=f.records()[0].pos.y;
        for _ in 0..35{f.tick(&w,RidingInput::default(),0.05);peak=peak.max(f.records()[0].pos.y);}
        (distance,peak-211.)
    };
    let low=test(0.13,0.45,false);let high=test(0.32,0.95,false);let split=test(0.13,0.45,true);
    assert_eq!(low,split,"20Hz split frame differs");assert!(low.0>3.&&high.0>low.0*2.);
    assert!(low.1>0.8&&high.1>low.1*2.,"{low:?} {high:?}");
    println!("HORSE_NATIVE_MOTION_APP_OK same_id=1 low_distance={} high_distance={} low_jump={} high_jump={} split_exact=1",low.0,high.0,low.1,high.1);
}
