//! Etapa v-telas-chefes (2026-12-12): telas antigas no estilo do
//! menu principal (mundos/criar/configurações/pausa/morte/erro/
//! carregamento) e dragão/wither-chefe em caixas estilo vanilla
//! com UV de folha. Estes testes travam layout (sem sobreposição,
//! dentro da tela em proporções extremas), geometria/UV dos chefes
//! e a animação (asas, mandíbula, cauda, cabeças do wither).

use jogo_voxel::hud::HudVertex;
use jogo_voxel::mob_model::{
    box_uv_rect, dragon_parts, model_bounds, part_faces, procedural_sheet, wither_parts,
    EntitySheet, MobPart, PartTex, ENTITY_SHEET_COUNT,
};
use jogo_voxel::shell::{
    build_create_screen, build_death_screen, build_loading_screen, build_menu_screen,
    build_settings_screen, build_worlds_screen, confirm_delete_buttons, create_buttons,
    create_field_rects, death_buttons, error_buttons, menu_panel_rect, pause_buttons,
    settings_buttons, settings_row_rects, world_row_rects, worlds_buttons, MenuRect, SettingId,
    Settings, WorldRowView,
};

const ASPECTS: [f32; 5] = [16.0 / 9.0, 21.0 / 9.0, 4.0 / 3.0, 1.0, 0.8];

fn assert_on_screen(name: &str, verts: &[HudVertex]) {
    assert!(!verts.is_empty(), "{name} sem vértices");
    assert_eq!(verts.len() % 3, 0, "{name} vértices não múltiplos de 3");
    for v in verts {
        assert!(
            v.position[0].is_finite() && v.position[1].is_finite(),
            "{name} vértice não finito"
        );
        assert!(
            (-1.02..=1.02).contains(&v.position[0]) && (-1.02..=1.02).contains(&v.position[1]),
            "{name} vértice fora da tela: {:?}",
            v.position
        );
    }
}

fn overlaps(a: MenuRect, b: MenuRect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

fn sample_rows() -> Vec<WorldRowView> {
    (0..4)
        .map(|i| WorldRowView {
            name: format!("Mundo {i}"),
            detail: "sobrevivência - seed 123 - 12/12/2026 - 1,0 MB".to_string(),
        })
        .collect()
}

#[test]
fn telas_novas_cabem_na_tela_em_qualquer_proporcao() {
    for aspect in ASPECTS {
        let rows = sample_rows();
        let buttons = worlds_buttons(aspect, true);
        assert_on_screen(
            "mundos",
            &build_worlds_screen(aspect, &rows, Some(1), Some(2), &buttons, 0, None, None),
        );
        assert_on_screen(
            "mundos-vazio",
            &build_worlds_screen(aspect, &[], None, None, &worlds_buttons(aspect, false), 1, None, None),
        );
        assert_on_screen(
            "mundos-apagar",
            &build_worlds_screen(
                aspect,
                &rows,
                Some(0),
                None,
                &confirm_delete_buttons(aspect),
                1,
                None,
                Some("Apagar Mundo 0 para sempre?"),
            ),
        );
        assert_on_screen(
            "criar",
            &build_create_screen(
                aspect,
                ["Mundo novo", "(aleatória)", "< sobrevivência >"],
                0,
                &create_buttons(aspect),
                0,
                None,
            ),
        );
        let settings = Settings::default();
        let setting_rows: Vec<(String, String)> = SettingId::ALL
            .iter()
            .map(|id| (id.label().to_string(), format!("< {} >", settings.value_text(*id))))
            .collect();
        let back = settings_buttons(aspect).remove(0);
        assert_on_screen(
            "configuracoes",
            &build_settings_screen(aspect, &setting_rows, 0, Some(1), &back, false),
        );
        assert_on_screen(
            "pausa",
            &build_menu_screen(aspect, "PAUSADO", "O mundo parou", &pause_buttons(aspect), 0, None),
        );
        assert_on_screen(
            "morte",
            &build_death_screen(aspect, "Nível 3", &death_buttons(aspect), 0, None),
        );
        assert_on_screen(
            "erro",
            &build_menu_screen(aspect, "ERRO", "arquivo intacto", &error_buttons(aspect), 0, None),
        );
        assert_on_screen("carregamento", &build_loading_screen(aspect, "Abrindo", 0.5));
    }
}

#[test]
fn layout_sem_sobreposicao_entre_conteudo_e_botoes() {
    for aspect in ASPECTS {
        let panel = menu_panel_rect(aspect);
        // Linhas de mundo dentro do painel e acima dos botões.
        let buttons = worlds_buttons(aspect, true);
        for row in world_row_rects(aspect) {
            assert!(row.x0 >= panel.x0 - 0.01 && row.x1 <= panel.x1 + 0.01);
            for button in &buttons {
                assert!(!overlaps(row, button.rect), "linha de mundo sobre botão");
            }
        }
        // Campos de criar acima dos botões, sem se tocar.
        let fields = create_field_rects(aspect);
        for (i, field) in fields.iter().enumerate() {
            for other in fields.iter().skip(i + 1) {
                assert!(!overlaps(*field, *other), "campos se sobrepõem");
            }
            for button in create_buttons(aspect) {
                assert!(!overlaps(*field, button.rect), "campo sobre botão");
            }
        }
        // Linhas de configuração acima do Voltar.
        let back = settings_buttons(aspect).remove(0);
        for row in settings_row_rects(aspect) {
            assert!(!overlaps(row, back.rect), "linha de config sobre Voltar");
        }
    }
}

#[test]
fn estados_visuais_mudam_a_geometria() {
    let aspect = 16.0 / 9.0;
    let rows = sample_rows();
    let buttons = worlds_buttons(aspect, true);
    let base = build_worlds_screen(aspect, &rows, Some(0), None, &buttons, 0, None, None);
    assert_ne!(
        base,
        build_worlds_screen(aspect, &rows, Some(1), None, &buttons, 0, None, None),
        "seleção de mundo não muda o desenho"
    );
    assert_ne!(
        base,
        build_worlds_screen(aspect, &rows, Some(0), Some(2), &buttons, 0, None, None),
        "hover de mundo não muda o desenho"
    );
    let create = create_buttons(aspect);
    assert_ne!(
        build_create_screen(aspect, ["A", "1", "< criativo >"], 0, &create, 0, None),
        build_create_screen(aspect, ["A", "1", "< criativo >"], 2, &create, 0, None),
        "foco do campo não muda o desenho"
    );
}

#[test]
fn dragao_proporcoes_e_uv_dentro_da_folha() {
    let parts = dragon_parts(0.12);
    assert!(parts.len() >= 30, "dragão com peças de menos: {}", parts.len());
    let (min, max) = model_bounds(&parts);
    let span = max.x - min.x;
    let length = max.z - min.z;
    assert!((8.0..=12.5).contains(&span), "envergadura fora do esperado: {span}");
    assert!((7.5..=11.0).contains(&length), "comprimento fora do esperado: {length}");
    assert!(min.z < -3.5, "cabeça não projeta à frente: {}", min.z);
    assert!(max.z > 3.5, "cauda não projeta atrás: {}", max.z);
    for part in &parts {
        match part.tex {
            PartTex::Sheet { sheet, uv, size, mirror } => {
                assert_eq!(sheet, EntitySheet::Dragon);
                let (sw, sh) = sheet.size();
                for face in 0..6 {
                    let (x, y, w, h, _) = box_uv_rect(uv, size, mirror, face);
                    assert!(
                        x >= 0.0 && y >= 0.0 && x + w <= sw && y + h <= sh,
                        "UV do dragão fora da folha: face {face} ({x},{y},{w},{h})"
                    );
                }
            }
            PartTex::Flat { sheet, rect, .. } => {
                assert_eq!(sheet, EntitySheet::Dragon);
                let (sw, sh) = sheet.size();
                assert!(rect[0] >= 0.0 && rect[1] >= 0.0);
                assert!(rect[0] + rect[2] <= sw && rect[1] + rect[3] <= sh);
            }
            PartTex::Tile { .. } | PartTex::CrossPlant{..} => panic!("dragão com tile legado, esperado folha"),
        }
        for face in part_faces(part) {
            assert_eq!(face.tile, EntitySheet::Dragon.layer());
            for uv in face.uvs {
                assert!((0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]));
            }
        }
    }
}

/// Winding CCW visto de fora em toda face dos chefes (pipeline
/// CCW + cull de costas): normal geométrica dos cantos alinhada
/// com `face.normal`, inclusive membrana plana (laterais
/// degeneradas de área zero são a única exceção). O fundo da
/// caixa era invertido e sumia na GPU (2026-12-12).
fn assert_winding(parts: &[MobPart], label: &str) {
    for (pi, part) in parts.iter().enumerate() {
        for (fi, face) in part_faces(part).iter().enumerate() {
            let c = face.corners;
            for tri in [[0usize, 1, 2], [0, 2, 3]] {
                let geo = (c[tri[1]] - c[tri[0]]).cross(c[tri[2]] - c[tri[0]]);
                if matches!(part.tex, PartTex::Flat { .. }) && fi > 1 {
                    assert!(geo.length() < 1e-9, "{label} parte {pi} face {fi}: lateral de membrana não degenerada");
                    continue;
                }
                assert!(geo.length() > 1e-9, "{label} parte {pi} face {fi}: face degenerada");
                let align = geo.normalized().dot(face.normal.normalized());
                assert!(
                    align > 0.999,
                    "{label} parte {pi} face {fi} tri {tri:?}: winding invertido (alinhamento {align:.3})"
                );
            }
        }
    }
}

#[test]
fn winding_dos_chefes_aponta_para_fora() {
    for t in [0.0, 0.12, 0.7, 1.9, 4.3] {
        assert_winding(&dragon_parts(t), &format!("dragão t={t}"));
        for sheet in [
            EntitySheet::WitherBoss,
            EntitySheet::WitherArmor,
            EntitySheet::WitherInvulnerable,
        ] {
            assert_winding(&wither_parts(t, sheet), &format!("wither {sheet:?} t={t}"));
        }
    }
    // UVs corrigidos na auditoria de alfa com o pacote real:
    // segmento do pescoço/cauda em (196,0) e osso da asa em
    // (112,88) — os offsets antigos caíam em área transparente.
    let parts = dragon_parts(0.12);
    let uvs: Vec<[f32; 2]> = parts
        .iter()
        .filter_map(|p| match p.tex {
            PartTex::Sheet { uv, .. } => Some(uv),
            _ => None,
        })
        .collect();
    assert!(uvs.contains(&[196.0, 0.0]), "segmento fora de (196,0): {uvs:?}");
    assert!(uvs.contains(&[112.0, 88.0]), "osso da asa fora de (112,88)");
    assert!(uvs.contains(&[192.0, 104.0]), "pé fora de (192,104)");
    assert!(!uvs.contains(&[180.0, 0.0]), "offset transparente (180,0) voltou");
    assert!(!uvs.contains(&[160.0, 104.0]), "canela meio transparente voltou");
}

#[test]
fn dragao_anima_asas_mandibula_e_cauda() {
    let wing_tip_y = |t: f32| model_bounds(&dragon_parts(t)).1.y;
    assert!(
        (wing_tip_y(0.30) - wing_tip_y(0.90)).abs() > 0.5,
        "asas não batem: {} vs {}",
        wing_tip_y(0.30),
        wing_tip_y(0.90)
    );
    // Mandíbula: a frente da cabeça desce quando abre (t com seno alto).
    let head_min_y = |t: f32| {
        dragon_parts(t)
            .iter()
            .filter(|p| p.max.z < -3.0)
            .flat_map(|p| p.corners())
            .map(|c| c.y)
            .fold(f32::INFINITY, f32::min)
    };
    assert!(
        (head_min_y(0.2) - head_min_y(1.1)).abs() > 0.02,
        "mandíbula/cabeça não anima"
    );
    // Cauda ondula lateralmente.
    let tail_cx = |t: f32| {
        // Centro do último segmento da cauda (índice 19).
        let parts = dragon_parts(t);
        let corners = parts[19].corners();
        corners.iter().map(|c| c.x).sum::<f32>() / corners.len() as f32
    };
    assert!((tail_cx(0.0) - tail_cx(0.7)).abs() > 0.01, "cauda não ondula");
}

#[test]
fn wither_tres_cabecas_costelas_e_cauda() {
    let parts = wither_parts(0.8, EntitySheet::WitherBoss);
    assert_eq!(parts.len(), 10, "wither: costelas+4 coluna+3 cabeças+2 pescoços");
    let (min, max) = model_bounds(&parts);
    assert!((1.6..=2.3).contains(&(max.x - min.x)), "largura: {}", max.x - min.x);
    assert!((2.6..=3.6).contains(&(max.y - min.y)), "altura: {}", max.y - min.y);
    // Cabeças: central mais alta que as laterais.
    let head_tops: Vec<f32> = parts
        .iter()
        .filter(|p| p.max.y > 1.0)
        .map(|p| p.max.y)
        .collect();
    assert!(head_tops.len() >= 3, "cabeças não encontradas: {head_tops:?}");
    for part in &parts {
        let PartTex::Sheet { sheet, uv, size, mirror } = part.tex else {
            panic!("wither sem folha de entidade");
        };
        assert_eq!(sheet, EntitySheet::WitherBoss);
        let (sw, sh) = sheet.size();
        for face in 0..6 {
            let (x, y, w, h, _) = box_uv_rect(uv, size, mirror, face);
            assert!(x >= 0.0 && y >= 0.0 && x + w <= sw && y + h <= sh);
        }
    }
    // Variantes trocam a camada da folha (armadura/invulnerável).
    let layer_of = |sheet| {
        wither_parts(0.0, sheet)
            .iter()
            .map(|p| part_faces(p)[2].tile)
            .collect::<Vec<_>>()
    };
    assert_ne!(layer_of(EntitySheet::WitherBoss), layer_of(EntitySheet::WitherArmor));
    assert_ne!(
        layer_of(EntitySheet::WitherBoss),
        layer_of(EntitySheet::WitherInvulnerable)
    );
    // Cabeças laterais giram com o tempo.
    let yaw_sum = |t: f32| wither_parts(t, EntitySheet::WitherBoss).iter().map(|p| p.yaw).sum::<f32>();
    assert!((yaw_sum(0.0) - yaw_sum(1.3)).abs() > 0.05, "cabeças não animam");
}

#[test]
fn folhas_procedurais_dos_chefes_tem_forma_e_olhos() {
    // A folha nova é um apêndice; não pode deslocar as folhas existentes.
    assert_eq!(EntitySheet::Dragon as usize, 17);
    assert_eq!(EntitySheet::WitherBoss as usize, 18);
    assert_eq!(EntitySheet::Creeper as usize, 27);
    assert_eq!(EntitySheet::EnderChest as usize, 28);
    assert_eq!(EntitySheet::EnderChest.layer(), jogo_voxel::texture::TILE_ENDER_CHEST_SHEET);
    let dragon = procedural_sheet(EntitySheet::Dragon);
    assert_eq!(dragon.len(), 64 * 64 * 4);
    let opaque = dragon.chunks_exact(4).filter(|px| px[3] > 0).count();
    let clear = dragon.chunks_exact(4).filter(|px| px[3] == 0).count();
    assert!(opaque > 400 && clear > 400, "folha do dragão sem forma: {opaque}/{clear}");
    // Olhos roxos brilhantes na folha procedural.
    assert!(
        dragon
            .chunks_exact(4)
            .any(|px| px[0] > 180 && px[1] < 140 && px[2] > 200),
        "sem olhos roxos procedurais"
    );
    let wither = procedural_sheet(EntitySheet::WitherBoss);
    assert!(
        wither
            .chunks_exact(4)
            .any(|px| px[0] > 220 && px[1] > 220 && px[2] > 220),
        "sem olhos brancos procedurais"
    );
    assert_ne!(wither, procedural_sheet(EntitySheet::WitherArmor));
    assert_ne!(wither, procedural_sheet(EntitySheet::WitherInvulnerable));
    // Camadas únicas no atlas.
    let mut layers: Vec<u16> = EntitySheet::ALL.iter().map(|s| s.layer()).collect();
    layers.sort_unstable();
    layers.dedup();
    assert_eq!(layers.len(), ENTITY_SHEET_COUNT as usize);
}
