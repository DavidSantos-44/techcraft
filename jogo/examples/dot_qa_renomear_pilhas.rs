use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{AIR,ANVIL,CHEST,STONE},chunk::ChunkPos,enchant::AnvilState,generation::generate_chunk,
    item::{ItemName,ItemRegistry,ItemStack,ITEM_PAPER},math::{IVec3,Vec3},physics::Player,
    raycast::raycast,save::{load_game,save_game_extras,PlayerSave,SaveExtras},
    shell::create_world_entry,storage::ChestState,survival::{GameMode,SurvivalState},world::World,
};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_renomear_pilhas <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,chunk));
    let floor=(5..=11).flat_map(|x|(5..=11).map(move |z|(x,z)))
        .map(|(x,z)|w.surface_height(x,z)).max().unwrap()+3;
    for x in 5..=11 {for z in 5..=11 {for y in floor..=floor+4 {
        w.set_block_quiet(IVec3::new(x,y,z),if y==floor {STONE}else{AIR});
    }}}
    let anvil=IVec3::new(8,floor+1,7);
    let chest=IVec3::new(9,floor+1,8);
    w.set_block(anvil,ANVIL);
    w.set_block(chest,CHEST);
    w.relight_positions(&[chunk]);
    let r=ItemRegistry::new();
    let make=|count| ItemStack::new(&r,ITEM_PAPER,count);
    let mut stock=ChestState::new();
    stock.slots[0]=Some(make(5));
    let chests=HashMap::from([(chest,stock)]);
    let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(make(3));
    s.inventory.slots[1]=Some(make(5));
    s.experience.add(7);
    s.use_counter=1; // neste cenário uma tentativa não lasca a bigorna
    let start=Vec3::new(8.5,(floor+1) as f32,9.6);
    let pitch=-0.48;
    let furnaces=HashMap::new();
    let buttons=HashMap::new();
    let enchanting=HashMap::new();
    let anvils=HashMap::new();
    let extra=|chests| SaveExtras {
        furnaces:&furnaces,chests,button_timers:&buttons,
        enchanting:&enchanting,anvils:&anvils,tech:None,village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    };
    let entry=create_world_entry(&out.join("mundos"),"QA renomear e guardar papel",seed,GameMode::Survival.name())?;
    save_game_extras(&w,&PlayerSave::new(start,0.,pitch,start,s),&extra(&chests),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?;
    let mut p=back.player.take().unwrap();
    let mut body=Player::new(p.pos);
    body.pitch=p.pitch;
    assert_eq!(raycast(&back.world,body.eye(),body.look_dir(),6.).unwrap().block,anvil);
    let mut a=AnvilState {
        left:p.survival.inventory.click_slot(0,None,false,&r),
        rename:"MAPA".into(),..AnvilState::new()
    };
    let named=a.apply(&mut p.survival.experience,false,&r).unwrap();
    assert_eq!(named,ItemStack {name:ItemName::new("MAPA"),..make(3)});
    assert_eq!(p.survival.experience.level,0);
    let plain=p.survival.inventory.click_slot(1,Some(named),false,&r);
    assert_eq!(p.survival.inventory.slots[1],Some(named));
    assert_eq!(plain,Some(make(5)));
    assert!(p.survival.inventory.click_slot(0,plain,false,&r).is_none());
    let take_name=p.survival.inventory.click_slot(1,None,false,&r);
    let cursor=back.chests.get_mut(&chest).unwrap().click_slot(0,take_name,true,&r);
    assert_eq!(cursor,Some(make(5)));
    assert_eq!(back.chests[&chest].slots[0],Some(named));
    assert!(p.survival.inventory.click_slot(0,cursor,false,&r).is_none());
    let probe=out.join("verificacao-interna.dvxl");
    save_game_extras(&back.world,&p,&extra(&back.chests),&probe)?;
    let saved=load_game(&probe)?;
    assert_eq!(saved.chests[&chest].slots[0],Some(named));
    assert_eq!(saved.player.unwrap().survival.inventory.slots[0],Some(make(10)));
    std::fs::remove_file(probe)?;
    println!("Reabriu de frente para a bigorna. Papel 3 sem nome -> 3 MAPA a custo de 1 nível; troca com pilha de 5 preservou quantidades/nome em inventário e baú; pós-save: baú 3 MAPA, inventário 10 comuns.");
    Ok(())
}
