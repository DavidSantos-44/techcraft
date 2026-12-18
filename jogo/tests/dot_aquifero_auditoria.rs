//! Read-only terrain/streaming audit. Coordinates below use internal Y:
//! subtract 64 for the coordinate shown by F3.
use jogo_voxel::{
    block::{fluid_info, is_water, AIR, WATER},
    chunk::{Chunk, ChunkPos},
    fluid::FluidSystem,
    generation::{generate_chunk, terrain_height, SEA_LEVEL},
    geography::find_spawn,
    math::IVec3,
    world::World,
};
use std::collections::{HashMap, HashSet, VecDeque};

const SEEDS: [u64; 3] = [0, 5, 7];
const MIN_Y: i32 = 10;
const MAX_Y: i32 = 48;
const LATERAL: [IVec3; 4] = [
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 0, -1),
    IVec3::new(0, 0, 1),
];

fn region(seed: u64) -> Vec<Chunk> {
    let (x, z) = find_spawn(seed);
    let first = ChunkPos::from_world(x, z).offset(-2, -2);
    (0..4)
        .flat_map(|z| (0..4).map(move |x| generate_chunk(seed, first.offset(x, z))))
        .collect()
}

fn passable(w: &World, p: IVec3) -> bool {
    (MIN_Y..MAX_Y).contains(&p.y)
        && w.is_resident(p)
        && w.get_block(p) == AIR
        && w.get_block(p + IVec3::new(0, 1, 0)) == AIR
        && w.is_solid(p + IVec3::new(0, -1, 0))
}

fn land_columns(seed: u64, chunks: &[Chunk]) -> Vec<(i32, i32, i32)> {
    chunks
        .iter()
        .flat_map(|c| {
            let (ox, oz) = c.pos.origin();
            (0..16).flat_map(move |z| {
                (0..16).filter_map(move |x| {
                    let (x, z) = (ox + x, oz + z);
                    let h = terrain_height(seed, x, z);
                    (h > SEA_LEVEL).then_some((x, z, h))
                })
            })
        })
        .collect()
}

// Breadth-first search on two-block-high clearances with a supporting floor.
// Steps up also need clearance above the takeoff cell. For steps down,
// require the entrance at the upper height, not an angle through a solid.
fn route(w: &World, seed: u64, cols: &[(i32, i32, i32)]) -> Option<Vec<IVec3>> {
    let heights: HashMap<_, _> = cols.iter().map(|&(x, z, h)| ((x, z), h)).collect();
    let eligible =
        |p: IVec3| heights.get(&(p.x, p.z)).is_some_and(|h| h - p.y >= 30) && passable(w, p);
    let mut done = HashSet::new();
    for &(x, z, _) in cols {
        for y in MIN_Y..MAX_Y {
            let start = IVec3::new(x, y, z);
            if !eligible(start) || !done.insert(start) {
                continue;
            }
            let mut breadcrumbs = HashMap::from([(start, start)]);
            let mut todo = VecDeque::from([start]);
            while let Some(p) = todo.pop_front() {
                let horizontal = (start.x - p.x).abs() + (start.z - p.z).abs();
                if horizontal >= 8 && (start.y.min(p.y) <= 40) {
                    let mut path = vec![p];
                    while *path.last().unwrap() != start {
                        path.push(breadcrumbs[path.last().unwrap()]);
                    }
                    path.reverse();
                    return Some(path);
                }
                for d in LATERAL {
                    let side = p + d;
                    for dy in [0, 1, -1] {
                        let q = side + IVec3::new(0, dy, 0);
                        if !eligible(q) {
                            continue;
                        }
                        if dy == 1 && w.get_block(p + IVec3::new(0, 2, 0)) != AIR {
                            continue;
                        }
                        if dy == -1 && w.get_block(side + IVec3::new(0, 1, 0)) != AIR {
                            continue;
                        }
                        if done.insert(q) {
                            breadcrumbs.insert(q, p);
                            todo.push_back(q);
                        }
                    }
                }
            }
        }
    }
    eprintln!("seed {seed}: nenhum trajeto de 8 blocos no recorte");
    None
}

fn lips(w: &World, cols: &[(i32, i32, i32)]) -> Vec<(IVec3, IVec3)> {
    let mut out = Vec::new();
    for &(x, z, _) in cols {
        for y in MIN_Y + 2..MAX_Y {
            let source = IVec3::new(x, y, z);
            if w.get_block(source) != WATER
                || !(w.is_solid(source + IVec3::new(0, -1, 0))
                    || w.get_block(source + IVec3::new(0, -1, 0)) == WATER)
            {
                continue;
            }
            for dir in LATERAL {
                let shaft = source + dir;
                if ChunkPos::from_world(source.x, source.z)
                    == ChunkPos::from_world(shaft.x, shaft.z)
                    || !w.is_resident(shaft)
                {
                    continue;
                }
                if (0..=2).all(|n| w.get_block(shaft + IVec3::new(0, -n, 0)) == AIR) {
                    out.push((source, shaft));
                }
            }
        }
    }
    out
}

fn stream(seed: u64, mut chunks: Vec<Chunk>, reverse: bool) -> (World, FluidSystem) {
    if reverse {
        chunks.reverse();
    }
    let mut w = World::new(seed);
    let mut fluids = FluidSystem::new();
    for c in chunks {
        let pos = c.pos;
        w.insert_chunks_batch(vec![c]);
        fluids.notify_chunk_border(&w, pos);
        for _ in 0..3 {
            fluids.tick(&mut w, 0.05);
        }
    }
    for _ in 0..300 {
        fluids.tick(&mut w, 0.05);
    }
    (w, fluids)
}

#[test]
fn audita_cavidades_e_quedas_naturais_em_ordens_opostas() {
    for seed in SEEDS {
        let chunks = region(seed);
        let cols = land_columns(seed, &chunks);
        let mut initial = World::new(seed);
        initial.insert_chunks_batch(chunks.clone());
        let path = route(&initial, seed, &cols).expect("recorte deveria ter corredor profundo");
        let lips = lips(&initial, &cols);
        let (ano, mut af) = stream(seed, chunks.clone(), false);
        let (bno, _) = stream(seed, chunks, true);
        let mut deep_differences = 0;
        let mut appeared = [0, 0];
        for &(x, z, _) in &cols {
            for y in MIN_Y..MAX_Y {
                let p = IVec3::new(x, y, z);
                let (a, b) = (ano.get_block(p), bno.get_block(p));
                deep_differences += usize::from(a != b);
                if initial.get_block(p) == AIR {
                    appeared[0] += usize::from(is_water(a));
                    appeared[1] += usize::from(is_water(b));
                }
            }
        }
        let natural_counts = |w: &World| {
            lips.iter()
                .filter(|&&(_, p)| is_water(w.get_block(p + IVec3::new(0, -2, 0))))
                .count()
        };
        println!("seed {seed}, ar caminhável: {} passos de {:?} até {:?}, y mínimo {}; desníveis candidatas: {}, primeiro {:?}; cascatas ativas A/B: {}/{}; diffs profundas: {deep_differences}; água nova A/B: {appeared:?}",
            path.len()-1,path.first().unwrap(),path.last().unwrap(),path.iter().map(|p|p.y).min().unwrap(),
            lips.len(),lips.first(),natural_counts(&ano),natural_counts(&bno));
        assert!(path.iter().all(|&p| passable(&ano, p) && passable(&bno, p)));
        assert_eq!(
            deep_differences, 0,
            "seed {seed}: ordem mudou o subterrâneo"
        );
        assert_eq!(
            appeared,
            [0, 0],
            "seed {seed}: streaming puro inundou a caverna"
        );
        if let Some(&(source, shaft)) = lips.first() {
            let mut control = ano;
            af.notify(source);
            let mut first = None;
            for t in 1..=100 {
                af.tick(&mut control, 0.05);
                if is_water(control.get_block(shaft + IVec3::new(0, -2, 0))) {
                    first = Some(t);
                    break;
                }
            }
            println!(
                "seed {seed}, notificação como intervenção QA no aquífero de borda: {first:?}"
            );
        }
    }
}

#[test]
#[ignore = "varredura offline para localizar recortes naturais para a regressão"]
fn procurar_soleira_em_fronteira() {
    for seed in SEEDS {
        let (x, z) = find_spawn(seed);
        let first = ChunkPos::from_world(x, z).offset(-6, -6);
        let chunks: Vec<_> = (0..12)
            .flat_map(|z| (0..12).map(move |x| generate_chunk(seed, first.offset(x, z))))
            .collect();
        let cols = land_columns(seed, &chunks);
        let mut w = World::new(seed);
        w.insert_chunks_batch(chunks);
        let candidates = lips(&w, &cols);
        println!(
            "seed {seed}, região 12×12 desde {first:?}, {} candidatas: {:?}",
            candidates.len(),
            candidates.iter().take(4).collect::<Vec<_>>()
        );
    }
}

#[test]
fn soleiras_encontradas_teste_natural_e_controle_ativado() {
    for (seed, source, shaft) in [
        (0, IVec3::new(207, 42, -58), IVec3::new(208, 42, -58)),
        (5, IVec3::new(-64, 45, -266), IVec3::new(-65, 45, -266)),
        (7, IVec3::new(-97, 22, -50), IVec3::new(-96, 22, -50)),
    ] {
        let first = ChunkPos::from_world(source.x, source.z).offset(-1, -1);
        let chunks: Vec<_> = (0..3)
            .flat_map(|z| (0..3).map(move |x| generate_chunk(seed, first.offset(x, z))))
            .collect();
        let cols = land_columns(seed, &chunks);
        let mut initial = World::new(seed);
        initial.insert_chunks_batch(chunks.clone());
        assert!(lips(&initial, &cols).contains(&(source, shaft)));
        let point = shaft + IVec3::new(0, -2, 0);
        for reverse in [false, true] {
            let (mut w, mut f) = stream(seed, chunks.clone(), reverse);
            let after_natural = (w.get_block(source), w.get_block(shaft), w.get_block(point));
            // Baseline witness, not the desired behavior: passive streaming
            // leaves a discontinuity and explicit activation isolates why.
            assert_eq!(
                after_natural,
                (WATER, AIR, AIR),
                "seed {seed} inversa={reverse}"
            );
            let mut first_falling = None;
            f.notify(source); // Explicit test intervention; not passive streaming.
            for tick in 1..=100 {
                f.tick(&mut w, 0.05);
                if is_water(w.get_block(point)) {
                    first_falling = Some(tick);
                    break;
                }
            }
            println!("borda real: seed {seed}, source {source:?}, shaft {shaft:?}, inversa={reverse}, natural {after_natural:?}, água no fundo após aviso: {first_falling:?} ticks");
            assert_eq!(
                first_falling,
                Some(11),
                "controle de propagação: seed {seed}"
            );
            assert!(fluid_info(w.get_block(point)).is_some_and(|(_, _, falling)| falling));
            for _ in 0..600 {
                f.tick(&mut w, 0.05);
            }
            let flooded: usize = cols
                .iter()
                .map(|&(x, z, _)| {
                    (MIN_Y..MAX_Y)
                        .filter(|&y| {
                            let p = IVec3::new(x, y, z);
                            initial.get_block(p) == AIR && is_water(w.get_block(p))
                        })
                        .count()
                })
                .sum();
            println!("seed {seed}, inversa={reverse}, novos voxels molhados em terra firme após controle: {flooded}");
        }
    }
}
