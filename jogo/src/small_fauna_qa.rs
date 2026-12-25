//! Isolated candidate from Astra #161. This is a diagnostic, not a
//! registration of a new MobKind. In particular an ocelot is not a Cat.
use crate::{item::{Inventory, ITEM_COD, ITEM_SALMON}, math::{Aabb, IVec3, Vec3},
    survival::GameMode, vehicle, world::World};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BatPose { Roosting, Flying }
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bat {
    pub(crate) pos: Vec3,
    pub(crate) pose: BatPose,
}
const BAT_HALF: f32 = 0.25;
const BAT_HEIGHT: f32 = 0.9;
fn roost_anchor(pos: Vec3) -> IVec3 {
    (pos + Vec3::new(0., BAT_HEIGHT + 0.02, 0.)).block_pos()
}
impl Bat {
    // A roost body must fit below the anchor. Refuse unloaded support,
    // invalid positions or body collision instead of spawning in a wall.
    pub(crate) fn roost(world: &World, anchor: IVec3) -> Option<Self> {
        let pos = Vec3::new(anchor.x as f32 + 0.5, anchor.y as f32 - BAT_HEIGHT,
            anchor.z as f32 + 0.5);
        (world.is_resident(anchor) && world.is_solid(anchor)
            && !vehicle::blocked(world, vehicle::body(pos, BAT_HALF, BAT_HEIGHT), true))
            .then_some(Self { pos, pose: BatPose::Roosting })
    }
    pub(crate) fn step(&mut self, world: &World, player: Vec3, dt: f32, phase: f32) {
        if !vehicle::finite(player) || !dt.is_finite() || dt <= 0. || !phase.is_finite()
            || !world.is_resident(self.pos.block_pos()) { return; }
        let waking=self.pose == BatPose::Roosting;
        if waking {
            let anchor = roost_anchor(self.pos);
            if world.is_resident(anchor) && world.is_solid(anchor) && (player-self.pos).length() >= 5. {
                return;
            }
            self.pose = BatPose::Flying;
        }
        // #161 flight adaptation, not a claim of Java trajectory/RNG parity.
        // Bounded candidate step; actual Java trajectory remains unverified.
        let dir = if waking {Vec3::new(0.,-1.,0.)}else{Vec3::new(phase.cos(), (phase * 2.).sin() * 0.6, phase.sin())};
        let dt = dt.min(0.1);
        let next = self.pos + dir * (1.7 * dt);
        if !vehicle::blocked(world, vehicle::body(next, BAT_HALF, BAT_HEIGHT), true) {
            self.pos = next;
        } else {
            let down=self.pos+Vec3::new(0.,-1.7*dt,0.);
            if !vehicle::blocked(world, vehicle::body(down,BAT_HALF,BAT_HEIGHT),true){self.pos=down;}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ocelot {
    pub(crate) pos: Vec3,
    pub(crate) trusting: bool,
}
impl Ocelot {
    pub(crate) fn bounds(&self) -> Aabb { vehicle::body(self.pos, 0.3, 0.7) }
    // Trust, NOT ownership/taming. Only a successful accepted interaction
    // consumes a fish, including failed trust rolls. Creative keeps items.
    // Injected result is an explicit QA witness, not a Java RNG claim.
    pub(crate) fn feed(&mut self, inventory: &mut Inventory, mode: GameMode, gain_trust: bool) -> bool {
        if self.trusting || !inventory.held().is_some_and(|s|
            matches!(s.item, ITEM_COD | ITEM_SALMON) && s.count > 0) { return false; }
        if !mode.is_creative() && !inventory.consume_from(inventory.selected, 1) { return false; }
        if gain_trust { self.trusting = true; }
        true
    }
}
