//! Fundação cinética própria: rede por eixo/engrenagem/caixa, stress
//! com sobrecarga segura, fontes (roda d'água/manivela/motor elétrico),
//! máquinas base, correia reta + funil sem perda/duplicação e save v10.

use std::collections::HashMap;

use jogo_voxel::block::{
    belt_block, fluid_block, gear_block, gearbox_block, large_gear_block, shaft_block,
    waterwheel_block, BlockId, BlockRegistry, FluidKind, AIR, CHEST, CONDUIT,
    ELECTRIC_MOTOR, HAND_CRANK, HOPPER, MILLSTONE, PRESS, SAW, STORAGE_CONTROLLER,
    STORAGE_TERMINAL, WATER,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::crafting::{find_recipe, recipes};
use jogo_voxel::furnace::FurnaceState;
use jogo_voxel::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_BELT, ITEM_GEAR, ITEM_GRAVEL, ITEM_IRON_DUST,
    ITEM_IRON_INGOT, ITEM_IRON_PLATE, ITEM_LOG, ITEM_MILLSTONE, ITEM_PLANKS, ITEM_RAW_IRON,
    ITEM_SAND, ITEM_SHAFT, ITEM_STICK, ITEM_WATERWHEEL,
};
use jogo_voxel::kinetic::{
    connection_ratio, kinetic_recipe, visual_boxes, waterwheel_flow, BeltItem, KineticKind,
    MOTOR_ENERGY_PER_TICK,
};
use jogo_voxel::math::IVec3;
use jogo_voxel::save::{game_from_bytes, game_to_bytes_extras, SaveExtras, SAVE_VERSION};
use jogo_voxel::storage::ChestState;
use jogo_voxel::tech::{MachineKind, TechState, VoltageTier, TECH_TICK_SECS};
use jogo_voxel::world::World;

fn stack(reg: &ItemRegistry, item: ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

fn test_world() -> World {
    let mut world = World::new(7);
    world.generate_area(ChunkPos::new(0, 0), 1);
    for x in -8..24 {
        for y in 40..54 {
            for z in -8..9 {
                world.set_block_quiet(IVec3::new(x, y, z), AIR);
            }
        }
    }
    world.relight_area(ChunkPos::new(0, 0));
    world
}

fn place(world: &mut World, tech: &mut TechState, pos: IVec3, block: BlockId) {
    world.set_block(pos, block);
    tech.ensure_kinetic(pos);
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

fn speed(tech: &TechState, pos: IVec3) -> f32 {
    tech.kinetic.nodes.get(&pos).map(|n| n.speed_rpm).unwrap_or(0.0)
}

#[test]
fn regras_de_ligacao_e_razao_de_engrenagem() {
    let east = IVec3::new(1, 0, 0);
    let up = IVec3::new(0, 1, 0);
    // Eixo liga ao longo do eixo, não de lado.
    assert_eq!(connection_ratio(shaft_block(0), shaft_block(0), east), Some(1.0));
    assert_eq!(connection_ratio(shaft_block(0), shaft_block(0), up), None);
    assert_eq!(connection_ratio(shaft_block(0), shaft_block(2), east), None);
    // Engrenagem pequena -> grande no plano: inverte e cai pela metade.
    assert_eq!(
        connection_ratio(gear_block(0), large_gear_block(0), up),
        Some(-0.5)
    );
    // Grande -> pequena: inverte e dobra.
    assert_eq!(
        connection_ratio(large_gear_block(0), gear_block(0), up),
        Some(-2.0)
    );
    // Caixa vira a esquina invertendo; correia/funil não transmitem.
    assert_eq!(connection_ratio(gearbox_block(0), shaft_block(2), IVec3::new(0, 0, 1)), Some(-1.0));
    assert_eq!(connection_ratio(belt_block(2), shaft_block(0), east), None);
    assert_eq!(connection_ratio(HOPPER, shaft_block(0), east), None);
    // Registro de blocos na ordem dos IDs (conduíte 147, digital 150,
    // cinética 155..180, vila 180..185): nome e drop batem com a constante.
    let registry = BlockRegistry::new();
    assert_eq!((MILLSTONE.0, HOPPER.0), (171, 179));
    assert!(usize::from(HOPPER.0) < registry.len());
    assert_eq!(registry.get(CONDUIT).name, "conduite basico");
    assert_eq!(registry.get(STORAGE_CONTROLLER).name, "controlador de armazenamento");
    assert_eq!(registry.get(STORAGE_TERMINAL).name, "terminal de armazenamento");
    assert_eq!(registry.get(MILLSTONE).name, "moedor cinetico");
    assert_eq!(registry.get(HOPPER).name, "funil");
}

#[test]
fn manivela_eixo_moedor_primeira_linha() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let crank = IVec3::new(0, 42, 0);
    let mill = IVec3::new(2, 42, 0);
    place(&mut world, &mut tech, crank, HAND_CRANK);
    place(&mut world, &mut tech, IVec3::new(1, 42, 0), shaft_block(0));
    place(&mut world, &mut tech, mill, MILLSTONE);
    tech.kinetic.nodes.get_mut(&mill).unwrap().input =
        Some(stack(&reg, ITEM_RAW_IRON, 1));

    // Sem girar a manivela, nada anda.
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 10);
    assert_eq!(speed(&tech, mill), 0.0);

    assert!(tech.kinetic.crank(&world, crank));
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 1);
    assert_eq!(speed(&tech, mill), 32.0);
    let node = &tech.kinetic.nodes[&mill];
    assert_eq!((node.stress_capacity, node.stress_used), (96, 64));
    assert!(!node.overstressed);

    // Receita de 200 ticks a 32 RPM; manivela dura 100, gira de novo.
    for _ in 0..3 {
        tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 90);
        tech.kinetic.crank(&world, crank);
    }
    let node = &tech.kinetic.nodes[&mill];
    assert!(node.input.is_none(), "entrada consumida");
    assert_eq!(node.output, Some(stack(&reg, ITEM_IRON_DUST, 1)));
}

#[test]
fn roda_dagua_engrenagem_reduz_e_inverte() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let wheel = IVec3::new(0, 42, 0);
    place(&mut world, &mut tech, wheel, waterwheel_block(0));
    place(&mut world, &mut tech, IVec3::new(1, 42, 0), shaft_block(0));
    place(&mut world, &mut tech, IVec3::new(2, 42, 0), gear_block(0));
    // Engrenagem grande acima, engrenando no plano: -0,5x.
    place(&mut world, &mut tech, IVec3::new(2, 43, 0), large_gear_block(0));
    let mill = IVec3::new(3, 43, 0);
    place(&mut world, &mut tech, mill, MILLSTONE);

    // Seco: roda não gera. Fonte parada: fraco. Correndo: cheio.
    assert_eq!(waterwheel_flow(&world, wheel), 0);
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 1);
    assert_eq!(speed(&tech, mill), 0.0);
    world.set_block(IVec3::new(0, 43, 0), WATER);
    assert_eq!(waterwheel_flow(&world, wheel), 1);
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 1);
    assert_eq!(speed(&tech, mill), -4.0, "8 RPM da fonte, metade e invertido");
    world.set_block(
        IVec3::new(0, 43, 0),
        fluid_block(FluidKind::Water, 3, false),
    );
    assert_eq!(waterwheel_flow(&world, wheel), 2);
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 1);
    assert_eq!(speed(&tech, mill), -8.0, "16 RPM correndo, metade e invertido");
    let node = &tech.kinetic.nodes[&mill];
    assert_eq!((node.stress_capacity, node.stress_used), (128, 64));
}

#[test]
fn sobrecarga_para_sem_quebrar_e_volta() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let crank = IVec3::new(0, 42, 0);
    let press = IVec3::new(2, 42, 0);
    let mill = IVec3::new(3, 42, 0);
    place(&mut world, &mut tech, crank, HAND_CRANK);
    place(&mut world, &mut tech, IVec3::new(1, 42, 0), shaft_block(0));
    place(&mut world, &mut tech, press, PRESS);
    place(&mut world, &mut tech, mill, MILLSTONE);
    tech.kinetic.nodes.get_mut(&press).unwrap().input =
        Some(stack(&reg, ITEM_IRON_INGOT, 1));
    tech.kinetic.crank(&world, crank);
    // Manivela 96 de stress; prensa 96 + moedor 64 = 160: sobrecarrega.
    let report = tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert_eq!(report.kinetic.overstressed_networks, 1);
    assert_eq!(speed(&tech, press), 0.0);
    assert!(tech.kinetic.nodes[&press].overstressed);
    // Nada quebrou: blocos e entrada intactos.
    assert_eq!(world.get_block(press), PRESS);
    assert_eq!(
        tech.kinetic.nodes[&press].input,
        Some(stack(&reg, ITEM_IRON_INGOT, 1))
    );
    // Tira o moedor: a rede volta sozinha.
    world.set_block(mill, AIR);
    tech.kinetic.remove_block(mill);
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 1);
    assert_eq!(speed(&tech, press), 32.0);
    assert!(!tech.kinetic.nodes[&press].overstressed);
}

#[test]
fn fontes_incompativeis_travam_sem_dano() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    // Manivela -> engrenagem; engrenagem de cima inverte; segunda
    // manivela impõe +32 onde a rede pede -32: trava.
    let crank_a = IVec3::new(0, 42, 0);
    let crank_b = IVec3::new(2, 43, 0);
    place(&mut world, &mut tech, crank_a, HAND_CRANK);
    place(&mut world, &mut tech, IVec3::new(1, 42, 0), gear_block(0));
    place(&mut world, &mut tech, IVec3::new(1, 43, 0), gear_block(0));
    place(&mut world, &mut tech, crank_b, HAND_CRANK);
    tech.kinetic.crank(&world, crank_a);
    tech.kinetic.crank(&world, crank_b);
    let report = tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert_eq!(report.kinetic.jammed_networks, 1);
    assert_eq!(speed(&tech, IVec3::new(1, 42, 0)), 0.0);
    assert!(tech.kinetic.nodes[&IVec3::new(1, 42, 0)].jammed);
}

#[test]
fn motor_eletrico_drena_bateria_e_acelera() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let battery = IVec3::new(0, 42, 0);
    let motor = IVec3::new(1, 42, 0);
    let mill = IVec3::new(3, 42, 0);
    world.set_block(battery, MachineKind::Battery.block());
    tech.ensure_machine(battery, MachineKind::Battery, VoltageTier::Low);
    tech.machines.get_mut(&battery).unwrap().energy = MOTOR_ENERGY_PER_TICK * 200;
    place(&mut world, &mut tech, motor, ELECTRIC_MOTOR);
    place(&mut world, &mut tech, IVec3::new(2, 42, 0), shaft_block(0));
    place(&mut world, &mut tech, mill, MILLSTONE);
    tech.kinetic.nodes.get_mut(&mill).unwrap().input =
        Some(stack(&reg, ITEM_RAW_IRON, 1));

    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 1);
    assert_eq!(speed(&tech, mill), 64.0, "motor impõe 64 RPM");
    let before = tech.machines[&battery].energy;
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 10);
    assert_eq!(
        before - tech.machines[&battery].energy,
        MOTOR_ENERGY_PER_TICK * 10,
        "drena 1 A de baixa voltagem por tick rodando"
    );
    // A 64 RPM a receita de 200 ticks anda em ~100 ticks.
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 120);
    assert_eq!(
        tech.kinetic.nodes[&mill].output,
        Some(stack(&reg, ITEM_IRON_DUST, 1))
    );
    // Bateria vazia: motor desliga, rede para.
    tech.machines.get_mut(&battery).unwrap().energy = 0;
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 1);
    assert_eq!(speed(&tech, mill), 0.0);
}

#[test]
fn receitas_cineticas_e_serraria() {
    assert_eq!(
        kinetic_recipe(KineticKind::Press, ITEM_IRON_INGOT).unwrap().output,
        ITEM_IRON_PLATE
    );
    assert_eq!(
        kinetic_recipe(KineticKind::Mixer, ITEM_GRAVEL).unwrap().output,
        ITEM_SAND
    );
    assert_eq!(
        kinetic_recipe(KineticKind::Saw, ITEM_LOG).unwrap().output,
        ITEM_PLANKS
    );
    assert!(kinetic_recipe(KineticKind::Millstone, ITEM_IRON_INGOT).is_none());

    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let crank = IVec3::new(0, 42, 0);
    let saw = IVec3::new(2, 42, 0);
    place(&mut world, &mut tech, crank, HAND_CRANK);
    place(&mut world, &mut tech, IVec3::new(1, 42, 0), shaft_block(0));
    place(&mut world, &mut tech, saw, SAW);
    tech.kinetic.nodes.get_mut(&saw).unwrap().input = Some(stack(&reg, ITEM_LOG, 1));
    tech.kinetic.crank(&world, crank);
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 90);
    assert_eq!(
        tech.kinetic.nodes[&saw].output,
        Some(stack(&reg, ITEM_PLANKS, 6)),
        "serraria rende 6 tábuas por tronco"
    );
}

#[test]
fn correia_funil_bau_conserva_itens() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    // Manivela/eixo ao sul da primeira correia; correias para leste;
    // funil sobre a primeira, baú sobre o funil, baú no fim da linha.
    let crank = IVec3::new(0, 42, 1);
    place(&mut world, &mut tech, crank, HAND_CRANK);
    place(&mut world, &mut tech, IVec3::new(1, 42, 1), shaft_block(0));
    for x in 1..=3 {
        place(&mut world, &mut tech, IVec3::new(x, 42, 0), belt_block(2));
    }
    let hopper = IVec3::new(1, 43, 0);
    place(&mut world, &mut tech, hopper, HOPPER);
    let source_chest = IVec3::new(1, 44, 0);
    let end_chest = IVec3::new(4, 42, 0);
    world.set_block(source_chest, CHEST);
    world.set_block(end_chest, CHEST);
    let mut chest = ChestState::new();
    chest.slots[0] = Some(stack(&reg, ITEM_IRON_INGOT, 5));
    chests.insert(source_chest, chest);
    chests.insert(end_chest, ChestState::new());

    let total = |tech: &TechState, chests: &HashMap<IVec3, ChestState>| -> u32 {
        let in_chests: u32 = chests
            .values()
            .flat_map(|c| c.slots.iter().flatten())
            .map(|s| s.count as u32)
            .sum();
        let in_kinetic: u32 = tech
            .kinetic
            .nodes
            .values()
            .map(|n| {
                n.hopper_buffer.map(|s| s.count as u32).unwrap_or(0)
                    + n.belt_items.iter().map(|i| i.stack.count as u32).sum::<u32>()
            })
            .sum();
        in_chests + in_kinetic
    };
    assert_eq!(total(&tech, &chests), 5);
    tech.kinetic.crank(&world, crank);
    for round in 0..12 {
        tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 50);
        tech.kinetic.crank(&world, crank);
        assert_eq!(total(&tech, &chests), 5, "conservação na rodada {round}");
    }
    let arrived: u32 = chests[&end_chest]
        .slots
        .iter()
        .flatten()
        .map(|s| s.count as u32)
        .sum();
    assert_eq!(arrived, 5, "os 5 itens chegaram ao baú do fim");
}

#[test]
fn correia_bloqueada_segura_item_sem_perder() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let crank = IVec3::new(0, 42, 1);
    let belt = IVec3::new(1, 42, 0);
    place(&mut world, &mut tech, crank, HAND_CRANK);
    place(&mut world, &mut tech, IVec3::new(1, 42, 1), shaft_block(0));
    place(&mut world, &mut tech, belt, belt_block(2));
    world.set_block(IVec3::new(2, 42, 0), jogo_voxel::block::STONE);
    assert!(tech.kinetic.belt_insert(belt, stack(&reg, ITEM_IRON_INGOT, 3)));
    tech.kinetic.crank(&world, crank);
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 90);
    let items = &tech.kinetic.nodes[&belt].belt_items;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].stack.count, 3, "nada some no fim bloqueado");
    assert!(items[0].progress > 0.9, "item andou até o fim: {}", items[0].progress);
}

#[test]
fn caixa_de_transmissao_vira_esquina() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let crank = IVec3::new(0, 42, 0);
    let mill = IVec3::new(2, 42, 2);
    place(&mut world, &mut tech, crank, HAND_CRANK);
    place(&mut world, &mut tech, IVec3::new(1, 42, 0), shaft_block(0));
    place(&mut world, &mut tech, IVec3::new(2, 42, 0), gearbox_block(0));
    place(&mut world, &mut tech, IVec3::new(2, 42, 1), shaft_block(2));
    place(&mut world, &mut tech, mill, MILLSTONE);
    tech.kinetic.crank(&world, crank);
    tick_n(&mut tech, &mut world, &mut chests, &mut furnaces, &reg, 1);
    assert_eq!(speed(&tech, mill), -32.0, "esquina inverte o sentido");
}

#[test]
fn receitas_de_crafting_cineticas() {
    let all = recipes();
    let out = |grid: &[Option<ItemId>]| {
        find_recipe(&all, grid, 3, 3).map(|r| (r.output, r.output_count))
    };
    let p = Some(ITEM_PLANKS);
    let n: Option<ItemId> = None;
    assert_eq!(out(&[Some(ITEM_STICK), n, n, p, n, n, Some(ITEM_STICK), n, n]), Some((ITEM_SHAFT, 2)));
    assert_eq!(
        out(&[n, p, n, p, Some(ITEM_STICK), p, n, p, n]),
        Some((ITEM_GEAR, 1))
    );
    assert_eq!(
        out(&[
            p, p, p,
            p, Some(ITEM_SHAFT), p,
            p, p, p,
        ]),
        Some((ITEM_WATERWHEEL, 1))
    );
    // Correia: lã + eixos.
    let w = Some(jogo_voxel::item::ITEM_WOOL);
    assert_eq!(
        out(&[w, w, w, Some(ITEM_SHAFT), n, Some(ITEM_SHAFT), n, n, n]),
        Some((ITEM_BELT, 3))
    );
    let _ = ITEM_MILLSTONE;
}

#[test]
fn visual_dinamico_gira_com_velocidade() {
    let mut node = jogo_voxel::kinetic::KineticNodeState::default();
    node.angle = 0.0;
    let a = visual_boxes(gear_block(1), &node, 0.0);
    node.angle = 1.0;
    let b = visual_boxes(gear_block(1), &node, 0.0);
    assert!(!a.is_empty());
    assert_ne!(a[1].center, b[1].center, "dente da engrenagem gira com o ângulo");
    let belt = visual_boxes(belt_block(2), &node, 0.0);
    assert_eq!(belt.len(), 1, "faixa rolando da correia");
}

#[test]
fn save_v10_preserva_cinetica_e_v9_migra_vazia() {
    assert_eq!(SAVE_VERSION, 16);
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mill = IVec3::new(2, 42, 0);
    let belt = IVec3::new(3, 42, 0);
    place(&mut world, &mut tech, IVec3::new(0, 42, 0), HAND_CRANK);
    place(&mut world, &mut tech, mill, MILLSTONE);
    place(&mut world, &mut tech, belt, belt_block(2));
    {
        let node = tech.kinetic.nodes.get_mut(&mill).unwrap();
        node.input = Some(stack(&reg, ITEM_RAW_IRON, 2));
        node.output = Some(stack(&reg, ITEM_IRON_DUST, 1));
        node.progress_ticks = 42.5;
        node.progress_item = Some(ITEM_RAW_IRON);
        node.angle = 1.25;
    }
    tech.kinetic.nodes.get_mut(&belt).unwrap().belt_items.push(BeltItem {
        stack: stack(&reg, ITEM_IRON_INGOT, 3),
        progress: 0.5,
    });
    tech.kinetic.nodes.get_mut(&IVec3::new(0, 42, 0)).unwrap().crank_ticks = 77;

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
    let loaded = game_from_bytes(&bytes).expect("save v10 carrega");
    assert_eq!(loaded.tech.kinetic.nodes.len(), 3);
    let node = &loaded.tech.kinetic.nodes[&mill];
    assert_eq!(node.input, Some(stack(&reg, ITEM_RAW_IRON, 2)));
    assert_eq!(node.output, Some(stack(&reg, ITEM_IRON_DUST, 1)));
    assert_eq!(node.progress_ticks, 42.5);
    assert_eq!(node.angle, 1.25);
    assert_eq!(
        loaded.tech.kinetic.nodes[&belt].belt_items[0].stack.count, 3
    );
    assert_eq!(
        loaded.tech.kinetic.nodes[&IVec3::new(0, 42, 0)].crank_ticks, 77
    );

    // Migração: save v9 montado na mão (extras v9, sem seção cinética)
    // carrega com a cinética vazia nas duas dimensões.
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }
    // Extras v9 vazios: fornalhas, baús, botões, mesas, bigornas,
    // máquinas, conduítes, drives, interfaces, CPUs, terminais = 11 contagens.
    let mut out = Vec::new();
    out.extend_from_slice(b"DVXL");
    out.extend_from_slice(&9u32.to_le_bytes());
    out.extend_from_slice(&777u64.to_le_bytes());
    out.push(0);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(0);
    for _ in 0..11 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out.push(1);
    out.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..11 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    let loaded = game_from_bytes(&out).expect("v9 migra");
    assert!(loaded.tech.kinetic.nodes.is_empty());
    assert!(loaded.others[0].tech.kinetic.nodes.is_empty());
}

#[test]
fn orcamento_de_nos_pausa_excesso_sem_varrer_o_mundo() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    let crank = IVec3::new(0, 42, 0);
    place(&mut world, &mut tech, crank, HAND_CRANK);
    place(&mut world, &mut tech, IVec3::new(1, 42, 0), shaft_block(0));
    place(&mut world, &mut tech, IVec3::new(2, 42, 0), MILLSTONE);
    tech.kinetic.crank(&world, crank);
    // Orçamento de 1 nó: a rede de 3 não fecha neste tick, o excesso
    // pausa e o relatório avisa — sem varrer chunk nenhum.
    let report = tech.kinetic.tick(
        &world,
        &mut chests,
        &mut furnaces,
        &mut tech.machines,
        &reg,
        1,
    );
    assert!(report.budget_exhausted);
    assert!(report.nodes_visited <= 1);
    // Com orçamento normal a mesma rede roda inteira.
    let report = tech.kinetic.tick(
        &world,
        &mut chests,
        &mut furnaces,
        &mut tech.machines,
        &reg,
        2048,
    );
    assert!(!report.budget_exhausted);
    assert_eq!(speed(&tech, IVec3::new(2, 42, 0)), 32.0);
}

#[test]
fn colmeia_payload_funil_nao_funde_colonia_com_item_simples(){
    use jogo_voxel::{bee::HivePose,hive_bundle::{self,HiveBundles},block::{CHEST,HOPPER,STONE},item::{ItemRegistry,ItemStack,ITEM_BEE_NEST},math::IVec3,
        tech::{TechState,TECH_TICK_SECS},world::World,storage::ChestState};
    use std::collections::HashMap;
    let items=ItemRegistry::new();let mut w=World::new(600);
    let p=IVec3::new(8,160,8);w.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
    w.bees.add_inside_qa(p);let mut store=HiveBundles::default();let payload=hive_bundle::extract(&mut w,p,&mut store,&items).unwrap();
    let hopper=IVec3::new(8,160,10);let source=hopper+IVec3::new(0,1,0);
    w.set_block_quiet(hopper,HOPPER);w.set_block_quiet(source,CHEST);
    w.set_block_quiet(hopper+IVec3::new(0,-1,0),STONE);
    let mut tech=TechState::new();let plain=ItemStack::new(&items,ITEM_BEE_NEST,1);
    tech.kinetic.ensure_node(hopper).hopper_buffer=Some(plain);
    let mut chest=ChestState::new();chest.slots[0]=Some(payload);
    let mut chests=HashMap::from([(source,chest)]);let mut furnaces=HashMap::new();
    for _ in 0..16{tech.tick(&mut w,&mut chests,&mut furnaces,TECH_TICK_SECS,&items);}
    assert_eq!(chests[&source].slots[0],Some(payload));
    assert_eq!(tech.kinetic.nodes[&hopper].hopper_buffer,Some(plain));
    tech.kinetic.nodes.get_mut(&hopper).unwrap().hopper_buffer=None;
    for _ in 0..16{tech.tick(&mut w,&mut chests,&mut furnaces,TECH_TICK_SECS,&items);}
    assert_eq!(chests[&source].slots[0],None);
    assert_eq!(tech.kinetic.nodes[&hopper].hopper_buffer,Some(payload));
    println!("HIVE_BUNDLE_HOPPER_OK plain_preserved=1 pulled=1 unique=1");
}
