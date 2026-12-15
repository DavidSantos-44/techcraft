//! Testes da v13 (vilas e estruturas mais ricas): cerca/portão no
//! curral e na plantação, lanternas, mercado, casas variadas por
//! profissão e estilo por bioma, POIs reserváveis e rotina usando POI.

use std::collections::HashMap;

use jogo_voxel::biome::Biome;
use jogo_voxel::block::{
    gate_info, is_lantern, is_trapdoor, BlockId, CHEST, COBBLESTONE_WALL, LANTERN,
    LANTERN_HANGING, OAK_FENCE, SANDSTONE, SPRUCE_LOG, WOOL,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{update_mobs, Mob, MobKind};
use jogo_voxel::village::{
    village_plan, Poi, PoiBook, PoiKind, Profession, VillagerData, VillagePlan, VillageStyle,
};
use jogo_voxel::world::World;

const SEED: u64 = 20261212;

fn find_plan() -> VillagePlan {
    // Áreas de quadrante são opcionais no layout novo: procura uma
    // vila com plantação, curral e mercado para os testes da v13.
    for seed in [SEED, 1, 7, 42, 999, 12345] {
        for rz in -6..=6 {
            for rx in -6..=6 {
                if let Some(plan) = village_plan(seed, (rx, rz)) {
                    if plan.poi(PoiKind::Farm).is_some()
                        && plan.poi(PoiKind::Pen).is_some()
                        && plan.poi(PoiKind::Market).is_some()
                    {
                        return plan;
                    }
                }
            }
        }
    }
    panic!("nenhuma vila completa perto do spawn");
}

fn block_map(plan: &VillagePlan) -> HashMap<IVec3, BlockId> {
    plan.placements.iter().copied().collect()
}

#[test]
fn curral_plantacao_cercados_com_portao_e_lanternas() {
    let plan = find_plan();
    let map = block_map(&plan);
    let blocks: Vec<BlockId> = plan.placements.iter().map(|(_, b)| *b).collect();

    // Blocos da v12 presentes na vila: cerca, portão, muro, alçapão,
    // lanterna em pé e pendurada.
    assert!(blocks.contains(&OAK_FENCE), "cerca");
    assert!(blocks.iter().any(|b| gate_info(*b).is_some()), "portão");
    assert!(blocks.contains(&COBBLESTONE_WALL), "muro");
    assert!(blocks.iter().any(|b| is_trapdoor(*b)), "alçapão");
    assert!(blocks.contains(&LANTERN), "lanterna em pé");
    assert!(blocks.contains(&LANTERN_HANGING), "lanterna pendurada");
    assert!(blocks.contains(&WOOL), "toldo do mercado");

    // Perímetro fechado da plantação e do curral: toda célula da
    // borda tem cerca ou portão fechado (animal não vaza, aldeão
    // entra pelo portão).
    for kind in [PoiKind::Farm, PoiKind::Pen] {
        let poi = plan.poi(kind).expect("POI existe");
        let (cx, cz, y) = (poi.pos.x, poi.pos.z, poi.pos.y);
        let mut gates = 0;
        for dz in -4i32..=4 {
            for dx in -5i32..=5 {
                if dx.abs() != 5 && dz.abs() != 4 {
                    continue;
                }
                let block = map
                    .get(&IVec3::new(cx + dx, y, cz + dz))
                    .copied()
                    .unwrap_or(BlockId(0));
                assert!(
                    block == OAK_FENCE || gate_info(block).map(|(open, _)| !open).unwrap_or(false),
                    "{kind:?} aberto em ({dx},{dz}): {block:?}"
                );
                if gate_info(block).is_some() {
                    gates += 1;
                }
            }
        }
        assert_eq!(gates, 1, "{kind:?} com exatamente um portão");
        // Lanternas nos cantos, sobre a cerca.
        for (dx, dz) in [(-5, -4), (5, -4), (-5, 4), (5, 4)] {
            assert_eq!(
                map.get(&IVec3::new(cx + dx, y + 1, cz + dz)).copied(),
                Some(LANTERN),
                "lanterna no canto de {kind:?}"
            );
        }
    }

    // Baús: casas + áreas com baú (plantação/mercado), todos no plano.
    assert!(plan.chests().len() >= plan.houses.len() + 2);
    for chest in plan.chests() {
        assert_eq!(map.get(&chest).copied(), Some(CHEST));
    }
}

#[test]
fn casas_variadas_por_profissao() {
    let plan = find_plan();
    let map = block_map(&plan);
    let house =
        |p: Profession| plan.houses.iter().find(|h| h.profession == Some(p)).unwrap();

    // Ferreiro: casa larga (7) com chaminé de pedregulho acima do
    // telhado e bigorna fora.
    let smith = house(Profession::Smith);
    let chimney_top = plan
        .placements
        .iter()
        .filter(|(pos, b)| {
            *b == COBBLESTONE_WALL
                && (pos.x - smith.center.x).abs() <= 4
                && (pos.z - smith.center.z).abs() <= 4
                && pos.y > smith.center.y + 5
        })
        .count();
    assert!(chimney_top >= 1, "chaminé do ferreiro");
    assert!(
        plan.placements.iter().any(|(pos, b)| {
            *b == jogo_voxel::block::ANVIL
                && (pos.x - smith.center.x).abs() <= 5
                && (pos.z - smith.center.z).abs() <= 5
        }),
        "bigorna fora da ferraria"
    );

    // Bibliotecário: parede alta e estantes dentro.
    let librarian = house(Profession::Librarian);
    let shelves = plan
        .placements
        .iter()
        .filter(|(pos, b)| {
            *b == jogo_voxel::block::BOOKSHELF
                && (pos.x - librarian.center.x).abs() <= 2
                && (pos.z - librarian.center.z).abs() <= 2
        })
        .count();
    assert!(shelves >= 3, "estantes da biblioteca: {shelves}");
    assert_eq!(
        map.get(&IVec3::new(
            librarian.center.x,
            librarian.center.y + 4,
            librarian.center.z
        ))
        .copied(),
        Some(LANTERN_HANGING),
        "lanterna pendurada na biblioteca alta"
    );

    // Toda casa tem lanterna ao lado da porta.
    for h in &plan.houses {
        let lanterns = plan
            .placements
            .iter()
            .filter(|(pos, b)| {
                is_lantern(*b)
                    && (pos.x - h.center.x).abs() <= 4
                    && (pos.z - h.center.z).abs() <= 4
            })
            .count();
        assert!(lanterns >= 1, "casa {:?} sem lanterna", h.profession);
    }
}

#[test]
fn estilo_por_bioma() {
    assert_eq!(VillageStyle::from_biome(Biome::Desert), VillageStyle::Arenito);
    assert_eq!(VillageStyle::from_biome(Biome::SnowyTaiga), VillageStyle::Pinheiro);
    assert_eq!(VillageStyle::from_biome(Biome::Savanna), VillageStyle::Acacia);
    assert_eq!(VillageStyle::from_biome(Biome::Jungle), VillageStyle::Selva);
    assert_eq!(VillageStyle::from_biome(Biome::Plains), VillageStyle::Carvalho);

    // Varre regiões de várias seeds: toda vila encontrada usa o
    // estilo do bioma do centro, e vila de deserto é de arenito.
    let mut seen_styles = Vec::new();
    for seed in [1u64, 7, 42, 20261212, 999] {
        for rz in -8..8 {
            for rx in -8..8 {
                if let Some(plan) = village_plan(seed, (rx, rz)) {
                    let biome = jogo_voxel::biome::biome_at(seed, plan.center.x, plan.center.z);
                    assert_eq!(plan.style, VillageStyle::from_biome(biome));
                    if plan.style == VillageStyle::Arenito {
                        assert!(
                            plan.placements.iter().any(|(_, b)| *b == SANDSTONE),
                            "vila do deserto sem arenito"
                        );
                    }
                    if plan.style == VillageStyle::Pinheiro {
                        assert!(
                            plan.placements.iter().any(|(_, b)| *b == SPRUCE_LOG),
                            "vila da taiga sem pinheiro"
                        );
                    }
                    if !seen_styles.contains(&plan.style) {
                        seen_styles.push(plan.style);
                    }
                }
            }
        }
    }
    println!("estilos vistos: {seen_styles:?}");
    assert!(seen_styles.len() >= 2, "pelo menos dois estilos no mundo");
}

#[test]
fn pois_da_vila_completos() {
    let plan = find_plan();
    for kind in [
        PoiKind::Meeting,
        PoiKind::Farm,
        PoiKind::Pen,
        PoiKind::Market,
    ] {
        assert!(plan.poi(kind).is_some(), "falta POI {kind:?}");
    }
    assert_eq!(
        plan.pois.iter().filter(|p| p.kind == PoiKind::Bed).count(),
        plan.houses.iter().map(|h| h.beds.len()).sum::<usize>()
    );
    assert_eq!(
        plan.pois
            .iter()
            .filter(|p| p.kind == PoiKind::Workstation)
            .count(),
        4
    );
    // POI de cama/estação aponta para o bloco real da casa.
    let map = block_map(&plan);
    for house in &plan.houses {
        assert!(plan.pois.contains(&Poi { kind: PoiKind::Bed, pos: house.bed }));
        if let (Some(ws), Some(profession)) = (house.workstation, house.profession) {
            assert_eq!(map.get(&ws).copied(), Some(profession.workstation()));
        }
    }
}

#[test]
fn reserva_de_poi_capacidade_expiracao_e_dono() {
    let mut book = PoiBook::new();
    let farm = Poi { kind: PoiKind::Farm, pos: IVec3::new(10, 64, 10) };
    // Capacidade da plantação = 2.
    assert!(book.claim(farm, 1, 0.0, 30.0));
    assert!(book.claim(farm, 2, 0.0, 30.0));
    assert!(!book.claim(farm, 3, 0.0, 30.0), "terceiro não entra");
    // Renovar a própria reserva não consome vaga nova.
    assert!(book.claim(farm, 1, 10.0, 30.0));
    assert_eq!(book.owners(farm, 10.0).len(), 2);
    // Liberar abre vaga.
    book.release(2);
    assert!(book.claim(farm, 3, 10.0, 30.0));
    // Expiração libera todo mundo.
    assert!(book.owners(farm, 100.0).is_empty());
    assert!(book.claim(farm, 9, 100.0, 30.0));
    // Cama é de um só.
    let bed = Poi { kind: PoiKind::Bed, pos: IVec3::new(0, 64, 0) };
    assert!(book.claim(bed, 1, 0.0, 30.0));
    assert!(!book.claim(bed, 2, 0.0, 30.0));
}

#[test]
fn rotina_reserva_poi_e_reune_na_praca_ao_entardecer() {
    // Mundo plano com chão, aldeões perto do centro da vila.
    let mut world = World::new(99);
    world.generate_area(jogo_voxel::chunk::ChunkPos::new(0, 0), 2);
    let center = IVec3::new(8, 80, 8);
    let mut mobs: Vec<Mob> = Vec::new();
    for i in 0..4u64 {
        let pos = Vec3::new(8.5 + i as f32, 81.0, 8.5);
        let mut mob = Mob::new(MobKind::Villager, pos, 100 + i);
        mob.id = 100 + i;
        mob.villager = Some(VillagerData::new(
            Some(Profession::ALL[i as usize]),
            center,
            center,
            center,
            center,
        ));
        mobs.push(mob);
    }
    // Entardecer (sol baixo, ainda dia): reunião na praça.
    for _ in 0..200 {
        update_mobs(&mut mobs, &world, Vec3::new(8.5, 81.0, 20.5), true, 0.10, 0.05);
    }
    let meeting = mobs
        .iter()
        .filter(|m| m.villager.and_then(|v| v.poi).map(|p| p.kind) == Some(PoiKind::Meeting))
        .count();
    assert!(meeting >= 1, "ninguém reservou a praça ao entardecer");
    // Capacidade da praça respeitada.
    assert!(meeting <= PoiKind::Meeting.capacity());
}
