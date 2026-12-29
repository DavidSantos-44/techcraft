//! Áudio procedural próprio e leve: nenhum arquivo de som de terceiros.
//!
//! Todos os sons são sintetizados por código na hora de tocar (ruído
//! filtrado, senoides com envelope, varreduras de frequência), com uma
//! variaçãozinha de altura/ruído a cada vez para não repetir idêntico.
//! O núcleo (`synth`, `Mixer`, `AudioConfig`) é lógica pura e testável
//! sem dispositivo de áudio; a saída de verdade (cpal/WASAPI) só entra
//! com a feature `audio` **no Windows**, atrás de `AudioEngine`. Sem
//! dispositivo, sem feature ou fora do Windows, o motor vira um
//! sumidouro silencioso: o jogo nunca trava por causa de som.
//!
//! Controles (na casca de renderização): **M** mudo, **[**/**]** volume
//! mestre, **N** música ambiente liga/desliga. A configuração persiste
//! em `audio.cfg` ao lado de onde o jogo foi aberto. A música nasce
//! **desligada** de propósito: ninguém ouviu ela ainda (esta VM não tem
//! caixa de som), então ela só entra se o David apertar N e aprovar.
//!
//! Sons externos (2026-12-12, `soundpack.rs`): se o David colocar os
//! sons da instalação dele ao lado do executável (pasta `assets`,
//! `sons-minecraft.zip`, `sounds/`…), cada evento usa o `.ogg`
//! equivalente dele; o que faltar — e a música, sempre — continua
//! procedural. Nada de terceiros é embutido nem distribuído.

use crate::block::{BlockId, FluidKind};
use crate::math::Vec3;
use std::sync::{Arc, Mutex};

/// Taxa de síntese quando não há dispositivo (testes/headless).
pub const DEFAULT_SAMPLE_RATE: u32 = 44_100;
/// Teto de vozes simultâneas (chuva e música contam): leve por desenho.
pub const MAX_VOICES: usize = 24;
/// Além desta distância (blocos) som posicional nem nasce.
pub const MAX_AUDIBLE_DISTANCE: f32 = 48.0;

// ---------------------------------------------------------------------
// Configuração persistida (audio.cfg, chave=valor, sem dependência)
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioConfig {
    /// Volume mestre 0.0..=1.0.
    pub master_volume: f32,
    pub muted: bool,
    /// Volume dos efeitos 0.0..=1.0 (multiplica o mestre).
    pub sfx_volume: f32,
    /// Música ambiente procedural: desligada até o David aprovar.
    pub music_enabled: bool,
    pub music_volume: f32,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            master_volume: 0.8,
            muted: false,
            sfx_volume: 1.0,
            music_enabled: false,
            music_volume: 0.35,
        }
    }
}

impl AudioConfig {
    pub fn clamped(mut self) -> Self {
        self.master_volume = self.master_volume.clamp(0.0, 1.0);
        self.sfx_volume = self.sfx_volume.clamp(0.0, 1.0);
        self.music_volume = self.music_volume.clamp(0.0, 1.0);
        self
    }

    /// Ganho efetivo dos efeitos (0 se mudo).
    pub fn sfx_gain(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.master_volume * self.sfx_volume
        }
    }

    pub fn music_gain(&self) -> f32 {
        if self.muted || !self.music_enabled {
            0.0
        } else {
            self.master_volume * self.music_volume
        }
    }

    pub fn to_text(&self) -> String {
        format!(
            "# Audio do jogo voxel do David (M mudo, [ ] volume, N musica)\n\
             master_volume={:.3}\nmuted={}\nsfx_volume={:.3}\n\
             music_enabled={}\nmusic_volume={:.3}\n",
            self.master_volume, self.muted, self.sfx_volume, self.music_enabled,
            self.music_volume
        )
    }

    /// Tolera lixo: linha desconhecida é ignorada, valor fora da faixa
    /// é limitado, arquivo vazio vira o padrão.
    pub fn from_text(text: &str) -> Self {
        let mut cfg = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            match key {
                "master_volume" => {
                    if let Ok(v) = value.parse() {
                        cfg.master_volume = v;
                    }
                }
                "sfx_volume" => {
                    if let Ok(v) = value.parse() {
                        cfg.sfx_volume = v;
                    }
                }
                "music_volume" => {
                    if let Ok(v) = value.parse() {
                        cfg.music_volume = v;
                    }
                }
                "muted" => cfg.muted = value == "true" || value == "1",
                "music_enabled" => {
                    cfg.music_enabled = value == "true" || value == "1"
                }
                _ => {}
            }
        }
        cfg.clamped()
    }

    pub fn load(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path)
            .map(|text| Self::from_text(&text))
            .unwrap_or_default()
    }

    pub fn save(&self, path: &std::path::Path) {
        // Falhar ao salvar config nunca derruba o jogo.
        let _ = std::fs::write(path, self.to_text());
    }
}

// ---------------------------------------------------------------------
// Sons e materiais
// ---------------------------------------------------------------------

/// Material sonoro do bloco/superfície: é o que muda o timbre de
/// quebrar, colocar e pisar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Earth,
    Sand,
    Wood,
    Leaves,
    BerryBush,
    CaveVine,
    Stone,
    Glass,
    Metal,
    Snow,
    Fabric,
}

pub fn material_for_block(id: BlockId) -> Material {
    #[cfg(feature="qa-lily-pad")]
    if id==crate::block::LILY_PAD{return Material::Leaves;}
    #[cfg(feature="experimental-jukebox")]
    if id==crate::jukebox::JUKEBOX_BLOCK{return Material::Wood;}
    if crate::note_block::is_note(id)||crate::barrel::is_barrel(id)||crate::block::is_chest(id)||crate::sign::SignPose::from_id(id).is_some() { return Material::Wood; }
    // Jardim pálido: madeira/resina soam madeira, musgo/flor terra/folha.
    if crate::jardim_palido::is_pale_block(id) {
        return match id {
            crate::jardim_palido::HANGING_MOSS | crate::jardim_palido::MOSS_CARPET => Material::Earth,
            crate::jardim_palido::EYEBLOSSOM_CLOSED | crate::jardim_palido::EYEBLOSSOM_OPEN
            | crate::jardim_palido::SAPLING => Material::Leaves,
            _ => Material::Wood,
        };
    }
    if crate::block::chain_axis(id).is_some(){return Material::Metal;}
    if id!=crate::block::LOG&&crate::block::oak_log_state(id).is_some(){return Material::Wood;}
    if crate::bee::HivePose::from_id(id).is_some()||crate::cocoa::State::from_id(id).is_some(){return Material::Wood;}
    if crate::sweet_berry::age(id).is_some(){return Material::BerryBush;}
    if crate::cave_vine::State::from_id(id).is_some(){return Material::CaveVine;}
    if matches!(id,crate::cavernas::MOSS_BLOCK|crate::cavernas::MOSS_CARPET
        |crate::cavernas::ROOTED_DIRT|crate::cavernas::HANGING_ROOTS){return Material::Earth;}
    if matches!(id,crate::cavernas::AZALEA|crate::cavernas::FLOWERING_AZALEA
        |crate::cavernas::AZALEA_LEAVES|crate::cavernas::FLOWERING_AZALEA_LEAVES
        |crate::cavernas::SPORE_BLOSSOM)
        ||crate::cavernas::BigDripleaf::from_id(id).is_some()
        ||crate::cavernas::stem_facing(id).is_some()
        ||crate::cavernas::SmallDripleaf::from_id(id).is_some(){return Material::Leaves;}
    if id==crate::cavernas::TINTED_GLASS
        ||crate::cavernas::Bud::from_id(id).is_some(){return Material::Glass;}
    if id==crate::block::PUMPKIN || crate::pumpkin::face(id).is_some()
        || crate::block::crop_stage(id).is_some_and(|(base,_)|base==crate::block::PUMPKIN_STEM_0) {
        return Material::Leaves;
    }
    match id.0 {
        // Grama, terra, terra arada, caminho, areia de almas.
        1 | 2 | 26 | 132 | 184 => Material::Earth,
        // Areia, cascalho.
        4 | 13 => Material::Sand,
        // Troncos, tábuas, bancada, baú, cama, porta, laje/escada de
        // madeira, estante, composteira, atril, troncos de bioma.
        5 | 7 | 23 | 34..=67 | 108 | 133 | 180 | 182 | 201 | 203
        | 205 | 213 | 243 | 245..=268 => Material::Wood,
        // Folhas, trigo, muda, cana, fungo, plantas, cacto, coro.
        6 | 27..=31 | 114 | 134 | 135 | 191 | 192 | 199 | 200 | 202
        | 204 | 206 | 214 | 215 => Material::Leaves,
        // Vidro, pedra luminosa, cristal do vazio, gelo.
        8 | 130 | 190 | 198 => Material::Glass,
        // Lã.
        33 => Material::Fabric,
        // Neve.
        196 | 197 => Material::Snow,
        // Bigorna, bloco de ferro, máquinas, cabos, dispositivos,
        // cinética, caldeirão, suporte de poções.
        110..=112 | 115 | 139..=183 | 210 | 211 | 269..=271 => Material::Metal,
        _ => Material::Stone,
    }
}

/// Espécie do mob para o som ambiente/de dor (2026-12-12): sem
/// isto, o pacote externo tocava porco para todo passivo e zumbi
/// para todo hostil — ovelha/coelho/aldeão soando porco conta
/// como "som errado/não mudou". Cada espécie mapeia para o
/// evento/arquivo vanilla dela em `soundpack.rs`; a síntese
/// procedural varia o timbre por espécie como aproximação.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobVoice {
    Pig,
    Sheep,
    Rabbit,
    Zombie,
    Spider,
    Enderman,
    Villager,
    IronGolem,
    Blaze,
    Ghast,
    WitherSkeleton,
    Skeleton,
    Creeper,
    /// Porco-zumbi do jogo = piglin zumbificado do vanilla.
    ZombifiedPiglin,
    Cow,
    Chicken,
    Squid,GlowSquid,Wolf,Armadillo,Witch,Husk,Stray,
    /// Piglin e piglin bruto do bastião.
    Piglin,PiglinBrute,
    Allay,Axolotl,Goat,Fox,PolarBear,Panda,Hoglin,Zoglin,Strider,Ravager,
}

impl MobVoice {
    /// Todas as espécies com voz própria (cobertura/log/teste).
    pub const ALL: [MobVoice; 35] = [
        MobVoice::Pig,
        MobVoice::Sheep,
        MobVoice::Rabbit,
        MobVoice::Zombie,
        MobVoice::Spider,
        MobVoice::Enderman,
        MobVoice::Villager,
        MobVoice::IronGolem,
        MobVoice::Blaze,
        MobVoice::Ghast,
        MobVoice::WitherSkeleton,
        MobVoice::Skeleton,
        MobVoice::Creeper,
        MobVoice::ZombifiedPiglin,
        MobVoice::Cow,
        MobVoice::Chicken,MobVoice::Squid,MobVoice::GlowSquid,MobVoice::Wolf,MobVoice::Armadillo,MobVoice::Witch,MobVoice::Husk,MobVoice::Stray,MobVoice::Piglin,MobVoice::PiglinBrute,MobVoice::Allay,MobVoice::Axolotl,MobVoice::Goat,MobVoice::Fox,MobVoice::PolarBear,MobVoice::Panda,MobVoice::Hoglin,MobVoice::Zoglin,MobVoice::Strider,MobVoice::Ravager,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MobVoice::Pig => "porco",
            MobVoice::Cow => "vaca",
            MobVoice::Chicken => "galinha",
            MobVoice::Wolf=>"lobo",MobVoice::Armadillo=>"tatu",
            MobVoice::Witch=>"bruxa",MobVoice::Husk=>"zumbi do deserto",MobVoice::Stray=>"esqueleto errante",
            MobVoice::Squid=>"lula",MobVoice::GlowSquid=>"lula brilhante",
            MobVoice::Sheep => "ovelha",
            MobVoice::Rabbit => "coelho",
            MobVoice::Zombie => "zumbi",
            MobVoice::Spider => "aranha",
            MobVoice::Enderman => "enderman",
            MobVoice::Villager => "aldeao",
            MobVoice::IronGolem => "golem de ferro",
            MobVoice::Blaze => "blaze",
            MobVoice::Ghast => "ghast",
            MobVoice::WitherSkeleton => "esqueleto wither",
            MobVoice::Skeleton => "esqueleto",
            MobVoice::Creeper => "creeper",
            MobVoice::ZombifiedPiglin => "piglin zumbificado",
            MobVoice::Piglin => "piglin",
            MobVoice::PiglinBrute => "piglin bruto",
            MobVoice::Allay=>"allay",MobVoice::Axolotl=>"axolote",MobVoice::Goat=>"cabra",MobVoice::Fox=>"raposa",MobVoice::PolarBear=>"urso polar",MobVoice::Panda=>"panda",MobVoice::Hoglin=>"hoglin",MobVoice::Zoglin=>"zoglin",MobVoice::Strider=>"strider",MobVoice::Ravager=>"devastador",
        }
    }

    /// Timbre procedural grave/hostil (o resto é passivo/neutro).
    fn hostile_timbre(self) -> bool {
        matches!(
            self,
            MobVoice::Zombie
                | MobVoice::Spider
                | MobVoice::Enderman
                | MobVoice::Blaze
                | MobVoice::Ghast
                | MobVoice::WitherSkeleton
                | MobVoice::Skeleton
                | MobVoice::Creeper
                | MobVoice::ZombifiedPiglin | MobVoice::Witch | MobVoice::Husk | MobVoice::Stray
                | MobVoice::Piglin | MobVoice::PiglinBrute
                | MobVoice::Hoglin | MobVoice::Zoglin | MobVoice::Ravager
        )
    }
}

/// Um evento sonoro do jogo. A síntese de cada um vive em `synth`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Silence,
    BlockBreak(Material),
    BlockPlace(Material),
    /// Batida repetida enquanto quebra (mais curta e baixa que o fim).
    BlockHit(Material),
    Step(Material),
    BucketFill(FluidKind),
    BucketEmpty(FluidKind),
    WaterEvaporate,
    WaterSplash,
    SwimStroke,
    UnderwaterEnter,
    UnderwaterExit,
    Eat,
    Hurt,
    /// Orbe de XP coletado (plim curto que sobe).
    Xp,
    LevelUp,
    UiClick,
    Door,
    Chest,
    /// Eventos Java separados, somente com recurso local; ausência fica silenciosa.
    BarrelOpen,
    BarrelClose,
    #[cfg(any(feature="qa-composter-feedback",feature="qa-composter-common-app"))]
    ComposterFill,
    #[cfg(any(feature="qa-composter-feedback",feature="qa-composter-common-app"))]
    ComposterFillSuccess,
    #[cfg(any(feature="qa-composter-feedback",feature="qa-composter-common-app"))]
    ComposterReady,
    #[cfg(any(feature="qa-composter-feedback",feature="qa-composter-common-app"))]
    ComposterEmpty,
    BerryPick,
    BerryHurt,
    WitchDrink,WitchThrow,WitchHurt,WitchDeath,
    NoteBlock(crate::note_block::Instrument,u8),
    HuskHurt,HuskDeath,HuskConvert,StrayHurt,StrayDeath,LingeringThrow,LingeringBreak,
    /// Only local sounds.json resources, no synthesized fallback.
    #[cfg(feature="qa-aldeia")] WanderingTraderYes,
    #[cfg(feature="qa-aldeia")] LlamaSpit,
    /// Fornalha/máquina trabalhando por perto (zumbido discreto).
    MachineHum,
    Thunder,
    /// Passarinho/ambiente diurno.
    AmbientDay,
    /// Grilo/ambiente noturno.
    AmbientNight,
    /// Genéricos legados (porco/zumbi); quem sabe a espécie usa
    /// `MobAmbient`, que é o caminho da casca desde 2026-12-12.
    MobPassive,
    MobHostile,
    /// Voz ambiente/de dor da espécie certa do mob.
    MobAmbient(MobVoice),
    Portal,
    /// Rugido do chefe / morte do chefe (grave e longo).
    Boss,
    Explosion,
    CreeperFuse,
    BowShoot,
    ShieldBlock,
    ShieldBreak,
    /// Toque do chifre de cabra (síntese própria grave).
    GoatHorn,
}

// ---------------------------------------------------------------------
// Síntese pura (sem dispositivo): amostras mono f32 em -1.0..=1.0
// ---------------------------------------------------------------------

/// RNG pequeno e determinístico para a variação de cada som.
#[derive(Clone, Copy, Debug)]
pub struct AudioRng(u64);

impl AudioRng {
    pub fn new(seed: u64) -> Self {
        // SplitMix64: seeds vizinhos (100 e 101) geram sequências bem
        // diferentes e nunca caem no estado zero do xorshift.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self((z ^ (z >> 31)) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniforme em -1.0..1.0.
    pub fn next_bipolar(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    }
    /// Uniforme em 0.0..1.0.
    pub fn next_unit(&mut self) -> f32 {
        (self.next_bipolar() + 1.0) * 0.5
    }
}

struct Synth {
    rate: f32,
    rng: AudioRng,
    /// Variação de altura deste toque (0,92..1,08): nunca idêntico.
    pitch: f32,
}

impl Synth {
    fn new(sample_rate: u32, seed: u64) -> Self {
        let mut rng = AudioRng::new(seed ^ 0xA0D1_05EE_D123_4567);
        let pitch = 0.92 + rng.next_unit() * 0.16;
        Self { rate: sample_rate.max(8_000) as f32, rng, pitch }
    }

    fn buffer(&self, seconds: f32) -> Vec<f32> {
        vec![0.0; (seconds * self.rate) as usize]
    }

    /// Ruído com filtro passa-baixas de um polo (coeficiente `alpha`
    /// pequeno = abafado) e envelope exponencial.
    fn noise_burst(
        &mut self,
        out: &mut [f32],
        start: f32,
        seconds: f32,
        alpha: f32,
        gain: f32,
        decay: f32,
    ) {
        let start_i = (start * self.rate) as usize;
        let len = (seconds * self.rate) as usize;
        let mut lp = 0.0f32;
        for i in 0..len {
            let Some(slot) = out.get_mut(start_i + i) else { break };
            let t = i as f32 / self.rate;
            lp += alpha * (self.rng.next_bipolar() - lp);
            let env = (-decay * t).exp() * (1.0 - (-t * 400.0).exp());
            *slot += lp * gain * env;
        }
    }

    /// Tom senoidal com varredura de frequência e harmônicos leves.
    fn tone(
        &mut self,
        out: &mut [f32],
        start: f32,
        seconds: f32,
        freq_from: f32,
        freq_to: f32,
        gain: f32,
        decay: f32,
    ) {
        let start_i = (start * self.rate) as usize;
        let len = (seconds * self.rate) as usize;
        let mut phase = 0.0f32;
        for i in 0..len {
            let Some(slot) = out.get_mut(start_i + i) else { break };
            let t = i as f32 / self.rate;
            let frac = if seconds > 0.0 { t / seconds } else { 0.0 };
            let freq = (freq_from + (freq_to - freq_from) * frac) * self.pitch;
            phase += std::f32::consts::TAU * freq / self.rate;
            let env = (-decay * t).exp() * (1.0 - (-t * 300.0).exp());
            let wave = phase.sin() + 0.25 * (phase * 2.0).sin();
            *slot += wave * gain * env;
        }
    }
}

/// Parâmetros de timbre por material: (filtro do ruído, ganho, queda,
/// frequência do corpo). Pedra é aguda e seca; terra é abafada.
fn material_params(material: Material) -> (f32, f32, f32, f32) {
    match material {
        Material::Earth => (0.10, 0.85, 26.0, 90.0),
        Material::Sand => (0.35, 0.55, 20.0, 140.0),
        Material::Wood => (0.22, 0.75, 30.0, 180.0),
        Material::Leaves | Material::BerryBush | Material::CaveVine => (0.55, 0.45, 34.0, 320.0),
        Material::Stone => (0.45, 0.80, 38.0, 240.0),
        Material::Glass => (0.85, 0.50, 16.0, 1900.0),
        Material::Metal => (0.60, 0.65, 14.0, 620.0),
        Material::Snow => (0.07, 0.60, 18.0, 110.0),
        Material::Fabric => (0.08, 0.55, 22.0, 100.0),
    }
}

/// Normaliza o pico para no máximo `peak` (nunca clipa na síntese).
fn normalize(out: &mut [f32], peak: f32) {
    let max = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > peak && max > 0.0 {
        let scale = peak / max;
        for s in out.iter_mut() {
            *s *= scale;
        }
    }
}

/// Sintetiza um som. `seed` muda a variação; o mesmo seed repete igual
/// (útil para teste), seeds diferentes nunca soam idênticos.
pub fn synth(sound: Sound, sample_rate: u32, seed: u64) -> Vec<f32> {
    if matches!(sound,Sound::BlockBreak(Material::BerryBush)|Sound::BlockPlace(Material::BerryBush)|Sound::BlockHit(Material::BerryBush)|Sound::Step(Material::BerryBush)|Sound::BlockBreak(Material::CaveVine)|Sound::BlockPlace(Material::CaveVine)|Sound::BlockHit(Material::CaveVine)|Sound::Step(Material::CaveVine)){return Vec::new();}
    let mut s = Synth::new(sample_rate, seed);
    let mut out = match sound {
        Sound::BlockBreak(material) => {
            let (alpha, gain, decay, body) = material_params(material);
            let mut out = s.buffer(0.28);
            s.noise_burst(&mut out, 0.0, 0.24, alpha, gain, decay);
            s.noise_burst(&mut out, 0.03, 0.16, alpha * 0.7, gain * 0.6, decay);
            s.tone(&mut out, 0.0, 0.14, body, body * 0.6, 0.30, 30.0);
            if material == Material::Glass {
                s.tone(&mut out, 0.0, 0.26, 2600.0, 2100.0, 0.22, 18.0);
                s.tone(&mut out, 0.02, 0.20, 3400.0, 2900.0, 0.14, 22.0);
            }
            out
        }
        Sound::BlockPlace(material) => {
            let (alpha, gain, _, body) = material_params(material);
            let mut out = s.buffer(0.16);
            s.noise_burst(&mut out, 0.0, 0.12, alpha, gain * 0.55, 42.0);
            s.tone(&mut out, 0.0, 0.10, body * 1.2, body * 0.8, 0.28, 36.0);
            out
        }
        Sound::BlockHit(material) => {
            let (alpha, gain, decay, _) = material_params(material);
            let mut out = s.buffer(0.10);
            s.noise_burst(&mut out, 0.0, 0.09, alpha, gain * 0.35, decay * 1.6);
            out
        }
        Sound::Step(material) => {
            let (alpha, gain, _, _) = material_params(material);
            let mut out = s.buffer(0.13);
            s.noise_burst(&mut out, 0.0, 0.11, alpha * 0.8, gain * 0.30, 34.0);
            out
        }
        Sound::BucketFill(kind) | Sound::BucketEmpty(kind) => {
            let filling = matches!(sound, Sound::BucketFill(_));
            let water = kind == FluidKind::Water;
            let mut out = s.buffer(if filling { 0.23 } else { 0.32 });
            let cutoff = if water { 0.31 } else { 0.16 };
            s.noise_burst(&mut out, 0.0, 0.20, cutoff, 0.55, 17.0);
            let (a, b) = if filling { (105.0, 235.0) } else { (230.0, 100.0) };
            s.tone(&mut out, 0.02, 0.13, a, b, 0.18, 21.0);
            if !filling { s.noise_burst(&mut out, 0.09, 0.19, cutoff * 0.8, 0.34, 15.0); }
            out
        }
        Sound::WaterEvaporate => {
            let mut out = s.buffer(0.28);
            s.noise_burst(&mut out, 0.0, 0.26, 0.57, 0.75, 19.0);
            out
        }
        Sound::WaterSplash | Sound::SwimStroke => {
            let splash = sound == Sound::WaterSplash;
            let mut out = s.buffer(if splash { 0.23 } else { 0.15 });
            s.noise_burst(&mut out, 0.0, 0.14, if splash { 0.48 } else { 0.28 }, 0.52, 29.0);
            s.tone(&mut out, 0.02, 0.10, 180.0, if splash { 390.0 } else { 290.0 }, 0.11, 28.0);
            out
        }
        Sound::UnderwaterEnter | Sound::UnderwaterExit => {
            let enter = sound == Sound::UnderwaterEnter;
            let mut out = s.buffer(0.34);
            s.noise_burst(&mut out, 0.0, 0.31, if enter { 0.13 } else { 0.26 }, 0.47, 16.0);
            let (a,b) = if enter { (210.0,85.0) } else { (100.0,200.0) };
            s.tone(&mut out, 0.01, 0.26, a, b, 0.20, 15.0);
            out
        }
        Sound::Eat => {
            // Três mastigadas curtas de ruído abafado.
            let mut out = s.buffer(0.55);
            for i in 0..3 {
                s.noise_burst(&mut out, i as f32 * 0.17, 0.11, 0.16, 0.65, 30.0);
            }
            out
        }
        Sound::Hurt => {
            let mut out = s.buffer(0.22);
            s.tone(&mut out, 0.0, 0.20, 220.0, 130.0, 0.55, 16.0);
            s.noise_burst(&mut out, 0.0, 0.08, 0.30, 0.25, 40.0);
            out
        }
        Sound::Xp => {
            let mut out = s.buffer(0.30);
            s.tone(&mut out, 0.0, 0.28, 880.0, 1560.0, 0.32, 12.0);
            out
        }
        Sound::LevelUp => {
            let mut out = s.buffer(0.90);
            for (i, freq) in [523.25, 659.25, 783.99, 1046.5].iter().enumerate() {
                s.tone(&mut out, i as f32 * 0.13, 0.55, *freq, *freq, 0.30, 6.0);
            }
            out
        }
        Sound::UiClick => {
            let mut out = s.buffer(0.07);
            s.tone(&mut out, 0.0, 0.06, 1200.0, 900.0, 0.28, 60.0);
            s.noise_burst(&mut out, 0.0, 0.03, 0.7, 0.18, 90.0);
            out
        }
        Sound::Door => {
            // Rangido: tom grave com vibrato via duas varreduras + ruído.
            let mut out = s.buffer(0.45);
            s.tone(&mut out, 0.0, 0.42, 140.0, 95.0, 0.34, 7.0);
            s.tone(&mut out, 0.05, 0.36, 210.0, 150.0, 0.18, 9.0);
            s.noise_burst(&mut out, 0.0, 0.40, 0.10, 0.16, 8.0);
            out
        }
        Sound::Chest => {
            let mut out = s.buffer(0.40);
            s.tone(&mut out, 0.0, 0.38, 110.0, 80.0, 0.36, 8.0);
            s.noise_burst(&mut out, 0.0, 0.30, 0.14, 0.30, 12.0);
            s.noise_burst(&mut out, 0.30, 0.07, 0.35, 0.30, 50.0);
            out
        }
        #[cfg(feature="qa-aldeia")]
        Sound::WanderingTraderYes|Sound::LlamaSpit=>Vec::new(),
        #[cfg(any(feature="qa-composter-feedback",feature="qa-composter-common-app"))]
        Sound::ComposterFill|Sound::ComposterFillSuccess|Sound::ComposterReady|Sound::ComposterEmpty=>Vec::new(),
        Sound::Silence|Sound::BarrelOpen|Sound::BarrelClose|Sound::BerryPick|Sound::BerryHurt|Sound::WitchDrink|Sound::WitchThrow|Sound::WitchHurt|Sound::WitchDeath|Sound::HuskHurt|Sound::HuskDeath|Sound::HuskConvert|Sound::StrayHurt|Sound::StrayDeath|Sound::LingeringThrow|Sound::LingeringBreak|Sound::NoteBlock(..)=>Vec::new(),
        Sound::MachineHum => {
            // Zumbido discreto de 1 s (tocado em loop espaçado, baixo).
            let mut out = s.buffer(1.0);
            s.tone(&mut out, 0.0, 1.0, 100.0, 100.0, 0.20, 0.4);
            s.tone(&mut out, 0.0, 1.0, 200.0, 200.0, 0.08, 0.4);
            s.noise_burst(&mut out, 0.0, 1.0, 0.05, 0.10, 0.4);
            // Fade nas pontas para não clicar ao repetir.
            fade_edges(&mut out, s.rate, 0.08);
            out
        }
        Sound::GoatHorn => {
            // Toque grave de chifre: fundamental + harmônicos
            // sustentados com ataque rápido (síntese própria).
            let mut out = s.buffer(1.6);
            s.tone(&mut out, 0.0, 1.5, 196.0, 196.0, 0.42, 1.1);
            s.tone(&mut out, 0.0, 1.5, 392.0, 392.0, 0.22, 1.3);
            s.tone(&mut out, 0.02, 1.4, 588.0, 588.0, 0.10, 1.6);
            fade_edges(&mut out, s.rate, 0.05);
            out
        }
        Sound::Thunder => {
            // Estalo inicial + estrondo grave longo de ruído abafado.
            let mut out = s.buffer(2.6);
            s.noise_burst(&mut out, 0.0, 0.35, 0.75, 0.75, 14.0);
            s.noise_burst(&mut out, 0.05, 2.5, 0.035, 1.0, 1.6);
            s.noise_burst(&mut out, 0.4, 2.0, 0.02, 0.8, 1.2);
            out
        }
        Sound::AmbientDay => {
            // Passarinho: dois assobios curtos subindo.
            let mut out = s.buffer(0.55);
            s.tone(&mut out, 0.0, 0.16, 2400.0, 3200.0, 0.16, 10.0);
            s.tone(&mut out, 0.24, 0.20, 2800.0, 2300.0, 0.14, 10.0);
            out
        }
        Sound::AmbientNight => {
            // Grilo: pulsos agudos espaçados.
            let mut out = s.buffer(0.9);
            for i in 0..6 {
                s.tone(&mut out, i as f32 * 0.14, 0.07, 4200.0, 4200.0, 0.10, 40.0);
            }
            out
        }
        Sound::MobPassive => {
            let mut out = s.buffer(0.35);
            s.tone(&mut out, 0.0, 0.32, 340.0, 260.0, 0.34, 9.0);
            s.noise_burst(&mut out, 0.0, 0.18, 0.18, 0.14, 16.0);
            out
        }
        Sound::MobHostile => {
            let mut out = s.buffer(0.55);
            s.tone(&mut out, 0.0, 0.52, 130.0, 85.0, 0.44, 6.0);
            s.noise_burst(&mut out, 0.0, 0.45, 0.08, 0.30, 7.0);
            out
        }
        Sound::MobAmbient(voice) => {
            // Procedural por espécie: altura/duração distintas
            // como aproximação (o som de verdade vem do pacote
            // externo, espécie a espécie, quando ele existe).
            let (from, to, secs) = match voice {
                MobVoice::Cow => (165.0, 105.0, 0.69),
                MobVoice::Chicken => (710.0, 495.0, 0.28),
                MobVoice::Squid|MobVoice::GlowSquid=>(180.,120.,0.2),
                MobVoice::Allay=>(880.,660.,0.35),
                MobVoice::Axolotl=>(520.,380.,0.25),
                MobVoice::Goat=>(440.,330.,0.5),
                MobVoice::Fox=>(760.,520.,0.3),
                MobVoice::PolarBear=>(170.,115.,0.6),
                MobVoice::Panda=>(320.,240.,0.4),
                MobVoice::Hoglin=>(200.,140.,0.5),
                MobVoice::Zoglin=>(150.,100.,0.55),
                MobVoice::Strider=>(480.,360.,0.35),
                MobVoice::Ravager=>(120.,80.,0.7),
                MobVoice::Pig => (340.0, 260.0, 0.35),
                MobVoice::Sheep => (520.0, 430.0, 0.45),
                MobVoice::Rabbit => (900.0, 700.0, 0.22),
                MobVoice::Wolf => (180.0,130.0,0.3),
                MobVoice::Armadillo=>(140.,65.,0.15),
                MobVoice::Witch | MobVoice::Husk | MobVoice::Stray => return Vec::new(),
                MobVoice::Villager => (220.0, 180.0, 0.40),
                MobVoice::IronGolem => (90.0, 70.0, 0.50),
                MobVoice::Zombie => (130.0, 85.0, 0.55),
                MobVoice::Spider => (700.0, 500.0, 0.30),
                MobVoice::Enderman => (180.0, 320.0, 0.60),
                MobVoice::Blaze => (420.0, 300.0, 0.50),
                MobVoice::Ghast => (620.0, 380.0, 0.80),
                MobVoice::WitherSkeleton => (260.0, 190.0, 0.40),
                MobVoice::Skeleton => (480.0, 360.0, 0.26),
                MobVoice::Creeper => (175.0, 90.0, 0.30),
                MobVoice::ZombifiedPiglin => (200.0, 140.0, 0.45),
                MobVoice::Piglin => (260.0, 190.0, 0.40),
                MobVoice::PiglinBrute => (150.0, 105.0, 0.55),
            };
            let mut out = s.buffer(secs);
            let gain = if voice.hostile_timbre() { 0.44 } else { 0.34 };
            s.tone(&mut out, 0.0, secs * 0.95, from, to, gain, 7.0);
            s.noise_burst(&mut out, 0.0, secs * 0.7, 0.12, 0.18, 9.0);
            out
        }
        Sound::Portal => {
            // Varredura etérea subindo e descendo, com brilho agudo.
            let mut out = s.buffer(1.6);
            s.tone(&mut out, 0.0, 1.5, 220.0, 660.0, 0.30, 2.2);
            s.tone(&mut out, 0.1, 1.4, 440.0, 990.0, 0.16, 2.6);
            s.noise_burst(&mut out, 0.0, 1.5, 0.06, 0.20, 2.4);
            out
        }
        Sound::Boss => {
            let mut out = s.buffer(1.8);
            s.tone(&mut out, 0.0, 1.7, 82.0, 55.0, 0.60, 2.4);
            s.tone(&mut out, 0.0, 1.7, 123.0, 82.0, 0.30, 2.8);
            s.noise_burst(&mut out, 0.0, 1.6, 0.05, 0.42, 2.6);
            out
        }
        Sound::ShieldBlock | Sound::ShieldBreak => {
            let broke = sound == Sound::ShieldBreak;
            let mut out = s.buffer(if broke { 0.28 } else { 0.14 });
            s.tone(&mut out, 0.0, 0.09, 260.0, 135.0, 0.38, 5.0);
            s.noise_burst(&mut out, 0.004, if broke { 0.23 } else { 0.10 }, 0.40, 0.62, 4.2);
            out
        }
        Sound::BowShoot => {
            let mut out = s.buffer(0.17);
            s.tone(&mut out, 0.0, 0.14, 515.0, 180.0, 0.20, 2.4);
            s.noise_burst(&mut out, 0.0, 0.12, 0.55, 0.34, 2.2);
            out
        }
        Sound::CreeperFuse => {
            let mut out = s.buffer(0.7);
            s.noise_burst(&mut out, 0.0, 0.67, 0.76, 0.39, 1.0);
            s.tone(&mut out, 0.0, 0.13, 430.0, 320.0, 0.12, 2.0);
            out
        }
        Sound::Explosion => {
            let mut out = s.buffer(1.4);
            s.noise_burst(&mut out, 0.0, 1.3, 0.10, 1.0, 3.4);
            s.tone(&mut out, 0.0, 0.8, 90.0, 40.0, 0.55, 4.0);
            out
        }
    };
    normalize(&mut out, 0.92);
    out
}

fn fade_edges(out: &mut [f32], rate: f32, seconds: f32) {
    let n = ((seconds * rate) as usize).min(out.len() / 2);
    for i in 0..n {
        let f = i as f32 / n.max(1) as f32;
        out[i] *= f;
        let last = out.len() - 1 - i;
        out[last] *= f;
    }
}

/// Chuva em loop: ruído filtrado de 2 s com crossfade nas pontas para
/// repetir sem clique. O ganho é controlado fora (intensidade do clima).
pub fn synth_rain_loop(sample_rate: u32, seed: u64) -> Vec<f32> {
    let mut s = Synth::new(sample_rate, seed);
    let len = (2.0 * s.rate) as usize;
    let fade = (0.25 * s.rate) as usize;
    // Gera um trecho extra do tamanho do crossfade e mistura ele no
    // começo: assim a última amostra continua naturalmente na primeira
    // quando o loop repete (sem clique).
    let mut gen = vec![0.0f32; len + fade];
    let mut lp = 0.0f32;
    let mut hp = 0.0f32;
    for slot in gen.iter_mut() {
        let white = s.rng.next_bipolar();
        lp += 0.28 * (white - lp);
        hp += 0.02 * (lp - hp);
        *slot = (lp - hp) * 0.85;
    }
    let mut out = gen[..len].to_vec();
    for i in 0..fade {
        let f = i as f32 / fade as f32;
        out[i] = gen[i] * f + gen[len + i] * (1.0 - f);
    }
    normalize(&mut out, 0.80);
    out
}

/// Chuva no teto (v11): mesmo ruído da direta, muito mais grave
/// (passa-baixas forte) com batidas esparsas — é o som de estar sob
/// beiral/casa, distinto do céu aberto. Procedural; o pacote externo
/// continua valendo para a chuva direta.
pub fn synth_roof_rain_loop(sample_rate: u32, seed: u64) -> Vec<f32> {
    let mut s = Synth::new(sample_rate, seed);
    let len = (2.0 * s.rate) as usize;
    let fade = (0.25 * s.rate) as usize;
    let mut gen = vec![0.0f32; len + fade];
    let mut lp = 0.0f32;
    let mut patter = 0.0f32;
    for slot in gen.iter_mut() {
        let white = s.rng.next_bipolar();
        lp += 0.045 * (white - lp);
        if s.rng.next_unit() < 0.00035 {
            patter = 0.5 + s.rng.next_unit() * 0.5;
        }
        patter *= 0.9992;
        *slot = lp * 1.6 + patter * lp * 2.2;
    }
    let mut out = gen[..len].to_vec();
    for i in 0..fade {
        let f = i as f32 / fade as f32;
        out[i] = gen[i] * f + gen[len + i] * (1.0 - f);
    }
    normalize(&mut out, 0.72);
    out
}

/// Vento contínuo (v11): ruído grave com amplitude respirando devagar
/// (rajadas), loop de 4 s com crossfade. O ganho vem do campo
/// ambiental e do abrigo — dentro de casa ele quase some.
pub fn synth_wind_loop(sample_rate: u32, seed: u64) -> Vec<f32> {
    let mut s = Synth::new(sample_rate, seed);
    let len = (4.0 * s.rate) as usize;
    let fade = (0.5 * s.rate) as usize;
    let mut gen = vec![0.0f32; len + fade];
    let mut lp = 0.0f32;
    let mut lp2 = 0.0f32;
    for (i, slot) in gen.iter_mut().enumerate() {
        let white = s.rng.next_bipolar();
        lp += 0.08 * (white - lp);
        lp2 += 0.012 * (lp - lp2);
        let t = i as f32 / s.rate;
        let gust = 0.55 + 0.45 * (t * 0.9).sin() * (t * 0.37 + 1.3).sin();
        *slot = (lp - lp2) * gust * 1.4;
    }
    let mut out = gen[..len].to_vec();
    for i in 0..fade {
        let f = i as f32 / fade as f32;
        out[i] = gen[i] * f + gen[len + i] * (1.0 - f);
    }
    normalize(&mut out, 0.66);
    out
}

/// Música ambiente procedural contida: progressão calma de 4 acordes
/// (Lá menor 7 → Fá maior 7 → Dó maior 7 → Sol 6), pad senoidal lento
/// e notas esparsas da pentatônica, 16 s em loop com fade. Volume
/// baixo por desenho; desligada por padrão até o David ouvir e aprovar.
pub fn synth_music_loop(sample_rate: u32, seed: u64) -> Vec<f32> {
    let mut s = Synth::new(sample_rate, seed);
    s.pitch = 1.0; // música não desafina com a variação dos efeitos
    let chord_secs = 4.0f32;
    let mut out = s.buffer(chord_secs * 4.0);
    // Frequências dos acordes (fundamental + terças/quintas/sétimas).
    let chords: [[f32; 4]; 4] = [
        [110.00, 130.81, 164.81, 196.00], // Am7
        [87.31, 110.00, 130.81, 164.81],  // Fmaj7
        [130.81, 164.81, 196.00, 246.94], // Cmaj7
        [98.00, 123.47, 146.83, 164.81],  // G6
    ];
    for (ci, chord) in chords.iter().enumerate() {
        let start = ci as f32 * chord_secs;
        for (ni, freq) in chord.iter().enumerate() {
            // Pad: ataque e queda lentos (envelope triangular suave).
            let start_i = (start * s.rate) as usize;
            let len = (chord_secs * s.rate) as usize;
            let mut phase = ni as f32 * 1.7;
            for i in 0..len {
                let Some(slot) = out.get_mut(start_i + i) else { break };
                let t = i as f32 / s.rate;
                let env = (t / chord_secs * std::f32::consts::PI).sin().powi(2);
                phase += std::f32::consts::TAU * freq / s.rate;
                *slot += (phase.sin() + 0.18 * (phase * 2.0).sin()) * 0.11 * env;
            }
        }
        // Uma ou duas notas esparsas por acorde (pentatônica de Lá menor).
        let scale = [440.0, 523.25, 587.33, 659.25, 783.99];
        for k in 0..2 {
            if s.rng.next_unit() < 0.35 {
                continue; // silêncio também é música; sem loop irritante
            }
            let note = scale[(s.rng.next_u64() as usize) % scale.len()];
            let at = start + 0.6 + k as f32 * 1.7 + s.rng.next_unit() * 0.5;
            s.tone(&mut out, at, 1.6, note, note, 0.10, 2.4);
        }
    }
    fade_edges(&mut out, s.rate, 0.6);
    normalize(&mut out, 0.62);
    out
}

// ---------------------------------------------------------------------
// Mixer puro: vozes, limite, pan, atenuação, soft-clip
// ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VoiceKind {
    Effect,
    Rain,
    /// Chuva no teto/beiral (v11): loop grave separado da direta.
    RoofRain,
    /// Vento contínuo (v11): loop lento modulado pelo campo.
    Wind,
    Music,
}

struct Voice {
    samples: Vec<f32>,
    pos: usize,
    gain: f32,
    /// Ganho alvo para vozes contínuas (chuva/música suavizam).
    target_gain: f32,
    /// -1 esquerda, 0 centro, 1 direita.
    pan: f32,
    looped: bool,
    kind: VoiceKind,
    age: u64,
}

/// Âncora estável de uma faixa de disco; mundos e posições distintas
/// não interferem. O App ainda precisa vincular ao jukebox real.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct RecordKey{
    pub dimension:crate::dimension::Dimension,
    pub at:crate::math::IVec3,
}
struct RecordVoice{
    key:RecordKey,
    stream:crate::music_stream::MusicStream,
    gain:[f32;2],
    frames:u64,
}
pub const MAX_LOCAL_RECORDS:usize=4;
fn safe_record_gain(gain:[f32;2])->[f32;2]{
    gain.map(|v|if v.is_finite(){v.clamp(0.,1.)}else{0.})
}
pub struct Mixer {
    records:Vec<RecordVoice>,
    records_paused:bool,
    voices: Vec<Voice>,
    next_age: u64,
    pub sample_rate: u32,
    local_music: Option<crate::music_stream::MusicStream>,
    local_music_gain: f32,
}

impl Mixer {
    pub fn new(sample_rate: u32) -> Self {
        Self { records:Vec::new(), records_paused:false, voices: Vec::new(), next_age: 0, sample_rate, local_music:None, local_music_gain:0. }
    }

    pub fn active_voices(&self) -> usize {
        self.voices.len()
    }

    /// Já existe a voz contínua (chuva/música)? Quem chama usa para
    /// não ressintetizar/redecodificar o loop a cada ajuste de ganho.
    pub fn has_loop(&self, rain: bool) -> bool {
        let kind = if rain { VoiceKind::Rain } else { VoiceKind::Music };
        self.has_loop_kind(kind)
    }

    fn has_loop_kind(&self, kind: VoiceKind) -> bool {
        self.voices.iter().any(|v| v.kind == kind)
    }

    /// Adiciona uma voz respeitando o teto: cheio, rouba a voz de
    /// efeito mais antiga/quieta (chuva e música nunca são roubadas).
    pub fn play(&mut self, samples: Vec<f32>, gain: f32, pan: f32) {
        if samples.is_empty() || gain <= 0.001 {
            return;
        }
        if self.voices.len() >= MAX_VOICES {
            let victim = self
                .voices
                .iter()
                .enumerate()
                .filter(|(_, v)| v.kind == VoiceKind::Effect)
                .min_by(|(_, a), (_, b)| {
                    (a.gain, a.age).partial_cmp(&(b.gain, b.age)).unwrap()
                })
                .map(|(i, _)| i);
            match victim {
                Some(i) => {
                    self.voices.remove(i);
                }
                None => return,
            }
        }
        self.next_age += 1;
        self.voices.push(Voice {
            samples,
            pos: 0,
            gain,
            target_gain: gain,
            pan: pan.clamp(-1.0, 1.0),
            looped: false,
            kind: VoiceKind::Effect,
            age: self.next_age,
        });
    }

    /// Voz contínua em loop (chuva/música): cria se não existe, senão
    /// só ajusta o ganho alvo. Ganho 0 mantém a voz viva em silêncio
    /// por um tempo (suavização), sem custo relevante.
    pub fn set_loop(&mut self, rain: bool, samples: Vec<f32>, gain: f32) {
        let kind = if rain { VoiceKind::Rain } else { VoiceKind::Music };
        self.set_loop_kind(kind, samples, gain);
    }

    fn set_loop_kind(&mut self, kind: VoiceKind, samples: Vec<f32>, gain: f32) {
        if let Some(voice) = self.voices.iter_mut().find(|v| v.kind == kind) {
            voice.target_gain = gain;
            return;
        }
        if gain <= 0.001 || samples.is_empty() {
            return;
        }
        self.next_age += 1;
        self.voices.push(Voice {
            samples,
            pos: 0,
            gain: 0.0,
            target_gain: gain,
            pan: 0.0,
            looped: true,
            kind,
            age: self.next_age,
        });
    }

    /// Música local ocupa o lugar do loop procedural. A stream não
    /// passa pelo pan mono de efeitos, preservando L/R.
    pub fn set_local_music(&mut self,stream:crate::music_stream::MusicStream,gain:f32){
        self.voices.retain(|v|v.kind!=VoiceKind::Music);
        self.local_music=Some(stream);self.local_music_gain=gain;
    }
    pub fn local_music_state(&self)->Option<&crate::music_stream::StreamState>{
        self.local_music.as_ref().map(|m|m.state())
    }
    pub fn local_music_gain(&mut self,gain:f32){self.local_music_gain=gain.clamp(0.,1.);}
    pub fn stop_local_music(&mut self){self.local_music=None;}

    /// Discos têm canais separados da música de fundo e dos efeitos.
    /// Limite explícito da bancada; nunca rouba outro disco em silêncio.
    /// Ganhos L/R vêm do chamador (espacialização Java será auditada).
    pub fn start_record(&mut self,key:RecordKey,stream:crate::music_stream::MusicStream,gain:[f32;2])->bool{
        if let Some(r)=self.records.iter_mut().find(|r|r.key==key){
            *r=RecordVoice{key,stream,gain:safe_record_gain(gain),frames:0};return true;
        }
        if self.records.len()>=MAX_LOCAL_RECORDS{return false;}
        self.records.push(RecordVoice{key,stream,gain:safe_record_gain(gain),frames:0});true
    }
    pub fn record_state(&self,key:RecordKey)->Option<&crate::music_stream::StreamState>{
        self.records.iter().find(|r|r.key==key).map(|r|r.stream.state())
    }
    pub fn record_frames(&self,key:RecordKey)->Option<u64>{
        self.records.iter().find(|r|r.key==key).map(|r|r.frames)
    }
    /// Congelar somente PCM de discos enquanto o relógio World está parado.
    pub fn pause_records(&mut self,paused:bool){self.records_paused=paused;}
    pub fn record_gain(&mut self,key:RecordKey,gain:[f32;2])->bool{
        if let Some(r)=self.records.iter_mut().find(|r|r.key==key){r.gain=safe_record_gain(gain);true}else{false}
    }
    pub fn stop_record(&mut self,key:RecordKey)->bool{
        let n=self.records.len();self.records.retain(|r|r.key!=key);n!=self.records.len()
    }
    pub fn stop_all_records(&mut self){self.records.clear();self.records_paused=false;}

    /// Renderiza `frames` quadros estéreo intercalados (L,R,L,R...).
    /// Soft-clip no fim: a soma nunca passa de 1.0 em módulo.
    pub fn render_stereo(&mut self, out: &mut [f32]) {
        for slot in out.iter_mut() {
            *slot = 0.0;
        }
        let frames = out.len() / 2;
        // Suavização de ganho das vozes contínuas (~0,25 s até o alvo).
        let smooth = 1.0 - (-4.0 / self.sample_rate as f32).exp();
        for voice in self.voices.iter_mut() {
            if voice.kind != VoiceKind::Effect {
                voice.gain += (voice.target_gain - voice.gain) * smooth * frames as f32;
                if (voice.target_gain - voice.gain).abs() < 0.001 {
                    voice.gain = voice.target_gain;
                }
            }
            // Pan de potência constante aproximado.
            let left = ((1.0 - voice.pan) * 0.5).sqrt();
            let right = ((1.0 + voice.pan) * 0.5).sqrt();
            for frame in 0..frames {
                if voice.pos >= voice.samples.len() {
                    if voice.looped {
                        voice.pos = 0;
                    } else {
                        break;
                    }
                }
                let sample = voice.samples[voice.pos] * voice.gain;
                voice.pos += 1;
                out[frame * 2] += sample * left;
                out[frame * 2 + 1] += sample * right;
            }
        }
        if let Some(music)=self.local_music.as_mut(){
            for frame in out.chunks_exact_mut(2){
                if let Some([l,r])=music.next_frame(){
                    frame[0]+=l*self.local_music_gain;frame[1]+=r*self.local_music_gain;
                }
            }
        }
        if !self.records_paused {for record in &mut self.records {
            for frame in out.chunks_exact_mut(2) {
                if let Some([l,r])=record.stream.next_frame(){
                    frame[0]+=l*record.gain[0];frame[1]+=r*record.gain[1];record.frames+=1;
                }
            }
        }}
        self.voices.retain(|v| {
            v.looped && (v.target_gain > 0.001 || v.gain > 0.001)
                || v.pos < v.samples.len()
        });
        for slot in out.iter_mut() {
            // Soft-clip: x/(1+|x|) * 1.5 limitado a 1 — soma de muitas
            // vozes satura suave em vez de estourar.
            let x = *slot;
            *slot = (x / (1.0 + x.abs()) * 1.5).clamp(-1.0, 1.0);
        }
    }

    /// Avança o mixer sem saída (headless/sem dispositivo), para as
    /// vozes expirarem igual ao caminho com som.
    pub fn advance_silent(&mut self, seconds: f32) {
        let frames = (seconds.clamp(0.0, 0.25) * self.sample_rate as f32) as usize;
        if frames == 0 {
            return;
        }
        let mut scratch = vec![0.0f32; frames * 2];
        self.render_stereo(&mut scratch);
    }
}

/// Atenuação e pan simples por distância/direção: ganho cai com
/// 1/(1+d/8), pan é o produto escalar com o vetor "direita" do ouvinte.
pub fn spatialize(listener: Vec3, right: Vec3, pos: Vec3) -> Option<(f32, f32)> {
    let delta = pos - listener;
    let dist = delta.length();
    if dist > MAX_AUDIBLE_DISTANCE {
        return None;
    }
    let gain = 1.0 / (1.0 + dist / 8.0);
    let pan = if dist > 0.01 {
        (delta * (1.0 / dist)).dot(right).clamp(-1.0, 1.0) * 0.8
    } else {
        0.0
    };
    Some((gain, pan))
}

// ---------------------------------------------------------------------
// Motor: configuração + mixer + saída opcional (cpal no Windows)
// ---------------------------------------------------------------------

pub struct AudioEngine {
    pub config: AudioConfig,
    mixer: Arc<Mutex<Mixer>>,
    sample_rate: u32,
    counter: u64,
    config_path: std::path::PathBuf,
    /// Stream do cpal vivo enquanto o motor existir (só Windows+feature).
    #[cfg(all(feature = "audio", windows))]
    _stream: Option<cpal::Stream>,
    /// Verdadeiro se há dispositivo tocando de verdade.
    pub output_active: bool,
    /// Sons externos locais do David (`soundpack.rs`), se houver
    /// pacote ao lado do executável. Evento sem arquivo no pacote
    /// cai no fallback definido pelo evento (barril: silêncio).
    sound_pack: Option<crate::soundpack::SoundPack>,
    #[cfg(feature="experimental-local-music")]
    local_music_qa: bool,
    #[cfg(test)]
    test_events:Vec<Sound>,
}

impl AudioEngine {
    /// Abre a saída se der; qualquer falha vira silêncio, nunca erro
    /// fatal. `config_path` é onde o volume/mudo persiste.
    pub fn new(config_path: std::path::PathBuf) -> Self {
        crate::diag::set_stage("audio: abrindo saida (falha vira silencio)");
        let config = AudioConfig::load(&config_path);
        let mut engine = Self::with_config(config_path, config);
        // Audio NUNCA derruba o jogo: nem erro de dispositivo/stream,
        // nem panic vindo do backend (WASAPI/cpal). Qualquer falha
        // vira log e o jogo segue sem som.
        let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            engine.open_output();
        }));
        if opened.is_err() {
            crate::diag::warn("audio: panic ao abrir a saida; jogo segue sem som");
            engine.output_active = false;
            #[cfg(all(feature = "audio", windows))]
            {
                engine._stream = None;
            }
        }
        // Sons externos locais: descoberta + índice de nomes (nada
        // é decodificado agora). Depois de abrir a saída, para o
        // cache nascer na taxa do dispositivo. Falha/panic aqui
        // também vira só log: o procedural cobre tudo.
        let rate = engine.sample_rate;
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::soundpack::discover_and_load(rate)
        })) {
            Ok(pack) => engine.sound_pack = pack,
            Err(_) => crate::diag::warn(
                "sons externos: panic ao carregar o pacote; usando audio procedural",
            ),
        }
        #[cfg(feature="experimental-local-music")]
        {engine.local_music_qa=std::env::var("TECHCRAFT_MUSICA_LOCAL_QA").as_deref()==Ok("1");}
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(||engine.apply_music())).is_err(){
            crate::diag::warn("audio: panic ao iniciar música; jogo segue sem música");
        }
        crate::diag::info(&format!(
            "audio: pronto (saida ativa: {}, {} Hz)",
            engine.output_active, engine.sample_rate
        ));
        engine
    }

    /// Motor com mixer/configuração normais, opt-in sem backend nem
    /// descoberta global. As provas de pacotes injetam seus próprios
    /// recursos: não dependem de WASAPI/ALSA ou do dispositivo do host.
    /// O caminho de produção `new` continua abrindo a saída real.
    #[doc(hidden)]
    pub fn without_output_for_qa(config_path: std::path::PathBuf) -> Self {
        let config=AudioConfig::load(&config_path);
        Self::with_config(config_path,config)
    }

    fn with_config(config_path: std::path::PathBuf, config: AudioConfig) -> Self {
        Self {
            config,
            mixer: Arc::new(Mutex::new(Mixer::new(DEFAULT_SAMPLE_RATE))),
            sample_rate: DEFAULT_SAMPLE_RATE,
            counter: 0,
            config_path,
            #[cfg(all(feature = "audio", windows))]
            _stream: None,
            output_active: false,
            sound_pack: None,
            #[cfg(feature="experimental-local-music")]
            local_music_qa:false,
            #[cfg(test)]
            test_events:Vec::new(),
        }
    }

    // Testes de input usam o mixer, nunca inicializam o dispositivo
    // do host ou procuram/configuram arquivos de áudio.
    #[cfg(all(feature = "render",any(test,feature="qa-stonecutter-runtime")))]
    pub(crate) fn silent_for_test() -> Self {
        Self::with_config(std::path::PathBuf::new(), AudioConfig::default())
    }

    #[cfg(all(feature = "audio", windows))]
    fn open_output(&mut self) {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let host = cpal::default_host();
        let Some(device) = host.default_output_device() else {
            crate::diag::warn("audio: nenhum dispositivo de saida; jogo segue sem som");
            return;
        };
        let Ok(supported) = device.default_output_config() else {
            crate::diag::warn("audio: sem configuracao de saida; jogo segue sem som");
            return;
        };
        let channels = supported.channels() as usize;
        let sample_rate = supported.sample_rate().0;
        let config: cpal::StreamConfig = supported.clone().into();
        // O mixer passa a sintetizar na taxa do dispositivo.
        if let Ok(mut mixer) = self.mixer.lock() {
            *mixer = Mixer::new(sample_rate);
        }
        self.sample_rate = sample_rate;
        let mixer = Arc::clone(&self.mixer);
        let err_fn = |err| crate::diag::warn(&format!("audio: erro no stream: {err}; jogo segue"));
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _| fill_output(&mixer, data, channels),
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    let mut buf = vec![0.0f32; data.len()];
                    fill_output(&mixer, &mut buf, channels);
                    for (dst, src) in data.iter_mut().zip(buf) {
                        *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                    }
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    let mut buf = vec![0.0f32; data.len()];
                    fill_output(&mixer, &mut buf, channels);
                    for (dst, src) in data.iter_mut().zip(buf) {
                        *dst = ((src.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32)
                            as u16;
                    }
                },
                err_fn,
                None,
            ),
            other => {
                crate::diag::warn(&format!("audio: formato {other:?} nao suportado; jogo segue sem som"));
                return;
            }
        };
        match stream {
            Ok(stream) => {
                if stream.play().is_ok() {
                    self._stream = Some(stream);
                    self.output_active = true;
                    crate::diag::info(&format!(
                        "audio: saida aberta ({sample_rate} Hz, {channels} canais). M mudo, [ ] volume, N musica."
                    ));
                } else {
                    crate::diag::warn("audio: stream nao tocou; jogo segue sem som");
                }
            }
            Err(err) => {
                crate::diag::warn(&format!("audio: nao abriu a saida ({err}); jogo segue sem som"));
            }
        }
    }

    #[cfg(not(all(feature = "audio", windows)))]
    fn open_output(&mut self) {
        // Sem feature `audio` (ou fora do Windows): silêncio por desenho,
        // sem exigir ALSA/headers nesta VM. O pacote Windows compila
        // com `--features render,audio` e aí o som é de verdade.
        self.output_active = false;
    }

    fn next_seed(&mut self) -> u64 {
        self.counter = self.counter.wrapping_add(1);
        self.counter.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    /// Toca um som "na cara" do jogador (UI, comer, dano, XP...).
    pub(crate) fn snort(&mut self, distance:f32){
        let gain=(1.-distance/16.).max(0.)*self.config.sfx_gain();
        if gain<0.001{return}
        let mut s=Synth::new(self.sample_rate,self.next_seed());
        let mut samples=s.buffer(1.1);
        for start in [0.,0.44,0.88]{
            s.noise_burst(&mut samples,start,0.18,0.24,0.58,12.);
            s.tone(&mut samples,start,0.13,106.,167.,0.11,16.);
        }
        if let Ok(mut mixer)=self.mixer.lock(){mixer.play(samples,gain,0.);}
    }
    pub fn play(&mut self, sound: Sound, gain: f32) {
        self.play_panned(sound, gain, 0.0);
    }

    pub fn play_panned(&mut self, sound: Sound, gain: f32, pan: f32) {
        let total = gain * self.config.sfx_gain();
        if total <= 0.001 {
            return;
        }
        #[cfg(test)] {
            if self.test_events.len()==64{self.test_events.remove(0);}
            self.test_events.push(sound);
        }
        let seed = self.next_seed();
        // Som externo do David se o pacote tiver o evento; senão
        // (ou arquivo quebrado) o fallback definido pelo evento.
        // Volume/mudo/pan/atenuação são os mesmos nos dois caminhos.
        let external = self
            .sound_pack
            .as_mut()
            .and_then(|pack| pack.samples_for(sound, seed));
        let (samples, total) = match external {
            Some((samples, factor)) => (samples, total * factor),
            None => (synth(sound, self.sample_rate, seed), total),
        };
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.play(samples, total, pan);
        }
    }

    /// Toca um som numa posição do mundo, com atenuação e pan.
    pub fn play_at(&mut self, sound: Sound, listener: Vec3, right: Vec3, pos: Vec3) {
        if let Some((gain, pan)) = spatialize(listener, right, pos) {
            self.play_panned(sound, gain, pan);
        }
    }

    /// Chuva contínua: `level` 0.0..=1.0 (intensidade do clima).
    /// Loop externo (`ambient/weather/rain`) se o pacote tiver,
    /// senão o ruído procedural. A voz já viva só ajusta o ganho:
    /// nada é ressintetizado/redecodificado a cada quadro.
    pub fn set_rain(&mut self, level: f32) {
        let gain = level.clamp(0.0, 1.0) * 0.5 * self.config.sfx_gain();
        let needs_samples = gain > 0.001
            && self
                .mixer
                .lock()
                .map(|mixer| !mixer.has_loop(true))
                .unwrap_or(false);
        if needs_samples {
            let external = self
                .sound_pack
                .as_mut()
                .and_then(|pack| pack.rain_samples(0xC40A_1234));
            let samples =
                external.unwrap_or_else(|| synth_rain_loop(self.sample_rate, 0xC40A_1234));
            if let Ok(mut mixer) = self.mixer.lock() {
                mixer.set_loop(true, samples, gain);
            }
        } else if let Ok(mut mixer) = self.mixer.lock() {
            mixer.set_loop(true, Vec::new(), gain);
        }
    }

    /// Ambience v11: três loops contínuos com ganhos independentes —
    /// chuva direta (céu aberto), chuva no teto (abrigo) e vento.
    /// A mistura vem do campo ambiental + sondas de abrigo; aqui só
    /// ajusta ganhos, sintetizando cada loop uma única vez.
    pub fn set_ambience(&mut self, direct: f32, roof: f32, wind: f32) {
        self.set_rain(direct);
        let sfx = self.config.sfx_gain();
        for (kind, level, seed, synth_fn) in [
            (VoiceKind::RoofRain, roof, 0x7E70_1234u64, synth_roof_rain_loop as fn(u32, u64) -> Vec<f32>),
            (VoiceKind::Wind, wind, 0x9E47_0u64, synth_wind_loop as fn(u32, u64) -> Vec<f32>),
        ] {
            let gain = level.clamp(0.0, 1.0) * 0.5 * sfx;
            let needs = gain > 0.001
                && self.mixer.lock().map(|m| !m.has_loop_kind(kind)).unwrap_or(false);
            let samples = if needs { synth_fn(self.sample_rate, seed) } else { Vec::new() };
            if let Ok(mut mixer) = self.mixer.lock() {
                mixer.set_loop_kind(kind, samples, gain);
            }
        }
    }

    /// Anexa um pacote de sons externos já carregado (a abertura
    /// usa a descoberta automática; isto é para teste/ferramenta).
    pub fn attach_sound_pack(&mut self, pack: crate::soundpack::SoundPack) {
        self.sound_pack = Some(pack);
    }

    /// De onde vieram os sons externos, se houver pacote.
    pub fn sound_pack_source(&self) -> Option<&str> {
        self.sound_pack.as_ref().map(|pack| pack.source())
    }

    /// Transporte de disco local para o futuro App jukebox; nenhum
    /// som procedural ou de outro item substitui disco ausente.
    pub fn play_local_record(&mut self,key:RecordKey,event:&str,fallback_indexed:Option<&str>,gain:[f32;2])->Option<String>{
        self.play_local_record_from(key,event,fallback_indexed,gain,0)
    }
    pub fn play_local_record_from(&mut self,key:RecordKey,event:&str,fallback_indexed:Option<&str>,gain:[f32;2],start_frame:u64)->Option<String>{
        let(name,stream)=self.sound_pack.as_ref()?.stream_local_event_from(event,fallback_indexed,self.counter,start_frame)?;
        self.mixer.lock().ok()?.start_record(key,stream,gain).then_some(name)
    }
    pub fn stop_local_record(&mut self,key:RecordKey)->bool{
        self.mixer.lock().map(|mut m|m.stop_record(key)).unwrap_or(false)
    }
    pub fn set_local_record_gain(&mut self,key:RecordKey,gain:[f32;2])->bool{
        self.mixer.lock().map(|mut m|m.record_gain(key,gain)).unwrap_or(false)
    }
    #[cfg(feature="experimental-jukebox-audio")]
    pub(crate) fn set_local_record_gain_state(&mut self,key:RecordKey,gain:[f32;2])->Option<crate::music_stream::StreamState>{
        let mut mixer=self.mixer.lock().ok()?;
        mixer.record_gain(key,gain).then(||mixer.record_state(key).cloned()).flatten()
    }
    pub fn pause_local_records(&mut self,paused:bool){
        if let Ok(mut m)=self.mixer.lock(){m.pause_records(paused);}
    }
    #[cfg(all(test,feature="render"))]
    pub(crate) fn local_record_frames_for_test(&self,key:RecordKey)->Option<u64>{
        self.mixer.lock().ok()?.record_frames(key)
    }
    pub fn stop_all_local_records(&mut self){
        if let Ok(mut m)=self.mixer.lock(){m.stop_all_records();}
    }

    /// Vozes tocando agora (diagnóstico/teste).
    #[cfg(test)]
    pub(crate) fn drain_test_events(&mut self)->Vec<Sound>{std::mem::take(&mut self.test_events)}

    pub fn active_voices(&self) -> usize {
        self.mixer.lock().map(|mixer| mixer.active_voices()).unwrap_or(0)
    }

    fn apply_music(&mut self) {
        let gain = self.config.music_gain() * 0.8;
        #[cfg(feature="experimental-local-music")]
        if self.local_music_qa{
            if let Ok(mut m)=self.mixer.lock(){
                if m.local_music_state().is_some(){m.local_music_gain(gain);return;}
                if gain<=0.001{return;}
            }
            if let Some((name,stream))=self.sound_pack.as_ref().and_then(|p|p.local_music(self.counter)){
                crate::diag::info(&format!("QA música original local: {name}"));
                if let Ok(mut m)=self.mixer.lock(){m.set_local_music(stream,gain);}
                return;
            }
            crate::diag::warn("QA música: faixa local ausente; usando procedural");
        }
        // Não sintetizar sob o lock do callback nem a cada mudança de
        // volume. O estado antigo do loop e a síntese são idênticos.
        let needs=gain>0.001&&self.mixer.lock().map(|m|!m.has_loop(false)).unwrap_or(false);
        let samples=if needs{synth_music_loop(self.sample_rate,0x5151_C0DE)}else{Vec::new()};
        if let Ok(mut m)=self.mixer.lock(){m.set_loop(false,samples,gain);}
    }

    /// Troca a configuração inteira de uma vez (tela de configurações
    /// da casca): limita os volumes, persiste no `config_path` e
    /// reaplica a música com o ganho novo. Valor não-finito (NaN/inf)
    /// vira o padrão daquele campo, nunca envenena o mixer.
    pub fn apply_config(&mut self, config: AudioConfig) {
        let padrao = AudioConfig::default();
        let mut config = config;
        if !config.master_volume.is_finite() {
            config.master_volume = padrao.master_volume;
        }
        if !config.sfx_volume.is_finite() {
            config.sfx_volume = padrao.sfx_volume;
        }
        if !config.music_volume.is_finite() {
            config.music_volume = padrao.music_volume;
        }
        self.config = config.clamped();
        self.config.save(&self.config_path);
        self.apply_music();
    }

    pub fn toggle_muted(&mut self) {
        self.config.muted = !self.config.muted;
        self.config.save(&self.config_path);
        self.apply_music();
        println!(
            "Audio: {} (volume {:.0}%)",
            if self.config.muted { "mudo" } else { "com som" },
            self.config.master_volume * 100.0
        );
    }

    pub fn adjust_volume(&mut self, delta: f32) {
        self.config.master_volume =
            (self.config.master_volume + delta).clamp(0.0, 1.0);
        if delta > 0.0 {
            self.config.muted = false;
        }
        self.config.save(&self.config_path);
        self.apply_music();
        println!("Audio: volume {:.0}%", self.config.master_volume * 100.0);
    }

    pub fn toggle_music(&mut self) {
        self.config.music_enabled = !self.config.music_enabled;
        self.config.save(&self.config_path);
        self.apply_music();
        println!(
            "Audio: musica ambiente {}",
            if self.config.music_enabled { "ligada" } else { "desligada" }
        );
    }

    /// Sem dispositivo, avança o mixer no silêncio para as vozes
    /// expirarem; com dispositivo, o callback do cpal faz isso.
    pub fn update(&mut self, dt: f32) {
        if !self.output_active {
            if let Ok(mut mixer) = self.mixer.lock() {
                mixer.advance_silent(dt);
            }
        }
    }
}

#[cfg(all(feature = "audio", windows))]
fn fill_output(mixer: &Arc<Mutex<Mixer>>, data: &mut [f32], channels: usize) {
    // Callback de audio nunca pode panicar (derrubaria o processo):
    // qualquer problema vira silencio neste buffer.
    let channels = channels.max(1);
    let frames = data.len() / channels;
    let mut stereo = vec![0.0f32; frames * 2];
    let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Lock envenenado por panic anterior: recupera em vez de calar
        // para sempre ou panicar de novo.
        let mut guard = match mixer.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.render_stereo(&mut stereo);
    }));
    if rendered.is_err() {
        stereo.iter_mut().for_each(|s| *s = 0.0);
    }
    for frame in 0..frames {
        let (left, right) = (stereo[frame * 2], stereo[frame * 2 + 1]);
        for ch in 0..channels {
            data[frame * channels + ch] = match ch {
                0 => left,
                1 => right,
                _ => (left + right) * 0.5,
            };
        }
    }
}
