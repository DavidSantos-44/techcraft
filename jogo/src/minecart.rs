//! Carrinho comum: segue trilhos horizontais com as mesmas curvas da malha.
use crate::{
    block::{facing_offset, rail_shape, RailShape, AIR, RAIL},
    chunk::WORLD_HEIGHT,
    math::{Aabb, IVec3, Vec3},
    vehicle::{self, blocked, body, finite, player_box},
    world::World,
};

pub type CartId = u32;
pub const CAP: usize = 256;
pub const HALF_WIDTH: f32 = 0.48;
pub const HEIGHT: f32 = 0.55;
pub const SEAT_HEIGHT: f32 = 0.18;
const LENGTH_CURVE: f32 = std::f32::consts::FRAC_PI_4;
const MAX_STEP: f32 = 0.020;
const MAX_SPEED: f32 = 5.5;
const MARGIN: f32 = 0.0005;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CartRecord {
    pub id: CartId,
    pub pos: Vec3,
    pub yaw: f32,
}

impl CartRecord {
    pub fn is_valid(self) -> bool {
        self.id != 0
            && finite(self.pos)
            && self.pos.x.abs() <= 30_000_000.0
            && self.pos.z.abs() <= 30_000_000.0
            && (0.0..WORLD_HEIGHT as f32).contains(&self.pos.y)
            && self.yaw.is_finite()
            && self.yaw.abs() <= std::f32::consts::TAU
    }
}

pub fn validate_records(rows: &[CartRecord]) -> bool {
    rows.len() <= CAP
        && rows
            .iter()
            .enumerate()
            .all(|(i, row)| row.is_valid() && !rows[..i].iter().any(|old| old.id == row.id))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct RailLane {
    cell: IVec3,
    sides: [u8; 2],
}

impl RailLane {
    fn load(world: &World, cell: IVec3) -> Option<Self> {
        if !world.is_resident(cell) || world.get_block(cell) != RAIL {
            return None;
        }
        let mut neighbors = [AIR; 4];
        for side in 0..4 {
            let adjacent = next_cell(cell, side);
            if world.is_resident(adjacent) {
                neighbors[side as usize] = world.get_block(adjacent);
            }
        }
        let sides = match rail_shape(neighbors) {
            RailShape::NorthSouth => [0, 1],
            RailShape::EastWest => [2, 3],
            RailShape::Curve(0) => [0, 2],
            RailShape::Curve(1) => [1, 2],
            RailShape::Curve(2) => [1, 3],
            RailShape::Curve(_) => [0, 3],
        };
        Some(Self { cell, sides })
    }
    fn corners(self) -> (Vec3, Vec3, Vec3, bool) {
        let center = Vec3::new(
            self.cell.x as f32 + 0.5,
            self.cell.y as f32 + 0.0625,
            self.cell.z as f32 + 0.5,
        );
        let a = direction(self.sides[0]) * 0.5;
        let b = direction(self.sides[1]) * 0.5;
        (center, a, b, opposite(self.sides[0]) != self.sides[1])
    }
    fn sample(self, t: f32) -> (Vec3, Vec3) {
        let (center, a, b, curved) = self.corners();
        if !curved {
            return (center + a + (b - a) * t, b - a);
        }
        let corner = center + a + b;
        let (sin, cos) = (t * std::f32::consts::FRAC_PI_2).sin_cos();
        (corner - b * cos - a * sin, b * sin - a * cos)
    }
    fn length(self) -> f32 {
        if opposite(self.sides[0]) == self.sides[1] {
            1.0
        } else {
            LENGTH_CURVE
        }
    }
    fn project(self, pos: Vec3) -> f32 {
        let (center, a, b, curved) = self.corners();
        if !curved {
            return (pos - center - a).dot(b - a).clamp(MARGIN, 1. - MARGIN);
        }
        let delta = pos - (center + a + b);
        (delta.dot(a * -1.).atan2(delta.dot(b * -1.)) / std::f32::consts::FRAC_PI_2)
            .clamp(MARGIN, 1. - MARGIN)
    }
}
fn opposite(side: u8) -> u8 {
    side ^ 1
}
fn next_cell(cell: IVec3, side: u8) -> IVec3 {
    let (dx, dz) = facing_offset(side);
    IVec3::new(cell.x + dx, cell.y, cell.z + dz)
}
fn direction(side: u8) -> Vec3 {
    let (dx, dz) = facing_offset(side);
    Vec3::new(dx as f32, 0., dz as f32)
}
fn forward(yaw: f32) -> Vec3 {
    let (sin, cos) = yaw.sin_cos();
    Vec3::new(-sin, 0., -cos)
}
fn angle(v: Vec3) -> f32 {
    (-v.x).atan2(-v.z).rem_euclid(std::f32::consts::TAU)
}
fn hull(pos: Vec3) -> Aabb {
    body(pos, HALF_WIDTH, HEIGHT)
}
fn seat(pos: Vec3) -> Vec3 {
    pos + Vec3::new(0., SEAT_HEIGHT, 0.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cart {
    pub record: CartRecord,
    /// Velocidade ao longo do eixo local, em blocos/s.
    pub speed: f32,
    lane: Option<RailLane>,
    t: f32,
    facing_positive: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CartFleet {
    carts: Vec<Cart>,
    ridden: Option<CartId>,
    last_id: CartId,
}

impl CartFleet {
    pub fn carts(&self) -> &[Cart] {
        &self.carts
    }
    pub fn records(&self) -> impl ExactSizeIterator<Item = CartRecord> + '_ {
        self.carts.iter().map(|c| c.record)
    }
    pub fn restore(&mut self, rows: &[CartRecord]) -> bool {
        if !validate_records(rows) {
            return false;
        }
        self.carts = rows
            .iter()
            .copied()
            .map(|record| Cart {
                record,
                speed: 0.,
                lane: None,
                t: 0.5,
                facing_positive: true,
            })
            .collect();
        self.last_id = rows.iter().map(|r| r.id).max().unwrap_or(0);
        self.ridden = None;
        true
    }
    pub fn place(&mut self, world: &World, cell: IVec3, yaw: f32) -> Option<CartId> {
        if self.carts.len() >= CAP || !yaw.is_finite() {
            return None;
        }
        let lane = RailLane::load(world, cell)?;
        let (pos, tangent) = lane.sample(0.5);
        if blocked(world, hull(pos), true)
            || self
                .carts
                .iter()
                .any(|c| hull(c.record.pos).intersects(hull(pos)))
        {
            return None;
        }
        let facing_positive = tangent.dot(forward(yaw)) >= 0.;
        let mut id = self.last_id;
        loop {
            id = id.wrapping_add(1).max(1);
            if !self.carts.iter().any(|c| c.record.id == id) {
                break;
            }
        }
        let record = CartRecord {
            id,
            pos,
            yaw: angle(tangent * if facing_positive { 1. } else { -1. }),
        };
        if !record.is_valid() {
            return None;
        }
        self.carts.push(Cart {
            record,
            speed: 0.,
            lane: Some(lane),
            t: 0.5,
            facing_positive,
        });
        self.last_id = id;
        Some(id)
    }
    pub fn target(&self, world: &World, eye: Vec3, dir: Vec3, reach: f32) -> Option<CartId> {
        vehicle::target(
            world,
            eye,
            dir,
            reach,
            self.carts
                .iter()
                .map(|c| (c.record.id, c.record.pos, hull(c.record.pos))),
        )
    }
    pub fn ridden(&self) -> Option<CartId> {
        self.ridden
    }
    pub fn rider_position(&self) -> Option<Vec3> {
        let id = self.ridden?;
        self.carts
            .iter()
            .find(|c| c.record.id == id)
            .map(|c| seat(c.record.pos))
    }
    pub fn board(&mut self, world: &World, id: CartId, player: Vec3) -> bool {
        let Some(cart) = self.carts.iter().find(|c| c.record.id == id) else {
            return false;
        };
        if self.ridden.is_some() || !vehicle::can_board(world, seat(cart.record.pos), player, 4.) {
            return false;
        }
        self.ridden = Some(id);
        true
    }
    pub fn disembark(&mut self, world: &World) -> Option<Vec3> {
        let pos = vehicle::dismount(
            world,
            self.rider_position()?,
            &[0., -0.20, 0.60, 0.85],
            |_| false,
        )?;
        self.detach();
        Some(pos)
    }
    pub fn detach(&mut self) {
        self.ridden = None;
    }
    pub fn remove(&mut self, id: CartId) -> Option<CartRecord> {
        if self.ridden == Some(id) {
            return None;
        }
        let i = self.carts.iter().position(|c| c.record.id == id)?;
        Some(self.carts.remove(i).record)
    }
    /// input é avanço/recuo relativo ao carrinho; não vira livre.
    /// Só visita os carrinhos ativos, e cada passo só consulta o
    /// trilho ocupante e vizinhos locais.
    pub fn tick(&mut self, world: &World, near: Vec3, input: f32, dt: f32) {
        if !finite(near) || !dt.is_finite() || dt <= 0. {
            return;
        }
        let dt = dt.min(0.1);
        let steps = (dt / MAX_STEP).ceil() as u32;
        let dt = dt / steps as f32;
        let input = if input.is_finite() {
            input.clamp(-1., 1.)
        } else {
            0.
        };
        for i in 0..self.carts.len() {
            let mut cart = self.carts[i];
            let occupied = self.ridden == Some(cart.record.id);
            if !occupied && cart.speed == 0.0 {
                continue; // carrinho parado não consulta trilhos por frame
            }
            let diff = cart.record.pos - near;
            if (!occupied && diff.dot(diff) > 48. * 48.)
                || !world.is_resident(cart.record.pos.block_pos())
            {
                continue;
            }
            let collides = |p| {
                self.carts
                    .iter()
                    .enumerate()
                    .any(|(j, c)| i != j && hull(p).intersects(hull(c.record.pos)))
            };
            for _ in 0..steps {
                step(
                    world,
                    &mut cart,
                    occupied,
                    if occupied { input } else { 0. },
                    dt,
                    &collides,
                );
            }
            self.carts[i] = cart;
        }
    }
}

fn step(
    world: &World,
    cart: &mut Cart,
    occupied: bool,
    input: f32,
    dt: f32,
    collides: &impl Fn(Vec3) -> bool,
) {
    let cell = cart.record.pos.block_pos();
    let Some(lane) = RailLane::load(world, cell) else {
        cart.speed = 0.;
        cart.lane = None;
        return;
    };
    if cart.lane != Some(lane) {
        let t = lane.project(cart.record.pos);
        let (nearby, tangent) = lane.sample(t);
        let delta = nearby - cart.record.pos;
        if delta.dot(delta) > 0.10 * 0.10 || blocked(world, hull(nearby), true) || collides(nearby)
        {
            cart.speed = 0.;
            return;
        }
        cart.t = t;
        cart.lane = Some(lane);
        cart.facing_positive = tangent.dot(forward(cart.record.yaw)) >= 0.;
        cart.speed = 0.;
    }
    let sign = if cart.facing_positive { 1. } else { -1. };
    let speed =
        (cart.speed + input * sign * 7.0 * dt).clamp(-MAX_SPEED, MAX_SPEED) * (1. - dt * 0.7);
    if speed.abs() < 0.005 {
        cart.speed = 0.;
        return;
    }
    let t = cart.t + speed * dt / lane.length();
    let (next_lane, next_t, next_sign, next_speed) = if !(MARGIN..=1. - MARGIN).contains(&t) {
        let exit = if speed > 0. { 1 } else { 0 };
        let side = lane.sides[exit];
        let Some(next) = RailLane::load(world, next_cell(cell, side)) else {
            cart.speed = 0.;
            return;
        };
        let entering = if next.sides[0] == opposite(side) {
            0
        } else if next.sides[1] == opposite(side) {
            1
        } else {
            cart.speed = 0.;
            return;
        };
        let leftover = ((if exit == 0 { -t } else { t - 1. }) * lane.length()).max(0.);
        let offset = (leftover / next.length()).max(MARGIN);
        let speed_next = speed.abs() * if entering == 0 { 1. } else { -1. };
        let was_advancing = (speed > 0.) == cart.facing_positive;
        let sign_next = speed_next.signum() * if was_advancing { 1. } else { -1. };
        (
            next,
            if entering == 0 { offset } else { 1. - offset },
            sign_next,
            speed_next,
        )
    } else {
        (lane, t, sign, speed)
    };
    let (pos, tangent) = next_lane.sample(next_t);
    if blocked(world, hull(pos), true)
        || (occupied && blocked(world, player_box(seat(pos)), true))
        || collides(pos)
    {
        cart.speed = 0.;
        return;
    }
    cart.record.pos = pos;
    cart.record.yaw = angle(tangent * next_sign);
    cart.facing_positive = next_sign > 0.;
    cart.speed = next_speed;
    cart.lane = Some(next_lane);
    cart.t = next_t;
}
