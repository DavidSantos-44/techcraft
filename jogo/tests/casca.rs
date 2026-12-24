//! Testes da casca pura (`shell`): configurações, dificuldade, mundos
//! salvos, layouts/builders de menu e o teto de hostis por dificuldade
//! no spawner. Sem janela/GPU e sem dependência nova: pastas
//! temporárias próprias, limpas no fim de cada teste.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use jogo_voxel::audio::{AudioConfig, AudioEngine};
use jogo_voxel::block::{DIRT, GRASS, VOID_STONE};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::dimension::Dimension;
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{MobKind, Spawner};
use jogo_voxel::perf::GraphicsPreset;
use jogo_voxel::shell::{
    build_loading_screen, build_menu_screen, build_title_screen, confirm_delete_buttons,
    create_buttons, create_field_rects, death_buttons, delete_world, ensure_legacy_migrated,
    error_buttons, format_size, format_unix_date, list_worlds, parse_seed, pause_buttons,
    sanitize_world_name, settings_buttons, settings_row_rects, title_buttons,
    title_buttons_with_update, title_footer_rect, title_hint_rect, world_row_rects,
    worlds_buttons, ButtonId, Difficulty, MenuNav, MenuRect, SettingId, Settings, BUILD_LABEL,
    GAME_TITLE, WORLD_ROWS_VISIBLE,
};
use jogo_voxel::world::World;

// ---------------------------------------------------------------------
// Pasta temporária própria (única por processo/teste, limpa no Drop)
// ---------------------------------------------------------------------

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "jogo-voxel-casca-{}-{tag}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("cria pasta temporaria");
        TempDir(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn set_modified(path: &Path, unix_secs: u64) {
    let file = std::fs::File::options()
        .write(true)
        .open(path)
        .expect("abre arquivo para ajustar data");
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(unix_secs))
        .expect("ajusta data de modificacao");
}

// ---------------------------------------------------------------------
// Sanitização de nome e seed
// ---------------------------------------------------------------------

#[test]
fn sanitiza_nome_de_mundo() {
    assert_eq!(sanitize_world_name("Meu Mundo"), "meu-mundo");
    assert_eq!(
        sanitize_world_name("Mundo ÁÉÍ ÓÚ Ç Ñ"),
        "mundo-aei-ou-c-n"
    );
    assert_eq!(sanitize_world_name("àèì òù äëï öü"), "aei-ou-aei-ou");
    assert_eq!(sanitize_world_name("  --Casa   do--David!! "), "casa-do-david");
    assert_eq!(sanitize_world_name("mundo_2.0 final"), "mundo-2-0-final");
    // Vazio / só símbolos / travessia de caminho.
    assert_eq!(sanitize_world_name(""), "mundo");
    assert_eq!(sanitize_world_name("   "), "mundo");
    assert_eq!(sanitize_world_name("../.."), "mundo");
    assert_eq!(sanitize_world_name("../../etc/passwd"), "etc-passwd");
    assert_eq!(sanitize_world_name("..\\..\\windows"), "windows");
    // Reservados do Windows ganham sufixo; parecidos não.
    for reserved in ["con", "PRN", "aux", "nul", "com1", "COM9", "lpt3"] {
        assert_eq!(
            sanitize_world_name(reserved),
            format!("{}-mundo", reserved.to_ascii_lowercase()),
            "{reserved}"
        );
    }
    assert_eq!(sanitize_world_name("com10"), "com10");
    assert_eq!(sanitize_world_name("console"), "console");
    // Longo: corta em 40 e não termina em hífen.
    let long = sanitize_world_name(&"a".repeat(80));
    assert_eq!(long.chars().count(), 40);
    let hyphen_cut = sanitize_world_name(&format!("{}-{}", "a".repeat(39), "b".repeat(20)));
    assert_eq!(hyphen_cut.chars().count(), 39);
    assert!(!hyphen_cut.ends_with('-'));
    // O slug é ponto fixo do próprio sanitize (delete_world depende).
    for name in ["Meu Mundo", "CON", "", "../../x", &"z".repeat(60)] {
        let slug = sanitize_world_name(name);
        assert_eq!(sanitize_world_name(&slug), slug);
    }
}

#[test]
fn interpreta_seed_digitada() {
    // Vazia -> entropia passada pela casca.
    assert_eq!(parse_seed("", 12345), 12345);
    assert_eq!(parse_seed("   ", 999), 999);
    // Número (com sinal) -> valor como u64.
    assert_eq!(parse_seed("42", 7), 42);
    assert_eq!(parse_seed("  +42 ", 7), 42);
    assert_eq!(parse_seed("0", 7), 0);
    assert_eq!(parse_seed("-1", 7), u64::MAX);
    assert_eq!(parse_seed("-42", 7), (-42i64) as u64);
    assert_eq!(parse_seed("18446744073709551615", 7), u64::MAX);
    // Texto -> hash determinístico (mesmo texto, mesma seed; espaços
    // nas pontas não mudam; texto diferente muda).
    let a = parse_seed("casa do david", 7);
    assert_eq!(a, parse_seed("casa do david", 999));
    assert_eq!(a, parse_seed("  casa do david  ", 7));
    assert_ne!(a, parse_seed("casa do davi", 7));
    assert_ne!(parse_seed("mundo", 7), parse_seed("Mundo", 7));
}

#[test]
fn formata_tamanho_e_data() {
    assert_eq!(format_size(0), "0 B");
    assert_eq!(format_size(512), "512 B");
    assert_eq!(format_size(1023), "1023 B");
    assert_eq!(format_size(1024), "1 KB");
    assert_eq!(format_size(1536), "1.5 KB");
    assert_eq!(format_size(12 * 1024), "12 KB");
    assert_eq!(format_size(1_572_864), "1.5 MB"); // 1.5 * 1024 * 1024
    assert_eq!(format_size(3 * 1024 * 1024 * 1024), "3 GB");

    assert_eq!(format_unix_date(0), "--/--/----");
    assert_eq!(format_unix_date(86_400), "02/01/1970");
    assert_eq!(format_unix_date(951_782_400), "29/02/2000"); // bissexto
    assert_eq!(format_unix_date(1_700_000_000), "14/11/2023");
    assert_eq!(format_unix_date(1_800_000_000), "15/01/2027");
    // Hora dentro do dia não muda a data.
    assert_eq!(format_unix_date(1_700_000_000 + 3_600), "14/11/2023");
}

// ---------------------------------------------------------------------
// Mundos: criar, listar, migrar, apagar
// ---------------------------------------------------------------------

#[test]
fn cria_e_lista_mundos_ordenados() {
    let tmp = TempDir::new("lista");
    let base = tmp.path().join("mundos");

    // Base inexistente: lista vazia, sem panic.
    assert!(list_worlds(&base).is_empty());

    let antigo = jogo_voxel::shell::create_world_entry(&base, "Casa Antiga", 111, "sobrevivencia")
        .expect("cria mundo antigo");
    let novo = jogo_voxel::shell::create_world_entry(&base, "Mundo do David", 222, "criativo")
        .expect("cria mundo novo");
    assert_eq!(antigo.slug, "casa-antiga");
    assert_eq!(novo.slug, "mundo-do-david");
    assert_eq!(novo.seed, Some(222));
    assert_eq!(novo.mode.as_deref(), Some("criativo"));
    // Criar não cria save (a casca salva ao entrar), mas cria meta.
    assert!(!novo.save_path.exists());
    assert!(novo.dir.join("meta.cfg").is_file());
    assert_eq!(novo.size_bytes, 0);

    // Slug repetido ganha sufixo; nome vazio vira "Mundo novo".
    let repetido =
        jogo_voxel::shell::create_world_entry(&base, "Mundo do David", 333, "sobrevivencia")
            .expect("cria repetido");
    assert_eq!(repetido.slug, "mundo-do-david-2");
    let sem_nome = jogo_voxel::shell::create_world_entry(&base, "   ", 444, "")
        .expect("cria sem nome");
    assert_eq!(sem_nome.name, "Mundo novo");
    assert_eq!(sem_nome.slug, "mundo-novo");
    assert_eq!(sem_nome.mode, None);

    // Saves com tamanho/data conhecidos; pasta e arquivo estranhos são
    // ignorados pela listagem.
    std::fs::write(&antigo.save_path, vec![7u8; 1536]).unwrap();
    set_modified(&antigo.save_path, 1_700_000_000);
    std::fs::write(&novo.save_path, vec![9u8; 12 * 1024]).unwrap();
    set_modified(&novo.save_path, 1_800_000_000);
    std::fs::create_dir_all(base.join("pasta-estranha")).unwrap();
    std::fs::write(base.join("arquivo-solto.txt"), b"oi").unwrap();

    let worlds = list_worlds(&base);
    assert_eq!(worlds.len(), 4, "so mundos de verdade: {worlds:?}");
    // Mais recente primeiro.
    assert_eq!(worlds[0].slug, "mundo-do-david");
    assert_eq!(worlds[0].name, "Mundo do David");
    assert_eq!(worlds[0].seed, Some(222));
    assert_eq!(worlds[0].mode.as_deref(), Some("criativo"));
    assert_eq!(worlds[0].size_bytes, 12 * 1024);
    assert_eq!(worlds[0].size_text(), "12 KB");
    assert_eq!(worlds[0].date_text(), "15/01/2027");
    // O save mais velho (2023) fica por último: os sem save usam a
    // data do meta (agora), que é mais recente que ele.
    let ultimo = worlds.last().unwrap();
    assert_eq!(ultimo.slug, "casa-antiga");
    assert_eq!(ultimo.size_text(), "1.5 KB");
    assert_eq!(ultimo.date_text(), "14/11/2023");
    // Os sem save aparecem com tamanho 0 (data vem do meta).
    let sem_save = worlds.iter().find(|w| w.slug == "mundo-novo").unwrap();
    assert_eq!(sem_save.size_bytes, 0);
    assert_eq!(sem_save.size_text(), "0 B");
    assert!(sem_save.modified_unix.is_some());
}

#[test]
fn migra_save_antigo_sem_apagar_original() {
    let tmp = TempDir::new("migra");
    let base = tmp.path().join("mundos");
    let legacy = tmp.path().join("mundo.dvxl");

    // Sem save antigo: nada a migrar.
    assert!(ensure_legacy_migrated(&base, &legacy).unwrap().is_none());

    std::fs::write(&legacy, b"save-antigo-do-david").unwrap();
    let migrated = ensure_legacy_migrated(&base, &legacy)
        .unwrap()
        .expect("migrou");
    assert_eq!(migrated.slug, "mundo-antigo");
    assert_eq!(migrated.name, "Mundo antigo");
    assert_eq!(
        std::fs::read(&migrated.save_path).unwrap(),
        b"save-antigo-do-david"
    );
    // Original preservado (cópia, não move).
    assert_eq!(std::fs::read(&legacy).unwrap(), b"save-antigo-do-david");
    assert!(migrated.dir.join("meta.cfg").is_file());
    assert_eq!(list_worlds(&base).len(), 1);

    // Idempotente e sem sobrescrever: mexe no destino e migra de novo.
    std::fs::write(&migrated.save_path, b"progresso-novo").unwrap();
    let again = ensure_legacy_migrated(&base, &legacy)
        .unwrap()
        .expect("ja migrado devolve a entrada");
    assert_eq!(again.slug, "mundo-antigo");
    assert_eq!(std::fs::read(&again.save_path).unwrap(), b"progresso-novo");
    assert_eq!(std::fs::read(&legacy).unwrap(), b"save-antigo-do-david");

    // Meta preexistente é preservado na migração.
    let tmp2 = TempDir::new("migra-meta");
    let base2 = tmp2.path().join("mundos");
    let dir2 = base2.join("mundo-antigo");
    std::fs::create_dir_all(&dir2).unwrap();
    std::fs::write(dir2.join("meta.cfg"), "name=Meu Save Velho\nseed=77\n").unwrap();
    let legacy2 = tmp2.path().join("mundo.dvxl");
    std::fs::write(&legacy2, b"xyz").unwrap();
    let migrated2 = ensure_legacy_migrated(&base2, &legacy2).unwrap().unwrap();
    assert_eq!(migrated2.name, "Meu Save Velho");
    assert_eq!(migrated2.seed, Some(77));
}

#[test]
fn apaga_mundo_com_seguranca() {
    let tmp = TempDir::new("apaga");
    let base = tmp.path().join("mundos");
    let entry =
        jogo_voxel::shell::create_world_entry(&base, "Para Apagar", 1, "sobrevivencia").unwrap();
    std::fs::write(&entry.save_path, b"save").unwrap();

    // Slugs inválidos são recusados sem tocar em nada.
    for bad in ["../para-apagar", "..", "", "Para-Apagar", "a/b", "para apagar"] {
        assert!(!delete_world(&base, bad).unwrap(), "recusa {bad:?}");
    }
    assert!(entry.dir.is_dir(), "mundo intacto apos recusas");

    // Inexistente: false. Existente: apaga de verdade, uma vez só.
    assert!(!delete_world(&base, "nao-existe").unwrap());
    assert!(delete_world(&base, "para-apagar").unwrap());
    assert!(!entry.dir.exists());
    assert!(!delete_world(&base, "para-apagar").unwrap());

    // Arquivo solto com nome de slug não é mundo: não apaga.
    std::fs::write(base.join("solto"), b"nao apaga").unwrap();
    assert!(!delete_world(&base, "solto").unwrap());
    assert!(base.join("solto").is_file());
}

// ---------------------------------------------------------------------
// Configurações e dificuldade
// ---------------------------------------------------------------------

#[test]
fn configuracoes_padrao_e_round_trip() {
    let padrao = Settings::default();
    assert_eq!(padrao.preset, GraphicsPreset::Bonito);
    assert_eq!(padrao.radius, 6); // Bonito recalibrado p/ >120 FPS (foto/FPS real)
    assert_eq!(padrao.master_volume, 0.8);
    assert!(!padrao.muted);
    assert!(!padrao.music_enabled);
    assert_eq!(padrao.music_volume, 0.35);
    assert_eq!(padrao.sensitivity, 1.0);
    assert_eq!(padrao.fov_deg, 75.0);
    assert!(!padrao.invert_y);
    assert_eq!(padrao.difficulty, Difficulty::Normal);
    assert!(!padrao.fullscreen, "tela cheia nasce desligada");

    let custom = Settings {
        preset: GraphicsPreset::Ultra,
        radius: 9,
        master_volume: 0.5,
        muted: true,
        music_enabled: true,
        music_volume: 0.2,
        sensitivity: 1.7,
        fov_deg: 90.0,
        invert_y: true,
        difficulty: Difficulty::Hard,
        fullscreen: true,
    };
    assert_eq!(Settings::from_text(&custom.to_text()), custom);

    // Arquivo: salva e carrega; ausente vira padrão.
    let tmp = TempDir::new("settings");
    let path = tmp.path().join("config.cfg");
    assert_eq!(Settings::load(&path), padrao);
    custom.save(&path);
    assert_eq!(Settings::load(&path), custom);
}

#[test]
fn configuracoes_toleram_lixo_e_limitam() {
    let s = Settings::from_text(
        "# comentario\n\
         linha sem igual\n\
         chave_desconhecida=123\n\
         preset=ULTRA\n\
         radius=999\n\
         master_volume=NaN\n\
         muted=sim\n\
         music_enabled=talvez\n\
         music_volume=-2\n\
         sensitivity=abc\n\
         fov_deg=200\n\
         invert_y=1\n\
         difficulty=Difícil\n",
    );
    assert_eq!(s.preset, GraphicsPreset::Ultra);
    assert_eq!(s.radius, 10, "raio limitado");
    assert_eq!(s.master_volume, 0.8, "NaN vira padrao");
    assert!(s.muted);
    assert!(!s.music_enabled, "valor invalido mantem padrao");
    assert_eq!(s.music_volume, 0.0);
    assert_eq!(s.sensitivity, 1.0);
    assert_eq!(s.fov_deg, 110.0);
    assert!(s.invert_y);
    assert_eq!(s.difficulty, Difficulty::Hard);

    // clamped direto: NaN/infinito viram padrão, resto limita.
    let quebrado = Settings {
        radius: -5,
        master_volume: f32::INFINITY,
        music_volume: f32::NAN,
        sensitivity: 99.0,
        fov_deg: f32::NEG_INFINITY,
        ..Settings::default()
    }
    .clamped();
    assert_eq!(quebrado.radius, 2);
    assert_eq!(quebrado.master_volume, 0.8);
    assert_eq!(quebrado.music_volume, 0.35);
    assert_eq!(quebrado.sensitivity, 3.0);
    assert_eq!(quebrado.fov_deg, 75.0);
}

#[test]
fn ajusta_cada_item_das_configuracoes() {
    let mut s = Settings::default();

    // Preset cicla e recoloca o raio no valor do preset.
    s.radius = 3;
    s.adjust(SettingId::Preset, 1);
    assert_eq!(s.preset, GraphicsPreset::Ultra);
    assert_eq!(s.radius, 8);
    s.adjust(SettingId::Preset, 1);
    assert_eq!(s.preset, GraphicsPreset::Leve);
    assert_eq!(s.radius, 4);
    s.adjust(SettingId::Preset, -1);
    assert_eq!(s.preset, GraphicsPreset::Ultra);
    assert_eq!(s.radius, 8);

    // Raio anda de 1 em 1 e para nas bordas.
    s.adjust(SettingId::Radius, 1);
    assert_eq!(s.radius, 9);
    s.adjust(SettingId::Radius, -1);
    s.adjust(SettingId::Radius, -1);
    assert_eq!(s.radius, 7);
    s.radius = 10;
    s.adjust(SettingId::Radius, 1);
    assert_eq!(s.radius, 10);
    s.radius = 2;
    s.adjust(SettingId::Radius, -1);
    assert_eq!(s.radius, 2);

    // Volumes de 0.1 em 0.1, sem deriva e com borda.
    s.adjust(SettingId::Volume, 1);
    assert_eq!(s.master_volume, 0.9);
    s.adjust(SettingId::Volume, 1);
    assert_eq!(s.master_volume, 1.0);
    s.adjust(SettingId::Volume, 1);
    assert_eq!(s.master_volume, 1.0);
    s.adjust(SettingId::Volume, -1);
    assert_eq!(s.master_volume, 0.9);
    s.adjust(SettingId::MusicVolume, -1);
    assert!((s.music_volume - 0.3).abs() < 1e-6, "{}", s.music_volume);

    // Booleanos alternam nos dois sentidos.
    s.adjust(SettingId::Muted, 1);
    assert!(s.muted);
    s.adjust(SettingId::Muted, -1);
    assert!(!s.muted);
    s.adjust(SettingId::Music, 1);
    assert!(s.music_enabled);
    s.adjust(SettingId::InvertY, 1);
    assert!(s.invert_y);

    // Sensibilidade 0.1, FOV 5 graus, com bordas.
    s.adjust(SettingId::Sensitivity, 1);
    assert_eq!(s.sensitivity, 1.1);
    s.sensitivity = 0.2;
    s.adjust(SettingId::Sensitivity, -1);
    assert_eq!(s.sensitivity, 0.2);
    s.adjust(SettingId::Fov, 1);
    assert_eq!(s.fov_deg, 80.0);
    s.adjust(SettingId::Fov, -1);
    s.adjust(SettingId::Fov, -1);
    assert_eq!(s.fov_deg, 70.0);

    // Dificuldade cicla nos dois sentidos.
    s.adjust(SettingId::Difficulty, 1);
    assert_eq!(s.difficulty, Difficulty::Hard);
    s.adjust(SettingId::Difficulty, 1);
    assert_eq!(s.difficulty, Difficulty::Peaceful);
    s.adjust(SettingId::Difficulty, -1);
    assert_eq!(s.difficulty, Difficulty::Hard);

    // dir == 0 não mexe em nada.
    let antes = s;
    for id in SettingId::ALL {
        s.adjust(id, 0);
    }
    assert_eq!(s, antes);

    // Rótulos e valores: maiúsculas acentuadas (fonte bitmap 5x11).
    assert_eq!(SettingId::ALL.len(), 11);
    for id in SettingId::ALL {
        assert!(!id.label().is_empty());
        assert!(
            id.label().chars().all(|c| c.is_uppercase() || c == ' '),
            "rotulo {:?}",
            id.label()
        );
        assert!(!s.value_text(id).is_empty());
    }
    let padrao = Settings::default();
    assert_eq!(padrao.value_text(SettingId::Preset), "BONITO");
    assert_eq!(padrao.value_text(SettingId::Radius), "6");
    assert_eq!(padrao.value_text(SettingId::Volume), "80%");
    assert_eq!(padrao.value_text(SettingId::Muted), "NÃO");
    assert_eq!(padrao.value_text(SettingId::Music), "DESLIGADA");
    assert_eq!(padrao.value_text(SettingId::MusicVolume), "35%");
    assert_eq!(padrao.value_text(SettingId::Sensitivity), "1.0X");
    assert_eq!(padrao.value_text(SettingId::Fov), "75");
    assert_eq!(padrao.value_text(SettingId::Difficulty), "NORMAL");
    assert_eq!(padrao.value_text(SettingId::Fullscreen), "NÃO");
    assert_eq!(SettingId::Fullscreen.label(), "TELA CHEIA");
}

#[test]
fn dificuldade_valores_ciclo_e_nomes() {
    assert_eq!(Difficulty::Peaceful.name(), "PACÍFICO");
    assert_eq!(Difficulty::Easy.name(), "FÁCIL");
    assert_eq!(Difficulty::Normal.name(), "NORMAL");
    assert_eq!(Difficulty::Hard.name(), "DIFÍCIL");

    assert_eq!(Difficulty::Peaceful.hostile_damage_multiplier(), 0.0);
    assert_eq!(Difficulty::Easy.hostile_damage_multiplier(), 0.5);
    assert_eq!(Difficulty::Normal.hostile_damage_multiplier(), 1.0);
    assert_eq!(Difficulty::Hard.hostile_damage_multiplier(), 1.5);

    assert_eq!(Difficulty::Peaceful.hostile_cap(), 0);
    assert_eq!(Difficulty::Easy.hostile_cap(), 6);
    assert_eq!(Difficulty::Normal.hostile_cap(), 12);
    assert_eq!(Difficulty::Hard.hostile_cap(), 18);

    // Ciclo completo nos dois sentidos.
    let mut d = Difficulty::Peaceful;
    for expected in [
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
        Difficulty::Peaceful,
    ] {
        d = d.next();
        assert_eq!(d, expected);
    }
    assert_eq!(Difficulty::Peaceful.prev(), Difficulty::Hard);
    assert_eq!(Difficulty::Hard.prev(), Difficulty::Normal);

    assert_eq!(Difficulty::from_name("pacifico"), Some(Difficulty::Peaceful));
    assert_eq!(Difficulty::from_name("Pacífico"), Some(Difficulty::Peaceful));
    assert_eq!(Difficulty::from_name("FACIL"), Some(Difficulty::Easy));
    assert_eq!(Difficulty::from_name(" easy "), Some(Difficulty::Easy));
    assert_eq!(Difficulty::from_name("normal"), Some(Difficulty::Normal));
    assert_eq!(Difficulty::from_name("dificil"), Some(Difficulty::Hard));
    assert_eq!(Difficulty::from_name("hard"), Some(Difficulty::Hard));
    assert_eq!(Difficulty::from_name("impossivel"), None);
    assert_eq!(Difficulty::from_name(""), None);

    // Preset por nome (perf): caixa-insensível, lixo vira None.
    assert_eq!(GraphicsPreset::from_name("leve"), Some(GraphicsPreset::Leve));
    assert_eq!(GraphicsPreset::from_name(" BONITO "), Some(GraphicsPreset::Bonito));
    assert_eq!(GraphicsPreset::from_name("Ultra"), Some(GraphicsPreset::Ultra));
    assert_eq!(GraphicsPreset::from_name("medio"), None);
    assert_eq!(GraphicsPreset::Bonito.prev(), GraphicsPreset::Leve);
    assert_eq!(GraphicsPreset::Leve.prev(), GraphicsPreset::Ultra);
}

#[test]
fn ponte_entre_configuracoes_e_audio() {
    let mut s = Settings {
        master_volume: 0.4,
        muted: true,
        music_enabled: true,
        music_volume: 0.6,
        ..Settings::default()
    };
    let audio = s.audio_config();
    assert_eq!(audio.master_volume, 0.4);
    assert!(audio.muted);
    assert!(audio.music_enabled);
    assert_eq!(audio.music_volume, 0.6);
    assert_eq!(audio.sfx_volume, 1.0);

    s.apply_audio(AudioConfig {
        master_volume: 0.25,
        muted: false,
        sfx_volume: 0.5,
        music_enabled: false,
        music_volume: 0.1,
    });
    assert_eq!(s.master_volume, 0.25);
    assert!(!s.muted);
    assert!(!s.music_enabled);
    assert_eq!(s.music_volume, 0.1);
    // Outros campos intactos.
    assert_eq!(s.preset, GraphicsPreset::Bonito);
    assert_eq!(s.difficulty, Difficulty::Normal);

    // Motor de áudio: apply_config troca, persiste e limita.
    let tmp = TempDir::new("audio");
    let path = tmp.path().join("audio.cfg");
    let mut engine = AudioEngine::new(path.clone());
    engine.apply_config(AudioConfig {
        master_volume: 0.3,
        muted: true,
        sfx_volume: 0.9,
        music_enabled: true,
        music_volume: 0.45,
    });
    assert_eq!(engine.config.master_volume, 0.3);
    assert!(engine.config.muted);
    assert!(engine.config.music_enabled);
    let saved = AudioConfig::load(&path);
    assert_eq!(saved, engine.config, "persistiu no config_path");

    engine.apply_config(AudioConfig {
        master_volume: f32::NAN,
        ..AudioConfig::default()
    });
    assert_eq!(engine.config.master_volume, 0.8, "NaN vira padrao");
}

// ---------------------------------------------------------------------
// Menus: navegação, layouts e geometria
// ---------------------------------------------------------------------

#[test]
fn navegacao_de_menu_e_ciclica() {
    let mut nav = MenuNav::new(4);
    assert_eq!(nav.selected, 0);
    nav.move_by(1);
    assert_eq!(nav.selected, 1);
    nav.move_by(-1);
    nav.move_by(-1);
    assert_eq!(nav.selected, 3, "volta pela ponta");
    nav.move_by(1);
    assert_eq!(nav.selected, 0, "avanca pela ponta");
    nav.move_by(9);
    assert_eq!(nav.selected, 1);
    nav.move_by(-9);
    assert_eq!(nav.selected, 0);

    // Lista encolheu: clamp traz de volta. Lista vazia: nada quebra.
    nav.selected = 3;
    nav.count = 2;
    nav.clamp();
    assert_eq!(nav.selected, 1);
    let mut empty = MenuNav::new(0);
    empty.move_by(1);
    empty.move_by(-1);
    empty.clamp();
    assert_eq!(empty.selected, 0);
}

fn assert_rect_inside(rect: MenuRect, contexto: &str) {
    assert!(rect.width() > 0.0 && rect.height() > 0.0, "{contexto}: {rect:?}");
    assert!(
        rect.x0 >= -1.0 && rect.x1 <= 1.0 && rect.y0 >= -1.0 && rect.y1 <= 1.0,
        "{contexto} fora da tela: {rect:?}"
    );
    assert!(rect.contains(rect.center()), "{contexto}: centro fora");
    assert!(!rect.contains((2.0, 2.0)), "{contexto}: longe dentro");
}

fn assert_no_overlap(rects: &[MenuRect], contexto: &str) {
    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let (a, b) = (rects[i], rects[j]);
            let overlap =
                a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;
            assert!(!overlap, "{contexto}: {a:?} sobrepoe {b:?}");
        }
    }
}

#[test]
fn layouts_de_menu_cabem_na_tela() {
    for aspect in [0.5, 1.0, 16.0 / 9.0, 21.0 / 9.0, 4.0, f32::NAN, 0.0] {
        let conjuntos: Vec<(&str, Vec<MenuRect>)> = vec![
            ("titulo", title_buttons(aspect, true).iter().map(|b| b.rect).collect()),
            ("pausa", pause_buttons(aspect).iter().map(|b| b.rect).collect()),
            ("morte", death_buttons(aspect).iter().map(|b| b.rect).collect()),
            ("mundos-botoes", worlds_buttons(aspect, true).iter().map(|b| b.rect).collect()),
            ("mundos-linhas", world_row_rects(aspect)),
            ("criar-campos", create_field_rects(aspect).to_vec()),
            ("criar-botoes", create_buttons(aspect).iter().map(|b| b.rect).collect()),
            ("config-linhas", settings_row_rects(aspect)),
            ("config-botoes", settings_buttons(aspect).iter().map(|b| b.rect).collect()),
            ("confirmar", confirm_delete_buttons(aspect).iter().map(|b| b.rect).collect()),
            ("erro", error_buttons(aspect).iter().map(|b| b.rect).collect()),
        ];
        for (nome, rects) in &conjuntos {
            for rect in rects {
                assert_rect_inside(*rect, &format!("{nome} aspect {aspect}"));
            }
            assert_no_overlap(rects, &format!("{nome} aspect {aspect}"));
        }
        // Conjuntos da mesma tela também não se sobrepõem.
        let mut mundos = world_row_rects(aspect);
        mundos.extend(worlds_buttons(aspect, true).iter().map(|b| b.rect));
        assert_no_overlap(&mundos, "tela de mundos");
        let mut config = settings_row_rects(aspect);
        config.extend(settings_buttons(aspect).iter().map(|b| b.rect));
        assert_no_overlap(&config, "tela de configuracoes");
        let mut criar = create_field_rects(aspect).to_vec();
        criar.extend(create_buttons(aspect).iter().map(|b| b.rect));
        assert_no_overlap(&criar, "tela de criar mundo");
    }
}

#[test]
fn botoes_de_menu_ids_rotulos_e_habilitados() {
    let aspect = 16.0 / 9.0;

    // Título: Jogar desabilitado sem mundos, habilitado com mundos.
    let sem = title_buttons(aspect, false);
    assert_eq!(sem.len(), 4);
    assert_eq!(sem[0].id, ButtonId::Play);
    assert_eq!(sem[0].label, "JOGAR");
    assert!(!sem[0].enabled, "sem mundos, Jogar desabilitado");
    assert!(sem[1..].iter().all(|b| b.enabled));
    assert_eq!(sem[1].id, ButtonId::NewWorld);
    assert_eq!(sem[2].id, ButtonId::Settings);
    assert_eq!(sem[3].id, ButtonId::Quit);
    assert!(title_buttons(aspect, true)[0].enabled);
    // Hit test: centro do botão cai nele e em nenhum outro.
    let centro = sem[1].rect.center();
    assert!(sem[1].rect.contains(centro));
    assert!(!sem[0].rect.contains(centro));

    let pausa = pause_buttons(aspect);
    assert_eq!(
        pausa.iter().map(|b| b.id).collect::<Vec<_>>(),
        vec![ButtonId::Continue, ButtonId::Settings, ButtonId::SaveAndTitle]
    );
    let morte = death_buttons(aspect);
    assert_eq!(
        morte.iter().map(|b| b.id).collect::<Vec<_>>(),
        vec![ButtonId::Respawn, ButtonId::SaveAndTitle]
    );

    // Mundos: Apagar depende da seleção.
    let mundos = worlds_buttons(aspect, false);
    assert_eq!(mundos.len(), 4);
    assert_eq!(mundos[2].id, ButtonId::DeleteWorld);
    assert!(!mundos[2].enabled);
    assert!(worlds_buttons(aspect, true)[2].enabled);
    assert_eq!(world_row_rects(aspect).len(), WORLD_ROWS_VISIBLE);
    assert_eq!(WORLD_ROWS_VISIBLE, 6);

    let criar = create_buttons(aspect);
    assert_eq!(
        criar.iter().map(|b| b.id).collect::<Vec<_>>(),
        vec![ButtonId::CreateWorld, ButtonId::Back]
    );
    assert_eq!(create_field_rects(aspect).len(), 3);

    assert_eq!(settings_row_rects(aspect).len(), SettingId::ALL.len());
    let config = settings_buttons(aspect);
    assert_eq!(config.len(), 1);
    assert_eq!(config[0].id, ButtonId::Back);

    let confirmar = confirm_delete_buttons(aspect);
    assert_eq!(
        confirmar.iter().map(|b| b.id).collect::<Vec<_>>(),
        vec![ButtonId::ConfirmDelete, ButtonId::CancelDelete]
    );
    let erro = error_buttons(aspect);
    assert_eq!(erro.len(), 1);
    assert_eq!(erro[0].id, ButtonId::Back);
}

#[test]
fn builders_de_tela_geram_geometria_valida() {
    let aspect = 16.0 / 9.0;
    let buttons = title_buttons(aspect, true);

    let title = build_title_screen(aspect, &buttons, 0, None, 0.0);
    assert!(!title.is_empty());
    for v in &title {
        assert!(v.position[0].is_finite() && v.position[1].is_finite());
        assert!(v.position[0].abs() <= 1.001 && v.position[1].abs() <= 1.001);
        assert!(v.color.iter().all(|c| c.is_finite()));
    }
    // Seleção, hover e pulso mudam o desenho.
    assert_ne!(title, build_title_screen(aspect, &buttons, 1, None, 0.0));
    assert_ne!(title, build_title_screen(aspect, &buttons, 0, Some(2), 0.0));
    assert_ne!(title, build_title_screen(aspect, &buttons, 0, None, 1.3));
    // Botão desabilitado desenha diferente do habilitado.
    let sem_mundos = title_buttons(aspect, false);
    assert_ne!(title, build_title_screen(aspect, &sem_mundos, 0, None, 0.0));
    // Entradas quebradas não quebram.
    assert!(!build_title_screen(f32::NAN, &[], 99, Some(99), f32::NAN).is_empty());

    let pausa = pause_buttons(aspect);
    let menu = build_menu_screen(aspect, "PAUSADO", "", &pausa, 0, None);
    assert!(!menu.is_empty());
    assert_ne!(menu, build_menu_screen(aspect, "PAUSADO", "subtitulo", &pausa, 0, None));
    assert_ne!(menu, build_menu_screen(aspect, "VOCÊ MORREU", "", &death_buttons(aspect), 0, None));
    assert!(!build_menu_screen(aspect, "", "", &[], 0, None).is_empty());

    let loading0 = build_loading_screen(aspect, "CARREGANDO MUNDO", 0.0);
    let loading_half = build_loading_screen(aspect, "CARREGANDO MUNDO", 0.5);
    let loading_full = build_loading_screen(aspect, "CARREGANDO MUNDO", 1.0);
    assert!(!loading0.is_empty());
    assert_ne!(loading0, loading_half);
    assert_ne!(loading_half, loading_full);
    // Progresso fora da faixa/NaN é limitado, sem panic.
    assert_eq!(build_loading_screen(aspect, "X", 2.0), build_loading_screen(aspect, "X", 1.0));
    assert_eq!(
        build_loading_screen(aspect, "X", f32::NAN),
        build_loading_screen(aspect, "X", 0.0)
    );
}

#[test]
fn titulo_techcraft_build_e_panorama_visivel() {
    // Nome e build do menu principal.
    assert_eq!(GAME_TITLE, "TECHCRAFT");
    assert!(!BUILD_LABEL.is_empty(), "BUILD_LABEL vazio some do rodape");

    // Botoes do titulo: presenca de menu principal (largos/altos),
    // sem invadir logo/subtitulo em cima nem dica/rodape embaixo,
    // em 16:9, 4:3 e ultrawide.
    for aspect in [16.0 / 9.0, 4.0 / 3.0, 21.0 / 9.0] {
        let buttons = title_buttons(aspect, true);
        assert_eq!(buttons.len(), 4);
        for b in &buttons {
            assert!(b.rect.height() >= 0.12, "botao baixo demais: {:?}", b.rect);
            assert!(b.rect.y1 <= 0.20, "botao invade o subtitulo: {:?}", b.rect);
            assert!(b.rect.y0 >= -0.55, "botao invade a dica: {:?}", b.rect);
        }
        // Mesma largura em pixels (proporcional a altura) em qualquer
        // janela: largura_ndc * aspect e constante.
        let px_width = buttons[0].rect.width() * aspect;
        assert!(
            (1.20..=1.36).contains(&px_width),
            "largura do botao fora do esperado em aspect {aspect}: {px_width}"
        );
    }

    // O fundo do titulo e vinheta translucida: nenhum triangulo
    // cobrindo pontos livres da tela (bordas, centro abaixo dos
    // botoes, cantos) pode ser opaco — o panorama tem que aparecer.
    let aspect = 16.0 / 9.0;
    let buttons = title_buttons(aspect, true);
    let verts = build_title_screen(aspect, &buttons, 0, None, 0.0);
    let cobre = |tri: &[jogo_voxel::hud::HudVertex], px: f32, py: f32| {
        let (a, b, c) = (tri[0].position, tri[1].position, tri[2].position);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < f32::EPSILON {
            return false;
        }
        let w0 = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area;
        let w1 = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
        let w2 = 1.0 - w0 - w1;
        w0 >= -0.001 && w1 >= -0.001 && w2 >= -0.001
    };
    for (px, py, onde) in [
        (-0.95, 0.0, "borda esquerda"),
        (0.95, 0.0, "borda direita"),
        (0.0, -0.75, "centro abaixo dos botoes"),
        (-0.98, 0.98, "canto superior"),
        (0.98, -0.80, "borda inferior direita"),
    ] {
        let mut algum = false;
        for tri in verts.chunks_exact(3) {
            if cobre(tri, px, py) {
                algum = true;
                assert!(
                    tri[0].color[3] < 0.85,
                    "fundo opaco em {onde} ({px}, {py}): alfa {}",
                    tri[0].color[3]
                );
            }
        }
        assert!(algum, "nenhum vertice cobre {onde} ({px}, {py})");
    }
}

// ---------------------------------------------------------------------
// Spawner com teto de dificuldade
// ---------------------------------------------------------------------

/// Mundo plano de laboratório (mesmo padrão de tests/progressao.rs):
/// chão de grama em y=40, ar acima.
fn flat_world() -> World {
    let mut world = World::new(99);
    for cx in -2..=2 {
        for cz in -2..=2 {
            let mut chunk = Chunk::new(ChunkPos::new(cx, cz));
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(x, 39, z, DIRT);
                    chunk.set(x, 40, z, GRASS);
                }
            }
            chunk.edited = true;
            world.insert_chunk(chunk);
        }
    }
    world
}

#[test]
fn pacifico_nao_nasce_hostil_mas_passivo_continua() {
    let world = flat_world();
    let player = Vec3::new(8.5, 41.0, 8.5);
    let cap = Difficulty::Peaceful.hostile_cap();
    assert_eq!(cap, 0);

    // Noite fechada com teto 0: nenhum hostil nasce, por mais que tente.
    let mut spawner = Spawner::new(777);
    for _ in 0..60 {
        assert!(
            spawner
                .tick_difficulty(&world, &[], player, -0.8, 2.1, cap)
                .is_none(),
            "pacifico nao nasce hostil a noite"
        );
    }

    // De dia o passivo continua nascendo normalmente.
    let mut spawner = Spawner::new(2026);
    let mut spawned = None;
    for _ in 0..40 {
        if let Some(mob) = spawner.tick_difficulty(&world, &[], player, 0.8, 2.1, cap) {
            spawned = Some(mob);
            break;
        }
    }
    let passive = spawned.expect("passivo nasce de dia mesmo no pacifico");
    assert!(matches!(passive.kind, MobKind::Pig | MobKind::Sheep | MobKind::Rabbit | MobKind::Cow | MobKind::Chicken));

    // Com teto normal, a noite volta a nascer hostil.
    let mut spawner = Spawner::new(777);
    let mut spawned = None;
    for _ in 0..40 {
        if let Some(mob) = spawner.tick_difficulty(
            &world,
            &[],
            player,
            -0.8,
            2.1,
            Difficulty::Normal.hostile_cap(),
        ) {
            spawned = Some(mob);
            break;
        }
    }
    let hostile = spawned.expect("hostil nasce a noite no normal");
    assert!(matches!(hostile.kind, MobKind::Zombie | MobKind::Enderman));

    // Dimensão final com teto 0: enderman também não nasce (plataforma
    // de pedra do vazio igual à de tests/final.rs).
    let mut final_world = World::new_dimension(4242, Dimension::Final);
    for z in -24..=24 {
        for x in -24..=24 {
            final_world.set_block_quiet(IVec3::new(x, 64, z), VOID_STONE);
        }
    }
    let mut spawner = Spawner::new(777);
    for _ in 0..40 {
        assert!(spawner
            .tick_difficulty(&final_world, &[], Vec3::new(0.5, 65.0, 0.5), 0.0, 2.1, 0)
            .is_none());
    }
    // E com teto, nasce (o teto 0 é o que segura, não a plataforma).
    let mut spawner = Spawner::new(777);
    let mut spawned = None;
    for _ in 0..40 {
        if let Some(mob) =
            spawner.tick_difficulty(&final_world, &[], Vec3::new(0.5, 65.0, 0.5), 0.0, 2.1, 6)
        {
            spawned = Some(mob);
            break;
        }
    }
    assert_eq!(spawned.map(|m| m.kind), Some(MobKind::Enderman));
}


#[test]
fn botao_atualizar_no_topo_sem_sobreposicao() {
    // Regressão 2026-12-12: ATUALIZAR era o 5º botão, embaixo de
    // SAIR, e a pílula de dica era desenhada por cima do centro dele.
    // Agora ele é o primeiro da pilha e a pílula desce abaixo de
    // todos os botões, sem tocar botão nem rodapé, em qualquer tela.
    for aspect in [16.0 / 9.0, 4.0 / 3.0, 21.0 / 9.0] {
        let buttons =
            title_buttons_with_update(aspect, true, Some(("ATUALIZAR PARA V-GEOGRAFIA", true)));
        assert_eq!(buttons.len(), 5);
        assert_eq!(buttons[0].id, ButtonId::Update, "atualizar no topo");
        assert!(buttons[0].enabled);
        // Clicável: o centro cai nele e em nenhum outro botão.
        let centro = buttons[0].rect.center();
        assert!(buttons[0].rect.contains(centro));
        assert!(buttons[1..].iter().all(|b| !b.rect.contains(centro)));
        // Sem sobreposição: botões + pílula + rodapé.
        let mut rects: Vec<MenuRect> = buttons.iter().map(|b| b.rect).collect();
        rects.push(title_hint_rect(aspect, &buttons).expect("pílula de dica"));
        rects.push(title_footer_rect());
        assert_no_overlap(&rects, "titulo com atualizacao");
        // A tela desenhada com atualização difere da sem (botão existe
        // na geometria, não só no layout).
        let sem = title_buttons(aspect, true);
        assert_ne!(
            build_title_screen(aspect, &buttons, 1, None, 0.7),
            build_title_screen(aspect, &sem, 0, None, 0.7)
        );
    }
}
