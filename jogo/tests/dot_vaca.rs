use jogo_voxel::{
    block::{GRASS, SAND},
    breeding::{self, AnimalAge, COURTSHIP_TICKS, GROW_TICKS},
    farm_save,
    furnace::own_smelt_recipe,
    item::{self, ItemRegistry},
    math::{IVec3, Vec3},
    mob_model::{
        mob_parts, model_bounds, part_faces, procedural_sheet, EntitySheet, MobModelParams, PartTex,
    },
    mobs::{mob_def, Mob, MobKind, Spawner, MAX_PASSIVE},
    save::{game_from_bytes, world_to_bytes},
    world::World,
};

const POS: Vec3 = Vec3::new(8.5, 81.0, 8.5);

#[test]
fn codigos_ids_consumiveis_e_loot() {
    let registry = ItemRegistry::new();
    assert_eq!(item::ITEM_RAW_BEEF.0, 609);
    assert_eq!(item::ITEM_COOKED_BEEF.0, 610);
    assert_eq!(item::ITEM_MILK_BUCKET.0, 611);
    assert_eq!(registry.get(item::ITEM_MILK_BUCKET).unwrap().max_stack, 1);
    let raw = registry.get(item::ITEM_RAW_BEEF).unwrap().food.unwrap();
    let cooked = registry.get(item::ITEM_COOKED_BEEF).unwrap().food.unwrap();
    assert_eq!((raw.hunger, raw.saturation), (3, 1.8));
    assert_eq!((cooked.hunger, cooked.saturation), (8, 12.8));
    assert_eq!(
        own_smelt_recipe(item::ITEM_RAW_BEEF).unwrap().output,
        item::ITEM_COOKED_BEEF
    );
    let expected = [(item::ITEM_RAW_BEEF, 1, 3), (item::ITEM_LEATHER, 0, 2)];
    let mut observed = [[false; 4]; 2];
    for seed in 0..256 {
        let mut cow = Mob::new(MobKind::Cow, POS, seed);
        let (loot, xp) = cow.death_loot_with(None, &registry, true);
        assert!((1..=3).contains(&xp));
        assert!(loot
            .iter()
            .all(|s| expected.iter().any(|(item, _, _)| s.item == *item)));
        for (slot, (item, lower, upper)) in expected.into_iter().enumerate() {
            let count = loot.iter().find(|s| s.item == item).map_or(0, |s| s.count);
            assert!((lower..=upper).contains(&count));
            observed[slot][count as usize] = true;
        }
    }
    assert!(observed[0][1..=3].iter().all(|&yes| yes));
    assert!(observed[1][0..=2].iter().all(|&yes| yes));
    assert_eq!(
        jogo_voxel::vanilla_loot::mob_for_vanilla_id("cow"),
        Some(MobKind::Cow)
    );
}

#[test]
fn vaca_nasce_em_grama_e_compartilha_o_limite_com_os_passivos() {
    let mut world = World::new(73);
    for z in -37..=37 {
        for x in -37..=37 {
            world.set_block_quiet(IVec3::new(x, 80, z), GRASS);
        }
    }
    let player = Vec3::new(0.5, 81.0, 0.5);
    let seed = (0..128)
        .find(|seed| {
            Spawner::new(*seed)
                .tick(&world, &[], player, 0.8, 2.1)
                .is_some_and(|mob| {
                    mob.kind == MobKind::Cow
                        && world.get_block(mob.pos.block_pos() + IVec3::new(0, -1, 0)) == GRASS
                })
        })
        .expect("vaca distribuída no mesmo sorteio do pasto");
    let others: Vec<_> = (0..MAX_PASSIVE)
        .map(|i| {
            let species = [MobKind::Pig, MobKind::Cow, MobKind::Sheep, MobKind::Rabbit];
            Mob::new(species[i % species.len()], POS, i as u64 * 2 + 1)
        })
        .collect();
    assert!(Spawner::new(seed)
        .tick(&world, &others, player, 0.8, 2.1)
        .is_none());
    for z in -37..=37 {
        for x in -37..=37 {
            world.set_block_quiet(IVec3::new(x, 80, z), SAND);
        }
    }
    assert!(Spawner::new(seed)
        .tick(&world, &[], player, 0.8, 2.1)
        .is_none());
}

#[test]
fn trigo_filhote_e_save_do_curral_reabrem_sem_perder_id_ou_idade() {
    let mut world = World::new(5);
    world.set_block_quiet(IVec3::new(8, 80, 8), GRASS);
    let before = world_to_bytes(&world);
    let mut cows = vec![
        Mob::new(MobKind::Cow, POS, 1),
        Mob::new(MobKind::Cow, POS + Vec3::new(0.25, 0.0, 0.0), 3),
        Mob::new(MobKind::Cow, POS + Vec3::new(0.5, 0.0, 0.0), 5),
    ];
    assert!(!breeding::feed(&mut cows[0], item::ITEM_CARROT, 0));
    for m in &mut cows[..2] {
        assert!(breeding::feed(m, item::ITEM_WHEAT, 0));
    }
    assert_eq!(breeding::tick(&mut cows, &world, COURTSHIP_TICKS), 1);
    assert_eq!(cows[3].kind, MobKind::Cow);
    assert_eq!(
        cows[3].death_loot_with(None, &ItemRegistry::new(), true),
        (Vec::new(), 0)
    );
    let rows = farm_save::snapshot(&cows, COURTSHIP_TICKS + 10);
    assert_eq!(rows.len(), 3); // the untouched wild cow is not a save record
    assert!(rows.iter().all(|r| r.kind == MobKind::Cow));
    assert!(rows
        .iter()
        .any(|r| r.id == cows[3].id && u64::from(r.juvenile_ticks) == GROW_TICKS - 10));
    assert_eq!(farm_save::encode(&rows).unwrap().len(), 6 + 33 * 3);
    world.set_farm_records(&rows).unwrap();
    let reopen = game_from_bytes(&world_to_bytes(&world)).unwrap();
    let mut restored = Vec::new();
    farm_save::restore(&mut restored, &reopen.world.farm_records(), 1_000);
    let young = restored.iter().find(|m| m.id == cows[3].id).unwrap();
    assert!(
        matches!(breeding::age(young, 1_000), AnimalAge::Juvenile { until } if until == 1_000 + GROW_TICKS - 10)
    );
    assert_eq!(
        breeding::age(young, 1_000 + GROW_TICKS - 10),
        AnimalAge::Adult
    );
    world.set_farm_records(&[]).unwrap();
    assert_eq!(world_to_bytes(&world), before);
}

#[test]
fn modelo_9_caixas_uv_validas_sem_copiar_textura() {
    let parts = mob_parts(MobKind::Cow, &MobModelParams::idle());
    assert_eq!(parts.len(), 9); // torso, cabeça, 2 chifres, 4 pernas, úbere
    let (lo, hi) = model_bounds(&parts);
    assert!(lo.y.abs() < 1e-5);
    assert!((1.33..=1.4).contains(&hi.y));
    assert!(mob_def(MobKind::Cow).height >= hi.y);
    assert!((hi.z - lo.z) > (hi.x - lo.x));
    for part in &parts {
        assert!(matches!(
            part.tex,
            PartTex::Sheet {
                sheet: EntitySheet::Cow,
                ..
            }
        ));
        for face in part_faces(part) {
            let c = face.corners;
            assert!((c[1] - c[0]).cross(c[2] - c[0]).dot(face.normal) > 0.0);
        }
    }
    let sheet = procedural_sheet(EntitySheet::Cow);
    assert_eq!(sheet.len(), 64 * 64 * 4);
    assert!(sheet
        .chunks_exact(4)
        .any(|p| p[3] == 255 && p[0] > 180 && p[1] > 160));
    assert!(sheet
        .chunks_exact(4)
        .any(|p| p[3] == 255 && (60..115).contains(&p[0])));
    assert_eq!(
        EntitySheet::Cow.layer(),
        EntitySheet::EndCrystal.layer() + 1
    );
}
