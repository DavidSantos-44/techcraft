//! Sons externos locais (pedido do David, 2026-12-12), no mesmo
//! espírito das texturas externas (`texpack.rs`).
//!
//! Regra dura: nenhum som de terceiros é embutido nem distribuído
//! com o jogo. Este módulo só lê, em tempo de execução, arquivos
//! `.ogg` que o próprio David colocou ao lado do executável, a
//! partir da instalação dele. Sem esses arquivos — ou para qualquer
//! evento que o pacote não tenha — o jogo usa exatamente a síntese
//! procedural de `audio.rs`, como antes.
//!
//! De onde os sons podem vir (ao lado do executável e depois na
//! pasta atual; a ordem abaixo só desempata cobertura igual —
//! quem ganha é o candidato que cobre mais eventos, para um
//! pacote parcial não calar a pasta `assets` completa):
//! 1. `sons-minecraft.zip` — zip com a árvore `sounds/…` (ou
//!    `assets/minecraft/sounds/…` / `minecraft/sounds/…`);
//! 2. `sons-minecraft/` — a mesma árvore em pasta;
//! 3. `sounds.zip` / 4. `sounds/` — idem, nome direto;
//! 5. `assets/` — a pasta `assets` da instalação do Minecraft
//!    dele, copiada inteira: os sons moram em `objects/xx/<hash>`
//!    e quem diz qual hash é qual som é `indexes/*.json`
//!    (`minecraft/sounds/…` → hash). É o jeito mais direto: copiar
//!    a pasta `assets` da instalação para o lado do executável.
//!    Essa mesma pasta pode servir às texturas ao mesmo tempo
//!    (`assets/minecraft/textures/…`): os dois carregadores leem
//!    partes diferentes e coexistem. Uma pasta `assets` só com
//!    texturas (sem sons) não bloqueia os nomes seguintes.
//!
//! A variável de ambiente `SONS_MINECRAFT` pode apontar outro
//! caminho (pasta ou zip), ou `nenhum`/`off` para desligar mesmo
//! com arquivo ao lado do executável. No Windows, a descoberta também
//! tenta `%APPDATA%\.minecraft\assets` da instalação Java, direto no
//! local original e somente se houver `indexes/` e `objects/`.
//!
//! Dentro de pasta/zip os layouts aceitos são
//! `assets/minecraft/sounds/…`, `minecraft/sounds/…` e `sounds/…`,
//! na raiz ou com uma pasta extra por cima, e também a árvore solta
//! (`dig/stone1.ogg` direto, quando a pasta apontada já é a
//! `sounds/`). Um `sounds.json` (`assets/minecraft/sounds.json`)
//! presente no pacote é respeitado: evento do jogo → evento
//! vanilla → arquivos que o `sounds.json` mandar, com volume/pitch
//! dele; sem `sounds.json` (ou sem o evento nele), vale o
//! mapeamento fixo de arquivos deste módulo (auditado contra os
//! arquivos reais do vanilla 1.21.1, inclusive voz por espécie
//! de mob), com variante numerada sorteada (`stone1`…`stone4`) e
//! variação leve de pitch/volume, como no vanilla. A pasta
//! `assets` da instalação normalmente não traz `sounds.json`
//! (ele mora no jar do cliente), então nela mandam os troncos.
//!
//! Índices da instalação (pasta ou zip da pasta): TODOS os
//! `indexes/*.json` são avaliados pela cobertura real de eventos
//! com os `objects/` presentes; o de maior cobertura é o
//! primário e os demais só completam os buracos dele — índice
//! novo parcial (versão não baixada por inteiro) não cala mais
//! o antigo completo. O `jogo.log` registra a avaliação de cada
//! índice e quais eventos ficaram procedurais e por quê.
//!
//! Decodificação: `lewton` (Vorbis puro em Rust), sob demanda na
//! primeira vez que cada arquivo toca, com cache das amostras mono
//! já reamostradas para a taxa do mixer. Nada é decodificado na
//! abertura (só o índice de nomes), e música nunca vem daqui —
//! continua a procedural de `audio.rs`. Arquivo quebrado, índice
//! inválido ou zip estranho viram aviso no `jogo.log` + fallback
//! procedural daquele som: som externo nunca derruba o jogo.
//!
//! O leitor ZIP e o inflate são reusados de `texpack.rs` (funções
//! públicas dele); o parser JSON (índice da instalação e
//! `sounds.json`) é mínimo e próprio, sem crate nova.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::audio::{Material, MobVoice, Sound};

/// Nomes procurados ao lado do executável (e na pasta atual).
/// A ordem é só desempate: `load_first` fica com o candidato de
/// maior cobertura de eventos. `assets` por último de propósito:
/// é o nome genérico que também serve às texturas, então um
/// pacote explícito completo ganha dele no empate — mas um
/// parcial não cala mais a `assets` completa.
pub const PACK_NAMES: [&str; 5] = [
    "sons-minecraft.zip",
    "sons-minecraft",
    "sounds.zip",
    "sounds",
    "assets",
];

/// Teto de um `.ogg` individual (trovão/explosão são curtos; música
/// não entra aqui). Acima disso é arquivo errado, não efeito.
const MAX_OGG_BYTES: usize = 32 * 1024 * 1024;
/// Teto de duração decodificada (segundos na taxa nativa).
const MAX_OGG_SECONDS: usize = 60;
/// Variantes numeradas procuradas por tronco (`stone1`…`stone16`).
const MAX_VARIANT: u32 = 16;

// ---------------------------------------------------------------------
// Descoberta
// ---------------------------------------------------------------------

/// Candidatos em ordem de tentativa, a partir da env (testável sem
/// depender do processo): `nenhum`/`off`/vazio desliga tudo;
/// caminho explícito vem primeiro (e a descoberta normal continua
/// depois dele, para um caminho errado na env não calar um pacote
/// válido ao lado do executável); sem env, só a descoberta.
pub fn candidate_paths(env: Option<&str>, dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(value) = env {
        let value = value.trim();
        if matches!(value.to_ascii_lowercase().as_str(), "" | "nenhum" | "off") {
            return Vec::new();
        }
        candidates.push(PathBuf::from(value));
    }
    for dir in dirs {
        for name in PACK_NAMES {
            let candidate = dir.join(name);
            if candidate.exists() && !candidates.contains(&candidate) {
                candidates.push(candidate);
            }
        }
    }
    candidates
}

/// Acrescenta os objetos das instalações locais conhecidas, inclusive
/// MINECRAFT_HOME e a raiz do jar escolhido. Não muda o desempate
/// dos pacotes explícitos, nem carrega áudio antes de requisitado.
fn append_java_assets(candidates:&mut Vec<PathBuf>,pin:Option<&Path>,roots:&[PathBuf]){
    let mut roots=roots.to_vec();
    if let Some(root)=pin.and_then(crate::texpack::java_root_for_pin){
        roots.retain(|p|p!=&root);roots.insert(0,root);
    }
    for root in roots{
        if !root.is_absolute(){continue;}
        let assets=root.join("assets");
        if assets.join("indexes").is_dir()&&assets.join("objects").is_dir()&&!candidates.contains(&assets){
            candidates.push(assets);
        }
    }
}
/// Descoberta real: env `SONS_MINECRAFT`, pasta do executável,
/// pasta atual e instalação Java padrão no Windows.
pub fn discover_candidates() -> Vec<PathBuf> {
    let env = std::env::var("SONS_MINECRAFT").ok();
    if let Some(value) = &env {
        if matches!(value.trim().to_ascii_lowercase().as_str(), "" | "nenhum" | "off") {
            crate::diag::info(
                "sons externos: desligados via SONS_MINECRAFT; usando audio procedural",
            );
            return Vec::new();
        }
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(dir) = crate::diag::exe_dir() {
        dirs.push(dir);
    }
    if let Ok(cwd) = std::env::current_dir() {
        if !dirs.contains(&cwd) {
            dirs.push(cwd);
        }
    }
    let mut candidates = candidate_paths(env.as_deref(), &dirs);
    let pin=crate::texpack::java_data_reference();
    append_java_assets(&mut candidates,pin.as_deref(),&crate::texpack::java_roots());
    if candidates.is_empty(){crate::diag::warn("toca-discos: pasta original assets/indexes + assets/objects nao encontrada; configure MINECRAFT_HOME para a instalacao Java ou SONS_MINECRAFT para a pasta assets");}
    candidates
}

/// Avalia TODOS os candidatos e fica com o de maior cobertura
/// real de eventos (empate: mais arquivos, depois a ordem de
/// prioridade dos nomes). Antes era o primeiro com >0 sons: um
/// pacote parcial esquecido ao lado do exe (ex. `sons-minecraft`
/// com meia dúzia de arquivos) calava a pasta `assets` completa
/// e metade dos sons "não mudava" sem explicação no log.
/// Registra resumo + diagnóstico no `jogo.log` uma única vez
/// (quem chama é a abertura do motor de áudio).
pub fn load_first(candidates: &[PathBuf], sample_rate: u32) -> Option<SoundPack> {
    let mut best: Option<SoundPack> = None;
    for candidate in candidates {
        if !candidate.exists() {
            crate::diag::warn(&format!(
                "sons externos: {} nao existe; ignorando esse candidato",
                candidate.display()
            ));
            continue;
        }
        match load_from_path(candidate, sample_rate) {
            Ok(pack) if pack.files_indexed() > 0 => {
                let better = match &best {
                    None => true,
                    Some(current) => {
                        (pack.events_covered(), pack.files_indexed())
                            > (current.events_covered(), current.files_indexed())
                    }
                };
                if better {
                    if let Some(current) = &best {
                        crate::diag::info(&format!(
                            "sons externos: {} cobre {}/{} eventos; {} cobre {}/{} \
                             e ganha (cobertura maior)",
                            current.source(),
                            current.events_covered(),
                            current.events_total(),
                            pack.source(),
                            pack.events_covered(),
                            pack.events_total(),
                        ));
                    }
                    best = Some(pack);
                } else if let Some(current) = &best {
                    crate::diag::info(&format!(
                        "sons externos: {} cobre {}/{} eventos, menos que {} \
                         ({}/{}); ignorando o parcial",
                        pack.source(),
                        pack.events_covered(),
                        pack.events_total(),
                        current.source(),
                        current.events_covered(),
                        current.events_total(),
                    ));
                }
            }
            Ok(_) => {
                // Ex.: pasta `assets` só com texturas. Não é erro.
                crate::diag::info(&format!(
                    "sons externos: {} nao tem sons aproveitaveis; ignorando",
                    candidate.display()
                ));
            }
            Err(error) => {
                crate::diag::warn(&format!(
                    "sons externos: nao consegui usar {} ({error}); ignorando",
                    candidate.display()
                ));
            }
        }
    }
    if let Some(pack) = best {
        crate::diag::info(&format!(
            "sons externos: {} carregado: {} arquivos .ogg indexados, \
             {}/{} eventos cobertos{}; resto procedural (detalhe abaixo)",
            pack.source(),
            pack.files_indexed(),
            pack.events_covered(),
            pack.events_total(),
            if pack.has_rain() { ", chuva externa" } else { ", chuva procedural" },
        ));
        for line in pack.diagnostics() {
            crate::diag::info(&format!("sons externos: {line}"));
        }
        for warning in pack.warnings() {
            crate::diag::warn(&format!("sons externos: {warning}"));
        }
        for line in pack.procedural_report() {
            crate::diag::info(&format!("sons externos: {line}"));
        }
        return Some(pack);
    }
    if candidates.is_empty() {
        crate::diag::info(
            "sons externos: nenhum sons-minecraft.zip, sounds.zip, pasta \
             sons-minecraft/sounds ou assets da instalacao encontrados; \
             usando audio procedural",
        );
    } else {
        crate::diag::info(
            "sons externos: nenhum candidato aproveitavel; usando audio procedural",
        );
    }
    None
}

/// Descobre e carrega (abertura do motor de áudio).
pub fn discover_and_load(sample_rate: u32) -> Option<SoundPack> {
    load_first(&discover_candidates(), sample_rate)
}

// ---------------------------------------------------------------------
// Mapeamento evento do jogo → arquivos/eventos vanilla
// ---------------------------------------------------------------------

/// Troncos de arquivo candidatos (`sounds/<tronco>.ogg` ou
/// `<tronco>1.ogg`…), em ordem: o primeiro tronco com alguma
/// variante presente no pacote é o usado. Vazio = sem equivalente
/// honesto, sempre procedural (ambiente dia/noite e máquina).
///
/// Auditado contra o `sounds.json`/arquivos reais do vanilla
/// 1.21.1 (2026-12-12): os arquivos continuam nos caminhos
/// legados (`dig/…`, `step/…`, `mob/…`, `random/…`), mas três
/// troncos antigos NÃO existem mais/nunca existiram e faziam o
/// som cair no fallback errado ou no procedural:
/// - clique de UI: `random/click_stereo` (o `random/click`
///   legado saiu dos assets modernos);
/// - vidro quebrando: `random/glass1..3` (não há `dig/glass`);
///   colocando/batendo/pisando vidro é pedra (`dig/stone`,
///   `step/stone`), como no vanilla;
/// - metal: não há `dig/metal`/`step/metal`; o vanilla usa
///   pedra com pitch maior para o grupo metal.
/// Idem os falsos `entity/pig/ambient`, `entity/zombie/ambient`
/// e `entity/player/hurt` como arquivo: evento é uma coisa,
/// arquivo é `mob/pig/say`, `mob/zombie/say`, `damage/hit`.
pub fn candidate_stems(sound: Sound) -> &'static [&'static str] {
    match sound {
        Sound::NoteBlock(..)=>&[],
        Sound::Silence=>&[],
        #[cfg(feature="qa-aldeia")]
        Sound::WanderingTraderYes|Sound::LlamaSpit=>&[],
        #[cfg(feature="qa-resident-cure-clock")]
        Sound::ZombieVillagerCure|Sound::ZombieVillagerConverted=>&[],
        Sound::WaterSplash => &["liquid/splash"],
        Sound::SwimStroke => &["liquid/swim"],
        Sound::UnderwaterEnter => &["ambient/underwater/enter"],
        Sound::UnderwaterExit => &["ambient/underwater/exit"],
        Sound::BucketFill(crate::block::FluidKind::Water) => &["item/bucket/fill"],
        Sound::BucketFill(crate::block::FluidKind::Lava) => &["item/bucket/fill_lava"],
        Sound::BucketEmpty(crate::block::FluidKind::Water) => &["item/bucket/empty"],
        Sound::BucketEmpty(crate::block::FluidKind::Lava) => &["item/bucket/empty_lava"],
        Sound::WaterEvaporate => &["random/fizz"],
        Sound::BlockBreak(material) => break_stems(material),
        Sound::BlockPlace(material) => place_stems(material),
        Sound::BlockHit(material) | Sound::Step(material) => step_stems(material),
        // Comer: random/eat1..3. Dano: damage/hit1..3 (o
        // entity.player.hurt clássico). XP: random/orb.
        Sound::Eat => &["random/eat"],
        Sound::Hurt => &["damage/hit"],
        Sound::Xp => &["random/orb"],
        Sound::LevelUp => &["random/levelup"],
        Sound::UiClick => &["random/click_stereo", "random/click"],
        Sound::Door => &[
            "block/wooden_door/open",
            "random/door_open",
            "block/wooden_door/close",
            "random/door_close",
        ],
        Sound::Chest => &["block/chest/open", "random/chestopen"],
        #[cfg(feature="qa-composter-feedback")]
        Sound::ComposterFill|Sound::ComposterFillSuccess|Sound::ComposterReady|Sound::ComposterEmpty=>&[],
        Sound::BarrelOpen=>&["block/barrel/open"],
        Sound::BarrelClose=>&["block/barrel/close"],
        Sound::BerryPick=>&["item/sweet_berries/pick_from_bush"],
        Sound::BerryHurt=>&["entity/player/hurt/berrybush_hurt"],
        Sound::WitchDrink=>&["entity/witch/drink"],
        Sound::WitchThrow=>&["entity/witch/throw"],
        Sound::WitchHurt=>&["entity/witch/hurt"],
        Sound::WitchDeath=>&["entity/witch/death"],
        Sound::HuskHurt|Sound::HuskDeath|Sound::HuskConvert|Sound::StrayHurt|Sound::StrayDeath|Sound::LingeringThrow|Sound::LingeringBreak=>&[],
        Sound::Thunder => &["ambient/weather/thunder"],
        Sound::Portal => &["portal/portal", "portal/travel"],
        Sound::Explosion => &["random/explode"],
        Sound::CreeperFuse => &["random/fuse"],
        Sound::BowShoot => &["random/bow"],
        Sound::ShieldBlock => &["item/shield/block"],
        Sound::ShieldBreak => &["item/shield/break"],
        Sound::GoatHorn => &["item/goat_horn/call0"],
        // Genéricos legados; a casca usa MobAmbient(espécie).
        Sound::MobPassive => &["mob/pig/say"],
        Sound::MobHostile => &["mob/zombie/say"],
        Sound::MobAmbient(voice) => mob_stems(voice),
        Sound::Boss => &["mob/enderdragon/growl", "mob/wither/spawn"],
        // Sem equivalente honesto no vanilla: passarinho/grilo e
        // zumbido de máquina continuam procedurais.
        Sound::AmbientDay | Sound::AmbientNight | Sound::MachineHum => &[],
    }
}

/// Arquivo ambiente de cada espécie (vanilla 1.21.1; legado
/// depois, quando o nome mudou entre versões). Golem de ferro
/// não tem evento ambiente no vanilla: o passo pesado
/// (`mob/irongolem/walk`) é o som honesto de presença dele.
fn mob_stems(voice: MobVoice) -> &'static [&'static str] {
    match voice {
        MobVoice::Pig => &["mob/pig/say"],
        MobVoice::Cow => &["mob/cow/say"],
        MobVoice::Chicken => &["mob/chicken/say"],
        MobVoice::Squid=>&["mob/squid/ambient"],
        MobVoice::GlowSquid=>&["mob/glow_squid/ambient"],
        MobVoice::Sheep => &["mob/sheep/say"],
        MobVoice::Rabbit => &["mob/rabbit/idle"],
        MobVoice::Wolf => &["mob/wolf/bark","mob/wolf/pant"],
        MobVoice::Armadillo=>&[],
        MobVoice::Witch => &["entity/witch/ambient"],
        MobVoice::Husk|MobVoice::Stray=>&[],
        MobVoice::Zombie => &["mob/zombie/say"],
        MobVoice::Spider => &["mob/spider/say"],
        MobVoice::Enderman => &["mob/endermen/idle"],
        MobVoice::Villager => &["mob/villager/idle"],
        MobVoice::IronGolem => &["mob/irongolem/walk", "mob/irongolem/hit"],
        MobVoice::Blaze => &["mob/blaze/breathe"],
        MobVoice::Ghast => &["mob/ghast/moan"],
        MobVoice::Skeleton => &["mob/skeleton/say"],
        MobVoice::Creeper => &["mob/creeper/say"],
        MobVoice::WitherSkeleton => {
            &["mob/wither_skeleton/idle", "mob/skeleton/say"]
        }
        MobVoice::ZombifiedPiglin => {
            &["mob/zombified_piglin/zpig", "mob/zombiepig/zpig"]
        }
        MobVoice::Piglin => &["mob/piglin/idle"],
        MobVoice::PiglinBrute => &["mob/piglin_brute/idle"],
        MobVoice::Allay=>&["entity/allay/ambient"],
        MobVoice::Axolotl=>&["entity/axolotl/idle"],
        MobVoice::Goat=>&["entity/goat/ambient"],
        MobVoice::Fox=>&["entity/fox/ambient"],
        MobVoice::PolarBear=>&["entity/polar_bear/ambient"],
        MobVoice::Panda=>&["entity/panda/idle"],
        MobVoice::Hoglin=>&["entity/hoglin/ambient"],
        MobVoice::Zoglin=>&["entity/zoglin/ambient"],
        MobVoice::Strider=>&["entity/strider/ambient"],
        MobVoice::Ravager=>&["entity/ravager/ambient"],
    }
}

/// Quebrar por material (arquivos reais do vanilla 1.21.1).
fn break_stems(material: Material) -> &'static [&'static str] {
    match material {
        // Terra/grama e folhas: o vanilla usa o grupo "grass".
        Material::Earth | Material::Leaves => &["dig/grass", "dig/gravel"],
        Material::BerryBush=>&["block/sweet_berry_bush/break"],
        Material::CaveVine=>&[],
        Material::Sand => &["dig/sand", "dig/gravel"],
        Material::Wood => &["dig/wood"],
        Material::Stone => &["dig/stone"],
        // Vidro quebrando é random/glass; dig/glass não existe.
        Material::Glass => &["random/glass", "dig/stone", "dig/glass"],
        // Metal quebra com som de pedra no vanilla (pitch 1,2).
        Material::Metal => &["dig/stone", "dig/metal"],
        Material::Snow => &["dig/snow", "dig/cloth"],
        Material::Fabric => &["dig/cloth", "dig/snow"],
    }
}

/// Colocar por material: igual a quebrar, exceto vidro (colocar
/// vidro é dig/stone no vanilla; random/glass é só a quebra).
fn place_stems(material: Material) -> &'static [&'static str] {
    match material {
        Material::Glass => &["dig/stone", "random/glass"],
        Material::BerryBush=>&["block/sweet_berry_bush/place"],
        other => break_stems(other),
    }
}

/// Bater (enquanto quebra) e pisar: no vanilla os dois usam o
/// tronco `step/…` do material (vidro e metal pisam como pedra).
fn step_stems(material: Material) -> &'static [&'static str] {
    match material {
        Material::Earth | Material::Leaves => &["step/grass", "step/gravel"],
        Material::BerryBush=>&["step/grass","step/gravel"],
        Material::CaveVine=>&[],
        Material::Sand => &["step/sand", "step/gravel"],
        Material::Wood => &["step/wood"],
        Material::Stone => &["step/stone"],
        Material::Glass => &["step/stone", "step/glass"],
        Material::Metal => &["step/stone", "step/metal"],
        Material::Snow => &["step/snow", "step/cloth"],
        Material::Fabric => &["step/cloth", "step/snow"],
    }
}

/// Eventos vanilla equivalentes, para quando o pacote traz
/// `sounds.json` (nome moderno primeiro, legado depois). Nota:
/// a pasta `assets` da instalação normalmente NÃO traz
/// `sounds.json` (ele mora no jar do cliente, não nos
/// `objects/`), então nesse caminho quem manda são os troncos
/// fixos acima — por isso eles precisam estar certos.
fn vanilla_events(sound: Sound) -> &'static [&'static str] {
    match sound {
        Sound::NoteBlock(i,_)=>i.event(),
        Sound::Silence=>&[],
        Sound::WaterSplash => &["entity.player.splash"],
        Sound::SwimStroke => &["entity.player.swim"],
        Sound::UnderwaterEnter => &["ambient.underwater.enter"],
        Sound::UnderwaterExit => &["ambient.underwater.exit"],
        Sound::BucketFill(crate::block::FluidKind::Water) => &["item.bucket.fill"],
        Sound::BucketFill(crate::block::FluidKind::Lava) => &["item.bucket.fill_lava"],
        Sound::BucketEmpty(crate::block::FluidKind::Water) => &["item.bucket.empty"],
        Sound::BucketEmpty(crate::block::FluidKind::Lava) => &["item.bucket.empty_lava"],
        Sound::WaterEvaporate => &["block.fire.extinguish"],
        Sound::BlockBreak(m) => block_events(m, 0),
        Sound::BlockPlace(m) => block_events(m, 1),
        Sound::BlockHit(m) => block_events(m, 2),
        Sound::Step(m) => block_events(m, 3),
        Sound::Eat => &["entity.generic.eat"],
        Sound::Hurt => &["entity.player.hurt", "game.player.hurt"],
        Sound::Xp => &["entity.experience_orb.pickup"],
        Sound::LevelUp => &["entity.player.levelup"],
        Sound::UiClick => &["ui.button.click"],
        Sound::Door => &["block.wooden_door.open", "block.wooden_door.close"],
        Sound::Chest => &["block.chest.open", "block.chest.close"],
        // Yarn Java 1.21.1 SoundEvents: BLOCK_BARREL_OPEN/CLOSE.
        // https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/sound/SoundEvents.html
        #[cfg(feature="qa-composter-feedback")] Sound::ComposterFill=>&["block.composter.fill"],
        #[cfg(feature="qa-composter-feedback")] Sound::ComposterFillSuccess=>&["block.composter.fill_success"],
        #[cfg(feature="qa-composter-feedback")] Sound::ComposterReady=>&["block.composter.ready"],
        #[cfg(feature="qa-composter-feedback")] Sound::ComposterEmpty=>&["block.composter.empty"],
        Sound::BarrelOpen=>&["block.barrel.open"],
        Sound::BarrelClose=>&["block.barrel.close"],
        Sound::BerryPick=>&["block.sweet_berry_bush.pick_berries"],
        Sound::BerryHurt=>&["entity.player.hurt_sweet_berry_bush"],
        #[cfg(feature="qa-aldeia")]
        Sound::WanderingTraderYes=>&["entity.wandering_trader.yes"],
        #[cfg(feature="qa-aldeia")]
        Sound::LlamaSpit=>&["entity.llama.spit"],
        #[cfg(feature="qa-resident-cure-clock")]
        Sound::ZombieVillagerCure=>&["entity.zombie_villager.cure"],
        #[cfg(feature="qa-resident-cure-clock")]
        Sound::ZombieVillagerConverted=>&["entity.zombie_villager.converted"],
        Sound::WitchDrink=>&["entity.witch.drink"],
        Sound::WitchThrow=>&["entity.witch.throw"],
        Sound::WitchHurt=>&["entity.witch.hurt"],
        Sound::WitchDeath=>&["entity.witch.death"],
        Sound::HuskHurt=>&["entity.husk.hurt"],Sound::HuskDeath=>&["entity.husk.death"],Sound::HuskConvert=>&["entity.husk.converted_to_zombie"],Sound::StrayHurt=>&["entity.stray.hurt"],Sound::StrayDeath=>&["entity.stray.death"],Sound::LingeringThrow=>&["entity.lingering_potion.throw"],Sound::LingeringBreak=>&["entity.splash_potion.break"],
        Sound::Thunder => &["entity.lightning_bolt.thunder", "ambient.weather.thunder"],
        Sound::Portal => &["block.portal.ambient", "block.portal.travel"],
        Sound::Explosion => &["entity.generic.explode"],
        Sound::CreeperFuse => &["entity.creeper.primed", "entity.tnt.primed"],
        Sound::BowShoot => &["entity.arrow.shoot"],
        Sound::ShieldBlock => &["item.shield.block"],
        Sound::ShieldBreak => &["item.shield.break"],
        Sound::GoatHorn => &["item.goat_horn.sound.0"],
        Sound::MobPassive => &["entity.pig.ambient"],
        Sound::MobHostile => &["entity.zombie.ambient"],
        Sound::MobAmbient(voice) => mob_events(voice),
        Sound::Boss => &["entity.ender_dragon.growl", "entity.wither.spawn"],
        Sound::AmbientDay | Sound::AmbientNight | Sound::MachineHum => &[],
    }
}

/// Evento ambiente de cada espécie (golem: sem ambiente no
/// vanilla, vale o passo; piglin zumbificado tem nome legado
/// de quando era "zombie pigman").
fn mob_events(voice: MobVoice) -> &'static [&'static str] {
    match voice {
        MobVoice::Pig => &["entity.pig.ambient"],
        MobVoice::Cow => &["entity.cow.ambient"],
        MobVoice::Chicken => &["entity.chicken.ambient"],
        MobVoice::Squid=>&["entity.squid.ambient"],
        MobVoice::GlowSquid=>&["entity.glow_squid.ambient"],
        MobVoice::Sheep => &["entity.sheep.ambient"],
        MobVoice::Rabbit => &["entity.rabbit.ambient"],
        MobVoice::Wolf => &["entity.wolf.ambient"],
        MobVoice::Armadillo=>&["entity.armadillo.ambient"],
        MobVoice::Witch => &["entity.witch.ambient"],
        MobVoice::Husk=>&["entity.husk.ambient"],
        MobVoice::Stray=>&["entity.stray.ambient"],
        MobVoice::Zombie => &["entity.zombie.ambient"],
        MobVoice::Spider => &["entity.spider.ambient"],
        MobVoice::Enderman => &["entity.enderman.ambient"],
        MobVoice::Villager => &["entity.villager.ambient"],
        MobVoice::IronGolem => &["entity.iron_golem.step", "entity.iron_golem.hurt"],
        MobVoice::Blaze => &["entity.blaze.ambient"],
        MobVoice::Ghast => &["entity.ghast.ambient"],
        MobVoice::WitherSkeleton => &["entity.wither_skeleton.ambient"],
        MobVoice::Skeleton => &["entity.skeleton.ambient"],
        MobVoice::Creeper => &["entity.creeper.hurt"],
        MobVoice::ZombifiedPiglin => {
            &["entity.zombified_piglin.ambient", "entity.zombie_pigman.ambient"]
        }
        MobVoice::Piglin => &["entity.piglin.ambient"],
        MobVoice::PiglinBrute => &["entity.piglin_brute.ambient"],
        MobVoice::Allay=>&["entity.allay.ambient"],
        MobVoice::Axolotl=>&["entity.axolotl.idle"],
        MobVoice::Goat=>&["entity.goat.ambient"],
        MobVoice::Fox=>&["entity.fox.ambient"],
        MobVoice::PolarBear=>&["entity.polar_bear.ambient"],
        MobVoice::Panda=>&["entity.panda.ambient"],
        MobVoice::Hoglin=>&["entity.hoglin.ambient"],
        MobVoice::Zoglin=>&["entity.zoglin.ambient"],
        MobVoice::Strider=>&["entity.strider.ambient"],
        MobVoice::Ravager=>&["entity.ravager.ambient"],
    }
}

/// `block.<material>.<ação>` por material (ação: 0 break, 1 place,
/// 2 hit, 3 step), moderno e legado. Folhas caem no grupo grass
/// e tecido no wool (legado: cloth), como no vanilla.
fn block_events(material: Material, action: usize) -> &'static [&'static str] {
    match (material, action) {
        (Material::CaveVine,_)=>&[],
        (Material::BerryBush,0)=>&["block.sweet_berry_bush.break"],
        (Material::BerryBush,1)=>&["block.sweet_berry_bush.place"],
        (Material::BerryBush,2)=>&["block.grass.hit"],
        (Material::BerryBush,_)=>&["block.grass.step"],
        (Material::Earth | Material::Leaves, 0) => &["block.grass.break"],
        (Material::Earth | Material::Leaves, 1) => &["block.grass.place"],
        (Material::Earth | Material::Leaves, 2) => &["block.grass.hit"],
        (Material::Earth | Material::Leaves, _) => &["block.grass.step"],
        (Material::Sand, 0) => &["block.sand.break", "block.gravel.break"],
        (Material::Sand, 1) => &["block.sand.place", "block.gravel.place"],
        (Material::Sand, 2) => &["block.sand.hit", "block.gravel.hit"],
        (Material::Sand, _) => &["block.sand.step", "block.gravel.step"],
        (Material::Wood, 0) => &["block.wood.break"],
        (Material::Wood, 1) => &["block.wood.place"],
        (Material::Wood, 2) => &["block.wood.hit"],
        (Material::Wood, _) => &["block.wood.step"],
        (Material::Stone, 0) => &["block.stone.break"],
        (Material::Stone, 1) => &["block.stone.place"],
        (Material::Stone, 2) => &["block.stone.hit"],
        (Material::Stone, _) => &["block.stone.step"],
        (Material::Glass, 0) => &["block.glass.break"],
        (Material::Glass, 1) => &["block.glass.place"],
        (Material::Glass, 2) => &["block.glass.hit"],
        (Material::Glass, _) => &["block.glass.step"],
        (Material::Metal, 0) => &["block.metal.break"],
        (Material::Metal, 1) => &["block.metal.place"],
        (Material::Metal, 2) => &["block.metal.hit"],
        (Material::Metal, _) => &["block.metal.step"],
        (Material::Snow, 0) => &["block.snow.break"],
        (Material::Snow, 1) => &["block.snow.place"],
        (Material::Snow, 2) => &["block.snow.hit"],
        (Material::Snow, _) => &["block.snow.step"],
        (Material::Fabric, 0) => &["block.wool.break", "block.cloth.break"],
        (Material::Fabric, 1) => &["block.wool.place", "block.cloth.place"],
        (Material::Fabric, 2) => &["block.wool.hit", "block.cloth.hit"],
        (Material::Fabric, _) => &["block.wool.step", "block.cloth.step"],
    }
}

/// Rótulo curto do evento para o log diagnóstico (pt, sem acento
/// como o resto do `jogo.log`).
pub fn sound_label(sound: Sound) -> String {
    fn material(material: Material) -> &'static str {
        match material {
            Material::Earth => "terra/grama",
            Material::Sand => "areia",
            Material::Wood => "madeira",
            Material::Leaves => "folhas",
            Material::BerryBush=>"arbusto de bagas",
            Material::CaveVine=>"trepadeira de caverna",
            Material::Stone => "pedra",
            Material::Glass => "vidro",
            Material::Metal => "metal",
            Material::Snow => "neve",
            Material::Fabric => "tecido/la",
        }
    }
    match sound {
        Sound::NoteBlock(i,_)=>format!("bloco musical {:?}",i),
        Sound::Silence=>"sem som".into(),
        Sound::WaterSplash => "entrada do corpo na agua".into(),
        Sound::SwimStroke => "bracada".into(),
        Sound::UnderwaterEnter => "submergir".into(),
        Sound::UnderwaterExit => "emergir".into(),
        Sound::BucketFill(crate::block::FluidKind::Water) => "encher balde com agua".into(),
        Sound::BucketFill(crate::block::FluidKind::Lava) => "encher balde com lava".into(),
        Sound::BucketEmpty(crate::block::FluidKind::Water) => "esvaziar balde de agua".into(),
        Sound::BucketEmpty(crate::block::FluidKind::Lava) => "esvaziar balde de lava".into(),
        Sound::WaterEvaporate => "agua evaporando".into(),
        Sound::BlockBreak(m) => format!("quebrar {}", material(m)),
        Sound::BlockPlace(m) => format!("colocar {}", material(m)),
        Sound::BlockHit(m) => format!("bater {}", material(m)),
        Sound::Step(m) => format!("passo {}", material(m)),
        Sound::Eat => "comer".into(),
        Sound::Hurt => "dano".into(),
        Sound::Xp => "xp".into(),
        Sound::LevelUp => "level up".into(),
        Sound::UiClick => "clique UI".into(),
        Sound::Door => "porta".into(),
        Sound::Chest => "bau".into(),
        #[cfg(feature="qa-composter-feedback")] Sound::ComposterFill=>"compoteira preenchimento".into(),
        #[cfg(feature="qa-composter-feedback")] Sound::ComposterFillSuccess=>"compoteira nível elevado".into(),
        #[cfg(feature="qa-composter-feedback")] Sound::ComposterReady=>"compoteira pronta".into(),
        #[cfg(feature="qa-composter-feedback")] Sound::ComposterEmpty=>"compoteira vazia".into(),
        Sound::BarrelOpen=>"barril abrindo".into(),
        Sound::BerryPick=>"colher bagas doces".into(),
        Sound::BerryHurt=>"dano bagas doces".into(),
        Sound::BarrelClose=>"barril fechando".into(),
        #[cfg(feature="qa-aldeia")]
        Sound::WanderingTraderYes=>"ambulante troca confirmada".into(),
        #[cfg(feature="qa-aldeia")]
        Sound::LlamaSpit=>"lhama cuspindo".into(),
        #[cfg(feature="qa-resident-cure-clock")]
        Sound::ZombieVillagerCure=>"aldeao zumbi iniciando cura".into(),
        #[cfg(feature="qa-resident-cure-clock")]
        Sound::ZombieVillagerConverted=>"aldeao zumbi curado".into(),
        Sound::WitchDrink=>"bruxa bebendo".into(),
        Sound::WitchThrow=>"bruxa arremessando".into(),
        Sound::WitchHurt=>"bruxa ferida".into(),
        Sound::WitchDeath=>"bruxa morrendo".into(),
        Sound::GoatHorn=>"chifre de cabra".into(),
        Sound::HuskHurt=>"husk ferido".into(),Sound::HuskDeath=>"husk morrendo".into(),Sound::HuskConvert=>"husk convertido".into(),Sound::StrayHurt=>"stray ferido".into(),Sound::StrayDeath=>"stray morrendo".into(),Sound::LingeringThrow=>"pocao persistente lancada".into(),Sound::LingeringBreak=>"pocao quebrada".into(),
        Sound::MachineHum => "maquina".into(),
        Sound::Thunder => "trovao".into(),
        Sound::AmbientDay => "ambiente dia".into(),
        Sound::AmbientNight => "ambiente noite".into(),
        Sound::MobPassive => "mob passivo (generico)".into(),
        Sound::MobHostile => "mob hostil (generico)".into(),
        Sound::MobAmbient(voice) => format!("mob {}", voice.label()),
        Sound::Portal => "portal".into(),
        Sound::Boss => "chefe".into(),
        Sound::Explosion => "explosao".into(),
        Sound::CreeperFuse => "pavio do creeper".into(),
        Sound::BowShoot => "arco solto".into(),
        Sound::ShieldBlock => "escudo bloqueando".into(),
        Sound::ShieldBreak => "escudo quebrando".into(),
    }
}

/// Tronco da chuva em loop (`ambient/weather/rain*.ogg`).
pub const RAIN_STEMS: &[&str] = &["ambient/weather/rain"];
/// Eventos vanilla da chuva, para `sounds.json`.
const RAIN_EVENTS: &[&str] = &["weather.rain", "ambient.weather.rain"];

/// Todos os eventos mapeáveis (para o log "X/Y eventos
/// cobertos"): 4 ações por material, recipientes e sons de mobs. Ambiente dia/noite, máquina e música
/// ficam fora: são sempre procedurais, por desenho. Os
/// genéricos MobPassive/MobHostile também ficam fora (são
/// apelidos de porco/zumbi, contariam dobrado).
fn mappable_sounds() -> Vec<Sound> {
    let materials = [
        Material::Earth,
        Material::Sand,
        Material::Wood,
        Material::Leaves,
        Material::BerryBush,
        Material::Stone,
        Material::Glass,
        Material::Metal,
        Material::Snow,
        Material::Fabric,
    ];
    let mut sounds: Vec<Sound> = Vec::new();
    for material in materials {
        sounds.push(Sound::BlockBreak(material));
        sounds.push(Sound::BlockPlace(material));
        sounds.push(Sound::BlockHit(material));
        sounds.push(Sound::Step(material));
    }
    sounds.extend([
        Sound::WaterSplash,
        Sound::SwimStroke,
        Sound::UnderwaterEnter,
        Sound::UnderwaterExit,
        Sound::BucketFill(crate::block::FluidKind::Water),
        Sound::BucketFill(crate::block::FluidKind::Lava),
        Sound::BucketEmpty(crate::block::FluidKind::Water),
        Sound::BucketEmpty(crate::block::FluidKind::Lava),
        Sound::WaterEvaporate,
        Sound::Eat,
        Sound::Hurt,
        Sound::Xp,
        Sound::LevelUp,
        Sound::UiClick,
        Sound::Door,
        Sound::Chest,
        Sound::BarrelOpen,
        Sound::BarrelClose,
        Sound::BerryPick,
        Sound::BerryHurt,
        Sound::WitchDrink,Sound::WitchThrow,Sound::WitchHurt,Sound::WitchDeath,Sound::HuskHurt,Sound::HuskDeath,Sound::HuskConvert,Sound::StrayHurt,Sound::StrayDeath,Sound::LingeringThrow,Sound::LingeringBreak,
        Sound::Thunder,
        Sound::Portal,
        Sound::Explosion,
        Sound::CreeperFuse,
        Sound::BowShoot,
        Sound::ShieldBlock,
        Sound::ShieldBreak,
        Sound::Boss,
    ]);
    #[cfg(feature="qa-aldeia")] sounds.extend([Sound::WanderingTraderYes,Sound::LlamaSpit]);
    #[cfg(feature="qa-resident-cure-clock")] sounds.extend([Sound::ZombieVillagerCure,Sound::ZombieVillagerConverted]);
    #[cfg(feature="qa-composter-feedback")]
    sounds.extend([Sound::ComposterFill,Sound::ComposterFillSuccess,Sound::ComposterReady,Sound::ComposterEmpty]);
    sounds.extend(crate::note_block::Instrument::ALL.into_iter().map(|i|Sound::NoteBlock(i,12)));
    sounds.extend(MobVoice::ALL.into_iter().map(Sound::MobAmbient));
    sounds
}

/// Ganho base por tipo de evento, relativo ao ganho que o chamador
/// já passa (calibrado para a síntese): bater/pisar são mais
/// discretos que quebrar, como no vanilla.
fn event_gain(sound: Sound) -> f32 {
    match sound {
        Sound::BlockHit(_) => 0.55,
        Sound::Step(_) => 0.6,
        Sound::BlockPlace(_) => 0.9,
        _ => 1.0,
    }
}

// ---------------------------------------------------------------------
// JSON mínimo próprio (índice da instalação + sounds.json)
// ---------------------------------------------------------------------

/// JSON só o bastante para os dois formatos que lemos. Sem crate
/// nova: o índice é `{"objects": {"minecraft/sounds/…": {"hash":
/// "…", "size": N}}}` e o `sounds.json` é
/// `{"evento": {"sounds": [{"name": "dig/grass1", "volume": 1.0,
/// "pitch": 1.0}, "random/click", …]}}`.
#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl JsonParser<'_> {
    fn parse(text: &str) -> Result<Json, String> {
        let mut parser = JsonParser { bytes: text.as_bytes(), pos: 0 };
        let value = parser.value(0)?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err(format!("JSON com lixo apos o valor (byte {})", parser.pos));
        }
        Ok(value)
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Result<u8, String> {
        self.skip_ws();
        self.bytes.get(self.pos).copied().ok_or_else(|| "JSON truncado".to_string())
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        if self.peek()? == byte {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("JSON: esperava '{}' no byte {}", byte as char, self.pos))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 64 {
            return Err("JSON aninhado demais".into());
        }
        match self.peek()? {
            b'{' => {
                self.pos += 1;
                let mut pairs = Vec::new();
                if self.peek()? == b'}' {
                    self.pos += 1;
                    return Ok(Json::Obj(pairs));
                }
                loop {
                    let key = match self.value(depth + 1)? {
                        Json::Str(s) => s,
                        _ => return Err("JSON: chave de objeto nao e texto".into()),
                    };
                    self.expect(b':')?;
                    let value = self.value(depth + 1)?;
                    pairs.push((key, value));
                    match self.peek()? {
                        b',' => self.pos += 1,
                        b'}' => {
                            self.pos += 1;
                            return Ok(Json::Obj(pairs));
                        }
                        other => {
                            return Err(format!(
                                "JSON: '{}' inesperado em objeto (byte {})",
                                other as char, self.pos
                            ))
                        }
                    }
                }
            }
            b'[' => {
                self.pos += 1;
                let mut items = Vec::new();
                if self.peek()? == b']' {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    match self.peek()? {
                        b',' => self.pos += 1,
                        b']' => {
                            self.pos += 1;
                            return Ok(Json::Arr(items));
                        }
                        other => {
                            return Err(format!(
                                "JSON: '{}' inesperado em lista (byte {})",
                                other as char, self.pos
                            ))
                        }
                    }
                }
            }
            b'"' => Ok(Json::Str(self.string()?)),
            b't' => self.literal("true", Json::Bool(true)),
            b'f' => self.literal("false", Json::Bool(false)),
            b'n' => self.literal("null", Json::Null),
            _ => self.number(),
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(value)
        } else {
            Err(format!("JSON: literal invalido no byte {}", self.pos))
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
        {
            self.pos += 1;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "JSON: numero invalido".to_string())?;
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| format!("JSON: numero invalido '{text}'"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let byte = *self.bytes.get(self.pos).ok_or("JSON: texto truncado")?;
            self.pos += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = *self.bytes.get(self.pos).ok_or("JSON: escape truncado")?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.hex4()?;
                            if (0xd800..0xdc00).contains(&code) {
                                // Par substituto: consome o \uXXXX
                                // seguinte se ele for o par baixo.
                                if self.bytes[self.pos..].starts_with(b"\\u") {
                                    self.pos += 2;
                                    let low = self.hex4()?;
                                    if (0xdc00..0xe000).contains(&low) {
                                        let combined =
                                            0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                                        out.push(
                                            char::from_u32(combined).unwrap_or('\u{fffd}'),
                                        );
                                    } else {
                                        out.push('\u{fffd}');
                                    }
                                } else {
                                    out.push('\u{fffd}');
                                }
                            } else {
                                out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                            }
                        }
                        other => {
                            return Err(format!(
                                "JSON: escape invalido '\\{}'",
                                other as char
                            ))
                        }
                    }
                }
                _ => {
                    // Byte de um caractere UTF-8: junta a sequência
                    // inteira (o texto de entrada já é &str válido).
                    let start = self.pos - 1;
                    let extra = if byte >= 0xf0 {
                        3
                    } else if byte >= 0xe0 {
                        2
                    } else if byte >= 0xc0 {
                        1
                    } else {
                        0
                    };
                    let end = (start + 1 + extra).min(self.bytes.len());
                    match std::str::from_utf8(&self.bytes[start..end]) {
                        Ok(text) => {
                            out.push_str(text);
                            self.pos = end;
                        }
                        Err(_) => return Err("JSON: UTF-8 invalido em texto".into()),
                    }
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let text = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or("JSON: \\u truncado")?;
        let text = std::str::from_utf8(text).map_err(|_| "JSON: \\u invalido".to_string())?;
        let value =
            u32::from_str_radix(text, 16).map_err(|_| "JSON: \\u invalido".to_string())?;
        self.pos += 4;
        Ok(value)
    }
}

fn parse_json_bytes(bytes: &[u8], what: &str) -> Result<Json, String> {
    // Índice da instalação tem poucos MB; teto generoso contra
    // arquivo errado gigante.
    if bytes.len() > 128 * 1024 * 1024 {
        return Err(format!("{what} grande demais ({} bytes)", bytes.len()));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{what} nao e UTF-8"))?;
    JsonParser::parse(text).map_err(|e| format!("{what}: {e}"))
}

/// Uma entrada de `sounds.json`: nome do arquivo (sem `sounds/` nem
/// `.ogg`, como o vanilla escreve) ou referência a outro evento
/// (`"type": "event"`), com volume/pitch próprios.
#[derive(Clone, Debug)]
struct SoundJsonEntry {
    name: String,
    is_event_ref: bool,
    volume: f32,
    pitch: f32,
}

type SoundsJson = HashMap<String, Vec<SoundJsonEntry>>;

fn parse_sounds_json(bytes: &[u8]) -> Result<SoundsJson, String> {
    let root = parse_json_bytes(bytes, "sounds.json")?;
    let Json::Obj(events) = root else {
        return Err("sounds.json: raiz nao e objeto".into());
    };
    let mut out: SoundsJson = HashMap::new();
    for (event, spec) in events {
        let Some(Json::Arr(sounds)) = spec.get("sounds") else {
            continue; // evento sem lista de sons: ignora, não é erro
        };
        let mut entries = Vec::new();
        for sound in sounds {
            match sound {
                Json::Str(name) => entries.push(SoundJsonEntry {
                    name: name.clone(),
                    is_event_ref: false,
                    volume: 1.0,
                    pitch: 1.0,
                }),
                Json::Obj(_) => {
                    let Some(name) = sound.get("name").and_then(Json::as_str) else {
                        continue;
                    };
                    entries.push(SoundJsonEntry {
                        name: name.to_string(),
                        is_event_ref: sound.get("type").and_then(Json::as_str)
                            == Some("event"),
                        volume: sound
                            .get("volume")
                            .and_then(Json::as_f64)
                            .map(|v| v as f32)
                            .filter(|v| v.is_finite())
                            .unwrap_or(1.0),
                        pitch: sound
                            .get("pitch")
                            .and_then(Json::as_f64)
                            .map(|v| v as f32)
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .unwrap_or(1.0),
                    });
                }
                _ => {}
            }
        }
        if !entries.is_empty() {
            out.insert(event, entries);
        }
    }
    Ok(out)
}

/// Índice da instalação: `{"objects": {"minecraft/sounds/…":
/// {"hash": "…"}}}` → pares (caminho lógico `sounds/…`, hash).
/// Só sons e o `sounds.json` interessam; o resto do índice
/// (texturas, idiomas…) é ignorado.
fn parse_assets_index(bytes: &[u8]) -> Result<Vec<(String, String)>, String> {
    let root = parse_json_bytes(bytes, "indice de assets")?;
    let Some(Json::Obj(objects)) = root.get("objects") else {
        return Err("indice de assets sem \"objects\"".into());
    };
    let mut out = Vec::new();
    for (key, spec) in objects {
        let logical = key.strip_prefix("minecraft/").unwrap_or(key);
        let is_sound = logical.starts_with("sounds/")
            && logical.to_ascii_lowercase().ends_with(".ogg");
        if !is_sound && logical != "sounds.json" {
            continue;
        }
        let Some(hash) = spec.get("hash").and_then(Json::as_str) else {
            continue;
        };
        // Hash vira caminho em objects/xx/hash: só hexadecimal,
        // senão um índice adulterado apontaria para fora da pasta.
        if hash.len() < 2 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        out.push((logical.to_string(), hash.to_ascii_lowercase()));
    }
    Ok(out)
}

// ---------------------------------------------------------------------
// Fonte do pacote: pasta (árvore ou assets da instalação) ou zip
// ---------------------------------------------------------------------

/// Onde um arquivo lógico (`sounds/dig/stone1.ogg`) mora de verdade.
#[derive(Clone, Debug)]
enum FileRef {
    /// Arquivo solto no disco (árvore extraída ou `objects/xx/hash`).
    Disk(PathBuf),
    /// Entrada do zip (índice em `zip_entries` do pacote).
    Zip(usize),
}

#[derive(Clone, Debug)]
struct ZipEntry {
    method: u16,
    crc: u32,
    compressed: std::ops::Range<usize>,
    uncompressed_size: u64,
}

/// Pacote de sons externos carregado (só o índice; decodificação é
/// sob demanda com cache). Ver o topo do módulo para os layouts.
pub struct SoundPack {
    source: String,
    sample_rate: u32,
    /// Caminho lógico `sounds/…ogg` → onde ler.
    files: HashMap<String, FileRef>,
    /// Bytes + entradas do zip, quando a fonte é zip.
    zip: Option<(Arc<Vec<u8>>, Vec<ZipEntry>)>,
    /// `sounds.json` do pacote, quando presente.
    sounds_json: SoundsJson,
    /// Cache de decodificação: `None` = arquivo quebrado (fallback
    /// procedural sem tentar de novo nem repetir o aviso).
    cache: HashMap<String, Option<Arc<Vec<f32>>>>,
    note_cache:HashMap<(String,u32),Vec<f32>>,
    note_cache_frames:usize,
    warnings: Vec<String>,
    /// Linhas de diagnóstico da carga (avaliação de cada índice
    /// da instalação/zip, mescla, sounds.json escolhido): vão
    /// para o `jogo.log` na abertura.
    diagnostics: Vec<String>,
    /// Falhas de decode já avisadas ("evento (arquivo): erro"),
    /// uma por arquivo quebrado, para log/teste.
    decode_failures: Vec<String>,
}

impl SoundPack {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn files_indexed(&self) -> usize {
        self.files.len()
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    pub fn decode_failures(&self) -> &[String] {
        &self.decode_failures
    }

    /// Quais eventos ficam procedurais e por quê, em linhas
    /// resumidas para o `jogo.log` (antes o log só dizia X/Y e
    /// não dava para saber o que não tinha mudado nem o motivo).
    pub fn procedural_report(&self) -> Vec<String> {
        let mut sem_arquivo: Vec<String> = Vec::new();
        let mut json_sem_evento: Vec<String> = Vec::new();
        let mut json_arquivo_ausente: Vec<String> = Vec::new();
        let mut silencio_sem_recurso: Vec<String> = Vec::new();
        for sound in mappable_sounds() {
            if self.chosen_file(sound, 0).is_some() {
                continue;
            }
            let label = sound_label(sound);
            #[cfg(feature="qa-composter-feedback")]
            if matches!(sound,Sound::ComposterFill|Sound::ComposterFillSuccess|Sound::ComposterReady|Sound::ComposterEmpty){silencio_sem_recurso.push(label);continue;}
            #[cfg(feature="qa-aldeia")]
            if matches!(sound,Sound::WanderingTraderYes|Sound::LlamaSpit){silencio_sem_recurso.push(label);continue;}
            #[cfg(feature="qa-resident-cure-clock")]
            if matches!(sound,Sound::ZombieVillagerCure|Sound::ZombieVillagerConverted){silencio_sem_recurso.push(label);continue;}
            if matches!(sound,Sound::BarrelOpen|Sound::BarrelClose|Sound::BerryPick|Sound::BerryHurt|Sound::BlockBreak(Material::BerryBush)|Sound::BlockPlace(Material::BerryBush)|Sound::BlockHit(Material::BerryBush)|Sound::Step(Material::BerryBush)|Sound::WitchDrink|Sound::WitchThrow|Sound::WitchHurt|Sound::WitchDeath|Sound::HuskHurt|Sound::HuskDeath|Sound::HuskConvert|Sound::StrayHurt|Sound::StrayDeath|Sound::LingeringThrow|Sound::LingeringBreak|Sound::MobAmbient(MobVoice::Witch|MobVoice::Husk|MobVoice::Stray)|Sound::NoteBlock(..)){silencio_sem_recurso.push(label);continue;}
            if self.sounds_json.is_empty() {
                sem_arquivo.push(label);
            } else if vanilla_events(sound)
                .iter()
                .any(|event| self.sounds_json.contains_key(*event))
            {
                json_arquivo_ausente.push(label);
            } else {
                json_sem_evento.push(label);
            }
        }
        let mut lines: Vec<String> = Vec::new();
        if sem_arquivo.is_empty()
            && json_sem_evento.is_empty()
            && json_arquivo_ausente.is_empty()
            && silencio_sem_recurso.is_empty()
        {
            lines.push(format!(
                "todos os {} eventos mapeaveis tem arquivo no pacote",
                self.events_total()
            ));
        }
        if !sem_arquivo.is_empty() {
            lines.push(format!(
                "procedural por falta de arquivo no pacote ({}): {}",
                sem_arquivo.len(),
                sem_arquivo.join(", ")
            ));
        }
        if !json_arquivo_ausente.is_empty() {
            lines.push(format!(
                "procedural: sounds.json tem o evento mas o arquivo \
                 apontado nao esta no pacote, e o tronco fixo tambem \
                 nao ({}): {}",
                json_arquivo_ausente.len(),
                json_arquivo_ausente.join(", ")
            ));
        }
        if !json_sem_evento.is_empty() {
            lines.push(format!(
                "procedural: sounds.json sem o evento e sem arquivo \
                 para os troncos fixos ({}): {}",
                json_sem_evento.len(),
                json_sem_evento.join(", ")
            ));
        }
        if !silencio_sem_recurso.is_empty(){lines.push(format!("silencio por falta de recurso local ({}): {}",silencio_sem_recurso.len(),silencio_sem_recurso.join(", ")));}
        lines.push(format!(
            "procedural por desenho (sem equivalente honesto no \
             vanilla): ambiente dia, ambiente noite, maquina e \
             musica; chuva {}",
            if self.has_rain() { "externa" } else { "procedural (sem arquivo de chuva)" }
        ));
        lines.push(
            "cobertura acima = arquivo presente no pacote; o decode \
             e sob demanda e, se um arquivo estiver quebrado, o \
             aviso nomeia evento e arquivo e o som usa o fallback definido pelo evento"
                .to_string(),
        );
        lines
    }

    /// Quantos eventos mapeáveis o pacote cobre (log de abertura).
    pub fn events_covered(&self) -> usize {
        mappable_sounds()
            .into_iter()
            .filter(|sound| self.chosen_file(*sound, 0).is_some())
            .count()
    }

    pub fn events_total(&self) -> usize {
        mappable_sounds().len()
    }

    pub fn has_rain(&self) -> bool {
        self.pick(RAIN_EVENTS, RAIN_STEMS, 0).is_some()
    }
}

/// Acumulador do índice: mantém, para cada caminho lógico, a
/// ocorrência de layout mais canônico (prioridade maior vence;
/// empate fica com a primeira, em ordem determinística).
struct IndexBuilder {
    files: HashMap<String, (u8, FileRef)>,
    sounds_json: Option<Vec<u8>>,
    sounds_json_priority: u8,
}

impl IndexBuilder {
    fn new() -> Self {
        Self { files: HashMap::new(), sounds_json: None, sounds_json_priority: 0 }
    }

    fn add(&mut self, logical: &str, priority: u8, file: FileRef) {
        match self.files.get(logical) {
            Some((current, _)) if *current >= priority => {}
            _ => {
                self.files.insert(logical.to_string(), (priority, file));
            }
        }
    }

    fn add_sounds_json(&mut self, bytes: Vec<u8>, priority: u8) {
        if self.sounds_json.is_none() || priority > self.sounds_json_priority {
            self.sounds_json = Some(bytes);
            self.sounds_json_priority = priority;
        }
    }

    fn finish(self) -> (HashMap<String, FileRef>, Option<Vec<u8>>) {
        (
            self.files.into_iter().map(|(k, (_, v))| (k, v)).collect(),
            self.sounds_json,
        )
    }
}

/// Normaliza um caminho encontrado (relativo, com `/`) para o
/// caminho lógico `sounds/…`, com a prioridade do layout:
/// `assets/minecraft/sounds/…` (3) > `minecraft/sounds/…` (2) >
/// `sounds/…` (1) > árvore solta `dig/…` (0, a pasta apontada já
/// era a `sounds/`). `None` se não é `.ogg` aproveitável.
fn logical_sound_path(rel: &str) -> Option<(String, u8)> {
    let rel = rel.trim_start_matches("./").trim_start_matches('/');
    if !rel.to_ascii_lowercase().ends_with(".ogg") {
        return None;
    }
    if let Some(index) = find_segment(rel, "assets/minecraft/sounds/") {
        Some((format!("sounds/{}", &rel[index + "assets/minecraft/sounds/".len()..]), 3))
    } else if let Some(index) = find_segment(rel, "minecraft/sounds/") {
        Some((format!("sounds/{}", &rel[index + "minecraft/sounds/".len()..]), 2))
    } else if let Some(index) = find_segment(rel, "sounds/") {
        Some((rel[index..].to_string(), 1))
    } else if !rel.contains("..") {
        Some((format!("sounds/{rel}"), 0))
    } else {
        None
    }
}

/// É o `sounds.json` (e com que prioridade de layout)?
fn sounds_json_priority(rel: &str) -> Option<u8> {
    let rel = rel.trim_start_matches("./").trim_start_matches('/');
    if rel == "assets/minecraft/sounds.json" || rel.ends_with("/assets/minecraft/sounds.json") {
        Some(3)
    } else if rel == "minecraft/sounds.json" || rel.ends_with("/minecraft/sounds.json") {
        Some(2)
    } else if rel == "sounds.json" || rel.ends_with("/sounds.json") {
        Some(1)
    } else {
        None
    }
}

/// Acha `segment` como trecho de caminho (início ou depois de `/`),
/// para `meus-sounds/` não virar alias de `sounds/`.
fn find_segment(path: &str, segment: &str) -> Option<usize> {
    path.match_indices(segment)
        .find(|(index, _)| *index == 0 || path.as_bytes()[index - 1] == b'/')
        .map(|(index, _)| index)
}

/// Varre uma pasta (limitado: profundidade e total de entradas, sem
/// seguir symlink) indexando `.ogg` e `sounds.json`. A pasta
/// `objects/` da instalação nunca é varrida por aqui — quem lê ela
/// é o caminho do índice, senão seriam dezenas de milhares de
/// arquivos sem nome.
fn index_folder_tree(root: &Path, builder: &mut IndexBuilder) {
    let mut queue: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut visited = 0usize;
    while let Some((dir, depth)) = queue.pop() {
        if depth > 8 || visited > 100_000 {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut children: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| {
                entry
                    .file_type()
                    .map(|kind| kind.is_dir() || kind.is_file())
                    .unwrap_or(false)
            })
            .map(|entry| entry.path())
            .collect();
        children.sort();
        // Pilha LIFO: empilha ao contrário para processar em ordem.
        for child in children.into_iter().rev() {
            visited += 1;
            if child.is_dir() {
                let name = child.file_name().and_then(|n| n.to_str()).unwrap_or("");
                // objects/ (hashes sem nome) e indexes/ não são
                // árvore de sons; textures/ é do outro carregador.
                if matches!(name, "objects" | "indexes" | "textures") && depth <= 2 {
                    continue;
                }
                queue.push((child, depth + 1));
            } else if let Ok(rel) = child.strip_prefix(root) {
                let rel = rel.to_string_lossy().replace('\\', "/");
                if let Some((logical, priority)) = logical_sound_path(&rel) {
                    builder.add(&logical, priority, FileRef::Disk(child));
                } else if let Some(priority) = sounds_json_priority(&rel) {
                    if let Ok(bytes) = std::fs::read(&child) {
                        builder.add_sounds_json(bytes, priority);
                    }
                }
            }
        }
    }
}

/// Raiz da instalação (`indexes/` + `objects/`) dentro de `path`:
/// a própria pasta (`assets/` copiada) ou `path/assets` (apontou
/// para a `.minecraft`). `None` se não é instalação.
fn install_assets_root(path: &Path) -> Option<PathBuf> {
    for candidate in [path.to_path_buf(), path.join("assets")] {
        if candidate.join("indexes").is_dir() && candidate.join("objects").is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// Ordena os índices da instalação do mais promissor para o menos:
/// nome numérico maior primeiro (`26.json` > `17.json` > `5.json`,
/// é assim que o launcher numera), depois o mais recente, depois o
/// nome. Quem chama tenta na ordem até um resolver sons de verdade.
fn sorted_index_files(indexes_dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(indexes_dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension().and_then(|e| e.to_str()) == Some("json")
                })
                .collect()
        })
        .unwrap_or_default();
    let numeric = |path: &Path| -> u64 {
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| stem.parse::<u64>().ok())
            .unwrap_or(0)
    };
    let modified = |path: &Path| -> std::time::SystemTime {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .unwrap_or(std::time::UNIX_EPOCH)
    };
    files.sort_by(|a, b| {
        numeric(b)
            .cmp(&numeric(a))
            .then_with(|| modified(b).cmp(&modified(a)))
            .then_with(|| b.cmp(a))
    });
    files
}

/// Um índice da instalação já avaliado: o que ele lista, o que
/// existe de verdade e quantos eventos isso cobre sozinho.
struct IndexEval {
    name: String,
    /// Ordem de preferência original (numérico maior primeiro):
    /// só desempata cobertura igual.
    order: usize,
    /// Sons listados no índice (sem o sounds.json).
    listed: usize,
    /// Listados mas ausentes em `objects/` (versão não baixada
    /// por inteiro, cópia parcial…): é o sintoma clássico de
    /// "alguns sons não mudaram" com índice novo parcial.
    missing: usize,
    resolved: Vec<(String, FileRef)>,
    sounds_json: Option<Vec<u8>>,
    coverage: usize,
}

fn evaluate_index(
    name: String,
    order: usize,
    listed: usize,
    resolved: Vec<(String, FileRef)>,
    sounds_json: Option<Vec<u8>>,
    warnings: &mut Vec<String>,
) -> IndexEval {
    let present: std::collections::HashSet<&str> =
        resolved.iter().map(|(logical, _)| logical.as_str()).collect();
    let parsed = match &sounds_json {
        Some(bytes) => match parse_sounds_json(bytes) {
            Ok(parsed) => parsed,
            Err(error) => {
                warnings.push(format!("sounds.json do indice {name} ignorado ({error})"));
                SoundsJson::new()
            }
        },
        None => SoundsJson::new(),
    };
    let coverage = coverage_count(&|logical| present.contains(logical), &parsed);
    IndexEval {
        missing: listed.saturating_sub(resolved.len()),
        name,
        order,
        listed,
        resolved,
        sounds_json,
        coverage,
    }
}

/// Escolhe o índice primário pela MAIOR cobertura real de
/// eventos (não o primeiro que resolve >0 — um índice novo com
/// poucos objects baixados calava o antigo completo) e MESCLA
/// os demais por cima só nos buracos: arquivo que o primário
/// tem, o primário manda; o que falta nele e outro índice tem,
/// entra. O `sounds.json` é o do primário (coerente com a
/// cobertura dele); só se o primário não tiver é que o de outro
/// índice entra, e o log diz qual foi. Devolve a descrição
/// para a fonte (`indice 26.json + 27.json completando`).
fn merge_evaluated_indexes(
    evals: Vec<IndexEval>,
    builder: &mut IndexBuilder,
    warnings: &mut Vec<String>,
    diagnostics: &mut Vec<String>,
) -> Option<String> {
    let total = mappable_sounds().len();
    for eval in &evals {
        diagnostics.push(format!(
            "indice {}: {}/{} sons listados presentes, cobre {}/{} \
             eventos sozinho{}{}",
            eval.name,
            eval.resolved.len(),
            eval.listed,
            eval.coverage,
            total,
            if eval.missing > 0 {
                format!(" ({} arquivos do indice ausentes em objects/)", eval.missing)
            } else {
                String::new()
            },
            if eval.sounds_json.is_some() { ", com sounds.json" } else { "" },
        ));
        if eval.resolved.is_empty() {
            warnings.push(format!(
                "indice {} nao resolveu nenhum som em objects/; ignorando",
                eval.name
            ));
        }
    }
    let primary_order = evals
        .iter()
        .filter(|eval| !eval.resolved.is_empty())
        .max_by(|a, b| {
            (a.coverage, a.resolved.len())
                .cmp(&(b.coverage, b.resolved.len()))
                // Empate: ordem de preferência menor (numérico maior).
                .then_with(|| b.order.cmp(&a.order))
        })
        .map(|eval| eval.order)?;
    // Primário primeiro; depois os outros na ordem de preferência.
    let mut ordered: Vec<&IndexEval> = evals.iter().collect();
    ordered.sort_by_key(|eval| (eval.order != primary_order, eval.order));
    let mut description = String::new();
    let mut completando: Vec<String> = Vec::new();
    let sounds_json_preexistente = builder.sounds_json.is_some();
    let mut sounds_json_from: Option<(String, bool)> = None;
    for eval in ordered {
        if eval.resolved.is_empty() {
            continue;
        }
        let is_primary = eval.order == primary_order;
        let mut contributed = 0usize;
        for (logical, file) in &eval.resolved {
            // Prioridade canônica; empate mantém quem entrou
            // primeiro (o primário), então os demais só completam.
            if !builder.files.contains_key(logical) {
                contributed += 1;
            }
            builder.add(logical, 3, file.clone());
        }
        if let Some(bytes) = &eval.sounds_json {
            if sounds_json_from.is_none() {
                sounds_json_from = Some((eval.name.clone(), is_primary));
            }
            builder.add_sounds_json(bytes.clone(), 3);
        }
        if is_primary {
            description = format!("indice {}", eval.name);
        } else if contributed > 0 {
            completando.push(format!("{} (+{contributed} arquivos)", eval.name));
        }
    }
    if !completando.is_empty() {
        description = format!("{description} + {} completando", completando.join(", "));
    }
    match sounds_json_from {
        Some((name, _)) if sounds_json_preexistente => diagnostics.push(format!(
            "sounds.json da arvore do pacote manda; o do indice {name} nao substitui"
        )),
        Some((name, true)) => diagnostics.push(format!(
            "sounds.json usado: o do indice primario {name} (coerente com a cobertura dele)"
        )),
        Some((name, false)) => diagnostics.push(format!(
            "sounds.json usado: o do indice {name} (o primario nao tinha sounds.json)"
        )),
        None => diagnostics.push(
            "nenhum indice traz sounds.json (normal na pasta assets: \
             ele mora no jar do cliente, nao nos objects/); valem os \
             troncos fixos auditados"
                .to_string(),
        ),
    }
    Some(description)
}

/// Indexa a pasta `assets` da instalação pelos `indexes/*.json`:
/// `minecraft/sounds/…` → hash → `objects/xx/hash`. Avalia TODOS
/// os índices e mescla pela maior cobertura (ver
/// `merge_evaluated_indexes`). Devolve a descrição do(s)
/// índice(s) usado(s), se algum resolveu sons no disco.
fn index_install_assets(
    assets_root: &Path,
    builder: &mut IndexBuilder,
    warnings: &mut Vec<String>,
    diagnostics: &mut Vec<String>,
) -> Option<String> {
    let objects_dir = assets_root.join("objects");
    let mut evals: Vec<IndexEval> = Vec::new();
    for (order, index_path) in
        sorted_index_files(&assets_root.join("indexes")).into_iter().enumerate()
    {
        let name = index_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bytes = match std::fs::read(&index_path) {
            Ok(bytes) => bytes,
            Err(error) => {
                warnings.push(format!("indice {name} ilegivel ({error})"));
                continue;
            }
        };
        let objects = match parse_assets_index(&bytes) {
            Ok(objects) => objects,
            Err(error) => {
                warnings.push(format!("indice {name} invalido ({error})"));
                continue;
            }
        };
        let mut resolved: Vec<(String, FileRef)> = Vec::new();
        let mut sounds_json: Option<Vec<u8>> = None;
        let mut listed = 0usize;
        for (logical, hash) in &objects {
            let object_path = objects_dir.join(&hash[..2]).join(hash);
            if logical == "sounds.json" {
                sounds_json = std::fs::read(&object_path).ok();
            } else {
                listed += 1;
                if object_path.is_file() {
                    resolved.push((logical.clone(), FileRef::Disk(object_path)));
                }
            }
        }
        evals.push(evaluate_index(name, order, listed, resolved, sounds_json, warnings));
    }
    merge_evaluated_indexes(evals, builder, warnings, diagnostics)
}

fn read_u16(bytes: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*bytes.get(pos)?, *bytes.get(pos + 1)?]))
}

fn read_u32(bytes: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *bytes.get(pos)?,
        *bytes.get(pos + 1)?,
        *bytes.get(pos + 2)?,
        *bytes.get(pos + 3)?,
    ]))
}

/// Indexa o diretório central do zip (não extrai nada ainda: só os
/// sons que tocarem são descomprimidos, sob demanda). Mesmo
/// desenho do leitor de `texpack.rs`, aqui só para `.ogg` e
/// `sounds.json` — e, se o zip for uma cópia da pasta `assets`
/// zipada (`indexes/` + `objects/`), resolve pelo índice também.
fn index_zip(
    bytes: Vec<u8>,
    builder: &mut IndexBuilder,
    warnings: &mut Vec<String>,
    diagnostics: &mut Vec<String>,
) -> Result<(Vec<ZipEntry>, Option<String>), String> {
    let tail = bytes.len().min(65_557);
    let mut eocd = None;
    for pos in (bytes.len() - tail..=bytes.len().saturating_sub(22)).rev() {
        if read_u32(&bytes, pos) == Some(0x0605_4b50) {
            eocd = Some(pos);
            break;
        }
    }
    let eocd = eocd.ok_or("nao e ZIP (sem diretorio central)")?;
    let count = read_u16(&bytes, eocd + 10).ok_or("ZIP truncado")? as usize;
    let mut pos = read_u32(&bytes, eocd + 16).ok_or("ZIP truncado")? as usize;
    let mut entries: Vec<ZipEntry> = Vec::new();
    // Entradas cruas para o caso assets-zipado (indexes/objects).
    let mut raw: HashMap<String, usize> = HashMap::new();
    for _ in 0..count {
        if read_u32(&bytes, pos) != Some(0x0201_4b50) {
            break;
        }
        let method = read_u16(&bytes, pos + 10).ok_or("ZIP truncado")?;
        let crc = read_u32(&bytes, pos + 16).ok_or("ZIP truncado")?;
        let mut compressed_size = read_u32(&bytes, pos + 20).ok_or("ZIP truncado")? as u64;
        let mut uncompressed_size = read_u32(&bytes, pos + 24).ok_or("ZIP truncado")? as u64;
        let name_len = read_u16(&bytes, pos + 28).ok_or("ZIP truncado")? as usize;
        let extra_len = read_u16(&bytes, pos + 30).ok_or("ZIP truncado")? as usize;
        let comment_len = read_u16(&bytes, pos + 32).ok_or("ZIP truncado")? as usize;
        let mut local_offset = read_u32(&bytes, pos + 42).ok_or("ZIP truncado")? as u64;
        let name_start = pos + 46;
        let name = String::from_utf8_lossy(
            bytes.get(name_start..name_start + name_len).ok_or("ZIP truncado")?,
        )
        .replace('\\', "/");
        // ZIP64: tamanhos/offset reais moram no extra field 0x0001.
        if compressed_size == 0xffff_ffff
            || uncompressed_size == 0xffff_ffff
            || local_offset == 0xffff_ffff
        {
            let mut extra = name_start + name_len;
            let extra_end = extra + extra_len;
            while extra + 4 <= extra_end {
                let tag = read_u16(&bytes, extra).unwrap_or(0);
                let size = read_u16(&bytes, extra + 2).unwrap_or(0) as usize;
                if tag == 0x0001 {
                    let mut field = extra + 4;
                    let mut take64 = |current: u64| -> u64 {
                        if current == 0xffff_ffff {
                            let value = bytes
                                .get(field..field + 8)
                                .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
                                .unwrap_or(0);
                            field += 8;
                            value
                        } else {
                            current
                        }
                    };
                    uncompressed_size = take64(uncompressed_size);
                    compressed_size = take64(compressed_size);
                    local_offset = take64(local_offset);
                }
                extra += 4 + size;
            }
        }
        pos = name_start + name_len + extra_len + comment_len;
        if name.ends_with('/') {
            continue;
        }
        let local = local_offset as usize;
        if read_u32(&bytes, local) != Some(0x0403_4b50) {
            continue;
        }
        let local_name_len = read_u16(&bytes, local + 26).unwrap_or(0) as usize;
        let local_extra_len = read_u16(&bytes, local + 28).unwrap_or(0) as usize;
        let data_start = local + 30 + local_name_len + local_extra_len;
        let data_end = data_start + compressed_size as usize;
        if data_end > bytes.len() {
            continue;
        }
        let entry_index = entries.len();
        entries.push(ZipEntry {
            method,
            crc,
            compressed: data_start..data_end,
            uncompressed_size,
        });
        let normalized =
            name.trim_start_matches("./").trim_start_matches('/').to_string();
        raw.entry(normalized.clone()).or_insert(entry_index);
        if let Some((logical, priority)) = logical_sound_path(&normalized) {
            builder.add(&logical, priority, FileRef::Zip(entry_index));
        }
    }
    // sounds.json do zip (extrai já: é pequeno e manda no mapeamento).
    for (name, &entry_index) in &raw {
        if let Some(priority) = sounds_json_priority(name) {
            if let Ok(json_bytes) = extract_zip_entry(&bytes, &entries[entry_index]) {
                builder.add_sounds_json(json_bytes, priority);
            }
        }
    }
    // Zip da pasta assets da instalação: indexes/*.json +
    // objects/. Igual à pasta: avalia TODOS os índices, primário
    // pela maior cobertura de eventos e os demais completando os
    // buracos (antes era o primeiro índice com >0 sons, mesmo
    // parcial, e o resto ficava procedural sem explicação).
    let mut index_names: Vec<&String> = raw
        .keys()
        .filter(|name| {
            (name.starts_with("indexes/") || name.contains("/indexes/"))
                && name.ends_with(".json")
        })
        .collect();
    // Nome numérico maior primeiro, como na pasta da instalação
    // (só desempata cobertura igual).
    let numeric = |name: &str| -> u64 {
        name.rsplit('/')
            .next()
            .and_then(|file| file.strip_suffix(".json"))
            .and_then(|stem| stem.parse::<u64>().ok())
            .unwrap_or(0)
    };
    index_names.sort_by(|a, b| numeric(b).cmp(&numeric(a)).then_with(|| b.cmp(a)));
    let mut evals: Vec<IndexEval> = Vec::new();
    for (order, index_name) in index_names.into_iter().enumerate() {
        let Some(&entry_index) = raw.get(index_name) else { continue };
        let Ok(index_bytes) = extract_zip_entry(&bytes, &entries[entry_index]) else {
            warnings.push(format!("indice {index_name} do zip ilegivel"));
            continue;
        };
        let Ok(objects) = parse_assets_index(&index_bytes) else {
            warnings.push(format!("indice {index_name} do zip invalido"));
            continue;
        };
        // Prefixo antes de indexes/ (ex. "assets/"), para achar os
        // objects/ irmãos dentro do zip.
        let prefix = index_name
            .rsplit_once("indexes/")
            .map(|(before, _)| before.to_string())
            .unwrap_or_default();
        let mut resolved: Vec<(String, FileRef)> = Vec::new();
        let mut sounds_json: Option<Vec<u8>> = None;
        let mut listed = 0usize;
        for (logical, hash) in &objects {
            let object_name = format!("{prefix}objects/{}/{hash}", &hash[..2]);
            if logical == "sounds.json" {
                if let Some(&object_index) = raw.get(&object_name) {
                    sounds_json =
                        extract_zip_entry(&bytes, &entries[object_index]).ok();
                }
            } else {
                listed += 1;
                if let Some(&object_index) = raw.get(&object_name) {
                    resolved.push((logical.clone(), FileRef::Zip(object_index)));
                }
            }
        }
        let short_name = index_name
            .rsplit('/')
            .next()
            .unwrap_or(index_name)
            .to_string();
        evals.push(evaluate_index(
            short_name,
            order,
            listed,
            resolved,
            sounds_json,
            warnings,
        ));
    }
    let description =
        merge_evaluated_indexes(evals, builder, warnings, diagnostics);
    Ok((entries, description))
}

fn extract_zip_entry(bytes: &[u8], entry: &ZipEntry) -> Result<Vec<u8>, String> {
    if entry.uncompressed_size > 128 * 1024 * 1024 {
        return Err("entrada ZIP grande demais".into());
    }
    let compressed = bytes.get(entry.compressed.clone()).ok_or("entrada ZIP truncada")?;
    let out = match entry.method {
        0 => compressed.to_vec(),
        // Inflate próprio já testado nas texturas.
        8 => crate::texpack::inflate(compressed)?,
        other => return Err(format!("metodo ZIP nao suportado: {other}")),
    };
    if crate::texpack::crc32(&out) != entry.crc {
        return Err("CRC da entrada ZIP nao confere".into());
    }
    Ok(out)
}

/// Carrega e indexa o pacote de `path` (pasta ou zip). Erro só se a
/// fonte nem abrir; som faltante/quebrado vira fallback procedural,
/// nunca derruba o jogo. Pacote com zero sons volta `Ok` vazio —
/// quem chama (`load_first`) tenta o próximo candidato.
pub fn load_from_path(path: &Path, sample_rate: u32) -> Result<SoundPack, String> {
    let mut builder = IndexBuilder::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut diagnostics: Vec<String> = Vec::new();
    let mut zip: Option<(Arc<Vec<u8>>, Vec<ZipEntry>)> = None;
    let mut source = path.display().to_string();
    if path.is_dir() {
        if let Some(assets_root) = install_assets_root(path) {
            // Instalação: índice + objects. A árvore extraída, se
            // existir ao lado (assets/minecraft/sounds), completa
            // sem sobrescrever o canônico (prioridade menor).
            if let Some(description) = index_install_assets(
                &assets_root,
                &mut builder,
                &mut warnings,
                &mut diagnostics,
            ) {
                source = format!("{} ({description})", path.display());
            }
            // Varre a partir da raiz de cada layout para o caminho
            // lógico sair certo (minecraft/sounds/… ou sounds/…),
            // sem repetir a mesma raiz e sem nunca subir para a
            // pasta pai do pacote.
            let mut scan_roots: Vec<PathBuf> = Vec::new();
            for (root, tree) in [
                (
                    assets_root.clone(),
                    assets_root.join("minecraft").join("sounds"),
                ),
                (path.to_path_buf(), path.join("minecraft").join("sounds")),
                (path.to_path_buf(), path.join("sounds")),
            ] {
                if tree.is_dir() && !scan_roots.contains(&root) {
                    scan_roots.push(root);
                }
            }
            for root in scan_roots {
                index_folder_tree(&root, &mut builder);
            }
        } else {
            index_folder_tree(path, &mut builder);
        }
    } else {
        let bytes =
            std::fs::read(path).map_err(|e| format!("ler {}: {e}", path.display()))?;
        let (entries, description) =
            index_zip(bytes.clone(), &mut builder, &mut warnings, &mut diagnostics)?;
        if let Some(description) = description {
            source = format!("{} ({description})", path.display());
        }
        zip = Some((Arc::new(bytes), entries));
    }
    let (files, sounds_json_bytes) = builder.finish();
    let sounds_json = match sounds_json_bytes {
        Some(bytes) => match parse_sounds_json(&bytes) {
            Ok(parsed) => parsed,
            Err(error) => {
                warnings.push(format!("sounds.json ignorado ({error})"));
                SoundsJson::new()
            }
        },
        None => SoundsJson::new(),
    };
    warnings.sort();
    warnings.dedup();
    warnings.truncate(8);
    Ok(SoundPack {
        source,
        sample_rate: sample_rate.max(8_000),
        files,
        zip,
        sounds_json,
        cache: HashMap::new(),
        note_cache:HashMap::new(),note_cache_frames:0,
        warnings,
        diagnostics,
        decode_failures: Vec::new(),
    })
}

// ---------------------------------------------------------------------
// Decodificação (lewton) + cache + escolha de variante
// ---------------------------------------------------------------------

/// Decodifica um `.ogg` Vorbis para mono f32 reamostrado para
/// `target_rate`. Estéreo vira média dos canais (o mixer é mono
/// com pan próprio). Erro = arquivo quebrado/não-Vorbis: quem
/// chama cai para o procedural.
pub fn decode_ogg(bytes: &[u8], target_rate: u32) -> Result<Vec<f32>, String> {
    if bytes.len() > MAX_OGG_BYTES {
        return Err(format!(".ogg grande demais ({} bytes)", bytes.len()));
    }
    let mut reader = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("ogg invalido: {e}"))?;
    let native_rate = reader.ident_hdr.audio_sample_rate.max(1);
    let channels = (reader.ident_hdr.audio_channels as usize).max(1);
    let max_frames = native_rate as usize * MAX_OGG_SECONDS;
    let mut mono: Vec<f32> = Vec::new();
    loop {
        match reader.read_dec_packet_itl() {
            Ok(Some(packet)) => {
                for frame in packet.chunks(channels) {
                    let sum: f32 = frame.iter().map(|s| *s as f32 / 32768.0).sum();
                    mono.push((sum / frame.len() as f32).clamp(-1.0, 1.0));
                    if mono.len() >= max_frames {
                        break;
                    }
                }
                if mono.len() >= max_frames {
                    break;
                }
            }
            Ok(None) => break,
            Err(error) => {
                // Pacote quebrado no meio: o que já decodificou
                // ainda toca; nada decodificado é erro de verdade.
                if mono.is_empty() {
                    return Err(format!("ogg quebrado: {error}"));
                }
                break;
            }
        }
    }
    if mono.is_empty() {
        return Err("ogg sem amostras".into());
    }
    Ok(resample(&mono, native_rate, target_rate.max(8_000)))
}

/// Reamostragem linear (suficiente para efeito curto; pitch de
/// variação usa o mesmo caminho).
fn resample(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || samples.is_empty() {
        return samples.to_vec();
    }
    let out_len = (samples.len() as u64 * to_rate as u64 / from_rate as u64).max(1) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * from_rate as f64 / to_rate as f64;
        let index = pos.floor() as usize;
        let frac = (pos - index as f64) as f32;
        let a = samples[index.min(samples.len() - 1)];
        let b = samples[(index + 1).min(samples.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    out
}

/// Aplica pitch (0,94..1,06 típico) reamostrando: pitch maior =
/// mais agudo e mais curto, como no vanilla.
fn pitched(samples: &[f32], pitch: f32) -> Vec<f32> {
    if (pitch - 1.0).abs() < 0.001 || samples.is_empty() {
        return samples.to_vec();
    }
    let out_len = ((samples.len() as f32 / pitch) as usize).max(1);
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f32 * pitch;
        let index = pos.floor() as usize;
        let frac = pos - index as f32;
        let a = samples[index.min(samples.len() - 1)];
        let b = samples[(index + 1).min(samples.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    out
}

/// Escolha resolvida: arquivo lógico + volume/pitch do
/// `sounds.json` (1.0/1.0 no mapeamento fixo).
#[derive(Clone)]
struct Pick {
    logical: String,
    volume: f32,
    pitch: f32,
}

/// Variantes presentes de um tronco: `<tronco>.ogg` e
/// `<tronco>1.ogg`…`<tronco>16.ogg`, em ordem. `has` diz se o
/// caminho lógico existe (pacote carregado ou índice avaliado).
fn variants_in(has: &dyn Fn(&str) -> bool, stem: &str) -> Vec<String> {
    let mut variants = Vec::new();
    let plain = format!("sounds/{stem}.ogg");
    if has(&plain) {
        variants.push(plain);
    }
    for n in 1..=MAX_VARIANT {
        let numbered = format!("sounds/{stem}{n}.ogg");
        if has(&numbered) {
            variants.push(numbered);
        }
    }
    variants
}

/// Entradas do `sounds.json` para os eventos dados, resolvendo
/// referências `"type": "event"` (profundidade limitada) e
/// ficando só com arquivos que existem.
fn sounds_json_picks_in(
    has: &dyn Fn(&str) -> bool,
    sounds_json: &SoundsJson,
    events: &[&str],
    depth: usize,
) -> Vec<Pick> {
    if depth > 4 {
        return Vec::new();
    }
    for event in events {
        let Some(entries) = sounds_json.get(*event) else {
            continue;
        };
        let mut picks = Vec::new();
        for entry in entries {
            if entry.is_event_ref {
                // Referência a outro evento (pode ter namespace).
                let target = entry.name.rsplit(':').next().unwrap_or(&entry.name);
                picks.extend(sounds_json_picks_in(has, sounds_json, &[target], depth + 1));
            } else {
                let name = entry.name.rsplit(':').next().unwrap_or(&entry.name);
                let name = name.strip_prefix("sounds/").unwrap_or(name);
                let logical = if name.to_ascii_lowercase().ends_with(".ogg") {
                    format!("sounds/{name}")
                } else {
                    format!("sounds/{name}.ogg")
                };
                if has(&logical) {
                    picks.push(Pick {
                        logical,
                        volume: entry.volume.clamp(0.0, 2.0),
                        pitch: entry.pitch.clamp(0.5, 2.0),
                    });
                }
            }
        }
        if !picks.is_empty() {
            return picks;
        }
    }
    Vec::new()
}

/// Todas as escolhas possíveis de um evento, em ordem de
/// tentativa: grupo principal (`sounds.json`, senão o primeiro
/// tronco com variante) girado pelo `seed` — cada toque sorteia
/// uma variante — seguido dos troncos alternativos. Quem toca
/// percorre a lista até um arquivo decodificar: uma variante
/// quebrada não cala o evento inteiro nem volta ao procedural
/// se outra variante/tronco estiver bom.
fn picks_all_in(
    has: &dyn Fn(&str) -> bool,
    sounds_json: &SoundsJson,
    events: &[&str],
    stems: &[&str],
    seed: u64,
) -> Vec<Pick> {
    let mut primary = sounds_json_picks_in(has, sounds_json, events, 0);
    let mut rest: Vec<Pick> = Vec::new();
    for stem in stems {
        let variants: Vec<Pick> = variants_in(has, stem)
            .into_iter()
            .map(|logical| Pick { logical, volume: 1.0, pitch: 1.0 })
            .collect();
        if primary.is_empty() && !variants.is_empty() {
            primary = variants;
        } else {
            rest.extend(variants);
        }
    }
    if !primary.is_empty() {
        let rotate = (seed % primary.len() as u64) as usize;
        primary.rotate_left(rotate);
    }
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Pick> = Vec::new();
    for pick in primary.into_iter().chain(rest) {
        if !seen.contains(&pick.logical) {
            seen.push(pick.logical.clone());
            out.push(pick);
        }
    }
    out
}

/// Quantos eventos mapeáveis um conjunto de arquivos (+
/// `sounds.json` dele) cobre. É a régua para escolher/mesclar
/// índices e candidatos: cobertura real de eventos, não
/// "primeiro com algum som".
fn coverage_count(has: &dyn Fn(&str) -> bool, sounds_json: &SoundsJson) -> usize {
    mappable_sounds()
        .into_iter()
        .filter(|sound| {
            !picks_all_in(has, sounds_json, vanilla_events(*sound), candidate_stems(*sound), 0)
                .is_empty()
        })
        .count()
}

impl SoundPack {
    fn picks_all(&self, events: &[&str], stems: &[&str], seed: u64) -> Vec<Pick> {
        picks_all_in(
            &|logical| self.files.contains_key(logical),
            &self.sounds_json,
            events,
            stems,
            seed,
        )
    }

    fn pick(&self, events: &[&str], stems: &[&str], seed: u64) -> Option<Pick> {
        self.picks_all(events, stems, seed).into_iter().next()
    }

    /// Arquivo que tocaria para este som/seed (diagnóstico/teste).
    pub fn chosen_file(&self, sound: Sound, seed: u64) -> Option<String> {
        self.pick(vanilla_events(sound), candidate_stems(sound), seed)
            .map(|pick| pick.logical)
    }

    /// Uma faixa de música já indexada. Abre e decodifica fora do
    /// mixer; não usa o cache mono de efeitos curtos. A seleção é
    /// experimental (não é o calendário/bioma do Minecraft).
    pub fn local_music(&self, seed:u64)->Option<(String, crate::music_stream::MusicStream)>{
        let mut picks=self.picks_all(&["music.game"],&[],seed);
        if picks.is_empty(){
            let mut names:Vec<_>=self.files.keys().filter(|p|p.starts_with("sounds/music/game/")&&p.ends_with(".ogg")).cloned().collect();
            names.sort();
            if !names.is_empty(){let i=(seed%names.len()as u64)as usize;names.rotate_left(i);}
            picks=names.into_iter().map(|logical|Pick{logical,volume:1.,pitch:1.}).collect();
        }
        self.open_local_stream(picks.into_iter().next()?.logical,0)
    }
    /// Evento proveniente do catálogo local (ex.: disco da jukebox).
    /// O fallback é apenas uma chave já indexada no pacote; nunca
    /// caminho arbitrário no disco. Sem evento/arquivo retorna None.
    pub fn stream_local_event(&self,event:&str,fallback_indexed:Option<&str>,seed:u64)
        ->Option<(String,crate::music_stream::MusicStream)>{
        self.stream_local_event_from(event,fallback_indexed,seed,0)
    }
    pub fn stream_local_event_from(&self,event:&str,fallback_indexed:Option<&str>,seed:u64,start_frame:u64)
        ->Option<(String,crate::music_stream::MusicStream)>{
        self.open_local_stream(self.local_event_file(event,fallback_indexed,seed)?,start_frame)
    }
    /// Resolve an indexed local file without reading or decoding its bytes.
    pub fn local_event_file(&self,event:&str,fallback_indexed:Option<&str>,seed:u64)->Option<String>{
        let event=event.strip_prefix("minecraft:").unwrap_or(event);
        if event.is_empty()||event.len()>128||!event.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'-'|b'.'|b'/')){return None;}
        self.picks_all(&[event],&[],seed).into_iter().next().map(|p|p.logical)
            .or_else(||fallback_indexed.filter(|name|self.files.contains_key(*name)).map(str::to_owned))
    }
    fn open_local_stream(&self,logical:String,start_frame:u64)->Option<(String,crate::music_stream::MusicStream)>{
        let source=self.files.get(&logical)?.clone();
        let rate=self.sample_rate;
        let stream=match source{
            FileRef::Disk(path)=>crate::music_stream::MusicStream::start_at(move||{
                use std::io::Read;
                let mut f=std::fs::File::open(&path).map_err(|e|e.to_string())?;
                let mut bytes=Vec::new();
                f.by_ref().take(crate::music_stream::MAX_ENCODED_BYTES as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
                Ok(bytes)
            },rate,start_frame),
            FileRef::Zip(index)=>{
                let (bytes,entries)=self.zip.as_ref()?;
                let bytes=Arc::clone(bytes);let entry=entries.get(index)?.clone();
                crate::music_stream::MusicStream::start_at(move||extract_zip_entry(&bytes,&entry),rate,start_frame)
            }
        }.ok()?;
        Some((logical,stream))
    }

    /// Lê os bytes crus de um arquivo lógico indexado.
    fn read_bytes(&self, logical: &str) -> Result<Vec<u8>, String> {
        match self.files.get(logical) {
            Some(FileRef::Disk(path)) => {
                let meta = std::fs::metadata(path)
                    .map_err(|e| format!("{logical}: {e}"))?;
                if meta.len() > MAX_OGG_BYTES as u64 {
                    return Err(format!("{logical}: grande demais"));
                }
                std::fs::read(path).map_err(|e| format!("{logical}: {e}"))
            }
            Some(FileRef::Zip(index)) => {
                let (bytes, entries) =
                    self.zip.as_ref().ok_or("zip sumiu do pacote")?;
                let entry = entries.get(*index).ok_or("entrada do zip sumiu")?;
                extract_zip_entry(bytes, entry)
                    .map_err(|e| format!("{logical}: {e}"))
            }
            None => Err(format!("{logical}: nao indexado")),
        }
    }

    /// Amostras decodificadas (cacheadas) de um arquivo lógico.
    /// `None` = quebrado/ilegível: aviso UMA vez nomeando o
    /// evento e o arquivo (antes o aviso nem sempre dizia qual
    /// som tinha voltado ao procedural), fallback depois.
    fn decoded(&mut self, logical: &str, label: &str) -> Option<Arc<Vec<f32>>> {
        if let Some(cached) = self.cache.get(logical) {
            return cached.clone();
        }
        let result = self
            .read_bytes(logical)
            .and_then(|bytes| decode_ogg(&bytes, self.sample_rate))
            .map(Arc::new);
        match result {
            Ok(samples) => {
                self.cache.insert(logical.to_string(), Some(Arc::clone(&samples)));
                Some(samples)
            }
            Err(error) => {
                let failure = format!("{label} ({logical}): {error}");
                crate::diag::warn(&format!(
                    "sons externos: decode falhou para {failure}; \
                     tentando outra variante/tronco, senao fallback do evento"
                ));
                self.decode_failures.push(failure);
                self.cache.insert(logical.to_string(), None);
                None
            }
        }
    }

    /// Amostras prontas para o mixer + fator de ganho deste toque,
    /// ou `None` para o chamador usar o fallback do evento. A
    /// variação de pitch/volume por seed imita o vanilla (nunca
    /// dois toques idênticos). Variante quebrada cai para a
    /// próxima da lista antes de desistir para o fallback do evento.
    pub fn samples_for(&mut self, sound: Sound, seed: u64) -> Option<(Vec<f32>, f32)> {
        let label = sound_label(sound);
        for pick in self.picks_all(vanilla_events(sound), candidate_stems(sound), seed) {
            let Some(base) = self.decoded(&pick.logical, &label) else {
                continue;
            };
            if let Sound::NoteBlock(i,n)=sound {
                if n>=crate::note_block::NOTES{return None;}
                let pitch=pick.pitch*if i.tunable(){crate::note_block::pitch(n)}else{1.};
                let gain=pick.volume*event_gain(sound);
                let key=(pick.logical.clone(),pitch.to_bits());
                if let Some(wave)=self.note_cache.get(&key){return Some((wave.clone(),gain));}
                let wave=pitched(&base,pitch);
                if self.note_cache.len()<256&&self.note_cache_frames+wave.len()<=8*1024*1024 {
                    self.note_cache_frames+=wave.len();self.note_cache.insert(key,wave.clone());
                }
                return Some((wave,gain));
            }
            // Variação determinística a partir do seed (bits altos,
            // para não correlacionar com a escolha da variante).
            let mut rng = crate::audio::AudioRng::new(seed ^ 0x50_4e_44_50_41_43_4b_21);
            let pitch = pick.pitch * (0.94 + rng.next_unit() * 0.12);
            let volume = pick.volume * event_gain(sound) * (0.92 + rng.next_unit() * 0.08);
            return Some((pitched(&base, pitch), volume));
        }
        None
    }

    /// Chuva externa em loop (crossfade nas pontas para repetir
    /// sem clique), ou `None` para a chuva procedural.
    pub fn rain_samples(&mut self, seed: u64) -> Option<Vec<f32>> {
        for pick in self.picks_all(RAIN_EVENTS, RAIN_STEMS, seed) {
            if let Some(base) = self.decoded(&pick.logical, "chuva") {
                return Some(make_loopable(&base, self.sample_rate));
            }
        }
        None
    }
}

/// Mistura o fim no começo (crossfade de até 0,25 s) para o loop
/// repetir sem clique, encurtando o trecho pelo tamanho do fade —
/// mesmo truque da chuva procedural.
fn make_loopable(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    let fade = ((sample_rate / 4) as usize).min(samples.len() / 4);
    if fade == 0 {
        return samples.to_vec();
    }
    let keep = samples.len() - fade;
    let mut out = samples[..keep].to_vec();
    for i in 0..fade {
        let f = i as f32 / fade as f32;
        out[i] = samples[i] * f + samples[keep + i] * (1.0 - f);
    }
    out
}


#[cfg(test)]
mod java_install_discovery_test {
    use super::*;

    #[test]
    fn instala_so_quando_ha_indice_e_objetos_preservando_prioridade() {
        let root = std::env::temp_dir().join(format!(
            "techcraft-descoberta-sons-{}",
            std::process::id(),
        ));
        let assets = root.join(".minecraft").join("assets");
        let explicit = root.join("custom.zip");
        let mut candidates = vec![explicit.clone()];

        append_java_assets(&mut candidates,None,&[]);
        append_java_assets(&mut candidates,None,&[PathBuf::from("relativo")]);
        assert_eq!(candidates, [explicit.clone()]);
        std::fs::create_dir_all(assets.join("indexes")).unwrap();
        append_java_assets(&mut candidates,None,&[root.join(".minecraft")]);
        assert_eq!(candidates, [explicit.clone()]);
        std::fs::create_dir_all(assets.join("objects")).unwrap();
        append_java_assets(&mut candidates,None,&[root.join(".minecraft")]);
        append_java_assets(&mut candidates,None,&[root.join(".minecraft")]);
        assert_eq!(candidates, [explicit, assets]);
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
#[test]
fn sweet_berry_pick_uses_local_event_or_silence(){
    assert_eq!(vanilla_events(Sound::BerryPick),&["block.sweet_berry_bush.pick_berries"]);
    assert_eq!(candidate_stems(Sound::BerryPick),&["item/sweet_berries/pick_from_bush"]);
    assert_eq!(candidate_stems(Sound::BerryHurt),&["entity/player/hurt/berrybush_hurt"]);
    assert_eq!(candidate_stems(Sound::BlockBreak(Material::BerryBush)),&["block/sweet_berry_bush/break"]);
    assert_eq!(candidate_stems(Sound::BlockPlace(Material::BerryBush)),&["block/sweet_berry_bush/place"]);
    assert_eq!(vanilla_events(Sound::BlockHit(Material::BerryBush)),&["block.grass.hit"]);
    assert_eq!(vanilla_events(Sound::Step(Material::BerryBush)),&["block.grass.step"]);
    assert!(crate::audio::synth(Sound::BerryPick,44100,1).is_empty());
    assert_eq!(vanilla_events(Sound::BlockBreak(Material::BerryBush)),&["block.sweet_berry_bush.break"]);
    assert_eq!(vanilla_events(Sound::BlockPlace(Material::BerryBush)),&["block.sweet_berry_bush.place"]);
    assert_eq!(vanilla_events(Sound::BerryHurt),&["entity.player.hurt_sweet_berry_bush"]);
    println!("SWEET_BERRY_SOUND_OK local_event=1 absent_silent=1");
}


#[cfg(all(test,feature="qa-resident-cure-clock"))]
#[test]
fn resident_cure_sound_events_local_only(){
    for (sound,event) in [(Sound::ZombieVillagerCure,"entity.zombie_villager.cure"),(Sound::ZombieVillagerConverted,"entity.zombie_villager.converted")]{
        assert_eq!(vanilla_events(sound), &[event]);
        assert!(candidate_stems(sound).is_empty());
        assert!(crate::audio::synth(sound,48000,7).is_empty());
    }
}
