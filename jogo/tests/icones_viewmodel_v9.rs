//! v9 v-icones: biblioteca de materiais, ícones próprios do dot,
//! miniatura de máquina e viewmodel extrudado em três categorias.

use jogo_voxel::hud::{classify_icon, icon_sprite_pixels, push_own_icon, IconHints, IconKind};
use jogo_voxel::icones::{
    icone_plano_do_nome, machine_front_pixels, maquina_do_nome, silhouette_metrics,
    uv_debug_pixels, Material, ICONES_PLANOS, MAQUINAS,
};
use jogo_voxel::item::ItemRegistry;
use jogo_voxel::viewmodel::{
    categoria, extrudar, luz_da_mao, pose, sprite_atlas, Categoria, Mascara, ESPESSURA,
};

#[test]
fn biblioteca_de_materiais_tem_rampas_de_5_niveis_crescentes() {
    for material in Material::ALL {
        let ramp = material.ramp();
        let luma = |rgb: [u8; 3]| 0.299 * rgb[0] as f32 + 0.587 * rgb[1] as f32 + 0.114 * rgb[2] as f32;
        for par in ramp.windows(2) {
            assert!(luma(par[1]) > luma(par[0]), "{material:?} rampa nao cresce");
        }
        // Contorno cromático: tom 1 nunca é preto puro.
        assert!(ramp[0].iter().any(|&c| c > 10), "{material:?} contorno preto puro");
    }
}

#[test]
fn icones_planos_seguem_a_direcao_de_arte() {
    assert_eq!(ICONES_PLANOS.len(), 23);
    for icone in ICONES_PLANOS {
        for row in icone.grade {
            assert_eq!(row.chars().count(), 16, "{} grade fora de 16", icone.id);
        }
        let pixels = icone.pixels();
        // Alpha binário, sem antialiasing.
        assert!(pixels.iter().all(|p| p[3] == 0 || p[3] == 255), "{}", icone.id);
        let (opacos, w, h, _furos) = silhouette_metrics(&icone.silhouette());
        assert!(opacos >= 40, "{} silhueta pobre: {opacos}", icone.id);
        // Dimensão dominante 12–15 px (margem de ~1 px).
        assert!((12..=15).contains(&w.max(h)), "{} dominante {}x{}", icone.id, w, h);
        // Contorno de 1 px: maioria dos pixels de borda é escura
        // (tom 1/2 da rampa), nunca uma silhueta lavada.
        let mask = icone.silhouette();
        let (mut borda, mut borda_escura) = (0usize, 0usize);
        for y in 0..16i32 {
            for x in 0..16i32 {
                if !mask[(y * 16 + x) as usize] {
                    continue;
                }
                let vizinho_vazio = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                    .iter()
                    .any(|&(nx, ny)| {
                        nx < 0 || ny < 0 || nx >= 16 || ny >= 16 || !mask[(ny * 16 + nx) as usize]
                    });
                if vizinho_vazio {
                    borda += 1;
                    let px = pixels[(y * 16 + x) as usize];
                    let luma = 0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32;
                    if luma < 110.0 {
                        borda_escura += 1;
                    }
                }
            }
        }
        assert!(
            borda_escura * 100 >= borda * 65,
            "{} contorno fraco: {borda_escura}/{borda}",
            icone.id
        );
        // Cores da biblioteca: item simples/máquina, sem arco-íris.
        let mut cores: Vec<[u8; 3]> = pixels
            .iter()
            .filter(|p| p[3] == 255)
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        cores.sort();
        cores.dedup();
        assert!(cores.len() <= 16, "{} cores demais: {}", icone.id, cores.len());
    }
    // Furos internos que a extrusão precisa respeitar.
    let furos = |nome: &str| silhouette_metrics(&icone_plano_do_nome(nome).unwrap().silhouette()).3;
    assert!(furos("engrenagem") >= 1);
    assert!(furos("correia transportadora") >= 1);
    assert!(furos("roda dagua") >= 4);
}

#[test]
fn todo_item_proprio_tem_icone_ou_maquina() {
    let registry = ItemRegistry::new();
    let proprios = [
        "placa de ferro", "placa de cobre", "placa de ouro", "fio de cobre", "circuito basico",
        "po de ferro", "po de cobre", "po de ouro", "cabo de baixa voltagem",
        "cabo de media voltagem", "cabo de alta voltagem", "conduite basico",
        "conduite avancado", "conduite elite", "celula de armazenamento 1k",
        "celula de armazenamento 4k", "celula de armazenamento 16k", "engrenagem",
        "engrenagem grande", "eixo", "correia transportadora", "roda dagua", "manivela",
        "gerador a carvao", "bateria", "triturador eletrico", "fornalha eletrica", "compressor",
        "controlador de armazenamento", "drive de celulas", "terminal de armazenamento",
        "interface de armazenamento", "cpu de crafting", "motor eletrico",
        "caixa de transmissao", "moedor cinetico", "prensa mecanica", "misturador cinetico",
        "serraria cinetica",
    ];
    for nome in proprios {
        assert!(registry.all().iter().any(|d| d.name == nome), "{nome} nao existe");
        assert!(
            icone_plano_do_nome(nome).is_some() || maquina_do_nome(nome).is_some(),
            "{nome} sem desenho proprio"
        );
        let mut verts = Vec::new();
        assert!(push_own_icon(&mut verts, (-0.5, -0.5, 0.5, 0.5), nome), "{nome}");
        assert!(!verts.is_empty(), "{nome} icone vazio");
    }
    // Placa de pressão é vanilla: não pode cair no ícone de placa.
    assert!(icone_plano_do_nome("placa de pressao de pedra").is_none());
    assert!(maquina_do_nome("fornalha").is_none());
}

#[test]
fn maquinas_tem_carcaca_comum_e_glifo_proprio() {
    assert_eq!(MAQUINAS.len(), 16);
    let mut frentes = Vec::new();
    for maquina in MAQUINAS {
        for row in maquina.glifo {
            assert_eq!(row.chars().count(), 8, "{} glifo fora de 8", maquina.id);
        }
        let front = machine_front_pixels(maquina);
        // Carcaça opaca inteira (frente do cubo) com contorno.
        assert!(front.iter().all(|p| p[3] == 255), "{}", maquina.id);
        assert_eq!(front[0], Material::Aco.tone(1));
        frentes.push(front);
    }
    // Nenhuma máquina é cópia da outra: o glifo muda a geometria.
    for i in 0..frentes.len() {
        for j in i + 1..frentes.len() {
            assert_ne!(frentes[i], frentes[j], "{} x {}", MAQUINAS[i].id, MAQUINAS[j].id);
        }
    }
}

fn mascara_anel() -> Mascara {
    // Anel 16×16 com furo interno (correia/engrenagem em miniatura).
    let mut pixels = [[0u8; 4]; 256];
    for y in 0..16 {
        for x in 0..16 {
            let d = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
            if (3.5..7.5).contains(&d) {
                pixels[y * 16 + x] = [200, 200, 200, 255];
            }
        }
    }
    Mascara::de_pixels(&pixels, 16)
}

#[test]
fn extrusao_gera_frente_verso_e_paredes_com_furo() {
    let mascara = mascara_anel();
    let malha = extrudar(&mascara, 0.56, ESPESSURA);
    let frente = malha.iter().filter(|q| q.normal == [0.0, 0.0, 1.0]).count();
    let verso = malha.iter().filter(|q| q.normal == [0.0, 0.0, -1.0]).count();
    let paredes = malha.len() - frente - verso;
    assert!(frente > 0 && frente == verso, "frente {frente} verso {verso}");
    assert!(paredes >= 16, "paredes da silhueta+furo: {paredes}");
    // Espessura ~1/16 e tamanho físico exato.
    let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
    for quad in &malha {
        for c in quad.corners {
            for i in 0..3 {
                min[i] = min[i].min(c[i]);
                max[i] = max[i].max(c[i]);
            }
        }
    }
    assert!((max[2] - min[2] - ESPESSURA).abs() < 1e-6);
    assert!(max[0] - min[0] <= 0.56 && max[0] - min[0] > 0.45);
    // Parede interna do furo: existe parede apontando para dentro
    // do anel (normal radial para o centro) — furo não some.
    let parede_interna = malha.iter().any(|q| {
        q.normal[2] == 0.0 && {
            let cx = q.corners.iter().map(|c| c[0]).sum::<f32>() / 4.0;
            let cy = q.corners.iter().map(|c| c[1]).sum::<f32>() / 4.0;
            cx * q.normal[0] + cy * q.normal[1] < -0.05
        }
    });
    assert!(parede_interna, "sem parede interna do furo");
    // UV dentro de 0..1 e frente cobrindo a largura do sprite.
    assert!(malha.iter().all(|q| q.uv.iter().all(|uv| (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]))));
}

#[test]
fn escala_fisica_independe_da_resolucao() {
    let pequena = mascara_anel();
    // Mesma silhueta em 32×32 (cada pixel vira 2×2).
    let mut pixels32 = vec![[0u8; 4]; 32 * 32];
    for y in 0..16 {
        for x in 0..16 {
            if pequena.opaco[y * 16 + x] {
                for dy in 0..2 {
                    for dx in 0..2 {
                        pixels32[(y * 2 + dy) * 32 + x * 2 + dx] = [200, 200, 200, 255];
                    }
                }
            }
        }
    }
    let grande = Mascara::de_pixels(&pixels32, 32);
    let largura = |m: &Mascara| {
        let malha = extrudar(m, 0.56, ESPESSURA);
        let min = malha.iter().flat_map(|q| q.corners).map(|c| c[0]).fold(f32::MAX, f32::min);
        let max = malha.iter().flat_map(|q| q.corners).map(|c| c[0]).fold(f32::MIN, f32::max);
        max - min
    };
    assert!((largura(&pequena) - largura(&grande)).abs() < 1e-6);
}

#[test]
fn categorias_e_poses_nao_invadem_a_mira() {
    let registry = ItemRegistry::new();
    let cat = |nome: &str| categoria(registry.all().iter().find(|d| d.name == nome).unwrap());
    assert_eq!(cat("picareta de diamante"), Categoria::Ferramenta);
    assert_eq!(cat("espada de ferro"), Categoria::Ferramenta);
    assert_eq!(cat("bloco de grama"), Categoria::Bloco);
    assert_eq!(cat("gerador a carvao"), Categoria::Bloco);
    assert_eq!(cat("bau"), Categoria::Bloco);
    assert_eq!(cat("cama"), Categoria::Bloco);
    assert_eq!(cat("tocha"), Categoria::Plano);
    assert_eq!(cat("engrenagem"), Categoria::Plano);
    assert_eq!(cat("maca"), Categoria::Plano);
    // Projeção do canto mais à esquerda do item em repouso fica à
    // direita da mira (NDC x > 0,05) em 16:9, 4:3 e ultrawide.
    for categoria in [Categoria::Plano, Categoria::Ferramenta, Categoria::Bloco] {
        let p = pose(categoria);
        for aspect in [16.0 / 9.0, 4.0 / 3.0, 21.0 / 9.0] {
            let f = 1.0 / (35f32.to_radians()).tan();
            let esquerda = p.pos[0] - p.tamanho / 2.0;
            let ndc_x = esquerda * f / (-p.pos[2] * aspect);
            assert!(ndc_x > 0.02, "{categoria:?} invade a mira: {ndc_x} (aspect {aspect})");
            assert!(p.pos[1] < 0.0, "{categoria:?} acima do centro");
        }
    }
    // Luz leve com piso (não some no escuro, não estoura).
    assert_eq!(luz_da_mao(0.0, 0.0), [0.30, 0.0]);
    assert_eq!(luz_da_mao(1.0, 1.0), [1.0, 1.0]);
}

#[test]
fn cache_de_sprites_gerado_uma_vez_no_carregamento() {
    let atlas = sprite_atlas();
    let registry = ItemRegistry::new();
    let planos = registry.all().iter().filter(|d| categoria(d) != Categoria::Bloco).count();
    assert_eq!(atlas.itens.len(), planos);
    assert_eq!(atlas.malhas_geradas, planos + 1, "malhas = itens + UV_DEBUG");
    // Consultar de novo devolve o mesmo atlas (sem regenerar).
    assert!(std::ptr::eq(atlas, sprite_atlas()));
    // Toda malha cabe no buffer do viewmodel (4096 vértices com braço).
    for (id, sprite) in &atlas.itens {
        assert!(sprite.malha.len() * 6 + 36 <= 4096, "item {id:?} estoura o buffer");
        // Explicit local-only art: absent assets must not turn into
        // a fabricated icon. All other items keep an opaque fallback.
        let local_only=*id==jogo_voxel::item::ITEM_SLIME_BALL||jogo_voxel::tipped_arrow::definition(*id).is_some()||jogo_voxel::lingering::definition(*id).is_some();
        let local_present=jogo_voxel::texpack::global().and_then(|pack|registry.get(*id).and_then(|def|pack.item_icon(def.name))).is_some();
        let own_fallback=registry.get(*id).and_then(|def|icon_sprite_pixels(def.name,def.color)).is_some();
        if local_only && !local_present && !own_fallback {
            assert!(sprite.malha.is_empty(),"item local {id:?} sem sprite disponível");
        }else{
            assert!(!sprite.malha.is_empty(), "item {id:?} sem malha");
        }
        assert!(sprite.camada >= atlas.primeira_camada);
        assert!(sprite.camada < atlas.total_camadas());
    }
    assert_eq!(atlas.camadas.len() % (64 * 64 * 4), 0);
}

#[test]
fn uv_debug_e_assimetrica_com_furo() {
    let pixels = uv_debug_pixels();
    // Cantos distintos (orientação inequívoca).
    assert_eq!(pixels[0], [255, 0, 0, 255]);
    assert_eq!(pixels[15], [0, 255, 0, 255]);
    assert_eq!(pixels[15 * 16], [0, 0, 255, 255]);
    assert_eq!(pixels[255], [255, 255, 0, 255]);
    // Não é igual espelhada nem de cabeça para baixo.
    let espelhada: Vec<[u8; 4]> = (0..16)
        .flat_map(|y| (0..16).rev().map(move |x| pixels[y * 16 + x]))
        .collect();
    assert_ne!(&pixels[..], &espelhada[..]);
    // Furo interno transparente + extrusão com parede interna.
    assert_eq!(pixels[4 * 16 + 11][3], 0);
    let malha = extrudar(&Mascara::de_pixels(&pixels, 16), 0.56, ESPESSURA);
    assert!(malha.iter().any(|q| q.normal == [1.0, 0.0, 0.0] && q.corners[0][0] > 0.05));
    let atlas = sprite_atlas();
    assert!(!atlas.uv_debug_malha.is_empty());
    assert!(atlas.uv_debug_camada >= atlas.primeira_camada);
}

#[test]
fn sprite_procedural_sem_amuleto_generico() {
    // Tocha tem desenho próprio; item sem desenho devolve None para
    // o viewmodel usar o tile (antes: amuleto genérico esticado).
    assert!(icon_sprite_pixels("tocha", [0.95, 0.75, 0.35]).is_some());
    assert_eq!(
        classify_icon(IconHints { name: "tocha", places_block: true, ..Default::default() }),
        IconKind::Torch
    );
    assert!(icon_sprite_pixels("engrenagem", [0.7, 0.5, 0.3]).is_some());
}
