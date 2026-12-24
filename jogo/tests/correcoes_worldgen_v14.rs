//! Correções pós-teste do David (2026-12-13): terreno sem coerência
//! (buraco/fenda de paredes verticais, vila dentro de fenda, lago com
//! xadrez de luz), rio sem fluxo com água flutuando/escalonada e
//! minério em quantidade absurda nas paredes da caverna.
//!
//! Causas provadas aqui:
//! 1. A várzea do rio terminava em parede vertical: fora da várzea
//!    valia o relevo base cru, então rio abaixo do terreno gerava
//!    salto de até 15 blocos em 1 coluna na borda da várzea (todos os
//!    saltos >= 6 medidos estavam ali). Idem margem de lago com
//!    blend fixo de 8. Vila aceitava desnível 11 amostrado em +-24,
//!    mas o raio real (34) chegava a 13 e o achatamento limpava só
//!    5-9 acima do piso.
//! 2. Água de rio/lago nascia como fonte sem contenção (superfície
//!    acima da margem vizinha) e cachoeira preenchia até nível+4:
//!    cubos translúcidos flutuando, sem tick de fluido para escorrer.
//! 3. Chance de veio por célula 2x2x2 fazia ~7,7% de toda a
//!    pedra/ardósia ser minério.
//! 4. Resíduo da parede reta: lago grande (influência até 70 do
//!    centro) e segmento longo de emissário não eram guardados no
//!    tile vizinho (margem fixa de 56 / teste só nos extremos), e a
//!    escavação sumia de um lado da fronteira do tile de 64. E o
//!    xadrez do lago era o especular do shader (ondas de período ~3
//!    com pow 64 = grade de pontos), não luz/AO do meshing.

use jogo_voxel::block::{
    COAL_ORE, COPPER_ORE, DEEPSLATE, DEEPSLATE_COAL_ORE, DEEPSLATE_COPPER_ORE,
    DEEPSLATE_DIAMOND_ORE, DEEPSLATE_EMERALD_ORE, DEEPSLATE_GOLD_ORE,
    DEEPSLATE_IRON_ORE, DEEPSLATE_LAPIS_ORE, DEEPSLATE_REDSTONE_ORE,
    DIAMOND_ORE, EMERALD_ORE, GOLD_ORE, IRON_ORE, LAPIS_ORE, REDSTONE_ORE,
    STONE, WATER, WATER_FALLING,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::generation::{generate_chunk, terrain_height, SEA_LEVEL};
use jogo_voxel::village::{village_center, VILLAGE_RADIUS};

const SEEDS: [u64; 5] = [20261212, 1, 42, 12345, 987654321];

#[test]
fn terreno_sem_parede_vertical_na_borda_da_varzea() {
    // Nenhum salto de altura > 3 entre colunas vizinhas numa área
    // ampla de várias seeds (antes: até 15, sempre na borda da
    // várzea/margem de lago).
    for seed in SEEDS {
        let mut max_jump = 0;
        let mut worst = (0, 0);
        for z in -600..600 {
            for x in -600..600 {
                let h = terrain_height(seed, x, z);
                for (dx, dz) in [(1, 0), (0, 1)] {
                    let jump = (h - terrain_height(seed, x + dx, z + dz)).abs();
                    if jump > max_jump {
                        max_jump = jump;
                        worst = (x, z);
                    }
                }
            }
        }
        assert!(
            max_jump <= 3,
            "seed {seed}: salto de {max_jump} em {worst:?} (parede vertical)"
        );
    }
}

#[test]
fn sem_parede_na_fronteira_do_tile_de_rio() {
    // A escavacao de rio/lago e consultada pelo tile de 64 da coluna:
    // lago grande (raio ate 30, influencia ate 70 do centro) com o
    // centro fora da margem fixa antiga (56) nao era guardado no tile
    // vizinho, e a margem escavada terminava em parede vertical reta
    // na fronteira do tile. Idem segmento longo de emissario com os
    // dois extremos fora da margem. Salto atraves da fronteira tem
    // que ser o mesmo de qualquer coluna vizinha.
    for seed in SEEDS {
        for boundary in (-640..=640).step_by(64) {
            for t in -640..640 {
                let jump_x =
                    (terrain_height(seed, boundary - 1, t) - terrain_height(seed, boundary, t))
                        .abs();
                assert!(
                    jump_x <= 3,
                    "seed {seed}: salto {jump_x} na fronteira x={boundary} z={t}"
                );
                let jump_z =
                    (terrain_height(seed, t, boundary - 1) - terrain_height(seed, t, boundary))
                        .abs();
                assert!(
                    jump_z <= 3,
                    "seed {seed}: salto {jump_z} na fronteira z={boundary} x={t}"
                );
            }
        }
    }
}

#[test]
fn especular_da_agua_sem_grade_regular() {
    // O "xadrez de luz" do lago era o especular do shader: duas ondas
    // senoidais de frequencia ~2,1/1,8 rad/bloco (periodo ~3) com
    // pow 64 desenhavam grade regular de pontos brilhantes. A
    // correcao soma ondas largas incomensuraveis; este teste guarda
    // contra a volta das frequencias curtas no bloco da agua.
    let shader = jogo_voxel::shaders::world_shader();
    let water = shader
        .split("Brilho do sol na agua")
        .nth(1)
        .expect("bloco especular da agua existe");
    let water = &water[..water.find("let dist").unwrap_or(water.len())];
    assert!(
        water.contains("0.83") && water.contains("0.31"),
        "ondas largas incomensuraveis do especular sumiram"
    );
    assert!(
        !water.contains("* 2.1") && !water.contains("* 1.8"),
        "frequencia curta antiga voltou: grade de pontos no lago"
    );
}

#[test]
fn vila_nao_nasce_em_fenda() {
    // Toda vila aceita tem desnível contido no raio inteiro dela.
    let mut found = 0;
    for seed in SEEDS {
        for rz in -3..3 {
            for rx in -3..3 {
                let Some(center) = village_center(seed, (rx, rz)) else {
                    continue;
                };
                found += 1;
                let (mut min_h, mut max_h) = (i32::MAX, i32::MIN);
                for dz in -VILLAGE_RADIUS..=VILLAGE_RADIUS {
                    for dx in -VILLAGE_RADIUS..=VILLAGE_RADIUS {
                        if dx * dx + dz * dz > VILLAGE_RADIUS * VILLAGE_RADIUS {
                            continue;
                        }
                        let h = terrain_height(seed, center.x + dx, center.z + dz);
                        min_h = min_h.min(h);
                        max_h = max_h.max(h);
                    }
                }
                assert!(
                    max_h - min_h <= 10,
                    "vila seed {seed} em ({},{}): desnível {} no raio {}",
                    center.x,
                    center.z,
                    max_h - min_h,
                    VILLAGE_RADIUS
                );
            }
        }
    }
    assert!(found >= 3, "vilas continuam existindo: {found}");
}

#[test]
fn agua_de_superficie_contida_sem_flutuar() {
    // Água de superfície (topo acima do mar - 2, com ar acima) nunca
    // fica exposta sobre queda de 3+ blocos ao lado, e nunca tem ar
    // embaixo: rio desce em degraus contidos, não em cubos flutuando.
    let mut surface_water = 0usize;
    for seed in SEEDS {
        let mut chunks = std::collections::HashMap::new();
        for cz in -5..5 {
            for cx in -5..5 {
                chunks.insert((cx, cz), generate_chunk(seed, ChunkPos::new(cx, cz)));
            }
        }
        let get = |x: i32, y: i32, z: i32| {
            if !(0..256).contains(&y) {
                return jogo_voxel::block::AIR;
            }
            match chunks.get(&(x.div_euclid(16), z.div_euclid(16))) {
                Some(c) => c.get(x.rem_euclid(16), y, z.rem_euclid(16)),
                None => jogo_voxel::block::AIR,
            }
        };
        for cz in -4..4 {
            for cx in -4..4 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                        for y in (SEA_LEVEL - 2)..256 {
                            let id = get(x, y, z);
                            if id != WATER && id != WATER_FALLING {
                                continue;
                            }
                            assert!(
                                !get(x, y - 1, z).is_air(),
                                "água flutuando (ar embaixo) seed {seed} em ({x},{y},{z})"
                            );
                            if !get(x, y + 1, z).is_air() {
                                continue;
                            }
                            surface_water += 1;
                            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                                let exposed_over_drop = get(x + dx, y, z + dz).is_air()
                                    && get(x + dx, y - 1, z + dz).is_air()
                                    && get(x + dx, y - 2, z + dz).is_air();
                                assert!(
                                    !exposed_over_drop,
                                    "superfície de água exposta sobre queda seed {seed} em ({x},{y},{z}) vizinho ({},{},{}) ids {} {} {}",
                                    x + dx, y, z + dz,
                                    get(x + dx, y, z + dz).0,
                                    get(x + dx, y - 1, z + dz).0,
                                    get(x + dx, y - 2, z + dz).0
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(surface_water > 1000, "amostra de água de superfície: {surface_water}");
}

#[test]
fn minerio_em_fracao_classica_da_rocha() {
    // Fração total de minério na pedra/ardósia gerada fica na ordem
    // do clássico (~1-2%), não nos ~7,7% de antes; nenhum tipo
    // sozinho passa de 0,6%.
    let ores = [
        COAL_ORE, COPPER_ORE, IRON_ORE, GOLD_ORE, LAPIS_ORE, REDSTONE_ORE,
        DIAMOND_ORE, EMERALD_ORE, DEEPSLATE_COAL_ORE, DEEPSLATE_COPPER_ORE,
        DEEPSLATE_IRON_ORE, DEEPSLATE_GOLD_ORE, DEEPSLATE_LAPIS_ORE,
        DEEPSLATE_REDSTONE_ORE, DEEPSLATE_DIAMOND_ORE, DEEPSLATE_EMERALD_ORE,
    ];
    let mut rock = 0usize;
    let mut per_ore = std::collections::HashMap::new();
    for seed in SEEDS {
        for cz in -5..5 {
            for cx in -5..5 {
                let chunk = generate_chunk(seed, ChunkPos::new(cx, cz));
                for lz in 0..16 {
                    for lx in 0..16 {
                        for y in 0..256 {
                            let id = chunk.get(lx, y, lz);
                            if id == STONE || id == DEEPSLATE {
                                rock += 1;
                            } else if ores.contains(&id) {
                                *per_ore.entry(id.0).or_insert(0usize) += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    let total_ore: usize = per_ore.values().sum();
    let fraction = total_ore as f64 / (rock + total_ore) as f64;
    assert!(
        fraction < 0.025,
        "minério é {:.2}% da rocha (antes ~7,7%)",
        fraction * 100.0
    );
    assert!(fraction > 0.003, "minério sumiu do mundo: {:.3}%", fraction * 100.0);
    for (id, count) in &per_ore {
        let f = *count as f64 / (rock + total_ore) as f64;
        assert!(f < 0.006, "minério id {id} é {:.3}% da rocha", f * 100.0);
    }
}
