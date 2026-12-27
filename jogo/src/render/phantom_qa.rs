//! Encontro isolado. Nenhum save comum ou gerador normal pode instanciá-lo.
use super::{App, DroppedItem, GameMode, ItemStack, ShellScreen, Vec3};
use crate::chunk::ChunkPos;
use crate::dimension::Dimension;
use crate::endgame::ray_hit_aabb;
use crate::phantom_attempt::{JavaAttemptClock, JavaChunkOccupation, JavaWorldClock,
    NaturalPhantomPlan, NaturalPhantomPlanner, NaturalPhantomTick};
use crate::phantom_flight::{Flight, LivingPhantom, Perception};
use crate::raycast::raycast_collision;
use crate::world::World;
use std::time::Duration;

// Parâmetros da arena de QA, não distribuição/atributos verificados em Java.
const HEALTH: f32 = 20.0;
const IMPACT_DAMAGE: f32 = 4.0;
const BURN_PERIOD: u8 = 20;
const REACH: f32 = 3.8;

pub(super) struct Encounter {
    members: Vec<Member>,
    pending_rewards: Vec<Vec3>,
    seed: u64,
    scope: EncounterScope,
}

struct Member {
    flight: Flight,
    health: f32,
    burn_ticks: u8,
}

#[derive(Clone, Copy)]
enum EncounterScope {
    Fixed,
    Clock,
    NaturalPreview,
    #[cfg(test)]
    Fixture,
}

/// Chave não usada pelo lançador público. O escopo e a assinatura
/// ainda são obrigatórios: a variável por si só não muda outro mundo.
pub(super) const TIMING_ENV: &str = "TECHCRAFT_QA_PHANTOM_TIMING";
// Esta chave só é consultada depois de o save entrar no escopo v47.
pub(super) const NATURAL_ENV: &str = "TECHCRAFT_QA_PHANTOM_NATURAL";
pub(super) struct TimingTrial {
    pub(super) root: std::path::PathBuf,
    pub(super) clock: JavaWorldClock,
    pub(super) occupied: JavaChunkOccupation,
    natural: Option<NaturalPhantomPlanner>,
    frame_remainder: Duration,
}

impl TimingTrial {
    pub(super) fn new(root: &std::path::Path, snapshot: Option<(JavaWorldClock,JavaChunkOccupation)>) -> Self {
        let (clock, occupied) = snapshot.unwrap_or_else(|| (JavaWorldClock::from_ticks(16_800,0), JavaChunkOccupation::default()));
        Self {
            root: root.into(), clock, occupied,
            natural: None, frame_remainder: Duration::ZERO,
        }
    }
    pub(super) fn from_natural(
        root: &std::path::Path, seed: u64, snapshot: crate::save::PhantomNaturalSnapshot,
    ) -> (Self, Option<Box<Encounter>>) {
        let mut timing = Self::new(root, Some((snapshot.clock, snapshot.occupied)));
        timing.natural = Some(snapshot.planner);
        let encounter = (!snapshot.flock.is_empty()).then(|| Box::new(Encounter {
            seed, scope: EncounterScope::NaturalPreview, pending_rewards: Vec::new(),
            members: snapshot.flock.into_iter().map(|m| Member {
                flight: m.flight, health: m.health, burn_ticks: m.burn_ticks,
            }).collect(),
        }));
        (timing, encounter)
    }

    pub(super) fn persist(&self, path: &std::path::Path, base: Vec<u8>, encounter: Option<&Encounter>, visual_day_fraction: f32)
        -> Result<(), crate::save::SaveError>
    {
        if let Some(planner) = self.natural {
            let flock = match encounter {
                Some(encounter) if encounter.is_natural() => encounter.members.iter().map(|m| LivingPhantom {
                    flight: m.flight, health: m.health, burn_ticks: m.burn_ticks,
                }).collect(),
                Some(_) => return Err(crate::save::SaveError::CorruptChunk),
                None => Vec::new(),
            };
            crate::save::save_natural_phantom(path, &self.root, base, &crate::save::PhantomNaturalSnapshot {
                clock: self.clock, visual_day_fraction, occupied: self.occupied.clone(), planner, flock,
            })
        } else {
            crate::save::save_clock_trial_timing(path, &self.root, base, self.clock, &self.occupied)
        }
    }

}

#[derive(Default)]
pub(super) struct ClockTrial {
    clock: JavaAttemptClock,
    frame_remainder: Duration,
}

impl ClockTrial {
    pub(super) fn from_save(world: &World, has_visual: bool) -> Result<Option<Self>, String> {
        use crate::phantom_arena::{clock_state, ArenaState};
        match clock_state(world) {
            Some(ArenaState::Spent) => Ok(None),
            Some(ArenaState::Ready) if has_visual => Ok(Some(Self::default())),
            Some(ArenaState::Ready) => Err("A bancada do relógio precisa da textura local do phantom".into()),
            None => Err("Este arquivo não tem a assinatura da bancada do relógio".into()),
        }
    }
}

impl Encounter {
    fn new(world: &World, scope: EncounterScope, flights: impl IntoIterator<Item = Flight>) -> Box<Self> {
        let members = flights.into_iter()
            .map(|flight| Member { flight, health: HEALTH, burn_ticks: 0 })
            .collect();
        Box::new(Self { members, pending_rewards: Vec::new(), seed: world.seed, scope })
    }

    #[cfg(test)]
    fn for_fixture(world: &World, center: Vec3, phase_seed: u64) -> Option<Box<Self>> {
        Some(Self::new(world, EncounterScope::Fixture, [Flight::new(world, center, phase_seed)?]))
    }

    pub(super) fn from_arena(world: &World, has_visual: bool) -> Result<Option<Box<Self>>, String> {
        use crate::phantom_arena::{arena_state, ArenaState, FLY_START};
        match arena_state(world) {
            Some(ArenaState::Spent) => Ok(None),
            Some(ArenaState::Ready) if has_visual => {
                let flight = Flight::new(world, FLY_START, 0).ok_or("O ponto de voo da arena não está livre")?;
                Ok(Some(Self::new(world, EncounterScope::Fixed, [flight])))
            }
            Some(ArenaState::Ready) => Err("A arena precisa da textura do phantom da sua instalação do Minecraft Java; nenhum phantom foi ativado".into()),
            None => Err("Este arquivo não tem a assinatura da arena descartável do phantom".into()),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.members.len()
    }

    pub(super) fn visible_flights<'a>(&'a self, world: &'a World) -> impl Iterator<Item = &'a Flight> {
        self.members.iter().filter_map(move |member| {
            let flight = &member.flight;
            (self.matches(world) && world.is_resident(flight.center.block_pos())).then_some(flight)
        })
    }

    /// Only resident living members in the active matching world;
    /// the armadillo scanner does not modify or wake the encounter.
    pub(super) fn undead_threat_positions<'a>(&'a self,world:&'a World)->impl Iterator<Item=Vec3>+'a{
        self.members.iter().filter_map(move|m|(m.health>0.&&self.matches(world)&&world.is_resident(m.flight.center.block_pos())).then_some(m.flight.center))
    }
    #[cfg(feature="qa-slime-census-carriers")]
    pub(super) fn census_bodies<'a>(&'a self,world:&'a World)->impl Iterator<Item=crate::slime_population::ExternalBody>+'a{
        use crate::slime_population::{ExternalBody,Persistence};
        let source=if self.is_natural(){Persistence::No}else{Persistence::Unknown};
        self.members.iter().filter(move |_|self.matches(world)).map(move |m|ExternalBody{pos:m.flight.center,health:m.health,evidence:source})
    }
    pub(super) fn is_natural(&self) -> bool {
        matches!(self.scope, EncounterScope::NaturalPreview)
    }

    fn matches(&self, world: &World) -> bool {
        world.dimension == Dimension::Overworld && self.seed == world.seed
    }
}

impl App {
    pub(super) fn tick_phantom_timing_trial(&mut self, dt: f32) {
        if self.screen != ShellScreen::Playing || self.survival.is_dead() { return; }
        let Some(session) = self.phantom_timing.as_mut() else { return; };
        let Ok(elapsed) = Duration::try_from_secs_f32(dt) else { return; };
        const STEP: Duration = Duration::from_millis(50);
        session.frame_remainder += elapsed.min(Duration::from_millis(250));
        let ticks = (session.frame_remainder.as_millis() / 50) as u32;
        if ticks == 0 { return; }
        session.frame_remainder -= STEP * ticks;
        let natural = session.natural.is_some();
        let overworld = self.world.dimension == Dimension::Overworld;
        if natural && !overworld && !self.track_phantom_rest {
            self.survival.phantom_rest.advance(ticks as f32 * 0.05);
        }
        let player = [[f64::from(self.player.pos.x), f64::from(self.player.pos.z)]];
        let mut stepped = 0;
        // Aplique a ocupação até o tick da tentativa, não até o fim do frame.
        // Depois da última tentativa, os ticks restantes podem ser agrupados.
        while overworld && stepped < ticks && (natural || self.phantom_clock_trial.is_some()) {
            self.advance_phantom_timing(1, true, player);
            if natural {
                self.step_phantom_natural_preview();
            } else {
                self.step_phantom_clock_trial();
            }
            stepped += 1;
        }
        self.advance_phantom_timing(ticks - stepped, overworld, player);
    }

    fn step_phantom_natural_preview(&mut self) {
        use crate::phantom_flight::SpawnPlayer;
        let Some(timing) = self.phantom_timing.as_mut() else { return; };
        let Some(planner) = timing.natural.as_mut() else { return; };
        if !self.track_phantom_rest {
            self.survival.phantom_rest.advance(0.05);
        }
        let rain = self.weather.intensity;
        let thunder = if self.weather.kind == crate::weather::WeatherKind::Thunder { rain } else { 0.0 };
        let plan = planner.tick(&self.world, NaturalPhantomTick {
            // O save assinado foi aceito com a textura presente.
            running: true, visual_ready: true,
            player: SpawnPlayer {
                feet: self.player.pos, mode: self.survival.mode, dark: false,
                hostile_spawns: true, insomnia_spawns: true,
            },
            difficulty: self.settings.difficulty,
            rest: &self.survival.phantom_rest,
            timing: timing.clock, occupied: &timing.occupied,
            visual_day_fraction: self.day.time_of_day, rain, thunder,
        });
        if let NaturalPhantomPlan::Flock(flights) = plan {
            // Limite experimental da bancada. Nenhuma fila de entidades
            // fica à espera de uma segunda tentativa ou de outro mundo.
            if self.phantom_qa.is_none() {
                self.phantom_qa = Some(Encounter::new(&self.world, EncounterScope::NaturalPreview, flights));
            }
        }
    }

    fn advance_phantom_timing(&mut self, ticks: u32, overworld: bool, player: [[f64; 2]; 1]) {
        if ticks == 0 { return; }
        let Some(session) = self.phantom_timing.as_mut() else { return; };
        session.clock.advance(u64::from(ticks), true);
        if !overworld { return; }
        // Na bancada, somente o conjunto residente acumula ocupação.
        for chunk in self.world.chunks() {
            session.occupied.record(u64::from(ticks), chunk.pos, true, true, player);
        }
    }

    pub(super) fn tick_phantom_clock_trial(&mut self, dt: f32) {
        if self.phantom_timing.is_some() || self.screen != ShellScreen::Playing || self.survival.is_dead() {
            return;
        }
        let Some(trial) = self.phantom_clock_trial.as_mut() else { return; };
        let Ok(dt) = Duration::try_from_secs_f32(dt) else { return; };
        const STEP: Duration = Duration::from_millis(50);
        trial.frame_remainder += dt.min(Duration::from_millis(250));
        let ticks = (trial.frame_remainder.as_millis() / 50) as u32;
        trial.frame_remainder -= STEP * ticks;
        for _ in 0..ticks {
            if self.phantom_clock_trial.is_none() { break; }
            self.step_phantom_clock_trial();
        }
    }

    fn step_phantom_clock_trial(&mut self) {
        use crate::phantom_arena::{clock_state, ArenaState};
        use crate::phantom_attempt::{java_overworld_sky_darken, java_regional_difficulty_at,
            java_sky_allows_attempt, materialize_java_flock, plan_java_survival_group, JavaAttemptTick};
        use crate::{phantom_flight::SpawnPlayer, shell::Difficulty};
        if clock_state(&self.world) != Some(ArenaState::Ready) {
            self.phantom_clock_trial = None;
            return;
        }
        let Some(trial) = self.phantom_clock_trial.as_mut() else { return; };
        let is_dark = || self.phantom_timing.as_ref().map_or_else(
            || !self.day.is_day(),
            |timing| {
                let rain = self.weather.intensity;
                // Intensidades da bancada; a simulação de clima normal
                // não depende desta consulta nem é alterada por ela.
                let thunder = if self.weather.kind == crate::weather::WeatherKind::Thunder { rain } else { 0.0 };
                java_overworld_sky_darken(timing.clock.day_ticks(), rain, thunder)
                    .is_some_and(|light| java_sky_allows_attempt(true, light))
            },
        );
        let tick = trial.clock.tick_with_sky(true, true, true, is_dark, |_| 0);
        if tick != JavaAttemptTick::Due { return; }
        let dark = true;
        let player = SpawnPlayer {
            feet: self.player.pos,
            mode: self.survival.mode,
            dark,
            hostile_spawns: true,
            insomnia_spawns: true,
        };
        let effective_difficulty = self.phantom_timing.as_ref().map_or(2.0, |timing| {
            let at = player.feet.block_pos();
            let chunk = ChunkPos::from_world(at.x, at.z);
            java_regional_difficulty_at(
                Difficulty::Normal,
                timing.clock.day_ticks(),
                timing.occupied.at(chunk, self.world.is_resident(at)),
            )
        });
        // Bancada controlada, não RNG natural. Uma amostra regional de 0,55
        // recusa o primeiro dia e exercita a consulta real na bancada opt-in.
        let timed = self.phantom_timing.is_some();
        let regional_roll = if timed { 0.55 } else { 0.25 };
        let mut draws = 0;
        let planned = plan_java_survival_group(tick, &self.world, &self.survival.phantom_rest,
            player, Difficulty::Normal, effective_difficulty, || regional_roll, |bound| {
                draws += 1;
                match (draws, bound) {
                    (1, bound) => bound - 1,
                    (2, 15) => 0,
                    (5, 3) => if timed { 2 } else { 0 },
                    (3, 21) => 15,
                    (4, 21) => 10,
                    _ => bound,
                }
            }, 7);
        let Some(group) = planned else { return; };
        self.phantom_qa = if timed {
            let Some(flights) = materialize_java_flock(&self.world, group, |i| 7 + 341 * u64::from(i)) else { return; };
            Some(Encounter::new(&self.world, EncounterScope::Clock, flights))
        } else {
            debug_assert_eq!(group.count, 1);
            Some(Encounter::new(&self.world, EncounterScope::Clock, [group.accepted]))
        };
        self.phantom_clock_trial = None;
    }

    pub(super) fn tick_phantom_qa(&mut self, dt: f32) {
        let Some(active) = self.phantom_qa.as_mut() else { return; };
        if !active.matches(&self.world) {
            // Atravessar o portal não mata nem move os phantoms da superfície.
            if !active.is_natural() || self.world.dimension == Dimension::Overworld {
                self.phantom_qa = None;
            }
            return;
        }
        let Ok(elapsed) = Duration::try_from_secs_f32(dt) else { return; };
        let prey = (self.survival.mode == GameMode::Survival && !self.survival.is_dead())
            .then(|| self.player.aabb());
        let daytime = self.day.is_day() && !self.weather.kind.is_precipitating();
        let mut impacts = [None; 4];
        for (member, impact) in active.members.iter_mut().zip(&mut impacts) {
            let center = member.flight.center;
            let sunny = daytime && self.world.is_resident(center.block_pos())
                && crate::weather::exposed_to_sky(&self.world, center.block_pos());
            let report = member.flight.advance(&self.world, Perception {
                target: prey, cat: None, sun_exposed: sunny,
            }, elapsed);
            if report.sunny_steps > 0 {
                member.burn_ticks = member.burn_ticks.saturating_add(report.sunny_steps);
                if member.burn_ticks >= BURN_PERIOD {
                    member.burn_ticks -= BURN_PERIOD;
                    member.health -= 2.;
                }
            } else if !sunny {
                member.burn_ticks = 0;
            }
            if member.health > 0. && report.impacts > 0 && prey.is_some() {
                *impact = Some(member.flight.center);
            }
        }
        active.members.retain(|member| member.health > 0.);
        self.finish_phantom_qa_if_empty();
        for source in impacts.into_iter().flatten() {
            if self.survival.is_dead() { break; }
            let damage = self.hostile_damage(IMPACT_DAMAGE);
            if !self.try_shield_block(source - self.player.pos, damage) {
                let (applied, _) = self.survival.damage_reduced(damage, &self.items);
                if applied > 0. {
                    let away = self.player.pos - source;
                    self.player.knockback =
                        self.player.knockback + Vec3::new(away.x, 0., away.z).normalized() * 1.5;
                }
            }
        }
    }

    pub(super) fn attack_phantom_qa(&mut self, eye: Vec3, dir: Vec3) -> bool {
        let Some(active) = self.phantom_qa.as_ref() else {
            return false;
        };
        if !active.matches(&self.world) || self.survival.is_dead() {
            return false;
        }
        let Some((index, distance)) = active.members.iter().enumerate()
            .filter(|(_, member)| self.world.is_resident(member.flight.center.block_pos()))
            .filter_map(|(index, member)| ray_hit_aabb(member.flight.bounds(), eye, dir, REACH)
                .map(|distance| (index, distance)))
            .min_by(|a, b| a.1.total_cmp(&b.1)) else { return false; };
        if raycast_collision(&self.world, eye, dir, distance).is_some()
            || super::nearest_mob_hit(&self.mobs, eye, dir, distance).is_some()
        {
            return false;
        }
        if self.attack_cooldown > 0. {
            return true;
        }
        self.attack_cooldown = 0.4;
        self.breaking.reset();
        self.viewmodel.trigger_swing();
        let damage = if self.survival.mode.is_creative() {
            HEALTH
        } else {
            super::attack_damage(self.held_stack(), &self.items)
                + self.survival.effects.attack_bonus()
        };
        let active = self.phantom_qa.as_mut().expect("encontro ainda ativo");
        active.members[index].health -= damage.max(0.);
        let dead = active.members[index].health <= 0.;
        if self.survival.mode == GameMode::Survival {
            crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
        }
        if dead {
            self.remove_phantom_qa_member(index, self.survival.mode == GameMode::Survival);
        }
        true
    }

    fn remove_phantom_qa_member(&mut self, index: usize, reward: bool) {
        let Some(encounter) = self.phantom_qa.as_mut() else { return; };
        let member = encounter.members.remove(index);
        let immediate = reward && matches!(encounter.scope, EncounterScope::NaturalPreview);
        if reward && !immediate {
            encounter.pending_rewards.push(member.flight.center);
        }
        if immediate {
            self.drop_phantom_reward(member.flight.center);
        }
        self.finish_phantom_qa_if_empty();
    }

    fn drop_phantom_reward(&mut self, center: Vec3) {
        let stack = ItemStack::new(&self.items, crate::item::ITEM_PHANTOM_MEMBRANE, 1);
        self.drops.push(DroppedItem::new(stack, center, Vec3::ZERO));
        self.orbs.extend(super::split_xp_orbs(5, center));
    }

    fn finish_phantom_qa_if_empty(&mut self) {
        if !self.phantom_qa.as_ref().is_some_and(|encounter| encounter.members.is_empty()) { return; }
        let Some(encounter) = self.phantom_qa.take() else { return; };
        let signed_trial = match encounter.scope {
            EncounterScope::Fixed => Some(false),
            EncounterScope::Clock => Some(true),
            EncounterScope::NaturalPreview => None,
            #[cfg(test)]
            EncounterScope::Fixture => None,
        };
        if let Some(clock_trial) = signed_trial {
            if !crate::phantom_arena::spend(&mut self.world, clock_trial) {
                return;
            }
            self.queue_affected(crate::phantom_arena::MARK);
        }
        // Só a bancada descartável acumula as recompensas até concluir
        // o bando; a marca e o loot são salvos juntos, sem duplicação.
        for center in encounter.pending_rewards {
            self.drop_phantom_reward(center);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::AudioEngine;
    use super::*;
    use crate::block::{AIR, STONE};
    use crate::chunk::{Chunk, ChunkPos};
    use crate::item::{ITEM_DIAMOND_SWORD, ITEM_PHANTOM_MEMBRANE};
    use crate::math::IVec3;
    use crate::physics::Player;

    fn arena() -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new(82);
        for z in -1..=1 {
            for x in -1..=1 {
                let mut chunk = Chunk::new(ChunkPos::new(x, z));
                for bz in 0..16 {
                    for bx in 0..16 {
                        chunk.set(bx, 96, bz, STONE);
                    }
                }
                app.world.insert_chunk(chunk);
            }
        }
        app.base_seed = 82;
        app.player = Player::new(Vec3::new(8.5, 97., 11.5));
        app.survival.mode = GameMode::Survival;
        app.survival.inventory.slots.fill(None);
        app.screen = ShellScreen::Playing;
        app.grabbed = true;
        app.ui_open = false;
        app.day.time_of_day = 0.75;
        app
    }

    fn aim(app: &mut App, point: Vec3) {
        let d = point - app.player.eye();
        app.player.yaw = (-d.x).atan2(-d.z);
        app.player.pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt());
    }

    #[test]
    fn armadillo_scans_resident_living_phantoms_and_wither(){
        let mut app=arena();
        app.eco=None;
        let p=Vec3::new(8.5,97.,8.5);
        app.mobs=vec![crate::mobs::Mob::new(crate::mobs::MobKind::Armadillo,p,901)];
        app.phantom_qa=Encounter::for_fixture(&app.world,p+Vec3::new(0.,2.,0.),0);
        assert!(app.phantom_qa.is_some());
        app.update_armadillo_threats_qa(0.05);assert!(app.mobs[0].armadillo_rolled());
        app.phantom_qa.as_mut().unwrap().members[0].health=0.;
        for _ in 0..80{app.update_armadillo_threats_qa(0.05);}
        assert!(!app.mobs[0].armadillo_rolled());
        app.wither=Some(crate::wither::WitherBoss::new(p+Vec3::new(0.,3.,0.)));
        app.update_armadillo_threats_qa(0.05);assert!(app.mobs[0].armadillo_rolled());
        app.wither.as_mut().unwrap().health=0.;
        for _ in 0..80{app.update_armadillo_threats_qa(0.05);}
        assert!(!app.mobs[0].armadillo_rolled());
        app.mobs.push(crate::mobs::Mob::new(crate::mobs::MobKind::Creeper,p+Vec3::new(2.,0.,0.),902));
        app.update_armadillo_threats_qa(0.05);assert!(!app.mobs[0].armadillo_rolled());
        app.mobs.push(crate::mobs::Mob::new(crate::mobs::MobKind::Skeleton,p+Vec3::new(2.,0.,0.),903));
        app.update_armadillo_threats_qa(0.05);assert!(app.mobs[0].armadillo_rolled());
        println!("ARMADILLO_UNDEAD_APP_OK phantom=1 wither=1 skeleton=1 dead_excluded=2 creeper_excluded=1 unchanged_clear_ticks=80");
    }

    #[test]
    fn armadillo_body_water_contact_and_air_refuse_roll(){
        let mut app=arena();app.eco=None;
        let p=Vec3::new(8.8,97.,8.5);
        app.mobs=vec![crate::mobs::Mob::new(crate::mobs::MobKind::Armadillo,p,901),
            crate::mobs::Mob::new(crate::mobs::MobKind::Skeleton,p+Vec3::new(2.,0.,0.),903)];
        app.update_armadillo_threats_qa(0.05);assert!(app.mobs[0].armadillo_rolled());
        let water=IVec3::new(9,97,8);
        app.world.set_block_quiet(water,crate::block::WATER);
        assert!(!crate::block::is_water(app.world.get_block(p.block_pos())));
        assert!(crate::fluid::water_contact(&app.world,app.mobs[0].aabb(),false).0);
        app.update_armadillo_threats_qa(0.05);assert!(!app.mobs[0].armadillo_rolled());
        app.world.set_block_quiet(water,crate::block::AIR);
        app.update_armadillo_threats_qa(0.05);assert!(app.mobs[0].armadillo_rolled());
        app.mobs[0].pos.y+=1.;
        app.update_armadillo_threats_qa(0.05);assert!(!app.mobs[0].armadillo_rolled());
        println!("ARMADILLO_WATER_AABB_OK dry=2 lateral_water=1 center_dry=1 airborne=1 no_flow_calc=1");
    }

    #[test]
    fn encontro_de_qa_mergulha_e_aplica_dano_uma_vez_antes_do_recuo() {
        let mut app = arena();
        let center = (app.player.aabb().min + app.player.aabb().max) * 0.5;
        app.phantom_qa = Encounter::for_fixture(&app.world, center + Vec3::new(4.8, 5.5, 0.), 0);
        let health = app.survival.health;
        let mut hit = None;
        for tick in 0..160 {
            app.tick_phantom_qa(0.05);
            if app.survival.health < health {
                hit = Some(tick);
                break;
            }
        }
        assert!(hit.is_some());
        let after = app.survival.health;
        for _ in 0..12 {
            app.tick_phantom_qa(0.05);
        }
        assert_eq!(app.survival.health, after);
        assert!(app.phantom_qa.is_some());
        app.player.pos = Vec3::new(100., 97., 100.);
        for _ in 0..25 {
            app.tick_phantom_qa(0.05);
        }
        assert_eq!(app.survival.health, after);
    }

    #[test]
    fn clique_real_nao_atravessa_parede_e_recompensa_e_unica() {
        let mut app = arena();
        let center = Vec3::new(8.5, 98.4, 8.5);
        app.phantom_qa = Encounter::for_fixture(&app.world, center, 0);
        assert!(app.phantom_qa.is_some());
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_DIAMOND_SWORD, 1));
        aim(&mut app, center);
        let screen = IVec3::new(8, 98, 9);
        app.world.set_block_quiet(screen, STONE);
        app.mouse_left = true;
        app.break_tick(0.0);
        assert_eq!(app.phantom_qa.as_ref().unwrap().members[0].health, HEALTH);
        assert!(app.drops.is_empty());
        app.world.set_block_quiet(screen, AIR);

        app.break_tick(0.0);
        let first = app.phantom_qa.as_ref().unwrap().members[0].health;
        assert!(first < HEALTH);
        app.break_tick(0.0);
        assert_eq!(app.phantom_qa.as_ref().unwrap().members[0].health, first);
        for _ in 0..6 {
            app.break_tick(0.5);
        }
        assert!(app.phantom_qa.is_none());
        assert_eq!(
            app.drops.iter().map(|d| d.stack.item).collect::<Vec<_>>(),
            vec![ITEM_PHANTOM_MEMBRANE]
        );
        assert!(!app.orbs.is_empty());
        app.break_tick(0.5);
        assert_eq!(app.drops.len(), 1);
    }

    #[test]
    fn arena_rejeita_textura_ausente_e_reabre_sem_recriar_membrana() {
        use crate::phantom_arena::{
            arena_state, stamp_signature, ArenaState, NAME, PLAYER_FEET, SEED, SLUG,
        };
        use crate::save::{load_game, save_game, PlayerSave};
        use crate::shell::{create_world_entry, WORLD_SAVE_FILE};
        let root =
            std::env::temp_dir().join(format!("techcraft-phantom-bound-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let entry = create_world_entry(&root.join("mundos"), NAME, SEED, GameMode::Survival.name())
            .unwrap();
        assert_eq!(entry.slug, SLUG);
        let mut source = World::new(SEED);
        // Chunks editados são escritos no save; só inserir um chunk
        // vazio não reservava o ponto de voo depois de reabrir.
        source.set_block_quiet(IVec3::new(4, crate::phantom_arena::FLOOR_Y, 4), STONE);
        assert!(stamp_signature(&mut source));
        let inventory = crate::survival::SurvivalState::new();
        let p = PlayerSave::new(PLAYER_FEET, 0., 0., PLAYER_FEET, inventory);
        save_game(
            &source,
            &p,
            &std::collections::HashMap::new(),
            &entry.save_path,
        )
        .unwrap();
        let clone = root.join("mundos").join("outro");
        std::fs::create_dir(&clone).unwrap();
        let clone = clone.join(WORLD_SAVE_FILE);
        std::fs::copy(&entry.save_path, &clone).unwrap();

        let mut app = App::build(AudioEngine::silent_for_test);
        app.load_save_with_phantom_scope(&clone, None, None, Some(&root), true)
            .unwrap();
        assert!(
            app.phantom_qa.is_none(),
            "mesma seed e marcador não autorizam outro caminho"
        );
        let before = std::fs::read(&entry.save_path).unwrap();
        let err = app
            .load_save_with_phantom_scope(&entry.save_path, None, None, Some(&root), false)
            .unwrap_err();
        assert!(err.contains("textura"));
        assert_eq!(std::fs::read(&entry.save_path).unwrap(), before);
        app.load_save_with_phantom_scope(&entry.save_path, None, None, Some(&root), true)
            .unwrap();
        assert!(app.phantom_qa.is_some());
        assert!(arena_state(&app.world) == Some(ArenaState::Ready));
        app.remove_phantom_qa_member(0, true);
        app.remove_phantom_qa_member(0, true);
        assert_eq!(
            app.drops
                .iter()
                .filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE)
                .count(),
            1
        );
        app.current_world = Some(entry.clone());
        assert!(app.save_game());
        let saved = load_game(&entry.save_path).unwrap();
        assert_eq!(arena_state(&saved.world), Some(ArenaState::Spent));
        app.load_save_with_phantom_scope(&entry.save_path, None, None, Some(&root), true)
            .unwrap();
        assert!(app.phantom_qa.is_none());
        assert_eq!(
            app.drops
                .iter()
                .filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE)
                .count(),
            1
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tentativa_qa_chega_ao_combate_sem_ligar_spawn_em_jogo_normal() {
        use crate::geography::SEA_LEVEL;
        use crate::phantom_attempt::{plan_java_survival_group, JavaAttemptClock, JavaAttemptTick};
        use crate::phantom_flight::SpawnPlayer;
        use crate::shell::Difficulty;

        let mut app = arena();
        let y = SEA_LEVEL + 6;
        app.world.set_block(IVec3::new(8, y - 1, 11), STONE);
        let feet = Vec3::new(8.5, y as f32, 11.5);
        app.player = Player::new(feet);
        app.survival.phantom_rest.advance(3600.0);
        app.survival.phantom_rest.advance(0.05);
        let dark = !app.day.is_day();
        assert!(dark);
        let player = SpawnPlayer {
            feet, mode: GameMode::Survival, dark,
            hostile_spawns: true, insomnia_spawns: true,
        };
        app.tick_phantom_qa(0.05);
        assert!(app.phantom_qa.is_none());
        assert!(app.drops.is_empty());
        let mut clock = JavaAttemptClock::default();
        let due = clock.tick(true, true, true, dark, |_| 0);
        assert_eq!(due, JavaAttemptTick::Due);
        let ready = plan_java_survival_group(due, &app.world, &app.survival.phantom_rest,
            player, Difficulty::Normal, 2.0, || 0.25, |bound| match bound {
                72_001 => 72_000, 15 | 3 => 0, 21 => 10, _ => panic!("limite: {bound}"),
            }, 7).unwrap();
        // É um encontro explicitamente instalado pelo teste. O App
        // normal acima não ganhou nem entidade nem marcador da arena.
        assert_eq!(ready.count, 1);
        let center = ready.accepted.center;
        app.phantom_qa = Some(Encounter::new(&app.world, EncounterScope::Fixture, [ready.accepted]));
        app.player.pos = center - Vec3::new(0.0, 1.6, -2.0);
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_DIAMOND_SWORD, 1));
        aim(&mut app, center);
        for _ in 0..8 {
            if app.phantom_qa.is_none() { break; }
            app.attack_cooldown = 0.0;
            assert!(app.attack_phantom_qa(app.player.eye(), app.player.look_dir()));
        }
        assert!(app.phantom_qa.is_none());
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE).count(), 1);
        app.tick_phantom_qa(0.05);
        assert!(app.phantom_qa.is_none());
        assert_eq!(app.world.get_block(center.block_pos()), AIR);
        assert_eq!(crate::phantom_arena::arena_state(&app.world), None);
    }

    #[test]
    fn clique_no_bando_acerta_so_o_phantom_mais_proximo() {
        let mut app = arena();
        let front = app.player.eye() + Vec3::new(0., 0., 1.5);
        let back = app.player.eye() + Vec3::new(0., 0., 3.);
        let flights = [Flight::new(&app.world, back, 7).unwrap(),
            Flight::new(&app.world, front, 348).unwrap()];
        app.phantom_qa = Some(Encounter::new(&app.world, EncounterScope::Fixture, flights));
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_DIAMOND_SWORD, 1));
        assert!(app.attack_phantom_qa(app.player.eye(), Vec3::new(0., 0., 1.)));
        let members = &app.phantom_qa.as_ref().unwrap().members;
        assert_eq!(members[0].health, HEALTH);
        assert!(members[1].health < HEALTH);
    }

    #[test]
    fn bancada_natural_sorteia_bando_e_paga_cada_morte() {
        let mut app = arena();
        app.day.time_of_day = 0.75;
        app.player.pos.y = (crate::geography::SEA_LEVEL + 8) as f32;
        app.survival.phantom_rest.advance(2_000_000.0);
        let mut timing = TimingTrial::new(std::path::Path::new("assinatura-de-teste"), None);
        timing.clock = JavaWorldClock::from_ticks(2_000_000, 2_000_000);
        timing.natural = Some(NaturalPhantomPlanner::seeded(app.world.seed));
        app.phantom_timing = Some(timing);

        // Pausa não avança nada; quando roda, não usa o ponto fixo nem
        // a chance forçada do relógio anterior.
        app.screen = ShellScreen::Paused;
        app.tick_phantom_timing_trial(0.25);
        assert!(app.phantom_qa.is_none());
        app.screen = ShellScreen::Playing;
        for _ in 0..3_000 {
            app.tick_phantom_timing_trial(0.25);
            if app.phantom_qa.is_some() { break; }
        }
        let active = app.phantom_qa.as_ref().unwrap();
        assert!(matches!(active.scope, EncounterScope::NaturalPreview));
        let size = active.len();
        let center = active.members[0].flight.center;
        app.player.pos = center - Vec3::new(0., 1.6, 2.);
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_DIAMOND_SWORD, 1));
        aim(&mut app, center);
        for _ in 0..8 {
            app.attack_cooldown = 0.0;
            assert!(app.attack_phantom_qa(app.player.eye(), app.player.look_dir()));
            if !app.drops.is_empty() { break; }
        }
        assert_eq!(app.phantom_qa.as_ref().map_or(0, |flock| flock.len()), size - 1);
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE).count(), 1);
        assert_eq!(app.orbs.iter().map(|orb| orb.amount).sum::<u32>(), 5);
        assert_eq!(crate::phantom_arena::clock_state(&app.world), None);
    }

    #[test]
    fn phantom_natural_salva_bando_ferido_e_saque_apos_trocar_dimensao() {
        use crate::phantom_arena::{stamp_clock_signature, CLOCK_NAME, CLOCK_SEED, CLOCK_SLUG, FLOOR_Y, PLAYER_FEET};
        use crate::save::{load_natural_phantom, save_game, PlayerSave};
        let root = std::env::temp_dir().join(format!("techcraft-natural-app-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let entry = crate::shell::create_world_entry(&root.join("mundos"),CLOCK_NAME,CLOCK_SEED,GameMode::Survival.name()).unwrap();
        assert_eq!(entry.slug,CLOCK_SLUG);
        let mut world = World::new(CLOCK_SEED);
        for z in -16..32 {
            for x in -16..32 {
                world.set_block_quiet(IVec3::new(x,FLOOR_Y,z),STONE);
            }
        }
        assert!(stamp_clock_signature(&mut world));
        let mut survival = crate::survival::SurvivalState::new();
        survival.phantom_rest.advance(2_000_000.);
        let player = PlayerSave::new(PLAYER_FEET,0.,0.,PLAYER_FEET,survival);
        save_game(&world,&player,&std::collections::HashMap::new(),&entry.save_path).unwrap();
        let original=std::fs::read(&entry.save_path).unwrap();

        let mut app=App::build(AudioEngine::silent_for_test);
        app.phantom_timing_opt_in=true;
        assert!(app.load_save_with_phantom_profile(&entry.save_path,None,None,Some(&root),false,true).is_err());
        assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
        app.load_save_with_phantom_profile(&entry.save_path,None,None,Some(&root),true,true).unwrap();
        app.current_world=Some(entry.clone());
        app.screen=ShellScreen::Playing;
        app.day.time_of_day=0.75;
        app.phantom_timing.as_mut().unwrap().clock=JavaWorldClock::from_ticks(2_000_000,2_000_000);
        for _ in 0..7_000 {
            app.tick_phantom_timing_trial(0.25);
            match app.phantom_qa.as_ref().map(|e| e.len()) {
                Some(1) => app.phantom_qa=None,
                Some(_) => break,
                None => {}
            }
        }
        let initial=app.phantom_qa.as_ref().unwrap().len();
        assert!(initial >= 2);
        app.remove_phantom_qa_member(0,true);
        let encounter=app.phantom_qa.as_mut().unwrap();
        encounter.members[0].health=7.25;
        encounter.members[0].burn_ticks=11;
        let expected=encounter.members[0].flight.checkpoint();
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE).count(),1);
        let next=app.phantom_timing.as_ref().unwrap().natural.unwrap().remaining();

        app.swap_to_dimension(Dimension::Infernal);
        app.reset_streaming_around_player();
        app.tick_phantom_qa(0.20);
        assert_eq!(app.phantom_qa.as_ref().unwrap().visible_flights(&app.world).count(),0);
        assert!(app.save_game());
        let (_, saved)=load_natural_phantom(&entry.save_path,&root).unwrap();
        assert_eq!(saved.planner.remaining(),next);
        assert_eq!(saved.visual_day_fraction,0.75);
        assert_eq!(saved.flock.len(),initial-1);
        let bytes=std::fs::read(&entry.save_path).unwrap();
        assert!(app.load_save_with_phantom_profile(&entry.save_path,None,None,Some(&root),true,false).is_err());
        assert_eq!(std::fs::read(&entry.save_path).unwrap(),bytes);

        app.load_save_with_phantom_profile(&entry.save_path,None,None,Some(&root),true,true).unwrap();
        assert_eq!(app.world.dimension,Dimension::Infernal);
        assert_eq!(app.day.time_of_day,0.75);
        assert!(app.drops.is_empty());
        app.swap_to_dimension(Dimension::Overworld);
        app.reset_streaming_around_player();
        let restored=app.phantom_qa.as_ref().unwrap();
        assert_eq!(restored.len(),initial-1);
        assert_eq!(restored.members[0].flight.checkpoint(),expected);
        assert_eq!((restored.members[0].health,restored.members[0].burn_ticks),(7.25,11));
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE).count(),1);
        assert_eq!(app.orbs.iter().map(|orb| orb.amount).sum::<u32>(),5);
        assert!(app.save_game());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bancada_do_relogio_nasce_por_tick_e_nao_repete_apos_salvar() {
        percorre_bancada_do_relogio(false);
    }

    #[test]
    fn phantom_timing_reabre_depois_do_encontro_e_preserva_dimensoes() {
        percorre_bancada_do_relogio(true);
    }

    fn percorre_bancada_do_relogio(persist_timing: bool) {
        use crate::phantom_arena::{
            clock_state, stamp_clock_signature, ArenaState, CLOCK_NAME, CLOCK_SEED,
            CLOCK_SLUG, FLOOR_Y, PLAYER_FEET,
        };
        use crate::save::{load_game, save_game, PlayerSave};
        use crate::shell::{create_world_entry, WORLD_SAVE_FILE};

        let root = std::env::temp_dir().join(format!(
            "techcraft-phantom-live-clock-{}-{persist_timing}", std::process::id()
        ));
        std::fs::create_dir(&root).unwrap();
        let entry = create_world_entry(&root.join("mundos"), CLOCK_NAME, CLOCK_SEED, GameMode::Survival.name())
            .unwrap();
        assert_eq!(entry.slug, CLOCK_SLUG);
        let mut source = World::new(CLOCK_SEED);
        for z in 0..16 {
            for x in 0..16 {
                source.set_block_quiet(IVec3::new(x, FLOOR_Y, z), STONE);
            }
        }
        assert!(stamp_clock_signature(&mut source));
        let mut inv = crate::survival::SurvivalState::new();
        inv.mode = GameMode::Survival;
        inv.phantom_rest.advance(3600.0);
        inv.phantom_rest.advance(0.05);
        let p = PlayerSave::new(PLAYER_FEET, 0., 0., PLAYER_FEET, inv);
        save_game(&source, &p, &std::collections::HashMap::new(), &entry.save_path).unwrap();

        let duplicate = root.join("outro").join(WORLD_SAVE_FILE);
        std::fs::create_dir(duplicate.parent().unwrap()).unwrap();
        std::fs::copy(&entry.save_path, &duplicate).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        app.phantom_timing_opt_in = persist_timing;
        app.load_save_with_phantom_scope(&duplicate, None, None, Some(&root), true).unwrap();
        assert!(app.phantom_clock_trial.is_none() && app.phantom_qa.is_none() && app.phantom_timing.is_none());
        let before = std::fs::read(&entry.save_path).unwrap();
        assert!(app.load_save_with_phantom_scope(&entry.save_path, None, None, Some(&root), false)
            .unwrap_err().contains("textura"));
        assert_eq!(std::fs::read(&entry.save_path).unwrap(), before);

        app.load_save_with_phantom_scope(&entry.save_path, None, None, Some(&root), true).unwrap();
        app.current_world = Some(entry.clone());
        assert!(app.phantom_clock_trial.is_some() && app.phantom_qa.is_none());
        app.screen = ShellScreen::Paused;
        app.tick_phantom_clock_trial(0.2);
        app.tick_phantom_timing_trial(0.2);
        assert_eq!(app.phantom_timing.as_ref().map(|t| t.clock.simulated_ticks()),persist_timing.then_some(0));
        assert!(app.phantom_qa.is_none());
        app.screen = ShellScreen::Playing;
        for _ in 0..2 {
            app.tick_phantom_clock_trial(0.016);
            assert!(app.phantom_qa.is_none());
        }
        app.tick_phantom_clock_trial(0.018);
        if persist_timing {
            app.tick_phantom_timing_trial(0.05);
            assert!(app.phantom_qa.is_none(), "o dia inicial não passa no sorteio regional");
            assert_eq!(app.phantom_timing.as_ref().unwrap().clock.simulated_ticks(), 1);
            assert_eq!(app.phantom_clock_trial.as_ref().unwrap().clock.remaining(), 1199);
            // Avança apenas a idade do mundo; não fabrica ocupação.
            app.phantom_timing.as_mut().unwrap().clock = JavaWorldClock::from_ticks(616_800, 1);
            let visual_phase = app.day.time_of_day;
            app.day.time_of_day = 0.25;
            assert!(app.day.is_day(), "o sol visual não é o relógio da bancada");
            for _ in 0..239 {
                app.tick_phantom_timing_trial(0.25);
            }
            app.tick_phantom_timing_trial(0.15);
            assert!(app.phantom_qa.is_none(), "a ocupação não antecipa o relógio");
            app.tick_phantom_timing_trial(0.05);
            assert_eq!(app.phantom_timing.as_ref().unwrap().clock.simulated_ticks(), 1200);
            assert_eq!(app.day.time_of_day, 0.25);
            app.day.time_of_day = visual_phase;
        }
        assert!(app.phantom_clock_trial.is_none(), "o primeiro tick deve permitir a tentativa");
        let center = app.phantom_qa.as_ref().unwrap().members[0].flight.center;
        assert_eq!(center, Vec3::new(13.5, 229.5, 12.5));
        assert_eq!(clock_state(&app.world), Some(ArenaState::Ready));
        let size = if persist_timing { 3 } else { 1 };
        let encounter = app.phantom_qa.as_ref().unwrap();
        assert_eq!(encounter.visible_flights(&app.world).count(), size);
        app.player.pos = center - Vec3::new(0.0, 1.6, -2.0);
        app.survival.inventory.slots[0] = Some(ItemStack::new(&app.items, ITEM_DIAMOND_SWORD, 1));
        aim(&mut app, center);
        for remaining in (1..=size).rev() {
            for _ in 0..8 {
                if app.phantom_qa.as_ref().map_or(0, |e| e.len()) < remaining { break; }
                app.attack_cooldown = 0.0;
                assert!(app.attack_phantom_qa(app.player.eye(), app.player.look_dir()));
            }
            assert_eq!(app.phantom_qa.as_ref().map_or(0, |e| e.len()), remaining - 1);
            if remaining > 1 {
                assert_eq!(clock_state(&app.world), Some(ArenaState::Ready));
                assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE).count(), 0);
                if remaining == size {
                    assert!(app.save_game(), "o menu deve aceitar o save com o bando incompleto");
                    let (saved,_) = crate::save::load_clock_trial_timing(&entry.save_path, &root).unwrap();
                    assert_eq!(clock_state(&saved.world), Some(ArenaState::Ready));
                    assert!(saved.world.drop_records().is_empty());
                    assert!(saved.world.orb_records().is_empty());
                }
            }
        }
        assert!(app.phantom_qa.is_none());
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE).count(), size);
        assert!(app.save_game());
        if persist_timing {
            let (decoded,timing) = crate::save::load_clock_trial_timing(&entry.save_path,&root).unwrap();
            assert_eq!(clock_state(&decoded.world),Some(ArenaState::Spent));
            let (clock,rows)=timing.unwrap();
            assert_eq!((clock.day_ticks(),clock.simulated_ticks()),(617_999,1200));
            assert_eq!(rows.at(crate::chunk::ChunkPos::new(0,0),true),Some(1200));
            assert!(load_game(&entry.save_path).is_err());
            let old_version=crate::save::save_version_of(&before).unwrap();
            assert_eq!(std::fs::read(crate::save::version_backup_path(&entry.save_path,old_version)).unwrap(),before);

            app.swap_to_dimension(Dimension::Infernal);
            app.tick_phantom_timing_trial(0.10);
            assert_eq!(app.phantom_timing.as_ref().unwrap().occupied,rows);
            assert!(app.save_game());
            app.load_save_with_phantom_scope(&entry.save_path,None,None,Some(&root),true).unwrap();
            assert_eq!(app.world.dimension,Dimension::Infernal);
            assert_eq!(app.phantom_timing.as_ref().unwrap().clock.simulated_ticks(),1202);
            assert_eq!(app.phantom_timing.as_ref().unwrap().occupied,rows);
            app.swap_to_dimension(Dimension::Overworld);
            assert!(app.save_game());
        } else {
            assert_eq!(clock_state(&load_game(&entry.save_path).unwrap().world), Some(ArenaState::Spent));
        }
        app.load_save_with_phantom_scope(&entry.save_path, None, None, Some(&root), true).unwrap();
        assert!(app.phantom_clock_trial.is_none() && app.phantom_qa.is_none());
        assert_eq!(app.drops.iter().filter(|d| d.stack.item == ITEM_PHANTOM_MEMBRANE).count(), size);
        if persist_timing {
            assert_eq!(app.phantom_timing.as_ref().unwrap().clock.simulated_ticks(),1202);
            app.load_save_with_phantom_scope(&duplicate,None,None,Some(&root),true).unwrap();
            assert!(app.phantom_timing.is_none());
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn amanhecer_recolhe_encontro_sem_premio_e_troca_de_mundo_limpa_qa() {
        let mut app = arena();
        let center = Vec3::new(8.5, 112., 8.5);
        app.world.relight_area(ChunkPos::new(0, 0));
        app.phantom_qa = Encounter::for_fixture(&app.world, center, 0);
        for _ in 0..22 {
            app.tick_phantom_qa(0.05);
        }
        assert_eq!(app.phantom_qa.as_ref().unwrap().members[0].health, HEALTH);
        app.day.time_of_day = 0.25;
        app.weather =
            crate::weather::Weather::from_save(crate::weather::WeatherKind::Clear, 300., 1);
        for _ in 0..220 {
            app.tick_phantom_qa(0.05);
        }
        assert!(app.phantom_qa.is_none());
        assert!(app.drops.is_empty() && app.orbs.is_empty());

        app.phantom_qa = Encounter::for_fixture(&app.world, center, 0);
        app.world = World::new_dimension(82, Dimension::Final);
        app.tick_phantom_qa(0.05);
        assert!(app.phantom_qa.is_none());
        assert_eq!(app.world.chunk_count(), 0);
    }
}
