//! Farol contido (lógica pura, sem janela/GPU).
//!
//! Modelo clássico simplificado: farol sobre pirâmide de blocos
//! minerais (ferro/ouro/diamante/esmeralda) em camadas 3×3, 5×5, 7×7
//! e 9×9 logo abaixo dele; cada camada completa sobe o nível (1–4),
//! o alcance e os efeitos disponíveis. O jogador paga com um item
//! mineral para escolher o efeito; o farol reaplica o efeito em quem
//! estiver no alcance enquanto a pirâmide estiver completa e o céu
//! acima estiver livre. O feixe vertical é desenho da casca; aqui é
//! só nível/alcance/efeito e o estado persistido por posição.

use crate::alchemy::EffectKind;
use crate::block::is_beacon_mineral;
use crate::math::IVec3;
use crate::world::World;

/// Estado persistido de um farol colocado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BeaconState {
    /// Efeito escolhido (None = ainda não pagou/escolheu).
    pub effect: Option<EffectKind>,
    /// Nível secundário (regeneração ou efeito II) no nível 4.
    pub secondary_regen: bool,
    /// None means a v15 legacy selection (preserve original bytes).
    #[cfg(feature="experimental-beacon-parity")]
    pub explicit_secondary: Option<BeaconSecondary>,
}

/// Efeitos que o farol pode dar, na ordem da tela de escolha.
pub const BEACON_EFFECTS: [EffectKind; 5] = [
    EffectKind::Speed,
    EffectKind::Haste,
    EffectKind::Resistance,
    EffectKind::Strength,
    EffectKind::Regeneration,
];

/// Nível mínimo da pirâmide para cada efeito (clássico aproximado:
/// velocidade/pressa no 1, resistência no 2, força no 3, regeneração
/// como secundário no 4 — aqui regeneração também é primário no 4
/// para a escolha caber numa tela simples).
pub fn beacon_effect_min_level(effect: EffectKind) -> u8 {
    match effect {
        EffectKind::Speed | EffectKind::Haste => 1,
        EffectKind::Resistance => 2,
        EffectKind::Strength => 3,
        EffectKind::Regeneration => 4,
        _ => 99,
    }
}

/// Nível da pirâmide sob o farol: conta camadas completas de blocos
/// minerais (3×3, depois 5×5, 7×7, 9×9), parando na primeira
/// incompleta. Céu bloqueado acima do farol desliga (nível 0), como
/// no clássico — bloco transparente/fluido não bloqueia.
pub fn beacon_level(world: &World, pos: IVec3) -> u8 {
    #[cfg(feature="experimental-beacon-parity")]
    if !world.is_resident(pos)||world.get_block(pos)!=crate::block::BEACON{return 0;}
    // Céu livre acima: qualquer bloco sólido/opaco desliga o feixe.
    for y in (pos.y + 1)..crate::chunk::WORLD_HEIGHT as i32 {
        let id = world.get_block(IVec3::new(pos.x, y, pos.z));
        #[cfg(feature="experimental-beacon-parity")]
        if id==crate::block::BEDROCK {continue;}
        if !id.is_air() && world.registry.get(id).opaque {
            return 0;
        }
    }
    let mut level = 0u8;
    for layer in 1..=4i32 {
        let y = pos.y - layer;
        if y < 0 {
            break;
        }
        let mut complete = true;
        for dz in -layer..=layer {
            for dx in -layer..=layer {
                if !is_beacon_mineral(world.get_block(IVec3::new(pos.x + dx, y, pos.z + dz))) {
                    complete = false;
                    break;
                }
            }
            if !complete {
                break;
            }
        }
        if !complete {
            break;
        }
        level = layer as u8;
    }
    level
}

/// Alcance horizontal/vertical do efeito por nível (clássico:
/// 20/30/40/50).
pub fn beacon_range(level: u8) -> f32 {
    if level == 0 {
        0.0
    } else {
        10.0 + 10.0 * level as f32
    }
}

/// Duração reaplicada a cada pulso do farol (clássico: 9 + 2×nível).
pub fn beacon_duration(level: u8) -> f32 {
    9.0 + 2.0 * level as f32
}

/// Amplificador do efeito: nível II só com pirâmide completa (4) e
/// sem regeneração secundária, como no clássico.
pub fn beacon_amplifier(level: u8, secondary_regen: bool) -> u8 {
    if level >= 4 && !secondary_regen {
        1
    } else {
        0
    }
}

/// O jogador nesta posição recebe o efeito deste farol?
pub fn beacon_covers(level: u8, beacon_pos: IVec3, player_pos: crate::math::Vec3) -> bool {
    if level == 0 {
        return false;
    }
    let range = beacon_range(level);
    let dx = player_pos.x - (beacon_pos.x as f32 + 0.5);
    let dy = player_pos.y - beacon_pos.y as f32;
    let dz = player_pos.z - (beacon_pos.z as f32 + 0.5);
    dx.abs() <= range && dz.abs() <= range && dy.abs() <= range
}

/// Item aceito como pagamento da escolha (clássico: barra de
/// ferro/ouro, diamante ou esmeralda).
pub fn is_beacon_payment(item: crate::item::ItemId) -> bool {
    matches!(
        item,
        crate::item::ITEM_IRON_INGOT
            | crate::item::ITEM_GOLD_INGOT
            | crate::item::ITEM_DIAMOND
            | crate::item::ITEM_EMERALD
    )
}


// Candidate Java 1.21.1 parity. Yarn documents separate primary/secondary
// settings and level-indexed effects; exact clock/boundaries still require
// observation against David's installation. No Mojang code is included.
#[cfg(feature="experimental-beacon-parity")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum BeaconSecondary{None,Regeneration,Upgrade}
#[cfg(feature="experimental-beacon-parity")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct BeaconSelection{pub primary:EffectKind,pub secondary:BeaconSecondary}
#[cfg(feature="experimental-beacon-parity")]
pub const PRIMARY_EFFECTS:[EffectKind;5]=[EffectKind::Speed,EffectKind::Haste,EffectKind::Resistance,EffectKind::Leaping,EffectKind::Strength];
#[cfg(feature="experimental-beacon-parity")]
pub fn primary_min_level(effect:EffectKind)->Option<u8>{
    match effect{
        EffectKind::Speed|EffectKind::Haste=>Some(1),
        EffectKind::Resistance|EffectKind::Leaping=>Some(2),
        EffectKind::Strength=>Some(3),
        _=>None,
    }
}
#[cfg(feature="experimental-beacon-parity")]
impl BeaconSelection{
    pub fn valid_at(self,level:u8)->bool{
        (1..=4).contains(&level)&&primary_min_level(self.primary).is_some_and(|minimum|level>=minimum)
          &&(self.secondary==BeaconSecondary::None||level==4)
    }
    /// A configured primary persists across changes in the base. It may
    /// remain at level I after a reduction; the secondary needs level 4.
    /// This behavior is an explicit candidate for the local reference test.
    pub fn pulse(self,level:u8)->Option<BeaconPulse>{
        if !(1..=4).contains(&level)||primary_min_level(self.primary).is_none(){return None;}
        Some(BeaconPulse{primary:self.primary,amplifier:u8::from(level==4&&self.secondary==BeaconSecondary::Upgrade),
            regeneration:level==4&&self.secondary==BeaconSecondary::Regeneration,ticks:20*(9+2*u32::from(level))})
    }
}
#[cfg(feature="experimental-beacon-parity")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct BeaconPulse{pub primary:EffectKind,pub amplifier:u8,pub regeneration:bool,pub ticks:u32}
#[cfg(feature="experimental-beacon-parity")]
impl BeaconState{
    pub fn selection(self)->Option<BeaconSelection>{
        let primary=self.effect?;
        primary_min_level(primary)?;
        let secondary=self.explicit_secondary.unwrap_or(if self.secondary_regen{BeaconSecondary::Regeneration}else{BeaconSecondary::Upgrade});
        Some(BeaconSelection{primary,secondary})
    }
    pub fn selected(selection:BeaconSelection)->Self{
        Self{effect:Some(selection.primary),secondary_regen:selection.secondary==BeaconSecondary::Regeneration,explicit_secondary:Some(selection.secondary)}
    }
}
#[cfg(feature="experimental-beacon-parity")]
pub fn available_selections(level:u8)->impl Iterator<Item=BeaconSelection>{
    [BeaconSecondary::None,BeaconSecondary::Upgrade,BeaconSecondary::Regeneration].into_iter().flat_map(move|secondary|
      PRIMARY_EFFECTS.into_iter().map(move|primary|BeaconSelection{primary,secondary})).filter(move|s|s.valid_at(level))
}
#[cfg(feature="experimental-beacon-parity")]
pub fn covers_player(level:u8,pos:IVec3,player:crate::math::Aabb)->bool{
    if !(1..=4).contains(&level){return false;}
    let range=beacon_range(level);let mut area=crate::math::Aabb::block(pos);
    let expand=crate::math::Vec3::new(range,range,range);
    area.min=area.min-expand;area.max=area.max+expand;
    area.max.y+=crate::chunk::WORLD_HEIGHT as f32;
    area.intersects(player)
}
#[cfg(feature="experimental-beacon-parity")]
pub const PULSE_PERIOD:f32=4.0;
/// One check per beacon interval, with fractional remainder preserved.
/// No catch-up bursts (simulation delta is bounded by App).
#[cfg(feature="experimental-beacon-parity")]
pub fn advance_pulse(timer:&mut f32,dt:f32)->bool{
    if !dt.is_finite()||dt<=0.{return false;}
    *timer-=dt;
    if *timer>0.{return false;}
    *timer=PULSE_PERIOD-((-*timer).rem_euclid(PULSE_PERIOD));
    true
}
#[cfg(feature="experimental-beacon-parity")]
pub fn pay_selection(world:&World,pos:IVec3,selection:BeaconSelection,inventory:&mut crate::item::Inventory,slot:usize)->Option<BeaconState>{
    pay_selection_slot(world,pos,selection,inventory.slots.get_mut(slot)?)
}
#[cfg(feature="experimental-beacon-parity")]
pub(crate) fn pay_selection_slot(world:&World,pos:IVec3,selection:BeaconSelection,payment:&mut Option<crate::item::ItemStack>)->Option<BeaconState>{
    if world.get_block(pos)!=crate::block::BEACON||!selection.valid_at(beacon_level(world,pos)){return None;}
    let stack=payment.as_mut()?;
    if stack.count==0||!is_beacon_payment(stack.item){return None;}
    stack.count-=1;if stack.count==0{*payment=None;}
    Some(BeaconState::selected(selection))
}

#[cfg(all(test,feature="experimental-beacon-parity"))]
mod parity_tests{
    use super::*;
    use crate::math::{Aabb,Vec3};
    #[test]
    fn beacon_parity_matrix_range_and_clock(){
        assert_eq!((0..=5).map(|l|available_selections(l).count()).collect::<Vec<_>>(),[0,2,4,5,15,0]);
        for primary in PRIMARY_EFFECTS{
            for secondary in [BeaconSecondary::None,BeaconSecondary::Regeneration,BeaconSecondary::Upgrade]{
                let selection=BeaconSelection{primary,secondary};
                for level in 1..=4{
                    assert_eq!(selection.valid_at(level),level>=primary_min_level(primary).unwrap()&&(level==4||secondary==BeaconSecondary::None));
                    let pulse=selection.pulse(level).unwrap();
                    assert_eq!(pulse.ticks,20*(9+2*u32::from(level)));
                    assert_eq!(pulse.amplifier,u8::from(level==4&&secondary==BeaconSecondary::Upgrade));
                    assert_eq!(pulse.regeneration,level==4&&secondary==BeaconSecondary::Regeneration);
                }
                assert!(selection.pulse(0).is_none());
            }
        }
        let pos=IVec3::new(-8,100,-12);
        let player=|x:f32,y:f32,z:f32|Aabb{min:Vec3::new(x-0.3,y,z-0.3),max:Vec3::new(x+0.3,y+1.8,z+0.3)};
        assert!(covers_player(1,pos,player(13.1,300.,-11.5)));
        assert!(!covers_player(1,pos,player(13.4,300.,-11.5)));
        assert!(covers_player(1,pos,player(-7.5,79.,-11.5))); // feet below but body intersects
        assert!(!covers_player(1,pos,player(-7.5,78.,-11.5)));
        assert!(!covers_player(0,pos,player(-7.5,100.,-11.5)));
        let mut timer=PULSE_PERIOD;
        // Binary-exact delta isolates clock rule from floating-point drift.
        let mut pulses=0;
        for _ in 0..192{pulses+=usize::from(advance_pulse(&mut timer,0.0625));}
        assert_eq!(pulses,3);assert_eq!(timer,PULSE_PERIOD);
        println!("BEACON_PARITY_MATH_OK choices=26 cases=60 range=5 pulses=3 seconds=12");
    }
}
