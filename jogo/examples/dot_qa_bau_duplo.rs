//! Um mundo descartável para testar as duas metades e o baú simples.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{AIR,STONE},chunk::ChunkPos,generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_CHEST,ITEM_PLANKS,ITEM_STONE},math::{IVec3,Vec3},
    save::{load_game,save_game_extras,PlayerSave,SaveExtras},shell::{create_world_entry,list_worlds},
    storage::{place_chest,world_chest_view,ChestFacing,ChestJoinMode,ChestState},
    survival::{GameMode,SurvivalState},world::World};

fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_bau_duplo <pasta-nova>")?);
    if args.next().is_some(){return Err("informe só uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    for x in 4..13 {for z in 4..13 {
        w.set_block_quiet(IVec3::new(x,151,z),STONE);
        for y in 152..=158 {w.set_block_quiet(IVec3::new(x,y,z),AIR);}
    }}
    let a=IVec3::new(7,152,7); let b=IVec3::new(8,152,7); let c=IVec3::new(9,152,7);
    for p in [a,b,c] {place_chest(&mut w,p,ChestFacing::South,ChestJoinMode::Auto).unwrap();}
    w.relight_chunk(cp);
    let r=ItemRegistry::new();
    let mut chests=HashMap::new();
    let mut timber=ChestState::new();timber.slots[0]=Some(ItemStack::new(&r,ITEM_PLANKS,8));
    let mut rocks=ChestState::new();rocks.slots[0]=Some(ItemStack::new(&r,ITEM_STONE,19));
    chests.insert(a,timber); chests.insert(b,rocks);
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_CHEST,1));
    state.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_STONE,17));
    assert_eq!(state.mode,GameMode::Survival);
    let eye=Vec3::new(8.,152.,10.3);
    let player=PlayerSave::new(eye,0.,-0.34,eye,state);
    let empty=HashMap::new(); let buttons=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
    let extras=SaveExtras{furnaces:&empty,chests:&chests,button_timers:&buttons,
        enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:None,
        structures:None,brewing:None,wither:None,beacons:None};
    let worlds=out.join("mundos");
    let entry=create_world_entry(&worlds,"QA Baú duplo",seed,GameMode::Survival.name())?;
    save_game_extras(&w,&player,&extras,&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.chests,chests);
    assert_eq!(back.player.as_ref(),Some(&player));
    let va=world_chest_view(&back.world,a).unwrap();
    assert_eq!(va,world_chest_view(&back.world,b).unwrap());
    assert_eq!(va.len(),54);
    assert_eq!(world_chest_view(&back.world,c).unwrap().len(),27);
    let mut viewport=jogo_voxel::physics::Player::new(eye);
    viewport.pitch=player.pitch;
    let hit=jogo_voxel::raycast::raycast(&back.world,viewport.eye(),viewport.look_dir(),6.).unwrap();
    assert!(hit.block==a || hit.block==b, "câmera sem baú na mira: {:?}", hit.block);
    assert_eq!(list_worlds(&worlds).into_iter().map(|x|x.name).collect::<Vec<_>>(),vec!["QA Baú duplo"]);
    println!("QA Baú duplo: 54 slots na dupla, 27 no vizinho, dois inventários separados reabertos em Sobrevivência; câmera na dupla.");
    Ok(())
}
