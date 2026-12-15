//! Testes puros da rodada FPS/textura/cor (fotos reais de 2026-12-12):
//! parede de areia borrada/esticada, grama lima neon, lagoa pálida,
//! troncos distantes lavados pela névoa e Bonito a ~100 FPS (meta
//! >120 na GTX 1650). Travam: UV proporcional à área no greedy,
//! orçamento de quads/draws/sombra por preset, curva de névoa e os
//! tetos de tint/paleta que causavam o neon.

use jogo_voxel::biome::{vegetation_tint, water_tint, Climate};
use jogo_voxel::block::{BlockRegistry, AIR, SAND, WATER};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::meshing::mesh_chunk;
use jogo_voxel::perf::GraphicsPreset;
use jogo_voxel::shaders::{SHADER, SKY_SHADER};
use jogo_voxel::sky::DayCycle;
use jogo_voxel::texture::{generate_atlas, TILE_GRASS_TOP, TILE_LOG_SIDE, TILE_SAND, TILE_SIZE, TILE_WATER};

fn mean_color(atlas: &[u8], tile: u16) -> [f32; 3] {
    let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let start = tile as usize * bytes;
    let mut sum = [0.0f32; 3];
    let mut n = 0.0f32;
    for px in atlas[start..start + bytes].chunks_exact(4) {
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

#[test]
fn uv_do_greedy_e_proporcional_a_area_da_face() {
    // Parede/plataforma de areia como a da foto: bloco cheio fundido
    // em quads grandes. Se o UV não repetir 1x por bloco, a textura
    // estica; a área do UV tem que ser igual à área geométrica.
    let registry = BlockRegistry::new();
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    for z in 0..16 {
        for x in 0..16 {
            for y in 10..13 {
                chunk.set(x, y, z, SAND);
            }
        }
    }
    let mesh = mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0));
    assert!(mesh.quad_count() > 0 && mesh.quad_count() < 40, "greedy fundiu: {}", mesh.quad_count());
    let mut viu_topo_grande = false;
    let mut viu_parede_grande = false;
    for quad in mesh.vertices.chunks_exact(4) {
        let (a, b, d) = (quad[0].position, quad[1].position, quad[3].position);
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let area_geo = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        let uv_w = (quad[1].uv[0] - quad[0].uv[0]).abs() + (quad[1].uv[1] - quad[0].uv[1]).abs();
        let uv_h = (quad[3].uv[0] - quad[0].uv[0]).abs() + (quad[3].uv[1] - quad[0].uv[1]).abs();
        assert!(
            (uv_w * uv_h - area_geo).abs() < 0.01,
            "UV {}x{} != area geometrica {area_geo} (esticamento!)",
            uv_w,
            uv_h
        );
        if quad[0].tile == TILE_SAND as u32 && quad[0].normal[1] > 0.5 && area_geo > 200.0 {
            viu_topo_grande = true;
        }
        if quad[0].tile == TILE_SAND as u32 && quad[0].normal[2].abs() > 0.5 && area_geo > 40.0 {
            viu_parede_grande = true;
        }
    }
    assert!(viu_topo_grande, "topo 16x16 fundido nao apareceu");
    assert!(viu_parede_grande, "parede 16x3 fundida nao apareceu");
}

#[test]
fn orcamento_do_bonito_mira_120_fps_sem_perder_visual() {
    let bonito = GraphicsPreset::Bonito.settings();
    let leve = GraphicsPreset::Leve.settings();
    let ultra = GraphicsPreset::Ultra.settings();
    // Raio 6 = 169 chunks (bench: 180.575 quads vs 234.982 no raio 7).
    assert_eq!(bonito.chunk_count(), 169);
    assert!(leve.chunk_count() < bonito.chunk_count());
    assert!(bonito.chunk_count() < ultra.chunk_count());
    // Teto de draws de seção (opaco+translúcido+sombra) antes do culling.
    assert_eq!(bonito.section_draw_upper_bound(), 169 * 16 * 3); // 16 secoes/chunk (altura 256)
    assert!(leve.section_draw_upper_bound() < bonito.section_draw_upper_bound());
    // Sombra: menos texels que 1536, texel mais fino que o antigo 1024/64.
    assert_eq!(bonito.shadow_texels(), 1280 * 1280);
    assert!(bonito.shadow_texel_world() <= 0.10, "texel {}", bonito.shadow_texel_world());
    assert!(bonito.shadow_texel_world() < 128.0 / 1024.0);
    assert_eq!(bonito.shadow_distance, 64.0);
    // Névoa: limpa no meio-termo, fechada na borda do raio (sem pop).
    assert_eq!(bonito.fog_factor_at(48.0), 0.0);
    assert!(bonito.fog_factor_at(64.0) < 0.02, "64 blocos: {}", bonito.fog_factor_at(64.0));
    assert!(bonito.fog_factor_at(80.0) < 0.35, "80 blocos: {}", bonito.fog_factor_at(80.0));
    assert!(bonito.fog_end_blocks() <= bonito.radius as f32 * 16.0);
    assert_eq!(bonito.fog_factor_at(bonito.radius as f32 * 16.0), 1.0);
    // Saturação contida: cor vem da paleta, não do empurrão do shader.
    assert!(bonito.saturation <= 1.04);
}

#[test]
fn shader_anisotropia_manual_pcf_barato_e_nevoa_tardia() {
    // Mip em face de raspão: derivada limitada a 4:1 via gradiente
    // explícito (sampler Nearest proíbe anisotropia de hardware).
    assert!(SHADER.contains("textureSampleGrad"), "sem gradiente explicito");
    assert!(SHADER.contains("let cap = lo * 4.0"), "sem teto de anisotropia 4:1");
    let (_, fragmento) = SHADER.split_once("fn fs_main(").expect("fragmento principal");
    let primeira_branch = fragmento.find("\n    if ").expect("primeira branch do fragmento");
    let pre_branch = &fragmento[..primeira_branch];
    assert!(pre_branch.contains("select(in.uv, in.world_pos.xz,"));
    assert!(pre_branch.contains("dpdx(base_uv)") && pre_branch.contains("dpdy(base_uv)"),
        "derivadas da UV escolhida precisam preceder branch/discard");
    assert!(fragmento.contains("sample_atlas(sample_uv, layer, grad_x, grad_y)"),
        "gradientes não usados pela amostra do atlas");
    // PCF de 4 taps (era 9 em todo pixel do mundo).
    assert_eq!(SHADER.matches("textureSampleCompare").count(), 4);
    // Névoa com expoente que atrasa a lavagem (espelho em perf.rs).
    assert!(SHADER.contains("pow(smoothstep(u.camera_pos.w, u.fog_color.w, dist), 1.35)"));
    // Fresnel da água contido (lagoa não vira espelho do horizonte).
    assert!(SHADER.contains("fresnel * 0.18"));
    // Céu: hash inteiro, sem sin no fbm das nuvens.
    assert!(!SKY_SHADER.contains("sin(dot"), "hash de nuvem ainda usa sin");
    assert!(SKY_SHADER.contains("374761393u"), "hash inteiro ausente");
}

#[test]
fn tints_e_paleta_sem_neon_nem_agua_palida() {
    // Tint de vegetação em todo o clima: verde nunca passa de 1.06 e
    // nenhum canal é cortado a ponto de virar lima/esmeralda.
    for temp in [0.0, 0.25, 0.45, 0.7, 1.0] {
        for hum in [0.0, 0.5, 1.0] {
            let t = vegetation_tint(Climate { temperature: temp, humidity: hum, continentalness: 0.5, erosion: 0.5, weirdness: 0.0 });
            assert!(t[1] <= 1.06, "tint verde demais {t:?}");
            assert!(t.iter().all(|&c| (0.70..=1.15).contains(&c)), "tint extremo {t:?}");
            let w = water_tint(Climate { temperature: temp, humidity: hum, continentalness: 0.5, erosion: 0.5, weirdness: 0.0 }, 40);
            assert!(w[0] <= 0.85 && w[2] <= 1.03, "tint de agua clareando {w:?}");
        }
    }
    let atlas = generate_atlas();
    let grass = mean_color(&atlas, TILE_GRASS_TOP);
    // Verde fundo de jogo profissional: G manda, mas sem lima claro.
    assert!(grass[1] > grass[0] && grass[0] > grass[2], "grama {grass:?}");
    assert!(grass[1] < 150.0, "grama clara demais {grass:?}");
    assert!(grass[1] - grass[0] < 55.0, "grama lima {grass:?}");
    let water = mean_color(&atlas, TILE_WATER);
    assert!(water[2] > water[1] && water[1] > water[0], "agua {water:?}");
    assert!(water[2] < 150.0, "agua palida {water:?}");
    // Alpha da água: lagoa rasa não lava sobre areia clara.
    let registry = BlockRegistry::new();
    assert!(registry.get(WATER).alpha >= 0.78, "alpha agua {}", registry.get(WATER).alpha);
    // Tronco marrom legível (não quase-preto): R>G>B com luz de sobra.
    let log = mean_color(&atlas, TILE_LOG_SIDE);
    assert!(log[0] > log[1] && log[1] > log[2], "tronco {log:?}");
    assert!(log[0] > 80.0, "tronco escuro demais {log:?}");
}

#[test]
fn horizonte_do_meio_dia_azul_o_bastante_para_nao_lavar() {
    let meio_dia = DayCycle { time_of_day: 0.25, ..DayCycle::default() };
    let h = meio_dia.horizon_color();
    // Linear: azul manda e o vermelho não chega perto do branco —
    // é esta cor que a névoa mistura nos troncos distantes.
    assert!(h[2] > h[1] && h[1] > h[0], "horizonte {h:?}");
    assert!(h[0] <= 0.52, "horizonte lavado {h:?}");
    assert_eq!(meio_dia.fog_color(), h);
}
