//! Candidato de geração de estados de água no canal, sem ticks nem relight.
//! Coordenadas absolutas, alcance horizontal de 7 por patamar e aporte
//! limitado pelo traçado hidrológico. Mar, lago e delta não são destinos.
use crate::{
    block::{fluid_block, BlockId, FluidKind},
    geography::{river_at, river_points_in, terrain_height, SEA_LEVEL},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
};

const HORIZON: i32 = 32;
const SOURCE: u8 = 8;
const FALL: u8 = 9;
type Column = (i32, i32);
type Point = (i32, i32, i32); // y, z, x

#[derive(Clone, Copy)]
struct Profile {
    ground: i32,
    ceiling: i32,
    surface: i32,
    channel: bool,
    nominal_fall: bool,
}
// Cache direto e limitado por worker, sem locks. Só o teto, não
// o estado dos fluidos; chave contém a seed para não vazar entre mundos.
const CAP_TILES: usize = 64;
struct CapTile {
    seed: u64,
    origin: Column,
    values: [[i16; 16]; 16],
}

thread_local! {
    static CAP_CACHE: RefCell<[Option<CapTile>; CAP_TILES]> =
        const { RefCell::new([const { None }; CAP_TILES]) };
}

fn with_cap(
    seed: u64,
    origin: Column,
    ix: usize,
    iz: usize,
    make: impl FnOnce() -> [[i16; 16]; 16],
) -> i32 {
    let index = (((origin.0 / 16) as u64).wrapping_mul(0x9E3779B97F4A7C15)
        ^ ((origin.1 / 16) as u64).wrapping_mul(0xD6E8FEB86659FD93)
        ^ seed) as usize
        & (CAP_TILES - 1);
    CAP_CACHE.with(|cell| {
        let mut slots = cell.borrow_mut();
        let tile = &mut slots[index];
        if tile
            .as_ref()
            .is_none_or(|p| p.seed != seed || p.origin != origin)
        {
            *tile = Some(CapTile {
                seed,
                origin,
                values: make(),
            });
        }
        tile.as_ref().unwrap().values[iz][ix] as i32
    })
}

#[derive(PartialEq, Eq)]
enum Cell {
    Blocked,
    Open,
    Support,
}

pub(super) struct Flow {
    states: BTreeMap<Point, u8>,
}

impl Flow {
    pub(super) fn block_at(&self, x: i32, y: i32, z: i32) -> Option<BlockId> {
        Some(match *self.states.get(&(y, z, x))? {
            SOURCE => fluid_block(FluidKind::Water, 0, false),
            FALL => fluid_block(FluidKind::Water, 1, true),
            n => fluid_block(FluidKind::Water, SOURCE - n, false),
        })
    }
}

pub(super) fn build(seed: u64, ox: i32, oz: i32) -> Flow {
    build_square(seed, ox, oz, 16)
}

fn build_square(seed: u64, ox: i32, oz: i32, width: i32) -> Flow {
    let inside = |x, z| {
        (ox - HORIZON..ox + width + HORIZON).contains(&x)
            && (oz - HORIZON..oz + width + HORIZON).contains(&z)
    };
    let cache = RefCell::new(HashMap::<Column, Profile>::new());
    let raw_profile = |x, z| {
        let key = (x, z);
        if let Some(p) = cache.borrow().get(&key).copied() {
            return p;
        }
        let ground = terrain_height(seed, x, z);
        let info = river_at(seed, x, z).filter(|r| r.in_channel());
        let ceiling = info.map_or(SEA_LEVEL, |r| {
            (r.level.floor() as i32).max(SEA_LEVEL.min(ground))
        });
        let channel = info.is_some_and(|r| !r.lake && !r.delta);
        let nominal_fall = info.is_some_and(|r| r.fall);
        let p = Profile {
            ground,
            ceiling,
            surface: info.map_or(ground, |r| r.level.floor() as i32),
            channel,
            nominal_fall,
        };
        cache.borrow_mut().insert(key, p);
        p
    };
    // Mesmo teto do gerador antigo em cada chunk absoluto. A forma
    // separável calcula min(altura + distância Manhattan) em 4 passadas.
    let profile = |x: i32, z: i32| {
        let mut p = raw_profile(x, z);
        if !p.channel || p.ceiling <= p.ground.max(SEA_LEVEL) {
            return p;
        }
        let origin = (x.div_euclid(16) * 16, z.div_euclid(16) * 16);
        let cap = with_cap(
            seed,
            origin,
            (x - origin.0) as usize,
            (z - origin.1) as usize,
            || {
                let mut a = [[0; 24]; 24];
                for (j, row) in a.iter_mut().enumerate() {
                    for (i, v) in row.iter_mut().enumerate() {
                        *v = raw_profile(origin.0 + i as i32 - 4, origin.1 + j as i32 - 4).surface;
                    }
                    for i in 1..24 {
                        row[i] = row[i].min(row[i - 1] + 1);
                    }
                    for i in (0..23).rev() {
                        row[i] = row[i].min(row[i + 1] + 1);
                    }
                }
                for j in 1..24 {
                    for i in 0..24 {
                        a[j][i] = a[j][i].min(a[j - 1][i] + 1);
                    }
                }
                for j in (0..23).rev() {
                    for i in 0..24 {
                        a[j][i] = a[j][i].min(a[j + 1][i] + 1);
                    }
                }
                std::array::from_fn(|j| {
                    std::array::from_fn(|i| {
                        // Os níveis do mundo cabem no intervalo 0..WORLD_HEIGHT.
                        a[j + 4][i + 4].clamp(0, crate::chunk::WORLD_HEIGHT - 1) as i16
                    })
                })
            },
        );
        p.ceiling = p.ceiling.min(cap.max(SEA_LEVEL));
        p
    };
    let sample = |(y, z, x)| {
        if !inside(x, z) {
            return Cell::Blocked;
        }
        let p = profile(x, z);
        if y == p.ground || (y == SEA_LEVEL && p.ground < y && p.ceiling >= y) {
            Cell::Support
        } else if y > SEA_LEVEL && y > p.ground && y <= p.ceiling && p.channel {
            Cell::Open
        } else {
            Cell::Blocked
        }
    };
    // Marcos idênticos em janelas sobrepostas. O empate depende da
    // coordenada absoluta, nunca de hash/ordem de chegada do chunk.
    let mut seeds = BTreeSet::new();
    for point in river_points_in(
        seed,
        (
            ox - HORIZON - 2,
            ox + width + HORIZON + 1,
            oz - HORIZON - 2,
            oz + width + HORIZON + 1,
        ),
    ) {
        let (x, z) = (point.x.floor() as i32, point.z.floor() as i32);
        if point.level < SEA_LEVEL as f32 {
            continue;
        }
        let mut best: Option<(f32, Point)> = None;
        for dz in -2..=2 {
            for dx in -2..=2 {
                let (tx, tz) = (x + dx, z + dz);
                let p = profile(tx, tz);
                if !p.channel || p.nominal_fall || p.ceiling <= p.ground.max(SEA_LEVEL) {
                    continue;
                }
                let candidate = (p.ceiling, tz, tx);
                let score = (tx as f32 + 0.5 - point.x).powi(2)
                    + (tz as f32 + 0.5 - point.z).powi(2)
                    + 0.5 * (p.ceiling as f32 - point.level).abs();
                if best.is_none_or(|(s, q)| score < s || (score == s && candidate < q)) {
                    best = Some((score, candidate));
                }
            }
        }
        if let Some((_, q)) = best.filter(|&(_, q)| sample(q) == Cell::Open) {
            seeds.insert(q);
        }
    }
    let mut current: BTreeMap<_, _> = seeds.iter().map(|&p| (p, SOURCE)).collect();
    let mut next = BTreeMap::<Point, u8>::new();
    let mut expanded = BTreeMap::<Point, u8>::new();
    let mut states = BTreeMap::<Point, u8>::new();
    for pass in 0..=HORIZON {
        if current.is_empty() {
            break;
        }
        while let Some((p @ (y, z, x), incoming)) = current.pop_last() {
            let how = if seeds.contains(&p) { SOURCE } else { incoming };
            let state = states.entry(p).or_default();
            *state = (*state).max(how);
            let last = expanded.entry(p).or_default();
            if *last >= how.min(SOURCE) {
                continue;
            }
            *last = how.min(SOURCE);
            let below = (y - 1, z, x);
            match sample(below) {
                Cell::Open => {
                    current.insert(below, FALL);
                }
                Cell::Support if pass < HORIZON => {
                    let strength = if how == FALL { 7 } else { how - 1 };
                    if strength == 0 {
                        continue;
                    }
                    for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        let adjacent = (y, z + dz, x + dx);
                        if sample(adjacent) == Cell::Open {
                            let entry = next.entry(adjacent).or_default();
                            *entry = (*entry).max(strength);
                        }
                    }
                }
                _ => {}
            }
        }
        std::mem::swap(&mut current, &mut next);
    }
    states.retain(|&(_, z, x), _| (ox..ox + width).contains(&x) && (oz..oz + width).contains(&z));
    Flow { states }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn fronteiras_e_custo_isolado() {
        let scenes = [
            (15519864123447623592, -23, -21),
            (7, 0, 0),
            (42, 3, 1),
            (20261212, -1, -1),
        ];
        let mut durations = Vec::new();
        let mut without_cache = Vec::new();
        let mut differences = 0;
        let mut worst = None;
        for (seed, tx, tz) in scenes {
            let (ox, oz) = ((tx - 1) * 16, (tz - 1) * 16);
            let reference = build_square(seed, ox, oz, 48).states;
            for dz in (0..3).rev() {
                for dx in (0..3).rev() {
                    let (x, z) = (ox + dx * 16, oz + dz * 16);
                    let expected = reference
                        .iter()
                        .filter(|&(&(.., wz, wx), _)| {
                            (x..x + 16).contains(&wx) && (z..z + 16).contains(&wz)
                        })
                        .map(|(&p, &state)| (p, state))
                        .collect::<BTreeMap<_, _>>();
                    CAP_CACHE.with(|c| c.borrow_mut().fill_with(|| None));
                    let t = Instant::now();
                    let cold = build(seed, x, z);
                    without_cache.push(t.elapsed().as_secs_f64() * 1000.0);
                    assert_eq!(cold.states, expected);
                    for _ in 0..5 {
                        let t = Instant::now();
                        let generated = build(seed, x, z);
                        let elapsed = t.elapsed().as_secs_f64() * 1000.0;
                        durations.push(elapsed);
                        if worst.is_none_or(|(prev, _, _, _)| elapsed > prev) {
                            worst = Some((elapsed, seed, x, z));
                        }
                        if generated.states != expected {
                            differences += 1;
                            if differences <= 8 {
                                let examples = expected
                                    .iter()
                                    .filter(|&(p, state)| generated.states.get(p) != Some(state))
                                    .take(3)
                                    .collect::<Vec<_>>();
                                println!("costura seed={seed} origem=({x},{z}) isolado={} conjunto={} exemplos={examples:?}",generated.states.len(),expected.len());
                            }
                        }
                    }
                }
            }
        }
        durations.sort_by(f64::total_cmp);
        println!(
            "solver isolado VM n={} p50={:.3} p95={:.3} max={worst:?} ms; diferencas={differences}",
            durations.len(),
            durations[durations.len() / 2],
            durations[durations.len() * 95 / 100]
        );
        without_cache.sort_by(f64::total_cmp);
        println!("cache de tetos: {} bytes fixos por worker, amostras frias={} p50={:.3} p95={:.3} max={:.3} ms",
            std::mem::size_of::<[Option<CapTile>; CAP_TILES]>(), without_cache.len(),
            without_cache[without_cache.len()/2], without_cache[without_cache.len()*95/100],
            without_cache[without_cache.len()-1]);
        assert_eq!(differences, 0);
    }
}
