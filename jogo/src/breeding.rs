//! Player-fed livestock, independent of generation, spawning and experimental ecology.
//! Durations are TechCraft defaults on a monotonic 20 Hz simulation tick.
use crate::item::{ItemId, ITEM_CARROT, ITEM_GOLDEN_CARROT, ITEM_WHEAT};
use crate::math::{Aabb, IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::world::World;
use std::collections::HashMap;

pub const LOVE_TICKS: u64 = 600;
pub const COURTSHIP_TICKS: u64 = 60;
pub const COOLDOWN_TICKS: u64 = 6_000;
pub const GROW_TICKS: u64 = 24_000;
pub const PAIR_RANGE: f32 = 2.0;
pub const COURT_APPROACH_RANGE: f32 = 8.0;
pub const COURT_APPROACH_MAX_DY: f32 = 2.0;
pub const COURT_STOP_DISTANCE: f32 = 1.3;
pub(crate) const COURT_CELL_SIZE: i32 = 8;
pub(crate) const CANDIDATES_PER_CELL: usize = 64;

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

    pub(crate) fn ready(self, now: u64) -> bool {
        matches!(self.at(now), Self::InLove { until } if until - now <= LOVE_TICKS - COURTSHIP_TICKS)
    }
}

pub fn age(mob: &Mob, now: u64) -> AnimalAge {
    mob.breeding.at(now)
}

pub fn accepts_food(kind: MobKind, item: ItemId) -> bool {
    match kind {
        MobKind::Sheep | MobKind::Cow | MobKind::MooshroomRed | MobKind::MooshroomBrown => item == ITEM_WHEAT,
        MobKind::Pig => matches!(item, ITEM_CARROT | crate::item::ITEM_POTATO | crate::item::ITEM_BEETROOT),
        MobKind::Chicken => matches!(item, crate::item::ITEM_SEEDS | crate::item::ITEM_MELON_SEEDS
            | crate::item::ITEM_PUMPKIN_SEEDS | crate::item::ITEM_BEETROOT_SEEDS),
        // Generic ITEM_FLOWER is not a dandelion.
        MobKind::Rabbit => matches!(item, ITEM_CARROT | ITEM_GOLDEN_CARROT | crate::dye_palette::DANDELION_ITEM),
        MobKind::Armadillo=>item==crate::item::ITEM_SPIDER_EYE,
        _ => false,
    }
}

const LIVESTOCK_KINDS: [MobKind; 8] = [
    MobKind::Pig, MobKind::Sheep, MobKind::Rabbit, MobKind::Cow, MobKind::Chicken,MobKind::MooshroomRed,MobKind::MooshroomBrown,MobKind::Armadillo,
];

/// Prefiltro único para não sondar o chunk do jogador nem a atração em
/// cada mob quando ele só está segurando um bloco, espada etc.
pub fn is_livestock_food(item: ItemId) -> bool {
    LIVESTOCK_KINDS.into_iter().any(|kind| accepts_food(kind, item))
}

fn same_species(a:MobKind,b:MobKind)->bool{a==b||(a.is_mooshroom()&&b.is_mooshroom())}

fn live_livestock(mob: &Mob) -> bool {
    mob.health.is_finite() && mob.health > 0.0
        && mob.eco_id.is_none()
        && LIVESTOCK_KINDS.contains(&mob.kind)&&!mob.armadillo_rolled()
        && mob.pos.x.is_finite()
        && mob.pos.y.is_finite()
        && mob.pos.z.is_finite()
}

/// A successful call authorizes consuming exactly one held item in Survival.
/// The caller validates the actual slot/stack, interaction ray and click first.
/// Rejected feeds do not prolong love, shorten maturity or consume an item.
pub fn feed(mob: &mut Mob, item: ItemId, now: u64) -> bool {
    if !live_livestock(mob) || !accepts_food(mob.kind, item) {
        return false;
    }
    match age(mob, now) {
        AnimalAge::Adult => {}
        // Java accepts all three rabbit foods when young. The ten-percent
        // reduction is quantized to whole seconds, never resetting the timer.
        AnimalAge::Juvenile { until } if mob.kind == MobKind::Rabbit => {
            let seconds_left = (until - now) / 20;
            let seconds_grown = ((seconds_left as f32) * 0.1_f32) as u64;
            mob.breeding = AnimalAge::Juvenile {
                until: until.saturating_sub(seconds_grown * 20),
            };
            mob.farm_kept = true;
            return true;
        }
        _ => return false,
    }
    mob.farm_kept = true;
    mob.breeding = AnimalAge::InLove {
        until: now.saturating_add(LOVE_TICKS),
    };
    true
}

/// Mesmo feed de jogo; esta rota acrescenta feedback só após o aceite.
pub fn feed_with_hearts(
    mob: &mut Mob,
    item: ItemId,
    now: u64,
    particles: &mut crate::anim::ParticleSystem,
) -> bool {
    if !feed(mob, item, now) {
        return false;
    }
    // A young animal grows rather than entering love. Do not show hearts;
    // the Java happy-villager growth particle is a separate visual gap.
    if matches!(mob.breeding, AnimalAge::InLove { .. }) {
        let center = mob.pos + Vec3::new(0.0, mob.def().height + 0.16, 0.0);
        particles.burst_hearts(center, crate::anim::HeartBurst::Fed);
    }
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

/// Spatial index reused by contact and approach; stores only living,
/// resident animals currently in love, never the surrounding livestock.
#[derive(Default)]
struct LoveGrid {
    cells: HashMap<(i32, i32), Vec<usize>>,
    indices: Vec<usize>,
}

impl LoveGrid {
    fn key(pos: Vec3) -> (i32, i32) {
        let p = pos.block_pos();
        (p.x.div_euclid(COURT_CELL_SIZE), p.z.div_euclid(COURT_CELL_SIZE))
    }

    fn push(&mut self, i: usize, pos: Vec3) {
        self.indices.push(i);
        self.cells.entry(Self::key(pos)).or_default().push(i);
    }

    fn nearby(&self, pos: Vec3) -> impl Iterator<Item = usize> + '_ {
        let (cx, cz) = Self::key(pos);
        (-1..=1).flat_map(move |dz| {
            (-1..=1).flat_map(move |dx| {
                self.cells
                    .get(&(cx + dx, cz + dz))
                    .into_iter()
                    .flat_map(|cell| cell.iter().take(CANDIDATES_PER_CELL).copied())
            })
        })
    }
}

fn resident_love(mob: &Mob, world: &World, now: u64) -> bool {
    matches!(age(mob, now), AnimalAge::InLove { .. })
        && live_livestock(mob)
        && world.is_resident(mob.pos.block_pos())
}

/// Pair player-fed animals on contact, sharing the same local index as
/// the active scheduler. This standalone entry does not set destinations.
pub fn tick(mobs: &mut Vec<Mob>, world: &World, now: u64) -> usize {
    let mut grid = LoveGrid::default();
    let mut kept = 0;
    for (i, mob) in mobs.iter().enumerate() {
        kept += usize::from(mob.farm_kept);
        if mob.breeding.ready(now) && resident_love(mob, world, now) {
            grid.push(i, mob.pos);
        }
    }
    birth_at_contact(mobs, world, now, &grid, kept, &mut |_,_| {})
}

fn birth_at_contact(
    mobs: &mut Vec<Mob>,
    world: &World,
    now: u64,
    grid: &LoveGrid,
    kept: usize,
    on_birth: &mut impl FnMut(Vec3,MobKind),
) -> usize {
    let mut births = 0;
    let capacity = crate::farm_save::CAP.saturating_sub(kept);
    let mut armadillos=if grid.indices.iter().any(|&i|mobs[i].kind==MobKind::Armadillo){
        mobs.iter().filter(|m|m.kind==MobKind::Armadillo&&m.health>0.).count()
    }else{0};
    for &i in &grid.indices {
        if births == capacity { break; }
        let a = &mobs[i];
        if a.kind==MobKind::Armadillo&&armadillos>=crate::armadillo::CAP{continue;}
        if !a.breeding.ready(now) {
            continue;
        }
        let mut partner = None;
        let mut nearest = PAIR_RANGE * PAIR_RANGE;
        for j in grid.nearby(a.pos).filter(|&j| j > i) {
            let b = &mobs[j];
            if a.id == b.id || !same_species(a.kind,b.kind) || !b.breeding.ready(now) {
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
        let child_kind=if mobs[i].kind.is_mooshroom(){
            crate::mooshroom::child_kind(mobs[i].kind,mobs[j].kind,id)
        }else{mobs[i].kind};
        let mut baby = Mob::new(child_kind, mobs[i].pos, id);
        baby.id = id;
        if baby.kind == MobKind::Sheep {
            baby.restore_wool_color(crate::dye_palette::offspring(
                mobs[i].wool_color(), mobs[j].wool_color(), (id >> 1) & 1 != 0,
            ));
        }
        baby.farm_kept = true;
        baby.breeding = AnimalAge::Juvenile {
            until: now.saturating_add(GROW_TICKS),
        };
        let cooldown = AnimalAge::Cooldown {
            until: now.saturating_add(COOLDOWN_TICKS),
        };
        mobs[i].breeding = cooldown;
        mobs[j].breeding = cooldown;
        mobs[i].courtship_target = None;
        mobs[j].courtship_target = None;
        let event_pos = baby.pos + Vec3::new(0.0, baby.def().height + 0.18, 0.0);
        if baby.kind==MobKind::Armadillo{armadillos+=1;}
        mobs.push(baby);
        births += 1;
        on_birth(event_pos,child_kind);
    }
    births
}


/// Choose a reciprocal nearby partner and publish positions for the physics
/// update. No path search: collision prevents passage through obstacles.
fn steer_courtship(mobs: &mut [Mob], grid: &LoveGrid) {
    for &i in &grid.indices {
        let a = &mobs[i];
        if !matches!(a.breeding, AnimalAge::InLove { .. })
            || a.courtship_target.is_some() || a.hurt_timer > 0.0
        {
            continue;
        }
        let mut partner = None;
        let mut nearest = COURT_APPROACH_RANGE * COURT_APPROACH_RANGE;
        for j in grid.nearby(a.pos) {
            let b = &mobs[j];
            if a.id == b.id || !same_species(a.kind,b.kind) || !matches!(b.breeding, AnimalAge::InLove { .. })
                || b.courtship_target.is_some() || b.hurt_timer > 0.0
            {
                continue;
            }
            let delta = b.pos - a.pos;
            let dsq = delta.dot(delta);
            if delta.y.abs() <= COURT_APPROACH_MAX_DY
                && (dsq < nearest || (partner.is_none() && dsq == nearest))
            {
                nearest = dsq;
                partner = Some(j);
            }
        }
        if let Some(j) = partner {
            let (a, b) = (mobs[i].pos, mobs[j].pos);
            mobs[i].courtship_target = Some(b);
            mobs[j].courtship_target = Some(a);
        }
    }
}

/// Active-dimension scheduler. No index lookup/allocations if no animal
/// is in love. Takes no renderer context and never steers ordinary fauna.
pub fn advance(mobs: &mut Vec<Mob>, world: &World, now: u64, pairing_enabled: bool) -> bool {
    advance_with_births(mobs, world, now, pairing_enabled, |_| {})
}

/// Emite uma posição acima de cada cria efetivamente anexada. A chamada
/// é síncrona, sem fila especial/adicional e após travar os pais.
pub fn advance_with_births(
    mobs: &mut Vec<Mob>,
    world: &World,
    now: u64,
    pairing_enabled: bool,
    mut on_birth: impl FnMut(Vec3),
) -> bool {
    advance_with_birth_events(mobs,world,now,pairing_enabled,|pos,_|on_birth(pos))
}

/// Same authoritative birth, with the exact committed child kind.
pub fn advance_with_birth_events(
    mobs:&mut Vec<Mob>,world:&World,now:u64,pairing_enabled:bool,
    mut on_birth:impl FnMut(Vec3,MobKind),
)->bool {
    let mut active = false;
    let mut grid = LoveGrid::default();
    let mut kept = 0;
    for (i, mob) in mobs.iter_mut().enumerate() {
        mob.breeding = mob.breeding.at(now);
        mob.courtship_target = None;
        active |= mob.breeding != AnimalAge::Adult;
        kept += usize::from(mob.farm_kept);
        if pairing_enabled && resident_love(mob, world, now) {
            grid.push(i, mob.pos);
        }
    }
    if grid.indices.len() >= 2 && kept < crate::farm_save::CAP {
        let births = birth_at_contact(mobs, world, now, &grid, kept, &mut on_birth);
        if kept + births < crate::farm_save::CAP {
            steer_courtship(mobs, &grid);
        }
    }
    active
}
