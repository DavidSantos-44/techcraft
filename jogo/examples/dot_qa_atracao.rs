//! Cena original para comparar trigo e cenoura sem saves pessoais.
use jogo_voxel::{
    block::{AIR,GRASS,OAK_FENCE},
    chunk::ChunkPos,
    farm_save::{restore,FarmRecord},
    generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_CARROT,ITEM_WHEAT},
    math::{IVec3,Vec3},
    mobs::{update_mobs_weather_with_food,MobKind,MobState},
    save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,
    survival::{GameMode,SurvivalState},
    world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut a=std::env::args_os().skip(1);
    let out=PathBuf::from(a.next().ok_or("use dot_qa_atracao <pasta-nova>")?);
    if a.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261212;
    let cp=ChunkPos::from_world(8,8);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move|x|(x,z))).map(|(x,z)|w.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 2..=13 {for x in 2..=13 {
        let edge=x==2||x==13||z==2||z==13;
        w.set_block_quiet(IVec3::new(x,y,z),GRASS);
        w.set_block_quiet(IVec3::new(x,y+1,z),if edge{OAK_FENCE}else{AIR});
        w.set_block_quiet(IVec3::new(x,y+2,z),AIR);
        w.set_block_quiet(IVec3::new(x,y+3,z),AIR);
    }}
    w.relight_positions(&[cp]);
    let sheep=FarmRecord{id:(1<<63)|3,kind:MobKind::Sheep,pos:Vec3::new(6.35,(y+1) as f32,5.0),yaw:0.,health:8.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:jogo_voxel::dye_palette::DyeColor::White,egg_seconds_left:None, extra:None,};
    let pig=FarmRecord{id:sheep.id+2,kind:MobKind::Pig,pos:Vec3::new(9.4,sheep.pos.y,5.5),health:10.,..sheep};
    w.set_farm_records(&[sheep,pig]).map_err(|e|format!("{e:?}"))?;
    let pos=Vec3::new(8.,sheep.pos.y,10.3);
    let reg=ItemRegistry::new();
    let mut player=SurvivalState::new();
    player.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_WHEAT,8));
    player.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_CARROT,8));
    let entry=create_world_entry(&out.join("mundos"),"QA animais e alimento",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,-0.12,pos,player),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    let p=back.player.ok_or("jogador ausente")?;
    assert_eq!(p.survival.inventory.slots[0].unwrap().count,8);
    assert_eq!(p.survival.inventory.slots[1].unwrap().count,8);
    assert_eq!(back.world.farm_records(),vec![sheep,pig]);
    for (index,food) in [(0,ITEM_WHEAT),(1,ITEM_CARROT)] {
        let mut mobs=vec![];
        restore(&mut mobs,&back.world.farm_records(),0);
        let before=(mobs[index].pos-pos).length();
        let mut tracked=false;
        for _ in 0..80 {
            update_mobs_weather_with_food(&mut mobs,&back.world,pos,true,0.5,0.05,false,Some(food));
            tracked|=mobs[index].state==MobState::FollowFood;
            assert_ne!(mobs[1-index].state,MobState::FollowFood);
        }
        let after=(mobs[index].pos-pos).length();
        assert!(tracked && after+1.0<before);
        update_mobs_weather_with_food(&mut mobs,&back.world,pos,true,0.5,0.05,false,None);
        assert_ne!(mobs[index].state,MobState::FollowFood);
        println!("QA animais e alimento: {:?} aproximou de {before:.2} para {after:.2} blocos e parou de seguir ao guardar.",mobs[index].kind);
    }
    println!("QA animais e alimento: 8 trigos e 8 cenouras prontos, seguindo sem consumir.");
    Ok(())
}
