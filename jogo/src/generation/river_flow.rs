//! Candidato de geração de estados de água no canal, sem ticks nem relight.
//! Coordenadas absolutas, alcance horizontal de 7 por patamar e aporte
//! limitado pelo traçado hidrológico. Mar, lago e delta não são destinos.
use crate::{
    block::{fluid_block, BlockId, FluidKind},
    geography::{river_at, rivers_near, terrain_height, SEA_LEVEL},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
};

const HORIZON: i32 = 32;
const TILE: i32 = 64;
const SOURCE: u8 = 8;
const FALL: u8 = 9;
type Column = (i32, i32);
type Point = (i32, i32, i32); // y, z, x

#[derive(Clone, Copy)]
struct Profile {
    ground: i32,
    ceiling: i32,
    channel: bool,
    nominal_fall: bool,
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
    let inside = |x, z| {
        (ox - HORIZON..ox + 16 + HORIZON).contains(&x)
            && (oz - HORIZON..oz + 16 + HORIZON).contains(&z)
    };
    let cache = RefCell::new(HashMap::<Column, Profile>::new());
    let profile = |x, z| {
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
            channel,
            nominal_fall,
        };
        cache.borrow_mut().insert(key, p);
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
    let mut paths = BTreeMap::new();
    for tz in (oz - HORIZON - 2).div_euclid(TILE)..=(oz + 15 + HORIZON + 2).div_euclid(TILE) {
        for tx in (ox - HORIZON - 2).div_euclid(TILE)..=(ox + 15 + HORIZON + 2).div_euclid(TILE) {
            for p in rivers_near(seed, tx * TILE, tz * TILE) {
                paths.entry(p.id).or_insert(p);
            }
        }
    }
    let mut seeds = BTreeSet::new();
    for point in paths.values().flat_map(|r| &r.points) {
        let (x, z) = (point.x.floor() as i32, point.z.floor() as i32);
        if !inside(x, z) || point.level < SEA_LEVEL as f32 {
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
    states.retain(|&(_, z, x), _| (ox..ox + 16).contains(&x) && (oz..oz + 16).contains(&z));
    Flow { states }
}
