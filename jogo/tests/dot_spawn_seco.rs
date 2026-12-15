use jogo_voxel::{
    block::{is_fluid, BlockRegistry},
    chunk::{ChunkPos, CHUNK_SIZE},
    generation::{find_dry_spawn, generate_chunk},
    geography::{find_spawn, terrain_height, SEA_LEVEL},
};
use std::time::Instant;

#[test]
fn mundos_novos_nascem_em_solo_seco_com_espaco() {
    let registry = BlockRegistry::default();
    let mut old_submerged = Vec::new();
    let mut same = 0;
    let mut times = Vec::new();
    let mut moved_times = Vec::new();
    for seed in (0..256).chain([15519864123447623592, 4548004504486115676]) {
        let (ox, oz) = find_spawn(seed);
        let oy = terrain_height(seed, ox, oz) + 1;
        let start = Instant::now();
        let (x, y, z) = find_dry_spawn(seed).unwrap_or_else(|| panic!("sem terra: seed {seed}"));
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        times.push(elapsed);
        if (x, y, z) == (ox, oy, oz) {
            same += 1;
        } else {
            moved_times.push(elapsed);
        }
        if oy <= SEA_LEVEL {
            old_submerged.push(seed);
        }
        assert!(y > SEA_LEVEL, "seed {seed}");
        let (lx, lz) = (x.rem_euclid(CHUNK_SIZE), z.rem_euclid(CHUNK_SIZE));
        let chunk = generate_chunk(seed, ChunkPos::from_world(x, z));
        assert!(registry.get(chunk.get(lx, y - 1, lz)).solid, "seed {seed}");
        for yy in [y, y + 1] {
            let id = chunk.get(lx, yy, lz);
            assert!(!registry.get(id).solid && !is_fluid(id), "seed {seed}, y={yy}");
        }
        if seed == 15519864123447623592 || seed == 4548004504486115676 {
            assert_eq!((x, y, z), (ox, oy, oz));
        }
    }
    assert!(old_submerged.contains(&21));
    times.sort_unstable_by(f64::total_cmp);
    moved_times.sort_unstable_by(f64::total_cmp);
    println!("seeds={} seco={} alterados={} mesmos={same} submersos_antes={old_submerged:?} p50={:.3} p95={:.3} max={:.3} max_alterados={:.3} ms",
        times.len(), times.len(), moved_times.len(), times[times.len()/2], times[(times.len()-1)*95/100], times.last().unwrap(), moved_times.last().unwrap());
}
