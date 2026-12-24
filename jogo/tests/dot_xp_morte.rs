use jogo_voxel::{
    block::STONE, drops::{split_xp_orbs,update_xp_orbs}, experience::{xp_to_next,Experience},
    math::{IVec3,Vec3},save::{game_from_bytes,game_to_bytes,PlayerSave},
    survival::SurvivalState,world::World,
};
fn xp_at(level:u32,part:u32)->Experience{
    let mut xp=Experience::new();
    assert!(part<xp_to_next(level));
    xp.add((0..level).map(xp_to_next).sum::<u32>()+part);
    assert_eq!((xp.level,xp.points),(level,part));
    xp
}
#[test]
fn morte_depende_do_nivel_e_conserva_teto_de_cem(){
    for (level,part,wanted,old) in [(0,0,0,0),(0,6,0,6),(1,5,7,12),(5,0,35,55),
                                   (10,0,70,100),(10,26,70,100),(14,0,98,100),
                                   (15,0,100,100),(30,0,100,100)] {
        let mut xp=xp_at(level,part);
        assert_eq!(xp.total.min(100),old,"reproduz a fórmula anterior");
        assert_eq!(xp.die(),wanted);
        assert_eq!(xp,Experience::default());
        assert_eq!(xp.die(),0,"segunda morte sem ganhar XP não gera orbes");
    }
}
#[test]
fn morte_reabre_orbes_e_coleta_70_uma_vez(){
    let at=Vec3::new(7.5,90.,8.5);
    let spawn=Vec3::new(7.5,90.,20.5);
    let mut w=World::new(17);
    for x in 5..=10 {for z in 5..=11 {w.set_block_quiet(IVec3::new(x,89,z),STONE);}}
    let mut p=SurvivalState::new();
    p.experience=xp_at(10,13);
    let dropped=p.experience.die();
    assert_eq!(dropped,70);
    assert_eq!(p.experience,Experience::default());
    let mut records=split_xp_orbs(dropped,at+Vec3::new(0.,0.5,0.));
    for orb in &mut records {orb.pickup_delay=2.0;}
    w.set_orb_records(&records).unwrap();
    let data=game_to_bytes(&w,Some(&PlayerSave::new(spawn,0.,0.,spawn,p)),&Default::default());
    let mut reopened=game_from_bytes(&data).unwrap();
    let mut player=reopened.player.take().unwrap();
    assert_eq!(player.survival.experience,Experience::default());
    assert_eq!(game_to_bytes(&reopened.world,Some(&player),&Default::default()),data);
    let mut live=reopened.world.take_orb_records();
    assert_eq!(live,records);
    assert!(reopened.world.take_orb_records().is_empty());
    for _ in 0..30 {assert_eq!(update_xp_orbs(&mut live,&reopened.world,spawn,0.05),0);}
    for _ in 30..45 {assert_eq!(update_xp_orbs(&mut live,&reopened.world,spawn,0.05),0);}
    let picked:u32=(0..120).map(|_|update_xp_orbs(&mut live,&reopened.world,at,0.05)).sum();
    assert_eq!(picked,70);
    player.survival.experience.add(picked);
    assert_eq!((player.survival.experience.level,player.survival.experience.points),(5,15));
    assert!(live.is_empty());
    assert_eq!(update_xp_orbs(&mut live,&reopened.world,at,0.05),0);
    reopened.world.set_orb_records(&live).unwrap();
    let post=game_from_bytes(&game_to_bytes(&reopened.world,Some(&player),&Default::default())).unwrap();
    assert!(post.world.orb_records().is_empty());
    assert_eq!(post.player.unwrap().survival.experience.total,70);
}
