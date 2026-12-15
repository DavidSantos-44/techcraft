use jogo_voxel::{
    block::{GRASS, SAND},
    breeding::{self, COURTSHIP_TICKS, GROW_TICKS},
    farm_save,
    furnace::own_smelt_recipe,
    item::{self, ItemRegistry},
    math::{IVec3, Vec3},
    mob_model::{mob_parts, model_bounds, procedural_sheet, EntitySheet, MobModelParams},
    mobs::{
        update_mobs, EggDrop, Mob, MobKind, Spawner, CHICKEN_EGG_MAX_SECS, CHICKEN_EGG_MIN_SECS,
        MAX_PASSIVE,
    },
    save::{game_from_bytes, world_to_bytes},
    world::World,
};

const POS: Vec3 = Vec3::new(8.5, 81.0, 8.5);
const STEP: f32 = 0.05;

fn world() -> World {
    let mut w = World::new(9);
    w.set_block_quiet(IVec3::new(8, 80, 8), GRASS);
    w
}

fn chicken(id: u64) -> Mob {
    let mut m = Mob::new(MobKind::Chicken, POS, id);
    // Keep this test chicken stationary without bypassing the real AI/physics.
    m.think_timer = 100_000.0;
    m
}

fn simulate_to_next_egg(chickens: &mut Vec<Mob>, world: &World) -> (usize, EggDrop) {
    for n in 1..=12_002 {
        let mut out = update_mobs(chickens, world, POS, true, 0.0, STEP);
        if let Some(egg) = out.eggs_laid.pop() {
            assert!(
                out.eggs_laid.is_empty(),
                "mais de um ovo da mesma galinha no passo"
            );
            return (n, egg);
        }
    }
    panic!("o relógio não produziu ovo até o teto de 600 s");
}

#[test]
fn dois_ovos_reais_nas_janelas_deterministicas() {
    let world = world();
    let mut chickens = vec![chicken(7)];
    let first = chickens[0].egg_remaining_secs().unwrap();
    assert!((CHICKEN_EGG_MIN_SECS..=CHICKEN_EGG_MAX_SECS).contains(&first));
    assert_eq!(chicken(7).egg_remaining_secs(), Some(first));
    let (n, egg) = simulate_to_next_egg(&mut chickens, &world);
    let elapsed = n as f64 * f64::from(STEP);
    assert!((first - 1.0e-6..=first + f64::from(STEP) + 1.0e-6).contains(&elapsed));
    assert_eq!(egg.chicken_id, chickens[0].id);
    assert!(egg.is_live(&chickens));
    assert!(world.is_resident(egg.pos.block_pos()));
    let second = chickens[0].egg_remaining_secs().unwrap();
    assert!((CHICKEN_EGG_MIN_SECS - 0.05..=CHICKEN_EGG_MAX_SECS).contains(&second));
    let (n2, egg2) = simulate_to_next_egg(&mut chickens, &world);
    assert!(egg2.is_live(&chickens));
    assert!(((n2 as f64 * f64::from(STEP)) - second).abs() <= f64::from(STEP) + 1.0e-6);
    println!("posturas após {n} e {n2} passos de 50 ms");
}

#[test]
fn ecossistema_morte_filhote_e_descarregamento_nao_postam() {
    let world = world();
    let mut chickens = vec![chicken(7)];
    let initial = chickens[0].egg_remaining_secs();
    let inactive = World::new(9);
    assert!(update_mobs(&mut chickens, &inactive, POS, true, 0.0, STEP)
        .eggs_laid
        .is_empty());
    assert_eq!(chickens[0].egg_remaining_secs(), initial);
    chickens[0].pos = POS;
    chickens[0].eco_id = Some(11);
    assert!(update_mobs(&mut chickens, &world, POS, true, 0.0, STEP)
        .eggs_laid
        .is_empty());
    assert_eq!(chickens[0].egg_remaining_secs(), initial);
    chickens[0].eco_id = None;
    assert!(update_mobs(
        &mut chickens,
        &world,
        POS + Vec3::new(100.0, 0.0, 0.0),
        true,
        0.0,
        STEP
    )
    .eggs_laid
    .is_empty());
    assert!(chickens.is_empty());

    let mut dead = chicken(7);
    dead.health = 0.0;
    chickens.push(dead);
    let out = update_mobs(&mut chickens, &world, POS, true, 0.0, STEP);
    assert_eq!(out.deaths.len(), 1);
    assert!(out.eggs_laid.is_empty());
    assert!(chickens.is_empty());

    let mut pair = vec![chicken(3), chicken(5)];
    assert!(breeding::feed(&mut pair[0], item::ITEM_SEEDS, 0));
    assert!(breeding::feed(&mut pair[1], item::ITEM_MELON_SEEDS, 0));
    assert_eq!(breeding::tick(&mut pair, &world, COURTSHIP_TICKS), 1);
    let mut young = pair.pop().unwrap();
    young.think_timer = 100_000.0;
    assert!(young.is_juvenile());
    let egg_clock = young.egg_remaining_secs();
    chickens.push(young);
    for _ in 0..12_001 {
        assert!(update_mobs(&mut chickens, &world, POS, true, 0.0, STEP)
            .eggs_laid
            .is_empty());
    }
    assert_eq!(chickens[0].egg_remaining_secs(), egg_clock);
    breeding::advance(&mut chickens, &world, COURTSHIP_TICKS + GROW_TICKS, true);
    assert!(!chickens[0].is_juvenile());
    assert!(update_mobs(&mut chickens, &world, POS, true, 0.0, STEP)
        .eggs_laid
        .is_empty());
    assert!(chickens[0].egg_remaining_secs().unwrap() < egg_clock.unwrap());
}

#[test]
fn sementes_cria_ovo_e_farm_tag_sem_renumerar() {
    let mut world = world();
    let baseline = world_to_bytes(&world);
    let mut pair = vec![chicken(3), chicken(5)];
    assert!(!breeding::feed(&mut pair[0], item::ITEM_WHEAT, 0));
    assert!(breeding::feed(&mut pair[0], item::ITEM_SEEDS, 0));
    assert!(breeding::feed(&mut pair[1], item::ITEM_MELON_SEEDS, 0));
    assert_eq!(breeding::tick(&mut pair, &world, COURTSHIP_TICKS), 1);
    let rows = farm_save::snapshot(&pair, COURTSHIP_TICKS + 10);
    assert_eq!(rows.len(), 3);
    assert_eq!(farm_save::encode(&rows).unwrap()[6], 5);
    world.set_farm_records(&rows).unwrap();
    let reopened = game_from_bytes(&world_to_bytes(&world)).unwrap();
    let mut reopened_chickens = Vec::new();
    farm_save::restore(&mut reopened_chickens, &reopened.world.farm_records(), 1000);
    assert!(reopened_chickens.iter().all(|c| c.kind == MobKind::Chicken));
    assert!(reopened_chickens
        .iter()
        .any(|c| c.id == pair[2].id && c.is_juvenile()));
    world.set_farm_records(&[]).unwrap();
    assert_eq!(baseline, world_to_bytes(&world));

    let items = ItemRegistry::new();
    assert_eq!(
        [
            item::ITEM_RAW_CHICKEN.0,
            item::ITEM_COOKED_CHICKEN.0,
            item::ITEM_FEATHER.0,
            item::ITEM_EGG.0
        ],
        [612, 613, 614, 615]
    );
    assert_eq!(items.get(item::ITEM_EGG).unwrap().max_stack, 16);
    assert!(items.get(item::ITEM_EGG).unwrap().food.is_none());
    assert_eq!(
        own_smelt_recipe(item::ITEM_RAW_CHICKEN).unwrap().output,
        item::ITEM_COOKED_CHICKEN
    );
    let (loot, xp) = pair[0].death_loot_with(None, &items, true);
    assert!(loot
        .iter()
        .any(|s| (s.item, s.count) == (item::ITEM_RAW_CHICKEN, 1)));
    assert!(loot
        .iter()
        .filter(|s| s.item == item::ITEM_FEATHER)
        .all(|s| s.count <= 2));
    assert!((1..=3).contains(&xp));
    assert_eq!(pair[2].death_loot_with(None, &items, true), (Vec::new(), 0));
}

#[test]
fn modelo_procedural_e_spawn_no_mesmo_teto() {
    let parts = mob_parts(MobKind::Chicken, &MobModelParams::idle());
    let (lo, hi) = model_bounds(&parts);
    assert_eq!(parts.len(), 8);
    assert!(lo.y.abs() < 1e-6);
    assert!((0.68..=0.71).contains(&hi.y));
    assert_eq!(EntitySheet::Chicken.layer(), EntitySheet::Cow.layer() + 1);
    let texels = procedural_sheet(EntitySheet::Chicken);
    assert!(texels
        .chunks_exact(4)
        .any(|p| p[3] == 255 && p[0] > 140 && p[1] < 80));
    let mut world = world();
    let player = Vec3::new(0.5, 81.0, 0.5);
    for z in -37..=37 {
        for x in -37..=37 {
            world.set_block_quiet(IVec3::new(x, 80, z), GRASS);
        }
    }
    let seed = (0..256)
        .find(|s| {
            Spawner::new(*s)
                .tick(&world, &[], player, 0.8, 2.1)
                .is_some_and(|m| m.kind == MobKind::Chicken)
        })
        .unwrap();
    let full: Vec<_> = (0..MAX_PASSIVE)
        .map(|n| chicken(n as u64 * 2 + 1))
        .collect();
    assert!(Spawner::new(seed)
        .tick(&world, &full, player, 0.8, 2.1)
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
