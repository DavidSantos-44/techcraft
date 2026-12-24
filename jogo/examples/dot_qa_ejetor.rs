use jogo_voxel::{block::{AIR,STONE,CHEST,BUTTON_OFF,LEVER_OFF},chunk::ChunkPos,generation::generate_chunk,
    math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_DROPPER,ITEM_DISPENSER,ITEM_DIAMOND,ITEM_WATER_BUCKET,ITEM_REDSTONE,ITEM_STONE,ITEM_WOODEN_PICKAXE},
    dispenser::{self as d,Kind,State},save::{save_game,load_game,PlayerSave,SAVE_VERSION_DISPENSER},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World};
use std::{collections::HashMap,path::PathBuf};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_ejetor <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let seed=70101;
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 140..=147{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    let horizontal=IVec3::new(4,141,5);
    w.set_block_quiet(horizontal,d::block(State{kind:Kind::Dropper,facing:0,triggered:false}));
    w.set_block_quiet(horizontal+IVec3::new(1,0,0),BUTTON_OFF);
    w.set_block_quiet(horizontal+IVec3::new(0,0,-1),CHEST);
    // O eixo vertical aponta para o baú sobre o ejetor.
    let vertical=IVec3::new(8,141,5);
    w.set_block_quiet(vertical,d::block(State{kind:Kind::Dropper,facing:4,triggered:false}));
    w.set_block_quiet(vertical+IVec3::new(1,0,0),BUTTON_OFF);
    w.set_block_quiet(vertical+IVec3::new(0,1,0),CHEST);
    // Bacia rasa, dispensador voltado para dentro.
    let basin=IVec3::new(11,141,9);
    w.set_block_quiet(basin,d::block(State{kind:Kind::Dispenser,facing:0,triggered:false}));
    w.set_block_quiet(basin+IVec3::new(1,0,0),LEVER_OFF);
    for q in [IVec3::new(10,141,8),IVec3::new(12,141,8),IVec3::new(11,141,7)]{
        w.set_block_quiet(q,STONE);
    }
    // A mesma cena Geral: extensão caminhável para as seis rotas de
    // automação comprovadas, sem outro mundo/launcher ou inventário inicial novo.
    use jogo_voxel::{block::{WATER,FARMLAND,WHEAT_2,OAK_FENCE},dye_palette::DyeColor,
        farm_save::FarmRecord,mobs::{MobKind,mob_def},item::{ITEM_BONE_MEAL,ITEM_GLASS_BOTTLE,ITEM_SHEARS,ITEM_PAPER,ITEM_IRON_HELMET,ITEM_ELYTRA}};
    for x in 2..=26{for z in 14..=21{for y in 140..=145{
        let id=if y==140{STONE}else if y==141&&(x==2||x==26||z==21||(z==14&&x>13)){OAK_FENCE}else{AIR};
        w.set_block_quiet(IVec3::new(x,y,z),id);
    }}}
    let station=|index:i32|IVec3::new(4+index*4,141,18);
    let registry=ItemRegistry::new();
    let supplies=[(ITEM_BONE_MEAL,4),(ITEM_GLASS_BOTTLE,1),(ITEM_SHEARS,1),(ITEM_PAPER,3),(ITEM_IRON_HELMET,1),(ITEM_ELYTRA,1)];
    for (i,(item,count)) in supplies.into_iter().enumerate(){
        let m=station(i as i32);
        w.set_block_quiet(m,d::block(State{kind:Kind::Dispenser,facing:0,triggered:false}));
        w.set_block_quiet(m+IVec3::new(1,0,0),LEVER_OFF);
        assert!(d::prepare_inventory_slot_qa(&mut w,m,0,ItemStack::new(&registry,item,count),&registry));
    }
    let wheat=station(0)+IVec3::new(0,0,-1);
    w.set_block_quiet(wheat+IVec3::new(0,-1,0),FARMLAND);
    w.set_block_quiet(wheat,WHEAT_2);
    let source=station(1)+IVec3::new(0,0,-1);
    w.set_block_quiet(source,WATER);
    for offset in [IVec3::new(-1,0,0),IVec3::new(1,0,0),IVec3::new(0,0,-1)]{w.set_block_quiet(source+offset,STONE);}
    let sheep=station(2)+IVec3::new(0,0,-1);
    for dz in [-1,0]{for dx in [-1,0,1]{
        if dz==-1||dx!=0{w.set_block_quiet(sheep+IVec3::new(dx,0,dz),OAK_FENCE);}
    }}
    let animal=Vec3::new(sheep.x as f32+0.5,sheep.y as f32,sheep.z as f32+0.5);
    w.set_farm_records(&[FarmRecord{id:0x8000000000000901,kind:MobKind::Sheep,pos:animal,
        yaw:0.,health:mob_def(MobKind::Sheep).max_health,juvenile_ticks:0,cooldown_ticks:0,sheared:false,
        wool_color:DyeColor::Blue,egg_seconds_left:None, extra:None,}]).map_err(|e|format!("ovelha: {e:?}"))?;
    w.relight_positions(&[cp,ChunkPos::new(1,0),ChunkPos::new(0,1),ChunkPos::new(1,1)]);
    let p=Vec3::new(7.5,141.,10.5);
    let items=ItemRegistry::new();let mut s=SurvivalState::new();
    for (i,(item,count)) in [(ITEM_DIAMOND,8),(ITEM_WATER_BUCKET,1),(ITEM_DROPPER,2),(ITEM_DISPENSER,2),
        (ITEM_REDSTONE,8),(ITEM_STONE,16),(ITEM_WOODEN_PICKAXE,1)].into_iter().enumerate(){
        s.inventory.slots[i]=Some(ItemStack::new(&items,item,count));
    }
    let entry=create_world_entry(&out.join("mundos"),"QA ejetor e dispensador",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(p,0.,0.,p,s),&HashMap::new(),&entry.save_path)?;
    let restored=load_game(&entry.save_path)?;
    prepared_save_identity::assert_legacy_or_persisted_seagrass(&std::fs::read(&entry.save_path)?,SAVE_VERSION_DISPENSER,&w,restored.versao);
    assert_eq!(d::state(restored.world.get_block(horizontal)).unwrap().facing,0);
    assert_eq!(d::state(restored.world.get_block(vertical)).unwrap().facing,4);
    assert_eq!(d::state(restored.world.get_block(basin)).unwrap().kind,Kind::Dispenser);
    for (i,(item,count)) in supplies.into_iter().enumerate(){
        let m=station(i as i32);
        assert_eq!(d::inventory_slot_qa(&restored.world,m,0),Some(ItemStack::new(&registry,item,count)));
    }
    assert_eq!(restored.world.get_block(wheat),WHEAT_2);
    assert_eq!(restored.world.get_block(source),WATER);
    assert_eq!(restored.world.farm_records().len(),1);
    println!("GENERAL19_MACHINE_PREPARE_OK stations=6 wheat=1 water=1 sheep=1 paper=1 helmet=1 elytra=1 reopened=1");
    println!("DROPPER_PREPARE_OK horizontal=1 vertical=1 bucket=1 reopened=1");
    Ok(())
}
