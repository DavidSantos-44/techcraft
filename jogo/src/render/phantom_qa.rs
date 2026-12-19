//! Encontro isolado. Nenhum save comum ou gerador normal pode instanciá-lo.
use super::{App, DroppedItem, GameMode, ItemStack, Vec3};
use crate::dimension::Dimension;
use crate::endgame::ray_hit_aabb;
use crate::phantom_flight::{Flight, Perception};
use crate::raycast::raycast_collision;
use crate::world::World;
use std::time::Duration;

// Parâmetros da arena de QA, não distribuição/atributos verificados em Java.
const HEALTH: f32 = 20.0;
const IMPACT_DAMAGE: f32 = 4.0;
const BURN_PERIOD: u8 = 20;
const REACH: f32 = 3.8;

pub(super) struct Encounter {
    flight: Flight,
    health: f32,
    burn_ticks: u8,
    seed: u64,
    persisted_arena: bool,
}

impl Encounter {
    #[cfg(test)]
    fn for_fixture(world: &World, center: Vec3, phase_seed: u64) -> Option<Box<Self>> {
        Some(Box::new(Self {
            flight: Flight::new(world, center, phase_seed)?,
            health: HEALTH,
            burn_ticks: 0,
            seed: world.seed,
            persisted_arena: false,
        }))
    }

    pub(super) fn from_arena(world: &World, has_visual: bool) -> Result<Option<Box<Self>>, String> {
        use crate::phantom_arena::{arena_state, ArenaState, FLY_START};
        match arena_state(world) {
            Some(ArenaState::Spent)=>Ok(None),
            Some(ArenaState::Ready) if has_visual => {
                let flight=Flight::new(world,FLY_START,0).ok_or("O ponto de voo da arena não está livre")?;
                Ok(Some(Box::new(Self{flight,health:HEALTH,burn_ticks:0,seed:world.seed,persisted_arena:true})))
            }
            Some(ArenaState::Ready)=>Err("A arena precisa da textura do phantom da sua instalação do Minecraft Java; nenhum phantom foi ativado".into()),
            None=>Err("Este arquivo não tem a assinatura da arena descartável do phantom".into()),
        }
    }

    pub(super) fn visible_flight(&self, world: &World) -> Option<&Flight> {
        (self.matches(world) && world.is_resident(self.flight.center.block_pos()))
            .then_some(&self.flight)
    }

    fn matches(&self, world: &World) -> bool {
        world.dimension == Dimension::Overworld && self.seed == world.seed
    }
}

impl App {
    pub(super) fn tick_phantom_qa(&mut self, dt: f32) {
        let Some(active) = self.phantom_qa.as_mut() else {
            return;
        };
        if !active.matches(&self.world) {
            self.phantom_qa = None;
            return;
        }
        let Ok(elapsed) = Duration::try_from_secs_f32(dt) else {
            return;
        };
        let targetable = self.survival.mode == GameMode::Survival && !self.survival.is_dead();
        let center = active.flight.center;
        let sunny = self.day.is_day()
            && !self.weather.kind.is_precipitating()
            && self.world.is_resident(center.block_pos())
            && crate::weather::exposed_to_sky(&self.world, center.block_pos());
        let report = active.flight.advance(
            &self.world,
            Perception {
                target: targetable.then(|| self.player.aabb()),
                cat: None,
                sun_exposed: sunny,
            },
            elapsed,
        );
        if report.sunny_steps > 0 {
            active.burn_ticks = active.burn_ticks.saturating_add(report.sunny_steps);
            if active.burn_ticks >= BURN_PERIOD {
                active.burn_ticks -= BURN_PERIOD;
                active.health -= 2.;
                if active.health <= 0. {
                    // O sol não deve completar o objetivo de loot da bancada.
                    self.finish_phantom_qa(false);
                    return;
                }
            }
        } else if !sunny {
            active.burn_ticks = 0;
        }
        if report.impacts > 0 && targetable {
            // Um único contato por mergulho. Defesa/escudo existentes
            // continuam válidos, sem dano adicional por frame.
            let source = active.flight.center;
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
        if !active.matches(&self.world)
            || !self.world.is_resident(active.flight.center.block_pos())
            || self.survival.is_dead()
        {
            return false;
        }
        let Some(distance) = ray_hit_aabb(active.flight.bounds(), eye, dir, REACH) else {
            return false;
        };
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
        active.health -= damage.max(0.);
        let dead = active.health <= 0.;
        if self.survival.mode == GameMode::Survival {
            crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
        }
        if dead {
            self.finish_phantom_qa(self.survival.mode == GameMode::Survival);
        }
        true
    }

    fn finish_phantom_qa(&mut self, reward: bool) {
        let Some(encounter) = self.phantom_qa.take() else {
            return;
        };
        if encounter.persisted_arena {
            if !crate::phantom_arena::spend(&mut self.world) {
                return;
            }
            self.queue_affected(crate::phantom_arena::MARK);
        }
        if reward {
            let center = encounter.flight.center;
            let stack = ItemStack::new(&self.items, crate::item::ITEM_PHANTOM_MEMBRANE, 1);
            self.drops.push(DroppedItem::new(stack, center, Vec3::ZERO));
            self.orbs.extend(super::split_xp_orbs(5, center));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AudioEngine, ShellScreen};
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
        assert_eq!(app.phantom_qa.as_ref().unwrap().health, HEALTH);
        assert!(app.drops.is_empty());
        app.world.set_block_quiet(screen, AIR);

        app.break_tick(0.0);
        let first = app.phantom_qa.as_ref().unwrap().health;
        assert!(first < HEALTH);
        app.break_tick(0.0);
        assert_eq!(app.phantom_qa.as_ref().unwrap().health, first);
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
        app.finish_phantom_qa(true);
        app.finish_phantom_qa(true);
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
        use crate::phantom_attempt::{java_player_lottery, JavaAttemptClock, JavaAttemptTick};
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
        assert_eq!(clock.tick(true, true, true, dark, |_| 0), JavaAttemptTick::Due);
        assert!(player.eligible(&app.world, &app.survival.phantom_rest));
        let ready = java_player_lottery(&app.survival.phantom_rest, Difficulty::Normal, 2.0,
            || 0.25, |bound| match bound {
                72_001 => 72_000, 15 | 3 => 0, 21 => 10, _ => panic!("limite: {bound}"),
            }, |offset| {
                let center = feet + Vec3::new(offset.x as f32, offset.y as f32 + 0.5, offset.z as f32);
                player.check_candidate(&app.world, center, 7)
            },
        ).unwrap();
        // É um encontro explicitamente instalado pelo teste. O App
        // normal acima não ganhou nem entidade nem marcador da arena.
        assert_eq!(ready.count, 1);
        let center = ready.accepted.center;
        app.phantom_qa = Some(Box::new(Encounter {
            flight: ready.accepted, health: HEALTH, burn_ticks: 0,
            seed: app.world.seed, persisted_arena: false,
        }));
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
    fn amanhecer_recolhe_encontro_sem_premio_e_troca_de_mundo_limpa_qa() {
        let mut app = arena();
        let center = Vec3::new(8.5, 112., 8.5);
        app.world.relight_area(ChunkPos::new(0, 0));
        app.phantom_qa = Encounter::for_fixture(&app.world, center, 0);
        for _ in 0..22 {
            app.tick_phantom_qa(0.05);
        }
        assert_eq!(app.phantom_qa.as_ref().unwrap().health, HEALTH);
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
