use std::collections::HashMap;
use jogo_voxel::{
    block::FURNACE,
    furnace::{fuel_burn_secs, furnace_fuel_burn_secs, is_fuel, is_furnace_fuel, FurnaceClock, FurnaceState, COOK_SECS, FURNACE_STEP_SECS, LAVA_BUCKET_BURN_SECS},
    item::{ItemId, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_COAL, ITEM_GLASS, ITEM_LAVA_BUCKET, ITEM_SAND, ITEM_STONE, ITEM_WATER_BUCKET},
    math::IVec3,
    save::{game_from_bytes, game_to_bytes},
    world::World,
};
const POS: IVec3 = IVec3::new(8, 80, 8);
fn stack(r: &ItemRegistry, item: ItemId, count: u8) -> Option<ItemStack> {
    Some(ItemStack::new(r, item, count))
}
fn filled(r: &ItemRegistry, count: u8) -> FurnaceState {
    FurnaceState {
        input: stack(r, ITEM_SAND, count),
        fuel: stack(r, ITEM_LAVA_BUCKET, 1),
        ..FurnaceState::new()
    }
}

#[test]
fn lava_so_no_forno_comum_validacao_de_interface() {
    assert!(!is_fuel(ITEM_LAVA_BUCKET));
    assert_eq!(fuel_burn_secs(ITEM_LAVA_BUCKET), 0.0);
    assert!(is_furnace_fuel(ITEM_LAVA_BUCKET));
    assert_eq!(furnace_fuel_burn_secs(ITEM_LAVA_BUCKET), 1000.0);
    assert_eq!(furnace_fuel_burn_secs(ITEM_COAL), fuel_burn_secs(ITEM_COAL));
    assert!(!is_furnace_fuel(ITEM_WATER_BUCKET));
    assert!(!is_furnace_fuel(ITEM_BUCKET));
}

#[test]
fn balde_vazio_ja_no_inicio_e_exatamente_cem_itens_em_duas_pilhas() {
    let r = ItemRegistry::new();
    let mut f = filled(&r, 64);
    assert_eq!(f.tick(0.05, &r), 0);
    assert_eq!(f.fuel, stack(&r, ITEM_BUCKET, 1));
    assert_eq!(f.burn_total, LAVA_BUCKET_BURN_SECS);
    assert!(f.is_burning());
    // Usa o restante do primeiro tic até o primeiro lote terminar.
    assert_eq!(f.tick(64.0 * COOK_SECS - 0.05, &r), 64);
    assert_eq!(f.output, stack(&r, ITEM_GLASS, 64));
    assert_eq!(f.input, None);
    f.output = None;
    f.input = stack(&r, ITEM_SAND, 64);
    assert_eq!(f.tick(36.0 * COOK_SECS, &r), 36);
    assert_eq!(f.output, stack(&r, ITEM_GLASS, 36));
    assert_eq!(f.input, stack(&r, ITEM_SAND, 28));
    assert!(!f.is_burning());
    assert_eq!(f.tick(10.0, &r), 0);
    assert_eq!(f.fuel, stack(&r, ITEM_BUCKET, 1));
}

#[test]
fn sem_receita_ou_saida_bloqueada_nao_acende_nem_troca_balde() {
    let r = ItemRegistry::new();
    for (input, output) in [
        (None, None),
        (stack(&r, ITEM_BUCKET, 1), None),
        (stack(&r, ITEM_SAND, 1), stack(&r, ITEM_GLASS, 64)),
        (stack(&r, ITEM_SAND, 1), stack(&r, ITEM_STONE, 1)),
    ] {
        let mut f = FurnaceState {input, output, fuel: stack(&r, ITEM_LAVA_BUCKET, 1), ..FurnaceState::new()};
        let before = f;
        assert_eq!(f.tick(1000.0, &r), 0);
        assert_eq!(f, before);
    }
    let mut corrupt = filled(&r, 2);
    corrupt.fuel = stack(&r, ITEM_LAVA_BUCKET, 2);
    let before = corrupt;
    assert_eq!(corrupt.tick(1000.0, &r), 0);
    assert_eq!(corrupt, before);
}

#[test]
fn recarrega_balde_vazio_e_combustao_exata_sem_reativar_ou_duplicar() {
    let r = ItemRegistry::new();
    let mut world = World::new(92);
    world.set_block_quiet(POS, FURNACE);
    let mut f = filled(&r, 6);
    let mut saved = HashMap::from([(POS, f)]);
    let loaded = game_from_bytes(&game_to_bytes(&world, None, &saved)).unwrap();
    assert_eq!(loaded.furnaces[&POS].fuel, stack(&r, ITEM_LAVA_BUCKET, 1));
    assert_eq!(f.tick(13.0, &r), 1);
    assert_eq!((f.burn_remaining, f.cook_progress), (987.0, 3.0));
    saved.insert(POS, f);
    let loaded = game_from_bytes(&game_to_bytes(&world, None, &saved)).unwrap();
    let mut reopened = loaded.furnaces[&POS];
    assert_eq!(reopened, f);
    assert_eq!(reopened.fuel, stack(&r, ITEM_BUCKET, 1));
    assert_eq!(reopened.tick(7.0, &r), 1);
    assert_eq!(reopened.burn_remaining, 980.0);
    let drops = reopened.take_contents();
    assert_eq!(drops.iter().filter(|i| i.item == ITEM_BUCKET).map(|i| i.count as u32).sum::<u32>(), 1);
    assert!(!drops.iter().any(|i| i.item == ITEM_LAVA_BUCKET));
    assert_eq!(reopened.tick(10.0, &r), 0);
}

#[test]
fn relogio_exato_entrega_cem_itens_em_qualquer_frequencia() {
    let r = ItemRegistry::new();
    for hz in [20u32, 60, 120, 180, 240] {
        let mut clock = FurnaceClock::default();
        let mut f = filled(&r, 64);
        let mut finished = 0;
        let mut steps = 0;
        let mut second_started = false;
        for _ in 0..((1000 * hz) + 1) {
            let n = clock.advance(1.0 / hz as f32);
            if n == 0 { continue; }
            steps += n;
            finished += f.tick(n as f32 * FURNACE_STEP_SECS, &r);
            if finished == 64 && !second_started {
                second_started = true;
                f.output = None;
                f.input = stack(&r, ITEM_SAND, 64);
            }
        }
        assert_eq!(steps, 8000, "{hz} Hz");
        assert_eq!(finished, 100, "{hz} Hz");
        assert_eq!(f.burn_remaining, 0.0);
        assert_eq!(f.fuel, stack(&r, ITEM_BUCKET, 1));
        clock.reset();
        assert_eq!(clock.advance(0.09), 0);
        clock.reset();
        assert_eq!(clock.advance(0.037), 0);
    }
}
