//! Encantamentos orientados a dados + mesa de encantamento + bigorna.
//!
//! Modelo clássico contido: estantes ao redor da mesa sobem o poder
//! (teto 15). O requisito de nível depende da semente do jogador e
//! das estantes, e o custo de níveis + lápis depende da linha (1/2/3).
//! A seleção de encantamentos ainda é simplificada; trocar de mesa com
//! o mesmo poder ou reabrir o save não gera outra oferta.
//!
//! Efeitos são de verdade e moram onde são usados: Eficiência em
//! `survival::break_time`, Inquebrável em `damage_held_tool`/armadura,
//! Fortuna/Toque Suave em `block_drop_id`, Afiação em
//! `item::attack_damage`, Proteção na redução de dano da armadura.

use crate::block::{BlockId, ToolKind, BOOKSHELF};
use crate::experience::Experience;
use crate::item::{ArmorSlot, ItemId, ItemRegistry, ItemStack, ITEM_BOOK, ITEM_ENCHANTED_BOOK, ITEM_LAPIS};
use crate::math::IVec3;
use crate::world::World;

/// Encantamentos desta fase. O índice é o slot no `EnchantSet` e faz
/// parte do save — não reordenar, só acrescentar no fim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Enchantment {
    Efficiency = 0,
    Unbreaking = 1,
    Fortune = 2,
    SilkTouch = 3,
    Sharpness = 4,
    Protection = 5,
    #[cfg(feature="qa-camaras")]
    Densidade = 6,
    #[cfg(feature="qa-camaras")]
    Ruptura = 7,
    #[cfg(feature="qa-camaras")]
    Ventania = 8,
    // Cidade Ancestral QA (PR #154): proximo id livre. Com as
    // Camaras QA os ids 6..=8 estao ocupados e ele e 9; sozinho,
    // 6. O nivel no save nao depende deste id (ver pack/unpack).
    #[cfg(feature="qa-cidade-ancestral")]
    PassoVelado = 6 + 3 * (cfg!(feature="qa-camaras") as isize),
    // Tridente QA (porte PR #158): depois de Camaras/Cidade.
    // O nivel no save nao depende destes ids (ver pack/unpack).
    #[cfg(feature="qa-tridente")]
    Lealdade = 6 + 3 * (cfg!(feature="qa-camaras") as isize)
        + (cfg!(feature="qa-cidade-ancestral") as isize),
    #[cfg(feature="qa-tridente")]
    Empalacao = 7 + 3 * (cfg!(feature="qa-camaras") as isize)
        + (cfg!(feature="qa-cidade-ancestral") as isize),
    #[cfg(feature="qa-tridente")]
    Canalizacao = 8 + 3 * (cfg!(feature="qa-camaras") as isize)
        + (cfg!(feature="qa-cidade-ancestral") as isize),
    #[cfg(feature="qa-tridente")]
    Correnteza = 9 + 3 * (cfg!(feature="qa-camaras") as isize)
        + (cfg!(feature="qa-cidade-ancestral") as isize),
}

pub const ENCHANT_COUNT: usize = 6
    + 3 * (cfg!(feature="qa-camaras") as usize)
    + (cfg!(feature="qa-cidade-ancestral") as usize)
    + 4 * (cfg!(feature="qa-tridente") as usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnchantTarget {
    /// Picareta/machado/pá/enxada.
    Tool,
    /// Espada/machado.
    Weapon,
    Armor,
}

#[derive(Clone, Copy, Debug)]
pub struct EnchantDef {
    pub enchant: Enchantment,
    pub name: &'static str,
    /// Nome curto para a UI (fonte bitmap só tem maiúsculas sem acento).
    pub short: &'static str,
    pub max_level: u8,
    pub target: EnchantTarget,
    /// Peso no sorteio da mesa (clássico aproximado).
    pub weight: u32,
    /// Nível modificado mínimo para o encantamento aparecer.
    pub min_power: u32,
}

pub const ENCHANT_DEFS: [EnchantDef; ENCHANT_COUNT] = [
    EnchantDef { enchant: Enchantment::Efficiency, name: "Eficiência", short: "EFIC", max_level: 5, target: EnchantTarget::Tool, weight: 10, min_power: 1 },
    EnchantDef { enchant: Enchantment::Unbreaking, name: "Inquebrável", short: "INQUEB", max_level: 3, target: EnchantTarget::Tool, weight: 5, min_power: 5 },
    EnchantDef { enchant: Enchantment::Fortune, name: "Fortuna", short: "FORT", max_level: 3, target: EnchantTarget::Tool, weight: 2, min_power: 15 },
    EnchantDef { enchant: Enchantment::SilkTouch, name: "Toque Suave", short: "TOQUE", max_level: 1, target: EnchantTarget::Tool, weight: 1, min_power: 15 },
    EnchantDef { enchant: Enchantment::Sharpness, name: "Afiação", short: "AFIA", max_level: 5, target: EnchantTarget::Weapon, weight: 10, min_power: 1 },
    EnchantDef { enchant: Enchantment::Protection, name: "Proteção", short: "PROT", max_level: 4, target: EnchantTarget::Armor, weight: 10, min_power: 1 },
    #[cfg(feature="qa-camaras")]
    EnchantDef { enchant: Enchantment::Densidade, name: "Densidade", short: "DENS", max_level: 5, target: EnchantTarget::Weapon, weight: 2, min_power: 10 },
    #[cfg(feature="qa-camaras")]
    EnchantDef { enchant: Enchantment::Ruptura, name: "Ruptura", short: "RUPT", max_level: 4, target: EnchantTarget::Weapon, weight: 2, min_power: 10 },
    #[cfg(feature="qa-camaras")]
    EnchantDef { enchant: Enchantment::Ventania, name: "Ventania", short: "VENT", max_level: 3, target: EnchantTarget::Weapon, weight: 2, min_power: 10 },
    #[cfg(feature="qa-cidade-ancestral")]
    EnchantDef { enchant: Enchantment::PassoVelado, name:"Passo velado", short:"PASSO", max_level:3, target:EnchantTarget::Armor, weight:1, min_power:1 },
    #[cfg(feature="qa-tridente")]
    EnchantDef { enchant: Enchantment::Lealdade, name:"Lealdade", short:"LEAL", max_level:3, target:EnchantTarget::Weapon, weight:4, min_power:10 },
    #[cfg(feature="qa-tridente")]
    EnchantDef { enchant: Enchantment::Empalacao, name:"Empalação", short:"EMPA", max_level:5, target:EnchantTarget::Weapon, weight:4, min_power:10 },
    #[cfg(feature="qa-tridente")]
    EnchantDef { enchant: Enchantment::Canalizacao, name:"Canalização", short:"CANA", max_level:1, target:EnchantTarget::Weapon, weight:1, min_power:20 },
    #[cfg(feature="qa-tridente")]
    EnchantDef { enchant: Enchantment::Correnteza, name:"Correnteza", short:"CORR", max_level:3, target:EnchantTarget::Weapon, weight:2, min_power:10 },
];

impl Enchantment {
    pub fn def(self) -> &'static EnchantDef {
        &ENCHANT_DEFS[self as usize]
    }
    pub fn translation_key(self) -> &'static str {
        match self {
            #[cfg(feature="qa-camaras")]
            Self::Densidade=>"techcraft.maca.densidade",
            #[cfg(feature="qa-camaras")]
            Self::Ruptura=>"techcraft.maca.ruptura",
            #[cfg(feature="qa-camaras")]
            Self::Ventania=>"techcraft.maca.ventania",
            #[cfg(feature="qa-cidade-ancestral")]
            Self::PassoVelado=>"techcraft.passo_velado",
            #[cfg(feature="qa-tridente")]
            Self::Lealdade=>"techcraft.tridente.lealdade",
            #[cfg(feature="qa-tridente")]
            Self::Empalacao=>"techcraft.tridente.empalacao",
            #[cfg(feature="qa-tridente")]
            Self::Canalizacao=>"techcraft.tridente.canalizacao",
            #[cfg(feature="qa-tridente")]
            Self::Correnteza=>"techcraft.tridente.correnteza",
            Self::Efficiency=>"enchantment.minecraft.efficiency",
            Self::Unbreaking=>"enchantment.minecraft.unbreaking",
            Self::Fortune=>"enchantment.minecraft.fortune",
            Self::SilkTouch=>"enchantment.minecraft.silk_touch",
            Self::Sharpness=>"enchantment.minecraft.sharpness",
            Self::Protection=>"enchantment.minecraft.protection",
        }
    }
    pub fn from_index(i: usize) -> Option<Self> {
        ENCHANT_DEFS.get(i).map(|d| d.enchant)
    }
    /// Fortuna e Toque Suave se excluem (clássico).
    pub fn conflicts(self, other: Self) -> bool {
        #[cfg(feature="qa-camaras")]
        if matches!((self,other),(Self::Densidade,Self::Ruptura)|(Self::Ruptura,Self::Densidade)) {
            return true;
        }
        // Correnteza exclui Lealdade e Canalização (clássico).
        #[cfg(feature="qa-tridente")]
        if matches!((self,other),
            (Self::Correnteza,Self::Lealdade|Self::Canalizacao)
            |(Self::Lealdade|Self::Canalizacao,Self::Correnteza)) {
            return true;
        }
        matches!(
            (self, other),
            (Self::Fortune, Self::SilkTouch) | (Self::SilkTouch, Self::Fortune)
        )
    }
}

/// Níveis por encantamento numa pilha (0 = não tem). Copy e pequeno:
/// mora dentro do `ItemStack` sem alocação.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EnchantSet {
    levels: [u8; ENCHANT_COUNT],
    #[cfg(feature="qa-extended-enchant-carrier")]
    extended:crate::extended_enchant::ExtendedEnchantments,
}

impl EnchantSet {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn level(&self, enchant: Enchantment) -> u8 {
        self.levels[enchant as usize]
    }
    pub fn set(&mut self, enchant: Enchantment, level: u8) {
        self.levels[enchant as usize] = level.min(enchant.def().max_level);
    }
    pub fn is_empty(&self) -> bool {
        #[cfg(feature="qa-extended-enchant-carrier")]
        if !self.extended.is_empty(){return false;}
        self.levels.iter().all(|&l| l == 0)
    }
    #[cfg(feature="qa-extended-enchant-carrier")]
    pub fn extended(&self)->crate::extended_enchant::ExtendedEnchantments{self.extended}
    #[cfg(feature="qa-extended-enchant-player-save")]
    pub(crate) fn projected_legacy(mut self)->Self{self.extended=crate::extended_enchant::ExtendedEnchantments::EMPTY;self}
    #[cfg(feature="qa-extended-enchant-player-save")]
    pub(crate) fn restore_extended(mut self,extra:crate::extended_enchant::ExtendedEnchantments)->Option<Self>{
        if !self.extended.is_empty()||extra.is_empty(){return None;}self.extended=extra;Some(self)
    }
    // Test fixture admission only. Gameplay minting and persistence require
    // explicit native effect and authenticated sidecar support.
    #[cfg(all(test,feature="qa-extended-enchant-carrier"))]
    pub(crate) fn set_extended_fixture(&mut self,extra:crate::extended_enchant::ExtendedEnchantments){self.extended=extra;}
    pub fn iter(&self) -> impl Iterator<Item = (Enchantment, u8)> + '_ {
        self.levels
            .iter()
            .enumerate()
            .filter(|(_, &l)| l > 0)
            .map(|(i, &l)| (Enchantment::from_index(i).unwrap(), l))
    }
    pub fn total_levels(&self) -> u32 {
        self.levels.iter().map(|&l| l as u32).sum()
    }
    /// Empacota para o save: 4 bits por encantamento num u32.
    /// Passo velado (Cidade Ancestral QA) mora nos bits livres
    /// 14..16 do nibble do Toque Suave (maximo 1, so o bit 12):
    /// os bits 24..32 ja sao do enfeite de armadura e dos
    /// encantamentos das Camaras QA, e a posicao fixa faz o nivel
    /// sobreviver com ou sem qa-camaras (o id muda, o bit nao).
    /// Tridente QA usa os demais bits livres dos nibbles base
    /// (niveis maximos nao os alcancam): Lealdade 6-7,
    /// Correnteza 10-11, Canalização 13, Empalação 3/19/23.
    /// Save antigo le igual: os seis niveis historicos nao mudam
    /// de posicao e as mascaras so cortam bits nunca gravados.
    #[cfg(feature="qa-tridente")]
    fn bits_tridente(enchant: Enchantment) -> Option<&'static [u32]> {
        match enchant {
            Enchantment::Lealdade => Some(&[6, 7]),
            Enchantment::Correnteza => Some(&[10, 11]),
            Enchantment::Canalizacao => Some(&[13]),
            Enchantment::Empalacao => Some(&[3, 19, 23]),
            _ => None,
        }
    }
    pub fn pack(&self) -> u32 {
        let mut out = 0u32;
        for (i, &l) in self.levels.iter().enumerate() {
            #[cfg(feature="qa-tridente")]
            if let Some(bits) = Enchantment::from_index(i).and_then(Self::bits_tridente) {
                for (k, &bit) in bits.iter().enumerate() {
                    out |= ((l as u32 >> k) & 1) << bit;
                }
                continue;
            }
            #[cfg(feature="qa-cidade-ancestral")]
            if i == Enchantment::PassoVelado as usize {
                out |= (l as u32) << 14;
                continue;
            }
            // Os seis IDs anteriores conservam os 24 bits inferiores.
            let (shift, mask) = match i {
                0 => (0, 7), 1 => (4, 3), 2 => (8, 3), 3 => (12, 1),
                4 => (16, 7), 5 => (20, 7),
                6 => (24, 7), 7 => (27, 7), 8 => (30, 3),
                _ => (i * 4, 15),
            };
            out |= (l as u32 & mask) << shift;
        }
        out
    }
    pub fn unpack(packed: u32) -> Self {
        let mut set = Self::new();
        for i in 0..ENCHANT_COUNT {
            if let Some(enchant) = Enchantment::from_index(i) {
                #[cfg(feature="qa-tridente")]
                if let Some(bits) = Self::bits_tridente(enchant) {
                    let mut nivel = 0u8;
                    for (k, &bit) in bits.iter().enumerate() {
                        nivel |= (((packed >> bit) & 1) as u8) << k;
                    }
                    set.set(enchant, nivel);
                    continue;
                }
                #[cfg(feature="qa-cidade-ancestral")]
                if enchant == Enchantment::PassoVelado {
                    set.set(enchant, ((packed >> 14) & 3) as u8);
                    continue;
                }
                // Mascaras pelo nivel maximo: os bits livres dos
                // nibbles (Passo velado/tridente) nao ligam os
                // encantamentos base sozinhos.
                let (shift, mask) = match i {
                    0 => (0, 7), 1 => (4, 3), 2 => (8, 3), 3 => (12, 1),
                    4 => (16, 7), 5 => (20, 7),
                    6 => (24, 7), 7 => (27, 7), 8 => (30, 3),
                    _ => (i * 4, 15),
                };
                set.set(enchant, ((packed >> shift) & mask) as u8);
            }
        }
        set
    }
    /// Funde outro conjunto (bigorna): nível igual sobe 1 (teto do
    /// máximo), diferente fica o maior, conflito é ignorado.
    /// Devolve quantos encantamentos mudaram (para o custo).
    pub fn merge(&mut self, other: &EnchantSet) -> u32 {
        let mut changed = 0;
        for (enchant, level) in other.iter() {
            if self.iter().any(|(e, _)| e.conflicts(enchant)) {
                continue;
            }
            let current = self.level(enchant);
            let merged = if current == level {
                (level + 1).min(enchant.def().max_level)
            } else {
                current.max(level)
            };
            if merged != current {
                self.set(enchant, merged);
                changed += 1;
            }
        }
        changed
    }
}

/// O item pode receber este encantamento na mesa/bigorna?
pub fn can_enchant(stack: ItemStack, enchant: Enchantment, registry: &ItemRegistry) -> bool {
    let Some(def) = registry.get(stack.item) else { return false };
    #[cfg(feature="qa-cidade-ancestral")]
    if enchant == Enchantment::PassoVelado { return false; } // exclusivo dos baús da cidade
    if stack.item == ITEM_BOOK {
        return true; // armazenar na mesa não depende do alvo final
    }
    #[cfg(feature="qa-camaras")]
    {
        let especial = matches!(enchant, Enchantment::Densidade | Enchantment::Ruptura | Enchantment::Ventania);
        if stack.item == crate::camara_desafio::MACA { return especial || enchant == Enchantment::Unbreaking; }
        if especial { return false; }
    }
    #[cfg(feature="qa-tridente")]
    {
        // Tridente aceita os quatro dele + Inquebrável (clássico,
        // sem Afiação); os quatro só nele (livro já passou acima).
        let especial = matches!(enchant, Enchantment::Lealdade | Enchantment::Empalacao
            | Enchantment::Canalizacao | Enchantment::Correnteza);
        if stack.item == crate::tridente::ITEM_TRIDENTE {
            return especial || enchant == Enchantment::Unbreaking;
        }
        if especial { return false; }
    }
    match enchant.def().target {
        EnchantTarget::Tool => matches!(
            def.tool.map(|t| t.kind),
            Some(ToolKind::Pickaxe | ToolKind::Axe | ToolKind::Shovel | ToolKind::Hoe)
        ),
        EnchantTarget::Weapon => matches!(
            def.tool.map(|t| t.kind),
            Some(ToolKind::Sword | ToolKind::Axe)
        ),
        EnchantTarget::Armor => def.armor.is_some(),
    }
}

/// Item encantável na mesa (ferramenta, arma ou armadura sem
/// encantamento ainda — reencantar é trabalho da bigorna).
pub fn is_enchantable(stack: ItemStack, registry: &ItemRegistry) -> bool {
    stack.enchants.is_empty()
        && ENCHANT_DEFS.iter().any(|d| can_enchant(stack, d.enchant, registry))
}

/// "Encantabilidade" do material (clássico aproximado): entra no nível
/// modificado e decide quão bons os encantamentos podem ser.
pub fn enchantability(stack: ItemStack, registry: &ItemRegistry) -> u32 {
    let Some(def) = registry.get(stack.item) else { return 0 };
    if let Some(armor) = def.armor {
        return match armor.slot {
            ArmorSlot::Helmet | ArmorSlot::Boots => 12,
            _ => 9,
        };
    }
    if stack.item == crate::item::ITEM_GOLDEN_SWORD {
        return 22; // ouro: encantabilidade alta do clássico
    }
    match def.tool.map(|t| t.tier) {
        Some(1) => 15, // madeira
        Some(2) => 5,  // pedra
        Some(3) => 14, // ferro
        Some(4) => 10, // diamante
        _ => 1,
    }
}

/// Poder das estantes ao redor da mesa: anel a 2 blocos de distância
/// (5x5 sem o miolo 3x3), na altura da mesa e uma acima, com ar entre a
/// mesa e a estante. Teto clássico de 15.
pub fn bookshelf_power(world: &World, table: IVec3) -> u32 {
    let mut power = 0u32;
    for dy in 0..=1 {
        for dx in -2i32..=2 {
            for dz in -2i32..=2 {
                if dx.abs() != 2 && dz.abs() != 2 {
                    continue; // só o anel externo
                }
                let pos = IVec3::new(table.x + dx, table.y + dy, table.z + dz);
                if world.get_block(pos) != BOOKSHELF {
                    continue;
                }
                // Precisa de ar entre a mesa e a estante (clássico).
                let gap = IVec3::new(
                    table.x + dx.signum() * (dx.abs() - 1),
                    table.y + dy,
                    table.z + dz.signum() * (dz.abs() - 1),
                );
                if world.get_block(gap).is_air() {
                    power += 1;
                }
            }
        }
    }
    power.min(15)
}

fn hash64(mut h: u64) -> u64 {
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0 | 1;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u32) -> u32 {
        if n == 0 { 0 } else { (self.next() % n as u64) as u32 }
    }
}

/// Uma opção da mesa: requisito de nível para desbloquear, custo em
/// níveis e lápis, e o encantamento principal que a UI mostra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnchantOption {
    pub slot: usize,
    pub requirement: u32,
    pub level_cost: u32,
    pub lapis_cost: u32,
    pub primary: Enchantment,
    pub primary_level: u8,
    /// Conjunto completo que será aplicado (principal + extras sorteados).
    pub result: EnchantSet,
}

/// Nível de um encantamento pelo nível modificado da opção: faixas
/// aproximadas do clássico, orientadas a dados pela tabela.
fn level_for(enchant: Enchantment, modified: u32) -> u8 {
    let max = enchant.def().max_level;
    if max == 1 {
        return 1;
    }
    // Cada nível extra pede ~8 de nível modificado a mais.
    let step = match enchant {
        Enchantment::Efficiency | Enchantment::Sharpness => 8,
        #[cfg(feature="qa-camaras")]
        Enchantment::Densidade | Enchantment::Ruptura | Enchantment::Ventania => 8,
        #[cfg(feature="qa-cidade-ancestral")]
        Enchantment::PassoVelado => 10,
        #[cfg(feature="qa-tridente")]
        Enchantment::Lealdade | Enchantment::Empalacao
        | Enchantment::Canalizacao | Enchantment::Correnteza => 10,
        Enchantment::Protection => 10,
        Enchantment::Unbreaking => 12,
        Enchantment::Fortune => 14,
        Enchantment::SilkTouch => 99,
    };
    let base = enchant.def().min_power;
    if modified < base {
        return 1;
    }
    (1 + (modified - base) / step).min(max as u32) as u8
}

/// As três opções da mesa para este item, determinísticas por
/// (semente do jogador, posição da mesa, item, poder). Sem item
/// encantável, devolve vazio.
/// Níveis exigidos nas três linhas, sem misturar posição da mesa ou
/// ID do item. A semente de encantamento Java é um inteiro com sinal.
/// Isto não seleciona os encantamentos; só define o requisito de XP.
fn table_level_requirements(seed: u64, shelves: u32) -> [u32; 3] {
    const MULT: u64 = 0x5deece66d;
    const MASK: u64 = (1 << 48) - 1;
    let mut state = ((seed as i32 as i64 as u64) ^ MULT) & MASK;
    let mut below = |bound: u32| {
        loop {
            state = state.wrapping_mul(MULT).wrapping_add(11) & MASK;
            let sample = (state >> 17) as u32;
            if bound.is_power_of_two() {
                break ((sample as u64 * bound as u64) >> 31) as u32;
            }
            // Ignora a sobra acima do último múltiplo completo.
            let value = sample % bound;
            if sample - value <= i32::MAX as u32 - (bound - 1) {
                break value;
            }
        }
    };
    let shelves = shelves.min(15);
    std::array::from_fn(|row| {
        let base = 1 + below(8) + shelves / 2 + below(shelves + 1);
        let requirement = match row {
            0 => (base / 3).max(1),
            1 => base * 2 / 3 + 1,
            _ => base.max(2 * shelves),
        };
        if requirement >= row as u32 + 1 { requirement } else { 0 }
    })
}

pub fn enchant_options(
    seed: u64,
    _table: IVec3,
    stack: ItemStack,
    power: u32,
    registry: &ItemRegistry,
) -> Vec<EnchantOption> {
    if !is_enchantable(stack, registry) {
        return Vec::new();
    }
    let power = power.min(15);
    let mut options = Vec::with_capacity(3);
    for (slot, requirement) in table_level_requirements(seed, power).into_iter().enumerate() {
        if requirement == 0 {
            continue;
        }
        let mut rng = Rng(hash64(
            seed ^ (stack.item.0 as u64).wrapping_mul(0x85EB_CA6B)
                ^ (slot as u64).wrapping_mul(0x27D4_EB2F)
                ^ (power as u64).wrapping_mul(0x9FB2_1C65),
        ));
        let modified = requirement + enchantability(stack, registry) / 2 + rng.below(6);
        // Candidatos aplicáveis que cabem no nível modificado.
        let candidates: Vec<&EnchantDef> = ENCHANT_DEFS
            .iter()
            .filter(|d| can_enchant(stack, d.enchant, registry) && modified >= d.min_power)
            .collect();
        let candidates = if candidates.is_empty() {
            ENCHANT_DEFS
                .iter()
                .filter(|d| can_enchant(stack, d.enchant, registry))
                .collect()
        } else {
            candidates
        };
        if candidates.is_empty() {
            continue;
        }
        let pick = |rng: &mut Rng, pool: &[&EnchantDef]| -> Enchantment {
            let total: u32 = pool.iter().map(|d| d.weight).sum();
            let mut roll = rng.below(total.max(1));
            for d in pool {
                if roll < d.weight {
                    return d.enchant;
                }
                roll -= d.weight;
            }
            pool[pool.len() - 1].enchant
        };
        let primary = pick(&mut rng, &candidates);
        let mut result = EnchantSet::new();
        result.set(primary, level_for(primary, modified));
        // Extras: chance clássica de vir mais um (e outro) encantamento,
        // maior nas opções caras. Conflito nunca entra.
        let mut extra_chance = modified / 2;
        while rng.below(50) < extra_chance {
            let pool: Vec<&EnchantDef> = candidates
                .iter()
                .copied()
                .filter(|d| result.level(d.enchant) == 0 && !d.enchant.conflicts(primary))
                .filter(|d| result.iter().all(|(e, _)| !e.conflicts(d.enchant)))
                .collect();
            if pool.is_empty() {
                break;
            }
            let extra = pick(&mut rng, &pool);
            result.set(extra, level_for(extra, modified));
            extra_chance /= 2;
        }
        options.push(EnchantOption {
            slot,
            requirement,
            level_cost: slot as u32 + 1,
            lapis_cost: slot as u32 + 1,
            primary,
            primary_level: result.level(primary),
            result,
        });
    }
    options
}

/// Estado da tela da mesa: item + lápis colocados nela.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EnchantingState {
    pub item: Option<ItemStack>,
    pub lapis: Option<ItemStack>,
}

impl EnchantingState {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        [self.item.take(), self.lapis.take()].into_iter().flatten().collect()
    }
}

/// Aplica a opção escolhida: confere nível/lápis, gasta os dois, encanta
/// o item e gira a semente do jogador. Criativo não gasta nada.
/// Devolve a opção aplicada, ou None se faltou requisito/recurso.
pub fn apply_enchant_option(
    state: &mut EnchantingState,
    option: &EnchantOption,
    experience: &mut Experience,
    enchant_seed: &mut u64,
    creative: bool,
) -> Option<EnchantOption> {
    let mut stack = state.item?;
    if stack.count != 1 || !stack.enchants.is_empty() || option.result.is_empty() {
        return None;
    }
    if !creative {
        if experience.level < option.requirement {
            return None;
        }
        let lapis = state.lapis.filter(|s| s.item == ITEM_LAPIS)?;
        if (lapis.count as u32) < option.lapis_cost {
            return None;
        }
        if !experience.spend_levels(option.level_cost) {
            return None;
        }
        let left = lapis.count - option.lapis_cost as u8;
        state.lapis = if left == 0 { None } else { Some(ItemStack { count: left, ..lapis }) };
    }
    if stack.item == ITEM_BOOK {
        stack.item = ITEM_ENCHANTED_BOOK;
    }
    stack.enchants = option.result;
    state.item = Some(stack);
    *enchant_seed = hash64(*enchant_seed ^ 0xE7C4_2026_1212);
    Some(*option)
}

// ---- bigorna ----

/// Material de reparo do item (clássico): tábua/pedregulho/ferro/
/// diamante/couro conforme o material da ferramenta/armadura.
pub fn repair_material(stack: ItemStack, registry: &ItemRegistry) -> Option<ItemId> {
    use crate::item::*;
    let def = registry.get(stack.item)?;
    // Élitros ocupam o peito, mas não herdam o reparo da armadura.
    if stack.item == ITEM_ELYTRA {
        return Some(ITEM_PHANTOM_MEMBRANE);
    }
    if def.armor.is_some() {
        // Capacete de tartaruga repara com escama (clássico).
        if stack.item == ITEM_TURTLE_HELMET {
            return Some(ITEM_TURTLE_SCUTE);
        }
        return Some(match stack.item {
            ITEM_LEATHER_HELMET | ITEM_LEATHER_CHESTPLATE | ITEM_LEATHER_LEGGINGS
            | ITEM_LEATHER_BOOTS => ITEM_LEATHER,
            ITEM_GOLDEN_HELMET | ITEM_GOLDEN_CHESTPLATE | ITEM_GOLDEN_LEGGINGS
            | ITEM_GOLDEN_BOOTS => ITEM_GOLD_INGOT,
            ITEM_DIAMOND_HELMET | ITEM_DIAMOND_CHESTPLATE | ITEM_DIAMOND_LEGGINGS
            | ITEM_DIAMOND_BOOTS => ITEM_DIAMOND,
            ITEM_NETHERITE_HELMET | ITEM_NETHERITE_CHESTPLATE | ITEM_NETHERITE_LEGGINGS
            | ITEM_NETHERITE_BOOTS => ITEM_NETHERITE_INGOT,
            _ => ITEM_IRON_INGOT,
        });
    }
    if stack.item == ITEM_GOLDEN_SWORD {
        return Some(ITEM_GOLD_INGOT);
    }
    match def.tool.map(|t| t.tier) {
        Some(1) => Some(ITEM_PLANKS),
        Some(2) => Some(ITEM_COBBLESTONE),
        Some(3) => Some(ITEM_IRON_INGOT),
        Some(4) => Some(ITEM_DIAMOND),
        Some(5) => Some(ITEM_NETHERITE_INGOT),
        _ => None,
    }
}

fn max_durability(stack: ItemStack, registry: &ItemRegistry) -> Option<u16> {
    let def = registry.get(stack.item)?;
    def.tool
        .map(|t| t.max_durability)
        .or_else(|| def.armor.map(|a| a.max_durability))
}

/// Um livro armazena a magia, sem exigir a durabilidade de um segundo
/// exemplar. O custo por nível é o custo de livro dos seis encantamentos
/// suportados. Não há penalidade acumulada de trabalhos nesta versão.
fn merge_enchanted_book(
    mut output: ItemStack, book: ItemStack, registry: &ItemRegistry,
) -> Option<(ItemStack, u32)> {
    if output.count != 1 || book.count != 1 || book.enchants.is_empty()
        || book.durability.is_some() || book.shulker_box.is_some() {
        return None;
    }
    if output.item == ITEM_BOOK { return None; }
    let mut cost = 0;
    let mut changed = false;
    for (enchant, level) in book.enchants.iter() {
        let applicable = output.item == ITEM_ENCHANTED_BOOK || match enchant {
            Enchantment::Unbreaking => registry.get(output.item)
                .and_then(|def| def.max_durability()).is_some(),
            Enchantment::Protection => registry.get(output.item)
                .and_then(|def| def.armor).is_some_and(|armor| armor.points > 0),
            _ => can_enchant(output, enchant, registry),
        };
        if !applicable {
            continue;
        }
        if output.enchants.iter().any(|(other, _)| other.conflicts(enchant)) {
            cost += 1;
            continue;
        }
        let current = output.enchants.level(enchant);
        let combined = if current == level {
            (level + 1).min(enchant.def().max_level)
        } else {
            current.max(level)
        };
        if combined == current { continue; }
        output.enchants.set(enchant, combined);
        changed = true;
        let per_level = match enchant {
            Enchantment::Fortune => 2,
            Enchantment::SilkTouch => 4,
            _ => 1,
        };
        cost += u32::from(combined) * per_level;
    }
    #[cfg(feature="qa-mending-native-anvil")]
    {
        use crate::extended_enchant::{ExtendedEnchantments,ExtendedKind};
        if !book.enchants.extended().is_empty(){
            if !crate::save::native_mending_stack_valid(book,registry){return None;}
            let eligible=output.item==ITEM_ENCHANTED_BOOK||registry.get(output.item).and_then(|d|d.max_durability()).is_some();
            if eligible&&output.trim.is_none(){
                let extra=output.enchants.extended();
                if extra.is_empty(){
                    let mut m=ExtendedEnchantments::EMPTY;assert!(m.set(ExtendedKind::Mending,1));
                    output.enchants=output.enchants.restore_extended(m)?;
                    // Java 1.21.1 Mending base anvil cost 4; a book halves it.
                    cost+=2;changed=true;
                }else if extra.get(ExtendedKind::Mending)!=1||extra.levels().count()!=1{return None;}
            }
        }
    }
    changed.then_some((output, cost))
}

/// Resultado previsto da bigorna (o que a UI mostra na saída).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnvilPreview {
    pub output: ItemStack,
    pub level_cost: u32,
    /// Quantos itens do slot direito serão consumidos.
    pub right_consumed: u8,
}

/// Teto clássico de custo: acima disso a bigorna recusa ("caro demais"),
/// exceto no criativo.
pub const ANVIL_MAX_COST: u32 = 39;

/// Prevê reparar/combinar/renomear. `rename` vazio = sem renomear.
/// Regras contidas do clássico:
/// - direita = material: cada um restaura 25% da durabilidade, 1 nível
///   por material consumido (só consome o necessário);
/// - direita = mesmo item: durabilidades somam + 12% de bônus, os
///   encantamentos fundem (igual sobe 1, conflito fica fora), custo
///   pelos encantamentos envolvidos;
/// - direita = livro encantado: aplica só o que é compatível, sem reparar,
///   com custo de livro. Sem uma mudança válida não consome o livro;
/// - renomear custa 1 nível a mais (ou 1 sozinho).
pub fn anvil_preview(
    left: ItemStack,
    right: Option<ItemStack>,
    rename: &str,
    registry: &ItemRegistry,
) -> Option<AnvilPreview> {
    #[cfg(feature="qa-mending-native-anvil")]
    {
        if !left.enchants.extended().is_empty()&&!crate::save::native_mending_stack_valid(left,registry){return None;}
        if let Some(r)=right.filter(|s|!s.enchants.extended().is_empty()){
            // No item/item transfer of extra enchants until its native
            // combine cost and compatibility are explicitly implemented.
            if r.item!=ITEM_ENCHANTED_BOOK||!crate::save::native_mending_stack_valid(r,registry){return None;}
        }
    }
    let def = registry.get(left.item)?;
    let new_name = crate::item::ItemName::new(rename).filter(|&name| {
        if let Some(current) = left.name {
            return name != current;
        }
        // O campo da bigorna recebe letras maiúsculas da UI. Compare
        // também com a forma que ela consegue digitar do nome padrão.
        // A mesma tabela usada na UI já é inicializada na abertura.
        let display = crate::vanilla_data::display_name_or(def.name);
        !name.as_str().eq_ignore_ascii_case(display)
    });
    let mut output = left;
    let mut cost = 0u32;
    let mut right_consumed = 0u8;
    let mut did_something = false;

    if let Some(book) = right.filter(|stack| stack.item == ITEM_ENCHANTED_BOOK) {
        (output, cost) = merge_enchanted_book(left, book, registry)?;
        right_consumed = 1;
        did_something = true;
    } else if let Some(right) = right {
        let max_dur = max_durability(left, registry)?;
        if Some(right.item) == repair_material(left, registry) && right.item != left.item {
            let current = left.durability.unwrap_or(max_dur);
            if current >= max_dur {
                return None; // já está inteiro: material não faz nada
            }
            let per = (max_dur as u32 / 4).max(1);
            let missing = (max_dur - current) as u32;
            let needed = missing.div_ceil(per);
            let used = needed.min(right.count as u32);
            if used == 0 {
                return None;
            }
            output.durability = Some((current as u32 + per * used).min(max_dur as u32) as u16);
            cost += used;
            right_consumed = used as u8;
            did_something = true;
        } else if right.item == left.item {
            // Combinar dois iguais: durabilidade soma + bônus de 12%.
            let left_dur = left.durability.unwrap_or(max_dur) as u32;
            let right_dur = right.durability.unwrap_or(max_dur) as u32;
            let bonus = max_dur as u32 * 12 / 100;
            let combined = (left_dur + right_dur + bonus).min(max_dur as u32);
            let changed_enchants = output.enchants.merge(&right.enchants);
            if combined == left_dur && changed_enchants == 0 && new_name.is_none() {
                return None;
            }
            output.durability = Some(combined as u16);
            cost += 2 + changed_enchants * 2 + right.enchants.total_levels();
            right_consumed = 1;
            did_something = true;
        } else {
            return None;
        }
    }

    if let Some(new_name) = new_name {
        output.name = Some(new_name);
        cost += 1;
        did_something = true;
    }
    if !did_something {
        return None;
    }
    Some(AnvilPreview { output, level_cost: cost.max(1), right_consumed })
}

/// Estado da tela da bigorna: esquerda, direita e o nome digitado.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnvilState {
    pub left: Option<ItemStack>,
    pub right: Option<ItemStack>,
    pub rename: String,
}

impl AnvilState {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn preview(&self, registry: &ItemRegistry) -> Option<AnvilPreview> {
        anvil_preview(self.left?, self.right, &self.rename, registry)
    }
    /// Confirma o trabalho: gasta níveis (criativo não), consome a
    /// direita e devolve o item pronto (a UI põe no cursor). None se
    /// não há trabalho válido ou faltou nível/custo estourou o teto.
    pub fn apply(
        &mut self,
        experience: &mut Experience,
        creative: bool,
        registry: &ItemRegistry,
    ) -> Option<ItemStack> {
        let preview = self.preview(registry)?;
        if !creative {
            if preview.level_cost > ANVIL_MAX_COST {
                return None;
            }
            if !experience.spend_levels(preview.level_cost) {
                return None;
            }
        }
        if let Some(right) = self.right {
            let left_count = right.count.saturating_sub(preview.right_consumed);
            self.right = if left_count == 0 {
                None
            } else {
                Some(ItemStack { count: left_count, ..right })
            };
        }
        self.left = None;
        self.rename.clear();
        Some(preview.output)
    }
    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        self.rename.clear();
        [self.left.take(), self.right.take()].into_iter().flatten().collect()
    }
}

/// Desgaste da bigorna ao usar: 12% de chance de lascar um estágio
/// (clássico); no último estágio, quebra e some. `roll` 0..1 vem da
/// casca. Devolve true se a bigorna quebrou.
pub fn wear_anvil(world: &mut World, pos: IVec3, roll: f32) -> bool {
    let id = world.get_block(pos);
    let Some(damage) = crate::block::anvil_damage(id) else {
        return false;
    };
    if roll >= 0.12 {
        return false;
    }
    if damage >= 2 {
        world.set_block(pos, BlockId::AIR);
        true
    } else {
        world.set_block(pos, BlockId(crate::block::ANVIL.0 + damage as u16 + 1));
        false
    }
}

#[cfg(test)]
mod elytra_repair_tests {
    use super::*;
    use crate::item::{ITEM_ELYTRA,ITEM_PHANTOM_MEMBRANE,ITEM_IRON_INGOT,ITEM_CHORUS_FLOWER};
    use crate::drops::DroppedItem;

    #[test]
    fn bigorna_nao_aceita_ferro_e_gasta_so_membranas_e_niveis_necessarios() {
        let reg=ItemRegistry::new();
        let mut elytra=ItemStack::new(&reg,ITEM_ELYTRA,1);
        elytra.durability=Some(108);
        elytra.enchants.set(Enchantment::Unbreaking,2);
        let iron=ItemStack::new(&reg,ITEM_IRON_INGOT,8);
        assert!(anvil_preview(elytra,Some(iron),"",&reg).is_none());
        let membrane=ItemStack::new(&reg,ITEM_PHANTOM_MEMBRANE,8);
        let mut anvil=AnvilState {left:Some(elytra),right:Some(membrane),rename:String::new()};
        let mut xp=Experience::new();
        let preview=anvil.preview(&reg).unwrap();
        assert_eq!(preview.output.durability,Some(432));
        assert_eq!(preview.level_cost,3);
        assert_eq!(preview.right_consumed,3);
        assert!(anvil.apply(&mut xp,false,&reg).is_none());
        assert_eq!(anvil.left,Some(elytra));
        assert_eq!(anvil.right,Some(membrane));
        xp.add(500);
        let before=xp.level;
        let output=anvil.apply(&mut xp,false,&reg).unwrap();
        assert_eq!(output.enchants,elytra.enchants);
        assert_eq!(output.durability,Some(432));
        assert_eq!(anvil.right.unwrap().count,5);
        assert_eq!(xp.level,before-3);
        assert!(anvil_preview(output,Some(membrane),"",&reg).is_none());
    }

    #[test]
    fn salva_membrana_sem_perder_arquivo_com_flor_do_coro() {
        use crate::{math::IVec3, save::{game_from_bytes,save_version_of,world_to_bytes,
            SAVE_VERSION_CHORUS_FLOWER,SAVE_VERSION_ELYTRA_REPAIR}};
        let reg=ItemRegistry::new();
        let mut world=World::new(61);
        let a=DroppedItem::from_block(ItemStack::new(&reg,ITEM_CHORUS_FLOWER,1),IVec3::new(0,90,0));
        let b=DroppedItem::from_block(ItemStack::new(&reg,ITEM_PHANTOM_MEMBRANE,3),IVec3::new(0,90,1));
        world.set_drop_records(&[a.clone()],&reg).unwrap();
        let before=world_to_bytes(&world);
        assert_eq!(save_version_of(&before),Some(SAVE_VERSION_CHORUS_FLOWER));
        world.set_drop_records(&[a,b],&reg).unwrap();
        let bytes=world_to_bytes(&world);
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_ELYTRA_REPAIR));
        let restored=game_from_bytes(&bytes).unwrap().world;
        assert_eq!(restored.drop_records()[0].stack.item,ITEM_CHORUS_FLOWER);
        assert_eq!(restored.drop_records()[1].stack.item,ITEM_PHANTOM_MEMBRANE);
        assert_eq!(restored.drop_records()[1].stack.count,3);
        assert_eq!(world_to_bytes(&restored),bytes);
    }
}

#[cfg(test)]
mod enchanted_book_tests {
    use super::*;
    use crate::item::{ITEM_IRON_PICKAXE, ITEM_STICK};

    fn book(reg: &ItemRegistry, enchants: &[(Enchantment, u8)]) -> ItemStack {
        let mut book = ItemStack::new(reg, ITEM_ENCHANTED_BOOK, 1);
        for &(enchant, level) in enchants {
            book.enchants.set(enchant, level);
        }
        book
    }

    #[test]
    fn bigorna_transfere_so_o_compativel_e_mantem_o_desgaste() {
        let reg = ItemRegistry::new();
        let mut left = ItemStack::new(&reg, ITEM_IRON_PICKAXE, 1);
        left.durability = Some(4);
        left.enchants.set(Enchantment::Fortune, 3);
        let right = book(&reg, &[
            (Enchantment::Efficiency, 2),
            (Enchantment::SilkTouch, 1),
            (Enchantment::Protection, 2),
        ]);
        let preview = anvil_preview(left, Some(right), "", &reg).unwrap();
        assert_eq!(preview.output.durability, Some(4));
        assert_eq!(preview.output.enchants.level(Enchantment::Efficiency), 2);
        assert_eq!(preview.output.enchants.level(Enchantment::Fortune), 3);
        assert_eq!(preview.output.enchants.level(Enchantment::SilkTouch), 0);
        assert_eq!(preview.output.enchants.level(Enchantment::Protection), 0);
        assert_eq!(preview.level_cost, 3);
        assert_eq!(preview.right_consumed, 1);
        let empty = ItemStack::new(&reg, ITEM_ENCHANTED_BOOK, 1);
        assert_eq!(anvil_preview(left, Some(empty), "", &reg), None);
        let stick = ItemStack::new(&reg, ITEM_STICK, 1);
        assert_eq!(anvil_preview(stick, Some(right), "", &reg), None);
    }

    #[test]
    fn bigorna_combina_dois_livros_e_nao_empilha_livros_identicos() {
        let reg = ItemRegistry::new();
        let one = book(&reg, &[(Enchantment::Sharpness, 1)]);
        assert!(!one.can_merge(&one, &reg));
        let out = anvil_preview(one, Some(one), "", &reg).unwrap();
        assert_eq!(out.output.item, ITEM_ENCHANTED_BOOK);
        assert_eq!(out.output.enchants.level(Enchantment::Sharpness), 2);
        assert_eq!(out.level_cost, 2);
        assert!(out.output.durability.is_none());
    }
}

#[cfg(test)]
mod table_requirements_tests {
    use super::*;
    use crate::item::{ITEM_COBBLESTONE, ITEM_IRON_PICKAXE, ITEM_IRON_SWORD};

    #[test]
    fn mesa_ofertas_xp_por_semente_e_estantes() {
        // Vetores gerados com java.util.Random do JDK, sem arquivos Mojang.
        const ORACLE: [(i32, u32, [u32; 3]); 14] = [
            (0, 0, [2,2,6]), (0, 15, [8,13,30]),
            (1, 0, [2,3,0]), (1, 2, [2,4,4]),
            (-1, 0, [1,0,6]), (-1, 1, [1,2,7]),
            (42, 2, [2,7,5]), (42, 14, [5,19,28]),
            (i32::MIN, 0, [1,3,5]), (i32::MIN, 15, [5,11,30]),
            (i32::MAX, 7, [5,11,15]), (i32::MAX, 15, [8,19,30]),
            (123456789, 10, [5,8,20]), (123456789, 14, [4,11,28]),
        ];
        let registry = ItemRegistry::new();
        let sword = ItemStack::new(&registry, ITEM_IRON_SWORD, 1);
        let pick = ItemStack::new(&registry, ITEM_IRON_PICKAXE, 1);
        let stone = ItemStack::new(&registry, ITEM_COBBLESTONE, 1);
        let a = IVec3::new(0, 42, 0);
        let b = IVec3::new(113, 43, -17);
        for (seed, power, expected) in ORACLE {
            let seed = seed as u32 as u64;
            assert_eq!(table_level_requirements(seed, power), expected);
            let offers = enchant_options(seed, a, sword, power, &registry);
            assert_eq!(offers, enchant_options(seed, b, sword, power, &registry));
            for item in [sword, pick] {
                let mut rows = [0; 3];
                for offer in enchant_options(seed, b, item, power, &registry) {
                    assert_eq!(offer.level_cost, offer.slot as u32 + 1);
                    assert_eq!(offer.lapis_cost, offer.level_cost);
                    rows[offer.slot] = offer.requirement;
                }
                assert_eq!(rows, expected);
            }
            assert!(enchant_options(seed, b, stone, power, &registry).is_empty());
        }
        assert_eq!(table_level_requirements(42, 15), table_level_requirements(42, 80));

        // A linha intermediária vazia não deve baratear nem deslocar a terceira.
        let mut seed = u32::MAX as u64;
        let offers = enchant_options(seed, a, sword, 0, &registry);
        assert_eq!(offers.iter().map(|o| o.slot).collect::<Vec<_>>(), [0, 2]);
        let last = offers.iter().find(|o| o.slot == 2).unwrap();
        let mut station = EnchantingState::new();
        station.item = Some(sword);
        station.lapis = Some(ItemStack::new(&registry, ITEM_LAPIS, 4));
        let mut xp = Experience::default();
        xp.level = 5;
        assert!(apply_enchant_option(&mut station, last, &mut xp, &mut seed, false).is_none());
        assert_eq!(station.item, Some(sword));
        assert_eq!(station.lapis.unwrap().count, 4);
        assert_eq!(seed, u32::MAX as u64);
        xp.level = 6;
        assert!(apply_enchant_option(&mut station, last, &mut xp, &mut seed, false).is_some());
        assert_eq!(xp.level, 3);
        assert_eq!(station.lapis.unwrap().count, 1);
        assert_ne!(seed, u32::MAX as u64);
        println!("ENCHANT_LEVEL_ROWS_OK jdk_cases=14 sparse_rows=1 stable_tables=1 survival_cost=3");
    }

    #[cfg(feature="qa-tridente")]
    #[test]
    fn tridente_encantos_pack_sem_quebrar_save_antigo() {
        // Save antigo: so os seis historicos, posicoes intactas.
        let mut antigo = EnchantSet::new();
        antigo.set(Enchantment::Efficiency, 5);
        antigo.set(Enchantment::Unbreaking, 3);
        antigo.set(Enchantment::Fortune, 3);
        antigo.set(Enchantment::SilkTouch, 1);
        antigo.set(Enchantment::Sharpness, 5);
        antigo.set(Enchantment::Protection, 4);
        let packed = antigo.pack();
        assert_eq!(packed & 0x00FF_FFFF, packed, "base vazou p/ bits altos");
        assert_eq!(EnchantSet::unpack(packed), antigo);
        // Os quatro do tridente no maximo, junto da base: ida e
        // volta exata e nenhum nivel base muda.
        let mut cheio = antigo;
        cheio.set(Enchantment::Lealdade, 3);
        cheio.set(Enchantment::Empalacao, 5);
        cheio.set(Enchantment::Canalizacao, 1);
        cheio.set(Enchantment::Correnteza, 3);
        let volta = EnchantSet::unpack(cheio.pack());
        assert_eq!(volta, cheio);
        assert_eq!(volta.level(Enchantment::Efficiency), 5);
        assert_eq!(volta.level(Enchantment::SilkTouch), 1);
        // Conflitos classicos e alvo restrito ao tridente.
        assert!(Enchantment::Correnteza.conflicts(Enchantment::Lealdade));
        assert!(Enchantment::Canalizacao.conflicts(Enchantment::Correnteza));
        assert!(!Enchantment::Lealdade.conflicts(Enchantment::Empalacao));
        let registry = ItemRegistry::new();
        let tri = ItemStack::new(&registry, crate::tridente::ITEM_TRIDENTE, 1);
        let espada = ItemStack::new(&registry, ITEM_IRON_SWORD, 1);
        for e in [Enchantment::Lealdade, Enchantment::Empalacao,
                  Enchantment::Canalizacao, Enchantment::Correnteza,
                  Enchantment::Unbreaking] {
            assert!(can_enchant(tri, e, &registry), "{e:?} no tridente");
        }
        assert!(!can_enchant(tri, Enchantment::Sharpness, &registry));
        assert!(!can_enchant(espada, Enchantment::Lealdade, &registry));
    }
}

#[cfg(all(test,feature="qa-mending-native-anvil"))]
#[test]
fn mending_native_anvil_cost_preservation_and_unsupported_refusal(){
    use crate::{extended_enchant::{ExtendedEnchantments,ExtendedKind},item::{ITEM_DIAMOND_PICKAXE,ITEM_ENCHANTED_BOOK,ITEM_STONE,ITEM_BOW}};
    let r=ItemRegistry::new();let mut book=ItemStack::new(&r,ITEM_ENCHANTED_BOOK,1);
    let mut set=ExtendedEnchantments::EMPTY;set.set(ExtendedKind::Mending,1);book.enchants.set_extended_fixture(set);
    let mut pick=ItemStack::new(&r,ITEM_DIAMOND_PICKAXE,1);pick.durability=Some(701);pick.enchants.set(Enchantment::Efficiency,3);
    let result=anvil_preview(pick,Some(book),"",&r).unwrap();
    assert_eq!(result.level_cost,2);assert_eq!(result.right_consumed,1);assert_eq!(result.output.durability,pick.durability);
    assert_eq!(result.output.enchants.level(Enchantment::Efficiency),3);assert_eq!(result.output.enchants.extended(),set);
    assert!(anvil_preview(result.output,Some(book),"",&r).is_none()); // no level II
    assert!(anvil_preview(ItemStack::new(&r,ITEM_STONE,1),Some(book),"",&r).is_none());
    let mut bow=ItemStack::new(&r,ITEM_BOW,1);let mut infinity=ExtendedEnchantments::EMPTY;infinity.set(ExtendedKind::Infinity,1);bow.enchants.set_extended_fixture(infinity);
    assert!(anvil_preview(bow,Some(book),"",&r).is_none());
    assert!(anvil_preview(pick,Some(result.output),"",&r).is_none()); // equipment merge not implemented, no silent loss
    println!("MENDING_NATIVE_ANVIL_OK book_cost=2 native_wear=1 legacy_enchant_preserved=1 no_level2=1 unsupported_refused=1");
}
