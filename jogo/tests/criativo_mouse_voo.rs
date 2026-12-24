//! Criativo + mouse + voo (bugs reais do David, 2026-12-12 21:25,
//! v-modelos-bloco): inventário criativo sem os itens, mouse solto
//! ao fechar o inventário e toque duplo de espaço sem voar.
//!
//! Trava: catálogo = todos os itens públicos (tech/cinética/
//! digital inclusos) paginado e com busca; clique na grade pega
//! pilha cheia/1; transição de captura do ponteiro; detector de
//! toque duplo; física do voo (sem gravidade, sobe/desce, pouso).

use std::collections::HashSet;

use jogo_voxel::block::STONE;
use jogo_voxel::hud::{
    build_creative_ui, creative_catalog, creative_clamp_page, creative_filter,
    creative_hit_test, creative_layout, creative_page_range, creative_pages, creative_pick,
    CreativeHit, SlotView, CREATIVE_PAGE_SIZE,
};
use jogo_voxel::item::{
    ItemRegistry, ItemStack, ITEM_CONDUIT_BASIC, ITEM_DIAMOND_PICKAXE, ITEM_ELYTRA,
    ITEM_ENCHANTED_BOOK, ITEM_GENERATOR, ITEM_SHAFT, ITEM_SHULKER_BOX, ITEM_STORAGE_CELL_1K, ITEM_STONE,
};
use jogo_voxel::keys::{should_capture_pointer, DoubleTap, DOUBLE_TAP_WINDOW_SECS};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::physics::{Player, FLY_SPEED};
use jogo_voxel::world::World;

fn center(rect: (f32, f32, f32, f32)) -> (f32, f32) {
    ((rect.0 + rect.2) / 2.0, (rect.1 + rect.3) / 2.0)
}

#[test]
fn catalogo_criativo_tem_todos_os_itens_publicos_sem_itens_que_exigem_dados() {
    let registry = ItemRegistry::new();
    let catalog = creative_catalog(&registry);

    // A caixa precisa de identidade e o livro, de encantamento armazenado.
    // IDs históricos de uma espécie já representada não são itens públicos;
    // a lista é explícita, não derivada do catálogo que estamos testando.
    use jogo_voxel::item::{ITEM_DARK_OAK_PLANKS, ITEM_DARK_OAK_PLANKS_MINOR, ITEM_BREEZE_ROD};
    let mut hidden = HashSet::from([ITEM_SHULKER_BOX, ITEM_ENCHANTED_BOOK, ITEM_DARK_OAK_PLANKS_MINOR]);
    #[cfg(feature="qa-camaras")]
    hidden.insert(jogo_voxel::camara_desafio::HASTE);
    for id in &hidden { assert!(registry.get(*id).is_some(), "ID legado/especial não registrado {id:?}"); }
    let registrados: HashSet<_> = registry.ids().filter(|id| !hidden.contains(id)).collect();
    let no_catalogo: HashSet<_> = catalog.iter().copied().collect();
    assert_eq!(catalog.len(), registrados.len());
    for id in &hidden{assert!(!no_catalogo.contains(id), "ID privado duplicado no catálogo {id:?}");}
    assert_eq!(catalog.iter().filter(|&&id|id==ITEM_DARK_OAK_PLANKS).count(),1);
    assert_eq!(catalog.iter().filter(|&&id|id==ITEM_BREEZE_ROD).count(),1);
    assert_eq!(no_catalogo, registrados);

    // Construção, ferramenta, tech, cinética, digital e élitros.
    for item in [
        ITEM_STONE,
        ITEM_DIAMOND_PICKAXE,
        ITEM_GENERATOR,
        ITEM_CONDUIT_BASIC,
        ITEM_SHAFT,
        ITEM_STORAGE_CELL_1K,
        ITEM_ELYTRA,
    ] {
        assert!(no_catalogo.contains(&item), "faltou {item:?} no catálogo");
    }

    // A paginação cobre o catálogo inteiro, página a página.
    let pages = creative_pages(catalog.len());
    assert!(pages > 1, "catálogo grande demais para uma página só");
    let mut vistos = Vec::new();
    for page in 0..pages {
        let range = creative_page_range(page, catalog.len());
        assert!(range.end - range.start <= CREATIVE_PAGE_SIZE);
        vistos.extend_from_slice(&catalog[range]);
    }
    assert_eq!(vistos, catalog);
    // Página fora do intervalo é presa na última.
    assert_eq!(creative_clamp_page(999, catalog.len()), pages - 1);
    assert_eq!(creative_pages(0), 1);
}

#[test]
fn busca_criativa_casa_nome_interno_e_oficial_sem_acento() {
    let registry = ItemRegistry::new();
    let catalog = creative_catalog(&registry);
    let identidade: fn(&str) -> &str = |name| name;

    // Busca vazia = catálogo inteiro.
    assert_eq!(creative_filter(&catalog, &registry, "", &identidade), catalog);
    assert_eq!(creative_filter(&catalog, &registry, "  ", &identidade), catalog);

    // Tech/cinética/digital acháveis pelo nome, caixa/acento livres.
    let conduites = creative_filter(&catalog, &registry, "CONDUÍTE", &identidade);
    assert!(conduites.contains(&ITEM_CONDUIT_BASIC), "{conduites:?}");
    let celulas = creative_filter(&catalog, &registry, "celula", &identidade);
    assert!(celulas.contains(&ITEM_STORAGE_CELL_1K), "{celulas:?}");
    let eixos = creative_filter(&catalog, &registry, "eixo", &identidade);
    assert!(eixos.contains(&ITEM_SHAFT), "{eixos:?}");

    // Nome oficial (lang) também casa, mesmo diferente do interno.
    let oficial: fn(&str) -> &str = |name| {
        if name == "pedra" {
            "Pedra Lisa Oficial"
        } else {
            name
        }
    };
    let achados = creative_filter(&catalog, &registry, "lisa oficial", &oficial);
    assert!(achados.contains(&ITEM_STONE), "{achados:?}");

    // Nada casa = lista vazia (a tela mostra grade vazia, sem quebrar).
    assert!(creative_filter(&catalog, &registry, "xyzzy-inexistente", &identidade).is_empty());
}

#[test]
fn clique_na_grade_pega_pilha_cheia_ou_um() {
    let registry = ItemRegistry::new();
    let max = registry.max_stack(ITEM_STONE);
    assert_eq!(max, 64);

    // Cursor vazio: esquerdo pega 64, direito pega 1.
    let cheio = creative_pick(None, &registry, ITEM_STONE, false).unwrap();
    assert_eq!((cheio.item, cheio.count), (ITEM_STONE, 64));
    let um = creative_pick(None, &registry, ITEM_STONE, true).unwrap();
    assert_eq!((um.item, um.count), (ITEM_STONE, 1));

    // Mesmo item no cursor: esquerdo completa, direito soma 1 (teto 64).
    let parcial = Some(ItemStack::new(&registry, ITEM_STONE, 10));
    assert_eq!(creative_pick(parcial, &registry, ITEM_STONE, false).unwrap().count, 64);
    assert_eq!(creative_pick(parcial, &registry, ITEM_STONE, true).unwrap().count, 11);
    let no_teto = Some(ItemStack::new(&registry, ITEM_STONE, 64));
    assert_eq!(creative_pick(no_teto, &registry, ITEM_STONE, true).unwrap().count, 64);

    // Outro item no cursor: substitui (fonte infinita, estilo clássico).
    let outro = Some(ItemStack::new(&registry, ITEM_GENERATOR, 5));
    let trocado = creative_pick(outro, &registry, ITEM_STONE, false).unwrap();
    assert_eq!((trocado.item, trocado.count), (ITEM_STONE, 64));

    // Ferramenta não empilha: pilha cheia é 1, com durabilidade.
    let picareta = creative_pick(None, &registry, ITEM_DIAMOND_PICKAXE, false).unwrap();
    assert_eq!(picareta.count, 1);
    assert!(picareta.durability.is_some());
}

#[test]
fn layout_criativo_cabe_na_tela_e_clique_acerta() {
    for aspect in [0.75, 1.0, 4.0 / 3.0, 16.0 / 9.0, 21.0 / 9.0] {
        let layout = creative_layout(aspect);
        // Painel dentro da tela em qualquer proporção.
        assert!(layout.panel.0 >= -1.0 && layout.panel.2 <= 1.0, "{aspect}");
        assert!(layout.panel.1 >= -1.0 && layout.panel.3 <= 1.0, "{aspect}");
        // Clique no centro de cada área acerta a área certa.
        assert_eq!(
            creative_hit_test(&layout, center(layout.catalog[0])),
            Some(CreativeHit::Catalog(0))
        );
        assert_eq!(
            creative_hit_test(&layout, center(layout.catalog[CREATIVE_PAGE_SIZE - 1])),
            Some(CreativeHit::Catalog(CREATIVE_PAGE_SIZE - 1))
        );
        assert_eq!(
            creative_hit_test(&layout, center(layout.inventory[0])),
            Some(CreativeHit::Inventory(0))
        );
        assert_eq!(
            creative_hit_test(&layout, center(layout.inventory[35])),
            Some(CreativeHit::Inventory(35))
        );
        assert_eq!(
            creative_hit_test(&layout, center(layout.search)),
            Some(CreativeHit::Search)
        );
        assert_eq!(
            creative_hit_test(&layout, center(layout.prev_page)),
            Some(CreativeHit::PrevPage)
        );
        assert_eq!(
            creative_hit_test(&layout, center(layout.next_page)),
            Some(CreativeHit::NextPage)
        );
        // Grade e inventário não se sobrepõem.
        for cell in &layout.catalog {
            for slot in &layout.inventory {
                let overlap = cell.0 < slot.2 && slot.0 < cell.2 && cell.1 < slot.3 && slot.1 < cell.3;
                assert!(!overlap, "grade sobre inventário ({aspect})");
            }
        }
        // Desenho gera geometria e cabe no buffer de HUD do render.
        let page: Vec<SlotView> = (0..CREATIVE_PAGE_SIZE)
            .map(|i| SlotView::new(jogo_voxel::hud::IconKind::Block, [0.5, 0.4, 0.3, 1.0], 64 - (i % 3) as u8))
            .collect();
        let verts = build_creative_ui(
            aspect,
            &layout,
            &page,
            &[SlotView::default(); 36],
            None,
            (0.0, 0.0),
            "conduite",
            true,
            0,
            5,
            Some("Conduíte Básico"),
        );
        assert!(!verts.is_empty());
        assert!(verts.len() < 262_144, "{} vértices", verts.len());
    }
}

#[test]
fn fechar_tela_de_jogo_recaptura_e_menu_nao() {
    // Jogando sem tela: capturado (olhar em volta sem clicar).
    assert!(should_capture_pointer(true, false));
    // Tela de jogo aberta (inventário/baú/fornalha/comércio): livre.
    assert!(!should_capture_pointer(true, true));
    // Menu principal/pausa/morte/configurações: livre, com ou sem tela.
    assert!(!should_capture_pointer(false, false));
    assert!(!should_capture_pointer(false, true));
}

#[test]
fn toque_duplo_de_espaco_dentro_da_janela() {
    let mut tap = DoubleTap::new();
    // Primeiro toque (pulo) não liga; segundo rápido liga.
    assert!(!tap.press(10.0));
    assert!(tap.press(10.0 + DOUBLE_TAP_WINDOW_SECS - 0.05));
    // Terceiro toque rápido é par novo: não desliga o que ligou.
    assert!(!tap.press(10.45));
    // Quarto toque rápido desliga.
    assert!(tap.press(10.60));

    // Dois pulos separados (fora da janela) não ligam o voo.
    let mut lento = DoubleTap::new();
    assert!(!lento.press(0.0));
    assert!(!lento.press(DOUBLE_TAP_WINDOW_SECS + 0.20));
    // Mas o segundo vira o primeiro do par seguinte.
    assert!(lento.press(DOUBLE_TAP_WINDOW_SECS + 0.40));

    // Reset (abriu tela/trocou de modo) esquece o toque pendente.
    let mut resetado = DoubleTap::new();
    assert!(!resetado.press(5.0));
    resetado.reset();
    assert!(!resetado.press(5.10));

    // Relógio para trás nunca conta como toque duplo.
    let mut relogio = DoubleTap::new();
    assert!(!relogio.press(100.0));
    assert!(!relogio.press(1.0));
}

/// Mundo plano de pedra em y=39 (pés do jogador em y=40).
fn flat_world() -> World {
    let mut world = World::new(1);
    for x in -8..=8 {
        for z in -8..=8 {
            world.set_block(IVec3::new(x, 39, z), STONE);
        }
    }
    world
}

#[test]
fn voo_sem_gravidade_sobe_desce_e_pousa_suave() {
    let world = flat_world();
    let dt = 1.0 / 60.0;

    // Pairando: sem gravidade, altura fica onde está.
    let mut player = Player::new(Vec3::new(0.5, 45.0, 0.5));
    player.flying = true;
    for _ in 0..120 {
        player.update(&world, Vec3::ZERO, false, false, dt);
    }
    assert!((player.pos.y - 45.0).abs() < 0.01, "caiu pairando: {}", player.pos.y);
    assert!(player.vel.y.abs() < 0.01);

    // Espaço segurado sobe (com partida suave, sem tranco instantâneo).
    player.update(&world, Vec3::ZERO, true, false, dt);
    assert!(player.vel.y > 0.0 && player.vel.y < FLY_SPEED * 0.8, "tranco: {}", player.vel.y);
    for _ in 0..60 {
        player.update(&world, Vec3::ZERO, true, false, dt);
    }
    assert!(player.pos.y > 50.0, "não subiu: {}", player.pos.y);
    assert!((player.vel.y - FLY_SPEED * 0.8).abs() < 0.5);

    // Control segurado desce e pousa no chão sem atravessar.
    for _ in 0..600 {
        player.update(&world, Vec3::ZERO, false, true, dt);
        if player.on_ground {
            break;
        }
    }
    assert!(player.on_ground, "não pousou");
    assert!((player.pos.y - 40.0).abs() < 0.01, "pouso em {}", player.pos.y);

    // Shift voando acelera na horizontal.
    let mut rapido = Player::new(Vec3::new(0.5, 45.0, 0.5));
    rapido.flying = true;
    rapido.sprinting = true;
    let start = rapido.pos.x;
    for _ in 0..60 {
        rapido.update(&world, Vec3::new(1.0, 0.0, 0.0), false, false, dt);
    }
    assert!(rapido.pos.x - start > FLY_SPEED * 1.5, "sprint voando: {}", rapido.pos.x - start);
}

#[test]
fn pulo_normal_e_gravidade_intactos_fora_do_voo() {
    let world = flat_world();
    let dt = 1.0 / 60.0;
    let mut player = Player::new(Vec3::new(0.5, 40.0, 0.5));
    // Assenta no chão.
    for _ in 0..30 {
        player.update(&world, Vec3::ZERO, false, false, dt);
    }
    assert!(player.on_ground);
    // Pulo normal sobe e a gravidade traz de volta ao chão.
    player.update(&world, Vec3::ZERO, true, false, dt);
    assert!(player.vel.y > 0.0);
    let mut peak = player.pos.y;
    for _ in 0..180 {
        player.update(&world, Vec3::ZERO, false, false, dt);
        peak = peak.max(player.pos.y);
    }
    assert!(peak > 41.0, "pulo baixo demais: {peak}");
    assert!(player.on_ground && (player.pos.y - 40.0).abs() < 0.01);
    assert!(!player.flying);
}
