use jogo_voxel::{
    alchemy::EffectKind, block::{CAMPFIRE_LIT,CAMPFIRE_UNLIT,STONE}, campfire::{touches_lit_top,CONTACT_TOP},
    item::ItemRegistry, math::{IVec3,Vec3}, physics::Player, survival::{GameMode,SurvivalState}, world::World,
};
fn scene()->World{
    let mut world=World::new(17);
    for x in -4..=4 {for z in -4..=4 {world.set_block_quiet(IVec3::new(x,89,z),STONE);}}
    world.set_block_quiet(IVec3::new(0,90,0),CAMPFIRE_LIT);
    world.set_block_quiet(IVec3::new(2,90,0),CAMPFIRE_UNLIT);
    world
}
fn body(x:f32,height:f32)->Player{Player::new(Vec3::new(x,90.+height,0.5))}
#[test]
fn passo_real_repete_dano_so_acesa_sem_queimar() {
    let world=scene();
    let r=ItemRegistry::new();
    let mut p=body(0.5,1.4);
    let mut before=SurvivalState::new();
    let mut after=SurvivalState::new();
    let mut hits=Vec::new();
    for frame in 0..60 {
        p.update(&world,Vec3::ZERO,false,false,0.05);
        // O caminho existente da casca não conhece fogueira.
        before.tick_environment_rain(0.05,p.in_water,p.head_in_water,p.in_lava,false,false,&r);
        after.tick_environment_rain(0.05,p.in_water,p.head_in_water,p.in_lava,false,false,&r);
        if after.tick_campfire_contact(&world,p.aabb(),0.05,&r)>0.0 {hits.push(frame);}
    }
    assert!(p.on_ground);
    assert!((p.pos.y-(90.+CONTACT_TOP)).abs()<0.001);
    assert_eq!(before.health,20.0);
    assert_eq!(hits.len(),6);
    assert!(hits.windows(2).all(|v| v[1]-v[0]==10));
    assert_eq!(after.health,14.);
    assert_eq!(after.fire_timer,0.);
}
#[test]
fn apagada_vizinho_toque_e_resistencias() {
    let world=scene(); let r=ItemRegistry::new();
    assert!(!touches_lit_top(&world,body(0.5,CONTACT_TOP+0.12).aabb()));
    assert!(!touches_lit_top(&world,body(0.5,CONTACT_TOP-0.12).aabb()));
    assert!(!touches_lit_top(&world,body(1.301,CONTACT_TOP).aabb()));
    assert!(touches_lit_top(&world,body(1.18,CONTACT_TOP).aabb()));
    assert!(!touches_lit_top(&world,body(2.5,CONTACT_TOP).aabb()));
    let mut state=SurvivalState::new();
    let lit=body(0.5,CONTACT_TOP).aabb();
    state.effects.apply(EffectKind::FireResistance,0,20.0);
    assert_eq!(state.tick_campfire_contact(&world,lit,0.05,&r),0.);
    state.effects.clear();
    state.mode=GameMode::Creative;
    assert_eq!(state.tick_campfire_contact(&world,lit,0.05,&r),0.);
    state.mode=GameMode::Survival;
    assert_eq!(state.tick_campfire_contact(&world,lit,0.05,&r),1.);
    state.tick_campfire_contact(&world,body(2.5,CONTACT_TOP).aabb(),0.05,&r);
    assert_eq!(state.tick_campfire_contact(&world,lit,0.05,&r),0.,"pular de volta não duplica dano");
}
