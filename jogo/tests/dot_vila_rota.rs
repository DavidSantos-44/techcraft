use jogo_voxel::{block::{STONE,COMPOSTER,GRINDSTONE,LECTERN,BREWING_STAND,gate_block,WATER},world::World,math::IVec3,village_navigation::work_route};
fn p(x:i32,y:i32,z:i32)->IVec3 {IVec3::new(x,y,z)}
#[test]
fn rota_contorna_parede_sem_cruzar_portao_ou_agua() {
 for station in [COMPOSTER,GRINDSTONE,LECTERN,BREWING_STAND] {
  let mut w=World::new(7);
  for x in 0..12 {for z in 0..12{w.set_block_quiet(p(x,40,z),STONE);}}
  let station_pos=p(8,41,5);w.set_block_quiet(station_pos,station);
  for z in 3..8 {for y in [41,42]{w.set_block_quiet(p(5,y,z),STONE);}}
  w.set_block_quiet(p(5,41,2),gate_block(false,1));
  w.set_block_quiet(p(5,41,8),WATER);
  for x in 0..12 {w.set_block_quiet(p(x,41,0),STONE);w.set_block_quiet(p(x,41,11),STONE);}
  let route=work_route(&w,p(2,41,5),station_pos).unwrap();
  assert!(route.iter().all(|q|*q!=p(5,41,2)&&*q!=p(5,41,8)));
  let q=route.last().unwrap();assert_eq!((q.x-8).abs()+(q.z-5).abs(),1);
 }
}

#[test]
fn estacao_removida_nao_recarrega_troca_no_trabalho() {
    use jogo_voxel::{block::AIR,math::Vec3,mobs::{Mob,MobKind,MobState,update_mobs_weather_villages},
      village::{Profession,VillagerData,OFFERS_PER_PROFESSION},village_navigation::VillageRuntime};
    let mut w=World::new(7);
    for x in 0..12 {for z in 0..12{w.set_block_quiet(p(x,40,z),STONE);}}
    let ws=p(8,41,5);w.set_block_quiet(ws,LECTERN);
    let mut m=Mob::new(MobKind::Villager,Vec3::new(3.5,41.,5.5),31);
    let mut data=VillagerData::new(Some(Profession::Librarian),p(3,41,5),p(4,41,5),ws,p(3,41,5));
    data.xp=10;data.uses=[1;OFFERS_PER_PROFESSION];data.restock_timer=0.;
    m.villager=Some(data);let mut mobs=vec![m];let mut runtime=VillageRuntime::default();
    for _ in 0..150 {update_mobs_weather_villages(&mut mobs,&w,Vec3::new(6.,41.,10.),false,0.7,0.05,false,Some(&mut runtime));}
    assert_eq!(mobs[0].state,MobState::Work);
    assert!((mobs[0].pos.x-8.5).abs()<1.5);
    assert_eq!(mobs[0].villager.unwrap().uses,[0;OFFERS_PER_PROFESSION]);
    w.set_block_quiet(ws,AIR);
    let d=mobs[0].villager.as_mut().unwrap();d.uses=[1;OFFERS_PER_PROFESSION];d.restock_timer=0.0;
    for _ in 0..140 {update_mobs_weather_villages(&mut mobs,&w,Vec3::new(6.,41.,10.),false,0.7,0.05,false,Some(&mut runtime));}
    assert_ne!(mobs[0].state,MobState::Work);
    assert_eq!(mobs[0].villager.unwrap().uses,[1;OFFERS_PER_PROFESSION]);
}

#[test]
fn quatro_profissoes_chegam_e_reabastecem_em_vila_gerada() {
    use jogo_voxel::{block::door_info,building::toggle_door,chunk::ChunkPos,generation::generate_chunk,
      math::Vec3,mobs::{Mob,MobKind,update_mobs_weather_villages},village::{village_plan,VillagerData,OFFERS_PER_PROFESSION},village_navigation::VillageRuntime};
    let seed=20261212;
    let plan=(-3..=3).flat_map(|z|(-3..=3).map(move|x|(x,z)))
        .find_map(|r|village_plan(seed,r)).unwrap();
    let c=ChunkPos::from_world(plan.center.x,plan.center.z);
    let mut w=World::new(seed);
    w.insert_chunks_batch((-3..=3).flat_map(|dz|(-3..=3).map(move|dx|generate_chunk(seed,c.offset(dx,dz)))).collect());
    let mut mobs=Vec::new();
    for (i,h) in plan.houses.iter().enumerate(){
        if let (Some(prof),Some(ws))=(h.profession,h.workstation){
            let mut m=Mob::new(MobKind::Villager,h.spawn,2*(i+1) as u64);
            let mut d=VillagerData::new(Some(prof),h.center,h.bed,ws,plan.center);
            d.uses=[1;OFFERS_PER_PROFESSION];d.xp=10;m.villager=Some(d);mobs.push(m);
        }
    }
    assert_eq!(mobs.len(),4);
    let mut runtime=VillageRuntime::default();runtime.collect_plan(&plan);
    let mut reached=[None;4];let mut door_count=0;
    let mut ns=Vec::new();
    for tick in 1..=240 {
        let start=std::time::Instant::now();
        let out=update_mobs_weather_villages(&mut mobs,&w,Vec3::new(plan.center.x as f32,plan.center.y as f32,plan.center.z as f32),false,0.75,0.05,false,Some(&mut runtime));
        ns.push(start.elapsed().as_nanos());
        for p in out.door_toggles {
            if door_info(w.get_block(p)).is_some_and(|(_,open,_)|!open)&&toggle_door(&mut w,p).is_some(){door_count+=1;}
        }
        for (i,m) in mobs.iter().enumerate(){
            if reached[i].is_none() && m.villager.unwrap().uses==[0;OFFERS_PER_PROFESSION]{reached[i]=Some(tick);}
        }
    }
    assert!(reached.iter().all(Option::is_some),"chegadas {reached:?}");
    assert_eq!(door_count,2);
    ns.sort_unstable();
    println!("reabasteceu={reached:?}, portas={door_count}, update p50/p95/p99/max ns=[{},{},{},{}]",ns[119],ns[227],ns[237],ns[239]);
}
