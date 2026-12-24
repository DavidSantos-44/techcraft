//! Liga uma tentativa de vila ao terreno e às entidades residentes da
//! bancada. Sem cabana registrada, spawn normal ou escrita em save.
use std::num::NonZeroU32;

use crate::{
    block::{is_leaves, CRIMSON_LEAVES, MAGMA},
    cat_qa::Cat,
    cat_spawn::{self, CatSite, CatSpawnClock, CatSpawnDraw, CatSpawnView},
    chunk::{ChunkPos, CHUNK_SIZE, SECTION_HEIGHT, WORLD_HEIGHT},
    dimension::{Dimension, WORLD_LIMIT},
    math::{Aabb, IVec3, Vec3},
    mobs::Mob,
    world::World,
};

/// O chamador fornece a janela ativa do streamer, distinta dos chunks
/// retidos em memória (por exemplo, edições que precisam ser salvas).
pub struct LoadedVillage<'a, Active> {
    pub world: &'a World,
    pub mobs: &'a [Mob],
    pub cats: &'a [Cat],
    pub active: Active,
}

impl<Active: Fn(ChunkPos) -> bool> LoadedVillage<'_, Active> {
    /// Retorna um gato pronto sem mudar terreno, fila ou população.
    /// O chamador precisa registrar o resultado antes da próxima tentativa.
    pub fn tick(
        &self,
        clock: &mut CatSpawnClock,
        eligibility: (bool, bool),
        player: Option<IVec3>,
        id: NonZeroU32,
        draw: &mut impl CatSpawnDraw,
    ) -> Option<Cat> {
        let (passives, mob_spawning) = eligibility;
        if !clock.tick(passives, mob_spawning) || self.world.dimension != Dimension::Overworld {
            return None;
        }
        let choice = cat_spawn::candidate(player, draw, self)?;
        if choice.site != CatSite::Village || self.cats.iter().any(|cat| cat.id() == id) {
            return None;
        }
        let newborn = Cat::spawn(self.world, id, choice.pos)?;
        let bounds = newborn.bounds();
        let blocks_spawn = self
            .cats
            .iter()
            .any(|cat| cat.alive() && cat.bounds().intersects(bounds))
            || self
                .mobs
                .iter()
                .any(|mob| mob.health > 0.0 && mob.aabb().intersects(bounds));
        (!blocks_spawn).then_some(newborn)
    }
}

impl<Active: Fn(ChunkPos) -> bool> CatSpawnView for LoadedVillage<'_, Active> {
    fn loaded_square(&self, pos: IVec3, radius: i32) -> bool {
        if !(0..WORLD_HEIGHT).contains(&pos.y)
            || !(0..=CHUNK_SIZE).contains(&radius)
            || pos.x.abs_diff(0) > WORLD_LIMIT as u32
            || pos.z.abs_diff(0) > WORLD_LIMIT as u32
        {
            return false;
        }
        let first = ChunkPos::from_world(pos.x - radius, pos.z - radius);
        let last = ChunkPos::from_world(pos.x + radius, pos.z + radius);
        (first.z..=last.z).all(|z| {
            (first.x..=last.x).all(|x| {
                let p = ChunkPos::new(x, z);
                (self.active)(p) && self.world.contains_chunk(p)
            })
        })
    }

    fn on_ground_placement(&self, pos: IVec3) -> bool {
        if pos.x.abs_diff(0) > WORLD_LIMIT as u32 || pos.z.abs_diff(0) > WORLD_LIMIT as u32 {
            return false;
        }
        // Subconjunto explícito de piso seguro já suportado pela entidade.
        // Não busca outra altura nem tenta encaixar o gato numa laje.
        let below = self
            .world
            .get_block(IVec3::new(pos.x, pos.y.saturating_sub(1), pos.z));
        !is_leaves(below)
            && below != CRIMSON_LEAVES
            && below != MAGMA
            && Cat::spawn(self.world, NonZeroU32::MIN, pos).is_some()
    }

    fn close_to_village(&self, pos: IVec3, distance: u8) -> bool {
        // Seções são tridimensionais; uma vila acima da caverna não
        // é vizinha só porque partilha a coluna. Não depende de seed
        // ou de um centro de vila que sobreviveria à remoção das camas.
        let near = |a: i32, b: i32, n: i32| {
            a.div_euclid(n).abs_diff(b.div_euclid(n)) <= u32::from(distance)
        };
        super::occupied_heads(self.world, self.mobs, &self.active).any(|bed| {
            near(bed.x, pos.x, CHUNK_SIZE)
                && near(bed.y, pos.y, SECTION_HEIGHT)
                && near(bed.z, pos.z, CHUNK_SIZE)
        })
    }

    fn occupied_homes(&self, pos: IVec3, distance: u32) -> usize {
        super::occupied_homes(self.world, self.mobs, pos, distance, &self.active)
    }

    fn cats_in_box(&self, pos: IVec3, horizontal: u32, vertical: u32) -> usize {
        let grow = Vec3::new(horizontal as f32, vertical as f32, horizontal as f32);
        let cell = Aabb::block(pos);
        let area = Aabb {
            min: cell.min - grow,
            max: cell.max + grow,
        };
        self.cats
            .iter()
            .filter(|cat| cat.alive() && cat.bounds().intersects(area))
            .count()
    }

    fn inside_cat_hut_piece(&self, _: IVec3) -> bool {
        false // O gerador não registra cabanas; bioma de pântano não basta.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{facing_offset, AIR, BEDROCK, DARK_OAK_LEAVES, OAK_FENCE, STONE, WATER},
        building::place_bed,
        chunk::Chunk,
        mobs::MobKind,
        village::VillagerData,
    };

    const PLAYER: IVec3 = IVec3::new(-9, 80, -9);
    const TARGET: IVec3 = IVec3::new(-1, 80, -1);

    #[derive(Default)]
    struct Draw(u8);
    impl CatSpawnDraw for Draw {
        fn next_magnitude_index(&mut self) -> u8 {
            self.0 += 1;
            0
        }
        fn next_negative(&mut self) -> bool {
            self.0 += 1;
            false
        }
    }

    fn support(pos: IVec3) -> IVec3 {
        pos + IVec3::new(0, -1, 0)
    }

    fn fixture() -> (World, Vec<Mob>) {
        let mut world = World::new(7);
        for x in -1..=0 {
            for z in -1..=0 {
                world.insert_chunk(Chunk::new(ChunkPos::new(x, z)));
            }
        }
        world.set_block_quiet(support(TARGET), STONE);
        let mut villagers = Vec::new();
        let facing = 1;
        let (dx, dz) = facing_offset(facing);
        for i in 0..5 {
            let foot = IVec3::new(2 + 2 * i, TARGET.y, 3);
            let head = foot + IVec3::new(dx, 0, dz);
            for pos in [head, foot] {
                world.set_block_quiet(support(pos), STONE);
            }
            assert!(place_bed(&mut world, foot, facing));
            let p = Vec3::new(13.5, TARGET.y as f32, i as f32 + 3.5);
            let mut mob = Mob::new(MobKind::Villager, p, i as u64 + 20);
            mob.villager = Some(VillagerData::new(None, foot, foot, foot, foot));
            villagers.push(mob);
        }
        (world, villagers)
    }

    fn attempt<Active: Fn(ChunkPos) -> bool>(view: &LoadedVillage<'_, Active>) -> Option<Cat> {
        view.tick(
            &mut Default::default(),
            (true, true),
            Some(PLAYER),
            NonZeroU32::MIN,
            &mut Draw::default(),
        )
    }

    #[test]
    fn cat_loaded_relogio_cria_no_piso_sem_mudar_y_nem_mundo() {
        let (world, villagers) = fixture();
        let view = LoadedVillage {
            world: &world,
            mobs: &villagers,
            cats: &[],
            active: |_| true,
        };
        let mut clock = CatSpawnClock::default();
        let mut draw = Draw::default();
        let tick = |clock: &mut _, draw: &mut _, flags| {
            view.tick(clock, flags, Some(PLAYER), NonZeroU32::MIN, draw)
        };
        assert!(tick(&mut clock, &mut draw, (true, false)).is_none());
        assert_eq!(draw.0, 0);
        let cat = tick(&mut clock, &mut draw, (true, true)).unwrap();
        assert_eq!(cat.pos(), Vec3::new(-0.5, 80., -0.5));
        assert_eq!(cat.health(), 10);
        assert_eq!(draw.0, 4);
        for _ in 1..cat_spawn::ATTEMPT_INTERVAL {
            assert!(tick(&mut clock, &mut draw, (false, true)).is_none());
            assert!(tick(&mut clock, &mut draw, (true, true)).is_none());
        }
        assert_eq!(draw.0, 4);
        assert!(tick(&mut clock, &mut draw, (true, true)).is_some());
        assert_eq!(world.chunks().count(), 4);
        assert_eq!(world.get_block(support(TARGET)), STONE);
        assert_eq!(world.get_block(TARGET), AIR);
        println!("CAT_LOADED_VILLAGE_OK homes=5 chunks=4 ticks=1200 y=80");
    }

    #[test]
    fn cat_loaded_rejeita_quarto_lar_cama_duplicada_e_chunk_retido() {
        let (mut world, mut villagers) = fixture();
        let withheld = ChunkPos::new(0, -1);
        assert!(world.contains_chunk(withheld));
        let view = LoadedVillage {
            world: &world,
            mobs: &villagers,
            cats: &[],
            active: |p| p != withheld,
        };
        assert!(attempt(&view).is_none());
        world.remove_chunk(withheld).unwrap();
        let view = LoadedVillage {
            world: &world,
            mobs: &villagers,
            cats: &[],
            active: |_| true,
        };
        assert!(attempt(&view).is_none());
        assert_eq!(world.chunks().count(), 3);
        world.insert_chunk(Chunk::new(withheld));

        let fifth = villagers.pop().unwrap();
        let mut duplicate = villagers[0].clone();
        duplicate.id += 100;
        villagers.push(duplicate);
        let view = LoadedVillage {
            world: &world,
            mobs: &villagers,
            cats: &[],
            active: |_| true,
        };
        assert_eq!(view.occupied_homes(TARGET, 48), 4);
        assert!(attempt(&view).is_none());
        villagers[4] = fifth;
        let view = LoadedVillage {
            world: &world,
            mobs: &villagers,
            cats: &[],
            active: |_| true,
        };
        assert!(attempt(&view).is_some());
    }

    #[test]
    fn cat_loaded_rejeita_agua_piso_perigoso_e_vila_de_outra_altura() {
        let (mut world, villagers) = fixture();
        for (below, at) in [
            (AIR, AIR),
            (STONE, WATER),
            (OAK_FENCE, AIR),
            (MAGMA, AIR),
            (DARK_OAK_LEAVES, AIR),
        ] {
            world.set_block_quiet(support(TARGET), below);
            world.set_block_quiet(TARGET, at);
            let view = LoadedVillage {
                world: &world,
                mobs: &villagers,
                cats: &[],
                active: |_| true,
            };
            assert!(attempt(&view).is_none(), "piso {below:?}, corpo {at:?}");
        }
        world.set_block_quiet(support(TARGET), BEDROCK);
        world.set_block_quiet(TARGET, AIR);
        let view = LoadedVillage {
            world: &world,
            mobs: &villagers,
            cats: &[],
            active: |_| true,
        };
        assert!(attempt(&view).is_some());
        assert!(view.close_to_village(TARGET + IVec3::new(0, 32, 0), 2));
        assert!(!view.close_to_village(TARGET + IVec3::new(0, 48, 0), 2));
        let nether = World::new_dimension(7, Dimension::Infernal);
        let view = LoadedVillage {
            world: &nether,
            mobs: &villagers,
            cats: &[],
            active: |_| panic!("consultou outra dimensão"),
        };
        assert!(attempt(&view).is_none());
    }

    #[test]
    fn cat_loaded_cota_usando_caixa_exclui_mortos_e_evitar_sobreposicao() {
        let (mut world, mut villagers) = fixture();
        let mut cats: Vec<_> = (0..5)
            .map(|i| {
                let p = IVec3::new(i + 1, TARGET.y, TARGET.z);
                world.set_block_quiet(support(p), STONE);
                Cat::spawn(&world, NonZeroU32::new(2 + i as u32).unwrap(), p).unwrap()
            })
            .collect();
        let high = TARGET + IVec3::new(0, 9, 0);
        world.set_block_quiet(support(high), STONE);
        cats.push(Cat::spawn(&world, NonZeroU32::new(11).unwrap(), high).unwrap());
        {
            let view = LoadedVillage {
                world: &world,
                mobs: &villagers,
                cats: &cats,
                active: |_| true,
            };
            assert_eq!(view.cats_in_box(TARGET, 48, 8), 5);
            assert!(attempt(&view).is_none());
        }
        cats[0].hurt(10);
        {
            let view = LoadedVillage {
                world: &world,
                mobs: &villagers,
                cats: &cats,
                active: |_| true,
            };
            assert_eq!(view.cats_in_box(TARGET, 48, 8), 4);
            assert!(attempt(&view).is_some());
        }
        villagers[0].pos = Vec3::new(-0.5, TARGET.y as f32, -0.5);
        let view = LoadedVillage {
            world: &world,
            mobs: &villagers,
            cats: &cats,
            active: |_| true,
        };
        assert!(attempt(&view).is_none());
    }
    #[test]
    fn cat_loaded_vila_gerada_preserva_cota_quatro_ate_home_novo() {
        use crate::{
            item::ItemRegistry,
            village::{activate_villages, village_plan, VillageState},
        };
        use std::collections::HashMap;

        let seed = 20261212;
        let center = village_plan(seed, (0, 0)).unwrap().center;
        let mut world = World::new(seed);
        world.generate_area(ChunkPos::from_world(center.x, center.z), 2);
        let mut villagers = Vec::new();
        let report = activate_villages(
            seed,
            &world,
            &mut VillageState::default(),
            &mut villagers,
            &mut HashMap::new(),
            Vec3::new(
                center.x as f32 + 0.5,
                center.y as f32 + 1.,
                center.z as f32 + 0.5,
            ),
            &ItemRegistry::new(),
        );
        assert_eq!(report.villagers_spawned, 4);
        let target = {
            let view = LoadedVillage {
                world: &world,
                mobs: &villagers,
                cats: &[],
                active: |_| true,
            };
            // Só descobre um ponto válido na praça. A tentativa guarda
            // esse Y; não faz a busca vertical em runtime.
            (-6..=6)
                .flat_map(|z| {
                    (-6..=6).flat_map(move |x| (1..=3).map(move |y| center + IVec3::new(x, y, z)))
                })
                .find(|&p| {
                    view.loaded_square(p, 10)
                        && view.on_ground_placement(p)
                        && view.occupied_homes(p, 48) == 4
                        && !villagers
                            .iter()
                            .any(|mob| mob.aabb().intersects(Aabb::block(p)))
                })
                .expect("ponto de piso desocupado com quatro lares")
        };
        let player = target + IVec3::new(-8, 0, -8);
        let try_spawn = |world: &World, villagers: &[Mob]| {
            LoadedVillage {
                world,
                mobs: villagers,
                cats: &[],
                active: |_| true,
            }
            .tick(
                &mut Default::default(),
                (true, true),
                Some(player),
                NonZeroU32::MIN,
                &mut Draw::default(),
            )
        };
        assert!(try_spawn(&world, &villagers).is_none());

        // Uma quinta cama válida ainda não é um lar. A bancada coloca
        // a cama e atribui um novo aldeão separadamente, sem alterar o gerador.
        let foot = target + IVec3::new(3, 4, 3);
        let head = foot + IVec3::new(1, 0, 0);
        for p in [foot, head] {
            world.set_block_quiet(support(p), STONE);
            world.set_block_quiet(p, AIR);
        }
        let facing = (0..4).find(|&f| facing_offset(f) == (1, 0)).unwrap();
        assert!(place_bed(&mut world, foot, facing));
        assert!(try_spawn(&world, &villagers).is_none());
        let mut new_resident = Mob::new(
            MobKind::Villager,
            Vec3::new(foot.x as f32 + 0.5, foot.y as f32, foot.z as f32 + 0.5),
            1,
        );
        new_resident.villager = Some(VillagerData::new(None, foot, foot, foot, foot));
        villagers.push(new_resident);
        assert_eq!(
            try_spawn(&world, &villagers).unwrap().pos().block_pos(),
            target
        );
        println!("CAT_GENERATED_VILLAGE_OK seed={seed} ordinary_homes=4 qa_homes=5");
    }
}
