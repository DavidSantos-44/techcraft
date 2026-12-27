//! Authored disposable manual QA: only new juvenile growth and brown stew.
//! Never selects/loads user worlds.
use jogo_voxel::{block::{AIR,GRASS,OAK_FENCE},chunk::{ChunkPos,WORLD_HEIGHT},dye_palette::DyeColor,
    farm_save::FarmRecord,generation::generate_chunk,item::{ItemId,ItemRegistry,ItemStack,ITEM_WHEAT,ITEM_CARROT,ITEM_SEEDS,ITEM_BOWL,ITEM_POTATO,ITEM_BEETROOT,ITEM_MELON_SEEDS,ITEM_PUMPKIN_SEEDS},
    math::{IVec3,Vec3},mobs::MobKind,physics::Player,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
pub const NAME:&str="Curral - crescimento dos filhotes";
pub const SEED:u64=80125027;
pub const SHEEP:u64=(1u64<<63)|801;
pub const PIG:u64=SHEEP+2;
pub const CHICKEN:u64=SHEEP+4;
pub const COW:u64=SHEEP+6;
pub const RED:u64=SHEEP+8;
pub const BROWN:u64=SHEEP+10;
pub const ROOT_MARKER:&str="g80-livestock-fixture.cfg";
pub const ROOT_VALUE:&[u8]=b"TECHCRAFT G80 LIVESTOCK DISPOSABLE 1\n";
pub fn build_scene()->(World,PlayerSave){
    let cp=ChunkPos::from_world(8,8);let mut world=World::new(SEED);world.insert_chunk(generate_chunk(SEED,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move |x|(x,z))).map(|(x,z)|world.surface_height(x,z)).max().unwrap()+2;
    assert!(y+4<WORLD_HEIGHT);
    for z in 2..=13{for x in 2..=13{
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        for dy in 1..=4{world.set_block_quiet(IVec3::new(x,y+dy,z),if dy==1&&(x==2||x==13||z==2||z==13){OAK_FENCE}else{AIR});}
    }}
    world.relight_positions(&[cp]);
    let rows=[(SHEEP,MobKind::Sheep,4.5,5.5,1200),(PIG,MobKind::Pig,8.5,5.5,1200),(CHICKEN,MobKind::Chicken,11.5,5.5,1200),(COW,MobKind::Cow,4.5,10.5,1200),(RED,MobKind::MooshroomRed,8.5,10.5,1200),(BROWN,MobKind::MooshroomBrown,11.5,10.5,0)].map(|(id,kind,x,z,t)|FarmRecord{id,kind,pos:Vec3::new(x,(y+1)as f32,z),yaw:0.,health:if kind==MobKind::Chicken{4.}else{8.},
    juvenile_ticks:t,cooldown_ticks:0,sheared:false,wool_color:DyeColor::White,egg_seconds_left:None,extra:None});
    world.set_farm_records(&rows).unwrap();
    let feet=Vec3::new(4.5,(y+1)as f32,8.);
    let camera=Player::new(feet);let d=rows[0].pos+Vec3::new(0.,0.35,0.)-camera.eye();
    let items=ItemRegistry::new();let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    let stocks:[(ItemId,u16);9]=[(ITEM_WHEAT,64),(ITEM_CARROT,32),(ITEM_SEEDS,32),(jogo_voxel::vela_corda::flower_item(6),4),(ITEM_BOWL,4),(ITEM_POTATO,16),(ITEM_BEETROOT,16),(ITEM_MELON_SEEDS,16),(ITEM_PUMPKIN_SEEDS,16)];
    for (i,(item,count)) in stocks.into_iter().enumerate(){state.inventory.slots[i]=Some(ItemStack::new(&items,item,count));}
    (world,PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,state))
}
#[allow(dead_code)]
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let target=PathBuf::from(args.next().ok_or("pasta nova descartável obrigatória")?);
    if args.next().is_some()||!target.is_absolute(){return Err("informe uma pasta absoluta nova".into());}
    std::fs::create_dir(&target)?;std::fs::write(target.join(ROOT_MARKER),ROOT_VALUE)?;
    let (world,player)=build_scene();let entry=create_world_entry(&target.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;let rows=loaded.world.farm_records();
    assert_eq!(rows.len(),6);assert_eq!(rows.iter().filter(|r|r.juvenile_ticks==1200).count(),5);
    let guide="CURRAL - NOVO TESTE\nOs cinco filhotes começam com cerca de 1 minuto até crescer. Ao entrar, alimente um várias vezes e observe que cresce mais cedo.\nTrigo: ovelha, vaca e coguvaca vermelha. Cenoura: porco. Sementes: galinha. Os outros alimentos válidos estão na barra. No criativo não gasta.\nNa coguvaca marrom adulta, use a flor branca do slot 4, depois a tigela do slot 5. O primeiro ensopado recebe regeneração; outra tigela dá ensopado normal. Salve/reabra antes de colher o ensopado para testar a persistência.\nNão precisa retestar procriação, lã, leite ou ovos de galinha já aprovados.\n";
    std::fs::write(target.join("CURRAL-NOVO-TESTE.txt"),guide)?;
    println!("G80_LIVESTOCK_STAGE_OK authored=1 juveniles=5 adult_brown=1 normal_entry=1");Ok(())
}
