#![cfg(feature="experimental-jukebox-loot")]
use jogo_voxel::{
    block::{AIR,STONE},endgame::{step_projectile,step_projectile_skeleton_targets,Projectile,ProjectileKind,ProjectileOrigin,ProjectileEvent},
    math::{IVec3,Vec3},mobs::{Mob,MobKind},world::World,
};
fn lane()->World{
    let mut world=World::new(733);
    for x in 2..=15{for z in 3..=8{
        world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=153{world.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    world
}
fn shot(origin:ProjectileOrigin)->Projectile{
    Projectile::new(ProjectileKind::SkeletonArrow,Vec3::new(4.5,150.9,5.5),Vec3::new(160.,0.,0.),4.).with_origin(origin)
}
fn mob(kind:MobKind,x:f32,id:u64)->Mob{let mut m=Mob::new(kind,Vec3::new(x,150.,5.5),id);m.id=id;m}
#[test]
fn causal_skeleton_nearest_owner_and_terminal_precedence(){
    let mut world=lane();let owner=mob(MobKind::Skeleton,4.5,21);
    let nearer=mob(MobKind::Creeper,7.5,22);let farther=mob(MobKind::Creeper,9.5,23);
    let source=ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:21};let far_player=Vec3::new(14.5,150.,5.5);
    let mut a=shot(source);let mut b=a;
    let mobs_a=[farther.clone(),owner.clone(),nearer.clone()];
    let mobs_b=[nearer.clone(),farther.clone(),owner.clone()];
    assert_eq!(step_projectile_skeleton_targets(&mut a,&world,far_player,true,&mobs_a,0.05),ProjectileEvent::HitMob(2));
    assert_eq!(step_projectile_skeleton_targets(&mut b,&world,far_player,true,&mobs_b,0.05),ProjectileEvent::HitMob(0));
    assert_eq!(a.pos,b.pos);assert_eq!(a.vel,b.vel);assert_eq!(a.age,a.lifetime);
    assert_eq!(step_projectile_skeleton_targets(&mut a,&world,far_player,true,&mobs_a,0.05),ProjectileEvent::Expired);
    let mut unknown=shot(ProjectileOrigin::Unknown);let mut old=unknown;
    assert_eq!(step_projectile_skeleton_targets(&mut unknown,&world,far_player,true,&mobs_a,0.05),
        step_projectile(&mut old,&world,far_player,true,0.05));assert_eq!(unknown,old);
    // Player closer than either mob; retain original event/position.
    let close=Vec3::new(6.0,150.,5.5);
    let mut a=shot(source);let mut b=a;
    assert_eq!(step_projectile_skeleton_targets(&mut a,&world,close,true,&mobs_a,0.05),ProjectileEvent::HitPlayer);
    assert_eq!(step_projectile(&mut b,&world,close,true,0.05),ProjectileEvent::HitPlayer);assert_eq!(a,b);
    // Wall closer than mobs; original collision remains exact.
    world.set_block_quiet(IVec3::new(6,150,5),STONE);
    let mut a=shot(source);let mut b=a;
    assert_eq!(step_projectile_skeleton_targets(&mut a,&world,far_player,true,&mobs_a,0.05),ProjectileEvent::HitBlock);
    assert_eq!(step_projectile(&mut b,&world,far_player,true,0.05),ProjectileEvent::HitBlock);assert_eq!(a,b);
    // Exact contact ties: legacy collider retains priority.
    let mut wall_tie=mob(MobKind::Creeper,6.0,71);wall_tie.pos.x=6.+wall_tie.def().half_width;
    assert_eq!(step_projectile_skeleton_targets(&mut shot(source),&world,far_player,false,&[wall_tie],0.05),ProjectileEvent::HitBlock);
    world.set_block_quiet(IVec3::new(6,150,5),AIR);
    let mut player_tie=mob(MobKind::Creeper,close.x,72);player_tie.pos.x=close.x-0.3+player_tie.def().half_width;
    assert_eq!(step_projectile_skeleton_targets(&mut shot(source),&world,close,true,&[player_tie],0.05),ProjectileEvent::HitPlayer);
    // Hanging collision comes before the supporting block and a mob behind.
    let support=IVec3::new(8,150,5);let normal=IVec3::new(-1,0,0);
    world.set_block_quiet(support,STONE);
    let frame=jogo_voxel::item_frame::ItemFrame::placed(support+normal,normal).unwrap();
    assert!(world.place_item_frame(frame));
    let mut a=shot(source);a.pos.y=150.5;let mut b=a;
    assert_eq!(step_projectile_skeleton_targets(&mut a,&world,far_player,false,&[farther.clone()],0.05),ProjectileEvent::HitItemFrame(frame));
    assert_eq!(step_projectile(&mut b,&world,far_player,false,0.05),ProjectileEvent::HitItemFrame(frame));assert_eq!(a,b);
    assert!(world.attack_item_frame(frame).is_some());
    world.set_block_quiet(support,AIR);
    // Equal nearest boxes use stable entity id, regardless list order.
    let equal=mob(MobKind::Creeper,7.5,19);let mut a=shot(source);let mut b=a;
    assert_eq!(step_projectile_skeleton_targets(&mut a,&world,far_player,false,&[nearer.clone(),equal.clone()],0.05),ProjectileEvent::HitMob(1));
    assert_eq!(step_projectile_skeleton_targets(&mut b,&world,far_player,false,&[equal,nearer.clone()],0.05),ProjectileEvent::HitMob(0));
    assert_eq!(a.pos,b.pos);
    let mut dead=nearer.clone();dead.health=0.;
    assert_eq!(step_projectile_skeleton_targets(&mut shot(source),&world,far_player,false,&[dead,farther],0.05),ProjectileEvent::HitMob(1));
    // The cold entity is centered beyond x=16 but its box protrudes
    // into the loaded chunk, before the legacy terminal block boundary.
    let cold=mob(MobKind::Creeper,16.1,90);assert!(!world.is_resident(cold.pos.block_pos()));
    assert!(cold.aabb().min.x<16.);
    let mut fast=shot(source);fast.vel.x=400.;let mut legacy=fast;
    let baseline=step_projectile(&mut legacy,&world,far_player,false,0.05);
    assert_eq!(step_projectile_skeleton_targets(&mut fast,&world,far_player,false,&[cold],0.05),baseline);
    assert_eq!(fast,legacy);
    println!("JUKEBOX_CAUSAL_SWEEP_OK nearest=2 owner=1 player=1 wall=1 frame=1 terminal_ties=2 tie=2 dead=1 cold=1 unknown_legacy=1 terminal=1");
}

#[test]
fn causal_arrow_origin_not_visual_kind(){
    use jogo_voxel::vanilla_loot::{arrow_loot_cause,LootActor};
    for (origin,attacker,credit) in [
        (ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:42},Some(LootActor::Mob(MobKind::Skeleton)),false),
        (ProjectileOrigin::Player,Some(LootActor::Player),true),
        (ProjectileOrigin::Dispenser{pos:IVec3::new(1,2,3)},None,false),
        (ProjectileOrigin::Unknown,None,false),
    ]{
        let (cause,xp)=arrow_loot_cause(origin);assert_eq!(cause.attacker,attacker);assert_eq!(cause.direct,Some(LootActor::Arrow));assert_eq!(xp,credit);
    }
    let mut deflected=shot(ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:42});assert!(deflected.deflect_skeleton_arrow());
    assert_eq!(arrow_loot_cause(deflected.origin),(jogo_voxel::vanilla_loot::LootDamageCause{attacker:Some(LootActor::Player),direct:Some(LootActor::Arrow)},true));
    println!("JUKEBOX_CAUSAL_ORIGIN_OK origins=4 deflection=1 inferred=0");
}
