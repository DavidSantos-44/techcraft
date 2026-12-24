//! Fornalha: fundição com combustível, progresso e XP acumulado.
//!
//! Modelo clássico: cada item leva 10 s para fundir; carvão/carvão
//! vegetal queimam 80 s (8 itens), tronco/tábuas 15 s, graveto 5 s.
//! O XP da fundição fica guardado na fornalha e sai em orbes quando o
//! jogador retira o resultado, como no clássico. Lógica pura: a UI e o
//! mapa posição→fornalha moram na casca/save.

use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_CHARCOAL, ITEM_COAL, ITEM_COBBLESTONE,
    ITEM_COPPER_INGOT, ITEM_COOKED_PORK, ITEM_GLASS, ITEM_GOLD_INGOT, ITEM_IRON_INGOT,
    ITEM_COOKED_CHICKEN, ITEM_RAW_CHICKEN, ITEM_COOKED_BEEF, ITEM_RAW_BEEF, ITEM_COOKED_MUTTON, ITEM_LOG, ITEM_PLANKS, ITEM_RAW_COPPER, ITEM_RAW_GOLD, ITEM_RAW_IRON,
    ITEM_COD, ITEM_COOKED_COD, ITEM_SALMON, ITEM_COOKED_SALMON, ITEM_COOKED_RABBIT, ITEM_RAW_MUTTON, ITEM_RAW_PORK, ITEM_RAW_RABBIT,
    ITEM_SAND, ITEM_SAPLING, ITEM_SMOOTH_STONE, ITEM_STICK, ITEM_STONE,
};

use crate::math::IVec3;

/// Tempo para fundir um item, em segundos.
pub const COOK_SECS: f32 = 10.0;

/// Passo binário exato para o relógio das fornalhas normais. Diminui
/// frequência de atualização e não arredonda energia a cada frame.
pub const FURNACE_STEP_SECS: f32 = 0.125;

#[derive(Clone, Copy, Debug, Default)]
pub struct FurnaceClock {
    pending: f64,
}

impl FurnaceClock {
    /// Retorna quantos passos fixos expiraram neste frame. Um relógio
    /// basta por mundo ativo; a casca zera ao mudar/carregar mundo.
    pub fn advance(&mut self, dt: f32) -> u32 {
        if !dt.is_finite() || dt <= 0.0 {
            return 0;
        }
        self.pending += f64::from(dt.min(0.1));
        let step = f64::from(FURNACE_STEP_SECS);
        let count = ((self.pending + 1e-8) / step).floor() as u32;
        self.pending = (self.pending - f64::from(count) * step).max(0.0);
        count
    }

    pub fn reset(&mut self) {
        self.pending = 0.0;
    }
}


#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmeltRecipe {
    pub output: ItemId,
    /// XP por item fundido (fracionário, acumula na fornalha).
    pub xp: f32,
}

/// Receita de fundição **própria** do item de entrada, se houver.
/// É o fallback sem arquivo vanilla e vence conflito na mescla.
pub fn own_smelt_recipe(input: ItemId) -> Option<SmeltRecipe> {
    let (output, xp) = match input {
        ITEM_RAW_IRON => (ITEM_IRON_INGOT, 0.7),
        ITEM_RAW_COPPER => (ITEM_COPPER_INGOT, 0.7),
        ITEM_RAW_GOLD => (ITEM_GOLD_INGOT, 1.0),
        ITEM_SAND => (ITEM_GLASS, 0.1),
        crate::item::ITEM_CLAY_BALL => (crate::item::ITEM_BRICK,0.3),
        crate::item::ITEM_CLAY => (crate::item::ITEM_TERRACOTTA,0.35),
        crate::item::ITEM_CACTUS => (crate::dye_palette::DyeColor::Green.dye(),1.0),
        ITEM_COBBLESTONE => (ITEM_STONE, 0.1),
        ITEM_STONE => (ITEM_SMOOTH_STONE, 0.1),
        ITEM_LOG | crate::betula::ITEM_LOG => (ITEM_CHARCOAL, 0.15),
        ITEM_RAW_PORK => (ITEM_COOKED_PORK, 0.35),
        ITEM_RAW_CHICKEN => (ITEM_COOKED_CHICKEN, 0.35),
        ITEM_RAW_BEEF => (ITEM_COOKED_BEEF, 0.35),
        crate::item::ITEM_POTATO => (crate::item::ITEM_BAKED_POTATO, 0.35),
        ITEM_RAW_MUTTON => (ITEM_COOKED_MUTTON, 0.35),
        ITEM_COD => (ITEM_COOKED_COD, 0.35),
        ITEM_SALMON => (ITEM_COOKED_SALMON, 0.35),
        ITEM_RAW_RABBIT => (ITEM_COOKED_RABBIT, 0.35),
        crate::item::ITEM_WET_SPONGE => (crate::item::ITEM_SPONGE, 0.1),
        // Detritos antigos -> fragmento de netherita (XP clássico).
        crate::item::ITEM_ANCIENT_DEBRIS => (crate::item::ITEM_NETHERITE_SCRAP, 2.0),
        // Aglomerado de resina funde em tijolo de resina (clássico).
        crate::item::ITEM_RESIN_CLUMP => (crate::item::ITEM_RESIN_BRICK, 0.1),
        // Tronco pálido vira carvão vegetal como os demais troncos.
        crate::item::ITEM_PALE_OAK_LOG => (ITEM_CHARCOAL, 0.15),
        // Bloco de cobre bruto funde no bloco de cobre (clássico).
        crate::cobre::ITEM_BLOCO_BRUTO => (crate::item::ITEM_COPPER_BLOCK, 6.3),
        _ => return None,
    };
    Some(SmeltRecipe { output, xp })
}

/// Receita de fundição de runtime: própria + vanilla convertida
/// dos arquivos do jogador (bake na abertura), própria vencendo
/// conflito. Sem arquivo, é exatamente a tabela própria. Todos os
/// consumidores (fornalha, tech, cinética, UI) passam por aqui.
pub fn smelt_recipe(input: ItemId) -> Option<SmeltRecipe> {
    match crate::vanilla_data::global() {
        Some(data) => data.merged_smelt_recipe(input),
        None => own_smelt_recipe(input),
    }
}

/// Tipo derivado diretamente do bloco que contém o inventário.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FurnaceKind {
    #[default]
    Furnace,
    Smoker,
}

impl FurnaceKind {
    pub fn from_block(block: crate::block::BlockId) -> Option<Self> {
        match block {
            crate::block::FURNACE => Some(Self::Furnace),
            crate::block::SMOKER => Some(Self::Smoker),
            _ => None,
        }
    }

    pub fn recipe(self, input: ItemId) -> Option<SmeltRecipe> {
        match self {
            Self::Furnace => smelt_recipe(input),
            Self::Smoker => match input {
                ITEM_RAW_PORK | ITEM_RAW_CHICKEN | ITEM_RAW_BEEF | ITEM_RAW_MUTTON
                | ITEM_COD | ITEM_SALMON | ITEM_RAW_RABBIT | crate::item::ITEM_POTATO => own_smelt_recipe(input),
                _ => None,
            },
        }
    }
}

/// Tempo de queima do combustível, em segundos (0 = não é combustível).
pub fn fuel_burn_secs(item: ItemId) -> f32 {
    match item {
        ITEM_COAL | ITEM_CHARCOAL => 80.0,
        ITEM_LOG | ITEM_PLANKS | crate::betula::ITEM_LOG | crate::betula::ITEM_PLANKS => 15.0,
        // Madeira pálida queima como a de carvalho.
        crate::item::ITEM_PALE_OAK_LOG | crate::item::ITEM_PALE_OAK_PLANKS
        | crate::item::ITEM_STRIPPED_PALE_OAK_LOG | crate::item::ITEM_PALE_OAK_WOOD
        | crate::item::ITEM_STRIPPED_PALE_OAK_WOOD | crate::item::ITEM_PALE_OAK_STAIRS
        | crate::item::ITEM_PALE_OAK_FENCE | crate::item::ITEM_PALE_OAK_FENCE_GATE
        | crate::item::ITEM_PALE_OAK_DOOR | crate::item::ITEM_PALE_OAK_TRAPDOOR => 15.0,
        crate::item::ITEM_PALE_OAK_SLAB | crate::item::ITEM_PALE_OAK_SIGN => 7.5,
        crate::item::ITEM_PALE_OAK_SAPLING => 5.0,
        ITEM_STICK | ITEM_SAPLING => 5.0,
        // Bambu queima 2,5 s (clássico); andaime/tábuas/
        // mosaico/bloco de bambu como madeira (15 s).
        crate::panda::ITEM_BAMBU => 2.5,
        crate::panda::ITEM_ANDAIME | crate::panda::ITEM_TABUAS
        | crate::panda::ITEM_MOSAICO | crate::panda::ITEM_BLOCO_BAMBU => 15.0,
        _ => 0.0,
    }
}

pub fn is_fuel(item: ItemId) -> bool {
    fuel_burn_secs(item) > 0.0
}

/// Configuração do forno comum. Não é combustível automático para
/// geradores, correias ou máquinas: o recipiente precisa ficar em slot.
pub const LAVA_BUCKET_BURN_SECS: f32 = 100.0 * COOK_SECS;

pub fn furnace_fuel_burn_secs(item: ItemId) -> f32 {
    if item==crate::item::ITEM_BARREL {1.5*COOK_SECS} else if item == crate::item::ITEM_LAVA_BUCKET {
        LAVA_BUCKET_BURN_SECS
    } else {
        fuel_burn_secs(item)
    }
}

pub fn is_furnace_fuel(item: ItemId) -> bool {
    furnace_fuel_burn_secs(item) > 0.0
}

/// Estado de uma fornalha colocada no mundo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FurnaceState {
    pub input: Option<ItemStack>,
    pub fuel: Option<ItemStack>,
    pub output: Option<ItemStack>,
    /// Segundos de queima restantes do combustível atual.
    pub burn_remaining: f32,
    /// Total do combustível atual (para a chama da UI).
    pub burn_total: f32,
    /// Progresso da fundição atual, em segundos (0..COOK_SECS).
    pub cook_progress: f32,
    /// XP acumulado esperando a retirada do resultado.
    pub xp_pending: f32,
}

impl FurnaceState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inventory_slots(&self)->[Option<ItemStack>;3] {
        [self.input,self.fuel,self.output]
    }

    /// Shift-clique do inventário. Receita tem precedência sobre
    /// combustível (tronco na fornalha), e nunca entra pela saída.
    pub fn quick_move_from_inventory(
        &mut self,
        kind: FurnaceKind,
        inventory: &mut crate::item::Inventory,
        slot: usize,
        registry: &ItemRegistry,
    ) -> bool {
        use crate::{item::HOTBAR_SLOTS, storage::shift_transfer};
        let Some(stack) = inventory.slots.get(slot).copied().flatten() else {
            return false;
        };
        let destination = if kind.recipe(stack.item).is_some() {
            &mut self.input
        } else if is_furnace_fuel(stack.item) {
            &mut self.fuel
        } else {
            // Itens que o forno não usa só mudam entre a mochila e a barra.
            let (hotbar, backpack) = inventory.slots.split_at_mut(HOTBAR_SLOTS);
            return if slot < HOTBAR_SLOTS {
                shift_transfer(hotbar, slot, backpack, registry)
            } else {
                shift_transfer(backpack, slot - HOTBAR_SLOTS, hotbar, registry)
            };
        };
        shift_transfer(&mut inventory.slots, slot, std::slice::from_mut(destination), registry)
    }

    /// Comparator: a chama/progresso/XP não são estoque. O denominador
    /// inclui os 3 slots físicos mesmo quando estão vazios.
    pub fn analog_signal(&self,items:&ItemRegistry)->u8 {
        let weight = self.inventory_slots().into_iter().flatten()
            .map(|stack| crate::item::analog_stack_weight(stack, items))
            .sum();
        crate::item::inventory_analog_signal(weight, 3)
    }

    pub fn is_burning(&self) -> bool {
        self.burn_remaining > 0.0
    }

    /// Fração da chama (combustível restante) para a UI.
    pub fn burn_fraction(&self) -> f32 {
        if self.burn_total > 0.0 {
            (self.burn_remaining / self.burn_total).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Fração da seta de progresso para a UI.
    pub fn cook_fraction(&self) -> f32 {
        (self.cook_progress / COOK_SECS).clamp(0.0, 1.0)
    }

    /// Dá para fundir agora? (entrada com receita e saída com espaço)
    fn can_smelt(&self, registry: &ItemRegistry, kind: FurnaceKind) -> Option<SmeltRecipe> {
        let input = self.input?;
        let recipe = kind.recipe(input.item)?;
        match self.output {
            None => Some(recipe),
            Some(out) => {
                if out.item == recipe.output && out.count < registry.max_stack(out.item) {
                    Some(recipe)
                } else {
                    None
                }
            }
        }
    }

    /// Avança a fornalha por `dt` segundos. Devolve quantos itens
    /// terminaram de fundir neste passo.
    pub fn tick(&mut self, dt: f32, registry: &ItemRegistry) -> u32 {
        self.tick_for(FurnaceKind::Furnace, dt, registry)
    }

    /// A UI e o codec mantêm as mesmas unidades. No defumador passam
    /// duas unidades simuladas por segundo real, tanto para cozinhar
    /// quanto para consumir combustível: não ganha autonomia por porção.
    pub fn tick_for(&mut self, kind: FurnaceKind, dt: f32, registry: &ItemRegistry) -> u32 {
        if !dt.is_finite() || dt <= 0.0 {
            return 0;
        }
        let dt = if kind == FurnaceKind::Smoker { dt * 2.0 } else { dt };
        if !dt.is_finite() {
            return 0;
        }
        let mut finished = 0;
        let mut remaining = dt;
        // Laço em fatias: um dt grande (voltar de longe) pode consumir
        // vários combustíveis/itens sem perder nem inventar tempo.
        while remaining > 0.0 {
            let recipe = self.can_smelt(registry, kind);
            if recipe.is_none() {
                // Sem o que fundir: a queima continua até acabar (como no
                // clássico) e o progresso regride ao dobro da velocidade.
                let step = remaining.min(self.burn_remaining.max(0.0));
                self.burn_remaining -= step;
                remaining -= step;
                self.cook_progress = (self.cook_progress - remaining * 2.0).max(0.0);
                if self.burn_remaining <= 0.0 {
                    self.burn_total = 0.0;
                }
                break;
            }
            if self.burn_remaining <= 0.0 {
                // Acende o próximo combustível, se houver.
                match self.fuel {
                    Some(fuel)
                        if is_furnace_fuel(fuel.item) && fuel.count > 0
                            && (fuel.item != crate::item::ITEM_LAVA_BUCKET || fuel.count == 1) =>
                    {
                        self.burn_total = furnace_fuel_burn_secs(fuel.item);
                        self.burn_remaining = self.burn_total;
                        self.fuel = if fuel.item == crate::item::ITEM_LAVA_BUCKET {
                            Some(ItemStack::new(registry, crate::item::ITEM_BUCKET, 1))
                        } else if fuel.count > 1 {
                            Some(ItemStack { count: fuel.count - 1, ..fuel })
                        } else {
                            None
                        };
                    }
                    _ => {
                        // Sem fogo: progresso regride e para por aqui.
                        self.cook_progress = (self.cook_progress - remaining * 2.0).max(0.0);
                        break;
                    }
                }
            }
            let recipe = recipe.expect("can_smelt conferido acima");
            let step = remaining
                .min(self.burn_remaining)
                .min(COOK_SECS - self.cook_progress);
            self.burn_remaining -= step;
            self.cook_progress += step;
            remaining -= step;
            if self.cook_progress >= COOK_SECS {
                self.cook_progress = 0.0;
                // Consome 1 da entrada, produz 1 na saída, guarda o XP.
                if let Some(input) = self.input.as_mut() {
                    input.count -= 1;
                    if input.count == 0 {
                        self.input = None;
                    }
                }
                match self.output.as_mut() {
                    Some(out) => out.count += 1,
                    None => self.output = Some(ItemStack::new(registry, recipe.output, 1)),
                }
                self.xp_pending += recipe.xp;
                finished += 1;
            }
            if self.burn_remaining <= 0.0 {
                self.burn_total = 0.0;
            }
        }
        finished
    }

    /// Retirada manual ou quebra libera todo o saldo, uma vez. A
    /// parte fracionária tem sua chance de arredondar para cima,
    /// em vez de perder XP a cada porção retirada separadamente.
    ///
    /// O save guarda o saldo agregado, não contagens por receita.
    /// Assim receitas misturadas conservam a média, mas não todas as
    /// probabilidades individuais do sorteio por receita do Java.
    pub fn claim_player_xp(&mut self, seed: u64, pos: IVec3, use_counter: &mut u64) -> u32 {
        let xp = f64::from(std::mem::take(&mut self.xp_pending));
        if !xp.is_finite() || xp <= 0.0 {
            return 0;
        }
        let whole = xp.floor();
        let part = xp - whole;
        if part == 0.0 {
            return whole as u32;
        }

        // Contador já persistido pelo jogador, sem custo por tick
        // nem sorteio ao abrir a UI ou retirar apenas combustível.
        let nonce = *use_counter;
        *use_counter = nonce.wrapping_add(1);
        let mut h = seed ^ nonce.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (pos.x as u32 as u64).wrapping_mul(0xD1B5_4A32_D192_ED03)
            ^ (pos.y as u32 as u64).wrapping_mul(0x94D0_49BB_1331_11EB)
            ^ (pos.z as u32 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
        let roll = (h >> 11) as f64 * (1.0 / (1u64 << 53) as f64);
        (whole as u32).saturating_add(u32::from(roll < part))
    }

    /// Tudo que está dentro (quebrar a fornalha dropa o conteúdo).
    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        let mut out = Vec::new();
        for slot in [&mut self.input, &mut self.fuel, &mut self.output] {
            if let Some(stack) = slot.take() {
                out.push(stack);
            }
        }
        self.burn_remaining = 0.0;
        self.burn_total = 0.0;
        self.cook_progress = 0.0;
        out
    }
}
