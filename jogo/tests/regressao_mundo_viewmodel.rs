//! Regressão do bug real de 2026-12-12 (vídeo do David): após a
//! reforma visual, o mundo sumiu (só céu/sol/nuvens/HUD) e uma faixa
//! com textura errada (lava/minérios) aparecia no topo ao olhar para
//! baixo.
//!
//! Causa: o passe da mão/item reutilizava o `uniform_buffer` do
//! mundo, escrevendo os uniforms do viewmodel com
//! `queue.write_buffer` depois de gravar o passe do mundo no
//! encoder, mas antes do `submit`. No wgpu, `write_buffer` não faz
//! parte do encoder: ele executa antes do próximo submit, então a
//! última escrita valia para o encoder inteiro e o mundo era
//! desenhado com a projeção da mão (câmera na origem, far 10). Só a
//! geometria perto da origem sobrevivia à projeção — a faixa — e o
//! frustum culling (correto, com a câmera de verdade) decidia quando
//! ela entrava conforme o pitch. Nos menus o viewmodel está vazio,
//! por isso o panorama renderizava.
//!
//! Correção: buffer e bind group próprios para o viewmodel. Estes
//! testes travam a regressão no que é puro/sem GPU.

use jogo_voxel::anim::ViewmodelAnim;
use jogo_voxel::hud::{build_item_icon, IconKind};
use jogo_voxel::math::perspective;
use jogo_voxel::texture::{
    generate_atlas, variant_tile, TILE_COUNT, TILE_GRASS_TOP, TILE_SIZE, VARIANT_TILES,
};
use std::collections::HashSet;

const RENDER_SRC: &str = include_str!("../src/render/mod.rs");
const SHADER_SRC: &str = include_str!("../src/shaders.rs");
// Geometria dos mobs mora em mob_model.rs desde a v-modelos.
const MOB_MODEL_SRC: &str = include_str!("../src/mob_model.rs");
// Categorias/extrusão do item na mão moram em viewmodel.rs (v9).
const VIEWMODEL_SRC: &str = include_str!("../src/viewmodel.rs");

#[test]
fn viewmodel_nao_reutiliza_buffer_de_uniforms_do_mundo() {
    // Existe buffer e bind group próprios da mão...
    assert!(
        RENDER_SRC.contains("viewmodel_uniform_buffer"),
        "viewmodel precisa de buffer de uniforms próprio"
    );
    assert!(
        RENDER_SRC.contains("set_bind_group(0, &self.viewmodel_bind_group"),
        "passe do viewmodel precisa usar o bind group dele"
    );
    // ...e nenhuma escrita dos uniforms da mão no buffer do mundo.
    assert!(
        !RENDER_SRC.contains("bytes_of(viewmodel_uniforms),\n            );\n            let mut pass"),
        "write_buffer do viewmodel no uniform_buffer do mundo = mundo some"
    );
    let writes_no_mundo = RENDER_SRC
        .matches("write_buffer(&self.uniform_buffer")
        .count();
    assert_eq!(
        writes_no_mundo, 1,
        "uniform_buffer do mundo só pode ser escrito uma vez por frame (os uniforms do mundo)"
    );
}

#[test]
fn pose_da_mao_dentro_da_tela_nos_extremos() {
    // A pose base da mão/item (render/mod.rs::viewmodel_vertices) é
    // fixa no espaço da câmera: pitch do jogador não a move. Nos
    // extremos de swing/bob e em dois aspectos, o centro da mão e do
    // item têm de projetar dentro da tela com a projeção do
    // viewmodel (fov 70, near 0.05, far 10).
    let project = |aspect: f32, p: [f32; 3]| -> [f32; 3] {
        let m = perspective(70f32.to_radians(), aspect, 0.05, 10.0);
        let clip = [
            m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0],
            m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1],
            m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2],
            m[0][3] * p[0] + m[1][3] * p[1] + m[2][3] * p[2] + m[3][3],
        ];
        [clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]]
    };

    let mut anims = vec![ViewmodelAnim::new()];
    let mut swinging = ViewmodelAnim::new();
    swinging.trigger_swing();
    for _ in 0..8 {
        swinging.update(1.0 / 60.0, 4.3, true);
    }
    anims.push(swinging);
    let mut landing = ViewmodelAnim::new();
    landing.trigger_land(1.0);
    landing.update(1.0 / 60.0, 0.0, true);
    anims.push(landing);

    for anim in &anims {
        let (offset, _rot) = anim.transform();
        // Centro do item segurado (bloco) e da mão, como no render.
        let item = [0.52 + offset[0] - 0.05, -0.52 + offset[1] + 0.10, -0.85 + offset[2] - 0.05];
        let hand = [0.52 + offset[0] + 0.10, -0.52 + offset[1] - 0.28, -0.85 + offset[2] + 0.22];
        for aspect in [16.0 / 9.0, 4.0 / 3.0] {
            // O item segurado fica inteiro na tela...
            let ndc = project(aspect, item);
            assert!(
                ndc[0].abs() <= 1.0 && ndc[1].abs() <= 1.0,
                "item fora da tela: aspecto {aspect} ponto {item:?} -> NDC {ndc:?}"
            );
            assert!(
                (0.0..=1.0).contains(&ndc[2]),
                "item fora do depth: {ndc:?}"
            );
            // ...e o braço entra pelo canto inferior direito: o
            // centro dele pode ficar abaixo da tela (é o desenho),
            // mas nunca pode ir para o topo nem para a esquerda —
            // era esse o sintoma da faixa bugada.
            let hand_ndc = project(aspect, hand);
            assert!(
                hand_ndc[0] > 0.3 && hand_ndc[1] < 0.0,
                "mão fora do canto inferior direito: {hand_ndc:?}"
            );
        }
    }
}

#[test]
fn atlas_cabe_no_limite_de_camadas_e_variantes_dentro_do_atlas() {
    // DX12 e Vulkan na GTX 1650: max_texture_array_layers = 2048.
    // O atlas de 333 camadas cabe com folga; se um dia passar do
    // limite real do adapter, o render já recusa o backend com erro
    // no jogo.log em vez de desenhar errado.
    assert!(TILE_COUNT <= 2048, "atlas com {TILE_COUNT} camadas");
    for tile in VARIANT_TILES {
        for hash in 0..64u32 {
            let layer = variant_tile(*tile, hash);
            assert!(
                (layer as u32) < TILE_COUNT,
                "variante do tile {tile} hash {hash} -> camada {layer} fora do atlas"
            );
        }
    }
    // O mapa tile->índice do shader tem de casar com VARIANT_TILES
    // (senão a variante amostra o desenho de outro bloco).
    for (index, tile) in VARIANT_TILES.iter().enumerate() {
        let needle = format!("case {tile}u: {{ return {index}; }}");
        assert!(
            SHADER_SRC.contains(&needle),
            "shader sem o mapeamento de variante {needle}"
        );
    }
}

#[test]
fn textura_16bit_paleta_rica_quantizada_com_dither() {
    let atlas = generate_atlas();
    let tile_bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let grass = &atlas[TILE_GRASS_TOP as usize * tile_bytes..(TILE_GRASS_TOP as usize + 1) * tile_bytes];
    let mut colors: HashSet<[u8; 3]> = HashSet::new();
    for px in grass.chunks_exact(4) {
        colors.insert([px[0], px[1], px[2]]);
        // Paleta RGB555: cada canal cai num degrau de 1/31 (com o
        // arredondamento para u8, tolerância de meio degrau).
        for ch in 0..3 {
            let scaled = px[ch] as f32 / 255.0 * 31.0;
            assert!(
                (scaled - scaled.round()).abs() < 0.16,
                "canal fora da paleta 16-bit: pixel {px:?}"
            );
        }
    }
    // Paleta rica de verdade (rampa de 5 tons + dither + volume),
    // não meia dúzia de cores chapadas.
    assert!(
        colors.len() > 45,
        "grama com só {} cores distintas",
        colors.len()
    );
}

#[test]
fn icone_de_item_com_volume_3d() {
    let rect = (-0.1, -0.1, 0.1, 0.1);
    // Bloco isométrico: gradientes por face = muitas cores distintas
    // e sombra de contato (vértice escuro translúcido sob o cubo).
    let block = build_item_icon(
        rect,
        IconKind::Block,
        Some([0.52, 0.36, 0.22, 1.0]),
        Some([0.42, 0.60, 0.29, 1.0]),
        TILE_GRASS_TOP,
    );
    let block_colors: HashSet<[u32; 3]> = block
        .iter()
        .map(|v| {
            [
                (v.color[0] * 255.0) as u32,
                (v.color[1] * 255.0) as u32,
                (v.color[2] * 255.0) as u32,
            ]
        })
        .collect();
    assert!(
        block_colors.len() > 10,
        "bloco isométrico chapado: {} cores",
        block_colors.len()
    );
    assert!(
        block.iter().any(|v| v.color[3] < 0.5 && v.position[1] < -0.08),
        "sem sombra de contato sob o bloco"
    );
    // Ferramenta: extrusão/sombra passam da borda do rect e o bevel
    // cria tons além da paleta base do padrão.
    let pick = build_item_icon(
        rect,
        IconKind::Pickaxe,
        Some([0.55, 0.56, 0.60, 1.0]),
        None,
        17,
    );
    assert!(
        pick.iter().any(|v| v.position[0] > rect.2),
        "sem extrusão/sombra projetada no ícone"
    );
    let pick_colors: HashSet<[u32; 3]> = pick
        .iter()
        .map(|v| {
            [
                (v.color[0] * 255.0) as u32,
                (v.color[1] * 255.0) as u32,
                (v.color[2] * 255.0) as u32,
            ]
        })
        .collect();
    assert!(
        pick_colors.len() > 8,
        "ícone sem relevo: {} cores",
        pick_colors.len()
    );
}

#[test]
fn tocha_na_mao_nao_vira_cubo() {
    // Foto de 2026-12-12: tocha segurada era um cubo com o sprite
    // esticado (topo laranja deformado), porque `places.is_some()`
    // classificava todo bloco colocável como cubo. O viewmodel agora
    // só usa cubo para bloco de forma cúbica cheia.
    use jogo_voxel::block::{shape_boxes, PLANKS, TORCH};
    let torch_boxes = shape_boxes(TORCH);
    assert!(
        !(torch_boxes.len() == 1 && torch_boxes[0].0 == [0.0, 0.0, 0.0] && torch_boxes[0].1 == [1.0, 1.0, 1.0]),
        "tocha não é cubo cheio"
    );
    let plank_boxes = shape_boxes(PLANKS);
    assert_eq!(plank_boxes.len(), 1);
    assert_eq!(plank_boxes[0].1, [1.0, 1.0, 1.0], "tábua continua cubinho na mão");
    assert!(
        VIEWMODEL_SRC.contains("shape_boxes(block)")
            && RENDER_SRC.contains("Categoria::Bloco"),
        "viewmodel precisa classificar pela forma do bloco"
    );
    // Aldeão: rosto só na frente, pele nas laterais, chapéu de palha.
    assert!(MOB_MODEL_SRC.contains("tex::TILE_VILLAGER_SKIN, tex::TILE_VILLAGER_FACE"));
    assert!(MOB_MODEL_SRC.contains("TILE_STRAW"));
    assert!(MOB_MODEL_SRC.contains("TILE_VILLAGER_LEGS"));
}
