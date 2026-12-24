//! Fauna infernal (porte das partes novas do PR #155 do Astra,
//! adaptado ao sistema existente — sem mergear a estrutura
//! duplicada do PR): neutralidade/alarme/escambo do piglin,
//! bruto de dano 13 e os novos hoglin, zoglin e strider.
//! A IA mora em `mobs::tick_fauna_infernal`; aqui ficam ids,
//! constantes, a tabela de escambo e o fallback procedural.
//!
//! IDs reservados da frente: blocos/itens 3500..=3599, usados
//! 3500 (fungo distorcido, bloco e item) e itens 3501..=3505.
//! Tiles placeholders 1281..=1292 no fim do atlas (12 tiles);
//! o pacote externo do David sobrescreve em runtime (texpack)
//! e o fallback procedural abaixo é desenho próprio, sem asset.

use crate::alchemy::{EffectKind, PotionKind, PotionSpec, PotionVariant};
use crate::block::BlockId;
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_BLACKSTONE, ITEM_CRYING_OBSIDIAN, ITEM_ENDER_PEARL,
    ITEM_GLOWSTONE_DUST, ITEM_GOLDEN_BOOTS, ITEM_GOLDEN_CHESTPLATE, ITEM_GOLDEN_HELMET,
    ITEM_GOLDEN_LEGGINGS, ITEM_GRAVEL, ITEM_IRON_BOOTS, ITEM_IRON_NUGGET, ITEM_LEATHER,
    ITEM_MAGMA_CREAM, ITEM_OBSIDIAN, ITEM_QUARTZ, ITEM_SOUL_SAND, ITEM_STRING,
    ITEM_ENCHANTED_BOOK,
};

pub const BLOCO_FUNGO_DISTORCIDO: BlockId = BlockId(3500);
pub const ITEM_FUNGO_DISTORCIDO: ItemId = ItemId(3500);
pub const ITEM_VARA_FUNGO_DISTORCIDO: ItemId = ItemId(3501);
pub const ITEM_MACHADO_OURO: ItemId = ItemId(3502);
pub const ITEM_FLECHA_ESPECTRAL: ItemId = ItemId(3503);
pub const ITEM_CARGA_FOGO: ItemId = ItemId(3504);
pub const ITEM_TIJOLO_NETHER: ItemId = ItemId(3505);
pub const ITEM_ULTIMO: ItemId = ITEM_TIJOLO_NETHER;

/// Claim do envelope condicional v124: bloco ou item novo.
pub fn is_new_block(id: BlockId) -> bool {
    id == BLOCO_FUNGO_DISTORCIDO
}
pub fn is_new_item(id: ItemId) -> bool {
    (ITEM_FUNGO_DISTORCIDO.0..=ITEM_ULTIMO.0).contains(&id.0)
}

// ---- Constantes de comportamento (clássico contido) ----
/// Raio do alarme (abrir baú / minerar ouro) e ira resultante.
pub const ALARME_RAIO: f32 = 18.0;
pub const ALARME_IRA_SECS: f32 = 30.0;
/// Segundos examinando o lingote antes de devolver o prêmio.
pub const ESCAMBO_EXAMINA_SECS: f32 = 6.0;
/// Fora da dimensão infernal, piglin/bruto zumbifica e hoglin
/// vira zoglin após este tempo.
pub const CONVERSAO_SECS: f32 = 15.0;
/// Piglin foge de zoglin e de fogo/lanterna de alma neste raio.
pub const FUGA_RAIO: f32 = 8.0;
/// Hoglin tem medo de fungo distorcido plantado neste raio.
pub const HOGLIN_MEDO_RAIO: f32 = 7.0;
/// Brilho da flecha espectral no alvo atingido.
pub const BRILHO_SECS: f32 = 10.0;
/// Tetos do spawn natural determinístico no infernal.
pub const HOGLIN_TETO: usize = 4;
pub const STRIDER_TETO: usize = 3;

/// Estado transitório da fauna infernal por mob (não persiste:
/// curral guarda espécie/idade/posição; ira, escambo, conversão
/// e brilho recomeçam no load, como a raiva dos neutros).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estado {
    /// Ira do alarme (baú/ouro), segundos restantes.
    pub ira_alarme: f32,
    /// Examinando lingote do escambo, segundos restantes.
    pub troca_left: f32,
    /// Uma unidade exata debitada, apenas na bancada de conservação.
    #[cfg(feature="qa-barter-escrow")]
    pub(crate) escrow: Option<BarterEscrow>,
    /// Tempo acumulado fora da dimensão infernal (conversão).
    pub fora_secs: f32,
    /// Brilho da flecha espectral, segundos restantes.
    pub brilho_left: f32,
    /// Fuga (zoglin/lanterna de alma p/ piglin, fungo
    /// distorcido p/ hoglin): direção cacheada da varredura
    /// de blocos a 4 Hz, segundos restantes.
    pub fuga_left: f32,
    pub fuga_x: f32,
    pub fuga_z: f32,
}

/// Token de bancada sem construtor de jogo/App. O mundo precisa ser o
/// fixture infernal correspondente; integração T exige autorização própria
/// antes de disponibilizar um construtor runtime.
#[cfg(feature="qa-barter-escrow")]
pub(crate) struct BarterQa { seed:u64, owner:u64 }
#[cfg(feature="qa-barter-escrow")]
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct BarterEscrow{pub(crate) drop:crate::drops::DroppedItem, owner:u64}
#[cfg(feature="qa-barter-escrow")]
impl BarterQa {
    #[cfg(test)]
    pub(crate) fn fixture(w:&crate::world::World)->Self {
        assert_eq!(w.dimension,crate::dimension::Dimension::Infernal);
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
        let owner=NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        assert_ne!(owner,0);
        Self{seed:w.seed,owner}
    }
    pub(crate) fn accepts(&self,e:BarterEscrow)->bool{self.owner==e.owner}
    pub(crate) fn owns(&self,w:&crate::world::World)->bool {
        w.dimension==crate::dimension::Dimension::Infernal && w.seed==self.seed
    }
}

/// Conservative escrow of existing material: no new stack identity, no
/// guessed owner, no precomputed reward. Original coordinates and metadata.
#[cfg(feature="qa-barter-escrow")]
pub(crate) fn capture_gold(scope:&BarterQa,drop:crate::drops::DroppedItem)->Option<BarterEscrow>{
    let reg=ItemRegistry::new();
    if drop.stack.item!=crate::item::ITEM_GOLD_INGOT ||
        crate::drops::validate_archive(std::slice::from_ref(&drop),&reg).is_err(){
        return None;
    }
    Some(BarterEscrow{owner:scope.owner,drop:crate::drops::DroppedItem{stack:ItemStack{count:1,..drop.stack},..drop}})
}

/// A save projection, not a second live copy. Existing codec restores the
/// exact unit if a pending piglin is not saved. Live escrow stays untouched;
/// later autosaves after successful completion contain only the reward.
/// No BST1 or new version, and no speculative re-creation of the mob/timer.
#[cfg(feature="qa-barter-escrow")]
pub(crate) fn project_barter_drops(
    scope:&BarterQa,w:&crate::world::World,
    mobs:&[crate::mobs::Mob],ground:&[crate::drops::DroppedItem],reg:&ItemRegistry
)->Result<Vec<crate::drops::DroppedItem>,crate::drops::DropArchiveError>{
    use crate::drops::{DropArchiveError,DROP_ARCHIVE_LIMIT};
    if !scope.owns(w){return Err(DropArchiveError::InvalidRecord);}
    let mut ids=std::collections::HashSet::new();
    let mut out=ground.to_vec();
    crate::drops::validate_archive(&out,reg)?;
    for m in mobs{
        if let Some(escrow)=m.infernal.escrow{
            if !scope.accepts(escrow) || m.kind!=crate::mobs::MobKind::Piglin || !ids.insert(m.id)
                || escrow.drop.stack.item!=crate::item::ITEM_GOLD_INGOT
                || escrow.drop.stack.count!=1 {return Err(DropArchiveError::InvalidRecord);}
            if out.len()>=DROP_ARCHIVE_LIMIT{return Err(DropArchiveError::TooMany);}
            out.push(escrow.drop);
        }
    }
    crate::drops::validate_archive(&out,reg)?;
    Ok(out)
}

/// Explicit end of the same QA session, never transfer escrow into an
/// unrelated world's loot vector. Preflight the entire result before mutation.
#[cfg(feature="qa-barter-escrow")]
pub(crate) fn rollback_barter_scope(
    scope:&BarterQa,w:&crate::world::World,mobs:&mut [crate::mobs::Mob],
    ground:&mut Vec<crate::drops::DroppedItem>,reg:&ItemRegistry
)->Result<usize,crate::drops::DropArchiveError>{
    let projected=project_barter_drops(scope,w,mobs,ground,reg)?;
    let count=projected.len()-ground.len();
    for m in mobs {
        if m.infernal.escrow.take().is_some(){m.infernal.troca_left=0.;}
    }
    *ground=projected;
    Ok(count)
}

/// Qualquer peça do conjunto de ouro acalma o piglin comum
/// (o bruto ignora, como no clássico).
pub fn eh_peca_ouro(item: ItemId) -> bool {
    matches!(
        item,
        ITEM_GOLDEN_HELMET | ITEM_GOLDEN_CHESTPLATE | ITEM_GOLDEN_LEGGINGS | ITEM_GOLDEN_BOOTS
    )
}
pub fn veste_ouro(armor: &[Option<ItemStack>; 4]) -> bool {
    armor.iter().flatten().any(|s| eh_peca_ouro(s.item))
}

// ---- Tabela de escambo (clássica corrigida) ----
// Pesos no espírito do clássico somando 457 (pérola
// 20/457 ≈ 4,4%),
// incluindo pó de pedra luminosa e creme de magma. Sem
// encantamento de velocidade da alma no jogo: livro e botas
// saem com Proteção (limitação assumida).
struct Premio {
    peso: u64,
    item: ItemId,
    min: u8,
    max: u8,
    encantado: bool,
}

fn pocao(splash: bool) -> ItemId {
    PotionSpec {
        kind: PotionKind::Effect(EffectKind::FireResistance),
        variant: PotionVariant::Base,
        splash,
    }
    .item_id()
}
fn garrafa_agua() -> ItemId {
    PotionSpec { kind: PotionKind::Water, variant: PotionVariant::Base, splash: false }
        .item_id()
}

fn tabela() -> [Premio; 20] {
    let p = |peso, item, min, max| Premio { peso, item, min, max, encantado: false };
    let e = |peso, item| Premio { peso, item, min: 1, max: 1, encantado: true };
    [
        e(5, ITEM_ENCHANTED_BOOK),
        e(8, ITEM_IRON_BOOTS),
        p(10, pocao(true), 1, 1),
        p(10, pocao(false), 1, 1),
        p(10, garrafa_agua(), 1, 1),
        p(10, ITEM_IRON_NUGGET, 10, 36),
        p(20, ITEM_ENDER_PEARL, 2, 4),
        p(20, ITEM_STRING, 3, 9),
        p(20, ITEM_QUARTZ, 5, 12),
        p(10, ITEM_GLOWSTONE_DUST, 2, 4),
        p(10, ITEM_MAGMA_CREAM, 1, 2),
        p(36, ITEM_OBSIDIAN, 1, 1),
        p(36, ITEM_CRYING_OBSIDIAN, 1, 3),
        p(36, ITEM_CARGA_FOGO, 1, 1),
        p(36, ITEM_LEATHER, 2, 4),
        p(36, ITEM_SOUL_SAND, 2, 8),
        p(36, ITEM_TIJOLO_NETHER, 2, 8),
        p(36, ITEM_FLECHA_ESPECTRAL, 6, 12),
        p(36, ITEM_GRAVEL, 8, 16),
        p(36, ITEM_BLACKSTONE, 8, 16),
    ]
}

pub fn peso_total_escambo() -> u64 {
    tabela().iter().map(|p| p.peso).sum()
}

/// Prêmio do escambo para uma rolagem qualquer: a faixa é
/// `roll % peso_total` e a quantidade sai dos bits altos, para
/// o teste varrer as faixas sem depender de RNG.
pub fn premio_escambo(roll: u64, registry: &ItemRegistry) -> ItemStack {
    let total = peso_total_escambo();
    let mut faixa = roll % total;
    let sorteio = roll / total;
    for premio in tabela() {
        if faixa < premio.peso {
            let span = u64::from(premio.max - premio.min) + 1;
            let count = premio.min + (sorteio % span) as u8;
            let mut stack = ItemStack::new(registry, premio.item, count);
            if premio.encantado {
                stack
                    .enchants
                    .set(crate::enchant::Enchantment::Protection, 1 + (sorteio % 3) as u8);
            }
            return stack;
        }
        faixa -= premio.peso;
    }
    unreachable!("faixa dentro do peso total")
}

/// Célula candidata do spawn natural: determinística por
/// (seed, região de 16 do jogador, sal da espécie) — sem
/// relógio; a mesma região sempre propõe a mesma célula e o
/// teto/vizinhança impedem duplicar.
pub fn celula_spawn(seed: u64, player: crate::math::IVec3, sal: u64) -> (i32, i32) {
    let regiao_x = player.x.div_euclid(16);
    let regiao_z = player.z.div_euclid(16);
    let mut h = seed ^ sal.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= (regiao_x as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= (regiao_z as i64 as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    let angulo = (h % 6283) as f32 / 1000.0;
    let dist = 18.0 + ((h >> 16) % 1200) as f32 / 100.0;
    (
        player.x + (angulo.cos() * dist) as i32,
        player.z + (angulo.sin() * dist) as i32,
    )
}

/// Fallback procedural 32×32 dos tiles 1281..=1292: javali
/// rosado de crina escura, zoglin esverdeado, strider
/// avermelhado de pernas longas, fungo/vara distorcidos,
/// machado de ouro, flecha espectral, carga de fogo e tijolo
/// do nether. Desenho próprio; o pacote do David sobrescreve.
pub fn pixel(t: u16, x: i32, y: i32) -> [u8; 4] {
    use crate::texture as tex;
    let hash = |salt: u64| -> f32 {
        let mut h = (t as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (x as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            ^ (y as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D)
            ^ salt.wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((h ^ (h >> 31)) % 10_000) as f32 / 10_000.0
    };
    let grain = |base: [f32; 3], salt: u64| -> [u8; 4] {
        let f = 0.88 + hash(salt) * 0.24;
        [
            (base[0] * f * 255.0).min(255.0) as u8,
            (base[1] * f * 255.0).min(255.0) as u8,
            (base[2] * f * 255.0).min(255.0) as u8,
            255,
        ]
    };
    let transparente = [0, 0, 0, 0];
    match t {
        tex::TILE_HOGLIN_CORPO => {
            // Crina escura no dorso, couro rosado, barriga clara.
            if y <= 7 { grain([0.36, 0.22, 0.18], 7101) }
            else if y >= 24 { grain([0.86, 0.62, 0.55], 7102) }
            else if hash(7103) > 0.9 { grain([0.62, 0.40, 0.34], 7104) }
            else { grain([0.78, 0.53, 0.46], 7105) }
        }
        tex::TILE_HOGLIN_ROSTO => {
            let olho = ((6..=9).contains(&x) || (22..=25).contains(&x)) && (10..=14).contains(&y);
            let focinho = (9..=22).contains(&x) && (18..=29).contains(&y);
            let presa = y >= 24 && matches!(x, 5..=7 | 24..=26);
            if olho { grain([0.10, 0.06, 0.05], 7111) }
            else if presa { grain([0.92, 0.88, 0.76], 7112) }
            else if focinho { grain([0.86, 0.60, 0.54], 7113) }
            else if y <= 6 { grain([0.36, 0.22, 0.18], 7114) }
            else { grain([0.78, 0.53, 0.46], 7115) }
        }
        tex::TILE_ZOGLIN_CORPO => {
            if y <= 7 { grain([0.30, 0.34, 0.24], 7121) }
            else if hash(7122) > 0.86 { grain([0.45, 0.52, 0.36], 7123) }
            else { grain([0.62, 0.58, 0.46], 7124) }
        }
        tex::TILE_ZOGLIN_ROSTO => {
            let olho = ((6..=9).contains(&x) || (22..=25).contains(&x)) && (10..=14).contains(&y);
            let focinho = (9..=22).contains(&x) && (18..=29).contains(&y);
            let presa = y >= 24 && matches!(x, 5..=7 | 24..=26);
            if olho { grain([0.85, 0.85, 0.80], 7131) }
            else if presa { grain([0.88, 0.86, 0.72], 7132) }
            else if focinho { grain([0.68, 0.62, 0.48], 7133) }
            else if y <= 6 { grain([0.30, 0.34, 0.24], 7134) }
            else { grain([0.62, 0.58, 0.46], 7135) }
        }
        tex::TILE_STRIDER_CORPO => {
            // Pele vermelha rugosa, barriga mais escura.
            if y >= 24 { grain([0.55, 0.22, 0.18], 7141) }
            else if hash(7142) > 0.88 { grain([0.85, 0.42, 0.32], 7143) }
            else { grain([0.74, 0.33, 0.26], 7144) }
        }
        tex::TILE_STRIDER_ROSTO => {
            let olho = ((7..=10).contains(&x) || (21..=24).contains(&x)) && (9..=13).contains(&y);
            let boca = (10..=21).contains(&x) && (22..=25).contains(&y);
            if olho { grain([0.12, 0.08, 0.07], 7151) }
            else if boca { grain([0.42, 0.18, 0.15], 7152) }
            else { grain([0.78, 0.37, 0.29], 7153) }
        }
        tex::TILE_FUNGO_DISTORCIDO => {
            // Chapéu azul-esverdeado sobre caule fino (cruz).
            let chapeu = (6..=25).contains(&x) && (4..=15).contains(&y)
                && !((x < 10 || x > 21) && y > 11);
            let caule = (14..=17).contains(&x) && (16..=29).contains(&y);
            if chapeu {
                if hash(7161) > 0.85 { grain([0.45, 0.85, 0.78], 7162) }
                else { grain([0.16, 0.55, 0.55], 7163) }
            } else if caule { grain([0.55, 0.62, 0.58], 7164) }
            else { transparente }
        }
        tex::TILE_VARA_FUNGO => {
            // Vara diagonal com o fungo distorcido na ponta.
            let fungo = (20..=29).contains(&x) && (2..=11).contains(&y);
            let vara = (x + y - 30).abs() <= 1 && x <= 22 && y >= 8;
            if fungo { grain([0.16, 0.58, 0.58], 7171) }
            else if vara { grain([0.45, 0.32, 0.20], 7172) }
            else { transparente }
        }
        tex::TILE_MACHADO_OURO => {
            let lamina = (18..=29).contains(&x) && (3..=14).contains(&y)
                && x + y <= 40;
            let cabo = (x + y - 32).abs() <= 1 && y >= 10;
            if lamina { grain([0.99, 0.84, 0.25], 7181) }
            else if cabo { grain([0.45, 0.32, 0.20], 7182) }
            else { transparente }
        }
        tex::TILE_FLECHA_ESPECTRAL => {
            let ponta = (24..=30).contains(&x) && (y - 15).abs() <= 30 - x;
            let haste = (6..=24).contains(&x) && (14..=16).contains(&y);
            let pena = (2..=8).contains(&x) && ((8..=13).contains(&y) || (17..=22).contains(&y));
            if ponta || pena { grain([0.98, 0.90, 0.45], 7191) }
            else if haste { grain([0.85, 0.78, 0.55], 7192) }
            else { transparente }
        }
        tex::TILE_CARGA_FOGO => {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let r2 = dx * dx + dy * dy;
            if r2 > 170.0 { transparente }
            else if r2 < 36.0 { grain([0.99, 0.85, 0.35], 7201) }
            else if hash(7202) > 0.8 { grain([0.95, 0.45, 0.12], 7203) }
            else { grain([0.78, 0.28, 0.10], 7204) }
        }
        tex::TILE_TIJOLO_NETHER => {
            // Tijolo escuro avermelhado com argamassa.
            let junta = y % 8 == 7 || (x + (y / 8) * 8) % 16 == 15;
            if junta { grain([0.30, 0.20, 0.18], 7211) }
            else { grain([0.42, 0.20, 0.18], 7212) }
        }
        _ => transparente,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fauna_infernal_ouro_qualquer_peca() {
        let reg = ItemRegistry::new();
        for peca in [ITEM_GOLDEN_HELMET, ITEM_GOLDEN_CHESTPLATE, ITEM_GOLDEN_LEGGINGS, ITEM_GOLDEN_BOOTS] {
            let mut armor = [None; 4];
            armor[2] = Some(ItemStack::new(&reg, peca, 1));
            assert!(veste_ouro(&armor), "peça {peca:?} acalma");
        }
        let mut armor = [None; 4];
        armor[0] = Some(ItemStack::new(&reg, ITEM_IRON_BOOTS, 1));
        assert!(!veste_ouro(&armor));
        assert!(!veste_ouro(&[None; 4]));
        println!("FAUNA_OURO_OK pecas=4 ferro_nao=1");
    }

    #[test]
    fn fauna_infernal_escambo_tabela_e_faixas() {
        let reg = ItemRegistry::new();
        assert_eq!(peso_total_escambo(), 457);
        // Varre todas as faixas: cada item aparece e a pérola
        // fica em 20/457 ≈ 4,4%.
        let mut contagem = std::collections::HashMap::new();
        for faixa in 0..457u64 {
            let stack = premio_escambo(faixa, &reg);
            *contagem.entry(stack.item).or_insert(0u64) += 1;
            assert!(stack.count >= 1);
            // Poções são ids dinâmicos da alquimia, sem def fixa.
            assert!(
                reg.get(stack.item).is_some()
                    || [pocao(true), pocao(false), garrafa_agua()].contains(&stack.item),
                "item {:?} registrado",
                stack.item
            );
        }
        assert_eq!(contagem[&ITEM_ENDER_PEARL], 20);
        assert_eq!(contagem[&ITEM_FLECHA_ESPECTRAL], 36);
        assert_eq!(contagem[&ITEM_CARGA_FOGO], 36);
        assert_eq!(contagem[&pocao(true)], 10);
        assert_eq!(contagem.len(), 20, "20 itens na tabela");
        // Quantidades nas faixas clássicas.
        for sorteio in 0..64u64 {
            let perola = premio_escambo(53 + sorteio * 457, &reg);
            assert_eq!(perola.item, ITEM_ENDER_PEARL);
            assert!((2..=4).contains(&perola.count));
            let flecha = premio_escambo(349 + sorteio * 457, &reg);
            assert_eq!(flecha.item, ITEM_FLECHA_ESPECTRAL);
            assert!((6..=12).contains(&flecha.count));
            let botas = premio_escambo(5 + sorteio * 457, &reg);
            assert_eq!(botas.item, ITEM_IRON_BOOTS);
            assert!(!botas.enchants.is_empty(), "botas encantadas");
        }
        println!("FAUNA_ESCAMBO_OK total=457 perola=20 itens=20");
    }

    #[test]
    fn fauna_infernal_spawn_deterministico() {
        let p = crate::math::IVec3::new(100, 60, -40);
        let a = celula_spawn(42, p, 1);
        assert_eq!(a, celula_spawn(42, p, 1), "mesma região, mesma célula");
        assert_ne!(a, celula_spawn(42, p, 2), "sal muda a espécie");
        let dist = ((a.0 - p.x) as f32).hypot((a.1 - p.z) as f32);
        assert!((16.0..=32.0).contains(&dist), "anel 18..30: {dist}");
        println!("FAUNA_SPAWN_OK celula={a:?}");
    }

    // ---- Integração com a IA existente (mobs.rs) ----
    use crate::dimension::Dimension;
    use crate::drops::DroppedItem;
    use crate::math::{IVec3, Vec3};
    use crate::mobs::{
        alarme_piglin, mob_def, update_mobs_full, Mob, MobKind, MobOutcome, MobState,
    };
    use crate::world::World;

    fn arena(dim: Dimension) -> World {
        let mut world = World::new_dimension(7, dim);
        for x in -40..=40 {
            for z in -40..=40 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::NETHERRACK);
            }
        }
        world
    }

    fn step(
        world: &World,
        mobs: &mut Vec<Mob>,
        player: Vec3,
        ouro: bool,
        ground: &mut Vec<DroppedItem>,
    ) -> MobOutcome {
        update_mobs_full(
            mobs,
            world,
            player,
            true,
            0.5,
            0.05,
            false,
            None,
            None,
            None,
            None,
            ground,
            crate::golfinho::PlayerWater::Dry,
            ouro,
            |_| {},
        )
    }

    #[test]
    fn fauna_piglin_ouro_acalma_alarme_irrita_e_escamba() {
        let world = arena(Dimension::Infernal);
        let player = Vec3::new(1.5, 101.0, 0.5);
        // Sem ouro: persegue e bate.
        let mut mobs = vec![Mob::new(MobKind::Piglin, Vec3::new(0.5, 101.0, 0.5), 11)];
        let mut ground = Vec::new();
        let mut dano = 0.0;
        for _ in 0..40 {
            dano += step(&world, &mut mobs, player, false, &mut ground).player_damage;
        }
        assert!(dano > 0.0, "sem ouro o piglin ataca");
        // Com ouro: calmo, sem dano.
        let mut mobs = vec![Mob::new(MobKind::Piglin, Vec3::new(0.5, 101.0, 0.5), 11)];
        let mut dano = 0.0;
        for _ in 0..40 {
            dano += step(&world, &mut mobs, player, true, &mut ground).player_damage;
        }
        assert_eq!(dano, 0.0, "com ouro o piglin fica neutro");
        assert_ne!(mobs[0].state, MobState::Chase);
        // Alarme (baú/mineração) irrita mesmo com ouro, raio 18.
        let mut mobs = vec![
            Mob::new(MobKind::Piglin, Vec3::new(0.5, 101.0, 0.5), 11),
            Mob::new(MobKind::Piglin, Vec3::new(30.5, 101.0, 0.5), 12),
        ];
        assert_eq!(alarme_piglin(&mut mobs, Vec3::new(0.5, 101.0, 0.5)), 1);
        let mut dano = 0.0;
        for _ in 0..40 {
            dano += step(&world, &mut mobs, player, true, &mut ground).player_damage;
        }
        assert!(dano > 0.0, "alarme vence o ouro");
        // Escambo: pega o lingote, examina 6 s e devolve prêmio.
        let reg = ItemRegistry::new();
        let mut mobs = vec![Mob::new(MobKind::Piglin, Vec3::new(0.5, 101.0, 0.5), 13)];
        let mut ground = vec![DroppedItem::new(
            ItemStack::new(&reg, crate::item::ITEM_GOLD_INGOT, 1),
            Vec3::new(1.5, 101.3, 0.5),
            Vec3::ZERO,
        )];
        let longe = Vec3::new(20.5, 101.0, 0.5);
        for _ in 0..200 {
            step(&world, &mut mobs, longe, true, &mut ground);
        }
        assert!(
            ground.iter().all(|d| d.stack.item != crate::item::ITEM_GOLD_INGOT),
            "lingote foi pego"
        );
        assert_eq!(ground.len(), 1, "prêmio devolvido no chão");
        println!("FAUNA_PIGLIN_OK ouro=1 alarme=1 escambo=1");
    }

    #[test]
    fn fauna_bruto_dano13_ignora_ouro_e_dropa_machado() {
        let world = arena(Dimension::Infernal);
        assert_eq!(mob_def(MobKind::PiglinBrute).damage, 13.0);
        let player = Vec3::new(1.5, 101.0, 0.5);
        let mut mobs = vec![Mob::new(MobKind::PiglinBrute, Vec3::new(0.5, 101.0, 0.5), 21)];
        let mut ground = Vec::new();
        let mut dano = 0.0;
        for _ in 0..40 {
            dano += step(&world, &mut mobs, player, true, &mut ground).player_damage;
        }
        assert!(dano >= 13.0, "bruto bate 13 mesmo com ouro: {dano}");
        // Drop do machado de ouro ~8,5% (estatística semeada).
        let reg = ItemRegistry::new();
        let mut machados = 0;
        for seed in 0..2000u64 {
            let mut bruto = Mob::new(MobKind::PiglinBrute, Vec3::ZERO, seed);
            let (loot, _) = bruto.death_loot_with(None, &reg, true);
            if loot.iter().any(|s| s.item == ITEM_MACHADO_OURO) {
                machados += 1;
            }
        }
        assert!(
            (120..=230).contains(&machados),
            "machado ~8,5% de 2000: {machados}"
        );
        println!("FAUNA_BRUTO_OK dano=13 machados={machados}/2000");
    }

    #[test]
    fn fauna_hoglin_medo_reproducao_conversao_e_zoglin() {
        // Reprodução: fungo carmesim (infernal) é a comida.
        assert!(crate::breeding::accepts_food(
            MobKind::Hoglin,
            crate::item::ITEM_INFERNAL_FUNGUS
        ));
        assert!(crate::breeding::accepts_food(
            MobKind::Strider,
            ITEM_FUNGO_DISTORCIDO
        ));
        assert_eq!(mob_def(MobKind::Hoglin).max_health, 40.0);
        assert_eq!(mob_def(MobKind::Hoglin).damage, 9.0);
        // Medo de fungo distorcido plantado: foge dele.
        let mut world = arena(Dimension::Infernal);
        world.set_block_quiet(IVec3::new(3, 101, 0), BLOCO_FUNGO_DISTORCIDO);
        let mut mobs = vec![Mob::new(MobKind::Hoglin, Vec3::new(0.5, 101.0, 0.5), 31)];
        let mut ground = Vec::new();
        let longe = Vec3::new(35.5, 101.0, 0.5);
        for _ in 0..20 {
            step(&world, &mut mobs, longe, false, &mut ground);
        }
        assert_eq!(mobs[0].state, MobState::Flee);
        assert!(mobs[0].pos.x < 0.5, "afastou do fungo: {}", mobs[0].pos.x);
        // Fora do infernal: hoglin vira zoglin em 15 s e o
        // piglin zumbifica.
        let mundo = arena(Dimension::Overworld);
        let mut mobs = vec![
            Mob::new(MobKind::Hoglin, Vec3::new(0.5, 101.0, 0.5), 32),
            Mob::new(MobKind::Piglin, Vec3::new(5.5, 101.0, 0.5), 33),
        ];
        for _ in 0..320 {
            step(&mundo, &mut mobs, longe, true, &mut ground);
        }
        assert_eq!(mobs[0].kind, MobKind::Zoglin);
        assert_eq!(mobs[1].kind, MobKind::PigZombie);
        // Zoglin ataca o mob próximo; piglin foge de zoglin.
        let world = arena(Dimension::Infernal);
        let mut mobs = vec![
            Mob::new(MobKind::Zoglin, Vec3::new(0.5, 101.0, 0.5), 340),
            Mob::new(MobKind::Pig, Vec3::new(1.5, 101.0, 0.5), 352),
            Mob::new(MobKind::Piglin, Vec3::new(-4.5, 101.0, 0.5), 364),
        ];
        let mut hits = 0;
        for _ in 0..40 {
            let out = step(&world, &mut mobs, longe, true, &mut ground);
            hits += out.mob_hits.len();
        }
        assert!(hits > 0, "zoglin bate no mob próximo: estado={:?} zoglin={:?} porco={:?}", mobs[0].state, mobs[0].pos, mobs[1].pos);
        assert!(mobs[2].pos.x < -4.5, "piglin fugiu do zoglin");
        println!("FAUNA_HOGLIN_OK medo=1 reproducao=1 conversao=1 zoglin=1");
    }

    #[test]
    fn fauna_strider_lava_montaria_treme_e_brilho() {
        let mut world = arena(Dimension::Infernal);
        for x in -10..=10 {
            for z in -10..=10 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::LAVA);
            }
        }
        let mut strider = Mob::new(MobKind::Strider, Vec3::new(0.5, 101.0, 0.5), 41);
        assert_eq!(mob_def(MobKind::Strider).max_health, 20.0);
        assert!(!strider.strider_tremendo(&world), "sobre lava não treme");
        assert!(strider.saddle_pig(), "sela no strider");
        assert!(strider.mount_saddled());
        // Guiado pela vara (controlled): anda sobre a lava sem afundar.
        for _ in 0..40 {
            strider.steer_strider(&world, 0.0, true, 0.05);
        }
        assert!(strider.pos.z < -2.0, "andou na lava: {:?}", strider.pos);
        assert!(strider.pos.y > 100.5, "flutuou: {}", strider.pos.y);
        // Sem vara: não guia.
        let antes = strider.pos;
        for _ in 0..20 {
            strider.steer_strider(&world, 0.0, false, 0.05);
        }
        assert!((strider.pos - antes).length() < 0.1, "sem vara fica parado");
        // Fora da lava treme; drop de linha.
        let seco = arena(Dimension::Infernal);
        let mut strider2 = Mob::new(MobKind::Strider, Vec3::new(0.5, 101.0, 0.5), 42);
        assert!(strider2.strider_tremendo(&seco));
        let reg = ItemRegistry::new();
        let (loot, _) = strider2.death_loot_all(&reg);
        assert!(
            loot.iter().any(|s| s.item == crate::item::ITEM_STRING),
            "dropa linha"
        );
        // Brilho da flecha espectral: 10 s e apaga no passo.
        assert!(crate::tipped_arrow::is_ammo(ITEM_FLECHA_ESPECTRAL));
        let mut mobs = vec![Mob::new(MobKind::Pig, Vec3::new(0.5, 101.0, 0.5), 43)];
        mobs[0].aplicar_brilho();
        assert_eq!(mobs[0].brilho_left(), BRILHO_SECS);
        let mut ground = Vec::new();
        for _ in 0..220 {
            step(&seco, &mut mobs, Vec3::new(30.5, 101.0, 0.5), false, &mut ground);
        }
        assert_eq!(mobs[0].brilho_left(), 0.0);
        println!("FAUNA_STRIDER_OK lava=1 montaria=1 treme=1 brilho=1");
    }
}

#[cfg(all(test,feature="qa-barter-escrow"))]
mod barter_qa_tests{
    use super::*;
    use crate::{drops::{DroppedItem,DropArchiveError,DROP_ARCHIVE_LIMIT},dimension::Dimension,
        item::{ItemName,ITEM_GOLD_INGOT},math::{IVec3,Vec3},mobs::{Mob,MobKind,update_mobs_full,
        update_mobs_barter_qa,alarme_piglin},world::World,save::{world_to_bytes,game_from_bytes}};
    fn arena()->World{
        let mut w=World::new_dimension(7,Dimension::Infernal);
        for x in -40..=40{for z in -40..=40{w.set_block_quiet(IVec3::new(x,100,z),crate::block::NETHERRACK);}}
        w
    }
    fn gold(r:&ItemRegistry,count:u8)->DroppedItem{
        let mut d=DroppedItem::new(ItemStack{name:ItemName::new("Lingote QA nomeado"),..ItemStack::new(r,ITEM_GOLD_INGOT,count)},
            Vec3::new(1.5,101.3,0.5),Vec3::ZERO);
        d.age=17.25;d.pickup_delay=0.25;d
    }
    fn piglin()->Vec<Mob>{vec![Mob::new(MobKind::Piglin,Vec3::new(0.5,101.,0.5),13)]}
    fn step(scope:&BarterQa,w:&World,mobs:&mut Vec<Mob>,ground:&mut Vec<DroppedItem>){
        assert!(update_mobs_barter_qa(scope,mobs,w,Vec3::new(20.5,101.,0.5),true,0.5,0.05,false,
            None,None,None,None,ground,crate::golfinho::PlayerWater::Dry,true, |_|{}).is_some());
    }
    fn legacy(w:&World,mobs:&mut Vec<Mob>,ground:&mut Vec<DroppedItem>){
        update_mobs_full(mobs,w,Vec3::new(20.5,101.,0.5),true,0.5,0.05,false,
            None,None,None,None,ground,crate::golfinho::PlayerWater::Dry,true, |_|{});
    }
    fn start(scope:&BarterQa,w:&World,r:&ItemRegistry,count:u8)->(Vec<Mob>,Vec<DroppedItem>,DroppedItem){
        let original=gold(r,count);let mut mobs=piglin();let mut ground=vec![original];
        step(scope,w,&mut mobs,&mut ground);
        let one=DroppedItem{stack:ItemStack{count:1,..original.stack},..original};
        assert_eq!(mobs[0].infernal.escrow.map(|e|e.drop),Some(one));
        assert!(mobs[0].escambando());
        if count==1{assert!(ground.is_empty());}else{
            assert_eq!(ground,vec![DroppedItem{stack:ItemStack{count:count-1,..original.stack},..original}]);
        }
        (mobs,ground,one)
    }
    #[test]
    fn barter_qa_exact_debit_timing_result_and_no_phantom_reward(){
        let w=arena();let scope=BarterQa::fixture(&w);let reg=ItemRegistry::new();
        let (mut mobs,mut ground,one)=start(&scope,&w,&reg,3);
        assert_eq!(one.stack.count,1);
        for _ in 0..119{
            step(&scope,&w,&mut mobs,&mut ground);
            assert_eq!(ground.len(),1);assert_eq!(mobs[0].infernal.escrow.map(|e|e.drop),Some(one));
        }
        step(&scope,&w,&mut mobs,&mut ground);
        assert_eq!(ground.len(),2);assert_eq!(ground[0].stack.count,2);
        assert_eq!(mobs[0].infernal.escrow,None);
        assert!(!mobs[0].escambando());
        let reward=ground[1].stack;
        // Existing RNG path unchanged, no speculative rolls during escrow.
        let mut control=piglin();let mut drops=vec![gold(&reg,3)];
        for _ in 0..123{
            legacy(&w,&mut control,&mut drops);
            if drops.len()>1{break;}
        }
        assert_eq!(drops.len(),2);assert_eq!(drops[1].stack,reward);
        // No second reward without another captured unit.
        ground.remove(0);
        for _ in 0..140{step(&scope,&w,&mut mobs,&mut ground);}
        assert_eq!(ground.len(),1);assert_eq!(ground[0].stack,reward);
        println!("BARTER_QA_EXACT_OK debit=1 remain=2 elapsed=119 payout_tick=120 rng_equal=1 duplicates=0 named_escrow=1");
    }
    #[test]
    fn barter_qa_alarm_and_save_projection_not_live_copy(){
        let mut w=arena();let scope=BarterQa::fixture(&w);let reg=ItemRegistry::new();
        let (mut mobs,mut ground,one)=start(&scope,&w,&reg,1);
        assert_eq!(alarme_piglin(&mut mobs,Vec3::new(0.5,101.,0.5)),1);
        assert!(!mobs[0].escambando());assert!(ground.is_empty());
        step(&scope,&w,&mut mobs,&mut ground);
        assert_eq!(ground,vec![one]);assert_eq!(mobs[0].infernal.escrow,None);
        for _ in 0..140{step(&scope,&w,&mut mobs,&mut ground);}
        assert_eq!(ground,vec![one]);

        let (mut mobs,mut ground,one)=start(&scope,&w,&reg,1);
        for _ in 0..29{step(&scope,&w,&mut mobs,&mut ground);}
        let projection=project_barter_drops(&scope,&w,&mobs,&ground,&reg).unwrap();
        assert_eq!(projection,vec![one]);assert!(ground.is_empty());assert!(mobs[0].escambando());
        assert_eq!(project_barter_drops(&scope,&w,&mobs,&ground,&reg).unwrap(),projection);
        w.set_drop_records(&projection,&reg).unwrap();
        let bytes=world_to_bytes(&w);let loaded=game_from_bytes(&bytes).unwrap();
        assert_eq!(loaded.world.drop_records(),&[one]);
        assert!(!loaded.village_mobs.iter().any(|m|m.escambando()));
        // Original live trade still produces exactly its reward, never
        // receives the snapshot refund. Next snapshot shows only reward.
        for _ in 0..91{step(&scope,&w,&mut mobs,&mut ground);}
        assert_eq!(ground.len(),1);assert_eq!(mobs[0].infernal.escrow,None);
        assert_ne!(ground[0].stack.item,ITEM_GOLD_INGOT);
        let next=project_barter_drops(&scope,&w,&mobs,&ground,&reg).unwrap();
        assert_eq!(next,ground);w.set_drop_records(&next,&reg).unwrap();
        let saved=game_from_bytes(&world_to_bytes(&w)).unwrap();
        assert_eq!(saved.world.drop_records(),next.as_slice());
        println!("BARTER_QA_CONSERVATION_OK alarm_refund=1 named_exact=1 projection_repeat=1 live_unchanged=1 reopen_gold=1 deadline_reward=1 reopen_reward=1 duplicates=0");
    }
    #[test]
    fn barter_qa_refuses_invalid_and_preserves_on_removal(){
        let w=arena();let scope=BarterQa::fixture(&w);let reg=ItemRegistry::new();
        let mut mobs=piglin();let invalid=gold(&reg,65);let mut ground=vec![invalid];
        step(&scope,&w,&mut mobs,&mut ground);
        assert_eq!(ground,vec![invalid]);assert!(mobs[0].infernal.escrow.is_none());

        let (mut mobs,mut ground,one)=start(&scope,&w,&reg,1);
        let full=vec![one;DROP_ARCHIVE_LIMIT];
        assert_eq!(project_barter_drops(&scope,&w,&mobs,&full,&reg),Err(DropArchiveError::TooMany));
        assert_eq!(mobs[0].infernal.escrow.map(|e|e.drop),Some(one));assert!(ground.is_empty());
        let mut duplicate=mobs.clone();duplicate.push(mobs[0].clone());
        assert_eq!(project_barter_drops(&scope,&w,&duplicate,&ground,&reg),Err(DropArchiveError::InvalidRecord));
        let wrong=World::new_dimension(8,Dimension::Infernal);
        assert_eq!(project_barter_drops(&scope,&wrong,&mobs,&ground,&reg),Err(DropArchiveError::InvalidRecord));
        mobs[0].health=0.;
        step(&scope,&w,&mut mobs,&mut ground);
        assert_eq!(ground,vec![one]);assert!(mobs.is_empty());

        let (mut mobs,mut ground,one)=start(&scope,&w,&reg,1);
        mobs[0].health=0.;
        let (loot,_)=mobs[0].death_loot_with(None,&reg,true);
        assert_eq!(loot.iter().filter(|s|s.name==one.stack.name).count(),1);
        let (second,_)=mobs[0].death_loot_with(None,&reg,true);
        assert_eq!(second.iter().filter(|s|s.name==one.stack.name).count(),0);
        assert!(ground.is_empty());

        let (mut mobs,mut ground,one)=start(&scope,&w,&reg,1);
        let result=update_mobs_barter_qa(&scope,&mut mobs,&w,Vec3::new(500.,101.,0.5),
            true,0.5,0.05,false,None,None,None,None,&mut ground,
            crate::golfinho::PlayerWater::Dry,true, |_|{});
        assert!(result.is_some());assert!(mobs.is_empty());assert_eq!(ground,vec![one]);

        let (mut mobs,mut ground,one)=start(&scope,&w,&reg,1);
        assert!(update_mobs_barter_qa(&scope,&mut mobs,&wrong,Vec3::new(20.5,101.,0.5),
            true,0.5,0.05,false,None,None,None,None,&mut ground,
            crate::golfinho::PlayerWater::Dry,true, |_|{}).is_none());
        assert!(ground.is_empty());assert_eq!(mobs[0].infernal.escrow.map(|e|e.drop),Some(one));
        let other_token=BarterQa::fixture(&w);
        assert_eq!(project_barter_drops(&other_token,&w,&mobs,&ground,&reg),Err(DropArchiveError::InvalidRecord));
        assert!(update_mobs_barter_qa(&other_token,&mut mobs,&w,Vec3::new(20.5,101.,0.5),
            true,0.5,0.05,false,None,None,None,None,&mut ground,
            crate::golfinho::PlayerWater::Dry,true, |_|{}).is_none());
        let timer=mobs[0].infernal.troca_left;
        legacy(&wrong,&mut mobs,&mut ground);
        assert!(ground.is_empty());assert_eq!(mobs[0].infernal.troca_left,timer);
        assert_eq!(mobs[0].infernal.escrow.map(|e|e.drop),Some(one));
        assert_eq!(rollback_barter_scope(&other_token,&w,&mut mobs,&mut ground,&reg),Err(DropArchiveError::InvalidRecord));
        assert_eq!(rollback_barter_scope(&scope,&w,&mut mobs,&mut ground,&reg),Ok(1));
        assert_eq!(ground,vec![one]);assert_eq!(mobs[0].infernal.escrow,None);
        assert_eq!(rollback_barter_scope(&scope,&w,&mut mobs,&mut ground,&reg),Ok(0));
        assert_eq!(ground,vec![one]);
        println!("BARTER_QA_NEGATIVE_OK invalid_debit=0 full_preserved=1 duplicate_refused=1 wrong_scope=1 wrong_owner=1 foreign_freeze=1 death_refund=1 direct_death_once=1 despawn_refund=1 scope_exit_refund=1");
    }
}
