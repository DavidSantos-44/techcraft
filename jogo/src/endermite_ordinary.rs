//! Ordinary native endermite bodies, separate from the signed EMQ1 room.
//! This port does not select a pearl spawn RNG or enable natural spawning.
use crate::{cave_spider,dimension::Dimension,endermite_native::{Life,ID},mobs::{Mob,MobKind,MobState}};
pub(crate) const CAP:usize=256;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{pub body:cave_spider::Record,pub life:Life,pub state:MobState,pub aggro:f32}
pub(crate) fn snapshot(mobs:&[Mob])->Vec<Record>{
    let mut v:Vec<_>=mobs.iter().filter(|m|m.kind==MobKind::Endermite&&m.health>0.)
        .map(|m|Record{body:m.registro_corpo(),life:m.endermite_lifetime,state:m.state,aggro:m.aggro_timer}).collect();
    v.sort_unstable_by_key(|r|r.body.id);v
}
pub(crate) fn valid(dim:Dimension,rows:&[Record])->bool{
    if rows.len()>CAP{return false;}
    let mut ids=std::collections::HashSet::new();
    rows.iter().all(|r|r.body.id!=ID&&ids.insert(r.body.id)&&cave_spider::valid_for(std::slice::from_ref(&r.body),8.)
        &&r.body.floats[0].abs()<=dim.coord_limit() as f32&&r.body.floats[2].abs()<=dim.coord_limit() as f32
        &&r.life.valid()&&r.aggro.is_finite()&&r.aggro>=0.)
}
pub(crate) fn can_snapshot(dim:Dimension,mobs:&[Mob])->bool{
    mobs.iter().filter(|m|m.kind==MobKind::Endermite).all(|m|m.health.is_finite()&&m.id!=ID
        &&m.eco_id.is_none()&&m.leash.is_none()&&!m.farm_kept&&m.villager.is_none()&&m.home_center.is_none()&&!m.de_gerador)
        &&valid(dim,&snapshot(mobs))
}
pub(crate) fn restore(dim:Dimension,mobs:&mut Vec<Mob>,rows:&[Record])->bool{
    if !valid(dim,rows)||rows.iter().any(|r|mobs.iter().any(|m|m.id==r.body.id)){return false;}
    mobs.extend(rows.iter().map(|r|{let mut m=Mob::de_registro_corpo(MobKind::Endermite,r.body);m.endermite_lifetime=r.life;m.state=r.state;m.aggro_timer=r.aggro;
        #[cfg(feature="qa-slime-census-native")] m.mark_ordinary_endermite();
        m}));true
}
/// Own, inexpensive procedural fallback, not an original-game texture.
/// Optional layer uses the same local-model UVs when assets are unavailable.
pub(crate) fn fallback_sheet()->crate::texpack::Image{
    let mut rgba=Vec::with_capacity(64*64*4);
    for y in 0..64u32{for x in 0..64u32{
        let v=((x/2).wrapping_mul(17)^(y/2).wrapping_mul(13))&15;
        let edge=if (x/2)%5==0 || (y/2)%5==0{12}else{0};
        rgba.extend([42+v as u8+edge,24+v as u8,65+v as u8+edge,255]);
    }}
    crate::texpack::Image{width:64,height:64,rgba}
}
#[test]
fn endermite_ordinary_body_lifetime_and_fallback(){
    use crate::{math::Vec3,item::ItemName};
    let mut m=Mob::new(MobKind::Endermite,Vec3::new(-2.5,150.,3.5),553);
    m.vel=Vec3::new(0.3,0.2,-0.1);m.state=MobState::Chase;m.aggro_timer=0.4;
    m.endermite_lifetime=Life{ticks:2398,phase:0.012,name:ItemName::new("Guardiao")};
    let rows=snapshot(&[m]);assert!(valid(Dimension::Overworld,&rows));
    let mut got=Vec::new();assert!(restore(Dimension::Overworld,&mut got,&rows));assert_eq!(snapshot(&got),rows);
    assert!(!restore(Dimension::Overworld,&mut got,&rows));assert_eq!(got.len(),1);
    assert!(!valid(Dimension::Overworld,&[rows[0],rows[0]]));
    let mut bad=rows[0];bad.body.id=ID;assert!(!valid(Dimension::Overworld,&[bad]));
    bad=rows[0];bad.life.ticks=2400;assert!(!valid(Dimension::Overworld,&[bad]));
    let sheet=fallback_sheet();assert_eq!(sheet.rgba.len(),64*64*4);assert!(sheet.rgba.chunks_exact(4).all(|p|p[3]==255));assert_ne!(sheet.pixel(0,0),sheet.pixel(5,5));
    println!("ENDERMITE_ORDINARY_BODY_OK exact=1 private_id_refused=1 duplicate_refused=1 lifetime_refused=1 fallback=1");
}

/// Pure origin decision from verified Java 1.21.1 server behavior.
/// The caller supplies owner eligibility and an already confirmed real
/// collision. A gateway transfer, unresolved/expired flight, or dead
/// owner is not a qualifying event. No game RNG implementation is claimed.
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct OwnerPose{pub pos:crate::math::Vec3,pub yaw:f32,pub pitch:f32}
pub(crate) fn pearl_origin(confirmed_impact:bool,owner_valid:bool,player_owner:bool,session_ready:bool,
    do_mob_spawning:bool,pose:OwnerPose,mut next_float:impl FnMut()->f32)->Option<OwnerPose>{
    if !confirmed_impact||!owner_valid||!player_owner||!session_ready||!crate::vehicle::finite(pose.pos)
        ||!pose.yaw.is_finite()||!pose.pitch.is_finite(){return None;}
    // Random draw is evaluated before the gamerule, not vice versa.
    let draw=next_float();
    ((0.0..1.0).contains(&draw)&&draw<0.05_f32&&do_mob_spawning).then_some(pose)
}
#[test]
fn endermite_ordinary_pearl_origin_exact_boundary_and_draw_order(){
    use crate::math::Vec3;
    let p=OwnerPose{pos:Vec3::new(-10.5,128.25,6.25),yaw:0.27,pitch:-0.13};let mut calls=0;
    let just_below=f32::from_bits(0.05_f32.to_bits()-1);
    assert_eq!(pearl_origin(true,true,true,true,true,p,||{calls+=1;just_below}),Some(p));
    assert_eq!(pearl_origin(true,true,true,true,true,p,||{calls+=1;0.05}),None);
    assert_eq!(pearl_origin(true,true,true,true,false,p,||{calls+=1;0.}),None);
    assert_eq!(calls,3);
    assert_eq!(pearl_origin(false,true,true,true,true,p,||panic!("unconfirmed no draw")),None);
    assert_eq!(pearl_origin(true,false,true,true,true,p,||panic!("invalid owner no draw")),None);
    assert_eq!(pearl_origin(true,true,false,true,true,p,||panic!("non-player no draw")),None);
    assert_eq!(pearl_origin(true,true,true,false,true,p,||panic!("inactive owner no draw")),None);
    assert_eq!(pearl_origin(true,true,true,true,true,p,||f32::NAN),None);
    println!("ENDERMITE_PEARL_ORIGIN_OK threshold=0.05 strict=1 preteleport_pose=1 gamerule_after_draw=1 rejected_no_draw=4");
}
