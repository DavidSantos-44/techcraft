//! Player-fed livestock, independent of generation, spawning and experimental ecology.
//! Durations are TechCraft defaults on a monotonic 20 Hz simulation tick.
use crate::item::{ItemId, ITEM_CARROT, ITEM_GOLDEN_CARROT, ITEM_WHEAT};
use crate::math::{Aabb, IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::world::World;

pub const LOVE_TICKS: u64 = 600;
pub const COURTSHIP_TICKS: u64 = 60;
pub const COOLDOWN_TICKS: u64 = 6_000;
pub const GROW_TICKS: u64 = 24_000;
pub const PAIR_RANGE: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnimalAge {
    #[default]
    Adult,
    InLove {
        until: u64,
    },
    Cooldown {
        until: u64,
    },
    Juvenile {
        until: u64,
    },
}

impl AnimalAge {
    pub fn at(self, now: u64) -> Self {
        match self {
            Self::InLove { until } | Self::Cooldown { until } | Self::Juvenile { until }
                if now >= until =>
            {
                Self::Adult
            }
            _ => self,
        }
    }

    fn ready(self, now: u64) -> bool {
        matches!(self.at(now), Self::InLove { until } if until - now <= LOVE_TICKS - COURTSHIP_TICKS)
    }
}

pub fn age(mob: &Mob, now: u64) -> AnimalAge {
    mob.breeding.at(now)
}

pub fn accepts_food(kind: MobKind, item: ItemId) -> bool {
    match kind {
        MobKind::Sheep | MobKind::Cow => item == ITEM_WHEAT,
        MobKind::Pig => item == ITEM_CARROT,
        MobKind::Chicken => matches!(item, crate::item::ITEM_SEEDS | crate::item::ITEM_MELON_SEEDS),
        // No distinct dandelion item exists; generic ITEM_FLOWER is not one.
        MobKind::Rabbit => matches!(item, ITEM_CARROT | ITEM_GOLDEN_CARROT),
        _ => false,
    }
}

const LIVESTOCK_KINDS: [MobKind; 5] = [
    MobKind::Pig, MobKind::Sheep, MobKind::Rabbit, MobKind::Cow, MobKind::Chicken,
];

/// Prefiltro único para não sondar o chunk do jogador nem a atração em
/// cada mob quando ele só está segurando um bloco, espada etc.
pub fn is_livestock_food(item: ItemId) -> bool {
    LIVESTOCK_KINDS.into_iter().any(|kind| accepts_food(kind, item))
}

fn live_livestock(mob: &Mob) -> bool {
    mob.health > 0.0
        && mob.eco_id.is_none()
        && LIVESTOCK_KINDS.contains(&mob.kind)
        && mob.pos.x.is_finite()
        && mob.pos.y.is_finite()
        && mob.pos.z.is_finite()
}

/// A successful call authorizes consuming exactly one held item in Survival.
/// The caller validates the actual slot/stack, interaction ray and click first.
/// Rejected feeds do not prolong love, shorten maturity or consume an item.
pub fn feed(mob: &mut Mob, item: ItemId, now: u64) -> bool {
    if !live_livestock(mob) || !accepts_food(mob.kind, item) || age(mob, now) != AnimalAge::Adult {
        return false;
    }
    mob.farm_kept = true;
    mob.breeding = AnimalAge::InLove {
        until: now.saturating_add(LOVE_TICKS),
    };
    true
}

fn center(mob: &Mob) -> Vec3 {
    mob.pos + Vec3::new(0.0, mob.def().height * 0.5, 0.0)
}

fn segment_hits_box(a: Vec3, b: Vec3, bb: Aabb) -> bool {
    let d = b - a;
    let (mut start, mut end) = (0.0f32, 1.0f32);
    for (o, dir, min, max) in [
        (a.x, d.x, bb.min.x, bb.max.x),
        (a.y, d.y, bb.min.y, bb.max.y),
        (a.z, d.z, bb.min.z, bb.max.z),
    ] {
        if dir == 0.0 {
            if o < min || o > max {
                return false;
            }
        } else {
            let l = (min - o) / dir;
            let h = (max - o) / dir;
            start = start.max(l.min(h));
            end = end.min(l.max(h));
            if start > end {
                return false;
            }
        }
    }
    true
}

fn accessible(world: &World, a: &Mob, b: &Mob) -> bool {
    let a = center(a);
    let b = center(b);
    let lo = Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)).block_pos();
    let hi = Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)).block_pos();
    // World collision boxes already include the protruding top of fences below.
    for y in lo.y..=hi.y {
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                let p = IVec3::new(x, y, z);
                if !world.is_resident(p) {
                    return false;
                }
                // A rabbit's center can see through the rails even when
                // the closed gate separates the two pens.
                let origin = Vec3::new(x as f32, y as f32, z as f32);
                if (matches!(
                    crate::block::gate_info(world.get_block(p)),
                    Some((false, _))
                ) && segment_hits_box(
                    a,
                    b,
                    Aabb {
                        min: origin,
                        max: origin + Vec3::new(1.0, 1.0, 1.0),
                    },
                )) || world
                    .collision_boxes(p)
                    .into_iter()
                    .any(|bb| segment_hits_box(a, b, bb))
                {
                    return false;
                }
            }
        }
    }
    true
}

/// Pair player-fed animals once per simulation tick, not per render frame.
/// Nearby unlike/juvenile/cooling animals never pair. Locks are committed before
/// appending, so three fed animals cannot reuse a parent in the same tick.
/// Parents already occupy valid spawn space; spawn at the first parent's feet.
pub fn tick(mobs: &mut Vec<Mob>, world: &World, now: u64) -> usize {
    let adults = mobs.len();
    let mut births = 0;
    let capacity = crate::farm_save::CAP.saturating_sub(mobs.iter().filter(|m| m.farm_kept).count());
    for i in 0..adults {
        if births == capacity { break; }
        let a = &mobs[i];
        if !a.breeding.ready(now) || !live_livestock(a) || !world.is_resident(a.pos.block_pos()) {
            continue;
        }
        let mut partner = None;
        let mut nearest = PAIR_RANGE * PAIR_RANGE;
        for (j, b) in mobs.iter().enumerate().take(adults).skip(i + 1) {
            if a.id == b.id || b.kind != a.kind || !b.breeding.ready(now) || !live_livestock(b) {
                continue;
            }
            let delta = b.pos - a.pos;
            let dsq = delta.dot(delta);
            if (dsq < nearest || (partner.is_none() && dsq == nearest)) && accessible(world, a, b) {
                nearest = dsq;
                partner = Some(j);
            }
        }
        let Some(j) = partner else { continue };
        // Separate deterministic IDs for same-tick pairs. Mob::new normalizes odd.
        let mut id = now.wrapping_mul(0x9e3779b97f4a7c15)
            ^ mobs[i].id.rotate_left(17)
            ^ mobs[j].id.rotate_left(41);
        // Wildlife usa o namespace baixo. Aldeões pré-existentes
        // preservam ID e ainda são checados junto aos pais/filhotes.
        id |= (1 << 63) | 1;
        while mobs.iter().any(|mob| mob.id == id) {
            id = id.wrapping_add(2) | (1 << 63);
        }
        let mut baby = Mob::new(mobs[i].kind, mobs[i].pos, id);
        baby.id = id;
        baby.farm_kept = true;
        baby.breeding = AnimalAge::Juvenile {
            until: now.saturating_add(GROW_TICKS),
        };
        let cooldown = AnimalAge::Cooldown {
            until: now.saturating_add(COOLDOWN_TICKS),
        };
        mobs[i].breeding = cooldown;
        mobs[j].breeding = cooldown;
        mobs.push(baby);
        births += 1;
    }
    births
}


/// Active dimension scheduler: no pairing scan unless a fed adult finished courtship.
pub fn advance(mobs: &mut Vec<Mob>, world: &World, now: u64, pairing_enabled: bool) -> bool {
    let (mut active, mut pair) = (false, false);
    for mob in mobs.iter_mut() {
        mob.breeding = mob.breeding.at(now);
        active |= mob.breeding != AnimalAge::Adult;
        pair |= mob.breeding.ready(now);
    }
    if pairing_enabled && pair {
        tick(mobs, world, now);
    }
    active
}
