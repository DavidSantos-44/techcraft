//! Núcleo de survival: modo de jogo, vida/fome, quebra com tempo e
//! ferramenta, dano de queda, morte/respawn. Lógica pura — quem desenha
//! e quem lê o teclado é a casca em `render`.
//!
//! Números no modelo clássico do gênero: vida e fome de 0 a 20,
//! regeneração com fome alta, dano de queda a partir de ~3,5 blocos,
//! tempo de quebra = dureza × 1,5 ÷ velocidade da ferramenta (× 5 se a
//! ferramenta não colhe o bloco).

use crate::alchemy::{EffectKind, EffectSet};
use crate::block::{BlockDef, BlockId};
use crate::enchant::Enchantment;
use crate::experience::Experience;
use crate::item::{Inventory, ItemId, ItemRegistry, ItemStack};
use crate::math::IVec3;
use crate::storage::{ChestState, CHEST_SLOTS};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameMode {
    #[default]
    Survival,
    Creative,
}

impl GameMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Survival => Self::Creative,
            Self::Creative => Self::Survival,
        }
    }
    pub fn is_creative(self) -> bool {
        self == Self::Creative
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "criativo",
        }
    }
}

/// App-selected difficulty policy for starvation damage and hunger
/// debit. Saturation, exhaustion arithmetic and regeneration cadence
/// are unchanged; no policy is stored in the saved survival state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StarvationPolicy { Peaceful, Easy, Normal, Hard }

pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_HUNGER: f32 = 20.0;
const MAX_AIR_SECONDS: f32 = 15.0;
const AIR_RECOVERY_RATE: f32 = 4.0;
const DROWN_INTERVAL_SECONDS: f32 = 1.0;
/// Fome mínima para regenerar vida.
pub const REGEN_HUNGER: f32 = 18.0;
/// Abaixo disso não dá para correr.
pub const SPRINT_HUNGER: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidOffhandStack;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidEnderSlot;

#[derive(Clone, Debug, PartialEq)]
pub struct SurvivalState {
    #[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-death-native"))]
    pub last_death:Option<crate::compass::LastDeath>,
    pub mode: GameMode,
    pub health: f32,
    pub hunger: f32,
    /// Saturação: drena antes da fome aparecer (modelo clássico).
    pub saturation: f32,
    /// Exaustão acumulada por atividade; a cada 4,0 consome saturação/fome.
    pub exhaustion: f32,
    /// Pontos extras da absorção, separados da vida normal.
    absorption: f32,
    pub inventory: Inventory,
    offhand: Option<ItemStack>,
    // Pertence ao jogador, não à dimensão nem a um bloco. Alocado quando usado.
    ender_storage: Option<Box<ChestState>>,
    pub hive_bundles:crate::hive_bundle::HiveBundles,
    /// Armadura vestida: capacete, peitoral, calça, botas.
    pub armor: [Option<ItemStack>; 4],
    pub experience: Experience,
    pub phantom_rest: crate::phantom_rest::RestClock,
    /// Semente das opções da mesa de encantamento (gira a cada uso).
    pub enchant_seed: u64,
    /// Segundos restantes pegando fogo (lava acende; água apaga).
    pub fire_timer: f32,
    /// Segundos de ar. Negativo: sem bolhas, contando para o próximo dano.
    pub air_timer: f32,
    /// Contador persistente de usos: alimenta os sorteios
    /// determinísticos de Inquebrável e comida de risco, sem RNG global.
    pub use_counter: u64,
    /// Efeitos de poção ativos (persistem no save v14 com o tempo restante).
    pub effects: EffectSet,
    #[cfg(feature="experimental-hidden-effects")]
    pub(crate) hidden_effects:Option<Box<crate::hidden_effects::HiddenEffects>>,
    /// Temporizadores internos de regeneração/fome (segundos).
    regen_timer: f64,
    // Independent Peaceful recovery, eligible active elapsed time.
    // Like regen_timer, this phase is deliberately not serialized.
    peaceful_heal_elapsed: f64,
    starve_timer: f32,
    lava_timer: f32,
    burn_timer: f32,
    cactus_cooldown: f32,
    berry_cooldown: f32,
    berry_tick_time:f32,
    berry_tick_motion:crate::math::Vec3,
    suffocation_cooldown: f32,
    campfire_cooldown: f32,
    // Independent transient local magma contact phase; never serialized.
    magma_floor_cooldown: f32,
}

impl Default for SurvivalState {
    fn default() -> Self {
        Self::new()
    }
}

impl SurvivalState {
    pub fn new() -> Self {
        Self {
            #[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-death-native"))]
            last_death:None,
            mode: GameMode::Survival,
            health: MAX_HEALTH,
            hunger: MAX_HUNGER,
            saturation: 5.0,
            exhaustion: 0.0,
            absorption: 0.0,
            inventory: Inventory::new(),
            offhand: None,
            ender_storage: None,
            hive_bundles:Default::default(),
            armor: [None; 4],
            experience: Experience::new(),
            phantom_rest: Default::default(),
            enchant_seed: 0xE7C4_2026_1212,
            fire_timer: 0.0,
            air_timer: MAX_AIR_SECONDS,
            use_counter: 0,
            effects: EffectSet::new(),
            #[cfg(feature="experimental-hidden-effects")]
            hidden_effects:None,
            regen_timer: 0.0,
            peaceful_heal_elapsed: 0.0,
            starve_timer: 0.0,
            lava_timer: 0.0,
            burn_timer: 0.0,
            cactus_cooldown: 0.0,
            berry_cooldown:0.,
            berry_tick_time:0.,
            berry_tick_motion:crate::math::Vec3::ZERO,
            suffocation_cooldown: 0.0,
            campfire_cooldown: 0.0,
            magma_floor_cooldown: 0.0,
        }
    }

    pub fn ender_storage(&self) -> Option<&ChestState> {
        self.ender_storage.as_deref()
    }

    /// A caixa portátil ainda não tem vínculo de propriedade neste recipiente.
    pub fn replace_ender_slot(
        &mut self, slot: usize, next: Option<ItemStack>, items: &ItemRegistry,
    ) -> Result<Option<ItemStack>, InvalidEnderSlot> {
        if slot >= CHEST_SLOTS || next.is_some_and(|stack| !crate::shulker_box::valid_contents(stack, items)) {
            return Err(InvalidEnderSlot);
        }
        if next.is_none() && self.ender_storage.is_none() {
            return Ok(None);
        }
        let chest = self.ender_storage.get_or_insert_with(|| Box::new(ChestState::new()));
        let previous = std::mem::replace(&mut chest.slots[slot], next);
        if next.is_none() && chest.is_empty() {
            self.ender_storage = None;
        }
        Ok(previous)
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0.0
    }

    pub fn can_sprint(&self) -> bool {
        self.mode.is_creative() || self.hunger > SPRINT_HUNGER
    }

    /// Registra esforço (andar, correr, pular, quebrar). A cada 4 pontos
    /// de exaustão, perde 1 de saturação; sem saturação, perde 1 de fome.
    pub fn add_exhaustion(&mut self, amount: f32) {
        self.add_exhaustion_with_policy(amount,StarvationPolicy::Normal);
    }

    pub(crate) fn add_exhaustion_with_policy(&mut self,amount:f32,policy:StarvationPolicy) {
        if self.mode.is_creative() || amount <= 0.0 {
            return;
        }
        self.exhaustion += amount;
        while self.exhaustion >= 4.0 {
            self.exhaustion -= 4.0;
            if self.saturation > 0.0 {
                self.saturation = (self.saturation - 1.0).max(0.0);
            } else if policy!=StarvationPolicy::Peaceful {
                self.hunger = (self.hunger - 1.0).max(0.0);
            }
        }
    }

    /// Locomoção seca: andar/agachar não tem custo, corrida só
    /// contabiliza distância no chão, e o pulo cobra no impulso.
    pub fn record_land_movement(
        &mut self, horizontal: f32, sprinting: bool, on_ground: bool, ground_jump: bool,
    ) {
        self.record_land_movement_with_policy(horizontal,sprinting,on_ground,ground_jump,StarvationPolicy::Normal);
    }

    pub(crate) fn record_land_movement_with_policy(
        &mut self,horizontal:f32,sprinting:bool,on_ground:bool,ground_jump:bool,policy:StarvationPolicy,
    ) {
        if ground_jump {
            self.add_exhaustion_with_policy(if sprinting { 0.2 } else { 0.05 },policy);
        }
        if sprinting && on_ground && horizontal > 0.0 {
            self.add_exhaustion_with_policy(horizontal * 0.1,policy);
        }
    }

    /// Pontos de absorção ainda utilizáveis; efeito removido não deixa escudo.
    pub fn absorption(&self) -> f32 {
        if self.effects.has(EffectKind::Absorption) { self.absorption } else { 0.0 }
    }

    pub(crate) fn restore_absorption(&mut self, amount: f32) -> bool {
        let Some(level) = self.effects.amplifier(EffectKind::Absorption) else { return false; };
        let max = 4.0 * (f32::from(level) + 1.0);
        if !(0.0..=max).contains(&amount) { return false; }
        self.absorption = amount;
        true
    }

    pub fn clear_effects(&mut self) {
        #[cfg(feature="experimental-hidden-effects")]
        {self.hidden_effects=None;}
        self.effects.clear();
        self.absorption = 0.0;
    }

    /// Central application for player potion/beacon effects. Other builds
    /// retain precisely the original EffectSet application.
    pub fn apply_player_effect(&mut self,kind:EffectKind,amplifier:u8,duration:f32){
        #[cfg(feature="experimental-hidden-effects")]
        {
            if let Some(hidden)=self.hidden_effects.as_mut(){
                hidden.retain_matching(&self.effects);
                let handled=hidden.offer(&mut self.effects,kind,amplifier,duration);
                if hidden.is_empty(){self.hidden_effects=None;}
                if handled{return;}
            }else{
                let mut hidden=crate::hidden_effects::HiddenEffects::default();
                if hidden.offer(&mut self.effects,kind,amplifier,duration){
                    self.hidden_effects=Some(Box::new(hidden));return;
                }
            }
        }
        self.effects.apply_java_duration(kind,amplifier,duration);
    }
    fn tick_player_effects(&mut self,dt:f32)->Vec<(EffectKind,u32)>{
        #[cfg(feature="experimental-hidden-effects")]
        if let Some(hidden)=self.hidden_effects.as_mut(){
            hidden.retain_matching(&self.effects);
            let pulses=self.effects.tick_using(dt,|kind|hidden.advance_kind(kind,dt));
            if hidden.is_empty(){self.hidden_effects=None;}
            return pulses;
        }
        self.effects.tick(dt)
    }

    fn grant_golden_apple_absorption(&mut self, amplifier:u8) {
        // Reaplicações repõem até o teto do nível, sem somar escudos.
        let before = self.absorption();
        self.effects.apply(EffectKind::Absorption, amplifier, 120.0);
        if self.effects.amplifier(EffectKind::Absorption)==Some(amplifier) {
            self.absorption = before.max(4.0*(f32::from(amplifier)+1.));
        }
    }

    /// Avança vida/fome por `dt` segundos. Criativo não drena nem morre.
    pub fn tick(&mut self, dt: f32) {
        self.tick_with_starvation(dt,StarvationPolicy::Normal);
    }

    pub(crate) fn tick_with_starvation(&mut self,dt:f32,policy:StarvationPolicy) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        if self.is_dead(){
            self.peaceful_heal_elapsed=0.0;
            return;
        }
        // Efeitos de poção: temporizador corre também no criativo,
        // mas pulso de regeneração/veneno só age no survival. Veneno
        // não derruba abaixo de 1 de vida (clássico).
        let hunger_level = self.effects.amplifier(EffectKind::Hunger);
        for (kind, pulses) in self.tick_player_effects(dt) {
            if kind == EffectKind::Absorption && self.absorption <= 0.0 {
                // Java retira o efeito no primeiro tick após consumir o escudo.
                self.effects.remove(EffectKind::Absorption);
            }
            if self.mode.is_creative() {
                continue;
            }
            match kind {
                EffectKind::Regeneration => {
                    self.health = (self.health + pulses as f32).min(MAX_HEALTH);
                }
                EffectKind::Poison => {
                    if self.health > 1.0 {
                        self.damage(pulses as f32);
                        self.health = self.health.max(1.0);
                    }
                }
                EffectKind::Hunger => {
                    if let Some(level) = hunger_level {
                        self.add_exhaustion_with_policy(0.005 * (f32::from(level) + 1.0) * pulses as f32,policy);
                    }
                }
                EffectKind::Saturation => {
                    // Clássico: cada tick do efeito restaura 1 de
                    // fome e 2 de saturação (nível I), com teto.
                    self.hunger = (self.hunger + pulses as f32).min(MAX_HUNGER);
                    self.saturation = (self.saturation + 2.0 * pulses as f32).min(self.hunger);
                }
                EffectKind::Wither => {
                    // Murcha mata, diferente do veneno (clássico).
                    self.damage(pulses as f32);
                }
                _ => {}
            }
        }
        if !self.effects.has(EffectKind::Absorption) { self.absorption = 0.0; }
        if self.mode.is_creative() || self.is_dead() {
            self.peaceful_heal_elapsed=0.0;
            return;
        }
        // Cura natural da Java: com fome cheia e saturação resta
        // um pulso rápido a cada 10 ticks (0,5 s); com pelo menos 18
        // pontos de fome, o ramo lento continua a cada 80 ticks.
        // Trocar de lento para rápido pode disparar um pulso já
        // vencido, não transformar todo o tempo lento em vários pulsos.
        if self.hunger >= MAX_HUNGER && self.saturation > 0.0 {
            self.regen_timer = self.regen_timer.min(0.5);
        }
        self.regen_timer += f64::from(dt.min(4.0));
        while self.hunger >= REGEN_HUNGER && self.health < MAX_HEALTH {
            let fast = self.hunger >= MAX_HUNGER && self.saturation > 0.0;
            let interval = if fast { 0.5 } else { 4.0 };
            if self.regen_timer + 1e-6 < interval {
                break;
            }
            self.regen_timer = (self.regen_timer - interval).max(0.0);
            let exhaustion = if fast { self.saturation.min(6.0) } else { 6.0 };
            self.health = (self.health + exhaustion / 6.0).min(MAX_HEALTH);
            self.add_exhaustion_with_policy(exhaustion,policy);
        }
        if self.hunger < REGEN_HUNGER || self.health >= MAX_HEALTH {
            self.regen_timer = 0.0;
        }
        // Starvation only: preserve the existing native pulse cadence,
        // damage route and Normal floor. Easy is a pre-damage cutoff;
        // no new fractional-health clamp is introduced. The Peaceful
        // hunger-debit policy is applied at the existing exhaustion sites.
        let eligible=match policy{
            StarvationPolicy::Peaceful=>false,
            StarvationPolicy::Easy=>self.health>10.0,
            StarvationPolicy::Normal=>self.health>1.0,
            StarvationPolicy::Hard=>!self.is_dead(),
        };
        if self.hunger <= 0.0 && eligible {
            self.starve_timer += dt;
            if self.starve_timer >= 4.0 {
                self.starve_timer = 0.0;
                self.damage(1.0);
                if policy==StarvationPolicy::Normal{self.health=self.health.max(1.0);}
            }
        } else {
            self.starve_timer = 0.0;
        }
        // Documented Peaceful independent recovery rate, using the
        // ordinary active elapsed-time owner, not Java player-age phase.
        // Food regeneration and its exhaustion above remain independent.
        if policy==StarvationPolicy::Peaceful && !self.is_dead() && self.health<MAX_HEALTH{
            self.peaceful_heal_elapsed+=f64::from(dt.min(4.0));
            while self.peaceful_heal_elapsed+1e-6>=1.0 && self.health<MAX_HEALTH{
                self.peaceful_heal_elapsed=(self.peaceful_heal_elapsed-1.0).max(0.0);
                self.health=(self.health+1.0).min(MAX_HEALTH);
            }
        }else{
            self.peaceful_heal_elapsed=0.0;
        }
        if self.health>=MAX_HEALTH{self.peaceful_heal_elapsed=0.0;}
    }

    /// Dano direto. Devolve true se morreu com esse dano.
    /// Totem da imortalidade na mão principal ou secundária salva
    /// da morte uma vez (clássico): consome o totem, volta a 1 de
    /// vida, limpa os efeitos e ganha regeneração II (45 s),
    /// absorção II (5 s) e resistência ao fogo (40 s).
    pub fn damage(&mut self, amount: f32) -> bool {
        if self.mode.is_creative() || amount <= 0.0 || self.is_dead() {
            return false;
        }
        let absorbed = self.absorption().min(amount);
        if absorbed > 0.0 { self.absorption -= absorbed; }
        self.health -= amount - absorbed;
        if self.is_dead() && self.try_totem() {
            return false;
        }
        self.is_dead()
    }

    /// Consome um totem da mão (principal primeiro, depois a
    /// secundária) e restaura o jogador. False se não há totem.
    pub fn try_totem(&mut self) -> bool {
        let slot = self.inventory.selected;
        let in_main = self.inventory.slots.get(slot)
            .and_then(|s| *s)
            .is_some_and(|s| s.item == crate::item::ITEM_TOTEM && s.count > 0);
        if in_main {
            self.inventory.consume_from(slot, 1);
        } else if self.offhand().is_some_and(|s| s.item == crate::item::ITEM_TOTEM && s.count > 0) {
            let mut stack = self.offhand().unwrap();
            stack.count -= 1;
            let next = if stack.count == 0 { None } else { Some(stack) };
            // Sem registro à mão aqui: troca direta no slot interno.
            *self.offhand_slot_mut() = next;
        } else {
            return false;
        }
        self.health = 1.0;
        for kind in crate::alchemy::EffectKind::ALL {
            self.effects.remove(kind);
        }
        self.absorption = 0.0;
        self.effects.apply(crate::alchemy::EffectKind::Regeneration, 1, 45.0);
        self.effects.apply(crate::alchemy::EffectKind::Absorption, 1, 5.0);
        self.absorption = 8.0;
        self.effects.apply(crate::alchemy::EffectKind::FireResistance, 0, 40.0);
        true
    }

    /// Pontos de armadura vestidos (0..20).
    pub fn armor_points(&self, registry: &ItemRegistry) -> u32 {
        self.armor
            .iter()
            .flatten()
            .filter_map(|s| registry.get(s.item).and_then(|d| d.armor))
            .map(|a| a.points as u32)
            .sum()
    }

    /// Robustez total das peças vestidas (diamante 2/peça,
    /// netherita 3/peça).
    pub fn armor_toughness(&self, registry: &ItemRegistry) -> f32 {
        self.armor
            .iter()
            .flatten()
            .filter_map(|s| registry.get(s.item).and_then(|d| d.armor))
            .map(|a| a.toughness)
            .sum()
    }

    /// Fração do dano que passa pela armadura + Proteção, para um
    /// golpe de `amount`. Fórmula clássica: a redução efetiva é
    /// min(20, max(pontos/5, pontos - dano/(2+robustez/4)))/25 —
    /// golpe pequeno corta 4%/ponto (teto 80%), golpe grande fura
    /// armadura sem robustez. Proteção soma EPF (teto 20) cortando
    /// até 80% do que sobrou.
    pub fn damage_factor_for(&self, amount: f32, registry: &ItemRegistry) -> f32 {
        let points = self.armor_points(registry) as f32;
        let toughness = self.armor_toughness(registry);
        let effective = (points / 5.0)
            .max(points - amount.max(0.0) / (2.0 + toughness / 4.0))
            .min(20.0)
            .max(0.0);
        (1.0 - effective / 25.0) * self.protection_factor() * self.effects.resistance_factor()
    }

    pub fn damage_factor(&self, registry: &ItemRegistry) -> f32 {
        self.damage_factor_for(0.0, registry)
    }

    fn protection_factor(&self) -> f32 {
        let epf: u32 = self
            .armor
            .iter()
            .flatten()
            .map(|s| s.enchants.level(Enchantment::Protection) as u32)
            .sum::<u32>()
            .min(20);
        1.0 - epf as f32 * 0.04
    }

    /// Dano que armadura/Proteção reduzem (mob, lava, fogo — queda não).
    /// Gasta durabilidade das peças vestidas (Inquebrável pode poupar).
    /// Devolve (dano aplicado, morreu?).
    pub fn damage_reduced(&mut self, amount: f32, registry: &ItemRegistry) -> (f32, bool) {
        if self.mode.is_creative() || amount <= 0.0 || self.is_dead() {
            return (0.0, false);
        }
        let applied = amount * self.damage_factor_for(amount, registry);
        self.wear_armor(amount, registry);
        let died = self.damage(applied);
        (applied, died)
    }

    /// Positive, already accepted direct arrow damage. Java 1.21.1
    /// equipment damage is int(max(1, raw/4)); preserve the legacy
    /// reduction/Unbreaking implementation and all other sources.
    pub(crate) fn damage_reduced_direct_arrow(&mut self, amount:f32, registry:&ItemRegistry)->(f32,bool){
        if self.mode.is_creative()||!amount.is_finite()||amount<=0.||self.is_dead(){return (0.,false);}
        let applied=amount*self.damage_factor_for(amount,registry);
        self.wear_armor_points((amount/4.).max(1.) as u16);
        let died=self.damage(applied);
        (applied,died)
    }

    /// Gasta durabilidade da armadura por um golpe recebido.
    pub fn wear_armor(&mut self, amount: f32, _registry: &ItemRegistry) {
        if self.mode.is_creative() || amount <= 0.0 {
            return;
        }
        // Clássico aproximado: 1 de durabilidade a cada 4 de dano.
        let wear = (amount / 4.0).floor() as u16;
        self.wear_armor_points(wear);
    }
    fn wear_armor_points(&mut self, wear:u16){
        if wear == 0 {
            return;
        }
        for slot in self.armor.iter_mut() {
            let Some(stack) = slot.as_mut() else { continue };
            // Élitros só gastam planando e param em 1 (não somem).
            if stack.item == crate::item::ITEM_ELYTRA {
                continue;
            }
            if unbreaking_spares(stack.enchants.level(Enchantment::Unbreaking), self.use_counter) {
                self.use_counter += 1;
                continue;
            }
            self.use_counter += 1;
            match stack.durability {
                Some(d) if d > wear => stack.durability = Some(d - wear),
                _ => *slot = None,
            }
        }
    }

    /// Veste a armadura da mão, trocando com a peça atual do slot.
    /// Devolve true se vestiu (a peça antiga volta para a mão).
    pub fn equip_held_armor(&mut self, registry: &ItemRegistry) -> bool {
        let slot = self.inventory.selected;
        let Some(held) = self.inventory.slots[slot] else { return false };
        let Some(armor) = registry.get(held.item).and_then(|d| d.armor) else {
            return false;
        };
        let idx = armor.slot as usize;
        self.inventory.slots[slot] = self.armor[idx].take();
        self.armor[idx] = Some(held);
        true
    }

    /// Ambiente por frame: lava machuca e acende, fogo queima por
    /// tempo, água apaga e enche o ar, cabeça submersa gasta ar e
    /// afoga. Devolve o dano aplicado neste passo (para a casca avisar).
    /// Amostra a locomoção física em ticks de 50 ms; cooldown local
    /// compartilha a aproximação de invulnerabilidade usada pelo cacto.
    pub fn tick_sweet_berry(&mut self,age:Option<u8>,moved:crate::math::Vec3,dt:f32,items:&ItemRegistry)->f32{
        if self.mode.is_creative()||self.is_dead()||!dt.is_finite()||dt<=0.{return 0.}
        let dt=dt.min(0.05);self.berry_cooldown=(self.berry_cooldown-dt).max(0.);
        if age.is_none_or(|a|a==0){self.berry_tick_time=0.;self.berry_tick_motion=crate::math::Vec3::ZERO;return 0.}
        self.berry_tick_time+=dt;self.berry_tick_motion=self.berry_tick_motion+moved;
        if self.berry_tick_time+0.000001<0.05{return 0.}
        self.berry_tick_time=(self.berry_tick_time-0.05).max(0.);
        let motion=std::mem::replace(&mut self.berry_tick_motion,crate::math::Vec3::ZERO);
        if self.berry_cooldown<=0.000001&&crate::sweet_berry::movement_hurts(age,motion){
            self.berry_cooldown=0.5;return self.damage_reduced(1.,items).0
        }
        0.
    }

    pub fn tick_environment(
        &mut self,
        dt: f32,
        in_water: bool,
        head_in_water: bool,
        in_lava: bool,
        registry: &ItemRegistry,
    ) -> f32 {
        self.tick_environment_rain(dt, in_water, head_in_water, in_lava, false, false, registry)
    }

    /// Como `tick_environment`, com chuva no jogador exposto: apaga o
    /// fogo igual à água (neve não apaga — quem chama só passa chuva).
    #[allow(clippy::too_many_arguments)]
    pub fn tick_environment_rain(
        &mut self,
        dt: f32,
        in_water: bool,
        head_in_water: bool,
        in_lava: bool,
        raining_on_player: bool,
        touching_cactus: bool,
        registry: &ItemRegistry,
    ) -> f32 {
        if self.mode.is_creative() || self.is_dead() || dt <= 0.0 {
            return 0.0;
        }
        let mut applied = 0.0;
        let fire_resistant = self.effects.has(EffectKind::FireResistance);
        if in_water || raining_on_player || fire_resistant {
            self.fire_timer = 0.0;
        }
        if in_lava && !fire_resistant {
            // Lava: 4 de dano a cada 0,5 s e acende por 15 s (clássico).
            self.fire_timer = 15.0;
            self.lava_timer += dt;
            while self.lava_timer >= 0.5 {
                self.lava_timer -= 0.5;
                applied += self.damage_reduced(4.0, registry).0;
            }
        } else {
            self.lava_timer = 0.0;
            if self.fire_timer > 0.0 {
                self.fire_timer = (self.fire_timer - dt).max(0.0);
                self.burn_timer += dt;
                while self.burn_timer >= 1.0 {
                    self.burn_timer -= 1.0;
                    applied += self.damage_reduced(1.0, registry).0;
                }
            } else {
                self.burn_timer = 0.0;
            }
        }
        // Primeiro contato fere na hora; afastar e reencostar não
        // cancela a janela local entre danos.
        self.cactus_cooldown = (self.cactus_cooldown - dt).max(0.0);
        if touching_cactus && self.cactus_cooldown <= 0.000_001 {
            self.cactus_cooldown = 0.5;
            applied += self.damage_reduced(1.0, registry).0;
        }
        // Capacete de tartaruga: fora d'água renova a respiração
        // aquática de 10 s (dentro, o efeito conta até acabar).
        crate::tartaruga::helmet_breath(self, head_in_water);
        if head_in_water && !in_lava {
            // A poção impede perder ar, mas não recupera bolhas sem emergir.
            if !self.effects.has(EffectKind::WaterBreathing) && !self.effects.has(EffectKind::ConduitPower) {
                self.air_timer -= dt;
                // f32 persistido: tolera até 0,5 ms de erro acumulado,
                // nunca um tick extra e nunca uma bolha criada pelo dano.
                let epsilon = dt.min(0.005) * 0.1;
                if self.air_timer.abs() <= epsilon {
                    self.air_timer = 0.0;
                }
                while self.air_timer <= -DROWN_INTERVAL_SECONDS + epsilon && !self.is_dead() {
                    self.air_timer = (self.air_timer + DROWN_INTERVAL_SECONDS).min(0.0);
                    applied += 2.0;
                    self.damage(2.0);
                }
            }
        } else if self.air_timer < MAX_AIR_SECONDS {
            self.air_timer = (self.air_timer + dt * AIR_RECOVERY_RATE).min(MAX_AIR_SECONDS);
        }
        applied
    }

    /// Parede na altura dos olhos: um ponto no contato, no máximo a
    /// cada 0,5 s. Ignora armadura base e não causa desgaste.
    pub fn tick_suffocation(
        &mut self, world: &crate::world::World, player: &crate::physics::Player, dt: f32,
    ) -> f32 {
        if self.mode.is_creative() || self.is_dead() || !dt.is_finite() || dt <= 0.0 {
            return 0.0;
        }
        self.suffocation_cooldown = (self.suffocation_cooldown - dt.min(0.1)).max(0.0);
        if self.suffocation_cooldown > 1e-6 || !player.eyes_inside_wall(world) {
            return 0.0;
        }
        self.suffocation_cooldown = 0.5;
        let applied = self.protection_factor() * self.effects.resistance_factor();
        self.damage(applied);
        applied
    }

    /// Contato direto com a fogueira é um golpe próprio: passa pelas
    /// reduções de dano existentes, não inicia ou estende fogo no corpo.
    pub fn tick_campfire_contact(&mut self, world: &crate::world::World,
                                 body: crate::math::Aabb, dt: f32, registry: &ItemRegistry) -> f32 {
        if self.mode.is_creative() || self.is_dead() || !dt.is_finite() || dt <= 0.0 {
            return 0.0;
        }
        self.campfire_cooldown = (self.campfire_cooldown - dt.min(0.1)).max(0.0);
        if self.campfire_cooldown > 0.000_001
            || self.effects.has(EffectKind::FireResistance)
            || !crate::campfire::touches_lit_top(world, body) {
            return 0.0;
        }
        self.campfire_cooldown = 0.5;
        self.damage_reduced(1.0, registry).0
    }

    /// Narrow ordinary centered dry full-block contact. The local
    /// first eligible pulse is immediate, then one HP per .5 active
    /// seconds at native 20 Hz; no Java tick-phase or armor claim.
    pub(crate) fn tick_magma_floor(&mut self,world:&crate::world::World,
        player:&crate::physics::Player,dt:f32,normal:bool)->f32{
        if !dt.is_finite()||dt<=0.0{return 0.0;}
        if self.is_dead(){self.magma_floor_cooldown=0.0;return 0.0;}
        self.magma_floor_cooldown=(self.magma_floor_cooldown-dt.min(0.1)).max(0.0);
        if self.magma_floor_cooldown>0.000001||!normal||self.mode!=GameMode::Survival
            ||!self.health.is_finite()||self.armor.iter().any(Option::is_some)
            ||self.absorption!=0.0||self.effects.has(EffectKind::Absorption)
            ||self.effects.has(EffectKind::Resistance)||self.effects.has(EffectKind::FireResistance)
            ||!player.on_ground||player.sneaking||player.seated||player.flying||player.gliding
            ||player.on_ladder||player.on_scaffold||player.in_water||player.head_in_water||player.in_lava{
            return 0.0;
        }
        // Native Player::aabb has min.y exactly pos.y. Reject the
        // ordinary non-magma support before constructing full body bounds.
        let p=player.pos;let top=p.y;
        if ![p.x,p.y,p.z].iter().all(|v|v.is_finite())
            ||!(-30_000_000.0..=30_000_000.0).contains(&p.x)||!(-30_000_000.0..=30_000_000.0).contains(&p.z)
            ||top<1.0||top>crate::chunk::WORLD_HEIGHT as f32||top.fract()!=0.0{return 0.0;}
        let support=crate::math::IVec3::new(p.x.floor() as i32,top as i32-1,p.z.floor() as i32);
        if !world.is_resident(support)||world.get_block(support)!=crate::block::MAGMA
            ||world.collision_top(support)!=Some(top){return 0.0;}
        let b=player.aabb();
        if ![b.min.x,b.min.y,b.min.z,b.max.x,b.max.y,b.max.z].iter().all(|v|v.is_finite())
            ||!(b.min.x>support.x as f32&&b.min.x<b.max.x&&b.max.x<support.x as f32+1.
            &&b.min.z>support.z as f32&&b.min.z<b.max.z&&b.max.z<support.z as f32+1.){
            return 0.0;
        }
        self.magma_floor_cooldown=0.5;
        self.damage(1.0);
        1.0
    }

    /// Elegibilidade do consumo normal no Survival. A maçã dourada
    /// e a fruta do coro preservam o uso com fome cheia.
    pub fn can_eat_selected(&self, registry: &ItemRegistry) -> bool {
        if self.mode.is_creative() || self.is_dead() {
            return false;
        }
        let Some(stack) = self.inventory.slots.get(self.inventory.selected).copied().flatten() else {
            return false;
        };
        stack.count > 0
            // Mel usa somente a rota de gole, com recipiente e remoção de veneno.
            && stack.item != crate::item::ITEM_HONEY_BOTTLE
            && registry.get(stack.item).is_some_and(|d| d.food.is_some())
            && (self.hunger < MAX_HUNGER || (matches!(stack.item, crate::item::ITEM_GOLDEN_APPLE | crate::item::ITEM_ENCHANTED_GOLDEN_APPLE | crate::item::ITEM_CHORUS_FRUIT) || crate::vela_corda::is_stew_item(stack.item)))
            && (registry.food_remainder(stack.item).is_none() || stack.count == 1)
    }

    /// Aplica o consumo já confirmado. A cadência e a interrupção
    /// pelo botão são responsabilidade de `eating::EatingUse`.
    pub fn eat_selected(&mut self, registry: &ItemRegistry) -> bool {
        if !self.can_eat_selected(registry) {
            return false;
        }
        let Some(stack) = self.inventory.held() else { return false };
        let Some(food) = registry.get(stack.item).and_then(|d| d.food) else { return false };
        let slot = self.inventory.selected;
        if let Some(container) = registry.food_remainder(stack.item) {
            // Encaixa na mesma vaga do ensopado, até com 36 slots cheios.
            self.inventory.slots[slot] = Some(ItemStack::new(registry, container, 1));
        } else if !self.inventory.consume_from(slot, 1) {
            return false;
        }
        self.hunger = (self.hunger + food.hunger as f32).min(MAX_HUNGER);
        self.saturation = (self.saturation + food.saturation).min(self.hunger);
        // Java 1.21.1: regeneração II por 100 ticks, absorção I por 2400.
        if stack.item == crate::item::ITEM_GOLDEN_APPLE {
            self.apply_player_effect(EffectKind::Regeneration,1,5.0);
            self.grant_golden_apple_absorption(0);
        }
        if stack.item == crate::item::ITEM_ENCHANTED_GOLDEN_APPLE {
            self.apply_player_effect(EffectKind::Regeneration,1,20.);
            self.apply_player_effect(EffectKind::Resistance,0,300.);
            self.apply_player_effect(EffectKind::FireResistance,0,300.);
            self.grant_golden_apple_absorption(3);
        }
        // Ensopado suspeito: efeito clássico da flor (oculto no
        // nome), duração clássica; a tigela volta pelo
        // `food_remainder` acima.
        if let Some((efeito, duracao)) = crate::vela_corda::stew_effect(stack.item) {
            self.apply_player_effect(efeito, 0, duracao);
        }
        if stack.item == crate::item::ITEM_EYEBLOSSOM_STEW {
            // Ensopado de flor-olho (item próprio 2324, união no
            // merge: o genérico da vela/corda segue sem efeito e
            // as variantes por flor seguem acima): náusea por
            // 7 s, da flor fechada. O de flor aberta daria
            // cegueira, que o sistema de efeitos ainda não tem
            // (limitação declarada no jardim_palido).
            self.effects.apply(EffectKind::Nausea, 0, 7.0);
        }
        if stack.item == crate::item::ITEM_SPIDER_EYE {
            // Java 1.21.1: veneno I por 100 ticks, chance 100%.
            self.effects.apply_java_periodic(EffectKind::Poison, 0, 100);
        }
        // Baiacu: três efeitos garantidos. Veneno II usa período Java de
        // 12 ticks; a duração de 1200 é divisível, pulso no primeiro tick.
        if stack.item == crate::item::ITEM_PUFFERFISH {
            self.effects.apply_java_periodic(EffectKind::Poison, 1, 1200);
            self.effects.apply(EffectKind::Hunger, 2, 15.0);
            self.effects.apply(EffectKind::Nausea, 0, 15.0);
        }
        // Java 1.21.1: frango cru 30%, carne podre 80%, ambos
        // com Fome I por 600 ticks. Só sortear após consumo confirmado.
        let status_chance = match stack.item {
            crate::item::ITEM_RAW_CHICKEN => 30,
            crate::item::ITEM_ROTTEN_FLESH => 80,
            crate::item::ITEM_POISONOUS_POTATO => 60,
            _ => 0,
        };
        if status_chance != 0 {
            // Aleatoriedade determinística por uso, com sal separado
            // de ferramentas/armaduras; o contador já é salvo.
            let mut bits = self.enchant_seed
                ^ self.use_counter.wrapping_add(0x46A8_315D_A1D3_8AE7)
                ^ u64::from(stack.item.0).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            self.use_counter = self.use_counter.wrapping_add(1);
            bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            bits ^= bits >> 31;
            if (bits % 100) < status_chance {
                if stack.item==crate::item::ITEM_POISONOUS_POTATO{
                    self.effects.apply_java_periodic(EffectKind::Poison,0,100);
                }else{self.effects.apply(EffectKind::Hunger, 0, 30.0);}
            }
        }
        true
    }

    pub fn offhand(&self) -> Option<ItemStack> {
        self.offhand
    }

    pub fn set_offhand(
        &mut self, stack: Option<ItemStack>, registry: &ItemRegistry,
    ) -> Result<(), InvalidOffhandStack> {
        if stack.is_some_and(|stack| !crate::item::persistable_stack(stack, registry)) {
            return Err(InvalidOffhandStack);
        }
        self.offhand = stack;
        Ok(())
    }

    /// O slot já existe: troca completa mesmo sem espaço na mochila.
    pub fn swap_offhand(&mut self, registry: &ItemRegistry) -> bool {
        let Some(main) = self.inventory.slots.get_mut(self.inventory.selected) else { return false; };
        if main.is_some_and(|stack| !crate::item::persistable_stack(stack, registry))
            || (main.is_none() && self.offhand.is_none())
        {
            return false;
        }
        std::mem::swap(main, &mut self.offhand);
        true
    }

    /// Só a lógica de desgaste do escudo escreve por esta referência.
    pub(crate) fn offhand_slot_mut(&mut self) -> &mut Option<ItemStack> {
        &mut self.offhand
    }

    /// Morte: devolve tudo que cai no chão e restaura vida/fome para o
    /// respawn (quem teleporta o jogador é a casca).
    pub fn die_and_respawn(&mut self) -> Vec<ItemStack> {
        let mut drops = self.inventory.take_all();
        if let Some(stack) = self.offhand.take() {
            drops.push(stack);
        }
        for piece in self.armor.iter_mut() {
            if let Some(stack) = piece.take() {
                drops.push(stack);
            }
        }
        self.fire_timer = 0.0;
        self.air_timer = MAX_AIR_SECONDS;
        self.health = MAX_HEALTH;
        self.hunger = MAX_HUNGER;
        self.saturation = 5.0;
        self.exhaustion = 0.0;
        self.regen_timer = 0.0;
        self.peaceful_heal_elapsed=0.0;
        self.starve_timer = 0.0;
        self.suffocation_cooldown = 0.0;
        self.magma_floor_cooldown = 0.0;
        self.clear_effects();
        drops
    }
}

/// Dano de queda pela distância caída (modelo clássico: até ~3,5 blocos
/// não machuca; depois, 1 por bloco extra, arredondando).
pub fn fall_damage(distance: f32) -> f32 {
    if distance <= 3.5 {
        0.0
    } else {
        (distance - 3.5).ceil()
    }
}

/// A ferramenta na mão colhe este bloco (drop cai)?
pub fn can_harvest(def: &BlockDef, held: Option<ItemStack>, registry: &ItemRegistry) -> bool {
    if def.min_tool_tier == 0 {
        return true;
    }
    let Some(stack) = held else { return false };
    let Some(tool) = registry.get(stack.item).and_then(|d| d.tool) else {
        return false;
    };
    Some(tool.kind) == def.preferred_tool && tool.tier >= def.min_tool_tier
}

/// Tempo para quebrar o bloco com o item na mão, em segundos.
/// `None` = inquebrável no survival (bedrock/água/lava).
pub fn break_time(
    def: &BlockDef,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
    mode: GameMode,
) -> Option<f32> {
    break_time_haste(def, held, registry, mode, 1.0)
}

/// Tempo de quebra com o multiplicador de pressa do farol.
pub fn break_time_haste(
    def: &BlockDef,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
    mode: GameMode,
    mining_multiplier: f32,
) -> Option<f32> {
    if mode.is_creative() {
        return Some(0.0);
    }
    if !def.breakable || def.hardness < 0.0 {
        return None;
    }
    if def.hardness == 0.0 {
        return Some(0.0);
    }
    let tool = held.and_then(|s| registry.get(s.item)).and_then(|d| d.tool);
    let right_tool = tool.map(|t| Some(t.kind) == def.preferred_tool).unwrap_or(false);
    if can_harvest(def, held, registry) {
        let mut speed = if right_tool { tool.map(|t| t.speed).unwrap_or(1.0) } else { 1.0 };
        // Eficiência: soma nível² + 1 à velocidade (clássico).
        if right_tool {
            let eff = held.map(|s| s.enchants.level(Enchantment::Efficiency)).unwrap_or(0);
            if eff > 0 {
                speed += (eff as f32) * (eff as f32) + 1.0;
            }
        }
        Some(def.hardness * 1.5 / (speed * mining_multiplier.max(0.1)))
    } else {
        // Sem a ferramenta certa quebra devagar e sem drop (pedra na
        // mão); pressa acelera mesmo assim, como no clássico.
        Some(def.hardness * 5.0 / mining_multiplier.max(0.1))
    }
}

/// Multiplicador da Fortuna (clássico aproximado): 1..nível+1 com
/// pesos decrescentes, determinístico pela posição.
pub fn fortune_multiplier(pos: IVec3, level: u8) -> u8 {
    if level == 0 {
        return 1;
    }
    let mut h = (pos.x as i64 as u64).wrapping_mul(0xF027_2026)
        ^ (pos.y as i64 as u64).wrapping_mul(0x9E37_79B9)
        ^ (pos.z as i64 as u64).wrapping_mul(0xC2B2_AE3D)
        ^ (level as u64).wrapping_mul(0x1656_6679);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    // Rolagem 0..99: Fortuna III dobra ~35%, triplica ~20%, quadruplica ~10%.
    let roll = (h % 100) as u32;
    let mut mult = 1u8;
    let mut threshold = 100u32;
    for extra in 1..=level {
        threshold = threshold * 2 / 3;
        if roll < threshold {
            mult = extra + 1;
        }
    }
    mult
}

/// Itens cujo drop a Fortuna multiplica (gemas e materiais de minério).
fn fortune_applies(item: ItemId) -> bool {
    use crate::item::*;
    matches!(
        item,
        ITEM_COAL | ITEM_DIAMOND | ITEM_EMERALD | ITEM_LAPIS | ITEM_REDSTONE | ITEM_RAW_COPPER
        | ITEM_SEEDS | ITEM_QUARTZ | ITEM_GLOWSTONE_DUST | ITEM_AMETHYST_SHARD
    )
}

/// Drop de quebrar o bloco na posição, se a ferramenta colhe.
/// Quantidade variável sorteia por hash da posição (determinístico:
/// recarregar o mundo não muda o que aquele bloco daria).
pub fn block_drop(
    def: &BlockDef,
    pos: IVec3,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
) -> Option<ItemStack> {
    block_drop_id(BlockId::AIR, def, pos, held, registry)
}

/// Igual a `block_drop`, mas sabendo qual bloco é: Toque Suave dropa o
/// bloco em si (pedra, grama, minério, vidro, folhas...), Fortuna
/// multiplica drop de gema/material.
pub fn block_drop_id(
    id: BlockId,
    def: &BlockDef,
    pos: IVec3,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
) -> Option<ItemStack> {
    // Bolo não pode virar item novamente, nem com Toque Suave.
    if crate::block::cake_bites(id).is_some() {
        return None;
    }
    if !can_harvest(def, held, registry) {
        return None;
    }
    let silk = held.map(|s| s.enchants.level(Enchantment::SilkTouch)).unwrap_or(0) > 0;
    if silk && !id.is_air() && id != crate::block::CHORUS_STEM {
        // Bloco que vira item dele mesmo (pelo `places` do registro,
        // não pelo número: item e bloco podem ter IDs diferentes);
        // variantes sem item próprio (laje dupla, bigorna danificada)
        // caem no drop normal abaixo.
        if let Some(item) = registry.item_for_block(id) {
        if def.drop.map(|(d, _, _)| d) != Some(item) || def.min_tool_tier > 0 {
            return Some(ItemStack::new(registry, item, 1));
        }
        }
    }
    // Cascalho: 10% de virar sílex em vez de cascalho (clássico; é a
    // fonte do isqueiro). Fortuna aumenta a chance.
    if id == crate::block::GRAVEL && !silk {
        let fortune = held.map(|s| s.enchants.level(Enchantment::Fortune)).unwrap_or(0);
        let chance = 0.10 + fortune as f32 * 0.14;
        let mut h = (pos.x as i64 as u64).wrapping_mul(0x85EB_CA6B)
            ^ (pos.y as i64 as u64).wrapping_mul(0x27D4_EB2F)
            ^ (pos.z as i64 as u64).wrapping_mul(0x1656_6679)
            ^ 0xF11A_7;
        h ^= h >> 29;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 32;
        if (h % 10_000) as f32 / 10_000.0 < chance {
            return Some(ItemStack::new(registry, crate::item::ITEM_FLINT, 1));
        }
    }
    let (item, min, max) = def.drop?;
    let count = if max > min {
        let mut h = (pos.x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (pos.y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            ^ (pos.z as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D);
        h ^= h >> 29;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h ^= h >> 32;
        min + (h % (max - min + 1) as u64) as u8
    } else {
        min
    };
    let fortune = held.map(|s| s.enchants.level(Enchantment::Fortune)).unwrap_or(0);
    let count = if fortune > 0 && fortune_applies(item) {
        count.saturating_mul(fortune_multiplier(pos, fortune)).min(64)
    } else {
        count
    };
    // A rolagem sem sementes não produz entidade no chão. Em particular,
    // a água pode quebrar grama alta ao carregar chunks fora da tela.
    (count > 0).then(|| ItemStack::new(registry, item, count))
}

/// Chance de maçã ao quebrar folhas (modelo clássico: 0,5% — aqui um
/// pouco mais generosa nesta fase sem agricultura: 2%).
pub fn leaf_apple_drop(pos: IVec3, registry: &ItemRegistry) -> Option<ItemStack> {
    let mut h = (pos.x as i64 as u64).wrapping_mul(0x85EB_CA6B)
        ^ (pos.y as i64 as u64).wrapping_mul(0x27D4_EB2F)
        ^ (pos.z as i64 as u64).wrapping_mul(0x1656_6679);
    h ^= h >> 31;
    if h % 50 == 0 {
        Some(ItemStack::new(registry, crate::item::ITEM_APPLE, 1))
    } else {
        None
    }
}

/// Estado de quebra em andamento (segurar o botão esquerdo).
#[derive(Clone, Copy, Debug, Default)]
pub struct Breaking {
    pub target: Option<IVec3>,
    pub block: BlockId,
    /// Progresso 0..1.
    pub progress: f32,
}

impl Breaking {
    pub fn reset(&mut self) {
        self.target = None;
        self.progress = 0.0;
    }

    /// Avança a quebra mirando `target`. Devolve true no frame em que o
    /// bloco quebra. Trocar de alvo ou de bloco zera o progresso.
    pub fn advance(
        &mut self,
        target: IVec3,
        block: BlockId,
        def: &BlockDef,
        held: Option<ItemStack>,
        registry: &ItemRegistry,
        mode: GameMode,
        dt: f32,
    ) -> bool {
        self.advance_haste(target, block, def, held, registry, mode, dt, 1.0)
    }

    /// Como `advance`, com o multiplicador de mineração da pressa
    /// (farol): pressa I quebra 20% mais rápido, II 40%.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_haste(
        &mut self,
        target: IVec3,
        block: BlockId,
        def: &BlockDef,
        held: Option<ItemStack>,
        registry: &ItemRegistry,
        mode: GameMode,
        dt: f32,
        mining_multiplier: f32,
    ) -> bool {
        let Some(total) = break_time_block(
            crate::vanilla_data::global(),
            block,
            def,
            held,
            registry,
            mode,
            mining_multiplier,
        ) else {
            self.reset();
            return false;
        };
        if self.target != Some(target) || self.block != block {
            self.target = Some(target);
            self.block = block;
            self.progress = 0.0;
        }
        if total <= 0.0 {
            self.reset();
            return true;
        }
        self.progress += dt / total;
        if self.progress >= 1.0 {
            self.reset();
            true
        } else {
            false
        }
    }
}

/// Inquebrável poupa a durabilidade com chance nível/(nível+1)
/// (clássico para ferramentas), sorteio determinístico pelo contador
/// de usos — sem RNG global, testável e reproduzível.
pub fn unbreaking_spares(level: u8, use_counter: u64) -> bool {
    if level == 0 {
        return false;
    }
    let mut h = use_counter.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x1B2C_3D4E;
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h % (level as u64 + 1)) != 0
}

/// Gasta 1 de durabilidade da ferramenta do slot selecionado, se houver.
/// Ferramenta que chega a 0 quebra e some. Devolve true se quebrou.
/// Inquebrável pode poupar o gasto.
pub fn damage_held_tool(state: &mut SurvivalState, registry: &ItemRegistry) -> bool {
    wear_held_tool(state, registry, false)
}

/// Desgaste causado por um golpe corpo a corpo que acertou. Picaretas
/// gastam dois pontos por golpe, não um como na mineração.
pub fn damage_held_on_melee_hit(state: &mut SurvivalState, registry: &ItemRegistry) -> bool {
    wear_held_tool(state, registry, true)
}

fn wear_held_tool(state: &mut SurvivalState, registry: &ItemRegistry, melee: bool) -> bool {
    if state.mode.is_creative() {
        return false;
    }
    let slot = state.inventory.selected;
    let Some(stack) = state.inventory.slots[slot] else {
        return false;
    };
    let Some(tool) = registry.get(stack.item).and_then(|d| d.tool) else {
        return false;
    };
    let points = if melee && tool.kind == ToolKind::Pickaxe { 2 } else { 1 };
    damage_held_tool_points(state,registry,points)
}
/// Reuse the same Unbreaking rolls and inventory mutation for multi-point uses.
pub(crate) fn damage_held_tool_points(state:&mut SurvivalState,registry:&ItemRegistry,points:u16)->bool{
    if state.mode.is_creative(){return false;}
    let slot=state.inventory.selected;
    let Some(stack)=state.inventory.slots[slot]else{return false;};
    if registry.get(stack.item).and_then(|d|d.tool).is_none(){return false;}
    let level = stack.enchants.level(Enchantment::Unbreaking);
    let wear = (0..points).filter(|_| {
        let spares = unbreaking_spares(level, state.use_counter);
        state.use_counter += 1;
        !spares
    }).count() as u16;
    if wear == 0 {
        return false;
    }
    match stack.durability {
        Some(d) if d > wear => {
            state.inventory.slots[slot] = Some(ItemStack { durability: Some(d - wear), ..stack });
            false
        }
        _ => {
            state.inventory.slots[slot] = None;
            true
        }
    }
}

/// XP direto de quebrar o bloco (minério de gema), sorteado por hash da
/// posição. Zero se a ferramenta não colhe ou o bloco não dá XP.
pub fn block_xp_drop(
    def: &BlockDef,
    pos: IVec3,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
) -> u32 {
    let (min, max) = def.xp_drop;
    if max == 0 || !can_harvest(def, held, registry) {
        return 0;
    }
    if max == min {
        return min as u32;
    }
    let mut h = (pos.x as i64 as u64).wrapping_mul(0xA24B_AED4_963E_E407)
        ^ (pos.y as i64 as u64).wrapping_mul(0x9FB2_1C65_1E98_DF25)
        ^ (pos.z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    min as u32 + (h % (max - min + 1) as u64) as u32
}

// ------------------------------------------------------------------
// Dados vanilla (v-dados): ferramenta por tags + drops por loot
// table, sempre com fallback para as tabelas próprias acima.
// ------------------------------------------------------------------

use crate::block::ToolKind;
use crate::vanilla_data::VanillaData;
use crate::vanilla_loot::{block_state_props, LootContext};

/// Ferramenta certa efetiva do bloco: tags vanilla
/// (`mineable/*` + `needs_*_tool`) quando há arquivo, combinadas
/// com a tabela própria **sem afrouxar** a exigência de colheita
/// (tier efetivo = maior dos dois; tipo da tag quando houver).
/// Sem arquivo, é exatamente a tabela própria.
pub fn effective_tool(
    data: Option<&VanillaData>,
    block: BlockId,
    def: &BlockDef,
) -> (Option<ToolKind>, u8) {
    match data.and_then(|d| d.tool_for_block(block)) {
        Some((kind, tier)) => (Some(kind), tier.max(def.min_tool_tier)),
        None => (def.preferred_tool, def.min_tool_tier),
    }
}

/// `can_harvest` sabendo o bloco (ferramenta certa pode vir das
/// tags vanilla). Sem dados, idêntico a `can_harvest`.
pub fn can_harvest_block(
    data: Option<&VanillaData>,
    block: BlockId,
    def: &BlockDef,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
) -> bool {
    let (preferred, min_tier) = effective_tool(data, block, def);
    if min_tier == 0 {
        return true;
    }
    let Some(stack) = held else { return false };
    let Some(tool) = registry.get(stack.item).and_then(|d| d.tool) else {
        return false;
    };
    Some(tool.kind) == preferred && tool.tier >= min_tier
}

/// Tempo de quebra sabendo o bloco (velocidade da ferramenta certa
/// pelas tags). Sem dados, idêntico a `break_time_haste`.
#[allow(clippy::too_many_arguments)]
pub fn break_time_block(
    data: Option<&VanillaData>,
    block: BlockId,
    def: &BlockDef,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
    mode: GameMode,
    mining_multiplier: f32,
) -> Option<f32> {
    if mode.is_creative() {
        return Some(0.0);
    }
    if !def.breakable || def.hardness < 0.0 {
        return None;
    }
    if def.hardness == 0.0 {
        return Some(0.0);
    }
    let (preferred, _) = effective_tool(data, block, def);
    let tool = held.and_then(|s| registry.get(s.item)).and_then(|d| d.tool);
    let right_tool = tool.map(|t| Some(t.kind) == preferred).unwrap_or(false);
    if can_harvest_block(data, block, def, held, registry) {
        let mut speed = if right_tool { tool.map(|t| t.speed).unwrap_or(1.0) } else { 1.0 };
        if right_tool {
            let eff = held.map(|s| s.enchants.level(Enchantment::Efficiency)).unwrap_or(0);
            if eff > 0 {
                speed += (eff as f32) * (eff as f32) + 1.0;
            }
        }
        Some(def.hardness * 1.5 / (speed * mining_multiplier.max(0.1)))
    } else {
        Some(def.hardness * 5.0 / mining_multiplier.max(0.1))
    }
}

fn loot_seed(pos: IVec3, block: BlockId) -> u64 {
    let mut h = (pos.x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (pos.y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (pos.z as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D)
        ^ (block.0 as u64).wrapping_mul(0x85EB_CA6B);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 32)
}

/// Drops completos de quebrar/destruir o bloco: loot table vanilla
/// quando ela converteu inteira; senão a tabela própria completa
/// (cultura, trigo, extras de folhas/grama, toque suave, fortuna).
/// `explosion_radius` presente = destruído por explosão (só a
/// tabela vanilla dropa nesse caso; sem arquivo, explosão continua
/// sem drop, como antes). `has_entity` = jogador/mob causou.
#[allow(clippy::too_many_arguments)]
pub fn block_drops_with(
    data: Option<&VanillaData>,
    block: BlockId,
    def: &BlockDef,
    pos: IVec3,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
    explosion_radius: Option<f32>,
    has_entity: bool,
) -> Vec<ItemStack> {
    #[cfg(feature="qa-masmorra")]
    if let Some(variant)=crate::masmorra::infestacao(block){
        return if held.is_some_and(|s|s.enchants.level(crate::enchant::Enchantment::SilkTouch)>0){
            let item=if explosion_radius.is_none()&&has_entity{
                use crate::item::{ITEM_STONE,ITEM_COBBLESTONE,ITEM_STONE_BRICKS,
                    ITEM_MOSSY_STONE_BRICKS,ITEM_CRACKED_STONE_BRICKS,ITEM_CHISELED_STONE_BRICKS};
                [ITEM_STONE,ITEM_COBBLESTONE,ITEM_STONE_BRICKS,ITEM_MOSSY_STONE_BRICKS,
                    ITEM_CRACKED_STONE_BRICKS,ITEM_CHISELED_STONE_BRICKS][variant]
            }else{crate::item::ItemId(block.0)};
            vec![ItemStack::new(registry,item,1)]
        }else{Vec::new()};
    }
    if crate::block::cake_bites(block).is_some() {
        return Vec::new();
    }
    // Areia/cascalho suspeito quebrado perde o item escondido:
    // nenhum drop, nem com Toque Suave nem tabela vanilla.
    if crate::arqueologia::is_suspicious(block) {
        return Vec::new();
    }
    if let Some(table) = data.and_then(|d| d.block_loot(block)) {
        // Explosão ignora exigência de ferramenta (como no
        // clássico: a tabela decide com survives_explosion/decay);
        // quebra manual sem ferramenta que colhe não dropa.
        if explosion_radius.is_none()
            && !can_harvest_block(data, block, def, held, registry)
        {
            return Vec::new();
        }
        let mut ctx = LootContext::new(loot_seed(pos, block));
        ctx.fortune = held.map(|s| s.enchants.level(Enchantment::Fortune)).unwrap_or(0);
        if has_entity && explosion_radius.is_none() && crate::block::wheat_stage(block) == Some(3) {
            ctx.zero_fortune_binomial_item = Some(crate::item::ITEM_SEEDS);
        }
        ctx.silk_touch =
            held.map(|s| s.enchants.level(Enchantment::SilkTouch)).unwrap_or(0) > 0;
        ctx.tool = held.map(|s| s.item);
        ctx.explosion_radius = explosion_radius;
        ctx.has_entity = has_entity;
        ctx.block_props = block_state_props(block);
        return data.unwrap().roll_loot(table, &ctx, registry);
    }
    if explosion_radius.is_some() {
        return Vec::new();
    }
    // Ovo de tartaruga: só toque suave colhe (quantidade do
    // bloco); quebrar na mão perde os ovos, como no clássico.
    // Alga marinha: só tesoura colhe.
    if let Some((count,_stage))=crate::tartaruga::egg_state(block) {
        let silk=held.is_some_and(|stack|stack.enchants.level(Enchantment::SilkTouch)>0);
        return if silk{vec![ItemStack::new(registry,crate::item::ITEM_TURTLE_EGG,count)]}
            else{Vec::new()};
    }
    #[cfg(feature="qa-vine-native")]
    if crate::vine_native::Vine::from_block(block).is_some(){
        return if held.is_some_and(|s|s.item==crate::item::ITEM_SHEARS){vec![ItemStack::new(registry,crate::item::ITEM_VINE,1)]}else{Vec::new()};
    }
    if block==crate::tartaruga::SEAGRASS {
        let shears=held.is_some_and(|stack|stack.item==crate::item::ITEM_SHEARS);
        return if shears{vec![ItemStack::new(registry,crate::item::ITEM_SEAGRASS,1)]}
            else{Vec::new()};
    }
    if crate::campfire::is_campfire(block) {
        let silk=held.is_some_and(|stack|stack.enchants.level(Enchantment::SilkTouch)>0);
        let (item,count)=if silk{(crate::item::ITEM_CAMPFIRE,1)}else{(crate::item::ITEM_CHARCOAL,2)};
        return vec![ItemStack::new(registry,item,count)];
    }
    if let Some(pot)=crate::flower_pot::Pot::from_id(block){return pot.drops(registry);}
    if let Some(a)=crate::sweet_berry::age(block){
        let fortune=held.map(|s|s.enchants.level(Enchantment::Fortune)).unwrap_or(0);
        return crate::sweet_berry::fallback_drops(a,loot_seed(pos,block),u16::from(fortune),registry);
    }
    // Fallback próprio completo (comportamento anterior à v-dados).
    let mut out = Vec::new();
    if let Some((crate::block::BEETROOT_0,stage))=crate::block::crop_stage(block) {
        let fortune=held.map(|s|s.enchants.level(Enchantment::Fortune)).unwrap_or(0);
        return crate::farming::beetroot_drops(stage,pos,fortune,registry);
    }
    if crate::block::crop_stage(block).is_some() {
        out.extend(crate::farming::crop_drops(block, pos, registry));
        return out;
    }
    if let Some(stage) = crate::block::wheat_stage(block) {
        let fortune = held.map(|s| s.enchants.level(Enchantment::Fortune)).unwrap_or(0);
        out.extend(crate::farming::wheat_drops_with_fortune(stage, pos, fortune, registry));
        return out;
    }
    if let Some(stack) = block_drop_id(block, def, pos, held, registry) {
        out.push(stack);
    }
    let silk = held.map(|s| s.enchants.level(Enchantment::SilkTouch)).unwrap_or(0) > 0;
    if crate::block::is_leaves(block) && !silk {
        if block == crate::mobs_novos::PALE_OAK_LEAVES {
            // Folha pálida: muda pálida, sem maçã (clássico).
            if let Some(sapling) = crate::farming::leaf_sapling_drop(pos, registry) {
                out.push(ItemStack::new(
                    registry,
                    crate::item::ITEM_PALE_OAK_SAPLING,
                    sapling.count,
                ));
            }
        } else if block == crate::betula::LEAVES {
            // Betula: muda de betula, sem maca (classico).
            if let Some(sapling) = crate::farming::leaf_sapling_drop(pos, registry) {
                out.push(ItemStack::new(registry, crate::betula::ITEM_SAPLING, sapling.count));
            }
        } else {
            if let Some(apple) = leaf_apple_drop(pos, registry) {
                out.push(apple);
            }
            // A muda escura 2×2 ainda não existe; não troque por carvalho comum.
            if block != crate::block::DARK_OAK_LEAVES {
                if let Some(sapling) = crate::farming::leaf_sapling_drop(pos, registry) {
                    out.push(sapling);
                }
            }
        }
    }
    if block == crate::block::GRASS && !silk {
        if let Some(seeds) = crate::farming::grass_seed_drop(pos, registry) {
            out.push(seeds);
        }
    }
    out
}

/// `block_drops_with` com os dados globais (runtime).
pub fn block_drops(
    block: BlockId,
    def: &BlockDef,
    pos: IVec3,
    held: Option<ItemStack>,
    registry: &ItemRegistry,
    explosion_radius: Option<f32>,
    has_entity: bool,
) -> Vec<ItemStack> {
    block_drops_with(
        crate::vanilla_data::global(),
        block,
        def,
        pos,
        held,
        registry,
        explosion_radius,
        has_entity,
    )
}

// Native regular item mapping for manual Silk Touch; archive/catalog and
// non-manual contexts retain the independently observed old behavior.
#[cfg(all(test,feature="qa-masmorra"))]
#[test]
fn infested_silk_touch_native_registry_diagnostic() {
    use crate::block::{BlockRegistry, STONE, COBBLESTONE, STONE_BRICKS};
    use crate::enchant::Enchantment;
    use crate::item::{ItemId, ITEM_DIAMOND_PICKAXE, ITEM_STONE, ITEM_COBBLESTONE,
        ITEM_STONE_BRICKS, ITEM_MOSSY_STONE_BRICKS, ITEM_CRACKED_STONE_BRICKS,
        ITEM_CHISELED_STONE_BRICKS};
    use crate::masmorra::infestada;
    use crate::estruturas_menores::{MOSSY_STONE_BRICKS, CHISELED_STONE_BRICKS};
    use crate::estruturas_restantes::CRACKED_STONE_BRICKS;
    let blocks=BlockRegistry::new();
    let items=ItemRegistry::new();
    let plain=ItemStack::new(&items,ITEM_DIAMOND_PICKAXE,1);
    let mut silk=plain; silk.enchants.set(Enchantment::SilkTouch,1);
    let p=IVec3::new(8,151,8);
    let regular=[
        (STONE,ITEM_STONE),(COBBLESTONE,ITEM_COBBLESTONE),
        (STONE_BRICKS,ITEM_STONE_BRICKS),(MOSSY_STONE_BRICKS,ITEM_MOSSY_STONE_BRICKS),
        (CRACKED_STONE_BRICKS,ITEM_CRACKED_STONE_BRICKS),
        (CHISELED_STONE_BRICKS,ITEM_CHISELED_STONE_BRICKS),
    ];
    for (i,(ordinary,expected)) in regular.into_iter().enumerate() {
        let id=infestada(i);
        let historical=ItemId(id.0);
        assert_ne!(historical,expected);
        assert_eq!(items.get(expected).unwrap().places,Some(ordinary));
        assert_eq!(items.get(historical).unwrap().places,Some(id));
        assert_eq!(items.item_for_block(ordinary),Some(expected));
        let d=blocks.get(id);
        for held in [None,Some(plain)] {
            assert!(block_drops_with(None,id,d,p,held,&items,None,true).is_empty());
            assert!(block_drops(id,d,p,held,&items,None,true).is_empty());
        }
        let raw=block_drops_with(None,id,d,p,Some(silk),&items,None,true);
        let actual=block_drops(id,d,p,Some(silk),&items,None,true);
        assert_eq!(actual,raw);
        assert_eq!(actual,vec![ItemStack::new(&items,expected,1)]);
        assert_ne!(actual[0].item,historical);
        assert_eq!(items.get(actual[0].item).unwrap().places,Some(ordinary));
        // Explosion and nonentity contexts are intentionally not changed.
        for (radius,entity) in [(None,false),(Some(2.0),true),(Some(2.0),false)]{
            let previous=vec![ItemStack::new(&items,historical,1)];
            assert_eq!(block_drops_with(None,id,d,p,Some(silk),&items,radius,entity),previous);
            assert_eq!(block_drops(id,d,p,Some(silk),&items,radius,entity),previous);
            for held in [None,Some(plain)]{
                assert!(block_drops_with(None,id,d,p,held,&items,radius,entity).is_empty());
                assert!(block_drops(id,d,p,held,&items,radius,entity).is_empty());
            }
        }
        let time=break_time(d,Some(plain),&items,GameMode::Survival).unwrap();
        let ordinary_time=break_time(blocks.get(ordinary),Some(plain),&items,GameMode::Survival).unwrap();
        assert!(time<ordinary_time);
        println!("INFESTED_SILK_REGISTRY_CORRECTED variant={i} infested_block={} observed_item={} observed_places={} expected_item={} expected_places={} count=1 plain_empty=1 hand_empty=1 break_time={time:.5} ordinary_time={ordinary_time:.5}",id.0,actual[0].item.0,items.get(actual[0].item).unwrap().places.unwrap().0,expected.0,ordinary.0);
    }
    let stone=block_drops_with(None,STONE,blocks.get(STONE),p,Some(silk),&items,None,true);
    assert_eq!(stone,vec![ItemStack::new(&items,ITEM_STONE,1)]);
    println!("INFESTED_SILK_REGISTRY_DIAGNOSTIC_OK regular_manual=6 runtime_raw_equal=6 prior_nonmanual_contexts=18 regular_stone_control=1");
}


// BEGIN ordinary magma bounded contact controls (test only).
#[cfg(test)]
#[test]
fn ordinary_magma_floor_geometry_and_owner_controls(){
    use crate::{block::{AIR,CAMPFIRE_LIT,MAGMA,STONE},chunk::ChunkPos,item::ITEM_IRON_BOOTS,math::{IVec3,Vec3},physics::Player,world::World};
    let mut w=World::new(197);w.generate_area(ChunkPos::new(0,0),1);
    let support=IVec3::new(8,240,8);w.set_block_quiet(support,MAGMA);
    let mut p=Player::new(Vec3::new(8.5,241.,8.5));p.on_ground=true;
    let items=ItemRegistry::new();let mut s=SurvivalState::new();s.hunger=10.;
    assert_eq!(s.tick_magma_floor(&w,&p,0.05,true),1.);assert_eq!(s.health,19.);
    assert_eq!(s.magma_floor_cooldown,0.5);
    for dt in [0.,-0.05,f32::NAN,f32::INFINITY]{
        assert_eq!(s.tick_magma_floor(&w,&p,dt,true),0.);assert_eq!(s.magma_floor_cooldown,0.5);
    }
    // Authored second actual floor geometry, same native player owner;
    // independent campfire cooldown still admits its own contact now.
    w.set_block_quiet(IVec3::new(10,240,8),CAMPFIRE_LIT);
    let camp=Player::new(Vec3::new(10.5,240.+crate::campfire::CONTACT_TOP,8.5));
    assert_eq!(s.tick_campfire_contact(&w,camp.aabb(),0.05,&items),1.);
    assert_eq!(s.health,18.);assert_eq!(s.magma_floor_cooldown,0.5);
    assert_eq!(s.campfire_cooldown,0.5);
    assert_eq!(s.tick_magma_floor(&w,&p,0.05,true),0.);assert_eq!(s.campfire_cooldown,0.5);
    assert_eq!(s.tick_campfire_contact(&w,camp.aabb(),0.05,&items),0.);
    assert_eq!(s.health,18.);assert_eq!(s.magma_floor_cooldown,s.campfire_cooldown);
    let _=s.die_and_respawn();assert_eq!(s.magma_floor_cooldown,0.0);
    let mut count=0;
    let mut alt=World::new(197);alt.generate_area(ChunkPos::new(0,0),1);alt.set_block_quiet(support,STONE);
    let empty=World::new(197);
    for case in ["edge","airborne","above","unloaded","stone","nonfinite","fly","glide","seat","ladder","scaffold","water","head_water","lava","sneak","fire_resist","armor","resistance","absorption_effect","absorption_value","creative","non_normal"]{
        let mut s=SurvivalState::new();let mut body=p;let mut normal=true;
        let mut world=&w;
        match case{
            "edge"=>body.pos.x=8.25,"airborne"=>body.on_ground=false,"above"=>body.pos.y=241.25,
            "unloaded"=>world=&empty,"stone"=>world=&alt,"nonfinite"=>body.pos.x=f32::NAN,
            "fly"=>body.flying=true,"glide"=>body.gliding=true,"seat"=>body.seated=true,
            "ladder"=>body.on_ladder=true,"scaffold"=>body.on_scaffold=true,"water"=>body.in_water=true,
            "head_water"=>body.head_in_water=true,"lava"=>body.in_lava=true,"sneak"=>body.sneaking=true,
            "fire_resist"=>s.effects.apply(EffectKind::FireResistance,0,20.),
            "armor"=>s.armor[3]=Some(ItemStack::new(&items,ITEM_IRON_BOOTS,1)),
            "resistance"=>s.effects.apply(EffectKind::Resistance,0,20.),
            "absorption_effect"=>s.effects.apply(EffectKind::Absorption,0,20.),
            "absorption_value"=>s.absorption=2.,
            "creative"=>s.mode=GameMode::Creative,"non_normal"=>normal=false,
            _=>unreachable!(),
        }
        let before=s.clone();
        assert_eq!(s.tick_magma_floor(world,&body,0.05,normal),0.,"{case}");
        assert_eq!(s.health,before.health);assert_eq!(s.armor,before.armor);
        assert_eq!(s.effects,before.effects);assert_eq!(s.absorption,before.absorption);
        assert_eq!(s.inventory,before.inventory);assert_eq!(s.magma_floor_cooldown,0.);
        assert_eq!(s.fire_timer,0.);count+=1;
    }
    assert_eq!(count,22);
    w.set_block_quiet(support,AIR);
    let mut s=SurvivalState::new();assert_eq!(s.tick_magma_floor(&w,&p,0.05,true),0.);
    println!("MAGMA_FLOOR_GEOMETRY_OWNER_OK exclusions=22 absent=1 invalid_time=4 independent_campfire=1 native_death_reset=1");
}
// END ordinary magma bounded contact controls.
