use jogo_voxel::{
    block::{STONE,door_block_with_power,door_info},building::{place_door,toggle_door},
    math::{IVec3,Vec3},mobs::{Mob,MobKind},
    village::{Profession,VillagerData},village_door::{collect,record,apply},world::World,
};
const D:IVec3=IVec3::new(8,80,8);
fn actor(id:u64,pos:Vec3)->Mob{
    let mut m=Mob::new(MobKind::Villager,pos,id);m.id=id;
    m.villager=Some(VillagerData::new(Some(Profession::Farmer),D,D,D,D));m
}
fn fixture()->(World,Vec<Mob>){
    let mut w=World::new(1);w.set_block_quiet(D+IVec3::new(0,-1,0),STONE);
    assert!(place_door(&mut w,D,2));
    let mut owner=actor(1,Vec3::new(7.5,80.,8.5));
    owner.villager.as_mut().unwrap().door_visit=record(&w,D,owner.pos);
    assert!(owner.villager.unwrap().door_visit.is_some());
    // Evento de abrir e avaliação no mesmo passo não perdem a memória.
    let mut mobs=vec![owner];let mut close=Vec::new();
    collect(&w,&mut mobs,Vec3::new(5.,80.,8.5),&[D],&mut close);
    assert!(close.is_empty()&&mobs[0].villager.unwrap().door_visit.is_some());
    assert_eq!(toggle_door(&mut w,D),Some(true));
    mobs[0].pos=Vec3::new(9.6,80.,8.5);
    (w,mobs)
}
#[test]
fn poi_route_door_does_not_close_on_player_or_mob_or_redstone(){
    let(w,mut mobs)=fixture();let mut close=Vec::new();
    let far=Vec3::new(5.,80.,8.5);
    collect(&w,&mut mobs,Vec3::new(8.5,80.,8.5),&[],&mut close);
    assert!(close.is_empty());
    mobs.push(actor(2,Vec3::new(8.5,80.,8.5)));
    collect(&w,&mut mobs,far,&[],&mut close);assert!(close.is_empty());
    assert!(mobs[0].villager.unwrap().door_visit.is_some());
    mobs[1].pos=far;collect(&w,&mut mobs,far,&[],&mut close);
    assert_eq!(close,vec![(D,2)]);
    let mut w=w;
    // Redstone muda o estado entre decisão e aplicação.
    w.set_block_quiet(D,door_block_with_power(false,true,2,true));
    w.set_block_quiet(D+IVec3::new(0,1,0),door_block_with_power(true,true,2,true));
    assert!(!apply(&mut w,D,2));assert!(door_info(w.get_block(D)).unwrap().1);
    // Uma porta fechada por outra ação tampouco é reaberta.
    w.set_block_quiet(D,door_block_with_power(false,false,2,false));
    w.set_block_quiet(D+IVec3::new(0,1,0),door_block_with_power(true,false,2,false));
    assert!(!apply(&mut w,D,2));assert!(!door_info(w.get_block(D)).unwrap().1);
    println!("VILLAGER_DOOR_SAFE_OK player=1 mob=1 redstone=1 no_reopen=1");
}
