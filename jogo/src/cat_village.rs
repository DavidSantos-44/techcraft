//! Adaptação de lares ocupados para a bancada de gatos. Não executa por
//! frame nem registra novos lares; consulta atribuições dos aldeões e
//! confere se a cama canônica ainda existe nos chunks ativos.
use std::collections::HashSet;

use crate::block::{bed_block, bed_facing, facing_offset, is_bed, is_bed_head};
use crate::chunk::ChunkPos;
use crate::dimension::Dimension;
use crate::math::IVec3;
use crate::mobs::{Mob, MobKind};
use crate::world::World;

fn bed_head(world: &World, assigned: IVec3, active: &impl Fn(ChunkPos) -> bool) -> Option<IVec3> {
    let usable = |p: IVec3| active(ChunkPos::from_world(p.x, p.z)) && world.is_resident(p);
    if !usable(assigned) {
        return None;
    }
    let block = world.get_block(assigned);
    if !is_bed(block) {
        return None;
    }
    let facing = bed_facing(block);
    let (dx, dz) = facing_offset(facing);
    let shift = |sign: i32| {
        Some(IVec3::new(
            assigned.x.checked_add(dx * sign)?,
            assigned.y,
            assigned.z.checked_add(dz * sign)?,
        ))
    };
    if is_bed_head(block) {
        let foot = shift(-1)?;
        (usable(foot) && world.get_block(foot) == bed_block(false, facing)).then_some(assigned)
    } else {
        let head = shift(1)?;
        (usable(head) && world.get_block(head) == bed_block(true, facing)).then_some(head)
    }
}

fn occupied_heads<'a>(
    world: &'a World,
    mobs: &'a [Mob],
    active: &'a impl Fn(ChunkPos) -> bool,
) -> impl Iterator<Item = IVec3> + 'a {
    mobs.iter().filter_map(move |mob| {
        if mob.kind != MobKind::Villager || !mob.health.is_finite() || mob.health <= 0.0 {
            return None;
        }
        bed_head(world, mob.villager?.bed, active)
    })
}

/// Conta as cabeças de cama válidas e únicas atribuídas a aldeões vivos.
/// Uma cama livre não conta. Um aldeão pode ocupar seu lar mesmo longe
/// dele; sua posição atual e a reserva temporária da rotina não contam.
/// Não materializa chunks nem altera a rotina dos aldeões.
pub fn occupied_homes(
    world: &World,
    mobs: &[Mob],
    center: IVec3,
    radius: u32,
    active: impl Fn(ChunkPos) -> bool,
) -> usize {
    if world.dimension != Dimension::Overworld {
        return 0;
    }
    let limit = i128::from(radius).pow(2);
    let within = |pos: IVec3| {
        let sq = |a, b| (i128::from(a) - i128::from(b)).pow(2);
        sq(pos.x, center.x) + sq(pos.y, center.y) + sq(pos.z, center.z) <= limit
    };
    occupied_heads(world, mobs, &active).filter(|&p| within(p))
        .collect::<HashSet<_>>().len()
}

// Somente na bancada: nenhuma chamada no loop ou no gerador normal.
#[cfg(feature = "qa-cat-arena")]
#[path = "cat_village_world.rs"]
pub mod loaded;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{AIR, STONE};
    use crate::building::place_bed;
    use crate::cat_spawn::{candidate, CatSite, CatSpawnDraw, CatSpawnView};
    use crate::chunk::{Chunk, ChunkPos};
    use crate::math::Vec3;
    use crate::village::VillagerData;

    fn villager(id: u64, bed: IVec3) -> Mob {
        let mut mob = Mob::new(MobKind::Villager, Vec3::new(77.5, 81.0, -3.5), id);
        mob.villager = Some(VillagerData::new(None, bed, bed, bed, bed));
        mob
    }

    fn set_bed(world: &mut World, foot: IVec3, facing: u8) -> IVec3 {
        let (dx, dz) = facing_offset(facing);
        let head = foot + IVec3::new(dx, 0, dz);
        for pos in [foot, head] {
            let chunk = ChunkPos::from_world(pos.x, pos.z);
            if !world.contains_chunk(chunk) {
                world.insert_chunk(Chunk::new(chunk));
            }
            world.set_block_quiet(IVec3::new(pos.x, pos.y - 1, pos.z), STONE);
        }
        assert!(place_bed(world, foot, facing));
        head
    }

    #[test]
    fn cat_homes_duas_metades_ou_dois_aldeoes_nao_duplicam_o_lar() {
        let mut world = World::new(7);
        let foot = IVec3::new(2, 81, 2);
        let head = set_bed(&mut world, foot, 2);
        let free = IVec3::new(5, 81, 2);
        set_bed(&mut world, free, 2);
        let mut dead = villager(5, free);
        dead.health = 0.0;
        let mobs = [villager(1, foot), villager(3, head), dead];
        assert_eq!(occupied_homes(&world, &mobs, foot, 48, |_| true), 1);
        world.set_block_quiet(foot, AIR);
        assert_eq!(occupied_homes(&world, &mobs, foot, 48, |_| true), 0);
    }

    #[test]
    fn cat_homes_cruzam_chunk_so_com_duas_metades_ativas_e_orientadas() {
        let mut world = World::new(7);
        let foot = IVec3::new(15, 81, 2);
        let facing = (0..4).find(|&i| facing_offset(i) == (1, 0)).unwrap();
        let head = set_bed(&mut world, foot, facing);
        let mobs = [villager(1, head)];
        let before = world.chunk_count();
        assert_eq!(occupied_homes(&world, &mobs, head, 48, |_| true), 1);
        assert_eq!(occupied_homes(&world, &mobs, head, 48, |p| p.x == 1), 0);
        assert_eq!(world.chunk_count(), before);
        world.set_block_quiet(foot, bed_block(false, (facing + 1) % 4));
        assert_eq!(occupied_homes(&world, &mobs, head, 48, |_| true), 0);
    }

    #[test]
    fn cat_homes_usam_coordenada_da_cabeca_e_distancia_tridimensional() {
        let mut world = World::new(7);
        let center = IVec3::new(0, 81, 2);
        let facing = (0..4).find(|&i| facing_offset(i) == (1, 0)).unwrap();
        let a = IVec3::new(47, 81, 2);
        let b = IVec3::new(47, 82, 3);
        let c = IVec3::new(48, 81, 4);
        set_bed(&mut world, a, facing);
        set_bed(&mut world, b, facing);
        set_bed(&mut world, c, facing);
        let mobs = [villager(1, a), villager(3, b), villager(5, c)];
        assert_eq!(occupied_homes(&world, &mobs, center, 48, |_| true), 1);
    }

    #[test]
    fn cat_homes_reabrem_sem_mudar_save_ou_resgatar_cama_quebrada() {
        use crate::save::{game_from_bytes, game_to_bytes_extras, SaveExtras, VillageSave};
        let mut world = World::new(7);
        let foot = IVec3::new(3, 81, 3);
        let a = set_bed(&mut world, foot, 2);
        let broken = IVec3::new(3, 81, 6);
        let b = set_bed(&mut world, broken, 2);
        world.set_block(broken, AIR);
        let mut mobs = [villager(1, a), villager(3, b)];
        // A rotina possui uma reserva transitória, mas o save contém
        // a atribuição do lar. Reabrir não precisa recriar a reserva.
        mobs[0].villager.as_mut().unwrap().poi = Some(crate::village::Poi {
            kind: crate::village::PoiKind::Bed,
            pos: a,
        });
        let state = crate::village::VillageState::default();
        let loaded = game_from_bytes(&game_to_bytes_extras(
            &world,
            None,
            &SaveExtras {
                furnaces: &Default::default(),
                chests: &Default::default(),
                button_timers: &Default::default(),
                enchanting: &Default::default(),
                anvils: &Default::default(),
                tech: None,
                village: Some(VillageSave {
                    state: &state,
                    mobs: &mobs,
                }),
                endgame: None,
                structures: None,
                brewing: None,
                wither: None,
                beacons: None,
            },
        ))
        .unwrap();
        assert_eq!(loaded.village_mobs.len(), 2);
        assert!(loaded
            .village_mobs
            .iter()
            .all(|m| m.villager.unwrap().poi.is_none()));
        assert_eq!(
            occupied_homes(&loaded.world, &loaded.village_mobs, foot, 48, |_| true),
            1
        );
        assert_eq!(loaded.world.get_block(broken), AIR);
    }

    struct Fixed;
    impl CatSpawnDraw for Fixed {
        fn next_magnitude_index(&mut self) -> u8 {
            0
        }
        fn next_negative(&mut self) -> bool {
            false
        }
    }

    struct Village<'a> {
        world: &'a World,
        mobs: &'a [Mob],
        cats: usize,
    }
    impl CatSpawnView for Village<'_> {
        fn loaded_square(&self, _: IVec3, _: i32) -> bool {
            true
        }
        fn on_ground_placement(&self, _: IVec3) -> bool {
            true
        }
        fn close_to_village(&self, _: IVec3, _: u8) -> bool {
            true
        }
        fn occupied_homes(&self, p: IVec3, r: u32) -> usize {
            occupied_homes(self.world, self.mobs, p, r, |_| true)
        }
        fn cats_in_box(&self, _: IVec3, _: u32, _: u32) -> usize {
            self.cats
        }
        fn inside_cat_hut_piece(&self, _: IVec3) -> bool {
            false
        }
    }

    #[test]
    fn cat_homes_cinco_lares_ativos_autorizam_candidato_quatro_nao() {
        let mut world = World::new(7);
        let p = IVec3::new(0, 81, 0);
        let mut mobs = Vec::new();
        for i in 0..5 {
            let foot = IVec3::new(2 + 2 * i, 81, 3);
            set_bed(&mut world, foot, 3);
            mobs.push(villager((2 * i + 1) as u64, foot));
        }
        for (n, cats, expected) in [(4, 0, None), (5, 5, None), (5, 4, Some(CatSite::Village))] {
            let view = Village {
                world: &world,
                mobs: &mobs[..n],
                cats,
            };
            assert_eq!(
                candidate(Some(p), &mut Fixed, &view).map(|c| c.site),
                expected
            );
        }
        // Percurso integrado da quota à entidade clicável, ainda na
        // bancada: cenário já carregado e piso da célula candidato.
        {
            use crate::cat_qa::{use_cat, Cat, CatUse, PlayerUse};
            use crate::item::{Inventory, ItemRegistry, ItemStack, ITEM_COD};
            use crate::survival::GameMode;
            use std::num::{NonZeroU32, NonZeroU64};
            let chosen = candidate(
                Some(p),
                &mut Fixed,
                &Village {
                    world: &world,
                    mobs: &mobs,
                    cats: 4,
                },
            )
            .unwrap();
            assert_eq!(chosen.pos, IVec3::new(8, 81, 8));
            world.set_block_quiet(IVec3::new(8, 80, 8), STONE);
            let id = NonZeroU32::new(1).unwrap();
            let player = NonZeroU64::new(2).unwrap();
            let mut cats = [Cat::spawn(&world, id, chosen.pos).unwrap()];
            let mut inventory = Inventory::new();
            inventory.slots[0] = Some(ItemStack::new(&ItemRegistry::new(), ITEM_COD, 1));
            let used = use_cat(
                &world,
                &mut cats,
                &mut inventory,
                PlayerUse {
                    player,
                    mode: GameMode::Survival,
                    eye: Vec3::new(8.5, 81.55, 6.0),
                    direction: Vec3::new(0.0, 0.0, 1.0),
                    reach: 3.0,
                },
                || 0,
            );
            assert_eq!(used, CatUse::Tamed(id));
            assert_eq!(cats[0].pet().unwrap().owner, player);
            assert_eq!(inventory.count_item(ITEM_COD), 0);
        }
        // Remove uma cama depois que a aldeia já foi carregada.
        world.set_block(IVec3::new(10, 81, 3), AIR);
        let view = Village {
            world: &world,
            mobs: &mobs,
            cats: 0,
        };
        assert_eq!(candidate(Some(p), &mut Fixed, &view), None);
    }
}
