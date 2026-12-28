//! Actual live body -> exact rig admission, independent of a GPU or save.
//! The separate original offscreen benchmarks exercise the real GPU draws.
use super::*;

#[test]
fn approved_visual_186_198_real_body_admission(){
    let mut w=World::new(73);
    let cp=ChunkPos::new(0,0);
    w.insert_chunk(crate::chunk::Chunk::new(cp));
    let p=Vec3::new(5.5,70.,5.5);let eye=p+Vec3::new(0.,1.,3.);
    w.set_block_quiet(p.block_pos(),crate::block::WATER);
    let light=[1.,0.];let t=0.25;
    let mut bodies=vec![];
    for (i,kind) in [MobKind::Turtle,MobKind::Allay,MobKind::Axolotl,MobKind::Squid,
        MobKind::GlowSquid,MobKind::Dolphin,MobKind::Fox,MobKind::PolarBear,MobKind::Rabbit].into_iter().enumerate(){
        let mut body=Mob::new(kind,p,901+i as u64*2);
        body.farm_kept=true;bodies.push(body);
    }
    let before=crate::farm_save::snapshot(&bodies,0);
    assert!(coral::Frame::default().add(&bodies[0],&w,eye,t,light));
    assert!(lume::Frame::default().add(&bodies[1],eye,t,light).is_some());
    assert!(iris::Frame::default().add(&bodies[2],&w,eye,t,light));
    let mut squid=mare::Frame::default();
    assert!(squid.add(&bodies[3],&w,eye,t,light));assert!(squid.add(&bodies[4],&w,eye,t,light));
    assert!(esteira::Frame::default().add(&bodies[5],&w,eye,t,light));
    assert!(rubra::Frame::default().add(&bodies[6],&w,eye,t,light));
    assert!(boreal::Frame::default().add(&bodies[7],&w,eye,t,light));
    assert!(lebre::Frame::default().add(&bodies[8],&w,eye,t,light));
    let bee=crate::bee::Bee{id:991,pos:p,hive:None,flower:None,phase:crate::bee::Phase::Pollinate,
        nectar:false,timer:0,health:10.,yaw:0.,crop_cooldown:0,fertilized:0};
    let copy=bee;
    let mut frame=ambar::Frame::default();
    assert!(frame.add(&bee,eye,t,light,1.));
    assert!(frame.add(&bee,eye,t+0.05,light,0.5));
    assert_eq!(bee,copy);
    // Brejo is an explicitly opt-in visual-only scene, not a seventh
    // new animal registry. Keep ordinary default world bytes unchanged.
    let mut frog=brejo::Frame::default();frog.scene(&w,eye,t);
    assert_eq!(crate::farm_save::snapshot(&bodies,0),before);
    assert!(w.bees.bees.is_empty());assert_eq!(w.get_block(p.block_pos()),crate::block::WATER);
    println!("ASTRA_10_REAL_BODY_ADMISSION_OK ordinary_mob_bodies=9 bee_bodies=2 frog_scene_no_registry=1 farm_snapshot_exact=1");
}
