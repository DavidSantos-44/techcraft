//! Armazenamento digital unificado: rede pelo conduíte, células com
//! capacidade por tipos/quantidade, terminal com busca e rolagem,
//! interface importar/exportar, autocrafting recursivo contido, falta
//! de energia, limite de dispositivos, conflito de controladores,
//! correção da colisão de IDs e save v9 com migração.
//! Toda operação confere conservação: nada some, nada duplica.

use std::collections::HashMap;

use jogo_voxel::block::{
    conduit_block, BlockRegistry, AIR, BOOKSHELF, CHEST, CRAFTING_CPU, IRON_BLOCK,
    OBSIDIAN, STORAGE_CONTROLLER, STORAGE_DRIVE, STORAGE_INTERFACE, STORAGE_TERMINAL,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::crafting::{recipes, CraftingGrid};
use jogo_voxel::digital::{
    cell_def, plan_craft, CraftPlanError, CraftRequestError, InterfaceMode, Pattern,
    StorageCell, MAX_CRAFT_DEPTH, MAX_DEVICES,
};
use jogo_voxel::furnace::FurnaceState;
use jogo_voxel::hud::{
    cpu_hit_test, cpu_layout, terminal_hit_test, terminal_layout, CpuHit, TerminalHit,
    TerminalScroll, TERMINAL_ROWS,
};
use jogo_voxel::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_ANVIL, ITEM_BOOKSHELF, ITEM_CHEST, ITEM_COAL,
    ITEM_COPPER_INGOT, ITEM_CRAFTING_CPU, ITEM_CRAFTING_TABLE, ITEM_DIRT,
    ITEM_ENCHANTING_TABLE, ITEM_GOLD_INGOT, ITEM_IRON_BLOCK, ITEM_IRON_INGOT,
    ITEM_IRON_PICKAXE, ITEM_IRON_PLATE, ITEM_LOG, ITEM_OBSIDIAN, ITEM_PLANKS,
    ITEM_RAW_IRON, ITEM_SAPLING, ITEM_SEEDS, ITEM_STICK, ITEM_STORAGE_CELL_16K,
    ITEM_STORAGE_CELL_1K, ITEM_STORAGE_CELL_4K, ITEM_STORAGE_CONTROLLER,
    ITEM_STORAGE_CONTROLLER_MV, ITEM_STORAGE_DRIVE, ITEM_STORAGE_INTERFACE,
    ITEM_STORAGE_TERMINAL, ITEM_SUGAR_CANE, ITEM_WHEAT,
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
        for y in 40..52 {
            for z in -8..40 {
                world.set_block_quiet(IVec3::new(x, y, z), AIR);
            }
        }
    }
    // Limpeza em lote sem religar por célula (y40 agora é subsolo
    // sólido; religar 18 mil células uma a uma levava minutos).
    world.relight_area(ChunkPos::new(0, 0));
    world
}

struct Net {
    world: World,
    tech: TechState,
    chests: HashMap<IVec3, ChestState>,
    furnaces: HashMap<IVec3, FurnaceState>,
    gen: IVec3,
    controller: IVec3,
    drive: IVec3,
    terminal: IVec3,
    interface: IVec3,
    chest: IVec3,
    cpu: IVec3,
}

/// Gerador -> conduíte -> controlador -> conduíte -> drive -> terminal
/// -> interface -> baú, CPU em cima do terminal. Drive com célula 1k.
fn build_net(reg: &ItemRegistry) -> Net {
    let mut world = test_world();
    let mut tech = TechState::new();
    let gen = IVec3::new(0, 42, 0);
    let controller = IVec3::new(2, 42, 0);
    let drive = IVec3::new(4, 42, 0);
    let terminal = IVec3::new(5, 42, 0);
    let interface = IVec3::new(6, 42, 0);
    let chest = IVec3::new(7, 42, 0);
    let cpu = IVec3::new(5, 43, 0);
    world.set_block(gen, MachineKind::Generator.block());
    tech.ensure_machine(gen, MachineKind::Generator, VoltageTier::Low);
    tech.machines.get_mut(&gen).unwrap().fuel = Some(stack(reg, ITEM_COAL, 8));
    for x in [1, 3] {
        let pos = IVec3::new(x, 42, 0);
        world.set_block(pos, conduit_block(0));
        tech.ensure_conduit(pos);
    }
    world.set_block(controller, STORAGE_CONTROLLER);
    tech.ensure_machine(controller, MachineKind::StorageController, VoltageTier::Low);
    world.set_block(drive, STORAGE_DRIVE);
    tech.ensure_digital_device(drive, STORAGE_DRIVE);
    assert!(tech
        .digital
        .drives
        .get_mut(&drive)
        .unwrap()
        .insert_cell_item(ITEM_STORAGE_CELL_1K));
    world.set_block(terminal, STORAGE_TERMINAL);
    tech.ensure_digital_device(terminal, STORAGE_TERMINAL);
    world.set_block(interface, STORAGE_INTERFACE);
    tech.ensure_digital_device(interface, STORAGE_INTERFACE);
    world.set_block(chest, CHEST);
    world.set_block(cpu, CRAFTING_CPU);
    tech.ensure_digital_device(cpu, CRAFTING_CPU);
    let mut chests = HashMap::new();
    chests.insert(chest, ChestState::new());
    Net {
        world,
        tech,
        chests,
        furnaces: HashMap::new(),
        gen,
        controller,
        drive,
        terminal,
        interface,
        chest,
        cpu,
    }
}

impl Net {
    fn tick(&mut self, reg: &ItemRegistry, n: usize) {
        for _ in 0..n {
            self.tech
                .tick(&mut self.world, &mut self.chests, &mut self.furnaces, TECH_TICK_SECS, reg);
        }
    }
    fn count(&self, item: ItemId) -> u32 {
        self.tech
            .digital
            .count_in_network(&self.world, &self.tech.machines, self.terminal, item)
    }
    fn deposit(&mut self, reg: &ItemRegistry, item: ItemId, count: u8) -> Option<ItemStack> {
        self.tech.digital.deposit(
            &self.world,
            &self.tech.machines,
            self.terminal,
            stack(reg, item, count),
        )
    }
    fn chest_count(&self, item: ItemId) -> u32 {
        self.chests
            .get(&self.chest)
            .map(|c| {
                c.slots
                    .iter()
                    .flatten()
                    .filter(|s| s.item == item)
                    .map(|s| s.count as u32)
                    .sum()
            })
            .unwrap_or(0)
    }
}

#[test]
fn celula_capacidade_tipos_e_quantidade() {
    assert_eq!(cell_def(0), (1024, 16));
    assert_eq!(cell_def(1), (4096, 32));
    assert_eq!(cell_def(2), (16384, 63));
    let mut cell = StorageCell::new(0);
    // Quantidade: 2000 não cabem, sobra exata.
    assert_eq!(cell.insert(ITEM_DIRT, 2000), 2000 - 1024);
    assert_eq!(cell.used(), 1024);
    assert_eq!(cell.extract(ITEM_DIRT, 24), 24);
    assert_eq!(cell.count(ITEM_DIRT), 1000);
    // Tipos: 16 tipos entram, o 17º recusa sem perder o que já tinha.
    let mut cell = StorageCell::new(0);
    for id in 1..=16u16 {
        assert_eq!(cell.insert(ItemId(id), 1), 0);
    }
    assert_eq!(cell.types_used(), 16);
    assert_eq!(cell.insert(ItemId(99), 5), 5);
    // Item que já está dentro continua entrando (não gasta tipo novo).
    assert_eq!(cell.insert(ItemId(1), 5), 0);
    assert_eq!(cell.count(ItemId(1)), 6);
}

#[test]
fn rede_deposita_retira_busca_e_conserva() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    let status = net
        .tech
        .digital
        .status_for(&net.world, &net.tech.machines, net.terminal)
        .expect("rede com controlador");
    assert!(status.powered, "gerador alimenta o controlador: {status:?}");
    assert_eq!(status.active_devices.len(), 4); // drive+terminal+interface+cpu
    assert!(status.energy_cost_per_tick > 0);

    // Depositar 3 pilhas e retirar: contagem exata, sem perda/duplicação.
    assert_eq!(net.deposit(&reg, ITEM_DIRT, 64), None);
    assert_eq!(net.deposit(&reg, ITEM_DIRT, 64), None);
    assert_eq!(net.deposit(&reg, ITEM_RAW_IRON, 10), None);
    assert_eq!(net.deposit(&reg, ITEM_IRON_PLATE, 3), None);
    assert_eq!(net.count(ITEM_DIRT), 128);
    let taken = net
        .tech
        .digital
        .withdraw(&net.world, &net.tech.machines, net.terminal, ITEM_DIRT, 64, &reg)
        .expect("retira pilha");
    assert_eq!(taken.count, 64);
    assert_eq!(net.count(ITEM_DIRT), 64);
    let one = net
        .tech
        .digital
        .withdraw(&net.world, &net.tech.machines, net.terminal, ITEM_DIRT, 1, &reg)
        .expect("retira 1");
    assert_eq!(one.count, 1);
    assert_eq!(net.count(ITEM_DIRT) + 64 + 1, 128, "conservação");

    // Busca por texto simples, sem diferenciar maiúscula.
    let entries = net.tech.digital.entries(
        &net.world,
        &net.tech.machines,
        net.terminal,
        "FERRO",
        &reg,
    );
    let items: Vec<ItemId> = entries.iter().map(|e| e.item).collect();
    assert!(items.contains(&ITEM_RAW_IRON), "entries={entries:?}");
    assert!(items.contains(&ITEM_IRON_PLATE));
    assert!(!items.contains(&ITEM_DIRT));
    let all = net.tech.digital.entries(&net.world, &net.tech.machines, net.terminal, "", &reg);
    assert_eq!(all[0].item, ITEM_DIRT, "maior quantidade primeiro");

    // Ferramenta (durabilidade) não entra: volta inteira, nada some.
    let pickaxe = stack(&reg, ITEM_IRON_PICKAXE, 1);
    let back = net
        .tech
        .digital
        .deposit(&net.world, &net.tech.machines, net.terminal, pickaxe);
    assert_eq!(back, Some(pickaxe));
    assert_eq!(net.count(ITEM_IRON_PICKAXE), 0);
}

#[test]
fn interface_importa_e_exporta_com_filtro_e_orcamento() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    // Baú com terra e ferro; filtro terra: só terra entra na rede.
    net.chests.get_mut(&net.chest).unwrap().slots[0] = Some(stack(&reg, ITEM_DIRT, 64));
    net.chests.get_mut(&net.chest).unwrap().slots[1] = Some(stack(&reg, ITEM_IRON_INGOT, 10));
    {
        let interface = net.tech.digital.interfaces.get_mut(&net.interface).unwrap();
        interface.mode = InterfaceMode::Import;
        interface.filter = Some(ITEM_DIRT);
    }
    net.tick(&reg, 3);
    let moved_early = net.count(ITEM_DIRT);
    assert!(moved_early > 0 && moved_early <= 8, "orçamento por operação: {moved_early}");
    net.tick(&reg, 120);
    assert_eq!(net.count(ITEM_DIRT), 64);
    assert_eq!(net.chest_count(ITEM_DIRT), 0);
    assert_eq!(net.chest_count(ITEM_IRON_INGOT), 10, "filtro segurou o ferro");
    assert_eq!(net.count(ITEM_IRON_INGOT), 0);

    // Exportar de volta para o baú (filtro obrigatório).
    {
        let interface = net.tech.digital.interfaces.get_mut(&net.interface).unwrap();
        interface.mode = InterfaceMode::Export;
        interface.filter = Some(ITEM_DIRT);
        interface.cooldown = 0;
    }
    net.tick(&reg, 120);
    assert_eq!(net.count(ITEM_DIRT), 0);
    assert_eq!(net.chest_count(ITEM_DIRT), 64, "conservação ida e volta");

    // Exportar sem filtro não despeja nada.
    assert_eq!(net.deposit(&reg, ITEM_DIRT, 20), None);
    {
        let interface = net.tech.digital.interfaces.get_mut(&net.interface).unwrap();
        interface.filter = None;
        interface.cooldown = 0;
    }
    net.tick(&reg, 30);
    assert_eq!(net.count(ITEM_DIRT), 20);
}

#[test]
fn interface_exporta_para_maquina_e_importa_da_saida() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    // Triturador encostado na interface pelo outro lado (em cima).
    net.chests.remove(&net.chest);
    let crusher = IVec3::new(6, 43, 0);
    net.world.set_block(crusher, MachineKind::Crusher.block());
    net.tech.ensure_machine(crusher, MachineKind::Crusher, VoltageTier::Low);
    assert_eq!(net.deposit(&reg, ITEM_RAW_IRON, 16), None);
    {
        let interface = net.tech.digital.interfaces.get_mut(&net.interface).unwrap();
        interface.mode = InterfaceMode::Export;
        interface.filter = Some(ITEM_RAW_IRON);
        interface.cooldown = 0;
    }
    net.tick(&reg, 60);
    let in_machine = net
        .tech
        .machines
        .get(&crusher)
        .and_then(|m| m.input)
        .map(|s| s.count as u32)
        .unwrap_or(0);
    assert_eq!(in_machine + net.count(ITEM_RAW_IRON), 16, "conservação rede->máquina");
    assert!(in_machine > 0, "minério entrou no triturador: machine={:?} rede={} status={:?}", net.tech.machines.get(&crusher), net.count(ITEM_RAW_IRON), net.tech.digital.status_for(&net.world, &net.tech.machines, net.interface));
}

fn stick_pattern(reg: &ItemRegistry) -> Pattern {
    // 2 tábuas na vertical -> 4 gravetos.
    let mut cells = vec![None; 9];
    cells[0] = Some(stack(reg, ITEM_PLANKS, 1));
    cells[3] = Some(stack(reg, ITEM_PLANKS, 1));
    Pattern::from_grid(&cells, &recipes(), reg).expect("padrão de graveto")
}

#[test]
fn autocrafting_produz_em_etapas_e_conserva() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    let pattern = stick_pattern(&reg);
    assert_eq!((pattern.output, pattern.output_count), (ITEM_STICK, 4));
    assert_eq!(pattern.inputs, vec![(ITEM_PLANKS, 2)]);
    assert!(net.tech.digital.cpus.get_mut(&net.cpu).unwrap().add_pattern(pattern));
    assert_eq!(net.deposit(&reg, ITEM_PLANKS, 10), None);

    let missing = net
        .tech
        .digital
        .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_STICK, 2)
        .expect("pedido aceito");
    assert!(missing.is_empty());
    net.tick(&reg, 10);
    // Em etapas: ainda não terminou os 2 lotes (20 ticks cada).
    assert!(net.count(ITEM_STICK) < 8);
    net.tick(&reg, 80);
    assert_eq!(net.count(ITEM_STICK), 8);
    assert_eq!(net.count(ITEM_PLANKS), 6, "consumiu 4 tábuas, sem duplicar");
    assert!(net.tech.digital.cpus.get(&net.cpu).unwrap().job.is_none());

    // Saída de padrão com estoque zero aparece craftable na lista.
    let entries = net.tech.digital.entries(
        &net.world,
        &net.tech.machines,
        net.terminal,
        "graveto",
        &reg,
    );
    assert_eq!(entries.len(), 1);
    assert!(entries[0].craftable);
}

#[test]
fn autocrafting_sem_ingrediente_espera_e_cancelar_devolve() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    assert!(net
        .tech
        .digital
        .cpus
        .get_mut(&net.cpu)
        .unwrap()
        .add_pattern(stick_pattern(&reg)));
    assert_eq!(net.deposit(&reg, ITEM_PLANKS, 1), None);
    let missing = net
        .tech
        .digital
        .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_STICK, 1)
        .expect("pedido aceito mesmo faltando");
    assert_eq!(missing, vec![(ITEM_PLANKS, 1)], "calcula o faltante direto");
    net.tick(&reg, 40);
    assert_eq!(net.count(ITEM_PLANKS), 1, "não consumiu pela metade");
    assert_eq!(net.count(ITEM_STICK), 0);
    // Chegou o que faltava: o trabalho anda sozinho.
    assert_eq!(net.deposit(&reg, ITEM_PLANKS, 3), None);
    net.tick(&reg, 60);
    assert_eq!(net.count(ITEM_STICK), 4);
    assert_eq!(net.count(ITEM_PLANKS), 2);

    // Cancelar no meio devolve o reservado para a rede.
    net.tech
        .digital
        .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_STICK, 1)
        .expect("segundo pedido");
    net.tick(&reg, 3); // reservou as 2 tábuas
    assert_eq!(net.count(ITEM_PLANKS), 0);
    let leftovers = net.tech.digital.cancel_job(&net.world, &net.tech.machines, net.cpu, &reg);
    assert!(leftovers.is_empty(), "coube de volta na rede");
    assert_eq!(net.count(ITEM_PLANKS), 2, "reservado devolvido, conservação");
    assert_eq!(net.count(ITEM_STICK), 4);
}

#[test]
fn sem_energia_rede_pausa_sem_perder_e_religa() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    // Sem combustível: controlador nunca enche, rede desligada.
    net.tech.machines.get_mut(&net.gen).unwrap().fuel = None;
    net.tech.digital.interfaces.get_mut(&net.interface).unwrap().mode = InterfaceMode::Off;
    net.tick(&reg, 10);
    let status = net
        .tech
        .digital
        .status_for(&net.world, &net.tech.machines, net.terminal)
        .unwrap();
    assert!(!status.powered);
    // Depositar recusa devolvendo a pilha; retirar não sai nada.
    let dirt = stack(&reg, ITEM_DIRT, 32);
    assert_eq!(
        net.tech.digital.deposit(&net.world, &net.tech.machines, net.terminal, dirt),
        Some(dirt)
    );
    // Item já guardado continua lá (pré-preenche a célula direto).
    net.tech
        .digital
        .drives
        .get_mut(&net.drive)
        .unwrap()
        .cells[0]
        .insert(ITEM_DIRT, 50);
    assert!(net
        .tech
        .digital
        .withdraw(&net.world, &net.tech.machines, net.terminal, ITEM_DIRT, 64, &reg)
        .is_none());
    assert_eq!(net.count(ITEM_DIRT), 50, "pausou sem perder");
    assert_eq!(
        net.tech
            .digital
            .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_STICK, 1),
        Err(CraftRequestError::Unpowered)
    );
    // Interface também pausa.
    net.chests.get_mut(&net.chest).unwrap().slots[0] = Some(stack(&reg, ITEM_DIRT, 10));
    net.tick(&reg, 30);
    assert_eq!(net.chest_count(ITEM_DIRT), 10);
    // Religou: volta a funcionar com o mesmo estoque.
    net.tech.machines.get_mut(&net.gen).unwrap().fuel = Some(stack(&reg, ITEM_COAL, 4));
    net.tick(&reg, 10);
    assert!(net
        .tech
        .digital
        .status_for(&net.world, &net.tech.machines, net.terminal)
        .unwrap()
        .powered);
    let taken = net
        .tech
        .digital
        .withdraw(&net.world, &net.tech.machines, net.terminal, ITEM_DIRT, 64, &reg)
        .expect("retira depois de religar");
    assert_eq!(taken.count, 50);
}

#[test]
fn limite_de_dispositivos_e_conflito_de_controladores() {
    let reg = ItemRegistry::new();
    let mut world = test_world();
    let mut tech = TechState::new();
    let mut chests = HashMap::new();
    let mut furnaces = HashMap::new();
    // Bateria carregada encostada no controlador; 33 terminais em fila.
    let battery = IVec3::new(0, 42, 0);
    let controller = IVec3::new(1, 42, 0);
    world.set_block(battery, MachineKind::Battery.block());
    tech.ensure_machine(battery, MachineKind::Battery, VoltageTier::Low);
    tech.machines.get_mut(&battery).unwrap().energy = 1_000_000;
    world.set_block(controller, STORAGE_CONTROLLER);
    tech.ensure_machine(controller, MachineKind::StorageController, VoltageTier::Low);
    let mut terminals = Vec::new();
    for i in 0..(MAX_DEVICES + 1) {
        let pos = IVec3::new(2 + i as i32, 42, 0);
        world.set_block(pos, STORAGE_TERMINAL);
        tech.ensure_digital_device(pos, STORAGE_TERMINAL);
        terminals.push(pos);
    }
    for _ in 0..5 {
        tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    }
    let status = tech
        .digital
        .status_for(&world, &tech.machines, controller)
        .unwrap();
    assert_eq!(status.active_devices.len(), MAX_DEVICES);
    assert_eq!(status.offline_devices.len(), 1);
    assert_eq!(status.offline_devices[0], *terminals.last().unwrap(), "o mais longe fica offline");
    assert!(tech.digital.is_powered(&world, &tech.machines, terminals[0]));
    assert!(!tech.digital.is_powered(&world, &tech.machines, *terminals.last().unwrap()));

    // Segundo controlador na mesma rede: conflito, tudo pausa.
    let other = IVec3::new(1, 43, 0);
    world.set_block(other, STORAGE_CONTROLLER);
    tech.ensure_machine(other, MachineKind::StorageController, VoltageTier::Low);
    tech.tick(&mut world, &mut chests, &mut furnaces, TECH_TICK_SECS, &reg);
    assert!(!tech.digital.is_powered(&world, &tech.machines, terminals[0]));
}

#[test]
fn quebrar_drive_dropa_conteudo_e_celulas() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    assert_eq!(net.deposit(&reg, ITEM_DIRT, 64), None);
    assert_eq!(net.deposit(&reg, ITEM_DIRT, 36), None);
    let dropped = net.tech.remove_block_with_registry(net.drive, &reg);
    let dirt: u32 = dropped
        .iter()
        .filter(|s| s.item == ITEM_DIRT)
        .map(|s| s.count as u32)
        .sum();
    let cells: u32 = dropped
        .iter()
        .filter(|s| s.item == ITEM_STORAGE_CELL_1K)
        .map(|s| s.count as u32)
        .sum();
    assert_eq!(dirt, 100, "conteúdo inteiro dropa");
    assert_eq!(cells, 1, "célula vazia dropa junto");
    // Célula com conteúdo não sai do drive; vazia sai.
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    assert_eq!(net.deposit(&reg, ITEM_DIRT, 10), None);
    assert!(net
        .tech
        .digital
        .drives
        .get_mut(&net.drive)
        .unwrap()
        .take_empty_cell()
        .is_none());
}

#[test]
fn receitas_digitais_existem_sem_travar_progressao() {
    let all = recipes();
    for output in [
        ITEM_STORAGE_CONTROLLER,
        ITEM_STORAGE_CONTROLLER_MV,
        ITEM_STORAGE_DRIVE,
        ITEM_STORAGE_TERMINAL,
        ITEM_STORAGE_INTERFACE,
        ITEM_CRAFTING_CPU,
        ITEM_STORAGE_CELL_1K,
        ITEM_STORAGE_CELL_4K,
        ITEM_STORAGE_CELL_16K,
    ] {
        assert!(
            all.iter().any(|r| r.output == output),
            "receita para {}",
            ItemRegistry::new().get(output).map(|d| d.name).unwrap_or("?")
        );
    }
    // Grade de crafting comum também grava padrão (mesma busca).
    let reg = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    grid.cells[0] = Some(stack(&reg, ITEM_PLANKS, 1));
    grid.cells[3] = Some(stack(&reg, ITEM_PLANKS, 1));
    assert!(grid.preview(&all, &reg).is_some());
}

#[test]
fn telas_terminal_e_cpu_geometria() {
    let layout = terminal_layout(16.0 / 9.0);
    let center = |r: (f32, f32, f32, f32)| ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    assert_eq!(terminal_hit_test(&layout, center(layout.rows[0])), Some(TerminalHit::Row(0)));
    assert_eq!(
        terminal_hit_test(&layout, center(layout.rows[TERMINAL_ROWS - 1])),
        Some(TerminalHit::Row(TERMINAL_ROWS - 1))
    );
    assert_eq!(
        terminal_hit_test(&layout, center(layout.inventory[0])),
        Some(TerminalHit::Inventory(0))
    );
    let cpu = cpu_layout(16.0 / 9.0);
    assert_eq!(cpu_hit_test(&cpu, center(cpu.grid[4])), Some(CpuHit::Grid(4)));
    assert_eq!(cpu_hit_test(&cpu, center(cpu.encode)), Some(CpuHit::Encode));
    assert_eq!(cpu_hit_test(&cpu, center(cpu.cancel)), Some(CpuHit::Cancel));
    assert_eq!(cpu_hit_test(&cpu, center(cpu.patterns[2])), Some(CpuHit::Pattern(2)));
}

#[test]
fn save_v9_preserva_digital_e_v7_migra_vazia() {
    assert_eq!(SAVE_VERSION, 16);
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    assert_eq!(net.deposit(&reg, ITEM_DIRT, 64), None);
    assert_eq!(net.deposit(&reg, ITEM_PLANKS, 10), None);
    assert!(net
        .tech
        .digital
        .cpus
        .get_mut(&net.cpu)
        .unwrap()
        .add_pattern(stick_pattern(&reg)));
    net.tech
        .digital
        .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_STICK, 2)
        .unwrap();
    {
        let interface = net.tech.digital.interfaces.get_mut(&net.interface).unwrap();
        interface.mode = InterfaceMode::Export;
        interface.filter = Some(ITEM_DIRT);
    }
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    let bytes = game_to_bytes_extras(
        &net.world,
        None,
        &SaveExtras {
            furnaces: &furnaces,
            chests: &chests,
            button_timers: &buttons,
            enchanting: &enchanting,
            anvils: &anvils,
            tech: Some(&net.tech),
            village: None, endgame: None,
        structures: None, brewing: None, wither: None, beacons: None,
        },
    );
    let loaded = game_from_bytes(&bytes).expect("save v9 carrega");
    assert_eq!(loaded.tech.digital.drives, net.tech.digital.drives);
    assert_eq!(loaded.tech.digital.interfaces, net.tech.digital.interfaces);
    assert_eq!(loaded.tech.digital.cpus, net.tech.digital.cpus);
    assert_eq!(loaded.tech.digital.terminals, net.tech.digital.terminals);
    assert_eq!(
        loaded.tech.machines.get(&net.controller).map(|m| m.kind),
        Some(MachineKind::StorageController)
    );
    assert!(loaded.others[0].tech.digital.drives.is_empty());

    // Migração: save v7 montado na mão (sem seção digital) carrega com
    // a digital vazia nas duas dimensões.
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
    let mut out = Vec::new();
    out.extend_from_slice(b"DVXL");
    out.extend_from_slice(&7u32.to_le_bytes());
    out.extend_from_slice(&888u64.to_le_bytes());
    out.push(0); // dimensão principal
    out.extend_from_slice(&0u32.to_le_bytes()); // chunks
    out.push(0); // sem jogador
    for _ in 0..7 {
        out.extend_from_slice(&0u32.to_le_bytes()); // extras v7 (inclui tech)
    }
    out.push(1); // outra dimensão
    out.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..7 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    let loaded = game_from_bytes(&out).expect("v7 migra");
    assert_eq!(loaded.base_seed, 888);
    assert!(loaded.tech.digital.drives.is_empty());
    assert!(loaded.tech.digital.cpus.is_empty());
    let other = loaded.others.into_iter().next().expect("outra dimensão v7");
    assert!(other.tech.digital.drives.is_empty());
    assert!(other.tech.digital.terminals.is_empty());
}

// ---- rodada: colisão de IDs, rolagem do terminal, recursão ----

#[test]
fn ids_de_item_sem_colisao_e_busca_ferro_acha_barra() {
    let reg = ItemRegistry::new();
    let mut ids: Vec<u16> = reg.ids().map(|id| id.0).collect();
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), total, "nenhum ID de item repetido no registro");
    // Materiais ficaram nos números antigos; itens de bloco foram 400+.
    assert_eq!(reg.get(ITEM_IRON_INGOT).unwrap().name, "barra de ferro");
    assert_eq!(reg.get(ITEM_IRON_INGOT).unwrap().places, None);
    assert_eq!(reg.get(ITEM_BOOKSHELF).unwrap().name, "estante de livros");
    assert_eq!(reg.get(ITEM_BOOKSHELF).unwrap().places, Some(BOOKSHELF));
    for (material, block_item, block) in [
        (ITEM_COPPER_INGOT, ITEM_ENCHANTING_TABLE, jogo_voxel::block::ENCHANTING_TABLE),
        (ITEM_GOLD_INGOT, ITEM_ANVIL, jogo_voxel::block::ANVIL),
        (ITEM_WHEAT, ITEM_OBSIDIAN, OBSIDIAN),
        (ITEM_SEEDS, ITEM_SUGAR_CANE, jogo_voxel::block::SUGAR_CANE),
        (ITEM_SAPLING, ITEM_IRON_BLOCK, IRON_BLOCK),
    ] {
        assert_ne!(material, block_item);
        assert_eq!(reg.get(block_item).unwrap().places, Some(block));
        assert_eq!(reg.item_for_block(block), Some(block_item));
    }
    // Drop do bloco colocado é o item novo, não o material.
    let blocks = BlockRegistry::new();
    assert_eq!(blocks.get(BOOKSHELF).drop, Some((ITEM_BOOKSHELF, 1, 1)));
    assert_eq!(blocks.get(OBSIDIAN).drop, Some((ITEM_OBSIDIAN, 1, 1)));
    assert_eq!(blocks.get(IRON_BLOCK).drop, Some((ITEM_IRON_BLOCK, 1, 1)));

    // Busca do terminal por "ferro" acha a barra (era o sintoma).
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    assert_eq!(net.deposit(&reg, ITEM_IRON_INGOT, 12), None);
    assert_eq!(net.deposit(&reg, ITEM_BOOKSHELF, 3), None);
    let entries = net.tech.digital.entries(
        &net.world,
        &net.tech.machines,
        net.terminal,
        "ferro",
        &reg,
    );
    assert_eq!(entries.len(), 1);
    assert_eq!((entries[0].item, entries[0].count), (ITEM_IRON_INGOT, 12));
    let entries = net.tech.digital.entries(
        &net.world,
        &net.tech.machines,
        net.terminal,
        "estante",
        &reg,
    );
    assert_eq!(entries.len(), 1);
    assert_eq!((entries[0].item, entries[0].count), (ITEM_BOOKSHELF, 3));
}

#[test]
fn migracao_save_v8_id_108_vira_ferro_e_padrao_estante_resgata() {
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
    fn slot(out: &mut Vec<u8>, item: u16, count: u8) {
        out.extend_from_slice(&item.to_le_bytes());
        out.push(count);
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.push(0);
    }
    fn empty_slot(out: &mut Vec<u8>) {
        slot(out, 0, 0);
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"DVXL");
    out.extend_from_slice(&8u32.to_le_bytes());
    out.extend_from_slice(&4242u64.to_le_bytes());
    out.push(0); // dimensão principal
    // Um chunk editado com uma estante colocada (bloco 108 no mundo).
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&2u32.to_le_bytes()); // runs
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&108u16.to_le_bytes());
    out.extend_from_slice(&(16 * 128 * 16 - 1u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    // Jogador com pilhas ambíguas no inventário.
    out.push(1);
    out.push(0); // survival
    for v in [20.0f32, 20.0, 5.0, 8.5, 50.0, 8.5, 0.0, 0.0, 8.5, 50.0, 8.5] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.push(0); // slot selecionado
    slot(&mut out, 108, 7); // barra de ferro ou estante?
    slot(&mut out, 109, 2);
    slot(&mut out, 113, 9);
    for _ in 3..36 {
        empty_slot(&mut out);
    }
    for _ in 0..3 {
        out.extend_from_slice(&0u32.to_le_bytes()); // XP
    }
    for _ in 0..4 {
        empty_slot(&mut out); // armadura
    }
    out.extend_from_slice(&0u64.to_le_bytes()); // seed de encantamento
    out.extend_from_slice(&0f32.to_le_bytes());
    out.extend_from_slice(&0f32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    // Extras: fornalhas 0, um baú com 110, botões/mesas/bigornas 0,
    // máquinas/conduítes 0, um drive com 108/109, interfaces 0,
    // uma CPU com dois padrões ambíguos, terminais 0.
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    for v in [1i32, 42, 1] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    slot(&mut out, 110, 3);
    for _ in 1..27 {
        empty_slot(&mut out);
    }
    for _ in 0..5 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out.extend_from_slice(&1u32.to_le_bytes()); // drives
    for v in [2i32, 42, 1] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.push(1); // células
    out.push(0); // tier
    out.extend_from_slice(&2u32.to_le_bytes());
    for (item, count) in [(108u16, 50u32), (109, 20)] {
        out.extend_from_slice(&item.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes()); // interfaces
    out.extend_from_slice(&1u32.to_le_bytes()); // CPUs
    for v in [3i32, 42, 1] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.push(2); // padrões
    // Padrão 1: 6 tábuas + 3 livros -> 108 (só casa como estante).
    out.extend_from_slice(&108u16.to_le_bytes());
    out.push(1);
    out.push(2);
    for (item, count) in [(ITEM_PLANKS.0, 6u32), (122, 3)] {
        out.extend_from_slice(&item.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
    }
    // Padrão 2: 1x 115 -> 9x 108 (só casa como bloco de ferro -> barras).
    out.extend_from_slice(&108u16.to_le_bytes());
    out.push(9);
    out.push(1);
    out.extend_from_slice(&115u16.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.push(0); // sem trabalho
    out.extend_from_slice(&0u32.to_le_bytes()); // terminais
    // Outra dimensão vazia.
    out.push(1);
    out.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..11 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());

    let loaded = game_from_bytes(&out).expect("save v8 migra");
    let player = loaded.player.expect("jogador v8");
    let inv = &player.survival.inventory;
    // Ambiguidade inevitável resolve para o material, quantidade intacta.
    assert_eq!(inv.slots[0].map(|s| (s.item, s.count)), Some((ITEM_IRON_INGOT, 7)));
    assert_eq!(inv.slots[1].map(|s| (s.item, s.count)), Some((ITEM_COPPER_INGOT, 2)));
    assert_eq!(inv.slots[2].map(|s| (s.item, s.count)), Some((ITEM_WHEAT, 9)));
    let chest = loaded.chests.values().next().expect("baú v8");
    assert_eq!(chest.slots[0].map(|s| (s.item, s.count)), Some((ITEM_GOLD_INGOT, 3)));
    // Bloco colocado continua estante no mundo.
    assert!(loaded
        .world
        .chunks()
        .any(|c| c.blocks().iter().any(|b| *b == BOOKSHELF)));
    // Célula: 108/109 viram barras, contagem preservada.
    let drive = loaded.tech.digital.drives.values().next().expect("drive v8");
    assert_eq!(drive.cells[0].count(ITEM_IRON_INGOT), 50);
    assert_eq!(drive.cells[0].count(ITEM_COPPER_INGOT), 20);
    // Padrões resgatados pelo casamento com a receita.
    let cpu = loaded.tech.digital.cpus.values().next().expect("cpu v8");
    assert_eq!(cpu.patterns[0].output, ITEM_BOOKSHELF);
    assert_eq!(cpu.patterns[1].output, ITEM_IRON_INGOT);
    assert_eq!(cpu.patterns[1].inputs, vec![(ITEM_IRON_BLOCK, 1)]);
}

#[test]
fn rolagem_terminal_logica_pura_e_clique_na_linha_rolada() {
    let mut scroll = TerminalScroll::new();
    assert_eq!(scroll.visible_range(25), 0..10);
    scroll.scroll_by(3, 25);
    assert_eq!(scroll.offset, 3);
    assert_eq!(scroll.entry_index(0, 25), Some(3));
    assert_eq!(scroll.entry_index(9, 25), Some(12));
    assert_eq!(scroll.entry_index(10, 25), None, "linha fora da tela");
    scroll.page(true, 25);
    assert_eq!(scroll.offset, 13);
    scroll.page(true, 25);
    assert_eq!(scroll.offset, 15, "prende na última página cheia");
    assert_eq!(scroll.visible_range(25), 15..25);
    scroll.scroll_by(-100, 25);
    assert_eq!(scroll.offset, 0);
    scroll.to_bottom(25);
    assert_eq!(scroll.offset, 15);
    // Lista encolheu (busca/retirada): clamp não deixa tela vazia.
    scroll.clamp(12);
    assert_eq!(scroll.offset, 2);
    assert_eq!(scroll.visible_range(12), 2..12);
    scroll.clamp(5);
    assert_eq!(scroll.offset, 0);
    assert_eq!(scroll.entry_index(4, 5), Some(4));
    assert_eq!(scroll.entry_index(5, 5), None);
    scroll.to_top();
    assert_eq!(scroll.offset, 0);

    // Clique na linha rolada retira o item certo, com conservação.
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    // 15 tipos diferentes, quantidades decrescentes para ordem estável.
    let items = [
        ITEM_DIRT, ITEM_PLANKS, ITEM_LOG, ITEM_STICK, ITEM_COAL, ITEM_IRON_INGOT,
        ITEM_COPPER_INGOT, ITEM_GOLD_INGOT, ITEM_WHEAT, ITEM_SEEDS, ITEM_SAPLING,
        ITEM_BOOKSHELF, ITEM_OBSIDIAN, ITEM_IRON_BLOCK, ITEM_SUGAR_CANE,
    ];
    for (i, item) in items.iter().enumerate() {
        assert_eq!(net.deposit(&reg, *item, (60 - i * 3) as u8), None);
    }
    let entries = net.tech.digital.entries(
        &net.world,
        &net.tech.machines,
        net.terminal,
        "",
        &reg,
    );
    assert_eq!(entries.len(), 15);
    let mut scroll = TerminalScroll::new();
    scroll.to_bottom(entries.len());
    let index = scroll.entry_index(4, entries.len()).unwrap();
    assert_eq!(index, 9);
    let target = entries[index];
    let taken = net
        .tech
        .digital
        .withdraw(&net.world, &net.tech.machines, net.terminal, target.item, 64, &reg)
        .expect("retira da linha rolada");
    assert_eq!(taken.item, target.item);
    assert_eq!(taken.count as u32, target.count);
    assert_eq!(net.count(target.item), 0, "saiu tudo, nada duplicou");
    // Busca continua valendo com a rolagem zerada pela casca.
    let found = net.tech.digital.entries(
        &net.world,
        &net.tech.machines,
        net.terminal,
        "ferro",
        &reg,
    );
    assert!(found.iter().any(|e| e.item == ITEM_IRON_INGOT));
    assert!(found.iter().any(|e| e.item == ITEM_IRON_BLOCK));
}

fn pattern_from(reg: &ItemRegistry, cells: &[(usize, ItemId)]) -> Pattern {
    let mut grid = vec![None; 9];
    for (i, item) in cells {
        grid[*i] = Some(stack(reg, *item, 1));
    }
    Pattern::from_grid(&grid, &recipes(), reg).expect("padrão válido")
}

fn planks_pattern(reg: &ItemRegistry) -> Pattern {
    pattern_from(reg, &[(0, ITEM_LOG)])
}

fn table_pattern(reg: &ItemRegistry) -> Pattern {
    pattern_from(
        reg,
        &[(0, ITEM_PLANKS), (1, ITEM_PLANKS), (3, ITEM_PLANKS), (4, ITEM_PLANKS)],
    )
}

fn chest_pattern(reg: &ItemRegistry) -> Pattern {
    pattern_from(
        reg,
        &[
            (0, ITEM_PLANKS), (1, ITEM_PLANKS), (2, ITEM_PLANKS),
            (3, ITEM_PLANKS), (5, ITEM_PLANKS),
            (6, ITEM_PLANKS), (7, ITEM_PLANKS), (8, ITEM_PLANKS),
        ],
    )
}

#[test]
fn autocrafting_recursivo_resolve_ingrediente_com_padrao_e_conserva() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    let cpu = net.tech.digital.cpus.get_mut(&net.cpu).unwrap();
    assert!(cpu.add_pattern(planks_pattern(&reg)));
    assert!(cpu.add_pattern(table_pattern(&reg)));
    // Só tronco na rede: tábua é ingrediente com padrão próprio.
    assert_eq!(net.deposit(&reg, ITEM_LOG, 3), None);
    let missing = net
        .tech
        .digital
        .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_CRAFTING_TABLE, 2)
        .expect("pedido recursivo aceito");
    assert!(missing.is_empty(), "tronco cobre via padrão de tábuas: {missing:?}");
    net.tick(&reg, 200);
    assert_eq!(net.count(ITEM_CRAFTING_TABLE), 2);
    assert_eq!(net.count(ITEM_LOG), 1, "2 troncos viraram 8 tábuas");
    assert_eq!(net.count(ITEM_PLANKS), 0, "sem sobra nem duplicação");
    assert!(net.tech.digital.cpus.get(&net.cpu).unwrap().job.is_none());

    // Sobra de lote intermediário fica na rede: graveto pede 2 tábuas,
    // o lote de tábuas produz 4, sobram 2.
    let cpu = net.tech.digital.cpus.get_mut(&net.cpu).unwrap();
    assert!(cpu.add_pattern(stick_pattern(&reg)));
    net.tech
        .digital
        .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_STICK, 1)
        .expect("graveto recursivo");
    net.tick(&reg, 120);
    assert_eq!(net.count(ITEM_STICK), 4);
    assert_eq!(net.count(ITEM_PLANKS), 2, "sobra do lote intermediário");
    assert_eq!(net.count(ITEM_LOG), 0);
}

#[test]
fn autocrafting_recursivo_faltante_total_espera_e_cancelar_devolve() {
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    let cpu = net.tech.digital.cpus.get_mut(&net.cpu).unwrap();
    assert!(cpu.add_pattern(planks_pattern(&reg)));
    assert!(cpu.add_pattern(chest_pattern(&reg)));
    // Baú pede 8 tábuas = 2 troncos; só há 1: faltante é o cru.
    assert_eq!(net.deposit(&reg, ITEM_LOG, 1), None);
    let missing = net
        .tech
        .digital
        .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_CHEST, 1)
        .expect("pedido aceito mesmo faltando");
    assert_eq!(missing, vec![(ITEM_LOG, 1)], "faltante total, não tábua");
    net.tick(&reg, 60);
    // A etapa das tábuas que dá para fazer anda; o baú espera sem
    // consumir as tábuas pela metade.
    assert_eq!(net.count(ITEM_PLANKS), 4);
    assert_eq!(net.count(ITEM_CHEST), 0);
    let job = net.tech.digital.cpus.get(&net.cpu).unwrap().job.clone().unwrap();
    assert_eq!(job.missing, vec![(ITEM_LOG, 1)], "faltante recalculado");
    // Chegou o tronco: termina sozinho.
    assert_eq!(net.deposit(&reg, ITEM_LOG, 1), None);
    net.tick(&reg, 160);
    assert_eq!(net.count(ITEM_CHEST), 1);
    assert_eq!(net.count(ITEM_PLANKS), 0);
    assert_eq!(net.count(ITEM_LOG), 0);

    // Cancelar no meio da recursão devolve o reservado da etapa atual.
    assert_eq!(net.deposit(&reg, ITEM_LOG, 2), None);
    net.tech
        .digital
        .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_CHEST, 1)
        .expect("segundo baú");
    net.tick(&reg, 3); // reservou o tronco da primeira etapa
    assert_eq!(net.count(ITEM_LOG), 1);
    let leftovers = net.tech.digital.cancel_job(&net.world, &net.tech.machines, net.cpu, &reg);
    assert!(leftovers.is_empty());
    assert_eq!(net.count(ITEM_LOG), 2, "reservado devolvido, conservação");
    assert_eq!(net.count(ITEM_CHEST), 1);
    assert!(net.tech.digital.cpus.get(&net.cpu).unwrap().job.is_none());
}

#[test]
fn autocrafting_ciclo_e_profundidade_recusam_sem_consumir() {
    // Ciclo puro no planejador: A precisa de B, B precisa de A.
    let a = ItemId(1000);
    let b = ItemId(1001);
    let patterns = vec![
        Pattern { output: a, output_count: 1, inputs: vec![(b, 1)] },
        Pattern { output: b, output_count: 1, inputs: vec![(a, 1)] },
    ];
    assert_eq!(
        plan_craft(a, 1, &patterns, |_| 0),
        Err(CraftPlanError::Cycle(a))
    );
    // Com estoque cobrindo o ramo, o mesmo ciclo não é erro.
    let plan = plan_craft(a, 1, &patterns, |item| if item == b { 1 } else { 0 })
        .expect("estoque cobre o ciclo");
    assert_eq!(plan.steps.len(), 1);
    assert!(plan.missing.is_empty());

    // Cadeia mais profunda que o teto recusa; dentro do teto planeja.
    let chain: Vec<Pattern> = (0..MAX_CRAFT_DEPTH + 3)
        .map(|i| Pattern {
            output: ItemId(2000 + i as u16),
            output_count: 1,
            inputs: vec![(ItemId(2001 + i as u16), 1)],
        })
        .collect();
    assert_eq!(
        plan_craft(ItemId(2000), 1, &chain, |_| 0),
        Err(CraftPlanError::TooDeep)
    );
    let shallow = &chain[..MAX_CRAFT_DEPTH];
    let plan = plan_craft(ItemId(2000), 1, shallow, |_| 0).expect("dentro do teto");
    assert_eq!(plan.missing, vec![(ItemId(2000 + MAX_CRAFT_DEPTH as u16), 1)]);

    // Na rede: padrão em ciclo gravado à mão recusa e não consome.
    let reg = ItemRegistry::new();
    let mut net = build_net(&reg);
    net.tick(&reg, 5);
    let cpu = net.tech.digital.cpus.get_mut(&net.cpu).unwrap();
    assert!(cpu.add_pattern(Pattern {
        output: ITEM_STICK,
        output_count: 4,
        inputs: vec![(ITEM_PLANKS, 2)],
    }));
    assert!(cpu.add_pattern(Pattern {
        output: ITEM_PLANKS,
        output_count: 4,
        inputs: vec![(ITEM_STICK, 1)],
    }));
    assert_eq!(net.deposit(&reg, ITEM_DIRT, 10), None);
    assert_eq!(
        net.tech
            .digital
            .request_craft(&net.world, &net.tech.machines, net.terminal, ITEM_STICK, 1),
        Err(CraftRequestError::Cycle)
    );
    assert_eq!(net.count(ITEM_DIRT), 10, "nada consumido na recusa");
    assert!(net.tech.digital.cpus.get(&net.cpu).unwrap().job.is_none());
}

#[test]
fn colmeia_payload_nao_entra_em_contagem_digital_apos_buffer_bloqueado(){
    use jogo_voxel::{bee::HivePose,hive_bundle::{self,HiveBundles},item::{ITEM_BEE_NEST,ITEM_DIRT}};
    let reg=ItemRegistry::new();let mut net=build_net(&reg);
    let p=IVec3::new(11,42,2);
    net.world.set_block(p,HivePose{nest:true,facing:1,full:false}.id());
    net.world.bees.add_inside_qa(p);let mut bundles=HiveBundles::default();
    let payload=hive_bundle::extract(&mut net.world,p,&mut bundles,&reg).unwrap();
    assert!(payload.hive_payload.is_some());
    for slot in &mut net.chests.get_mut(&net.chest).unwrap().slots{*slot=Some(stack(&reg,ITEM_DIRT,64));}
    let interface=net.tech.digital.interfaces.get_mut(&net.interface).unwrap();
    interface.mode=InterfaceMode::Export;interface.filter=None;interface.buffer=Some(payload);
    net.tick(&reg,100);assert_eq!(net.count(ITEM_BEE_NEST),0);
    assert_eq!(net.tech.digital.interfaces[&net.interface].buffer,Some(payload));
    net.chests.get_mut(&net.chest).unwrap().slots[0]=None;
    net.tick(&reg,100);
    assert_eq!(net.tech.digital.interfaces[&net.interface].buffer,None);
    assert_eq!(net.chests[&net.chest].slots[0],Some(payload));
    assert_eq!(net.count(ITEM_BEE_NEST),0);
    println!("HIVE_BUNDLE_DIGITAL_OK blocked=1 returned=1 aggregate=0");
}
