//! Correções urgentes pós-teste v12 do David (capturas 2026-12-13):
//! item na mão, golem, partículas no céu e ícones de máquina.
//! Um teste de regressão por bug, travando a causa raiz.

use jogo_voxel::ambience::{particulas, ContextoParticulas, Particula, TipoParticula, MAX_PARTICULAS};
use jogo_voxel::hud::push_own_icon;
use jogo_voxel::icones::{machine_front_pixels, MAQUINAS};
use jogo_voxel::mob_model::{
    box_uv_rect, mob_parts, part_faces, procedural_sheet, repack_golem_sheet, EntitySheet,
    MobModelParams, PartTex, GOLEM_REPACK,
};
use jogo_voxel::mobs::MobKind;
use jogo_voxel::viewmodel::{pose, Categoria};

/// Projeta um ponto do espaço da câmera (FOV vertical 70°, como o
/// passe do viewmodel) para NDC.
fn ndc(p: [f32; 3], aspect: f32) -> (f32, f32) {
    let f = 1.0 / 35f32.to_radians().tan();
    (p[0] * f / (-p[2] * aspect), p[1] * f / -p[2])
}

/// Bug 1 — espada horizontal ocupando metade da tela. A diagonal do
/// sprite da ferramenta (cabo embaixo-esquerda -> ponta
/// em cima-direita, 45°) somada ao roll da pose tem que ficar
/// íngreme (40°..65°), e nenhuma categoria pode ocupar mais de
/// ~40% da altura da tela nem encostar na borda direita/mira.
#[test]
fn viewmodel_diagonal_ingreme_e_tamanho_vanilla() {
    let ferramenta = pose(Categoria::Ferramenta);
    let angulo_sprite = 45f32.to_radians();
    let angulo_tela = (angulo_sprite + ferramenta.rot[2]).to_degrees();
    assert!(
        (40.0..=65.0).contains(&angulo_tela),
        "diagonal da ferramenta deitada/vertical demais: {angulo_tela} graus"
    );
    for categoria in [Categoria::Plano, Categoria::Ferramenta, Categoria::Bloco] {
        let p = pose(categoria);
        // Fração da altura da tela ocupada pelo item.
        let altura = p.tamanho / (2.0 * -p.pos[2] * 35f32.to_radians().tan());
        assert!(altura < 0.40, "{categoria:?} ocupa {altura:.2} da altura da tela");
        assert!(altura > 0.15, "{categoria:?} sumiu de tão pequeno: {altura:.2}");
        for aspect in [16.0 / 9.0, 4.0 / 3.0, 21.0 / 9.0] {
            // Canto superior-direito e inferior-esquerdo projetados:
            // dentro da tela, à direita da mira e abaixo do centro.
            let (x_dir, y_topo) = ndc(
                [p.pos[0] + p.tamanho / 2.0, p.pos[1] + p.tamanho / 2.0, p.pos[2]],
                aspect,
            );
            let (x_esq, _) = ndc(
                [p.pos[0] - p.tamanho / 2.0, p.pos[1], p.pos[2]],
                aspect,
            );
            assert!(x_dir < 0.92, "{categoria:?} encosta na borda direita: {x_dir}");
            assert!(x_esq > 0.02, "{categoria:?} invade a mira: {x_esq}");
            assert!(y_topo < -0.05, "{categoria:?} passa do centro da tela: {y_topo}");
        }
    }
}

/// Bug 2 — golem deformado: a folha 128×128 era reduzida para a
/// camada 64×64 (frente da cabeça 8×10 virava 4×5 texels). O
/// reempacotamento copia cada retângulo 1:1 e as faces do modelo
/// amostram o tamanho cheio em texels da camada.
#[test]
fn golem_folha_reempacotada_sem_perder_texel() {
    // Folha sintética 128×128: cada pixel codifica a própria posição.
    let mut folha = vec![0u8; 128 * 128 * 4];
    for y in 0..128usize {
        for x in 0..128usize {
            let i = (y * 128 + x) * 4;
            folha[i] = x as u8;
            folha[i + 1] = y as u8;
            folha[i + 2] = 77;
            folha[i + 3] = 255;
        }
    }
    let camada = repack_golem_sheet(&folha);
    assert_eq!(camada.len(), 64 * 64 * 4);
    for ([sx, sy], [dx, dy], w, h) in GOLEM_REPACK {
        // Retângulo de destino cabe na camada e não se sobrepõe é
        // garantido pela tabela; aqui: pixel a pixel igual à origem.
        assert!(dx + w <= 64 && dy + h <= 64, "retangulo fora da camada");
        for y in 0..h {
            for x in 0..w {
                let src = ((sy + y) * 128 + sx + x) * 4;
                let dst = ((dy + y) * 64 + dx + x) * 4;
                assert_eq!(
                    &camada[dst..dst + 4],
                    &folha[src..src + 4],
                    "texel perdido em ({sx}+{x},{sy}+{y})"
                );
            }
        }
    }
    // Frente da cabeça no modelo: 8 texels de largura na camada
    // (antes da correção eram 4, pela redução 128->64).
    let parts = mob_parts(MobKind::Golem, &MobModelParams::idle());
    let cabeca = parts
        .iter()
        .max_by(|a, b| a.max.y.partial_cmp(&b.max.y).unwrap())
        .expect("golem tem cabeca");
    let frente = &part_faces(cabeca)[2];
    let largura_texels = (frente.uvs[2][0] - frente.uvs[0][0]).abs() * 64.0;
    assert!(
        largura_texels > 6.5,
        "frente da cabeca com {largura_texels:.1} texels (reducao voltou?)"
    );
    // Toda face do golem amostra dentro da camada 64×64.
    for part in &parts {
        for face in part_faces(part) {
            for uv in face.uvs {
                assert!(
                    (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]),
                    "UV do golem fora da camada: {uv:?}"
                );
            }
        }
    }
}

/// Bug 3 — folha no céu aberto: sem copa real por perto não nasce
/// folha/pólen/vaga-lume; com copa, a folha nasce nela e cai.
#[test]
fn folha_so_nasce_em_copa_e_cai() {
    let base = ContextoParticulas {
        vento: [5.0, 1.0],
        solar: 1.0,
        umidade: 0.5,
        vegetacao: 1.0,
        altura_solo: 131.0,
        ..ContextoParticulas::default()
    };
    let mut buf = vec![Particula::default(); MAX_PARTICULAS];
    // Céu aberto (voando sobre a floresta): zero folha/pólen.
    let n = particulas(42, 8_000_000, [0.0, 180.0, 0.0], &base, &mut buf);
    assert!(
        !buf[..n].iter().any(|p| matches!(
            p.tipo,
            TipoParticula::Folha | TipoParticula::Polen | TipoParticula::VagaLume
        )),
        "particula de vegetacao nasceu sem copa"
    );
    // Com copas: folha nasce junto de uma âncora e abaixo do topo.
    let copas = [[2, 138, 1], [-5, 139, 4], [7, 137, -6]];
    let ctx = ContextoParticulas { copas: &copas, ..base };
    let mut total_folhas = 0;
    for passo in 0..20u64 {
        let n = particulas(42, 8_000_000 + passo * 700, [0.0, 136.0, 0.0], &ctx, &mut buf);
        for p in &buf[..n] {
            if p.tipo != TipoParticula::Folha {
                continue;
            }
            total_folhas += 1;
            let perto = copas.iter().any(|c| {
                (p.pos[0] - (c[0] as f32 + 0.5)).abs() <= 1.61
                    && (p.pos[2] - (c[2] as f32 + 0.5)).abs() <= 1.61
                    && p.pos[1] < c[1] as f32
                    && p.pos[1] > c[1] as f32 - 6.0
            });
            assert!(perto, "folha longe de qualquer copa: {:?}", p.pos);
            assert!(p.tamanho <= 0.17, "folha gigante: {}", p.tamanho);
        }
    }
    assert!(total_folhas > 20, "quase nenhuma folha com copa presente");
}

/// Bug 4 — máquinas idênticas no criativo: frentes diferem de forma
/// legível (não só 2-3 pixels), glifo tem cobertura clara e o tier
/// MV não é o mesmo ícone do LV.
#[test]
fn maquinas_diferenciaveis_e_tier_distinto() {
    let frentes: Vec<_> = MAQUINAS.iter().map(machine_front_pixels).collect();
    for i in 0..frentes.len() {
        // Cobertura clara do glifo: pixels bem acima do painel escuro.
        let claros = frentes[i]
            .iter()
            .filter(|px| px[0] as u32 + px[1] as u32 + px[2] as u32 > 330)
            .count();
        assert!(
            claros >= 28,
            "{} glifo apagado: {claros} pixels claros",
            MAQUINAS[i].id
        );
        for j in i + 1..frentes.len() {
            let diferentes = frentes[i]
                .iter()
                .zip(&frentes[j])
                .filter(|(a, b)| a != b)
                .count();
            assert!(
                diferentes >= 36,
                "{} x {} quase identicas: {diferentes} pixels",
                MAQUINAS[i].id,
                MAQUINAS[j].id
            );
        }
    }
    // LV x MV: vértices do ícone diferem (pips de tier).
    let icone = |nome: &str| {
        let mut verts = Vec::new();
        assert!(push_own_icon(&mut verts, (-0.5, -0.5, 0.5, 0.5), nome), "{nome}");
        verts
            .iter()
            .map(|v| (v.position, v.color))
            .collect::<Vec<_>>()
    };
    assert_ne!(
        icone("gerador a carvao"),
        icone("gerador a carvao (media voltagem)"),
        "gerador LV e MV com o mesmo icone"
    );
    assert_ne!(icone("motor eletrico"), icone("triturador eletrico"));
}

/// Bug 1 (reforço) — projeção REAL do render: gira os cantos do
/// sprite/cubo pela pose (roll -> pitch -> yaw, mesma ordem de
/// `viewmodel_vertices`/`push_box_rot_tiles`) e projeta com FOV 70.
/// O teste de constantes acima não pegaria sinal de roll trocado no
/// render nem canto girado encostando na borda em 4:3. Frações de
/// tela: x 0=esquerda, y 0=topo.
#[test]
fn viewmodel_projecao_real_na_tela() {
    fn gira(v: [f32; 3], pitch: f32, yaw: f32, roll: f32) -> [f32; 3] {
        let (sr, cr) = roll.sin_cos();
        let v = [v[0] * cr - v[1] * sr, v[0] * sr + v[1] * cr, v[2]];
        let (sp, cp) = pitch.sin_cos();
        let v = [v[0], v[1] * cp - v[2] * sp, v[1] * sp + v[2] * cp];
        let (sy, cy) = yaw.sin_cos();
        [v[0] * cy + v[2] * sy, v[1], -v[0] * sy + v[2] * cy]
    }
    fn tela(p: [f32; 3], aspect: f32) -> (f32, f32) {
        let (x, y) = ndc(p, aspect);
        (0.5 + 0.5 * x, 0.5 - 0.5 * y)
    }
    // Diagonal da espada (cabo -0,25 -> ponta +0,27 ao longo dos
    // 45° do sprite, largura 0,08): ponta íngreme, sem tocar a
    // borda direita nem subir acima de ~60% da tela, em qualquer
    // proporção. Com o roll antigo (-0,42) a ponta caía para a
    // direita e o cabo invadia o centro — a captura do David.
    let p = pose(Categoria::Ferramenta);
    let d = std::f32::consts::FRAC_1_SQRT_2;
    let mut diagonal = Vec::new();
    for t in [-0.25f32, 0.27] {
        for s in [-0.04f32, 0.04] {
            diagonal.push([d * t - d * s, d * t + d * s, 0.0]);
        }
    }
    for aspect in [16.0 / 9.0, 4.0 / 3.0, 21.0 / 9.0] {
        let pts: Vec<(f32, f32)> = diagonal
            .iter()
            .map(|&v| {
                let r = gira(v, p.rot[0], p.rot[1], p.rot[2]);
                tela([p.pos[0] + r[0], p.pos[1] + r[1], p.pos[2] + r[2]], aspect)
            })
            .collect();
        let (xmin, xmax) = (
            pts.iter().map(|q| q.0).fold(f32::MAX, f32::min),
            pts.iter().map(|q| q.0).fold(f32::MIN, f32::max),
        );
        let (ymin, ymax) = (
            pts.iter().map(|q| q.1).fold(f32::MAX, f32::min),
            pts.iter().map(|q| q.1).fold(f32::MIN, f32::max),
        );
        assert!(xmax < 0.92, "ponta da espada na borda direita ({aspect:.2}): {xmax:.2}");
        assert!(xmin > 0.55, "cabo da espada invade o centro ({aspect:.2}): {xmin:.2}");
        assert!(ymin > 0.58, "ponta da espada alta demais ({aspect:.2}): {ymin:.2}");
        assert!(ymax - ymin < 0.40, "espada ocupa a tela ({aspect:.2}): {:.2}", ymax - ymin);
        // Íngreme: sobe mais do que anda para o lado.
        assert!(
            ymax - ymin > (xmax - xmin) * aspect * 0.9,
            "diagonal deitada ({aspect:.2}): dx={:.2} dy={:.2}",
            xmax - xmin,
            ymax - ymin
        );
    }
    // Bloco na mão: cubo girado inteiro dentro do canto inferior
    // direito (na captura ele tomava ~40% da largura e encostava
    // na borda direita e na base).
    let p = pose(Categoria::Bloco);
    let h = p.tamanho / 2.0;
    for aspect in [16.0 / 9.0, 4.0 / 3.0, 21.0 / 9.0] {
        let mut pts = Vec::new();
        for x in [-h, h] {
            for y in [-h, h] {
                for z in [-h, h] {
                    let r = gira([x, y, z], p.rot[0], p.rot[1], p.rot[2]);
                    pts.push(tela(
                        [p.pos[0] + r[0], p.pos[1] + r[1], p.pos[2] + r[2]],
                        aspect,
                    ));
                }
            }
        }
        let xmax = pts.iter().map(|q| q.0).fold(f32::MIN, f32::max);
        let ymin = pts.iter().map(|q| q.1).fold(f32::MAX, f32::min);
        let ymax = pts.iter().map(|q| q.1).fold(f32::MIN, f32::max);
        assert!(xmax < 0.90, "bloco encosta na direita ({aspect:.2}): {xmax:.2}");
        assert!(ymin > 0.62, "bloco sobe demais ({aspect:.2}): {ymin:.2}");
        assert!(ymax < 0.98, "bloco vaza pela base ({aspect:.2}): {ymax:.2}");
        assert!(ymax - ymin < 0.32, "bloco gigante ({aspect:.2}): {:.2}", ymax - ymin);
    }
}

/// Bug 2 (reforço) — o reempacotamento não pode sobrepor retângulos
/// (um sobrescreveria o outro na camada) e cada face do modelo tem
/// que cair dentro de exatamente um retângulo de destino, mapeando
/// de volta para o retângulo clássico da folha 128×128 (frente da
/// cabeça em (8,8), torso em (11,51), braço em (66,6), perna em
/// (42,5), nariz em (26,2)). Sem pacote, a folha procedural pinta
/// olhos na frente da cabeça no destino reempacotado.
#[test]
fn golem_retangulos_sem_sobreposicao_e_mapeados() {
    for (i, (_, [dx, dy], w, h)) in GOLEM_REPACK.iter().enumerate() {
        for (_, [ex, ey], ew, eh) in &GOLEM_REPACK[i + 1..] {
            let sobrepoe = dx < &(ex + ew) && ex < &(dx + w) && dy < &(ey + eh) && ey < &(dy + h);
            assert!(!sobrepoe, "retangulos do golem se sobrepoem na camada");
        }
    }
    // Frente (face 2) de cada parte -> retângulo na folha-fonte 128.
    let parts = mob_parts(MobKind::Golem, &MobModelParams::idle());
    let mut frentes_fonte: Vec<(i32, i32, i32, i32)> = Vec::new();
    for part in &parts {
        let PartTex::Sheet { sheet, uv, size, mirror } = part.tex else {
            panic!("parte do golem sem folha");
        };
        assert_eq!(sheet, EntitySheet::Golem);
        for face in 0..6 {
            let (x, y, rw, rh, _) = box_uv_rect(uv, size, mirror, face);
            let dentro = GOLEM_REPACK
                .iter()
                .filter(|(_, [dx, dy], w, h)| {
                    x >= *dx as f32
                        && y >= *dy as f32
                        && x + rw <= (dx + w) as f32
                        && y + rh <= (dy + h) as f32
                })
                .count();
            assert_eq!(dentro, 1, "face {face} fora de retangulo unico: ({x},{y},{rw},{rh})");
            if face == 2 {
                let ([sx, sy], [dx, dy], _, _) = GOLEM_REPACK
                    .iter()
                    .find(|(_, [dx, dy], w, h)| {
                        x >= *dx as f32
                            && y >= *dy as f32
                            && x + rw <= (dx + w) as f32
                            && y + rh <= (dy + h) as f32
                    })
                    .unwrap();
                frentes_fonte.push((
                    (*sx as f32 + x - *dx as f32) as i32,
                    (*sy as f32 + y - *dy as f32) as i32,
                    rw as i32,
                    rh as i32,
                ));
            }
        }
    }
    for esperado in [(8, 8, 8, 10), (11, 51, 18, 12), (66, 6, 4, 30), (42, 5, 6, 16), (26, 2, 2, 4)] {
        assert!(
            frentes_fonte.contains(&esperado),
            "frente {esperado:?} nao mapeia para a folha classica: {frentes_fonte:?}"
        );
    }
    // Procedural (sem pacote): olhos escuros dentro da frente da
    // cabeça reempacotada (destino x 40..48, y 8..18) e torso
    // pintado (x 11..29, y 52..64) — nada de rosto em branco.
    let folha = procedural_sheet(EntitySheet::Golem);
    let px = |x: usize, y: usize| {
        let i = (y * 64 + x) * 4;
        [folha[i], folha[i + 1], folha[i + 2], folha[i + 3]]
    };
    let escuros = (8..18)
        .flat_map(|y| (40..48).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = px(x, y);
            p[3] == 255 && (p[0] as u32 + p[1] as u32 + p[2] as u32) < 180
        })
        .count();
    assert!(escuros >= 4, "olhos do golem procedural sumiram: {escuros}");
    let torso_opaco = (52..64)
        .flat_map(|y| (11..29).map(move |x| (x, y)))
        .filter(|&(x, y)| px(x, y)[3] == 255)
        .count();
    assert_eq!(torso_opaco, 18 * 12, "frente do torso procedural com buraco");
}
