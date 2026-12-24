use jogo_voxel::{
    block::{CACTUS,STONE}, item::ItemRegistry, math::{IVec3,Vec3}, physics::Player,
    survival::SurvivalState, world::World,
};

fn cena() -> (World, IVec3) {
    let mut w=World::new(17);
    for x in -3..=3 { for z in -3..=3 { w.set_block_quiet(IVec3::new(x,89,z),STONE); }}
    let p=IVec3::new(0,90,0);
    w.set_block_quiet(p,CACTUS);
    (w,p)
}

#[test]
fn lateral_dana_sem_centro_entrar_na_celula() {
    let (w,cell)=cena();
    let items=ItemRegistry::new();
    let mut p=Player::new(Vec3::new(-1.,90.,0.5));
    let mut s=SurvivalState::new();
    for _ in 0..35 {
        p.update(&w,Vec3::new(1.,0.,0.),false,false,0.05);
        let touching=p.touches_cactus(&w);
        s.tick_environment_rain(0.05,p.in_water,p.head_in_water,p.in_lava,false,touching,&items);
    }
    assert_ne!(p.pos.block_pos(),cell);
    assert!((p.aabb().max.x-0.0625).abs()<0.002,"{:?}",p.pos);
    assert!(s.health < 20.0,"cacto não feriu, posição: {:?}",p.pos);
}

#[test]
fn topo_colide_a_quinze_dezesseis_avos() {
    let (w,_)=cena();
    let mut p=Player::new(Vec3::new(0.5,92.5,0.5));
    for _ in 0..40 {p.update(&w,Vec3::ZERO,false,false,0.05);}
    assert!(p.on_ground);
    assert!((p.pos.y-90.9375).abs()<0.002,"y={}",p.pos.y);
    assert!(p.touches_cactus(&w));
    assert!(!Player::new(Vec3::new(0.5,91.,0.5)).touches_cactus(&w));
}


#[test]
fn contato_imediato_sem_duplicar_ao_reencostar_e_criativo_intacto() {
    let (w,_)=cena();
    let r=ItemRegistry::new();
    let p=Player::new(Vec3::new(-0.24,90.,0.5));
    let gap=Player::new(Vec3::new(-0.3,90.,0.5));
    let mut s=SurvivalState::new();
    assert!(!gap.touches_cactus(&w));
    assert!(p.touches_cactus(&w));
    let tick=|s:&mut SurvivalState,touch|s.tick_environment_rain(0.05,false,false,false,false,touch,&r);
    assert_eq!(tick(&mut s,true),1.);
    for t in 1..10 {assert_eq!(tick(&mut s,t%2==0),0.);}
    assert_eq!(tick(&mut s,true),1.);
    s.mode=jogo_voxel::survival::GameMode::Creative;
    for _ in 0..30 {assert_eq!(tick(&mut s,true),0.);}
    assert_eq!(s.health,18.);
    assert_eq!(s.fire_timer,0.);
}
