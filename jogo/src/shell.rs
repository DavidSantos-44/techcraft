//! Casca do jogo (parte pura): título, configurações, dificuldade,
//! lista/criação de mundos e geometria dos menus.
//!
//! Tudo aqui é lógica pura e testável sem janela/GPU: a casca de
//! renderização (`render`) só lê entrada do teclado/mouse, chama estas
//! funções e desenha os vértices devolvidos no mesmo pipeline do HUD.
//! Nenhum código ou asset de terceiros: visual próprio, vibrante no
//! espírito Bedrock/Dungeons (verde, dourado e azul escuro).
//!
//! Convenções: coordenadas NDC (-1..1, origem no centro, y para cima),
//! como o resto do HUD; a fonte bitmap 5x11 do HUD tem acentos do
//! português e minúsculas, então os textos de tela vão acentuados.
//! Arquivos de
//! configuração são `chave=valor` tolerantes a lixo, igual ao
//! `audio.cfg`.

use crate::audio::AudioConfig;
use crate::hud::{
    fit_px_h, push_rect, push_text, push_text_centered_fitted, text_height, text_rect,
    text_width, HudVertex, TEXT_CHAR_PIXELS,
};
use crate::perf::GraphicsPreset;
use std::path::{Path, PathBuf};

/// Nome do jogo. A logo da tela inicial desenha as 4 primeiras letras
/// ("TECH") em ciano e o resto ("CRAFT") em dourado.
pub const GAME_TITLE: &str = "TECHCRAFT";

/// Linha de apoio sob a logo da tela inicial.
pub const GAME_SUBTITLE: &str = "Construa. Explore. Sobreviva.";

/// Rótulo da build exibido no rodapé da tela inicial. Vem da fonte
/// única em `updater::CURRENT_LABEL` (versão+rótulo num lugar só).
pub const BUILD_LABEL: &str = crate::updater::CURRENT_LABEL;

// ---------------------------------------------------------------------
// Dificuldade
// ---------------------------------------------------------------------

/// Dificuldade do mundo: controla quantos hostis nascem e quanto dano
/// eles causam. Pacífico zera os dois (nenhum hostil nasce — ver
/// `mobs::Spawner::tick_difficulty` com teto 0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful,
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    /// Nome de tela (maiúsculas acentuadas, para a fonte bitmap).
    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Peaceful => "PACÍFICO",
            Difficulty::Easy => "FÁCIL",
            Difficulty::Normal => "NORMAL",
            Difficulty::Hard => "DIFÍCIL",
        }
    }

    /// Próxima dificuldade no ciclo pacífico → fácil → normal → difícil.
    pub fn next(self) -> Self {
        match self {
            Difficulty::Peaceful => Difficulty::Easy,
            Difficulty::Easy => Difficulty::Normal,
            Difficulty::Normal => Difficulty::Hard,
            Difficulty::Hard => Difficulty::Peaceful,
        }
    }

    /// Dificuldade anterior no ciclo (inverso de `next`).
    pub fn prev(self) -> Self {
        match self {
            Difficulty::Peaceful => Difficulty::Hard,
            Difficulty::Easy => Difficulty::Peaceful,
            Difficulty::Normal => Difficulty::Easy,
            Difficulty::Hard => Difficulty::Normal,
        }
    }

    /// Multiplicador do dano dos hostis sobre o jogador.
    pub fn hostile_damage_multiplier(self) -> f32 {
        match self {
            Difficulty::Peaceful => 0.0,
            Difficulty::Easy => 0.5,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.5,
        }
    }

    /// Teto de hostis vivos que o spawner mantém nesta dificuldade.
    pub fn hostile_cap(self) -> usize {
        match self {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => 6,
            Difficulty::Normal => 12,
            Difficulty::Hard => 18,
        }
    }

    /// Lê a dificuldade de um texto de configuração. Aceita os nomes em
    /// pt-BR e em inglês, com ou sem acento, caixa-insensível.
    pub fn from_name(name: &str) -> Option<Self> {
        match fold_ascii(name.trim()).as_str() {
            "pacifico" | "peaceful" => Some(Difficulty::Peaceful),
            "facil" | "easy" => Some(Difficulty::Easy),
            "normal" => Some(Difficulty::Normal),
            "dificil" | "hard" => Some(Difficulty::Hard),
            _ => None,
        }
    }

    /// Nome gravado no arquivo de configuração (minúsculas, sem acento).
    fn config_name(self) -> &'static str {
        match self {
            Difficulty::Peaceful => "pacifico",
            Difficulty::Easy => "facil",
            Difficulty::Normal => "normal",
            Difficulty::Hard => "dificil",
        }
    }
}

// ---------------------------------------------------------------------
// Configurações
// ---------------------------------------------------------------------

/// Configurações do jogador (gráficos, áudio, controles e dificuldade),
/// persistidas num arquivo `chave=valor` próprio da casca. Os campos de
/// áudio espelham o `AudioConfig` (ver `audio_config`/`apply_audio`),
/// para a tela de configurações mexer em tudo num lugar só.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub preset: GraphicsPreset,
    /// Raio de chunks ativos (2..=10). Trocar o preset recoloca o raio
    /// no valor do preset; depois dá para ajustar na mão.
    pub radius: i32,
    pub master_volume: f32,
    pub muted: bool,
    pub music_enabled: bool,
    pub music_volume: f32,
    /// Multiplicador da sensibilidade do mouse (0.2..=3.0).
    pub sensitivity: f32,
    /// Campo de visão vertical em graus (60..=110).
    pub fov_deg: f32,
    pub invert_y: bool,
    pub difficulty: Difficulty,
    /// Tela cheia (borderless no monitor atual). Alterna com F11 ou
    /// pela linha "TELA CHEIA" das configurações; persiste aqui e é
    /// aplicada ao abrir o jogo. Nasce desligada (janela 1280x720).
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let preset = GraphicsPreset::Bonito;
        Self {
            preset,
            radius: preset.settings().radius,
            master_volume: 0.8,
            muted: false,
            // Música nasce desligada, igual ao AudioConfig: só entra
            // quando o David ligar e aprovar.
            music_enabled: false,
            music_volume: 0.35,
            sensitivity: 1.0,
            fov_deg: 75.0,
            invert_y: false,
            difficulty: Difficulty::Normal,
            fullscreen: false,
        }
    }
}

/// Limita um float à faixa; NaN/infinito vira o padrão do campo (valor
/// quebrado no arquivo nunca envenena o jogo).
fn clamp_field(value: f32, padrao: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        padrao
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match fold_ascii(value.trim()).as_str() {
        "true" | "1" | "sim" | "yes" | "on" | "ligado" | "ligada" => Some(true),
        "false" | "0" | "nao" | "no" | "off" | "desligado" | "desligada" => Some(false),
        _ => None,
    }
}

impl Settings {
    /// Devolve uma cópia com todos os campos dentro da faixa válida
    /// (raio 2..=10, volumes 0..=1, sensibilidade 0.2..=3.0, FOV
    /// 60..=110; NaN/infinito vira o padrão do campo).
    pub fn clamped(self) -> Self {
        let padrao = Settings::default();
        Self {
            preset: self.preset,
            radius: self.radius.clamp(2, 10),
            master_volume: clamp_field(self.master_volume, padrao.master_volume, 0.0, 1.0),
            muted: self.muted,
            music_enabled: self.music_enabled,
            music_volume: clamp_field(self.music_volume, padrao.music_volume, 0.0, 1.0),
            sensitivity: clamp_field(self.sensitivity, padrao.sensitivity, 0.2, 3.0),
            fov_deg: clamp_field(self.fov_deg, padrao.fov_deg, 60.0, 110.0),
            invert_y: self.invert_y,
            difficulty: self.difficulty,
            fullscreen: self.fullscreen,
        }
    }

    /// Alterna a tela cheia (tecla F11) e devolve o estado novo.
    /// Quem chama aplica na janela e salva (`apply_settings`).
    pub fn toggle_fullscreen(&mut self) -> bool {
        self.fullscreen = !self.fullscreen;
        self.fullscreen
    }

    /// Texto `chave=valor` para gravar em arquivo (uma chave por linha).
    pub fn to_text(&self) -> String {
        let s = self.clamped();
        format!(
            "# Configuracoes do jogo voxel do David\n\
             preset={}\nradius={}\nmaster_volume={:.3}\nmuted={}\n\
             music_enabled={}\nmusic_volume={:.3}\nsensitivity={:.3}\n\
             fov_deg={:.1}\ninvert_y={}\ndifficulty={}\nfullscreen={}\n",
            s.preset.name().to_ascii_lowercase(),
            s.radius,
            s.master_volume,
            s.muted,
            s.music_enabled,
            s.music_volume,
            s.sensitivity,
            s.fov_deg,
            s.invert_y,
            s.difficulty.config_name(),
            s.fullscreen,
        )
    }

    /// Lê do texto `chave=valor` tolerando lixo: linha sem `=`, chave
    /// desconhecida e valor inválido são ignorados (fica o padrão),
    /// valor fora da faixa é limitado no fim. Aceita alguns apelidos em
    /// pt-BR (`raio`, `mudo`, `dificuldade`...) além das chaves oficiais.
    pub fn from_text(text: &str) -> Self {
        let mut s = Settings::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = fold_ascii(key.trim());
            let value = value.trim();
            match key.as_str() {
                "preset" | "graficos" => {
                    if let Some(preset) = GraphicsPreset::from_name(value) {
                        s.preset = preset;
                    }
                }
                "radius" | "raio" => {
                    if let Ok(v) = value.parse::<i32>() {
                        s.radius = v;
                    } else if let Ok(v) = value.parse::<f32>() {
                        if v.is_finite() {
                            s.radius = v.round() as i32;
                        }
                    }
                }
                "master_volume" | "volume" => {
                    if let Ok(v) = value.parse() {
                        s.master_volume = v;
                    }
                }
                "muted" | "mudo" => {
                    if let Some(v) = parse_bool(value) {
                        s.muted = v;
                    }
                }
                "music_enabled" | "music" | "musica" => {
                    if let Some(v) = parse_bool(value) {
                        s.music_enabled = v;
                    }
                }
                "music_volume" | "volume_musica" => {
                    if let Ok(v) = value.parse() {
                        s.music_volume = v;
                    }
                }
                "sensitivity" | "sensibilidade" => {
                    if let Ok(v) = value.parse() {
                        s.sensitivity = v;
                    }
                }
                "fov_deg" | "fov" | "campo_de_visao" => {
                    if let Ok(v) = value.parse() {
                        s.fov_deg = v;
                    }
                }
                "invert_y" | "inverter_y" => {
                    if let Some(v) = parse_bool(value) {
                        s.invert_y = v;
                    }
                }
                "difficulty" | "dificuldade" => {
                    if let Some(v) = Difficulty::from_name(value) {
                        s.difficulty = v;
                    }
                }
                "fullscreen" | "tela_cheia" => {
                    if let Some(v) = parse_bool(value) {
                        s.fullscreen = v;
                    }
                }
                _ => {}
            }
        }
        s.clamped()
    }

    /// Carrega do arquivo; arquivo ausente/ilegível vira o padrão.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map(|text| Self::from_text(&text))
            .unwrap_or_default()
    }

    /// Grava no arquivo (cria a pasta pai se precisar). Falhar ao salvar
    /// configuração nunca derruba o jogo, igual ao `audio.cfg`.
    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let _ = std::fs::write(path, self.to_text());
    }

    /// Configuração de áudio equivalente (volume dos efeitos fica 1.0:
    /// a tela de configurações não mexe nele).
    pub fn audio_config(&self) -> AudioConfig {
        let s = self.clamped();
        AudioConfig {
            master_volume: s.master_volume,
            muted: s.muted,
            sfx_volume: 1.0,
            music_enabled: s.music_enabled,
            music_volume: s.music_volume,
        }
    }

    /// Absorve uma configuração de áudio (ex.: a que o motor já tinha do
    /// `audio.cfg`) sem tocar nos outros campos.
    pub fn apply_audio(&mut self, config: AudioConfig) {
        self.master_volume = config.master_volume;
        self.muted = config.muted;
        self.music_enabled = config.music_enabled;
        self.music_volume = config.music_volume;
        *self = self.clamped();
    }

    /// Texto do valor atual de um item da tela de configurações
    /// (maiúsculas acentuadas; ponto decimal nos números).
    pub fn value_text(&self, id: SettingId) -> String {
        let s = self.clamped();
        match id {
            SettingId::Preset => s.preset.name().to_string(),
            SettingId::Radius => format!("{}", s.radius),
            SettingId::Volume => format!("{:.0}%", s.master_volume * 100.0),
            SettingId::Muted => if s.muted { "SIM" } else { "NÃO" }.to_string(),
            SettingId::Music => {
                if s.music_enabled { "LIGADA" } else { "DESLIGADA" }.to_string()
            }
            SettingId::MusicVolume => format!("{:.0}%", s.music_volume * 100.0),
            SettingId::Sensitivity => format!("{:.1}X", s.sensitivity),
            SettingId::Fov => format!("{:.0}", s.fov_deg),
            SettingId::InvertY => if s.invert_y { "SIM" } else { "NÃO" }.to_string(),
            SettingId::Difficulty => s.difficulty.name().to_string(),
            SettingId::Fullscreen => {
                if s.fullscreen { "SIM" } else { "NÃO" }.to_string()
            }
        }
    }

    /// Ajusta um item um passo para a esquerda (`dir < 0`) ou direita
    /// (`dir > 0`); `dir == 0` não faz nada. Preset e dificuldade
    /// ciclam, booleanos alternam, números andam um passo e param na
    /// borda da faixa. Trocar o preset também recoloca o raio no valor
    /// do preset novo.
    pub fn adjust(&mut self, id: SettingId, dir: i32) {
        let dir = dir.signum();
        if dir == 0 {
            return;
        }
        *self = self.clamped();
        // Passo de 0.1 arredondado à casa decimal: sem deriva de float
        // (0.8 -> 0.9 -> 1.0 exatos o bastante para exibir e gravar).
        fn step_tenth(value: f32, dir: i32) -> f32 {
            ((value * 10.0).round() + dir as f32) / 10.0
        }
        match id {
            SettingId::Preset => {
                self.preset = if dir > 0 {
                    self.preset.next()
                } else {
                    self.preset.prev()
                };
                self.radius = self.preset.settings().radius;
            }
            SettingId::Radius => self.radius += dir,
            SettingId::Volume => self.master_volume = step_tenth(self.master_volume, dir),
            SettingId::Muted => self.muted = !self.muted,
            SettingId::Music => self.music_enabled = !self.music_enabled,
            SettingId::MusicVolume => {
                self.music_volume = step_tenth(self.music_volume, dir)
            }
            SettingId::Sensitivity => {
                self.sensitivity = step_tenth(self.sensitivity, dir)
            }
            SettingId::Fov => self.fov_deg += 5.0 * dir as f32,
            SettingId::InvertY => self.invert_y = !self.invert_y,
            SettingId::Difficulty => {
                self.difficulty = if dir > 0 {
                    self.difficulty.next()
                } else {
                    self.difficulty.prev()
                };
            }
            SettingId::Fullscreen => self.fullscreen = !self.fullscreen,
        }
        *self = self.clamped();
    }
}

/// Um item da tela de configurações, na ordem em que aparece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingId {
    Preset,
    Radius,
    Volume,
    Muted,
    Music,
    MusicVolume,
    Sensitivity,
    Fov,
    InvertY,
    Difficulty,
    Fullscreen,
}

impl SettingId {
    /// Todos os itens, na ordem da tela (11 linhas).
    pub const ALL: [SettingId; 11] = [
        SettingId::Preset,
        SettingId::Radius,
        SettingId::Volume,
        SettingId::Muted,
        SettingId::Music,
        SettingId::MusicVolume,
        SettingId::Sensitivity,
        SettingId::Fov,
        SettingId::InvertY,
        SettingId::Difficulty,
        SettingId::Fullscreen,
    ];

    /// Rótulo da linha (pt-BR, maiúsculas acentuadas).
    pub fn label(self) -> &'static str {
        match self {
            SettingId::Preset => "GRÁFICOS",
            SettingId::Radius => "RAIO DE VISÃO",
            SettingId::Volume => "VOLUME",
            SettingId::Muted => "MUDO",
            SettingId::Music => "MÚSICA",
            SettingId::MusicVolume => "VOLUME DA MÚSICA",
            SettingId::Sensitivity => "SENSIBILIDADE",
            SettingId::Fov => "CAMPO DE VISÃO",
            SettingId::InvertY => "INVERTER Y",
            SettingId::Difficulty => "DIFICULDADE",
            SettingId::Fullscreen => "TELA CHEIA",
        }
    }
}

// ---------------------------------------------------------------------
// Mundos salvos (pastas com mundo.dvxl + meta.cfg)
// ---------------------------------------------------------------------

/// Nome do arquivo de save dentro da pasta de cada mundo.
pub const WORLD_SAVE_FILE: &str = "mundo.dvxl";
/// Nome do arquivo de metadados (nome/seed/modo) de cada mundo.
pub const WORLD_META_FILE: &str = "meta.cfg";
/// Pasta (slug) que recebe o save antigo solto na migração.
pub const LEGACY_WORLD_SLUG: &str = "mundo-antigo";

/// Um mundo salvo encontrado na pasta de mundos.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldEntry {
    /// Nome de exibição (do `meta.cfg`, ou o slug se não houver meta).
    pub name: String,
    /// Nome da pasta (seguro para o sistema de arquivos).
    pub slug: String,
    /// Pasta do mundo (`base/slug`).
    pub dir: PathBuf,
    /// Caminho do save (`dir/mundo.dvxl`), exista ou não ainda.
    pub save_path: PathBuf,
    pub seed: Option<u64>,
    pub mode: Option<String>,
    /// Tamanho do save em bytes (0 se o save ainda não existe).
    pub size_bytes: u64,
    /// Última modificação (save, ou meta se não houver save), em
    /// segundos desde a época Unix. `None` se não deu para ler.
    pub modified_unix: Option<u64>,
}

impl WorldEntry {
    /// Data da última modificação, `DD/MM/AAAA` (ou `--/--/----`).
    pub fn date_text(&self) -> String {
        match self.modified_unix {
            Some(unix) => format_unix_date(unix),
            None => "--/--/----".to_string(),
        }
    }

    /// Tamanho do save legível (`0 B`, `12 KB`, `1.5 MB`).
    pub fn size_text(&self) -> String {
        format_size(self.size_bytes)
    }
}

/// Dobra um caractere acentuado comum para a letra ASCII base
/// (minúscula); `None` se não for um deles.
fn fold_char(ch: char) -> Option<char> {
    Some(match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        _ => return None,
    })
}

/// Minúsculas ASCII com acentos comuns dobrados (para comparar chaves
/// de configuração e nomes de dificuldade sem depender de caixa/acento).
fn fold_ascii(text: &str) -> String {
    text.chars()
        .map(|ch| fold_char(ch).unwrap_or_else(|| ch.to_ascii_lowercase()))
        .collect()
}

/// Nome reservado do Windows (não pode ser nome de pasta lá).
fn is_windows_reserved(slug: &str) -> bool {
    matches!(slug, "con" | "prn" | "aux" | "nul")
        || (slug.len() == 4
            && (slug.starts_with("com") || slug.starts_with("lpt"))
            && matches!(slug.as_bytes()[3], b'1'..=b'9'))
}

/// Transforma o nome que o jogador digitou num slug seguro de pasta
/// (inclusive no Windows): minúsculas ASCII com acentos dobrados,
/// qualquer outro caractere vira `-`, hífens colapsam e são aparados
/// das pontas, no máximo 40 caracteres. Vazio vira `"mundo"` e nome
/// reservado do Windows (`con`, `com1`...) ganha o sufixo `-mundo`.
/// Travessia de caminho (`../..`) não sobrevive: vira só hífens.
pub fn sanitize_world_name(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars() {
        let folded = fold_char(ch).or_else(|| {
            if ch.is_ascii_alphanumeric() {
                Some(ch.to_ascii_lowercase())
            } else {
                None
            }
        });
        match folded {
            Some(c) => slug.push(c),
            None => {
                if !slug.is_empty() && !slug.ends_with('-') {
                    slug.push('-');
                }
            }
        }
    }
    let mut slug = slug.trim_matches('-').to_string();
    if slug.chars().count() > 40 {
        slug = slug.chars().take(40).collect();
        slug = slug.trim_end_matches('-').to_string();
    }
    if slug.is_empty() {
        return "mundo".to_string();
    }
    if is_windows_reserved(&slug) {
        slug.push_str("-mundo");
    }
    slug
}

/// Interpreta a seed digitada na criação do mundo:
///
/// - vazia (ou só espaços) → `entropy` (a casca passa algo do relógio);
/// - número inteiro (aceita sinal, ex.: `-42`) → o valor como `u64`;
/// - qualquer outro texto → hash determinístico do texto aparado:
///   FNV-1a de 64 bits sobre os bytes UTF-8, com um finalizador
///   splitmix64 para espalhar os bits. Mesmo texto, mesma seed, sempre.
pub fn parse_seed(text: &str, entropy: u64) -> u64 {
    let text = text.trim();
    if text.is_empty() {
        return entropy;
    }
    if let Ok(v) = text.parse::<u64>() {
        return v;
    }
    if let Ok(v) = text.parse::<i64>() {
        return v as u64;
    }
    // FNV-1a 64 + finalizador splitmix64 (documentado acima).
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut z = hash.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Tamanho legível com ponto decimal (fonte bitmap): `0 B`, `12 KB`,
/// `1.5 MB`. Uma casa decimal abaixo de 10, inteiro acima disso.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value < 10.0 {
        let text = format!("{value:.1}");
        let text = text.strip_suffix(".0").unwrap_or(&text);
        format!("{text} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

/// Data `DD/MM/AAAA` (UTC) de um instante Unix, por algoritmo civil
/// puro (sem dependência de calendário). `0` é tratado como "sem data"
/// e devolve `--/--/----`, porque na prática ele só aparece quando a
/// data do arquivo não pôde ser lida.
pub fn format_unix_date(unix: u64) -> String {
    if unix == 0 {
        return "--/--/----".to_string();
    }
    // Algoritmo civil de Howard Hinnant: dias desde 1970-01-01 ->
    // (ano, mês, dia), só com aritmética inteira.
    let days = (unix / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // dia da era: 0..=146096
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // 0..=399
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // 0..=365
    let mp = (5 * doy + 2) / 153; // mês deslocado: 0..=11 (março=0)
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{d:02}/{m:02}/{y:04}")
}

/// Metadados lidos do `meta.cfg` (tudo opcional, lixo tolerado).
#[derive(Default)]
struct WorldMeta {
    name: Option<String>,
    seed: Option<u64>,
    mode: Option<String>,
}

fn read_world_meta(dir: &Path) -> WorldMeta {
    let mut meta = WorldMeta::default();
    let Ok(text) = std::fs::read_to_string(dir.join(WORLD_META_FILE)) else {
        return meta;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            // Nome pode conter '=': split_once já preserva o resto.
            "name" if !value.is_empty() => meta.name = Some(value.to_string()),
            "seed" => {
                meta.seed = value
                    .parse::<u64>()
                    .ok()
                    .or_else(|| value.parse::<i64>().ok().map(|v| v as u64));
            }
            "mode" if !value.is_empty() => meta.mode = Some(value.to_string()),
            _ => {}
        }
    }
    meta
}

/// Nome/modo sem quebra de linha, para caber numa linha do `meta.cfg`.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|ch| if ch == '\n' || ch == '\r' { ' ' } else { ch })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Grava o `meta.cfg` do mundo a partir da entrada (nome/seed/modo).
/// Cria a pasta do mundo se ela ainda não existir.
pub fn write_world_meta(entry: &WorldEntry) -> std::io::Result<()> {
    std::fs::create_dir_all(&entry.dir)?;
    let text = format!(
        "# Mundo do jogo voxel do David\nname={}\nseed={}\nmode={}\n",
        one_line(&entry.name),
        entry.seed.map(|s| s.to_string()).unwrap_or_default(),
        entry.mode.as_deref().map(one_line).unwrap_or_default(),
    );
    std::fs::write(entry.dir.join(WORLD_META_FILE), text)
}

fn modified_unix(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// Monta a entrada de uma pasta de mundo já existente no disco.
fn entry_from_dir(dir: PathBuf, slug: String) -> WorldEntry {
    let save_path = dir.join(WORLD_SAVE_FILE);
    let meta = read_world_meta(&dir);
    let size_bytes = std::fs::metadata(&save_path).map(|m| m.len()).unwrap_or(0);
    let modified = modified_unix(&save_path)
        .or_else(|| modified_unix(&dir.join(WORLD_META_FILE)));
    WorldEntry {
        name: meta.name.unwrap_or_else(|| slug.clone()),
        slug,
        dir,
        save_path,
        seed: meta.seed,
        mode: meta.mode,
        size_bytes,
        modified_unix: modified,
    }
}

/// Lista os mundos salvos: subpastas de `base` que tenham `mundo.dvxl`
/// ou `meta.cfg`. Ordena por modificação mais recente primeiro (sem
/// data vai para o fim), desempate pelo nome. Pasta base inexistente
/// (ou qualquer erro de leitura) devolve lista vazia — nunca panic.
pub fn list_worlds(base: &Path) -> Vec<WorldEntry> {
    let mut worlds = Vec::new();
    let Ok(entries) = std::fs::read_dir(base) else {
        return worlds;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        if !dir.join(WORLD_SAVE_FILE).is_file() && !dir.join(WORLD_META_FILE).is_file() {
            continue;
        }
        let slug = entry.file_name().to_string_lossy().into_owned();
        worlds.push(entry_from_dir(dir, slug));
    }
    worlds.sort_by(|a, b| {
        b.modified_unix
            .cmp(&a.modified_unix)
            .then_with(|| fold_ascii(&a.name).cmp(&fold_ascii(&b.name)))
            .then_with(|| a.slug.cmp(&b.slug))
    });
    worlds
}

/// Migra o save antigo solto (`legacy`, ex.: `mundo.dvxl` ao lado do
/// executável) para `base/mundo-antigo/mundo.dvxl`, **copiando** — o
/// original fica onde está. Escreve `meta.cfg` com nome "Mundo antigo"
/// se ainda não houver um. Se o destino já existir, não sobrescreve
/// nada e devolve a entrada já migrada (idempotente). Sem save antigo,
/// devolve `None`.
pub fn ensure_legacy_migrated(
    base: &Path,
    legacy: &Path,
) -> std::io::Result<Option<WorldEntry>> {
    if !legacy.is_file() {
        return Ok(None);
    }
    let dir = base.join(LEGACY_WORLD_SLUG);
    let dest = dir.join(WORLD_SAVE_FILE);
    if dest.is_file() {
        // Já migrado antes: não toca em nada, só devolve a entrada.
        return Ok(Some(entry_from_dir(dir, LEGACY_WORLD_SLUG.to_string())));
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::copy(legacy, &dest)?;
    if !dir.join(WORLD_META_FILE).is_file() {
        let entry = WorldEntry {
            name: "Mundo antigo".to_string(),
            slug: LEGACY_WORLD_SLUG.to_string(),
            dir: dir.clone(),
            save_path: dest,
            seed: None,
            mode: None,
            size_bytes: 0,
            modified_unix: None,
        };
        write_world_meta(&entry)?;
    }
    Ok(Some(entry_from_dir(dir, LEGACY_WORLD_SLUG.to_string())))
}

/// Cria a pasta + `meta.cfg` de um mundo novo, com slug único (sufixo
/// `-2`, `-3`... se já existir pasta com o mesmo slug). **Não** cria o
/// save: quem salva é a casca ao entrar no mundo. Nome vazio vira
/// "Mundo novo".
pub fn create_world_entry(
    base: &Path,
    name: &str,
    seed: u64,
    mode: &str,
) -> std::io::Result<WorldEntry> {
    let name = one_line(name);
    let name = if name.is_empty() {
        "Mundo novo".to_string()
    } else {
        name
    };
    let mode = one_line(mode);
    let mode = if mode.is_empty() { None } else { Some(mode) };
    std::fs::create_dir_all(base)?;

    let base_slug = sanitize_world_name(&name);
    let mut attempt = 1usize;
    loop {
        let slug = if attempt == 1 {
            base_slug.clone()
        } else {
            // O sufixo cabe nos 40 caracteres: apara a base para o slug
            // continuar igual ao próprio sanitize (delete_world exige).
            let suffix = format!("-{attempt}");
            let keep = 40usize.saturating_sub(suffix.len());
            let trimmed: String = base_slug.chars().take(keep).collect();
            format!("{}{suffix}", trimmed.trim_end_matches('-'))
        };
        let dir = base.join(&slug);
        match std::fs::create_dir(&dir) {
            Ok(()) => {
                let entry = WorldEntry {
                    name,
                    slug,
                    save_path: dir.join(WORLD_SAVE_FILE),
                    dir,
                    seed: Some(seed),
                    mode,
                    size_bytes: 0,
                    modified_unix: None,
                };
                if let Err(err) = write_world_meta(&entry) {
                    // Não deixa pasta pela metade para trás.
                    let _ = std::fs::remove_dir_all(&entry.dir);
                    return Err(err);
                }
                return Ok(entry_from_dir(entry.dir.clone(), entry.slug.clone()));
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                attempt += 1;
            }
            Err(err) => return Err(err),
        }
    }
}

/// Apaga um mundo pelo slug. Só apaga se o slug for exatamente o seu
/// próprio sanitize (sem barra, sem `..`, sem maiúscula) e a pasta
/// estiver dentro de `base`. Devolve `false` se recusou ou se o mundo
/// não existia; link simbólico é removido como link, sem seguir para
/// fora da pasta de mundos.
pub fn delete_world(base: &Path, slug: &str) -> std::io::Result<bool> {
    if slug.is_empty() || sanitize_world_name(slug) != slug {
        return Ok(false);
    }
    let dir = base.join(slug);
    let Ok(meta) = std::fs::symlink_metadata(&dir) else {
        return Ok(false);
    };
    if meta.file_type().is_symlink() {
        std::fs::remove_file(&dir)?;
        return Ok(true);
    }
    if !meta.is_dir() {
        // Arquivo solto com esse nome não é um mundo: não apaga.
        return Ok(false);
    }
    std::fs::remove_dir_all(&dir)?;
    Ok(true)
}

// ---------------------------------------------------------------------
// Menus: retângulos, botões, navegação e layouts (geometria pura)
// ---------------------------------------------------------------------

/// Retângulo em NDC (-1..1, y para cima): `x0/y0` canto inferior
/// esquerdo, `x1/y1` canto superior direito.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl MenuRect {
    pub fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    /// O ponto (ex.: mouse em NDC) está dentro do retângulo?
    pub fn contains(&self, point: (f32, f32)) -> bool {
        point.0 >= self.x0 && point.0 <= self.x1 && point.1 >= self.y0 && point.1 <= self.y1
    }

    pub fn center(&self) -> (f32, f32) {
        ((self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0)
    }

    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }
}

/// Ação de um botão de menu. A casca decide o que cada uma faz; aqui é
/// só a identidade do botão no layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonId {
    Play,
    NewWorld,
    Settings,
    Quit,
    Back,
    OpenWorld,
    DeleteWorld,
    ConfirmDelete,
    CancelDelete,
    CreateWorld,
    Continue,
    SaveAndTitle,
    Respawn,
    /// Voltar à tela inicial (para a casca montar botões próprios).
    Title,
    /// Alternar o modo na tela de criar mundo (campo desenhado pela
    /// casca sobre o terceiro retângulo de `create_field_rects`).
    ModeToggle,
    /// Baixar e instalar a atualização disponível (tela inicial).
    Update,
}

/// Um botão pronto para desenhar e testar clique (`rect.contains`).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuButton {
    pub id: ButtonId,
    pub label: String,
    pub rect: MenuRect,
    pub enabled: bool,
}

/// Navegação por teclado numa lista de itens (botões, mundos, linhas
/// de configuração): seleção cíclica, sem sair da faixa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuNav {
    pub selected: usize,
    pub count: usize,
}

impl MenuNav {
    pub fn new(count: usize) -> Self {
        Self { selected: 0, count }
    }

    /// Move a seleção `dir` passos, dando a volta nas pontas.
    /// Lista vazia: não faz nada.
    pub fn move_by(&mut self, dir: i32) {
        if self.count == 0 {
            self.selected = 0;
            return;
        }
        let count = self.count as i64;
        self.selected = (self.selected as i64 + dir as i64).rem_euclid(count) as usize;
    }

    /// Traz a seleção de volta para dentro da lista (ex.: depois de
    /// apagar um mundo, a lista encolheu).
    pub fn clamp(&mut self) {
        if self.count == 0 {
            self.selected = 0;
        } else if self.selected >= self.count {
            self.selected = self.count - 1;
        }
    }
}

/// Aspect válido para layout: NaN/infinito/zero viram 16:9, extremos
/// são limitados para o menu nunca sair da tela.
fn sane_aspect(aspect: f32) -> f32 {
    if aspect.is_finite() && aspect > 0.0 {
        aspect.clamp(0.3, 4.0)
    } else {
        16.0 / 9.0
    }
}

const BUTTON_HEIGHT: f32 = 0.11;
const BUTTON_GAP: f32 = 0.035;

/// Largura padrão do botão: ~1.02/aspect (mesma largura em pixels em
/// qualquer janela), limitada para caber na tela. Larga o bastante
/// para "CONFIGURAÇÕES" sem encolher a fonte até sumir.
fn button_width(aspect: f32) -> f32 {
    (1.02 / aspect).clamp(0.36, 1.84)
}

/// Botões empilhados e centrados, o primeiro com o topo em `top_y`.
fn vertical_buttons(
    aspect: f32,
    top_y: f32,
    specs: &[(ButtonId, &str, bool)],
) -> Vec<MenuButton> {
    let aspect = sane_aspect(aspect);
    vertical_buttons_sized(
        aspect,
        top_y,
        button_width(aspect),
        BUTTON_HEIGHT,
        BUTTON_GAP,
        specs,
    )
}

/// Igual a `vertical_buttons`, com largura/altura/espaço próprios
/// (a tela inicial usa botões maiores que as telas internas).
fn vertical_buttons_sized(
    aspect: f32,
    top_y: f32,
    width: f32,
    height: f32,
    gap: f32,
    specs: &[(ButtonId, &str, bool)],
) -> Vec<MenuButton> {
    let _ = sane_aspect(aspect);
    specs
        .iter()
        .enumerate()
        .map(|(i, (id, label, enabled))| {
            let y1 = top_y - i as f32 * (height + gap);
            MenuButton {
                id: *id,
                label: label.to_string(),
                rect: MenuRect::new(-width / 2.0, y1 - height, width / 2.0, y1),
                enabled: *enabled,
            }
        })
        .collect()
}

/// Botões empilhados centrados um pouco abaixo do meio (espaço para o
/// título em cima): pausa, morte, confirmação, erro.
fn centered_buttons(aspect: f32, specs: &[(ButtonId, &str, bool)]) -> Vec<MenuButton> {
    let n = specs.len() as f32;
    let total = n * BUTTON_HEIGHT + (n - 1.0).max(0.0) * BUTTON_GAP;
    vertical_buttons(aspect, total / 2.0 - 0.10, specs)
}

/// Botões da tela inicial: mais largos e altos que os das telas
/// internas (presença de menu principal), com a mesma largura em
/// pixels em qualquer janela. Jogar só habilita se houver mundo salvo.
/// O desenho (`build_title_screen`) usa exatamente estes retângulos,
/// então clique e visual sempre batem.
pub fn title_buttons(aspect: f32, has_worlds: bool) -> Vec<MenuButton> {
    title_buttons_with_update(aspect, has_worlds, None)
}

/// Tela inicial com o botão do atualizador quando há versão nova
/// (ou download em andamento): `(rótulo, habilitado)`.
pub fn title_buttons_with_update(
    aspect: f32,
    has_worlds: bool,
    update: Option<(&str, bool)>,
) -> Vec<MenuButton> {
    let aspect = sane_aspect(aspect);
    let width = (1.28 / aspect).clamp(0.42, 1.84);
    // ATUALIZAR no TOPO da pilha, em destaque: embaixo de SAIR ele
    // nascia ~2,5 s depois da abertura, coberto pela pílula de dica,
    // e o David não viu botão nenhum (2026-12-12).
    let mut specs: Vec<(ButtonId, &str, bool)> = Vec::new();
    if let Some((label, enabled)) = update {
        specs.push((ButtonId::Update, label, enabled));
    }
    specs.extend([
        (ButtonId::Play, "JOGAR", has_worlds),
        (ButtonId::NewWorld, "NOVO MUNDO", true),
        (ButtonId::Settings, "CONFIGURAÇÕES", true),
        (ButtonId::Quit, "SAIR", true),
    ]);
    vertical_buttons_sized(aspect, 0.175, width, 0.125, 0.042, &specs)
}

/// Botões do menu de pausa (Esc dentro do mundo).
pub fn pause_buttons(aspect: f32) -> Vec<MenuButton> {
    centered_buttons(
        aspect,
        &[
            (ButtonId::Continue, "CONTINUAR", true),
            (ButtonId::Settings, "CONFIGURAÇÕES", true),
            (ButtonId::SaveAndTitle, "SALVAR E SAIR", true),
        ],
    )
}

/// Botões da tela de morte.
pub fn death_buttons(aspect: f32) -> Vec<MenuButton> {
    centered_buttons(
        aspect,
        &[
            (ButtonId::Respawn, "RENASCER", true),
            (ButtonId::SaveAndTitle, "SALVAR E SAIR", true),
        ],
    )
}

/// Quantas linhas de mundo a lista mostra de uma vez.
pub const WORLD_ROWS_VISIBLE: usize = 6;

/// Linhas da lista de mundos (6 visíveis, a casca rola a lista).
pub fn world_row_rects(aspect: f32) -> Vec<MenuRect> {
    let aspect = sane_aspect(aspect);
    let width = (1.62 / aspect).clamp(0.66, 1.84);
    let (row_h, gap, top_y) = (0.135, 0.020, 0.56);
    (0..WORLD_ROWS_VISIBLE)
        .map(|i| {
            let y1 = top_y - i as f32 * (row_h + gap);
            MenuRect::new(-width / 2.0, y1 - row_h, width / 2.0, y1)
        })
        .collect()
}

/// Botões da tela de mundos, numa fileira embaixo da lista.
/// Apagar só habilita com um mundo selecionado.
pub fn worlds_buttons(aspect: f32, has_selection: bool) -> Vec<MenuButton> {
    let aspect = sane_aspect(aspect);
    let specs = [
        (ButtonId::OpenWorld, "ABRIR", true),
        (ButtonId::NewWorld, "NOVO MUNDO", true),
        (ButtonId::DeleteWorld, "APAGAR", has_selection),
        (ButtonId::Back, "VOLTAR", true),
    ];
    let gap = (0.03 / aspect).clamp(0.01, 0.04);
    let width = (0.42 / aspect).min((1.84 - 3.0 * gap) / 4.0).max(0.10);
    let total = 4.0 * width + 3.0 * gap;
    let (y0, y1) = (-0.855, -0.745);
    specs
        .iter()
        .enumerate()
        .map(|(i, (id, label, enabled))| {
            let x0 = -total / 2.0 + i as f32 * (width + gap);
            MenuButton {
                id: *id,
                label: label.to_string(),
                rect: MenuRect::new(x0, y0, x0 + width, y1),
                enabled: *enabled,
            }
        })
        .collect()
}

/// Campos da tela de criar mundo: [nome, seed, modo], de cima para
/// baixo. A casca desenha rótulo/valor (e o botão de modo,
/// `ButtonId::ModeToggle`) sobre estes retângulos.
pub fn create_field_rects(aspect: f32) -> [MenuRect; 3] {
    let aspect = sane_aspect(aspect);
    let width = (1.30 / aspect).clamp(0.54, 1.82);
    let (field_h, gap, top_y) = (0.13, 0.08, 0.44);
    let mut rects = [MenuRect::new(0.0, 0.0, 0.0, 0.0); 3];
    for (i, rect) in rects.iter_mut().enumerate() {
        let y1 = top_y - i as f32 * (field_h + gap);
        *rect = MenuRect::new(-width / 2.0, y1 - field_h, width / 2.0, y1);
    }
    rects
}

/// Botões da tela de criar mundo (os campos vão em `create_field_rects`).
pub fn create_buttons(aspect: f32) -> Vec<MenuButton> {
    vertical_buttons(
        aspect,
        -0.20,
        &[
            (ButtonId::CreateWorld, "CRIAR MUNDO", true),
            (ButtonId::Back, "VOLTAR", true),
        ],
    )
}

/// Linhas da tela de configurações (11, uma por `SettingId::ALL`).
pub fn settings_row_rects(aspect: f32) -> Vec<MenuRect> {
    let aspect = sane_aspect(aspect);
    // Larga de verdade: rótulo à esquerda e valor à direita cabem na
    // mesma linha sem se encostarem (ver `settings_row_text_px`).
    let width = (1.62 / aspect).clamp(0.66, 1.84);
    let (row_h, gap, top_y) = (0.092, 0.012, 0.58);
    (0..SettingId::ALL.len())
        .map(|i| {
            let y1 = top_y - i as f32 * (row_h + gap);
            MenuRect::new(-width / 2.0, y1 - row_h, width / 2.0, y1)
        })
        .collect()
}

/// Botões da tela de configurações (só Voltar; as linhas são os itens).
/// Topo em -0.60: abaixo da 11ª linha (que termina em -0.552) com
/// respiro, ainda dentro do painel (fundo em -0.88).
pub fn settings_buttons(aspect: f32) -> Vec<MenuButton> {
    vertical_buttons(aspect, -0.60, &[(ButtonId::Back, "VOLTAR", true)])
}

/// Botões da confirmação de apagar mundo.
pub fn confirm_delete_buttons(aspect: f32) -> Vec<MenuButton> {
    centered_buttons(
        aspect,
        &[
            (ButtonId::ConfirmDelete, "CONFIRMAR APAGAR", true),
            (ButtonId::CancelDelete, "CANCELAR", true),
        ],
    )
}

/// Botões da tela de erro (só Voltar).
pub fn error_buttons(aspect: f32) -> Vec<MenuButton> {
    centered_buttons(aspect, &[(ButtonId::Back, "VOLTAR", true)])
}

// ---------------------------------------------------------------------
// Geometria das telas (fundo + painel + título + botões)
// ---------------------------------------------------------------------

// Paleta própria: azul-noite profundo, verde vivo e dourado.
const COLOR_TEXT: [f32; 4] = [0.97, 0.96, 0.90, 1.0];
const COLOR_GOLD: [f32; 4] = [1.0, 0.78, 0.25, 1.0];
const COLOR_GREEN: [f32; 4] = [0.24, 0.72, 0.32, 1.0];
const COLOR_CYAN: [f32; 4] = [0.55, 0.85, 0.95, 0.95];

fn rect_verts(verts: &mut Vec<HudVertex>, rect: MenuRect, color: [f32; 4]) {
    push_rect(verts, rect.x0, rect.y0, rect.x1, rect.y1, color);
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp_color(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

/// Fundo das telas de menu: **vinheta translúcida** sobre o panorama
/// do mundo que o jogo renderiza atrás (nunca um fundo opaco cobrindo
/// o mundo). Escurece mais no topo (legibilidade da logo), embaixo
/// (rodapé) e nas laterais; o centro respira e o panorama aparece.
/// Funciona sobre mundo claro (dia) e escuro (noite): é sempre um
/// véu azul-noite, só muda o quanto do fundo vaza.
fn push_background(verts: &mut Vec<HudVertex>, _aspect: f32) {
    // Gradiente vertical em faixas finas (sem degrau visível).
    const STRIPS: usize = 96;
    for i in 0..STRIPS {
        let y0 = -1.0 + 2.0 * i as f32 / STRIPS as f32;
        let y1 = -1.0 + 2.0 * (i + 1) as f32 / STRIPS as f32;
        let yc = (y0 + y1) / 2.0;
        let alpha = 0.12
            + 0.32 * smoothstep(0.20, 1.0, yc)
            + 0.36 * smoothstep(0.30, 1.0, -yc);
        // Azul profundo em cima -> verde-azulado escuro embaixo.
        let t = (yc + 1.0) / 2.0;
        let color = lerp_color(
            [0.008, 0.055, 0.060, alpha],
            [0.008, 0.035, 0.095, alpha],
            t,
        );
        push_rect(verts, -1.0, y0, 1.0, y1, color);
    }
    // Vinheta lateral: faixas verticais com alfa crescente até a
    // borda, dos dois lados (os cantos somam os dois véus).
    const SIDE_STRIPS: usize = 36;
    for i in 0..SIDE_STRIPS {
        let t0 = i as f32 / SIDE_STRIPS as f32;
        let t1 = (i + 1) as f32 / SIDE_STRIPS as f32;
        let alpha = 0.26 * smoothstep(0.0, 1.0, (t0 + t1) / 2.0);
        if alpha <= 0.003 {
            continue;
        }
        let color = [0.005, 0.030, 0.060, alpha];
        // Da faixa central (|x| = 0.45) até a borda da tela.
        let x_inner = 0.45 + 0.55 * t0;
        let x_outer = 0.45 + 0.55 * t1;
        push_rect(verts, x_inner, -1.0, x_outer, 1.0, color);
        push_rect(verts, -x_outer, -1.0, -x_inner, 1.0, color);
    }
}

/// Sombra macia atrás de um conjunto de retângulos: camadas
/// concêntricas cada vez maiores e mais transparentes (borrão falso,
/// sem shader). Assenta os botões sobre o panorama sem precisar de
/// um painel opaco em volta deles.
fn push_soft_shadow(verts: &mut Vec<HudVertex>, aspect: f32, bounds: MenuRect) {
    const LAYERS: usize = 9;
    for i in (0..LAYERS).rev() {
        let grow = 0.014 + 0.020 * i as f32;
        let rect = MenuRect::new(
            (bounds.x0 - grow / aspect).max(-1.0),
            (bounds.y0 - grow - 0.012).max(-1.0),
            (bounds.x1 + grow / aspect).min(1.0),
            (bounds.y1 + grow).min(1.0),
        );
        rect_verts(verts, rect, [0.004, 0.016, 0.030, 0.048]);
    }
}

/// Losango (diamante) centrado em `(cx, cy)`, raio vertical `r`.
fn push_diamond(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    cx: f32,
    cy: f32,
    r: f32,
    color: [f32; 4],
) {
    let rx = r / aspect;
    let top = [cx, cy + r];
    let right = [cx + rx, cy];
    let bottom = [cx, cy - r];
    let left = [cx - rx, cy];
    for tri in [[top, right, bottom], [top, bottom, left]] {
        verts.extend(tri.map(|position| HudVertex { position, color }));
    }
}

/// Painel translúcido atrás de um conjunto de retângulos (pausa,
/// morte, confirmação): sombra projetada, moldura escura, fio
/// dourado, corpo azul-noite e fio verde no topo.
fn push_panel(verts: &mut Vec<HudVertex>, aspect: f32, bounds: MenuRect) {
    let pad_x = 0.055 / aspect;
    let pad_y = 0.055;
    let outer = MenuRect::new(
        (bounds.x0 - pad_x).max(-0.99),
        (bounds.y0 - pad_y).max(-0.99),
        (bounds.x1 + pad_x).min(0.99),
        (bounds.y1 + pad_y).min(0.99),
    );
    // Sombra projetada deslocada para baixo.
    rect_verts(
        verts,
        MenuRect::new(
            outer.x0 + 0.010 / aspect,
            outer.y0 - 0.016,
            outer.x1 + 0.010 / aspect,
            outer.y1 - 0.016,
        ),
        [0.0, 0.0, 0.0, 0.40],
    );
    // Moldura: escura por fora, dourada discreta por dentro.
    rect_verts(verts, outer, [0.010, 0.025, 0.040, 0.96]);
    let frame = MenuRect::new(
        outer.x0 + 0.005 / aspect,
        outer.y0 + 0.005,
        outer.x1 - 0.005 / aspect,
        outer.y1 - 0.005,
    );
    rect_verts(verts, frame, [0.62, 0.46, 0.17, 0.90]);
    let inner = MenuRect::new(
        frame.x0 + 0.004 / aspect,
        frame.y0 + 0.004,
        frame.x1 - 0.004 / aspect,
        frame.y1 - 0.004,
    );
    rect_verts(verts, inner, [0.030, 0.060, 0.100, 0.92]);
    // Fio verde no topo do painel (assinatura visual das telas) e
    // brilho fino logo abaixo dele.
    push_rect(
        verts,
        inner.x0,
        inner.y1 - 0.011,
        inner.x1,
        inner.y1,
        [0.24, 0.72, 0.32, 0.90],
    );
    push_rect(
        verts,
        inner.x0,
        inner.y1 - 0.016,
        inner.x1,
        inner.y1 - 0.011,
        [1.0, 1.0, 1.0, 0.10],
    );
}

fn buttons_bounds(buttons: &[MenuButton]) -> Option<MenuRect> {
    let mut bounds: Option<MenuRect> = None;
    for button in buttons {
        bounds = Some(match bounds {
            None => button.rect,
            Some(b) => MenuRect::new(
                b.x0.min(button.rect.x0),
                b.y0.min(button.rect.y0),
                b.x1.max(button.rect.x1),
                b.y1.max(button.rect.y1),
            ),
        });
    }
    bounds
}

/// Texto centrado que encolhe para caber em `max_width` (NDC).
/// A sombra sutil já vem do `push_text`.
fn push_fitted_text(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    text: &str,
    center: (f32, f32),
    max_width: f32,
    px_h_max: f32,
    color: [f32; 4],
) {
    if text.is_empty() || max_width <= 0.0 {
        return;
    }
    let px_h = fit_px_h(text, max_width, px_h_max, aspect);
    if px_h <= 0.0 || !px_h.is_finite() {
        return;
    }
    let top_y = center.1 + text_height(px_h) / 2.0;
    push_text_centered_fitted(verts, text, center.0, top_y, px_h, max_width, aspect, color);
}

/// Texto sem a sombra embutida do `push_text` (que é um deslocamento
/// de um pixel da grade — enorme numa logo). Gera num vetor temporário
/// e descarta os triângulos da sombra (preto translúcido), para quem
/// chama desenhar contorno/extrusão próprios. Se a sombra do HUD mudar
/// um dia, o filtro só deixa de casar e o texto sai com sombra mesmo.
fn push_text_clean(
    verts: &mut Vec<HudVertex>,
    text: &str,
    x: f32,
    top_y: f32,
    px_h: f32,
    aspect: f32,
    color: [f32; 4],
) {
    let mut tmp = Vec::new();
    push_text(&mut tmp, text, x, top_y, px_h, aspect, color);
    for tri in tmp.chunks_exact(3) {
        let c = tri[0].color;
        let is_shadow = c[0] == 0.0 && c[1] == 0.0 && c[2] == 0.0 && c[3] < 0.9;
        if !is_shadow {
            verts.extend_from_slice(tri);
        }
    }
}

/// Texto centrado com contorno escuro forte (títulos de tela e logo):
/// cópias deslocadas em 8 direções por baixo da face.
fn push_outlined_text_centered(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    text: &str,
    center_x: f32,
    top_y: f32,
    px_h: f32,
    color: [f32; 4],
) {
    if text.is_empty() || px_h <= 0.0 || !px_h.is_finite() {
        return;
    }
    let x = center_x - text_width(text, px_h, aspect) / 2.0;
    let d = (px_h * 0.16).clamp(0.0025, 0.009);
    let outline = [0.012, 0.035, 0.055, 1.0];
    for (ox, oy) in [
        (-d / aspect, 0.0),
        (d / aspect, 0.0),
        (0.0, d),
        (0.0, -d),
        (-d / aspect, d),
        (d / aspect, d),
        (-d / aspect, -d),
        (d / aspect, -d),
    ] {
        push_text_clean(verts, text, x + ox, top_y + oy, px_h, aspect, outline);
    }
    push_text_clean(verts, text, x, top_y, px_h, aspect, color);
}

/// Um botão com acabamento de jogo: sombra projetada, contorno escuro,
/// moldura (dourada e grossa no selecionado, clara no hover), corpo em
/// gradiente com bevel (luz no topo/esquerda, sombra embaixo/direita)
/// e losangos dourados ao lado do selecionado. Desabilitado fica
/// apagado e sem brilho. O retângulo clicável é `button.rect`; o
/// desenho só transborda poucos milésimos de NDC na moldura/sombra.
fn push_button(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    button: &MenuButton,
    selected: bool,
    hovered: bool,
) {
    push_button_styled(verts, aspect, button, selected, hovered, true)
}

/// Igual a `push_button`; `diamonds=false` nas fileiras horizontais
/// (mundos), onde os losangos laterais encostariam no vizinho.
fn push_button_styled(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    button: &MenuButton,
    selected: bool,
    hovered: bool,
    diamonds: bool,
) {
    let rect = button.rect;
    let active = button.enabled && (selected || hovered);

    // Sombra projetada.
    rect_verts(
        verts,
        MenuRect::new(
            rect.x0 + 0.006 / aspect,
            rect.y0 - 0.013,
            rect.x1 + 0.006 / aspect,
            rect.y1 - 0.013,
        ),
        [0.0, 0.0, 0.0, if button.enabled { 0.42 } else { 0.28 }],
    );

    // Contorno escuro externo.
    let grow = if selected && button.enabled { 0.009 } else { 0.007 };
    rect_verts(
        verts,
        MenuRect::new(
            rect.x0 - grow / aspect,
            rect.y0 - grow,
            rect.x1 + grow / aspect,
            rect.y1 + grow,
        ),
        [0.012, 0.030, 0.045, 0.97],
    );

    // Moldura colorida por estado.
    let frame_color = if !button.enabled {
        [0.30, 0.33, 0.37, 0.95]
    } else if button.id == ButtonId::Update {
        COLOR_GOLD
    } else if selected {
        COLOR_GOLD
    } else if hovered {
        [0.82, 0.93, 1.0, 1.0]
    } else {
        [0.42, 0.62, 0.73, 0.95]
    };
    let frame_grow = if selected && button.enabled { 0.0055 } else { 0.0038 };
    rect_verts(
        verts,
        MenuRect::new(
            rect.x0 - frame_grow / aspect,
            rect.y0 - frame_grow,
            rect.x1 + frame_grow / aspect,
            rect.y1 + frame_grow,
        ),
        frame_color,
    );

    // Corpo em gradiente vertical (faixas finas).
    let (top, bottom) = if !button.enabled {
        ([0.155, 0.165, 0.185, 0.96], [0.095, 0.105, 0.125, 0.96])
    } else if button.id == ButtonId::Update {
        // Dourado: atualização disponível não é um botão comum.
        ([0.98, 0.76, 0.24, 0.98], [0.70, 0.46, 0.09, 0.98])
    } else if selected {
        ([0.35, 0.82, 0.38, 0.98], [0.14, 0.50, 0.23, 0.98])
    } else if hovered {
        ([0.30, 0.64, 0.80, 0.98], [0.14, 0.40, 0.57, 0.98])
    } else {
        ([0.155, 0.37, 0.50, 0.97], [0.065, 0.195, 0.315, 0.97])
    };
    const BANDS: usize = 6;
    for i in 0..BANDS {
        let t0 = i as f32 / BANDS as f32;
        let t1 = (i + 1) as f32 / BANDS as f32;
        let color = lerp_color(bottom, top, (t0 + t1) / 2.0);
        rect_verts(
            verts,
            MenuRect::new(
                rect.x0,
                rect.y0 + rect.height() * t0,
                rect.x1,
                rect.y0 + rect.height() * t1,
            ),
            color,
        );
    }

    // Bevel: luz no topo e na esquerda, sombra embaixo e na direita.
    let light = if button.enabled { 0.34 } else { 0.10 };
    push_rect(verts, rect.x0, rect.y1 - 0.008, rect.x1, rect.y1, [1.0, 1.0, 1.0, light]);
    push_rect(
        verts,
        rect.x0,
        rect.y0,
        rect.x0 + 0.008 / aspect,
        rect.y1,
        [1.0, 1.0, 1.0, light * 0.55],
    );
    push_rect(verts, rect.x0, rect.y0, rect.x1, rect.y0 + 0.009, [0.0, 0.0, 0.0, 0.38]);
    push_rect(
        verts,
        rect.x1 - 0.008 / aspect,
        rect.y0,
        rect.x1,
        rect.y1,
        [0.0, 0.0, 0.0, 0.26],
    );

    // Losangos marcando o botão selecionado (só onde há respiro
    // lateral: pilhas verticais; fileiras usam outro desenho).
    if diamonds && button.enabled && (selected || hovered) {
        let (_, cy) = rect.center();
        let (outer_r, inner_r, inner_color) = if selected {
            (0.021, 0.015, COLOR_GOLD)
        } else {
            (0.016, 0.010, [0.82, 0.93, 1.0, 1.0])
        };
        for side in [-1.0f32, 1.0] {
            let cx = if side < 0.0 {
                rect.x0 - 0.034 / aspect
            } else {
                rect.x1 + 0.034 / aspect
            };
            push_diamond(verts, aspect, cx, cy, outer_r, [0.012, 0.030, 0.045, 0.95]);
            push_diamond(verts, aspect, cx, cy, inner_r, inner_color);
        }
    }

    let text_color = if !button.enabled {
        [0.66, 0.70, 0.74, 1.0]
    } else if button.id == ButtonId::Update {
        [0.16, 0.10, 0.02, 1.0]
    } else if active {
        [1.0, 0.99, 0.94, 1.0]
    } else {
        COLOR_TEXT
    };
    let center = rect.center();
    // Fonte proporcional à altura do botão (título usa botões maiores).
    let px_max = (rect.height() * 0.145).clamp(0.012, 0.019);
    let px_h = fit_px_h(&button.label, rect.width() * 0.92, px_max, aspect);
    if px_h > 0.0 && px_h.is_finite() {
        push_outlined_text_centered(
            verts,
            aspect,
            &button.label,
            center.0,
            center.1 + text_height(px_h) / 2.0,
            px_h,
            text_color,
        );
    }
}

/// Pilha de botões. Com `panel`, painel translúcido atrás (pausa,
/// morte); sem painel, só sombra macia sobre o panorama (título).
fn push_buttons(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    buttons: &[MenuButton],
    selected: usize,
    hover: Option<usize>,
    panel: bool,
) {
    if let Some(bounds) = buttons_bounds(buttons) {
        if panel {
            push_panel(verts, aspect, bounds);
        } else {
            push_soft_shadow(verts, aspect, bounds);
        }
    }
    for (i, button) in buttons.iter().enumerate() {
        push_button(verts, aspect, button, i == selected, hover == Some(i));
    }
}

// ---------------------------------------------------------------------
// Painel das telas com lista (mundos, criar, configurações)
// ---------------------------------------------------------------------

/// Título da tela de configurações.
pub const SETTINGS_TITLE: &str = "CONFIGURAÇÕES";
/// Linha de ajuda da tela de configurações.
pub const SETTINGS_SUBTITLE: &str = "Setas escolhem - esquerda/direita muda - F11 tela cheia - salva sozinho";

/// Painel largo das telas com lista: mesma largura em pixels em
/// qualquer janela, com margem para o panorama aparecer nas bordas.
/// É este painel que faltava na foto do David: antes ele tinha metade
/// da largura e o título/linhas estouravam por cima uns dos outros.
pub fn menu_panel_rect(aspect: f32) -> MenuRect {
    let aspect = sane_aspect(aspect);
    let width = (1.85 / aspect).clamp(0.78, 1.90);
    MenuRect::new(-width / 2.0, -0.88, width / 2.0, 0.92)
}

/// Caixa do título dentro do painel + `px_h` usado (encolhe para
/// caber na largura do painel, nunca estoura).
pub fn panel_title_box(aspect: f32, title: &str) -> (MenuRect, f32) {
    let aspect = sane_aspect(aspect);
    let panel = menu_panel_rect(aspect);
    let max_width = panel.width() - 0.10 / aspect;
    let px_h = fit_px_h(title, max_width, 0.0245, aspect);
    let top_y = 0.855;
    let x = -text_width(title, px_h, aspect) / 2.0;
    let (x0, y0, x1, y1) = text_rect(title, x, top_y, px_h, aspect);
    (MenuRect::new(x0, y0, x1, y1), px_h)
}

/// Caixa da linha de ajuda, em linha própria abaixo do título, com
/// respiro dos dois lados (nunca sobrepõe título nem conteúdo).
pub fn panel_subtitle_box(aspect: f32, subtitle: &str) -> (MenuRect, f32) {
    let aspect = sane_aspect(aspect);
    let panel = menu_panel_rect(aspect);
    let max_width = panel.width() - 0.10 / aspect;
    let px_h = fit_px_h(subtitle, max_width, 0.0125, aspect);
    let top_y = 0.675;
    let x = -text_width(subtitle, px_h, aspect) / 2.0;
    let (x0, y0, x1, y1) = text_rect(subtitle, x, top_y, px_h, aspect);
    (MenuRect::new(x0, y0, x1, y1), px_h)
}

/// Fundo escurecido + painel + título + ajuda das telas com lista.
/// Devolve nada: o conteúdo (linhas/campos/botões) é desenhado por
/// cima por quem chama, abaixo de `panel_subtitle_box`.
pub fn push_list_panel(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    title: &str,
    subtitle: &str,
) {
    let aspect = sane_aspect(aspect);
    // Vinheta translúcida (o panorama continua visível nas bordas),
    // painel com sombra, moldura escura + fio dourado e corpo
    // azul-noite quase opaco para a lista ler bem.
    push_background(verts, aspect);
    let panel = menu_panel_rect(aspect);
    rect_verts(
        verts,
        MenuRect::new(
            panel.x0 + 0.010 / aspect,
            panel.y0 - 0.016,
            panel.x1 + 0.010 / aspect,
            panel.y1 - 0.016,
        ),
        [0.0, 0.0, 0.0, 0.42],
    );
    rect_verts(verts, panel, [0.010, 0.025, 0.040, 0.97]);
    let frame = MenuRect::new(
        panel.x0 + 0.005 / aspect,
        panel.y0 + 0.005,
        panel.x1 - 0.005 / aspect,
        panel.y1 - 0.005,
    );
    rect_verts(verts, frame, [0.62, 0.46, 0.17, 0.92]);
    let inner = MenuRect::new(
        frame.x0 + 0.004 / aspect,
        frame.y0 + 0.004,
        frame.x1 - 0.004 / aspect,
        frame.y1 - 0.004,
    );
    rect_verts(verts, inner, [0.035, 0.065, 0.105, 0.95]);
    // Fio verde no topo do painel (mesma assinatura das outras telas).
    push_rect(
        verts,
        inner.x0,
        inner.y1 - 0.012,
        inner.x1,
        inner.y1,
        [0.24, 0.72, 0.32, 0.92],
    );
    let (_, title_px) = panel_title_box(aspect, title);
    push_outlined_text_centered(
        verts,
        aspect,
        title,
        0.0,
        0.855,
        title_px,
        [0.98, 0.95, 0.82, 1.0],
    );
    if !subtitle.is_empty() {
        let (_, sub_px) = panel_subtitle_box(aspect, subtitle);
        push_text_centered_fitted(
            verts,
            subtitle,
            0.0,
            0.675,
            sub_px,
            panel.width(),
            aspect,
            [0.75, 0.85, 0.92, 1.0],
        );
    }
    push_footer(verts, aspect);
}

/// Margem interna horizontal de uma linha de configuração (NDC).
pub fn settings_row_margin(aspect: f32) -> f32 {
    0.035 / sane_aspect(aspect)
}

/// `px_h` do texto de uma linha de configuração: o maior que faz
/// rótulo (esquerda) + respiro + valor (direita) caberem dentro da
/// linha. É a garantia de que rótulo e valor nunca se sobrepõem,
/// em qualquer resolução/aspect.
pub fn settings_row_text_px(aspect: f32, label: &str, value: &str) -> f32 {
    let aspect = sane_aspect(aspect);
    let rows = settings_row_rects(aspect);
    let row_width = rows.first().map(|r| r.width()).unwrap_or(1.0);
    let margin = settings_row_margin(aspect);
    let gap = 0.06 / aspect;
    let available = (row_width - 2.0 * margin - gap).max(0.05);
    let chars = (label.chars().count() + value.chars().count()).max(1) as f32;
    let fitted = available * aspect / (TEXT_CHAR_PIXELS * chars);
    fitted.min(0.0132)
}

/// Caixas de texto (rótulo, valor) de uma linha de configuração,
/// para desenho e para os testes de layout conferirem que cabem na
/// linha e não se tocam.
pub fn settings_row_text_boxes(
    aspect: f32,
    row: MenuRect,
    label: &str,
    value: &str,
) -> (MenuRect, MenuRect, f32) {
    let aspect = sane_aspect(aspect);
    let px_h = settings_row_text_px(aspect, label, value);
    let margin = settings_row_margin(aspect);
    let (_, cy) = row.center();
    let top_y = cy + text_height(px_h) / 2.0;
    let label_x = row.x0 + margin;
    let value_x = row.x1 - margin - text_width(value, px_h, aspect);
    let (lx0, ly0, lx1, ly1) = text_rect(label, label_x, top_y, px_h, aspect);
    let (vx0, vy0, vx1, vy1) = text_rect(value, value_x, top_y, px_h, aspect);
    (
        MenuRect::new(lx0, ly0, lx1, ly1),
        MenuRect::new(vx0, vy0, vx1, vy1),
        px_h,
    )
}

/// Tela de configurações inteira (geometria pura): painel largo,
/// título e ajuda em linhas separadas, cada linha com rótulo à
/// esquerda e valor à direita dentro da própria linha, botão Voltar.
/// `rows` é (rótulo, valor já formatado com `< >`).
pub fn build_settings_screen(
    aspect: f32,
    rows: &[(String, String)],
    selected: usize,
    hover: Option<usize>,
    back: &MenuButton,
    back_hovered: bool,
) -> Vec<HudVertex> {
    let aspect = sane_aspect(aspect);
    let mut verts = Vec::with_capacity(8192);
    push_list_panel(&mut verts, aspect, SETTINGS_TITLE, SETTINGS_SUBTITLE);
    for (i, rect) in settings_row_rects(aspect).into_iter().enumerate() {
        let Some((label, value)) = rows.get(i) else { break };
        let active = i == selected;
        let hovered = hover == Some(i);
        // Mesmo acabamento dos botões: contorno escuro, moldura por
        // estado (dourada na selecionada), corpo em gradiente e
        // bevel de luz no topo.
        let grow = 0.004;
        rect_verts(
            &mut verts,
            MenuRect::new(rect.x0 - grow / aspect, rect.y0 - grow, rect.x1 + grow / aspect, rect.y1 + grow),
            [0.012, 0.030, 0.045, 0.97],
        );
        let frame = if active {
            COLOR_GOLD
        } else if hovered {
            [0.82, 0.93, 1.0, 1.0]
        } else {
            [0.42, 0.62, 0.73, 0.80]
        };
        let fg = 0.0022;
        rect_verts(
            &mut verts,
            MenuRect::new(rect.x0 - fg / aspect, rect.y0 - fg, rect.x1 + fg / aspect, rect.y1 + fg),
            frame,
        );
        let (top, bottom) = if active {
            ([0.22, 0.55, 0.30, 0.97], [0.10, 0.34, 0.19, 0.97])
        } else if hovered {
            ([0.16, 0.34, 0.45, 0.95], [0.08, 0.20, 0.29, 0.95])
        } else {
            ([0.10, 0.19, 0.27, 0.92], [0.05, 0.11, 0.17, 0.92])
        };
        const BANDS: usize = 4;
        for band in 0..BANDS {
            let t0 = band as f32 / BANDS as f32;
            let t1 = (band + 1) as f32 / BANDS as f32;
            let color = lerp_color(bottom, top, (t0 + t1) / 2.0);
            rect_verts(
                &mut verts,
                MenuRect::new(rect.x0, rect.y0 + rect.height() * t0, rect.x1, rect.y0 + rect.height() * t1),
                color,
            );
        }
        push_rect(&mut verts, rect.x0, rect.y1 - 0.006, rect.x1, rect.y1, [1.0, 1.0, 1.0, 0.22]);
        push_rect(&mut verts, rect.x0, rect.y0, rect.x1, rect.y0 + 0.006, [0.0, 0.0, 0.0, 0.32]);
        if active {
            push_rect(
                &mut verts,
                rect.x0,
                rect.y0,
                rect.x0 + 0.012 / aspect,
                rect.y1,
                COLOR_GOLD,
            );
        }
        let (label_box, value_box, px_h) =
            settings_row_text_boxes(aspect, rect, label, value);
        let top_y = label_box.y1 - 2.0 * (5.0 * px_h / 7.0);
        push_text(
            &mut verts,
            label,
            label_box.x0,
            top_y,
            px_h,
            aspect,
            [0.92, 0.94, 0.90, 1.0],
        );
        push_text(
            &mut verts,
            value,
            value_box.x0,
            top_y,
            px_h,
            aspect,
            [0.98, 0.85, 0.45, 1.0],
        );
    }
    push_button(&mut verts, aspect, back, false, back_hovered);
    verts
}

/// Rodapé das telas TechCraft: versão/build à esquerda, crédito à
/// direita, sobre a vinheta de baixo (legível em qualquer panorama).
fn push_footer(verts: &mut Vec<HudVertex>, aspect: f32) {
    let footer_left = format!("TechCraft {BUILD_LABEL} - offline singleplayer");
    let footer_right = "feito por David";
    let footer_px = fit_px_h(&footer_left, 1.22, 0.0112, aspect)
        .min(fit_px_h(footer_right, 0.72, 0.0112, aspect));
    if footer_px > 0.0 && footer_px.is_finite() {
        let footer_top = -0.930 + text_height(footer_px) / 2.0;
        let footer_color = [0.78, 0.84, 0.88, 0.92];
        push_text(verts, &footer_left, -0.965, footer_top, footer_px, aspect, footer_color);
        let right_w = text_width(footer_right, footer_px, aspect);
        push_text(
            verts,
            footer_right,
            0.965 - right_w,
            footer_top,
            footer_px,
            aspect,
            footer_color,
        );
    }
}

/// Logo TECHCRAFT: letras grandes da fonte bitmap própria, "TECH" em
/// gradiente ciano e "CRAFT" em gradiente dourado, com contorno
/// escuro forte, extrusão (sombra 3D deslocada) e brilho na metade
/// de cima de cada letra. Devolve `(largura, px_h)` desenhados.
/// Sem nenhum sprite de pacote de texturas: é só a fonte do HUD.
fn push_logo(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    center_y: f32,
    max_width: f32,
    px_h_max: f32,
) -> (f32, f32) {
    let px_h = fit_px_h(GAME_TITLE, max_width, px_h_max, aspect);
    if px_h <= 0.0 || !px_h.is_finite() {
        return (0.0, 0.0);
    }
    let width = text_width(GAME_TITLE, px_h, aspect);
    let x0 = -width / 2.0;
    let top_y = center_y + text_height(px_h) / 2.0;

    // Extrusão: cópias escuras descendo para a direita, da mais
    // funda para a mais rasa (profundidade de logo de jogo).
    let depth = (px_h * 0.42).clamp(0.006, 0.026);
    for step in (1..=4).rev() {
        let t = step as f32 / 4.0;
        push_text_clean(
            verts,
            GAME_TITLE,
            x0 + depth * t / aspect,
            top_y - depth * t,
            px_h,
            aspect,
            [0.008, 0.040, 0.065, 0.92],
        );
    }
    // Contorno escuro em 8 direções.
    let d = (px_h * 0.20).clamp(0.003, 0.011);
    for (ox, oy) in [
        (-d / aspect, 0.0),
        (d / aspect, 0.0),
        (0.0, d),
        (0.0, -d),
        (-d / aspect, d),
        (d / aspect, d),
        (-d / aspect, -d),
        (d / aspect, -d),
    ] {
        push_text_clean(
            verts,
            GAME_TITLE,
            x0 + ox,
            top_y + oy,
            px_h,
            aspect,
            [0.010, 0.045, 0.070, 1.0],
        );
    }

    // Face letra a letra: gradiente ciano no TECH, dourado no CRAFT.
    let advance = TEXT_CHAR_PIXELS * px_h / aspect;
    let split = 4usize; // "TECH" | "CRAFT"
    let total = GAME_TITLE.chars().count();
    for (i, ch) in GAME_TITLE.chars().enumerate() {
        let letter = ch.to_string();
        let x = x0 + i as f32 * advance;
        let color = if i < split {
            let t = if split > 1 {
                i as f32 / (split - 1) as f32
            } else {
                0.0
            };
            lerp_color([0.52, 0.90, 1.0, 1.0], [0.24, 0.68, 0.94, 1.0], t)
        } else {
            let rest = total.saturating_sub(split).max(1);
            let t = (i - split) as f32 / (rest - 1).max(1) as f32;
            lerp_color([1.0, 0.84, 0.30, 1.0], [0.96, 0.55, 0.14, 1.0], t)
        };
        // Face + brilho: os triângulos da metade de cima da letra
        // ganham uma camada clara translúcida (bevel de luz).
        let mut tmp = Vec::new();
        push_text_clean(&mut tmp, &letter, x, top_y, px_h, aspect, color);
        let sheen_y = top_y - text_height(px_h) * 0.42;
        let mut sheen = Vec::new();
        for tri in tmp.chunks_exact(3) {
            let cy = (tri[0].position[1] + tri[1].position[1] + tri[2].position[1]) / 3.0;
            if cy > sheen_y {
                let light = lerp_color(color, [1.0, 1.0, 1.0, 0.34], 0.75);
                sheen.extend(tri.iter().map(|v| HudVertex {
                    position: v.position,
                    color: light,
                }));
            }
        }
        verts.extend(tmp);
        verts.extend(sheen);
    }
    (width, px_h)
}

/// Filete decorativo sob um título: linha dourada que desbota para as
/// pontas, losango no centro e quadradinhos verdes nas extremidades.
fn push_title_rule(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    center_y: f32,
    half_width: f32,
    pulse: f32,
) {
    let half = half_width.min(0.86);
    const SEGMENTS: usize = 14;
    for side in [-1.0f32, 1.0] {
        for i in 0..SEGMENTS {
            let t0 = i as f32 / SEGMENTS as f32;
            let t1 = (i + 1) as f32 / SEGMENTS as f32;
            // Perto do centro forte, desbotando para fora.
            let alpha = (0.95 - 0.80 * (t0 + t1) / 2.0) * (0.75 + 0.25 * pulse);
            let mut gold = COLOR_GOLD;
            gold[3] = alpha;
            let (xa, xb) = if side < 0.0 {
                (-half * t1, -half * t0)
            } else {
                (half * t0, half * t1)
            };
            // Sombra fina sob o filete, para ler sobre céu claro.
            push_rect(
                verts,
                xa,
                center_y - 0.011,
                xb,
                center_y - 0.004,
                [0.0, 0.0, 0.0, alpha * 0.45],
            );
            push_rect(verts, xa, center_y - 0.004, xb, center_y + 0.004, gold);
        }
        // Quadradinho verde na ponta.
        let cx = side * (half + 0.028 / aspect);
        let s = 0.013;
        push_rect(
            verts,
            cx - s / aspect,
            center_y - s,
            cx + s / aspect,
            center_y + s,
            [0.010, 0.045, 0.070, 0.95],
        );
        let s2 = 0.009;
        push_rect(
            verts,
            cx - s2 / aspect,
            center_y - s2,
            cx + s2 / aspect,
            center_y + s2,
            COLOR_GREEN,
        );
    }
    // Losango central com contorno escuro.
    push_diamond(verts, aspect, 0.0, center_y, 0.026, [0.010, 0.045, 0.070, 0.98]);
    push_diamond(verts, aspect, 0.0, center_y, 0.018, COLOR_GOLD);
}

/// Splash amarelo inclinado encostado na logo (clássico de menu de
/// jogo voxel), pulsando de leve com `time`. O texto é gerado reto
/// num vetor temporário e os vértices são rotacionados em espaço
/// corrigido pelo aspect (sem distorcer as letras), com a caixa
/// final sempre dentro da tela.
fn push_splash(
    verts: &mut Vec<HudVertex>,
    aspect: f32,
    anchor: (f32, f32),
    time: f32,
) {
    const SPLASH: &str = "100% offline!";
    let scale = 1.0 + 0.055 * (time * 3.6).sin();
    let max_width = (0.80 / aspect).min(1.70);
    let px_h = fit_px_h(SPLASH, max_width, 0.0148 * scale, aspect);
    if px_h <= 0.0 || !px_h.is_finite() {
        return;
    }
    let width = text_width(SPLASH, px_h, aspect);
    let top_y = text_height(px_h) / 2.0;
    let mut tmp = Vec::new();
    // Contorno escuro + face amarela, centrados na origem.
    let d = 0.0045;
    for (ox, oy) in [
        (-d / aspect, 0.0),
        (d / aspect, 0.0),
        (0.0, d),
        (0.0, -d),
    ] {
        push_text_clean(
            &mut tmp,
            SPLASH,
            -width / 2.0 + ox,
            top_y + oy,
            px_h,
            aspect,
            [0.10, 0.07, 0.0, 1.0],
        );
    }
    push_text_clean(
        &mut tmp,
        SPLASH,
        -width / 2.0,
        top_y,
        px_h,
        aspect,
        [1.0, 0.90, 0.22, 1.0],
    );
    // Rotaciona ~12 graus (sobe para a direita) em torno da âncora.
    let angle = 0.21f32;
    let (sin, cos) = angle.sin_cos();
    for v in &mut tmp {
        let px = v.position[0] * aspect;
        let py = v.position[1];
        v.position = [
            anchor.0 + (px * cos - py * sin) / aspect,
            anchor.1 + px * sin + py * cos,
        ];
    }
    // Traz a caixa de volta para dentro da tela, se precisar
    // (4:3/ultrawide/portrait: o splash nunca sai nem corta).
    let (mut min_x, mut min_y) = (f32::MAX, f32::MAX);
    let (mut max_x, mut max_y) = (f32::MIN, f32::MIN);
    for v in &tmp {
        min_x = min_x.min(v.position[0]);
        max_x = max_x.max(v.position[0]);
        min_y = min_y.min(v.position[1]);
        max_y = max_y.max(v.position[1]);
    }
    let shift_x = if max_x > 0.98 {
        0.98 - max_x
    } else if min_x < -0.98 {
        -0.98 - min_x
    } else {
        0.0
    };
    let shift_y = if max_y > 0.98 {
        0.98 - max_y
    } else if min_y < -0.98 {
        -0.98 - min_y
    } else {
        0.0
    };
    for v in &mut tmp {
        v.position[0] += shift_x;
        v.position[1] += shift_y;
    }
    verts.extend(tmp);
}

/// Retângulo da pílula de dica da tela inicial: sempre ABAIXO do
/// último botão (com atualização a pilha tem 5 botões e a pílula
/// desce junto — nunca cobre botão nenhum).
pub fn title_hint_rect(aspect: f32, buttons: &[MenuButton]) -> Option<MenuRect> {
    let aspect = sane_aspect(aspect);
    let hint = "Setas + Enter ou clique para escolher";
    let hint_px = fit_px_h(hint, (1.30 / aspect).min(1.84), 0.0112, aspect);
    if hint_px <= 0.0 || !hint_px.is_finite() {
        return None;
    }
    let hint_w = text_width(hint, hint_px, aspect);
    let buttons_bottom = buttons
        .iter()
        .map(|b| b.rect.y0)
        .fold(f32::MAX, f32::min);
    let hint_cy = if buttons.is_empty() {
        -0.585
    } else {
        (buttons_bottom - 0.075).min(-0.585)
    };
    let pad_x = 0.030 / aspect;
    let pad_y = 0.020;
    Some(MenuRect::new(
        -hint_w / 2.0 - pad_x,
        hint_cy - text_height(hint_px) / 2.0 - pad_y,
        hint_w / 2.0 + pad_x,
        hint_cy + text_height(hint_px) / 2.0 + pad_y,
    ))
}

/// Faixa do rodapé da tela inicial (versão/crédito), para teste de
/// não-sobreposição com botões e pílula.
pub fn title_footer_rect() -> MenuRect {
    MenuRect::new(-0.98, -0.985, 0.98, -0.875)
}

/// Tela inicial do TechCraft: vinheta translúcida sobre o panorama,
/// logo grande TECH/CRAFT com splash inclinado, filete dourado,
/// subtítulo, botões flutuando sobre sombra macia (sem painel opaco),
/// dica de navegação e rodapé com versão/build e crédito.
/// `time` (segundos) anima o pulso do filete e do splash.
pub fn build_title_screen(
    aspect: f32,
    buttons: &[MenuButton],
    selected: usize,
    hover: Option<usize>,
    time: f32,
) -> Vec<HudVertex> {
    let aspect = sane_aspect(aspect);
    let time = if time.is_finite() { time } else { 0.0 };
    let mut verts = Vec::with_capacity(8192);
    push_background(&mut verts, aspect);

    // Logo: mesma altura em pixels em qualquer janela (a largura em
    // NDC encolhe no ultrawide e cresce no 4:3, sem sair da tela).
    let logo_center_y = 0.635;
    let (logo_width, _logo_px) = push_logo(
        &mut verts,
        aspect,
        logo_center_y,
        (2.12 / aspect).min(1.80),
        0.058,
    );

    let pulse = 0.5 + 0.5 * (time * 2.2).sin();
    push_title_rule(
        &mut verts,
        aspect,
        0.425,
        (0.54 / aspect).min(logo_width * 0.46),
        pulse,
    );

    let subtitle_px = fit_px_h(
        GAME_SUBTITLE,
        (1.55 / aspect).min(1.84),
        0.0138,
        aspect,
    );
    if subtitle_px > 0.0 && subtitle_px.is_finite() {
        push_outlined_text_centered(
            &mut verts,
            aspect,
            GAME_SUBTITLE,
            0.0,
            0.345 + text_height(subtitle_px) / 2.0,
            subtitle_px,
            [0.92, 0.96, 0.98, 1.0],
        );
    }

    // Splash encostado no canto inferior direito da logo.
    push_splash(
        &mut verts,
        aspect,
        (logo_width / 2.0 - 0.09 / aspect, 0.502),
        time,
    );

    push_buttons(&mut verts, aspect, buttons, selected, hover, false);

    // Destaque pulsante do ATUALIZAR: moldura dourada expandindo e
    // desvanecendo ao redor do botão (ele nasce depois da abertura,
    // quando a consulta termina — precisa chamar o olho).
    if let Some(update) = buttons
        .iter()
        .find(|b| b.id == ButtonId::Update && b.enabled)
    {
        let grow = 0.010 + pulse * 0.014;
        let alpha = 0.95 - pulse * 0.55;
        let r = update.rect;
        let frame = MenuRect::new(
            r.x0 - grow / aspect,
            r.y0 - grow,
            r.x1 + grow / aspect,
            r.y1 + grow,
        );
        let gold = [1.0, 0.78, 0.25, alpha];
        push_rect(&mut verts, frame.x0, frame.y1 - 0.006, frame.x1, frame.y1, gold);
        push_rect(&mut verts, frame.x0, frame.y0, frame.x1, frame.y0 + 0.006, gold);
        push_rect(&mut verts, frame.x0, frame.y0, frame.x0 + 0.006 / aspect, frame.y1, gold);
        push_rect(&mut verts, frame.x1 - 0.006 / aspect, frame.y0, frame.x1, frame.y1, gold);
    }

    // Dica de navegação numa pílula translúcida sob os botões
    // (desce quando há atualização: nunca cobre o ATUALIZAR).
    let hint = "Setas + Enter ou clique para escolher";
    let hint_px = fit_px_h(hint, (1.30 / aspect).min(1.84), 0.0112, aspect);
    if let Some(pill) = title_hint_rect(aspect, buttons) {
        let hint_cy = (pill.y0 + pill.y1) / 2.0;
        rect_verts(&mut verts, pill, [0.008, 0.030, 0.055, 0.55]);
        push_rect(
            &mut verts,
            pill.x0,
            pill.y1 - 0.004,
            pill.x1,
            pill.y1,
            [1.0, 1.0, 1.0, 0.14],
        );
        push_outlined_text_centered(
            &mut verts,
            aspect,
            hint,
            0.0,
            hint_cy + text_height(hint_px) / 2.0,
            hint_px,
            [0.86, 0.91, 0.94, 0.97],
        );
    }

    push_footer(&mut verts, aspect);
    verts
}

/// Tela de menu genérica (pausa, morte, erro, confirmação e base para
/// mundos/configurações/criar, que a casca completa por cima):
/// vinheta sobre o mundo, título com contorno, filete dourado,
/// subtítulo (pode ser vazio) e botões em painel translúcido.
pub fn build_menu_screen(
    aspect: f32,
    title: &str,
    subtitle: &str,
    buttons: &[MenuButton],
    selected: usize,
    hover: Option<usize>,
) -> Vec<HudVertex> {
    let aspect = sane_aspect(aspect);
    let mut verts = Vec::with_capacity(6144);
    push_background(&mut verts, aspect);

    let title_px = fit_px_h(title, (1.70 / aspect).min(1.84), 0.027, aspect);
    if title_px > 0.0 && title_px.is_finite() && !title.is_empty() {
        push_outlined_text_centered(
            &mut verts,
            aspect,
            title,
            0.0,
            0.78 + text_height(title_px) / 2.0,
            title_px,
            [1.0, 0.93, 0.74, 1.0],
        );
    }
    push_title_rule(&mut verts, aspect, 0.685, 0.30 / aspect, 0.5);

    if !subtitle.is_empty() {
        let subtitle_px = fit_px_h(subtitle, (1.7 / aspect).min(1.84), 0.0135, aspect);
        if subtitle_px > 0.0 && subtitle_px.is_finite() {
            push_outlined_text_centered(
                &mut verts,
                aspect,
                subtitle,
                0.0,
                0.60 + text_height(subtitle_px) / 2.0,
                subtitle_px,
                COLOR_CYAN,
            );
        }
    }

    push_buttons(&mut verts, aspect, buttons, selected, hover, true);
    push_footer(&mut verts, aspect);
    verts
}

/// Tela de morte: mesma base da pausa, com véu avermelhado sobre o
/// mundo e título em vermelho-claro (leitura imediata do estado).
pub fn build_death_screen(
    aspect: f32,
    subtitle: &str,
    buttons: &[MenuButton],
    selected: usize,
    hover: Option<usize>,
) -> Vec<HudVertex> {
    let aspect = sane_aspect(aspect);
    let mut verts = Vec::with_capacity(6144);
    push_background(&mut verts, aspect);
    // Véu vermelho translúcido (mais forte nas bordas via vinheta já
    // desenhada; aqui só o tom).
    push_rect(&mut verts, -1.0, -1.0, 1.0, 1.0, [0.30, 0.02, 0.02, 0.30]);
    let title = "VOCÊ MORREU";
    let title_px = fit_px_h(title, (1.70 / aspect).min(1.84), 0.032, aspect);
    if title_px > 0.0 && title_px.is_finite() {
        push_outlined_text_centered(
            &mut verts,
            aspect,
            title,
            0.0,
            0.78 + text_height(title_px) / 2.0,
            title_px,
            [1.0, 0.62, 0.52, 1.0],
        );
    }
    push_title_rule(&mut verts, aspect, 0.685, 0.30 / aspect, 0.5);
    if !subtitle.is_empty() {
        let subtitle_px = fit_px_h(subtitle, (1.7 / aspect).min(1.84), 0.0135, aspect);
        if subtitle_px > 0.0 && subtitle_px.is_finite() {
            push_outlined_text_centered(
                &mut verts,
                aspect,
                subtitle,
                0.0,
                0.60 + text_height(subtitle_px) / 2.0,
                subtitle_px,
                [0.98, 0.88, 0.82, 1.0],
            );
        }
    }
    push_buttons(&mut verts, aspect, buttons, selected, hover, true);
    push_footer(&mut verts, aspect);
    verts
}

/// Tela de carregamento: logo, mensagem e barra de progresso
/// (`progress` 0..=1, limitado; NaN vira 0), sobre a mesma vinheta
/// translúcida do panorama.
pub fn build_loading_screen(aspect: f32, message: &str, progress: f32) -> Vec<HudVertex> {
    let aspect = sane_aspect(aspect);
    let progress = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut verts = Vec::with_capacity(4096);
    push_background(&mut verts, aspect);

    push_logo(
        &mut verts,
        aspect,
        0.44,
        (1.70 / aspect).min(1.84),
        0.042,
    );
    push_fitted_text(
        &mut verts,
        aspect,
        message,
        (0.0, 0.20),
        (1.7 / aspect).min(1.84),
        0.014,
        COLOR_CYAN,
    );

    // Barra: sombra, moldura dourada, trilho escuro, preenchimento
    // verde em gradiente com ponta dourada e brilho no topo.
    let bar_w = (0.95 / aspect).clamp(0.45, 1.70);
    let bar = MenuRect::new(-bar_w / 2.0, -0.03, bar_w / 2.0, 0.03);
    rect_verts(
        &mut verts,
        MenuRect::new(
            bar.x0 + 0.006 / aspect,
            bar.y0 - 0.014,
            bar.x1 + 0.006 / aspect,
            bar.y1 - 0.014,
        ),
        [0.0, 0.0, 0.0, 0.42],
    );
    let frame = MenuRect::new(
        bar.x0 - 0.008 / aspect,
        bar.y0 - 0.008,
        bar.x1 + 0.008 / aspect,
        bar.y1 + 0.008,
    );
    rect_verts(&mut verts, frame, [0.010, 0.025, 0.040, 0.97]);
    let frame2 = MenuRect::new(
        bar.x0 - 0.004 / aspect,
        bar.y0 - 0.004,
        bar.x1 + 0.004 / aspect,
        bar.y1 + 0.004,
    );
    rect_verts(&mut verts, frame2, [0.72, 0.54, 0.20, 0.95]);
    rect_verts(&mut verts, bar, [0.040, 0.070, 0.105, 0.96]);
    let fill_w = bar.width() * progress;
    if fill_w > 0.0 {
        const BANDS: usize = 4;
        for i in 0..BANDS {
            let t0 = i as f32 / BANDS as f32;
            let t1 = (i + 1) as f32 / BANDS as f32;
            let color = lerp_color(
                [0.14, 0.50, 0.23, 0.98],
                [0.35, 0.82, 0.38, 0.98],
                (t0 + t1) / 2.0,
            );
            rect_verts(
                &mut verts,
                MenuRect::new(
                    bar.x0,
                    bar.y0 + bar.height() * t0,
                    bar.x0 + fill_w,
                    bar.y0 + bar.height() * t1,
                ),
                color,
            );
        }
        let tip_w = (0.03 / aspect).min(fill_w);
        rect_verts(
            &mut verts,
            MenuRect::new(bar.x0 + fill_w - tip_w, bar.y0, bar.x0 + fill_w, bar.y1),
            COLOR_GOLD,
        );
        push_rect(
            &mut verts,
            bar.x0,
            bar.y1 - 0.007,
            bar.x0 + fill_w,
            bar.y1,
            [1.0, 1.0, 1.0, 0.30],
        );
    }
    push_fitted_text(
        &mut verts,
        aspect,
        &format!("{:.0}%", progress * 100.0),
        (0.0, -0.13),
        0.4,
        0.014,
        COLOR_TEXT,
    );
    push_footer(&mut verts, aspect);
    verts
}

// ---------------------------------------------------------------------
// Telas de mundos e criar mundo (mesmo estilo do menu principal)
// ---------------------------------------------------------------------

/// Uma linha visível da lista de mundos (nome + detalhe já formatado
/// pela casca: modo, seed, data, tamanho).
#[derive(Clone, Debug, PartialEq)]
pub struct WorldRowView {
    pub name: String,
    pub detail: String,
}

/// Linha/cartão com o acabamento dos botões: contorno escuro,
/// moldura por estado, gradiente e bevel. `active` = selecionado
/// (verde + dourado), `hovered` = mouse em cima (azul claro).
fn push_card(verts: &mut Vec<HudVertex>, aspect: f32, rect: MenuRect, active: bool, hovered: bool) {
    let grow = 0.005;
    rect_verts(
        verts,
        MenuRect::new(rect.x0 - grow / aspect, rect.y0 - grow, rect.x1 + grow / aspect, rect.y1 + grow),
        [0.012, 0.030, 0.045, 0.97],
    );
    let frame = if active {
        COLOR_GOLD
    } else if hovered {
        [0.82, 0.93, 1.0, 1.0]
    } else {
        [0.42, 0.62, 0.73, 0.85]
    };
    let fg = 0.0028;
    rect_verts(
        verts,
        MenuRect::new(rect.x0 - fg / aspect, rect.y0 - fg, rect.x1 + fg / aspect, rect.y1 + fg),
        frame,
    );
    let (top, bottom) = if active {
        ([0.24, 0.58, 0.32, 0.97], [0.11, 0.36, 0.20, 0.97])
    } else if hovered {
        ([0.18, 0.38, 0.50, 0.95], [0.09, 0.22, 0.32, 0.95])
    } else {
        ([0.11, 0.21, 0.30, 0.92], [0.05, 0.12, 0.19, 0.92])
    };
    const BANDS: usize = 5;
    for band in 0..BANDS {
        let t0 = band as f32 / BANDS as f32;
        let t1 = (band + 1) as f32 / BANDS as f32;
        let color = lerp_color(bottom, top, (t0 + t1) / 2.0);
        rect_verts(
            verts,
            MenuRect::new(rect.x0, rect.y0 + rect.height() * t0, rect.x1, rect.y0 + rect.height() * t1),
            color,
        );
    }
    push_rect(verts, rect.x0, rect.y1 - 0.007, rect.x1, rect.y1, [1.0, 1.0, 1.0, 0.24]);
    push_rect(verts, rect.x0, rect.y0, rect.x1, rect.y0 + 0.007, [0.0, 0.0, 0.0, 0.34]);
    if active {
        // Losango dourado à esquerda do mundo selecionado.
        let (_, cy) = rect.center();
        let cx = rect.x0 + 0.030 / aspect;
        push_diamond(verts, aspect, cx, cy, 0.020, [0.012, 0.030, 0.045, 0.95]);
        push_diamond(verts, aspect, cx, cy, 0.014, COLOR_GOLD);
    }
}

/// Tela de mundos inteira (geometria pura): painel TechCraft sobre
/// o panorama, cartões de mundo com bevel/hover/selecionado, fileira
/// de botões no mesmo estilo e rodapé de versão. `rows` já vem
/// janelado pela casca (rolagem); `selected_row`/`hover_row` são
/// índices dentro de `rows`. Com `confirm_text`, desenha a
/// confirmação de apagar como painel sobre a lista escurecida e
/// `buttons` deve ser o par confirmar/cancelar.
#[allow(clippy::too_many_arguments)]
pub fn build_worlds_screen(
    aspect: f32,
    rows: &[WorldRowView],
    selected_row: Option<usize>,
    hover_row: Option<usize>,
    buttons: &[MenuButton],
    selected_button: usize,
    hover_button: Option<usize>,
    confirm_text: Option<&str>,
) -> Vec<HudVertex> {
    build_worlds_screen_paged(aspect,rows,selected_row,hover_row,buttons,selected_button,hover_button,confirm_text,0,rows.len())
}
pub fn worlds_page_label(scroll:usize,visible:usize,total:usize)->String{
    if total<=WORLD_ROWS_VISIBLE{return "Enter abre - setas escolhem - Del apaga - N novo mundo".to_string()}
    format!("{}-{} DE {} - RODA/SETAS - ENTER ABRE",scroll+1,(scroll+visible).min(total),total)
}
#[allow(clippy::too_many_arguments)]
pub fn build_worlds_screen_paged(
    aspect:f32,rows:&[WorldRowView],selected_row:Option<usize>,hover_row:Option<usize>,buttons:&[MenuButton],
    selected_button:usize,hover_button:Option<usize>,confirm_text:Option<&str>,scroll:usize,total:usize
)->Vec<HudVertex>{
    let aspect = sane_aspect(aspect);
    let mut verts = Vec::with_capacity(8192);
    push_list_panel(
        &mut verts,
        aspect,
        "SEUS MUNDOS",
        &worlds_page_label(scroll,rows.len(),total),
    );
    let panel = menu_panel_rect(aspect);
    if rows.is_empty() {
        push_outlined_text_centered(
            &mut verts,
            aspect,
            "Nenhum mundo ainda",
            0.0,
            0.34,
            fit_px_h("Nenhum mundo ainda", panel.width() - 0.10 / aspect, 0.020, aspect),
            [0.92, 0.94, 0.90, 1.0],
        );
        push_fitted_text(
            &mut verts,
            aspect,
            "Crie o primeiro em Novo Mundo",
            (0.0, 0.20),
            panel.width() - 0.10 / aspect,
            0.014,
            COLOR_CYAN,
        );
        push_diamond(&mut verts, aspect, 0.0, 0.02, 0.030, [0.012, 0.030, 0.045, 0.95]);
        push_diamond(&mut verts, aspect, 0.0, 0.02, 0.021, COLOR_GREEN);
    }
    for (row, rect) in world_row_rects(aspect).into_iter().enumerate() {
        let Some(entry) = rows.get(row) else { break };
        let active = selected_row == Some(row);
        let hovered = hover_row == Some(row);
        push_card(&mut verts, aspect, rect, active, hovered);
        let text_x = rect.x0 + if active { 0.065 } else { 0.035 } / aspect;
        let inner_w = rect.x1 - text_x - 0.03 / aspect;
        let name_px = fit_px_h(&entry.name, inner_w, 0.013, aspect);
        if name_px > 0.0 && name_px.is_finite() {
            push_text(
                &mut verts,
                &entry.name,
                text_x,
                rect.y1 - 0.014,
                name_px,
                aspect,
                [0.98, 0.97, 0.92, 1.0],
            );
        }
        let detail_px = fit_px_h(&entry.detail, inner_w, 0.0095, aspect);
        if detail_px > 0.0 && detail_px.is_finite() {
            push_text(
                &mut verts,
                &entry.detail,
                text_x,
                rect.y0 + 0.050,
                detail_px,
                aspect,
                if active {
                    [0.88, 0.96, 0.86, 1.0]
                } else {
                    [0.70, 0.82, 0.88, 1.0]
                },
            );
        }
    }
    if let Some(text) = confirm_text {
        // Escurece a lista e abre o painel de confirmação no centro.
        push_rect(&mut verts, -1.0, -1.0, 1.0, 1.0, [0.005, 0.015, 0.030, 0.62]);
        if let Some(bounds) = buttons_bounds(buttons) {
            let panel_bounds = MenuRect::new(
                bounds.x0.min(-0.30 / aspect),
                bounds.y0,
                bounds.x1.max(0.30 / aspect),
                bounds.y1 + 0.30,
            );
            push_panel(&mut verts, aspect, panel_bounds);
            let px = fit_px_h(text, panel_bounds.width() - 0.06 / aspect, 0.016, aspect);
            if px > 0.0 && px.is_finite() {
                push_outlined_text_centered(
                    &mut verts,
                    aspect,
                    text,
                    0.0,
                    bounds.y1 + 0.20,
                    px,
                    [1.0, 0.78, 0.62, 1.0],
                );
            }
            push_fitted_text(
                &mut verts,
                aspect,
                "Isso apaga o save para sempre",
                (0.0, bounds.y1 + 0.085),
                panel_bounds.width() - 0.06 / aspect,
                0.0115,
                COLOR_CYAN,
            );
        }
        for (i, button) in buttons.iter().enumerate() {
            push_button(&mut verts, aspect, button, i == selected_button, hover_button == Some(i));
        }
    } else {
        for (i, button) in buttons.iter().enumerate() {
            push_button_styled(
                &mut verts,
                aspect,
                button,
                i == selected_button,
                hover_button == Some(i),
                false,
            );
        }
    }
    verts
}

/// Tela de criar mundo inteira (geometria pura): painel TechCraft,
/// campos com moldura dourada no foco (mesmo bevel dos botões),
/// rótulos acima de cada campo e botões no estilo do menu.
/// `values` = [nome, seed, modo] já formatados pela casca;
/// `focus` 0..=2 é o campo ativo (3/4 = botões, sem campo ativo).
pub fn build_create_screen(
    aspect: f32,
    values: [&str; 3],
    focus: usize,
    buttons: &[MenuButton],
    selected_button: usize,
    hover_button: Option<usize>,
) -> Vec<HudVertex> {
    let aspect = sane_aspect(aspect);
    let mut verts = Vec::with_capacity(8192);
    push_list_panel(
        &mut verts,
        aspect,
        "NOVO MUNDO",
        "Tab troca de campo - seed vazia = aleatória - Esc volta",
    );
    let labels = ["Nome do mundo", "Seed (número ou texto)", "Modo de jogo"];
    for (i, rect) in create_field_rects(aspect).into_iter().enumerate() {
        let active = focus == i;
        // Rótulo em linha própria acima do campo, sem encostar.
        let label_px = fit_px_h(labels[i], rect.width(), 0.0105, aspect);
        if label_px > 0.0 && label_px.is_finite() {
            push_text(
                &mut verts,
                labels[i],
                rect.x0,
                rect.y1 + 0.068,
                label_px,
                aspect,
                if active { COLOR_GOLD } else { [0.75, 0.85, 0.92, 1.0] },
            );
        }
        // Campo: contorno escuro, moldura (dourada no foco), corpo
        // escuro em gradiente e bevel — leitura de caixa de texto.
        let grow = if active { 0.008 } else { 0.006 };
        rect_verts(
            &mut verts,
            MenuRect::new(rect.x0 - grow / aspect, rect.y0 - grow, rect.x1 + grow / aspect, rect.y1 + grow),
            [0.012, 0.030, 0.045, 0.97],
        );
        let frame = if active {
            COLOR_GOLD
        } else {
            [0.42, 0.62, 0.73, 0.90]
        };
        let fg = if active { 0.0045 } else { 0.003 };
        rect_verts(
            &mut verts,
            MenuRect::new(rect.x0 - fg / aspect, rect.y0 - fg, rect.x1 + fg / aspect, rect.y1 + fg),
            frame,
        );
        const BANDS: usize = 4;
        for band in 0..BANDS {
            let t0 = band as f32 / BANDS as f32;
            let t1 = (band + 1) as f32 / BANDS as f32;
            let color = lerp_color(
                [0.025, 0.045, 0.070, 0.97],
                [0.055, 0.090, 0.125, 0.97],
                (t0 + t1) / 2.0,
            );
            rect_verts(
                &mut verts,
                MenuRect::new(rect.x0, rect.y0 + rect.height() * t0, rect.x1, rect.y0 + rect.height() * t1),
                color,
            );
        }
        push_rect(&mut verts, rect.x0, rect.y1 - 0.006, rect.x1, rect.y1, [1.0, 1.0, 1.0, 0.16]);
        push_rect(&mut verts, rect.x0, rect.y0, rect.x1, rect.y0 + 0.006, [0.0, 0.0, 0.0, 0.40]);
        if active {
            let (_, cy) = rect.center();
            push_diamond(&mut verts, aspect, rect.x0 - 0.034 / aspect, cy, 0.018, [0.012, 0.030, 0.045, 0.95]);
            push_diamond(&mut verts, aspect, rect.x0 - 0.034 / aspect, cy, 0.012, COLOR_GOLD);
        }
        let cursor = if active && i < 2 { "_" } else { "" };
        let shown = format!("{}{}", values[i], cursor);
        let (_, cy) = rect.center();
        if i == 2 {
            // Modo: valor centrado, como um seletor.
            push_fitted_text(
                &mut verts,
                aspect,
                &shown,
                (0.0, cy),
                rect.width() - 0.06 / aspect,
                0.017,
                [0.98, 0.97, 0.92, 1.0],
            );
        } else {
            let px_h = fit_px_h(&shown, rect.width() - 0.06 / aspect, 0.017, aspect);
            if px_h > 0.0 && px_h.is_finite() {
                push_text(
                    &mut verts,
                    &shown,
                    rect.x0 + 0.03 / aspect,
                    cy + text_height(px_h) / 2.0,
                    px_h,
                    aspect,
                    [0.98, 0.97, 0.92, 1.0],
                );
            }
        }
    }
    for (i, button) in buttons.iter().enumerate() {
        // Foco 3/4 (teclado) marca o botão correspondente.
        let selected = i == selected_button || focus == i + 3;
        push_button(&mut verts, aspect, button, selected, hover_button == Some(i));
    }
    push_title_rule(&mut verts, aspect, -0.62, 0.30 / aspect, 0.5);
    push_fitted_text(
        &mut verts,
        aspect,
        "O mundo nasce na hora, com o nome e a seed que você escolher",
        (0.0, -0.73),
        (1.45 / aspect).min(1.80),
        0.0115,
        COLOR_CYAN,
    );
    verts
}

#[cfg(test)]
#[test]
fn feedback_worlds_page_label_counts_every_pending_world(){
    assert!(worlds_page_label(0,6,10).contains("1-6 DE 10"));
    assert!(worlds_page_label(4,6,10).contains("5-10 DE 10"));
    assert!(worlds_page_label(0,4,4).contains("Enter abre"));
    println!("FEEDBACK_WORLD_PAGE_OK visible=6 total=10 scrolling_hint=1");
}
