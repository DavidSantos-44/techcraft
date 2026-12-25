//! Barco de carvalho, núcleo independente de janela e entrada.
use crate::{
    block::{fluid_height, is_water},
    chunk::{ChunkPos, WORLD_HEIGHT},
    fluid::flow_push,
    math::{Aabb, IVec3, Vec3},
    physics::PLAYER_HALF_WIDTH,
    vehicle::{self, blocked, body, finite, player_box},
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
const DAMAGE_PER_HIT_POINT: f32 = 10.0;
const BREAK_DAMAGE: f32 = 40.0;
const DAMAGE_DECAY_PER_SECOND: f32 = 20.0;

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
    damage: f32,
}

/// Um acerto só vira drop quando o casco realmente é removido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoatHit {
    Ignored,
    Hit,
    Broken(BoatRecord),
}

#[derive(Clone, Debug, Default)]
pub struct BoatFleet {
    boats: Vec<Boat>,
    ridden: Option<BoatId>,
    last_id: BoatId,
    #[cfg(feature="qa-lily-pad")]
    lily_contacts:Vec<IVec3>,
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
                damage: 0.0,
            })
            .collect();
        self.ridden = None;
        #[cfg(feature="qa-lily-pad")]
        self.lily_contacts.clear();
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
            damage: 0.0,
        });
        Some(id)
    }

    /// Primeiro casco atingido, sem mirar através de um bloco.
    pub fn target(&self, world: &World, eye: Vec3, dir: Vec3, reach: f32) -> Option<BoatId> {
        vehicle::target(
            world,
            eye,
            dir,
            reach,
            self.boats
                .iter()
                .map(|b| (b.record.id, b.record.pos, hull(b.record.pos))),
        )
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
        if self.ridden.is_some() || !vehicle::can_board(world, pos, player_pos, REACH) {
            return false;
        }
        self.ridden = Some(id);
        true
    }

    /// Tenta margens livres primeiro; depois água livre. Se não houver
    /// destino, continua a bordo em vez de colocar o jogador num sólido.
    pub fn disembark(&mut self, world: &World) -> Option<Vec3> {
        let id = self.ridden?;
        let yaw = self
            .boats
            .iter()
            .find(|boat| boat.record.id == id)?
            .record
            .yaw;
        self.disembark_facing(world, yaw)
    }

    pub fn disembark_facing(&mut self, world: &World, passenger_yaw: f32) -> Option<Vec3> {
        const HEIGHTS: &[f32] = &[0.0, -0.6, 0.6, 1.0];
        let center = self.rider_position()?;
        let prefer_dry = if passenger_yaw.is_finite() {
            let (sin, cos) = passenger_yaw.sin_cos();
            // Primeiro saia do casco na direção do jogador. Ajuste
            // pelo eixo dominante para livrar também o canto diagonal.
            let reach = (HALF_WIDTH + PLAYER_HALF_WIDTH + 0.001) / sin.abs().max(cos.abs());
            let (dx, dz) = (-sin * reach, -cos * reach);
            HEIGHTS.iter().find_map(|dy| {
                if !centered_dry_support(world, center + Vec3::new(dx, *dy, dz)) {
                    return None;
                }
                vehicle::dismount_toward(world, center, std::slice::from_ref(dy), [(dx, dz)], |_| false)
            })
        } else {
            None
        };
        let dest = prefer_dry.or_else(|| {
            vehicle::dismount(world, center, HEIGHTS, |p| water_surface(world, p).is_some())
        })?;
        self.ridden = None;
        Some(dest)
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

    /// Dano transitório do casco; não cria item nem muda BOT1.
    pub fn hit(&mut self, id: BoatId, points: f32, creative: bool) -> BoatHit {
        if self.ridden == Some(id) || (!creative && (!points.is_finite() || points <= 0.0)) {
            return BoatHit::Ignored;
        }
        let Some(index) = self.boats.iter().position(|b| b.record.id == id) else {
            return BoatHit::Ignored;
        };
        let damage = &mut self.boats[index].damage;
        *damage += points * DAMAGE_PER_HIT_POINT;
        if creative || *damage > BREAK_DAMAGE {
            BoatHit::Broken(self.boats.remove(index).record)
        } else {
            BoatHit::Hit
        }
    }

    /// Entrada local: wish.z positivo rema para frente e wish.x
    /// positivo vira à direita. Só o barco ocupado obedece. Barcos distantes e chunks ausentes permanecem congelados.
    pub fn tick(&mut self, world: &World, near: Vec3, wish: Vec3, dt: f32) {
        #[cfg(feature="qa-lily-pad")]
        self.lily_contacts.clear();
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
            if self.boats[i].damage > 0.0 {
                self.boats[i].damage =
                    (self.boats[i].damage - DAMAGE_DECAY_PER_SECOND * dt).max(0.0);
            }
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
                #[cfg(feature="qa-lily-pad")]
                crate::lily_pad::contacts(world,hull(boat.record.pos),&mut self.lily_contacts);
            }
            self.boats[i] = boat;
        }
    }

    #[cfg(feature="qa-lily-pad")]
    pub(crate) fn take_lily_contacts(&mut self)->Vec<IVec3>{
        let mut result=std::mem::take(&mut self.lily_contacts);
        result.sort_unstable_by_key(|p|(p.x,p.y,p.z));result.dedup();result
    }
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

/// A saída dirigida não usa um apoio que só toca a borda do corpo
/// (por exemplo o topo de uma parede lateral junto de um vão).
fn centered_dry_support(world: &World, pos: Vec3) -> bool {
    if water_surface(world, pos).is_some_and(|surface| surface > pos.y) {
        return false;
    }
    let cell = pos.block_pos();
    [cell, cell + IVec3::new(0, -1, 0)]
        .into_iter()
        .any(|p| {
            world.collision_boxes(p).into_iter().any(|shape| {
                let gap = pos.y - shape.max.y;
                (0.0..=0.20).contains(&gap)
                    && (shape.min.x..shape.max.x).contains(&pos.x)
                    && (shape.min.z..shape.max.z).contains(&pos.z)
            })
        })
}

fn water_surface(world: &World, pos: Vec3) -> Option<f32> {
    water_surface_cell(world, pos).map(|(_, height)| height)
}

fn water_surface_cell(world: &World, pos: Vec3) -> Option<(IVec3, f32)> {
    let mid = pos.block_pos();
    for dy in [1, 0, -1] {
        let p = IVec3::new(mid.x, mid.y + dy, mid.z);
        let block = world.get_block(p);
        if !world.is_resident(p) || !is_water(block) {
            continue;
        }
        let surface = p.y as f32 + fluid_height(block)?;
        if (surface - pos.y).abs() <= 1.05 {
            return Some((p, surface));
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
    let wet = water_surface_cell(world, p);
    let surface = wet.map(|(_, height)| height);
    let afloat = wet.is_some();
    let current = wet.map_or(Vec3::ZERO, |(cell, _)| {
        flow_push(world, Vec3::new(p.x, cell.y as f32, p.z))
    });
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
        #[cfg(not(feature="qa-lily-pad"))]
        let hull_blocked=blocked(world,hull(pos),true);
        #[cfg(feature="qa-lily-pad")]
        let hull_blocked=vehicle::blocked_boat_hull(world,hull(pos));
        if hull_blocked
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
