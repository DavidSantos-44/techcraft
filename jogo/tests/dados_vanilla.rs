//! Dados vanilla externos (`vanilla_data`): parser JSON próprio,
//! lang pt_br, receitas convertidas, fontes pasta/zip/índice de
//! assets, mescla de fontes, env off e fallback com arquivo quebrado.
//!
//! Todas as fixtures são sintéticas, inventadas aqui (nomes de teste
//! com "de Teste", receitas montadas à mão): nenhum arquivo real do
//! Minecraft entra no repositório.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use jogo_voxel::block::{BlockId, BlockRegistry};
use jogo_voxel::item::{ItemRegistry, ITEM_CRAFTING_TABLE, ITEM_IRON_INGOT, ITEM_PLANKS, ITEM_RAW_IRON, ITEM_STICK};
use jogo_voxel::mobs::mob_def;
use jogo_voxel::texpack::crc32;
use jogo_voxel::vanilla_data::{
    audit_assets, discover_in, load_from_path, load_from_paths, parse_env_value, parse_json,
    EnvChoice, Json, NAME_MAP,
};

// ---- utilidades de fixture ----

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "techcraft-dados-vanilla-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("criar pasta temporária");
    dir
}

fn write(path: &PathBuf, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("criar pastas da fixture");
    }
    std::fs::write(path, content).expect("escrever fixture");
}

/// Lang sintético: valores inventados, incluindo escape unicode,
/// código de formatação § e chave que não mapeamos.
const LANG_TESTE: &str = r#"{
  "item.minecraft.stick": "Graveto de Teste",
  "block.minecraft.stone": "Pedra de Teste",
  "block.minecraft.grass_block": "Bloco de Grama de Teste",
  "entity.minecraft.pig": "Porco de Teste",
  "item.minecraft.bread": "P\u00e3o de Teste",
  "item.minecraft.apple": "§cMaçã de Teste",
  "item.minecraft.diamond_pickaxe": "Picareta de Diamante de Teste",
  "chave.sem.mapeamento": "Ignorar",
  "item.minecraft.coal": 42
}"#;

const RECEITA_GRAVETO: &str = r###"{
  "type": "minecraft:crafting_shaped",
  "pattern": ["#", "#"],
  "key": {"#": {"tag": "minecraft:planks"}},
  "result": {"id": "minecraft:stick", "count": 4}
}"###;

const RECEITA_BANCADA: &str = r###"{
  "type": "minecraft:crafting_shaped",
  "pattern": ["##", "##"],
  "key": {"#": "minecraft:oak_planks"},
  "result": {"id": "minecraft:crafting_table", "count": 1}
}"###;

const RECEITA_TABUAS: &str = r#"{
  "type": "minecraft:crafting_shapeless",
  "ingredients": [{"item": "minecraft:oak_log"}],
  "result": {"item": "minecraft:oak_planks", "count": 4}
}"#;

/// Mesma receita das tábuas via variante que unificamos: tem de
/// deduplicar, não duplicar.
const RECEITA_TABUAS_BETULA: &str = r#"{
  "type": "minecraft:crafting_shapeless",
  "ingredients": [{"item": "minecraft:birch_log"}],
  "result": {"id": "minecraft:birch_planks", "count": 4}
}"#;

const RECEITA_FUNDICAO: &str = r#"{
  "type": "minecraft:smelting",
  "ingredient": {"item": "minecraft:raw_iron"},
  "result": {"id": "minecraft:iron_ingot"},
  "experience": 0.7,
  "cookingtime": 200
}"#;

const RECEITA_SEM_EQUIVALENTE: &str = r#"{
  "type": "minecraft:crafting_shapeless",
  "ingredients": [{"item": "minecraft:netherite_ingot"}],
  "result": {"id": "minecraft:netherite_block"}
}"#;

// ---- parser JSON ----

#[test]
fn json_parseia_tipos_e_aninhamento() {
    let json = parse_json(br#"{"a":[1,-2.5e2,true,false,null,"x"],"b":{"c":{}}}"#).unwrap();
    let a = json.get("a").and_then(Json::as_arr).unwrap();
    assert_eq!(a[0].as_f64(), Some(1.0));
    assert_eq!(a[1].as_f64(), Some(-250.0));
    assert_eq!(a[2], Json::Bool(true));
    assert_eq!(a[3], Json::Bool(false));
    assert_eq!(a[4], Json::Null);
    assert_eq!(a[5].as_str(), Some("x"));
    assert!(json.get("b").and_then(|b| b.get("c")).is_some());
    assert!(json.get("inexistente").is_none());
}

#[test]
fn json_escapes_unicode_e_surrogate() {
    let json = parse_json(r#""p\u00e3o \ud83d\ude00 \" \\ \n""#.as_bytes()).unwrap();
    assert_eq!(json.as_str(), Some("pão 😀 \" \\ \n"));
    // Surrogate solto vira replacement, não panic.
    let json = parse_json(r#""\ud83d x""#.as_bytes()).unwrap();
    assert_eq!(json.as_str(), Some("\u{FFFD} x"));
}

#[test]
fn json_bom_e_espacos() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(b"  { \"a\" : 1 } \n");
    let json = parse_json(&bytes).unwrap();
    assert_eq!(json.get("a").and_then(Json::as_f64), Some(1.0));
}

#[test]
fn json_lixo_vira_erro_sem_panic() {
    for lixo in [
        &b""[..],
        b"{",
        b"[1,]",
        b"{'a':1}",
        b"{\"a\":}",
        b"tru",
        b"\"sem fechar",
        b"{\"a\":1} lixo",
        b"\xff\xfe{}",
        b"[1 2]",
        b"{\"a\" 1}",
    ] {
        assert!(parse_json(lixo).is_err(), "deveria falhar: {lixo:?}");
    }
    // Fundo demais: erro, não stack overflow.
    let fundo = "[".repeat(500);
    assert!(parse_json(fundo.as_bytes()).is_err());
}

// ---- mapa de nomes ----

#[test]
fn mapa_de_nomes_so_tem_nome_que_existe() {
    let items = ItemRegistry::new();
    let blocks = BlockRegistry::new();
    let mut known: HashSet<&str> = HashSet::new();
    for id in items.ids() {
        if let Some(def) = items.get(id) {
            known.insert(def.name);
        }
    }
    for i in 0..blocks.len() {
        known.insert(blocks.get(BlockId(i as u16)).name);
    }
    for kind in jogo_voxel::mob_model::ALL_MOBS {
        known.insert(mob_def(kind).name);
    }
    assert!(NAME_MAP.len() > 150, "mapa deveria ser amplo: {}", NAME_MAP.len());
    let mut seen: HashSet<&str> = HashSet::new();
    let mut missing_names=Vec::new();
    for (our_name, keys) in NAME_MAP {
        // O catálogo estático inclui uma identidade de QA, mas o
        // registro normal só a materializa no root T autenticado.
        // Não relaxar para nomes arbitrários: ID e chave exatos.
        if *our_name == "bloco de redstone" {
            assert_eq!(*keys, ["block.minecraft.redstone_block"]);
            let enabled=jogo_voxel::block::qa_redstone_block_enabled();
            assert_eq!(known.contains(our_name),enabled);
            assert_eq!(items.get(jogo_voxel::item::ITEM_REDSTONE_BLOCK).is_some(),enabled);
            assert_eq!(blocks.get(jogo_voxel::block::REDSTONE_BLOCK).name==*our_name,enabled);
        } else {
            if *our_name=="graça do golfinho"{
                assert_eq!(*keys,["effect.minecraft.dolphins_grace"]);
                assert_eq!(jogo_voxel::alchemy::EffectKind::DolphinsGrace.translation_key(),keys[0]);
            }else if !known.contains(our_name){missing_names.push(*our_name);}
        }
        assert!(seen.insert(our_name), "nome duplicado no mapa: {our_name}");
        assert!(!keys.is_empty());
        for key in *keys {
            assert!(
                key.starts_with("block.minecraft.")
                    || key.starts_with("item.minecraft.")
                    || key.starts_with("entity.minecraft.")
                    || (*our_name=="graça do golfinho"&&*key=="effect.minecraft.dolphins_grace"),
                "chave fora do padrão: {key}"
            );
        }
    }
    assert!(missing_names.is_empty(),"nomes inexistentes no mapa: {missing_names:?}");
}

// ---- lang em pasta ----

#[test]
fn lang_de_pasta_assets_resolve_nomes() {
    let dir = temp_dir("lang-pasta");
    write(&dir.join("assets/minecraft/lang/pt_br.json"), LANG_TESTE);
    let data = load_from_path(&dir).expect("carregar lang da pasta");
    assert_eq!(data.display_name("graveto"), Some("Graveto de Teste"));
    assert_eq!(data.display_name("item.minecraft.stick"), Some("Graveto de Teste"));
    assert_eq!(data.display_name("pedra"), Some("Pedra de Teste"));
    assert_eq!(data.display_name("porco"), Some("Porco de Teste"));
    assert_eq!(data.display_name("pao"), Some("Pão de Teste"));
    // Código § removido; valor não-string ignorado.
    assert_eq!(data.display_name("maca"), Some("Maçã de Teste"));
    assert_eq!(data.display_name("carvao"), None);
    // Sem equivalente mapeado / sem chave: fallback é o nome próprio.
    assert_eq!(data.display_name("gerador a carvao"), None);
    assert_eq!(data.display_name_or("gerador a carvao"), "Gerador a carvão");
    assert_eq!(data.display_name_or("graveto"), "Graveto de Teste");
    assert_eq!(data.lang_keys_total, 9);
    assert!(data.names_resolved() >= 6);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lang_via_indice_de_assets_do_launcher() {
    // Layout real da instalação: assets/indexes/<versão>.json +
    // assets/objects/<2>/<hash>. O pt_br mora aqui, não no jar.
    let dir = temp_dir("lang-indice");
    let hash = "ab".repeat(20);
    write(
        &dir.join("assets/indexes/1.21.json"),
        &format!(
            r#"{{"objects":{{"minecraft/lang/pt_br.json":{{"hash":"{hash}","size":10}}}}}}"#
        ),
    );
    write(&dir.join(format!("assets/objects/ab/{hash}")), LANG_TESTE);
    // Apontando para a pasta assets e para a raiz tipo .minecraft.
    let data = load_from_path(&dir.join("assets")).expect("lang via índice (assets)");
    assert_eq!(data.display_name("graveto"), Some("Graveto de Teste"));
    let data = load_from_path(&dir).expect("lang via índice (raiz)");
    assert_eq!(data.display_name("graveto"), Some("Graveto de Teste"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lang_direto_no_arquivo_pt_br() {
    let dir = temp_dir("lang-arquivo");
    let file = dir.join("pt_br.json");
    write(&file, LANG_TESTE);
    let data = load_from_path(&file).expect("pt_br.json direto");
    assert_eq!(data.display_name("pedra"), Some("Pedra de Teste"));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- receitas em pasta ----

#[test]
fn receitas_de_pasta_convertem_e_deduplicam() {
    let dir = temp_dir("receitas-pasta");
    let recipes = dir.join("data/minecraft/recipe");
    write(&recipes.join("stick.json"), RECEITA_GRAVETO);
    write(&recipes.join("crafting_table.json"), RECEITA_BANCADA);
    write(&recipes.join("oak_planks.json"), RECEITA_TABUAS);
    write(&recipes.join("birch_planks.json"), RECEITA_TABUAS_BETULA);
    write(&recipes.join("iron_ingot.json"), RECEITA_FUNDICAO);
    write(&recipes.join("netherite_block.json"), RECEITA_SEM_EQUIVALENTE);
    write(&recipes.join("quebrada.json"), "{ isto nao e json");

    let data = load_from_path(&dir).expect("carregar receitas da pasta");
    assert_eq!(data.recipes_seen, 7);
    assert_eq!(data.recipes_skipped, 2, "sem equivalente + quebrada");
    // Graveto, bancada e tábuas (bétula deduplicada na de carvalho).
    assert_eq!(data.recipes.len(), 3, "receitas: {:?}", data.recipes);

    let graveto = data.recipes.iter().find(|r| r.output == ITEM_STICK).unwrap();
    assert_eq!(graveto.output_count, 4);
    assert_eq!((graveto.width, graveto.height), (1, 2));
    assert!(graveto.pattern.iter().all(|c| *c == Some(ITEM_PLANKS)));

    let bancada = data
        .recipes
        .iter()
        .find(|r| r.output == ITEM_CRAFTING_TABLE)
        .unwrap();
    assert_eq!((bancada.width, bancada.height), (2, 2));

    let tabuas = data.recipes.iter().find(|r| r.output == ITEM_PLANKS).unwrap();
    assert!(tabuas.is_shapeless());
    assert_eq!(tabuas.output_count, 4);

    let fundicao = data.smelt_recipe(ITEM_RAW_IRON).expect("fundição do ferro");
    assert_eq!(fundicao.output, ITEM_IRON_INGOT);
    assert!((fundicao.xp - 0.7).abs() < 0.001);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn receitas_layout_antigo_plural() {
    let dir = temp_dir("receitas-plural");
    write(&dir.join("data/minecraft/recipes/stick.json"), RECEITA_GRAVETO);
    let data = load_from_path(&dir).expect("layout pré-1.21");
    assert_eq!(data.recipes.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- ZIP/JAR sintético ----

/// Monta um ZIP mínimo (stored e deflate-stored) com as entradas
/// dadas: (nome, conteúdo, comprimir?).
fn build_zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let mut zip: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, content, deflate) in entries {
        let crc = crc32(content);
        let (method, stored): (u16, Vec<u8>) = if *deflate {
            // Bloco deflate "stored" válido: BFINAL=1, BTYPE=00,
            // LEN/NLEN e os bytes crus. Testa o caminho inflate
            // sem precisar de compressor no teste.
            let mut data = vec![0x01u8];
            let len = content.len() as u16;
            data.extend_from_slice(&len.to_le_bytes());
            data.extend_from_slice(&(!len).to_le_bytes());
            data.extend_from_slice(content);
            (8, data)
        } else {
            (0, content.to_vec())
        };
        let local_offset = zip.len() as u32;
        zip.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes()); // versão
        zip.extend_from_slice(&0u16.to_le_bytes()); // flags
        zip.extend_from_slice(&method.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // hora
        zip.extend_from_slice(&0u16.to_le_bytes()); // data
        zip.extend_from_slice(&crc.to_le_bytes());
        zip.extend_from_slice(&(stored.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(content.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // extra
        zip.extend_from_slice(name.as_bytes());
        zip.extend_from_slice(&stored);

        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // versão feita
        central.extend_from_slice(&20u16.to_le_bytes()); // versão necessária
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(stored.len() as u32).to_le_bytes());
        central.extend_from_slice(&(content.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comentário
        central.extend_from_slice(&0u16.to_le_bytes()); // disco
        central.extend_from_slice(&0u16.to_le_bytes()); // atributos internos
        central.extend_from_slice(&0u32.to_le_bytes()); // atributos externos
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = zip.len() as u32;
    zip.extend_from_slice(&central);
    zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes());
    zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    zip.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    zip.extend_from_slice(&(central.len() as u32).to_le_bytes());
    zip.extend_from_slice(&cd_offset.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes()); // comentário
    zip
}

#[test]
fn jar_sintetico_lang_e_receitas() {
    let dir = temp_dir("jar");
    let jar = dir.join("texturas-minecraft.jar");
    let bytes = build_zip(&[
        ("assets/minecraft/lang/pt_br.json", LANG_TESTE.as_bytes(), true),
        ("data/minecraft/recipe/stick.json", RECEITA_GRAVETO.as_bytes(), false),
        ("data/minecraft/recipe/iron_ingot.json", RECEITA_FUNDICAO.as_bytes(), true),
        // Lixo que o leitor tem de ignorar sem alocar à toa.
        ("net/minecraft/ClasseQualquer.class", &[0xCA, 0xFE, 0xBA, 0xBE], false),
        ("assets/minecraft/textures/block/stone.png", &[137, 80, 78, 71], false),
        ("assets/minecraft/models/block/stone.json", b"{}", false),
        ("data/outro_mod/recipe/stick.json", RECEITA_BANCADA.as_bytes(), false),
    ]);
    std::fs::write(&jar, bytes).unwrap();
    let data = load_from_path(&jar).expect("carregar jar sintético");
    assert_eq!(data.display_name("graveto"), Some("Graveto de Teste"));
    assert_eq!(data.recipes.len(), 1);
    assert_eq!(data.recipes[0].output, ITEM_STICK);
    assert!(data.smelt_recipe(ITEM_RAW_IRON).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mescla_jar_sem_lang_com_pasta_assets() {
    // Caso real: jar traz receitas mas não o pt_br; a pasta assets
    // do launcher traz o pt_br mas não receitas. Mescla por peça.
    let dir = temp_dir("mescla");
    let jar = dir.join("dados-minecraft.jar");
    std::fs::write(
        &jar,
        build_zip(&[("data/minecraft/recipe/stick.json", RECEITA_GRAVETO.as_bytes(), false)]),
    )
    .unwrap();
    let assets = dir.join("assets");
    write(&assets.join("minecraft/lang/pt_br.json"), LANG_TESTE);

    let data = load_from_paths(&[jar, assets]).expect("mescla jar + assets");
    assert_eq!(data.display_name("graveto"), Some("Graveto de Teste"));
    assert_eq!(data.recipes.len(), 1);
    assert!(data.source.contains("lang"), "source: {}", data.source);
    assert!(data.source.contains("receitas"), "source: {}", data.source);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fonte_so_de_texturas_e_pulada() {
    // textures.zip do David: só PNG, nenhuma peça de dados. Na
    // mescla é pulado sem erro e a próxima fonte fornece tudo.
    let dir = temp_dir("so-texturas");
    let textures = dir.join("textures.zip");
    std::fs::write(
        &textures,
        build_zip(&[("textures/block/stone.png", &[137, 80, 78, 71], false)]),
    )
    .unwrap();
    assert!(load_from_path(&textures).is_err());
    let assets = dir.join("assets");
    write(&assets.join("minecraft/lang/pt_br.json"), LANG_TESTE);
    let data = load_from_paths(&[textures, assets]).expect("pula textures.zip");
    assert_eq!(data.display_name("pedra"), Some("Pedra de Teste"));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- fallback / quebrado / env / descoberta ----

#[test]
fn arquivo_quebrado_vira_fallback() {
    let dir = temp_dir("quebrado");
    let lixo = dir.join("dados-minecraft.jar");
    std::fs::write(&lixo, b"isto nao e um zip de verdade, so lixo").unwrap();
    assert!(load_from_path(&lixo).is_err());
    assert!(load_from_paths(&[lixo]).is_none());

    // Pasta vazia: nada aproveitável.
    let vazia = temp_dir("vazia");
    assert!(load_from_path(&vazia).is_err());

    // Lang quebrado mas receitas boas: aproveita as receitas e avisa.
    let mista = temp_dir("mista");
    write(&mista.join("assets/minecraft/lang/pt_br.json"), "{ quebrado");
    write(&mista.join("data/minecraft/recipe/stick.json"), RECEITA_GRAVETO);
    let data = load_from_path(&mista).expect("receitas salvam a fonte");
    assert_eq!(data.names_resolved(), 0);
    assert_eq!(data.recipes.len(), 1);
    assert!(!data.warnings.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&vazia);
    let _ = std::fs::remove_dir_all(&mista);
}

#[test]
fn env_desliga_e_aponta_caminho() {
    assert_eq!(parse_env_value(None), EnvChoice::Unset);
    assert_eq!(parse_env_value(Some("off")), EnvChoice::Disabled);
    assert_eq!(parse_env_value(Some("nenhum")), EnvChoice::Disabled);
    assert_eq!(parse_env_value(Some("  OFF ")), EnvChoice::Disabled);
    assert_eq!(parse_env_value(Some("")), EnvChoice::Disabled);
    assert_eq!(
        parse_env_value(Some("C:\\jogos\\assets")),
        EnvChoice::Path(PathBuf::from("C:\\jogos\\assets"))
    );
}

#[test]
fn descoberta_respeita_ordem_dos_nomes() {
    let dir = temp_dir("descoberta");
    write(&dir.join("textures.zip"), "x");
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    write(&dir.join("dados-minecraft.jar"), "x");
    write(&dir.join("assets.zip"), "x");
    write(&dir.join("texturas-minecraft.jar"), "x");
    let found = discover_in(&[dir.clone()]);
    let names: Vec<String> = found
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    assert_eq!(
        names,
        [
            "texturas-minecraft.jar",
            "dados-minecraft.jar",
            "assets.zip",
            "assets",
            "textures.zip",
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn auditoria_de_assets_sintetica() {
    let dir = temp_dir("auditoria");
    let zip = dir.join("assets.zip");
    std::fs::write(
        &zip,
        build_zip(&[
            ("assets/minecraft/lang/en_us.json", LANG_TESTE.as_bytes(), false),
            ("assets/minecraft/blockstates/stone.json", br#"{"variants":{"":{"model":"minecraft:block/stone"}}}"#, false),
            ("assets/minecraft/models/block/stone.json", br#"{"parent":"minecraft:block/cube_all"}"#, true),
            ("assets/minecraft/models/item/stick.json", br#"{"parent":"minecraft:item/generated"}"#, false),
            ("assets/minecraft/particles/flame.json", br#"{"textures":["minecraft:flame"]}"#, false),
            ("assets/minecraft/textures/particle/flame.png", &[137, 80, 78, 71], false),
            ("assets/minecraft/textures/block/stone.png", &[137, 80, 78, 71], false),
        ]),
    )
    .unwrap();
    let audit = audit_assets(&zip).expect("auditar assets sintético");
    assert_eq!(audit.entries_total, 7);
    assert_eq!(audit.models_block, 1);
    assert_eq!(audit.models_item, 1);
    assert_eq!(audit.blockstates, 1);
    assert_eq!(audit.particles_defs, 1);
    assert_eq!(audit.particle_sprites, 1);
    assert_eq!(audit.json_parsed, 3);
    assert_eq!(audit.json_failed, 0);
    assert!(!audit.has_pt_br);
    assert!(!audit.has_data_recipes);
    assert!(audit.names_resolved_en_us >= 6);
    assert!(audit.our_blocks_with_blockstate >= 1, "pedra tem blockstate");
    assert!(audit.our_blocks_mapped > audit.our_blocks_with_blockstate);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Validação contra o arquivo real do David, quando apontado:
/// `TECHCRAFT_ASSETS_REAIS=~/workspace/user/files/assets.zip cargo
/// test --release --test dados_vanilla assets_reais -- --nocapture`.
/// Sem a variável, pula (asset de terceiro não entra no repo).
#[test]
fn assets_reais_opcional() {
    if let Ok(path) = std::env::var("TECHCRAFT_ASSETS_REAIS") {
        let audit = audit_assets(&PathBuf::from(&path)).expect("auditar assets reais");
        println!("auditoria de {path}: {audit:#?}");
        assert_eq!(audit.json_failed, 0, "parser tem de aguentar model/blockstate real");
        assert!(audit.blockstates > 500);
        assert!(audit.models_block > 1000);
        assert!(
            audit.our_blocks_with_blockstate * 2 > audit.our_blocks_mapped,
            "maioria dos nossos blocos com blockstate: {}/{}",
            audit.our_blocks_with_blockstate,
            audit.our_blocks_mapped
        );
    }
    // Jar sem assets (data/ real): receitas/loot/tags de verdade.
    if let Ok(path) = std::env::var("TECHCRAFT_DATA_REAIS") {
        let audit = audit_assets(&PathBuf::from(&path)).expect("auditar data real");
        println!("auditoria de {path}: {audit:#?}");
        assert_eq!(audit.data_json_failed, 0, "parser tem de aguentar data/ real");
        assert!(audit.data_recipe_files > 500);
        assert!(
            audit.recipes_converted > 50,
            "receitas reais convertidas: {}",
            audit.recipes_converted
        );
        // E a carga normal lê as receitas desse zip direto.
        let data = load_from_path(&PathBuf::from(&path)).expect("carga normal do data real");
        println!(
            "carga normal: {} receitas, {} fundições, {} puladas de {}; \
             mescla +{} receitas ({} duplicadas, {} conflitos: {:?}), \
             +{} fundições novas ({} conflitos); tags {}/{} arquivos \
             ({} valores, {} resolvidos, {} ciclos); loot blocos {}/{} \
             ({} fallback), mobs {}/{} ({} fallback/preservado), baús {}/{} \
             ({} fallback); bake {} ms; fallback: {:?}",
            data.recipes.len(),
            data.smelting.len(),
            data.recipes_skipped,
            data.recipes_seen,
            data.recipes_merged_added,
            data.recipes_merged_duplicates,
            data.recipes_merged_conflicts,
            data.recipe_conflict_names,
            data.smelting_merged_added,
            data.smelting_merged_conflicts,
            data.tags.files_parsed,
            data.tags.files_seen,
            data.tags.values_seen,
            data.tags.values_resolved,
            data.tags.cycles_cut,
            data.loot.blocks_converted,
            data.loot.blocks_mapped,
            data.loot.blocks_fallback,
            data.loot.mobs_converted,
            data.loot.mobs_mapped,
            data.loot.mobs_fallback,
            data.loot.chests_converted,
            data.loot.chests_mapped,
            data.loot.chests_fallback,
            data.bake_ms,
            data.loot.fallback_reasons,
        );
        assert_eq!(data.recipes.len(), audit.recipes_converted);
        assert_eq!(data.loot.blocks_converted, audit.loot_blocks_converted);
        assert!(
            data.loot.blocks_converted * 2 > data.loot.blocks_mapped,
            "maioria dos blocos mapeados converte: {}/{}",
            data.loot.blocks_converted,
            data.loot.blocks_mapped
        );
        assert!(data.bake_ms < 5_000, "bake na abertura: {} ms", data.bake_ms);
    }
}

#[test]
fn receita_campfire_opcional_nao_mistura_fornalha_nem_produz_em_lote(){
    use jogo_voxel::{campfire::CookRecipe,item::{ITEM_RAW_BEEF,ITEM_COOKED_BEEF,ITEM_POTATO}};
    let dir=temp_dir("campfire-runtime");
    let folder=dir.join("data/minecraft/recipe");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("carne.json"), r#"{"type":"minecraft:campfire_cooking","ingredient":"minecraft:beef","result":{"id":"minecraft:cooked_beef"},"cookingtime":41}"#).unwrap();
    std::fs::write(folder.join("lote_recusado.json"), r#"{"type":"minecraft:campfire_cooking","ingredient":"minecraft:potato","result":{"id":"minecraft:baked_potato","count":2}}"#).unwrap();
    let data=load_from_path(&dir).unwrap();
    assert_eq!(data.campfire_recipe(ITEM_RAW_BEEF),Some(CookRecipe{output:ITEM_COOKED_BEEF,ticks:41}));
    assert!(data.campfire_recipe(ITEM_POTATO).is_none());
    assert!(data.smelt_recipe(ITEM_RAW_BEEF).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

const FILHO_DADOS_JAVA: &str = "TECHCRAFT_TESTE_FILHO_DADOS_JAVA";

#[test]
fn dados_do_ambiente_isolado() {
    let Ok(modo) = std::env::var(FILHO_DADOS_JAVA) else {
        return;
    };
    let dados = jogo_voxel::vanilla_data::load();
    if modo == "off" || (modo == "padrao" && !cfg!(windows)) {
        assert!(dados.is_none(), "não carregar instalação não autorizada");
        return;
    }
    let dados = dados.expect("dados da fixture");
    if modo == "explicito" {
        assert_eq!(dados.display_name("graveto"), Some("Graveto explícito"));
        assert!(dados.recipes.is_empty(), "env explícita não mescla com a instalação");
    } else {
        assert_eq!(dados.display_name("graveto"), Some("Graveto de Teste"));
        assert_eq!(dados.recipes.len(), 1);
        assert_eq!(dados.recipes[0].output, ITEM_STICK);
    }
}

#[test]
fn dados_do_windows_usam_jar_de_referencia_e_preservam_opcoes() {
    let root = temp_dir("processo-appdata");
    let install = root.join(".minecraft");
    let jar = install.join("versions/1.21.1/1.21.1.jar");
    let assets = install.join("assets");
    let explicit = root.join("exp").join("pt_br.json");
    std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
    std::fs::write(&jar, build_zip(&[
        ("data/minecraft/recipe/stick.json", RECEITA_GRAVETO.as_bytes(), true),
    ])).unwrap();
    let hash = "89abcdef0123456789abcdef0123456789abcdef";
    write(
        &assets.join("indexes/17.json"),
        &format!(
            r#"{{"objects":{{"minecraft/lang/pt_br.json":{{"hash":"{hash}","size":{}}}}}}}"#,
            LANG_TESTE.len()
        ),
    );
    write(&assets.join("objects/89").join(hash), LANG_TESTE);
    write(&explicit, r#"{"item.minecraft.stick":"Graveto explícito"}"#);
    let exe = std::env::current_exe().unwrap();
    for modo in ["padrao", "explicito", "off"] {
        let mut cmd = std::process::Command::new(&exe);
        cmd.args(["--exact", "dados_do_ambiente_isolado", "--nocapture"])
            .current_dir(&root)
            .env(FILHO_DADOS_JAVA, modo)
            .env("APPDATA", &root)
            .env_remove("DADOS_MINECRAFT");
        if modo == "off" {
            cmd.env("DADOS_MINECRAFT", "off");
        } else if modo == "explicito" {
            cmd.env("DADOS_MINECRAFT", &explicit);
        }
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "cenário {modo}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn jar_de_descobertas_prioriza_pasta_canonica_e_ignora_outros_avancos() {
    let dir=temp_dir("avancos-livro");
    let jar=dir.join("client.jar");
    let data=br#"{"criteria":{"madeira":{"trigger":"minecraft:inventory_changed",
        "conditions":{"items":[{"items":["minecraft:oak_planks"]}]}}},
        "requirements":[["madeira"]],"rewards":{"recipes":["minecraft:exemplo_teste"]}}"#;
    let zip=build_zip(&[
        ("wrap/data/minecraft/advancement/recipes/blocos/teste.json",data,false),
        ("data/minecraft/advancements/recipes/blocos/teste.json",b"invalido",false),
        ("data/minecraft/advancement/adventure/fora_do_livro.json",data,false),
        ("data/outro/advancement/recipes/nao_e_minecraft.json",data,false),
    ]);
    std::fs::write(&jar,zip).unwrap();
    let data=load_from_path(&jar).unwrap();
    assert_eq!(data.recipe_discoveries.len(),1);
    assert_eq!(data.recipe_discoveries[0].0,"minecraft:recipes/blocos/teste");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn chaves_do_livro_nao_se_perdem_ao_deduplicar_receitas_identicas() {
    let dir=temp_dir("livro-chaves");
    let jar=dir.join("client.jar");
    let zip=build_zip(&[
        ("data/minecraft/recipe/graveto_teste_a.json",RECEITA_GRAVETO.as_bytes(),false),
        ("data/minecraft/recipe/graveto_teste_b.json",RECEITA_GRAVETO.as_bytes(),false),
    ]);
    std::fs::write(&jar,zip).unwrap();
    let data=load_from_path(&jar).unwrap();
    assert_eq!(data.recipes.len(),1);
    assert_eq!(data.local_recipe_keys(&data.recipes[0]),
        &["minecraft:graveto_teste_a".to_string(),"minecraft:graveto_teste_b".to_string()]);
    let mut incompatible=data.recipes[0].clone();
    incompatible.output_count+=1;
    assert!(data.local_recipe_keys(&incompatible).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn categoria_do_livro_vem_do_pacote_sem_classificar_conflitos() {
    use jogo_voxel::vanilla_data::RecipeBookCategory;
    let dir=temp_dir("livro-categorias");
    let jar=dir.join("client.jar");
    let redstone=RECEITA_GRAVETO.replacen("{",r#"{"category":"redstone","#,1);
    let building=RECEITA_GRAVETO.replacen("{",r#"{"category":"building","#,1);
    std::fs::write(&jar,build_zip(&[("data/minecraft/recipe/teste_a.json",redstone.as_bytes(),false)])).unwrap();
    let data=load_from_path(&jar).unwrap();
    assert_eq!(data.local_recipe_category(&data.recipes[0]),Some(RecipeBookCategory::Redstone));
    std::fs::write(&jar,build_zip(&[
        ("data/minecraft/recipe/teste_a.json",redstone.as_bytes(),false),
        ("data/minecraft/recipe/teste_b.json",building.as_bytes(),false),
    ])).unwrap();
    let data=load_from_path(&jar).unwrap();
    assert_eq!(data.recipes.len(),1);
    assert_eq!(data.local_recipe_category(&data.recipes[0]),None);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn tooltip_pode_exibir_nome_de_encantamento_do_lang_local() {
    let dir=temp_dir("lang-encanto-local");
    write(&dir.join("assets/minecraft/lang/pt_br.json"),
        r#"{"item.minecraft.stick":"Graveto","enchantment.minecraft.protection":"Proteção de Teste"}"#);
    let data=load_from_path(&dir).unwrap();
    let key=jogo_voxel::enchant::Enchantment::Protection.translation_key();
    assert_eq!(data.display_name(key),Some("Proteção de Teste"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn jukebox_catalogo_pasta_e_jar_sinteticos_sem_fallback() {
    use jogo_voxel::jukebox::{DISC_NAMES,disc_id};
    let root=temp_dir("jukebox");
    let mut raw=Vec::new();
    for (i,name) in DISC_NAMES.iter().enumerate(){
        let path=format!("data/minecraft/jukebox_song/{name}.json");
        let body=format!(r#"{{"sound_event":"qa:disc_{i}","description":"Sintético","length_in_seconds":{},"comparator_output":{}}}"#,i+1,i%16);
        write(&root.join(&path),&body);
        raw.push((path,body));
    }
    // Nome de versão posterior e namespace não pertencem ao catálogo.
    write(&root.join("data/minecraft/jukebox_song/tears.json"),&raw[0].1);
    let jar=root.join("fixture.jar");
    let entries:Vec<_>=raw.iter().map(|(path,body)|(path.as_str(),body.as_bytes(),true)).collect();
    std::fs::write(&jar,build_zip(&entries)).unwrap();
    let from_dir=load_from_path(&root).expect("dados da pasta");
    let from_jar=load_from_path(&jar).expect("dados do jar");
    assert_eq!(from_dir.jukebox_songs.len(),19);assert_eq!(from_jar.jukebox_songs.len(),19);
    for (i,name) in DISC_NAMES.iter().enumerate(){
        let id=disc_id(name).unwrap();
        let a=from_dir.jukebox_songs.get(id).unwrap();let b=from_jar.jukebox_songs.get(id).unwrap();
        assert_eq!(a,b);
        assert_eq!(a.duration_ticks(),(i as u32+1)*20);
        assert_eq!(a.comparator_output,(i%16) as u8);
    }
    let empty=temp_dir("jukebox-empty");assert!(load_from_path(&empty).is_err());std::fs::remove_dir_all(empty).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    println!("JUKEBOX_LOCAL_DATA_OK discs=19 sources=2 fixture_only=1 fallback=0");
}

/// A referência deve ser uma instalação existente e explicitamente
/// fornecida; CI não baixa nem retém dados da Mojang.
#[test]
#[ignore="requer TECHCRAFT_TEST_JUKEBOX_JAR de uma instalação local já existente"]
fn jukebox_auditoria_instalacao_java_local(){
    use jogo_voxel::jukebox::{DISC_NAMES,disc_id};
    let path=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_JUKEBOX_JAR").expect("caminho local"));
    assert!(path.is_absolute()&&path.is_file());
    let data=load_from_path(&path).expect("dados locais");
    assert_eq!(data.jukebox_songs.len(),19,"catálogo 1.21.1 incompleto");
    for name in DISC_NAMES{
        let song=data.jukebox_songs.get(disc_id(name).unwrap()).unwrap();
        println!("JUKEBOX_REFERENCE disc={name} duration_ticks={} comparator={} sound={}",song.duration_ticks(),song.comparator_output,song.sound_event);
    }
    println!("JUKEBOX_REFERENCE_LOCAL_OK discs=19");
}

#[cfg(feature="experimental-jukebox")]
#[test]
fn jukebox_texto_local_pasta_jar_e_lang_separado(){
    use jogo_voxel::jukebox::disc_id;
    let root=temp_dir("jukebox-local-text");
    let catalog=root.join("catalog");let lang=root.join("lang");
    let path="data/minecraft/jukebox_song/cat.json";
    let body=r#"{"sound_event":"fixture:sound","description":{"translate":"fixture.desc","with":[{"text":"42"}]},"length_in_seconds":1,"comparator_output":1}"#;
    write(&catalog.join(path),body);
    let lang_path=lang.join("assets/minecraft/lang/pt_br.json");
    write(&lang_path,r#"{"fixture.desc":"Teste %s","record.nowPlaying":"Faixa QA: %1$s"}"#);
    let jar=root.join("fixture.jar");
    std::fs::write(&jar,build_zip(&[(path,body.as_bytes(),true)])).unwrap();
    let id=disc_id("cat").unwrap();
    for base in [catalog,jar]{
        let no_lang=jogo_voxel::vanilla_data::load_from_paths(&[base.clone()]).unwrap();
        assert_eq!(no_lang.jukebox_texts.description(id),None);
        let data=jogo_voxel::vanilla_data::load_from_paths(&[base,lang_path.clone()]).unwrap();
        assert_eq!(data.jukebox_texts.description(id),Some("Teste 42"));
        assert_eq!(data.jukebox_texts.now_playing(id),Some("Faixa QA: Teste 42"));
    }
    std::fs::remove_dir_all(root).unwrap();
    println!("JUKEBOX_TEXT_DATA_OK sources=2 separated_lang=1 missing=2 fixture_only=1");
}

#[cfg(feature="experimental-jukebox")]
#[test]
#[ignore="requer instalação Java 1.21.1 já existente: TECHCRAFT_TEST_JUKEBOX_JAR e TECHCRAFT_TEST_JUKEBOX_LANG"]
fn jukebox_texto_auditoria_local_pt_br(){
    let jar=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_JUKEBOX_JAR").expect("jar local"));
    let lang=PathBuf::from(std::env::var_os("TECHCRAFT_TEST_JUKEBOX_LANG").expect("path assets ou pt_br.json local"));
    assert!(jar.is_absolute()&&jar.is_file()&&lang.is_absolute()&&lang.exists());
    let data=jogo_voxel::vanilla_data::load_from_paths(&[jar,lang]).unwrap();
    for name in jogo_voxel::jukebox::DISC_NAMES{
        let id=jogo_voxel::jukebox::disc_id(name).unwrap();
        let desc=data.jukebox_texts.description(id).expect("description component traduzido");
        let overlay=data.jukebox_texts.now_playing(id).expect("record.nowPlaying no lang");
        assert!(overlay.contains(desc));
    }
    println!("JUKEBOX_TEXT_REFERENCE_LOCAL_OK discs=19 descriptions=19 overlays=19");
}
