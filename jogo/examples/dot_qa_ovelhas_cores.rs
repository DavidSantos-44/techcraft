//! Cena descartável de três ovelhas, sem ler mundos do jogador.
use jogo_voxel::{
    block::{gate_block,AIR,DIRT,GRASS,OAK_FENCE},
    chunk::{ChunkPos,WORLD_HEIGHT},
    dye_palette::DyeColor as C,
    farm_save::{restore,FarmRecord},
    generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_SHEARS,ITEM_WHEAT},
    math::{IVec3,Vec3},
    mobs::{nearest_mob_hit,MobKind},
    physics::Player, raycast::raycast,
    save::{load_game,save_game,PlayerSave,SAVE_VERSION_SHEEP_COLORS},
    shell::create_world_entry, survival::{GameMode,SurvivalState}, world::World,
};
use std::{collections::HashMap,path::PathBuf};

pub const NAME:&str="QA ovelhas e cores";
pub const SLUG:&str="qa-ovelhas-e-cores";
pub const SEED:u64=20261212;
pub const WHITE_ID:u64=(1<<63)|101;
pub const RED_ID:u64=WHITE_ID+2;
pub const YELLOW_ID:u64=WHITE_ID+4;
pub fn scene()->(World,PlayerSave,IVec3){
    let cp=ChunkPos::from_world(8,8);
    let mut world=World::new(SEED);
    world.insert_chunk(generate_chunk(SEED,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move |x|(x,z)))
        .map(|(x,z)|world.surface_height(x,z)).max().unwrap()+2;
    assert!(y+5<WORLD_HEIGHT);
    let gate=IVec3::new(7,y+1,10);
    for z in 2..=13 {for x in 2..=13{
        let ground=world.surface_height(x,z);
        for h in ground+1..y{world.set_block_quiet(IVec3::new(x,h,z),DIRT);}
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        for dy in 1..=4{
            let block=if dy!=1{AIR}
                else if (x,z)==(7,10){gate_block(false,2)}
                else if (x,z)==(4,13){gate_block(false,0)}
                else if x==2||x==13||z==2||z==13||x==7{OAK_FENCE}
                else{AIR};
            world.set_block_quiet(IVec3::new(x,y+dy,z),block);
        }
    }}
    world.relight_positions(&[cp]);
    let sheep=FarmRecord{id:WHITE_ID,kind:MobKind::Sheep,pos:Vec3::new(4.5,(y+1)as f32,8.1),
        yaw:0.,health:8.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:C::White,egg_seconds_left:None, extra:None,};
    let red=FarmRecord{id:RED_ID,pos:Vec3::new(9.25,sheep.pos.y,8.1),wool_color:C::Red,..sheep};
    let yellow=FarmRecord{id:YELLOW_ID,pos:Vec3::new(10.75,sheep.pos.y,8.1),wool_color:C::Yellow,..sheep};
    world.set_farm_records(&[sheep,red,yellow]).unwrap();
    let feet=Vec3::new(4.5,sheep.pos.y,10.5);
    let camera=Player::new(feet);
    let v=sheep.pos+Vec3::new(0.,0.8,0.)-camera.eye();
    let yaw=(-v.x).atan2(-v.z);let pitch=v.y.atan2(v.x.hypot(v.z));
    let items=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    for (i,(item,count)) in [(C::Blue.dye(),4),(ITEM_SHEARS,1),(ITEM_WHEAT,8),(C::Red.dye(),4),
        (C::Yellow.dye(),4),(C::White.dye(),4)].into_iter().enumerate(){
        state.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    for (i,color) in C::ALL.into_iter().filter(|c|!matches!(c,C::Blue|C::Red|C::Yellow|C::White)).enumerate(){
        state.inventory.slots[9+i]=Some(ItemStack::new(&items,color.dye(),4));
    }
    (world,PlayerSave::new(feet,yaw,pitch,feet,state),gate)
}

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let target=PathBuf::from(args.next().ok_or("use dot_qa_ovelhas_cores <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas a pasta nova".into());}
    std::fs::create_dir(&target)?;
    let (world,player,gate)=scene();
    let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,SLUG);
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let image=std::fs::read(&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.versao,SAVE_VERSION_SHEEP_COLORS);
    let saved=loaded.player.unwrap();
    assert_eq!(saved.survival.inventory.held().unwrap().item,C::Blue.dye());
    assert_eq!(saved.survival.inventory.count_item(ITEM_WHEAT),8);
    assert_eq!(saved.survival.inventory.count_item(ITEM_SHEARS),1);
    for c in C::ALL{assert_eq!(saved.survival.inventory.count_item(c.dye()),4);}
    let mut mobs=Vec::new();restore(&mut mobs,&loaded.world.farm_records(),0);
    assert_eq!(mobs.iter().map(|m|(m.id,m.wool_color())).collect::<Vec<_>>(),
        vec![(WHITE_ID,C::White),(RED_ID,C::Red),(YELLOW_ID,C::Yellow)]);
    let mut camera=Player::new(saved.pos);camera.yaw=saved.yaw;camera.pitch=saved.pitch;
    let (i,dist)=nearest_mob_hit(&mobs,camera.eye(),camera.look_dir(),4.).ok_or("branca fora da mira")?;
    assert_eq!(mobs[i].id,WHITE_ID);
    assert!(raycast(&loaded.world,camera.eye(),camera.look_dir(),6.).is_none_or(|h|h.distance>=dist));
    assert_eq!(jogo_voxel::block::gate_info(loaded.world.get_block(gate)),Some((false,2)));
    let mut trial=loaded.world;
    // Checar fisicamente a passagem no portão aberto sem salvar a alteração.
    trial.set_block_quiet(gate,gate_block(true,2));
    camera.yaw=-std::f32::consts::FRAC_PI_2;camera.pitch=0.;
    for _ in 0..40{
        if camera.pos.x>=8.5{break;}
        camera.update(&trial,Vec3::new(1.,0.,0.),false,false,0.05);
    }
    assert!(camera.pos.x>=8.5,"portão aberto não tem passagem: {:?}",camera.pos);
    assert_eq!(std::fs::read(&entry.save_path)?,image);
    println!("GENERAL_SHEEP_PREPARE_OK adults=3 colors=3 dyes=16 gate_pass=1 reopened=1 source_unchanged=1");
    Ok(())
}
