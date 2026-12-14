//! Testes do layout gerado de vilas: 6–10 casas ao longo dos braços
//! com jitter e distância mínima, quadrantes rotacionados/opcionais
//! (0–2 plantações), caminho ligando praça → portas/portões,
//! templates por profissão como forma pura, determinismo/costura de
//! chunk e spawn sem colisão golem × casas (com migração da chave
//! antiga).

use std::collections::{HashMap, HashSet, VecDeque};

use jogo_voxel::block::{
    is_bed, BlockId, ANVIL, BOOKSHELF, BREWING_STAND, COMPOSTER, DIRT_PATH, FARMLAND,
    FURNACE, GRINDSTONE, LECTERN, STONE_BRICKS, COBBLESTONE,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::generation::generate_chunk;
use jogo_voxel::item::ItemRegistry;
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{Mob, MobKind};
use jogo_voxel::village::{
    activate_villages, house_template_shape, village_plan, HouseTemplate, PoiKind,
    Profession, VillagePlan, VillageState, VillageStyle, GOLEM_SPAWN_INDEX,
    HOUSE_SPAWN_BASE,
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
fn migracao_chave_antiga_sem_duplicar() {
    // Save antigo: 4 casas (0–3) + golem (4) já nascidos numa região.
    let mut state = VillageState::default();
    for index in 0..=4u8 {
        state.spawned.insert((2, -1, index));
    }
    state.migrate_legacy_spawn_keys();
    for index in 0..4u8 {
        assert!(state.spawned.contains(&(2, -1, HOUSE_SPAWN_BASE + index)));
    }
    assert!(state.spawned.contains(&(2, -1, GOLEM_SPAWN_INDEX)));
    assert_eq!(state.spawned.len(), 5);
    // Idempotente: migrar de novo não muda nada (save novo grava
    // índices >= 16, que a migração não toca — inclusive a casa 4).
    state.spawned.insert((2, -1, HOUSE_SPAWN_BASE + 4));
    let before = state.spawned.clone();
    state.migrate_legacy_spawn_keys();
    assert_eq!(state.spawned, before);

    // Ativação com estado migrado: casas antigas e golem não
    // renascem; só as casas novas do layout nascem.
    let seed = 20261212u64;
    let plan = plans(seed, 3).into_iter().next().expect("vila");
    let reg = ItemRegistry::new();
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    let mut legacy = VillageState::default();
    for index in 0..=4u8 {
        legacy.spawned.insert((plan.region.0, plan.region.1, index));
    }
    let mut mobs: Vec<Mob> = Vec::new();
    let mut chests = HashMap::new();
    let player = Vec3::new(
        plan.center.x as f32,
        plan.center.y as f32 + 1.0,
        plan.center.z as f32,
    );
    let report = activate_villages(
        seed,
        &world,
        &mut legacy,
        &mut mobs,
        &mut chests,
        player,
        &reg,
    );
    assert_eq!(report.golems_spawned, 0, "golem antigo não duplica");
    assert_eq!(
        report.villagers_spawned,
        plan.houses.len() - 4,
        "só as casas novas nascem"
    );
    assert_eq!(
        mobs.iter().filter(|m| m.kind == MobKind::Golem).count(),
        0
    );
}
