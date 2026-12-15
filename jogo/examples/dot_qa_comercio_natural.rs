use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    chunk::ChunkPos,
    item::{ItemRegistry,ItemStack,ITEM_WHEAT},
    math::Vec3,mobs::nearest_mob_hit,physics::Player,raycast::raycast_selection,
    save::{load_game,save_game_extras,PlayerSave,SaveExtras,VillageSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},
    village::{activate_villages,nearest_village,Profession,VillageState},world::World,
};

fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_comercio_natural <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261212;
    let (center,_)=nearest_village(seed,8,8).expect("vila natural");
    let chunk=ChunkPos::from_world(center.x,center.z);
    let mut world=World::new(seed);
    world.generate_area(chunk,3);
    let items=ItemRegistry::new();
    let mut village=VillageState::default();
    let mut mobs=Vec::new();
    let mut chests=HashMap::new();
    let spawn=Vec3::new(52.5,149.0,91.5);
    let activation=activate_villages(seed,&world,&mut village,&mut mobs,&mut chests,spawn,&items);
    assert!(activation.villagers_spawned>=4);
    let (i,merchant)=mobs.iter().enumerate()
        .find(|(_,m)|m.villager.is_some_and(|v|v.profession==Some(Profession::Farmer)))
        .expect("fazendeiro natural");
    let id=merchant.id;
    let mut player=Player::new(spawn);
    let aim=(merchant.pos+Vec3::new(0.,1.3,0.)-player.eye()).normalized();
    player.yaw=(-aim.x).atan2(-aim.z);
    player.pitch=aim.y.asin();
    let visible=|w:&World,m:&[jogo_voxel::mobs::Mob],p:&Player| {
        let (found,dist)=nearest_mob_hit(m,p.eye(),p.look_dir(),4.).expect("aldeão na mira");
        assert!(raycast_selection(w,p.eye(),p.look_dir(),6.).is_none_or(|hit|hit.distance>=dist));
        found
    };
    assert_eq!(visible(&world,&mobs,&player),i);
    let mut survival=SurvivalState::new();
    survival.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_WHEAT,64));
    let player_save=PlayerSave::new(spawn,player.yaw,player.pitch,spawn,survival);
    let entry=create_world_entry(&out.join("mundos"),"QA comércio em vila natural",seed,GameMode::Survival.name())?;
    save_game_extras(&world,&player_save,&SaveExtras {
        furnaces:&HashMap::new(),chests:&chests,button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,
        village:Some(VillageSave{state:&village,mobs:&mobs}), endgame:None,
        structures:None,brewing:None,wither:None,beacons:None,
    },&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?;
    let saved=back.player.take().unwrap();
    let mut reopened=Player::new(saved.pos);
    reopened.yaw=saved.yaw;
    reopened.pitch=saved.pitch;
    back.world.generate_area(chunk,3);
    let m=back.village_mobs[visible(&back.world,&back.village_mobs,&reopened)];
    assert_eq!(m.id,id);
    assert_eq!(m.villager.unwrap().xp,0);
    assert_eq!(saved.survival.inventory.count_item(ITEM_WHEAT),64);
    assert_eq!(saved.survival.mode,GameMode::Survival);
    println!("Sobrevivência: vila natural {center:?}, reabriu em {spawn:?} mirando fazendeiro {id} com 64 trigos.");
    Ok(())
}
