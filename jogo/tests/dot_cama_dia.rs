use jogo_voxel::{
 block::{AIR,STONE}, building::{bed_exists_near,bed_spawn,place_bed,try_sleep,use_bed_for_sleep,SleepResult},
 dimension::Dimension, math::{IVec3,Vec3}, save::{game_from_bytes,game_to_bytes,PlayerSave},
 sky::DayCycle, survival::SurvivalState, world::World,
};
const FOOT:IVec3=IVec3::new(7,100,8);
const HEAD:IVec3=IVec3::new(8,100,8);
fn room(dim:Dimension)->World{
 let mut w=World::new_dimension(17,dim);
 for x in 3..14 {for z in 3..14 {w.set_block_quiet(IVec3::new(x,99,z),STONE);}}
 assert!(place_bed(&mut w,FOOT,2));w
}
#[test]
fn clique_de_dia_marca_sem_dormir_e_roundtrip_preserva_spawn(){
 let world=room(Dimension::Overworld);
 let mut day=DayCycle{time_of_day:0.25,..Default::default()};
 let before=day.time_of_day.to_bits();
 let old=match try_sleep(&mut day,false){SleepResult::Slept=>bed_spawn(&world,HEAD),_=>None};
 assert_eq!(old,None);
 for bed in [FOOT,HEAD]{
  let (res,spawn)=use_bed_for_sleep(&world,bed,&mut day,false).unwrap();
  assert_eq!(res,SleepResult::Daytime);
  let spawn=spawn.expect("dia com cama válida deve marcar");
  assert_eq!(spawn,Vec3::new(7.5,100.6,8.5));
  assert_eq!(day.time_of_day.to_bits(),before);
  let from=Vec3::new(4.5,100.,7.5);
  let p=PlayerSave::new(from,0.,0.,spawn,SurvivalState::new());
  let loaded=game_from_bytes(&game_to_bytes(&world,Some(&p),&Default::default())).unwrap();
  assert_eq!(loaded.player.unwrap().spawn,spawn);
  assert!(bed_exists_near(&loaded.world,spawn));
 }
}
#[test]
fn noite_hostil_inferno_e_invalida_nao_regrediram(){
 let mut world=room(Dimension::Overworld);
 let mut day=DayCycle{time_of_day:0.75,..Default::default()};
 assert_eq!(use_bed_for_sleep(&world,FOOT,&mut day,true),Some((SleepResult::MonstersNearby,None)));
 assert_eq!(day.time_of_day,0.75);
 let nether=room(Dimension::Infernal);
 assert_eq!(use_bed_for_sleep(&nether,FOOT,&mut day,false),None);
 assert_eq!(day.time_of_day,0.75);
 assert!(matches!(use_bed_for_sleep(&world,FOOT,&mut day,false),Some((SleepResult::Slept,Some(_)))));
 assert!(day.is_day());
 day.time_of_day=0.25;
 world.set_block_quiet(IVec3::new(FOOT.x,FOOT.y+1,FOOT.z),STONE);
 assert_eq!(use_bed_for_sleep(&world,FOOT,&mut day,false),Some((SleepResult::Daytime,None)));
 world.set_block_quiet(HEAD,AIR);
 assert_eq!(use_bed_for_sleep(&world,FOOT,&mut day,false),Some((SleepResult::Daytime,None)));
 world.set_block_quiet(FOOT,AIR);
 assert_eq!(use_bed_for_sleep(&world,FOOT,&mut day,false),None);
}
