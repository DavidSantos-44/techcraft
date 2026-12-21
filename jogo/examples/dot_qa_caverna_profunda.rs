//! Mundo descartável em caverna gerada; não altera o gerador ou o terreno.
use jogo_voxel::{
    block::{is_full_cube, AIR, DEEPSLATE},
    chunk::{Chunk, ChunkPos, WORLD_MIN_Y},
    generation::{generate_chunk, terrain_height, SEA_LEVEL},
    geography::find_spawn,
    item::{ItemRegistry, ItemStack, ITEM_TORCH},
    math::{IVec3, Vec3},
    physics::Player,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, error::Error, path::Path};

const SIZE: i32 = 64;
const MIN_WALK: usize = 8;
const MAX_WALK: usize = 16;
const UP: IVec3 = IVec3::new(0, 1, 0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Route { start: IVec3, direction: IVec3, cells: usize }

fn corridor(seed: u64) -> (World, Vec<Chunk>, Vec<Route>) {
    let (x, z) = find_spawn(seed);
    let first = ChunkPos::from_world(x, z).offset(-2, -2);
    let (ox, oz) = first.origin();
    let generated: Vec<_> = (0..4).flat_map(|dz| (0..4).map(move |dx|
        generate_chunk(seed, first.offset(dx, dz)))).collect();
    let mut w = World::new(seed);
    w.insert_chunks_batch(generated.clone());
    let mut land = [[false; SIZE as usize]; SIZE as usize];
    for z in 0..SIZE {
        for x in 0..SIZE {
            land[z as usize][x as usize] = terrain_height(seed, ox+x, oz+z) > SEA_LEVEL;
        }
    }
    let mut sites = Vec::new();
    for y in 20..=40 {
        let mut walk = [[false; SIZE as usize]; SIZE as usize];
        for z in 1..SIZE-1 {
            for x in 1..SIZE-1 {
                let p = IVec3::new(ox+x, y, oz+z);
                let floor = w.get_block(IVec3::new(p.x, p.y-1, p.z));
                walk[z as usize][x as usize] = land[z as usize][x as usize]
                    && w.get_block(p) == AIR && w.get_block(p+UP) == AIR
                    && w.registry.get(floor).solid && is_full_cube(floor);
            }
        }
        let get = |x: i32, z: i32| x >= 0 && z >= 0 && x < SIZE && z < SIZE
            && walk[z as usize][x as usize];
        for z in 1..SIZE-1 {
            for x in 1..SIZE-1 {
                if !get(x,z) { continue; }
                for (dx,dz) in [(1,0), (0,1)] {
                    if get(x-dx,z-dz) { continue; }
                    let cells = (0..MAX_WALK as i32).take_while(|&i| get(x+i*dx,z+i*dz)).count();
                    if cells < MIN_WALK { continue; }
                    let slate = (0..cells as i32).filter(|&i|
                        w.get_block(IVec3::new(ox+x+i*dx, y-1, oz+z+i*dz)) == DEEPSLATE).count();
                    if slate < MIN_WALK/2 { continue; }
                    sites.push(Route { start: IVec3::new(ox+x,y,oz+z),
                        direction: IVec3::new(dx,0,dz), cells });
                }
            }
        }
    }
    sites.sort_unstable_by_key(|r| (r.start.y, std::cmp::Reverse(r.cells), r.start.x, r.start.z, r.direction.x));
    (w, generated, sites)
}

fn feet(p: IVec3) -> Vec3 { Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5) }

fn exercise(w: &World, r: Route) -> Option<usize> {
    let start = feet(r.start);
    let mut player = Player::new(start);
    let dir = Vec3::new(r.direction.x as f32,0.,r.direction.z as f32);
    for tick in 1..=256 {
        player.update(w,dir,false,false,0.05);
        if player.in_water || player.in_lava || player.flying || player.eyes_inside_wall(w)
            || (player.pos.y-start.y).abs() > 0.02 { return None; }
        let delta = player.pos-start;
        let advanced = delta.x*dir.x + delta.z*dir.z;
        if advanced >= (r.cells - 1) as f32 { return Some(tick); }
    }
    None
}

fn prepare(root: &Path, seed: u64, mode: GameMode) -> Result<(), Box<dyn Error>> {
    if root.exists() { return Err("a bancada precisa de uma pasta nova".into()); }
    let (world, chunks, routes) = corridor(seed);
    let (route, ticks) = routes.into_iter().find_map(|r| exercise(&world,r).map(|t|(r,t)))
        .ok_or("não foi encontrado corredor seco de ardósia com pelo menos oito células")?;
    std::fs::create_dir(root)?;
    let entry = create_world_entry(&root.join("mundos"), "QA Caverna Profunda", seed, mode.name())?;
    let mut state = SurvivalState::new();
    state.mode = mode;
    state.inventory.slots[0] = Some(ItemStack::new(&ItemRegistry::new(),ITEM_TORCH,64));
    let spawn = feet(route.start);
    let yaw = if route.direction.x == 1 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::PI };
    let player = PlayerSave::new(spawn,yaw,0.,spawn,state);
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let saved = load_game(&entry.save_path)?;
    assert_eq!(saved.player,Some(player));
    let mut reopened = saved.world;
    assert_eq!(reopened.chunk_count(),0,"nenhum bloco deve ser gravado");
    reopened.insert_chunks_batch(chunks.into_iter().rev().collect());
    assert_eq!(exercise(&reopened,route),Some(ticks));
    for p in world.chunk_positions() {
        assert_eq!(world.chunk(p).unwrap().blocks(),reopened.chunk(p).unwrap().blocks());
    }
    println!("DEEP_CAVE_WALK_OK seed={seed} x={} y={} z={} cells={} ticks={ticks} edited=0",
        route.start.x,route.start.y+WORLD_MIN_Y,route.start.z,route.cells);
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = args.next().ok_or("uso: dot_qa_caverna_profunda PASTA_NOVA [SEED] [--survival]")?;
    let seed = args.next().map(|seed| seed.to_string_lossy().parse::<u64>()).transpose()?.unwrap_or(7);
    let mode = match args.next() {
        None => GameMode::Creative,
        Some(flag) if flag == "--survival" => GameMode::Survival,
        _ => return Err("argumento inesperado".into()),
    };
    if args.next().is_some() { return Err("argumento inesperado".into()); }
    prepare(Path::new(&root),seed,mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trecho_de_ardosia_preserva_o_terreno_ao_reabrir() {
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("techcraft-deep-cave-{}-{nonce}",std::process::id()));
        assert!(!root.exists());
        let result = prepare(&root,7,GameMode::Survival);
        if root.exists() { std::fs::remove_dir_all(root).unwrap(); }
        result.unwrap();
    }
}
