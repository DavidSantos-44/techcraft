//! Fundação da tech unificada: energia única com voltagem/amperagem,
//! cabo com perda/capacidade, fusível seguro, máquinas base
//! (triturador/fornalha elétrica/compressor), conduíte único de
//! item/fluido/energia, receitas de progressão e save v7/migração v6.

use std::collections::HashMap;

use jogo_voxel::block::{
    cable_block, conduit_block, fluid_block, FluidKind, AIR, CHEST, WATER,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::crafting::{find_recipe, recipes};
use jogo_voxel::furnace::{FurnaceState, COOK_SECS};
use jogo_voxel::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_BASIC_CIRCUIT, ITEM_BATTERY, ITEM_CABLE_HV,
    ITEM_CABLE_LV, ITEM_CABLE_MV, ITEM_COAL, ITEM_COMPRESSOR, ITEM_COMPRESSOR_MV,
    ITEM_CONDUIT_ADVANCED, ITEM_CONDUIT_BASIC, ITEM_CONDUIT_ELITE, ITEM_COPPER_DUST,
    ITEM_COPPER_INGOT, ITEM_COPPER_PLATE, ITEM_COPPER_WIRE, ITEM_CRUSHER,
    ITEM_CRUSHER_MV, ITEM_DIRT, ITEM_ELECTRIC_FURNACE, ITEM_FURNACE, ITEM_GENERATOR,
    ITEM_GENERATOR_MV, ITEM_GLASS, ITEM_GOLD_DUST, ITEM_GOLD_INGOT, ITEM_GOLD_PLATE,
    ITEM_IRON_DUST, ITEM_IRON_INGOT, ITEM_IRON_PLATE, ITEM_PISTON, ITEM_RAW_COPPER,
    ITEM_RAW_GOLD, ITEM_RAW_IRON, ITEM_REDSTONE,
};
use jogo_voxel::math::IVec3;
use jogo_voxel::save::{game_from_bytes, game_to_bytes_extras, SaveExtras, SAVE_VERSION};
use jogo_voxel::storage::ChestState;
use jogo_voxel::tech::{
    cable_def, conduit_def, conduit_rates, machine_recipe, FaceMode, MachineKind,
    MachineState, TechState, VoltageTier, TECH_TICK_SECS,
};
use jogo_voxel::world::World;

fn stack(reg: &ItemRegistry, item: ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

/// Mundo com uma faixa de ar limpa em y=40..50 para montar a linha.
fn test_world() -> World {
    let mut world = World::new(7);
    world.generate_area(ChunkPos::new(0, 0), 1);
    for x in -8..24 {
        for y in 40..52 {
            for z in -8..9 {
                world.set_block(IVec3::new(x, y, z), AIR);
            }
        }
    }
    world
}

fn place_machine(
    world: &mut World,
    tech: &mut TechState,
    pos: IVec3,
    kind: MachineKind,
    tier: VoltageTier,
) {
    world.set_block(pos, kind.block());
    tech.ensure_machine(pos, kind, tier);
}

fn place_conduit(world: &mut World, tech: &mut TechState, pos: IVec3, tier: u8) {
    world.set_block(pos, conduit_block(tier));
    tech.ensure_conduit(pos);
}

fn tick_n(
    tech: &mut TechState,
    world: &mut World,
    chests: &mut HashMap<IVec3, ChestState>,
    furnaces: &mut HashMap<IVec3, FurnaceState>,
    reg: &ItemRegistry,
    n: usize,
) {
    for _ in 0..n {
        tech.tick(world, chests, furnaces, TECH_TICK_SECS, reg);
    }
}

fn recipe_output(
    grid: &[Option<ItemId>],
    w: usize,
    h: usize,
) -> Option<(ItemId, u8)> {
    let all = recipes();
    find_recipe(&all, grid, w, h).map(|r| (r.output, r.output_count))
}

#[test]
fn tiers_perda_capacidade_e_receitas_de_maquina() {
    assert_eq!(VoltageTier::Low.volts(), 32);
    assert_eq!(VoltageTier::Medium.volts(), 128);
    assert_eq!(VoltageTier::High.volts(), 512);
    // Cabo: capacidade e perda sobem com o tier; conduíte perde 1 V a mais.
    assert_eq!((cable_def(0).max_amps, cable_def(0).loss_volts_per_block), (4, 1));
    assert_eq!((cable_def(1).max_amps, cable_def(1).loss_volts_per_block), (8, 2));
    assert_eq!((cable_def(2).max_amps, cable_def(2).loss_volts_per_block), (16, 4));
    assert_eq!(conduit_def(0).loss_volts_per_block, 2);
    assert_eq!(conduit_rates(0), (4, 10, 100));
    assert_eq!(conduit_rates(2), (64, 2, 1000));

    // Triturador dobra o minério; pó funde em barra; compressor faz placa.
    for (raw, dust) in [
        (ITEM_RAW_IRON, ITEM_IRON_DUST),
        (ITEM_RAW_COPPER, ITEM_COPPER_DUST),
        (ITEM_RAW_GOLD, ITEM_GOLD_DUST),
    ] {
        let recipe = machine_recipe(MachineKind::Crusher, raw).unwrap();
        assert_eq!((recipe.output, recipe.output_count), (dust, 2));
    }
    let furnace_recipe =
        machine_recipe(MachineKind::ElectricFurnace, ITEM_IRON_DUST).unwrap();
    assert_eq!(furnace_recipe.output, ITEM_IRON_INGOT);
    // Fornalha elétrica: 100 ticks = 5 s, metade da de carvão.
    assert!(furnace_recipe.duration_ticks as f32 * TECH_TICK_SECS < COOK_SECS);
    assert_eq!(
        machine_recipe(MachineKind::Compressor, ITEM_COPPER_INGOT)
            .unwrap()
            .output,
        ITEM_COPPER_PLATE
    );
    assert!(machine_recipe(MachineKind::Generator, ITEM_RAW_IRON).is_none());
}

#[test]
fn primeira_linha_gerador_cabo_triturador() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let gen = IVec3::new(0, 42, 0);
    let crusher = IVec3::new(2, 42, 0);
    place_machine(&mut world, &mut tech, gen, MachineKind::Generator, VoltageTier::Low);
    world.set_block(IVec3::new(1, 42, 0), cable_block(0));
    place_machine(&mut world, &mut tech, crusher, MachineKind::Crusher, VoltageTier::Low);
    tech.machines.get_mut(&gen).unwrap().fuel = Some(stack(&reg, ITEM_COAL, 1));
    tech.machines.get_mut(&crusher).unwrap().input =
        Some(stack(&reg, ITEM_RAW_IRON, 1));

    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 140);
    let crusher_state = tech.machines[&crusher];
    assert!(crusher_state.input.is_none(), "minério consumido");
    assert_eq!(
        crusher_state.output.map(|s| (s.item, s.count)),
        Some((ITEM_IRON_DUST, 2)),
        "1 minério bruto vira 2 pós"
    );
    assert!(tech.machines[&gen].fuel.is_none(), "carvão queimando");
    assert!(tech.machines[&gen].burn_remaining_ticks > 0);
}

#[test]
fn bateria_carrega_e_depois_alimenta_maquina() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let gen = IVec3::new(0, 42, 0);
    let battery = IVec3::new(2, 42, 0);
    place_machine(&mut world, &mut tech, gen, MachineKind::Generator, VoltageTier::Low);
    world.set_block(IVec3::new(1, 42, 0), cable_block(0));
    place_machine(&mut world, &mut tech, battery, MachineKind::Battery, VoltageTier::Low);
    tech.machines.get_mut(&gen).unwrap().fuel = Some(stack(&reg, ITEM_COAL, 1));
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 10);
    // 10 ticks entregando 31 (32 − 1 de perda do cabo) por tick.
    assert_eq!(tech.machines[&battery].energy, 310);

    // Agora a bateria sozinha alimenta o triturador pelo cabo.
    let mut world = test_world();
    let mut tech = TechState::new();
    let battery = IVec3::new(0, 42, 0);
    let crusher = IVec3::new(2, 42, 0);
    place_machine(&mut world, &mut tech, battery, MachineKind::Battery, VoltageTier::Low);
    world.set_block(IVec3::new(1, 42, 0), cable_block(0));
    place_machine(&mut world, &mut tech, crusher, MachineKind::Crusher, VoltageTier::Low);
    tech.machines.get_mut(&battery).unwrap().energy = 6400;
    tech.machines.get_mut(&crusher).unwrap().input =
        Some(stack(&reg, ITEM_RAW_GOLD, 1));
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 140);
    assert_eq!(
        tech.machines[&crusher].output.map(|s| (s.item, s.count)),
        Some((ITEM_GOLD_DUST, 2))
    );
    assert!(tech.machines[&battery].energy < 6400, "bateria descarregou");
}

#[test]
fn perda_por_distancia_e_capacidade_do_cabo() {
    let reg = ItemRegistry::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();

    // Encostado: entrega cheia, sem perda.
    let mut world = test_world();
    let mut tech = TechState::new();
    let battery = IVec3::new(0, 42, 0);
    let crusher = IVec3::new(1, 42, 0);
    place_machine(&mut world, &mut tech, battery, MachineKind::Battery, VoltageTier::Low);
    place_machine(&mut world, &mut tech, crusher, MachineKind::Crusher, VoltageTier::Low);
    tech.machines.get_mut(&battery).unwrap().energy = 3200;
    let report = tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert_eq!((report.energy_delivered, report.energy_lost), (32, 0));

    // 10 cabos: perde 10 V, entrega 22 por ampère.
    let mut world = test_world();
    let mut tech = TechState::new();
    place_machine(&mut world, &mut tech, battery, MachineKind::Battery, VoltageTier::Low);
    for x in 1..=10 {
        world.set_block(IVec3::new(x, 42, 0), cable_block(0));
    }
    let far = IVec3::new(11, 42, 0);
    place_machine(&mut world, &mut tech, far, MachineKind::Crusher, VoltageTier::Low);
    tech.machines.get_mut(&battery).unwrap().energy = 3200;
    let report = tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert_eq!((report.energy_delivered, report.energy_lost), (22, 10));
    assert_eq!(tech.machines[&far].energy, 22);

    // Capacidade: cabo de baixa aguenta 4 A; 5 máquinas pedindo 1 A
    // cada, só 4 recebem no tick.
    let mut world = test_world();
    let mut tech = TechState::new();
    let cable = IVec3::new(0, 42, 0);
    place_machine(
        &mut world,
        &mut tech,
        IVec3::new(-1, 42, 0),
        MachineKind::Battery,
        VoltageTier::Low,
    );
    world.set_block(cable, cable_block(0));
    let sinks = [
        IVec3::new(1, 42, 0),
        IVec3::new(0, 43, 0),
        IVec3::new(0, 41, 0),
        IVec3::new(0, 42, 1),
        IVec3::new(0, 42, -1),
    ];
    for pos in sinks {
        place_machine(&mut world, &mut tech, pos, MachineKind::Crusher, VoltageTier::Low);
    }
    tech.machines.get_mut(&IVec3::new(-1, 42, 0)).unwrap().energy = 32000;
    tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    let fed = sinks.iter().filter(|pos| tech.machines[pos].energy > 0).count();
    assert_eq!(fed, 4, "cabo de 4 A alimenta 4 máquinas por tick");
}

#[test]
fn sobrevoltagem_queima_fusivel_sem_explodir_e_troca_conserta() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let gen = IVec3::new(0, 42, 0);
    let crusher = IVec3::new(1, 42, 0);
    place_machine(
        &mut world,
        &mut tech,
        gen,
        MachineKind::Generator,
        VoltageTier::Medium,
    );
    place_machine(&mut world, &mut tech, crusher, MachineKind::Crusher, VoltageTier::Low);
    tech.machines.get_mut(&gen).unwrap().fuel = Some(stack(&reg, ITEM_COAL, 1));
    tech.machines.get_mut(&crusher).unwrap().input =
        Some(stack(&reg, ITEM_RAW_IRON, 1));
    let report = tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert_eq!(report.fuses_burned, 1);
    assert!(tech.machines[&crusher].fuse_burned);
    assert_eq!(tech.machines[&crusher].energy, 0, "recusa energia");
    assert_eq!(
        world.get_block(crusher),
        MachineKind::Crusher.block(),
        "não explodiu"
    );

    // Troca o fusível e baixa o gerador para o tier certo: volta a rodar.
    assert!(tech.machines.get_mut(&crusher).unwrap().repair_fuse());
    assert!(!tech.machines.get_mut(&crusher).unwrap().repair_fuse());
    {
        let generator = tech.machines.get_mut(&gen).unwrap();
        generator.tier = VoltageTier::Low;
        generator.energy = 0;
    }
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 140);
    assert_eq!(
        tech.machines[&crusher].output.map(|s| (s.item, s.count)),
        Some((ITEM_IRON_DUST, 2))
    );
}

#[test]
fn voltagem_baixa_nao_alimenta_maquina_media_e_cabo_fraco_bloqueia() {
    let reg = ItemRegistry::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();

    // Gerador baixo encostado em máquina média: sem energia, sem dano.
    let mut world = test_world();
    let mut tech = TechState::new();
    let gen = IVec3::new(0, 42, 0);
    let crusher = IVec3::new(1, 42, 0);
    place_machine(&mut world, &mut tech, gen, MachineKind::Generator, VoltageTier::Low);
    place_machine(
        &mut world,
        &mut tech,
        crusher,
        MachineKind::Crusher,
        VoltageTier::Medium,
    );
    tech.machines.get_mut(&gen).unwrap().fuel = Some(stack(&reg, ITEM_COAL, 1));
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 10);
    assert_eq!(tech.machines[&crusher].energy, 0);
    assert!(!tech.machines[&crusher].fuse_burned);

    // Cabo de baixa entre fonte média e máquina média: não conduz.
    let mut world = test_world();
    let mut tech = TechState::new();
    place_machine(
        &mut world,
        &mut tech,
        gen,
        MachineKind::Generator,
        VoltageTier::Medium,
    );
    world.set_block(crusher, cable_block(0));
    let far = IVec3::new(2, 42, 0);
    place_machine(&mut world, &mut tech, far, MachineKind::Crusher, VoltageTier::Medium);
    tech.machines.get_mut(&gen).unwrap().fuel = Some(stack(&reg, ITEM_COAL, 1));
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 10);
    assert_eq!(tech.machines[&far].energy, 0);
    assert!(!tech.machines[&far].fuse_burned);
}

#[test]
fn maquina_sem_energia_espera_saida_cheia_nao_consome_e_gerador_cheio_pausa() {
    let reg = ItemRegistry::new();
    // Sem energia: progresso não anda, entrada intacta.
    let mut crusher = MachineState::new(MachineKind::Crusher, VoltageTier::Low);
    crusher.input = Some(stack(&reg, ITEM_RAW_IRON, 3));
    for _ in 0..10 {
        crusher.tick_internal(&reg);
    }
    assert_eq!(crusher.progress_ticks, 0);
    assert_eq!(crusher.input.map(|s| s.count), Some(3));

    // Saída cheia: não consome entrada nem energia.
    crusher.output = Some(stack(&reg, ITEM_IRON_DUST, 64));
    crusher.energy = crusher.energy_capacity();
    let energy_before = crusher.energy;
    for _ in 0..10 {
        crusher.tick_internal(&reg);
    }
    assert_eq!(crusher.energy, energy_before);
    assert_eq!(crusher.input.map(|s| s.count), Some(3));

    // Gerador com buffer cheio não queima combustível à toa.
    let mut generator = MachineState::new(MachineKind::Generator, VoltageTier::Low);
    generator.energy = generator.energy_capacity();
    generator.fuel = Some(stack(&reg, ITEM_COAL, 2));
    generator.tick_internal(&reg);
    assert_eq!(generator.fuel.map(|s| s.count), Some(2));
    assert_eq!(generator.burn_remaining_ticks, 0);
}

#[test]
fn compressor_fornalha_eletrica_e_tier_medio_mais_rapido() {
    let reg = ItemRegistry::new();
    let mut compressor = MachineState::new(MachineKind::Compressor, VoltageTier::Low);
    compressor.input = Some(stack(&reg, ITEM_IRON_INGOT, 1));
    compressor.energy = compressor.energy_capacity();
    for _ in 0..100 {
        compressor.tick_internal(&reg);
    }
    assert_eq!(
        compressor.output.map(|s| (s.item, s.count)),
        Some((ITEM_IRON_PLATE, 1))
    );

    let mut furnace =
        MachineState::new(MachineKind::ElectricFurnace, VoltageTier::Low);
    furnace.input = Some(stack(&reg, ITEM_COPPER_DUST, 1));
    furnace.energy = furnace.energy_capacity();
    for _ in 0..100 {
        furnace.tick_internal(&reg);
    }
    assert_eq!(
        furnace.output.map(|s| (s.item, s.count)),
        Some((ITEM_COPPER_INGOT, 1))
    );

    // Média voltagem faz a mesma receita em metade dos ticks.
    let mut fast = MachineState::new(MachineKind::Crusher, VoltageTier::Medium);
    fast.input = Some(stack(&reg, ITEM_RAW_COPPER, 1));
    fast.energy = fast.energy_capacity();
    for _ in 0..50 {
        fast.tick_internal(&reg);
    }
    assert_eq!(
        fast.output.map(|s| (s.item, s.count)),
        Some((ITEM_COPPER_DUST, 2))
    );
}

/// Faces: 0 +X, 1 −X, resto desligado (configuração explícita).
fn configure_x_faces(tech: &mut TechState, pos: IVec3, west: FaceMode, east: FaceMode) {
    let conduit = tech.conduits.get_mut(&pos).unwrap();
    for face in conduit.faces.iter_mut() {
        face.mode = FaceMode::Off;
    }
    conduit.faces[1].mode = west;
    conduit.faces[0].mode = east;
}

fn chest_total(chest: &ChestState, item: ItemId) -> u32 {
    chest
        .slots
        .iter()
        .flatten()
        .filter(|s| s.item == item)
        .map(|s| s.count as u32)
        .sum()
}

#[test]
fn conduíte_item_bau_para_bau_sem_perder_nem_duplicar() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut furnaces = HashMap::new();
    let source_pos = IVec3::new(0, 42, 0);
    let conduit_pos = IVec3::new(1, 42, 0);
    let dest_pos = IVec3::new(2, 42, 0);
    world.set_block(source_pos, CHEST);
    world.set_block(dest_pos, CHEST);
    place_conduit(&mut world, &mut tech, conduit_pos, 0);
    configure_x_faces(&mut tech, conduit_pos, FaceMode::Extract, FaceMode::Insert);
    let mut source = ChestState::new();
    source.slots[0] = Some(stack(&reg, ITEM_RAW_IRON, 10));
    let mut chests = HashMap::new();
    chests.insert(source_pos, source);
    chests.insert(dest_pos, ChestState::new());

    for _ in 0..200 {
        tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
        let total = chest_total(&chests[&source_pos], ITEM_RAW_IRON)
            + chest_total(&chests[&dest_pos], ITEM_RAW_IRON)
            + tech.conduits[&conduit_pos]
                .item_buffer
                .map(|s| s.count as u32)
                .unwrap_or(0);
        assert_eq!(total, 10, "item nunca some nem duplica");
    }
    assert_eq!(chest_total(&chests[&dest_pos], ITEM_RAW_IRON), 10);
    assert_eq!(chest_total(&chests[&source_pos], ITEM_RAW_IRON), 0);
}

#[test]
fn conduíte_item_filtro_modo_e_conduíte_para_conduíte() {
    let reg = ItemRegistry::new();
    let mut furnaces = HashMap::new();

    // Filtro: só minério bruto sai do baú; terra fica.
    let mut world = test_world();
    let mut tech = TechState::new();
    let source_pos = IVec3::new(0, 42, 0);
    let conduit_pos = IVec3::new(1, 42, 0);
    let dest_pos = IVec3::new(2, 42, 0);
    world.set_block(source_pos, CHEST);
    world.set_block(dest_pos, CHEST);
    place_conduit(&mut world, &mut tech, conduit_pos, 0);
    configure_x_faces(&mut tech, conduit_pos, FaceMode::Extract, FaceMode::Insert);
    tech.conduits.get_mut(&conduit_pos).unwrap().faces[1].filter =
        Some(ITEM_RAW_IRON);
    let mut source = ChestState::new();
    source.slots[0] = Some(stack(&reg, ITEM_DIRT, 5));
    source.slots[1] = Some(stack(&reg, ITEM_RAW_IRON, 5));
    let mut chests = HashMap::new();
    chests.insert(source_pos, source);
    chests.insert(dest_pos, ChestState::new());
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 120);
    assert_eq!(chest_total(&chests[&dest_pos], ITEM_RAW_IRON), 5);
    assert_eq!(chest_total(&chests[&dest_pos], ITEM_DIRT), 0);
    assert_eq!(chest_total(&chests[&source_pos], ITEM_DIRT), 5);

    // Face desligada: nada se move.
    let mut world = test_world();
    let mut tech = TechState::new();
    world.set_block(source_pos, CHEST);
    world.set_block(dest_pos, CHEST);
    place_conduit(&mut world, &mut tech, conduit_pos, 0);
    configure_x_faces(&mut tech, conduit_pos, FaceMode::Off, FaceMode::Insert);
    let mut source = ChestState::new();
    source.slots[0] = Some(stack(&reg, ITEM_RAW_IRON, 5));
    let mut chests = HashMap::new();
    chests.insert(source_pos, source);
    chests.insert(dest_pos, ChestState::new());
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 30);
    assert_eq!(chest_total(&chests[&source_pos], ITEM_RAW_IRON), 5);
    assert_eq!(chest_total(&chests[&dest_pos], ITEM_RAW_IRON), 0);

    // Conduíte para conduíte: baú → c1 → c2 → baú, total conservado.
    let mut world = test_world();
    let mut tech = TechState::new();
    let c1 = IVec3::new(1, 42, 0);
    let c2 = IVec3::new(2, 42, 0);
    let dest_pos = IVec3::new(3, 42, 0);
    world.set_block(source_pos, CHEST);
    world.set_block(dest_pos, CHEST);
    place_conduit(&mut world, &mut tech, c1, 0);
    place_conduit(&mut world, &mut tech, c2, 0);
    configure_x_faces(&mut tech, c1, FaceMode::Extract, FaceMode::Insert);
    configure_x_faces(&mut tech, c2, FaceMode::Extract, FaceMode::Insert);
    let mut source = ChestState::new();
    source.slots[0] = Some(stack(&reg, ITEM_RAW_IRON, 8));
    let mut chests = HashMap::new();
    chests.insert(source_pos, source);
    chests.insert(dest_pos, ChestState::new());
    for _ in 0..300 {
        tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
        let total = chest_total(&chests[&source_pos], ITEM_RAW_IRON)
            + chest_total(&chests[&dest_pos], ITEM_RAW_IRON)
            + [c1, c2]
                .iter()
                .map(|pos| {
                    tech.conduits[pos]
                        .item_buffer
                        .map(|s| s.count as u32)
                        .unwrap_or(0)
                })
                .sum::<u32>();
        assert_eq!(total, 8);
    }
    assert_eq!(chest_total(&chests[&dest_pos], ITEM_RAW_IRON), 8);
}

#[test]
fn conduíte_fluido_extrai_move_e_coloca_fonte_sem_perder() {
    let reg = ItemRegistry::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();

    // Fonte → conduíte → ar: a fonte muda de lugar, 1000 mB exatos.
    let mut world = test_world();
    let mut tech = TechState::new();
    let source_pos = IVec3::new(0, 42, 0);
    let conduit_pos = IVec3::new(1, 42, 0);
    let dest_pos = IVec3::new(2, 42, 0);
    world.set_block(source_pos, WATER);
    place_conduit(&mut world, &mut tech, conduit_pos, 0);
    configure_x_faces(&mut tech, conduit_pos, FaceMode::Extract, FaceMode::Insert);
    tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert!(world.get_block(source_pos).is_air(), "fonte extraída");
    assert_eq!(
        tech.conduits[&conduit_pos].fluid_buffer,
        Some((FluidKind::Water, 1000))
    );
    tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert_eq!(world.get_block(dest_pos), fluid_block(FluidKind::Water, 0, false));
    assert_eq!(tech.conduits[&conduit_pos].fluid_buffer, None);

    // Conduíte para conduíte: 100 mB/tick no básico, total conservado.
    let mut world = test_world();
    let mut tech = TechState::new();
    let c1 = IVec3::new(1, 42, 0);
    let c2 = IVec3::new(2, 42, 0);
    place_conduit(&mut world, &mut tech, c1, 0);
    place_conduit(&mut world, &mut tech, c2, 0);
    configure_x_faces(&mut tech, c1, FaceMode::Off, FaceMode::Insert);
    configure_x_faces(&mut tech, c2, FaceMode::Extract, FaceMode::Off);
    tech.conduits.get_mut(&c1).unwrap().fluid_buffer =
        Some((FluidKind::Lava, 1000));
    for _ in 0..10 {
        tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
        let total: u32 = [c1, c2]
            .iter()
            .map(|pos| {
                tech.conduits[pos].fluid_buffer.map(|(_, mb)| mb).unwrap_or(0)
            })
            .sum();
        assert_eq!(total, 1000, "fluido nunca some nem duplica");
    }
    assert_eq!(
        tech.conduits[&c2].fluid_buffer,
        Some((FluidKind::Lava, 1000)),
        "c1={:?} c2={:?}",
        tech.conduits[&c1],
        tech.conduits[&c2]
    );
    assert_eq!(tech.conduits[&c1].fluid_buffer, None);
}

#[test]
fn conduíte_tambem_carrega_energia() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let gen = IVec3::new(0, 42, 0);
    let conduit_pos = IVec3::new(1, 42, 0);
    let crusher = IVec3::new(2, 42, 0);
    place_machine(&mut world, &mut tech, gen, MachineKind::Generator, VoltageTier::Low);
    place_conduit(&mut world, &mut tech, conduit_pos, 0);
    // Faces desligadas isolam o canal de energia (item/fluido parados).
    configure_x_faces(&mut tech, conduit_pos, FaceMode::Off, FaceMode::Off);
    place_machine(&mut world, &mut tech, crusher, MachineKind::Crusher, VoltageTier::Low);
    tech.machines.get_mut(&gen).unwrap().fuel = Some(stack(&reg, ITEM_COAL, 1));
    tech.machines.get_mut(&crusher).unwrap().input =
        Some(stack(&reg, ITEM_RAW_IRON, 1));
    // Primeiro tick: conduíte básico perde 2 V, entrega 30.
    let report = tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert_eq!((report.energy_delivered, report.energy_lost), (30, 2));
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 220);
    assert_eq!(
        tech.machines[&crusher].output.map(|s| (s.item, s.count)),
        Some((ITEM_IRON_DUST, 2)),
        "linha completa pelo conduíte único: gen={:?} crusher={:?} conduit={:?}",
        tech.machines[&gen],
        tech.machines[&crusher],
        tech.conduits[&conduit_pos]
    );
}

#[test]
fn orcamento_de_nos_adia_rede_grande_sem_varrer_o_mundo() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let battery = IVec3::new(0, 42, 0);
    place_machine(&mut world, &mut tech, battery, MachineKind::Battery, VoltageTier::Low);
    for x in 1..=20 {
        world.set_block(IVec3::new(x, 42, 0), cable_block(0));
    }
    let crusher = IVec3::new(21, 42, 0);
    place_machine(&mut world, &mut tech, crusher, MachineKind::Crusher, VoltageTier::Low);
    tech.machines.get_mut(&battery).unwrap().energy = 32000;

    let report = tech.tick_with_budget(
        &mut world,
        &mut chests,
        &mut furnaces,
        TECH_TICK_SECS,
        &reg,
        1,
    );
    assert!(report.budget_exhausted);
    assert_eq!(tech.machines[&crusher].energy, 0, "resto espera o próximo tick");

    let report = tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert!(!report.budget_exhausted);
    assert_eq!(tech.machines[&crusher].energy, 12, "32 − 20 de perda");
}

#[test]
fn receitas_da_progressao_sem_deadlock() {
    let i = Some(ITEM_IRON_INGOT);
    let c = Some(ITEM_COPPER_INGOT);
    let ip = Some(ITEM_IRON_PLATE);
    let cp = Some(ITEM_COPPER_PLATE);
    let gp = Some(ITEM_GOLD_PLATE);
    let w = Some(ITEM_COPPER_WIRE);
    let r = Some(ITEM_REDSTONE);
    let n: Option<ItemId> = None;

    // Bootstrap: barra → placa manual (com perda) → fio → cabo/gerador.
    assert_eq!(recipe_output(&[i, i], 2, 1), Some((ITEM_IRON_PLATE, 1)));
    assert_eq!(recipe_output(&[c, c], 2, 1), Some((ITEM_COPPER_PLATE, 1)));
    assert_eq!(
        recipe_output(&[Some(ITEM_GOLD_INGOT), Some(ITEM_GOLD_INGOT)], 2, 1),
        Some((ITEM_GOLD_PLATE, 1))
    );
    assert_eq!(recipe_output(&[cp], 1, 1), Some((ITEM_COPPER_WIRE, 2)));
    assert_eq!(recipe_output(&[w, w, w], 3, 1), Some((ITEM_CABLE_LV, 3)));
    assert_eq!(
        recipe_output(&[Some(ITEM_CABLE_LV), ip], 2, 1),
        Some((ITEM_CABLE_MV, 1))
    );
    assert_eq!(
        recipe_output(&[Some(ITEM_CABLE_MV), gp], 2, 1),
        Some((ITEM_CABLE_HV, 1))
    );
    // Circuito básico placeholder de progressão.
    assert_eq!(
        recipe_output(&[r, w, r, w, ip, w, r, w, r], 3, 3),
        Some((ITEM_BASIC_CIRCUIT, 1))
    );
    // Conduítes por tier.
    let g = Some(ITEM_GLASS);
    assert_eq!(
        recipe_output(&[ip, g, ip, g, r, g, ip, g, ip], 3, 3),
        Some((ITEM_CONDUIT_BASIC, 4))
    );
    assert_eq!(
        recipe_output(&[Some(ITEM_CONDUIT_BASIC), Some(ITEM_BASIC_CIRCUIT)], 2, 1),
        Some((ITEM_CONDUIT_ADVANCED, 1))
    );
    assert_eq!(
        recipe_output(&[Some(ITEM_CONDUIT_ADVANCED), gp], 2, 1),
        Some((ITEM_CONDUIT_ELITE, 1))
    );
    // Máquinas base (gerador/bateria/compressor sem circuito).
    let f = Some(ITEM_FURNACE);
    assert_eq!(
        recipe_output(&[ip, w, ip, w, f, w, ip, w, ip], 3, 3),
        Some((ITEM_GENERATOR, 1))
    );
    assert_eq!(
        recipe_output(&[ip, r, ip, w, r, w, ip, r, ip], 3, 3),
        Some((ITEM_BATTERY, 1))
    );
    let cobble = Some(jogo_voxel::item::ITEM_COBBLESTONE);
    assert_eq!(
        recipe_output(
            &[ip, cobble, ip, cobble, Some(ITEM_PISTON), cobble, ip, cobble, ip],
            3,
            3
        ),
        Some((ITEM_COMPRESSOR, 1))
    );
    let circuit = Some(ITEM_BASIC_CIRCUIT);
    let flint = Some(jogo_voxel::item::ITEM_FLINT);
    assert_eq!(
        recipe_output(&[ip, flint, ip, w, circuit, w, cobble, ip, cobble], 3, 3),
        Some((ITEM_CRUSHER, 1))
    );
    assert_eq!(
        recipe_output(&[ip, w, ip, w, f, w, ip, circuit, ip], 3, 3),
        Some((ITEM_ELECTRIC_FURNACE, 1))
    );
    // Variantes de média voltagem.
    assert_eq!(
        recipe_output(&[Some(ITEM_GENERATOR), circuit, gp], 3, 1),
        Some((ITEM_GENERATOR_MV, 1))
    );
    assert_eq!(
        recipe_output(&[Some(ITEM_CRUSHER), circuit, gp], 3, 1),
        Some((ITEM_CRUSHER_MV, 1))
    );
    assert_eq!(
        recipe_output(&[Some(ITEM_COMPRESSOR), circuit, gp], 3, 1),
        Some((ITEM_COMPRESSOR_MV, 1))
    );
    let _ = n;
}

#[test]
fn save_atual_preserva_tech_e_v6_migra_vazia() {
    assert_eq!(SAVE_VERSION, 16);
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let crusher = IVec3::new(2, 42, 0);
    let conduit_pos = IVec3::new(1, 42, 0);
    place_conduit(&mut world, &mut tech, conduit_pos, 1);
    place_machine(
        &mut world,
        &mut tech,
        crusher,
        MachineKind::Crusher,
        VoltageTier::Medium,
    );
    {
        let machine = tech.machines.get_mut(&crusher).unwrap();
        machine.input = Some(stack(&reg, ITEM_RAW_IRON, 3));
        machine.output = Some(stack(&reg, ITEM_IRON_DUST, 4));
        machine.energy = 12345;
        machine.progress_ticks = 7;
        machine.fuse_burned = true;
    }
    {
        let conduit = tech.conduits.get_mut(&conduit_pos).unwrap();
        conduit.faces[0].mode = FaceMode::Insert;
        conduit.faces[1].mode = FaceMode::Extract;
        conduit.faces[1].filter = Some(ITEM_RAW_IRON);
        conduit.faces[2].mode = FaceMode::Off;
        conduit.item_buffer = Some(stack(&reg, ITEM_RAW_COPPER, 2));
        conduit.fluid_buffer = Some((FluidKind::Lava, 1500));
        conduit.item_cooldown = 3;
    }
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    let bytes = game_to_bytes_extras(
        &world,
        None,
        &SaveExtras {
            furnaces: &furnaces,
            chests: &chests,
            button_timers: &buttons,
            enchanting: &enchanting,
            anvils: &anvils,
            tech: Some(&tech),
            village: None, endgame: None,
        structures: None, brewing: None, wither: None, beacons: None,
        },
    );
    let loaded = game_from_bytes(&bytes).expect("save atual carrega");
    assert_eq!(loaded.tech.machines, tech.machines);
    assert_eq!(loaded.tech.conduits, tech.conduits);
    assert!(loaded.others[0].tech.machines.is_empty());

    // Migração: save v6 montado na mão (sem seção tech) carrega com a
    // tech vazia nas duas dimensões.
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"DVXL");
    out.extend_from_slice(&6u32.to_le_bytes());
    out.extend_from_slice(&777u64.to_le_bytes());
    out.push(0); // dimensão principal
    out.extend_from_slice(&0u32.to_le_bytes()); // chunks
    out.push(0); // sem jogador
    for _ in 0..5 {
        out.extend_from_slice(&0u32.to_le_bytes()); // extras v6
    }
    out.push(1); // outra dimensão
    out.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..5 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    let loaded = game_from_bytes(&out).expect("v6 migra");
    assert_eq!(loaded.base_seed, 777);
    assert!(loaded.tech.machines.is_empty());
    assert!(loaded.tech.conduits.is_empty());
    let other = loaded.others.into_iter().next().expect("outra dimensão v6");
    assert!(other.tech.machines.is_empty());
    assert!(other.tech.conduits.is_empty());
}

#[test]
fn tela_da_maquina_geometria_e_aviso_de_fusivel() {
    use jogo_voxel::hud::{
        build_machine_ui, furnace_hit_test, furnace_layout, FurnaceHit, SlotView,
    };
    let layout = furnace_layout(16.0 / 9.0);
    let inventory = [SlotView::default(); 36];
    let empty = SlotView::default();
    let normal = build_machine_ui(
        16.0 / 9.0,
        &layout,
        &inventory,
        empty,
        empty,
        empty,
        0.5,
        0.25,
        "TRITURADOR ELETRICO BAIXA VOLTAGEM 32V",
        false,
        None,
        (0.0, 0.0),
    );
    assert!(!normal.is_empty());
    let burned = build_machine_ui(
        16.0 / 9.0,
        &layout,
        &inventory,
        empty,
        empty,
        empty,
        0.0,
        0.0,
        "TRITURADOR ELETRICO BAIXA VOLTAGEM 32V",
        true,
        None,
        (0.0, 0.0),
    );
    assert!(
        burned.len() > normal.len(),
        "fusível queimado mostra o aviso de troca"
    );
    // Hit-test reaproveita o layout da fornalha.
    let center = |r: (f32, f32, f32, f32)| ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    assert_eq!(
        furnace_hit_test(&layout, center(layout.input)),
        Some(FurnaceHit::Input)
    );
    assert_eq!(
        furnace_hit_test(&layout, center(layout.output)),
        Some(FurnaceHit::Output)
    );
}

#[test]
fn bracos_visuais_de_cabo_e_conduite() {
    use jogo_voxel::block::{
        conductor_boxes, conductor_connects, shape_boxes, FURNACE, GENERATOR, STONE,
    };
    // Sem vizinho conectado: só o núcleo, igual à forma de colisão.
    let sozinho = conductor_boxes(cable_block(0), [AIR; 6]);
    assert_eq!(sozinho.len(), 1);
    assert_eq!(sozinho, shape_boxes(cable_block(0)));
    // Cabo liga em cabo/conduíte/máquina; não liga em pedra/baú.
    assert!(conductor_connects(cable_block(0), cable_block(2)));
    assert!(conductor_connects(cable_block(0), conduit_block(1)));
    assert!(conductor_connects(cable_block(0), GENERATOR));
    assert!(!conductor_connects(cable_block(0), STONE));
    assert!(!conductor_connects(cable_block(0), CHEST));
    // Conduíte também liga em baú/fornalha (canais de item/fluido).
    assert!(conductor_connects(conduit_block(0), CHEST));
    assert!(conductor_connects(conduit_block(0), FURNACE));
    assert!(!conductor_connects(conduit_block(0), STONE));
    // Braço vai do núcleo até a borda na direção do vizinho (+X e -Y).
    let boxes = conductor_boxes(
        conduit_block(0),
        [CHEST, AIR, AIR, GENERATOR, AIR, AIR],
    );
    assert_eq!(boxes.len(), 3, "núcleo + 2 braços: {boxes:?}");
    assert!(boxes.iter().any(|(min, max)| *min == [0.25, 0.25, 0.25] && *max == [1.0, 0.75, 0.75]));
    assert!(boxes.iter().any(|(min, max)| *min == [0.25, 0.0, 0.25] && *max == [0.75, 0.75, 0.75]));
    // A mesh de dois cabos encostados tem mais quads que a de um cabo
    // sozinho (os braços aparecem), sem mudar a colisão.
    let registry = jogo_voxel::block::BlockRegistry::new();
    let mesh_quads = |with_neighbor: bool| {
        let mut world = test_world();
        world.set_block(IVec3::new(8, 44, 8), cable_block(0));
        if with_neighbor {
            world.set_block(IVec3::new(9, 44, 8), cable_block(0));
        }
        let chunk = world.chunk(ChunkPos::new(0, 0)).unwrap();
        jogo_voxel::meshing::mesh_chunk(chunk, &registry, |p| world.get_block(p), |_| (15, 0))
            .quad_count()
    };
    assert!(mesh_quads(true) > mesh_quads(false));
}

#[test]
fn colmeia_payload_conduite_nao_funde_buffer_simples(){
    use jogo_voxel::{bee::HivePose,hive_bundle::{self,HiveBundles},item::ITEM_BEE_NEST};
    let reg=ItemRegistry::new();let mut world=test_world();let mut tech=TechState::new();
    let hive=IVec3::new(8,42,2);world.set_block(hive,HivePose{nest:true,facing:1,full:false}.id());
    world.bees.add_inside_qa(hive);let mut store=HiveBundles::default();
    let payload=hive_bundle::extract(&mut world,hive,&mut store,&reg).unwrap();
    let source_pos=IVec3::new(0,42,0);let conduit_pos=IVec3::new(1,42,0);
    world.set_block(source_pos,CHEST);place_conduit(&mut world,&mut tech,conduit_pos,0);
    configure_x_faces(&mut tech,conduit_pos,FaceMode::Extract,FaceMode::Off);
    let plain=stack(&reg,ITEM_BEE_NEST,1);tech.conduits.get_mut(&conduit_pos).unwrap().item_buffer=Some(plain);
    let mut source=ChestState::new();source.slots[0]=Some(payload);
    let mut chests=HashMap::from([(source_pos,source)]);let mut furnaces=HashMap::new();
    for _ in 0..30{tech.tick(&mut world,&mut chests,&mut furnaces,TECH_TICK_SECS,&reg);}
    assert_eq!(chests[&source_pos].slots[0],Some(payload));
    assert_eq!(tech.conduits[&conduit_pos].item_buffer,Some(plain));
    tech.conduits.get_mut(&conduit_pos).unwrap().item_buffer=None;
    for _ in 0..30{tech.tick(&mut world,&mut chests,&mut furnaces,TECH_TICK_SECS,&reg);}
    assert_eq!(chests[&source_pos].slots[0],None);
    assert_eq!(tech.conduits[&conduit_pos].item_buffer,Some(payload));
    println!("HIVE_BUNDLE_CONDUIT_OK plain_preserved=1 pulled=1 unique=1");
}
