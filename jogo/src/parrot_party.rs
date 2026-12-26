//! Transient parrot dance eligibility driven only by existing gameplay
//! playback events. Java 1.21.1 factual geometry gate 52006449237:
//! closerToCenterThan 3.46, actual JUKEBOX. Audio transport is untouched.
//! No song assets, no new sound, no global scan, no persistence.
use crate::{jukebox::{Anchor,Playback,JUKEBOX_BLOCK},math::Vec3,mobs::{Mob,MobKind},world::World,math::IVec3};
const RADIUS:f64=3.46;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct Party{anchor:Option<Anchor>}
fn near(pos:Vec3,center:IVec3)->bool{
    let dx=f64::from(pos.x)-(f64::from(center.x)+0.5);
    let dy=f64::from(pos.y)-(f64::from(center.y)+0.5);
    let dz=f64::from(pos.z)-(f64::from(center.z)+0.5);
    dx*dx+dy*dy+dz*dz<RADIUS*RADIUS
}
fn eligible(m:&Mob,w:&World,a:Anchor,active:impl Fn(IVec3)->bool)->bool{
    m.kind==MobKind::Parrot&&m.health.is_finite()&&m.health>0.&&a.dimension==w.dimension
        &&near(m.pos,a.pos)&&active(a.pos)&&w.is_resident(a.pos)
        &&w.get_block(a.pos)==JUKEBOX_BLOCK&&w.jukebox_record(a.pos).is_some_and(|r|r.playing)
        &&w.jukebox_redstone(a.pos)==15
}
impl Party{
    pub(crate) fn dancing(self)->bool{self.anchor.is_some()}
    pub(crate) fn anchor(self)->Option<Anchor>{self.anchor}
    /// Consume the actual event from World. A stale/missing record cannot
    /// trigger a party. A different jukebox's stop cannot stop this one.
    pub(crate) fn receive(&mut self,m:&Mob,w:&World,event:Playback,active:impl Fn(IVec3)->bool){
        match event{
            Playback::Started{anchor,disc}|Playback::Resumed{anchor,disc,..}=>{
                if eligible(m,w,anchor,active)&&w.jukebox_record(anchor.pos).is_some_and(|r|r.stack.item==disc){
                    self.anchor=Some(anchor);
                }
            }
            Playback::Stopped{anchor,..}=>{if self.anchor==Some(anchor){self.anchor=None;}}
        }
    }
    /// Native simulation tick. No scan to find other tracks; no
    /// implicit restart after walking away, cold load or stale event.
    pub(crate) fn tick(&mut self,m:&Mob,w:&World,active:impl Fn(IVec3)->bool){
        if self.anchor.is_some_and(|a|!eligible(m,w,a,active)){self.anchor=None;}
    }
}
#[test]
fn parrot_party_actual_world_events_center_distance_stop_removal_no_audio(){
    use crate::{block::STONE,item::{ItemRegistry,ItemStack},jukebox::{SongCatalog,disc_id},survival::GameMode,dimension::Dimension};
    let reg=ItemRegistry::new();let mut w=World::new(604);
    let a=IVec3::new(8,180,8);let b=a+IVec3::new(1,0,0);
    w.set_block_quiet(a,JUKEBOX_BLOCK);w.set_block_quiet(b,JUKEBOX_BLOCK);
    let mut m=Mob::new_selected_parrot(Vec3::new(8.5,180.5,8.5),912001,|_|Some(2)).unwrap();
    let mut state=Party::default();let disc=disc_id("cat").unwrap();
    let put=||Some(ItemStack::new(&reg,disc,1));
    let mut stack=put();
    assert!(w.jukebox_insert(a,&mut stack,GameMode::Survival).is_none());assert_eq!(stack,put());
    // Metadata only for synthetic state-machine timing; no sound file.
    w.set_jukebox_catalog(&SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:state_only","description":"fixture","length_in_seconds":1,"comparator_output":6}"#.to_vec())]));
    let event=w.jukebox_insert(a,&mut stack,GameMode::Survival).unwrap();
    assert!(stack.is_none());assert!(!state.dancing());state.receive(&m,&w,event,|_|true);assert!(state.dancing());
    assert_eq!(state.anchor(),Some(w.jukebox_anchor(a)));
    m.pos.x=8.5+3.459;state.tick(&m,&w,|_|true);assert!(state.dancing());
    m.pos.x=8.5+3.461;state.tick(&m,&w,|_|true);assert!(!state.dancing());
    m.pos=Vec3::new(8.5,180.5,8.5);state.tick(&m,&w,|_|true);assert!(!state.dancing());
    let resume=Playback::Resumed{anchor:w.jukebox_anchor(a),disc,elapsed_ticks:0};
    state.receive(&m,&w,resume,|_|false);assert!(!state.dancing());
    state.receive(&m,&w,resume,|_|true);assert!(state.dancing());
    let mut other=put();let start_other=w.jukebox_insert(b,&mut other,GameMode::Survival).unwrap();
    let mut irrelevant=Party::default();irrelevant.receive(&m,&w,start_other,|_|true);assert!(irrelevant.dancing());
    let event_other=w.jukebox_eject(b).unwrap().playback.unwrap();
    state.receive(&m,&w,event_other,|_|true);assert!(state.dancing());
    irrelevant.receive(&m,&w,event_other,|_|true);assert!(!irrelevant.dancing());
    for _ in 0..19{assert!(w.tick_jukeboxes(|_|true).is_empty());state.tick(&m,&w,|_|true);assert!(state.dancing());}
    let stop=w.tick_jukeboxes(|_|true);assert_eq!(stop.len(),1);state.receive(&m,&w,stop[0],|_|true);assert!(!state.dancing());
    state.receive(&m,&w,resume,|_|true);assert!(!state.dancing()); // stopped record
    assert!(w.jukebox_eject(a).is_some());let mut third=put();
    let third_event=w.jukebox_insert(a,&mut third,GameMode::Survival).unwrap();state.receive(&m,&w,third_event,|_|true);assert!(state.dancing());
    w.set_block_quiet(a,STONE);state.tick(&m,&w,|_|true);assert!(!state.dancing());
    let foreign=Playback::Started{anchor:Anchor{dimension:Dimension::Infernal,pos:a},disc};
    state.receive(&m,&w,foreign,|_|true);assert!(!state.dancing());
    assert!(!Party::default().dancing());
    let c=IVec3::new(0,0,0);
    assert!(near(Vec3::new(0.5,0.5,0.5),c));assert!(!near(Vec3::new(3.0,3.0,0.5),c));assert!(!near(Vec3::new(f32::NAN,0.,0.),c));
    println!("PARROT_PARTY_CORE_OK actual_inventory_and_world_event=1 strict_center_distance=1 no_scan=1 stop_and_removal=1 same_anchor_stop=1 active_dimension=1 transient=1 audio_assets=0");
}
