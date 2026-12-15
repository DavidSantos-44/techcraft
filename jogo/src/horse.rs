//! Montaria terrestre: núcleo independente da apresentação.
use crate::{
    biome::{biome_at, Biome},
    block::GRASS,
    chunk::ChunkPos,
    dimension::Dimension,
    math::{IVec3, Vec3},
    vehicle,
    world::World,
};
use std::collections::HashSet;

pub const CAP: usize = 1024;
pub type HorseId = u32;
const HALF: f32 = 0.69;
const HEIGHT: f32 = 1.60;
const SEAT: f32 = 1.52;
const GRAVITY: f32 = 22.;
const STEP: f32 = 0.0125;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorseRecord {
    pub id: HorseId,
    pub pos: Vec3,
    pub yaw: f32,
    pub temper: u8,
    pub tamed: bool,
    pub saddled: bool,
    pub health: u8,
}

pub fn validate_records(rows: &[HorseRecord]) -> bool {
    let mut ids = HashSet::new();
    rows.len() <= CAP
        && rows.iter().all(|r| {
            r.id != 0
                && ids.insert(r.id)
                && vehicle::finite(r.pos)
                && r.pos.x.abs() <= 30_000_000.
                && r.pos.z.abs() <= 30_000_000.
                && (0.0..256.).contains(&r.pos.y)
                && r.yaw.is_finite()
                && r.health <= 30
                && r.temper <= 100
                && (!r.saddled || r.tamed)
        })
}

#[derive(Default)]
pub struct HorseFleet {
    rows: Vec<HorseRecord>,
    ridden: Option<HorseId>,
    timer: f32,
    jump_charge: f32,
    jump_was_held: bool,
    vy: f32,
    seed: u64,
    phase: f32,
    stride: f32,
    wander_clock: f32,
    wander_epoch: u64,
    wander_cursor: usize,
    // Apenas os até oito cavalos que realmente andaram na rodada.
    wander_moved: [HorseId; 8],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RidingInput {
    pub forward: f32,
    pub side: f32,
    pub yaw: f32,
    pub jump: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RidingEvent {
    None,
    Tamed,
    Bucked(Vec3),
}

/// Mojang documenta trigo, açúcar e maçã para cura e os dourados
/// para reprodução: https://www.minecraft.net/en-us/article/mob-menagerie--horse
/// Doses clássicas de referência; sem simulação comparativa no Java.
fn food(item: crate::item::ItemId) -> Option<(u8, u8)> {
    use crate::item::*;
    match item {
        ITEM_SUGAR => Some((1, 3)),
        ITEM_WHEAT => Some((2, 3)),
        ITEM_APPLE => Some((3, 3)),
        ITEM_GOLDEN_CARROT => Some((4, 5)),
        ITEM_GOLDEN_APPLE => Some((10, 10)),
        _ => None,
    }
}

fn health_limit(id: HorseId) -> u8 {
    15 + (mix(u64::from(id) ^ 0x41) % 16) as u8
}

fn mix(mut n: u64) -> u64 {
    n ^= n >> 30;
    n = n.wrapping_mul(0xbf58476d1ce4e5b9);
    n ^= n >> 27;
    n = n.wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
fn seat(pos: Vec3) -> Vec3 {
    pos + Vec3::new(0., SEAT, 0.)
}
fn blocked(world: &World, p: Vec3) -> bool {
    vehicle::blocked(world, vehicle::body(p, HALF, HEIGHT), true)
        || vehicle::blocked(world, vehicle::player_box(seat(p)), true)
}
fn grounded(world: &World, p: Vec3) -> bool {
    world.is_resident(p.block_pos())
        && vehicle::blocked(
            world,
            vehicle::body(p - Vec3::new(0., 0.03, 0.), HALF, HEIGHT),
            false,
        )
}
fn exit(world: &World, p: Vec3) -> Option<Vec3> {
    vehicle::dismount(
        world,
        seat(p),
        &[-SEAT, 0.5 - SEAT, 1. - SEAT, -0.5 - SEAT, -1. - SEAT],
        |_| false,
    )
}

/// Candidato puro e barato; a residência e apoio são conferidos na chegada.
pub fn spawn_site(seed: u64, chunk: ChunkPos) -> Option<(i32, i32)> {
    let h = mix(seed ^ (chunk.x as u32 as u64) << 32 ^ chunk.z as u32 as u64);
    if h % 18 != 0 {
        return None;
    }
    let x = chunk.x * 16 + 5 + ((h >> 8) % 6) as i32;
    let z = chunk.z * 16 + 5 + ((h >> 16) % 6) as i32;
    matches!(biome_at(seed, x, z), Biome::Plains | Biome::Savanna).then_some((x, z))
}

impl HorseFleet {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }
    pub fn records(&self) -> &[HorseRecord] {
        &self.rows
    }
    pub fn ridden(&self) -> Option<HorseId> {
        self.ridden
    }
    pub fn rider_position(&self) -> Option<Vec3> {
        let id = self.ridden?;
        self.rows
            .iter()
            .find(|h| h.id == id && h.health > 0)
            .map(|h| seat(h.pos))
    }
    pub fn restore(&mut self, rows: &[HorseRecord]) -> bool {
        if !validate_records(rows) {
            return false;
        }
        self.rows = rows.to_vec();
        self.wander_clock = 0.;
        self.wander_epoch = 0;
        self.wander_cursor = 0;
        self.wander_moved = [0; 8];
        self.detach();
        true
    }
    pub fn accepts_food(item: crate::item::ItemId) -> bool {
        food(item).is_some()
    }

    /// true apenas se um efeito foi aplicado; permite consumir uma unidade.
    pub fn feed(&mut self, id: HorseId, item: crate::item::ItemId) -> bool {
        let Some((heal, temper)) = food(item) else {
            return false;
        };
        if self.ridden == Some(id) {
            return false;
        }
        let Some(h) = self.rows.iter_mut().find(|h| h.id == id && h.health > 0) else {
            return false;
        };
        let next_hp = h
            .health
            .saturating_add(heal)
            .min(health_limit(id))
            .max(h.health);
        let next_temper = if h.tamed {
            h.temper
        } else {
            h.temper.saturating_add(temper).min(100)
        };
        let changed = next_hp != h.health || next_temper != h.temper;
        h.health = next_hp;
        h.temper = next_temper;
        changed
    }

    /// No máximo oito registros e uma rodada por frame, a 8 Hz.
    /// Nada de terminar trabalho acumulado após pausa/queda de FPS.
    pub fn wander_near(&mut self, world: &World, player: Vec3, dt: f32) -> usize {
        if self.rows.is_empty() || !dt.is_finite() || dt <= 0. || !vehicle::finite(player) {
            return 0;
        }
        self.wander_clock += dt.min(0.125);
        if self.wander_clock < 0.125 {
            return 0;
        }
        self.wander_clock -= 0.125;
        self.wander_epoch = self.wander_epoch.wrapping_add(1);
        self.wander_moved = [0; 8];
        let mut moved = 0;
        for _ in 0..self.rows.len().min(8) {
            let i = self.wander_cursor % self.rows.len();
            self.wander_cursor = (i + 1) % self.rows.len();
            let h = &mut self.rows[i];
            if h.health == 0
                || self.ridden == Some(h.id)
                || (h.pos - player).length() > 32.
                || !world.is_resident(h.pos.block_pos())
            {
                continue;
            }
            let cycle = self.wander_epoch.wrapping_add(u64::from(h.id) % 48);
            if cycle % 48 >= 14 {
                continue;
            }
            let heading = mix(self.seed ^ u64::from(h.id) ^ cycle / 48);
            let yaw = (heading % 16) as f32 * std::f32::consts::TAU / 16.;
            let (sin, cos) = yaw.sin_cos();
            let next = h.pos + Vec3::new(-sin * 0.12, 0., -cos * 0.12);
            // Quatro apoios completos impedem sair pela borda ou entrar na água.
            let stable = |p: Vec3| {
                [-0.53, 0.53].into_iter().all(|x| {
                    [-0.53, 0.53].into_iter().all(|z| {
                        let foot = p + Vec3::new(x, -0.06, z);
                        world.is_resident(foot.block_pos())
                            && world
                                .collision_boxes(foot.block_pos())
                                .into_iter()
                                .any(|a| {
                                    foot.x >= a.min.x
                                        && foot.x <= a.max.x
                                        && foot.z >= a.min.z
                                        && foot.z <= a.max.z
                                        && a.max.y >= p.y - 0.05
                                        && a.max.y <= p.y + 0.01
                                })
                    })
                })
            };
            if !stable(h.pos)
                || !stable(next)
                || vehicle::blocked(world, vehicle::body(next, HALF, HEIGHT), true)
            {
                continue;
            }
            h.pos = next;
            h.yaw = yaw;
            self.wander_moved[moved] = h.id;
            moved += 1;
        }
        moved
    }

    pub fn visual_stride(&self, id: HorseId) -> (f32, f32) {
        if self.ridden == Some(id) {
            (self.phase, self.stride)
        } else if id != 0 && self.wander_moved.contains(&id) {
            let frame = ((self.wander_epoch + u64::from(id)) % 32) as f32;
            let phase = (frame + self.wander_clock * 8.) * (std::f32::consts::TAU / 8.);
            (phase, 0.19)
        } else {
            (0., 0.)
        }
    }
    /// Retorna se a sela deve cair ao morrer. Registro morto evita
    /// regenerar o mesmo animal quando seu chunk reaparecer.
    pub fn hurt(&mut self, id: HorseId, damage: u8) -> bool {
        let Some(h) = self.rows.iter_mut().find(|h| h.id == id && h.health > 0) else {
            return false;
        };
        h.health = h.health.saturating_sub(damage);
        if h.health > 0 {
            return false;
        }
        let saddle = std::mem::take(&mut h.saddled);
        if self.ridden == Some(id) {
            self.detach();
        }
        saddle
    }
    pub fn detach(&mut self) {
        self.ridden = None;
        self.phase = 0.;
        self.stride = 0.;
        self.timer = 0.;
        self.jump_charge = 0.;
        self.jump_was_held = false;
        self.vy = 0.;
    }
    /// Chamar só ao carregar um chunk, não a cada quadro.
    pub fn spawn_chunk(&mut self, world: &World, chunk: ChunkPos) -> usize {
        if world.dimension != Dimension::Overworld {
            return 0;
        }
        let Some((x, z)) = spawn_site(world.seed, chunk) else {
            return 0;
        };
        let h = mix(world.seed ^ (chunk.x as u32 as u64) << 32 ^ chunk.z as u32 as u64);
        let mut added = 0;
        for i in 0..2 {
            let id = (mix(h ^ (i as u64 + 1)) as u32).max(1);
            if self.rows.len() == CAP || self.rows.iter().any(|r| r.id == id) {
                continue;
            }
            let x = x + 3 * i;
            let y = crate::generation::terrain_height(world.seed, x, z) + 1;
            let p = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
            if world.get_block(IVec3::new(x, y - 1, z)) == GRASS && !blocked(world, p) {
                self.rows.push(HorseRecord {
                    id,
                    pos: p,
                    yaw: 0.,
                    temper: 0,
                    tamed: false,
                    saddled: false,
                    health: health_limit(id),
                });
                added += 1;
            }
        }
        added
    }
    pub fn target(&self, world: &World, eye: Vec3, dir: Vec3, reach: f32) -> Option<HorseId> {
        vehicle::target(
            world,
            eye,
            dir,
            reach,
            self.rows
                .iter()
                .filter(|h| h.health > 0)
                .map(|h| (h.id, h.pos, vehicle::body(h.pos, HALF, HEIGHT))),
        )
    }
    /// Chamador filtra mão vazia e interações de outras montarias.
    pub fn board(&mut self, world: &World, id: HorseId, player: Vec3) -> bool {
        if self.ridden.is_some() {
            return false;
        }
        let Some(h) = self.rows.iter().find(|h| h.id == id && h.health > 0) else {
            return false;
        };
        if !vehicle::can_board(world, seat(h.pos), player, 4.) {
            return false;
        }
        self.ridden = Some(id);
        true
    }
    /// Retorna true uma vez: chamador só então consome a sela.
    pub fn equip_saddle(&mut self, id: HorseId) -> bool {
        let Some(h) = self.rows.iter_mut().find(|h| h.id == id && h.health > 0) else {
            return false;
        };
        if !h.tamed || h.saddled {
            return false;
        }
        h.saddled = true;
        true
    }
    pub fn disembark(&mut self, world: &World) -> Option<Vec3> {
        let id = self.ridden?;
        let p = self.rows.iter().find(|h| h.id == id)?.pos;
        let dest = exit(world, p)?;
        self.detach();
        Some(dest)
    }
    pub fn tick(&mut self, world: &World, input: RidingInput, dt: f32) -> RidingEvent {
        if !dt.is_finite() || dt <= 0. {
            return RidingEvent::None;
        }
        let Some(id) = self.ridden else {
            return RidingEvent::None;
        };
        let Some(i) = self.rows.iter().position(|h| h.id == id) else {
            return RidingEvent::None;
        };
        let dt = dt.min(0.1);
        let h = &mut self.rows[i];
        let start = h.pos;
        if !h.tamed {
            self.timer += dt;
            if self.timer >= 2.5 {
                self.timer = 0.;
                let roll = mix(self.seed ^ u64::from(id) ^ u64::from(h.temper) * 31) % 100;
                if roll < u64::from(h.temper) {
                    h.tamed = true;
                    return RidingEvent::Tamed;
                }
                if let Some(p) = exit(world, h.pos) {
                    h.temper = h.temper.saturating_add(5).min(100);
                    self.detach();
                    return RidingEvent::Bucked(p);
                }
            }
        }
        let controlled = h.tamed && h.saddled;
        if controlled && input.yaw.is_finite() {
            h.yaw = input.yaw.rem_euclid(std::f32::consts::TAU);
        }
        let (sin, cos) = h.yaw.sin_cos();
        let axis = |v: f32| if v.is_finite() { v.clamp(-1., 1.) } else { 0. };
        let f = axis(input.forward);
        let s = axis(input.side);
        let wish = if controlled {
            Vec3::new(-sin * f + cos * s, 0., -cos * f - sin * s)
                * (f * f + s * s).sqrt().max(1.).recip()
        } else {
            Vec3::ZERO
        };
        let speed = 4.8 + (mix(u64::from(id)) % 950) as f32 / 100.;
        if grounded(world, h.pos) && controlled {
            if input.jump {
                self.jump_charge = (self.jump_charge + dt).min(0.5);
            } else if self.jump_was_held {
                let jump_height = 1.2 + (mix(u64::from(id) ^ 0x41) % 325) as f32 / 100.;
                let power = 0.4 + 0.6 * (self.jump_charge / 0.5);
                self.vy = (2. * GRAVITY * jump_height).sqrt() * power;
                self.jump_charge = 0.;
            }
        } else {
            self.jump_charge = 0.;
        }
        self.jump_was_held = input.jump;
        let steps = (dt / STEP).ceil() as u32;
        let step = dt / steps as f32;
        for _ in 0..steps {
            self.vy = (self.vy - GRAVITY * step).max(-32.);
            let vert = h.pos + Vec3::new(0., self.vy * step, 0.);
            if blocked(world, vert) {
                // Encontre o contato sem deixar o animal pairando
                // uma fração de bloco acima do chão após a descida.
                if (vert.y - h.pos.y).abs() > 0.015 {
                    let (mut lo, mut hi) = (0., 1.);
                    for _ in 0..6 {
                        let m = (lo + hi) * 0.5;
                        if blocked(world, h.pos + (vert - h.pos) * m) {
                            hi = m;
                        } else {
                            lo = m;
                        }
                    }
                    h.pos = h.pos + (vert - h.pos) * lo;
                }
                self.vy = 0.;
            } else {
                h.pos = vert;
            }
            for delta in [Vec3::new(wish.x, 0., 0.), Vec3::new(0., 0., wish.z)] {
                let delta = delta * (speed * step);
                let p = h.pos + delta;
                if !blocked(world, p) {
                    h.pos = p;
                } else if grounded(world, h.pos) {
                    let raised = h.pos + Vec3::new(0., 1., 0.);
                    if !blocked(world, h.pos + Vec3::new(0., 0.5, 0.))
                        && !blocked(world, raised)
                        && !blocked(world, raised + delta)
                    {
                        h.pos = raised + delta;
                    }
                }
            }
        }
        let moved = h.pos - start;
        let planar = Vec3::new(moved.x, 0., moved.z).length();
        self.phase = (self.phase + planar * 3.4).rem_euclid(std::f32::consts::TAU);
        self.stride = (planar / (speed * dt)).clamp(0., 1.);
        RidingEvent::None
    }
}
