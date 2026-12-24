use jogo_voxel::{
    block::{LAVA, STONE},
    eggs::{hatch, struck_mob},
    endgame::{step_projectile, Projectile, ProjectileEvent, ProjectileKind},
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind},
    world::World,
};
#[test]
fn voo_quebra_ao_tocar_piso_e_pintinhos_cabem() {
    let mut world=World::new(1);
    for z in 3..=10 { for x in 3..=10 { world.set_block_quiet(IVec3::new(x,80,z),STONE); } }
    let origin=Vec3::new(6.5,82.5,8.5);
    let mut egg=Projectile::new(ProjectileKind::Egg,origin,Vec3::new(0.,-2.,-3.),0.);
    assert_eq!(step_projectile(&mut egg,&world,origin,true,0.05),ProjectileEvent::Flying);
    let impact=(0..80).find_map(|_|(step_projectile(&mut egg,&world,origin,true,0.05)==ProjectileEvent::HitBlock).then_some(egg.pos)).unwrap();
    let mut mobs=vec![];
    assert_eq!(hatch(&mut mobs,&world,impact,1,100),0);
    assert_eq!(hatch(&mut mobs,&world,impact,8,100),1);
    assert_eq!(hatch(&mut mobs,&world,impact,0,100),4);
    assert!(mobs.iter().all(|m|m.kind==MobKind::Chicken && m.is_juvenile()));
    assert_eq!(mobs.iter().map(|m|m.id).collect::<std::collections::HashSet<_>>().len(),5);
    assert!(mobs.iter().all(|m|m.pos.y>=81.0));
}

#[test]
fn entidade_atras_de_parede_nao_e_acertada() {
    let mut world=World::new(1);
    for x in 4..=9 {world.set_block_quiet(IVec3::new(x,79,6),STONE);}
    let mut mobs=vec![Mob::new(MobKind::Pig,Vec3::new(8.5,80.,6.5),99)];
    let from=Vec3::new(4.5,80.4,6.5); let to=Vec3::new(9.5,80.4,6.5);
    assert_eq!(struck_mob(&mobs,&world,from,to),Some(0));
    world.set_block_quiet(IVec3::new(6,80,6),STONE);
    assert_eq!(struck_mob(&mobs,&world,from,to),None);
    mobs[0].health=0.0;
    assert_eq!(struck_mob(&mobs,&world,from,to),None);
}

#[test]
fn lava_e_rocha_fechada_nao_recebem_pintinho() {
    let mut world=World::new(1);
    let impact=Vec3::new(8.5,80.0,8.5);
    for z in 7..=9 {for x in 7..=9{for y in 80..=81 {world.set_block_quiet(IVec3::new(x,y,z),STONE);}}}
    let mut mobs=vec![];
    assert_eq!(hatch(&mut mobs,&world,impact,0,0),0);
    world.set_block_quiet(IVec3::new(8,81,8),LAVA);
    assert_eq!(hatch(&mut mobs,&world,impact,0,0),0);
}
