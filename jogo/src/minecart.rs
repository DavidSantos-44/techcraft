//! Carrinho comum: segue trilhos horizontais com as mesmas curvas da malha.
use crate::{
    block::{
        activator_rail_state, detector_rail_state, facing_offset, is_full_cube, is_rail,
        powered_rail_state, rail_connection, rail_shape_at, RailShape, RAIL_BASE_HEIGHT,
    },
    chunk::WORLD_HEIGHT,
    math::{Aabb, IVec3, Vec3},
    vehicle::{self, blocked, blocked_except_rail_support, body, finite, player_box},
    world::World,
};

pub type CartId = u32;

/// Mudança de ocupação de um carrinho; None libera o contato anterior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetectorContact {
    pub cart_id: CartId,
    pub cell: Option<IVec3>,
}

pub const CAP: usize = 256;
pub const HALF_WIDTH: f32 = 0.48;
pub const HEIGHT: f32 = 0.55;
pub const SEAT_HEIGHT: f32 = 0.18;
const LENGTH_CURVE: f32 = std::f32::consts::FRAC_PI_4;
const MAX_STEP: f32 = 0.020;
const MAX_SPEED: f32 = 5.5;
const MARGIN: f32 = 0.0005;
const CART_DISMOUNT_OFFSETS: &[f32] = &[0., -0.20, 0.60, 0.85];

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
    shape: RailShape,
    detector: bool,
    activator: bool,
}

impl RailLane {
    fn load(world: &World, cell: IVec3) -> Option<Self> {
        let block = world.get_block(cell);
        if !world.is_resident(cell) || !is_rail(block) {
            return None;
        }
        let shape = rail_shape_at(
            |[x, y, z]| world.get_block(IVec3::new(x, y, z)),
            [cell.x, cell.y, cell.z],
        );
        Some(Self {
            cell,
            sides: shape.sides(),
            shape,
            detector: detector_rail_state(block).is_some(),
            activator: activator_rail_state(block).is_some(),
        })
    }
    fn support(self) -> Option<IVec3> {
        if let RailShape::Ascending(side) = self.shape {
            Some(next_cell(self.cell, side))
        } else {
            None
        }
    }
    fn y_edge(self, side: u8) -> i32 {
        self.cell.y + i32::from(self.shape.edge_height(side))
    }
    fn continues(self, world: &World, side: u8) -> Option<(Self, usize)> {
        let ([x, y, z], shape) = rail_connection(
            |[x, y, z]| world.get_block(IVec3::new(x, y, z)),
            [self.cell.x, self.cell.y, self.cell.z],
            self.shape,
            side,
        )?;
        let sides = shape.sides();
        let entering = if sides[0] == opposite(side) { 0 } else { 1 };
        let id = world.get_block(IVec3::new(x, y, z));
        Some((
            Self {
                cell: IVec3::new(x, y, z),
                sides,
                shape,
                detector: detector_rail_state(id).is_some(),
                activator: activator_rail_state(id).is_some(),
            },
            entering,
        ))
    }

    fn corners(self) -> (Vec3, Vec3, Vec3, bool) {
        let center = Vec3::new(
            self.cell.x as f32 + 0.5,
            self.cell.y as f32 + RAIL_BASE_HEIGHT,
            self.cell.z as f32 + 0.5,
        );
        let a = direction(self.sides[0]) * 0.5
            + Vec3::new(0., f32::from(self.shape.edge_height(self.sides[0])), 0.);
        let b = direction(self.sides[1]) * 0.5
            + Vec3::new(0., f32::from(self.shape.edge_height(self.sides[1])), 0.);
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
        if matches!(self.shape, RailShape::Ascending(_)) {
            std::f32::consts::SQRT_2
        } else if opposite(self.sides[0]) == self.sides[1] {
            1.0
        } else {
            LENGTH_CURVE
        }
    }
    fn project(self, pos: Vec3) -> f32 {
        let (center, a, b, curved) = self.corners();
        if !curved {
            let span = b - a;
            return ((pos - center - a).dot(span) / span.dot(span)).clamp(MARGIN, 1. - MARGIN);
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
    wake_power: bool,
    detector: Option<IVec3>,
}

impl Cart {
    /// Orientação do casco apoiado na lâmina. Não consulta o mundo
    /// por frame e não faz parte do registro CRT1.
    pub fn visual_pitch(&self) -> f32 {
        let Some(lane) = self.lane else {
            return 0.0;
        };
        let rise = lane.y_edge(lane.sides[1]) - lane.y_edge(lane.sides[0]);
        rise as f32
            * if self.facing_positive {
                std::f32::consts::FRAC_PI_4
            } else {
                -std::f32::consts::FRAC_PI_4
            }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CartFleet {
    carts: Vec<Cart>,
    ridden: Option<CartId>,
    last_id: CartId,
    detector_events: Vec<DetectorContact>,
    activator_latch: Option<IVec3>,
    safe_ejection: Option<Vec3>,
}

/// Java 1.21.1 dispenser pose, kept separate from player rail midpoint.
#[cfg(feature="qa-minecart-dispenser")]
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum DispensePlan { Spawn{rail:IVec3,pos:Vec3}, Fallback }

#[cfg(feature="qa-minecart-dispenser")]
fn known_rail_shape(world:&World,rail:IVec3)->Option<RailShape>{
    let missing=std::cell::Cell::new(false);
    let shape=rail_shape_at(|[x,y,z]|{
        let p=IVec3::new(x,y,z);
        if !world.is_resident(p){missing.set(true);}
        world.get_block(p)
    },[rail.x,rail.y,rail.z]);
    (!missing.get()).then_some(shape)
}

/// Refusal (None) means unknown/unrepresentable, never fallback.
/// Fallback is the verified DefaultDispenseItemBehavior path only.
#[cfg(feature="qa-minecart-dispenser")]
pub(crate) fn plan_dispense_qa(world:&World,source:IVec3,facing:u8)->Option<DispensePlan>{
    if facing>=6 || !(-4096..=4096).contains(&source.x) || !(-4096..=4096).contains(&source.z) ||
        !(2..WORLD_HEIGHT-2).contains(&source.y){return None;}
    let step=crate::observer::offset(facing);
    let front=source+step;
    if !world.is_resident(front){return None;}
    let id=world.get_block(front);
    let (rail,offset)=if is_rail(id){
        let shape=known_rail_shape(world,front)?;
        (front,if matches!(shape,RailShape::Ascending(_)){0.6}else{0.1})
    }else if id==crate::block::AIR{
        let below=front+IVec3::new(0,-1,0);
        if !world.is_resident(below){return None;}
        if !is_rail(world.get_block(below)){return Some(DispensePlan::Fallback);}
        let shape=known_rail_shape(world,below)?;
        (below,if facing!=5&&matches!(shape,RailShape::Ascending(_)){-0.4}else{-0.9})
    }else{return Some(DispensePlan::Fallback);};
    // The Java Y base is integral floor(centerY)+stepY, not centerY+1.125*stepY.
    let pos=Vec3::new(source.x as f32+0.5+step.x as f32*1.125,
        (source.y+step.y) as f32+offset,source.z as f32+0.5+step.z as f32*1.125);
    Some(DispensePlan::Spawn{rail,pos})
}

impl CartFleet {
    fn next_id(&self)->CartId{
        let mut id=self.last_id;
        loop{
            id=id.wrapping_add(1).max(1);
            if !self.carts.iter().any(|c|c.record.id==id){return id;}
        }
    }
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
        self.detector_events.clear();
        self.detector_events
            .extend(
                self.carts
                    .iter()
                    .filter(|c| c.detector.is_some())
                    .map(|c| DetectorContact {
                        cart_id: c.record.id,
                        cell: None,
                    }),
            );
        self.carts = rows
            .iter()
            .copied()
            .map(|record| Cart {
                record,
                speed: 0.,
                lane: None,
                t: 0.5,
                facing_positive: true,
                wake_power: true,
                detector: None,
            })
            .collect();
        self.last_id = rows.iter().map(|r| r.id).max().unwrap_or(0);
        self.detach();
        self.safe_ejection = None;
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
        let id=self.next_id();
        let record = CartRecord {
            id,
            pos,
            yaw: angle(tangent * if facing_positive { 1. } else { -1. }),
        };
        if !record.is_valid() {
            return None;
        }
        let mut cart = Cart {
            record,
            speed: 0.,
            lane: Some(lane),
            t: 0.5,
            facing_positive,
            wake_power: true,
            detector: None,
        };
        update_detector(world, &mut cart, &mut self.detector_events);
        self.carts.push(cart);
        self.last_id = id;
        Some(id)
    }
    /// Insert exact machine coordinates, only if the incumbent rail
    /// solver will be able to reacquire this same lane after reopening.
    /// No teleport to midpoint, no new entity dynamics or save fields.
    #[cfg(feature="qa-minecart-dispenser")]
    pub(crate) fn dispense_at_qa(&mut self,world:&World,rail:IVec3,pos:Vec3)->Option<CartId>{
        if self.carts.len()>=CAP || !finite(pos){return None;}
        let lane=RailLane::load(world,rail)?;
        let t=lane.project(pos);
        let (nearby,tangent)=lane.sample(t);
        let dry=|q:Vec3| {
            let bounds=hull(q);let min=bounds.min.block_pos();
            let max=(bounds.max-Vec3::new(1e-5,1e-5,1e-5)).block_pos();
            (min.x..=max.x).all(|x|(min.y..=max.y).all(|y|(min.z..=max.z).all(|z|{
                let p=IVec3::new(x,y,z);
                world.is_resident(p)&&!crate::block::is_fluid(world.get_block(p))
            })))
        };
        if !dry(pos)||!dry(nearby)||(nearby-pos).length()>0.10 ||
            blocked_except_rail_support(world,hull(pos),true,lane.support()) ||
            blocked_except_rail_support(world,hull(nearby),true,lane.support()) ||
            self.carts.iter().any(|c|hull(c.record.pos).intersects(hull(pos))||hull(c.record.pos).intersects(hull(nearby))){
            return None;
        }
        // Keep the existing cart engine's rail-relative orientation.
        // Java's initial yaw and subsequent physics are not asserted.
        let facing_positive=tangent.dot(forward(0.))>=0.;
        let id=self.next_id();
        let record=CartRecord{id,pos,yaw:angle(tangent*if facing_positive{1.}else{-1.})};
        if !record.is_valid(){return None;}
        let mut cart=Cart{record,speed:0.,lane:None,t:0.5,facing_positive:true,wake_power:true,detector:None};
        if locate_lane(world,&cart)!=Some(lane){return None;}
        update_detector(world,&mut cart,&mut self.detector_events);
        self.carts.push(cart);self.last_id=id;Some(id)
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
        self.activator_latch = None;
        true
    }
    pub fn disembark(&mut self, world: &World) -> Option<Vec3> {
        let pos = vehicle::dismount(world, self.rider_position()?, CART_DISMOUNT_OFFSETS, |_| {
            false
        })?;
        self.detach();
        Some(pos)
    }
    pub fn detach(&mut self) {
        self.ridden = None;
        self.activator_latch = None;
    }

    /// Posição já validada pelo mesmo desembarque usado pelo Control.
    /// A casca recolhe exatamente uma vez, antes de aplicar o assento.
    pub fn take_safe_ejection(&mut self) -> Option<Vec3> {
        self.safe_ejection.take()
    }
    pub fn remove(&mut self, id: CartId) -> Option<CartRecord> {
        if self.ridden == Some(id) {
            return None;
        }
        let i = self.carts.iter().position(|c| c.record.id == id)?;
        let cart = self.carts.remove(i);
        if cart.detector.is_some() {
            self.detector_events.push(DetectorContact {
                cart_id: cart.record.id,
                cell: None,
            });
        }
        Some(cart.record)
    }

    pub fn take_detector_events(&mut self) -> Vec<DetectorContact> {
        std::mem::take(&mut self.detector_events)
    }

    /// Na abertura, cada carrinho é examinado uma vez, mesmo com muitos chunks.
    pub fn refresh_loaded_detectors(&mut self, world: &World) {
        for cart in &mut self.carts {
            update_detector(world, cart, &mut self.detector_events);
        }
    }

    /// No streaming, só reconcilia carrinhos que pertencem
    /// à coluna do chunk que mudou (inclusive rampas).
    pub fn refresh_detector_chunk(&mut self, world: &World, chunk: crate::chunk::ChunkPos) {
        for cart in &mut self.carts {
            let p = cart.record.pos.block_pos();
            if crate::chunk::ChunkPos::from_world(p.x, p.z) == chunk {
                update_detector(world, cart, &mut self.detector_events);
            }
        }
    }

    /// Uma edição de trilho debaixo de carrinho parado também é contato.
    pub fn refresh_detector_cell(&mut self, world: &World, cell: IVec3) {
        for cart in &mut self.carts {
            let p = cart.record.pos.block_pos();
            if p.x == cell.x && p.z == cell.z && (p.y - cell.y).abs() <= 1 {
                update_detector(world, cart, &mut self.detector_events);
            }
        }
    }

    /// Mudança ON passa pela fila da redstone; acorda apenas carrinho
    /// sobre a posição alterada, não faz varredura de trilhos no tick.
    pub fn wake_powered_rail(&mut self, pos: IVec3) {
        for cart in &mut self.carts {
            if cart
                .lane
                .map_or_else(|| cart.record.pos.block_pos(), |lane| lane.cell)
                == pos
            {
                cart.wake_power = true;
            }
        }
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
            let mut occupied = self.ridden == Some(cart.record.id);
            if !occupied && cart.speed == 0.0 {
                let tilted = cart
                    .lane
                    .is_some_and(|lane| matches!(lane.shape, RailShape::Ascending(_)));
                // CRT1 não grava a faixa atual: uma posição no miolo
                // de uma rampa tem Y fracionário diferente do piso.
                let restored_between_heights = cart.lane.is_none()
                    && (cart.record.pos.y.fract() - RAIL_BASE_HEIGHT).abs() > 1e-4;
                if !tilted && !restored_between_heights && !cart.wake_power {
                    continue; // carrinho vazio no plano não consulta trilho
                }
            }
            let diff = cart.record.pos - near;
            if (!occupied && diff.dot(diff) > 48. * 48.)
                || !world.is_resident(cart.record.pos.block_pos())
            {
                continue;
            }
            cart.wake_power = false;
            let collides = |p| {
                self.carts
                    .iter()
                    .enumerate()
                    .any(|(j, c)| i != j && hull(p).intersects(hull(c.record.pos)))
            };
            for _ in 0..steps {
                if occupied
                    && try_activate(
                        world,
                        &cart,
                        &mut self.activator_latch,
                        &mut self.safe_ejection,
                    )
                {
                    self.ridden = None;
                    occupied = false;
                }
                step(
                    world,
                    &mut cart,
                    occupied,
                    if occupied { input } else { 0. },
                    dt,
                    &collides,
                );
                let next = cart.lane.filter(|lane| lane.detector).map(|lane| lane.cell);
                change_detector(&mut cart, next, &mut self.detector_events);
                if occupied
                    && try_activate(
                        world,
                        &cart,
                        &mut self.activator_latch,
                        &mut self.safe_ejection,
                    )
                {
                    self.ridden = None;
                    occupied = false;
                }
            }
            self.carts[i] = cart;
        }
    }
}

fn try_activate(
    world: &World,
    cart: &Cart,
    latch: &mut Option<IVec3>,
    out: &mut Option<Vec3>,
) -> bool {
    let active = cart
        .lane
        .filter(|rail| {
            rail.activator && activator_rail_state(world.get_block(rail.cell)) == Some(true)
        })
        .map(|rail| rail.cell);
    if active == *latch {
        return false;
    }
    *latch = active;
    if active.is_none() {
        return false;
    }
    let x_first = [(1.2, 0.), (-1.2, 0.), (0., 1.2), (0., -1.2)];
    let z_first = [(0., 1.2), (0., -1.2), (1.2, 0.), (-1.2, 0.)];
    let dirs = if cart.lane.is_some_and(|l| l.sides[0] < 2) {
        x_first
    } else {
        z_first
    };
    let Some(pos) = vehicle::dismount_toward(
        world,
        seat(cart.record.pos),
        CART_DISMOUNT_OFFSETS,
        dirs,
        |_| false,
    ) else {
        return false;
    };
    *out = Some(pos);
    true
}

fn locate_lane(world: &World, cart: &Cart) -> Option<RailLane> {
    let floor = cart.record.pos.block_pos();
    cart.lane
        .and_then(|stored| RailLane::load(world, stored.cell))
        .or_else(|| {
            [floor.y, floor.y - 1]
                .into_iter()
                .filter_map(|y| RailLane::load(world, IVec3::new(floor.x, y, floor.z)))
                .find(|lane| {
                    let (p, _) = lane.sample(lane.project(cart.record.pos));
                    (p - cart.record.pos).length() < 0.101
                })
        })
}

fn update_detector(world: &World, cart: &mut Cart, events: &mut Vec<DetectorContact>) {
    let p = cart.record.pos.block_pos();
    let grounded = world.is_resident(p);
    // Caminho quente: com lane válida já temos a célula certa. Para
    // edição/reativação a consulta de lane valida geometria e altura.
    let next = if grounded {
        if let Some(lane) = cart.lane.filter(|l| is_rail(world.get_block(l.cell))) {
            detector_rail_state(world.get_block(lane.cell)).map(|_| lane.cell)
        } else if detector_rail_state(world.get_block(p)).is_some()
            || detector_rail_state(world.get_block(IVec3::new(p.x, p.y - 1, p.z))).is_some()
        {
            locate_lane(world, cart)
                .and_then(|l| detector_rail_state(world.get_block(l.cell)).map(|_| l.cell))
        } else {
            None
        }
    } else {
        None
    };
    change_detector(cart, next, events);
}

fn change_detector(cart: &mut Cart, next: Option<IVec3>, events: &mut Vec<DetectorContact>) {
    if cart.detector != next {
        cart.detector = next;
        events.push(DetectorContact {
            cart_id: cart.record.id,
            cell: next,
        });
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
    let lane = locate_lane(world, cart);
    let Some(lane) = lane else {
        cart.speed = 0.;
        cart.lane = None;
        return;
    };
    if cart.lane != Some(lane) {
        let t = lane.project(cart.record.pos);
        let (nearby, tangent) = lane.sample(t);
        let delta = nearby - cart.record.pos;
        if delta.dot(delta) > 0.10 * 0.10
            || blocked_except_rail_support(world, hull(nearby), true, lane.support())
            || (occupied
                && blocked_except_rail_support(
                    world,
                    player_box(seat(nearby)),
                    true,
                    lane.support(),
                ))
            || collides(nearby)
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
    let mut drive = input * sign * 7.0 * dt;
    if matches!(lane.shape, RailShape::Ascending(_)) {
        let slope = lane.y_edge(lane.sides[1]) - lane.y_edge(lane.sides[0]);
        drive -= slope as f32 * 2.8 * dt;
    }
    let mut speed = cart.speed + drive;
    let mut limit = MAX_SPEED.max(cart.speed.abs());
    match powered_rail_state(world.get_block(lane.cell)) {
        Some(false) => {
            // Trilho desligado não anda com o motor do jogador.
            speed = cart.speed * (1. - dt * 21.).max(0.);
            if speed.abs() < 0.18 {
                speed = 0.;
            }
        }
        Some(true) => {
            limit = 8.0;
            let direction = if speed.abs() > 0.015 {
                speed.signum()
            } else if !matches!(lane.shape, RailShape::Ascending(_)) {
                let [back, front] = lane.sides;
                let stop = |side| {
                    let id = world.get_block(next_cell(lane.cell, side));
                    !id.is_air() && !crate::block::is_fluid(id) && is_full_cube(id)
                };
                match (stop(back), stop(front)) {
                    (true, false) => 1.,
                    (false, true) => -1.,
                    _ => 0.,
                }
            } else {
                0.
            };
            speed += direction * 11.0 * dt;
        }
        None => {}
    }
    let speed = speed.clamp(-limit, limit) * (1. - dt * 0.7);
    if speed.abs() < 0.005 {
        cart.speed = 0.;
        return;
    }
    let t = cart.t + speed * dt / lane.length();
    let (next_lane, next_t, next_sign, next_speed) = if !(MARGIN..=1. - MARGIN).contains(&t) {
        let exit = if speed > 0. { 1 } else { 0 };
        let side = lane.sides[exit];
        let Some((next, entering)) = lane.continues(world, side) else {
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
    let support = next_lane.support().or(lane.support());
    if blocked_except_rail_support(world, hull(pos), true, support)
        || (occupied && blocked_except_rail_support(world, player_box(seat(pos)), true, support))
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


#[cfg(all(test,feature="qa-minecart-dispenser"))]
mod dispenser_pose_tests{
    use super::*;
    use crate::block::{AIR,RAIL,STONE};
    #[test]
    fn minecart_dispenser_java_pose_six_faces_and_lower_branch(){
        let p=IVec3::new(8,150,8);
        for facing in 0..6{
            let mut w=World::new(120);
            let d=crate::observer::offset(facing);
            let front=p+d;
            for x in 5..=11{for z in 5..=11{for y in 146..=154{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
            let support=front+IVec3::new(0,-1,0);
            w.set_block_quiet(support,STONE);
            w.set_block_quiet(front,RAIL);
            let want=Vec3::new(8.5+d.x as f32*1.125,150.1+d.y as f32,8.5+d.z as f32*1.125);
            assert_eq!(plan_dispense_qa(&w,p,facing),Some(DispensePlan::Spawn{rail:front,pos:want}));
            w.set_block_quiet(front+IVec3::new(1,0,0),STONE);
            w.set_block_quiet(front+IVec3::new(1,1,0),RAIL);
            assert_eq!(known_rail_shape(&w,front),Some(RailShape::Ascending(2)));
            assert_eq!(plan_dispense_qa(&w,p,facing),Some(DispensePlan::Spawn{rail:front,
                pos:Vec3::new(want.x,(p.y+d.y)as f32+0.6,want.z)}));
            w.set_block_quiet(front+IVec3::new(1,0,0),AIR);
            w.set_block_quiet(front+IVec3::new(1,1,0),AIR);
            w.set_block_quiet(front,AIR);w.set_block_quiet(support,RAIL);
            assert_eq!(plan_dispense_qa(&w,p,facing),Some(DispensePlan::Spawn{rail:support,
                pos:Vec3::new(want.x,(p.y+d.y)as f32-0.9,want.z)}));
            // Build one unambiguous ascending lower rail with full support.
            w.set_block_quiet(support+IVec3::new(1,0,0),STONE);
            w.set_block_quiet(support+IVec3::new(1,1,0),RAIL);
            assert_eq!(known_rail_shape(&w,support),Some(RailShape::Ascending(2)));
            let offset=if facing==5{-0.9}else{-0.4};
            assert_eq!(plan_dispense_qa(&w,p,facing),Some(DispensePlan::Spawn{rail:support,
                pos:Vec3::new(want.x,(p.y+d.y)as f32+offset,want.z)}));
            w.set_block_quiet(front,STONE);
            assert_eq!(plan_dispense_qa(&w,p,facing),Some(DispensePlan::Fallback));
        }
        assert_eq!(plan_dispense_qa(&World::new(1),p,2),None);
        assert_eq!(plan_dispense_qa(&World::new(1),p,6),None);
        println!("MINECART_DISPENSE_POSE_OK faces=6 flat=6 ascending=6 lower=6 lower_ascending=6 fallback=6 unknown=1");
    }
}


#[cfg(all(test,feature="qa-minecart-dispenser"))]
mod dispenser_lane_matrix{
    use super::*;
    use crate::block::{AIR,RAIL,STONE};
    #[test]
    fn minecart_dispenser_lane_reacquire_matrix_keeps_exact_geometry(){
        let source=IVec3::new(8,150,8);
        let shapes=[RailShape::NorthSouth,RailShape::EastWest,RailShape::Ascending(0),
            RailShape::Ascending(1),RailShape::Ascending(2),RailShape::Ascending(3),
            RailShape::Curve(0),RailShape::Curve(1),RailShape::Curve(2),RailShape::Curve(3)];
        let (mut impossible,mut admitted,mut refused,mut slope_ok,mut slope_no,mut curve_ok,mut curve_no,mut perpendicular_no,mut flat_ok)=(0,0,0,0,0,0,0,0,0);
        for lower in [false,true]{for facing in 0..6u8{for shape in shapes{
            let d=crate::observer::offset(facing);
            let front=source+d;
            let rail=front+IVec3::new(0,if lower{-1}else{0},0);
            // Upward + lower branch cannot use a rail occupying source.
            if rail==source{impossible+=1;continue;}
            let mut world=World::new(151);
            for x in 4..=12{for z in 4..=12{for y in 146..=154{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
            world.set_block_quiet(source,crate::dispenser::block(crate::dispenser::State{
                kind:crate::dispenser::Kind::Dispenser,facing,triggered:false}));
            let below=rail+IVec3::new(0,-1,0);
            if below!=source{world.set_block_quiet(below,STONE);}
            world.set_block_quiet(rail,RAIL);
            let mut conflict=false;
            if let RailShape::Ascending(high)=shape{
                let side=next_cell(rail,high);
                if side!=source{world.set_block_quiet(side,STONE);}
                let upper=side+IVec3::new(0,1,0);
                if upper==source||upper==front&&lower{conflict=true;}else{world.set_block_quiet(upper,RAIL);}
            }else{
                for side in shape.sides(){
                    let neighbor=next_cell(rail,side);
                    if neighbor==source{
                        if matches!(shape,RailShape::Curve(_)){conflict=true;}
                        continue;
                    }
                    let support=neighbor+IVec3::new(0,-1,0);
                    if support!=source{world.set_block_quiet(support,STONE);}
                    world.set_block_quiet(neighbor,RAIL);
                }
            }
            if conflict{impossible+=1;continue;}
            assert_eq!(known_rail_shape(&world,rail),Some(shape),"lower={lower} face={facing} requested={shape:?}");
            let Some(DispensePlan::Spawn{rail:actual,pos})=plan_dispense_qa(&world,source,facing)
                else{panic!("valid plan lower={lower} facing={facing} shape={shape:?}")};
            assert_eq!(actual,rail);
            let lane=RailLane::load(&world,rail).unwrap();
            let near=lane.sample(lane.project(pos)).0;
            let distance=(near-pos).length();
            let perpendicular=facing<4&&!shape.sides().contains(&facing)&&!shape.sides().contains(&(facing^1))
                &&matches!(shape,RailShape::NorthSouth|RailShape::EastWest);
            let mut fleet=CartFleet::default();
            match fleet.dispense_at_qa(&world,rail,pos){
                Some(id)=>{
                    admitted+=1;
                    assert!(distance<=0.10);
                    assert!(!perpendicular);
                    let row=fleet.records().next().unwrap();
                    assert_eq!(row.id,id);assert_eq!(row.pos,pos);
                    let mut restored=CartFleet::default();assert!(restored.restore(&[row]));
                    assert_eq!(restored.records().next(),Some(row));
                    fleet.tick(&world,pos,0.,0.05);
                    restored.tick(&world,pos,0.,0.05);
                    assert_eq!(fleet.records().collect::<Vec<_>>(),restored.records().collect::<Vec<_>>());
                    match shape{RailShape::Ascending(_)=>slope_ok+=1,RailShape::Curve(_)=>curve_ok+=1,_=>flat_ok+=1}
                }
                None=>{
                    refused+=1;assert_eq!(fleet.records().len(),0);
                    match shape{RailShape::Ascending(_)=>slope_no+=1,RailShape::Curve(_)=>curve_no+=1,_=>{}}
                    if perpendicular{
                        perpendicular_no+=1;
                        assert!(distance>=0.125,"distance={distance}");
                    }
                }
            }
        }}}
        assert_eq!(impossible+admitted+refused,120);
        assert!(slope_ok>0&&slope_no>0&&curve_no>0&&perpendicular_no>0&&flat_ok>0);
        assert_eq!(curve_ok,0,"no curved pose is within the current solver tolerance");
        println!("MINECART_LANE_MATRIX_OK total=120 impossible={impossible} admitted={admitted} refused={refused} flat={flat_ok} slope_ok={slope_ok} slope_no={slope_no} curve_ok={curve_ok} curve_no={curve_no} perpendicular_no={perpendicular_no} exact_reopen=1");
    }
}
