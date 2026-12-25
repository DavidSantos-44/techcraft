//! Bússola do spawn original, sem depender do respawn pessoal.
use crate::{dimension::Dimension, math::Vec3, texture::TILE_COMPASS_FIRST};

pub const FRAMES: u8 = 32;

/// Direção em coordenadas do ícone: 0 para frente (topo),
/// 8 direita, 16 atrás, 24 esquerda. Altura é irrelevante.
pub fn frame(
    dimension: Dimension,
    player_pos: Vec3,
    forward: Vec3,
    original_spawn: Vec3,
    seed: u64,
    tick: u64,
) -> u8 {
    if dimension != Dimension::Overworld {
        // Uma volta aproximadamente por segundo, com duas cadências e
        // fases distintas por seed/dimensão. Só avança com tick de jogo.
        let d = if dimension == Dimension::Infernal {
            7
        } else {
            23
        };
        let phase = seed ^ (seed >> 32);
        return ((phase
            .wrapping_add(d)
            .wrapping_add((tick / 2).wrapping_mul(3))
            .wrapping_add(tick / 13))
            & u64::from(FRAMES - 1)) as u8;
    }
    let dx = f64::from(original_spawn.x) - f64::from(player_pos.x);
    let dz = f64::from(original_spawn.z) - f64::from(player_pos.z);
    let (fx, fz) = (f64::from(forward.x), f64::from(forward.z));
    if ![dx, dz, fx, fz].into_iter().all(f64::is_finite)
        || (dx == 0.0 && dz == 0.0)
        || (fx == 0.0 && fz == 0.0)
    {
        // No próprio alvo não há vetor de referência.
        return 0;
    }
    let right = fx * dz - fz * dx;
    let front = fx * dx + fz * dz;
    let ticks = (right.atan2(front) * f64::from(FRAMES) / std::f64::consts::TAU).round();
    (ticks as i32).rem_euclid(i32::from(FRAMES)) as u8
}

pub const fn tile(frame: u8) -> u16 {
    TILE_COMPASS_FIRST + (frame % FRAMES) as u16
}

pub fn agulha(id: crate::item::ItemId) -> bool {
    matches!(id, crate::item::ITEM_COMPASS | crate::item::BUSSOLA_RETORNO)
}

pub fn retorno(
    morte: Option<(Dimension, Vec3)>,
    dim: Dimension,
    pos: Vec3,
    frente: Vec3,
    seed: u64,
    tick: u64,
) -> u8 {
    // O cálculo angular é o mesmo em qualquer dimensão válida.
    match morte {
        Some((d, alvo)) if d == dim => frame(Dimension::Overworld, pos, frente, alvo, seed, tick),
        _ => frame(Dimension::Infernal, pos, frente, pos, seed, tick),
    }
}

/// Deslocamento no mapa com norte no topo e escala adaptativa.
pub fn mapa(seed: u64, dim: Dimension, pos: Vec3) -> Option<(f32, f32, u32)> {
    if dim != Dimension::Overworld {
        return None;
    }
    let (centro, dist) = crate::endgame::nearest_stronghold(seed, pos);
    let escala = dist.max(32.);
    Some((
        (centro.x as f32 + 0.5 - pos.x) / escala,
        (centro.z as f32 + 0.5 - pos.z) / escala,
        dist.round() as u32,
    ))
}
