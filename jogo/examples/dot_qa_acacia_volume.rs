//! Cena original de acácia na região da prévia anterior, sem editar terreno.
use jogo_voxel::{
    block::{ACACIA_LEAVES, ACACIA_LOG, AIR},
    chunk::ChunkPos,
    generation::{generate_chunk, terrain_height},
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast,
    save::{load_game, save_game, PlayerSave},
    shell::{create_world_entry, list_worlds},
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const SEED: u64 = 10972397103727567392;
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_acacia_volume <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe apenas uma pasta nova".into());
    }
    std::fs::create_dir(&out)?;
    let root = IVec3::new(-34, 142, -1435);
    let tip = IVec3::new(-32, 147, -1435);
    let cp = ChunkPos::from_world(tip.x, tip.z);
    let mut world = World::new(SEED);
    world.insert_chunks_batch(
        (-2..=2)
            .flat_map(|z| (-2..=2).map(move |x| generate_chunk(SEED, cp.offset(x, z))))
            .collect(),
    );
    assert_eq!(world.get_block(tip), ACACIA_LOG);
    assert_eq!(world.get_block(tip + IVec3::new(0, 1, 0)), ACACIA_LOG);
    let mut caps = HashSet::new();
    for dx in -1i32..=1 {
        for dz in -1i32..=1 {
            if dx != 0 || dz != 0 {
                caps.insert(tip + IVec3::new(dx, 1, dz));
            }
            if dx.abs() + dz.abs() <= 1 {
                caps.insert(tip + IVec3::new(dx, 2, dz));
            }
        }
    }
    assert_eq!(caps.len(), 13);
    assert!(caps.iter().all(|&p| world.get_block(p) == ACACIA_LEAVES));
    let center = |p: IVec3| Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5);
    let mut best: Option<(f32, Player, usize, usize)> = None;
    for dz in -18i32..=18 {
        for dx in -18i32..=18 {
            let distance = (dx * dx + dz * dz) as f32;
            if !(49.0..=324.0).contains(&distance) {
                continue;
            }
            let x = tip.x + dx;
            let z = tip.z + dz;
            let y = terrain_height(SEED, x, z) + 1;
            if !world.is_solid(IVec3::new(x, y - 1, z))
                || [y, y + 1, y + 2]
                    .into_iter()
                    .any(|h| world.get_block(IVec3::new(x, h, z)) != AIR)
            {
                continue;
            }
            let mut p = Player::new(Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5));
            let aim = (center(root + IVec3::new(0, 4, 0)) + center(tip)) * 0.5;
            let v = aim - p.eye();
            p.yaw = (-v.x).atan2(-v.z);
            p.pitch = v.y.atan2((v.x * v.x + v.z * v.z).sqrt());
            if p.pitch.abs() > 0.82 {
                continue;
            }
            let hits = |target: IVec3| {
                let w = center(target) - p.eye();
                raycast(&world, p.eye(), w, w.length() + 1.).is_some_and(|h| h.block == target)
            };
            let visible_caps = caps.iter().filter(|&&b| hits(b)).count();
            let visible_trunk = (0..4).filter(|&h| hits(root + IVec3::new(0, h, 0))).count();
            if visible_caps < 2 || visible_trunk == 0 {
                continue;
            }
            let score = visible_caps as f32 * 2. + visible_trunk as f32
                - (v.length() - 10.).abs() * 0.28
                - p.pitch.abs();
            if best.as_ref().is_none_or(|(prev, _, _, _)| score > *prev) {
                best = Some((score, p, visible_caps, visible_trunk));
            }
        }
    }
    let (_, mut p, leaves, logs) =
        best.ok_or("não achei ponto firme com visão do tronco e da nova copa")?;
    let feet = p.pos;
    for _ in 0..20 {
        p.update(&world, Vec3::ZERO, false, false, 0.05);
    }
    assert!(p.on_ground && (p.pos - feet).length() < 0.05 && !p.in_water && !p.in_lava);
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let save = PlayerSave::new(feet, p.yaw, p.pitch, feet, state);
    let worlds = out.join("mundos");
    let name = "QA copa da acacia";
    let entry = create_world_entry(&worlds, name, SEED, GameMode::Creative.name())?;
    save_game(&world, &save, &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.player.as_ref(), Some(&save));
    assert_eq!(back.base_seed, SEED);
    assert_eq!(back.world.chunk_count(), 0);
    assert_eq!(list_worlds(&worlds).len(), 1);
    println!("{name}: seed {SEED}, pés X{:.1} Y{:.1} Z{:.1}, yaw {:.3}, pitch {:.3}; {leaves}/13 folhas da almofada e {logs}/4 blocos de fuste visíveis por raycast; spawn firme, mundo reaberto sem chunk editado.",feet.x,feet.y-64.,feet.z,p.yaw,p.pitch);
    Ok(())
}
