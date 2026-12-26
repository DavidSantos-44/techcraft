//! Defesa das mãos; sem assumir entrada, render ou dano ambiental.
use crate::{
    item::{Inventory, ItemStack, ITEM_SHIELD, SHIELD_MAX_DURABILITY},
    math::Vec3,
    survival::{GameMode, SurvivalState},
};

pub const RAISE_SECS: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldBlock {
    Miss,
    Blocked { broke: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldHand {
    Main,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HandSlot {
    Main(usize),
    Off,
}

#[derive(Clone, Copy, Debug)]
struct HeldShield {
    slot: HandSlot,
    stack: ItemStack,
    elapsed: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ShieldUse(Option<HeldShield>);

impl ShieldUse {
    pub fn begin(&mut self, inventory: &Inventory) -> bool {
        self.begin_slot(
            HandSlot::Main(inventory.selected),
            inventory.slots.get(inventory.selected).copied().flatten(),
        )
    }

    /// A casca chama Off somente se a interação na mão principal
    /// não consumiu o clique. A escolha é fixa neste uso.
    pub fn begin_in_hand(&mut self, state: &SurvivalState, hand: ShieldHand) -> bool {
        match hand {
            ShieldHand::Main => self.begin(&state.inventory),
            ShieldHand::Off => self.begin_slot(HandSlot::Off, state.offhand()),
        }
    }

    fn begin_slot(&mut self, slot: HandSlot, stack: Option<ItemStack>) -> bool {
        if self.matches_slot(slot, stack) {
            return true;
        }
        self.cancel();
        let Some(stack) = stack.filter(|&s| valid(s)) else {
            return false;
        };
        self.0 = Some(HeldShield {
            slot,
            stack,
            elapsed: 0.0,
        });
        true
    }

    fn matches_slot(&self, slot: HandSlot, stack: Option<ItemStack>) -> bool {
        self.0
            .is_some_and(|held| held.slot == slot && stack == Some(held.stack))
    }

    pub fn is_active(&self, inventory: &Inventory) -> bool {
        self.matches_slot(
            HandSlot::Main(inventory.selected),
            inventory.slots.get(inventory.selected).copied().flatten(),
        )
    }

    pub fn is_active_in_hands(&self, state: &SurvivalState) -> bool {
        match self.hand() {
            Some(ShieldHand::Off) => self.matches_slot(HandSlot::Off, state.offhand()),
            _ => self.is_active(&state.inventory),
        }
    }

    pub fn hand(&self) -> Option<ShieldHand> {
        self.0.map(|held| match held.slot {
            HandSlot::Main(_) => ShieldHand::Main,
            HandSlot::Off => ShieldHand::Off,
        })
    }

    fn raised(&self) -> bool {
        self.0.is_some_and(|held| held.elapsed + 1e-7 >= RAISE_SECS)
    }

    pub fn is_blocking(&self, inventory: &Inventory) -> bool {
        self.is_active(inventory) && self.raised()
    }

    pub fn is_blocking_in_hands(&self, state: &SurvivalState) -> bool {
        self.is_active_in_hands(state) && self.raised()
    }

    pub fn advance(&mut self, inventory: &Inventory, dt: f32) {
        self.advance_if(self.is_active(inventory), dt);
    }

    pub fn advance_hands(&mut self, state: &SurvivalState, dt: f32) {
        self.advance_if(self.is_active_in_hands(state), dt);
    }

    fn advance_if(&mut self, active: bool, dt: f32) {
        if !active {
            self.cancel();
        } else if dt.is_finite() && dt > 0.0 {
            if let Some(held) = &mut self.0 {
                held.elapsed = (held.elapsed + f64::from(dt.min(0.125))).min(RAISE_SECS);
            }
        }
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }

    /// Use apenas para golpes diretos/flechas. O vetor vai da vítima
    /// em direção à origem (uma flecha chega no sentido contrário).
    pub fn block_hit(
        &mut self,
        inventory: &mut Inventory,
        mode: GameMode,
        look: Vec3,
        incoming: Vec3,
        damage: f32,
    ) -> ShieldBlock {
        if !self.is_blocking(inventory) {
            return ShieldBlock::Miss;
        }
        let slot = &mut inventory.slots[inventory.selected];
        self.block_slot(slot, mode, look, incoming, damage)
    }

    pub fn block_hit_in_hands(
        &mut self,
        state: &mut SurvivalState,
        look: Vec3,
        incoming: Vec3,
        damage: f32,
    ) -> ShieldBlock {
        if !self.is_blocking_in_hands(state) {
            return ShieldBlock::Miss;
        }
        if self.hand() == Some(ShieldHand::Off) {
            let mode = state.mode;
            return self.block_slot(state.offhand_slot_mut(), mode, look, incoming, damage);
        }
        self.block_hit(&mut state.inventory, state.mode, look, incoming, damage)
    }

    fn block_slot(
        &mut self,
        slot: &mut Option<ItemStack>,
        mode: GameMode,
        look: Vec3,
        incoming: Vec3,
        damage: f32,
    ) -> ShieldBlock {
        if !damage.is_finite() || damage <= 0.0 || !is_frontal(look, incoming) {
            return ShieldBlock::Miss;
        }
        // Hits leves são bloqueados, mas só de 3 pontos em diante
        // desgastam. Criativo preserva estado e o escudo levantado.
        if damage < 3.0 || mode.is_creative() {
            return ShieldBlock::Blocked { broke: false };
        }
        let Some(held) = &mut self.0 else {
            return ShieldBlock::Miss;
        };
        let wear = (damage.floor() as u16).saturating_add(1);
        let remaining = held.stack.durability.unwrap_or(0).saturating_sub(wear);
        let broke = remaining == 0;
        if broke {
            *slot = None;
            self.cancel();
        } else {
            held.stack.durability = Some(remaining);
            *slot = Some(held.stack);
        }
        ShieldBlock::Blocked { broke }
    }
}

fn valid(stack: ItemStack) -> bool {
    stack.item == ITEM_SHIELD
        && stack.count == 1
        && stack
            .durability
            .is_some_and(|n| (1..=SHIELD_MAX_DURABILITY).contains(&n))
}

pub fn is_frontal(look: Vec3, incoming: Vec3) -> bool {
    // Produto escalar horizontal: atrás e exatamente lateral não
    // protegem. Ignora pitch; proteção não é cone vertical.
    let (lx, lz) = (f64::from(look.x), f64::from(look.z));
    let (ix, iz) = (f64::from(incoming.x), f64::from(incoming.z));
    let dot = lx * ix + lz * iz;
    let scale = (lx * lx + lz * lz).sqrt() * (ix * ix + iz * iz).sqrt();
    scale > 0.0 && dot > scale * 1e-7
}

// Fictional game source-specific adapter. Unlike the legacy direct-hit
// helper this uses yaw only, strict horizontal direction, and explicit
// per-point non-armor Unbreaking draws before touching the actual slot.
#[cfg(feature="qa-creeper-game-shield")]
impl ShieldUse{
    pub(crate) fn block_game_explosion_in_hands(&mut self,state:&mut SurvivalState,yaw:f32,feet:Vec3,source:Vec3,
        adjusted_hp:f32,draw:impl FnMut()->Option<f32>)->Option<ShieldBlock>{
        self.block_game_frontal_in_hands(state,yaw,feet,source,adjusted_hp,draw)
    }
    /// Call only for a verified damage type without bypass-shield and
    /// without piercing. Contact attack, nonpiercing arrow and the
    /// explosion use the same source-position/frontal/equipment test.
    #[cfg(feature="qa-creeper-game-shield")]
    pub(crate) fn block_game_frontal_in_hands(&mut self,state:&mut SurvivalState,yaw:f32,feet:Vec3,source:Vec3,
        adjusted_hp:f32,mut draw:impl FnMut()->Option<f32>)->Option<ShieldBlock>{
        if !yaw.is_finite()||!crate::vehicle::finite(feet)||!crate::vehicle::finite(source)
            ||!adjusted_hp.is_finite()||!(0.0..=128.).contains(&adjusted_hp){return None;}
        if adjusted_hp==0.||state.is_dead()||!self.is_blocking_in_hands(state){return Some(ShieldBlock::Miss);}
        // Java checks the normalized horizontal source-to-feet vector
        // against a view vector calculated with pitch zero. TechCraft
        // yaw convention is radians, north = -Z. No side epsilon.
        let (sy,cy)=yaw.sin_cos();
        let dx=f64::from(feet.x)-f64::from(source.x);let dz=f64::from(feet.z)-f64::from(source.z);
        let len=(dx*dx+dz*dz).sqrt();
        if len<0.0001||dx/len*f64::from(-sy)+dz/len*f64::from(-cy)>=0.{return Some(ShieldBlock::Miss);}
        if adjusted_hp<3.||state.mode.is_creative(){return Some(ShieldBlock::Blocked{broke:false});}
        let held=self.0.as_ref()?;
        let original=held.stack;
        let points=adjusted_hp.floor()as u16+1;
        let level=original.enchants.level(crate::enchant::Enchantment::Unbreaking);
        let mut wear=points;
        if level>0{
            let chance=f32::from(level)/(f32::from(level)+1.);
            for _ in 0..points{
                let value=draw()?;
                if !value.is_finite()||!(0.0..1.).contains(&value){return None;}
                if value<chance{wear-=1;}
            }
        }
        if wear==0{return Some(ShieldBlock::Blocked{broke:false});}
        let remaining=original.durability?.saturating_sub(wear);
        let slot=match held.slot{
            HandSlot::Main(index)=>state.inventory.slots.get_mut(index)?,
            HandSlot::Off=>state.offhand_slot_mut(),
        };
        if *slot!=Some(original){return None;}
        if remaining==0{*slot=None;self.cancel();return Some(ShieldBlock::Blocked{broke:true});}
        let mut replacement=original;replacement.durability=Some(remaining);
        *slot=Some(replacement);
        self.0.as_mut()?.stack=replacement;
        Some(ShieldBlock::Blocked{broke:false})
    }
}

#[cfg(feature="qa-creeper-game-shield")]
#[test]
fn creeper_game_shield_real_hands_direction_and_wear(){
    use crate::{item::{ItemRegistry,ITEM_SHIELD},enchant::Enchantment,creeper_game_damage::scaled_player_hp,shell::Difficulty};
    let reg=ItemRegistry::new();let mut state=SurvivalState::new();let mut use_state=ShieldUse::default();
    let original=ItemStack::new(&reg,ITEM_SHIELD,1);state.inventory.slots[0]=Some(original);
    let feet=Vec3::new(0.,0.,0.);let source=Vec3::new(0.,10.,-2.);
    assert!(use_state.begin_in_hand(&state,ShieldHand::Main));
    for _ in 0..4{use_state.advance_hands(&state,0.05);}
    let mut no_draw=||->Option<f32>{panic!("unexpected Unbreaking draw")};
    assert_eq!(use_state.block_game_explosion_in_hands(&mut state,0.,feet,source,30.,&mut no_draw),Some(ShieldBlock::Miss));
    use_state.advance_hands(&state,0.05);
    for other in [Vec3::new(2.,0.,0.),Vec3::new(0.,0.,2.),Vec3::new(0.,9.,0.)]{
        assert_eq!(use_state.block_game_explosion_in_hands(&mut state,0.,feet,other,30.,&mut no_draw),Some(ShieldBlock::Miss));
    }
    assert_eq!(use_state.block_game_explosion_in_hands(&mut state,0.,feet,source,2.99,&mut no_draw),Some(ShieldBlock::Blocked{broke:false}));
    assert_eq!(state.inventory.held(),Some(original));
    let adjusted=scaled_player_hp(16.75,Difficulty::Easy).unwrap();
    assert_eq!(use_state.block_game_explosion_in_hands(&mut state,0.,feet,source,adjusted,&mut no_draw),Some(ShieldBlock::Blocked{broke:false}));
    assert_eq!(state.inventory.held().unwrap().durability,Some(original.durability.unwrap()-10));
    let mut shield=original;shield.durability=Some(3);shield.enchants.set(Enchantment::Unbreaking,3);
    *state.offhand_slot_mut()=Some(shield);assert!(use_state.begin_in_hand(&state,ShieldHand::Off));
    for _ in 0..5{use_state.advance_hands(&state,0.05);}
    // Exactly 4 damage points for adjusted health loss input 3.0.
    // Unbreaking III on the non-armor shield: chance 3/4 to spare each.
    let before=state.offhand();let mut values=[0.74,0.75,0.99,f32::NAN].into_iter();
    assert!(use_state.block_game_explosion_in_hands(&mut state,0.,feet,source,3.,||values.next()).is_none());
    assert_eq!(state.offhand(),before);assert!(use_state.is_blocking_in_hands(&state));
    let mut values=[0.74,0.75,0.99,0.].into_iter();
    assert_eq!(use_state.block_game_explosion_in_hands(&mut state,0.,feet,source,3.,||values.next()),Some(ShieldBlock::Blocked{broke:false}));
    assert_eq!(state.offhand().unwrap().durability,Some(1));assert!(values.next().is_none());
    assert_eq!(use_state.block_game_explosion_in_hands(&mut state,0.,feet,source,3.,||Some(0.99)),Some(ShieldBlock::Blocked{broke:true}));
    assert!(state.offhand().is_none());assert!(use_state.hand().is_none());assert!(state.inventory.held().is_some());
    println!("CREEPER_GAME_SHIELD_OK five_ticks=1 yaw_only=1 strict_side=1 actual_main_wear=10 offhand_unbreaking_points=4 invalid_no_mutation=1 break_once=1");
}
