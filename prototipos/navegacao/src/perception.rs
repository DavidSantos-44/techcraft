//! Sensores do protótipo: candidatos espaciais, FOV, DDA limitado e sinais discretos.
use crate::world::{Aabb, Block, Vec3, World};
use std::collections::{HashMap, VecDeque};
use std::ops::Range;

pub const MAX_NEIGHBORS: usize = 8;
const MAX_CANDIDATES: usize = 128;
const MAX_BINS_RADIUS: i32 = 18;
const MAX_SIGNAL_EVENTS: usize = 512;
const MAX_RAYS: u8 = 16;
const MAX_DDA_CELLS: u16 = 192;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub id: u32,
    /// Posição do sensor/alvo; o chamador aplica a altura dos olhos.
    pub pos: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neighbor {
    pub sample: Sample,
    pub distance_sq: f32,
}

#[derive(Clone, Debug)]
pub struct Neighbors {
    entries: [Neighbor; MAX_NEIGHBORS],
    len: usize,
    pub scanned: usize,
    pub truncated: bool,
}

impl Default for Neighbors {
    fn default() -> Self {
        Self {
            entries: [Neighbor {
                sample: Sample {
                    id: 0,
                    pos: Vec3::new(0.0, 0.0, 0.0),
                },
                distance_sq: f32::INFINITY,
            }; MAX_NEIGHBORS],
            len: 0,
            scanned: 0,
            truncated: false,
        }
    }
}

impl Neighbors {
    pub fn as_slice(&self) -> &[Neighbor] {
        &self.entries[..self.len]
    }
    fn take(&mut self, n: Neighbor) {
        if self.len == MAX_NEIGHBORS {
            self.truncated = true;
        }
        let i = self.as_slice().partition_point(|old| {
            old.distance_sq < n.distance_sq
                || (old.distance_sq == n.distance_sq && old.sample.id < n.sample.id)
        });
        if i >= MAX_NEIGHBORS {
            return;
        }
        if self.len < MAX_NEIGHBORS {
            self.len += 1;
        }
        self.entries.copy_within(i..self.len - 1, i + 1);
        self.entries[i] = n;
    }
}

type Key = (i32, i32);
type Entry = (Key, Sample);

#[derive(Debug)]
pub struct SpatialHash {
    cell: f32,
    entries: Vec<Entry>,
    bins: HashMap<Key, Range<usize>>,
}

impl Default for SpatialHash {
    fn default() -> Self {
        Self::new(4.0)
    }
}

impl SpatialHash {
    pub fn new(cell: f32) -> Self {
        Self {
            cell: if cell.is_finite() {
                cell.clamp(1.0, 32.0)
            } else {
                4.0
            },
            entries: Vec::new(),
            bins: HashMap::new(),
        }
    }

    fn key(&self, p: Vec3) -> Key {
        (
            (p.x / self.cell).floor() as i32,
            (p.z / self.cell).floor() as i32,
        )
    }

    /// Colunas X/Z cruzam andares, mas a filtragem final mede distância em 3D.
    /// O resultado não depende da semente interna do HashMap nem da ordem dos IDs
    /// na entrada. O integrador deve entregar um único registro por ID.
    pub fn rebuild(&mut self, samples: &[Sample]) {
        self.entries.clear();
        self.bins.clear();
        for &sample in samples {
            if finite(sample.pos) {
                self.entries.push((self.key(sample.pos), sample));
            }
        }
        self.entries.sort_unstable_by_key(|&(cell, s)| (cell, s.id));
        let mut lo = 0;
        while lo < self.entries.len() {
            let key = self.entries[lo].0;
            let mut hi = lo + 1;
            while hi < self.entries.len() && self.entries[hi].0 == key {
                hi += 1;
            }
            self.bins.insert(key, lo..hi);
            lo = hi;
        }
    }

    pub fn neighbors(&self, id: u32, pos: Vec3, radius: f32) -> Neighbors {
        self.query(id, pos, radius, |_| true)
    }

    fn query(&self, id: u32, pos: Vec3, radius: f32, passes: impl Fn(Vec3) -> bool) -> Neighbors {
        let mut out = Neighbors::default();
        if !radius.is_finite() || radius <= 0.0 || !finite(pos) {
            return out;
        }
        let mut rings = (radius / self.cell).ceil() as i32;
        if rings > MAX_BINS_RADIUS {
            out.truncated = true;
            rings = MAX_BINS_RADIUS;
        }
        let (x, z) = self.key(pos);
        let sample_radius_sq = radius * radius;
        let scan = |dx: i32, dz: i32, out: &mut Neighbors| {
            let key = (x.saturating_add(dx), z.saturating_add(dz));
            for &(_, s) in self
                .bins
                .get(&key)
                .into_iter()
                .flat_map(|r| &self.entries[r.clone()])
            {
                if s.id == id {
                    continue;
                }
                if out.scanned >= MAX_CANDIDATES {
                    out.truncated = true;
                    return false;
                }
                out.scanned += 1;
                let d = s.pos - pos;
                let distance_sq = dot(d, d);
                if distance_sq <= sample_radius_sq && passes(d) {
                    out.take(Neighbor {
                        sample: s,
                        distance_sq,
                    });
                }
            }
            true
        };
        if !scan(0, 0, &mut out) {
            return out;
        }
        // Sondas em anéis: células próximas primeiro. Nenhuma iteração pela hash.
        for r in 1..=rings {
            for dx in -r..=r {
                if !scan(dx, -r, &mut out) || !scan(dx, r, &mut out) {
                    return out;
                }
            }
            for dz in (-r + 1)..r {
                if !scan(-r, dz, &mut out) || !scan(r, dz, &mut out) {
                    return out;
                }
            }
        }
        out
    }

    /// Estimativa do payload reservado; metadados e allocator da hash não inclusos.
    pub fn reserved_bytes(&self) -> usize {
        self.entries.capacity() * std::mem::size_of::<Entry>()
            + self.bins.capacity() * std::mem::size_of::<(Key, Range<usize>)>()
    }
}

fn finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}
fn dot(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ray {
    Clear,
    Blocked,
    BudgetExceeded,
}

fn intersects(o: [f32; 3], d: [f32; 3], bounds: Aabb) -> bool {
    let min = [bounds.min.x, bounds.min.y, bounds.min.z];
    let max = [bounds.max.x, bounds.max.y, bounds.max.z];
    let (mut lo, mut hi) = (0.00001_f32, 0.99999_f32);
    for i in 0..3 {
        if d[i] == 0.0 {
            if o[i] < min[i] || o[i] > max[i] {
                return false;
            }
            continue;
        }
        let a = (min[i] - o[i]) / d[i];
        let b = (max[i] - o[i]) / d[i];
        lo = lo.max(a.min(b));
        hi = hi.min(a.max(b));
        if hi < lo {
            return false;
        }
    }
    true
}

pub fn ray(world: &World, a: Vec3, b: Vec3, max_cells: u16) -> Ray {
    if !finite(a) || !finite(b) || max_cells == 0 {
        return Ray::BudgetExceeded;
    }
    let delta = b - a;
    if !finite(delta) {
        return Ray::BudgetExceeded;
    }
    let o = [a.x, a.y, a.z];
    let d = [delta.x, delta.y, delta.z];
    let mut cell = o.map(|x| x.floor() as i32);
    let step = d.map(|x| {
        if x > 0.0 {
            1
        } else if x < 0.0 {
            -1
        } else {
            0
        }
    });
    let dt = d.map(|x| {
        if x == 0.0 {
            f32::INFINITY
        } else {
            x.abs().recip()
        }
    });
    let mut next: [f32; 3] = std::array::from_fn(|j| {
        if step[j] == 0 {
            f32::INFINITY
        } else {
            let edge = cell[j] as f32 + if step[j] > 0 { 1.0 } else { 0.0 };
            (edge - o[j]) / d[j]
        }
    });
    let mut remaining = max_cells.min(MAX_DDA_CELLS);
    let mut visit = |c: [i32; 3]| {
        if remaining == 0 {
            return Ray::BudgetExceeded;
        }
        remaining -= 1;
        let [x, y, z] = c;
        let obstructs = |y| {
            world
                .shapes(x, y, z)
                .into_iter()
                .flatten()
                .any(|shape| intersects(o, d, shape))
        };
        if obstructs(y)
            || (world.block(x, y.saturating_sub(1), z) == Block::Fence
                && obstructs(y.saturating_sub(1)))
        {
            Ray::Blocked
        } else {
            Ray::Clear
        }
    };
    match visit(cell) {
        Ray::Clear => {}
        result => return result,
    }
    loop {
        let crossing = next[0].min(next[1]).min(next[2]);
        if crossing >= 1.0 {
            return Ray::Clear;
        }
        let mut tied = 0_u8;
        for (j, &t) in next.iter().enumerate() {
            if (t - crossing).abs() <= 1e-6 {
                tied |= 1 << j;
            }
        }
        if tied == 0 {
            return Ray::BudgetExceeded;
        }
        // Supercover nos empates: enumera todas as células que tocam a quina.
        for subset in 1..=tied {
            if subset & !tied != 0 {
                continue;
            }
            let candidate = std::array::from_fn(|j| {
                if subset & (1 << j) != 0 {
                    cell[j].saturating_add(step[j])
                } else {
                    cell[j]
                }
            });
            match visit(candidate) {
                Ray::Clear => {}
                result => return result,
            }
        }
        for j in 0..3 {
            if tied & (1 << j) != 0 {
                cell[j] = cell[j].saturating_add(step[j]);
                next[j] += dt[j];
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sensor {
    pub range: f32,
    /// Cosseno da metade do FOV.
    pub fov_cos: f32,
    pub max_rays: u8,
    pub max_cells: u16,
}

impl Default for Sensor {
    fn default() -> Self {
        Self {
            range: 18.0,
            fov_cos: -0.342,
            max_rays: 4,
            max_cells: 56,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Vision {
    seen: Neighbors,
    pub rays: u8,
    pub exhausted: bool,
}

impl Vision {
    pub fn as_slice(&self) -> &[Neighbor] {
        self.seen.as_slice()
    }
}

impl Sensor {
    pub fn vision(
        &self,
        world: &World,
        index: &SpatialHash,
        observer: Sample,
        forward: Vec3,
    ) -> Vision {
        let axis = dot(forward, forward).sqrt();
        let cos = self.fov_cos.clamp(-1.0, 1.0);
        let candidates = index.query(observer.id, observer.pos, self.range, |d| {
            axis <= 1e-6 || dot(d, forward) >= axis * dot(d, d).sqrt() * cos
        });
        let mut out = Vision {
            exhausted: candidates.truncated,
            ..Vision::default()
        };
        for &n in candidates.as_slice() {
            if out.rays >= self.max_rays.min(MAX_RAYS) {
                out.exhausted = true;
                break;
            }
            out.rays += 1;
            match ray(world, observer.pos, n.sample.pos, self.max_cells) {
                Ray::Clear => out.seen.take(n),
                Ray::Blocked => {}
                Ray::BudgetExceeded => out.exhausted = true,
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Signal {
    pub source: u32,
    pub pos: Vec3,
    pub radius: f32,
    pub strength: f32,
    pub expires: u64,
}

#[derive(Debug, Default)]
pub struct Signals {
    sound: VecDeque<Signal>,
    scent: VecDeque<Signal>,
}

impl Signals {
    fn emit(queue: &mut VecDeque<Signal>, signal: Signal) {
        if !finite(signal.pos)
            || !signal.radius.is_finite()
            || !signal.strength.is_finite()
            || signal.radius <= 0.0
            || signal.strength <= 0.0
        {
            return;
        }
        if queue.len() == MAX_SIGNAL_EVENTS {
            queue.pop_front();
        }
        queue.push_back(signal);
    }
    pub fn emit_sound(&mut self, signal: Signal) {
        Self::emit(&mut self.sound, signal);
    }
    pub fn leave_scent(&mut self, signal: Signal) {
        Self::emit(&mut self.scent, signal);
    }
    pub fn prune(&mut self, tick: u64) {
        self.sound.retain(|s| tick < s.expires);
        self.scent.retain(|s| tick < s.expires);
    }
    pub fn strongest_sound(&self, observer: Sample, tick: u64) -> Option<Signal> {
        Self::strongest(&self.sound, observer, tick)
    }
    pub fn strongest_scent(&self, observer: Sample, tick: u64) -> Option<Signal> {
        Self::strongest(&self.scent, observer, tick)
    }
    fn strongest(queue: &VecDeque<Signal>, observer: Sample, tick: u64) -> Option<Signal> {
        let mut best = None;
        let mut best_score = 0.0;
        for &s in queue.iter().rev() {
            if s.source == observer.id || tick >= s.expires {
                continue;
            }
            let d = s.pos - observer.pos;
            let score = s.strength * (1.0 - dot(d, d).sqrt() / s.radius);
            if score > best_score {
                best_score = score;
                best = Some(s);
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: u32, x: f32, y: f32, z: f32) -> Sample {
        Sample {
            id,
            pos: Vec3::new(x, y, z),
        }
    }

    #[test]
    fn hash_bounds_floors_ties_capacity_and_removal() {
        let observer = sample(0, -1.0, 10.0, -1.0);
        let mut samples = (1..=200)
            .rev()
            .map(|id| sample(id, -1.1, 10.0, -1.0))
            .collect::<Vec<_>>();
        samples.push(sample(201, -1.0, 1.0, -1.0));
        let mut hash = SpatialHash::default();
        hash.rebuild(&samples);
        let a = hash.neighbors(0, observer.pos, 3.0);
        assert_eq!(a.scanned, 128);
        assert!(a.truncated);
        assert_eq!(
            a.as_slice().iter().map(|n| n.sample.id).collect::<Vec<_>>(),
            (1..=8).collect::<Vec<_>>()
        );
        samples.reverse();
        hash.rebuild(&samples);
        assert_eq!(
            a.as_slice(),
            hash.neighbors(0, observer.pos, 3.0).as_slice()
        );
        hash.rebuild(&samples[1..2]);
        assert_eq!(hash.neighbors(0, observer.pos, 3.0).as_slice().len(), 1);
        hash.rebuild(&samples[..1]);
        assert!(hash.neighbors(0, observer.pos, 3.0).as_slice().is_empty());
    }

    #[test]
    fn dda_distinguishes_partial_blocks_fence_extension_corner_and_budget() {
        let mut world = World::flat(8, 8);
        world.set(2, 1, 2, Block::Slab);
        let a = Vec3::new(0.5, 1.75, 2.5);
        let b = Vec3::new(5.5, 1.75, 2.5);
        assert_eq!(ray(&world, a, b, 12), Ray::Clear);
        assert_eq!(ray(&world, a, b, 2), Ray::BudgetExceeded);
        assert_eq!(
            ray(
                &world,
                Vec3::new(0.5, 1.25, 2.5),
                Vec3::new(5.5, 1.25, 2.5),
                12
            ),
            Ray::Blocked
        );
        world.set(2, 1, 2, Block::Fence);
        assert_eq!(
            ray(
                &world,
                Vec3::new(0.5, 2.25, 2.5),
                Vec3::new(5.5, 2.25, 2.5),
                12
            ),
            Ray::Blocked
        );
        let mut corner = World::flat(8, 8);
        corner.set(0, 1, 1, Block::Solid);
        assert_eq!(
            ray(
                &corner,
                Vec3::new(0.5, 1.5, 0.5),
                Vec3::new(3.5, 1.5, 3.5),
                24
            ),
            Ray::Blocked
        );
    }

    #[test]
    fn vision_discards_rear_candidates_before_casting_and_caps_rays() {
        let mut world = World::flat(8, 8);
        let observer = sample(0, 2.5, 1.5, 2.5);
        let aimed = Vec3::new(1.0, 0.0, 0.0);
        let mut hash = SpatialHash::default();
        let behind = sample(1, 1.5, 1.5, 2.5);
        let near = sample(2, 4.5, 1.5, 2.5);
        let far = sample(3, 6.5, 1.5, 3.5);
        hash.rebuild(&[behind, near, far]);
        let cfg = Sensor {
            fov_cos: 0.7,
            max_rays: 1,
            ..Sensor::default()
        };
        let first = cfg.vision(&world, &hash, observer, aimed);
        assert_eq!(first.rays, 1);
        assert_eq!(first.as_slice()[0].sample.id, near.id);
        assert!(first.exhausted);
        world.set(3, 1, 2, Block::Solid);
        let obstructed = cfg.vision(&world, &hash, observer, aimed);
        assert_eq!(obstructed.rays, 1);
        assert!(obstructed.as_slice().is_empty() && obstructed.exhausted);
    }

    #[test]
    fn sound_and_scent_filter_radius_source_and_expire() {
        let a = sample(0, 0.0, 0.0, 0.0);
        let mut signals = Signals::default();
        let near = Signal {
            source: 1,
            pos: Vec3::new(1.0, 0.0, 0.0),
            radius: 4.0,
            strength: 2.0,
            expires: 4,
        };
        signals.emit_sound(near);
        signals.leave_scent(Signal {
            source: 2,
            expires: 70,
            ..near
        });
        signals.emit_sound(Signal {
            source: 3,
            radius: 0.8,
            strength: 999.0,
            ..near
        });
        signals.emit_sound(Signal {
            source: 0,
            strength: 999.0,
            ..near
        });
        assert_eq!(signals.strongest_sound(a, 3).map(|s| s.source), Some(1));
        assert!(signals.strongest_sound(a, 4).is_none());
        assert_eq!(signals.strongest_scent(a, 69).map(|s| s.source), Some(2));
        signals.prune(70);
        assert!(signals.sound.is_empty() && signals.scent.is_empty());
    }
}
