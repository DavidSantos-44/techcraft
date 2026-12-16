use jogo_voxel::{
    block::{AIR, GLOWSTONE, ICE, STONE, WATER},
    chunk::ChunkPos,
    generation::generate_chunk,
    math::{IVec3, Vec3},
    meshing::camera_underwater,
    physics::EYE_HEIGHT,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const SEED: u64 = 10972397103727567392;
    const SURFACE: i32 = 150;
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("informe uma pasta nova de QA")?);
    if args.next().is_some() { return Err("informe só uma pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let chunk = ChunkPos::new(0, 0);
    let mut world = World::new(SEED);
    world.insert_chunk(generate_chunk(SEED, chunk));
    for z in 1..=14 {
        for x in 1..=14 {
            for y in SURFACE - 4..=SURFACE + 6 {
                let inside=(3..=12).contains(&x)&&(3..=12).contains(&z);
                let id=if y == SURFACE - 4 || (!inside && y <= SURFACE) {
                    STONE
                } else if inside && y <= SURFACE {
                    WATER
                } else if inside && y == SURFACE + 1 && z <= 7 {
                    ICE
                } else { AIR };
                world.set_block_quiet(IVec3::new(x, y, z), id);
            }
        }
    }
    for (x,z) in [(2,5),(13,5),(2,10),(13,10)] {
        world.set_block_quiet(IVec3::new(x,SURFACE-1,z),GLOWSTONE);
    }
    world.relight_positions(&[chunk]);
    let feet=Vec3::new(8.5,(SURFACE-2) as f32+0.15,6.5);
    let eye=feet+Vec3::new(0.,EYE_HEIGHT,0.);
    let entry=create_world_entry(&out.join("mundos"),"QA Visão sob o gelo",SEED,GameMode::Survival.name())?;
    let saved=PlayerSave::new(feet,std::f32::consts::PI,0.0,feet,SurvivalState::new());
    save_game(&world,&saved,&HashMap::new(),&entry.save_path)?;
    let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.player.as_ref(),Some(&saved));
    let wet=|p|camera_underwater(|[x,y,z]| reopened.world.get_block(IVec3::new(x,y,z)),p);
    assert!(wet(eye));
    assert!(wet(Vec3::new(8.5,SURFACE as f32+0.85,6.5)));
    assert!(!wet(Vec3::new(8.5,SURFACE as f32+0.91,6.5)));
    assert!(wet(Vec3::new(8.5,SURFACE as f32+0.85,9.5)));
    assert!(!wet(Vec3::new(8.5,SURFACE as f32+1.05,9.5)));
    println!("QA Visão sob o gelo: mundo reabre submerso; abertura à frente.");
    Ok(())
}
