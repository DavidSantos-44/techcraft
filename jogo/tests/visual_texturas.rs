//! Testes puros da revisão visual das texturas (32×32, paleta natural).
//!
//! Nascem do feedback do David jogando: "a textura ta bem feia e
//! simples" — grama verde neon, folhas placas lisas sem furos, tronco
//! listrado sem casca, ovelha caixa branca. Estes testes travam a
//! paleta natural e os detalhes para a regressão não voltar calada.

use jogo_voxel::texture as tex;
use jogo_voxel::texture::{
    generate_atlas, tile_mip, variant_tile, ATLAS_LAYERS, MIP_LEVELS, TILE_BASE_COUNT, TILE_COUNT, TILE_CRACK_0,
    TILE_CRACK_3, TILE_DIAMOND_ORE, TILE_GLASS, TILE_GRASS_SIDE, TILE_GRASS_TOP, TILE_LEAVES,
    TILE_LOG_SIDE, TILE_PLANKS, TILE_SIZE, TILE_SPRUCE_LEAVES, TILE_STONE, TILE_WATER, TILE_WOOL,
    VARIANT_BASE, VARIANT_TILES,
};

fn tile_pixels(atlas: &[u8], tile: u16) -> Vec<[u8; 4]> {
    let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let start = tile as usize * bytes;
    atlas[start..start + bytes]
        .chunks_exact(4)
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect()
}

/// Cor média dos pixels (quase) opacos.
fn mean_color(atlas: &[u8], tile: u16) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    let mut n = 0.0f32;
    for px in tile_pixels(atlas, tile).iter() {
        if px[3] > 200 {
            for c in 0..3 {
                sum[c] += px[c] as f32;
            }
            n += 1.0;
        }
    }
    assert!(n > 0.0, "tile {tile} sem pixel opaco");
    [sum[0] / n, sum[1] / n, sum[2] / n]
}

/// Saturação HSV (0..1) de uma cor média.
fn saturation(c: [f32; 3]) -> f32 {
    let max = c.iter().cloned().fold(f32::MIN, f32::max);
    let min = c.iter().cloned().fold(f32::MAX, f32::min);
    if max <= 0.0 {
        0.0
    } else {
        (max - min) / max
    }
}

fn frac(atlas: &[u8], tile: u16, pred: impl Fn([u8; 4]) -> bool) -> f32 {
    let px = tile_pixels(atlas, tile);
    px.iter().filter(|p| pred(**p)).count() as f32 / px.len() as f32
}

#[test]
fn atlas_64x64_com_todos_os_tiles_e_rachaduras() {
    assert_eq!(TILE_SIZE, 64);
    assert_eq!(MIP_LEVELS, 7, "64, 32, 16, 8, 4, 2, 1");
    assert_eq!(TILE_CRACK_3, TILE_CRACK_0 + 3);
    // IDs antigos continuam estáveis; o atlas inclui os novos materiais.
    assert_eq!(tex::TILE_CAKE_INNER, 309);
    assert_eq!(tex::TILE_DRAGON_BREATH, 310);
    assert_eq!(tex::TILE_MAGENTA_GLASS, 316);
    assert_eq!(tex::TILE_SHULKER_SHELL, 317);
    assert_eq!(tex::TILE_DIAMOND_HORSE_ARMOR, 321);
    assert_eq!(tex::TILE_POPPED_CHORUS_FRUIT, 322);
    assert_eq!(TILE_BASE_COUNT, u32::from(tex::TILE_POPPED_CHORUS_FRUIT) + 1);
    assert_eq!(VARIANT_BASE, TILE_BASE_COUNT);
    assert_eq!(TILE_COUNT, TILE_BASE_COUNT + VARIANT_TILES.len() as u32 * 3);
    let atlas = generate_atlas();
    assert_eq!(atlas.len(), (jogo_voxel::texture::atlas_layers() * TILE_SIZE * TILE_SIZE * 4) as usize);
    // Nenhum tile vazio nem magenta de "tile desconhecido".
    for tile in 0..TILE_COUNT as u16 {
        assert!(
            tile_pixels(&atlas, tile).iter().any(|p| p[3] > 0),
            "tile {tile} totalmente transparente"
        );
        assert!(
            !tile_pixels(&atlas, tile)
                .iter()
                .any(|p| p[0] > 230 && p[1] < 80 && p[2] > 230),
            "tile {tile} caiu no magenta de desconhecido"
        );
    }
}

#[test]
fn deterministico() {
    assert_eq!(generate_atlas(), generate_atlas());
}

#[test]
fn grama_e_folhas_naturais_sem_neon() {
    let atlas = generate_atlas();
    for tile in [TILE_GRASS_TOP, TILE_LEAVES, TILE_SPRUCE_LEAVES] {
        let mean = mean_color(&atlas, tile);
        let (r, g, b) = (mean[0], mean[1], mean[2]);
        assert!(g > r && g > b, "tile {tile} devia ser verde: {mean:?}");
        assert!(
            saturation(mean) < 0.58,
            "tile {tile} saturado demais (neon?): {mean:?} sat={:.2}",
            saturation(mean)
        );
        assert!(g < 195.0, "tile {tile} verde claro demais: {mean:?}");
        assert!(g - r < 75.0, "tile {tile}: G domina absurdamente: {mean:?}");
        assert!(g - b < 110.0, "tile {tile}: verde sem azul nenhum: {mean:?}");
    }
    // Água também saiu do azul neon.
    let water = mean_color(&atlas, TILE_WATER);
    assert!(water[2] > water[1] && water[1] > water[0], "água azul: {water:?}");
    assert!(saturation(water) < 0.68, "água neon: {water:?}");
    assert!(water[2] < 185.0, "água clara demais: {water:?}");
}

#[test]
fn folhas_tem_furos_de_alpha_mas_maioria_opaca() {
    let atlas = generate_atlas();
    for tile in [TILE_LEAVES, TILE_SPRUCE_LEAVES] {
        let holes = frac(&atlas, tile, |p| p[3] == 0);
        let opaque = frac(&atlas, tile, |p| p[3] == 255);
        assert!(
            (0.04..=0.22).contains(&holes),
            "tile {tile}: furos {:.1}% fora da faixa 4-22%",
            holes * 100.0
        );
        assert!(opaque > 0.72, "tile {tile}: só {:.1}% opaco", opaque * 100.0);
    }
}

#[test]
fn lateral_da_grama_verde_em_cima_marrom_embaixo() {
    let atlas = generate_atlas();
    let px = tile_pixels(&atlas, TILE_GRASS_SIDE);
    let row_mean = |rows: std::ops::Range<usize>| {
        let mut sum = [0.0f32; 3];
        let mut n = 0.0;
        for y in rows {
            for x in 0..TILE_SIZE as usize {
                let p = px[y * TILE_SIZE as usize + x];
                for c in 0..3 {
                    sum[c] += p[c] as f32;
                }
                n += 1.0;
            }
        }
        [sum[0] / n, sum[1] / n, sum[2] / n]
    };
    let top = row_mean(0..8);
    let bottom = row_mean(52..64);
    assert!(top[1] > top[0], "topo da lateral devia ser verde: {top:?}");
    assert!(bottom[0] > bottom[1], "base da lateral devia ser terra: {bottom:?}");
    // A faixa desce irregular: na zona de transição há verde E marrom.
    let mid = row_mean(14..26);
    assert!(
        mid[1] > bottom[1] && mid[0] > top[0],
        "transição devia misturar grama e terra: meio={mid:?} topo={top:?} base={bottom:?}"
    );
}

#[test]
fn tronco_tem_sulcos_escuros_e_variancia() {
    let atlas = generate_atlas();
    let mean = mean_color(&atlas, TILE_LOG_SIDE);
    let lum = |p: [u8; 4]| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
    let mean_lum = lum([mean[0] as u8, mean[1] as u8, mean[2] as u8, 255]);
    let dark = frac(&atlas, TILE_LOG_SIDE, |p| lum(p) < mean_lum * 0.74);
    let light = frac(&atlas, TILE_LOG_SIDE, |p| lum(p) > mean_lum * 1.25);
    assert!(dark > 0.08, "casca sem sulco escuro: {:.1}%", dark * 100.0);
    assert!(light > 0.05, "casca sem crista clara: {:.1}%", light * 100.0);
    // Marrom, não cinza nem laranja.
    assert!(mean[0] > mean[1] && mean[1] > mean[2], "tronco marrom: {mean:?}");
    assert!(saturation(mean) < 0.65, "tronco saturado: {mean:?}");
}

#[test]
fn minerio_difere_da_pedra_e_tem_veio() {
    let atlas = generate_atlas();
    let stone = mean_color(&atlas, TILE_STONE);
    let ore = mean_color(&atlas, TILE_DIAMOND_ORE);
    let diff = (0..3).map(|c| (stone[c] - ore[c]).abs()).sum::<f32>();
    assert!(diff > 18.0, "minério igual à pedra: pedra={stone:?} minério={ore:?}");
    // Veio de verdade: fração relevante de pixels ciano do diamante.
    let gem = frac(&atlas, TILE_DIAMOND_ORE, |p| p[1] > 130 && p[2] > p[0] + 25 && p[1] > p[0] + 25);
    assert!(
        (0.05..=0.45).contains(&gem),
        "veio de diamante {:.1}% fora de 5-45%",
        gem * 100.0
    );
    // Pedra cinza com variação, sem cor dominante.
    assert!(saturation(stone) < 0.16, "pedra colorida: {stone:?}");
}

#[test]
fn la_nao_e_caixa_branca_lisa() {
    let atlas = generate_atlas();
    let mean = mean_color(&atlas, TILE_WOOL);
    assert!(mean.iter().all(|c| *c < 242.0), "lã branca demais: {mean:?}");
    let pure_white = frac(&atlas, TILE_WOOL, |p| p[0] > 248 && p[1] > 248 && p[2] > 248);
    assert!(pure_white < 0.05, "lã com branco puro: {:.1}%", pure_white * 100.0);
    // Mechas: variância de luminância relevante.
    let px = tile_pixels(&atlas, TILE_WOOL);
    let lums: Vec<f32> = px
        .iter()
        .map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
        .collect();
    let m = lums.iter().sum::<f32>() / lums.len() as f32;
    let var = lums.iter().map(|l| (l - m).powi(2)).sum::<f32>() / lums.len() as f32;
    assert!(var.sqrt() > 7.0, "lã lisa demais: desvio {:.1}", var.sqrt());
}

#[test]
fn vidro_moldura_opaca_centro_transparente() {
    let atlas = generate_atlas();
    let px = tile_pixels(&atlas, TILE_GLASS);
    assert_eq!(px[0][3], 255, "moldura do vidro opaca");
    let center = px[32 * TILE_SIZE as usize + 32];
    assert!(center[3] < 80, "centro do vidro quase transparente: {center:?}");
}

#[test]
fn rachadura_cresce_com_estagio_e_e_overlay() {
    let atlas = generate_atlas();
    let mut previous = 0.0f32;
    for stage in 0..4u16 {
        let tile = TILE_CRACK_0 + stage;
        let marked = frac(&atlas, tile, |p| p[3] > 80);
        let clear = frac(&atlas, tile, |p| p[3] == 0);
        assert!(clear > 0.55, "rachadura {stage} cobre o bloco: {:.1}% livre", clear * 100.0);
        assert!(
            marked > previous,
            "rachadura {stage} ({:.1}%) não cresceu vs anterior ({:.1}%)",
            marked * 100.0,
            previous * 100.0
        );
        previous = marked;
    }
}

#[test]
fn mip_reduz_preserva_cor_e_folha_nao_some() {
    let atlas = generate_atlas();
    for level in 0..MIP_LEVELS {
        let (side, data) = tile_mip(&atlas, TILE_GRASS_TOP, level);
        assert_eq!(side, TILE_SIZE >> level);
        assert_eq!(data.len(), (side * side * 4) as usize);
    }
    // Cor média do mip 2 (8×8) perto da cor média original.
    let base = mean_color(&atlas, TILE_GRASS_TOP);
    let (_, mip) = tile_mip(&atlas, TILE_GRASS_TOP, 2);
    let mut sum = [0.0f32; 3];
    for px in mip.chunks_exact(4) {
        for c in 0..3 {
            sum[c] += px[c] as f32;
        }
    }
    let n = (mip.len() / 4) as f32;
    for c in 0..3 {
        assert!(
            (sum[c] / n - base[c]).abs() < 14.0,
            "mip mudou a cor da grama: canal {c} {} vs {}",
            sum[c] / n,
            base[c]
        );
    }
    // Folhas no longe: alpha médio continua alto (não cai no discard).
    for level in 1..MIP_LEVELS {
        let (_, mip) = tile_mip(&atlas, TILE_LEAVES, level);
        let mean_alpha =
            mip.chunks_exact(4).map(|p| p[3] as f32).sum::<f32>() / (mip.len() / 4) as f32;
        assert!(
            mean_alpha > 200.0,
            "folhas somem no mip {level}: alpha médio {mean_alpha:.0}"
        );
        // E a cor não escurece para preto por causa dos furos.
        let mean_g = mip.chunks_exact(4).map(|p| p[1] as f32).sum::<f32>() / (mip.len() / 4) as f32;
        assert!(mean_g > 55.0, "folhas pretas no mip {level}: G médio {mean_g:.0}");
    }
}

#[test]
fn variantes_por_posicao_mesma_paleta_desenho_diferente() {
    let atlas = generate_atlas();
    // Contrato da API: hash 0 = tile, fora da lista = tile, bits altos ignorados.
    assert_eq!(variant_tile(TILE_GRASS_TOP, 0), TILE_GRASS_TOP);
    assert_eq!(variant_tile(TILE_GLASS, 3), TILE_GLASS);
    assert_eq!(variant_tile(TILE_GRASS_TOP, 4), TILE_GRASS_TOP);
    assert_eq!(variant_tile(TILE_GRASS_TOP, 5), variant_tile(TILE_GRASS_TOP, 1));
    for tile in [TILE_GRASS_TOP, TILE_LEAVES, TILE_LOG_SIDE, TILE_PLANKS, TILE_STONE] {
        let base = tile_pixels(&atlas, tile);
        let base_mean = mean_color(&atlas, tile);
        let mut layers = vec![tile];
        for hash in 1..4u32 {
            let layer = variant_tile(tile, hash);
            assert!(layer as u32 >= VARIANT_BASE && (layer as u32) < TILE_COUNT);
            assert!(!layers.contains(&layer), "variante repetida p/ tile {tile}");
            layers.push(layer);
            // Desenho diferente do base e das outras variantes...
            assert_ne!(tile_pixels(&atlas, layer), base, "variante {hash} do tile {tile} igual ao base");
            // ...mas mesma paleta (cor média perto).
            let mean = mean_color(&atlas, layer);
            for c in 0..3 {
                assert!(
                    (mean[c] - base_mean[c]).abs() < 22.0,
                    "variante {hash} do tile {tile} mudou a paleta: {mean:?} vs {base_mean:?}"
                );
            }
        }
    }
    // Folhas variantes também têm furos (não é só o base).
    for hash in 1..4u32 {
        let holes = frac(&atlas, variant_tile(TILE_LEAVES, hash), |p| p[3] == 0);
        assert!((0.04..=0.22).contains(&holes), "folha variante {hash}: furos {:.1}%", holes * 100.0);
    }
}

#[test]
fn detalhe_fino_64_nao_e_ampliacao_chapada() {
    let atlas = generate_atlas();
    // Dentro de cada bloco 2x2 (um texel do desenho 32), os subpixels
    // variam: é detalhe de 1px, não nearest ampliado.
    for tile in [TILE_GRASS_TOP, TILE_LOG_SIDE, TILE_STONE, TILE_WOOL] {
        let px = tile_pixels(&atlas, tile);
        let size = TILE_SIZE as usize;
        let mut varied = 0usize;
        let mut total = 0usize;
        for by in 0..size / 2 {
            for bx in 0..size / 2 {
                let block = [
                    px[(by * 2) * size + bx * 2],
                    px[(by * 2) * size + bx * 2 + 1],
                    px[(by * 2 + 1) * size + bx * 2],
                    px[(by * 2 + 1) * size + bx * 2 + 1],
                ];
                total += 1;
                if block.iter().any(|p| *p != block[0]) {
                    varied += 1;
                }
            }
        }
        assert!(
            varied as f32 / total as f32 > 0.85,
            "tile {tile}: só {:.0}% dos blocos 2x2 têm detalhe fino",
            varied as f32 / total as f32 * 100.0
        );
    }
}

#[test]
fn vila_sem_grade_amarela_nem_pontinhos() {
    // Regressão das fotos de 2026-12-12 (aldeão/composteira/caminho/
    // lamparina/tábuas).
    use jogo_voxel::texture::{
        TILE_COMPOSTER, TILE_COMPOSTER_TOP, TILE_DIRT_PATH, TILE_LAMP_ON, TILE_PLANKS,
        TILE_VILLAGER_CLERIC, TILE_VILLAGER_FACE, TILE_VILLAGER_FARMER, TILE_VILLAGER_LEGS,
        TILE_VILLAGER_LIBRARIAN, TILE_VILLAGER_SKIN, TILE_VILLAGER_SMITH,
    };
    let atlas = generate_atlas();
    // Roupa: nenhum destaque claro formando cruz/grade (linha ou
    // coluna inteira de acento) e cor média da profissão preservada.
    for (tile, green_dominant) in [
        (TILE_VILLAGER_FARMER, true),
        (TILE_VILLAGER_SMITH, false),
        (TILE_VILLAGER_LIBRARIAN, false),
        (TILE_VILLAGER_CLERIC, false),
    ] {
        let px = tile_pixels(&atlas, tile);
        let size = TILE_SIZE as usize;
        let bright_yellow = |p: [u8; 4]| p[0] > 190 && p[1] > 150 && p[2] < 110;
        assert!(
            frac(&atlas, tile, bright_yellow) < 0.02,
            "tile {tile}: amarelo de grade voltou"
        );
        for i in 0..size {
            let row_bright = (0..size).filter(|x| bright_yellow(px[i * size + x])).count();
            let col_bright = (0..size).filter(|y| bright_yellow(px[y * size + i])).count();
            assert!(row_bright < size / 2 && col_bright < size / 2, "tile {tile}: linha/coluna de grade em {i}");
        }
        let mean = mean_color(&atlas, tile);
        if green_dominant {
            assert!(mean[1] > mean[0] && mean[1] > mean[2], "fazendeiro verde: {mean:?}");
        }
    }
    // Rosto tem olhos escuros; pele lateral não (sem olhos na lateral).
    let dark = |p: [u8; 4]| p[0] < 70 && p[1] < 90 && p[2] < 70;
    assert!(frac(&atlas, TILE_VILLAGER_FACE, dark) > 0.005, "rosto sem pupila/sobrancelha");
    assert!(frac(&atlas, TILE_VILLAGER_SKIN, dark) < 0.01, "pele lateral com olho");
    assert!(mean_color(&atlas, TILE_VILLAGER_LEGS)[0] > mean_color(&atlas, TILE_VILLAGER_LEGS)[2]);
    // Composteira: lateral de madeira sem verde; topo com composto.
    let green = |p: [u8; 4]| p[1] > p[0] + 25 && p[1] > p[2] + 25;
    assert!(frac(&atlas, TILE_COMPOSTER, green) < 0.02, "lateral da composteira verde");
    assert!(frac(&atlas, TILE_COMPOSTER_TOP, green) > 0.03, "topo sem composto verde");
    // Caminho sem franja verde nas bordas.
    assert!(frac(&atlas, TILE_DIRT_PATH, green) < 0.01, "caminho com verde de grade");
    // Lamparina: moldura escura, centro âmbar quente (não grade).
    let lamp = tile_pixels(&atlas, TILE_LAMP_ON);
    let size = TILE_SIZE as usize;
    let corner = lamp[2 * size + 2];
    let center = lamp[32 * size + 20];
    assert!(corner[0] < 130, "moldura da lamparina clara demais: {corner:?}");
    assert!(center[0] > 180 && center[0] > center[2] + 60, "centro âmbar: {center:?}");
    // Tábuas: pontinhos escuros raros (pregos em grade removidos).
    let very_dark = |p: [u8; 4]| p[0] < 85 && p[1] < 70 && p[2] < 60;
    assert!(
        frac(&atlas, TILE_PLANKS, very_dark) < 0.03,
        "tábuas com pontinhos: {:.1}%",
        frac(&atlas, TILE_PLANKS, very_dark) * 100.0
    );
}
