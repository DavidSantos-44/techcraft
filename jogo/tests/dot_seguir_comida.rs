use jogo_voxel::{
    block::{gate_block, GRASS, OAK_FENCE, STONE},
    breeding::{self, AnimalAge},
    item::{
        ItemId, ItemRegistry, ItemStack, ITEM_CARROT, ITEM_GOLDEN_CARROT, ITEM_MELON_SEEDS,
        ITEM_SEEDS, ITEM_WHEAT,
    },
    math::{IVec3, Vec3},
    mobs::{
        update_mobs_weather, update_mobs_weather_with_food, Mob, MobKind, MobState,
        FOOD_FOLLOW_STOP_DISTANCE,
    },
    survival::SurvivalState,
    world::World,
};

const PLAYER: Vec3 = Vec3::new(11.5, 81.0, 8.5);
const START: Vec3 = Vec3::new(5.5, 81.0, 8.5);

fn pasture() -> World {
    let mut world = World::new(65);
    for x in 0..16 {
        for z in 0..16 {
            world.set_block_quiet(IVec3::new(x, 80, z), GRASS);
        }
    }
    world
}

fn passive(kind: MobKind, pos: Vec3, id: u64) -> Mob {
    let mut m = Mob::new(kind, pos, id);
    // Excluir passeio aleatório do controle negativo.
    m.think_timer = 90.0;
    m
}

fn update(mobs: &mut Vec<Mob>, world: &World, player: Vec3, food: Option<ItemId>, ticks: i32) {
    for _ in 0..ticks {
        // Atração não depende de o jogador ser alvo de inimigos.
        update_mobs_weather_with_food(mobs, world, player, false, 0.7, 0.05, false, food);
    }
}

#[test]
fn segue_ate_distancia_segura_sem_consumir_e_sem_ativar_reproducao() {
    let registry = ItemRegistry::new();
    let mut held = SurvivalState::new();
    let wheat = ItemStack::new(&registry, ITEM_WHEAT, 3);
    held.inventory.slots[0] = Some(wheat);
    let world = pasture();
    let mut mobs = vec![
        passive(MobKind::Sheep, START, 1),
        passive(MobKind::Sheep, START + Vec3::new(0.2, 0.0, 0.0), 3),
    ];
    update(
        &mut mobs,
        &world,
        PLAYER,
        held.inventory.held().map(|s| s.item),
        130,
    );
    for m in &mobs {
        let dist = (m.pos - PLAYER).length();
        assert!(
            (FOOD_FOLLOW_STOP_DISTANCE - 0.12..=FOOD_FOLLOW_STOP_DISTANCE + 0.03).contains(&dist),
            "{dist}"
        );
        assert_eq!(m.state, MobState::FollowFood);
        assert_eq!(breeding::age(m, 130), AnimalAge::Adult);
        assert!(!m.is_juvenile());
    }
    assert_eq!(breeding::tick(&mut mobs, &world, 130), 0);
    assert_eq!(held.inventory.held(), Some(wheat));

    // A retirada usa o wrapper antigo sem contexto e não deixa o mob
    // perseguir se o jogador ainda se moveu depois.
    let previous = mobs[0].pos;
    for _ in 0..4 {
        update_mobs_weather(
            &mut mobs,
            &world,
            PLAYER + Vec3::new(2.0, 0.0, 0.0),
            false,
            0.7,
            0.05,
            false,
        );
    }
    assert_eq!(mobs[0].state, MobState::Idle);
    assert!((previous - mobs[0].pos).length() < 0.02);
}

#[test]
fn retirar_comida_em_movimento_freia_e_comida_errada_nao_atrai() {
    let world = pasture();
    for (kind, right, wrong) in [
        (MobKind::Sheep, ITEM_WHEAT, ITEM_CARROT),
        (MobKind::Cow, ITEM_WHEAT, ITEM_SEEDS),
        (MobKind::Pig, ITEM_CARROT, ITEM_GOLDEN_CARROT),
        (MobKind::Rabbit, ITEM_GOLDEN_CARROT, ITEM_WHEAT),
        (MobKind::Rabbit, ITEM_CARROT, ITEM_MELON_SEEDS),
        (MobKind::Chicken, ITEM_MELON_SEEDS, ITEM_CARROT),
        (MobKind::Chicken, ITEM_SEEDS, ITEM_WHEAT),
    ] {
        let mut mobs = vec![passive(kind, START, 1)];
        update(&mut mobs, &world, PLAYER, Some(wrong), 25);
        assert_eq!(mobs[0].state, MobState::Idle);
        assert!((mobs[0].pos.x - START.x).abs() < 0.001);
        update(&mut mobs, &world, PLAYER, Some(right), 30);
        let walking = mobs[0].pos;
        assert!(walking.x > START.x + 1.0, "{kind:?} não andou");
        assert!(mobs[0].vel.x > 0.1);
        update(&mut mobs, &world, PLAYER, None, 1);
        assert_eq!(mobs[0].state, MobState::Idle);
        assert!((walking.x - mobs[0].pos.x).abs() < 0.001);
    }
}

#[test]
fn encosta_na_cerca_parede_ou_portao_fechado_e_passa_com_portao_aberto() {
    for obstacle in [STONE, OAK_FENCE, gate_block(false, 2)] {
        let mut world = pasture();
        for z in 4..13 {
            world.set_block_quiet(IVec3::new(8, 81, z), OAK_FENCE);
        }
        let gate = IVec3::new(8, 81, 8);
        world.set_block_quiet(gate, obstacle);
        let mut mobs = vec![passive(MobKind::Cow, START, 1)];
        update(&mut mobs, &world, PLAYER, Some(ITEM_WHEAT), 190);
        let pos = mobs[0].pos;
        assert!(
            (7.3..8.4).contains(&pos.x),
            "barreira {obstacle:?}; x={}",
            pos.x
        );
        assert!((pos.y - START.y).abs() < 0.08, "tentou saltar barreira");
        assert_eq!(mobs[0].state, MobState::FollowFood);
        if obstacle == gate_block(false, 2) {
            world.set_block_quiet(gate, gate_block(true, 2));
            update(&mut mobs, &world, PLAYER, Some(ITEM_WHEAT), 110);
            assert!(
                mobs[0].pos.x > 9.8,
                "portão aberto ainda bloqueia: {:?}",
                mobs[0].pos
            );
        }
    }
}

#[test]
fn ovelha_atravessa_portao_aberto_no_eixo_z_sem_encurtar_alvo() {
    let mut world = pasture();
    for x in 4..13 {
        world.set_block_quiet(IVec3::new(x, 81, 8), OAK_FENCE);
    }
    let gate = IVec3::new(8, 81, 8);
    let target = Vec3::new(8.5, 81.0, 11.5);
    let mut mobs = vec![passive(MobKind::Sheep, Vec3::new(8.5, 81.0, 5.5), 1)];
    world.set_block_quiet(gate, gate_block(false, 0));
    update(&mut mobs, &world, target, Some(ITEM_WHEAT), 130);
    assert!((7.3..8.4).contains(&mobs[0].pos.z));
    world.set_block_quiet(gate, gate_block(true, 0));
    update(&mut mobs, &world, target, Some(ITEM_WHEAT), 130);
    assert!(mobs[0].pos.z > 9.8 && (mobs[0].pos - target).length() <= 1.44);
}

#[test]
fn fora_de_alcance_sem_chunk_ou_eco_nao_atraem_e_morto_nao_permanece() {
    let world = pasture();
    let mut mobs = vec![passive(MobKind::Sheep, START, 1)];
    update(
        &mut mobs,
        &world,
        Vec3::new(14.5, PLAYER.y, PLAYER.z),
        Some(ITEM_WHEAT),
        20,
    );
    assert_eq!(mobs[0].state, MobState::Idle); // 9 blocos
    update(
        &mut mobs,
        &world,
        PLAYER + Vec3::new(0.0, 3.0, 0.0),
        Some(ITEM_WHEAT),
        20,
    );
    assert_eq!(mobs[0].state, MobState::Idle); // desnível > 2
    mobs[0].eco_id = Some(19);
    update(&mut mobs, &world, PLAYER, Some(ITEM_WHEAT), 20);
    assert_eq!(mobs[0].state, MobState::Idle);
    mobs[0].eco_id = None;
    mobs[0].pos.x = 16.2;
    mobs[0].state = MobState::FollowFood;
    update(&mut mobs, &world, PLAYER, Some(ITEM_WHEAT), 1);
    assert_eq!(mobs[0].state, MobState::Idle); // mob no chunk não residente
    mobs[0].pos.x = 13.5;
    update(
        &mut mobs,
        &world,
        Vec3::new(17.5, PLAYER.y, PLAYER.z),
        Some(ITEM_WHEAT),
        1,
    );
    assert_eq!(mobs[0].state, MobState::Idle); // alvo no chunk não residente
    mobs[0].health = 0.0;
    let result = update_mobs_weather_with_food(
        &mut mobs,
        &world,
        PLAYER,
        true,
        0.7,
        0.05,
        false,
        Some(ITEM_WHEAT),
    );
    assert!(mobs.is_empty());
    assert_eq!(result.deaths.len(), 1);
}
