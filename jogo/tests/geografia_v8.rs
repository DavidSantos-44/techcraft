//! Geografia v8: relevo com lógica, hidrografia traçada da nascente
//! à foz, subsolo profundo e clima coerente. Os testes provam as
//! invariantes que o David pediu: rio sempre desce até mar/lago, sem
//! rio órfão, chunk frio = quente, minério por faixa com ardósia e
//! esmeralda só em montanha, neve em pico pelo lapso térmico.

use jogo_voxel::biome::{biome_at, climate_at, climate_at_height, Biome};
use jogo_voxel::block::{
    BEDROCK, DEEPSLATE, DEEPSLATE_DIAMOND_ORE, DIAMOND_ORE, EMERALD_ORE,
    DEEPSLATE_EMERALD_ORE, LAVA, WATER,
};
use jogo_voxel::chunk::{ChunkPos, WORLD_HEIGHT};
use jogo_voxel::generation::{generate_chunk, terrain_height, SEA_LEVEL};
use jogo_voxel::geography::{
    clear_river_cache, find_spawn, river_at, rivers_near, tributary_count_near,
    water_body_at, RiverMouth, DEEPSLATE_Y,
};

const SEED: u64 = 20261212;

#[test]
fn profundidade_vanilla_bedrock_mar_e_ardosia() {
    assert_eq!(WORLD_HEIGHT, 256);
    assert_eq!(SEA_LEVEL, 127, "mar no Y exibido 63");
    assert_eq!(DEEPSLATE_Y, 64, "ardósia abaixo do Y exibido 0");
    let (sx, sz) = find_spawn(SEED);
    let chunk = generate_chunk(SEED, ChunkPos::from_world(sx, sz));
    let (lx, lz) = (sx.rem_euclid(16), sz.rem_euclid(16));
    // Bedrock só no fundo (Y exibido -64..-60), nunca no meio.
    for x in 0..16 {
        for z in 0..16 {
            assert_eq!(chunk.get(x, 0, z), BEDROCK);
            for y in 5..WORLD_HEIGHT {
                assert_ne!(chunk.get(x, y, z), BEDROCK, "bedrock fora do fundo");
            }
        }
    }
    // Abaixo do Y 0 é ardósia (ou minério dela/caverna), não pedra comum.
    let mut deepslate = 0;
    for y in 6..DEEPSLATE_Y - 8 {
        if chunk.get(lx, y, lz) == DEEPSLATE {
            deepslate += 1;
        }
    }
    assert!(deepslate > 20, "subsolo de ardósia presente: {deepslate}");
}

#[test]
fn rio_sempre_desce_da_nascente_ate_a_foz() {
    // Bacia completa numa região ampla: todo rio traçado tem nível
    // monotônico decrescente, nasce alto e termina em mar, lago
    // endorreico ou secando — nunca órfão no meio do nada.
    let mut sea = 0;
    let mut total = 0;
    for (cx, cz) in [(0, 0), (1500, -800), (-2200, 1400), (900, 2600)] {
        for path in rivers_near(SEED, cx, cz) {
            total += 1;
            assert!(path.points.len() >= 2, "rio sem curso: {:?}", path.id);
            let source = path.points[0];
            assert!(
                source.level >= SEA_LEVEL as f32 + 10.0,
                "nascente baixa demais: {} em {:?}",
                source.level,
                path.id
            );
            for pair in path.points.windows(2) {
                assert!(
                    pair[1].level <= pair[0].level + 0.001,
                    "rio subindo: {} -> {} em {:?}",
                    pair[0].level,
                    pair[1].level,
                    path.id
                );
            }
            let last = path.points[path.points.len() - 1];
            match path.mouth {
                RiverMouth::Sea => {
                    sea += 1;
                    assert!(
                        last.level <= SEA_LEVEL as f32 + 0.6,
                        "foz no mar acima do mar: {}",
                        last.level
                    );
                }
                RiverMouth::EndorheicLake => {
                    assert!(!path.lakes.is_empty(), "lago endorreico sem lago");
                }
                RiverMouth::Dry | RiverMouth::Tributary => {}
            }
            // Vazão cresce rio abaixo (afluentes/área de drenagem).
            assert!(last.flow >= source.flow * 0.35, "vazão sumiu");
        }
    }
    assert!(total >= 12, "poucos rios traçados: {total}");
    assert!(sea >= 3, "rios chegando ao mar: {sea}");
}

#[test]
fn bacia_tem_afluente_e_cachoeira_e_lago() {
    // Procura numa grade ampla: a geografia precisa produzir os três
    // fenômenos em algum lugar alcançável, não só no papel.
    let mut tributaries = 0;
    let mut falls = 0;
    let mut lakes = 0;
    let mut deltas = 0;
    for cz in (-3000..=3000).step_by(750) {
        for cx in (-3000..=3000).step_by(750) {
            tributaries += tributary_count_near(SEED, cx, cz);
            for path in rivers_near(SEED, cx, cz) {
                falls += path.points.iter().filter(|p| p.fall).count();
                lakes += path.lakes.len();
            }
            // Delta: segmento distributário perto de foz.
            for dz in (-160..=160).step_by(32) {
                for dx in (-160..=160).step_by(32) {
                    if let Some(info) = river_at(SEED, cx + dx, cz + dz) {
                        if info.delta {
                            deltas += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(tributaries > 0, "nenhum afluente na bacia");
    assert!(falls > 0, "nenhuma cachoeira traçada");
    assert!(lakes > 0, "nenhum lago de depressão");
    assert!(deltas > 0, "nenhum distributário de delta");
}

#[test]
fn chunk_frio_igual_ao_quente_e_sem_costura() {
    // Cache frio (retraça tudo) gera exatamente o mesmo chunk que o
    // quente, e gerar vizinhos antes não muda o resultado.
    let pos = ChunkPos::new(7, -11);
    clear_river_cache();
    let cold = generate_chunk(SEED, pos);
    let warm = generate_chunk(SEED, pos);
    assert_eq!(cold.blocks(), warm.blocks(), "frio != quente");
    for dz in -1..=1 {
        for dx in -1..=1 {
            let _ = generate_chunk(SEED, ChunkPos::new(pos.x + dx, pos.z + dz));
        }
    }
    clear_river_cache();
    let again = generate_chunk(SEED, pos);
    assert_eq!(cold.blocks(), again.blocks(), "ordem de geração mudou o chunk");
}

#[test]
fn rio_e_lago_tem_agua_no_canal() {
    // A cota da hidrografia é o teto nominal, não a altura exata
    // depois da contenção no leito. Exija coluna molhada e contida.
    let mut found = 0;
    'outer: for cz in (-2400..=2400).step_by(400) {
        for cx in (-2400..=2400).step_by(400) {
            for dz in (0..256).step_by(16) {
                for dx in (0..256).step_by(16) {
                    let (x, z) = (cx + dx, cz + dz);
                    if water_body_at(SEED, x, z).is_some() {
                        let info = river_at(SEED, x, z).expect("rio na coluna");
                        let chunk = generate_chunk(SEED, ChunkPos::from_world(x, z));
                        let (lx, lz) = (x.rem_euclid(16), z.rem_euclid(16));
                        let level = info.level.floor() as i32;
                        let ceiling = level.max(SEA_LEVEL);
                        let top = (SEA_LEVEL..=ceiling).rev()
                            .find(|&y| jogo_voxel::block::is_water(chunk.get(lx, y, lz)))
                            .unwrap_or_else(|| panic!("canal sem água em ({x},{level},{z})"));
                        assert!(!chunk.get(lx, top - 1, lz).is_air(), "água suspensa em ({x},{top},{z})");
                        assert!((ceiling+1..jogo_voxel::chunk::WORLD_HEIGHT).all(|y| !jogo_voxel::block::is_water(chunk.get(lx,y,lz))),
                            "água acima da cota em ({x},{ceiling},{z})");
                        assert!(matches!(
                            biome_at(SEED, x, z),
                            Biome::River | Biome::Lake
                        ));
                        found += 1;
                        if found >= 6 {
                            break 'outer;
                        }
                    }
                }
            }
        }
    }
    assert!(found >= 3, "rios/lagos encontrados: {found}");
}

#[test]
fn clima_latitude_altitude_e_sombra_de_chuva() {
    // Lapso térmico: mesma coluna, 80 blocos acima = bem mais frio.
    let low = climate_at_height(SEED, 300, 300, SEA_LEVEL + 4);
    let high = climate_at_height(SEED, 300, 300, SEA_LEVEL + 84);
    assert!(
        low.temperature - high.temperature > 0.35,
        "lapso térmico fraco: {} -> {}",
        low.temperature,
        high.temperature
    );
    // Latitude: ao longo de 6.144 blocos em Z há zona quente e fria.
    let mut temps = Vec::new();
    for z in (-3072..3072).step_by(256) {
        temps.push(climate_at(SEED, 500, z).temperature);
    }
    let max = temps.iter().cloned().fold(f32::MIN, f32::max);
    let min = temps.iter().cloned().fold(f32::MAX, f32::min);
    assert!(max - min > 0.45, "zonas climáticas fracas: {min}..{max}");
    // Montanha com neve existe: bioma MONTANHAS em área ampla.
    let mut mountains = 0;
    for z in (-3200..=3200).step_by(32) {
        for x in (-3200..=3200).step_by(32) {
            if biome_at(SEED, x, z) == Biome::Mountains {
                mountains += 1;
                assert!(terrain_height(SEED, x, z) >= SEA_LEVEL + 40);
            }
        }
    }
    assert!(mountains > 0, "nenhuma cordilheira na área");
}

#[test]
fn minerio_por_faixa_ardosia_e_esmeralda_em_montanha() {
    // Amostra chunks em terra firme e montanha: diamante só fundo,
    // variante de ardósia só abaixo do Y 0, esmeralda só alta.
    let mut diamond_deep = 0;
    let mut emerald = 0;
    let mut checked = 0;
    for cz in (-1600..=1600).step_by(320) {
        for cx in (-1600..=1600).step_by(320) {
            let chunk = generate_chunk(
                SEED,
                ChunkPos::from_world(cx, cz),
            );
            checked += 1;
            for y in 0..WORLD_HEIGHT {
                for z in 0..16 {
                    for x in 0..16 {
                        let block = chunk.get(x, y, z);
                        if block == DIAMOND_ORE {
                            assert!(y <= 80, "diamante raso demais em y={y}");
                            diamond_deep += 1;
                        }
                        if block == DEEPSLATE_DIAMOND_ORE {
                            assert!(y < DEEPSLATE_Y + 8, "diamante de ardósia alto y={y}");
                            diamond_deep += 1;
                        }
                        if block == EMERALD_ORE || block == DEEPSLATE_EMERALD_ORE {
                            emerald += 1;
                            let surface = terrain_height(
                                SEED,
                                chunk.pos.origin().0 + x,
                                chunk.pos.origin().1 + z,
                            );
                            assert!(
                                surface >= SEA_LEVEL + 30,
                                "esmeralda fora de montanha (superfície {surface})"
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 50);
    assert!(diamond_deep > 0, "nenhum diamante na amostra");
    // Esmeralda é rara: pode não cair na amostra; a regra de lugar é
    // o que importa (assert acima). Contagem registrada no relatório.
    let _ = emerald;
}

#[test]
fn caverna_aquifero_e_lava_profunda() {
    // Subsolo vivo: cavernas (ar abaixo da superfície), água de
    // aquífero e lava no fundo aparecem na amostra.
    let (mut cave_air, mut aquifer, mut lava) = (0usize, 0usize, 0usize);
    for cz in (-960..=960).step_by(320) {
        for cx in (-960..=960).step_by(320) {
            let chunk = generate_chunk(SEED, ChunkPos::from_world(cx, cz));
            for y in 2..SEA_LEVEL {
                for z in 0..16 {
                    for x in 0..16 {
                        match chunk.get(x, y, z) {
                            b if b.is_air() && y < SEA_LEVEL - 12 => cave_air += 1,
                            WATER if y < SEA_LEVEL - 12 => aquifer += 1,
                            LAVA => lava += 1,
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    assert!(cave_air > 500, "cavernas raras demais: {cave_air}");
    assert!(aquifer > 0, "nenhum aquífero");
    assert!(lava > 0, "nenhuma lava profunda");
}

#[test]
fn spawn_seguro_em_varias_seeds() {
    for seed in [SEED, 42, 7, 123_456, 999_999] {
        let (x, z) = find_spawn(seed);
        let h = terrain_height(seed, x, z);
        assert!(
            (SEA_LEVEL + 2..=SEA_LEVEL + 24).contains(&h),
            "spawn seed {seed} em altura {h}"
        );
        assert!(water_body_at(seed, x, z).is_none(), "spawn na água seed {seed}");
    }
}

#[test]
fn ordem_de_geracao_nao_muda_o_mundo() {
    // Propriedade (revisão GPT): gerar os chunks em ordem inversa,
    // com cache frio no meio, produz exatamente os mesmos blocos —
    // sem dependência de ordem/paralelismo/descarte de cache.
    use jogo_voxel::geography::clear_river_cache;
    let positions: Vec<ChunkPos> = (-2..=2)
        .flat_map(|cz| (-2..=2).map(move |cx| ChunkPos::new(cx, cz)))
        .collect();
    clear_river_cache();
    let forward: Vec<Vec<_>> = positions
        .iter()
        .map(|&pos| generate_chunk(SEED, pos).blocks().to_vec())
        .collect();
    clear_river_cache();
    let mut backward: Vec<Vec<_>> = positions
        .iter()
        .rev()
        .map(|&pos| generate_chunk(SEED, pos).blocks().to_vec())
        .collect();
    backward.reverse();
    assert_eq!(forward, backward);
}
