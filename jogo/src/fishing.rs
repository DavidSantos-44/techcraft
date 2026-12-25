//! Núcleo headless de pesca. Um passo por tick fixo de 50 ms; sem GPU, save
//! da boia, assets, acesso ao disco ou dependências novas.
use crate::{
    block,
    math::{IVec3, Vec3},
    world::World,
};

pub const TICK_SECS: f32 = 0.05;
pub const MAX_REACH: f32 = 32.0;
pub const MIN_WAIT: u16 = 100;
pub const MAX_WAIT: u16 = 600;
pub const BITE_TICKS: u16 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Catch {
    Fish,
    Salmon,
    TropicalFish,
    Pufferfish,
    Junk,
    Treasure,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterCell {
    Unloaded,
    Air,
    #[cfg(feature="qa-lily-pad")]
    LilyPad,
    /// Bloco-fonte: pode compor a área de tesouro.
    Water,
    /// Água lateral ou em queda: a boia funciona, mas não vale para tesouro.
    FlowingWater,
    Obstacle,
}
impl WaterCell {
    fn is_water(self) -> bool {
        matches!(self, Self::Water | Self::FlowingWater)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Cast,
    Waiting,
    Biting,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    None,
    Landed,
    Bite,
    MissedBite,
    Cancelled,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reel {
    Idle,
    Empty,
    Cancelled,
    Caught(Catch),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastError {
    AlreadyActive,
    InvalidAim,
}

/// O mesmo identificador de contexto deve permanecer durante um lance.
/// A UI o troca a cada entrada/saída de dimensão ou abertura de save,
/// mesmo quando a seed coincide.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub epoch: u64,
    pub actor: Vec3,
    pub rod_held: bool,
}

#[derive(Clone, Copy, Debug)]
enum State {
    Idle,
    Flight { pos: Vec3, vel: Vec3, age: u8 },
    Float { pos: Vec3, wait: u16, bite: bool },
    #[cfg(feature="qa-rod-runtime-room")]
    QaFloat{pos:Vec3},
}

#[derive(Clone, Copy, Debug)]
pub struct Fishing {
    state: State,
    prev_flight_pos: Option<Vec3>,
    epoch: u64,
    rng: u64,
    #[cfg(feature="qa-rod-runtime-room")]
    qa_rod:Option<rod_component_qa::Rod>,
}
impl Fishing {
    pub fn new(seed: u64) -> Self {
        Self {
            state: State::Idle,
            prev_flight_pos: None,
            epoch: 0,
            rng: seed,
            #[cfg(feature="qa-rod-runtime-room")]
            qa_rod:None,
        }
    }

    pub fn phase(&self) -> Phase {
        match self.state {
            State::Idle => Phase::Idle,
            State::Flight { .. } => Phase::Cast,
            State::Float { bite: false, .. } => Phase::Waiting,
            State::Float { bite: true, .. } => Phase::Biting,
            #[cfg(feature="qa-rod-runtime-room")]
            State::QaFloat{..}=>if self.qa_rod.as_ref().is_some_and(|r|r.clock.biting()){Phase::Biting}else{Phase::Waiting},
        }
    }
    pub fn bobber(&self) -> Option<Vec3> {
        match self.state {
            State::Idle => None,
            State::Flight { pos, .. } | State::Float { pos, .. } => Some(pos),
            #[cfg(feature="qa-rod-runtime-room")]
            State::QaFloat{pos}=>Some(pos),
        }
    }
    /// Posição para desenhar a boia entre ticks, sem prever colisão
    /// nem alterar a posição discreta usada pelas regras da pesca.
    pub fn visual_bobber(&self, fraction: f32) -> Option<Vec3> {
        let pos=self.bobber()?;
        let Some(prev)=self.prev_flight_pos else { return Some(pos); };
        if !matches!(self.state,State::Flight { .. }) || !fraction.is_finite() {
            return Some(pos);
        }
        Some(prev+(pos-prev)*fraction.clamp(0.,1.))
    }
    pub fn cancel(&mut self) {
        self.state = State::Idle;
        self.prev_flight_pos = None;
        #[cfg(feature="qa-rod-runtime-room")]
        {self.qa_rod=None;}
    }
    pub fn cast(&mut self, ctx: Context, eye: Vec3, aim: Vec3) -> Result<(), CastError> {
        if self.bobber().is_some() {
            return Err(CastError::AlreadyActive);
        }
        let length = aim.length();
        if !ctx.rod_held || !at_reach(ctx.actor, eye) || !length.is_finite() || length < 0.01 {
            return Err(CastError::InvalidAim);
        }
        self.epoch = ctx.epoch;
        #[cfg(feature="qa-rod-runtime-room")]
        {self.qa_rod=None;}
        self.prev_flight_pos = None;
        self.state = State::Flight {
            pos: eye,
            vel: aim.normalized() * 16.0,
            age: 0,
        };
        Ok(())
    }

    fn draw(&mut self) -> u64 {
        // SplitMix64 local à sessão; sem RNG global nem dependência de relógio.
        self.rng = self.rng.wrapping_add(0x9e3779b97f4a7c15);
        let r = (self.rng ^ (self.rng >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let r = (r ^ (r >> 27)).wrapping_mul(0x94d049bb133111eb);
        r ^ (r >> 31)
    }
    fn roll(&mut self, max: u16) -> u16 {
        (self.draw() % u64::from(max)) as u16
    }
    fn waiting(&mut self) -> u16 {
        MIN_WAIT + self.roll(MAX_WAIT - MIN_WAIT + 1)
    }
    fn valid(&self, ctx: Context, pos: Vec3) -> bool {
        self.epoch == ctx.epoch && ctx.rod_held && at_reach(ctx.actor, pos)
    }

    pub fn tick(&mut self, ctx: Context, cell: impl Fn(IVec3) -> WaterCell) -> Tick {
        let Some(pos) = self.bobber() else {
            return Tick::None;
        };
        if !self.valid(ctx, pos) {
            self.cancel();
            return Tick::Cancelled;
        }
        match self.state {
            State::Idle => Tick::None,
            State::Flight { vel, age, .. } => {
                if age >= 40 {
                    self.cancel();
                    return Tick::Cancelled;
                }
                // Limita intervalo de varredura a 25 cm para não saltar
                // um bloco sólido ou superfície entre dois ticks.
                let delta = vel * TICK_SECS;
                let steps = (delta.length() / 0.25).ceil().max(1.0) as u8;
                for i in 1..=steps {
                    let next = pos + delta * (f32::from(i) / f32::from(steps));
                    if !self.valid(ctx, next) {
                        self.cancel();
                        return Tick::Cancelled;
                    }
                    match cell(next.block_pos()) {
                        WaterCell::Air => {}
                        WaterCell::Water | WaterCell::FlowingWater if afloat(next.block_pos(), &cell) => {
                            let p = next.block_pos();
                            self.prev_flight_pos=None;
                            let float_pos=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
                            #[cfg(feature="qa-rod-runtime-room")]
                            if self.qa_rod.is_some(){self.state=State::QaFloat{pos:float_pos};return Tick::Landed;}
                            self.state = State::Float {pos:float_pos,wait:self.waiting(),bite:false};
                            return Tick::Landed;
                        }
                        _ => {
                            self.cancel();
                            return Tick::Cancelled;
                        }
                    }
                }
                self.prev_flight_pos=Some(pos);
                self.state = State::Flight {
                    pos: pos + delta,
                    vel: vel + Vec3::new(0.0, -12.0 * TICK_SECS, 0.0),
                    age: age + 1,
                };
                Tick::None
            }
            #[cfg(feature="qa-rod-runtime-room")]
            State::QaFloat{pos}=>self.tick_qa_float(pos,&cell),
            State::Float { wait, bite, .. } => {
                if !afloat(pos.block_pos(), &cell) {
                    self.cancel();
                    return Tick::Cancelled;
                }
                let (wait, bite, event) = match (wait, bite) {
                    (1, false) => (BITE_TICKS, true, Tick::Bite),
                    (1, true) => (self.waiting(), false, Tick::MissedBite),
                    (n, b) => (n - 1, b, Tick::None),
                };
                self.state = State::Float { pos, wait, bite };
                event
            }
        }
    }

    /// A recolha encerra a sessão UMA vez; só devolve resultado se ainda
    /// estiver molhada, no mundo correto e dentro da janela de mordida.
    pub fn reel(&mut self, ctx: Context, cell: impl Fn(IVec3) -> WaterCell) -> Reel {
        self.reel_with_fish(ctx, cell, None)
    }

    pub fn reel_with_fish(
        &mut self,
        ctx: Context,
        cell: impl Fn(IVec3) -> WaterCell,
        fish: Option<&FishWeights>,
    ) -> Reel {
        let Some(pos) = self.bobber() else {
            return Reel::Idle;
        };
        let old = self.state;
        let valid = self.valid(ctx, pos);
        self.cancel();
        if !valid {
            return Reel::Cancelled;
        }
        let State::Float { bite, .. } = old else {
            return Reel::Empty;
        };
        if !afloat(pos.block_pos(), &cell) {
            return Reel::Cancelled;
        }
        if !bite {
            return Reel::Empty;
        }
        let draw = self.draw();
        let treasure = (10..=14).contains(&(draw % 100)) && open_water(pos.block_pos(), &cell);
        let catch = catch_for_draw(draw, treasure);
        let catch = match (catch, fish) {
            (Catch::Fish | Catch::Salmon, Some(fish)) => fish.select(draw / 100),
            _ => catch,
        };
        Reel::Caught(catch)
    }
}

fn catch_for_draw(draw: u64, treasure: bool) -> Catch {
    match draw % 100 {
        0..=9 => Catch::Junk,
        10..=14 if treasure => Catch::Treasure,
        // Só a espécie muda; usar outra parte do mesmo sorteio mantém
        // as próximas esperas, a frequência de peixe e o tesouro.
        _ if (draw / 100) % 100 < 25 => Catch::Salmon,
        _ => Catch::Fish,
    }
}

/// A sub-tabela de espécies é separada da escolha de classe (peixe,
/// lixo, tesouro). Carregada uma vez; sem ler JSON na recolha.
#[derive(Clone, Copy, Debug)]
pub struct FishWeights {
    entries: [(Catch, u32); 4],
    total: u32,
}

impl FishWeights {
    pub(crate) fn from_local_table(doc: &crate::vanilla_data::Json) -> Option<Self> {
        use crate::vanilla_data::Json;
        fn only_keys(obj: &Json, keys: &[&str]) -> Option<()> {
            let fields = obj.as_obj()?;
            fields.iter().enumerate().all(|(i, (k, _))|
                keys.contains(&k.as_str()) && !fields[..i].iter().any(|(old, _)| old == k)
            ).then_some(())
        }

        only_keys(doc, &["type", "pools", "random_sequence"])?;
        if doc.get("type")?.as_str()? != "minecraft:fishing" {
            return None;
        }
        let [pool] = doc.get("pools")?.as_arr()? else { return None };
        only_keys(pool, &["rolls", "bonus_rolls", "entries"])?;
        if pool.get("rolls")?.as_f64()? != 1.0 ||
            pool.get("bonus_rolls").is_some_and(|n| n.as_f64() != Some(0.0)) {
            return None;
        }
        let [a, b, c, d] = pool.get("entries")?.as_arr()? else { return None };
        let mut table = Self { entries: [(Catch::Fish, 0); 4], total: 0 };
        for (i, entry) in [a, b, c, d].into_iter().enumerate() {
            only_keys(entry, &["type", "name", "weight"])?;
            if entry.get("type")?.as_str()? != "minecraft:item" {
                return None;
            }
            let species = match entry.get("name")?.as_str()? {
                "minecraft:cod" => Catch::Fish,
                "minecraft:salmon" => Catch::Salmon,
                "minecraft:tropical_fish" => Catch::TropicalFish,
                "minecraft:pufferfish" => Catch::Pufferfish,
                _ => return None,
            };
            let weight = match entry.get("weight") {
                Some(value) => value.as_f64()?,
                None => 1.0,
            };
            if !(1.0..=f64::from(u32::MAX)).contains(&weight) || weight.fract() != 0.0 ||
                table.entries[..i].iter().any(|&(kind, _)| kind == species) {
                return None;
            }
            let weight = weight as u32;
            table.total = table.total.checked_add(weight)?;
            table.entries[i] = (species, table.total);
        }
        Some(table)
    }

    fn select(&self, draw: u64) -> Catch {
        let roll = (draw % u64::from(self.total)) as u32;
        self.entries.iter().find(|&&(_, end)| roll < end)
            .expect("peso cumulativo cobre todo o intervalo").0
    }
}

fn at_reach(actor: Vec3, p: Vec3) -> bool {
    // Antes de converter para voxel, evita saturação no i32 e mantém
    // margem segura para as sondas em torno da célula.
    if ![p.x, p.y, p.z]
        .into_iter()
        .all(|v| v.abs() < 1_000_000_000.0)
    {
        return false;
    }
    let distance = (actor - p).length();
    distance.is_finite() && distance <= MAX_REACH
}

fn afloat(p: IVec3, cell: &impl Fn(IVec3) -> WaterCell) -> bool {
    cell(p).is_water() && cell(p + IVec3::new(0, 1, 0)) == WaterCell::Air
}

/// Volume 5×5×2 de blocos-fonte e duas camadas livres acima, apenas
/// para tesouro. Água rasa ou em movimento continua pescável. Aqui
/// não há nenúfares/colunas de bolhas ou verificação histórica do lance.
pub fn open_water(p: IVec3, cell: &impl Fn(IVec3) -> WaterCell) -> bool {
    if [p.x, p.y, p.z]
        .into_iter()
        .any(|v| v.unsigned_abs() > i32::MAX as u32 - 2)
    {
        return false;
    }
    for dz in -2..=2 {
        for dx in -2..=2 {
            for (dy, expected) in [
                (-1, WaterCell::Water),
                (0, WaterCell::Water),
                (1, WaterCell::Air),
                (2, WaterCell::Air),
            ] {
                let actual=cell(p + IVec3::new(dx, dy, dz));
                #[cfg(feature="qa-lily-pad")]
                if expected==WaterCell::Air&&actual==WaterCell::LilyPad{continue;}
                if actual!=expected{return false;}
            }
        }
    }
    true
}

pub fn world_cell(world: &World, p: IVec3) -> WaterCell {
    if !world.is_resident(p) {
        return WaterCell::Unloaded;
    }
    let b = world.get_block(p);
    #[cfg(feature="qa-lily-pad")]
    if b==block::LILY_PAD{return WaterCell::LilyPad;}
    if b.is_air() {
        WaterCell::Air
    } else if b == block::WATER {
        WaterCell::Water
    } else if block::is_water(b) {
        WaterCell::FlowingWater
    } else {
        WaterCell::Obstacle
    }
}

/// Recompensa com inventário real. Retorna a pilha que deve virar
/// drop se não couber; o chamador só chama depois de Reel::Caught.
#[derive(Clone, Copy, Debug)]
pub struct CatchAward {
    pub reward: crate::item::ItemStack,
    pub leftover: Option<crate::item::ItemStack>,
}

pub fn award_catch(
    catch: Catch,
    state: &mut crate::survival::SurvivalState,
    items: &crate::item::ItemRegistry,
) -> Option<crate::item::ItemStack> {
    award_catch_report(catch,state,items).and_then(|award|award.leftover)
}

/// Mesmo pagamento e desgaste: o resultado transacional informa a pilha
/// real de loot, inclusive se o inventário cheio exigir drop no chão.
pub fn award_catch_report(
    catch: Catch,
    state: &mut crate::survival::SurvivalState,
    items: &crate::item::ItemRegistry,
) -> Option<CatchAward> {
    use crate::item::{ItemStack, ITEM_COD, ITEM_ENCHANTED_BOOK, ITEM_FISHING_ROD, ITEM_LEATHER, ITEM_PUFFERFISH, ITEM_SALMON, ITEM_TROPICAL_FISH};
    if !state.inventory.slots.get(state.inventory.selected).copied().flatten().is_some_and(|s|s.item==ITEM_FISHING_ROD){return None;}
    // Lixo/tesouro ainda são recompensa própria. A sub-tabela de
    // espécies locais só entra inteira e não muda essas classes.
    let id = match catch {
        Catch::Fish => ITEM_COD,
        Catch::Salmon => ITEM_SALMON,
        Catch::TropicalFish => ITEM_TROPICAL_FISH,
        Catch::Pufferfish => ITEM_PUFFERFISH,
        Catch::Junk => ITEM_LEATHER,
        Catch::Treasure => ITEM_ENCHANTED_BOOK,
    };
    let mut reward = ItemStack::new(items, id, 1);
    if catch == Catch::Treasure {
        reward
            .enchants
            .set(crate::enchant::Enchantment::Unbreaking, 1);
    }
    award_reward(reward,1,state,items)
}
fn award_reward(reward:crate::item::ItemStack,xp:u32,state:&mut crate::survival::SurvivalState,items:&crate::item::ItemRegistry)->Option<CatchAward>{
    let slot=state.inventory.slots.get_mut(state.inventory.selected)?;
    if !slot.is_some_and(|s|s.item==crate::item::ITEM_FISHING_ROD){return None;}
    if !state.mode.is_creative() {
        if let Some(rod) = slot.as_mut() {
            let level = rod.enchants.level(crate::enchant::Enchantment::Unbreaking);
            if let Some(left) = rod.durability.as_mut() {
                // O contador já faz parte do save. Não toque nele para
                // varas comuns nem use o RNG que escolhe a captura.
                let spared = level > 0 && {
                    let spared = crate::survival::unbreaking_spares(level, state.use_counter);
                    state.use_counter = state.use_counter.wrapping_add(1);
                    spared
                };
                if !spared {
                    *left = left.saturating_sub(1);
                    if *left == 0 {
                        *slot = None;
                    }
                }
            }
        }
        state.experience.add(xp);
    }
    let leftover=state.inventory.add(reward, items);
    Some(CatchAward{reward,leftover})
}

#[cfg(test)]
mod species_tests {
    use super::*;
    #[test]
    fn especie_nao_altera_classes_do_sorteio_anterior() {
        for water_open in [false, true] {
            let mut counts = [0; 4];
            for micro in 0..10000 {
                let original = match micro % 100 {
                    0..=9 => Catch::Junk,
                    10..=14 if water_open => Catch::Treasure,
                    _ => Catch::Fish,
                };
                let actual = catch_for_draw(micro, water_open);
                let summarized = if actual == Catch::Salmon { Catch::Fish } else { actual };
                assert_eq!(summarized, original);
                counts[match actual {
                    Catch::Fish => 0,
                    Catch::Salmon => 1,
                    Catch::Junk => 2,
                    Catch::Treasure => 3,
                    Catch::TropicalFish | Catch::Pufferfish => unreachable!("sem tabela local"),
                }] += 1;
            }
            assert_eq!(counts[0], 3 * counts[1]);
        }
    }
}

#[cfg(feature="qa-rod-runtime-room")]
pub(crate) mod rod_component_qa;
