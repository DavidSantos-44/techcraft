use jogo_voxel::{
    block::STONE,drops::{split_xp_orbs,update_xp_orbs},math::{IVec3,Vec3},
    save::{game_from_bytes,game_to_bytes},world::World,
};
const AT:Vec3=Vec3::new(7.5,90.,8.5);
fn scene()->World {
    let mut w=World::new(17);
    for x in 4..=11 {for z in 4..=13 {w.set_block_quiet(IVec3::new(x,89,z),STONE);}}
    w
}
#[test]
fn proximo_todos_os_dois_segundos_pousa_sem_coleta_antes_do_atraso(){
    let w=scene();
    let mut near=split_xp_orbs(70,AT+Vec3::new(0.,0.5,0.));
    for o in &mut near {o.pickup_delay=2.0;}
    let mut far=near.clone();
    let away=AT+Vec3::new(0.,0.,20.);
    for i in 0..39 {
        assert_eq!(update_xp_orbs(&mut near,&w,AT,0.05),0,"quadro {i}");
        assert_eq!(update_xp_orbs(&mut far,&w,away,0.05),0);
        assert_eq!(near,far,"gravidade/pouso não dependem do raio sem atração");
        assert!(near.iter().all(|o| o.pos.y>=90.0),"nenhum orbe sob o piso");
    }
    assert!(near.iter().all(|o| (o.pos.y-90.12).abs()<0.001 && o.pickup_delay>0.0));
    let got:u32=(0..4).map(|_|update_xp_orbs(&mut near,&w,AT,0.05)).sum();
    assert_eq!(got,70);
    assert_eq!(update_xp_orbs(&mut near,&w,AT,0.05),0);
}

#[test]
fn atraso_parcial_e_piso_reabrem_sem_reiniciar_coleta(){
    let mut w=scene();
    let mut orbs=split_xp_orbs(70,AT+Vec3::new(0.,0.5,0.));
    for o in &mut orbs {o.pickup_delay=2.0;}
    for _ in 0..20 {assert_eq!(update_xp_orbs(&mut orbs,&w,AT,0.05),0);}
    assert!(orbs.iter().all(|o| (o.pickup_delay-1.).abs()<0.001));
    w.set_orb_records(&orbs).unwrap();
    let mut reopened=game_from_bytes(&game_to_bytes(&w,None,&Default::default())).unwrap().world;
    let mut orbs2=reopened.take_orb_records();
    assert_eq!(orbs2,orbs);
    for _ in 0..19 {assert_eq!(update_xp_orbs(&mut orbs2,&reopened,AT,0.05),0);}
    let total:u32=(0..4).map(|_|update_xp_orbs(&mut orbs2,&reopened,AT,0.05)).sum();
    assert_eq!(total,70);
    reopened.set_orb_records(&orbs2).unwrap();
    assert!(game_from_bytes(&game_to_bytes(&reopened,None,&Default::default())).unwrap().world.orb_records().is_empty());
}
