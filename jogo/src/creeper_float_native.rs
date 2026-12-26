//! Source-backed FloatGoal (priority 1, JUMP control only) and verified
//! local fluid depth subset. Does not seize MOVE from the Swell goal.
//! Jump receipt is an intent, not an invented physics velocity.
use crate::{creeper_fuse_native::full_goal_selection,block::{self,FluidKind},math::{Aabb,IVec3},world::World};
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Contact{pub water:f64,pub lava:f64}
impl Contact{
    fn valid(self)->bool{self.water.is_finite()&&self.water>=0.&&self.lava.is_finite()&&self.lava>=0.}
    fn can_use(self,eye_height:f64)->bool{self.water>(if eye_height<0.4{0.}else{0.4})||self.lava>0.}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct Receipt{pub started:bool,pub stopped:bool,pub owns_jump:bool,pub drew:bool,pub jump:bool}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct FloatGoal{running:bool}
impl FloatGoal{
    pub(crate) fn step(&mut self,entity_tick:i32,runtime_id:i32,enabled:bool,can_claim:bool,
        eye_height:f64,observe:impl FnOnce()->Option<Contact>,mut draw:impl FnMut()->Option<f32>)->Option<Receipt>{
        if !eye_height.is_finite()||eye_height<0.{return None;}
        let mut next=*self;let mut r=Receipt::default();
        if full_goal_selection(entity_tick,runtime_id){
            let allowed=if !enabled||!can_claim{false}else{
                let c=observe()?;if !c.valid(){return None;}c.can_use(eye_height)
            };
            if next.running&&!allowed{next.running=false;r.stopped=true;}
            if !next.running&&allowed{next.running=true;r.started=true;}
        }
        if next.running{
            // requiresUpdateEveryTick=true. The alternate pass does not
            // perform eligibility cleanup, only the running goal's tick.
            let value=draw()?;if !value.is_finite()||!(0.0..1.).contains(&value){return None;}
            r.drew=true;r.jump=value<0.8f32;r.owns_jump=true;
        }
        *self=next;Some(r)
    }
}
/// Known simple water and full/falling lava only. Missing chunks or
/// compressed lava level that cannot prove a Java amount return unknown.
/// Like native fluid height, use amount/9 (f32 promoted to f64) or 1
/// when the same fluid is above. No current/physics mutation here.
pub(crate) fn actual_simple_contact(world:&World,bb:Aabb)->Option<Contact>{
    let min=[bb.min.x,bb.min.y,bb.min.z].map(|v|f64::from(v)+0.001);
    let max=[bb.max.x,bb.max.y,bb.max.z].map(|v|f64::from(v)-0.001);
    if (0..3).any(|i|!min[i].is_finite()||!max[i].is_finite()||min[i]>=max[i]||max[i]-min[i]>16.
        ||min[i]< -30_000_000.||max[i]>30_000_000.){return None;}
    let lo=min.map(|v|v.floor()as i32);let hi=max.map(|v|v.ceil()as i32);
    let mut c=Contact{water:0.,lava:0.};
    for y in lo[1]..hi[1]{for z in lo[2]..hi[2]{for x in lo[0]..hi[0]{
        let p=IVec3::new(x,y,z);
        if !world.is_resident(p){return None;}
        let Some((kind,level,falling))=block::fluid_info(world.get_block(p))else{continue;};
        let above=p+IVec3::new(0,1,0);
        if !world.is_resident(above){return None;}
        let same_above=block::fluid_info(world.get_block(above)).is_some_and(|(k,_,_)|k==kind);
        let h=if same_above{1.}else if level==0||falling{f64::from(8f32/9.)}
            else if kind==FluidKind::Water{f64::from(f32::from(8-level)/9.)}
            else{return None;};
        let depth=(f64::from(y)+h-min[1]).max(0.);
        match kind{FluidKind::Water=>c.water=c.water.max(depth),FluidKind::Lava=>c.lava=c.lava.max(depth)}
    }}}
    Some(c)
}
#[test]
fn creeper_float_native_jump_control_and_selector_cadence(){
    use crate::creeper_fuse_native::{Fuse,Selector,Observation};
    let mut f=FloatGoal::default();let dry=Contact{water:0.,lava:0.};let deep=Contact{water:0.4000001,lava:0.};
    let r=f.step(1,17,true,true,1.5,||Some(Contact{water:0.4,lava:0.}),||panic!()).unwrap();assert!(!r.owns_jump);
    let r=f.step(3,17,true,true,1.5,||Some(deep),||Some(0.799999)).unwrap();assert!(r.started&&r.owns_jump&&r.jump);
    // Float JUMP and Swell MOVE run together, not competing controls.
    let mut fuse=Fuse::default();let mut swell=Selector::default();let player=Observation{identity:1,distance_sq:4.,visible:true};
    assert!(swell.after_pre_ai(&mut fuse,3,17,true,true,Some(player),|_|Some(player)).started);
    let r=f.step(4,17,true,true,1.5,||panic!("alternate queries no fluid"),||Some(0.8)).unwrap();
    assert!(r.owns_jump&&r.drew&&!r.jump);assert!(swell.running());
    let prev=f;assert!(f.step(5,17,true,true,1.5,||Some(deep),||Some(f32::NAN)).is_none());assert_eq!(f,prev);
    let r=f.step(5,17,true,true,1.5,||Some(dry),||panic!()).unwrap();assert!(r.stopped&&!r.owns_jump);assert!(swell.running());
    let r=f.step(7,17,true,true,1.5,||Some(Contact{water:0.,lava:0.00001}),||Some(0.)).unwrap();assert!(r.started&&r.jump);
    let r=f.step(9,17,false,true,1.5,||panic!(),||panic!()).unwrap();assert!(r.stopped);
    let r=f.step(11,17,true,true,0.39,||Some(Contact{water:0.0001,lava:0.}),||Some(0.)).unwrap();assert!(r.started&&r.jump);
    println!("CREEPER_FLOAT_NATIVE_OK strict_depth04=1 tiny_eye_threshold0=1 lava_any=1 chance08=1 alternate_tick=1 jump_only_move_coexists=1 invalid_no_mutation=1");
}
#[test]
fn creeper_float_native_real_simple_fluid_depth_and_missing(){
    use crate::{chunk::ChunkPos,math::Vec3,block::{AIR,WATER,LAVA,WATER_FLOWING,LAVA_FLOWING,BlockId}};
    let mut w=World::new(81);w.ensure_chunk(ChunkPos::new(0,0));
    let p=IVec3::new(8,250,8);let bb=Aabb{min:Vec3::new(8.2,250.,8.2),max:Vec3::new(8.8,251.7,8.8)};
    w.set_block_quiet(p,AIR);w.set_block_quiet(p+IVec3::new(0,1,0),AIR);
    assert_eq!(actual_simple_contact(&w,bb),Some(Contact{water:0.,lava:0.}));
    w.set_block_quiet(p,WATER);
    let src=actual_simple_contact(&w,bb).unwrap();assert!((src.water-(f64::from(8f32/9.)-0.001)).abs()<1e-10);assert!(src.can_use(1.5));
    w.set_block_quiet(p,BlockId(WATER_FLOWING.0+6));
    let shallow=actual_simple_contact(&w,bb).unwrap();assert!((shallow.water-(f64::from(1f32/9.)-0.001)).abs()<1e-10);assert!(!shallow.can_use(1.5));
    w.set_block_quiet(p+IVec3::new(0,1,0),WATER);assert!(actual_simple_contact(&w,bb).unwrap().water>1.);
    w.set_block_quiet(p+IVec3::new(0,1,0),AIR);w.set_block_quiet(p,LAVA);
    assert!(actual_simple_contact(&w,bb).unwrap().can_use(1.5));
    w.set_block_quiet(p,LAVA_FLOWING);assert!(actual_simple_contact(&w,bb).is_none());
    let missing=Aabb{min:Vec3::new(15.9,250.,8.2),max:Vec3::new(16.5,251.7,8.8)};
    assert!(actual_simple_contact(&w,missing).is_none());
    println!("CREEPER_FLOAT_CONTACT_OK source_height=1 shallow_level7=1 stacked=1 lava_source=1 compressed_unknown=1 missing_chunk=1");
}
