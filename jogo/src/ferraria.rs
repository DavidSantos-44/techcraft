//! Mesa de ferraria + enfeites de armadura (armor trims) + melhoria
//! de netherita, no comportamento clássico (Java 1.21):
//!
//! - 3 entradas: molde + equipamento + material.
//! - Molde de enfeite + peça de armadura + material colorido ->
//!   mesma peça com enfeite (padrão do molde, cor do material).
//!   Élitros não recebem enfeite. Trocar o enfeite sobrescreve.
//! - Molde de melhoria + equipamento de diamante (armadura ou
//!   ferramenta) + lingote de netherita -> versão de netherita,
//!   preservando encantamentos, nome, enfeite e o desgaste já sofrido
//!   (o dano absoluto se mantém, como no clássico).
//! - Duplicação de molde é receita de bancada (ver `crafting.rs`):
//!   molde + 7 diamantes + bloco-base do padrão -> 2 moldes.
//!
//! Código e desenho próprios, nomes internos em pt-BR; nenhum asset
//! externo embutido (o pacote local do jogador pode sobrescrever os
//! tiles pelos nomes vanilla em `texpack.rs`).
//!
//! IDs: blocos 2100..=2103, itens 2100..=2143 (faixa reservada da
//! frente), tiles 1099..=1143 no fim do atlas (depois dos mobs
//! restantes 1090..=1098). Os 4 moldes das
//! ruínas de trilha já existiam (itens 1931..=1934, arqueologia) e
//! são reaproveitados como moldes dos padrões ala/arvoreta/
//! modelador/hospedeiro.
//!
//! Persistência do enfeite: mora em `ItemStack::trim` e viaja no
//! byte alto livre do campo de encantamentos do slot (código
//! 1..=180, ver `Trim::code`); save antigo lê como "sem enfeite" e
//! save com enfeite ganha o envelope condicional v114 em `save.rs`
//! para executável antigo recusar em vez de perder o enfeite.

use crate::block::BlockId;
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_AMETHYST_SHARD, ITEM_BLACKSTONE, ITEM_COBBLESTONE,
    ITEM_COPPER_BLOCK, ITEM_COPPER_INGOT, ITEM_DEEPSLATE_COBBLED, ITEM_DIAMOND,
    ITEM_DIAMOND_AXE, ITEM_DIAMOND_BOOTS, ITEM_DIAMOND_CHESTPLATE, ITEM_DIAMOND_HELMET,
    ITEM_DIAMOND_HOE, ITEM_DIAMOND_LEGGINGS, ITEM_DIAMOND_PICKAXE, ITEM_DIAMOND_SHOVEL,
    ITEM_DIAMOND_SWORD, ITEM_ELYTRA, ITEM_EMERALD, ITEM_VOID_STONE, ITEM_GOLD_INGOT,
    ITEM_IRON_BOOTS, ITEM_IRON_CHESTPLATE, ITEM_IRON_HELMET, ITEM_IRON_INGOT, ITEM_IRON_LEGGINGS,
    ITEM_LAPIS, ITEM_LEATHER_BOOTS, ITEM_LEATHER_CHESTPLATE, ITEM_LEATHER_HELMET,
    ITEM_LEATHER_LEGGINGS, ITEM_GOLDEN_BOOTS, ITEM_GOLDEN_CHESTPLATE, ITEM_GOLDEN_HELMET,
    ITEM_GOLDEN_LEGGINGS, ITEM_MOSSY_COBBLESTONE, ITEM_NETHERITE_AXE, ITEM_NETHERITE_BOOTS,
    ITEM_NETHERITE_CHESTPLATE, ITEM_NETHERITE_HELMET, ITEM_NETHERITE_HOE, ITEM_NETHERITE_INGOT,
    ITEM_NETHERITE_LEGGINGS, ITEM_NETHERITE_PICKAXE, ITEM_NETHERITE_SHOVEL, ITEM_NETHERITE_SWORD,
    ITEM_NETHERRACK, ITEM_PRISMARINE, ITEM_PURPUR_BLOCK, ITEM_QUARTZ, ITEM_REDSTONE,
    ITEM_SANDSTONE, ITEM_TERRACOTTA, ITEM_TRIM_BOLT, ITEM_TRIM_COAST, ITEM_TRIM_DUNE,
    ITEM_TRIM_EYE, ITEM_TRIM_FLOW, ITEM_TRIM_HOST, ITEM_TRIM_NETHERITE_UPGRADE, ITEM_TRIM_RAISER,
    ITEM_TRIM_RIB, ITEM_TRIM_SENTRY, ITEM_TRIM_SHAPER, ITEM_TRIM_SILENCE, ITEM_TRIM_SNOUT,
    ITEM_TRIM_SPIRE, ITEM_TRIM_TIDE, ITEM_TRIM_VEX, ITEM_TRIM_WARD, ITEM_TRIM_WAYFINDER,
    ITEM_TRIM_WILD, ITEM_BREEZE_ROD, ITEM_CHAINMAIL_BOOTS, ITEM_CHAINMAIL_CHESTPLATE,
    ITEM_CHAINMAIL_HELMET, ITEM_CHAINMAIL_LEGGINGS,
};

// ---- Blocos (2100..=2103) -------------------------------------------------

/// Mesa de ferraria colocada (clique direito abre a tela de 3 slots).
pub const SMITHING_TABLE: BlockId = BlockId(2100);
/// Detritos antigos: minério raro do infernal, funde em fragmento.
pub const ANCIENT_DEBRIS: BlockId = BlockId(2101);
/// Bloco de cobre (base de duplicação do molde parafuso).
pub const COPPER_BLOCK: BlockId = BlockId(2102);
/// Pedra profunda lascada (base dos moldes silêncio/corado).
pub const DEEPSLATE_COBBLED: BlockId = BlockId(2103);
pub const LAST: BlockId = DEEPSLATE_COBBLED;

// ---- Padrões e materiais ---------------------------------------------------

/// Um padrão de enfeite: nome pt-BR, molde que o aplica e bloco-base
/// da receita de duplicação (clássico).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternDef {
    pub name: &'static str,
    pub template: ItemId,
    pub duplication_base: ItemId,
}

/// Os 18 padrões clássicos. A ordem é o índice gravado no save
/// (`Trim::pattern`) — não reordenar, só acrescentar no fim.
/// Fontes clássicas: costa=naufrágio, dunas=templo do deserto,
/// olho=biblioteca da fortaleza, hospedeiro/arvoreta/modelador/ala=
/// ruínas de trilha (arqueologia), silêncio/corado=cidade antiga
/// (fora desta frente), maré=guardião ancião, vex=mansão,
/// selvagem=templo da selva, costela=fortaleza infernal,
/// sentinela=posto de saqueadores, espiga=cidade do End,
/// fluxo/parafuso=câmaras de desafio (frente QA), focinho=bastião.
pub const PATTERNS: [PatternDef; 18] = [
    PatternDef { name: "costa", template: ITEM_TRIM_COAST, duplication_base: ITEM_COBBLESTONE },
    PatternDef { name: "dunas", template: ITEM_TRIM_DUNE, duplication_base: ITEM_SANDSTONE },
    PatternDef { name: "olho", template: ITEM_TRIM_EYE, duplication_base: ITEM_VOID_STONE },
    PatternDef { name: "hospedeiro", template: ITEM_TRIM_HOST, duplication_base: ITEM_TERRACOTTA },
    PatternDef { name: "arvoreta", template: ITEM_TRIM_RAISER, duplication_base: ITEM_TERRACOTTA },
    PatternDef { name: "modelador", template: ITEM_TRIM_SHAPER, duplication_base: ITEM_TERRACOTTA },
    PatternDef { name: "silencio", template: ITEM_TRIM_SILENCE, duplication_base: ITEM_DEEPSLATE_COBBLED },
    PatternDef { name: "mare", template: ITEM_TRIM_TIDE, duplication_base: ITEM_PRISMARINE },
    PatternDef { name: "vex", template: ITEM_TRIM_VEX, duplication_base: ITEM_COBBLESTONE },
    PatternDef { name: "corado", template: ITEM_TRIM_WARD, duplication_base: ITEM_DEEPSLATE_COBBLED },
    PatternDef { name: "ala", template: ITEM_TRIM_WAYFINDER, duplication_base: ITEM_TERRACOTTA },
    PatternDef { name: "selvagem", template: ITEM_TRIM_WILD, duplication_base: ITEM_MOSSY_COBBLESTONE },
    PatternDef { name: "costela", template: ITEM_TRIM_RIB, duplication_base: ITEM_NETHERRACK },
    PatternDef { name: "sentinela", template: ITEM_TRIM_SENTRY, duplication_base: ITEM_COBBLESTONE },
    PatternDef { name: "espiga", template: ITEM_TRIM_SPIRE, duplication_base: ITEM_PURPUR_BLOCK },
    PatternDef { name: "fluxo", template: ITEM_TRIM_FLOW, duplication_base: ITEM_BREEZE_ROD },
    PatternDef { name: "parafuso", template: ITEM_TRIM_BOLT, duplication_base: ITEM_COPPER_BLOCK },
    PatternDef { name: "focinho", template: ITEM_TRIM_SNOUT, duplication_base: ITEM_BLACKSTONE },
];

/// Material colorido do enfeite: nome, item consumido e cor do
/// desenho (faixa no suporte/inventário e texto da descrição).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialDef {
    pub name: &'static str,
    pub item: ItemId,
    pub color: [f32; 3],
}

/// Os materiais clássicos que existem no jogo (resina ainda não
/// existe como item; quando existir, entra no fim da lista).
/// A ordem é o índice gravado no save — não reordenar.
pub const MATERIALS: [MaterialDef; 10] = [
    MaterialDef { name: "ferro", item: ITEM_IRON_INGOT, color: [0.85, 0.86, 0.90] },
    MaterialDef { name: "cobre", item: ITEM_COPPER_INGOT, color: [0.85, 0.48, 0.32] },
    MaterialDef { name: "ouro", item: ITEM_GOLD_INGOT, color: [0.98, 0.85, 0.25] },
    MaterialDef { name: "lapis-lazuli", item: ITEM_LAPIS, color: [0.20, 0.32, 0.92] },
    MaterialDef { name: "esmeralda", item: ITEM_EMERALD, color: [0.15, 0.85, 0.35] },
    MaterialDef { name: "diamante", item: ITEM_DIAMOND, color: [0.35, 0.92, 0.90] },
    MaterialDef { name: "netherita", item: ITEM_NETHERITE_INGOT, color: [0.35, 0.28, 0.30] },
    MaterialDef { name: "ametista", item: ITEM_AMETHYST_SHARD, color: [0.72, 0.48, 0.95] },
    MaterialDef { name: "quartzo", item: ITEM_QUARTZ, color: [0.95, 0.92, 0.88] },
    MaterialDef { name: "pedra vermelha", item: ITEM_REDSTONE, color: [0.92, 0.12, 0.10] },
];

/// Enfeite aplicado numa peça: padrão + material (índices das
/// tabelas acima). Pequeno e `Copy`: mora dentro do `ItemStack`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Trim(std::num::NonZeroU8);

impl Trim {
    pub fn new(pattern: usize, material: usize) -> Option<Self> {
        if pattern >= PATTERNS.len() || material >= MATERIALS.len() { return None; }
        let code = u8::try_from(1 + pattern * MATERIALS.len() + material).ok()?;
        Some(Self(std::num::NonZeroU8::new(code)?))
    }
    pub fn pattern_def(self) -> &'static PatternDef {
        &PATTERNS[(self.code() as usize - 1) / MATERIALS.len()]
    }
    pub fn material_def(self) -> &'static MaterialDef {
        &MATERIALS[(self.code() as usize - 1) % MATERIALS.len()]
    }
    /// Mesmo código de 1 byte do save: 0 = sem enfeite,
    /// 1 + padrão×10 + material. A representação de Option<Trim>
    /// usa o zero como nicho, sem expandir cada ItemStack no mundo.
    pub fn code(self) -> u8 {
        self.0.get()
    }
    pub fn from_code(code: u8) -> Option<Self> {
        let idx = code.checked_sub(1)? as usize;
        Self::new(idx / MATERIALS.len(), idx % MATERIALS.len())
    }
    /// Linha de descrição do inventário, como no clássico
    /// (padrão e material em linhas separadas na UI).
    pub fn describe(self) -> String {
        format!(
            "enfeite {} de {}",
            self.pattern_def().name,
            self.material_def().name
        )
    }
}

/// Índice do padrão cujo molde é este item, se for molde de enfeite.
pub fn pattern_of_template(item: ItemId) -> Option<usize> {
    PATTERNS.iter().position(|p| p.template == item)
}

/// Índice do material cujo item é este, se for material de enfeite.
pub fn material_of_item(item: ItemId) -> Option<usize> {
    MATERIALS.iter().position(|m| m.item == item)
}

/// Peças que aceitam enfeite: armadura de verdade (couro, malha,
/// ouro, ferro, diamante, netherita e o capacete de tartaruga).
/// Élitros não, como no clássico.
pub fn is_trimmable_item(item: ItemId) -> bool {
    matches!(
        item,
        ITEM_IRON_HELMET
            | ITEM_IRON_CHESTPLATE
            | ITEM_IRON_LEGGINGS
            | ITEM_IRON_BOOTS
            | ITEM_LEATHER_HELMET
            | ITEM_LEATHER_CHESTPLATE
            | ITEM_LEATHER_LEGGINGS
            | ITEM_LEATHER_BOOTS
            | ITEM_GOLDEN_HELMET
            | ITEM_GOLDEN_CHESTPLATE
            | ITEM_GOLDEN_LEGGINGS
            | ITEM_GOLDEN_BOOTS
            | ITEM_DIAMOND_HELMET
            | ITEM_DIAMOND_CHESTPLATE
            | ITEM_DIAMOND_LEGGINGS
            | ITEM_DIAMOND_BOOTS
            | ITEM_NETHERITE_HELMET
            | ITEM_NETHERITE_CHESTPLATE
            | ITEM_NETHERITE_LEGGINGS
            | ITEM_NETHERITE_BOOTS
            | crate::item::ITEM_TURTLE_HELMET
            | ITEM_CHAINMAIL_HELMET
            | ITEM_CHAINMAIL_CHESTPLATE
            | ITEM_CHAINMAIL_LEGGINGS
            | ITEM_CHAINMAIL_BOOTS
    )
}

/// Equipamento de diamante -> versão de netherita (melhoria).
pub fn netherite_upgrade_of(item: ItemId) -> Option<ItemId> {
    Some(match item {
        ITEM_DIAMOND_HELMET => ITEM_NETHERITE_HELMET,
        ITEM_DIAMOND_CHESTPLATE => ITEM_NETHERITE_CHESTPLATE,
        ITEM_DIAMOND_LEGGINGS => ITEM_NETHERITE_LEGGINGS,
        ITEM_DIAMOND_BOOTS => ITEM_NETHERITE_BOOTS,
        ITEM_DIAMOND_PICKAXE => ITEM_NETHERITE_PICKAXE,
        ITEM_DIAMOND_AXE => ITEM_NETHERITE_AXE,
        ITEM_DIAMOND_SHOVEL => ITEM_NETHERITE_SHOVEL,
        ITEM_DIAMOND_SWORD => ITEM_NETHERITE_SWORD,
        ITEM_DIAMOND_HOE => ITEM_NETHERITE_HOE,
        _ => return None,
    })
}

/// Resultado da mesa de ferraria para as 3 entradas, sem consumir
/// nada. `None` = combinação inválida (a UI mostra saída vazia).
///
/// - Molde de enfeite + armadura + material -> peça enfeitada
///   (mesma pilha, trocando só o enfeite; aplicar o mesmo enfeite
///   de novo não é receita, como no clássico).
/// - Molde de melhoria + diamante + lingote de netherita -> versão
///   de netherita preservando encantamentos/nome/enfeite e o dano
///   absoluto já sofrido.
pub fn smithing_result(
    template: Option<ItemStack>,
    base: Option<ItemStack>,
    addition: Option<ItemStack>,
    registry: &ItemRegistry,
) -> Option<ItemStack> {
    let (template, base, addition) = (template?, base?, addition?);
    if base.count != 1 {
        return None;
    }
    if let Some(pattern) = pattern_of_template(template.item) {
        if !is_trimmable_item(base.item) || base.item == ITEM_ELYTRA {
            return None;
        }
        let material = material_of_item(addition.item)?;
        let trim = Trim::new(pattern, material)?;
        if base.trim == Some(trim) {
            return None;
        }
        return Some(ItemStack { trim: Some(trim), ..base });
    }
    if template.item == ITEM_TRIM_NETHERITE_UPGRADE {
        if addition.item != ITEM_NETHERITE_INGOT {
            return None;
        }
        let upgraded = netherite_upgrade_of(base.item)?;
        let mut out = ItemStack { item: upgraded, ..base };
        // Desgaste absoluto preservado: quem tinha X de dano continua
        // com X de dano na peça nova (durabilidade máxima maior).
        if let (Some(old_max), Some(new_max), Some(dur)) = (
            registry.get(base.item).and_then(|d| d.max_durability()),
            registry.get(upgraded).and_then(|d| d.max_durability()),
            base.durability,
        ) {
            let damage = old_max.saturating_sub(dur);
            out.durability = Some(new_max.saturating_sub(damage).max(1));
        }
        return Some(out);
    }
    None
}

/// Sessão da mesa de ferraria: 3 entradas transitórias (como no
/// clássico, fechar a tela devolve tudo ao inventário; nada mora no
/// bloco nem no save).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmithingState {
    pub template: Option<ItemStack>,
    pub base: Option<ItemStack>,
    pub addition: Option<ItemStack>,
}

impl SmithingState {
    pub fn result(&self, registry: &ItemRegistry) -> Option<ItemStack> {
        smithing_result(self.template, self.base, self.addition, registry)
    }

    /// Retira o resultado consumindo 1 de cada entrada. Devolve o
    /// resultado, ou `None` sem mexer em nada se não há receita.
    pub fn take_result(&mut self, registry: &ItemRegistry) -> Option<ItemStack> {
        let out = self.result(registry)?;
        for slot in [&mut self.template, &mut self.base, &mut self.addition] {
            if let Some(stack) = slot {
                stack.count -= 1;
                if stack.count == 0 {
                    *slot = None;
                }
            }
        }
        Some(out)
    }

    /// Entradas para devolver ao inventário ao fechar a tela.
    pub fn take_inputs(&mut self) -> [Option<ItemStack>; 3] {
        [
            self.template.take(),
            self.base.take(),
            self.addition.take(),
        ]
    }

    pub fn is_empty(&self) -> bool {
        self.template.is_none() && self.base.is_none() && self.addition.is_none()
    }
}

/// Sorteio determinístico de molde em baú de estrutura: `hash` é o
/// hash que a estrutura já usa para o saque; `percent` é a chance
/// clássica aproximada (0..=100). Bits altos para não correlacionar
/// com os sorteios baixos das tabelas existentes.
pub fn template_roll(hash: u64, percent: u64) -> bool {
    percent > 0 && (hash >> 40) % 100 < percent.min(100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{ITEM_DIAMOND, ITEM_IRON_SWORD, ITEM_STICK};

    fn stack(registry: &ItemRegistry, item: ItemId, count: u8) -> ItemStack {
        ItemStack::new(registry, item, count)
    }

    #[test]
    fn enfeite_aceita_e_recusa_combinacoes() {
        let reg = ItemRegistry::new();
        let molde = stack(&reg, ITEM_TRIM_SENTRY, 1);
        let peitoral = stack(&reg, ITEM_IRON_CHESTPLATE, 1);
        let ouro = stack(&reg, ITEM_GOLD_INGOT, 3);
        // Aceita: padrão sentinela (13) + ouro (2).
        let out = smithing_result(Some(molde), Some(peitoral), Some(ouro), &reg)
            .expect("receita clássica de enfeite");
        assert_eq!(out.item, ITEM_IRON_CHESTPLATE);
        assert_eq!(out.trim, Trim::new(13, 2));
        assert_eq!(out.durability, peitoral.durability);
        // Recusa: material que não colore, base que não é armadura,
        // élitros, molde errado e entrada faltando.
        assert!(smithing_result(Some(molde), Some(peitoral), Some(stack(&reg, ITEM_STICK, 1)), &reg).is_none());
        assert!(smithing_result(Some(molde), Some(stack(&reg, ITEM_IRON_SWORD, 1)), Some(ouro), &reg).is_none());
        assert!(smithing_result(Some(molde), Some(stack(&reg, ITEM_ELYTRA, 1)), Some(ouro), &reg).is_none());
        assert!(smithing_result(Some(stack(&reg, ITEM_STICK, 1)), Some(peitoral), Some(ouro), &reg).is_none());
        assert!(smithing_result(None, Some(peitoral), Some(ouro), &reg).is_none());
        assert!(smithing_result(Some(molde), None, Some(ouro), &reg).is_none());
        assert!(smithing_result(Some(molde), Some(peitoral), None, &reg).is_none());
        // Mesmo enfeite de novo não é receita; trocar o material é.
        assert!(smithing_result(Some(molde), Some(out), Some(ouro), &reg).is_none());
        let trocado = smithing_result(Some(molde), Some(out), Some(stack(&reg, ITEM_DIAMOND, 1)), &reg)
            .expect("trocar material do enfeite");
        assert_eq!(trocado.trim, Trim::new(13, 5));
    }

    #[test]
    fn melhoria_netherita_preserva_dano_encanto_e_enfeite() {
        let reg = ItemRegistry::new();
        let molde = stack(&reg, ITEM_TRIM_NETHERITE_UPGRADE, 1);
        let lingote = stack(&reg, ITEM_NETHERITE_INGOT, 2);
        let mut peitoral = stack(&reg, ITEM_DIAMOND_CHESTPLATE, 1);
        peitoral.durability = Some(400); // 128 de dano (máx 528)
        peitoral.trim = Trim::new(0, 2);
        peitoral.enchants.set(crate::enchant::Enchantment::Protection, 3);
        let out = smithing_result(Some(molde), Some(peitoral), Some(lingote), &reg)
            .expect("melhoria de netherita");
        assert_eq!(out.item, ITEM_NETHERITE_CHESTPLATE);
        assert_eq!(out.durability, Some(592 - 128));
        assert_eq!(out.trim, peitoral.trim);
        assert_eq!(out.enchants.level(crate::enchant::Enchantment::Protection), 3);
        // Ferramenta também melhora; ferro não, material errado não.
        let picareta = stack(&reg, ITEM_DIAMOND_PICKAXE, 1);
        let out = smithing_result(Some(molde), Some(picareta), Some(lingote), &reg).unwrap();
        assert_eq!(out.item, ITEM_NETHERITE_PICKAXE);
        assert!(smithing_result(Some(molde), Some(stack(&reg, ITEM_IRON_CHESTPLATE, 1)), Some(lingote), &reg).is_none());
        assert!(smithing_result(Some(molde), Some(picareta), Some(stack(&reg, ITEM_GOLD_INGOT, 1)), &reg).is_none());
    }

    #[test]
    fn sessao_consome_um_de_cada_entrada() {
        let reg = ItemRegistry::new();
        let mut mesa = SmithingState {
            template: Some(stack(&reg, ITEM_TRIM_COAST, 2)),
            base: Some(stack(&reg, ITEM_DIAMOND_HELMET, 1)),
            addition: Some(stack(&reg, ITEM_AMETHYST_SHARD, 5)),
        };
        let out = mesa.take_result(&reg).expect("resultado");
        assert_eq!(out.trim, Trim::new(0, 7));
        assert_eq!(mesa.template.map(|s| s.count), Some(1));
        assert!(mesa.base.is_none());
        assert_eq!(mesa.addition.map(|s| s.count), Some(4));
        // Sem base não há segundo resultado nem consumo.
        assert!(mesa.take_result(&reg).is_none());
        assert_eq!(mesa.template.map(|s| s.count), Some(1));
        let devolvido = mesa.take_inputs();
        assert!(mesa.is_empty());
        assert_eq!(devolvido[0].map(|s| s.count), Some(1));
        assert_eq!(devolvido[2].map(|s| s.count), Some(4));
    }

    #[test]
    fn codigo_do_enfeite_ida_e_volta() {
        for pattern in 0..PATTERNS.len() {
            for material in 0..MATERIALS.len() {
                let trim = Trim::new(pattern, material).unwrap();
                assert_eq!(Trim::from_code(trim.code()), Some(trim));
                assert!(trim.code() >= 1 && trim.code() <= 180);
            }
        }
        assert_eq!(std::mem::size_of::<Option<Trim>>(), 1);
        assert_eq!(Trim::from_code(0), None);
        assert_eq!(Trim::from_code(181), None);
        assert_eq!(Trim::from_code(255), None);
    }

    #[test]
    fn duplicacao_de_molde_e_receita_da_mesa() {
        use crate::crafting::{recipes, CraftingGrid};
        use crate::item::{ITEM_COBBLESTONE, ITEM_IRON_INGOT, ITEM_PLANKS, ITEM_SMITHING_TABLE};
        let reg = ItemRegistry::new();
        let all = recipes();
        // Duplicação: molde sentinela + 7 diamantes + pedregulho -> 2.
        let mut grid = CraftingGrid::new(3, 3);
        let cells = [
            ITEM_TRIM_SENTRY, ITEM_DIAMOND, ITEM_DIAMOND,
            ITEM_DIAMOND, ITEM_COBBLESTONE, ITEM_DIAMOND,
            ITEM_DIAMOND, ITEM_DIAMOND, ITEM_DIAMOND,
        ];
        for (i, item) in cells.into_iter().enumerate() {
            grid.cells[i] = Some(stack(&reg, item, 1));
        }
        let out = grid.preview(&all, &reg).expect("duplicação casa na grade");
        assert_eq!((out.item, out.count), (ITEM_TRIM_SENTRY, 2));
        // Com 6 diamantes não duplica.
        grid.cells[8] = None;
        assert!(grid.preview(&all, &reg).is_none());
        // Mesa de ferraria: 2 ferros sobre 4 tábuas.
        let mut grid = CraftingGrid::new(3, 3);
        for (i, item) in [
            ITEM_IRON_INGOT, ITEM_IRON_INGOT, ITEM_PLANKS,
            ITEM_PLANKS, ITEM_PLANKS, ITEM_PLANKS,
        ].into_iter().enumerate() {
            // Grade 2x3 encostada à esquerda.
            let (x, y) = (i % 2, i / 2);
            grid.cells[y * 3 + x] = Some(stack(&reg, item, 1));
        }
        let out = grid.preview(&all, &reg).expect("mesa de ferraria casa");
        assert_eq!(out.item, ITEM_SMITHING_TABLE);
    }

    #[test]
    fn fontes_de_molde_nos_baus_das_estruturas() {
        use crate::item::{ITEM_TRIM_DUNE, ITEM_TRIM_SENTRY, ITEM_TRIM_SNOUT, ITEM_TRIM_VEX, ITEM_TRIM_WILD};
        use crate::math::IVec3;
        let reg = ItemRegistry::new();
        let has = |loot: &[ItemStack], item: ItemId| loot.iter().any(|s| s.item == item);
        // Bastião tesouro: melhoria sempre; comum: focinho às vezes.
        for seed in 0..40u64 {
            let loot = crate::bastiao::chest_loot(seed, IVec3::new(10, 130, 10), true, &reg);
            assert!(has(&loot, ITEM_TRIM_NETHERITE_UPGRADE), "tesouro sem melhoria (seed {seed})");
        }
        let focinhos = (0..200u64)
            .filter(|&seed| has(&crate::bastiao::chest_loot(seed, IVec3::new(10, 130, 10), false, &reg), ITEM_TRIM_SNOUT))
            .count();
        assert!((3..=40).contains(&focinhos), "focinho fora da faixa ~8%: {focinhos}/200");
        // Posto (sentinela ~25%) e selva (selvagem ~33%): nem sempre,
        // nem nunca, variando seed/posição.
        let conta = |kind, item| {
            (0..200u64)
                .filter(|&seed| has(&crate::estruturas_menores::chest_loot(
                    seed, kind, IVec3::new(seed as i32 * 37, 80, seed as i32 * 91), &reg), item))
                .count()
        };
        let sentinela = conta(crate::estruturas_menores::MinorKind::PillagerOutpost, ITEM_TRIM_SENTRY);
        assert!((20..=90).contains(&sentinela), "sentinela fora da faixa: {sentinela}/200");
        let selvagem = conta(crate::estruturas_menores::MinorKind::JungleTemple, ITEM_TRIM_WILD);
        assert!((30..=110).contains(&selvagem), "selvagem fora da faixa: {selvagem}/200");
        // Mansão (vex ~50%) e templo do deserto (dunas ~14%).
        let vex = (0..200u64)
            .filter(|&seed| has(&crate::mansao::chest_loot(seed, IVec3::new(seed as i32 * 53, 90, 7), false, &reg), ITEM_TRIM_VEX))
            .count();
        assert!((60..=140).contains(&vex), "vex fora da faixa: {vex}/200");
        let dunas = (0..200u64)
            .filter(|&seed| has(&crate::structures::chest_loot(
                seed, crate::structures::StructureKind::DesertTemple,
                IVec3::new(seed as i32 * 41, 70, 3), &reg), ITEM_TRIM_DUNE))
            .count();
        assert!((5..=60).contains(&dunas), "dunas fora da faixa: {dunas}/200");
    }

    #[test]
    fn registro_sem_id_duplicado_e_blocos_da_faixa() {
        let reg = ItemRegistry::new();
        let mut ids: Vec<u16> = reg.ids().map(|i| i.0).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "item com ID duplicado no registro");
        for id in 2100..=2143u16 {
            if id == 2141 {
                continue; // livre (pedra do End já era pedra do vazio)
            }
            assert!(reg.get(ItemId(id)).is_some(), "item {id} não registrado");
        }
        let blocks = crate::block::BlockRegistry::new();
        assert_eq!(blocks.len(), if cfg!(feature="qa-mycelium-native"){4206}else if cfg!(feature="qa-spawn-egg-spawner-profile"){4204}else if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else if cfg!(feature="qa-common-hopper-oriented-block"){4194}else if cfg!(feature="qa-end-chorus-runtime"){3780}else{crate::endgame::fortaleza::porta(true,true).0 as usize+1}); // ate 3600 (cerco; fauna 3500; ferraria até 2103)
        assert_eq!(blocks.get(SMITHING_TABLE).name, "mesa de ferraria");
        assert_eq!(blocks.get(ANCIENT_DEBRIS).name, "detritos antigos");
    }

    #[test]
    fn moldes_das_ruinas_sao_os_padroes_classicos() {
        // Itens 1931..=1934 da arqueologia viram moldes de verdade.
        assert_eq!(pattern_of_template(ITEM_TRIM_WAYFINDER), Some(10)); // ala
        assert_eq!(pattern_of_template(ITEM_TRIM_RAISER), Some(4)); // arvoreta
        assert_eq!(pattern_of_template(ITEM_TRIM_SHAPER), Some(5)); // modelador
        assert_eq!(pattern_of_template(ITEM_TRIM_HOST), Some(3)); // hospedeiro
        // Todo padrão tem molde distinto e base de duplicação.
        let mut moldes: Vec<ItemId> = PATTERNS.iter().map(|p| p.template).collect();
        moldes.sort_by_key(|i| i.0);
        moldes.dedup();
        assert_eq!(moldes.len(), PATTERNS.len());
    }
}
