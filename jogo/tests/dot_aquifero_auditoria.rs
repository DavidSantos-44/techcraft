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

// Conservative read-only gate for the hypothesis, never called by the game.
// Reject unknown/unloaded faces, non-water liquids, non-solid openings and
// any path from this pocket to the upper world or a larger dry passage.
const MAX_POCKET_CELLS: usize = 32;
const MAX_POCKET_REACH: i32 = 6;
const NEIGHBORS: [IVec3; 6] = [
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 0, -1),
    IVec3::new(0, 0, 1),
    IVec3::new(0, 1, 0),
    IVec3::new(0, -1, 0),
];
#[derive(Clone, Copy, Ord, PartialOrd, Eq, PartialEq, Debug)]
enum Reject {
    Large,
    Far,
    Unknown,
    Open,
    NotAir,
}

fn small_pocket(w: &World, start: IVec3) -> Result<HashSet<IVec3>, Reject> {
    if !w.is_resident(start) {
        return Err(Reject::Unknown);
    }
    if w.get_block(start) != AIR {
        return Err(Reject::NotAir);
    }
    let mut known = HashSet::from([start]);
    let mut todo = VecDeque::from([start]);
    while let Some(p) = todo.pop_front() {
        for d in NEIGHBORS {
            let q = p + d;
            if !w.is_resident(q) {
                return Err(Reject::Unknown);
            }
            let id = w.get_block(q);
            if w.is_solid(q) {
                continue;
            }
            if id == WATER {
                continue;
            } // actual water, not derived, lava or plants
            if id != AIR || q.y < MIN_Y || q.y >= MAX_Y {
                return Err(Reject::Open);
            }
            if (q.x - start.x)
                .abs()
                .max((q.y - start.y).abs())
                .max((q.z - start.z).abs())
                > MAX_POCKET_REACH
            {
                return Err(Reject::Far);
            }
            if known.insert(q) {
                if known.len() > MAX_POCKET_CELLS {
                    return Err(Reject::Large);
                }
                todo.push_back(q);
            }
        }
    }
    Ok(known)
}

#[test]
fn criterio_nao_confunde_chunk_ausente_com_parede_e_aceita_poco_pequeno() {
    use jogo_voxel::block::STONE;
    let mut world = World::new(0);
    let start = IVec3::new(16, 25, 8);
    let source = IVec3::new(15, 25, 8);
    for x in 14..=19 {
        for z in 7..=9 {
            for y in 21..=27 {
                world.set_block_quiet(IVec3::new(x, y, z), STONE);
            }
        }
    }
    world.set_block_quiet(source, WATER);
    for y in 23..=25 {
        world.set_block_quiet(IVec3::new(16, y, 8), AIR);
    }
    assert_eq!(small_pocket(&world, start).unwrap().len(), 3);
    assert_eq!(
        world.remove_chunk(ChunkPos::from_world(15, 8)).is_some(),
        true
    );
    assert_eq!(small_pocket(&world, start), Err(Reject::Unknown));
}

fn snapshot(w: &World, chunks: &[Chunk]) -> Vec<jogo_voxel::block::BlockId> {
    chunks
        .iter()
        .flat_map(|c| w.chunk(c.pos).unwrap().blocks().iter().copied())
        .collect()
}

fn delta_allowed(
    w: &World,
    chunks: &[Chunk],
    before: &[jogo_voxel::block::BlockId],
    pocket: &HashSet<IVec3>,
) -> bool {
    let mut offset = 0;
    for c in chunks {
        let (x, z) = c.pos.origin();
        let Some(after) = w.chunk(c.pos) else {
            return false;
        };
        for (i, &b) in after.blocks().iter().enumerate() {
            let a = before[offset + i];
            if a == b {
                continue;
            }
            let p = IVec3::new(
                x + (i % 16) as i32,
                (i / 256) as i32,
                z + (i / 16 % 16) as i32,
            );
            if a != AIR || !is_water(b) || !pocket.contains(&p) {
                return false;
            }
        }
        offset += after.blocks().len();
    }
    true
}

fn bounded_activation(
    seed: u64,
    chunks: &[Chunk],
    source: IVec3,
    shaft: IVec3,
    pocket: &HashSet<IVec3>,
    reverse: bool,
) -> Option<(Vec<jogo_voxel::block::BlockId>, usize)> {
    let (mut w, mut fluids) = stream(seed, chunks.to_vec(), reverse);
    // Compare only quiescent baselines: otherwise other simulation could
    // wet the cavity independently and produce a false positive.
    if fluids.pending() != 0
        || w.get_block(source) != WATER
        || pocket.iter().any(|&p| w.get_block(p) != AIR)
    {
        return None;
    }
    let before = snapshot(&w, chunks);
    fluids.notify(source);
    let mut changed_inside = HashSet::new();
    for _ in 0..640 {
        for p in fluids.tick(&mut w, 0.05) {
            if !pocket.contains(&p) || !is_water(w.get_block(p)) {
                return None;
            }
            changed_inside.insert(p);
            if changed_inside.len() > MAX_POCKET_CELLS {
                return None;
            }
        }
    }
    let bottom = shaft + IVec3::new(0, -2, 0);
    if !fluid_info(w.get_block(bottom)).is_some_and(|(_, _, falling)| falling)
        || !delta_allowed(&w, chunks, &before, pocket)
        || fluids.pending() != 0
    {
        return None;
    }
    let wet = pocket.iter().filter(|&&p| is_water(w.get_block(p))).count();
    let now = snapshot(&w, chunks);
    let pos = ChunkPos::from_world(shaft.x, shaft.z);
    let reenter = w.remove_chunk(pos)?;
    fluids.cancel_reopened_chunk_interior(pos);
    w.insert_chunks_batch(vec![reenter]);
    fluids.notify_chunk_border(&w, pos);
    for _ in 0..320 {
        fluids.tick(&mut w, 0.05);
    }
    if snapshot(&w, chunks) != now {
        return None;
    }
    // Real codec round trip, then the same priming route used for a
    // reopened world. Any newly wetted voxel, even inside the box, fails.
    let encoded = jogo_voxel::save::game_to_bytes(&w, None, &HashMap::new());
    let mut reopened = jogo_voxel::save::game_from_bytes(&encoded).ok()?.world;
    let absent = chunks
        .iter()
        .filter(|c| !reopened.contains_chunk(c.pos))
        .cloned()
        .collect();
    reopened.insert_chunks_batch(absent);
    let mut r = FluidSystem::new();
    for c in chunks {
        r.notify_primed_chunk_border(&reopened, c.pos);
        r.notify_reopened_chunk_interior(&reopened, c.pos);
    }
    for _ in 0..320 {
        r.tick(&mut reopened, 0.05);
    }
    if snapshot(&reopened, chunks) != now {
        return None;
    }
    Some((now, wet))
}

#[test]
#[ignore = "varredura offline: 432 chunks naturais e só simula poços delimitados"]
fn mede_hipotese_de_saida_contida() {
    use std::collections::BTreeMap;
    let mut totals = (0, 0, 0);
    for seed in SEEDS {
        let (x, z) = find_spawn(seed);
        let first = ChunkPos::from_world(x, z).offset(-6, -6);
        let chunks: Vec<_> = (0..12)
            .flat_map(|z| (0..12).map(move |x| generate_chunk(seed, first.offset(x, z))))
            .collect();
        let cols = land_columns(seed, &chunks);
        let catalog: HashMap<_, _> = chunks.iter().map(|c| (c.pos, c)).collect();
        let mut survey = World::new(seed);
        survey.insert_chunks_batch(chunks.clone());
        let candidates = lips(&survey, &cols);
        let mut stats = BTreeMap::new();
        let mut geometry_passed = 0;
        let mut stable = 0;
        for (source, shaft) in candidates.iter().copied() {
            let Ok(pocket) =
                small_pocket(&survey, shaft).inspect_err(|e| *stats.entry(*e).or_insert(0) += 1)
            else {
                continue;
            };
            geometry_passed += 1;
            let center = ChunkPos::from_world(source.x, source.z);
            let region: Vec<_> = (-1..=1)
                .flat_map(|z| (-1..=1).map(move |x| center.offset(x, z)))
                .filter_map(|p| catalog.get(&p).map(|c| (*c).clone()))
                .collect();
            // Must cover the entire shell, not just the flowing voxels.
            if region.len() != 9 {
                continue;
            }
            let a = bounded_activation(seed, &region, source, shaft, &pocket, false);
            let b = bounded_activation(seed, &region, source, shaft, &pocket, true);
            if let (Some((a, wet)), Some((b, _))) = (a, b) {
                if a == b {
                    stable += 1;
                    println!(
                        "seed {seed}, poço contido {source:?}->{shaft:?}, {wet}/{} molhados",
                        pocket.len()
                    );
                }
            }
        }
        totals.0 += candidates.len();
        totals.1 += geometry_passed;
        totals.2 += stable;
        println!("seed {seed}: {} desníveis; {geometry_passed} poços delimitados; {stable} controles estáveis; recusas {stats:?}",candidates.len());
    }
    println!(
        "total: {} desníveis; {} poços delimitados; {} controles estáveis",
        totals.0, totals.1, totals.2
    );
    assert!(totals.0 >= 90);
}

// A distinct measurement from the short internal route: can the audited
// pockets be reached by dry walking from the surface of the sampled region?
// No mining, flight, water or diagonal corner steps are allowed.
#[test]
fn mede_acesso_a_pe_desde_superficie_sem_confundir_com_corredor_interno() {
    for seed in SEEDS {
        let chunks = region(seed);
        let cols = land_columns(seed, &chunks);
        let surface: HashMap<_, _> = cols.iter().map(|&(x, z, h)| ((x, z), h)).collect();
        let mut w = World::new(seed);
        w.insert_chunks_batch(chunks);
        let route = route(&w, seed, &cols).unwrap();
        let can_stand = |p: IVec3| {
            w.is_resident(p)
                && w.get_block(p) == AIR
                && w.get_block(p + IVec3::new(0, 1, 0)) == AIR
                && w.is_solid(p + IVec3::new(0, -1, 0))
        };
        let mut known = HashSet::from([route[0]]);
        let mut todo = VecDeque::from([route[0]]);
        let mut exit = None;
        while let Some(p) = todo.pop_front() {
            if surface.get(&(p.x, p.z)).is_some_and(|&h| p.y >= h - 4) && w.get_light(p).0 > 0 {
                exit = Some(p);
                break;
            }
            for d in LATERAL {
                let side = p + d;
                for dy in [0, 1, -1] {
                    let q = side + IVec3::new(0, dy, 0);
                    if !can_stand(q) {
                        continue;
                    }
                    if dy == 1 && w.get_block(p + IVec3::new(0, 2, 0)) != AIR {
                        continue;
                    }
                    if dy == -1 && w.get_block(side + IVec3::new(0, 1, 0)) != AIR {
                        continue;
                    }
                    if known.insert(q) {
                        todo.push_back(q);
                    }
                }
            }
        }
        let y_max = known.iter().map(|p| p.y).max().unwrap() - 64;
        println!(
            "seed {seed}: {} pés acessíveis; Y máximo {y_max}; saída seca neste recorte {exit:?}",
            known.len()
        );
        assert!(known.len() >= route.len());
    }
}

// The previous breadth-first hypothesis is stricter than water physics:
// a big cave can contain dry ledges higher than the water. Compare the
// actual solver against a hard world-coordinate box on test copies only.
#[test]
#[ignore = "segunda hipótese offline, mede vazão real dentro de uma caixa estreita"]
fn mede_se_a_gravidade_limita_a_queda_mesmo_com_cavidade_maior() {
    let mut found = 0;
    let mut tried = 0;
    for seed in SEEDS {
        let (x, z) = find_spawn(seed);
        let first = ChunkPos::from_world(x, z).offset(-6, -6);
        let chunks: Vec<_> = (0..12)
            .flat_map(|z| (0..12).map(move |x| generate_chunk(seed, first.offset(x, z))))
            .collect();
        let cols = land_columns(seed, &chunks);
        let catalog: HashMap<_, _> = chunks.iter().map(|c| (c.pos, c)).collect();
        let mut survey = World::new(seed);
        survey.insert_chunks_batch(chunks.clone());
        for (source, shaft) in lips(&survey, &cols) {
            let center = ChunkPos::from_world(source.x, source.z);
            let region: Vec<_> = (-1..=1)
                .flat_map(|z| (-1..=1).map(move |x| center.offset(x, z)))
                .filter_map(|p| catalog.get(&p).map(|c| (*c).clone()))
                .collect();
            if region.len() != 9 {
                continue;
            }
            let pocket = wet_budget_box(&survey, shaft);
            tried += 1;
            let Some((a, wet)) = bounded_activation(seed, &region, source, shaft, &pocket, false)
            else {
                continue;
            };
            let Some((b, _)) = bounded_activation(seed, &region, source, shaft, &pocket, true)
            else {
                continue;
            };
            if a == b {
                found += 1;
                println!("vazão contida: seed {seed}, {source:?}->{shaft:?}, {wet} voxels");
            }
        }
    }
    println!("caixas simuladas {tried}; aceitas {found}");
    assert!(tried > 60);
}
fn wet_budget_box(survey: &World, shaft: IVec3) -> HashSet<IVec3> {
    let mut pocket = HashSet::new();
    for y in shaft.y - 6..=shaft.y {
        for x in shaft.x - 2..=shaft.x + 2 {
            for z in shaft.z - 2..=shaft.z + 2 {
                let p = IVec3::new(x, y, z);
                if (MIN_Y..MAX_Y).contains(&y)
                    && survey.is_resident(p)
                    && survey.get_block(p) == AIR
                {
                    pocket.insert(p);
                }
            }
        }
    }
    pocket
}

#[test]
fn regressao_cascata_contida_semente_zero_preserva_reentrada_e_save() {
    let seed = 0;
    let source = IVec3::new(239, 29, 25);
    let shaft = IVec3::new(240, 29, 25);
    let center = ChunkPos::from_world(source.x, source.z);
    let chunks: Vec<_> = (-1..=1)
        .flat_map(|z| (-1..=1).map(move |x| generate_chunk(seed, center.offset(x, z))))
        .collect();
    let mut survey = World::new(seed);
    survey.insert_chunks_batch(chunks.clone());
    assert!(lips(&survey, &land_columns(seed, &chunks)).contains(&(source, shaft)));
    let budget = wet_budget_box(&survey, shaft);
    let (a, wet_a) = bounded_activation(seed, &chunks, source, shaft, &budget, false)
        .expect("controle da cascata nas duas ordens e no codec");
    let (b, wet_b) =
        bounded_activation(seed, &chunks, source, shaft, &budget, true).expect("ordem inversa");
    assert_eq!((wet_a, wet_b), (12, 12));
    assert_eq!(a, b);
    println!("seed 0, X239 Y-35 Z25: 12 novos voxels sob notificação explícita, sem diferenças fora do poço e após codec/reentrada");
}

#[path = "support/aquifero_transacao.rs"]
mod aquifero_transacao;
