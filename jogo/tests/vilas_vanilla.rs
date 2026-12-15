//! Testes do layout gerado de vilas: 6–10 casas ao longo dos braços
//! com jitter e distância mínima, quadrantes rotacionados/opcionais
//! (0–2 plantações), caminho ligando praça → portas/portões,
//! templates por profissão como forma pura, determinismo/costura de
//! chunk e spawn sem colisão golem × casas (com migração da chave
//! antiga).

use std::collections::{HashMap, HashSet, VecDeque};

use jogo_voxel::block::{
    bed_block, is_bed, BlockId, AIR, ANVIL, BOOKSHELF, BREWING_STAND, COMPOSTER,
    DIRT_PATH, FARMLAND, FURNACE, GRINDSTONE, LECTERN, STONE_BRICKS, COBBLESTONE,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::generation::generate_chunk;
use jogo_voxel::item::{
    Inventory, ItemRegistry, ItemStack, ITEM_EMERALD, ITEM_ROTTEN_FLESH,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{Mob, MobKind};
use jogo_voxel::save::{game_from_bytes, game_to_bytes_extras, SaveExtras, VillageSave};
use jogo_voxel::village::{
    activate_villages, execute_trade, house_template_shape, migrate_legacy_village,
    village_plan, HouseTemplate, PoiKind, Profession, VillagePlan, VillageState,
    VillageStyle, VillagerData, GOLEM_SPAWN_INDEX, HOUSE_SPAWN_BASE,
};
use jogo_voxel::world::World;

fn plans(seed: u64, range: i32) -> Vec<VillagePlan> {
    let mut out = Vec::new();
    for rz in -range..=range {
        for rx in -range..=range {
            if let Some(plan) = village_plan(seed, (rx, rz)) {
                out.push(plan);
            }
        }
    }
    out
}

fn block_map(plan: &VillagePlan) -> HashMap<IVec3, BlockId> {
    plan.placements.iter().copied().collect()
}

#[test]
fn layout_6_a_10_casas_distancia_minima_e_variacao_entre_seeds() {
    let mut signatures = HashSet::new();
    let mut farm_counts = HashSet::new();
    let mut total = 0;
    for seed in [1u64, 7, 42, 999, 12345, 20261212] {
        for plan in plans(seed, 6) {
            total += 1;
            assert!(
                (6..=10).contains(&plan.houses.len()),
                "vila com {} casas",
                plan.houses.len()
            );
            // Distância mínima entre centros de casa.
            for (i, a) in plan.houses.iter().enumerate() {
                for b in &plan.houses[i + 1..] {
                    let (dx, dz) = (a.center.x - b.center.x, a.center.z - b.center.z);
                    assert!(
                        dx * dx + dz * dz >= 100,
                        "casas coladas em {:?} e {:?}",
                        a.center,
                        b.center
                    );
                }
            }
            // As 4 profissões presentes exatamente uma vez; o resto
            // genérico sem estação e com 2 camas.
            for profession in Profession::ALL {
                assert_eq!(
                    plan.houses
                        .iter()
                        .filter(|h| h.profession == Some(profession))
                        .count(),
                    1,
                    "profissão {profession:?}"
                );
            }
            for house in &plan.houses {
                if house.profession.is_none() {
                    assert!(house.workstation.is_none());
                    assert_eq!(house.beds.len(), 2);
                    assert!(HouseTemplate::GENERIC.contains(&house.template));
                }
            }
            let farms = plan.areas.iter().filter(|a| a.kind == PoiKind::Farm).count();
            assert!(farms <= 2, "plantações: {farms}");
            farm_counts.insert(farms);
            // Assinatura do layout relativa ao centro: varia entre
            // seeds/regiões (posição, template e áreas).
            let mut sig: Vec<(i32, i32, &'static str)> = plan
                .houses
                .iter()
                .map(|h| {
                    (
                        h.center.x - plan.center.x,
                        h.center.z - plan.center.z,
                        h.template.name(),
                    )
                })
                .collect();
            sig.sort();
            signatures.insert(format!(
                "{sig:?}|{:?}",
                plan.areas
                    .iter()
                    .map(|a| (a.kind.name(), a.center.x - plan.center.x, a.center.z - plan.center.z))
                    .collect::<Vec<_>>()
            ));
        }
    }
    assert!(total >= 10, "vilas encontradas: {total}");
    assert!(
        signatures.len() >= total - 1,
        "layouts repetidos: {} únicos em {total}",
        signatures.len()
    );
    println!("vilas {total}, plantações vistas {farm_counts:?}");
}

#[test]
fn templates_forma_pura_e_interior_distinto() {
    // Forma pura: mesma entrada = mesma forma, sem seed/terreno.
    for template in HouseTemplate::PROFESSION
        .into_iter()
        .chain(HouseTemplate::GENERIC)
    {
        let a = house_template_shape(template, VillageStyle::Carvalho, 1);
        let b = house_template_shape(template, VillageStyle::Carvalho, 1);
        assert_eq!(a, b, "forma pura de {}", template.name());
        assert!(!a.placements.is_empty());
        // Cama(s) de verdade na forma.
        for bed in &a.beds {
            let block = a
                .placements
                .iter()
                .find(|(pos, _)| pos == bed)
                .map(|(_, block)| *block)
                .expect("cama na forma");
            assert!(is_bed(block), "cama de {}", template.name());
        }
        match template.profession() {
            Some(profession) => {
                let ws = a.workstation.expect("estação do template");
                let block = a
                    .placements
                    .iter()
                    .find(|(pos, _)| *pos == ws)
                    .map(|(_, block)| *block)
                    .unwrap();
                assert_eq!(block, profession.workstation());
                assert_eq!(a.beds.len(), 1);
            }
            None => {
                assert!(a.workstation.is_none(), "genérica sem estação");
                assert_eq!(a.beds.len(), 2, "genérica com 2 camas");
            }
        }
    }

    let has = |template: HouseTemplate, block: BlockId| {
        house_template_shape(template, VillageStyle::Carvalho, 1)
            .placements
            .iter()
            .any(|(_, b)| *b == block)
    };
    // Fazendeiro: plantação anexa (terra arada + composteira).
    assert!(has(HouseTemplate::Farmer, FARMLAND));
    assert!(has(HouseTemplate::Farmer, COMPOSTER));
    // Ferraria aberta: forja + bigorna + rebolo.
    assert!(has(HouseTemplate::Smith, FURNACE));
    assert!(has(HouseTemplate::Smith, ANVIL));
    assert!(has(HouseTemplate::Smith, GRINDSTONE));
    // Biblioteca: estantes + atril. Igreja: torre de tijolos de
    // pedra bem acima do telhado da nave + suporte de poções.
    assert!(has(HouseTemplate::Library, BOOKSHELF));
    assert!(has(HouseTemplate::Library, LECTERN));
    assert!(has(HouseTemplate::Church, STONE_BRICKS));
    assert!(has(HouseTemplate::Church, BREWING_STAND));
    let church = house_template_shape(HouseTemplate::Church, VillageStyle::Carvalho, 1);
    let top = church.placements.iter().map(|(pos, _)| pos.y).max().unwrap();
    assert!(top >= 11, "torre da igreja sobe até {top}");
    // Dois andares: camas no andar de cima. L: pegada mais larga
    // que a casa pequena.
    let two = house_template_shape(HouseTemplate::TwoStory, VillageStyle::Carvalho, 1);
    assert!(two.beds.iter().all(|bed| bed.y >= 5), "camas no 2º andar");
    let width = |t: HouseTemplate| {
        let shape = house_template_shape(t, VillageStyle::Carvalho, 1);
        let max = shape.placements.iter().map(|(pos, _)| pos.x).max().unwrap();
        let min = shape.placements.iter().map(|(pos, _)| pos.x).min().unwrap();
        max - min
    };
    assert!(width(HouseTemplate::LShape) > width(HouseTemplate::Small));
    // Interiores distintos: nenhum par de templates tem a mesma forma.
    let shapes: Vec<_> = HouseTemplate::PROFESSION
        .into_iter()
        .chain(HouseTemplate::GENERIC)
        .map(|t| house_template_shape(t, VillageStyle::Carvalho, 1).placements)
        .collect();
    for i in 0..shapes.len() {
        for j in i + 1..shapes.len() {
            assert_ne!(shapes[i], shapes[j], "templates {i} e {j} iguais");
        }
    }
}

#[test]
fn caminho_liga_praca_portas_e_portoes() {
    // BFS 2D sobre células de caminho/praça/degrau (terra batida e
    // pedregulho do piso): da praça alcança a frente de cada porta
    // e a frente de cada portão/entrada de área.
    let mut checked = 0;
    for seed in [1u64, 42, 20261212] {
        for plan in plans(seed, 5) {
            checked += 1;
            let map = block_map(&plan);
            // Células caminháveis do piso: caminho ou pedregulho com
            // ar/porta/portão acima (não parede/telhado).
            let mut walkable: HashSet<(i32, i32)> = HashSet::new();
            for (pos, block) in &plan.placements {
                if *block == DIRT_PATH || *block == COBBLESTONE {
                    walkable.insert((pos.x, pos.z));
                }
            }
            let start = (plan.center.x, plan.center.z);
            let mut seen: HashSet<(i32, i32)> = HashSet::from([start]);
            let mut queue = VecDeque::from([start]);
            while let Some((x, z)) = queue.pop_front() {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let next = (x + dx, z + dz);
                    if walkable.contains(&next) && seen.insert(next) {
                        queue.push_back(next);
                    }
                }
            }
            for house in &plan.houses {
                let (fx, fz) = jogo_voxel::block::facing_offset(house.facing);
                let front = (house.door.x + fx, house.door.z + fz);
                assert!(
                    seen.contains(&front),
                    "porta de {} sem caminho da praça: {front:?}",
                    house.template.name()
                );
                assert!(map.contains_key(&house.door), "porta no plano");
            }
            for area in &plan.areas {
                // Frente do portão: célula fora da cerca no lado da
                // praça (eixo X), ou a própria entrada do mercado.
                let toward = (plan.center.x - area.center.x).signum();
                let front = if area.kind == PoiKind::Market {
                    (area.gate.x, area.gate.z)
                } else {
                    (area.gate.x + toward, area.gate.z)
                };
                assert!(
                    seen.contains(&front),
                    "área {} sem caminho da praça: {front:?}",
                    area.kind.name()
                );
            }
        }
    }
    assert!(checked >= 3, "vilas conferidas: {checked}");
}

#[test]
fn determinismo_e_costura_de_chunk() {
    let seed = 20261212u64;
    let plan = plans(seed, 3).into_iter().next().expect("vila perto do spawn");
    // Mesmo plano, bloco a bloco, em chamadas repetidas.
    assert_eq!(plan, village_plan(seed, plan.region).unwrap());

    // Chunk gerado isolado é idêntico ao gerado na área: a parte da
    // vila que cruza a borda aparece igual dos dois lados.
    let center_chunk = ChunkPos::from_world(plan.center.x, plan.center.z);
    let mut world = World::new(seed);
    world.generate_area(center_chunk, 3);
    for dz in -2..=2 {
        for dx in -2..=2 {
            let pos = ChunkPos::new(center_chunk.x + dx, center_chunk.z + dz);
            let isolated = generate_chunk(seed, pos);
            let in_area = world.chunk(pos).unwrap();
            assert_eq!(
                isolated.blocks(),
                in_area.blocks(),
                "costura no chunk {pos:?}"
            );
        }
    }
    // Todo bloco do plano está no mundo gerado (carimbo completo).
    for (pos, block) in &plan.placements {
        assert_eq!(
            world.get_block(*pos),
            *block,
            "bloco do plano diferente no mundo em {pos:?}"
        );
    }
}

#[test]
fn spawn_mais_de_4_casas_sem_colisao_com_golem() {
    // Vila com pelo menos 5 casas: a quinta casa (índice 4) e o
    // golem nascem os dois, sem um bloquear o outro.
    let seed = 20261212u64;
    let plan = plans(seed, 3)
        .into_iter()
        .find(|p| p.houses.len() > 4)
        .expect("vila com mais de 4 casas");
    let reg = ItemRegistry::new();
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    let mut state = VillageState::default();
    let mut mobs: Vec<Mob> = Vec::new();
    let mut chests = HashMap::new();
    let player = Vec3::new(
        plan.center.x as f32,
        plan.center.y as f32 + 1.0,
        plan.center.z as f32,
    );
    let first = activate_villages(seed, &world, &mut state, &mut mobs, &mut chests, player, &reg);
    assert_eq!(first.villagers_spawned, plan.houses.len());
    assert_eq!(first.golems_spawned, 1);
    assert!(state
        .spawned
        .contains(&(plan.region.0, plan.region.1, HOUSE_SPAWN_BASE + 4)));
    assert!(state
        .spawned
        .contains(&(plan.region.0, plan.region.1, GOLEM_SPAWN_INDEX)));
    // Nenhuma chave de casa cai no índice do golem nem no espaço legado.
    for (_, _, index) in &state.spawned {
        assert!(*index >= HOUSE_SPAWN_BASE);
    }
    // Reativar não duplica ninguém.
    let second = activate_villages(seed, &world, &mut state, &mut mobs, &mut chests, player, &reg);
    assert_eq!(second.villagers_spawned, 0);
    assert_eq!(second.golems_spawned, 0);
    assert_eq!(mobs.len(), plan.houses.len() + 1);
}

#[test]
fn migracao_chave_antiga_vai_para_casa_da_profissao() {
    // Save antigo: 4 casas (0–3) + golem (4) já nascidos, moradores
    // mortos (só as chaves). Cada chave migra para a casa da MESMA
    // profissão no layout novo — não para 16+índice cego, que é
    // outra casa em outro lugar.
    let seed = 20261212u64;
    let plan = village_plan(seed, (0, 0)).expect("vila da região (0,0) na seed padrão");
    let mut state = VillageState::default();
    for index in 0..=4u8 {
        state.spawned.insert((0, 0, index));
    }
    let mut mobs: Vec<Mob> = Vec::new();
    // Mundo sem chunk gravado: destino regenera do plano.
    let empty_world = World::new(seed);
    let report = migrate_legacy_village(seed, &empty_world, &mut state, &mut mobs);
    assert_eq!(report.keys_migrated, 5);
    assert_eq!(report.villagers_rehomed, 0);
    // As 4 casas de profissão são as 4 primeiras do plano novo:
    // chaves 16–19, uma por profissão, + golem em 255.
    for house_index in 0..4u8 {
        assert!(
            state.spawned.contains(&(0, 0, HOUSE_SPAWN_BASE + house_index)),
            "casa de profissão {house_index} marcada como nascida"
        );
    }
    assert!(state.spawned.contains(&(0, 0, GOLEM_SPAWN_INDEX)));
    assert_eq!(state.spawned.len(), 5);
    // Idempotente: migrar de novo não muda nada (save novo grava
    // índices >= 16, que a migração não toca — inclusive a casa 4).
    state.spawned.insert((0, 0, HOUSE_SPAWN_BASE + 4));
    let before = state.spawned.clone();
    let again = migrate_legacy_village(seed, &empty_world, &mut state, &mut mobs);
    assert_eq!(again.keys_migrated, 0);
    assert_eq!(state.spawned, before);

    // Ativação com estado legado: casas de profissão e golem não
    // renascem; só as casas genéricas novas nascem.
    let reg = ItemRegistry::new();
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    let mut legacy = VillageState::default();
    for index in 0..=4u8 {
        legacy.spawned.insert((0, 0, index));
    }
    let mut mobs: Vec<Mob> = Vec::new();
    let mut chests = HashMap::new();
    let player = Vec3::new(
        plan.center.x as f32,
        plan.center.y as f32 + 1.0,
        plan.center.z as f32,
    );
    let report = activate_villages(seed, &world, &mut legacy, &mut mobs, &mut chests, player, &reg);
    assert_eq!(report.golems_spawned, 0, "golem antigo não duplica");
    assert_eq!(
        report.villagers_spawned,
        plan.houses.len() - 4,
        "só as casas genéricas novas nascem"
    );
    assert_eq!(mobs.iter().filter(|m| m.kind == MobKind::Golem).count(), 0);
    // Nenhum aldeão novo nasce com profissão duplicada das legadas.
    assert!(mobs.iter().all(|m| m
        .villager
        .map(|data| data.profession.is_none())
        .unwrap_or(true)));
}

/// Fixture criada na base (layout antigo, 4 casas cardinais), seed
/// 20261212, região (0,0): casa legada 0 é a do clérigo, ao norte da
/// praça. Valores conferidos contra o código da base e a sonda do
/// dot (cama legada (54,147,58) regenera AIR no layout novo; a casa
/// nova do clérigo é o índice 0, cama (78,147,68)).
struct LegacyFixture {
    state: VillageState,
    mobs: Vec<Mob>,
}

fn legacy_fixture(plan: &VillagePlan) -> LegacyFixture {
    assert_eq!((plan.center.x, plan.center.z), (53, 75), "centro da fixture");
    assert_eq!(plan.houses[0].profession, Some(Profession::Cleric));
    assert_eq!(plan.houses[0].bed, IVec3::new(78, 147, 68), "cama nova do clérigo");
    let mut state = VillageState::default();
    state.spawned.insert((0, 0, 0)); // chave legada da casa 0
    state.spawned.insert((0, 0, 4)); // chave legada do golem
    // Baú da casa legada já saqueado: não pode reencher o novo.
    state.claimed_chests.insert(IVec3::new(54, 147, 60));
    let mut cleric = Mob::new(
        MobKind::Villager,
        Vec3::new(53.5, 147.0, 59.5),
        3_474_350_214_627_357_683, // ID legado (seed+região+índice 0)
    );
    let mut data = VillagerData::new(
        Some(Profession::Cleric),
        IVec3::new(53, 146, 59), // casa legada (centro do piso)
        IVec3::new(54, 147, 58), // cama legada
        IVec3::new(52, 147, 58), // estação legada (suporte de poções)
        plan.center,
    );
    data.level = 3;
    data.xp = 30;
    data.uses[0] = 2;
    cleric.villager = Some(data);
    cleric.home_center = Some(plan.center);
    let mut golem = Mob::new(
        MobKind::Golem,
        Vec3::new(plan.center.x as f32 + 2.5, plan.center.y as f32 + 1.0, plan.center.z as f32 + 0.5),
        17_339_439_859_109_076_993, // ID legado do golem (índice 4)
    );
    golem.home_center = Some(plan.center);
    LegacyFixture { state, mobs: vec![cleric, golem] }
}

fn save_bytes(world: &World, state: &VillageState, mobs: &[Mob]) -> Vec<u8> {
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    game_to_bytes_extras(
        world,
        None,
        &SaveExtras {
            furnaces: &furnaces,
            chests: &chests,
            button_timers: &buttons,
            enchanting: &enchanting,
            anvils: &anvils,
            tech: None,
            village: Some(VillageSave { state, mobs }),
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        },
    )
}

#[test]
fn save_legado_migra_morador_cama_estacao_intacto_e_editado() {
    // Round trip de save v16 do layout antigo, região (0,0) da seed
    // padrão em duas variantes: sem nenhum chunk editado e com a
    // região parcialmente editada (construção preservada). Depois de
    // carregar e regenerar, toda referência aponta para bloco real,
    // sem duplicar morador nem resetar o comércio.
    let seed = 20261212u64;
    let plan = village_plan(seed, (0, 0)).expect("vila (0,0)");
    let reg = ItemRegistry::new();

    for edited in [false, true] {
        let fixture = legacy_fixture(&plan);
        let mut world = World::new(seed);
        let marker = IVec3::new(54, 150, 58);
        if edited {
            // Região parcialmente editada: chunk da casa legada com a
            // cama antiga e construção do jogador por cima. Só este
            // chunk entra no save; o resto da vila regenera novo.
            world.generate_area(ChunkPos::from_world(54, 58), 0);
            world.set_block(IVec3::new(54, 147, 58), bed_block(false, 0));
            world.set_block(marker, COBBLESTONE);
        }
        let bytes = save_bytes(&world, &fixture.state, &fixture.mobs);
        let mut loaded = game_from_bytes(&bytes).expect("save legado carrega");

        // Migração na leitura: mesmo ID/comércio, referências novas.
        assert_eq!(loaded.village_mobs.len(), 2, "ninguém duplicou nem sumiu");
        let cleric = loaded
            .village_mobs
            .iter()
            .find(|m| m.id == 3_474_350_214_627_357_683)
            .expect("clérigo legado restaurado");
        let data = cleric.villager.expect("dados do clérigo");
        assert_eq!(data.profession, Some(Profession::Cleric));
        assert_eq!((data.level, data.xp, data.uses[0]), (3, 30, 2), "comércio intacto");
        assert_eq!(data.home, plan.houses[0].center, "casa nova do clérigo");
        assert_eq!(data.bed, IVec3::new(78, 147, 68), "cama nova, não a legada");
        assert_eq!(data.workstation, plan.houses[0].workstation.unwrap());
        assert!(loaded.village_state.spawned.contains(&(0, 0, HOUSE_SPAWN_BASE)));
        assert!(loaded.village_state.spawned.contains(&(0, 0, GOLEM_SPAWN_INDEX)));
        assert!(
            loaded.village_state.spawned.iter().all(|(_, _, i)| *i >= HOUSE_SPAWN_BASE),
            "nenhuma chave legada sobrou"
        );
        assert!(
            loaded.village_state.claimed_chests.contains(&plan.houses[0].chest),
            "baú saqueado da casa antiga marca o da nova"
        );

        // Regenera a área: bloco real sob cada referência.
        loaded
            .world
            .generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
        if edited {
            // Construção editada não foi removida pela migração.
            assert!(is_bed(loaded.world.get_block(IVec3::new(54, 147, 58))));
            assert_eq!(loaded.world.get_block(marker), COBBLESTONE);
        } else {
            // O sintoma do bloqueante: cama legada regenera AIR —
            // por isso a referência tinha que migrar junto.
            assert_eq!(loaded.world.get_block(IVec3::new(54, 147, 58)), AIR);
        }
        assert!(is_bed(loaded.world.get_block(data.bed)), "cama real no mundo");
        assert_eq!(loaded.world.get_block(data.workstation), BREWING_STAND);

        // Ativação completa a vila sem duplicar clérigo/golem/saque.
        let mut chests = HashMap::new();
        let player = Vec3::new(
            plan.center.x as f32,
            plan.center.y as f32 + 1.0,
            plan.center.z as f32,
        );
        let report = activate_villages(
            seed,
            &loaded.world,
            &mut loaded.village_state,
            &mut loaded.village_mobs,
            &mut chests,
            player,
            &reg,
        );
        assert_eq!(report.villagers_spawned, plan.houses.len() - 1);
        assert_eq!(report.golems_spawned, 0, "golem legado não duplica");
        assert_eq!(report.chests_filled, plan.chests().len() - 1, "saque não duplica");
        let villagers: Vec<&Mob> = loaded
            .village_mobs
            .iter()
            .filter(|m| m.kind == MobKind::Villager)
            .collect();
        assert_eq!(villagers.len(), plan.houses.len());
        let ids: HashSet<u64> = loaded.village_mobs.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), loaded.village_mobs.len(), "IDs únicos");
        assert_eq!(
            villagers
                .iter()
                .filter(|m| m.villager.and_then(|d| d.profession) == Some(Profession::Cleric))
                .count(),
            1,
            "um clérigo só"
        );
        // Toda cama/estação de todo morador é bloco real regenerado.
        for mob in &villagers {
            let data = mob.villager.unwrap();
            assert!(is_bed(loaded.world.get_block(data.bed)), "cama de {:?}", data.profession);
            if let Some(profession) = data.profession {
                assert_eq!(loaded.world.get_block(data.workstation), profession.workstation());
            }
        }
        // Comércio do migrado funciona na estação nova.
        let cleric = loaded
            .village_mobs
            .iter_mut()
            .find(|m| m.id == 3_474_350_214_627_357_683)
            .unwrap();
        let mut data = cleric.villager.unwrap();
        let mut inv = Inventory::new();
        inv.add(ItemStack::new(&reg, ITEM_ROTTEN_FLESH, 64), &reg);
        let receipt = execute_trade(&mut data, 0, &mut inv, &reg).expect("troca do migrado");
        assert_eq!(receipt.result_item, ITEM_EMERALD);
        assert_eq!(data.uses[0], 3, "usos continuam de onde estavam");
        cleric.villager = Some(data);

        // Segundo round trip: já migrado, nada muda nem duplica.
        let bytes = save_bytes(&loaded.world, &loaded.village_state, &loaded.village_mobs);
        let mut reloaded = game_from_bytes(&bytes).expect("save migrado carrega");
        let cleric = reloaded
            .village_mobs
            .iter()
            .find(|m| m.id == 3_474_350_214_627_357_683)
            .expect("clérigo no segundo round trip");
        assert_eq!(cleric.villager.unwrap().bed, IVec3::new(78, 147, 68));
        reloaded
            .world
            .generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
        let mut chests = HashMap::new();
        let report = activate_villages(
            seed,
            &reloaded.world,
            &mut reloaded.village_state,
            &mut reloaded.village_mobs,
            &mut chests,
            player,
            &reg,
        );
        assert_eq!(report.villagers_spawned, 0);
        assert_eq!(report.golems_spawned, 0);
        assert_eq!(report.chests_filled, 0);
    }
}

#[test]
fn save_legado_destino_editado_preserva_cama_legada_valida() {
    // Caso exato do veto sobre 2d5d670: mesma seed/clérigo da
    // fixture, cama legada (54,147,58) gravada no save e pedregulho
    // de obra do jogador em (78,147,68), a cama pretendida pela casa
    // nova. Realojar pelo plano apontava o clérigo para o
    // pedregulho. O destino tem que ser validado contra o chunk
    // gravado: cama de destino inválida + cama legada válida =
    // preserva a referência legada, sem sobrescrever a obra.
    let seed = 20261212u64;
    let plan = village_plan(seed, (0, 0)).expect("vila (0,0)");
    let reg = ItemRegistry::new();
    let fixture = legacy_fixture(&plan);
    let legacy_bed = IVec3::new(54, 147, 58);
    let destination_bed = IVec3::new(78, 147, 68);
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(legacy_bed.x, legacy_bed.z), 0);
    world.generate_area(ChunkPos::from_world(destination_bed.x, destination_bed.z), 0);
    world.set_block(legacy_bed, bed_block(false, 0));
    world.set_block(destination_bed, COBBLESTONE);
    let bytes = save_bytes(&world, &fixture.state, &fixture.mobs);
    let mut loaded = game_from_bytes(&bytes).expect("save legado carrega");

    assert_eq!(loaded.village_mobs.len(), 2, "ninguém duplicou nem sumiu");
    let cleric = loaded
        .village_mobs
        .iter()
        .find(|m| m.id == 3_474_350_214_627_357_683)
        .expect("clérigo legado restaurado");
    let data = cleric.villager.expect("dados do clérigo");
    assert_eq!(data.profession, Some(Profession::Cleric));
    assert_eq!((data.level, data.xp, data.uses[0]), (3, 30, 2), "comércio intacto");
    assert_eq!(data.bed, legacy_bed, "cama legada válida preservada, não o pedregulho");
    assert_eq!(data.home, IVec3::new(53, 146, 59), "casa legada preservada");
    assert_eq!(
        data.workstation,
        plan.houses[0].workstation.unwrap(),
        "estação nova é válida no chunk gravado/regenerado"
    );
    assert_eq!(cleric.pos, Vec3::new(53.5, 147.0, 59.5), "corpo não teleporta para o destino editado");
    assert!(loaded.village_state.spawned.contains(&(0, 0, HOUSE_SPAWN_BASE)));
    assert!(loaded.village_state.spawned.contains(&(0, 0, GOLEM_SPAWN_INDEX)));
    assert!(loaded.village_state.spawned.iter().all(|(_, _, i)| *i >= HOUSE_SPAWN_BASE));

    // Obra e cama legada intactas; bloco real sob cada referência.
    loaded
        .world
        .generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    assert_eq!(loaded.world.get_block(destination_bed), COBBLESTONE, "obra não sobrescrita");
    assert!(is_bed(loaded.world.get_block(data.bed)), "cama real no mundo");
    assert_eq!(loaded.world.get_block(data.workstation), BREWING_STAND);

    // Ativação completa a vila sem duplicar o clérigo preservado.
    let mut chests = HashMap::new();
    let player = Vec3::new(
        plan.center.x as f32,
        plan.center.y as f32 + 1.0,
        plan.center.z as f32,
    );
    let report = activate_villages(
        seed,
        &loaded.world,
        &mut loaded.village_state,
        &mut loaded.village_mobs,
        &mut chests,
        player,
        &reg,
    );
    assert_eq!(report.villagers_spawned, plan.houses.len() - 1);
    assert_eq!(report.golems_spawned, 0, "golem legado não duplica");
    let villagers: Vec<&Mob> = loaded
        .village_mobs
        .iter()
        .filter(|m| m.kind == MobKind::Villager)
        .collect();
    assert_eq!(villagers.len(), plan.houses.len());
    assert_eq!(
        villagers
            .iter()
            .filter(|m| m.villager.and_then(|d| d.profession) == Some(Profession::Cleric))
            .count(),
        1,
        "um clérigo só"
    );
    for mob in &villagers {
        let data = mob.villager.unwrap();
        assert!(is_bed(loaded.world.get_block(data.bed)), "cama de {:?}", data.profession);
        if let Some(profession) = data.profession {
            assert_eq!(loaded.world.get_block(data.workstation), profession.workstation());
        }
    }

    // Segundo round trip: destino continua editado, referência
    // legada continua preservada, nada renasce.
    let bytes = save_bytes(&loaded.world, &loaded.village_state, &loaded.village_mobs);
    let mut reloaded = game_from_bytes(&bytes).expect("save migrado carrega");
    let cleric = reloaded
        .village_mobs
        .iter()
        .find(|m| m.id == 3_474_350_214_627_357_683)
        .expect("clérigo no segundo round trip");
    assert_eq!(cleric.villager.unwrap().bed, legacy_bed);
    assert_eq!(reloaded.world.get_block(destination_bed), COBBLESTONE);
    reloaded
        .world
        .generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    let mut chests = HashMap::new();
    let report = activate_villages(
        seed,
        &reloaded.world,
        &mut reloaded.village_state,
        &mut reloaded.village_mobs,
        &mut chests,
        player,
        &reg,
    );
    assert_eq!(report.villagers_spawned, 0);
    assert_eq!(report.golems_spawned, 0);
}

#[test]
fn save_legado_destino_e_legado_invalidos_usa_cama_generica_valida() {
    // Destino editado E cama legada já não existe no chunk gravado:
    // realoja numa cama genérica realmente válida (chunk ausente
    // regenera do plano), mantendo a estação da profissão e a obra.
    let seed = 20261212u64;
    let plan = village_plan(seed, (0, 0)).expect("vila (0,0)");
    let reg = ItemRegistry::new();
    let fixture = legacy_fixture(&plan);
    let legacy_bed = IVec3::new(54, 147, 58);
    let destination_bed = IVec3::new(78, 147, 68);
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(legacy_bed.x, legacy_bed.z), 0);
    world.generate_area(ChunkPos::from_world(destination_bed.x, destination_bed.z), 0);
    world.set_block(legacy_bed, AIR);
    world.set_block(destination_bed, COBBLESTONE);
    let bytes = save_bytes(&world, &fixture.state, &fixture.mobs);
    let mut loaded = game_from_bytes(&bytes).expect("save legado carrega");

    let cleric = loaded
        .village_mobs
        .iter()
        .find(|m| m.id == 3_474_350_214_627_357_683)
        .expect("clérigo legado restaurado");
    let data = cleric.villager.expect("dados do clérigo");
    assert_eq!(data.profession, Some(Profession::Cleric));
    assert_eq!((data.level, data.xp, data.uses[0]), (3, 30, 2), "comércio intacto");
    assert_ne!(data.bed, destination_bed, "não aponta para o pedregulho");
    assert_ne!(data.bed, legacy_bed, "não aponta para a cama legada sumida");
    let house = plan
        .houses
        .iter()
        .find(|house| house.beds.contains(&data.bed))
        .expect("cama de destino está no plano");
    assert!(house.profession.is_none(), "cama genérica, já que a da profissão foi editada");
    assert_eq!(data.home, house.center);
    assert_eq!(data.workstation, plan.houses[0].workstation.unwrap());

    loaded
        .world
        .generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    assert_eq!(loaded.world.get_block(destination_bed), COBBLESTONE, "obra não sobrescrita");
    assert!(is_bed(loaded.world.get_block(data.bed)), "cama real no mundo");
    assert_eq!(loaded.world.get_block(data.workstation), BREWING_STAND);

    // Sem duplicar: casa da profissão e casa genérica ocupada já
    // estão marcadas; o resto da vila nasce uma vez só.
    let mut chests = HashMap::new();
    let player = Vec3::new(
        plan.center.x as f32,
        plan.center.y as f32 + 1.0,
        plan.center.z as f32,
    );
    let report = activate_villages(
        seed,
        &loaded.world,
        &mut loaded.village_state,
        &mut loaded.village_mobs,
        &mut chests,
        player,
        &reg,
    );
    assert_eq!(report.villagers_spawned, plan.houses.len() - 2);
    assert_eq!(report.golems_spawned, 0);
    let villagers: Vec<&Mob> = loaded
        .village_mobs
        .iter()
        .filter(|m| m.kind == MobKind::Villager)
        .collect();
    assert_eq!(villagers.len(), plan.houses.len() - 1);
    assert_eq!(
        villagers
            .iter()
            .filter(|m| m.villager.and_then(|d| d.profession) == Some(Profession::Cleric))
            .count(),
        1,
        "um clérigo só"
    );
    let beds: HashSet<IVec3> = villagers.iter().map(|m| m.villager.unwrap().bed).collect();
    assert_eq!(beds.len(), villagers.len(), "nenhuma cama com dois donos");
    for mob in &villagers {
        let data = mob.villager.unwrap();
        assert!(is_bed(loaded.world.get_block(data.bed)), "cama de {:?}", data.profession);
    }
}

#[test]
fn save_legado_estacao_destino_editada_preserva_estacao_legada_valida() {
    // Simétrico ao caso da cama: cama nova válida, mas a estação de
    // destino virou pedregulho no chunk gravado e a estação legada
    // ainda existe. Realoja a cama e preserva a estação legada real.
    let seed = 20261212u64;
    let plan = village_plan(seed, (0, 0)).expect("vila (0,0)");
    let fixture = legacy_fixture(&plan);
    let legacy_bed = IVec3::new(54, 147, 58);
    let legacy_workstation = IVec3::new(52, 147, 58);
    let destination_workstation = plan.houses[0].workstation.unwrap();
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    world.set_block(legacy_bed, bed_block(false, 0));
    world.set_block(legacy_workstation, BREWING_STAND);
    world.set_block(destination_workstation, COBBLESTONE);
    let bytes = save_bytes(&world, &fixture.state, &fixture.mobs);
    let loaded = game_from_bytes(&bytes).expect("save legado carrega");

    let cleric = loaded
        .village_mobs
        .iter()
        .find(|m| m.id == 3_474_350_214_627_357_683)
        .expect("clérigo legado restaurado");
    let data = cleric.villager.expect("dados do clérigo");
    assert_eq!(data.bed, IVec3::new(78, 147, 68), "cama nova válida é usada");
    assert_eq!(data.home, plan.houses[0].center);
    assert_eq!(data.workstation, legacy_workstation, "estação legada válida preservada");
    assert_eq!((data.level, data.xp, data.uses[0]), (3, 30, 2), "comércio intacto");
    assert_eq!(
        loaded.world.get_block(destination_workstation),
        COBBLESTONE,
        "obra não sobrescrita"
    );
    assert!(is_bed(loaded.world.get_block(data.bed)), "cama real no mundo");
    assert_eq!(loaded.world.get_block(data.workstation), BREWING_STAND);
    assert!(is_bed(loaded.world.get_block(legacy_bed)), "cama legada não removida");
}

#[test]
fn save_legado_sem_destino_valido_nao_inventa_cama_nem_sobrescreve() {
    // Todas as camas do plano editadas e a legada sumida: não há
    // cama compatível. A migração não inventa cama, não aponta para
    // pedregulho e não sobrescreve obra — casa/cama/corpo legados
    // ficam como estão (a estação do plano, válida, é adotada) e as
    // chaves migram, sem duplicar ninguém.
    let seed = 20261212u64;
    let plan = village_plan(seed, (0, 0)).expect("vila (0,0)");
    let fixture = legacy_fixture(&plan);
    let legacy_bed = IVec3::new(54, 147, 58);
    let legacy_workstation = IVec3::new(52, 147, 58);
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    for house in &plan.houses {
        for bed in &house.beds {
            world.set_block(*bed, COBBLESTONE);
        }
    }
    world.set_block(legacy_bed, AIR);
    world.set_block(legacy_workstation, AIR);
    let bytes = save_bytes(&world, &fixture.state, &fixture.mobs);
    let loaded = game_from_bytes(&bytes).expect("save legado carrega");

    assert_eq!(loaded.village_mobs.len(), 2, "ninguém duplicou nem sumiu");
    let cleric = loaded
        .village_mobs
        .iter()
        .find(|m| m.id == 3_474_350_214_627_357_683)
        .expect("clérigo legado restaurado");
    let data = cleric.villager.expect("dados do clérigo");
    assert_eq!(data.bed, legacy_bed, "sem cama válida, referência legada fica");
    assert_eq!(data.home, IVec3::new(53, 146, 59));
    assert_eq!(
        data.workstation,
        plan.houses[0].workstation.unwrap(),
        "estação válida do plano é adotada mesmo sem cama"
    );
    assert_eq!(loaded.world.get_block(data.workstation), BREWING_STAND);
    assert_eq!(cleric.pos, Vec3::new(53.5, 147.0, 59.5), "corpo não teleporta");
    assert_eq!((data.level, data.xp, data.uses[0]), (3, 30, 2), "comércio intacto");
    assert!(loaded.village_state.spawned.contains(&(0, 0, HOUSE_SPAWN_BASE)));
    assert!(loaded.village_state.spawned.iter().all(|(_, _, i)| *i >= HOUSE_SPAWN_BASE));
    for house in &plan.houses {
        for bed in &house.beds {
            assert_eq!(loaded.world.get_block(*bed), COBBLESTONE, "obra em {bed:?} intacta");
        }
    }

    // Segundo round trip estável: continua sem inventar destino.
    let bytes = save_bytes(&loaded.world, &loaded.village_state, &loaded.village_mobs);
    let reloaded = game_from_bytes(&bytes).expect("save carrega de novo");
    let cleric = reloaded
        .village_mobs
        .iter()
        .find(|m| m.id == 3_474_350_214_627_357_683)
        .expect("clérigo no segundo round trip");
    assert_eq!(cleric.villager.unwrap().bed, legacy_bed);
    assert_eq!(reloaded.village_mobs.len(), 2);
}
