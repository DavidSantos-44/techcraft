use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{AIR,COMPOSTER,GLOWSTONE,STONE},chunk::ChunkPos,
    generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_COMPOSTER,ITEM_EMERALD,ITEM_WHEAT},
    math::{IVec3,Vec3},mobs::{nearest_mob_hit,update_mobs,Mob,MobKind},physics::Player,raycast::raycast,
    save::{load_game,save_game_extras,PlayerSave,SaveExtras,VillageSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},village::{execute_trade,Profession,TradeError,VillageState,VillagerData,RESTOCK_SECS},world::World,
};

fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_aldeao_reposicao <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,chunk));
    let floor=(5..=12).flat_map(|x|(5..=12).map(move|z|(x,z)))
        .map(|(x,z)|w.surface_height(x,z)).max().unwrap()+3;
    let y=floor+1;
    let station=IVec3::new(9,y,8);
    for x in 5..=12 {for z in 5..=12 {for yy in floor..=floor+5 {
        let cage=(7..=9).contains(&x)&&(7..=9).contains(&z)&&(x==7||x==9||z==7||z==9);
        let window=((x,z)==(8,9)&&yy==y+1)
            || ((x,z)==(station.x,station.z)&&yy==station.y);
        let id=if yy==floor {
            if (x,z)==(station.x,station.z) {GLOWSTONE}else{STONE}
        } else if yy<=y+3&&cage&&!window {STONE}else{AIR};
        w.set_block_quiet(IVec3::new(x,yy,z),id);
    }}}
    let r=ItemRegistry::new();
    let spawn=Vec3::new(8.5,y as f32,10.5);
    let pen=Vec3::new(8.5,y as f32,8.5);
    let mut mob=Mob::new(MobKind::Villager,pen,747);
    let home=pen.block_pos();
    mob.home_center=Some(home);
    let mut data=VillagerData::new(Some(Profession::Farmer),home,home,station,home);
    let mut s=SurvivalState::new();
    for slot in &mut s.inventory.slots[0..6] {
        *slot=Some(ItemStack::new(&r,ITEM_WHEAT,64));
    }
    w.set_block(station,COMPOSTER);
    for _ in 0..16 {
        execute_trade(&mut data,0,&mut s.inventory,&r).map_err(|e| e.message())?;
    }
    assert_eq!(s.inventory.count_plain_item(ITEM_WHEAT),29);
    assert_eq!(s.inventory.count_plain_item(ITEM_EMERALD),16);
    s.inventory.slots[4]=Some(ItemStack::new(&r,ITEM_COMPOSTER,1));
    assert_eq!(s.inventory.count_plain_item(ITEM_WHEAT),29);
    assert_eq!(s.inventory.count_plain_item(ITEM_EMERALD),16);
    w.set_block(station,AIR);
    w.relight_positions(&[chunk]);
    mob.villager=Some(data);
    let mut mobs=vec![mob];
    for _ in 0..((RESTOCK_SECS-6.)*20.) as usize {
        update_mobs(&mut mobs,&w,spawn,true,0.75,0.05);
    }
    assert_eq!(mobs[0].villager.unwrap().uses[0],16);
    let timer=mobs[0].villager.unwrap().restock_timer;
    assert!((5.5..6.5).contains(&timer),"tempo observado {timer}");
    let p=PlayerSave::new(spawn,0.,0.045,spawn,s);
    let v=VillageState::default();
    let entry=create_world_entry(&out.join("mundos"),"QA reposição do fazendeiro",seed,GameMode::Survival.name())?;
    save_game_extras(&w,&p,&SaveExtras{
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,
        village:Some(VillageSave{state:&v,mobs:&mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    },&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?;
    let mut p=back.player.take().unwrap();
    let mut eye=Player::new(p.pos);
    eye.pitch=p.pitch;
    let (_,distance)=nearest_mob_hit(&back.village_mobs,eye.eye(),eye.look_dir(),4.5).ok_or("aldeão não está na mira inicial")?;
    assert!(raycast(&back.world,eye.eye(),eye.look_dir(),6.).is_none_or(|b| b.distance>=distance));
    assert_eq!(back.village_mobs[0].villager.unwrap().uses[0],16);
    for _ in 0..160 { update_mobs(&mut back.village_mobs,&back.world,spawn,true,0.75,0.05); }
    let mut actual=back.village_mobs[0].villager.unwrap();
    assert_eq!(execute_trade(&mut actual,0,&mut p.survival.inventory,&r),Err(TradeError::SoldOut));
    assert_eq!(actual.restock_timer,0.);
    back.world.set_block(station,COMPOSTER);
    update_mobs(&mut back.village_mobs,&back.world,spawn,true,0.75,0.05);
    let mut actual=back.village_mobs[0].villager.unwrap();
    assert_eq!((actual.uses[0],actual.level,actual.xp,actual.workstation),(0,3,32,station));
    let receipt=execute_trade(&mut actual,0,&mut p.survival.inventory,&r).unwrap();
    assert_eq!((receipt.cost_count,receipt.result_count),(20,1));
    assert_eq!((p.survival.inventory.count_plain_item(ITEM_WHEAT),p.survival.inventory.count_plain_item(ITEM_EMERALD)),(9,17));
    println!("Save em mira, faltam {timer:.2}s. Após 8s sem estação: 16/16 usos, nível 3 e XP32. Restaurou no mesmo endereço {station:?}: 0/16, e uma troca real: trigo 29→9, esmeraldas 16→17, nível 3, XP34.");
    Ok(())
}
