//! Dados vanilla externos locais (decisão do David, 2026-12-12):
//! "pega oq dá e adapta oq não dá".
//!
//! O que existe como arquivo na cópia dele (lang, receitas, loot,
//! tags), o jogo lê em runtime e aproveita; o que não existe como
//! arquivo (modelos de entidade, IA, física, comportamento),
//! replicamos com código próprio. Regra dura, igual ao `texpack`:
//! nenhum asset de terceiros é embutido nem distribuído — este
//! módulo só lê, uma única vez na abertura, um arquivo/pasta que o
//! próprio David colocou ao lado do executável, converte para
//! tabelas compactas próprias (bake) e descarta o resto. Sem
//! arquivo, tudo continua com os dados próprios. Custo por frame:
//! zero (bake na abertura, antes do primeiro frame; drop/craft são
//! eventos raros, nunca caminho de frame).
//!
//! O que é aproveitado:
//! - `assets/minecraft/lang/pt_br.json`: nomes oficiais pt-BR com
//!   acento/maiúscula para itens/blocos/mobs que têm equivalente
//!   claro (ver `NAME_MAP`). Atenção: o `.jar` do cliente NÃO contém
//!   o pt_br (só `en_us.json`); as outras línguas vivem nos
//!   `assets/objects` do launcher, endereçadas pelo índice em
//!   `assets/indexes/*.json`. Por isso a fonte também aceita uma
//!   pasta `assets` do launcher (indexes+objects) e mescla fontes:
//!   receitas podem vir do jar e o pt_br da pasta `assets`.
//! - `data/minecraft/tags/{block,item,entity_type}/**`: tags
//!   resolvidas recursivamente (teto de profundidade, ciclo
//!   detectado) e bakeadas em conjuntos por bloco/item/mob nosso.
//!   Destrava ingrediente de receita sem tabela manual e a
//!   ferramenta certa (`mineable/*` + `needs_*_tool`).
//! - `data/minecraft/recipe/*.json` (1.21+; `recipes/` pré-1.21):
//!   receitas shaped/shapeless/smelting convertidas e **mescladas**
//!   com as nossas no runtime (crafting e fornalha). Conflito de
//!   mesma grade/entrada: a receita própria vence (preserva
//!   tech/cinética/digital e adaptações documentadas), a vanilla
//!   duplicada/conflitante é contada e registrada, nunca entra
//!   silenciosamente.
//! - `assets/minecraft/{models/block,blockstates}/*.json`: forma
//!   oficial dos blocos não-cubo nossos, bakeada em quads compactos
//!   (ver `vanilla_model.rs`); só os modelos do mapa explícito e a
//!   cadeia de `parent` deles são lidos, o resto nem é extraído.
//! - `data/minecraft/loot_table/{blocks,entities,chests}/**`
//!   (ver `vanilla_loot.rs`): drop de bloco/mob/baú nosso usa a
//!   tabela vanilla quando ela converte **inteira** (todo item,
//!   condição e função têm equivalente/semântica nossa); senão
//!   cai para a tabela própria daquele bloco/mob/baú. Exceções
//!   explícitas preservam adaptações sem sistema equivalente
//!   (lã da ovelha sem tosquia; tech/cinética/digital).
//!
//! Descoberta (mesmo padrão do texpack): variável de ambiente
//! `DADOS_MINECRAFT` (arquivo ou pasta; `nenhum`/`off`/vazio desliga)
//! tem prioridade; senão procura, ao lado do executável e na pasta
//! atual, os nomes de `DATA_NAMES` — os mesmos do texpack mais
//! `dados-minecraft.jar/.zip` e `assets.zip` (extraído do jar,
//! como o que o David enviou em 2026-12-12). Fontes são mescladas
//! por peça: a
//! primeira que tiver lang fornece o lang, a primeira que tiver
//! receitas fornece as receitas (o `textures.zip` do David, só com
//! texturas, é pulado sem erro).
//!
//! Sem dependências novas: parser JSON mínimo próprio (com limites
//! de tamanho/profundidade/nós) e leitor ZIP por seek (lê só o
//! diretório central e as entradas que interessam — o jar inteiro
//! nunca vai para a memória; o inflate é o `texpack::inflate`, já
//! público e testado).

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::block::{BlockId, ToolKind};
use crate::crafting::Recipe;
use crate::furnace::SmeltRecipe;
use crate::item::{ItemId, ItemRegistry};
#[path = "recipe_discovery.rs"]
pub mod recipe_discovery;
use crate::mobs::MobKind;
use crate::vanilla_loot::{ChestLootKind, LootBake, LootContext, LootTable};
use crate::vanilla_model::ModelBake;

// ------------------------------------------------------------------
// JSON mínimo próprio
// ------------------------------------------------------------------

/// Valor JSON. Objeto preserva a ordem e duplicatas (`get` devolve a
/// última ocorrência, como os parsers usuais).
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(entries) => entries
                .iter()
                .rev()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Obj(entries) => Some(entries),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
}

/// Teto de entrada do parser (lang pt_br tem ~1–2 MB; índice de
/// assets, poucos MB). Acima disso é arquivo errado ou bomba.
pub const MAX_JSON_BYTES: usize = 32 * 1024 * 1024;
const MAX_JSON_DEPTH: usize = 64;
const MAX_JSON_NODES: usize = 2_000_000;

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    nodes: usize,
}

/// Parseia JSON (objetos, arrays, strings com escapes `\uXXXX` e
/// pares surrogate, números, bool, null). Robusto a lixo: qualquer
/// malformação vira `Err` com posição, nunca panic.
pub fn parse_json(data: &[u8]) -> Result<Json, String> {
    if data.len() > MAX_JSON_BYTES {
        return Err(format!("JSON grande demais ({} bytes)", data.len()));
    }
    // BOM UTF-8 é comum em arquivo salvo no Windows.
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    let text = std::str::from_utf8(data).map_err(|_| "JSON não é UTF-8".to_string())?;
    let mut parser = JsonParser { bytes: text.as_bytes(), pos: 0, nodes: 0 };
    parser.skip_ws();
    let value = parser.value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!("lixo depois do JSON na posição {}", parser.pos));
    }
    Ok(value)
}

impl JsonParser<'_> {
    fn err(&self, msg: &str) -> String {
        format!("{msg} (posição {})", self.pos)
    }

    fn skip_ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        if self.peek() == Some(byte) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(&format!("esperava '{}'", byte as char)))
        }
    }

    fn literal(&mut self, word: &str) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(())
        } else {
            Err(self.err("literal inválido"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_JSON_DEPTH {
            return Err(self.err("JSON fundo demais"));
        }
        self.nodes += 1;
        if self.nodes > MAX_JSON_NODES {
            return Err(self.err("JSON com nós demais"));
        }
        match self.peek() {
            Some(b'{') => {
                self.pos += 1;
                let mut entries = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(Json::Obj(entries));
                }
                loop {
                    self.skip_ws();
                    let key = self.string()?;
                    self.skip_ws();
                    self.expect(b':')?;
                    self.skip_ws();
                    let value = self.value(depth + 1)?;
                    entries.push((key, value));
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            return Ok(Json::Obj(entries));
                        }
                        _ => return Err(self.err("esperava ',' ou '}'")),
                    }
                }
            }
            Some(b'[') => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                loop {
                    self.skip_ws();
                    items.push(self.value(depth + 1)?);
                    self.skip_ws();
                    match self.peek() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Ok(Json::Arr(items));
                        }
                        _ => return Err(self.err("esperava ',' ou ']'")),
                    }
                }
            }
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b't') => {
                self.literal("true")?;
                Ok(Json::Bool(true))
            }
            Some(b'f') => {
                self.literal("false")?;
                Ok(Json::Bool(false))
            }
            Some(b'n') => {
                self.literal("null")?;
                Ok(Json::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(self.err("valor JSON inesperado")),
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("");
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| self.err("número inválido"))
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut value = 0u32;
        for _ in 0..4 {
            let digit = match self.peek() {
                Some(b @ b'0'..=b'9') => u32::from(b - b'0'),
                Some(b @ b'a'..=b'f') => u32::from(b - b'a') + 10,
                Some(b @ b'A'..=b'F') => u32::from(b - b'A') + 10,
                _ => return Err(self.err("escape \\u inválido")),
            };
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let byte = self.peek().ok_or_else(|| self.err("string sem fechar"))?;
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    match self.peek() {
                        Some(b'"') => out.push('"'),
                        Some(b'\\') => out.push('\\'),
                        Some(b'/') => out.push('/'),
                        Some(b'b') => out.push('\u{0008}'),
                        Some(b'f') => out.push('\u{000C}'),
                        Some(b'n') => out.push('\n'),
                        Some(b'r') => out.push('\r'),
                        Some(b't') => out.push('\t'),
                        Some(b'u') => {
                            self.pos += 1;
                            let first = self.hex4()?;
                            if (0xD800..0xDC00).contains(&first) {
                                // Par surrogate: espera \uDC00–\uDFFF.
                                if self.bytes[self.pos..].starts_with(b"\\u") {
                                    self.pos += 2;
                                    let second = self.hex4()?;
                                    if (0xDC00..0xE000).contains(&second) {
                                        let code = 0x10000
                                            + ((first - 0xD800) << 10)
                                            + (second - 0xDC00);
                                        out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                                    } else {
                                        out.push('\u{FFFD}');
                                    }
                                } else {
                                    out.push('\u{FFFD}');
                                }
                            } else if (0xDC00..0xE000).contains(&first) {
                                out.push('\u{FFFD}');
                            } else {
                                out.push(char::from_u32(first).unwrap_or('\u{FFFD}'));
                            }
                            continue;
                        }
                        _ => return Err(self.err("escape inválido")),
                    }
                    self.pos += 1;
                }
                0x00..=0x1F => return Err(self.err("controle cru em string")),
                _ => {
                    // Copia o caractere UTF-8 inteiro (entrada já
                    // validada como UTF-8 em parse_json).
                    let rest = &self.bytes[self.pos..];
                    let len = utf8_len(rest[0]);
                    let chunk = rest.get(..len).ok_or_else(|| self.err("UTF-8 truncado"))?;
                    out.push_str(std::str::from_utf8(chunk).map_err(|_| self.err("UTF-8 inválido"))?);
                    self.pos += len;
                }
            }
        }
    }
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >> 5 == 0b110 {
        2
    } else if first >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

// ------------------------------------------------------------------
// Mapa de nomes: nosso nome PT (chave interna, sem acento) ->
// chave(s) do lang vanilla, em ordem de preferência (a primeira que
// existir no arquivo vence; alternativas cobrem renomeações entre
// versões). Só entra equivalente claro: item tech/cinética/digital
// nosso não tem equivalente e fica com o nome próprio (fallback).
// O nome nosso continua sendo a chave interna (ícone do texpack,
// classify_icon do HUD); o nome vanilla é só exibição.
// ------------------------------------------------------------------

pub const NAME_MAP: &[(&str, &[&str])] = &[
    #[cfg(feature="qa-spawn-egg-catalog")] ("ovo gerador de galinha",&["item.minecraft.chicken_spawn_egg"]),
    #[cfg(feature="qa-spawn-egg-catalog")] ("ovo gerador de vaca",&["item.minecraft.cow_spawn_egg"]),
    #[cfg(feature="qa-spawn-egg-mooshroom")] ("ovo gerador de coguvaca",&["item.minecraft.mooshroom_spawn_egg"]),
    #[cfg(feature="qa-spawn-egg-polar-bear")] ("ovo gerador de urso polar",&["item.minecraft.polar_bear_spawn_egg"]),
    #[cfg(feature="qa-spawn-egg-goat-native")] ("ovo gerador de cabra",&["item.minecraft.goat_spawn_egg"]),
    #[cfg(feature="qa-spawn-egg-catalog")] ("ovo gerador de porco",&["item.minecraft.pig_spawn_egg"]),
    #[cfg(feature="qa-spawn-egg-catalog")] ("ovo gerador de coelho",&["item.minecraft.rabbit_spawn_egg"]),
    #[cfg(feature="qa-spawn-egg-catalog")] ("ovo gerador de ovelha",&["item.minecraft.sheep_spawn_egg"]),
    ("pocao persistente de regeneracao", &["item.minecraft.lingering_potion.effect.regeneration"]),
    ("pocao persistente de regeneracao longa", &["item.minecraft.lingering_potion.effect.regeneration"]),
    ("pocao persistente de regeneracao ii", &["item.minecraft.lingering_potion.effect.regeneration"]),
    ("pocao persistente de forca", &["item.minecraft.lingering_potion.effect.strength"]),
    ("pocao persistente de forca longa", &["item.minecraft.lingering_potion.effect.strength"]),
    ("pocao persistente de forca ii", &["item.minecraft.lingering_potion.effect.strength"]),
    ("pocao persistente de velocidade", &["item.minecraft.lingering_potion.effect.swiftness"]),
    ("pocao persistente de velocidade longa", &["item.minecraft.lingering_potion.effect.swiftness"]),
    ("pocao persistente de velocidade ii", &["item.minecraft.lingering_potion.effect.swiftness"]),
    ("pocao persistente de resistencia ao fogo", &["item.minecraft.lingering_potion.effect.fire_resistance"]),
    ("pocao persistente de resistencia ao fogo longa", &["item.minecraft.lingering_potion.effect.fire_resistance"]),
    ("pocao persistente de visao noturna", &["item.minecraft.lingering_potion.effect.night_vision"]),
    ("pocao persistente de visao noturna longa", &["item.minecraft.lingering_potion.effect.night_vision"]),
    ("pocao persistente de respiracao aquatica", &["item.minecraft.lingering_potion.effect.water_breathing"]),
    ("pocao persistente de respiracao aquatica longa", &["item.minecraft.lingering_potion.effect.water_breathing"]),
    ("pocao persistente de fraqueza", &["item.minecraft.lingering_potion.effect.weakness"]),
    ("pocao persistente de fraqueza longa", &["item.minecraft.lingering_potion.effect.weakness"]),
    ("pocao persistente de veneno", &["item.minecraft.lingering_potion.effect.poison"]),
    ("pocao persistente de veneno longa", &["item.minecraft.lingering_potion.effect.poison"]),
    ("pocao persistente de veneno ii", &["item.minecraft.lingering_potion.effect.poison"]),
    ("pocao persistente de lentidao", &["item.minecraft.lingering_potion.effect.slowness"]),
    ("pocao persistente de lentidao longa", &["item.minecraft.lingering_potion.effect.slowness"]),
    ("pocao persistente de lentidao iv", &["item.minecraft.lingering_potion.effect.slowness"]),
    ("pocao persistente de salto", &["item.minecraft.lingering_potion.effect.leaping"]),
    ("pocao persistente de salto longa", &["item.minecraft.lingering_potion.effect.leaping"]),
    ("pocao persistente de salto ii", &["item.minecraft.lingering_potion.effect.leaping"]),
    ("flecha de regeneracao", &["item.minecraft.tipped_arrow.effect.regeneration"]),
    ("flecha de regeneracao longa", &["item.minecraft.tipped_arrow.effect.regeneration"]),
    ("flecha de regeneracao ii", &["item.minecraft.tipped_arrow.effect.regeneration"]),
    ("flecha de forca", &["item.minecraft.tipped_arrow.effect.strength"]),
    ("flecha de forca longa", &["item.minecraft.tipped_arrow.effect.strength"]),
    ("flecha de forca ii", &["item.minecraft.tipped_arrow.effect.strength"]),
    ("flecha de velocidade", &["item.minecraft.tipped_arrow.effect.swiftness"]),
    ("flecha de velocidade longa", &["item.minecraft.tipped_arrow.effect.swiftness"]),
    ("flecha de velocidade ii", &["item.minecraft.tipped_arrow.effect.swiftness"]),
    ("flecha de resistencia ao fogo", &["item.minecraft.tipped_arrow.effect.fire_resistance"]),
    ("flecha de resistencia ao fogo longa", &["item.minecraft.tipped_arrow.effect.fire_resistance"]),
    ("flecha de visao noturna", &["item.minecraft.tipped_arrow.effect.night_vision"]),
    ("flecha de visao noturna longa", &["item.minecraft.tipped_arrow.effect.night_vision"]),
    ("flecha de respiracao aquatica", &["item.minecraft.tipped_arrow.effect.water_breathing"]),
    ("flecha de respiracao aquatica longa", &["item.minecraft.tipped_arrow.effect.water_breathing"]),
    ("flecha de fraqueza", &["item.minecraft.tipped_arrow.effect.weakness"]),
    ("flecha de fraqueza longa", &["item.minecraft.tipped_arrow.effect.weakness"]),
    ("flecha de veneno", &["item.minecraft.tipped_arrow.effect.poison"]),
    ("flecha de veneno longa", &["item.minecraft.tipped_arrow.effect.poison"]),
    ("flecha de veneno ii", &["item.minecraft.tipped_arrow.effect.poison"]),
    ("flecha de lentidao", &["item.minecraft.tipped_arrow.effect.slowness"]),
    ("flecha de lentidao longa", &["item.minecraft.tipped_arrow.effect.slowness"]),
    ("flecha de lentidao iv", &["item.minecraft.tipped_arrow.effect.slowness"]),
    ("flecha de salto", &["item.minecraft.tipped_arrow.effect.leaping"]),
    ("flecha de salto longa", &["item.minecraft.tipped_arrow.effect.leaping"]),
    ("flecha de salto ii", &["item.minecraft.tipped_arrow.effect.leaping"]),
    #[cfg(feature="experimental-jukebox")]
    ("toca-discos",&["block.minecraft.jukebox"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco 13",&["item.minecraft.music_disc_13"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco cat",&["item.minecraft.music_disc_cat"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco blocks",&["item.minecraft.music_disc_blocks"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco chirp",&["item.minecraft.music_disc_chirp"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco far",&["item.minecraft.music_disc_far"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco mall",&["item.minecraft.music_disc_mall"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco mellohi",&["item.minecraft.music_disc_mellohi"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco stal",&["item.minecraft.music_disc_stal"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco strad",&["item.minecraft.music_disc_strad"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco ward",&["item.minecraft.music_disc_ward"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco 11",&["item.minecraft.music_disc_11"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco wait",&["item.minecraft.music_disc_wait"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco pigstep",&["item.minecraft.music_disc_pigstep"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco otherside",&["item.minecraft.music_disc_otherside"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco 5",&["item.minecraft.music_disc_5"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco relic",&["item.minecraft.music_disc_relic"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco creator",&["item.minecraft.music_disc_creator"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco creator music box",&["item.minecraft.music_disc_creator_music_box"]),
    #[cfg(feature="experimental-jukebox")]
    ("disco precipice",&["item.minecraft.music_disc_precipice"]),
    ("tijolos de pedra do End", &["block.minecraft.end_stone_bricks"]),
    ("bloco de purpur", &["block.minecraft.purpur_block"]),
    ("pilar de purpur", &["block.minecraft.purpur_pillar"]),
    ("laje de purpur", &["block.minecraft.purpur_slab"]),
    ("escadas de purpur", &["block.minecraft.purpur_stairs"]),
    ("vara do End", &["block.minecraft.end_rod"]),
    ("vidro magenta", &["block.minecraft.magenta_stained_glass"]),
    // Blocos e itens de bloco.
    ("bloco de grama", &["block.minecraft.grass_block"]),
    ("grama", &["block.minecraft.grass_block"]),
    ("terra", &["block.minecraft.dirt"]),
    ("pedra", &["block.minecraft.stone"]),
    ("areia", &["block.minecraft.sand"]),
    ("tronco", &["block.minecraft.oak_log"]),
    ("folhas", &["block.minecraft.oak_leaves"]),
    ("tabuas", &["block.minecraft.oak_planks"]),
    ("vidro", &["block.minecraft.glass"]),
    ("pedregulho", &["block.minecraft.cobblestone"]),
    ("ardosia profunda", &["block.minecraft.deepslate"]),
    ("cascalho", &["block.minecraft.gravel"]),
    ("tocha", &["block.minecraft.torch"]),
    ("bancada de trabalho", &["block.minecraft.crafting_table"]),
    ("fornalha", &["block.minecraft.furnace"]),
    ("defumador", &["block.minecraft.smoker"]),
    ("pedra lisa", &["block.minecraft.smooth_stone"]),
    ("bau", &["block.minecraft.chest"]),
    ("la", &["block.minecraft.white_wool"]),
    ("corante branco", &["item.minecraft.white_dye"]),
    ("la laranja", &["block.minecraft.orange_wool"]),
    ("corante laranja", &["item.minecraft.orange_dye"]),
    ("la magenta", &["block.minecraft.magenta_wool"]),
    ("corante magenta", &["item.minecraft.magenta_dye"]),
    ("la azul-clara", &["block.minecraft.light_blue_wool"]),
    ("corante azul-claro", &["item.minecraft.light_blue_dye"]),
    ("la amarela", &["block.minecraft.yellow_wool"]),
    ("corante amarelo", &["item.minecraft.yellow_dye"]),
    ("la verde-limao", &["block.minecraft.lime_wool"]),
    ("corante verde-limao", &["item.minecraft.lime_dye"]),
    ("la rosa", &["block.minecraft.pink_wool"]),
    ("corante rosa", &["item.minecraft.pink_dye"]),
    ("la cinza", &["block.minecraft.gray_wool"]),
    ("corante cinza", &["item.minecraft.gray_dye"]),
    ("la cinza-clara", &["block.minecraft.light_gray_wool"]),
    ("corante cinza-claro", &["item.minecraft.light_gray_dye"]),
    ("la ciano", &["block.minecraft.cyan_wool"]),
    ("corante ciano", &["item.minecraft.cyan_dye"]),
    ("la roxa", &["block.minecraft.purple_wool"]),
    ("corante roxo", &["item.minecraft.purple_dye"]),
    ("la azul", &["block.minecraft.blue_wool"]),
    ("corante azul", &["item.minecraft.blue_dye"]),
    ("la marrom", &["block.minecraft.brown_wool"]),
    ("corante marrom", &["item.minecraft.brown_dye"]),
    ("la verde", &["block.minecraft.green_wool"]),
    ("corante verde", &["item.minecraft.green_dye"]),
    ("la vermelha", &["block.minecraft.red_wool"]),
    ("corante vermelho", &["item.minecraft.red_dye"]),
    ("la preta", &["block.minecraft.black_wool"]),
    ("corante preto", &["item.minecraft.black_dye"]),
    ("flor", &["block.minecraft.poppy"]),
    ("dente-de-leao", &["block.minecraft.dandelion"]),
    ("graos de cacau", &["item.minecraft.cocoa_beans"]),
    ("cama", &["block.minecraft.red_bed"]),
    ("porta de madeira", &["block.minecraft.oak_door"]),
    ("laje de madeira", &["block.minecraft.oak_slab"]),
    ("laje de pedra", &["block.minecraft.stone_slab", "block.minecraft.smooth_stone_slab"]),
    ("escada de madeira", &["block.minecraft.oak_stairs"]),
    ("escada de pedra", &["block.minecraft.cobblestone_stairs"]),
    ("estante de livros", &["block.minecraft.bookshelf"]),
    ("mesa de encantamento", &["block.minecraft.enchanting_table"]),
    ("bigorna", &["block.minecraft.anvil"]),
    ("obsidiana", &["block.minecraft.obsidian"]),
    ("baú do Ender", &["block.minecraft.ender_chest"]),
    ("cabeça de dragão", &["block.minecraft.dragon_head", "block.minecraft.dragon_wall_head"]),
    ("cana-de-acucar", &["block.minecraft.sugar_cane"]),
    #[cfg(feature="qa-lily-pad")]
    ("nenufar",&["block.minecraft.lily_pad"]),
    ("trepadeira",&["block.minecraft.vine"]),
    ("bloco de ferro", &["block.minecraft.iron_block"]),
    ("minerio de carvao", &["block.minecraft.coal_ore"]),
    ("minerio de cobre", &["block.minecraft.copper_ore"]),
    ("minerio de ferro", &["block.minecraft.iron_ore"]),
    ("minerio de ouro", &["block.minecraft.gold_ore"]),
    ("minerio de lapis", &["block.minecraft.lapis_ore"]),
    ("minerio de redstone", &["block.minecraft.redstone_ore"]),
    ("minerio de diamante", &["block.minecraft.diamond_ore"]),
    ("minerio de esmeralda", &["block.minecraft.emerald_ore"]),
    ("minerio de carvao de ardosia", &["block.minecraft.deepslate_coal_ore"]),
    ("minerio de cobre de ardosia", &["block.minecraft.deepslate_copper_ore"]),
    ("minerio de ferro de ardosia", &["block.minecraft.deepslate_iron_ore"]),
    ("minerio de ouro de ardosia", &["block.minecraft.deepslate_gold_ore"]),
    ("minerio de lapis de ardosia", &["block.minecraft.deepslate_lapis_ore"]),
    ("minerio de redstone de ardosia", &["block.minecraft.deepslate_redstone_ore"]),
    ("minerio de diamante de ardosia", &["block.minecraft.deepslate_diamond_ore"]),
    ("minerio de esmeralda de ardosia", &["block.minecraft.deepslate_emerald_ore"]),
    ("rocha infernal", &["block.minecraft.netherrack"]),
    ("minerio de quartzo", &["block.minecraft.nether_quartz_ore"]),
    ("pedra luminosa", &["block.minecraft.glowstone"]),
    ("areia de almas", &["block.minecraft.soul_sand"]),
    ("magma", &["block.minecraft.magma_block"]),
    ("tronco carmesim", &["block.minecraft.crimson_stem"]),
    ("folhas carmesim", &["block.minecraft.nether_wart_block"]),
    ("fungo infernal", &["block.minecraft.crimson_fungus"]),
    ("bloco de quartzo", &["block.minecraft.quartz_block"]),
    ("arbusto seco", &["block.minecraft.dead_bush"]),
    ("arenito", &["block.minecraft.sandstone"]),
    ("bloco de diamante", &["block.minecraft.diamond_block"]),
    ("bloco de esmeralda", &["block.minecraft.emerald_block"]),
    ("bloco de redstone", &["block.minecraft.redstone_block"]),
    ("bloco de neve", &["block.minecraft.snow_block"]),
    ("bloco de ouro", &["block.minecraft.gold_block"]),
    ("cacto", &["block.minecraft.cactus"]),
    ("caldeirao", &["block.minecraft.cauldron"]),
    ("caule do coro", &["block.minecraft.chorus_plant"]),
    ("farol", &["block.minecraft.beacon"]),
    ("gerador de blaze", &["block.minecraft.spawner"]),
    ("grama alta", &["block.minecraft.tall_grass", "block.minecraft.short_grass"]),
    ("folhas de acacia", &["block.minecraft.acacia_leaves"]),
    ("folhas de pinheiro", &["block.minecraft.spruce_leaves"]),
    ("tronco de carvalho escuro", &["block.minecraft.dark_oak_log"]),
    ("folhas de carvalho escuro", &["block.minecraft.dark_oak_leaves"]),
    ("folhas de selva", &["block.minecraft.jungle_leaves"]),
    ("tabuas de pinheiro", &["block.minecraft.spruce_planks"]),
    ("tronco de acacia", &["block.minecraft.acacia_log"]),
    ("tronco de pinheiro", &["block.minecraft.spruce_log"]),
    ("tronco de selva", &["block.minecraft.jungle_log"]),
    ("tijolos de pedra", &["block.minecraft.stone_bricks"]),
    ("tijolos infernais", &["block.minecraft.nether_bricks"]),
    ("tnt", &["block.minecraft.tnt"]),
    ("pedra do vazio", &["block.minecraft.end_stone"]),
    ("moldura do portal final", &["block.minecraft.end_portal_frame"]),
    ("placa de pressao de pedra", &["block.minecraft.stone_pressure_plate"]),
    ("funil", &["block.minecraft.hopper"]),
    ("composteira", &["block.minecraft.composter"]),
    ("rebolo", &["block.minecraft.grindstone"]),
    ("atril", &["block.minecraft.lectern"]),
    ("suporte de pocoes", &["block.minecraft.brewing_stand"]),
    ("caminho de terra", &["block.minecraft.dirt_path"]),
    ("pedregulho musgoso", &["block.minecraft.mossy_cobblestone"]),
    ("gelo", &["block.minecraft.ice"]),
    ("abobora", &["block.minecraft.pumpkin"]),
    ("abobora esculpida", &["block.minecraft.carved_pumpkin"]),
    ("lanterna de abobora", &["block.minecraft.jack_o_lantern"]),
    ("caule de abobora", &["block.minecraft.pumpkin_stem"]),
    ("sementes de abobora", &["item.minecraft.pumpkin_seeds"]),
    ("melancia", &["block.minecraft.melon"]),
    ("cerca de carvalho", &["block.minecraft.oak_fence"]),
    ("muro de pedregulho", &["block.minecraft.cobblestone_wall"]),
    ("portao de carvalho", &["block.minecraft.oak_fence_gate"]),
    ("alcapao de carvalho", &["block.minecraft.oak_trapdoor"]),
    ("lanterna", &["block.minecraft.lantern"]),
    ("trilho", &["block.minecraft.rail"]),
    ("pepita de ferro", &["item.minecraft.iron_nugget"]),
    // Blocos sem item próprio (nome só aparece olhando o bloco).
    ("agua", &["block.minecraft.water"]),
    ("lava", &["block.minecraft.lava"]),
    ("ar", &["block.minecraft.air"]),
    ("bedrock", &["block.minecraft.bedrock"]),
    ("camada de neve", &["block.minecraft.snow"]),
    ("terra arada", &["block.minecraft.farmland"]),
    ("portal", &["block.minecraft.nether_portal"]),
    ("portal final", &["block.minecraft.end_portal"]),
    ("cabeca do pistao", &["block.minecraft.piston_head"]),
    ("flor do coro", &["block.minecraft.chorus_flower"]),
    ("caule de melancia", &["block.minecraft.melon_stem"]),
    // Materiais e itens.
    ("graveto", &["item.minecraft.stick"]),
    ("carvao", &["item.minecraft.coal"]),
    ("cobre bruto", &["item.minecraft.raw_copper"]),
    ("ferro bruto", &["item.minecraft.raw_iron"]),
    ("ouro bruto", &["item.minecraft.raw_gold"]),
    ("lapis-lazuli", &["item.minecraft.lapis_lazuli"]),
    ("po de redstone", &["item.minecraft.redstone"]),
    ("diamante", &["item.minecraft.diamond"]),
    ("esmeralda", &["item.minecraft.emerald"]),
    ("barra de ferro", &["item.minecraft.iron_ingot"]),
    ("barra de cobre", &["item.minecraft.copper_ingot"]),
    ("barra de ouro", &["item.minecraft.gold_ingot"]),
    ("silex", &["item.minecraft.flint"]),
    ("carvao vegetal", &["item.minecraft.charcoal"]),
    ("trigo", &["item.minecraft.wheat", "block.minecraft.wheat"]),
    #[cfg(feature="qa-hay-native")]
    ("fardo de feno", &["block.minecraft.hay_block"]),
    ("micélio", &["block.minecraft.mycelium"]),
    ("sementes", &["item.minecraft.wheat_seeds"]),
    ("tocha de redstone", &["block.minecraft.redstone_torch"]),
    ("alavanca", &["block.minecraft.lever"]),
    ("botao de pedra", &["block.minecraft.stone_button"]),
    ("lampada de redstone", &["block.minecraft.redstone_lamp"]),
    ("pistao", &["block.minecraft.piston"]),
    ("muda", &["block.minecraft.oak_sapling"]),
    ("papel", &["item.minecraft.paper"]),
    ("livro", &["item.minecraft.book"]),
    ("livro encantado", &["item.minecraft.enchanted_book"]),
    ("couro", &["item.minecraft.leather"]),
    ("acucar", &["item.minecraft.sugar"]),
    ("quartzo", &["item.minecraft.quartz"]),
    ("po luminoso", &["item.minecraft.glowstone_dust"]),
    ("pepita de ouro", &["item.minecraft.gold_nugget"]),
    ("isqueiro", &["item.minecraft.flint_and_steel"]),
    ("tesoura", &["item.minecraft.shears"]),
    ("vara de pesca", &["item.minecraft.fishing_rod"]),
    ("bacalhau cru", &["item.minecraft.cod"]),
    ("bacalhau assado", &["item.minecraft.cooked_cod"]),
    ("salmão cru", &["item.minecraft.salmon"]),
    ("salmão assado", &["item.minecraft.cooked_salmon"]),
    ("peixe tropical", &["item.minecraft.tropical_fish"]),
    ("balde", &["item.minecraft.bucket"]),
    ("balde de agua", &["item.minecraft.water_bucket"]),
    ("balde de lava", &["item.minecraft.lava_bucket"]),
    ("perola do vazio", &["item.minecraft.ender_pearl"]),
    ("olho do vazio", &["item.minecraft.ender_eye"]),
    ("cristal do vazio", &["item.minecraft.end_crystal"]),
    ("estrela do vazio", &["item.minecraft.nether_star"]),
    ("ovo do dragao do vazio", &["block.minecraft.dragon_egg"]),
    ("fatia de melancia", &["item.minecraft.melon_slice"]),
    ("sementes de melancia", &["item.minecraft.melon_seeds"]),
    ("fatia de melancia reluzente", &["item.minecraft.glistering_melon_slice"]),
    ("balde de bacalhau", &["item.minecraft.cod_bucket"]),
    ("balde de salmão", &["item.minecraft.salmon_bucket"]),
    ("balde de baiacu", &["item.minecraft.pufferfish_bucket"]),
    ("balde de peixe tropical", &["item.minecraft.tropical_fish_bucket"]),
    ("sela", &["item.minecraft.saddle"]),
    ("cenoura", &["item.minecraft.carrot", "block.minecraft.carrots"]),
    ("cenoura dourada", &["item.minecraft.golden_carrot"]),
    ("foguete de papel", &["item.minecraft.firework_rocket"]),
    ("cranio de wither", &["block.minecraft.wither_skeleton_skull"]),
    ("osso", &["item.minecraft.bone"]),
    ("farinha de osso", &["item.minecraft.bone_meal"]),
    ("linha", &["item.minecraft.string"]),
    ("olho de aranha", &["item.minecraft.spider_eye"]),
    ("olho de aranha fermentado", &["item.minecraft.fermented_spider_eye"]),
    ("pe de coelho", &["item.minecraft.rabbit_foot"]),
    ("pele de coelho", &["item.minecraft.rabbit_hide"]),
    ("cenoura no graveto", &["item.minecraft.carrot_on_a_stick"]),
    ("vara de blaze", &["item.minecraft.blaze_rod"]),
    ("po de blaze", &["item.minecraft.blaze_powder"]),
    ("lagrima de ghast", &["item.minecraft.ghast_tear"]),
    ("creme de magma", &["item.minecraft.magma_cream"]),
    ("bola de slime",&["item.minecraft.slime_ball"]),
    ("verruga infernal", &["item.minecraft.nether_wart", "block.minecraft.nether_wart"]),
    ("garrafa de vidro", &["item.minecraft.glass_bottle"]),
    ("garrafa com agua", &["item.minecraft.potion.effect.water"]),
    ("garrafa arremessavel com agua", &["item.minecraft.splash_potion.effect.water"]),
    // Ferramentas e armadura.
    ("picareta de madeira", &["item.minecraft.wooden_pickaxe"]),
    ("machado de madeira", &["item.minecraft.wooden_axe"]),
    ("pa de madeira", &["item.minecraft.wooden_shovel"]),
    ("espada de madeira", &["item.minecraft.wooden_sword"]),
    ("enxada de madeira", &["item.minecraft.wooden_hoe"]),
    ("picareta de pedra", &["item.minecraft.stone_pickaxe"]),
    ("machado de pedra", &["item.minecraft.stone_axe"]),
    ("pa de pedra", &["item.minecraft.stone_shovel"]),
    ("espada de pedra", &["item.minecraft.stone_sword"]),
    ("enxada de pedra", &["item.minecraft.stone_hoe"]),
    ("picareta de ferro", &["item.minecraft.iron_pickaxe"]),
    ("machado de ferro", &["item.minecraft.iron_axe"]),
    ("pa de ferro", &["item.minecraft.iron_shovel"]),
    ("espada de ferro", &["item.minecraft.iron_sword"]),
    ("enxada de ferro", &["item.minecraft.iron_hoe"]),
    ("picareta de diamante", &["item.minecraft.diamond_pickaxe"]),
    ("machado de diamante", &["item.minecraft.diamond_axe"]),
    ("pa de diamante", &["item.minecraft.diamond_shovel"]),
    ("espada de diamante", &["item.minecraft.diamond_sword"]),
    ("enxada de diamante", &["item.minecraft.diamond_hoe"]),
    ("capacete de ferro", &["item.minecraft.iron_helmet"]),
    ("peitoral de ferro", &["item.minecraft.iron_chestplate"]),
    ("calca de ferro", &["item.minecraft.iron_leggings"]),
    ("botas de ferro", &["item.minecraft.iron_boots"]),
    ("capuz de couro", &["item.minecraft.leather_helmet"]),
    ("tunica de couro", &["item.minecraft.leather_chestplate"]),
    ("calca de couro", &["item.minecraft.leather_leggings"]),
    ("botas de couro", &["item.minecraft.leather_boots"]),
    ("capacete de ouro", &["item.minecraft.golden_helmet"]),
    ("peitoral de ouro", &["item.minecraft.golden_chestplate"]),
    ("calca de ouro", &["item.minecraft.golden_leggings"]),
    ("botas de ouro", &["item.minecraft.golden_boots"]),
    ("capacete de malha", &["item.minecraft.chainmail_helmet"]),
    ("peitoral de malha", &["item.minecraft.chainmail_chestplate"]),
    ("calca de malha", &["item.minecraft.chainmail_leggings"]),
    ("botas de malha", &["item.minecraft.chainmail_boots"]),
    ("espada de ouro", &["item.minecraft.golden_sword"]),
    ("mapa do tesouro", &["item.minecraft.filled_map", "item.minecraft.map"]),
    ("capacete de diamante", &["item.minecraft.diamond_helmet"]),
    ("peitoral de diamante", &["item.minecraft.diamond_chestplate"]),
    ("calca de diamante", &["item.minecraft.diamond_leggings"]),
    ("botas de diamante", &["item.minecraft.diamond_boots"]),
    ("capacete de netherita", &["item.minecraft.netherite_helmet"]),
    ("peitoral de netherita", &["item.minecraft.netherite_chestplate"]),
    ("calca de netherita", &["item.minecraft.netherite_leggings"]),
    ("botas de netherita", &["item.minecraft.netherite_boots"]),
    ("picareta de netherita", &["item.minecraft.netherite_pickaxe"]),
    ("machado de netherita", &["item.minecraft.netherite_axe"]),
    ("pa de netherita", &["item.minecraft.netherite_shovel"]),
    ("espada de netherita", &["item.minecraft.netherite_sword"]),
    ("enxada de netherita", &["item.minecraft.netherite_hoe"]),
    ("mesa de ferraria", &["block.minecraft.smithing_table"]),
    ("detritos antigos", &["block.minecraft.ancient_debris"]),
    ("fragmento de netherita", &["item.minecraft.netherite_scrap"]),
    ("lingote de netherita", &["item.minecraft.netherite_ingot"]),
    ("bloco de cobre", &["block.minecraft.copper_block"]),
    ("pedra profunda lascada", &["block.minecraft.cobbled_deepslate"]),
    ("vara de brisa", &["item.minecraft.breeze_rod"]),
    ("molde de melhoria de netherita", &["item.minecraft.netherite_upgrade_smithing_template"]),
    ("molde de enfeite costa", &["item.minecraft.coast_armor_trim_smithing_template"]),
    ("molde de enfeite dunas", &["item.minecraft.dune_armor_trim_smithing_template"]),
    ("molde de enfeite olho", &["item.minecraft.eye_armor_trim_smithing_template"]),
    ("molde de enfeite silencio", &["item.minecraft.silence_armor_trim_smithing_template"]),
    ("molde de enfeite mare", &["item.minecraft.tide_armor_trim_smithing_template"]),
    ("molde de enfeite vex", &["item.minecraft.vex_armor_trim_smithing_template"]),
    ("molde de enfeite corado", &["item.minecraft.ward_armor_trim_smithing_template"]),
    ("molde de enfeite selvagem", &["item.minecraft.wild_armor_trim_smithing_template"]),
    ("molde de enfeite costela", &["item.minecraft.rib_armor_trim_smithing_template"]),
    ("molde de enfeite sentinela", &["item.minecraft.sentry_armor_trim_smithing_template"]),
    ("molde de enfeite espiga", &["item.minecraft.spire_armor_trim_smithing_template"]),
    ("molde de enfeite fluxo", &["item.minecraft.flow_armor_trim_smithing_template"]),
    ("molde de enfeite parafuso", &["item.minecraft.bolt_armor_trim_smithing_template"]),
    ("molde de enfeite focinho", &["item.minecraft.snout_armor_trim_smithing_template"]),
    ("molde de enfeite desbravador", &["item.minecraft.wayfinder_armor_trim_smithing_template"]),
    ("molde de enfeite criador", &["item.minecraft.raiser_armor_trim_smithing_template"]),
    ("molde de enfeite moldador", &["item.minecraft.shaper_armor_trim_smithing_template"]),
    ("molde de enfeite anfitriao", &["item.minecraft.host_armor_trim_smithing_template"]),
    // Comidas.
    ("maca", &["item.minecraft.apple"]),
    ("pao", &["item.minecraft.bread"]),
    ("maca dourada", &["item.minecraft.golden_apple"]),
    ("maca dourada encantada", &["item.minecraft.enchanted_golden_apple"]),
    ("bola de neve", &["item.minecraft.snowball"]),
    ("polvora", &["item.minecraft.gunpowder"]),
    ("elitros", &["item.minecraft.elytra"]),
    ("membrana de phantom", &["item.minecraft.phantom_membrane"]),
    ("moldura de item", &["item.minecraft.item_frame"]),
    ("quadro",&["item.minecraft.painting"]),
    ("moldura brilhante", &["item.minecraft.glow_item_frame"]),
    ("bolsa de tinta", &["item.minecraft.ink_sac"]),
    ("bolsa de tinta brilhante", &["item.minecraft.glow_ink_sac"]),
    ("lula", &["entity.minecraft.squid"]),
    ("lula brilhante", &["entity.minecraft.glow_squid"]),
    ("chifre de cabra", &["item.minecraft.goat_horn"]),
    ("balde de axolote", &["item.minecraft.axolotl_bucket"]),
    ("allay", &["entity.minecraft.allay"]),
    ("axolote", &["entity.minecraft.axolotl"]),
    ("cabra", &["entity.minecraft.goat"]),
    ("placa suspensa de carvalho",&["block.minecraft.oak_hanging_sign","item.minecraft.oak_hanging_sign"]),
    ("suporte de armadura",&["item.minecraft.armor_stand"]),
    ("vaso de flor",&["block.minecraft.flower_pot","item.minecraft.flower_pot"]),
    ("argila",&["block.minecraft.clay"]),
    ("bola de argila",&["item.minecraft.clay_ball"]),
    ("tijolo",&["item.minecraft.brick"]),
    ("barril",&["block.minecraft.barrel"]),
    ("bloco musical",&["block.minecraft.note_block"]),
    ("placa de carvalho", &["item.minecraft.oak_sign","block.minecraft.oak_sign"]),
    ("favo de mel",&["item.minecraft.honeycomb"]),
    ("garrafa de mel",&["item.minecraft.honey_bottle"]),
    ("bloco de mel",&["block.minecraft.honey_block"]),
    ("corrente de ferro",&["block.minecraft.chain","item.minecraft.chain"]),
    ("tronco de carvalho descascado",&["block.minecraft.stripped_oak_log"]),
    ("ninho de abelhas",&["block.minecraft.bee_nest"]),
    ("colmeia",&["block.minecraft.beehive"]),
    ("bloco de favo de mel",&["block.minecraft.honeycomb_block"]),
    ("armadura de couro para cavalo", &["item.minecraft.leather_horse_armor"]),
    ("armadura de ferro para cavalo", &["item.minecraft.iron_horse_armor"]),
    ("armadura de ouro para cavalo", &["item.minecraft.golden_horse_armor"]),
    ("armadura de diamante para cavalo", &["item.minecraft.diamond_horse_armor"]),
    ("casco de shulker", &["item.minecraft.shulker_shell"]),
    ("fruta do coro", &["item.minecraft.chorus_fruit"]),
    ("fruta do coro estourada", &["item.minecraft.popped_chorus_fruit"]),
    ("porco cru", &["item.minecraft.porkchop"]),
    ("porco assado", &["item.minecraft.cooked_porkchop"]),
    ("frango cru", &["item.minecraft.chicken"]),
    ("frango assado", &["item.minecraft.cooked_chicken"]),
    ("pena", &["item.minecraft.feather"]),
    ("bolo", &["item.minecraft.cake"]),
    ("flecha", &["item.minecraft.arrow"]),
    ("arco", &["item.minecraft.bow"]),
    ("batata", &["item.minecraft.potato"]),
    ("batata assada", &["item.minecraft.baked_potato"]),
    ("cogumelo marrom", &["block.minecraft.brown_mushroom"]),
    ("cogumelo vermelho", &["block.minecraft.red_mushroom"]),
    ("tigela", &["item.minecraft.bowl"]),
    ("escada de mao", &["block.minecraft.ladder"]),
    ("sementes de beterraba", &["item.minecraft.beetroot_seeds"]),
    ("beterraba", &["item.minecraft.beetroot"]),
    ("comparador de redstone", &["block.minecraft.comparator"]),
    ("observador", &["block.minecraft.observer"]),
    ("ejetor", &["block.minecraft.dropper"]),
    ("dispensador", &["block.minecraft.dispenser"]),
    ("repetidor de redstone", &["block.minecraft.repeater"]),
    ("fogueira", &["block.minecraft.campfire"]),
    ("sopa de beterraba", &["item.minecraft.beetroot_soup"]),
    ("trilho ativador", &["block.minecraft.activator_rail"]),
    ("trilho detector", &["block.minecraft.detector_rail"]),
    ("trilho energizado", &["block.minecraft.powered_rail"]),
    ("carrinho de mina", &["item.minecraft.minecart"]),
    ("escudo", &["item.minecraft.shield"]),
    ("barco de carvalho", &["item.minecraft.oak_boat"]),
    ("bussola", &["item.minecraft.compass"]),
    ("ensopado de cogumelos", &["item.minecraft.mushroom_stew"]),
    ("ensopado de coelho",&["item.minecraft.rabbit_stew"]),
    ("torta de abobora",&["item.minecraft.pumpkin_pie"]),
    ("batata venenosa",&["item.minecraft.poisonous_potato"]),
    ("biscoito",&["item.minecraft.cookie"]),
    ("cacau",&["block.minecraft.cocoa"]),
    ("bagas doces",&["item.minecraft.sweet_berries"]),
    ("arbusto de bagas doces",&["block.minecraft.sweet_berry_bush"]),
    ("bagas luminosas",&["item.minecraft.glow_berries"]),
    ("trepadeira de caverna",&["block.minecraft.cave_vines","block.minecraft.cave_vines_plant"]),
    ("fragmento de ametista",&["item.minecraft.amethyst_shard"]),
    ("luneta",&["item.minecraft.spyglass"]),
    ("basalto liso",&["block.minecraft.smooth_basalt"]),
    ("calcita",&["block.minecraft.calcite"]),
    ("bloco de ametista",&["block.minecraft.amethyst_block"]),
    ("ametista brotante",&["block.minecraft.budding_amethyst"]),
    ("vidro fume",&["block.minecraft.tinted_glass"]),
    ("bloco de gotejamento",&["block.minecraft.dripstone_block"]),
    ("gotejamento pontiagudo",&["block.minecraft.pointed_dripstone"]),
    ("bloco de musgo",&["block.minecraft.moss_block"]),
    ("tapete de musgo",&["block.minecraft.moss_carpet"]),
    ("terra enraizada",&["block.minecraft.rooted_dirt"]),
    ("raizes pendentes",&["block.minecraft.hanging_roots"]),
    ("azaleia",&["block.minecraft.azalea"]),
    ("azaleia florida",&["block.minecraft.flowering_azalea"]),
    ("folhas de azaleia",&["block.minecraft.azalea_leaves"]),
    ("folhas de azaleia florida",&["block.minecraft.flowering_azalea_leaves"]),
    ("folha grande",&["block.minecraft.big_dripleaf"]),
    ("caule de folha grande",&["block.minecraft.big_dripleaf_stem"]),
    ("folha pequena",&["block.minecraft.small_dripleaf"]),
    ("flor de esporos",&["block.minecraft.spore_blossom"]),
    ("broto pequeno de ametista",&["block.minecraft.small_amethyst_bud"]),
    ("broto medio de ametista",&["block.minecraft.medium_amethyst_bud"]),
    ("broto grande de ametista",&["block.minecraft.large_amethyst_bud"]),
    ("aglomerado de ametista",&["block.minecraft.amethyst_cluster"]),
    ("pedra negra",&["block.minecraft.blackstone"]),
    ("pedra negra polida",&["block.minecraft.polished_blackstone"]),
    ("tijolos de pedra negra polida",&["block.minecraft.polished_blackstone_bricks"]),
    ("tijolos lascados de pedra negra polida",&["block.minecraft.cracked_polished_blackstone_bricks"]),
    ("pedra negra polida entalhada",&["block.minecraft.chiseled_polished_blackstone"]),
    ("basalto",&["block.minecraft.basalt"]),
    ("pedra negra dourada",&["block.minecraft.gilded_blackstone"]),
    ("lanterna de alma",&["block.minecraft.soul_lantern"]),
    ("tabuas de carvalho escuro",&["block.minecraft.dark_oak_planks"]),
    ("escada de carvalho escuro",&["block.minecraft.dark_oak_stairs"]),
    ("laje de carvalho escuro",&["block.minecraft.dark_oak_slab"]),
    ("totem da imortalidade",&["item.minecraft.totem_of_undying"]),
    ("evocador",&["entity.minecraft.evoker"]),
    ("vindicador",&["entity.minecraft.vindicator"]),
    ("vex",&["entity.minecraft.vex"]),
    ("gerador de cubos de magma",&["block.minecraft.spawner"]),
    ("teia de aranha",&["block.minecraft.cobweb"]),
    ("gerador de aranhas das cavernas",&["block.minecraft.spawner"]),
    ("ovo", &["item.minecraft.egg"]),
    ("carne bovina crua", &["item.minecraft.beef"]),
    ("bife", &["item.minecraft.cooked_beef"]),
    ("balde de leite", &["item.minecraft.milk_bucket"]),
    ("carneiro cru", &["item.minecraft.mutton"]),
    ("carneiro assado", &["item.minecraft.cooked_mutton"]),
    ("coelho cru", &["item.minecraft.rabbit"]),
    ("coelho assado", &["item.minecraft.cooked_rabbit"]),
    ("carne podre", &["item.minecraft.rotten_flesh"]),
    ("baiacu", &["item.minecraft.pufferfish"]),
    // Poções (chave por efeito; arremessável troca o prefixo).
    ("pocao estranha", &["item.minecraft.potion.effect.awkward"]),
    ("pocao de cura", &["item.minecraft.potion.effect.healing"]),
    ("pocao de dano", &["item.minecraft.potion.effect.harming"]),
    ("pocao de forca", &["item.minecraft.potion.effect.strength"]),
    ("pocao de fraqueza", &["item.minecraft.potion.effect.weakness"]),
    ("pocao de lentidao", &["item.minecraft.potion.effect.slowness"]),
    ("pocao de regeneracao", &["item.minecraft.potion.effect.regeneration"]),
    ("pocao de resistencia ao fogo", &["item.minecraft.potion.effect.fire_resistance"]),
    ("pocao de respiracao aquatica", &["item.minecraft.potion.effect.water_breathing"]),
    ("pocao de salto", &["item.minecraft.potion.effect.leaping"]),
    ("pocao de velocidade", &["item.minecraft.potion.effect.swiftness"]),
    ("pocao de veneno", &["item.minecraft.potion.effect.poison"]),
    ("pocao de visao noturna", &["item.minecraft.potion.effect.night_vision"]),
    ("pocao arremessavel estranha", &["item.minecraft.splash_potion.effect.awkward"]),
    ("pocao arremessavel de cura", &["item.minecraft.splash_potion.effect.healing"]),
    ("pocao arremessavel de dano", &["item.minecraft.splash_potion.effect.harming"]),
    ("pocao arremessavel de forca", &["item.minecraft.splash_potion.effect.strength"]),
    ("pocao arremessavel de fraqueza", &["item.minecraft.splash_potion.effect.weakness"]),
    ("pocao arremessavel de lentidao", &["item.minecraft.splash_potion.effect.slowness"]),
    ("pocao arremessavel de regeneracao", &["item.minecraft.splash_potion.effect.regeneration"]),
    ("pocao arremessavel de resistencia ao fogo", &["item.minecraft.splash_potion.effect.fire_resistance"]),
    ("pocao arremessavel de respiracao aquatica", &["item.minecraft.splash_potion.effect.water_breathing"]),
    ("pocao arremessavel de salto", &["item.minecraft.splash_potion.effect.leaping"]),
    ("pocao arremessavel de velocidade", &["item.minecraft.splash_potion.effect.swiftness"]),
    ("pocao arremessavel de veneno", &["item.minecraft.splash_potion.effect.poison"]),
    ("pocao arremessavel de visao noturna", &["item.minecraft.splash_potion.effect.night_vision"]),
    // Mobs.
    ("porco", &["entity.minecraft.pig"]),
    ("galinha", &["entity.minecraft.chicken"]),
    ("vaca", &["entity.minecraft.cow"]),
    ("ovelha", &["entity.minecraft.sheep"]),
    ("zumbi", &["entity.minecraft.zombie"]),
    ("aldeao", &["entity.minecraft.villager"]),
    ("golem", &["entity.minecraft.iron_golem"]),
    ("enderman", &["entity.minecraft.enderman"]),
    ("blaze", &["entity.minecraft.blaze"]),
    ("porco-zumbi", &["entity.minecraft.zombified_piglin", "entity.minecraft.zombie_pigman"]),
    ("aranha", &["entity.minecraft.spider"]),
    ("coelho", &["entity.minecraft.rabbit"]),
    ("lobo", &["entity.minecraft.wolf"]),
    ("tatu",&["entity.minecraft.armadillo"]),
    ("pincel",&["item.minecraft.brush"]),
    ("escama de tatu",&["item.minecraft.armadillo_scute"]),
    ("tartaruga",&["entity.minecraft.turtle"]),
    ("golfinho",&["entity.minecraft.dolphin"]),
    ("raposa",&["entity.minecraft.fox"]),
    ("urso polar",&["entity.minecraft.polar_bear"]),
    ("hoglin",&["entity.minecraft.hoglin"]),
    ("zoglin",&["entity.minecraft.zoglin"]),
    ("strider",&["entity.minecraft.strider"]),
    ("fungo distorcido",&["block.minecraft.warped_fungus"]),
    ("vara de fungo distorcido",&["item.minecraft.warped_fungus_on_a_stick"]),
    ("machado de ouro",&["item.minecraft.golden_axe"]),
    ("flecha espectral",&["item.minecraft.spectral_arrow"]),
    ("carga de fogo",&["item.minecraft.fire_charge"]),
    ("tijolo do nether",&["item.minecraft.nether_brick"]),
    ("devastador",&["entity.minecraft.ravager"]),
    ("sino da vila",&["block.minecraft.bell"]),
    ("graça do golfinho",&["effect.minecraft.dolphins_grace"]),
    ("escama de tartaruga",&["item.minecraft.scute"]),
    ("capacete de tartaruga",&["item.minecraft.turtle_helmet"]),
    ("ovo de tartaruga",&["block.minecraft.turtle_egg","item.minecraft.turtle_egg"]),
    ("alga marinha",&["block.minecraft.seagrass","item.minecraft.seagrass"]),
    ("pocao do mestre tartaruga",&["item.minecraft.potion.effect.turtle_master"]),
    ("pocao arremessavel do mestre tartaruga",&["item.minecraft.splash_potion.effect.turtle_master"]),
    ("armadura de lobo",&["item.minecraft.wolf_armor"]),
    ("esqueleto wither", &["entity.minecraft.wither_skeleton"]),
    ("esqueleto", &["entity.minecraft.skeleton"]),
    ("creeper", &["entity.minecraft.creeper"]),
    ("ghast", &["entity.minecraft.ghast"]),
];

/// Chave(s) vanilla do nosso nome, se houver equivalente mapeado.
pub fn vanilla_keys_for(our_name: &str) -> Option<&'static [&'static str]> {
    NAME_MAP
        .iter()
        .find(|(name, _)| *name == our_name)
        .map(|(_, keys)| *keys)
}

/// Ids vanilla de receita que não estão no `NAME_MAP` mas têm
/// equivalente nosso claro (variantes de madeira que unificamos,
/// formas "wood"/"hyphae" etc.): id sem namespace -> nosso nome.
/// Receitas de variantes colapsam na nossa e são deduplicadas.
const RECIPE_ID_ALIASES: &[(&str, &str)] = &[
    ("oak_wood", "tronco"),
    ("spruce_wood", "tronco de pinheiro"),
    ("jungle_wood", "tronco de selva"),
    ("acacia_wood", "tronco de acacia"),
    ("birch_log", "tronco"),
    ("birch_wood", "tronco"),
    ("birch_planks", "tabuas"),
    ("jungle_planks", "tabuas"),
    ("acacia_planks", "tabuas"),
    ("dark_oak_log", "tronco"),
    ("dark_oak_wood", "tronco"),
    ("dark_oak_planks", "tabuas"),
    ("mangrove_log", "tronco"),
    ("mangrove_wood", "tronco"),
    ("mangrove_planks", "tabuas"),
    ("cherry_log", "tronco"),
    ("cherry_wood", "tronco"),
    ("cherry_planks", "tabuas"),
    ("bamboo_planks", "tabuas"),
    ("crimson_hyphae", "tronco carmesim"),
    ("crimson_planks", "tabuas"),
    ("warped_stem", "tronco carmesim"),
    ("warped_hyphae", "tronco carmesim"),
    ("warped_planks", "tabuas"),
    ("stripped_oak_log", "tronco de carvalho descascado"),
    ("stripped_spruce_log", "tronco de pinheiro"),
    ("stripped_jungle_log", "tronco de selva"),
    ("stripped_acacia_log", "tronco de acacia"),
    ("smooth_stone_slab", "laje de pedra"),
    ("cobblestone_slab", "laje de pedra"),
    ("spruce_slab", "laje de madeira"),
    ("jungle_slab", "laje de madeira"),
    ("acacia_slab", "laje de madeira"),
    ("birch_slab", "laje de madeira"),
    ("spruce_stairs", "escada de madeira"),
    ("jungle_stairs", "escada de madeira"),
    ("acacia_stairs", "escada de madeira"),
    ("birch_stairs", "escada de madeira"),
    ("spruce_door", "porta de madeira"),
    ("jungle_door", "porta de madeira"),
    ("acacia_door", "porta de madeira"),
    ("birch_door", "porta de madeira"),
    ("white_bed", "cama"),
    // Variantes de ardósia têm bloco/item próprios (não colapsam
    // mais no minério de pedra): alias explícito além do NAME_MAP.
    ("deepslate_coal_ore", "minerio de carvao de ardosia"),
    ("deepslate_copper_ore", "minerio de cobre de ardosia"),
    ("deepslate_iron_ore", "minerio de ferro de ardosia"),
    ("deepslate_gold_ore", "minerio de ouro de ardosia"),
    ("deepslate_lapis_ore", "minerio de lapis de ardosia"),
    ("deepslate_redstone_ore", "minerio de redstone de ardosia"),
    ("deepslate_diamond_ore", "minerio de diamante de ardosia"),
    ("deepslate_emerald_ore", "minerio de esmeralda de ardosia"),
    ("nether_gold_ore", "minerio de ouro"),
    ("quartz_slab", "laje de pedra"),
    ("quartz_stairs", "escada de pedra"),
    ("stone_brick_slab", "laje de pedra"),
    ("stone_brick_stairs", "escada de pedra"),
    ("nether_brick_slab", "laje de pedra"),
    ("nether_brick_stairs", "escada de pedra"),
    ("sandstone_slab", "laje de pedra"),
    ("sandstone_stairs", "escada de pedra"),
    // Variantes que unificamos num item só (loot/receita/tags).
    ("spruce_sapling", "muda"),
    ("jungle_sapling", "muda"),
    ("acacia_sapling", "muda"),
    ("birch_sapling", "muda"),
    ("dark_oak_sapling", "muda"),
    ("poppy", "flor"),
    ("snow", "bola de neve"),
    ("chipped_anvil", "bigorna"),
    ("damaged_anvil", "bigorna"),
    ("orange_bed", "cama"),
    ("magenta_bed", "cama"),
    ("light_blue_bed", "cama"),
    ("yellow_bed", "cama"),
    ("lime_bed", "cama"),
    ("pink_bed", "cama"),
    ("gray_bed", "cama"),
    ("light_gray_bed", "cama"),
    ("cyan_bed", "cama"),
    ("purple_bed", "cama"),
    ("blue_bed", "cama"),
    ("brown_bed", "cama"),
    ("green_bed", "cama"),
    ("black_bed", "cama"),
    ("dark_oak_slab", "laje de madeira"),
    ("mangrove_slab", "laje de madeira"),
    ("cherry_slab", "laje de madeira"),
    ("dark_oak_stairs", "escada de madeira"),
    ("mangrove_stairs", "escada de madeira"),
    ("cherry_stairs", "escada de madeira"),
    ("dark_oak_door", "porta de madeira"),
    ("mangrove_door", "porta de madeira"),
    ("cherry_door", "porta de madeira"),
    ("stripped_birch_log", "tronco"),
    ("stripped_dark_oak_log", "tronco"),
    ("stripped_mangrove_log", "tronco"),
    ("stripped_cherry_log", "tronco"),
    ("bamboo_block", "tronco"),
];

/// Tags de ingrediente comuns -> nosso nome representante. Tag fora
/// da tabela = receita pulada (contada), nunca chute.
const TAG_ALIASES: &[(&str, &str)] = &[
    ("planks", "tabuas"),
    ("logs", "tronco"),
    ("logs_that_burn", "tronco"),
    ("oak_logs", "tronco"),
    ("spruce_logs", "tronco de pinheiro"),
    ("jungle_logs", "tronco de selva"),
    ("acacia_logs", "tronco de acacia"),
    ("birch_logs", "tronco"),
    ("dark_oak_logs", "tronco"),
    ("crimson_stems", "tronco carmesim"),
    ("warped_stems", "tronco carmesim"),
    ("wooden_slabs", "laje de madeira"),
    ("wooden_stairs", "escada de madeira"),
    ("wooden_doors", "porta de madeira"),
    ("wool", "la"),
    ("beds", "cama"),
    ("stone_crafting_materials", "pedregulho"),
    ("stone_tool_materials", "pedregulho"),
    ("coals", "carvao"),
    ("sand", "areia"),
    ("dirt", "terra"),
    ("leaves", "folhas"),
    ("saplings", "muda"),
    ("flowers", "flor"),
    ("small_flowers", "flor"),
    ("tall_flowers", "flor"),
    ("stone_bricks", "tijolos de pedra"),
    ("furnace_materials", "pedregulho"),
];

// ------------------------------------------------------------------
// Tags bakeadas: data/minecraft/tags/{block,item,entity_type}/**
// ------------------------------------------------------------------

/// Uma tag já resolvida (referências `#outra` expandidas) para os
/// nossos registros. `raw_ids` guarda os ids vanilla sem namespace
/// (ferramenta certa e checagem de loot precisam deles);
/// `unmapped` conta valores sem equivalente nosso — para receita
/// isso só restringe o representante, para loot com entrada de tag
/// derruba a tabela inteira para o fallback (probabilidade mudaria).
#[derive(Clone, Debug, Default)]
pub struct ResolvedTag {
    pub items: HashSet<ItemId>,
    pub blocks: HashSet<BlockId>,
    pub mobs: HashSet<MobKind>,
    pub raw_ids: HashSet<String>,
    pub unmapped: usize,
    /// Referência obrigatória ausente, namespace estranho, ciclo ou
    /// teto truncou expansão. Não confundir com entidade sem mob
    /// nosso (ex.: stray): o id cru dela continua válido.
    pub incomplete: bool,
}

/// Resultado do bake de tags + contadores de cobertura.
#[derive(Clone, Debug, Default)]
pub struct TagBake {
    /// Chave `block/mineable/pickaxe`, `item/planks`,
    /// `entity_type/undead` etc.
    pub by_key: HashMap<String, ResolvedTag>,
    pub files_seen: usize,
    pub files_parsed: usize,
    pub files_skipped: usize,
    pub values_seen: usize,
    pub values_resolved: usize,
    /// Referências cíclicas / acima do teto encontradas (cortadas).
    pub cycles_cut: usize,
}

impl TagBake {
    pub fn get(&self, registry: &str, name: &str) -> Option<&ResolvedTag> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        self.by_key.get(&format!("{registry}/{name}"))
    }
}

/// Teto de profundidade da resolução de tags (a real tem ~4 níveis).
const MAX_TAG_DEPTH: usize = 32;
/// Teto de valores expandidos por tag (bomba de datapack não trava).
const MAX_TAG_VALUES: usize = 65_536;

// ------------------------------------------------------------------
// Dados bakeados
// ------------------------------------------------------------------

/// Categorias gravadas na receita do Java, usadas pelas abas do livro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipeBookCategory { Building, Equipment, Redstone, Misc }

impl RecipeBookCategory {
    pub(crate) fn from_json(json:&Json)->Option<Self> {
        match json.get("category").and_then(Json::as_str) {
            Some("building")=>Some(Self::Building),
            Some("equipment")=>Some(Self::Equipment),
            Some("redstone")=>Some(Self::Redstone),
            Some("misc")|None=>Some(Self::Misc),
            Some(_)=>None,
        }
    }
}

/// Dados vanilla já convertidos para as tabelas próprias. Só guarda
/// o que mapeamos (nomes resolvidos + receitas convertidas): o resto
/// do arquivo é descartado na abertura.
#[derive(Debug, Default)]
pub struct VanillaData {
    /// Explicitly baked for the signed natural-plant support contract.
    #[cfg(feature="qa-creeper-plant-support")]
    plant_support_catalog:bool,
    /// De onde veio cada peça (para o log), ex.
    /// "lang: assets; receitas: texturas-minecraft.jar".
    pub source: String,
    /// Nome nosso -> nome oficial pt-BR (com acento/maiúscula).
    names_by_our: HashMap<&'static str, String>,
    /// Chave vanilla -> nome oficial (só chaves mapeadas).
    names_by_key: HashMap<String, String>,
    /// Total de chaves no arquivo de lang (antes do bake).
    pub lang_keys_total: usize,
    /// Receitas shaped/shapeless convertidas (deduplicadas).
    pub recipes: Vec<Recipe>,
    /// Música da jukebox no datapack local; nenhum dado de disco embutido.
    pub jukebox_songs: crate::jukebox::SongCatalog,
    #[cfg(feature="experimental-jukebox")]
    pub jukebox_texts: crate::jukebox_text::JukeboxTextCatalog,
    /// Regras de descoberta importadas uma vez, cada uma com chave estável.
    /// O jogo ainda não aplica progresso no save.
    pub recipe_discoveries: Vec<(String, recipe_discovery::RecipeDiscoveries)>,
    /// Avanços de jogo (não os desbloqueios de receitas), dados locais
    /// convertidos ao abrir. App/save ainda não ativam nesta etapa.
    pub advancements: crate::advancement::Catalog,
    advancement_visuals: HashMap<String,crate::texpack::HudSpriteMesh>,
    recipe_keys_by_signature: HashMap<String, Vec<String>>,
    recipe_categories: HashMap<String, Option<RecipeBookCategory>>,
    /// Fundições convertidas: entrada -> saída/XP.
    pub smelting: Vec<(ItemId, SmeltRecipe)>,
    pub campfire_cooking: Vec<(ItemId, crate::campfire::CookRecipe)>,
    #[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))]
    pub stonecutting: crate::stonecutter_core::Catalog,
    #[cfg(feature="qa-recovery-native-items")]
    pub(crate) native_echo_catalog:Option<crate::recovery_echo_catalog::Catalog>,
    #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
    pub(crate) stonecutter_acquisition:Option<Recipe>,
    #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
    pub(crate) stonecutter_break_verified:bool,
    /// Arquivos de receita vistos / pulados (sem equivalente nosso,
    /// tipo não suportado, JSON quebrado...).
    pub recipes_seen: usize,
    pub recipes_skipped: usize,
    /// Mescla com as receitas próprias (runtime): quantas vanilla
    /// entraram, quantas eram duplicadas exatas e quantas
    /// conflitavam com receita própria (própria venceu).
    pub recipes_merged_added: usize,
    pub recipes_merged_duplicates: usize,
    pub recipes_merged_conflicts: usize,
    /// Nomes das receitas conflitantes (teto pequeno, para o log).
    pub recipe_conflict_names: Vec<String>,
    /// Fundições vanilla novas na mescla / duplicadas-conflitantes.
    pub smelting_merged_added: usize,
    pub smelting_merged_conflicts: usize,
    /// Tags bakeadas (vazio sem fonte de `data/`).
    pub tags: TagBake,
    /// Ferramenta certa por bloco derivada das tags
    /// (`mineable/*` + `needs_*_tool`), indexada por `BlockId`.
    /// `None` = sem tag para o bloco: vale a tabela própria.
    pub tool_by_block: Vec<Option<(ToolKind, u8)>>,
    /// Loot bakeado (blocos/mobs/baús) + cobertura/fallback.
    pub loot: LootBake,
    /// Modelos de bloco bakeados (quads por bloco nosso) + cobertura.
    pub models: ModelBake,
    /// Tempo total de leitura+bake na abertura, em milissegundos.
    pub bake_ms: u64,
    /// Avisos não fatais da carga (arquivo quebrado pulado etc.).
    pub warnings: Vec<String>,
}

impl VanillaData {
    #[cfg(feature="qa-creeper-plant-support")]
    pub(crate) fn plant_support_catalog(&self)->bool{self.plant_support_catalog}
    /// Resolve icons whose item is absent from the playable registry.
    /// Opt-in startup operation on the same local pack as the UI.
    pub fn bake_advancement_visuals(&mut self,path:&Path){
        let keys:std::collections::BTreeSet<_>=self.advancements.entries.iter().filter(|a|a.icon.is_none())
            .filter_map(|a|a.icon_key.clone()).collect();
        self.advancement_visuals=crate::texpack::bake_advancement_icons(path,&keys.into_iter().collect::<Vec<_>>());
    }
    pub fn advancement_visual(&self,key:&str)->Option<&crate::texpack::HudSpriteMesh>{self.advancement_visuals.get(key)}
    /// Liga a chave de descoberta ao molde com saída e quantidade
    /// iguais; não confunde receita homônima ou conflito da mescla.
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    pub(crate) fn install_shelf_recipe_identity(&mut self,recipe:&Recipe,category:Option<RecipeBookCategory>){
        // The local shelf catalog has already validated this precise file,
        // recipe pattern, tags and output. Only attach its actual key and
        // category; discovery grants still come from parsed local rules.
        let signature=recipe_signature(recipe);
        self.recipe_keys_by_signature.insert(signature.clone(),vec!["minecraft:chiseled_bookshelf".into()]);
        self.recipe_categories.insert(signature,category);
    }
    pub fn local_recipe_keys(&self, recipe: &Recipe) -> &[String] {
        self.recipe_keys_by_signature.get(&recipe_signature(recipe))
            .map(Vec::as_slice).unwrap_or(&[])
    }

    /// Uma receita própria sem par local ou categoria conflitante
    /// fica sem categoria oficial, em vez de adivinhar pelo nome.
    pub fn has_recipe_categories(&self)->bool {
        self.recipe_categories.values().any(Option::is_some)
    }

    pub fn local_recipe_category(&self,recipe:&Recipe)->Option<RecipeBookCategory> {
        self.recipe_categories.get(&recipe_signature(recipe)).copied().flatten()
    }

    pub fn is_empty(&self) -> bool {
        #[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))]
        if !self.stonecutting.is_empty(){return false;}
        self.names_by_our.is_empty()
            && self.recipes.is_empty()
            && self.jukebox_songs.is_empty()
            && self.recipe_discoveries.is_empty()
            && self.advancements.entries.is_empty()
            && self.smelting.is_empty()
            && self.campfire_cooking.is_empty()
            && self.tags.by_key.is_empty()
            && self.loot.is_empty()
            && self.models.is_empty()
    }

    /// Quantos nomes nossos foram resolvidos pelo lang.
    pub fn names_resolved(&self) -> usize {
        self.names_by_our.len()
    }

    /// Nome oficial de exibição pelo nosso nome ("graveto") ou pela
    /// chave vanilla ("item.minecraft.stick"). `None` = sem
    /// equivalente/sem arquivo: quem chama usa o nome próprio.
    pub fn display_name(&self, name_or_key: &str) -> Option<&str> {
        if let Some(name) = self.names_by_our.get(name_or_key) {
            return Some(name);
        }
        self.names_by_key.get(name_or_key).map(String::as_str)
    }

    /// Nome de exibição com fallback para o nosso nome (o caso comum
    /// da UI: nunca fica sem rótulo).
    pub fn display_name_or<'a>(&'a self, our_name: &'a str) -> &'a str {
        self.display_name(our_name)
            .or_else(|| own_display_name(our_name))
            .unwrap_or(our_name)
    }

    /// Fundição vanilla convertida para o item, se houver.
    pub fn smelt_recipe(&self, input: ItemId) -> Option<SmeltRecipe> {
        self.smelting
            .iter()
            .find(|(id, _)| *id == input)
            .map(|(_, recipe)| *recipe)
    }

    pub fn campfire_recipe(&self, input:ItemId)->Option<crate::campfire::CookRecipe> {
        self.campfire_cooking.iter().find(|(id,_)|*id==input).map(|(_,recipe)|*recipe)
    }

    /// Receitas de runtime: próprias primeiro (tech/cinética/
    /// digital e adaptações intactas), vanilla convertidas depois,
    /// sem duplicar grade nem sobrescrever conflito. Determinístico:
    /// mesma fonte, mesma lista, mesma ordem.
    pub fn merged_recipes(&self) -> Vec<Recipe> {
        merge_recipes(self.own_recipes(), &self.recipes).0
    }

    fn own_recipes(&self) -> Vec<Recipe> {
        use crate::item::{ITEM_PLANKS, ITEM_SPRUCE_PLANKS};
        let allowed = self.tags.get("item", "planks").map(|tag| {
            (tag.items.contains(&ITEM_PLANKS), tag.items.contains(&ITEM_SPRUCE_PLANKS))
        });
        crate::crafting::recipes_for_initial_planks(allowed)
    }

    /// Fundição de runtime: própria vence em conflito de entrada;
    /// vanilla só entra para entrada que não tínhamos.
    pub fn merged_smelt_recipe(&self, input: ItemId) -> Option<SmeltRecipe> {
        crate::furnace::own_smelt_recipe(input).or_else(|| self.smelt_recipe(input))
    }

    /// Tag de bloco contém o bloco nosso?
    pub fn tag_contains_block(&self, tag: &str, block: BlockId) -> bool {
        self.tags
            .get("block", tag)
            .map(|t| t.blocks.contains(&block))
            .unwrap_or(false)
    }

    /// Tag de item contém o item nosso?
    pub fn tag_contains_item(&self, tag: &str, item: ItemId) -> bool {
        self.tags
            .get("item", tag)
            .map(|t| t.items.contains(&item))
            .unwrap_or(false)
    }

    /// Ferramenta certa do bloco pelas tags, se a fonte tinha tag
    /// para ele. `None` = usar a tabela própria do bloco.
    pub fn tool_for_block(&self, block: BlockId) -> Option<(ToolKind, u8)> {
        self.tool_by_block.get(block.0 as usize).copied().flatten()
    }

    /// Tabela de loot vanilla utilizável do bloco, se converteu
    /// inteira. `None` = fallback para a tabela própria.
    pub fn block_loot(&self, block: BlockId) -> Option<&LootTable> {
        self.loot.block_table(block)
    }

    /// Tabela de loot vanilla utilizável do mob (exceções
    /// preservadas devolvem `None` de propósito).
    pub fn mob_loot(&self, kind: MobKind) -> Option<&LootTable> {
        self.loot.mob_table(kind)
    }

    /// Tabela de loot vanilla utilizável do baú, se converteu.
    pub fn chest_loot(&self, kind: ChestLootKind) -> Option<&LootTable> {
        self.loot.chest_table(kind)
    }

    /// Saque de baú pela tabela vanilla, se ela converteu inteira.
    /// `None` = quem chama usa o saque próprio (fallback).
    pub fn chest_loot_roll(
        &self,
        kind: ChestLootKind,
        seed: u64,
        registry: &ItemRegistry,
    ) -> Option<Vec<crate::item::ItemStack>> {
        let table = self.chest_loot(kind)?;
        Some(self.roll_loot(table, &LootContext::new(seed), registry))
    }

    /// Sorteia uma tabela bakeada no contexto dado.
    pub fn roll_loot(
        &self,
        table: &LootTable,
        context: &LootContext,
        registry: &ItemRegistry,
    ) -> Vec<crate::item::ItemStack> {
        table.roll(context, registry, &|item| self.merged_smelt_recipe(item))
    }
}

/// Limpa códigos de formatação `§x` e espaços das pontas.
fn clean_lang_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            let _ = chars.next();
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

/// Bake do lang: parseia o arquivo inteiro uma vez, guarda só os
/// nomes mapeados. Devolve quantos nomes nossos resolveram.
fn bake_lang(data: &mut VanillaData, bytes: &[u8]) -> Result<usize, String> {
    let json = parse_json(bytes)?;
    let entries = json.as_obj().ok_or("lang não é um objeto JSON")?;
    data.lang_keys_total = entries.len();
    // Índice chave -> valor (última ocorrência vence).
    let mut by_key: HashMap<&str, &str> = HashMap::with_capacity(entries.len());
    for (key, value) in entries {
        if let Some(text) = value.as_str() {
            by_key.insert(key.as_str(), text);
        }
    }
    #[cfg(feature="experimental-jukebox")]
    {data.jukebox_texts=crate::jukebox_text::JukeboxTextCatalog::bake(&data.jukebox_songs,&by_key);}
    let mut resolved = 0;
    for (our_name, keys) in NAME_MAP {
        for key in *keys {
            if let Some(raw) = by_key.get(key) {
                let clean = clean_lang_value(raw);
                if clean.is_empty() {
                    continue;
                }
                data.names_by_key.insert((*key).to_string(), clean.clone());
                // Primeiro mapeamento do nome vence (ex.: "coelho"
                // item antes de mob, se um dia colidirem).
                if !data.names_by_our.contains_key(our_name) {
                    data.names_by_our.insert(our_name, clean);
                    resolved += 1;
                }
                break;
            }
        }
    }
    for definition in &crate::enchant::ENCHANT_DEFS {
        let key=definition.enchant.translation_key();
        if let Some(raw)=by_key.get(key) {
            let clean=clean_lang_value(raw);
            if !clean.is_empty() { data.names_by_key.insert(key.to_string(),clean); }
        }
    }
    for kind in crate::alchemy::EffectKind::ALL {
        let key=kind.translation_key();
        if let Some(raw)=by_key.get(key) {
            let clean=clean_lang_value(raw);
            if !clean.is_empty() { data.names_by_key.insert(key.to_string(),clean); }
        }
    }
    // Avanços e faixa de notificação: texto vem do lang pt-BR local,
    // não de cópia de textos de jogo no projeto. Limite por chave/valor.
    let mut advancement_keys:Vec<_>=by_key.keys().copied().filter(|k|
        k.len()<=160&&((k.starts_with("advancements.")&&(k.ends_with(".title")
            ||k.ends_with(".description")||k.starts_with("advancements.toast.")))
            ||matches!(*k,"gui.advancements"|"advancements.empty"|"advancements.sad_label"))).collect();
    advancement_keys.sort_unstable();
    for k in advancement_keys.into_iter().take(1024){
        let raw=by_key[k];if raw.len()>1024{continue;}
        let clean=clean_lang_value(raw);
        if !clean.is_empty(){data.names_by_key.insert(k.to_owned(),clean);}
    }
    Ok(resolved)
}

// ------------------------------------------------------------------
// Receitas: data/minecraft/recipe/*.json -> Recipe/SmeltRecipe
// ------------------------------------------------------------------

/// Resolve id vanilla ("minecraft:oak_planks" ou "oak_planks") para
/// o nosso ItemId, via nome nosso + registro de itens.
pub(crate) struct IdResolver {
    /// id vanilla sem namespace -> nosso nome.
    pub(crate) by_vanilla_id: HashMap<String, &'static str>,
    /// nosso nome -> ItemId (primeiro item com esse nome).
    pub(crate) by_our_name: HashMap<&'static str, ItemId>,
    /// ItemId -> nosso nome (para nomear a Recipe convertida).
    pub(crate) name_of: HashMap<ItemId, &'static str>,
    /// id vanilla de bloco -> blocos nossos (variantes incluídas).
    pub(crate) blocks_by_vanilla_id: HashMap<String, Vec<BlockId>>,
    /// Tags bakeadas, quando a fonte tinha `data/` (ingrediente de
    /// receita e entrada de loot resolvem por elas).
    pub(crate) tags: Option<std::rc::Rc<TagBake>>,
}

impl IdResolver {
    pub(crate) fn new() -> Self {
        let registry = ItemRegistry::new();
        let mut by_our_name: HashMap<&'static str, ItemId> = HashMap::new();
        let mut name_of: HashMap<ItemId, &'static str> = HashMap::new();
        for id in registry.ids() {
            if let Some(def) = registry.get(id) {
                by_our_name.entry(def.name).or_insert(crate::item::canonical_item_id(id));
                name_of.insert(id, def.name);
            }
        }
        let mut by_vanilla_id: HashMap<String, &'static str> = HashMap::new();
        // Item antes de bloco: "wheat"/"carrot" como ingrediente são
        // o item, não o bloco plantado.
        for prefix in ["item.minecraft.", "block.minecraft."] {
            for (our_name, keys) in NAME_MAP {
                if !by_our_name.contains_key(our_name) {
                    continue; // bloco sem item não vira ingrediente
                }
                for key in *keys {
                    if let Some(id) = key.strip_prefix(prefix) {
                        // Poção tem ID genérico; um livro encantado exige
                        // componentes que este resolvedor de IDs não lê.
                        if id.contains('.') || id == "enchanted_book" || id == "enchanted_golden_apple" {
                            // Maçã encantada: inventário QA sem loot comum até validar a fonte local real.
                            continue;
                        }
                        by_vanilla_id.entry(id.to_string()).or_insert(our_name);
                    }
                }
            }
        }
        for (id, our_name) in RECIPE_ID_ALIASES {
            if by_our_name.contains_key(our_name) {
                by_vanilla_id.entry((*id).to_string()).or_insert(our_name);
            }
        }
        #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
        if crate::stonecutter_station_qa::active(){by_vanilla_id.insert("stonecutter".into(),"cortador de pedra (QA)");}
        #[cfg(feature="qa-stonecutter-native")]
        if !crate::stonecutter_station_qa::active(){by_vanilla_id.insert("stonecutter".into(),"cortador de pedra");}
        #[cfg(feature="qa-recovery-native-items")]
        if crate::recovery_native::enabled(){
            by_vanilla_id.insert("recovery_compass".into(),crate::recovery_native::COMPASS_NAME);
            by_vanilla_id.insert("echo_shard".into(),crate::recovery_native::ECHO_NAME);
            by_vanilla_id.insert("disc_fragment_5".into(),"Fragmento de disco");
        }
        #[cfg(feature="qa-hay-native")]
        {by_vanilla_id.insert("hay_block".into(),crate::hay_native::NAME);}
        #[cfg(feature="qa-mycelium-native")]
        {by_vanilla_id.insert("mycelium".into(),crate::mycelium_native::NAME);}
        #[cfg(feature="qa-creeper-plant-support")]
        if native_plant_mapping_enabled()&&by_our_name.contains_key("muda de betula"){
            by_vanilla_id.insert("birch_sapling".into(),"muda de betula");
        }
        let mut blocks_by_vanilla_id: HashMap<String, Vec<BlockId>> = HashMap::new();
        for (block, vanilla_id) in crate::vanilla_loot::block_vanilla_map() {
            blocks_by_vanilla_id
                .entry(vanilla_id.to_string())
                .or_default()
                .push(block);
        }
        // Variantes unificadas também contam como membro de tag de
        // bloco (ex.: birch_log na tag logs aponta para o tronco).
        for (id, our_name) in RECIPE_ID_ALIASES {
            #[cfg(feature="qa-creeper-plant-support")]
            if native_plant_mapping_enabled()&&*id=="birch_sapling"{continue;}
            if let Some(item) = by_our_name.get(our_name) {
                if let Some(block) = registry.get(*item).and_then(|d| d.places) {
                    let entry = blocks_by_vanilla_id.entry((*id).to_string()).or_default();
                    if !entry.contains(&block) {
                        entry.push(block);
                    }
                }
            }
        }
        Self {
            by_vanilla_id,
            by_our_name,
            name_of,
            blocks_by_vanilla_id,
            tags: None,
        }
    }

    pub(crate) fn with_tags(mut self, tags: std::rc::Rc<TagBake>) -> Self {
        self.tags = Some(tags);
        self
    }

    pub(crate) fn item(&self, vanilla_id: &str) -> Option<ItemId> {
        let id = vanilla_id.strip_prefix("minecraft:").unwrap_or(vanilla_id);
        if id.contains(':') {
            return None; // outro namespace: sem equivalente nosso
        }
        let our_name = self.by_vanilla_id.get(id)?;
        self.by_our_name.get(our_name).copied()
    }

    /// Representante nosso de uma tag de ingrediente. A grade de
    /// crafting casa item exato, então a tag colapsa num
    /// representante determinístico: primeiro o canônico conhecido
    /// (`TAG_ALIASES`, ex.: planks -> tábuas) se ele estiver na tag
    /// bakeada; senão o menor ItemId resolvido da tag. Sem tag
    /// bakeada, vale só a tabela canônica (comportamento anterior).
    pub(crate) fn tag(&self, vanilla_tag: &str) -> Option<ItemId> {
        let tag = vanilla_tag.strip_prefix("minecraft:").unwrap_or(vanilla_tag);
        if tag.contains(':') {
            return None;
        }
        let canonical = TAG_ALIASES
            .iter()
            .find(|(t, _)| *t == tag)
            .and_then(|(_, name)| self.by_our_name.get(name).copied());
        if let Some(tags) = &self.tags {
            if let Some(resolved) = tags.get("item", tag) {
                if let Some(item) = canonical {
                    if resolved.items.contains(&item) {
                        return Some(item);
                    }
                }
                return resolved.items.iter().min().copied();
            }
        }
        canonical
    }

    /// Blocos nossos de um id vanilla de bloco (tag/loot).
    pub(crate) fn blocks(&self, vanilla_id: &str) -> Option<&[BlockId]> {
        let id = vanilla_id.strip_prefix("minecraft:").unwrap_or(vanilla_id);
        if id.contains(':') {
            return None;
        }
        self.blocks_by_vanilla_id.get(id).map(Vec::as_slice)
    }

    /// Mob nosso de um id vanilla de entidade (tag entity_type).
    pub(crate) fn mob(&self, vanilla_id: &str) -> Option<MobKind> {
        let id = vanilla_id.strip_prefix("minecraft:").unwrap_or(vanilla_id);
        crate::vanilla_loot::mob_for_vanilla_id(id)
    }

    // Treasure-map ID 1809 is a static legacy shipwreck/treasure
    // carrier, not the Java empty/filled MapItem. Keep item() and the
    // language aliases for existing treasure loot, but never substitute
    // the treasure item into an imported crafting/smelting ingredient or
    // result. Until physical map registry + MapStore are scoped, refuse.
    fn recipe_item(&self,id:&str)->Option<ItemId>{
        self.item(id).filter(|id|*id!=crate::item::ITEM_TREASURE_MAP)
    }
    fn recipe_tag(&self,tag:&str)->Option<ItemId>{
        self.tag(tag).filter(|id|*id!=crate::item::ITEM_TREASURE_MAP)
    }

    /// Ingrediente nos formatos 1.13–1.21+: string, {"item":..},
    /// {"id":..}, {"tag":..}, lista de alternativas (primeira que
    /// resolver) e {"items":[..]}.
    fn ingredient(&self, json: &Json) -> Option<ItemId> {
        match json {
            Json::Str(id) => {
                if let Some(tag) = id.strip_prefix('#') {
                    self.recipe_tag(tag)
                } else {
                    self.recipe_item(id)
                }
            }
            Json::Arr(alternatives) => alternatives.iter().find_map(|alt| self.ingredient(alt)),
            Json::Obj(_) => {
                if let Some(id) = json.get("item").and_then(Json::as_str) {
                    return self.recipe_item(id);
                }
                if let Some(id) = json.get("id").and_then(Json::as_str) {
                    return self.recipe_item(id);
                }
                if let Some(tag) = json.get("tag").and_then(Json::as_str) {
                    return self.recipe_tag(tag);
                }
                if let Some(items) = json.get("items").and_then(Json::as_arr) {
                    return items.iter().find_map(|alt| self.ingredient(alt));
                }
                None
            }
            _ => None,
        }
    }

    /// Resultado: {"id":..,"count":n} (1.20.5+), {"item":..} (antes)
    /// ou string solta.
    fn result(&self, json: &Json) -> Option<(ItemId, u8)> {
        match json {
            Json::Str(id) => self.recipe_item(id).map(|item| (item, 1)),
            Json::Obj(_) => {
                let id = json
                    .get("id")
                    .and_then(Json::as_str)
                    .or_else(|| json.get("item").and_then(Json::as_str))?;
                let item = self.recipe_item(id)?;
                let count = json
                    .get("count")
                    .and_then(Json::as_f64)
                    .map(|n| n.clamp(1.0, 64.0) as u8)
                    .unwrap_or(1);
                Some((item, count))
            }
            _ => None,
        }
    }
}

enum Converted {
    Crafting(Recipe),
    Smelting(ItemId, SmeltRecipe),
    Campfire(ItemId, crate::campfire::CookRecipe),
}

/// Converte um arquivo de receita. `None` = tipo não suportado ou
/// algum id sem equivalente nosso (receita pulada, sem chute).
fn convert_recipe(resolver: &IdResolver, json: &Json) -> Option<Converted> {
    let kind = json.get("type").and_then(Json::as_str)?;
    let kind = kind.strip_prefix("minecraft:").unwrap_or(kind);
    match kind {
        "crafting_shaped" => {
            let pattern_rows = json.get("pattern").and_then(Json::as_arr)?;
            let key = json.get("key")?;
            if pattern_rows.is_empty() || pattern_rows.len() > 3 {
                return None;
            }
            let mut width = 0usize;
            let mut rows: Vec<Vec<Option<ItemId>>> = Vec::new();
            for row in pattern_rows {
                let row = row.as_str()?;
                if row.chars().count() > 3 {
                    return None;
                }
                width = width.max(row.chars().count());
                let mut cells = Vec::new();
                for ch in row.chars() {
                    if ch == ' ' {
                        cells.push(None);
                    } else {
                        let ingredient = key.get(&ch.to_string())?;
                        cells.push(Some(resolver.ingredient(ingredient)?));
                    }
                }
                rows.push(cells);
            }
            if width == 0 {
                return None;
            }
            let (output, count) = resolver.result(json.get("result")?)?;
            let mut pattern = Vec::with_capacity(width * rows.len());
            for row in &rows {
                for x in 0..width {
                    pattern.push(row.get(x).copied().flatten());
                }
            }
            Some(Converted::Crafting(Recipe {
                name: resolver.name_of.get(&output).copied().unwrap_or("receita"),
                pattern,
                width,
                height: rows.len(),
                ingredients: Vec::new(),
                output,
                output_count: count,
                initial_planks: None,
            }))
        }
        "crafting_shapeless" => {
            let ingredients = json.get("ingredients").and_then(Json::as_arr)?;
            if ingredients.is_empty() || ingredients.len() > 9 {
                return None;
            }
            let mut items = Vec::with_capacity(ingredients.len());
            for ingredient in ingredients {
                items.push(resolver.ingredient(ingredient)?);
            }
            let (output, count) = resolver.result(json.get("result")?)?;
            Some(Converted::Crafting(Recipe {
                name: resolver.name_of.get(&output).copied().unwrap_or("receita"),
                pattern: Vec::new(),
                width: 0,
                height: 0,
                ingredients: items,
                output,
                output_count: count,
                initial_planks: None,
            }))
        }
        "smelting" => {
            let input = resolver.ingredient(json.get("ingredient")?)?;
            let (output, _) = resolver.result(json.get("result")?)?;
            let xp = json
                .get("experience")
                .and_then(Json::as_f64)
                .map(|n| n.clamp(0.0, 100.0) as f32)
                .unwrap_or(0.0);
            Some(Converted::Smelting(input, SmeltRecipe { output, xp }))
        }
        "campfire_cooking" => {
            let input=resolver.ingredient(json.get("ingredient")?)?;
            let (output,count)=resolver.result(json.get("result")?)?;
            let ticks=json.get("cookingtime").and_then(Json::as_f64)
                .unwrap_or(f64::from(crate::campfire::COOK_TICKS));
            if input==output || count!=1 || ticks.fract()!=0.
                || !(1.0..=f64::from(crate::campfire::MAX_RECIPE_TICKS)).contains(&ticks) {
                return None;
            }
            Some(Converted::Campfire(input,crate::campfire::CookRecipe{output,ticks:ticks as u16}))
        }
        // blasting/smoking/stonecutting/smithing/transmute:
        // sem sistema nosso equivalente nesta etapa.
        _ => None,
    }
}

/// Assinatura para deduplicar variantes que colapsam na nossa
/// receita (ex.: tábuas de cada madeira viram a mesma).
fn recipe_signature(recipe: &Recipe) -> String {
    let mut sig = format!("{}x{}>{}x{}", recipe.width, recipe.height, recipe.output.0, recipe.output_count);
    for cell in &recipe.pattern {
        sig.push_str(&format!(",{}", cell.map(|id| id.0 as i32).unwrap_or(-1)));
    }
    let mut ingredients: Vec<u16> = recipe.ingredients.iter().map(|id| id.0).collect();
    ingredients.sort_unstable();
    for id in ingredients {
        sig.push_str(&format!(";{id}"));
    }
    sig
}

/// Bake das receitas: parseia/converte cada arquivo, deduplica e
/// conta vistos/pulados. Arquivo quebrado pula, não derruba o resto.
fn bake_recipes(data: &mut VanillaData, files: &[(String, Vec<u8>)], resolver: &IdResolver) {
    let mut seen_signatures: HashSet<String> = HashSet::new();
    let mut seen_smelting: HashSet<ItemId> = HashSet::new();
    let mut seen_campfire = HashSet::new();
    for (name, bytes) in files {
        data.recipes_seen += 1;
        let json=parse_json(bytes).ok();
        #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
        if crate::stonecutter_station_qa::active(){
            if let Some(recipe)=json.as_ref().and_then(crate::stonecutter_station_qa::acquisition_recipe){
                data.stonecutter_acquisition=Some(recipe);continue;
            }
        }
        #[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))]
        if let Some(row)=json.as_ref().and_then(crate::stonecutter_core::Recipe::from_java_json){
            data.stonecutting.insert(row);continue;
        }
        let converted = json.as_ref().and_then(|json|convert_recipe(resolver,json));
        match converted {
            Some(Converted::Crafting(recipe)) => {
                let signature = recipe_signature(&recipe);
                let category=json.as_ref().and_then(RecipeBookCategory::from_json);
                data.recipe_categories.entry(signature.clone())
                    .and_modify(|old|{ if *old!=category { *old=None; } }).or_insert(category);
                let keys = data.recipe_keys_by_signature.entry(signature.clone()).or_default();
                if let Some(key) = recipe_discovery::recipe_key(name) {
                    if !keys.contains(&key) { keys.push(key); }
                }
                if seen_signatures.insert(signature) { data.recipes.push(recipe); }
            }
            Some(Converted::Smelting(input, recipe)) => {
                if seen_smelting.insert(input) {
                    data.smelting.push((input, recipe));
                }
            }
            Some(Converted::Campfire(input,recipe)) => {
                if seen_campfire.insert(input) {
                    data.campfire_cooking.push((input,recipe));
                }
            }
            None => data.recipes_skipped += 1,
        }
    }
}

/// Assinatura de grade para mescla: shaped aparada e canônica
/// quanto ao espelho horizontal (a grade casa espelhada), shapeless
/// com ingredientes ordenados. Duas receitas com a mesma assinatura
/// disputam a mesma grade no runtime.
fn recipe_grid_signature(recipe: &Recipe) -> String {
    if recipe.is_shapeless() {
        let mut ingredients: Vec<u16> = recipe.ingredients.iter().map(|id| id.0).collect();
        ingredients.sort_unstable();
        return format!("sem-forma:{ingredients:?}");
    }
    // Apara bordas vazias.
    let (mut min_x, mut min_y) = (recipe.width, recipe.height);
    let (mut max_x, mut max_y) = (0usize, 0usize);
    for y in 0..recipe.height {
        for x in 0..recipe.width {
            if recipe.pattern.get(y * recipe.width + x).copied().flatten().is_some() {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x {
        return "vazia".to_string();
    }
    let cell = |x: usize, y: usize| {
        recipe.pattern[y * recipe.width + x].map(|id| id.0 as i32).unwrap_or(-1)
    };
    let mut direct = Vec::new();
    let mut mirrored = Vec::new();
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            direct.push(cell(x, y));
            mirrored.push(cell(max_x - (x - min_x), y));
        }
    }
    let canonical = direct.min(mirrored);
    format!("{}x{}:{canonical:?}", max_x - min_x + 1, max_y - min_y + 1)
}

/// Mescla determinística de receitas: as próprias entram primeiro
/// e vencem qualquer disputa de grade; vanilla com grade nova
/// entra; duplicada exata e conflitante são contadas (conflito =
/// mesma grade, saída/quantidade diferentes — ex.: nossa lâmpada
/// de vidro e a vanilla de pedra luminosa têm grades diferentes e
/// coexistem; já uma vanilla que mudasse a saída da nossa grade
/// ficaria de fora e registrada).
pub fn merge_recipes(
    own: Vec<Recipe>,
    vanilla: &[Recipe],
) -> (Vec<Recipe>, usize, Vec<String>) {
    let mut merged = own;
    let mut by_signature: HashMap<String, (ItemId, u8)> = HashMap::new();
    for recipe in &merged {
        by_signature
            .entry(recipe_grid_signature(recipe))
            .or_insert((recipe.output, recipe.output_count));
    }
    let mut duplicates = 0usize;
    let mut conflicts: Vec<String> = Vec::new();
    for recipe in vanilla {
        let signature = recipe_grid_signature(recipe);
        match by_signature.get(&signature) {
            None => {
                by_signature.insert(signature, (recipe.output, recipe.output_count));
                merged.push(recipe.clone());
            }
            Some(&(output, count)) if output == recipe.output && count == recipe.output_count => {
                duplicates += 1;
            }
            Some(_) => {
                if conflicts.len() < 16 {
                    conflicts.push(recipe.name.to_string());
                } else if conflicts.len() == 16 {
                    conflicts.push("...".to_string());
                }
            }
        }
    }
    (merged, duplicates, conflicts)
}

/// Contadores da mescla de receitas/fundição para o log, calculados
/// uma vez no bake (não por consulta).
fn bake_merge_counters(data: &mut VanillaData) {
    let own = data.own_recipes();
    let own_len = own.len();
    let (merged, duplicates, conflicts) = merge_recipes(own, &data.recipes);
    data.recipes_merged_added = merged.len() - own_len;
    data.recipes_merged_duplicates = duplicates;
    data.recipes_merged_conflicts =
        data.recipes.len() - data.recipes_merged_added - duplicates;
    data.recipe_conflict_names = conflicts;
    let mut added = 0usize;
    let mut conflict = 0usize;
    for (input, recipe) in &data.smelting {
        match crate::furnace::own_smelt_recipe(*input) {
            None => added += 1,
            Some(own) if own.output != recipe.output => conflict += 1,
            Some(_) => {}
        }
    }
    data.smelting_merged_added = added;
    data.smelting_merged_conflicts = conflict;
}

// ------------------------------------------------------------------
// Bake de tags
// ------------------------------------------------------------------

/// Arquivo de tag cru já parseado: valores na ordem do arquivo
/// (`#outra` = referência; `required:false` tolera ausência).
struct RawTag {
    values: Vec<(String, bool)>,
}

fn parse_raw_tag(bytes: &[u8]) -> Option<RawTag> {
    let json = parse_json(bytes).ok()?;
    let values = json.get("values")?.as_arr()?;
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        match value {
            Json::Str(id) => out.push((id.clone(), true)),
            Json::Obj(_) => {
                let id = value.get("id").and_then(Json::as_str)?;
                let required = !matches!(value.get("required"), Some(Json::Bool(false)));
                out.push((id.to_string(), required));
            }
            _ => return None,
        }
    }
    Some(RawTag { values: out })
}

/// Resolve uma tag recursivamente com teto de profundidade e
/// detecção de ciclo. Valor sem equivalente nosso conta como
/// `unmapped` (não derruba a tag); referência a tag inexistente
/// com `required` também conta como não resolvida.
#[allow(clippy::too_many_arguments)]
fn resolve_tag(
    key: &str,
    raw: &HashMap<String, RawTag>,
    resolver: &IdResolver,
    depth: usize,
    visiting: &mut Vec<String>,
    out: &mut ResolvedTag,
    cycles_cut: &mut usize,
    budget: &mut usize,
) {
    if depth > MAX_TAG_DEPTH || visiting.iter().any(|k| k == key) {
        *cycles_cut += 1;
        out.incomplete=true;
        return;
    }
    let Some(tag) = raw.get(key) else {
        out.unmapped += 1;
        out.incomplete=true;
        return;
    };
    let registry = key.split('/').next().unwrap_or("");
    visiting.push(key.to_string());
    for (value, required) in &tag.values {
        if *budget == 0 {
            *cycles_cut += 1;
            out.incomplete=true;
            break;
        }
        *budget -= 1;
        if let Some(reference) = value.strip_prefix('#') {
            let reference = reference.strip_prefix("minecraft:").unwrap_or(reference);
            if reference.contains(':') {
                if *required {
                    out.unmapped += 1;
                    out.incomplete=true;
                }
                continue;
            }
            let reference_key=format!("{registry}/{reference}");
            if !*required&&!raw.contains_key(&reference_key){
                // Mantém contador legado; ausência explicitamente
                // opcional não torna a definição incompleta.
                out.unmapped+=1;
                continue;
            }
            resolve_tag(
                &reference_key,
                raw,
                resolver,
                depth + 1,
                visiting,
                out,
                cycles_cut,
                budget,
            );
            continue;
        }
        let id = value.strip_prefix("minecraft:").unwrap_or(value);
        if id.contains(':') {
            if *required {
                out.unmapped += 1;
                out.incomplete=true;
            }
            continue;
        }
        out.raw_ids.insert(id.to_string());
        let resolved = match registry {
            "item" => resolver.item(id).map(|item| {
                out.items.insert(item);
            }),
            "block" => resolver.blocks(id).map(|blocks| {
                for block in blocks {
                    out.blocks.insert(*block);
                }
            }),
            "entity_type" => resolver.mob(id).map(|mob| {
                out.mobs.insert(mob);
                // Um único id Java representa ambas as variantes.
                if mob==MobKind::MooshroomRed{out.mobs.insert(MobKind::MooshroomBrown);}
            }),
            _ => None,
        };
        if resolved.is_none() && *required {
            out.unmapped += 1;
        }
    }
    visiting.pop();
}

/// Bake das tags de `data/`: só os registros que usamos
/// (block/item/entity_type); o resto é pulado e contado.
fn bake_tags(files: &[(String, Vec<u8>)], resolver: &IdResolver) -> TagBake {
    let mut bake = TagBake::default();
    let mut raw: HashMap<String, RawTag> = HashMap::new();
    for (key, bytes) in files {
        bake.files_seen += 1;
        let registry = key.split('/').next().unwrap_or("");
        if !matches!(registry, "block" | "item" | "entity_type") {
            bake.files_skipped += 1;
            continue;
        }
        match parse_raw_tag(bytes) {
            Some(tag) => {
                bake.files_parsed += 1;
                bake.values_seen += tag.values.len();
                raw.insert(key.clone(), tag);
            }
            None => bake.files_skipped += 1,
        }
    }
    let mut keys: Vec<String> = raw.keys().cloned().collect();
    keys.sort();
    for key in keys {
        let mut resolved = ResolvedTag::default();
        let mut budget = MAX_TAG_VALUES;
        resolve_tag(
            &key,
            &raw,
            resolver,
            0,
            &mut Vec::new(),
            &mut resolved,
            &mut bake.cycles_cut,
            &mut budget,
        );
        bake.by_key.insert(key, resolved);
    }
    // Valores resolvidos = ids crus distintos que têm equivalente
    // nosso em alguma tag (contagem de cobertura, não de uso).
    let mut resolved_ids: HashSet<String> = HashSet::new();
    for (key, tag) in &bake.by_key {
        let registry = key.split('/').next().unwrap_or("");
        for id in &tag.raw_ids {
            let ok = match registry {
                "item" => resolver.item(id).is_some(),
                "block" => resolver.blocks(id).is_some(),
                "entity_type" => resolver.mob(id).is_some(),
                _ => false,
            };
            if ok {
                resolved_ids.insert(format!("{registry}/{id}"));
            }
        }
    }
    bake.values_resolved = resolved_ids.len();
    bake
}

/// Ferramenta certa por bloco a partir das tags: `mineable/*` diz o
/// tipo, `needs_stone/iron/diamond_tool` o tier mínimo (2/3/4 na
/// nossa escala: 1 madeira, 2 pedra, 3 ferro, 4 diamante). Bloco
/// fora de qualquer `mineable/*` fica `None` (tabela própria).
/// Bloco tech/cinética/digital não tem id vanilla: nunca entra.
fn bake_tool_by_block(tags: &TagBake) -> Vec<Option<(ToolKind, u8)>> {
    let registry_len = crate::block::BlockRegistry::new().len();
    let mut out: Vec<Option<(ToolKind, u8)>> = vec![None; registry_len];
    if tags.by_key.is_empty() {
        return out;
    }
    let mineable: [(ToolKind, &str); 4] = [
        (ToolKind::Pickaxe, "mineable/pickaxe"),
        (ToolKind::Axe, "mineable/axe"),
        (ToolKind::Shovel, "mineable/shovel"),
        (ToolKind::Hoe, "mineable/hoe"),
    ];
    let needs: [(u8, &str); 3] = [
        (2, "needs_stone_tool"),
        (3, "needs_iron_tool"),
        (4, "needs_diamond_tool"),
    ];
    for (block, vanilla_id) in crate::vanilla_loot::block_vanilla_map() {
        let mut found: Option<(ToolKind, u8)> = None;
        for (kind, tag_name) in mineable {
            if let Some(tag) = tags.get("block", tag_name) {
                if tag.raw_ids.contains(vanilla_id) {
                    // Tipo que exige tier mínimo é o que colhe; os
                    // demais só aceleram. Se dois tipos listam o
                    // bloco, o primeiro na ordem picareta/machado/
                    // pá/enxada vence (determinístico).
                    let mut tier = 0u8;
                    for (needs_tier, needs_name) in needs {
                        if let Some(needs_tag) = tags.get("block", needs_name) {
                            if needs_tag.raw_ids.contains(vanilla_id) {
                                tier = tier.max(needs_tier);
                            }
                        }
                    }
                    // Bloco que exige ferramenta para dropar mas não
                    // está em needs_*: tier 1 (madeira basta), como
                    // pedra/pedregulho no clássico. Quem decide se
                    // exige é a nossa tabela (min_tool_tier > 0);
                    // aqui só registramos tipo+tier da tag e quem
                    // consome combina com o próprio.
                    found = Some((kind, tier));
                    break;
                }
            }
        }
        if let Some(slot) = out.get_mut(block.0 as usize) {
            *slot = found;
        }
    }
    out
}

// ------------------------------------------------------------------
// Fonte: jar/zip por seek ou pasta (assets extraída / launcher)
// ------------------------------------------------------------------

const MAX_LANG_BYTES: u64 = 16 * 1024 * 1024;
const MAX_RECIPE_BYTES: u64 = 256 * 1024;
const MAX_RECIPE_FILES: usize = 4096;
const MAX_RECIPES_TOTAL_BYTES: u64 = 32 * 1024 * 1024;
const MAX_ZIP_ENTRIES: u64 = 200_000;
const MAX_CENTRAL_DIR_BYTES: u64 = 64 * 1024 * 1024;

/// Peças cruas de uma fonte, antes do bake.
#[derive(Default)]
struct RawPieces {
    lang: Option<Vec<u8>>,
    recipes: Vec<(String, Vec<u8>)>,
    jukebox_songs: Vec<(String, Vec<u8>)>,
    recipe_discoveries: Vec<(String, Vec<u8>)>,
    advancements: Vec<(String, Vec<u8>)>,
    /// Chave `blocks/diamond_ore`, `entities/pig`, `chests/...`.
    loot: Vec<(String, Vec<u8>)>,
    /// Chave `block/mineable/pickaxe`, `item/planks`, ...
    tags: Vec<(String, Vec<u8>)>,
    /// Blockstates dos blocos do mapa de modelos: nome -> JSON cru.
    blockstates: Vec<(String, Vec<u8>)>,
    /// Modelos referenciados (+ cadeia de parent): `block/...` -> cru.
    models: Vec<(String, Vec<u8>)>,
}

impl RawPieces {
    fn is_empty(&self) -> bool {
        self.lang.is_none()
            && self.recipes.is_empty()
            && self.jukebox_songs.is_empty()
            && self.recipe_discoveries.is_empty()
            && self.advancements.is_empty()
            && self.loot.is_empty()
            && self.tags.is_empty()
            && self.blockstates.is_empty()
    }
}

fn read_file_capped(path: &Path, cap: u64) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > cap {
        return None;
    }
    std::fs::read(path).ok()
}

/// Raízes candidatas de uma pasta: ela mesma, o pai quando ela já é
/// uma subpasta conhecida (`assets`, `minecraft`, `data`...) e as
/// subpastas imediatas (pacote com uma pasta extra por cima, ou
/// `.minecraft` apontado direto). Limitado, sem seguir symlink.
fn folder_roots(path: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut push = |candidate: PathBuf| {
        if !roots.contains(&candidate) {
            roots.push(candidate);
        }
    };
    let base = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if matches!(base, "assets" | "minecraft" | "data" | "lang" | "recipe" | "recipes" | "loot_table" | "loot_tables" | "tags") {
        if let Some(parent) = path.parent() {
            push(parent.to_path_buf());
        }
    }
    push(path.to_path_buf());
    if let Ok(entries) = std::fs::read_dir(path) {
        let mut children: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().map(|k| k.is_dir()).unwrap_or(false))
            .map(|entry| entry.path())
            .collect();
        children.sort();
        for child in children.into_iter().take(128) {
            push(child);
        }
    }
    roots
}

const LANG_RELPATHS: &[&str] = &[
    "assets/minecraft/lang/pt_br.json",
    "minecraft/lang/pt_br.json",
    "lang/pt_br.json",
    "pt_br.json",
];

const RECIPE_RELDIRS: &[&str] = &[
    "data/minecraft/recipe",
    "data/minecraft/recipes",
    "minecraft/recipe",
    "minecraft/recipes",
    "recipe",
    "recipes",
];

/// Lang via índice de assets do launcher: `assets/indexes/*.json`
/// mapeia "minecraft/lang/pt_br.json" -> hash; o arquivo mora em
/// `assets/objects/<2 primeiros>/<hash>`. É onde o pt_br realmente
/// fica na instalação (o jar só traz en_us).
fn lang_from_asset_index(roots: &[PathBuf]) -> Option<Vec<u8>> {
    for root in roots {
        for indexes in [root.join("indexes"), root.join("assets/indexes")] {
            let Ok(entries) = std::fs::read_dir(&indexes) else { continue };
            let mut index_files: Vec<PathBuf> = entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|p| p.extension().map(|e| e == "json").unwrap_or(false))
                .collect();
            index_files.sort();
            // Índice mais novo tende a ser o de nome maior/último;
            // qualquer um com pt_br serve, tenta do último ao primeiro.
            for index_path in index_files.iter().rev().take(32) {
                let Some(bytes) = read_file_capped(index_path, MAX_JSON_BYTES as u64) else {
                    continue;
                };
                let Ok(json) = parse_json(&bytes) else { continue };
                let Some(hash) = json
                    .get("objects")
                    .and_then(|objects| objects.get("minecraft/lang/pt_br.json"))
                    .and_then(|entry| entry.get("hash"))
                    .and_then(Json::as_str)
                else {
                    continue;
                };
                if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                    continue;
                }
                let objects_dir = indexes
                    .parent()
                    .map(|assets| assets.join("objects"))
                    .unwrap_or_default();
                let object_path = objects_dir.join(&hash[..2]).join(hash);
                if let Some(lang) = read_file_capped(&object_path, MAX_LANG_BYTES) {
                    return Some(lang);
                }
            }
        }
    }
    None
}

const LOOT_RELDIRS: &[&str] = &[
    "data/minecraft/loot_table",
    "data/minecraft/loot_tables",
    "minecraft/loot_table",
    "minecraft/loot_tables",
    "loot_table",
    "loot_tables",
];

const DISCOVERY_RELDIRS: &[&str] = &[
    "data/minecraft/advancement/recipes",
    "data/minecraft/advancements/recipes",
    "minecraft/advancement/recipes",
    "minecraft/advancements/recipes",
    "advancement/recipes",
    "advancements/recipes",
];

const ADVANCEMENT_RELDIRS: &[&str] = &[
    "data/minecraft/advancement", "data/minecraft/advancements",
    "minecraft/advancement", "minecraft/advancements",
    "advancement", "advancements",
];

const TAG_RELDIRS: &[&str] = &[
    "data/minecraft/tags",
    "minecraft/tags",
    "tags",
];

/// Lê uma pasta de dados recursivamente (loot/tags têm subpastas),
/// com tetos de arquivos/bytes/profundidade. Chave = caminho
/// relativo sem `.json`, com `/`.
fn load_data_dir(roots: &[PathBuf], reldirs: &[&str]) -> Vec<(String, Vec<u8>)> {
    load_data_dir_filtered(roots,reldirs,false)
}
fn load_data_dir_filtered(roots:&[PathBuf],reldirs:&[&str],skip_recipe_root:bool)->Vec<(String,Vec<u8>)>{
    fn walk(
        dir: &Path,
        prefix: &str,
        depth: usize,
        out: &mut Vec<(String, Vec<u8>)>,
        total: &mut u64,
        skip_recipe_root:bool,
    ) {
        if depth > 6 || out.len() >= MAX_RECIPE_FILES || *total > MAX_RECIPES_TOTAL_BYTES {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .collect();
        paths.sort();
        for path in paths {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            if path.is_dir() {
                if skip_recipe_root&&depth==0&&name=="recipes"{continue;}
                let child_prefix = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}/{name}")
                };
                walk(&path, &child_prefix, depth + 1, out, total,skip_recipe_root);
            } else if name.ends_with(".json") {
                if let Some(bytes) = read_file_capped(&path, MAX_RECIPE_BYTES) {
                    *total += bytes.len() as u64;
                    if *total > MAX_RECIPES_TOTAL_BYTES {
                        return;
                    }
                    let stem = name.strip_suffix(".json").unwrap_or(&name);
                    let key = if prefix.is_empty() {
                        stem.to_string()
                    } else {
                        format!("{prefix}/{stem}")
                    };
                    out.push((key, bytes));
                }
            }
        }
    }
    for rel in reldirs {
        for root in roots {
            let dir = root.join(rel);
            if !dir.is_dir() {
                continue;
            }
            let mut out = Vec::new();
            let mut total = 0u64;
            walk(&dir, "", 0, &mut out, &mut total,skip_recipe_root);
            if !out.is_empty() {
                out.sort_by(|a, b| a.0.cmp(&b.0));
                return out;
            }
        }
    }
    Vec::new()
}


/// Coleta referências `"model": "..."` de um blockstate (variants e
/// multipart, incluindo listas ponderadas).
fn collect_model_refs(json: &Json, out: &mut Vec<String>) {
    match json {
        Json::Obj(entries) => {
            for (key, value) in entries {
                if key == "model" {
                    if let Some(model) = value.as_str() {
                        out.push(model.to_string());
                    }
                } else {
                    collect_model_refs(value, out);
                }
            }
        }
        Json::Arr(items) => {
            for item in items {
                collect_model_refs(item, out);
            }
        }
        _ => {}
    }
}

/// Lê só o necessário para o bake de modelos: os blockstates do
/// mapa explícito, os modelos que eles referenciam e a cadeia de
/// `parent` — nunca os milhares de modelos do jar. `get` recebe o
/// caminho canônico (`assets/minecraft/blockstates/oak_door.json`,
/// `assets/minecraft/models/block/oak_stairs.json`) e resolve o
/// layout da fonte (zip com pasta extra, pasta `assets`, etc.).
fn read_model_pieces<F: FnMut(&str) -> Option<Vec<u8>>>(
    mut get: F,
) -> (Vec<(String, Vec<u8>)>, Vec<(String, Vec<u8>)>) {
    const MAX_MODELS: usize = 512;
    let mut blockstates: Vec<(String, Vec<u8>)> = Vec::new();
    let mut queue: Vec<String> = Vec::new();
    for name in crate::vanilla_model::needed_blockstates() {
        let path = format!("assets/minecraft/blockstates/{name}.json");
        if let Some(bytes) = get(&path) {
            if let Ok(json) = parse_json(&bytes) {
                collect_model_refs(&json, &mut queue);
            }
            blockstates.push((name.to_string(), bytes));
        }
    }
    if !blockstates.is_empty(){
        // Braços laterais e os modelos de drop só derivam de blockstates.
        queue.push("block/redstone_dust_side".to_string());
        queue.extend(crate::vanilla_model::CONNECTOR_DROP_MODELS.into_iter().map(str::to_owned));
    }
    // Entidade: não há blockstate da moldura no Java.
    queue.push(crate::vanilla_model::ITEM_FRAME_MODEL.to_string());
    queue.push(crate::vanilla_model::GLOW_FRAME_MODEL.to_string());
    let mut models: Vec<(String, Vec<u8>)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(reference) = queue.pop() {
        let Some(path) = reference
            .strip_prefix("minecraft:")
            .or(Some(reference.as_str()))
        else {
            continue;
        };
        if reference.contains(':') && !reference.starts_with("minecraft:") {
            continue; // outro namespace: fallback no bake
        }
        let path = path.to_string();
        if !seen.insert(path.clone()) || models.len() >= MAX_MODELS {
            continue;
        }
        let file = format!("assets/minecraft/models/{path}.json");
        if let Some(bytes) = get(&file) {
            if let Ok(json) = parse_json(&bytes) {
                if let Some(parent) = json.get("parent").and_then(Json::as_str) {
                    queue.push(parent.to_string());
                }
            }
            models.push((path, bytes));
        }
    }
    blockstates.sort_by(|a, b| a.0.cmp(&b.0));
    models.sort_by(|a, b| a.0.cmp(&b.0));
    (blockstates, models)
}

/// Variantes de layout de um caminho canônico dentro de uma pasta:
/// canônico, sem `assets/`, sem `assets/minecraft/`.
fn layout_variants(canonical: &str) -> Vec<String> {
    let mut out = vec![canonical.to_string()];
    if let Some(rest) = canonical.strip_prefix("assets/") {
        out.push(rest.to_string());
        if let Some(rest) = rest.strip_prefix("minecraft/") {
            out.push(rest.to_string());
        }
    }
    out
}

fn folder_pieces(path: &Path) -> RawPieces {
    let roots = folder_roots(path);
    let mut pieces = RawPieces::default();
    // Lang: layout canônico primeiro, em qualquer raiz.
    'lang: for rel in LANG_RELPATHS {
        for root in &roots {
            if let Some(bytes) = read_file_capped(&root.join(rel), MAX_LANG_BYTES) {
                pieces.lang = Some(bytes);
                break 'lang;
            }
        }
    }
    if pieces.lang.is_none() {
        pieces.lang = lang_from_asset_index(&roots);
    }
    // Receitas: primeira pasta de receitas não vazia.
    'recipes: for rel in RECIPE_RELDIRS {
        for root in &roots {
            let dir = root.join(rel);
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            let mut files: Vec<PathBuf> = entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|p| p.extension().map(|e| e == "json").unwrap_or(false))
                .collect();
            files.sort();
            let mut total = 0u64;
            let mut loaded: Vec<(String, Vec<u8>)> = Vec::new();
            for file in files.into_iter().take(MAX_RECIPE_FILES) {
                let Some(bytes) = read_file_capped(&file, MAX_RECIPE_BYTES) else {
                    continue;
                };
                total += bytes.len() as u64;
                if total > MAX_RECIPES_TOTAL_BYTES {
                    break;
                }
                let name = file
                    .file_stem()
                    .and_then(|n| n.to_str())
                    .unwrap_or("receita")
                    .to_string();
                loaded.push((name, bytes));
            }
            if !loaded.is_empty() {
                pieces.recipes = loaded;
                break 'recipes;
            }
        }
    }
    pieces.jukebox_songs = load_data_dir(&roots, &["data/minecraft/jukebox_song","minecraft/jukebox_song","jukebox_song"]);
    pieces.jukebox_songs.retain(|(name,_)|crate::jukebox::disc_id(name).is_some());
    pieces.recipe_discoveries = load_data_dir(&roots, DISCOVERY_RELDIRS);
    pieces.advancements = load_data_dir_filtered(&roots,ADVANCEMENT_RELDIRS,true);
    pieces.loot = load_data_dir(&roots, LOOT_RELDIRS);
    pieces.tags = load_data_dir(&roots, TAG_RELDIRS);
    let (blockstates, models) = read_model_pieces(|canonical| {
        for variant in layout_variants(canonical) {
            for root in &roots {
                if let Some(bytes) = read_file_capped(&root.join(&variant), MAX_RECIPE_BYTES) {
                    return Some(bytes);
                }
            }
        }
        None
    });
    pieces.blockstates = blockstates;
    pieces.models = models;
    pieces
}

// ---- ZIP por seek: só diretório central + entradas que interessam ----

#[derive(Clone)]
struct ZipEntryRef {
    method: u16,
    crc: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    local_offset: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum DataKind {
    Recipe,
    RecipeDiscovery,
    Advancement,
    JukeboxSong,
    Loot,
    Tag,
}

enum PieceKind {
    Lang(u8),
    Data(u8, DataKind, String),
}

/// Classifica um caminho dentro do zip: lang pt_br ou receita do
/// namespace minecraft (layouts canônicos e com pasta extra por
/// cima). Prioridade maior = layout mais canônico.
fn classify_zip_path(name: &str) -> Option<PieceKind> {
    let normalized = name.replace('\\', "/");
    let normalized = normalized.trim_start_matches("./").trim_start_matches('/');
    let parts: Vec<&str> = normalized.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return None;
    }
    // Lang: termina em lang/pt_br.json (ou é o próprio arquivo).
    if parts.last() == Some(&"pt_br.json") {
        let priority = if parts.len() >= 4
            && parts[parts.len() - 4..] == ["assets", "minecraft", "lang", "pt_br.json"]
        {
            5
        } else if parts.len() >= 3 && parts[parts.len() - 3..] == ["minecraft", "lang", "pt_br.json"] {
            4
        } else if parts.len() >= 2 && parts[parts.len() - 2] == "lang" {
            3
        } else if parts.len() == 1 {
            2
        } else {
            return None;
        };
        return Some(PieceKind::Lang(priority));
    }
    // Dados: .../recipe|recipes|loot_table|loot_tables|tags/<...>.json
    // no namespace minecraft (data/minecraft, minecraft ou raiz,
    // com pasta extra por cima), nunca assets/. `.class` nem entra:
    // só `.json` é classificado.
    if !parts.last().map(|p| p.ends_with(".json")).unwrap_or(false) {
        return None;
    }
    if parts.first() == Some(&"assets") {
        return None;
    }
    for i in 0..parts.len().saturating_sub(1) {
        let (kind, canonical) = match parts[i] {
            "recipe" => (DataKind::Recipe, true),
            "recipes" => (DataKind::Recipe, false),
            "jukebox_song" => (DataKind::JukeboxSong, true),
            "advancement" if parts.get(i+1)==Some(&"recipes") => (DataKind::RecipeDiscovery,true),
            "advancements" if parts.get(i+1)==Some(&"recipes") => (DataKind::RecipeDiscovery,false),
            "advancement" => (DataKind::Advancement,true),
            "advancements" => (DataKind::Advancement,false),
            "loot_table" => (DataKind::Loot, true),
            "loot_tables" => (DataKind::Loot, false),
            "tags" => (DataKind::Tag, true),
            _ => continue,
        };
        let prefix = &parts[..i];
        let priority = if prefix.len() >= 2 && prefix[prefix.len() - 2..] == ["data", "minecraft"] {
            if canonical { 5 } else { 4 }
        } else if prefix.last() == Some(&"minecraft") {
            3
        } else if prefix.is_empty() {
            2
        } else {
            continue;
        };
        let start = i+1+usize::from(kind==DataKind::RecipeDiscovery);
        let stem = parts[start..].join("/");
        let stem = stem.strip_suffix(".json").unwrap_or(&stem).to_string();
        return Some(PieceKind::Data(priority, kind, stem));
    }
    None
}
fn read_exact_at(file: &mut File, offset: u64, len: usize) -> Result<Vec<u8>, String> {
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| format!("seek no zip: {e}"))?;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf)
        .map_err(|e| format!("leitura do zip: {e}"))?;
    Ok(buf)
}

fn u16le(bytes: &[u8], pos: usize) -> Option<u16> {
    bytes.get(pos..pos + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32le(bytes: &[u8], pos: usize) -> Option<u32> {
    bytes
        .get(pos..pos + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn u64le(bytes: &[u8], pos: usize) -> Option<u64> {
    bytes
        .get(pos..pos + 8)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
}

/// Extrai uma entrada (stored ou deflate via texpack::inflate),
/// conferindo tamanho e CRC.
fn extract_zip_entry(
    file: &mut File,
    entry: &ZipEntryRef,
    cap: u64,
) -> Result<Vec<u8>, String> {
    if entry.uncompressed_size > cap {
        return Err(format!("entrada grande demais ({} bytes)", entry.uncompressed_size));
    }
    let header = read_exact_at(file, entry.local_offset, 30)?;
    if u32le(&header, 0) != Some(0x0403_4b50) {
        return Err("cabeçalho local do zip inválido".into());
    }
    let name_len = u16le(&header, 26).unwrap_or(0) as u64;
    let extra_len = u16le(&header, 28).unwrap_or(0) as u64;
    let data_offset = entry.local_offset + 30 + name_len + extra_len;
    let compressed = read_exact_at(file, data_offset, entry.compressed_size as usize)?;
    let data = match entry.method {
        0 => compressed,
        8 => crate::texpack::inflate_capped(&compressed, entry.uncompressed_size as usize)?,
        other => return Err(format!("método de compressão zip não suportado: {other}")),
    };
    if data.len() as u64 != entry.uncompressed_size {
        return Err("tamanho descomprimido não confere".into());
    }
    if entry.crc != 0 && crate::texpack::crc32(&data) != entry.crc {
        return Err("CRC da entrada do zip não confere".into());
    }
    Ok(data)
}

/// Lê apenas as definições, tag placeable e PNGs de quadros da mesma
/// instalação selecionada pelo texpack. Nada é distribuído.
pub fn painting_catalog_from_local(path:&Path)->Result<crate::painting::Catalog,String>{
    if path.is_dir(){
        let root=path.canonicalize().map_err(|e|e.to_string())?;
        crate::painting::bake_from_local(|rel|{
            let file=root.join(rel).canonicalize().ok()?;
            if !file.starts_with(&root){return None;}
            let meta=file.metadata().ok()?;
            if !meta.is_file()||meta.len()>4*1024*1024{return None;}
            std::fs::read(file).ok()
        })
    }else{
        let (mut file,entries)=zip_index(path)?;
        let mut map=HashMap::new();
        for (name,entry) in entries{
            let n=name.trim_start_matches("./").trim_start_matches('/');
            let rel=["data/minecraft/painting_variant/","data/minecraft/tags/painting_variant/","assets/minecraft/textures/painting/"]
                .iter().find_map(|prefix|n.find(prefix).filter(|&i|i==0||n.as_bytes()[i-1]==b'/').map(|i|&n[i..]));
            if let Some(rel)=rel{
                if map.insert(rel.to_owned(),entry).is_some(){return Err("entrada de quadro duplicada".into());}
            }
        }
        crate::painting::bake_from_local(|rel|map.get(rel).and_then(|e|extract_zip_entry(&mut file,e,4*1024*1024).ok()))
    }
}

/// Detached composter geometry probe from exactly one explicitly supplied
/// local Java archive. No download, global model registration or assets copy.
#[cfg(feature="qa-composter-local-catalog")]
pub fn composter_catalog_from_local_jar(path:&Path,base_layers:u32,cap:u32)->Result<crate::composter_local_catalog::Catalog,String>{
    const ENTRY_CAP:u64=4*1024*1024;const ARCHIVE_CAP:u64=512*1024*1024;
    if !path.is_absolute()||path.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){return Err("explicit absolute local Java JAR required".into());}
    let meta=path.symlink_metadata().map_err(|e|e.to_string())?;
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("local reference must not be a reparse point".into());}}
    if !meta.is_file()||meta.file_type().is_symlink()||meta.len()>ARCHIVE_CAP{return Err("invalid local Java archive".into());}
    let (mut f,entries)=zip_index(path)?;let mut map=HashMap::new();
    for (n,e) in entries{if n=="version.json"||n=="assets/minecraft/blockstates/composter.json"||n.starts_with("assets/minecraft/models/block/")||n.starts_with("assets/minecraft/textures/block/"){if map.insert(n,e).is_some(){return Err("duplicate composter catalog entry".into());}}}
    crate::composter_local_catalog::bake_from_local(base_layers,cap,|rel|{
        let e=map.get(rel)?;if e.compressed_size>ENTRY_CAP||e.uncompressed_size>ENTRY_CAP{return None;}
        let header=read_exact_at(&mut f,e.local_offset,30).ok()?;
        if u32le(&header,0)!=Some(0x0403_4b50)||u16le(&header,8)!=Some(e.method)||u16le(&header,6).is_none_or(|flags|flags&1!=0){return None;}
        let len=usize::from(u16le(&header,26)?);if len!=rel.len()||read_exact_at(&mut f,e.local_offset.checked_add(30)?,len).ok()?.as_slice()!=rel.as_bytes(){return None;}
        let bytes=extract_zip_entry(&mut f,e,ENTRY_CAP).ok()?;if crate::texpack::crc32(&bytes)!=e.crc{return None;}Some(bytes)
    })
}
/// Read the signed-room catalog from exactly one user-selected local folder/JAR.
#[cfg(feature="qa-chiseled-bookshelf-catalog")]
pub fn chiseled_bookshelf_catalog_from_local(path:&Path)->Result<crate::chiseled_bookshelf_catalog_qa::Catalog,String>{
    const CAP:u64=4*1024*1024;
    if path.is_dir(){
        let root=path.canonicalize().map_err(|e|e.to_string())?;
        crate::chiseled_bookshelf_catalog_qa::bake_from_local(|rel|{
            let p=root.join(rel).canonicalize().ok()?;
            if !p.starts_with(&root){return None;}let m=p.metadata().ok()?;
            if !m.is_file()||m.len()>CAP{return None;}std::fs::read(p).ok()
        })
    }else{
        let (mut f,entries)=zip_index(path)?;
        let mut map=HashMap::new();
        for (n,e) in entries{
            if n=="version.json"||n=="data/minecraft/recipe/chiseled_bookshelf.json"
                ||n=="assets/minecraft/blockstates/chiseled_bookshelf.json"
                ||n=="assets/minecraft/items/chiseled_bookshelf.json"||n.starts_with("assets/minecraft/models/item/")
                ||n.starts_with("assets/minecraft/models/block/")||n.starts_with("assets/minecraft/textures/block/"){
                if map.insert(n,e).is_some(){return Err("duplicate bookshelf catalog entry".into());}
            }
        }
        crate::chiseled_bookshelf_catalog_qa::bake_from_local(|rel|map.get(rel).and_then(|e|extract_zip_entry(&mut f,e,CAP).ok()))
    }
}
/// Dedicated R diagnostic: exactly one local Ancient City chest loot entry.
#[cfg(feature="qa-recovery-compass-runtime")]
pub(crate) fn recovery_echo_catalog_from_local(path:&Path)->Result<crate::recovery_echo_catalog::Catalog,String>{
    const CAP:u64=256*1024;
    if path.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){return Err("R echo requires a local JAR".into());}
    let (mut file,index)=zip_index(path)?;
    let mut matched=index.iter().filter(|(name,_)|name==crate::recovery_echo_catalog::LOCAL_PATH);
    let (_,entry)=matched.next().ok_or("local Ancient City loot entry absent")?;
    if matched.next().is_some()||entry.compressed_size>CAP||entry.uncompressed_size>CAP{return Err("duplicate or oversized Ancient City loot entry".into());}
    let bytes=extract_zip_entry(&mut file,entry,CAP)?;
    if crate::texpack::crc32(&bytes)!=entry.crc{return Err("Ancient City loot CRC mismatch".into());}
    crate::recovery_echo_catalog::Catalog::from_bytes(&bytes)
}
/// Read only the explicit locally authorized End city structure-set
/// metadata. No assets, templates, code or audio are extracted here.
#[cfg(feature="qa-end-city-region-catalog")]
pub fn end_city_region_catalog_from_local(path:&Path)->Result<crate::end_city_region_qa::Placement,String>{
    const NAME:&str="data/minecraft/worldgen/structure_set/end_cities.json";
    const CAP:u64=64*1024;
    if !path.is_absolute()||path.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){return Err("explicit local Java JAR required".into());}
    let (mut f,index)=zip_index(path)?;
    let mut entries=index.iter().filter(|(name,_)|name==NAME);
    let (_,e)=entries.next().ok_or("local end_cities structure set absent")?;
    if entries.next().is_some()||e.compressed_size>CAP||e.uncompressed_size>CAP{return Err("duplicate/oversize local End city metadata".into());}
    let bytes=extract_zip_entry(&mut f,e,CAP)?;
    if crate::texpack::crc32(&bytes)!=e.crc{return Err("local End city metadata CRC mismatch".into());}
    crate::end_city_region_qa::Placement::from_local(&bytes).ok_or("unsupported End city placement metadata".into())
}

/// Índice do zip: nome + referência de cada entrada (sem extrair).
/// Aloca um nome por entrada (jar tem dezenas de milhares: poucos MB
/// transitórios na abertura, descartados depois do bake).
fn zip_index(path: &Path) -> Result<(File, Vec<(String, ZipEntryRef)>), String> {
    let mut file = File::open(path).map_err(|e| format!("abrir {}: {e}", path.display()))?;
    let file_len = file.metadata().map_err(|e| e.to_string())?.len();
    if file_len < 22 {
        return Err("arquivo pequeno demais para ser ZIP/JAR".into());
    }
    // End Of Central Directory no rabo do arquivo.
    let tail_len = file_len.min(65_557) as usize;
    let tail = read_exact_at(&mut file, file_len - tail_len as u64, tail_len)?;
    let mut eocd = None;
    for pos in (0..=tail_len - 22).rev() {
        if u32le(&tail, pos) == Some(0x0605_4b50) {
            eocd = Some(pos);
            break;
        }
    }
    let eocd = eocd.ok_or("não é ZIP/JAR (sem diretório central)")?;
    let mut count = u16le(&tail, eocd + 10).ok_or("ZIP truncado")? as u64;
    let mut cd_size = u32le(&tail, eocd + 12).ok_or("ZIP truncado")? as u64;
    let mut cd_offset = u32le(&tail, eocd + 16).ok_or("ZIP truncado")? as u64;
    // ZIP64: valores saturados apontam para o registro estendido,
    // localizado pelo locator logo antes do EOCD.
    if count == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_offset == 0xFFFF_FFFF {
        let eocd_abs = file_len - tail_len as u64 + eocd as u64;
        if eocd_abs < 20 {
            return Err("ZIP64 sem locator".into());
        }
        let locator = read_exact_at(&mut file, eocd_abs - 20, 20)?;
        if u32le(&locator, 0) != Some(0x0706_4b50) {
            return Err("ZIP64 sem locator".into());
        }
        let record_offset = u64le(&locator, 8).ok_or("ZIP64 truncado")?;
        let record = read_exact_at(&mut file, record_offset, 56)?;
        if u32le(&record, 0) != Some(0x0606_4b50) {
            return Err("registro ZIP64 inválido".into());
        }
        count = u64le(&record, 32).ok_or("ZIP64 truncado")?;
        cd_size = u64le(&record, 40).ok_or("ZIP64 truncado")?;
        cd_offset = u64le(&record, 48).ok_or("ZIP64 truncado")?;
    }
    if count > MAX_ZIP_ENTRIES || cd_size > MAX_CENTRAL_DIR_BYTES {
        return Err("diretório central do ZIP grande demais".into());
    }
    if cd_offset.checked_add(cd_size).map(|end| end > file_len).unwrap_or(true) {
        return Err("diretório central fora do arquivo".into());
    }
    let cd = read_exact_at(&mut file, cd_offset, cd_size as usize)?;

    let mut entries: Vec<(String, ZipEntryRef)> = Vec::new();
    let mut pos = 0usize;
    for _ in 0..count {
        if u32le(&cd, pos) != Some(0x0201_4b50) {
            break;
        }
        let method = u16le(&cd, pos + 10).ok_or("ZIP truncado")?;
        let crc = u32le(&cd, pos + 16).ok_or("ZIP truncado")?;
        let mut compressed_size = u32le(&cd, pos + 20).ok_or("ZIP truncado")? as u64;
        let mut uncompressed_size = u32le(&cd, pos + 24).ok_or("ZIP truncado")? as u64;
        let name_len = u16le(&cd, pos + 28).ok_or("ZIP truncado")? as usize;
        let extra_len = u16le(&cd, pos + 30).ok_or("ZIP truncado")? as usize;
        let comment_len = u16le(&cd, pos + 32).ok_or("ZIP truncado")? as usize;
        let mut local_offset = u32le(&cd, pos + 42).ok_or("ZIP truncado")? as u64;
        let name_start = pos + 46;
        let name_bytes = cd
            .get(name_start..name_start + name_len)
            .ok_or("ZIP truncado")?;
        // ZIP64: tamanhos/offset reais no extra field 0x0001.
        if compressed_size == 0xFFFF_FFFF
            || uncompressed_size == 0xFFFF_FFFF
            || local_offset == 0xFFFF_FFFF
        {
            let mut extra = name_start + name_len;
            let extra_end = extra + extra_len;
            while extra + 4 <= extra_end {
                let tag = u16le(&cd, extra).unwrap_or(0);
                let size = u16le(&cd, extra + 2).unwrap_or(0) as usize;
                if tag == 0x0001 {
                    let mut field = extra + 4;
                    let mut take64 = |current: u64| -> u64 {
                        if current == 0xFFFF_FFFF {
                            let value = u64le(&cd, field).unwrap_or(0);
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
        if name_bytes.ends_with(b"/") {
            continue;
        }
        let name = String::from_utf8_lossy(name_bytes).replace('\\', "/");
        entries.push((
            name,
            ZipEntryRef { method, crc, compressed_size, uncompressed_size, local_offset },
        ));
    }
    Ok((file, entries))
}

fn zip_pieces(path: &Path) -> Result<RawPieces, String> {
    let (mut file, entries) = zip_index(path)?;
    let mut best_lang: Option<(u8, ZipEntryRef)> = None;
    let mut data: HashMap<(DataKind, String), (u8, ZipEntryRef)> = HashMap::new();
    for (name, entry) in &entries {
        let entry = entry.clone();
        if !name.ends_with(".json") {
            continue;
        }
        let Some(kind) = classify_zip_path(&name) else { continue };
        match kind {
            PieceKind::Lang(priority) => {
                if best_lang.as_ref().map(|(p, _)| priority > *p).unwrap_or(true) {
                    best_lang = Some((priority, entry));
                }
            }
            PieceKind::Data(priority, data_kind, stem) => {
                // Tags fora dos registros que usamos nem são extraídas
                // (worldgen/enchantment/... são a maioria dos arquivos).
                if data_kind == DataKind::Tag
                    && !matches!(
                        stem.split('/').next(),
                        Some("block" | "item" | "entity_type")
                    )
                {
                    continue;
                }
                // Loot fora de blocks/entities/chests não é usado
                // (gameplay/fishing, archaeology...): não extrai.
                if data_kind == DataKind::Loot
                    && !matches!(
                        stem.split('/').next(),
                        Some("blocks" | "entities" | "chests")
                    )
                {
                    continue;
                }
                if data_kind==DataKind::JukeboxSong && crate::jukebox::disc_id(&stem).is_none(){continue;}
                let key = (data_kind, stem);
                let replace = data
                    .get(&key)
                    .map(|(p, _)| priority > *p)
                    .unwrap_or(true);
                if replace {
                    data.insert(key, (priority, entry));
                }
            }
        }
    }

    let mut pieces = RawPieces::default();
    if let Some((_, entry)) = best_lang {
        pieces.lang = Some(extract_zip_entry(&mut file, &entry, MAX_LANG_BYTES)?);
    }
    for data_kind in [DataKind::Recipe, DataKind::RecipeDiscovery, DataKind::Advancement, DataKind::JukeboxSong, DataKind::Loot, DataKind::Tag] {
        let mut stems: Vec<String> = data
            .keys()
            .filter(|(kind, _)| *kind == data_kind)
            .map(|(_, stem)| stem.clone())
            .collect();
        stems.sort();
        let mut total = 0u64;
        let mut loaded: Vec<(String, Vec<u8>)> = Vec::new();
        for stem in stems.into_iter().take(MAX_RECIPE_FILES) {
            let (_, entry) = &data[&(data_kind, stem.clone())];
            // Arquivo individual quebrado/grande pula, não derruba o jar.
            if let Ok(bytes) = extract_zip_entry(&mut file, entry, MAX_RECIPE_BYTES) {
                total += bytes.len() as u64;
                if total > MAX_RECIPES_TOTAL_BYTES {
                    break;
                }
                loaded.push((stem, bytes));
            }
        }
        match data_kind {
            DataKind::Recipe => pieces.recipes = loaded,
            DataKind::RecipeDiscovery => pieces.recipe_discoveries = loaded,
            DataKind::Advancement => pieces.advancements = loaded,
            DataKind::JukeboxSong => pieces.jukebox_songs = loaded,
            DataKind::Loot => pieces.loot = loaded,
            DataKind::Tag => pieces.tags = loaded,
        }
    }
    // Modelos de bloco: só blockstates do mapa + modelos/pais
    // referenciados, casando o caminho canônico ou com pasta extra
    // por cima (o caminho mais curto vence, = layout mais canônico).
    let (blockstates, models) = read_model_pieces(|canonical| {
        let variants = layout_variants(canonical);
        let mut best: Option<&ZipEntryRef> = None;
        let mut best_len = usize::MAX;
        for (name, entry) in &entries {
            if !name.ends_with(".json") {
                continue;
            }
            for variant in &variants {
                let matches = name == variant
                    || name
                        .strip_suffix(variant.as_str())
                        .map(|prefix| prefix.ends_with('/'))
                        .unwrap_or(false);
                if matches && name.len() < best_len {
                    best = Some(entry);
                    best_len = name.len();
                }
            }
        }
        best.and_then(|entry| extract_zip_entry(&mut file, entry, MAX_RECIPE_BYTES).ok())
    });
    pieces.blockstates = blockstates;
    pieces.models = models;
    Ok(pieces)
}

fn read_pieces(path: &Path) -> Result<RawPieces, String> {
    if path.is_dir() {
        return Ok(folder_pieces(path));
    }
    // Apontar direto para o pt_br.json também funciona.
    if path.file_name().map(|n| n == "pt_br.json").unwrap_or(false) {
        let lang = read_file_capped(path, MAX_LANG_BYTES)
            .ok_or_else(|| format!("não consegui ler {}", path.display()))?;
        return Ok(RawPieces { lang: Some(lang), ..RawPieces::default() });
    }
    zip_pieces(path)
}

// ------------------------------------------------------------------
// Descoberta e carga global (uma vez, preguiçosa)
// ------------------------------------------------------------------

/// Nomes procurados ao lado do executável e na pasta atual, nesta
/// ordem: os mesmos do texpack, mais `dados-minecraft.jar/.zip`
/// (cópia do jar só para dados, sem mexer no pacote de texturas).
pub const DATA_NAMES: &[&str] = &[
    "texturas-minecraft.jar",
    "texturas-minecraft.zip",
    "dados-minecraft.jar",
    "dados-minecraft.zip",
    "assets.zip",
    "texturas-minecraft",
    "assets",
    "textures.zip",
    "textures",
];

/// Candidatos existentes nos diretórios dados (versão testável da
/// descoberta), em ordem de prioridade, sem duplicar caminho.
pub fn discover_in(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        for name in DATA_NAMES {
            let candidate = dir.join(name);
            if candidate.exists() && !found.contains(&candidate) {
                found.push(candidate);
            }
        }
    }
    found
}

/// Interpretação da variável `DADOS_MINECRAFT` (testável sem mexer
/// no ambiente do processo).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnvChoice {
    /// Não definida: descoberta normal ao lado do executável.
    Unset,
    /// `nenhum`/`off`/vazio: desligado mesmo com arquivo presente.
    Disabled,
    /// Caminho explícito (arquivo ou pasta).
    Path(PathBuf),
}

pub fn parse_env_value(value: Option<&str>) -> EnvChoice {
    match value {
        None => EnvChoice::Unset,
        Some(raw) => {
            let trimmed = raw.trim();
            if matches!(trimmed.to_ascii_lowercase().as_str(), "" | "nenhum" | "off") {
                EnvChoice::Disabled
            } else {
                EnvChoice::Path(PathBuf::from(trimmed))
            }
        }
    }
}

/// Carrega e bakeia de uma fonte só. `Err` = fonte ilegível ou sem
/// nenhuma peça (lang/receitas); peça quebrada vira aviso e o resto
/// aproveita.
#[cfg(feature="qa-creeper-plant-support")]
thread_local!{static NATIVE_PLANT_MAPPING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
#[cfg(feature="qa-creeper-plant-support")]
pub(crate) fn native_plant_mapping_enabled()->bool{NATIVE_PLANT_MAPPING.with(|c|c.get())}
#[cfg(feature="qa-creeper-plant-support")]
fn with_native_plant_mapping<R>(f:impl FnOnce()->R)->R{
    struct Reset(bool);
    impl Drop for Reset{fn drop(&mut self){NATIVE_PLANT_MAPPING.with(|c|c.set(self.0));}}
    let previous=NATIVE_PLANT_MAPPING.with(|c|c.replace(true));let _reset=Reset(previous);f()
}
#[cfg(feature="qa-creeper-plant-support")]
pub(crate) fn load_native_plant_support_from_path(path:&Path)->Result<VanillaData,String>{
    with_native_plant_mapping(||load_from_path(path))
}
#[cfg(all(test,feature="qa-creeper-plant-support"))]
pub(crate) fn test_native_plant_mapping<R>(f:impl FnOnce()->R)->R{with_native_plant_mapping(f)}
pub fn load_from_path(path: &Path) -> Result<VanillaData, String> {
    load_from_paths(&[path.to_path_buf()])
        .ok_or_else(|| format!("nenhum dado vanilla aproveitável em {}", path.display()))
}

/// Carrega mesclando fontes por peça: lang/receitas/loot/tags vêm,
/// cada um, da primeira fonte que tiver a peça. É o caso real:
/// jar (data/) + pasta `assets` do launcher (pt_br).
/// `None` = nenhuma fonte tinha nada aproveitável.
pub fn load_from_paths(paths: &[PathBuf]) -> Option<VanillaData> {
    load_from_paths_with_visual(paths, None)
}

fn load_from_paths_with_visual(paths: &[PathBuf], visual: Option<&Path>) -> Option<VanillaData> {
    let started = std::time::Instant::now();
    let mut lang: Option<(String, Vec<u8>)> = None;
    let mut recipes: Option<(String, Vec<(String, Vec<u8>)>)> = None;
    let mut jukebox_songs: Option<(String,crate::jukebox::SongCatalog)> = None;
    let mut recipe_discoveries: Option<(String, Vec<(String, Vec<u8>)>)> = None;
    let mut advancements: Option<(String, Vec<(String, Vec<u8>)>)> = None;
    let mut loot: Option<(String, Vec<(String, Vec<u8>)>)> = None;
    let mut tags: Option<(String, Vec<(String, Vec<u8>)>)> = None;
    let mut model_files: Option<(
        String,
        Vec<(String, Vec<u8>)>,
        Vec<(String, Vec<u8>)>,
    )> = None;
    let mut warnings: Vec<String> = Vec::new();
    // A geometria usa a mesma referência local que forneceu os pixels.
    // Extraímos só a peça visual primeiro. Lang, receitas, loot e tags
    // continuam seguindo a ordem anterior de descoberta.
    let mut pinned = visual.and_then(|p| read_pieces(p).ok().map(|pieces| (p, pieces)));
    if let Some((path, pieces)) = &mut pinned {
        if !pieces.blockstates.is_empty() {
            let label = path.file_name().and_then(|n| n.to_str()).unwrap_or("Java local").to_owned();
            model_files = Some((label, std::mem::take(&mut pieces.blockstates), std::mem::take(&mut pieces.models)));
        }
    }
    for path in paths {
        if lang.is_some()
            && recipes.is_some()
            && jukebox_songs.is_some()
            && recipe_discoveries.is_some()
            && advancements.is_some()
            && loot.is_some()
            && tags.is_some()
            && model_files.is_some()
        {
            break;
        }
        let label = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("fonte")
            .to_string();
        let pieces = if pinned.as_ref().is_some_and(|(pinned_path, _)| *pinned_path == path) {
            Ok(pinned.take().unwrap().1)
        } else {
            read_pieces(path)
        };
        match pieces {
            Ok(pieces) => {
                if pieces.is_empty() {
                    continue; // ex.: textures.zip só com texturas
                }
                if lang.is_none() {
                    if let Some(bytes) = pieces.lang {
                        lang = Some((label.clone(), bytes));
                    }
                }
                if recipes.is_none() && !pieces.recipes.is_empty() {
                    recipes = Some((label.clone(), pieces.recipes));
                }
                if jukebox_songs.is_none()&&!pieces.jukebox_songs.is_empty(){
                    let catalog=crate::jukebox::SongCatalog::from_local(&pieces.jukebox_songs);
                    if catalog.rejected>0{warnings.push(format!("jukebox {label}: {} registros rejeitados",catalog.rejected));}
                    if !catalog.is_empty(){
                        jukebox_songs=Some((label.clone(),catalog));
                    }
                }
                if recipe_discoveries.is_none() && !pieces.recipe_discoveries.is_empty() {
                    recipe_discoveries = Some((label.clone(), pieces.recipe_discoveries));
                }
                if advancements.is_none() && !pieces.advancements.is_empty() {
                    advancements = Some((label.clone(), pieces.advancements));
                }
                if loot.is_none() && !pieces.loot.is_empty() {
                    loot = Some((label.clone(), pieces.loot));
                }
                if tags.is_none() && !pieces.tags.is_empty() {
                    tags = Some((label.clone(), pieces.tags));
                }
                if model_files.is_none() && !pieces.blockstates.is_empty() {
                    model_files = Some((label, pieces.blockstates, pieces.models));
                }
            }
            Err(error) => warnings.push(format!("{}: {error}", path.display())),
        }
    }
    if lang.is_none()
        && recipes.is_none()
        && jukebox_songs.is_none()
        && recipe_discoveries.is_none()
        && advancements.is_none()
        && loot.is_none()
        && tags.is_none()
        && model_files.is_none()
    {
        return None;
    }
    let mut data = VanillaData { warnings,
        #[cfg(feature="qa-creeper-plant-support")] plant_support_catalog:native_plant_mapping_enabled(),
        ..VanillaData::default() };
    let mut source_parts: Vec<String> = Vec::new();
    let mut jukebox_source=None;
    if let Some((label,catalog))=jukebox_songs{
        data.jukebox_songs=catalog;
        #[cfg(feature="experimental-jukebox")]
        {data.jukebox_texts=crate::jukebox_text::JukeboxTextCatalog::bake(&data.jukebox_songs,&HashMap::new());}
        if !data.jukebox_songs.is_empty(){jukebox_source=Some(format!("jukebox songs de {label}"));}
    }
    if let Some((label, bytes)) = lang {
        match bake_lang(&mut data, &bytes) {
            Ok(_) => source_parts.push(format!("lang pt_br de {label}")),
            Err(error) => data
                .warnings
                .push(format!("lang de {label} quebrado ({error}); nomes próprios")),
        }
    }
    if let Some(label)=jukebox_source{source_parts.push(label);}
    // Ordem do bake: tags primeiro (receita/loot resolvem por elas),
    // depois receitas, depois loot. Tudo uma vez, na abertura.
    let base_resolver = IdResolver::new();
    let tag_bake = match tags {
        Some((label, files)) => {
            let bake = bake_tags(&files, &base_resolver);
            source_parts.push(format!("tags de {label}"));
            bake
        }
        None => TagBake::default(),
    };
    data.tool_by_block = bake_tool_by_block(&tag_bake);
    let resolver = base_resolver.with_tags(std::rc::Rc::new(tag_bake.clone()));
    data.tags = tag_bake;
    if let Some((label, files)) = recipes {
        bake_recipes(&mut data, &files, &resolver);
        source_parts.push(format!("receitas de {label}"));
    }
    if let Some((label, files)) = recipe_discoveries {
        data.recipe_discoveries = files.into_iter().filter_map(|(name,bytes)| {
            let key = recipe_discovery::rule_key(&name)?;
            let rules=recipe_discovery::RecipeDiscoveries::from_local(&bytes,&data.tags,|id|resolver.item(id))?;
            Some((key,rules))
        }).collect();
        if !data.recipe_discoveries.is_empty() {
            source_parts.push(format!("descobertas de receitas de {label}"));
        }
    }
    if let Some((label, files)) = advancements {
        let entries=files.into_iter().filter_map(|(name,bytes)|
            crate::advancement::Advancement::from_local(&name,&bytes,&data.tags,|id|resolver.item(id))).collect();
        if let Some(catalog)=crate::advancement::Catalog::new(entries){
            if !catalog.entries.is_empty(){source_parts.push(format!("avanços de {label}"));}
            data.advancements=catalog;
        }else{data.warnings.push("catálogo de avanços inválido".into());}
    }
    if let Some((label, files)) = loot {
        #[cfg(feature="qa-recovery-native-items")]
        if crate::recovery_native::enabled(){
            if files.iter().filter(|(k,_)|k=="chests/ancient_city").count()==1{
                data.native_echo_catalog=files.iter().find(|(k,_)|k=="chests/ancient_city")
                    .and_then(|(_,b)|crate::recovery_echo_catalog::Catalog::from_bytes(b).ok());
            }
        }
        #[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
        if crate::stonecutter_station_qa::active(){
            data.stonecutter_break_verified=crate::stonecutter_station_qa::exact_tool_tags(&data.tags)
                &&files.iter().filter(|(key,_)|key=="blocks/stonecutter").count()==1
                &&files.iter().find(|(key,_)|key=="blocks/stonecutter").and_then(|(_,b)|parse_json(b).ok()).is_some_and(|j|crate::stonecutter_station_qa::exact_loot(&j));
        }
        data.loot = crate::vanilla_loot::bake_loot(&files, &resolver);
        source_parts.push(format!("loot de {label}"));
        if data.loot.fishing_fish.is_some() {
            source_parts.push(format!("espécies da pesca de {label}"));
        }
    }
    if let Some((label, blockstate_files, model_files)) = model_files {
        let parse_map = |files: Vec<(String, Vec<u8>)>| -> HashMap<String, Json> {
            files
                .into_iter()
                .filter_map(|(name, bytes)| parse_json(&bytes).ok().map(|json| (name, json)))
                .collect()
        };
        data.models = crate::vanilla_model::bake_models(
            &parse_map(blockstate_files),
            &parse_map(model_files),
            crate::block::BlockRegistry::new().len(),
        );
        source_parts.push(format!("modelos de bloco de {label}"));
    }
    bake_merge_counters(&mut data);
    data.source = source_parts.join("; ");
    data.bake_ms = started.elapsed().as_millis() as u64;
    if data.is_empty() {
        None
    } else {
        Some(data)
    }
}
/// Complementa os pacotes locais com a referência explícita e as duas
/// versões suportadas pelo launcher. Só arquivos existentes; nenhum
/// download, importação de modpack ou leitura de áudio.
fn append_java_data(candidates:&mut Vec<PathBuf>,pin:Option<&Path>,roots:&[PathBuf]){
    let mut roots=roots.to_vec();
    if let Some(pin)=pin.filter(|p|p.is_absolute()&&p.is_file()&&p.extension().is_some_and(|e|e=="jar")){
        if !candidates.iter().any(|p|p==pin){candidates.push(pin.to_owned());}
        if let Some(root)=crate::texpack::java_root_for_pin(pin){
            roots.retain(|p|p!=&root);roots.insert(0,root);
        }
    }
    for root in &roots{
        if !root.is_absolute(){continue;}
        for v in ["1.21.1","1.21.8"]{
            let jar=root.join("versions").join(v).join(format!("{v}.jar"));
            if jar.is_file()&&!candidates.contains(&jar){candidates.push(jar);}
        }
    }
    for root in roots{
        if !root.is_absolute(){continue;}
        let assets=root.join("assets");
        if assets.join("indexes").is_dir()&&assets.join("objects").is_dir()&&!candidates.contains(&assets){
            candidates.push(assets);
        }
    }
}
/// Carga completa pela descoberta (env, ao lado do executável e
/// instalação Java padrão no Windows). Não registra log; quem
/// chama (`global`) registra uma vez.
pub fn load() -> Option<VanillaData> {
    match parse_env_value(std::env::var("DADOS_MINECRAFT").ok().as_deref()) {
        EnvChoice::Disabled => None,
        EnvChoice::Path(path) if path.exists() => load_from_paths(&[path]),
        EnvChoice::Path(_) | EnvChoice::Unset => {
            let mut dirs: Vec<PathBuf> = Vec::new();
            if let Some(dir) = crate::diag::exe_dir() {
                dirs.push(dir);
            }
            if let Ok(cwd) = std::env::current_dir() {
                if !dirs.contains(&cwd) {
                    dirs.push(cwd);
                }
            }
            let mut candidates = discover_in(&dirs);
            let pin = crate::texpack::java_data_reference();
            append_java_data(&mut candidates,pin.as_deref(),&crate::texpack::java_roots());
            let visual = pin.as_deref().filter(|pin|
                crate::texpack::global().is_some_and(|pack| pack.source_path == *pin));
            load_from_paths_with_visual(&candidates, visual)
        }
    }
}

static GLOBAL: OnceLock<Option<VanillaData>> = OnceLock::new();

/// Dados vanilla globais, descobertos e bakeados na primeira
/// chamada. Registra o resumo no `jogo.log` uma única vez. Chamar
/// na abertura (antes do primeiro frame) para o custo ficar fora do
/// jogo; depois é só consulta.
pub fn global() -> Option<&'static VanillaData> {
    #[cfg(feature="qa-composter-runtime")]
    if let Some(data)=crate::composter_runtime::data(){return Some(data);}
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    if let Some(data)=crate::chiseled_bookshelf_runtime::data(){return Some(data);}
    #[cfg(feature="qa-stonecutter-runtime")]
    if let Some(data)=crate::stonecutter_station_qa::runtime_data(){return Some(data);}
    GLOBAL
        .get_or_init(|| {
            if parse_env_value(std::env::var("DADOS_MINECRAFT").ok().as_deref())
                == EnvChoice::Disabled
            {
                crate::diag::info("dados vanilla: desligado via DADOS_MINECRAFT; nomes/receitas/loot proprios");
                return None;
            }
            match load() {
                Some(mut data) => {
                    crate::diag::info(&format!("toca-discos: catalogo local {}/{} discos ({}); somente dados locais",data.jukebox_songs.len(),crate::jukebox::DISC_NAMES.len(),data.source));
                    if std::env::var_os(crate::advancement_qa::ROOT_ENV).is_some(){
                        if let Some(pack)=crate::texpack::global(){data.bake_advancement_visuals(&pack.source_path);}
                    }
                    crate::diag::info(&format!(
                        "dados vanilla: {}: {}/{} nomes pt_br resolvidos ({} chaves no arquivo), \
                         {} receitas + {} fundicoes convertidas ({} arquivos vistos, {} pulados), \
                         bake {} ms na abertura",
                        data.source,
                        data.names_resolved(),
                        NAME_MAP.len(),
                        data.lang_keys_total,
                        data.recipes.len(),
                        data.smelting.len(),
                        data.recipes_seen,
                        data.recipes_skipped,
                        data.bake_ms,
                    ));
                    crate::diag::info(&format!(
                        "dados vanilla: runtime mesclado: +{} receitas vanilla ({} duplicadas, \
                         {} conflitos com receita propria, propria venceu{}), +{} fundicoes novas \
                         ({} conflitos, propria venceu)",
                        data.recipes_merged_added,
                        data.recipes_merged_duplicates,
                        data.recipes_merged_conflicts,
                        if data.recipe_conflict_names.is_empty() {
                            String::new()
                        } else {
                            format!(": {}", data.recipe_conflict_names.join(", "))
                        },
                        data.smelting_merged_added,
                        data.smelting_merged_conflicts,
                    ));
                    crate::diag::info(&format!(
                        "dados vanilla: tags {}/{} arquivos ({} valores, {} resolvidos, {} ciclos cortados); \
                         loot blocos {}/{} convertidos ({} fallback), mobs {}/{} ({} fallback/preservado), \
                         baus {}/{} ({} fallback proprio)",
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
                    ));
                    crate::diag::info(&format!(
                        "dados vanilla: modelos de bloco {}/{} convertidos ({} quads bakeados, {} arquivos lidos); resto geometria propria",
                        data.models.converted,
                        data.models.mapped,
                        data.models.quads_total,
                        data.models.files_read,
                    ));
                    if !data.models.fallback_reasons.is_empty() {
                        crate::diag::info(&format!(
                            "dados vanilla: modelos fallback (geometria propria): {}",
                            data.models.fallback_reasons.join("; ")
                        ));
                    }
                    if !data.loot.fallback_reasons.is_empty() {
                        crate::diag::info(&format!(
                            "dados vanilla: loot fallback (tabela propria): {}",
                            data.loot.fallback_reasons.join("; ")
                        ));
                    }
                    if data.names_resolved() == 0 {
                        crate::diag::info(
                            "dados vanilla: sem pt_br (o jar so traz en_us; o pt_br fica nos \
                             assets/objects do launcher) — coloque a pasta assets ao lado do \
                             executavel ou aponte DADOS_MINECRAFT para a .minecraft",
                        );
                    }
                    for warning in &data.warnings {
                        crate::diag::warn(&format!("dados vanilla: {warning}"));
                    }
                    Some(data)
                }
                None => {
                    crate::diag::info(
                        "dados vanilla: nenhum jar/assets aproveitavel ao lado do executavel; toca-discos sem catalogo local (configure MINECRAFT_HOME ou TECHCRAFT_JAVA_REF com o JAR local); \
                         nomes/receitas/loot proprios",
                    );
                    None
                }
            }
        })
        .as_ref()
}


/// Nomes de exibição próprios (tech/cinética/digital e fallback
/// acentuado dos vanilla quando o pacote não traz o lang pt-BR):
/// capitalização e acento corretos no hover — antes aparecia
/// "placa de cobre" minúsculo e sem acento (foto do David,
/// 2026-12-12). O nome oficial do lang, quando existe, vence.
pub const OWN_DISPLAY_NAMES: &[(&str, &str)] = &[
    // Tech unificada.
    ("po de ferro", "Pó de ferro"),
    ("po de cobre", "Pó de cobre"),
    ("po de ouro", "Pó de ouro"),
    ("placa de ferro", "Placa de ferro"),
    ("placa de cobre", "Placa de cobre"),
    ("placa de ouro", "Placa de ouro"),
    ("fio de cobre", "Fio de cobre"),
    ("circuito basico", "Circuito básico"),
    ("gerador a carvao", "Gerador a carvão"),
    ("gerador a carvao (media voltagem)", "Gerador a carvão (média voltagem)"),
    ("bateria", "Bateria"),
    ("bateria (media voltagem)", "Bateria (média voltagem)"),
    ("triturador eletrico", "Triturador elétrico"),
    ("triturador eletrico (media voltagem)", "Triturador elétrico (média voltagem)"),
    ("fornalha eletrica", "Fornalha elétrica"),
    ("fornalha eletrica (media voltagem)", "Fornalha elétrica (média voltagem)"),
    ("compressor", "Compressor"),
    ("compressor (media voltagem)", "Compressor (média voltagem)"),
    ("cabo de baixa voltagem", "Cabo de baixa voltagem"),
    ("cabo de media voltagem", "Cabo de média voltagem"),
    ("cabo de alta voltagem", "Cabo de alta voltagem"),
    ("conduite basico", "Conduíte básico"),
    ("conduite avancado", "Conduíte avançado"),
    ("conduite elite", "Conduíte elite"),
    ("controlador de armazenamento", "Controlador de armazenamento"),
    ("controlador de armazenamento (media voltagem)", "Controlador de armazenamento (média voltagem)"),
    ("drive de celulas", "Drive de células"),
    ("terminal de armazenamento", "Terminal de armazenamento"),
    ("interface de armazenamento", "Interface de armazenamento"),
    ("cpu de crafting", "CPU de crafting"),
    ("celula de armazenamento 1k", "Célula de armazenamento 1K"),
    ("celula de armazenamento 4k", "Célula de armazenamento 4K"),
    ("celula de armazenamento 16k", "Célula de armazenamento 16K"),
    // Cinética.
    ("eixo", "Eixo"),
    ("engrenagem", "Engrenagem"),
    ("engrenagem grande", "Engrenagem grande"),
    ("caixa de transmissao", "Caixa de transmissão"),
    ("roda dagua", "Roda d'água"),
    ("manivela", "Manivela"),
    ("motor eletrico", "Motor elétrico"),
    ("moedor cinetico", "Moedor cinético"),
    ("prensa mecanica", "Prensa mecânica"),
    ("misturador cinetico", "Misturador cinético"),
    ("serraria cinetica", "Serraria cinética"),
    ("correia transportadora", "Correia transportadora"),
    // Fallback acentuado (sem lang do pacote).
    ("bau", "Baú"),
    ("cama", "Cama"),
    ("pao", "Pão"),
    ("maca", "Maçã"),
    ("maca dourada", "Maçã dourada"),
    ("maca dourada encantada", "Maçã dourada encantada"),
    ("carvao", "Carvão"),
    ("carvao vegetal", "Carvão vegetal"),
    ("pa de madeira", "Pá de madeira"),
    ("pa de pedra", "Pá de pedra"),
    ("pa de ferro", "Pá de ferro"),
    ("pa de diamante", "Pá de diamante"),
    ("calca de ferro", "Calça de ferro"),
    ("acucar", "Açúcar"),
    ("polvora", "Pólvora"),
    ("silex", "Sílex"),
    ("lapis-lazuli", "Lápis-lazúli"),
    ("po de redstone", "Pó de redstone"),
    ("po luminoso", "Pó luminoso"),
    ("po de blaze", "Pó de blaze"),
    ("perola do vazio", "Pérola do vazio"),
    ("lagrima de ghast", "Lágrima de ghast"),
    ("pe de coelho", "Pé de coelho"),
    ("cranio de wither", "Crânio de wither"),
    ("tabuas", "Tábuas"),
    ("tabuas de pinheiro", "Tábuas de pinheiro"),
    ("la", "Lã"),
    ("ardosia profunda", "Ardósia profunda"),
    ("minerio de carvao", "Minério de carvão"),
    ("minerio de cobre", "Minério de cobre"),
    ("minerio de ferro", "Minério de ferro"),
    ("minerio de ouro", "Minério de ouro"),
    ("minerio de lapis", "Minério de lápis"),
    ("minerio de redstone", "Minério de redstone"),
    ("minerio de diamante", "Minério de diamante"),
    ("minerio de quartzo", "Minério de quartzo"),
    ("botao de pedra", "Botão de pedra"),
    ("placa de pressao de pedra", "Placa de pressão de pedra"),
    ("caldeirao", "Caldeirão"),
    ("lampada de redstone", "Lâmpada de redstone"),
    ("pistao", "Pistão"),
    ("balde de agua", "Balde de água"),
    ("garrafa com agua", "Garrafa com água"),
    ("garrafa arremessavel com agua", "Garrafa arremessável com água"),
    ("pocao estranha", "Poção estranha"),
    ("pocao de cura", "Poção de cura"),
    ("pocao de dano", "Poção de dano"),
    ("pocao de regeneracao", "Poção de regeneração"),
    ("pocao de forca", "Poção de força"),
    ("pocao de velocidade", "Poção de velocidade"),
    ("pocao de resistencia ao fogo", "Poção de resistência ao fogo"),
    ("pocao de visao noturna", "Poção de visão noturna"),
    ("pocao de respiracao aquatica", "Poção de respiração aquática"),
    ("pocao de fraqueza", "Poção de fraqueza"),
    ("pocao de veneno", "Poção de veneno"),
    ("pocao de lentidao", "Poção de lentidão"),
    ("pocao de salto", "Poção de salto"),
    ("suporte de pocoes", "Suporte de poções"),
    ("elitros", "Élitros"),
    ("ovo do dragao do vazio", "Ovo do dragão do vazio"),
    ("tronco de acacia", "Tronco de acácia"),
    ("folhas de acacia", "Folhas de acácia"),
    ("cana-de-acucar", "Cana-de-açúcar"),
    #[cfg(feature="qa-lily-pad")]
    ("nenufar","Nenúfar"),
    ("trepadeira","Trepadeira"),
];

/// Nome próprio de exibição, se tabelado.
pub fn own_display_name(name: &str) -> Option<&'static str> {
    OWN_DISPLAY_NAMES
        .iter()
        .find(|(internal, _)| *internal == name)
        .map(|(_, display)| *display)
}

/// Nome oficial de exibição (nosso nome ou chave vanilla), se
/// houver dados carregados e equivalente mapeado.
pub fn display_name(name_or_key: &str) -> Option<&'static str> {
    global()?.display_name(name_or_key)
}

/// Nome de exibição com fallback para o nosso nome: o ponto de
/// integração da UI é trocar `def.name` por
/// `vanilla_data::display_name_or(def.name)` só onde o nome é
/// mostrado ao jogador (nunca onde ele é chave interna de
/// ícone/classificação).
pub fn display_name_or<'a>(our_name: &'a str) -> &'a str {
    // Oficial do lang > nome próprio tabelado > nome interno.
    if let Some(data) = global() {
        if let Some(official) = data.display_name(our_name) {
            return official;
        }
    }
    own_display_name(our_name).unwrap_or(our_name)
}

// ------------------------------------------------------------------
// Auditoria de cobertura dos assets (ferramenta, não roda no jogo)
// ------------------------------------------------------------------

/// Cobertura de uma fonte de assets (ex.: o `assets.zip` extraído do
/// jar que o David enviou): contagens por categoria, validação do
/// parser JSON nos models/blockstates reais e quantos blocos nossos
/// têm blockstate oficial. Não é chamada na abertura do jogo — é
/// para decidir a próxima build com número, não com chute.
#[derive(Debug, Default)]
pub struct AssetsAudit {
    pub entries_total: usize,
    pub models_block: usize,
    pub models_item: usize,
    pub blockstates: usize,
    pub particles_defs: usize,
    pub particle_sprites: usize,
    pub font_files: usize,
    pub textures: usize,
    /// Chaves no en_us.json (referência do que o pt_br terá) e
    /// quantos nomes nossos ele resolveria.
    pub lang_en_us_keys: usize,
    pub names_resolved_en_us: usize,
    pub has_pt_br: bool,
    pub has_data_recipes: bool,
    /// Models/blockstates parseados com o parser próprio.
    pub json_parsed: usize,
    pub json_failed: usize,
    /// Blocos nossos mapeados (NAME_MAP) e quantos têm blockstate.
    pub our_blocks_mapped: usize,
    pub our_blocks_with_blockstate: usize,
    /// Nossos nomes de bloco sem blockstate na fonte.
    pub our_blocks_missing: Vec<&'static str>,
    // ---- data/ (jar sem assets, ex.: zip que o David enviou) ----
    pub data_recipe_files: usize,
    pub data_loot_tables: usize,
    pub data_tag_files: usize,
    pub data_enchantments: usize,
    pub data_worldgen_files: usize,
    pub data_advancements: usize,
    pub data_structures: usize,
    /// JSON de data/ (receita/loot/tag/encantamento) parseados.
    pub data_json_parsed: usize,
    pub data_json_failed: usize,
    /// Receitas reais convertidas para o nosso formato.
    pub recipes_converted: usize,
    pub smelting_converted: usize,
    pub recipes_skipped: usize,
    /// Blocos nossos mapeados com loot table de bloco na fonte.
    pub our_blocks_with_loot: usize,
    /// Valores de tag vistos e quantos resolvem para item nosso.
    pub tag_values: usize,
    pub tag_values_resolved: usize,
    /// Loot convertido inteiro (mesmo bake da carga normal):
    /// blocos/mobs/baús convertidos de mapeados, e tags bakeadas.
    pub loot_blocks_converted: usize,
    pub loot_blocks_mapped: usize,
    pub loot_mobs_converted: usize,
    pub loot_mobs_mapped: usize,
    pub loot_chests_converted: usize,
    pub loot_chests_mapped: usize,
    pub tags_baked: usize,
    pub tags_values_resolved: usize,
}

/// Audita um zip/jar de assets. Extrai e parseia models e
/// blockstates (validação do parser em arquivo real); o resto é só
/// contagem pelo índice. Nada é guardado depois da contagem.
pub fn audit_assets(path: &Path) -> Result<AssetsAudit, String> {
    let (mut file, entries) = zip_index(path)?;
    let mut audit = AssetsAudit { entries_total: entries.len(), ..AssetsAudit::default() };
    let mut blockstate_ids: HashSet<String> = HashSet::new();
    let mut loot_block_ids: HashSet<String> = HashSet::new();
    let mut recipe_files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut tag_files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut loot_files: Vec<(String, Vec<u8>)> = Vec::new();
    let resolver = IdResolver::new();
    for (name, entry) in &entries {
        let normalized = name.trim_start_matches("./").trim_start_matches('/');
        // Segmento a partir de assets/minecraft/ ou minecraft/.
        let rel = normalized
            .split("assets/minecraft/")
            .last()
            .unwrap_or(normalized);
        let rel = rel.strip_prefix("minecraft/").unwrap_or(rel);
        if rel == "lang/pt_br.json" {
            audit.has_pt_br = true;
        }
        if normalized.contains("data/minecraft/recipe") {
            audit.has_data_recipes = true;
        }
        let is_model_block = rel.starts_with("models/block/") && rel.ends_with(".json");
        let is_model_item = rel.starts_with("models/item/") && rel.ends_with(".json");
        let is_blockstate = rel.starts_with("blockstates/") && rel.ends_with(".json");
        if is_model_block {
            audit.models_block += 1;
        } else if is_model_item {
            audit.models_item += 1;
        } else if is_blockstate {
            audit.blockstates += 1;
            if let Some(id) = rel
                .strip_prefix("blockstates/")
                .and_then(|r| r.strip_suffix(".json"))
            {
                blockstate_ids.insert(id.to_string());
            }
        } else if rel.starts_with("particles/") && rel.ends_with(".json") {
            audit.particles_defs += 1;
        } else if rel.starts_with("textures/particle/") {
            audit.particle_sprites += 1;
        } else if rel.starts_with("font/") || rel.starts_with("textures/font/") {
            audit.font_files += 1;
        } else if rel.starts_with("textures/") {
            audit.textures += 1;
        }
        if is_model_block || is_model_item || is_blockstate {
            match extract_zip_entry(&mut file, entry, MAX_RECIPE_BYTES)
                .and_then(|bytes| parse_json(&bytes))
            {
                Ok(_) => audit.json_parsed += 1,
                Err(_) => audit.json_failed += 1,
            }
        }
        // data/minecraft/... (com ou sem pasta extra por cima).
        // Só JSON de dados é lido; .class nunca é tocado.
        let data_rel = normalized
            .split("data/minecraft/")
            .nth(1)
            .filter(|_| normalized.contains("data/minecraft/"));
        if let Some(data_rel) = data_rel {
            let category = data_rel.split('/').next().unwrap_or("");
            match category {
                "recipe" | "recipes" => audit.data_recipe_files += 1,
                "loot_table" | "loot_tables" => {
                    audit.data_loot_tables += 1;
                    if let Some(id) = data_rel
                        .strip_prefix("loot_table/blocks/")
                        .or_else(|| data_rel.strip_prefix("loot_tables/blocks/"))
                        .and_then(|r| r.strip_suffix(".json"))
                    {
                        loot_block_ids.insert(id.to_string());
                    }
                }
                "tags" => audit.data_tag_files += 1,
                "enchantment" => audit.data_enchantments += 1,
                "worldgen" => audit.data_worldgen_files += 1,
                "advancement" | "advancements" => audit.data_advancements += 1,
                "structure" | "structures" => audit.data_structures += 1,
                _ => {}
            }
            if data_rel.ends_with(".json")
                && matches!(
                    category,
                    "recipe" | "recipes" | "loot_table" | "loot_tables" | "tags" | "enchantment"
                )
            {
                match extract_zip_entry(&mut file, entry, 8 * 1024 * 1024)
                    .and_then(|bytes| parse_json(&bytes).map(|json| (bytes, json)))
                {
                    Ok((bytes, json)) => {
                        audit.data_json_parsed += 1;
                        if matches!(category, "recipe" | "recipes") {
                            recipe_files.push((data_rel.to_string(), bytes.clone()));
                        }
                        if category == "tags" {
                            if let Some(key) = data_rel
                                .strip_prefix("tags/")
                                .and_then(|r| r.strip_suffix(".json"))
                            {
                                if matches!(
                                    key.split('/').next(),
                                    Some("block" | "item" | "entity_type")
                                ) {
                                    tag_files.push((key.to_string(), bytes.clone()));
                                }
                            }
                        }
                        if matches!(category, "loot_table" | "loot_tables") {
                            let key = data_rel
                                .strip_prefix("loot_table/")
                                .or_else(|| data_rel.strip_prefix("loot_tables/"))
                                .and_then(|r| r.strip_suffix(".json"));
                            if let Some(key) = key {
                                if matches!(
                                    key.split('/').next(),
                                    Some("blocks" | "entities" | "chests")
                                ) {
                                    loot_files.push((key.to_string(), bytes.clone()));
                                }
                            }
                        }
                        if category == "tags" {
                            if let Some(values) =
                                json.get("values").and_then(Json::as_arr)
                            {
                                for value in values {
                                    let id = match value {
                                        Json::Str(id) => Some(id.as_str()),
                                        Json::Obj(_) => {
                                            value.get("id").and_then(Json::as_str)
                                        }
                                        _ => None,
                                    };
                                    if let Some(id) = id {
                                        if id.starts_with('#') {
                                            continue;
                                        }
                                        audit.tag_values += 1;
                                        let bare =
                                            id.strip_prefix("minecraft:").unwrap_or(id);
                                        if resolver.by_vanilla_id.contains_key(bare) {
                                            audit.tag_values_resolved += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(_) => audit.data_json_failed += 1,
                }
            }
        }
        if rel == "lang/en_us.json" {
            if let Ok(bytes) = extract_zip_entry(&mut file, entry, MAX_LANG_BYTES) {
                let mut probe = VanillaData::default();
                if bake_lang(&mut probe, &bytes).is_ok() {
                    audit.lang_en_us_keys = probe.lang_keys_total;
                    audit.names_resolved_en_us = probe.names_resolved();
                }
            }
        }
    }
    // Receitas/loot reais convertidos (mesmo bake da carga
    // normal: tags primeiro, depois receitas, depois loot).
    {
        let base = IdResolver::new();
        let tag_bake = bake_tags(&tag_files, &base);
        audit.tags_baked = tag_bake.by_key.len();
        audit.tags_values_resolved = tag_bake.values_resolved;
        let resolver = base.with_tags(std::rc::Rc::new(tag_bake));
        if !recipe_files.is_empty() {
            let mut probe = VanillaData::default();
            bake_recipes(&mut probe, &recipe_files, &resolver);
            audit.recipes_converted = probe.recipes.len();
            audit.smelting_converted = probe.smelting.len();
            audit.recipes_skipped = probe.recipes_skipped;
        }
        if !loot_files.is_empty() {
            let loot = crate::vanilla_loot::bake_loot(&loot_files, &resolver);
            audit.loot_blocks_converted = loot.blocks_converted;
            audit.loot_blocks_mapped = loot.blocks_mapped;
            audit.loot_mobs_converted = loot.mobs_converted;
            audit.loot_mobs_mapped = loot.mobs_mapped;
            audit.loot_chests_converted = loot.chests_converted;
            audit.loot_chests_mapped = loot.chests_mapped;
        }
    }
    // Cobertura dos nossos blocos: id vanilla do NAME_MAP tem
    // blockstate/loot na fonte?
    let mut seen_ids: HashSet<&str> = HashSet::new();
    for (our_name, keys) in NAME_MAP {
        for key in *keys {
            if let Some(id) = key.strip_prefix("block.minecraft.") {
                if !seen_ids.insert(id) {
                    continue;
                }
                audit.our_blocks_mapped += 1;
                if loot_block_ids.contains(id) {
                    audit.our_blocks_with_loot += 1;
                }
                if blockstate_ids.contains(id) {
                    audit.our_blocks_with_blockstate += 1;
                } else {
                    audit.our_blocks_missing.push(our_name);
                }
                break;
            }
        }
    }
    Ok(audit)
}


#[cfg(test)]
mod java_install_data_tests {
    use super::*;

    #[test]
    fn geometria_segue_referencia_visual_sem_trocar_dados_do_primeiro_pacote() {
        use crate::{block::TORCH, texture::{TILE_STONE, TILE_TORCH}};
        let root = std::env::temp_dir().join(format!("techcraft-pin-modelo-{}", std::process::id()));
        let legacy = root.join("legado");
        let visual = root.join("visual");
        for (base, texture, label) in [
            (&legacy,"stone","Idioma anterior"),
            (&visual,"torch","Idioma visual"),
        ] {
            for (resource, bytes) in [
                ("blockstates/torch.json", r#"{"variants":{"":{"model":"block/torcha_teste"}}}"#.to_owned()),
                ("models/block/torcha_teste.json", format!(
                    r#"{{"elements":[{{"from":[0,0,0],"to":[16,16,16],"faces":{{"north":{{"texture":"block/{texture}"}}}}}}]}}"#
                )),
                ("lang/pt_br.json", format!(r#"{{"item.minecraft.stick":"{label}"}}"#)),
            ] {
                let file = base.join("assets/minecraft").join(resource);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, bytes).unwrap();
            }
        }
        let paths = [legacy.clone(), visual.clone()];
        let base = load_from_paths(&paths).unwrap();
        assert_eq!(base.models.quads(TORCH).unwrap()[0].tile, TILE_STONE);
        let pinned = load_from_paths_with_visual(&paths, Some(&visual)).unwrap();
        assert_eq!(pinned.models.quads(TORCH).unwrap()[0].tile, TILE_TORCH);
        assert!(pinned.source.contains("lang pt_br de legado"));
        assert!(pinned.source.contains("modelos de bloco de visual"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn descoberta_e_bake_na_instalacao_mock_sem_jar_modificado() {
        let root = std::env::temp_dir().join(format!(
            "techcraft-dados-appdata-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        let java = root.join(".minecraft");
        let assets = java.join("assets");
        let jar = java.join("versions/1.21.1/1.21.1.jar");
        let custom = java.join("versions/modpack/modpack.jar");
        std::fs::create_dir_all(custom.parent().unwrap()).unwrap();
        std::fs::write(&custom, b"nao ler").unwrap();
        std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
        std::fs::create_dir_all(assets.join("indexes")).unwrap();
        let mut candidates = Vec::new();
        append_java_data(&mut candidates,None,std::slice::from_ref(&java));
        assert!(candidates.is_empty());

        let lang_json = br#"{ "item.minecraft.stick": "Graveto Mock" }"#;
        let mock_hash = "0123456789abcdef0123456789abcdef01234567";
        std::fs::create_dir_all(assets.join("objects/01")).unwrap();
        std::fs::write(assets.join("objects/01").join(mock_hash), lang_json).unwrap();
        let index = format!(
            r#"{{"objects":{{"minecraft/lang/pt_br.json":{{"hash":"{mock_hash}","size":{}}}}}}}"#,
            lang_json.len(),
        );
        std::fs::write(assets.join("indexes/17.json"), index).unwrap();
        // Jar corrupto não cala o idioma dos assets; modpack não é lido.
        std::fs::write(&jar, "sintetico, incompatível com ZIP".as_bytes()).unwrap();
        append_java_data(&mut candidates,None,std::slice::from_ref(&java));
        append_java_data(&mut candidates,None,std::slice::from_ref(&java));
        assert_eq!(candidates, [jar.clone(), assets.clone()]);
        let data = load_from_paths(&candidates).expect("idioma local aproveitável");
        assert_eq!(data.names_resolved(), 1);
        assert!(data.source.contains("assets"));
        assert_eq!(std::fs::read(&custom).unwrap(), b"nao ler");
        assert_eq!(std::fs::read(&jar).unwrap(), "sintetico, incompatível com ZIP".as_bytes());
        std::fs::remove_dir_all(root).unwrap();
    }
}


/// Lê somente as peças conhecidas, pelo índice ZIP existente.
pub(crate) fn read_end_city_entries(path: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let (mut file, index) = zip_index(path)?;
    let mut out = Vec::new();
    for name in crate::vanilla_structure::END_CITY_PIECES {
        let key = format!("data/minecraft/structure/end_city/{name}.nbt");
        let mut matches = index.iter().filter(|(candidate, _)| *candidate == key);
        let (_, entry) = matches.next().ok_or_else(|| format!("peça {name} não encontrada"))?;
        if matches.next().is_some() {
            return Err(format!("peça {name} duplicada"));
        }
        const CAP: u64 = 96 * 1024;
        if entry.compressed_size > CAP {
            return Err(format!("peça {name} excede o limite comprimido"));
        }
        out.push((name.to_owned(), extract_zip_entry(&mut file, entry, CAP)?));
    }
    Ok(out)
}

#[cfg(test)]
mod dot_coro_receitas {
    use super::*;
    use crate::{crafting::find_recipe, item::*};

    #[test]
    fn receitas_locais_do_coro_ligam_fornalha_purpur_e_vara_do_end() {
        // Arquivos sintéticos: a conversão não depende de recursos
        // licenciados no repositório nem de instalação no CI.
        let mock: [(&str, &[u8]); 3] = [
            ("data/minecraft/recipe/coro_teste.json", br#"{"type":"minecraft:smelting",
                "ingredient":{"item":"minecraft:chorus_fruit"},
                "result":{"id":"minecraft:popped_chorus_fruit"},"experience":0.25}"#),
            ("data/minecraft/recipe/purpur_teste.json", br#"{"type":"minecraft:crafting_shaped",
                "pattern":["CC","CC"],"key":{"C":{"item":"minecraft:popped_chorus_fruit"}},
                "result":{"id":"minecraft:purpur_block","count":4}}"#),
            ("data/minecraft/recipe/vara_teste.json", br#"{"type":"minecraft:crafting_shaped",
                "pattern":["B","C"],"key":{"B":{"item":"minecraft:blaze_rod"},"C":{"item":"minecraft:popped_chorus_fruit"}},
                "result":{"id":"minecraft:end_rod","count":4}}"#),
        ];
        let mut data = VanillaData::default();
        bake_recipes(&mut data, &mock.map(|(path, bytes)| (path.to_string(), bytes.to_vec())), &IdResolver::new());
        assert_eq!(data.recipes_skipped, 0);
        let smelt = data.merged_smelt_recipe(ITEM_CHORUS_FRUIT).unwrap();
        assert_eq!(smelt.output, ITEM_POPPED_CHORUS_FRUIT);
        assert_eq!(smelt.xp, 0.25);
        assert!(crate::furnace::FurnaceKind::Smoker.recipe(ITEM_CHORUS_FRUIT).is_none());
        let items = ItemRegistry::new();
        let popped = items.get(smelt.output).unwrap();
        assert_eq!(popped.max_stack, 64);
        assert!(popped.food.is_none() && popped.places.is_none());

        let recipes = data.merged_recipes();
        let ingredient = Some(smelt.output);
        let block = find_recipe(&recipes, &[ingredient; 4], 2, 2).unwrap();
        assert_eq!((block.output, block.output_count), (ITEM_PURPUR_BLOCK, 4));
        let rod = find_recipe(
            &recipes, &[Some(ITEM_BLAZE_ROD), None, ingredient, None], 2, 2
        ).unwrap();
        assert_eq!((rod.output, rod.output_count), (ITEM_END_ROD, 4));
        assert!(find_recipe(&recipes, &[Some(ITEM_CHORUS_FRUIT); 4], 2, 2).is_none());
    }
}

#[cfg(test)]
#[test]
fn leitor_local_segue_modelos_de_item_de_cerca_e_muro_e_seus_pais() {
    let (states, models) = read_model_pieces(|path| {
        let json = match path {
            "assets/minecraft/blockstates/oak_fence.json" => "{}",
            "assets/minecraft/models/item/oak_fence.json" =>
                r#"{"parent":"minecraft:block/fake_fence_inventory"}"#,
            "assets/minecraft/models/item/cobblestone_wall.json" =>
                r#"{"parent":"minecraft:block/fake_wall_inventory"}"#,
            "assets/minecraft/models/block/fake_fence_inventory.json" |
            "assets/minecraft/models/block/fake_wall_inventory.json" => "{}",
            _ => return None,
        };
        Some(json.as_bytes().to_vec())
    });
    assert_eq!(states.len(), 1);
    assert_eq!(models.into_iter().map(|(name,_)|name).collect::<Vec<_>>(),
        ["block/fake_fence_inventory","block/fake_wall_inventory","item/cobblestone_wall","item/oak_fence"]);
}

#[cfg(test)]
#[test]
fn leitor_local_moldura_segue_parent_sem_blockstate(){
    let (states,models)=read_model_pieces(|path| {
        let json=match path{
            "assets/minecraft/models/block/item_frame.json"=>r#"{"parent":"minecraft:block/fixture_frame"}"#,
            "assets/minecraft/models/block/fixture_frame.json"=>"{}",
            _=>return None,
        };
        Some(json.as_bytes().to_vec())
    });
    assert!(states.is_empty());
    assert_eq!(models.into_iter().map(|(name,_)|name).collect::<Vec<_>>(),
        ["block/fixture_frame","block/item_frame"]);
}

#[cfg(test)]
mod effect_names_test {
    use super::*;
    #[test]
    fn nomes_locais_dos_efeitos_sao_importados_com_acentos() {
        let mut data=VanillaData::default();
        let json=r#"{"effect.minecraft.regeneration":"Regeneração","effect.minecraft.poison":"Veneno","effect.minecraft.jump_boost":"Supersalto"}"#;
        bake_lang(&mut data,json.as_bytes()).unwrap();
        for (kind,name) in [(crate::alchemy::EffectKind::Regeneration,"Regeneração"),
            (crate::alchemy::EffectKind::Poison,"Veneno"),(crate::alchemy::EffectKind::Leaping,"Supersalto")] {
            assert_eq!(data.display_name(kind.translation_key()),Some(name));
        }
        println!("EFFECT_LANG_LOCAL_OK mapped=3 accents=1");
    }
}

#[cfg(test)]
mod dye_resolution_test {
    use super::*;
    #[test]
    fn paleta_nao_colapsa_las_ou_flores_no_resolvedor() {
        use crate::dye_palette::{DyeColor,DANDELION_ITEM,DANDELION_BLOCK};
        let resolver=IdResolver::new();
        for c in DyeColor::ALL {
            assert_eq!(resolver.item(c.art().block_id),Some(c.wool()));
            assert_eq!(resolver.item(c.art().dye_id),Some(c.dye()));
            assert_eq!(resolver.blocks(c.art().block_id),Some([c.block()].as_slice()));
        }
        assert_eq!(resolver.item("poppy"),Some(crate::item::ITEM_FLOWER));
        assert_eq!(resolver.item("dandelion"),Some(DANDELION_ITEM));
        assert_eq!(resolver.blocks("dandelion"),Some([DANDELION_BLOCK].as_slice()));
        println!("DYE_RESOLVER_OK wool=16 dyes=16 distinct_flowers=2");
    }
}

#[cfg(test)]
#[test]
#[ignore="requer o JAR original local; audita fonte do templo sem habilitar loot"]
fn enchanted_golden_apple_audit_real_chest(){
    let path=std::env::var_os("TECHCRAFT_JAVA_REF").expect("caminho local do JAR");
    let pieces=read_pieces(std::path::Path::new(&path)).unwrap();
    let (_,bytes)=pieces.loot.iter().find(|(key,_)|key=="chests/desert_pyramid").expect("loot original templo");
    let raw=std::str::from_utf8(bytes).unwrap();assert!(raw.contains("\"minecraft:enchanted_golden_apple\""));
    let mut resolver=IdResolver::new();
    assert!(!resolver.by_vanilla_id.contains_key("enchanted_golden_apple"));
    resolver.by_vanilla_id.insert("enchanted_golden_apple".into(),"maca dourada encantada");
    let data=crate::vanilla_loot::bake_loot(&pieces.loot,&resolver);
    let table=data.chest_table(crate::vanilla_loot::ChestLootKind::DesertTemple).expect("tabela real inteira convertida");
    let registry=ItemRegistry::new();
    let count=(0..65536).filter(|&seed|table.roll(&crate::vanilla_loot::LootContext::new(seed),&registry,&|_|None).iter().any(|s|s.item==crate::item::ITEM_ENCHANTED_GOLDEN_APPLE)).count();
    assert!(count>0);println!("ENCHANTED_GOLDEN_APPLE_REAL_LOOT_OK temple_positive={count}/65536");
}

#[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))]
#[test]
fn stonecutter_core_local_bake_exact_and_no_fallback(){
    let mut data=VanillaData::default();let resolver=IdResolver::new();
    let files=vec![
        ("data/minecraft/recipe/purpur_slab_from_purpur_block_stonecutting.json".into(),br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":2}}"#.to_vec()),
        ("data/minecraft/recipe/copy.json".into(),br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":2}}"#.to_vec()),
        ("data/minecraft/recipe/wrong_yield.json".into(),br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":3}}"#.to_vec()),
        ("data/minecraft/recipe/alias.json".into(),br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:quartz_block"},"result":{"id":"minecraft:quartz_slab","count":2}}"#.to_vec()),
        ("data/minecraft/recipe/tag.json".into(),br#"{"type":"minecraft:stonecutting","ingredient":{"tag":"minecraft:stone_tool_materials"},"result":{"id":"minecraft:cobblestone_wall","count":1}}"#.to_vec()),
        ("data/minecraft/recipe/wrong_namespace.json".into(),br#"{"type":"other:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":2}}"#.to_vec()),
    ];
    bake_recipes(&mut data,&files,&resolver);
    let r=ItemRegistry::new();let input=crate::item::ItemStack::new(&r,crate::item::ITEM_PURPUR_BLOCK,1);
    assert_eq!(data.stonecutting.for_input(Some(input)).count(),1);
    assert_eq!((data.recipes_seen,data.recipes_skipped),(6,4));
    assert!(data.recipes.is_empty());assert!(data.smelting.is_empty());assert!(data.campfire_cooking.is_empty());
    assert_eq!(VanillaData::default().stonecutting.for_input(Some(input)).count(),0);
    println!("STONECUTTER_LOCAL_OK seen=6 dedup=1 rejected=4 no_fallback=1 no_other_recipe=1 synthetic=1");
}


#[cfg(all(feature="qa-stonecutter-core",any(test,feature="qa-stonecutter-runtime")))]
#[test]
fn stonecutter_core_real_local_directory_only_recipe(){
    let root=std::env::temp_dir().join(format!("tc-stonecutter-local-directory-{}",std::process::id()));
    let path=root.join("data/minecraft/recipe/purpur_slab_from_purpur_block_stonecutting.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let fixture=br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":2}}"#;
    std::fs::write(&path,fixture).unwrap();
    let data=load_from_path(&root).unwrap();
    let reg=ItemRegistry::new();let input=crate::item::ItemStack::new(&reg,crate::item::ITEM_PURPUR_BLOCK,3);
    assert_eq!(data.stonecutting.for_input(Some(input)).count(),1);
    let recipe=data.stonecutting.for_input(Some(input)).next().unwrap();
    let mut station=crate::stonecutter_core::Station::default();station.input=Some(input);
    assert!(station.choose(&data.stonecutting,recipe));
    assert_eq!(station.preview(&data.stonecutting,&reg),Some(crate::item::ItemStack::new(&reg,crate::item::ITEM_PURPUR_SLAB,2)));
    let mut named=input;named.name=crate::item::ItemName::new("Purpur QA");
    station.input=Some(named);assert!(station.preview(&data.stonecutting,&reg).is_none());
    let mut full=crate::item::Inventory::new();full.slots.fill(Some(crate::item::ItemStack::new(&reg,crate::item::ITEM_STONE,64)));
    assert_eq!(station.close(&reg,&mut full),Some(named));assert!(station.input.is_none());
    assert_eq!(std::fs::read(&path).unwrap(),fixture);
    std::fs::remove_file(&path).unwrap();assert!(load_from_path(&root).is_err());
    println!("STONECUTTER_DIRECTORY_OK only_recipe=1 preview=2 named_refused=1 close_named_exact=1 missing_refused=1 source_unchanged=1 synthetic=1");
}

#[cfg(test)]
mod cartography_import_guard_tests{
    use super::*;
    use crate::item::{ITEM_TREASURE_MAP,ITEM_COMPASS,ITEM_PAPER,ITEM_SUGAR_CANE};
    #[test]
    fn cartography_import_map_recipe_not_treasure(){
        let r=IdResolver::new();
        assert_eq!(r.item("minecraft:map"),Some(ITEM_TREASURE_MAP));
        assert_eq!(r.item("minecraft:filled_map"),Some(ITEM_TREASURE_MAP));
        assert_eq!(ItemRegistry::new().get(ITEM_TREASURE_MAP).unwrap().max_stack,1);
        let mut cases=Vec::new();
        for name in ["minecraft:map","minecraft:filled_map","map","filled_map"]{
            for result in [format!(r#"{{"id":"{name}","count":1}}"#),format!(r#"{{"item":"{name}"}}"#),format!("\"{name}\"")]{
                cases.push(format!(r#"{{"type":"minecraft:crafting_shaped","pattern":["PPP","PCP","PPP"],"key":{{"P":{{"item":"minecraft:paper"}},"C":{{"item":"minecraft:compass"}}}},"result":{result}}}"#));
            }
            for ingredient in [format!(r#"{{"item":"{name}"}}"#),format!(r#"{{"id":"{name}"}}"#),format!("\"{name}\"")]{
                cases.push(format!(r#"{{"type":"minecraft:crafting_shapeless","ingredients":[{ingredient}],"result":{{"id":"minecraft:paper","count":1}}}}"#));
            }
        }
        for (i,raw) in cases.iter().enumerate(){assert!(convert_recipe(&r,&parse_json(raw.as_bytes()).unwrap()).is_none(),"wrong map substitute {i}");}
        let paper=br#"{"type":"minecraft:crafting_shaped","category":"misc","pattern":["SSS"],"key":{"S":{"item":"minecraft:sugar_cane"}},"result":{"id":"minecraft:paper","count":3}}"#;
        let Some(Converted::Crafting(control))=convert_recipe(&r,&parse_json(paper).unwrap())else{panic!("unrelated recipe")};
        assert_eq!(control.output,ITEM_PAPER);assert_eq!(control.output_count,3);assert_eq!(control.pattern,vec![Some(ITEM_SUGAR_CANE);3]);assert_eq!((control.width,control.height),(3,1));
        let mut files=vec![("paper".into(),paper.to_vec())];files.extend(cases.iter().enumerate().map(|(i,r)|(format!("qa_map_bad_{i}"),r.as_bytes().to_vec())));
        let mut baked=VanillaData::default();bake_recipes(&mut baked,&files,&r);assert_eq!(baked.recipes_seen,25);assert_eq!(baked.recipes_skipped,24);assert_eq!(baked.recipes,vec![control.clone()]);
        assert_eq!(baked.local_recipe_keys(&control),&["minecraft:paper".to_owned()]);
        let controls=crate::crafting::recipes();assert!(controls.iter().all(|r|r.output!=ITEM_TREASURE_MAP));
        // Existing treasure item and loot mapping remain available; no
        // changed registry ID, UI or treasure fallback.
        assert_eq!(r.item("minecraft:compass"),Some(ITEM_COMPASS));
        println!("CARTOGRAPHY_MAP_IMPORT_GUARD_OK raw_output_refused=12 raw_input_refused=12 unrelated_recipe=1 treasure_alias_preserved=2 ordinary_registry=1");
    }
}

/// Selected local 1.21.1 archive, data metadata only. No textures, audio,
/// class files, or external downloads. Every local header is bound to its
/// indexed name, method, bounds and CRC before a row can enter the bake.
#[cfg(feature="qa-slime-biome-catalog")]
pub fn slime_biome_catalog_from_local_jar(path:&Path)->Result<crate::slime_biome_catalog::Catalog,String>{
    let (version,biomes,_)=read_local_monster_metadata(path,false)?;
    crate::slime_biome_catalog::Catalog::bake(&version,biomes)
}
#[cfg(feature="qa-slime-structure-catalog")]
pub fn slime_spawn_catalogs_from_local_jar(path:&Path)->Result<(crate::slime_biome_catalog::Catalog,crate::slime_biome_catalog::structure::StructureCatalog),String>{
    let (version,biomes,structures)=read_local_monster_metadata(path,true)?;
    Ok((crate::slime_biome_catalog::Catalog::bake(&version,biomes)?,
        crate::slime_biome_catalog::structure::StructureCatalog::bake(&version,structures)?))
}
/// Actual metadata from a player-supplied explicit local Java archive.
/// Selected CREATURE category only; strict version/name/CRC reader is
/// shared with the existing Monster catalogue. No external fetch.
#[cfg(feature="qa-native-creature-catalog")]
pub(crate) fn creature_spawn_catalog_from_local_jar(path:&Path)->Result<crate::slime_biome_catalog::CreatureCatalog,String>{
    let (version,biomes,_)=read_local_monster_metadata(path,false)?;
    crate::slime_biome_catalog::CreatureCatalog::bake(&version,biomes)
}
#[cfg(feature="qa-slime-biome-catalog")]
fn read_local_monster_metadata(path:&Path,_structures:bool)->Result<(Vec<u8>,Vec<(String,Vec<u8>)>,Vec<(String,Vec<u8>)>),String>{
    use crate::slime_biome_catalog as c;
    if !path.is_absolute()||path.extension().and_then(|s|s.to_str()).is_none_or(|x|!x.eq_ignore_ascii_case("jar")){return Err("explicit absolute local JAR required".into());}
    let meta=path.symlink_metadata().map_err(|e|e.to_string())?;
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("local archive reparse point".into());}}
    if !meta.is_file()||meta.file_type().is_symlink()||meta.len()>512*1024*1024{return Err("invalid local archive".into());}
    let(mut file,entries)=zip_index(path)?;
    let mut version=None;let mut biomes=Vec::new();let mut structures=Vec::new();let mut kept=0usize;
    for(name,e)in entries{
        #[cfg(feature="qa-slime-structure-catalog")]
        let structure=_structures&&c::structure::selected_path(&name);
        #[cfg(not(feature="qa-slime-structure-catalog"))]
        let structure=false;
        if name!=c::VERSION&&!(name.starts_with(c::PREFIX)&&name.ends_with(".json"))&&!structure{continue;}
        if e.compressed_size>c::MAX_BYTES as u64||e.uncompressed_size>c::MAX_BYTES as u64{return Err("oversize biome entry".into());}
        let header=read_exact_at(&mut file,e.local_offset,30)?;
        if u32le(&header,0)!=Some(0x0403_4b50)||u16le(&header,8)!=Some(e.method)||u16le(&header,6).is_none_or(|f|f&1!=0){return Err("invalid local header".into());}
        let len=usize::from(u16le(&header,26).ok_or("truncated name")?);
        if len!=name.len()||read_exact_at(&mut file,e.local_offset.checked_add(30).ok_or("name offset")?,len)?!=name.as_bytes(){return Err("local header name mismatch".into());}
        let bytes=extract_zip_entry(&mut file,&e,c::MAX_BYTES as u64)?;
        if crate::texpack::crc32(&bytes)!=e.crc{return Err("local biome CRC".into());}
        kept=kept.checked_add(bytes.len()).filter(|n|*n<=32*1024*1024).ok_or("local metadata aggregate cap")?;
        if name==c::VERSION{if version.replace(bytes).is_some(){return Err("duplicate version".into());}}
        else if structure{if structures.len()>=6{return Err("structure count cap".into());}structures.push((name,bytes));}
        else{if biomes.len()>=c::MAX_BIOMES{return Err("biome count cap".into());}biomes.push((name,bytes));}
    }
    Ok((version.ok_or("local version absent")?,biomes,structures))
}

#[cfg(all(test,feature="qa-slime-biome-catalog"))]
#[test]
fn slime_biome_catalog_local_zip_strict_names_crc_scope(){
    fn le16(b:&mut Vec<u8>,n:u16){b.extend(n.to_le_bytes());}
    fn le32(b:&mut Vec<u8>,n:u32){b.extend(n.to_le_bytes());}
    fn zip(rows:&[(&str,&[u8])])->Vec<u8>{
        let mut out=Vec::new();let mut central=Vec::new();
        for &(name,data) in rows{
            let off=out.len()as u32;let crc=crate::texpack::crc32(data);let n=data.len()as u32;
            le32(&mut out,0x04034b50);le16(&mut out,20);le16(&mut out,0);le16(&mut out,0);le16(&mut out,0);le16(&mut out,0);
            le32(&mut out,crc);le32(&mut out,n);le32(&mut out,n);le16(&mut out,name.len()as u16);le16(&mut out,0);
            out.extend(name.as_bytes());out.extend(data);
            le32(&mut central,0x02014b50);le16(&mut central,20);le16(&mut central,20);le16(&mut central,0);le16(&mut central,0);
            le16(&mut central,0);le16(&mut central,0);le32(&mut central,crc);le32(&mut central,n);le32(&mut central,n);
            le16(&mut central,name.len()as u16);le16(&mut central,0);le16(&mut central,0);le16(&mut central,0);le16(&mut central,0);
            le32(&mut central,0);le32(&mut central,off);central.extend(name.as_bytes());
        }
        let start=out.len()as u32;let sz=central.len()as u32;out.extend(&central);
        le32(&mut out,0x06054b50);le16(&mut out,0);le16(&mut out,0);le16(&mut out,rows.len()as u16);le16(&mut out,rows.len()as u16);
        le32(&mut out,sz);le32(&mut out,start);le16(&mut out,0);out
    }
    struct Scratch(std::path::PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let root=std::env::temp_dir().join(format!("tc-biomes-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let _scratch=Scratch(root.clone());let path=root.join("fixture.jar");
    let name="data/minecraft/worldgen/biome/qa_fixture.json";
    let v=br#"{"id":"1.21.1"}"#;
    let b=br#"{"spawners":{"monster":[{"type":"minecraft:slime","weight":3,"minCount":2,"maxCount":2}]},"spawn_costs":{}}"#;
    // Unrelated bytes intentionally malformed; parser must not touch them.
    let untouched=zip(&[("version.json",v),(name,b),("unrelated.bin",b"not JSON")]);
    std::fs::write(&path,&untouched).unwrap();let c=slime_biome_catalog_from_local_jar(&path).unwrap();
    assert_eq!(c.count(),1);assert_eq!(c.biome("qa_fixture").unwrap().choose(2).unwrap().1.min,2);
    assert_eq!(std::fs::read(&path).unwrap(),untouched);
    let mut bad=untouched.clone();bad[30]=b'X';std::fs::write(&path,&bad).unwrap();
    assert!(slime_biome_catalog_from_local_jar(&path).is_err()); // local/central disagreement
    let mut bad=untouched.clone();bad[30+"version.json".len()]^=1;std::fs::write(&path,&bad).unwrap();
    assert!(slime_biome_catalog_from_local_jar(&path).is_err()); // CRC
    std::fs::write(&path,zip(&[("version.json",v),(name,b),(name,b)])).unwrap();
    assert!(slime_biome_catalog_from_local_jar(&path).is_err());
    std::fs::write(&path,zip(&[("version.json",br#"{"id":"1.21.8"}"#),(name,b)])).unwrap();
    assert!(slime_biome_catalog_from_local_jar(&path).is_err());
    #[cfg(feature="qa-slime-structure-catalog")]
    {
        let name_s="data/minecraft/worldgen/structure/trial_chambers.json";
        let row=br#"{"spawn_overrides":{"monster":{"bounding_box":"piece","spawns":[]}}}"#;
        let untouched=zip(&[("version.json",v),(name,b),(name_s,row),("data/minecraft/worldgen/structure/unrelated.json",b"not JSON")]);
        std::fs::write(&path,&untouched).unwrap();
        let (catalog,s)=slime_spawn_catalogs_from_local_jar(&path).unwrap();
        assert_eq!(catalog.count(),1);assert_eq!(s.count(),1);
        assert!(s.get("trial_chambers").unwrap().rows().is_empty());
        assert!(s.get("ancient_city").is_none());
        assert_eq!(std::fs::read(&path).unwrap(),untouched);
        let mut corrupt=untouched.clone();let offset=30+"version.json".len()+v.len()+30+name.len()+b.len()+30+name_s.len();corrupt[offset]^=1;
        std::fs::write(&path,&corrupt).unwrap();
        assert!(slime_spawn_catalogs_from_local_jar(&path).is_err());
        // Existing biome-only reader ignores even a corrupted unrelated
        // structure entry; the opt-in dual reader must reject it.
        assert!(slime_biome_catalog_from_local_jar(&path).is_ok());
        println!("SLIME_STRUCTURE_LOCAL_JAR_OK piece_empty=1 missing_distinct=1 crc_refused=1 biome_scope_intact=1 source_unchanged=1");
    }
    #[cfg(feature="qa-native-creature-catalog")]
    {
        let name="data/minecraft/worldgen/biome/mushroom_fields.json";
        let row=br#"{"spawners":{"monster":[{"type":"minecraft:slime","weight":9,"minCount":1,"maxCount":4}],"creature":[{"type":"minecraft:mooshroom","weight":3,"minCount":2,"maxCount":3}]},"spawn_costs":{}}"#;
        let untouched=zip(&[("version.json",v),(name,row),("fixture-not-data.bin",b"not JSON")]);
        std::fs::write(&path,&untouched).unwrap();
        let c=creature_spawn_catalog_from_local_jar(&path).unwrap();assert_eq!(c.count(),1);
        let b=c.biome("mushroom_fields").unwrap();assert_eq!(b.choose(2).unwrap().1.id,"mooshroom");assert_eq!(b.total_weight(),3);
        assert_eq!(slime_biome_catalog_from_local_jar(&path).unwrap().biome("mushroom_fields").unwrap().total_weight(),9);
        assert_eq!(std::fs::read(&path).unwrap(),untouched);
        let mut bad=untouched.clone();let offset=30+"version.json".len()+v.len()+30+name.len();bad[offset]^=1;
        std::fs::write(&path,&bad).unwrap();assert!(creature_spawn_catalog_from_local_jar(&path).is_err());
        std::fs::write(&path,zip(&[("version.json",br#"{"id":"1.21.8"}"#),(name,row)])).unwrap();
        assert!(creature_spawn_catalog_from_local_jar(&path).is_err());
        println!("NATIVE_CREATURE_LOCAL_JAR_OK category_distinct=1 source_unchanged=1 crc_refused=1 version_refused=1 no_external_source=1");
    }
    println!("SLIME_BIOME_LOCAL_JAR_OK weighted=1 version=1 duplicate_refused=1 crc_refused=1 local_name_refused=1 source_unchanged=1");
}

/// Read only the selected data definitions in an explicit local client
/// JAR. The farm catalog separately pins each raw table digest; this
/// reader supplies strict archive identity, names, CRCs and version.
#[cfg(feature="qa-creeper-game-damage-admission")]
pub(crate) fn read_local_creeper_farm_loot(path:&Path)->Result<Vec<(String,Vec<u8>)>,String>{
    if !path.is_absolute()||path.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){
        return Err("explicit absolute local Java JAR required".into());
    }
    let meta=path.symlink_metadata().map_err(|e|e.to_string())?;
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("local archive reparse point".into());}}
    if !meta.is_file()||meta.file_type().is_symlink()||meta.len()>512*1024*1024{return Err("invalid local archive".into());}
    let(mut file,entries)=zip_index(path)?;
    let mut version=None;let mut rows=Vec::new();
    for(name,e)in entries{
        let key=crate::creeper_farm_loot::selected_key(&name);
        if name!="version.json"&&key.is_none(){continue;}
        if e.compressed_size>16*1024||e.uncompressed_size>16*1024{return Err("oversize farm metadata".into());}
        let header=read_exact_at(&mut file,e.local_offset,30)?;
        if u32le(&header,0)!=Some(0x04034b50)||u16le(&header,8)!=Some(e.method)||u16le(&header,6).is_none_or(|f|f&1!=0){return Err("invalid local header".into());}
        let len=usize::from(u16le(&header,26).ok_or("truncated name")?);
        if len!=name.len()||read_exact_at(&mut file,e.local_offset.checked_add(30).ok_or("name offset")?,len)?!=name.as_bytes(){
            return Err("local header name mismatch".into());
        }
        let bytes=extract_zip_entry(&mut file,&e,16*1024)?;
        if crate::texpack::crc32(&bytes)!=e.crc{return Err("local farm CRC".into());}
        if name=="version.json"{
            if version.replace(bytes).is_some(){return Err("duplicate version".into());}
        }else{
            let key=key.unwrap();
            if rows.len()>=crate::creeper_farm_loot::FARM_TABLE_HASHES.len()
                ||rows.iter().any(|(k,_):&(String,Vec<u8>)|k==key){return Err("duplicate/oversize farm metadata".into());}
            rows.push((key.to_owned(),bytes));
        }
    }
    let version=parse_json(&version.ok_or("local version absent")?)?;
    if version.as_obj().is_none_or(|m|m.iter().filter(|(k,_)|k=="id").count()!=1)
        ||version.get("id").and_then(Json::as_str)!=Some("1.21.1"){return Err("Java 1.21.1 required".into());}
    if rows.len()!=crate::creeper_farm_loot::FARM_TABLE_HASHES.len(){return Err("farm loot catalog incomplete".into());}
    Ok(rows)
}

/// Verify only the three local block-loot definitions used by the G59
/// standing-torch room. No archive bytes or original assets are shipped.
#[cfg(feature="qa-general59-stage")]
const SOURCE_SUPPORT_BASE:[(&str,&str);4]=[
    ("data/minecraft/loot_table/blocks/stone.json","9c5016ad4884ab738d790c20d4764493cf272b49f674624110506a9e036f5a9a"),
    ("data/minecraft/loot_table/blocks/dirt.json","9222e5df0ffbb258af7ad3c42a563b432d46bdaf398bf505eccd1df89db24d25"),
    ("data/minecraft/loot_table/blocks/torch.json","b555e6fd2f017e387715ead9c265fa2eca80a2c95b8ca39a60b7a362fceaf787"),
    ("data/minecraft/loot_table/blocks/ladder.json","4dd73d3c1ed211e08189ce8c69b116c797a4b49758f2c1ab809cdbb347089448"),
];
#[cfg(feature="qa-general59-stage")]
pub(crate) fn verify_local_creeper_torch_loot(path:&Path)->Result<(),String>{verify_local_support_loot(path,&SOURCE_SUPPORT_BASE[..3])}
#[cfg(feature="qa-general60-stage")]
pub(crate) fn verify_local_creeper_ladder_loot(path:&Path)->Result<(),String>{verify_local_support_loot(path,&SOURCE_SUPPORT_BASE)}
#[cfg(feature="qa-general61-stage")]
pub(crate) fn verify_local_creeper_plant_loot(path:&Path)->Result<(),String>{
    const EXPECTED:[(&str,&str);7]=[
        SOURCE_SUPPORT_BASE[0],SOURCE_SUPPORT_BASE[1],
        ("data/minecraft/loot_table/blocks/poppy.json","e761f16795a5de8d57bf14714ee46cfbb27034479a9756ac24d9b04ee2781607"),
        ("data/minecraft/loot_table/blocks/dandelion.json","a931c6ea6f41eb37d705672d4f5f9411df42095513c85440b7ced3d2f178817b"),
        ("data/minecraft/loot_table/blocks/oak_sapling.json","7330c98ab549e9f9734456d51ed3a46a3b7b8d521bd2e9d00ae5e99d4033cc4a"),
        ("data/minecraft/loot_table/blocks/birch_sapling.json","5b869a98f6c197f14732f7efaa2b4bc9a64cfabbcb4c8eed4c5cb64c556f17ba"),
        ("data/minecraft/loot_table/blocks/short_grass.json","42fb3dc22af8f27da0465428ea966a2b2a385e98247b08e955ad0f56f2cb3ec4"),
    ];verify_local_support_loot(path,&EXPECTED)
}
#[cfg(feature="qa-general62-stage")]
pub(crate) fn verify_local_creeper_water_bank_loot(path:&Path)->Result<(),String>{
    verify_local_support_loot(path,&SOURCE_SUPPORT_BASE[1..2])
}
#[cfg(feature="qa-general61-stage")]
pub(crate) fn verify_local_creeper_falling_loot(path:&Path)->Result<(),String>{
    const EXPECTED:[(&str,&str);4]=[
        SOURCE_SUPPORT_BASE[0],SOURCE_SUPPORT_BASE[1],
        ("data/minecraft/loot_table/blocks/sand.json","026727d1082c199b7194210807b7542b9d530525abed18a8c7a55ae454323c95"),
        ("data/minecraft/loot_table/blocks/gravel.json","29b2fa24d35d5d3753a4231baff12eb3fe25be2c53b804ae94661a4dd2abcb19"),
    ];verify_local_support_loot(path,&EXPECTED)
}
#[cfg(feature="qa-general59-stage")]
fn verify_local_support_loot(path:&Path,expected:&[(&str,&str)])->Result<(),String>{
    if expected.is_empty()||expected.len()>16{return Err("invalid catalog selection".into());}
    if !path.is_absolute()||path.extension().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("jar")){return Err("explicit local Java JAR required".into());}
    let meta=path.symlink_metadata().map_err(|e|e.to_string())?;
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return Err("local archive reparse point".into());}}
    if !meta.is_file()||meta.file_type().is_symlink()||meta.len()>512*1024*1024{return Err("invalid local archive".into());}
    let(mut file,entries)=zip_index(path)?;
    let mut version=None;let mut seen=vec![false;expected.len()];
    for(name,e)in entries{
        let index=expected.iter().position(|(key,_)|*key==name);
        if name!="version.json"&&index.is_none(){continue;}
        if e.compressed_size>16*1024||e.uncompressed_size>16*1024{return Err("oversize local metadata".into());}
        let header=read_exact_at(&mut file,e.local_offset,30)?;
        if u32le(&header,0)!=Some(0x04034b50)||u16le(&header,8)!=Some(e.method)||u16le(&header,6).is_none_or(|f|f&1!=0){return Err("invalid local header".into());}
        let len=usize::from(u16le(&header,26).ok_or("truncated name")?);
        if len!=name.len()||read_exact_at(&mut file,e.local_offset.checked_add(30).ok_or("name offset")?,len)?!=name.as_bytes(){return Err("local header name mismatch".into());}
        let bytes=extract_zip_entry(&mut file,&e,16*1024)?;
        if crate::texpack::crc32(&bytes)!=e.crc{return Err("local loot CRC".into());}
        if name=="version.json"{if version.replace(bytes).is_some(){return Err("duplicate version".into());}}
        else{
            let i=index.unwrap();
            if seen[i]||crate::updater::sha256_hex(&bytes)!=expected[i].1{return Err("local block loot mismatch".into());}
            seen[i]=true;
        }
    }
    let version=parse_json(&version.ok_or("local version absent")?)?;
    if version.as_obj().is_none_or(|m|m.iter().filter(|(k,_)|k=="id").count()!=1)
        ||version.get("id").and_then(Json::as_str)!=Some("1.21.1")||!seen.into_iter().all(|v|v){return Err("Java 1.21.1 exact block loot required".into());}
    Ok(())
}
