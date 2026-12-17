use jogo_voxel::{
    block::{AIR, STONE}, chunk::ChunkPos, generation::generate_chunk,
    horse::{HorseFleet, HorseRecord, RidingEvent, RidingInput},
    item::{ItemRegistry, ItemStack, ITEM_SADDLE}, math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_cavalo <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas uma pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 7;
    let chunk = ChunkPos::new(0, 0);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for x in 1..15 {
        for z in 1..15 {
            world.set_block_quiet(IVec3::new(x,140,z),STONE);
            for y in 141..147 { world.set_block_quiet(IVec3::new(x,y,z),AIR); }
        }
    }
    world.set_block_quiet(IVec3::new(8,141,4),STONE);
    for x in 5..=12 { for y in 141..145 { world.set_block_quiet(IVec3::new(x,y,2),STONE); } }
    world.relight_positions(&[chunk]);
    let mut fleet = HorseFleet::new(seed);
    let id = 1;
    let origin = Vec3::new(8.5,141.0,8.5);
    assert!(fleet.restore(&[HorseRecord { id,pos:origin,yaw:0.0,temper:0,tamed:false,saddled:false,health:21., armor: None }]));
    assert!(world.set_horse_records(fleet.records()));
    let registry = ItemRegistry::new();
    let mut player = SurvivalState::new();
    player.inventory.slots[1] = Some(ItemStack::new(&registry,ITEM_SADDLE,1));
    let pos = Vec3::new(8.5,141.0,10.5);
    let player = PlayerSave::new(pos,0.0,-0.25,pos,player);
    let entry = create_world_entry(&out.join("mundos"),"QA cavalo e sela",seed,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let mut back = load_game(&entry.save_path)?.world;
    assert!(fleet.restore(&back.take_horse_records()));
    assert!(!fleet.equip_saddle(id));
    let mut tame = false;
    let mut bucks = 0;
    for _ in 0..22 {
        assert!(fleet.board(&back,id,pos));
        for _ in 0..55 {
            match fleet.tick(&back,RidingInput {forward:1.0,..Default::default()},0.05) {
                RidingEvent::Tamed => { tame=true; break; }
                RidingEvent::Bucked(_) => { bucks+=1; break; }
                RidingEvent::None => {}
            }
        }
        if tame { break; }
    }
    assert!(tame && bucks>0);
    assert_eq!(fleet.records()[0].pos,origin);
    assert!(fleet.equip_saddle(id));
    for _ in 0..14 { fleet.tick(&back,RidingInput {forward:1.0,..Default::default()},0.05); }
    assert!(fleet.records()[0].pos.z < 7.4);
    for _ in 0..12 { fleet.tick(&back,RidingInput {jump:true,..Default::default()},0.05); }
    let mut y_max = 141.0_f32;
    for _ in 0..36 {
        fleet.tick(&back,RidingInput::default(),0.05);
        y_max=y_max.max(fleet.records()[0].pos.y);
    }
    assert!(y_max>142.0);
    assert!(fleet.disembark(&back).is_some());
    let record=fleet.records()[0];
    assert!(back.set_horse_records(fleet.records()));
    let checkpoint=out.join("cavalo-qa.sav");
    save_game(&back,&player,&HashMap::new(),&checkpoint)?;
    assert_eq!(load_game(&checkpoint)?.world.horse_records(), &[record]);
    println!("QA cavalo: {bucks} rejeições antes de domar; sem sela não andou; salto {:.2} blocos; posição e sela preservadas.",y_max-141.0);
    Ok(())
}
