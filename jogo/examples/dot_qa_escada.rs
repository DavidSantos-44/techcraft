use jogo_voxel::{
    block::{AIR, CRAFTING_TABLE, STONE},
    building::{ladder_supported, place_ladder, prune_ladders_at_support},
    chunk::ChunkPos, generation::generate_chunk, item::{ItemRegistry, ItemStack, ITEM_LADDER, ITEM_STICK},
    math::{IVec3,Vec3}, physics::Player, save::{load_game,save_game,PlayerSave},
    shell::create_world_entry, survival::{GameMode,SurvivalState}, world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main() -> Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_escada <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas uma pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut world=World::new(seed);
    world.insert_chunk(generate_chunk(seed,chunk));
    for x in 4..14 {
        for z in 5..14 {
            world.set_block_quiet(IVec3::new(x,140,z),STONE);
            for y in 141..=153 { world.set_block_quiet(IVec3::new(x,y,z),AIR); }
        }
    }
    for y in 141..=148 {
        for z in 7..=9 { world.set_block_quiet(IVec3::new(7,y,z),STONE); }
        assert!(place_ladder(&mut world,IVec3::new(7,y,8),IVec3::new(1,0,0)).is_some());
    }
    let support=IVec3::new(9,141,11);
    world.set_block_quiet(support,STONE);
    world.set_block_quiet(IVec3::new(10,141,10),CRAFTING_TABLE);
    world.relight_positions(&[chunk]);
    let registry=ItemRegistry::new();
    let mut player=SurvivalState::new();
    player.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM_LADDER,5));
    player.inventory.slots[1]=Some(ItemStack::new(&registry,ITEM_STICK,7));
    let start=Vec3::new(10.5,141.0,8.5);
    let save=PlayerSave::new(start,std::f32::consts::FRAC_PI_2,-0.12,start,player);
    let entry=create_world_entry(&out.join("mundos"),"QA escada de mão",seed,GameMode::Survival.name())?;
    save_game(&world,&save,&HashMap::new(),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?.world;
    let mut p=Player::new(Vec3::new(8.31,141.0,8.5));
    for _ in 0..60 { p.update(&back,Vec3::new(-1.0,0.0,0.0),false,false,0.02); }
    let climbed=p.pos.y-141.0;
    assert!(p.on_ladder && climbed>4.5);
    let y=p.pos.y;
    for _ in 0..30 {p.update(&back,Vec3::ZERO,false,true,0.02);}
    assert_eq!(p.pos.y,y);
    for _ in 0..30 {p.update(&back,Vec3::ZERO,false,false,0.02);}
    let descending=p.vel.y;
    assert_eq!(descending,-3.0);
    let placed=place_ladder(&mut back,support,IVec3::new(1,0,0)).ok_or("sem apoio")?;
    assert!(ladder_supported(&back,placed));
    back.set_block_quiet(support,AIR);
    assert_eq!(prune_ladders_at_support(&mut back,support),vec![placed]);
    assert!(prune_ladders_at_support(&mut back,support).is_empty());
    println!("QA escada: subiu {climbed:.2} blocos, Control ficou a 0,00 de movimento, desceu a {descending:.2} blocos/s e soltou peça uma vez.");
    Ok(())
}
