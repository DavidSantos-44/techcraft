//! Interface: fonte 5x11 com acentos e layout de menus sem
//! sobreposição. Nasceu do feedback real do David (foto das
//! Configurações em 1280x720, 2026-12-12): título sobre a ajuda e
//! rótulo sobre o valor em várias linhas. Estes testes garantem, em
//! vários aspects, que cada texto cabe na sua caixa e que nenhuma
//! caixa de texto toca outra.

use jogo_voxel::hud::{
    build_cpu_ui, build_terminal_ui, build_trade_ui,
    cpu_layout, fit_px_h, glyph_has_ink, terminal_layout, text_rect, text_width,
    trade_layout, CpuPatternView, SlotView, TerminalEntryView, TerminalScroll,
    TradeOfferView,
};
use jogo_voxel::shell::{
    build_settings_screen, confirm_delete_buttons, create_buttons, create_field_rects,
    death_buttons, error_buttons, menu_panel_rect, panel_subtitle_box, panel_title_box,
    pause_buttons, settings_buttons, settings_row_rects, settings_row_text_boxes,
    title_buttons, world_row_rects, worlds_buttons, MenuRect, SettingId, Settings,
    SETTINGS_SUBTITLE, SETTINGS_TITLE,
};

/// Aspects de janela menor, foto do David (1280x720), maior e extremos.
const ASPECTS: [f32; 6] = [0.75, 1.0, 4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0, 3.0];

fn overlaps(a: MenuRect, b: MenuRect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

fn inside(inner: MenuRect, outer: MenuRect) -> bool {
    inner.x0 >= outer.x0 - 1e-6
        && inner.x1 <= outer.x1 + 1e-6
        && inner.y0 >= outer.y0 - 1e-6
        && inner.y1 <= outer.y1 + 1e-6
}

#[test]
fn fonte_cobre_acentos_minusculas_e_pontuacao() {
    for ch in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789".chars() {
        assert!(glyph_has_ink(ch), "sem glifo: {ch}");
    }
    for ch in "ÁÀÂÃÉÊÍÓÔÕÚÇáàâãéêíóôõúç".chars() {
        assert!(glyph_has_ink(ch), "sem glifo acentuado: {ch}");
    }
    for ch in ".,:;!?-+/()<>%='\"_*#@&$°•×".chars() {
        assert!(glyph_has_ink(ch), "sem glifo de pontuação: {ch}");
    }
    assert!(!glyph_has_ink(' '));
    assert!(!glyph_has_ink('☃'));
}

#[test]
fn largura_de_texto_conta_caracteres_nao_bytes() {
    let aspect = 16.0 / 9.0;
    // "MÚSICA" tem 6 caracteres (7 bytes): mesma largura de "MUSICA".
    assert_eq!(
        text_width("MÚSICA", 0.014, aspect),
        text_width("MUSICA", 0.014, aspect)
    );
    assert_eq!(
        text_width("Configurações", 0.014, aspect),
        text_width("Configuracoes", 0.014, aspect)
    );
    // fit_px_h: texto que não cabe encolhe até caber exatamente.
    let px = fit_px_h("VOLUME DA MÚSICA", 0.30, 0.02, aspect);
    assert!(px < 0.02);
    assert!(text_width("VOLUME DA MÚSICA", px, aspect) <= 0.30 + 1e-6);
    // Texto que já cabe mantém o tamanho pedido.
    assert_eq!(fit_px_h("VOLUME", 0.30, 0.02, aspect), 0.02);
}

#[test]
fn configuracoes_rotulo_e_valor_cabem_sem_se_tocar() {
    // Valores reais + piores casos de cada linha.
    let padrao = Settings::default();
    let piores = [
        "< BONITO >",
        "< 10 >",
        "< 100% >",
        "< NÃO >",
        "< DESLIGADA >",
        "< 100% >",
        "< 2.0X >",
        "< 110 >",
        "< NÃO >",
        "< PACÍFICO >",
        "< SIM >",
    ];
    for aspect in ASPECTS {
        let panel = menu_panel_rect(aspect);
        let (title_box, _) = panel_title_box(aspect, SETTINGS_TITLE);
        let (subtitle_box, _) = panel_subtitle_box(aspect, SETTINGS_SUBTITLE);
        assert!(inside(title_box, panel), "título fora do painel {aspect}");
        assert!(inside(subtitle_box, panel), "ajuda fora do painel {aspect}");
        assert!(
            !overlaps(title_box, subtitle_box),
            "título sobre a ajuda (aspect {aspect}): {title_box:?} x {subtitle_box:?}"
        );

        let rows = settings_row_rects(aspect);
        assert_eq!(rows.len(), SettingId::ALL.len());
        let mut previous_text: Option<MenuRect> = None;
        let mut current_text: Option<MenuRect> = None;
        for (i, (row, id)) in rows.iter().zip(SettingId::ALL.iter()).enumerate() {
            assert!(inside(*row, panel), "linha {i} fora do painel {aspect}");
            assert!(
                !overlaps(subtitle_box, *row),
                "ajuda sobre a primeira linha {aspect}"
            );
            for value in [
                format!("< {} >", padrao.value_text(*id)),
                piores[i].to_string(),
            ] {
                let (label_box, value_box, px_h) =
                    settings_row_text_boxes(aspect, *row, id.label(), &value);
                // Legível: nunca encolhe abaixo de ~11px de altura de
                // maiúscula numa janela de 720p (5 * px_h * 360).
                assert!(px_h >= 0.006, "fonte miúda demais {aspect} {value}: {px_h}");
                // Horizontalmente dentro da linha, com margem.
                assert!(label_box.x0 >= row.x0, "rótulo vaza à esquerda {aspect}");
                assert!(value_box.x1 <= row.x1 + 1e-6, "valor vaza à direita {aspect}");
                // O coração do bug da foto: rótulo e valor não se tocam.
                assert!(
                    label_box.x1 < value_box.x0,
                    "rótulo sobre o valor (aspect {aspect}, {} x {value}): {:?} x {:?}",
                    id.label(),
                    label_box,
                    value_box
                );
                // Caixas de linhas vizinhas também não se tocam.
                if let Some(prev) = previous_text {
                    assert!(
                        !overlaps(prev, label_box) && !overlaps(prev, value_box),
                        "texto de linhas vizinhas se toca {aspect}"
                    );
                }
                current_text = Some(MenuRect::new(
                    label_box.x0.min(value_box.x0),
                    label_box.y0.min(value_box.y0),
                    label_box.x1.max(value_box.x1),
                    label_box.y1.max(value_box.y1),
                ));
            }
            previous_text = current_text;
        }
        // Botão Voltar abaixo das linhas, dentro do painel.
        let back = settings_buttons(aspect).remove(0);
        assert!(inside(back.rect, panel), "Voltar fora do painel {aspect}");
        assert!(!overlaps(back.rect, *rows.last().unwrap()));
    }
}

#[test]
fn painel_e_titulos_das_telas_com_lista() {
    for aspect in ASPECTS {
        let panel = menu_panel_rect(aspect);
        assert!(panel.x0 >= -1.0 && panel.x1 <= 1.0);
        assert!(panel.y0 >= -1.0 && panel.y1 <= 1.0);
        for (title, subtitle) in [
            ("SEUS MUNDOS", "Enter abre - setas escolhem - Del apaga"),
            ("NOVO MUNDO", "Tab troca de campo - seed vazia = aleatória"),
            (SETTINGS_TITLE, SETTINGS_SUBTITLE),
        ] {
            let (title_box, _) = panel_title_box(aspect, title);
            let (subtitle_box, _) = panel_subtitle_box(aspect, subtitle);
            assert!(inside(title_box, panel), "{title} fora do painel {aspect}");
            assert!(inside(subtitle_box, panel), "ajuda de {title} fora {aspect}");
            assert!(!overlaps(title_box, subtitle_box), "{title} sobre a ajuda {aspect}");
        }
        // Linhas de mundo e campos de criação dentro do painel e
        // abaixo da ajuda.
        let (_, _) = panel_subtitle_box(aspect, SETTINGS_SUBTITLE);
        let (subtitle_box, _) = panel_subtitle_box(aspect, "Enter abre - setas escolhem - Del apaga");
        for rect in world_row_rects(aspect) {
            assert!(inside(rect, panel), "linha de mundo fora {aspect}");
            assert!(!overlaps(subtitle_box, rect), "ajuda sobre mundo {aspect}");
        }
        for rect in create_field_rects(aspect) {
            assert!(inside(rect, panel), "campo fora do painel {aspect}");
            // Rótulo do campo fica acima dele sem tocar a ajuda.
            let label_top = rect.y1 + 0.070;
            let (x0, y0, x1, y1) =
                text_rect("Seed (número ou texto)", rect.x0, label_top, 0.010, aspect);
            let label_box = MenuRect::new(x0, y0, x1, y1);
            assert!(!overlaps(label_box, rect), "rótulo sobre o campo {aspect}");
            assert!(!overlaps(subtitle_box, label_box), "ajuda sobre rótulo {aspect}");
        }
        for button in worlds_buttons(aspect, true)
            .into_iter()
            .chain(create_buttons(aspect))
        {
            assert!(inside(button.rect, panel), "botão fora do painel {aspect}");
        }
    }
}

#[test]
fn rotulos_de_botao_cabem_no_botao() {
    for aspect in ASPECTS {
        let conjuntos = [
            title_buttons(aspect, true),
            pause_buttons(aspect),
            death_buttons(aspect),
            worlds_buttons(aspect, true),
            create_buttons(aspect),
            settings_buttons(aspect),
            confirm_delete_buttons(aspect),
            error_buttons(aspect),
        ];
        for buttons in conjuntos {
            for button in buttons {
                let px_h = fit_px_h(&button.label, button.rect.width() * 0.92, 0.016, aspect);
                assert!(
                    text_width(&button.label, px_h, aspect) <= button.rect.width() * 0.92 + 1e-6,
                    "rótulo {} estoura o botão {aspect}",
                    button.label
                );
                assert!(px_h >= 0.0065, "rótulo {} miúdo demais {aspect}: {px_h}", button.label);
                // Altura das maiúsculas dentro da altura do botão.
                assert!(5.0 * px_h <= button.rect.height() + 1e-6);
            }
        }
    }
}

#[test]
fn tela_de_configuracoes_gera_geometria_dentro_da_tela() {
    let padrao = Settings::default();
    let rows: Vec<(String, String)> = SettingId::ALL
        .iter()
        .map(|id| (id.label().to_string(), format!("< {} >", padrao.value_text(*id))))
        .collect();
    for aspect in ASPECTS {
        let back = settings_buttons(aspect).remove(0);
        let verts = build_settings_screen(aspect, &rows, 0, None, &back, false);
        assert!(verts.len() > 1000);
        assert!(
            verts
                .iter()
                .all(|v| v.position[0].abs() <= 1.001 && v.position[1].abs() <= 1.001),
            "vértice fora da tela {aspect}"
        );
    }
}

#[test]
fn huds_com_texto_longo_ficam_dentro_da_tela() {
    let aspect = 16.0 / 9.0;
    let inventory = [SlotView::default(); 36];
    let nome_longo = "Barra de ferro fundido especial da montanha distante x64";

    // Terminal: nome longo + quantidade grande na mesma linha.
    let layout = terminal_layout(aspect);
    let entries: Vec<TerminalEntryView> = (0..10)
        .map(|_| TerminalEntryView {
            name: nome_longo.to_string(),
            count: 16384,
            craftable: true,
            color: [0.8, 0.8, 0.85, 1.0],
        })
        .collect();
    let verts = build_terminal_ui(
        aspect,
        &layout,
        &entries,
        TerminalScroll::default(),
        250,
        "busca bem longa para filtrar a lista inteira do terminal",
        "Rede ligada - 32 dispositivos - energia sobrando para tudo",
        &inventory,
        None,
        (0.0, 0.0),
    );
    assert!(verts.iter().all(|v| v.position[0].abs() <= 1.001 && v.position[1].abs() <= 1.001));

    // Comércio: título, subtítulo e ofertas longas.
    let layout = trade_layout(aspect);
    let offers: Vec<TradeOfferView> = (0..10)
        .map(|i| TradeOfferView {
            cost: SlotView { color: Some([0.9, 0.8, 0.3, 1.0]), count: 20, ..Default::default() },
            result: SlotView { color: Some([0.1, 0.85, 0.42, 1.0]), count: 1, ..Default::default() },
            label: "20 xícaras de café torrado = 1 esmeralda brilhante".to_string(),
            uses: i as u8,
            max_uses: 16,
            locked: i >= 2,
            affordable: i == 0,
        })
        .collect();
    let verts = build_trade_ui(
        aspect,
        &layout,
        "FAZENDEIRO - NÍVEL 5 MESTRE DA COLHEITA",
        "XP de comércio 1234 - preço sobe com uso, descansa de dia na estação",
        &offers,
        &inventory,
        None,
        (0.0, 0.0),
    );
    assert!(verts.iter().all(|v| v.position[0].abs() <= 1.001 && v.position[1].abs() <= 1.001));

    // CPU: padrões com nome longo e status/detalhe longos.
    let layout = cpu_layout(aspect);
    let patterns: Vec<CpuPatternView> = (0..9)
        .map(|_| CpuPatternView {
            name: nome_longo.to_string(),
            output_count: 64,
            color: [0.7, 0.5, 0.9, 1.0],
        })
        .collect();
    let verts = build_cpu_ui(
        aspect,
        &layout,
        &[SlotView::default(); 9],
        SlotView::default(),
        &patterns,
        "Trabalhando: faltam ingredientes na rede de armazenamento",
        "Falta: 128x barra de ferro, 64x fio de cobre, 32x placa de ouro",
        &inventory,
        None,
        (0.0, 0.0),
    );
    assert!(verts.iter().all(|v| v.position[0].abs() <= 1.001 && v.position[1].abs() <= 1.001));
}
