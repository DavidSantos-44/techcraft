//! Alquimia e efeitos de status (lógica pura, sem janela/GPU).
//!
//! Modelo clássico contido: garrafa de vidro enche na água, suporte de
//! poções queima pó de blaze como combustível (1 pó = 20 preparos),
//! verruga infernal faz a poção estranha e cada ingrediente base vira
//! um efeito; pedra vermelha alonga, pedra luminosa fortalece e
//! pólvora torna arremessável. Olho de aranha fermentado corrompe
//! (velocidade vira lentidão, cura/veneno vira dano, água vira
//! fraqueza). Nomes, cores e desenhos são próprios; nenhum código ou
//! asset de terceiros.
//!
//! Cada variante de poção é um `ItemId` próprio (faixa 500+, ver
//! `item.rs`): assim pilha, baú, rede digital e save não precisam de
//! metadado novo, e poção não empilha, como no clássico.

use crate::item::{
    ItemId, ItemStack, ITEM_BLAZE_POWDER, ITEM_FERMENTED_SPIDER_EYE, ITEM_GHAST_TEAR,
    ITEM_GLASS_BOTTLE, ITEM_GLISTENING_MELON, ITEM_GLOWSTONE_DUST, ITEM_GOLDEN_CARROT,
    ITEM_GUNPOWDER, ITEM_MAGMA_CREAM, ITEM_NETHER_WART, ITEM_PUFFERFISH, ITEM_RABBIT_FOOT,
    ITEM_REDSTONE, ITEM_SPIDER_EYE, ITEM_SUGAR, ITEM_WATER_BOTTLE,
};
use crate::math::Vec3;
use crate::mobs::{Mob, MobKind};
use crate::wither::{WitherBoss, WITHER_MAX_HEALTH};
use crate::survival::SurvivalState;

/// Tempo de um preparo no suporte (clássico: 20 s por etapa).
pub const BREW_SECS: f32 = 20.0;
/// Preparos por pó de blaze de combustível (clássico).
pub const BREWS_PER_BLAZE_POWDER: u8 = 20;
/// Raio de efeito da poção arremessável (clássico aproximado).
pub const SPLASH_RADIUS: f32 = 4.0;
/// Tempo para beber uma poção (clássico aproximado).
pub const DRINK_SECS: f32 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EffectKind {
    Healing,
    Harming,
    Regeneration,
    Strength,
    Speed,
    FireResistance,
    NightVision,
    WaterBreathing,
    Weakness,
    Poison,
    Slowness,
    Leaping,
    /// Murcha do chefe/esqueleto wither: pulso de dano que mata
    /// (não para em 1 de vida como o veneno).
    Wither,
    /// Pressa do farol: quebra mais rápido.
    Haste,
    /// Resistência do farol: corta dano recebido.
    Resistance,
    Levitation,
    /// Efeito de comida contaminada: exaustão por tick.
    Hunger,
    /// Corações dourados adicionais, consumidos depois das reduções de dano.
    Absorption,
    Nausea,
    /// Fadiga de mineração do ancião guardião: quebra muito mais
    /// devagar (nível III no monumento, como no clássico).
    MiningFatigue,
    /// Saciedade do ensopado suspeito (dente-de-leão/orquídea azul):
    /// pulso por tick restaura fome/saturação. ID novo no fim.
    Saturation,
    /// Graça do Golfinho: nado muito mais rápido perto de golfinho
    /// (golfinho.rs). ID novo no fim (21).
    DolphinsGrace,
    /// Poder do Condutor: respiração aquática + visão noturna +
    /// pressa de mineração enquanto molhado no raio da aura
    /// (condutor.rs). ID novo no fim (22).
    ConduitPower,
}

impl EffectKind {
    pub const ALL: [Self; 23] = [
        Self::Healing,
        Self::Harming,
        Self::Regeneration,
        Self::Strength,
        Self::Speed,
        Self::FireResistance,
        Self::NightVision,
        Self::WaterBreathing,
        Self::Weakness,
        Self::Poison,
        Self::Slowness,
        Self::Leaping,
        // IDs novos sempre no fim: save antigo guarda o número.
        Self::Wither,
        Self::Haste,
        Self::Resistance,
        Self::Levitation,
        Self::Hunger,
        Self::Absorption,
        Self::Nausea,
        Self::MiningFatigue,
        Self::Saturation,
        Self::DolphinsGrace,
        Self::ConduitPower,
    ];

    pub fn id(self) -> u8 {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0) as u8
    }

    pub fn from_id(id: u8) -> Option<Self> {
        Self::ALL.get(id as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Healing => "cura",
            Self::Harming => "dano",
            Self::Regeneration => "regeneracao",
            Self::Strength => "forca",
            Self::Speed => "velocidade",
            Self::FireResistance => "resistencia ao fogo",
            Self::NightVision => "visao noturna",
            Self::WaterBreathing => "respiracao aquatica",
            Self::Weakness => "fraqueza",
            Self::Poison => "veneno",
            Self::Slowness => "lentidao",
            Self::Leaping => "salto",
            Self::Wither => "murcha",
            Self::Haste => "pressa",
            Self::Resistance => "resistencia",
            Self::Levitation => "levitação",
            Self::Hunger => "fome",
            Self::Absorption => "absorção",
            Self::Nausea => "náusea",
            Self::MiningFatigue => "fadiga de mineração",
            Self::Saturation => "saciedade",
            Self::DolphinsGrace => "graça do golfinho",
            Self::ConduitPower => "poder do condutor",
        }
    }

    /// Cor do ícone no HUD e do líquido da garrafa.
    pub fn color(self) -> [f32; 3] {
        match self {
            Self::Healing => [0.95, 0.25, 0.35],
            Self::Harming => [0.45, 0.10, 0.16],
            Self::Regeneration => [0.95, 0.45, 0.75],
            Self::Strength => [0.72, 0.16, 0.12],
            Self::Speed => [0.45, 0.75, 0.98],
            Self::FireResistance => [0.98, 0.55, 0.14],
            Self::NightVision => [0.20, 0.32, 0.72],
            Self::WaterBreathing => [0.16, 0.55, 0.85],
            Self::Weakness => [0.42, 0.42, 0.48],
            Self::Poison => [0.35, 0.72, 0.20],
            Self::Slowness => [0.38, 0.48, 0.62],
            Self::Leaping => [0.45, 0.92, 0.45],
            Self::Wither => [0.16, 0.14, 0.18],
            Self::Haste => [0.98, 0.82, 0.30],
            Self::Resistance => [0.62, 0.70, 0.78],
            Self::Levitation => [0.72, 0.90, 0.82],
            Self::Hunger => [0.35, 0.46, 0.17],
            Self::Absorption => [0.91, 0.70, 0.18],
            Self::Nausea => [0.33, 0.14, 0.29],
            Self::MiningFatigue => [0.30, 0.34, 0.36],
            Self::Saturation => [0.85, 0.55, 0.25],
            Self::DolphinsGrace => [0.35, 0.65, 0.85],
            Self::ConduitPower => [0.25, 0.85, 0.80],
        }
    }

    /// Identificadores do atlas de efeitos da instalação local Java.
    pub fn asset_key(self) -> &'static str {
        match self {
            Self::Healing=>"instant_health",Self::Harming=>"instant_damage",Self::Regeneration=>"regeneration",
            Self::Strength=>"strength",Self::Speed=>"speed",Self::FireResistance=>"fire_resistance",
            Self::NightVision=>"night_vision",Self::WaterBreathing=>"water_breathing",Self::Weakness=>"weakness",
            Self::Poison=>"poison",Self::Slowness=>"slowness",Self::Leaping=>"jump_boost",Self::Wither=>"wither",
            Self::Haste=>"haste",Self::Resistance=>"resistance",Self::Levitation=>"levitation",
            Self::Hunger=>"hunger",Self::Absorption=>"absorption",Self::Nausea=>"nausea",Self::MiningFatigue=>"mining_fatigue",Self::Saturation=>"saturation",Self::DolphinsGrace=>"dolphins_grace",Self::ConduitPower=>"conduit_power",
        }
    }

    pub fn translation_key(self) -> &'static str {
        match self {
            Self::Healing=>"effect.minecraft.instant_health",Self::Harming=>"effect.minecraft.instant_damage",
            Self::Regeneration=>"effect.minecraft.regeneration",Self::Strength=>"effect.minecraft.strength",
            Self::Speed=>"effect.minecraft.speed",Self::FireResistance=>"effect.minecraft.fire_resistance",
            Self::NightVision=>"effect.minecraft.night_vision",Self::WaterBreathing=>"effect.minecraft.water_breathing",
            Self::Weakness=>"effect.minecraft.weakness",Self::Poison=>"effect.minecraft.poison",
            Self::Slowness=>"effect.minecraft.slowness",Self::Leaping=>"effect.minecraft.jump_boost",
            Self::Wither=>"effect.minecraft.wither",Self::Haste=>"effect.minecraft.haste",
            Self::Resistance=>"effect.minecraft.resistance",Self::Levitation=>"effect.minecraft.levitation",
            Self::Hunger=>"effect.minecraft.hunger",Self::Absorption=>"effect.minecraft.absorption",
            Self::Nausea=>"effect.minecraft.nausea",Self::MiningFatigue=>"effect.minecraft.mining_fatigue",Self::Saturation=>"effect.minecraft.saturation",Self::DolphinsGrace=>"effect.minecraft.dolphins_grace",Self::ConduitPower=>"effect.minecraft.conduit_power",
        }
    }

    pub fn is_instant(self) -> bool {
        matches!(self, Self::Healing | Self::Harming)
    }

    pub fn is_harmful(self) -> bool {
        matches!(self, Self::Harming | Self::Weakness | Self::Poison | Self::Slowness | Self::Wither | Self::Levitation | Self::Hunger | Self::Nausea | Self::MiningFatigue)
    }
}

/// Um efeito ativo com tempo restante. `tick_accum` guarda o resto do
/// intervalo periódico (regeneração/veneno) entre frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveEffect {
    pub kind: EffectKind,
    /// 0 = nível I, 1 = nível II (lentidão forte usa 3, como no clássico).
    pub amplifier: u8,
    pub remaining: f32,
    pub tick_accum: f32,
    // O leitor histórico preserva a fase em segundos; efeitos Java novos
    // contam a duração em ticks inteiros (sem drift e sem fase duplicada).
    java_periodic: bool,
}

impl ActiveEffect {
    pub fn new(kind: EffectKind, amplifier: u8, remaining: f32) -> Self {
        Self { kind, amplifier, remaining, tick_accum: 0.0, java_periodic: false }
    }

    #[cfg(feature="experimental-hidden-effects")]
    pub(crate) fn hidden_projection(kind:EffectKind,amplifier:u8,ticks:u32,phase:f64)->Self{
        let java_periodic=java_period(kind,amplifier).is_some();
        let remaining=if java_periodic{f64::from(ticks)/20.}else{(f64::from(ticks)-phase)/20.};
        Self{kind,amplifier,remaining:remaining as f32,tick_accum:if java_periodic{(phase/20.)as f32}else{0.},java_periodic}
    }
    #[cfg(feature="experimental-hidden-effects")]
    pub(crate) fn hidden_clock(self)->Option<(u32,f64)>{
        // Legacy periodic saves count a different phase; do not guess.
        if java_period(self.kind,self.amplifier).is_some()&&!self.java_periodic{return None;}
        let raw=f64::from(self.remaining)*20.;
        if !raw.is_finite()||raw<=0.||raw>1_000_000.001{return None;}
        let nearest=raw.round();
        let aligned=(raw-nearest).abs()<=(raw*f64::from(f32::EPSILON)).max(0.00001);
        let ticks=if aligned{nearest.max(1.)}else{raw.ceil()} as u32;
        let phase=if self.java_periodic{
            f64::from(self.tick_accum)*20.
        }else if aligned{0.}else{f64::from(ticks)-raw};
        if !phase.is_finite()||!(0.0..1.0).contains(&phase){return None;}
        Some((ticks,phase))
    }

    /// Intervalo entre pulsos de regeneração/veneno (clássico
    /// aproximado: regeneração I a cada 2,5 s, veneno I a cada 1,25 s;
    /// cada nível divide o intervalo por 2).
    pub fn pulse_interval(&self) -> Option<f32> {
        let base = match self.kind {
            EffectKind::Regeneration => 2.5,
            EffectKind::Poison => 1.25,
            EffectKind::Wither => 2.0,
            _ => return None,
        };
        Some(base / (1u32 << self.amplifier.min(4)) as f32)
    }
}

pub(crate) fn java_period(kind:EffectKind,amp:u8)->Option<u32> {
    let base:u32=match kind {
        EffectKind::Poison=>25,EffectKind::Regeneration=>50,EffectKind::Wither=>40,_=>return None,
    };
    Some(base.checked_shr(u32::from(amp)).unwrap_or(0).max(1))
}

/// Coleção pequena de efeitos ativos (jogador ou mob). Array fixo
/// sem alocação: mob continua `Copy` e o custo por frame é nulo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectSet {
    slots: [Option<ActiveEffect>; 23],
}

impl Default for EffectSet {
    fn default() -> Self {
        Self::new()
    }
}

impl EffectSet {
    pub fn new() -> Self {
        Self { slots: [None; 23] }
    }

    pub fn iter(&self) -> impl Iterator<Item = &ActiveEffect> {
        self.slots.iter().flatten()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|s| s.is_none())
    }

    pub fn len(&self) -> usize {
        self.iter().count()
    }

    pub fn get(&self, kind: EffectKind) -> Option<&ActiveEffect> {
        self.iter().find(|e| e.kind == kind)
    }

    pub fn has(&self, kind: EffectKind) -> bool {
        self.get(kind).is_some()
    }

    pub fn amplifier(&self, kind: EffectKind) -> Option<u8> {
        self.get(kind).map(|e| e.amplifier)
    }

    /// Aplica um efeito com duração: nível maior substitui; mesmo
    /// nível só substitui se durar mais; nível menor não rebaixa o
    /// que já está ativo (modelo clássico contido).
    pub fn apply(&mut self, kind: EffectKind, amplifier: u8, duration: f32) {
        if kind.is_instant() || !duration.is_finite() || duration <= 0.0 {
            return;
        }
        for slot in self.slots.iter_mut() {
            if let Some(existing) = slot {
                if existing.kind == kind {
                    if amplifier > existing.amplifier
                        || (amplifier == existing.amplifier && duration > existing.remaining)
                    {
                        existing.amplifier = amplifier;
                        existing.remaining = duration;
                        existing.tick_accum = 0.0;
                        existing.java_periodic = false;
                    }
                    return;
                }
            }
        }
        if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
            *slot = Some(ActiveEffect::new(kind, amplifier, duration));
        }
    }

    /// A cadência Java depende da duração restante divisível pelo
    /// período em ticks (veneno II: 25 >> 1 = 12, e não 12,5).
    pub fn apply_java_periodic(&mut self, kind: EffectKind, amplifier: u8, ticks: u32) {
        if ticks == 0 || ticks > 1_000_000 || java_period(kind, amplifier).is_none() { return; }
        let duration = ticks as f32 / 20.0;
        if self.get(kind).is_some_and(|old| old.amplifier > amplifier ||
            (old.amplifier == amplifier && old.remaining >= duration)) { return; }
        self.apply(kind, amplifier, duration);
        if let Some(effect) = self.slots.iter_mut().flatten().find(|e| e.kind == kind) {
            effect.java_periodic = true;
        }
    }

    /// Efeitos periódicos novos usam ticks inteiros; a fase antiga só
    /// é restaurada a partir de saves anteriores. Os outros efeitos
    /// conservam a aplicação existente, sem mudar suas durações.
    pub fn apply_java_duration(&mut self, kind: EffectKind, amplifier: u8, duration: f32) {
        if java_period(kind, amplifier).is_some() {
            if !duration.is_finite() || duration <= 0.0 { return; }
            let ticks = (f64::from(duration) * 20.0).round();
            if ticks >= 1.0 && ticks <= 1_000_000.0 {
                self.apply_java_periodic(kind, amplifier, ticks as u32);
            }
        } else {
            self.apply(kind, amplifier, duration);
        }
    }

    pub(crate) fn java_periodic_mask(&self) -> u32 {
        self.iter().filter(|e| e.java_periodic).fold(0, |bits,e|bits | (1u32 << e.kind.id()))
    }

    pub(crate) fn restore_java_periodic_mask(&mut self, mask: u32) -> bool {
        let mut seen = 0;
        for e in self.slots.iter_mut().flatten() {
            let bit = 1u32 << e.kind.id();
            if mask & bit != 0 {
                let ticks = f64::from(e.remaining)*20.0;
                if java_period(e.kind,e.amplifier).is_none()
                    || !(0.0..0.050001).contains(&e.tick_accum)
                    || (ticks - ticks.round()).abs() > (ticks * f64::from(f32::EPSILON)).max(0.001) || ticks < 1.0 || ticks > 1_000_001.0 { return false; }
                e.java_periodic = true;
                seen |= bit;
            }
        }
        seen == mask
    }

    /// Avança os temporizadores e devolve os pulsos periódicos que
    /// venceram neste passo: (efeito, quantidade de pulsos). Quem
    /// chama aplica cura/dano no dono dos efeitos.
    pub fn tick(&mut self, dt: f32) -> Vec<(EffectKind, u32)> {
        self.tick_using(dt, |_|None)
    }
    pub(crate) fn tick_using(&mut self,dt:f32,mut override_kind:impl FnMut(EffectKind)->Option<(Option<ActiveEffect>,u32)>)->Vec<(EffectKind,u32)> {
        let mut pulses = Vec::new();
        if !dt.is_finite() || dt <= 0.0 {
            return pulses;
        }
        for slot in self.slots.iter_mut() {
            let Some(effect) = slot else { continue };
            if let Some((replacement,count))=override_kind(effect.kind){
                if count!=0{pulses.push((effect.kind,count));}
                *slot=replacement;continue;
            }
            if effect.java_periodic || matches!(effect.kind, EffectKind::Hunger | EffectKind::Absorption | EffectKind::Nausea | EffectKind::Saturation) {
                // Fome e absorção têm atualização por tick (independente do nível).
                // Guarda duração em ticks inteiros e fração sub-tick,
                // sem os erros cumulativos da subtração de segundos.
                let remaining = f64::from(effect.remaining) * 20.0;
                let remaining_ticks = if effect.java_periodic {
                    remaining.round().max(1.0) as u32
                } else {
                    (remaining - 1e-4).ceil().max(1.0) as u32
                };
                let total = (f64::from(effect.tick_accum) + f64::from(dt)).max(0.0);
                let ticks = ((total * 20.0 + 1e-7).floor() as u32).min(remaining_ticks);
                let left = remaining_ticks - ticks;
                let pulses_due = if effect.java_periodic {
                    let period = java_period(effect.kind,effect.amplifier).unwrap();
                    remaining_ticks / period - left / period
                } else if effect.kind == EffectKind::Nausea { 0 } else { ticks };
                if pulses_due != 0 { pulses.push((effect.kind, pulses_due)); }
                if left == 0 {
                    *slot = None;
                } else {
                    effect.remaining = left as f32 / 20.0;
                    effect.tick_accum = (total - f64::from(ticks) * 0.05).max(0.0) as f32;
                }
                continue;
            }
            // A parte do quadro depois da expiração não pode causar
            // cura ou dano. Mantém o pulso que cai no fim exato do efeito.
            let active = dt.min(effect.remaining);
            effect.remaining -= dt;
            if let Some(interval) = effect.pulse_interval() {
                let interval = f64::from(interval);
                let total = f64::from(effect.tick_accum) + f64::from(active);
                effect.tick_accum = if total < interval {
                    total as f32
                } else if total < 2.0 * interval {
                    pulses.push((effect.kind, 1));
                    (total - interval) as f32
                } else {
                    // Passo grande: conta sem iterar por pulso. O cast
                    // satura no limite representável da contagem.
                    pulses.push((effect.kind, (total / interval) as u32));
                    (total % interval) as f32
                };
            }
            if effect.remaining <= 0.0 {
                *slot = None;
            }
        }
        pulses
    }

    #[cfg(feature="experimental-hidden-effects")]
    pub(crate) fn replace_hidden_projection(&mut self,effect:ActiveEffect){
        if let Some(slot)=self.slots.iter_mut().find(|s|s.is_some_and(|e|e.kind==effect.kind)){*slot=Some(effect);}
        else if let Some(slot)=self.slots.iter_mut().find(|s|s.is_none()){*slot=Some(effect);}
    }
    pub fn remove(&mut self, kind: EffectKind) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.is_some_and(|e| e.kind == kind)) {
            *slot = None;
        }
    }

    pub fn clear(&mut self) {
        self.slots = [None; 23];
    }

    /// Restaura um efeito vindo do save, incluindo o resto do pulso
    /// periódico (regeneração/veneno), sem passar pela regra de
    /// substituição de `apply`.
    pub fn restore(&mut self, kind: EffectKind, amplifier: u8, remaining: f32, tick_accum: f32) {
        if kind.is_instant() || !remaining.is_finite() || remaining <= 0.0 {
            return;
        }
        let effect = ActiveEffect {
            kind,
            amplifier,
            remaining,
            tick_accum: if tick_accum.is_finite() { tick_accum.max(0.0) } else { 0.0 },
            java_periodic: false,
        };
        for slot in self.slots.iter_mut() {
            if slot.map(|e| e.kind) == Some(kind) {
                *slot = Some(effect);
                return;
            }
        }
        if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
            *slot = Some(effect);
        }
    }

    /// Multiplicador de velocidade de movimento (velocidade +20% por
    /// nível, lentidão −15% por nível, combinados).
    pub fn speed_multiplier(&self) -> f32 {
        let mut mult = 1.0f32;
        if let Some(amp) = self.amplifier(EffectKind::Speed) {
            mult *= 1.0 + 0.20 * (amp as f32 + 1.0);
        }
        if let Some(amp) = self.amplifier(EffectKind::Slowness) {
            mult *= (1.0 - 0.15 * (amp as f32 + 1.0)).max(0.1);
        }
        mult
    }

    /// Multiplicador do nado (só dentro d'água): Graça do
    /// Golfinho quase dobra a velocidade de natação (clássico).
    pub fn swim_multiplier(&self) -> f32 {
        if self.has(EffectKind::DolphinsGrace) {
            crate::golfinho::GRACE_SWIM_MULTIPLIER
        } else {
            1.0
        }
    }

    /// Bônus de dano corpo a corpo (força +3 por nível, fraqueza −4).
    pub fn attack_bonus(&self) -> f32 {
        let mut bonus = 0.0f32;
        if let Some(amp) = self.amplifier(EffectKind::Strength) {
            bonus += 3.0 * (amp as f32 + 1.0);
        }
        if let Some(amp) = self.amplifier(EffectKind::Weakness) {
            bonus -= 4.0 * (amp as f32 + 1.0);
        }
        bonus
    }

    /// Bônus de velocidade vertical do pulo (salto: ~+0,5 bloco por nível).
    pub fn jump_bonus(&self) -> f32 {
        match self.amplifier(EffectKind::Leaping) {
            Some(amp) => 1.6 * (amp as f32 + 1.0),
            None => 0.0,
        }
    }

    /// Multiplicador de velocidade de quebra: pressa +20% por nível,
    /// fadiga de mineração ×0,3 por nível (clássico: nível III do
    /// ancião deixa a quebra ~37× mais lenta).
    pub fn mining_multiplier(&self) -> f32 {
        // Poder do Condutor conta como pressa I (clássico), sem
        // somar com pressa de farol/poção: vale o maior.
        let amp = self
            .amplifier(EffectKind::Haste)
            .into_iter()
            .chain(self.has(EffectKind::ConduitPower).then_some(0))
            .max();
        let haste = match amp {
            Some(amp) => 1.0 + 0.20 * (amp as f32 + 1.0),
            None => 1.0,
        };
        #[cfg(all(test, feature="qa-mining-fatigue-exact"))]
        let fatigue = match self.amplifier(EffectKind::MiningFatigue) {
            Some(0) => 0.3,
            Some(1) => 0.09,
            Some(2) => 0.0027,
            Some(_) => 0.00081,
            None => 1.0,
        };
        #[cfg(not(all(test, feature="qa-mining-fatigue-exact")))]
        let fatigue = match self.amplifier(EffectKind::MiningFatigue) {
            Some(amp) => 0.3f32.powi(amp as i32 + 1),
            None => 1.0,
        };
        haste * fatigue
    }

    /// Fração do dano que a resistência deixa passar (−20% por nível).
    pub fn resistance_factor(&self) -> f32 {
        match self.amplifier(EffectKind::Resistance) {
            Some(amp) => (1.0 - 0.20 * (amp as f32 + 1.0)).clamp(0.0, 1.0),
            None => 1.0,
        }
    }
}

// ---- poções como itens ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PotionKind {
    Water,
    Awkward,
    Effect(EffectKind),
    /// Poção do mestre tartaruga: efeito duplo (lentidão +
    /// resistência), fora da grade 500+ — itens 2604..=2609
    /// (tartaruga.rs). Preparo: estranha + capacete de tartaruga.
    MestreTartaruga,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PotionVariant {
    Base,
    Extended,
    Strong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PotionSpec {
    pub kind: PotionKind,
    pub variant: PotionVariant,
    pub splash: bool,
}

/// Primeiro ID da faixa de poções (ver `item.rs`).
pub const POTION_ID_BASE: u16 = 500;
/// Tipos na ordem dos IDs: água, estranha e os 12 efeitos.
const POTION_KINDS: [PotionKind; 14] = [
    PotionKind::Water,
    PotionKind::Awkward,
    PotionKind::Effect(EffectKind::Healing),
    PotionKind::Effect(EffectKind::Harming),
    PotionKind::Effect(EffectKind::Regeneration),
    PotionKind::Effect(EffectKind::Strength),
    PotionKind::Effect(EffectKind::Speed),
    PotionKind::Effect(EffectKind::FireResistance),
    PotionKind::Effect(EffectKind::NightVision),
    PotionKind::Effect(EffectKind::WaterBreathing),
    PotionKind::Effect(EffectKind::Weakness),
    PotionKind::Effect(EffectKind::Poison),
    PotionKind::Effect(EffectKind::Slowness),
    PotionKind::Effect(EffectKind::Leaping),
];

impl PotionSpec {
    /// ID estável: base + ((tipo × 3 + variante) × 2 + arremessável).
    /// Combinações inválidas simplesmente não são registradas.
    pub fn item_id(self) -> ItemId {
        if self.kind == PotionKind::MestreTartaruga {
            let variant = match self.variant {
                PotionVariant::Base => 0,
                PotionVariant::Extended => 1,
                PotionVariant::Strong => 2,
            };
            return ItemId(crate::tartaruga::ITEM_POTION_FIRST.0 + variant * 2 + self.splash as u16);
        }
        let kind = POTION_KINDS.iter().position(|k| *k == self.kind).unwrap_or(0) as u16;
        let variant = match self.variant {
            PotionVariant::Base => 0,
            PotionVariant::Extended => 1,
            PotionVariant::Strong => 2,
        };
        ItemId(POTION_ID_BASE + (kind * 3 + variant) * 2 + self.splash as u16)
    }

    pub fn is_valid(self) -> bool {
        match self.kind {
            PotionKind::Water | PotionKind::Awkward => self.variant == PotionVariant::Base,
            // Base/longa/forte existem, como no clássico.
            PotionKind::MestreTartaruga => true,
            PotionKind::Effect(EffectKind::Hunger | EffectKind::Absorption | EffectKind::Nausea) => false,
            PotionKind::Effect(EffectKind::Healing | EffectKind::Harming) => {
                self.variant != PotionVariant::Extended
            }
            PotionKind::Effect(
                EffectKind::FireResistance
                | EffectKind::NightVision
                | EffectKind::WaterBreathing
                | EffectKind::Weakness,
            ) => self.variant != PotionVariant::Strong,
            PotionKind::Effect(_) => true,
        }
    }

    pub fn name(self) -> String {
        let base = match self.kind {
            PotionKind::Water => "garrafa com agua".to_string(),
            PotionKind::Awkward => "pocao estranha".to_string(),
            PotionKind::Effect(kind) => format!("pocao de {}", kind.name()),
            PotionKind::MestreTartaruga => "pocao do mestre tartaruga".to_string(),
        };
        let variant = match self.variant {
            PotionVariant::Base => "",
            PotionVariant::Extended => " longa",
            PotionVariant::Strong => {
                if self.kind == PotionKind::Effect(EffectKind::Slowness) {
                    " iv"
                } else {
                    " ii"
                }
            }
        };
        if self.splash && self.kind == PotionKind::MestreTartaruga {
            format!("pocao arremessavel do mestre tartaruga{variant}")
        } else if self.splash {
            format!("pocao arremessavel de {}{}", base.trim_start_matches("pocao de "), variant)
                .replace("pocao arremessavel de garrafa com agua", "garrafa arremessavel com agua")
                .replace("pocao arremessavel de pocao estranha", "pocao arremessavel estranha")
        } else {
            format!("{base}{variant}")
        }
    }

    pub fn color(self) -> [f32; 3] {
        match self.kind {
            PotionKind::Water => [0.25, 0.45, 0.92],
            PotionKind::Awkward => [0.55, 0.35, 0.75],
            PotionKind::Effect(kind) => kind.color(),
            PotionKind::MestreTartaruga => [0.30, 0.55, 0.52],
        }
    }

    /// (efeito, amplificador, duração em segundos) ao beber/arremessar.
    /// Instantâneo devolve duração 0 e o valor vai em `instant_amount`.
    /// Todos os efeitos da poção (mestre tartaruga tem dois).
    /// Quem aplica (beber/arremessar) usa esta lista; `effect()`
    /// segue sendo o efeito primário p/ HUD/compatibilidade.
    pub fn effects(self) -> [(EffectKind, u8, f32); 2] {
        if self.kind == PotionKind::MestreTartaruga {
            // Clássico: base lentidão IV + resistência III por
            // 20 s; longa dobra o tempo; forte sobe os dois
            // níveis (lentidão VI + resistência IV) por 20 s.
            // Arremessável rende 75% do tempo, como as demais.
            let factor = if self.splash { 0.75 } else { 1.0 };
            let (slow, resist, secs) = match self.variant {
                PotionVariant::Base => (3, 2, 20.0),
                PotionVariant::Extended => (3, 2, 40.0),
                PotionVariant::Strong => (5, 3, 20.0),
            };
            return [
                (EffectKind::Slowness, slow, secs * factor),
                (EffectKind::Resistance, resist, secs * factor),
            ];
        }
        let primary = self.effect().unwrap_or((EffectKind::Slowness, 0, 0.0));
        [primary, (EffectKind::Slowness, 0, 0.0)]
    }

    pub fn effect(self) -> Option<(EffectKind, u8, f32)> {
        if self.kind == PotionKind::MestreTartaruga {
            return Some(self.effects()[0]);
        }
        let PotionKind::Effect(kind) = self.kind else {
            return None;
        };
        let splash_factor = if self.splash { 0.75 } else { 1.0 };
        let (amplifier, duration) = match (kind, self.variant) {
            (EffectKind::Healing | EffectKind::Harming, PotionVariant::Strong) => (1, 0.0),
            (EffectKind::Healing | EffectKind::Harming, _) => (0, 0.0),
            (EffectKind::Regeneration | EffectKind::Poison, PotionVariant::Extended) => (0, 90.0),
            (EffectKind::Regeneration | EffectKind::Poison, PotionVariant::Strong) => (1, 22.0),
            (EffectKind::Regeneration | EffectKind::Poison, _) => (0, 45.0),
            (EffectKind::Strength | EffectKind::Speed | EffectKind::Leaping, PotionVariant::Extended) => {
                (0, 480.0)
            }
            (EffectKind::Strength | EffectKind::Speed | EffectKind::Leaping, PotionVariant::Strong) => {
                (1, 90.0)
            }
            (EffectKind::Strength | EffectKind::Speed | EffectKind::Leaping, _) => (0, 180.0),
            (
                EffectKind::FireResistance
                | EffectKind::NightVision
                | EffectKind::WaterBreathing,
                PotionVariant::Extended,
            ) => (0, 480.0),
            (
                EffectKind::FireResistance
                | EffectKind::NightVision
                | EffectKind::WaterBreathing,
                _,
            ) => (0, 180.0),
            (EffectKind::Weakness | EffectKind::Slowness, PotionVariant::Extended) => (0, 240.0),
            (EffectKind::Slowness, PotionVariant::Strong) => (3, 20.0),
            (EffectKind::Weakness | EffectKind::Slowness, _) => (0, 90.0),
            // Murcha/pressa/resistência não são poção (chefe e farol);
            // o braço só existe para o match fechar.
            (EffectKind::Wither | EffectKind::Haste | EffectKind::Resistance, _) => (0, 30.0),
            (EffectKind::Levitation, _) => (0, 10.0), // não é produzido na bancada
            (EffectKind::Hunger | EffectKind::Absorption | EffectKind::Nausea | EffectKind::MiningFatigue | EffectKind::Saturation | EffectKind::DolphinsGrace | EffectKind::ConduitPower, _) => return None,
        };
        Some((kind, amplifier, duration * splash_factor))
    }

    /// Cura/dano instantâneo da poção (antes do fator de distância
    /// da arremessável).
    pub fn instant_amount(self) -> f32 {
        match (self.kind, self.variant) {
            (PotionKind::Effect(EffectKind::Healing), PotionVariant::Strong) => 8.0,
            (PotionKind::Effect(EffectKind::Healing), _) => 4.0,
            (PotionKind::Effect(EffectKind::Harming), PotionVariant::Strong) => 12.0,
            (PotionKind::Effect(EffectKind::Harming), _) => 6.0,
            _ => 0.0,
        }
    }
}

/// Todas as variantes válidas, para o registro de itens.
pub fn all_potions() -> Vec<PotionSpec> {
    let mut out = Vec::new();
    for kind in POTION_KINDS.into_iter().chain([PotionKind::MestreTartaruga]) {
        for variant in [PotionVariant::Base, PotionVariant::Extended, PotionVariant::Strong] {
            for splash in [false, true] {
                let spec = PotionSpec { kind, variant, splash };
                if spec.is_valid() {
                    out.push(spec);
                }
            }
        }
    }
    out
}

/// A poção por trás de um item, se for poção (água inclusa).
pub fn potion_spec(item: ItemId) -> Option<PotionSpec> {
    if item == ITEM_WATER_BOTTLE {
        return Some(PotionSpec {
            kind: PotionKind::Water,
            variant: PotionVariant::Base,
            splash: false,
        });
    }
    if (crate::tartaruga::ITEM_POTION_FIRST.0..=crate::tartaruga::ITEM_POTION_LAST.0)
        .contains(&item.0)
    {
        let offset = item.0 - crate::tartaruga::ITEM_POTION_FIRST.0;
        return Some(PotionSpec {
            kind: PotionKind::MestreTartaruga,
            variant: match offset / 2 {
                0 => PotionVariant::Base,
                1 => PotionVariant::Extended,
                _ => PotionVariant::Strong,
            },
            splash: offset % 2 == 1,
        });
    }
    if item.0 < POTION_ID_BASE {
        return None;
    }
    let offset = item.0 - POTION_ID_BASE;
    let splash = offset % 2 == 1;
    let variant = match (offset / 2) % 3 {
        0 => PotionVariant::Base,
        1 => PotionVariant::Extended,
        _ => PotionVariant::Strong,
    };
    let kind = *POTION_KINDS.get((offset / 6) as usize)?;
    let spec = PotionSpec { kind, variant, splash };
    // Água na faixa 500 é a arremessável; a de beber é o item próprio.
    if kind == PotionKind::Water && !splash {
        return None;
    }
    spec.is_valid().then_some(spec)
}

pub fn is_potion(item: ItemId) -> bool {
    potion_spec(item).is_some()||crate::lingering::definition(item).is_some()
}

/// Item que representa a poção no inventário (água de beber tem ID
/// próprio fora da faixa, como os outros materiais).
pub fn potion_item(spec: PotionSpec) -> ItemId {
    if spec.kind == PotionKind::Water && !spec.splash {
        ITEM_WATER_BOTTLE
    } else {
        spec.item_id()
    }
}

// ---- receitas do suporte ----

/// Ingrediente que o suporte aceita no slot de cima.
pub fn is_brewing_ingredient(item: ItemId) -> bool {
    matches!(
        item,
        ITEM_NETHER_WART
            | ITEM_SUGAR
            | ITEM_SPIDER_EYE
            | ITEM_FERMENTED_SPIDER_EYE
            | ITEM_GHAST_TEAR
            | ITEM_GLISTENING_MELON
            | ITEM_GOLDEN_CARROT
            | ITEM_RABBIT_FOOT
            | ITEM_BLAZE_POWDER
            | ITEM_MAGMA_CREAM
            | ITEM_PUFFERFISH
            | ITEM_REDSTONE
            | ITEM_GLOWSTONE_DUST
            | ITEM_GUNPOWDER
            | crate::item::ITEM_DRAGON_BREATH
            | crate::item::ITEM_TURTLE_HELMET
    )
}

/// Garrafa que entra nos slots de baixo do suporte.
pub fn is_bottle(item: ItemId) -> bool {
    item == ITEM_GLASS_BOTTLE || is_potion(item)
}

/// Um passo de preparo: garrafa + ingrediente → garrafa nova, ou
/// `None` se a combinação não faz nada (ingrediente não é consumido).
pub fn brew_step(bottle: ItemId, ingredient: ItemId) -> Option<ItemId> {
    if ingredient==crate::item::ITEM_DRAGON_BREATH{return crate::lingering::from_splash(bottle);}
    if crate::lingering::definition(bottle).is_some(){
        // Only reference-verified lingering container conversion is
        // enabled in this front. Other ingredient mixes need their exact
        // Java potion table; do not inherit approximate legacy mixes.
        return None;
    }
    let spec = potion_spec(bottle)?;
    let out = |kind: PotionKind, variant: PotionVariant, splash: bool| {
        let next = PotionSpec { kind, variant, splash };
        next.is_valid().then(|| potion_item(next))
    };
    let effect = |kind: EffectKind| {
        out(PotionKind::Effect(kind), PotionVariant::Base, spec.splash)
    };
    match ingredient {
        ITEM_NETHER_WART => {
            if spec.kind == PotionKind::Water {
                out(PotionKind::Awkward, PotionVariant::Base, spec.splash)
            } else {
                None
            }
        }
        ITEM_GUNPOWDER => {
            if spec.splash {
                None
            } else {
                out(spec.kind, spec.variant, true)
            }
        }
        ITEM_REDSTONE => {
            if spec.variant == PotionVariant::Base {
                out(spec.kind, PotionVariant::Extended, spec.splash)
            } else {
                None
            }
        }
        ITEM_GLOWSTONE_DUST => {
            if spec.variant != PotionVariant::Strong {
                out(spec.kind, PotionVariant::Strong, spec.splash)
            } else {
                None
            }
        }
        ITEM_FERMENTED_SPIDER_EYE => match spec.kind {
            PotionKind::Water | PotionKind::Awkward => effect(EffectKind::Weakness),
            PotionKind::Effect(EffectKind::Speed) => {
                out(
                    PotionKind::Effect(EffectKind::Slowness),
                    if spec.variant == PotionVariant::Extended {
                        PotionVariant::Extended
                    } else {
                        PotionVariant::Base
                    },
                    spec.splash,
                )
            }
            PotionKind::Effect(EffectKind::Healing | EffectKind::Poison) => out(
                PotionKind::Effect(EffectKind::Harming),
                if spec.variant == PotionVariant::Strong {
                    PotionVariant::Strong
                } else {
                    PotionVariant::Base
                },
                spec.splash,
            ),
            _ => None,
        },
        _ => {
            // Ingredientes base só agem na poção estranha.
            if spec.kind != PotionKind::Awkward {
                return None;
            }
            match ingredient {
                ITEM_SUGAR => effect(EffectKind::Speed),
                ITEM_SPIDER_EYE => effect(EffectKind::Poison),
                ITEM_GHAST_TEAR => effect(EffectKind::Regeneration),
                ITEM_GLISTENING_MELON => effect(EffectKind::Healing),
                ITEM_GOLDEN_CARROT => effect(EffectKind::NightVision),
                ITEM_RABBIT_FOOT => effect(EffectKind::Leaping),
                ITEM_BLAZE_POWDER => effect(EffectKind::Strength),
                ITEM_MAGMA_CREAM => effect(EffectKind::FireResistance),
                ITEM_PUFFERFISH => effect(EffectKind::WaterBreathing),
                crate::item::ITEM_TURTLE_HELMET => {
                    out(PotionKind::MestreTartaruga, PotionVariant::Base, spec.splash)
                }
                _ => None,
            }
        }
    }
}

/// Estado de um suporte de poções colocado no mundo: ingrediente em
/// cima, combustível ao lado, até 3 garrafas embaixo. Prepara com a
/// tela fechada, igual à fornalha; persiste no save (v14).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrewingStandState {
    pub ingredient: Option<ItemStack>,
    pub fuel: Option<ItemStack>,
    pub bottles: [Option<ItemStack>; 3],
    /// Cargas de combustível restantes (1 pó de blaze = 20).
    pub fuel_charges: u8,
    /// Segundos restantes do preparo em andamento (0 = parado).
    pub brew_remaining: f32,
    /// Tipo que iniciou o preparo. Reconstruído ao abrir um save;
    /// não ocupa bytes porque o escritor invalida um preparo trocado.
    pub(crate) brewing_ingredient: Option<ItemId>,
}

impl Default for BrewingStandState {
    fn default() -> Self {
        Self::new()
    }
}

impl BrewingStandState {
    pub fn new() -> Self {
        Self {
            ingredient: None,
            fuel: None,
            bottles: [None; 3],
            fuel_charges: 0,
            brew_remaining: 0.0,
            brewing_ingredient: None,
        }
    }

    /// Dá para preparar agora? Precisa de ingrediente, pelo menos uma
    /// garrafa que transforme e combustível (carga ou pó no slot).
    pub fn can_brew(&self) -> bool {
        self.can_brew_with(brew_step)
    }

    fn can_brew_with(&self, step: impl Fn(ItemId, ItemId) -> Option<ItemId>) -> bool {
        let Some(ingredient) = self.ingredient else { return false };
        if self.fuel_charges == 0
            && self.fuel.map(|f| f.item) != Some(ITEM_BLAZE_POWDER)
        {
            return false;
        }
        self.bottles
            .iter()
            .flatten()
            .any(|b| b.count == 1 && step(b.item, ingredient.item).is_some())
    }

    fn ingredient_changed(&self) -> bool {
        self.brewing_ingredient.is_some()
            && self.ingredient.map(|stack| stack.item) != self.brewing_ingredient
    }

    pub(crate) fn remaining_for_save(&self) -> f32 {
        if self.ingredient_changed() { 0.0 } else { self.brew_remaining }
    }

    /// Fração do preparo concluída (0..1) para a barra da tela.
    pub fn progress(&self) -> f32 {
        if self.brew_remaining <= 0.0 {
            0.0
        } else {
            (1.0 - self.brew_remaining / BREW_SECS).clamp(0.0, 1.0)
        }
    }

    /// Avança o preparo. Devolve true no passo em que concluiu um
    /// preparo (para som/aviso da casca). Conservação: ingrediente e
    /// carga só são gastos na conclusão, e só garrafa que transforma
    /// muda — as outras ficam intactas.
    pub fn tick(&mut self,dt:f32)->bool{
        // This legacy API has no world position to drop a remainder.
        // Never silently discard a bottle from a multi-item ingredient.
        if self.ingredient.is_some_and(|s|s.item==crate::item::ITEM_DRAGON_BREATH&&s.count>1){return false;}
        self.tick_with_remainder(dt).0
    }
    pub fn tick_with_remainder(&mut self,dt:f32)->(bool,Option<ItemStack>){
        self.tick_with_rule_remainder(dt,brew_step,true)
    }

    pub(crate) fn tick_with_rule(
        &mut self, dt: f32, step: impl Fn(ItemId, ItemId) -> Option<ItemId> + Copy,
    ) -> bool {
        if self.ingredient.is_some_and(|s|s.item==crate::item::ITEM_DRAGON_BREATH&&s.count>1){return false;}
        self.tick_with_rule_remainder(dt,step,true).0
    }
    /// Own the ground-remainder transaction. At the save archive cap,
    /// defer stacked dragon breath; do not consume fuel/breath, change
    /// bottles or create an unsavable drop. No capacity is needed when
    /// the ingredient slot itself receives the last empty glass bottle.
    pub fn tick_in_world(&mut self,dt:f32,pos:crate::math::IVec3,drops:&mut Vec<crate::drops::DroppedItem>)->bool{
        let room=drops.len()<crate::drops::DROP_ARCHIVE_LIMIT;
        let (done,remainder)=self.tick_with_rule_remainder(dt,brew_step,room);
        if let Some(stack)=remainder{
            debug_assert!(room);
            drops.push(crate::drops::DroppedItem::from_block(stack,pos));
        }
        done
    }
    fn tick_with_rule_remainder(&mut self,dt:f32,step:impl Fn(ItemId,ItemId)->Option<ItemId>+Copy,room:bool)->(bool,Option<ItemStack>){
        if dt <= 0.0 {
            return (false,None);
        }
        if self.ingredient_changed() || !self.can_brew_with(step) {
            self.brew_remaining = 0.0;
            self.brewing_ingredient = None;
            return (false,None);
        }
        if !room&&self.ingredient.is_some_and(|s|s.item==crate::item::ITEM_DRAGON_BREATH&&s.count>1){
            return (false,None);
        }
        if self.brew_remaining <= 0.0 {
            // Começando: se não há carga, consome 1 pó de blaze do
            // slot de combustível e enche as cargas.
            if self.fuel_charges == 0 {
                if let Some(fuel) = self.fuel.as_mut() {
                    fuel.count -= 1;
                    if fuel.count == 0 {
                        self.fuel = None;
                    }
                }
                self.fuel_charges = BREWS_PER_BLAZE_POWDER;
            }
            self.brew_remaining = BREW_SECS;
            self.brewing_ingredient = self.ingredient.map(|stack| stack.item);
        }
        self.brew_remaining -= dt;
        if self.brew_remaining > 0.0 {
            return (false,None);
        }
        self.brew_remaining = 0.0;
        self.brewing_ingredient = None;
        let Some(ingredient) = self.ingredient else { return (false,None) };
        let mut transformed = false;let mut remainder=None;
        for bottle in self.bottles.iter_mut() {
            if let Some(stack) = bottle {
                // Pilha com mais de 1 garrafa nunca transforma: a tela
                // só aceita 1 por slot e o núcleo não destrói itens.
                if stack.count == 1 {
                    if let Some(next) = step(stack.item, ingredient.item) {
                        stack.item = next;
                        stack.count = 1;
                        transformed = true;
                    }
                }
            }
        }
        if transformed {
            self.fuel_charges = self.fuel_charges.saturating_sub(1);
            if let Some(ing) = self.ingredient.as_mut() {
                ing.count -= 1;
                if ingredient.item==crate::item::ITEM_DRAGON_BREATH{
                    let bottle=ItemStack{item:crate::item::ITEM_GLASS_BOTTLE,count:1,durability:None,enchants:crate::enchant::EnchantSet::new(),trim:None,name:None,shulker_box:None,hive_payload:None,fish_bucket_health:None, #[cfg(feature="qa-item-components-live")] components:crate::item::ItemComponents::EMPTY};
                    if ing.count==0{self.ingredient=Some(bottle);}else{remainder=Some(bottle);}
                }else if ing.count==0{self.ingredient=None;}

            }
        }
        (transformed,remainder)
    }

    /// Tudo que cai ao quebrar o suporte (ingrediente, combustível e
    /// garrafas; carga restante se perde, como no clássico).
    pub fn take_contents(&mut self) -> Vec<ItemStack> {
        let mut out = Vec::new();
        if let Some(stack) = self.ingredient.take() {
            out.push(stack);
        }
        if let Some(stack) = self.fuel.take() {
            out.push(stack);
        }
        for bottle in self.bottles.iter_mut() {
            if let Some(stack) = bottle.take() {
                out.push(stack);
            }
        }
        self.fuel_charges = 0;
        self.brew_remaining = 0.0;
        self.brewing_ingredient = None;
        out
    }
}

// ---- aplicar efeitos ----

/// Aplica o efeito de uma poção no jogador. Instantâneo cura/machuca
/// na hora; o resto entra no conjunto de efeitos ativos.
pub fn apply_potion_to_player(survival: &mut SurvivalState, spec: PotionSpec, factor: f32) {
    // Efeito duplo do mestre tartaruga: aplica os dois.
    if spec.kind == PotionKind::MestreTartaruga {
        for (kind, amplifier, duration) in spec.effects() {
            survival.apply_player_effect(kind, amplifier, duration * factor.clamp(0.0, 1.0));
        }
        return;
    }
    let Some((kind, amplifier, duration)) = spec.effect() else {
        return;
    };
    if kind.is_instant() {
        // Java's indirect instantaneous application rounds at the point
        // of applying the effect, not before the distance multiplier.
        let delta=instant_health_delta(kind,amplifier,factor,false);
        if delta>0. {survival.health=(survival.health+delta).min(crate::survival::MAX_HEALTH);}
        else if delta<0. {survival.damage(-delta);}
    } else {
        survival.apply_player_effect(kind, amplifier, duration * factor.clamp(0.0, 1.0));
    }
}

/// Java's magic damage source depends on presence of the direct entity;
/// owner is separate from the direct cloud/potion. Unknown owner must
/// remain unknown, never be silently converted to Player.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum InstantSource {
    Magic,
    IndirectMagic { owner: crate::endgame::ProjectileOrigin },
}
#[derive(Debug,Clone,Copy,PartialEq)]
pub enum InstantOutcome {
    Heal(f32),
    Damage { amount:f32, source:InstantSource },
}
/// Verified Java 1.21.1 HealOrHarmMobEffect arithmetic for the four
/// canonical potions (amplifier 0/1). Arbitrary custom levels are outside
/// the supported registry. Use factor=1 for effect ticks, factor=.5 for
/// AreaEffectCloud's instantaneous path, and the splash solver's factor
/// for thrown potions. No special protection/kill attribution is
/// implied by this calculation alone.
pub fn instant_outcome(kind:EffectKind,amplifier:u8,factor:f64,inverted:bool,source:InstantSource)->Option<InstantOutcome>{
    if !kind.is_instant()||amplifier>1||!factor.is_finite()||!(0.0..=1.0).contains(&factor){return None;}
    let heals=(kind==EffectKind::Healing)!=inverted;
    let nominal=(if heals{4u32}else{6u32})<<amplifier;
    let amount=(factor*f64::from(nominal)+0.5) as u32 as f32;
    Some(if heals{InstantOutcome::Heal(amount)}else{InstantOutcome::Damage{amount,source}})
}
fn instant_health_delta(kind: EffectKind, amplifier: u8, factor: f32, undead: bool) -> f32 {
    match instant_outcome(kind,amplifier,f64::from(factor),undead,InstantSource::Magic){
        Some(InstantOutcome::Heal(n))=>n,Some(InstantOutcome::Damage{amount,..})=>-amount,None=>0.,
    }
}

/// LivingEntity.isInvertedHealAndHarm uses the local entity-type tag.
/// Java 1.21.1 vanilla tag points at undead; fallback is restricted to
/// the six undead kinds currently represented by ordinary Mob.
fn inverted_heal_and_harm(kind:MobKind,tags:Option<&crate::vanilla_data::TagBake>)->bool{
    tags.and_then(|t|t.get("entity_type","inverted_healing_and_harm"))
        .map_or_else(||matches!(kind,MobKind::Zombie|MobKind::Husk|MobKind::PigZombie|MobKind::Skeleton|MobKind::Stray|MobKind::WitherSkeleton),|tag|tag.mobs.contains(&kind))
}

fn ignores_poison_and_regen(kind: MobKind, tags: Option<&crate::vanilla_data::TagBake>) -> bool {
    tags.and_then(|t| t.get("entity_type", "ignores_poison_and_regen"))
        .map_or_else(|| matches!(kind, MobKind::Zombie | MobKind::Husk | MobKind::PigZombie |
            MobKind::Skeleton | MobKind::Stray | MobKind::WitherSkeleton), |tag| tag.mobs.contains(&kind))
}

#[cfg(test)]
mod poison_regen_tag_test {
    use super::*;
    use crate::vanilla_data::{ResolvedTag,TagBake};
    #[test]
    fn tag_local_e_fallback_nao_releem_jar() {
        for kind in [MobKind::Zombie,MobKind::PigZombie,MobKind::Skeleton,MobKind::WitherSkeleton] {
            assert!(ignores_poison_and_regen(kind,None));
        }
        assert!(!ignores_poison_and_regen(MobKind::Cow,None));
        let mut data=TagBake::default();
        let mut tag=ResolvedTag::default();
        tag.mobs.insert(MobKind::Cow);
        data.by_key.insert("entity_type/ignores_poison_and_regen".into(),tag);
        // Fixture sintética prova que a decisão é da tag carregada,
        // e não um novo hardcode. Não representa a tag real da Mojang.
        assert!(ignores_poison_and_regen(MobKind::Cow,Some(&data)));
        assert!(!ignores_poison_and_regen(MobKind::Zombie,Some(&data)));
        println!("JAVA_EFFECT_LOCAL_TAG_OK fallback=4 loaded_override=2");
    }
}

/// Aplica o efeito de uma poção num mob (arremessável). Devolve true
/// se o mob morreu do efeito instantâneo.
pub fn apply_potion_to_mob(mob: &mut Mob, spec: PotionSpec, factor: f32) -> bool {
    if spec.kind == PotionKind::MestreTartaruga {
        if mob.health <= 0.0 {
            return false;
        }
        for (kind, amplifier, duration) in spec.effects() {
            mob.effects.apply_java_duration(kind, amplifier, duration * factor.clamp(0.0, 1.0));
        }
        return false;
    }
    let Some((kind, amplifier, duration)) = spec.effect() else {
        return false;
    };
    if mob.health <= 0.0 {
        return false;
    }
    // Java 1.20.5+ usa a tag entity_type/ignores_poison_and_regen.
    // Reutiliza a tag local já convertida, sem reler arquivos em jogo.
    if kind==EffectKind::Poison&&mob.kind==MobKind::CaveSpider{return false;}
    if matches!(kind, EffectKind::Poison | EffectKind::Regeneration) {
        if ignores_poison_and_regen(mob.kind, crate::vanilla_data::global().map(|d| &d.tags)) {
            return false;
        }
    }
    if kind.is_instant() {
        let undead=inverted_heal_and_harm(mob.kind,crate::vanilla_data::global().map(|d|&d.tags));
        let delta = instant_health_delta(kind, amplifier, factor, undead);
        if delta > 0.0 {
            mob.health = (mob.health + delta).min(mob.def().max_health);
            false
        } else {
            mob.hurt(-delta*if mob.kind==MobKind::Witch{0.15}else{1.}, Vec3::ZERO)
        }
    } else {
        mob.effects.apply_java_duration(kind, amplifier, duration * factor.clamp(0.0, 1.0));
        false
    }
}

/// A garrafa quebra antes do efeito: dano mágico não é dano de flecha.
/// A invulnerabilidade inicial do Wither continua valendo.
pub fn apply_potion_to_wither(boss: &mut WitherBoss, spec: PotionSpec, factor: f32) -> bool {
    let Some((kind, amplifier, _)) = spec.effect() else {
        return false;
    };
    if boss.health <= 0.0 {
        return false;
    }
    let delta = instant_health_delta(kind, amplifier, factor, true);
    if delta > 0.0 {
        boss.health = (boss.health + delta).min(WITHER_MAX_HEALTH);
        false
    } else {
        boss.hurt(-delta, false)
    }
}

/// Fator de força da arremessável pela distância ao centro da
/// explosão: 1 no centro, 0 na borda do raio (clássico aproximado).
pub fn splash_factor(distance: f32) -> f32 {
    (1.0 - distance / SPLASH_RADIUS).clamp(0.0, 1.0)
}

/// Quem foi atingido por uma arremessável que quebrou em `center`:
/// devolve os índices dos mobs no raio com o fator de cada um. O
/// jogador a casca trata à parte (posição própria).
pub fn splash_targets(center: Vec3, mobs: &[Mob]) -> Vec<(usize, f32)> {
    mobs.iter()
        .enumerate()
        .filter_map(|(i, mob)| {
            let mob_center = mob.pos + Vec3::new(0.0, mob.def().height * 0.5, 0.0);
            let dist = (mob_center - center).length();
            (dist <= SPLASH_RADIUS).then(|| (i, splash_factor(dist)))
        })
        .collect()
}
/// Tipped-arrow potion effect after an accepted damage event. Reuses
/// the existing status/instant effect engine rather than brewing math.
pub fn apply_arrow_effect_to_player(survival:&mut SurvivalState,e:crate::tipped_arrow::ArrowEffect){
    if !crate::tipped_arrow::valid(e)||survival.is_dead(){return;}
    if e.kind.is_instant(){
        let delta=instant_health_delta(e.kind,e.amplifier,1.,false);
        if delta>0.{survival.health=(survival.health+delta).min(crate::survival::MAX_HEALTH);}
        else if delta<0.{survival.damage(-delta);}
    }else{survival.effects.apply_java_duration(e.kind,e.amplifier,e.ticks as f32/20.);}
}
pub fn apply_arrow_effect_to_mob(mob:&mut Mob,e:crate::tipped_arrow::ArrowEffect)->bool{
    if !crate::tipped_arrow::valid(e)||mob.health<=0.{return false;}
    if e.kind==EffectKind::Poison&&mob.kind==MobKind::CaveSpider{return false;}
    if matches!(e.kind,EffectKind::Poison|EffectKind::Regeneration)&&ignores_poison_and_regen(mob.kind,crate::vanilla_data::global().map(|d|&d.tags)){return false;}
    if e.kind.is_instant(){
        let undead=inverted_heal_and_harm(mob.kind,crate::vanilla_data::global().map(|d|&d.tags));
        let delta=instant_health_delta(e.kind,e.amplifier,1.,undead);
        if delta>0.{mob.health=(mob.health+delta).min(mob.def().max_health);false}
        else{mob.hurt(-delta*if mob.kind==MobKind::Witch{0.15}else{1.},Vec3::ZERO)}
    }else{mob.effects.apply_java_duration(e.kind,e.amplifier,e.ticks as f32/20.);false}
}

/// Lingering cloud checks target eligibility before consuming radius.
pub fn lingering_mob_eligible(mob:&Mob,kind:EffectKind)->bool{
    mob.health>0.&&mob.health.is_finite()&&!(kind==EffectKind::Poison&&matches!(mob.kind,MobKind::Spider|MobKind::CaveSpider))
    &&!(matches!(kind,EffectKind::Poison|EffectKind::Regeneration)&&ignores_poison_and_regen(mob.kind,crate::vanilla_data::global().map(|d|&d.tags)))
}

#[cfg(test)]
#[test]
fn dragon_breath_remainder_at_archive_cap(){
    use crate::{block::BREWING_STAND,drops::{DroppedItem,DROP_ARCHIVE_LIMIT},item::{ItemRegistry,ITEM_DRAGON_BREATH,ITEM_GLASS_BOTTLE,ITEM_ARROW},
        math::IVec3,world::World,save::{SaveExtras,game_to_bytes_extras,game_from_bytes}};
    use std::collections::HashMap;
    let reg=ItemRegistry::new();let at=IVec3::new(1,150,1);
    let splash=potion_item(PotionSpec{kind:PotionKind::Effect(EffectKind::Slowness),variant:PotionVariant::Base,splash:true});
    let mut stand=BrewingStandState::new();stand.ingredient=Some(ItemStack::new(&reg,ITEM_DRAGON_BREATH,2));
    stand.fuel=Some(ItemStack::new(&reg,ITEM_BLAZE_POWDER,1));stand.bottles[0]=Some(ItemStack::new(&reg,splash,1));
    let mut drops=vec![DroppedItem::from_block(ItemStack::new(&reg,ITEM_ARROW,1),at);DROP_ARCHIVE_LIMIT];
    let initial=stand;for _ in 0..410{assert!(!stand.tick_in_world(0.05,at,&mut drops));}
    assert_eq!(stand,initial);assert_eq!(drops.len(),DROP_ARCHIVE_LIMIT);
    // Start one brew, then the last available record is occupied by a
    // distinct producer. The in-progress brew must freeze, not reset.
    drops.pop();assert!(!stand.tick_in_world(10.,at,&mut drops));assert!(stand.brew_remaining>0.);
    drops.push(DroppedItem::from_block(ItemStack::new(&reg,ITEM_ARROW,1),at));let pending=stand;
    for _ in 0..410{assert!(!stand.tick_in_world(0.05,at,&mut drops));}
    assert_eq!(stand,pending);assert_eq!(drops.len(),DROP_ARCHIVE_LIMIT);
    let mut world=World::new(908);world.set_block_quiet(at,BREWING_STAND);
    world.set_drop_records(&drops,&reg).unwrap();
    let save_roundtrip=|world:&World,stand:BrewingStandState|{
        let brewing=HashMap::from([(at,stand)]);
        let furnaces=HashMap::new();let chests=HashMap::new();let buttons=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
        let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,
            tech:None,village:None,endgame:None,structures:None,brewing:Some(&brewing),wither:None,beacons:None};
        game_from_bytes(&game_to_bytes_extras(world,None,&extras)).unwrap()
    };
    let mut loaded=save_roundtrip(&world,stand);assert_eq!(loaded.world.drop_records().len(),DROP_ARCHIVE_LIMIT);
    stand=loaded.brewing[&at];assert_eq!(stand,pending);
    drops=loaded.world.take_drop_records();drops.pop();assert!(stand.tick_in_world(10.1,at,&mut drops));
    assert_eq!(drops.len(),DROP_ARCHIVE_LIMIT);assert_eq!(drops.last().unwrap().stack.item,ITEM_GLASS_BOTTLE);
    assert_eq!(stand.ingredient.unwrap().count,1);
    assert!(crate::lingering::definition(stand.bottles[0].unwrap().item).is_some());
    let mut rival=initial;assert!(!rival.tick_in_world(BREW_SECS+0.1,at+IVec3::new(1,0,0),&mut drops));
    assert_eq!(rival,initial);assert_eq!(drops.len(),DROP_ARCHIVE_LIMIT);
    // Last breath replaces the ingredient slot even at capacity; it
    // must not be blocked or emit a second drop.
    stand.bottles[0]=Some(ItemStack::new(&reg,splash,1));assert!(stand.tick_in_world(BREW_SECS+0.1,at,&mut drops));
    assert_eq!(stand.ingredient.unwrap().item,ITEM_GLASS_BOTTLE);assert_eq!(drops.len(),DROP_ARCHIVE_LIMIT);
    world.set_drop_records(&drops,&reg).unwrap();let loaded=save_roundtrip(&world,stand);
    assert_eq!(loaded.world.drop_records().len(),DROP_ARCHIVE_LIMIT);
    assert_eq!(loaded.brewing[&at].ingredient.unwrap().item,ITEM_GLASS_BOTTLE);
    assert_eq!(loaded.world.drop_records().iter().filter(|d|d.stack.item==ITEM_GLASS_BOTTLE).count(),1);
    println!("BREATH_REMAINDER_CAP_OK limit=4096 deferred_idle=1 deferred_active=1 reopens=2 remainder_drop=1 remainder_slot=1 contested=1 lost=0");
}

#[cfg(test)]
mod instant_java_tests{
    use super::*;
    use crate::endgame::ProjectileOrigin;
    #[test]
    fn instant_java_amount_and_attribution(){
        use InstantOutcome::*;
        use InstantSource::*;
        let sources=[Magic,IndirectMagic{owner:ProjectileOrigin::Player},IndirectMagic{owner:ProjectileOrigin::Unknown}];
        for source in sources{
            for (kind,inverted,heal) in [(EffectKind::Healing,false,true),(EffectKind::Harming,true,true),(EffectKind::Harming,false,false),(EffectKind::Healing,true,false)]{
                for amp in 0..=1{
                    let base=(if heal{4u32}else{6u32})<<amp;
                    for n in 0..=128{
                        let factor=f64::from(n)/128.;
                        let expected=((factor*f64::from(base))+0.5).floor() as f32;
                        let outcome=instant_outcome(kind,amp,factor,inverted,source);
                        assert_eq!(outcome,Some(if heal{Heal(expected)}else{Damage{amount:expected,source}}));
                    }
                }
            }
        }
        assert_eq!(instant_outcome(EffectKind::Harming,1,0.5,false,Magic),Some(Damage{amount:6.,source:Magic}));
        assert_eq!(instant_outcome(EffectKind::Healing,0,0.5,true,Magic),Some(Damage{amount:3.,source:Magic}));
        assert_eq!(instant_outcome(EffectKind::Harming,0,0.5,true,Magic),Some(Heal(2.)));
        for bad in [-1.,f64::NAN,f64::INFINITY,1.1]{assert_eq!(instant_outcome(EffectKind::Healing,0,bad,false,Magic),None);}
        assert_eq!(instant_outcome(EffectKind::Poison,0,1.,false,Magic),None);
        assert_eq!(instant_outcome(EffectKind::Healing,2,1.,false,Magic),None);
        println!("INSTANT_CORE_OK cases=3096 sources=3 inversion=1 cloud_factor=.5 custom_refused=1");
    }
    #[test]
    fn instant_local_inversion_tag(){
        use crate::vanilla_data::{TagBake,ResolvedTag};
        for kind in [MobKind::Zombie,MobKind::Husk,MobKind::PigZombie,MobKind::Skeleton,MobKind::Stray,MobKind::WitherSkeleton]{
            assert!(inverted_heal_and_harm(kind,None));
        }
        assert!(!inverted_heal_and_harm(MobKind::Cow,None));
        let mut tags=TagBake::default();let mut tag=ResolvedTag::default();tag.mobs.insert(MobKind::Cow);
        tags.by_key.insert("entity_type/inverted_healing_and_harm".into(),tag);
        assert!(inverted_heal_and_harm(MobKind::Cow,Some(&tags)));
        assert!(!inverted_heal_and_harm(MobKind::Zombie,Some(&tags)));
        println!("INSTANT_INVERSION_TAG_OK fallback=6 local_override=2");
    }
    #[test]
    fn instant_player_rounds_like_java(){
        let mut p=SurvivalState::new();p.mode=crate::survival::GameMode::Survival;p.health=10.;
        let spec=|kind|PotionSpec{kind:PotionKind::Effect(kind),variant:PotionVariant::Base,splash:true};
        apply_potion_to_player(&mut p,spec(EffectKind::Healing),0.13);assert_eq!(p.health,11.);
        apply_potion_to_player(&mut p,spec(EffectKind::Harming),0.24);assert_eq!(p.health,10.);
        apply_potion_to_player(&mut p,spec(EffectKind::Healing),0.1);assert_eq!(p.health,10.);
        apply_potion_to_player(&mut p,spec(EffectKind::Healing),f32::NAN);assert_eq!(p.health,10.);
        println!("INSTANT_PLAYER_ROUND_OK healing=.13 damage=.24 below_half=1 nan_refused=1");
    }
}
