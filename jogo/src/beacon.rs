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
    // Céu livre acima: qualquer bloco sólido/opaco desliga o feixe.
    for y in (pos.y + 1)..crate::chunk::WORLD_HEIGHT as i32 {
        let id = world.get_block(IVec3::new(pos.x, y, pos.z));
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
