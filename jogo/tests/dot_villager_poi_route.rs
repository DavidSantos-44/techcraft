use jogo_voxel::{
    block::{AIR,STONE,COMPOSTER},building::place_bed,chunk::{Chunk,ChunkPos},
    math::{IVec3,Vec3},mobs::{Mob,MobKind,MobState,update_mobs},
    village::{Profession,VillagerData},
    village_claims::{reconcile,bed_head,Probe,MAX_POI_SEARCHES_PER_TICK,MAX_POI_CELLS_PER_TICK},
    village_nav::{plan,NavBudget,Purpose,Plan,MAX_NODES_PER_TICK,MAX_PROBES_PER_TICK},
    village_restock::DayStamp,world::World,
};
const Y:i32=160;
fn room()->World{
    let mut w=World::new(8101);
    for cx in -1..=2{for cz in -1..=1{
        let mut c=Chunk::new(ChunkPos::new(cx,cz));
        for x in 0..16{for z in 0..16{c.set(x,Y-1,z,STONE);}}
        w.insert_chunk(c);
    }}
    w
}
fn pos(x:i32,z:i32)->Vec3{Vec3::new(x as f32+0.5,Y as f32,z as f32+0.5)}
fn mob(id:u64,p:Vec3,work:IVec3,bed:IVec3,profession:Option<Profession>)->Mob{
    let mut m=Mob::new(MobKind::Villager,p,id);m.id=id;
    m.villager=Some(VillagerData::new(profession,p.block_pos(),bed,work,p.block_pos()));m
}
fn wall(w:&mut World,x:i32,z0:i32,z1:i32){
    for z in z0..=z1{for y in Y..=Y+3{w.set_block_quiet(IVec3::new(x,y,z),STONE);}}
}
#[test]
fn poi_route_acquires_reachable_not_nearest_sealed(){
    let mut w=room();let start=pos(5,8);
    let bad_work=IVec3::new(8,Y,8);let good_work=IVec3::new(4,Y,12);
    w.set_block_quiet(bad_work,COMPOSTER);w.set_block_quiet(good_work,COMPOSTER);
    for x in 7..=9{for z in 7..=9{if x==7||x==9||z==7||z==9{for y in Y..=Y+3{w.set_block_quiet(IVec3::new(x,y,z),STONE);}}}}
    let bad_bed=IVec3::new(8,Y,5);let good_bed=IVec3::new(4,Y,14);
    assert!(place_bed(&mut w,bad_bed,0));assert!(place_bed(&mut w,good_bed,0));
    for x in 7..=9{for z in 3..=6{if x==7||x==9||z==3||z==6{for y in Y..=Y+3{w.set_block_quiet(IVec3::new(x,y,z),STONE);}}}}
    let Probe::Valid(good_head)=bed_head(&w,good_bed)else{panic!("valid bed");};
    let mut rows=vec![mob(1,start,IVec3::new(5,Y,8),IVec3::new(5,Y,8),None)];
    let claims=reconcile(&w,&mut rows,start,true,0.);
    let d=rows[0].villager.unwrap();
    assert_eq!(d.workstation,good_work);assert_eq!(d.bed,good_head);
    assert_eq!(claims.work_owner(good_work),Some(1));assert_eq!(claims.bed_owner(good_head),Some(1));
    assert_eq!(claims.work_owner(bad_work),None);
    assert!(claims.nav.nodes<=MAX_NODES_PER_TICK&&claims.nav.probes<=MAX_PROBES_PER_TICK);
    assert!(claims.searches<=MAX_POI_SEARCHES_PER_TICK&&claims.search.cells_scanned<=MAX_POI_CELLS_PER_TICK);
    println!("VILLAGER_POI_ROUTE_CHOICE_OK work=1 bed=1 unreachable=2 nodes={} probes={} cells={}",claims.nav.nodes,claims.nav.probes,claims.search.cells_scanned);
}

#[test]
fn poi_route_real_mob_detours_and_reaches_bed_work(){
    let mut w=room();let start=pos(5,8);
    // Muro direto; a única passagem curta fica ao sul (z=12).
    wall(&mut w,8,-4,11);
    let bed=IVec3::new(11,Y,8);assert!(place_bed(&mut w,bed,0));
    let Probe::Valid(head)=bed_head(&w,bed)else{panic!("bed");};
    let work=IVec3::new(11,Y,10);w.set_block_quiet(work,COMPOSTER);
    let mut budget=NavBudget::default();
    let route=plan(&w,start,&[head],Purpose::Bed,&mut budget);
    println!("VILLAGER_POI_ROUTE_PLAN_OK nodes={} probes={}",budget.nodes,budget.probes);
    assert!(matches!(route,Plan::Found(_)),"route budget or geometry");
    let mut rows=vec![mob(1,start,work,bed,Some(Profession::Farmer))];
    let mut travelled=0.;let mut detour=false;let mut slept=false;let mut ticks=0;
    for _ in 0..1000{
        let previous=rows[0].pos;
        update_mobs(&mut rows,&w,start,false,-0.8,0.05);ticks+=1;
        let delta=(rows[0].pos-previous).length();
        assert!(delta<0.5,"teleport {delta}");
        travelled+=delta;
        detour|=rows[0].pos.z>=12.0;
        if rows[0].state==MobState::Sleep{slept=true;break;}
    }
    assert!(slept,"not sleeping {:?}",rows[0].pos);assert!(detour);assert!(travelled>8.);
    assert!(jogo_voxel::village_nav::at_access(&w,rows[0].pos,head,Purpose::Bed));
    // Mesmo corpo percorre o trabalho e repõe só após chegar.
    rows[0].pos=start;rows[0].vel=Vec3::ZERO;rows[0].think_timer=2000.;
    rows[0].state=MobState::Work;
    let d=rows[0].villager.as_mut().unwrap();d.uses[0]=1;d.restock_timer=0.;d.xp=2;d.poi_route=None;
    d.target=Some(Vec3::new(work.x as f32+0.5,Y as f32,work.z as f32+0.5));
    w.restock_clock=DayStamp::new(7,0.25);
    let mut got_work=false;let mut second_ticks=0;
    for _ in 0..1000{
        let previous=rows[0].pos;update_mobs(&mut rows,&w,start,false,1.,0.05);second_ticks+=1;
        assert!((rows[0].pos-previous).length()<0.5);
        if rows[0].villager.unwrap().uses[0]==0&&jogo_voxel::village_nav::at_access(&w,rows[0].pos,work,Purpose::Work){got_work=true;break;}
    }
    assert!(got_work,"never reached station {:?}",rows[0].pos);
    assert!(rows[0].villager.unwrap().daily_restock.is_some());
    println!("VILLAGER_POI_ROUTE_WALK_OK bed=1 work=1 detour=1 no_teleport=1 ticks={} work_ticks={}",ticks,second_ticks);
}

#[test]
fn poi_route_cold_reactivation_and_shared_budgets(){
    let mut w=room();let start=pos(14,8);let p=IVec3::new(19,Y,8);
    w.set_block_quiet(p,COMPOSTER);
    let cold=w.remove_chunk(ChunkPos::new(1,0)).unwrap();
    let mut budget=NavBudget::default();
    assert!(!matches!(plan(&w,start,&[p],Purpose::Work,&mut budget),Plan::Found(_)));
    assert!(budget.nodes<=MAX_NODES_PER_TICK&&budget.probes<=MAX_PROBES_PER_TICK);
    // Memória persiste, mas a IA não entra em chunk ausente.
    let mut walker=vec![mob(81,start,p,start.block_pos(),Some(Profession::Farmer))];
    walker[0].state=MobState::Work;walker[0].think_timer=2000.;
    for _ in 0..40{update_mobs(&mut walker,&w,start,false,1.,0.05);assert!(walker[0].pos.x<16.0);}
    assert_eq!(walker[0].villager.unwrap().workstation,p);
    w.insert_chunk(cold);let mut budget=NavBudget::default();
    assert!(matches!(plan(&w,start,&[p],Purpose::Work,&mut budget),Plan::Found(_)));
    walker[0].state=MobState::Work;walker[0].think_timer=2000.;
    let mut reached=false;
    for _ in 0..400{let prev=walker[0].pos;update_mobs(&mut walker,&w,start,false,1.,0.05);
        assert!((walker[0].pos-prev).length()<0.5);
        if jogo_voxel::village_nav::at_access(&w,walker[0].pos,p,Purpose::Work){reached=true;break;}}
    assert!(reached&&walker[0].pos.x>=16.);
    // A procura não passa dos tetos mesmo com dezenas de aldeões
    // disputando uma estação; cooldown evita trabalho repetido.
    let mut rows=(0..24).map(|id|mob(id,start,start.block_pos(),start.block_pos(),None)).collect::<Vec<_>>();
    let c=reconcile(&w,&mut rows,start,true,0.);
    assert!(c.searches<=MAX_POI_SEARCHES_PER_TICK);
    assert!(c.search.cells_scanned<=MAX_POI_CELLS_PER_TICK);
    assert!(c.nav.nodes<=MAX_NODES_PER_TICK&&c.nav.probes<=MAX_PROBES_PER_TICK);
    let c2=reconcile(&w,&mut rows,start,true,0.);
    assert_eq!(c2.searches,0);
    let mut full=NavBudget{nodes:MAX_NODES_PER_TICK,probes:MAX_PROBES_PER_TICK};
    assert_eq!(plan(&w,start,&[p],Purpose::Work,&mut full),Plan::Deferred);
    assert_eq!((full.nodes,full.probes),(MAX_NODES_PER_TICK,MAX_PROBES_PER_TICK));
    println!("VILLAGER_POI_ROUTE_BUDGET_OK cold=1 reactivated=1 cold_walk=1 reactivated_walk=1 villagers=24 searches={} nodes={} probes={} cells={} repeated=0",c.searches,c.nav.nodes,c.nav.probes,c.search.cells_scanned);
}

#[test]
fn poi_route_opens_real_door_not_ghost_passage(){
    let mut w=room();let start=pos(5,8);
    wall(&mut w,8,-12,16);
    let door=IVec3::new(8,Y,8);w.set_block_quiet(door,AIR);
    w.set_block_quiet(IVec3::new(8,Y+1,8),AIR);
    assert!(jogo_voxel::building::place_door(&mut w,door,2));
    let work=IVec3::new(11,Y,8);w.set_block_quiet(work,COMPOSTER);
    let mut rows=vec![mob(91,start,work,start.block_pos(),Some(Profession::Farmer))];
    rows[0].state=MobState::Work;rows[0].think_timer=2000.;
    let mut opened=0;let mut reached=false;
    for _ in 0..500{
        let prev=rows[0].pos;
        let outcome=update_mobs(&mut rows,&w,start,false,1.,0.05);
        assert!((rows[0].pos-prev).length()<0.5);
        for p in outcome.door_toggles{
            if jogo_voxel::building::toggle_door(&mut w,p)==Some(true){opened+=1;}
        }
        for (p,facing) in outcome.door_closes{assert!(jogo_voxel::village_door::apply(&mut w,p,facing));}
        if jogo_voxel::village_nav::at_access(&w,rows[0].pos,work,Purpose::Work){reached=true;break;}
    }
    assert!(reached,"door route {:?}, opens {opened}",rows[0].pos);assert_eq!(opened,1);
    println!("VILLAGER_POI_ROUTE_DOOR_OK opened=1 reached=1 no_teleport=1");
}

#[test]
fn poi_route_budget_does_not_starve_later_ids(){
    let mut w=room();let trapped=pos(2,8);let near=pos(18,8);
    for x in 1..=3{for z in 7..=9{if x!=2||z!=8{for y in Y..=Y+3{
        w.set_block_quiet(IVec3::new(x,y,z),STONE);
    }}}}
    let station=IVec3::new(19,Y,8);w.set_block_quiet(station,COMPOSTER);
    let mut rows=(1..=24).map(|id|{
        let p=if id==24{near}else{trapped};
        mob(id,p,p.block_pos(),p.block_pos(),None)
    }).collect::<Vec<_>>();
    let mut acquired=0;
    for tick in 1..=160{
        let c=reconcile(&w,&mut rows,trapped,true,0.05);
        assert!(c.searches<=MAX_POI_SEARCHES_PER_TICK&&c.search.cells_scanned<=MAX_POI_CELLS_PER_TICK);
        assert!(c.nav.nodes<=MAX_NODES_PER_TICK&&c.nav.probes<=MAX_PROBES_PER_TICK);
        if c.work_owner(station)==Some(24){acquired=tick;break;}
        assert_eq!(c.work_owner(station),None);
    }
    assert!(acquired>0,"aldeão acessível não deve perder sempre o orçamento para os 23 anteriores");
    println!("VILLAGER_POI_ROUTE_FAIR_OK villagers=24 trapped=23 acquired=24 ticks={acquired}");
}

#[test]
fn poi_route_closes_owned_door_after_crossing(){
    let mut w=room();let start=pos(5,8);let door=IVec3::new(8,Y,8);
    wall(&mut w,8,-12,16);w.set_block_quiet(door,AIR);
    w.set_block_quiet(door+IVec3::new(0,1,0),AIR);
    assert!(jogo_voxel::building::place_door(&mut w,door,2));
    let work=IVec3::new(14,Y,8);w.set_block_quiet(work,COMPOSTER);
    let mut rows=vec![mob(91,start,work,start.block_pos(),Some(Profession::Farmer))];
    rows[0].state=MobState::Work;rows[0].think_timer=2000.;
    let mut opened=0;let mut reached=false;
    for _ in 0..500{
        let prev=rows[0].pos;
        let outcome=update_mobs(&mut rows,&w,start,false,1.,0.05);
        assert!((rows[0].pos-prev).length()<0.5);
        for p in outcome.door_toggles{
            if jogo_voxel::building::toggle_door(&mut w,p)==Some(true){opened+=1;}
        }
        for (p,facing) in outcome.door_closes{assert!(jogo_voxel::village_door::apply(&mut w,p,facing));}
        if jogo_voxel::village_nav::at_access(&w,rows[0].pos,work,Purpose::Work){reached=true;break;}
    }
    assert!(reached&&opened==1);
    assert!(!jogo_voxel::block::door_info(w.get_block(door)).unwrap().1,
        "aldeão abriu e deixou porta aberta após cruzar");
    // Porta originalmente aberta pelo jogador não pertence à rotina.
    assert_eq!(jogo_voxel::building::toggle_door(&mut w,door),Some(true));
    rows[0].pos=start;rows[0].state=MobState::Work;rows[0].think_timer=2000.;
    rows[0].villager.as_mut().unwrap().poi_route=None;
    let mut reached=false;
    for _ in 0..500{
        let outcome=update_mobs(&mut rows,&w,start,false,1.,0.05);
        assert!(outcome.door_toggles.is_empty()&&outcome.door_closes.is_empty());
        if jogo_voxel::village_nav::at_access(&w,rows[0].pos,work,Purpose::Work){reached=true;break;}
    }
    assert!(reached&&jogo_voxel::block::door_info(w.get_block(door)).unwrap().1);
    println!("VILLAGER_POI_DOOR_CLOSE_OK own=1 initially_open=1 no_teleport=1");
}
