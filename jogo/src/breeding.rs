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
        // Camelo reproduz com cacto; farejador, com sementes de
        // flor-tocha (modelo clássico).
        MobKind::Camel=>item==crate::item::ITEM_CACTUS,
        MobKind::Sniffer=>item==crate::item::ITEM_TORCHFLOWER_SEEDS,
        // Cabra reproduz com trigo; axolote, com balde de peixe
        // tropical (a casca devolve o balde vazio).
        MobKind::Goat=>item==ITEM_WHEAT,
        MobKind::Axolotl=>item==crate::item::ITEM_TROPICAL_FISH_BUCKET,
        // Tartaruga reproduz (e filhote cresce) com alga marinha.
        MobKind::Turtle=>item==crate::item::ITEM_SEAGRASS,
        // Raposa reproduz com baga doce ou luminosa.
        MobKind::Fox=>matches!(item,crate::item::ITEM_SWEET_BERRIES
            |crate::item::ITEM_GLOW_BERRIES),
        // Panda reproduz com bambu (e exige bambu plantado
        // perto — ver feed_in_world).
        MobKind::Panda=>item==crate::panda::ITEM_BAMBU,
        // Hoglin reproduz com fungo carmesim (infernal);
        // strider, com fungo distorcido.
        MobKind::Hoglin=>item==crate::item::ITEM_INFERNAL_FUNGUS,
        MobKind::Strider=>item==crate::fauna_infernal::ITEM_FUNGO_DISTORCIDO,
        _ => false,
    }
}

const LIVESTOCK_KINDS: [MobKind; 17] = [
    MobKind::Pig, MobKind::Sheep, MobKind::Rabbit, MobKind::Cow, MobKind::Chicken,MobKind::MooshroomRed,MobKind::MooshroomBrown,MobKind::Armadillo,MobKind::Camel,MobKind::Sniffer,MobKind::Goat,MobKind::Axolotl,MobKind::Turtle,MobKind::Fox,MobKind::Panda,    MobKind::Hoglin,MobKind::Strider,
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

fn juvenile_feed_enabled(mob:&Mob)->bool{
    // Existing source-backed whole-second growth reduction is reused for
    // the narrow cow/mooshroom wheat route. Java forced-age accumulation
    // and happy-villager particles are separate, not claimed here.
    // Common animal subclasses use the existing shared age-up contract;
    // do not add other species with overridden interaction paths here.
    #[cfg(feature="qa-common-juvenile-feed")]
    if matches!(mob.kind,MobKind::Pig|MobKind::Sheep|MobKind::Chicken){return true;}
    #[cfg(feature="qa-bovine-juvenile-feed")]
    if matches!(mob.kind,MobKind::Cow|MobKind::MooshroomRed|MobKind::MooshroomBrown){return true;}
    #[cfg(feature="qa-goat-egg-juvenile-feed")]
    if mob.kind==MobKind::Goat&&mob.egg_spawned()&&mob.goat_source_traits_for_age(true).is_some_and(|t|t.baby&&t.horns==0){return true;}
    #[cfg(feature="qa-armadillo-juvenile-feed")]
    if mob.armadillo_source_threat_selected()&&mob.kind==MobKind::Armadillo{return true;}
    matches!(mob.kind,MobKind::Rabbit|MobKind::Turtle|MobKind::Panda)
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
        // Whole-second quantization is shared by the existing animals.
        // Selected Armadillo admission is verified separately in Java
        // 1.21.1; forced-age accumulator/particles remain out of scope.
        AnimalAge::Juvenile { until }
            if juvenile_feed_enabled(mob) =>
        {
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

/// G64 juvenile growth arithmetic, admitted only by the normal-world
/// Armadillo ray interaction. Do not select signed QA flags or reset age.
#[cfg(feature="qa-armadillo-ordinary-interactions")]
pub(crate) fn feed_armadillo_juvenile_ordinary(mob:&mut Mob,item:ItemId,now:u64)->bool {
    if mob.kind!=MobKind::Armadillo||mob.id==0||!live_livestock(mob)||!accepts_food(mob.kind,item){return false;}
    let AnimalAge::Juvenile{until}=age(mob,now)else{return false;};
    let seconds_left=(until-now)/20;
    let seconds_grown=((seconds_left as f32)*0.1_f32) as u64;
    mob.breeding=AnimalAge::Juvenile{until:until.saturating_sub(seconds_grown*20)};
    mob.farm_kept=true;
    true
}

/// Ordinary food-born goat only; the actual ray owns admission and debit.
/// Retain the existing FARM age and legacy horn/trait semantics unchanged.
#[cfg(feature="qa-goat-ordinary-juvenile-feed")]
pub(crate) fn feed_goat_juvenile_ordinary(mob:&mut Mob,item:ItemId,now:u64)->bool{
    if !mob.ordinary_bred_goat_juvenile()||!live_livestock(mob)||!accepts_food(mob.kind,item){return false;}
    let AnimalAge::Juvenile{until}=age(mob,now)else{return false;};
    let seconds_left=(until-now)/20;
    let seconds_grown=((seconds_left as f32)*0.1_f32) as u64;
    mob.breeding=AnimalAge::Juvenile{until:until.saturating_sub(seconds_grown*20)};
    true
}
#[cfg(all(test,feature="qa-goat-ordinary-juvenile-feed"))]
#[test]
fn ordinary_goat_juvenile_whole_second_boundaries(){
    let mut m=Mob::new(MobKind::Goat,Vec3::new(5.5,160.,5.5),(1u64<<63)|9);
    m.id=(1u64<<63)|9; // same namespace assignment as birth_at_contact
    m.farm_kept=true;
    for (left,expected) in [(199,199),(200,180),(24000,21600),(21600,19440)]{
        m.breeding=AnimalAge::Juvenile{until:400+left};
        let horns=m.goat_horns();let dmg=m.def().damage;
        assert!(feed_goat_juvenile_ordinary(&mut m,ITEM_WHEAT,400));
        assert_eq!(m.breeding,AnimalAge::Juvenile{until:400+expected});
        assert_eq!(m.goat_horns(),horns);assert_eq!(m.def().damage,dmg);
    }
    m.breeding=AnimalAge::Juvenile{until:400};
    assert!(!feed_goat_juvenile_ordinary(&mut m,ITEM_WHEAT,400));
    let mut low=Mob::new(MobKind::Goat,m.pos,9);low.farm_kept=true;
    low.breeding=AnimalAge::Juvenile{until:24400};
    assert!(!feed_goat_juvenile_ordinary(&mut low,ITEM_WHEAT,400));
    assert_eq!(low.breeding,AnimalAge::Juvenile{until:24400});
    println!("GOAT_ORDINARY_FEED_QUANTIZATION_OK 199_200=1 expired_refused=1 low_id_refused=1 legacy_traits_unchanged=1");
}

/// Feed com o mundo à mão: panda só entra em amor com bambu
/// plantado por perto (clássico: 8+ bambus num raio de 5);
/// sem moita, recusa sem consumir. Filhote de panda come e
/// cresce mesmo sem moita. Os demais vão pelo `feed` comum.
pub fn feed_in_world(mob: &mut Mob, item: ItemId, now: u64, world: &World) -> bool {
    if mob.kind == MobKind::Panda
        && item == crate::panda::ITEM_BAMBU
        && matches!(age(mob, now), AnimalAge::Adult)
        && crate::panda::bambus_perto(
            world,
            mob.pos.block_pos(),
            crate::panda::BREED_BAMBOO_RADIUS,
        ) < crate::panda::BREED_BAMBOO_NEAR
    {
        return false;
    }
    feed(mob, item, now)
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
    hearts_if_love(mob, particles);
    true
}

/// Idem, com a regra do panda (bambu plantado perto).
pub fn feed_with_hearts_in_world(
    mob: &mut Mob,
    item: ItemId,
    now: u64,
    world: &World,
    particles: &mut crate::anim::ParticleSystem,
) -> bool {
    if !feed_in_world(mob, item, now, world) {
        return false;
    }
    hearts_if_love(mob, particles);
    true
}

fn hearts_if_love(mob: &Mob, particles: &mut crate::anim::ParticleSystem) {
    // A young animal grows rather than entering love. Do not show hearts;
    // the Java happy-villager growth particle is a separate visual gap.
    if matches!(mob.breeding, AnimalAge::InLove { .. }) {
        let center = mob.pos + Vec3::new(0.0, mob.def().height + 0.16, 0.0);
        particles.burst_hearts(center, crate::anim::HeartBurst::Fed);
    }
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

pub(crate) fn accessible(world: &World, a: &Mob, b: &Mob) -> bool {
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
        if mobs[i].kind == MobKind::Turtle {
            // Clássico: nada de filhote na hora — a fêmea (a
            // primeira do par) fica grávida e volta à praia natal
            // p/ botar; os dois entram em recarga. Sem nascimento
            // p/ contar no teto do curral.
            let cooldown = AnimalAge::Cooldown {
                until: now.saturating_add(COOLDOWN_TICKS),
            };
            mobs[i].breeding = cooldown;
            mobs[j].breeding = cooldown;
            mobs[i].courtship_target = None;
            mobs[j].courtship_target = None;
            mobs[i].make_turtle_pregnant();
            mobs[i].farm_kept = true;
            mobs[j].farm_kept = true;
            continue;
        }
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
        if baby.kind == MobKind::Panda {
            // Genes: um de cada pai, com mutação rara (panda.rs).
            let (principal, oculto) = crate::panda::genes_do_filhote(
                mobs[i].panda_genes(),
                mobs[j].panda_genes(),
                (id, id >> 21, id >> 42),
            );
            baby.set_panda_genes(principal, oculto);
        }
        if baby.kind == MobKind::Fox {
            // Filhote de reprodução herda a variante do primeiro
            // pai e confia no jogador (não foge), como no clássico.
            baby.set_fox_variant(mobs[i].fox_variant());
            baby.make_fox_trusting();
        }
        if baby.kind == MobKind::Sheep {
            baby.restore_wool_color(crate::dye_palette::offspring(
                mobs[i].wool_color(), mobs[j].wool_color(), (id >> 1) & 1 != 0,
            ));
        }
        baby.farm_kept = true;
        baby.breeding = AnimalAge::Juvenile {
            until: now.saturating_add(GROW_TICKS),
        };
        #[cfg(feature="qa-spawn-egg-goat-native")]
        if baby.kind==MobKind::Goat&&(mobs[i].egg_spawned()||mobs[j].egg_spawned()){
            // Same source-finalization state on a naturally food-bred
            // selected offspring; the existing birth ID remains intact.
            let p=baby.pos.block_pos();let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(world.seed^id,now,crate::chunk::ChunkPos::from_world(p.x,p.z));
            let Some(t)=crate::goat_egg_traits::Traits::child_from_parents(mobs[i].goat_parent_traits(),mobs[j].goat_parent_traits(),&mut draw)else{continue};
            if !baby.mark_goat_source(t){continue;}
        }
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
        #[cfg(feature="qa-spawn-egg-goat-native")] mob.sync_goat_source_age();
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
