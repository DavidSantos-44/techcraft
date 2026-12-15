//! Barco de carvalho, núcleo independente de janela e entrada.
use crate::{
    block::{fluid_height, is_lava, is_water},
    chunk::{ChunkPos, WORLD_HEIGHT},
    fluid::flow_push,
    math::{Aabb, IVec3, Vec3},
    physics::{PLAYER_HALF_WIDTH, PLAYER_HEIGHT},
    world::World,
};

pub const MAX_BOATS: usize = 256;
pub const MAX_PLACED_PER_CHUNK: usize = 8;
pub const HALF_WIDTH: f32 = 0.6875;
pub const HEIGHT: f32 = 0.5625;
pub const SEAT_HEIGHT: f32 = 0.30;
const DRAFT: f32 = 0.16;
const REACH: f32 = 4.0;
const ACTIVE_RADIUS: f32 = 48.0;
const MAX_COORD: f32 = 30_000_000.0;
const MAX_STEP: f32 = 0.025;

pub type BoatId = u32;

/// Posição dentro da célula de água atingida, inclusive em correnteza.
pub fn water_target(world: &World, eye: Vec3, dir: Vec3, reach: f32) -> Option<Vec3> {
    if !finite(eye) || !finite(dir) || !reach.is_finite() || reach <= 0.0 || dir.length() < 1e-5 {
        return None;
    }
    let reach = reach.min(6.0);
    let dir = dir.normalized();
    let wall = crate::raycast::raycast_collision(world, eye, dir, reach)
        .map_or(reach + 1e-4, |hit| hit.distance);
    let hit = crate::raycast::raycast_fluid_surface(world, eye, dir, reach)?;
    if hit.distance >= wall || !is_water(hit.id) {
        return None;
    }
    let p = eye + dir * hit.distance;
    let bx = hit.block.x as f32;
    let bz = hit.block.z as f32;
    Some(Vec3::new(
        p.x.clamp(bx + 0.0001, bx + 0.9999),
        hit.block.y as f32 + fluid_height(hit.id)?,
        p.z.clamp(bz + 0.0001, bz + 0.9999),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoatArchiveError {
    TooMany,
    Invalid,
    DuplicateId,
}

pub fn validate_records(records: &[BoatRecord]) -> Result<(), BoatArchiveError> {
    if records.len() > MAX_BOATS {
        return Err(BoatArchiveError::TooMany);
    }
    for (i, row) in records.iter().enumerate() {
        if !row.is_valid() {
            return Err(BoatArchiveError::Invalid);
        }
        if records[..i].iter().any(|other| other.id == row.id) {
            return Err(BoatArchiveError::DuplicateId);
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoatRecord {
    pub id: BoatId,
    pub pos: Vec3,
    pub yaw: f32,
}

impl BoatRecord {
    pub fn is_valid(self) -> bool {
        self.id != 0
            && finite(self.pos)
            && self.yaw.is_finite()
            && self.yaw.abs() <= std::f32::consts::TAU
            && self.pos.x.abs() <= MAX_COORD
            && self.pos.z.abs() <= MAX_COORD
            && (0.0..WORLD_HEIGHT as f32).contains(&self.pos.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boat {
    pub record: BoatRecord,
    pub vel: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct BoatFleet {
    boats: Vec<Boat>,
    ridden: Option<BoatId>,
    last_id: BoatId,
}

impl BoatFleet {
    pub fn boats(&self) -> &[Boat] {
        &self.boats
    }

    pub fn records(&self) -> impl ExactSizeIterator<Item = BoatRecord> + '_ {
        self.boats.iter().map(|b| b.record)
    }

    /// Toda validação ocorre antes de substituir a coleção atual.
    pub fn restore(&mut self, records: &[BoatRecord]) -> bool {
        if validate_records(records).is_err() {
            return false;
        }
        self.last_id = records.iter().map(|row| row.id).max().unwrap_or(0);
        self.boats = records
            .iter()
            .copied()
            .map(|record| Boat {
                record,
                vel: Vec3::ZERO,
            })
            .collect();
        self.ridden = None;
        true
    }

    pub fn place(&mut self, world: &World, aim: Vec3, yaw: f32) -> Option<BoatId> {
        if !finite(aim)
            || !yaw.is_finite()
            || self.boats.len() >= MAX_BOATS
            || !world.is_resident(aim.block_pos())
        {
            return None;
        }
        let pos = Vec3::new(aim.x, water_surface(world, aim)? - DRAFT, aim.z);
        let chunk = chunk_at(pos);
        if self
            .boats
            .iter()
            .filter(|b| chunk_at(b.record.pos) == chunk)
            .count()
            >= MAX_PLACED_PER_CHUNK
            || blocked(world, hull(pos), true)
            || self
                .boats
                .iter()
                .any(|b| hull(pos).intersects(hull(b.record.pos)))
        {
            return None;
        }
        let mut id = self.last_id;
        loop {
            id = id.wrapping_add(1).max(1);
            if !self.boats.iter().any(|b| b.record.id == id) {
                break;
            }
        }
        let record = BoatRecord {
            id,
            pos,
            yaw: yaw.rem_euclid(std::f32::consts::TAU),
        };
        if !record.is_valid() {
            return None;
        }
        self.last_id = id;
        self.boats.push(Boat {
            record,
            vel: Vec3::ZERO,
        });
        Some(id)
    }

    /// Primeiro casco atingido, sem mirar através de um bloco.
    pub fn target(&self, world: &World, eye: Vec3, dir: Vec3, reach: f32) -> Option<BoatId> {
        if !finite(eye) || !finite(dir) || !reach.is_finite() || reach <= 0.0 || dir.length() < 1e-5
        {
            return None;
        }
        let dir = dir.normalized();
        let reach = reach.min(6.0);
        let wall = crate::raycast::raycast_collision(world, eye, dir, reach)
            .map_or(reach, |hit| hit.distance);
        self.boats
            .iter()
            .filter(|b| world.is_resident(b.record.pos.block_pos()))
            .filter_map(|b| {
                crate::endgame::ray_hit_aabb(hull(b.record.pos), eye, dir, wall)
                    .filter(|d| *d < wall)
                    .map(|distance| (distance, b.record.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, id)| id)
    }

    pub fn ridden(&self) -> Option<BoatId> {
        self.ridden
    }

    pub fn rider_position(&self) -> Option<Vec3> {
        let id = self.ridden?;
        self.boats
            .iter()
            .find(|b| b.record.id == id)
            .map(|b| seat(b.record.pos))
    }

    pub fn board(&mut self, world: &World, id: BoatId, player_pos: Vec3) -> bool {
        let Some(boat) = self.boats.iter().find(|b| b.record.id == id) else {
            return false;
        };
        let pos = seat(boat.record.pos);
        if self.ridden.is_some()
            || !finite(player_pos)
            || (player_pos - pos).length() > REACH
            || blocked(world, player_box(pos), true)
        {
            return false;
        }
        let from = player_pos + Vec3::new(0.0, crate::physics::EYE_HEIGHT, 0.0);
        let delta = pos - from;
        let dist = delta.length();
        if dist > 1e-5
            && crate::raycast::raycast_collision(world, from, delta.normalized(), dist)
                .is_some_and(|h| h.distance < dist - 1e-4)
        {
            return false;
        }
        self.ridden = Some(id);
        true
    }

    /// Tenta margens livres primeiro; depois água livre. Se não houver
    /// destino, continua a bordo em vez de colocar o jogador num sólido.
    pub fn disembark(&mut self, world: &World) -> Option<Vec3> {
        let center = self.rider_position()?;
        let mut water = None;
        for dy in [0.0, -0.6, 0.6, 1.0] {
            for (dx, dz) in [(1.2, 0.0), (-1.2, 0.0), (0.0, 1.2), (0.0, -1.2)] {
                let test = center + Vec3::new(dx, dy, dz);
                let aabb = player_box(test);
                let path_from = center + Vec3::new(0.0, dy.max(0.0), 0.0);
                let path_to = Vec3::new(test.x, path_from.y, test.z);
                if blocked(world, aabb, true)
                    || (1..=4).any(|i| {
                        blocked(
                            world,
                            player_box(center + (path_from - center) * (i as f32 / 4.0)),
                            true,
                        )
                    })
                    || (1..=4).any(|i| {
                        blocked(
                            world,
                            player_box(path_from + (path_to - path_from) * (i as f32 / 4.0)),
                            true,
                        )
                    })
                {
                    continue;
                }
                let foot = Aabb {
                    min: aabb.min + Vec3::new(0., -0.20, 0.),
                    max: Vec3::new(aabb.max.x, aabb.min.y, aabb.max.z),
                };
                if blocked(world, foot, false) {
                    self.ridden = None;
                    return Some(test);
                }
                if water.is_none() && water_surface(world, test).is_some() {
                    water = Some(test);
                }
            }
        }
        if water.is_some() {
            self.ridden = None;
        }
        water
    }

    pub fn detach(&mut self) {
        self.ridden = None;
    }

    /// Remoção por chamada explícita da casca; nunca dá item duas vezes.
    pub fn remove(&mut self, id: BoatId) -> Option<BoatRecord> {
        if self.ridden == Some(id) {
            return None;
        }
        let index = self.boats.iter().position(|b| b.record.id == id)?;
        Some(self.boats.remove(index).record)
    }

    /// Entrada local: wish.z positivo rema para frente e wish.x
    /// positivo vira à direita. Só o barco ocupado obedece. Barcos distantes e chunks ausentes permanecem congelados.
    pub fn tick(&mut self, world: &World, near: Vec3, wish: Vec3, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 || !finite(near) {
            return;
        }
        let dt = dt.min(0.10);
        let steps = (dt / MAX_STEP).ceil() as u32;
        let step = dt / steps as f32;
        let wish = if finite(wish) {
            Vec3::new(wish.x.clamp(-1., 1.), 0., wish.z.clamp(-1., 1.))
        } else {
            Vec3::ZERO
        };
        for i in 0..self.boats.len() {
            let boat = self.boats[i];
            let occupied = self.ridden == Some(boat.record.id);
            let delta = boat.record.pos - near;
            if (!occupied && delta.x * delta.x + delta.z * delta.z > ACTIVE_RADIUS * ACTIVE_RADIUS)
                || !world.is_resident(boat.record.pos.block_pos())
            {
                continue;
            }
            let move_wish = if occupied { wish } else { Vec3::ZERO };
            let mut boat = boat;
            for _ in 0..steps {
                step_boat(world, &mut boat, occupied, move_wish, step, |test| {
                    self.boats.iter().enumerate().any(|(index, other)| {
                        index != i && hull(other.record.pos).intersects(hull(test))
                    })
                });
            }
            self.boats[i] = boat;
        }
    }
}

fn finite(p: Vec3) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}
fn chunk_at(p: Vec3) -> ChunkPos {
    let cell = p.block_pos();
    ChunkPos::from_world(cell.x, cell.z)
}
fn seat(p: Vec3) -> Vec3 {
    p + Vec3::new(0., SEAT_HEIGHT, 0.)
}
fn hull(pos: Vec3) -> Aabb {
    body(pos, HALF_WIDTH, HEIGHT)
}
fn player_box(pos: Vec3) -> Aabb {
    body(pos, PLAYER_HALF_WIDTH, PLAYER_HEIGHT)
}
fn body(pos: Vec3, half: f32, height: f32) -> Aabb {
    Aabb {
        min: pos - Vec3::new(half, 0., half),
        max: pos + Vec3::new(half, height, half),
    }
}

fn blocked(world: &World, bounds: Aabb, lava: bool) -> bool {
    let min = bounds.min.block_pos();
    let max = (bounds.max - Vec3::new(1e-5, 1e-5, 1e-5)).block_pos();
    for z in min.z..=max.z {
        for x in min.x..=max.x {
            for y in min.y..=max.y {
                let pos = IVec3::new(x, y, z);
                if !world.is_resident(pos)
                    || (lava && is_lava(world.get_block(pos)))
                    || world
                        .collision_boxes(pos)
                        .into_iter()
                        .any(|b| b.intersects(bounds))
                {
                    return true;
                }
            }
        }
    }
    false
}

fn water_surface(world: &World, pos: Vec3) -> Option<f32> {
    let mid = pos.block_pos();
    for dy in [1, 0, -1] {
        let p = IVec3::new(mid.x, mid.y + dy, mid.z);
        let block = world.get_block(p);
        if !world.is_resident(p) || !is_water(block) {
            continue;
        }
        let surface = p.y as f32 + fluid_height(block)?;
        if (surface - pos.y).abs() <= 1.05 {
            return Some(surface);
        }
    }
    None
}

fn step_boat(
    world: &World,
    boat: &mut Boat,
    occupied: bool,
    wish: Vec3,
    dt: f32,
    entity_blocked: impl Fn(Vec3) -> bool,
) {
    let p = boat.record.pos;
    let surface = water_surface(world, p);
    let afloat = surface.is_some();
    let current = if afloat {
        flow_push(world, p - Vec3::new(0., 0.40, 0.))
    } else {
        Vec3::ZERO
    };
    let speed = if afloat { 7.8 } else { 0.8 };
    let drag = if afloat { 3.0 } else { 11.0 };
    if wish.x != 0.0 {
        boat.record.yaw = (boat.record.yaw - wish.x * 2.25 * dt).rem_euclid(std::f32::consts::TAU);
    }
    let throttle = if wish.z >= 0.0 { wish.z } else { wish.z * 0.45 };
    let (sin, cos) = boat.record.yaw.sin_cos();
    boat.vel.x += (-sin * throttle * speed + current.x - boat.vel.x) * dt * drag;
    boat.vel.z += (-cos * throttle * speed + current.z - boat.vel.z) * dt * drag;
    boat.vel.y = if let Some(surface) = surface {
        ((surface - DRAFT - p.y) * 9.0).clamp(-4.0, 4.0)
    } else {
        (boat.vel.y - 14. * dt).max(-9.0)
    };
    for axis in 0..3 {
        let mut pos = boat.record.pos;
        match axis {
            0 => pos.x += boat.vel.x * dt,
            1 => pos.z += boat.vel.z * dt,
            _ => pos.y += boat.vel.y * dt,
        }
        if pos == boat.record.pos {
            continue;
        }
        if blocked(world, hull(pos), true)
            || (occupied && blocked(world, player_box(seat(pos)), true))
            || entity_blocked(pos)
        {
            match axis {
                0 => boat.vel.x = 0.,
                1 => boat.vel.z = 0.,
                _ => boat.vel.y = 0.,
            }
        } else {
            boat.record.pos = pos;
        }
    }
}
