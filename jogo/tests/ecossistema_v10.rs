//! v10 v-ecossistema: integração do ecossistema atrás da chave de
//! desenvolvimento. Determinismo, conservação, save/load com
//! continuação, chave desligada = v9 (save v16 idêntico, sem passo,
//! spawner passivo normal), materialização sem duplicação e
//! mapeamento bioma→capacidade/corredor a partir do terreno real.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use jogo_voxel::block::GRASS;
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::ecossistema::{
    amostrar_habitat, ancora_em_terra, chave_ligada, corredor_aberto, Ambiente, Cause, ClienteEco,
    EcoWorld, Evento, Habitat, Instantaneo, Params, Projecao, ResumoAnimal, ResumoRegiao,
    ESPECIES, GALINHA, LOBO, NOMES, OVELHA, PORCO, RAPOSA, TETO_MATERIALIZADOS, VACA,
};
use jogo_voxel::generation::find_spawn;
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{Mob, MobKind, Spawner};
use jogo_voxel::perf::DebugInfo;
use jogo_voxel::save::{
    ensure_backup, game_from_bytes, game_to_bytes_dimensions_weather,
    game_to_bytes_dimensions_weather_ecossistema, save_version_of, PlayerSave, SaveExtras,
    SAVE_VERSION, SAVE_VERSION_ECO,
};
use jogo_voxel::survival::SurvivalState;
use jogo_voxel::weather::Weather;
use jogo_voxel::world::World;

fn mundo_2x2(seed: u64) -> EcoWorld {
    let mut world = EcoWorld::new(seed);
    let p = Params::default();
    for chave in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        assert!(world.garantir_regiao_com_habitat(
            chave,
            Habitat::uniforme(1.0, 1.0, 1.0, 0.72, &p)
        ));
    }
    world
}

#[test]
fn determinismo_e_conservacao() {
    let mut a = mundo_2x2(42);
    let mut b = mundo_2x2(42);
    for _ in 0..96 {
        a.step(&[]);
        b.step(&[]);
        assert!(a.conserved(), "conservação quebrou no dia {}", a.day());
    }
    assert_eq!(a.day(), 96);
    assert_eq!(a.animals().len(), b.animals().len());
    for (x, y) in a.animals().iter().zip(b.animals()) {
        assert_eq!(x.id, y.id);
        assert_eq!(x.species, y.species);
        assert_eq!(x.region, y.region);
        assert_eq!(x.age, y.age);
        assert_eq!(x.health.to_bits(), y.health.to_bits());
        assert_eq!(x.energy.to_bits(), y.energy.to_bits());
    }
    // Seed diferente diverge (não é um relógio disfarçado).
    let mut c = mundo_2x2(43);
    for _ in 0..96 {
        c.step(&[]);
    }
    assert_ne!(
        a.animals().iter().map(|x| x.id).collect::<Vec<_>>(),
        c.animals().iter().map(|x| x.id).collect::<Vec<_>>()
    );
}

#[test]
fn equilibrio_dez_anos_sem_extincao_global() {
    // Mesmo cenário normal do laboratório (4 regiões, perfil neutro):
    // 10 anos ecológicos sem extinção global e população na faixa.
    let mut world = mundo_2x2(2026);
    let referencia: [f32; ESPECIES] = std::array::from_fn(|s| {
        world.reference().iter().map(|row| row[s]).sum()
    });
    let mut soma = [0.0f64; ESPECIES];
    let mut dias_medidos = 0;
    for dia in 0..480 {
        world.step(&[]);
        assert!(world.conserved());
        if dia >= 480 - 48 {
            dias_medidos += 1;
            for s in 0..ESPECIES {
                let n: u32 = world.regions().iter().map(|r| r.counts[s]).sum();
                soma[s] += n as f64;
            }
        }
    }
    for s in 0..ESPECIES {
        let media = soma[s] / dias_medidos as f64;
        let fracao = media / referencia[s] as f64;
        assert!(
            (0.40..=1.05).contains(&fracao),
            "{} fora da faixa: média {media:.1} de K {:.1} ({:.0}%)",
            NOMES[s],
            referencia[s],
            fracao * 100.0
        );
        let vivos: u32 = world.regions().iter().map(|r| r.counts[s]).sum();
        assert!(vivos > 0, "{} extinta globalmente", NOMES[s]);
    }
    let biomassa: f32 = (0..4).map(|r| world.biomass_fraction(r)).sum::<f32>() / 4.0;
    assert!(
        (0.50..=0.90).contains(&biomassa),
        "biomassa média fora do esperado: {biomassa:.2}"
    );
}

#[test]
fn save_load_com_continuacao() {
    let mut world = mundo_2x2(777);
    for _ in 0..30 {
        world.step(&[]);
    }
    let texto = world.save_text();
    let mut carregado = EcoWorld::load_text(&texto).expect("snapshot válido");
    assert!(carregado.conserved());
    assert_eq!(carregado.day(), 30);
    // Continuação idêntica à do mundo que nunca salvou.
    for _ in 0..30 {
        world.step(&[]);
        carregado.step(&[]);
    }
    assert_eq!(world.animals().len(), carregado.animals().len());
    for (x, y) in world.animals().iter().zip(carregado.animals()) {
        assert_eq!(x.id, y.id);
        assert_eq!(x.health.to_bits(), y.health.to_bits());
    }
    // Corrupção é recusada, não "consertada" em silêncio.
    let mut adulterado = texto.clone();
    adulterado.push('9');
    assert!(EcoWorld::load_text(&adulterado).is_err());
    assert!(EcoWorld::load_text("nada a ver").is_err());
}

#[test]
fn extincao_local_sem_spawn_magico_e_recolonizacao_por_corredor() {
    // Região isolada: matar todas as ovelhas extingue localmente e
    // nada repõe (sem spawn mágico), mesmo com pasto sobrando.
    let mut isolado = EcoWorld::new(9);
    let p = Params::default();
    isolado.garantir_regiao_com_habitat((5, 5), Habitat::uniforme(1.0, 1.0, 1.0, 0.72, &p));
    let ovelhas: Vec<u64> = isolado
        .animals()
        .iter()
        .filter(|a| a.species as usize == OVELHA)
        .map(|a| a.id)
        .collect();
    assert!(!ovelhas.is_empty());
    for id in ovelhas {
        assert!(isolado.remove_animal(id, Cause::Player));
    }
    assert!(!isolado.remove_animal(999_999, Cause::Player), "idempotente");
    for _ in 0..96 {
        isolado.step(&[]);
    }
    assert_eq!(isolado.counts((5, 5)).unwrap()[OVELHA], 0);
    assert!(isolado.conserved());

    // Com vizinha e corredor aberto, imigração recoloniza.
    let mut mundo = mundo_2x2(9);
    let ovelhas: Vec<u64> = mundo
        .animals()
        .iter()
        .filter(|a| a.species as usize == OVELHA && mundo.regions()[a.region as usize].chave == (1, 1))
        .map(|a| a.id)
        .collect();
    for id in ovelhas {
        mundo.remove_animal(id, Cause::Player);
    }
    assert_eq!(mundo.counts((1, 1)).unwrap()[OVELHA], 0);
    let mut recolonizou = false;
    for _ in 0..480 {
        mundo.step(&[]);
        if mundo.counts((1, 1)).unwrap()[OVELHA] > 0 {
            recolonizou = true;
            break;
        }
    }
    assert!(recolonizou, "imigração por corredor deveria recolonizar");
    assert!(mundo.conserved());
}

#[test]
fn mapeamento_bioma_capacidade_e_corredor() {
    let seed = 20261212u64;
    let p = Params::default();
    // Região do spawn (terra firme escolhida pelo worldgen) tem pasto.
    let (sx, sz) = find_spawn(seed);
    let chave_spawn = jogo_voxel::ecossistema::regiao_de(sx as f32, sz as f32);
    let habitat_spawn = amostrar_habitat(seed, chave_spawn, &p);
    // Varre regiões vizinhas atrás de uma pobre (oceano/deserto).
    let mut pobre: Option<Habitat> = None;
    for dx in -12..=12 {
        let habitat = amostrar_habitat(seed, (chave_spawn.0 + dx, chave_spawn.1), &p);
        if habitat.qualidade < 0.25 {
            pobre = Some(habitat);
            break;
        }
    }
    let pobre = pobre.expect("deve existir região pobre (oceano/deserto) na varredura");
    assert!(
        habitat_spawn.qualidade > pobre.qualidade + 0.2,
        "spawn qualidade {:.2} vs pobre {:.2}",
        habitat_spawn.qualidade,
        pobre.qualidade
    );
    // Capacidade segue o terreno: K de ovelha e de lobo desabam na
    // região pobre; na boa, ficam na ordem do laboratório.
    let mut mundo = EcoWorld::new(seed);
    mundo.garantir_regiao_com_habitat((0, 0), habitat_spawn);
    mundo.garantir_regiao_com_habitat((9, 9), pobre);
    let referencia = mundo.reference();
    assert!(referencia[0][OVELHA] > 6.0, "K ovelha no spawn: {}", referencia[0][OVELHA]);
    assert!(
        referencia[1][OVELHA] < referencia[0][OVELHA] * 0.35,
        "K ovelha pobre {} vs boa {}",
        referencia[1][OVELHA],
        referencia[0][OVELHA]
    );
    assert!(
        referencia[1][LOBO] < 2.0,
        "lobo sem pasto não sustenta alcateia: {}",
        referencia[1][LOBO]
    );
    assert!(referencia[0][LOBO] > 4.0);
    // Corredor: só entre vizinhas, simétrico.
    assert!(!corredor_aberto(seed, (0, 0), (2, 0)));
    assert!(!corredor_aberto(seed, (0, 0), (0, 0)));
    for chave in [(0, 0), (1, 0), (0, 1), (-3, 2)] {
        let vizinha = (chave.0 + 1, chave.1);
        assert_eq!(
            corredor_aberto(seed, chave, vizinha),
            corredor_aberto(seed, vizinha, chave),
            "corredor assimétrico em {chave:?}"
        );
    }
}

fn extras_vazios<'a>(
    furnaces: &'a HashMap<IVec3, jogo_voxel::furnace::FurnaceState>,
    chests: &'a HashMap<IVec3, jogo_voxel::storage::ChestState>,
    buttons: &'a HashMap<IVec3, f32>,
    enchanting: &'a HashMap<IVec3, jogo_voxel::enchant::EnchantingState>,
    anvils: &'a HashMap<IVec3, jogo_voxel::enchant::AnvilState>,
) -> SaveExtras<'a> {
    SaveExtras {
        furnaces,
        chests,
        button_timers: buttons,
        enchanting,
        anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    }
}

#[test]
fn chave_desligada_save_v16_identico_e_v17_preserva_estado() {
    // A chave em si: padrão desligada, liga só com o ambiente.
    std::env::remove_var("TECHCRAFT_ECOSSISTEMA");
    assert!(!chave_ligada());
    std::env::set_var("TECHCRAFT_ECOSSISTEMA", "1");
    assert!(chave_ligada());
    std::env::remove_var("TECHCRAFT_ECOSSISTEMA");
    assert!(!chave_ligada());

    let seed = 4242u64;
    let world = World::new(seed);
    let player = PlayerSave::new(
        Vec3::new(8.5, 140.0, 8.5),
        0.0,
        0.0,
        Vec3::new(8.5, 140.0, 8.5),
        SurvivalState::new(),
    );
    let (furnaces, chests, buttons, enchanting, anvils) = (
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
    );
    let extras = extras_vazios(&furnaces, &chests, &buttons, &enchanting, &anvils);
    let weather = Weather::new(seed);

    // Sem estado ecológico: bytes idênticos aos da API v9 e versão 16.
    let v9 = game_to_bytes_dimensions_weather(seed, &world, Some(&player), &extras, &[], &weather);
    let sem_eco = game_to_bytes_dimensions_weather_ecossistema(
        seed, &world, Some(&player), &extras, &[], &weather, None,
    );
    assert_eq!(v9, sem_eco);
    assert_eq!(save_version_of(&sem_eco), Some(SAVE_VERSION));
    let carregado = game_from_bytes(&sem_eco).expect("save v16 abre");
    assert!(carregado.ecossistema.is_none());
    assert_eq!(carregado.versao, SAVE_VERSION);

    // Com estado: v17, round-trip preserva o snapshot byte a byte.
    let mut eco = mundo_2x2(seed);
    eco.step(&[]);
    let texto = eco.save_text();
    let v17 = game_to_bytes_dimensions_weather_ecossistema(
        seed, &world, Some(&player), &extras, &[], &weather, Some(&texto),
    );
    assert_eq!(save_version_of(&v17), Some(SAVE_VERSION_ECO));
    let carregado = game_from_bytes(&v17).expect("save v17 abre");
    assert_eq!(carregado.ecossistema.as_deref(), Some(texto.as_str()));
    assert_eq!(carregado.versao, SAVE_VERSION_ECO);
    // E o estado carregado continua conservado e andando.
    let mut eco2 = EcoWorld::load_text(carregado.ecossistema.as_ref().unwrap()).unwrap();
    eco2.step(&[]);
    assert!(eco2.conserved());
}

#[test]
fn backup_antes_da_primeira_gravacao_v17() {
    let dir = std::env::temp_dir().join(format!("techcraft-eco-backup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("mundo.dvxl");
    std::fs::write(&path, b"save-v16-original").unwrap();
    assert!(ensure_backup(&path).unwrap());
    let backup = jogo_voxel::save::backup_path(&path);
    assert_eq!(std::fs::read(&backup).unwrap(), b"save-v16-original");
    // Segunda vez não sobrescreve o backup da migração.
    std::fs::write(&path, b"save-v17-novo").unwrap();
    assert!(!ensure_backup(&path).unwrap());
    assert_eq!(std::fs::read(&backup).unwrap(), b"save-v16-original");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn spawner_sem_passivo_quando_ecossistema_ligado() {
    let seed = 20261212u64;
    let (sx, sz) = find_spawn(seed);
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(sx, sz), 3);
    let player = Vec3::new(sx as f32 + 0.5, 140.0, sz as f32 + 0.5);
    // Desligado (passivos=true): comportamento v9, passivo nasce de dia.
    let mut spawner = Spawner::new(seed);
    let mut nasceu_passivo = false;
    for _ in 0..200 {
        if let Some(mob) = spawner.tick_difficulty_passivos(&world, &[], player, 0.9, 2.0, 12, true)
        {
            if matches!(mob.kind, MobKind::Pig | MobKind::Sheep | MobKind::Rabbit) {
                nasceu_passivo = true;
                break;
            }
        }
    }
    assert!(nasceu_passivo, "spawner v9 deveria gerar passivo de dia");
    // Ligado (passivos=false): nenhum passivo espontâneo de dia.
    let mut spawner = Spawner::new(seed);
    for _ in 0..200 {
        let mob = spawner.tick_difficulty_passivos(&world, &[], player, 0.9, 2.0, 12, false);
        assert!(
            mob.is_none_or(|m| !matches!(m.kind, MobKind::Pig | MobKind::Sheep | MobKind::Rabbit)),
            "passivo espontâneo com ecossistema ligado"
        );
    }
}

fn planicie_de_grama(seed: u64, centro: (i32, i32)) -> World {
    let mut world = World::new(seed);
    for x in centro.0 - 90..centro.0 + 90 {
        for z in centro.1 - 90..centro.1 + 90 {
            world.set_block_quiet(IVec3::new(x, 127, z), GRASS);
        }
    }
    world
}

fn instantaneo_manual(seed: u64, dia: u32, animais: Vec<ResumoAnimal>) -> Instantaneo {
    let _ = seed;
    let mut contagens = [0u32; ESPECIES];
    for a in &animais {
        contagens[a.especie as usize] += 1;
    }
    Instantaneo {
        dia,
        regioes: vec![ResumoRegiao {
            chave: (0, 0),
            contagens,
            referencia: [20.0; ESPECIES],
            biomassa_frac: 0.7,
            corredores: [false; 4],
        }],
        animais,
        eventos: Vec::new(),
        texto_save: String::new(),
    }
}

#[test]
fn materializacao_sem_duplicacao_com_histerese() {
    let seed = 1357u64;
    let (ax, az) = ancora_em_terra(seed, (0, 0), OVELHA, 0);
    let world = planicie_de_grama(seed, (ax as i32, az as i32));
    let player = Vec3::new(ax, 128.0, az);
    // 60 ovelhas abstratas: teto de materialização manda.
    let animais: Vec<ResumoAnimal> = (1..=60)
        .map(|id| ResumoAnimal {
            id,
            especie: OVELHA as u8,
            regiao: (0, 0),
            alcateia: 0,
            idade: 40,
            saude: 1.0,
        })
        .collect();
    let snap = instantaneo_manual(seed, 0, animais);
    let mut projecao = Projecao::new();
    let mut mobs: Vec<Mob> = Vec::new();
    let rel = projecao.sincronizar(&snap, seed, &world, &mut mobs, player, &[]);
    assert_eq!(rel.ativos, TETO_MATERIALIZADOS);
    assert_eq!(mobs.len(), TETO_MATERIALIZADOS);
    let ids: HashSet<u64> = mobs.iter().filter_map(|m| m.eco_id).collect();
    assert_eq!(ids.len(), mobs.len(), "uma entidade por ID, sem duplicar");
    assert!(mobs.iter().all(|m| m.kind == MobKind::Sheep));

    // Sincronizar de novo no mesmo lugar não duplica nem troca IDs.
    let rel2 = projecao.sincronizar(&snap, seed, &world, &mut mobs, player, &[]);
    assert_eq!(rel2.materializou, 0);
    assert_eq!(rel2.ativos, TETO_MATERIALIZADOS);
    let ids2: HashSet<u64> = mobs.iter().filter_map(|m| m.eco_id).collect();
    assert_eq!(ids, ids2);

    // Jogador longe: tudo desmaterializa (registro continua vivo).
    let longe = Vec3::new(ax + 400.0, 128.0, az + 400.0);
    let rel3 = projecao.sincronizar(&snap, seed, &world, &mut mobs, longe, &[]);
    assert_eq!(rel3.ativos, 0);
    assert!(mobs.is_empty());

    // Voltando, rematerializa os mesmos IDs (posição guardada).
    let rel4 = projecao.sincronizar(&snap, seed, &world, &mut mobs, player, &[]);
    assert_eq!(rel4.ativos, TETO_MATERIALIZADOS);
    let ids4: HashSet<u64> = mobs.iter().filter_map(|m| m.eco_id).collect();
    assert_eq!(ids, ids4);

    // Morte no lote remove a entidade e libera a vaga para outra.
    let morto = *ids.iter().next().unwrap();
    let eventos = vec![Evento::Morte {
        id: morto,
        regiao: (0, 0),
        especie: OVELHA as u8,
        causa: Cause::Predation,
    }];
    let mut snap2 = snap.clone();
    snap2.animais.retain(|a| a.id != morto);
    let rel5 = projecao.sincronizar(&snap2, seed, &world, &mut mobs, player, &eventos);
    assert_eq!(rel5.removidos_morte, 1);
    assert!(mobs.iter().all(|m| m.eco_id != Some(morto)));
    assert_eq!(rel5.ativos, TETO_MATERIALIZADOS, "vaga reposta por outra ovelha");
    let ids5: HashSet<u64> = mobs.iter().filter_map(|m| m.eco_id).collect();
    assert_eq!(ids5.len(), mobs.len());
}

#[test]
fn especies_sem_modelo_ficam_abstratas() {
    // Galinha/vaca/lobo/raposa contam na ecologia e no F3, mas ainda
    // não têm modelo no jogo: não materializam nesta etapa.
    let seed = 2468u64;
    let animais: Vec<ResumoAnimal> = [GALINHA, VACA, LOBO, RAPOSA, PORCO]
        .iter()
        .enumerate()
        .map(|(i, especie)| ResumoAnimal {
            id: i as u64 + 1,
            especie: *especie as u8,
            regiao: (0, 0),
            alcateia: 0,
            idade: 40,
            saude: 1.0,
        })
        .collect();
    // Jogador na âncora do porco: só ele (com modelo) materializa.
    let (px, pz) = ancora_em_terra(seed, (0, 0), PORCO, 0);
    let world = planicie_de_grama(seed, (px as i32, pz as i32));
    let player = Vec3::new(px, 128.0, pz);
    let snap = instantaneo_manual(seed, 0, animais);
    let mut projecao = Projecao::new();
    let mut mobs: Vec<Mob> = Vec::new();
    let rel = projecao.sincronizar(&snap, seed, &world, &mut mobs, player, &[]);
    assert_eq!(rel.ativos, 1, "só o porco (com modelo) materializa");
    assert_eq!(mobs[0].kind, MobKind::Pig);
}

#[test]
fn trabalhador_passo_remocao_e_f3() {
    let seed = 20261212u64;
    let (sx, sz) = find_spawn(seed);
    let mut cliente = ClienteEco::novo(seed, None);
    assert!(cliente.erro_carga.is_none());
    cliente.garantir_ao_redor(sx as f32, sz as f32);
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        cliente.poll();
        if cliente
            .atual()
            .is_some_and(|s| !s.regioes.is_empty() && !s.animais.is_empty())
        {
            break;
        }
        assert!(Instant::now() < limite, "trabalhador não criou regiões");
        std::thread::sleep(Duration::from_millis(10));
    }
    let linha = cliente.linha_f3(sx as f32, sz as f32, 0);
    assert!(linha.contains("ECO ON"), "linha F3: {linha}");
    assert!(linha.contains("OV"), "linha F3 sem populações: {linha}");

    // Passo diário fora da thread principal.
    cliente.passo_dia(Ambiente::default());
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        cliente.poll();
        if cliente.atual().is_some_and(|s| s.dia >= 1) {
            break;
        }
        assert!(Instant::now() < limite, "passo diário não voltou");
        std::thread::sleep(Duration::from_millis(10));
    }
    // Morte pelo jogador entra no ledger e some do instantâneo.
    let alvo = cliente.atual().unwrap().animais[0].id;
    cliente.remover_animal(alvo, Cause::Player);
    let limite = Instant::now() + Duration::from_secs(20);
    loop {
        let (eventos, logs) = cliente.poll();
        if eventos.iter().any(|e| matches!(e, Evento::Morte { id, causa: Cause::Player, .. } if *id == alvo)) {
            assert!(logs.iter().any(|l| l.contains("jogador")), "log resumido: {logs:?}");
            break;
        }
        assert!(Instant::now() < limite, "remoção não voltou");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(cliente.atual().unwrap().animal(alvo).is_none());
    // Texto de save do cliente é um snapshot válido e conservado.
    let texto = cliente.texto_save().expect("texto de save").to_string();
    let mundo = EcoWorld::load_text(&texto).expect("snapshot do trabalhador válido");
    assert!(mundo.conserved());
    assert_eq!(mundo.deaths()[Cause::Player as usize], 1);
}

#[test]
fn f3_mostra_estado_da_chave() {
    let info = DebugInfo {
        ecossistema: "ECO OFF (TECHCRAFT_ECOSSISTEMA=1 LIGA)".to_string(),
        ..DebugInfo::default()
    };
    assert!(info.lines().iter().any(|l| l.contains("ECO OFF")));
}
