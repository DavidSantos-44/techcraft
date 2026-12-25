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

// Isolated carrier for the verified recovery-compass target. No raw item
// registration or renderer spin: the existing spawn compass uses its own
// deterministic approximation when out of dimension.
#[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime"))]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct LastDeath {
    pub dimension: Dimension,
    pub block: crate::math::IVec3,
}

#[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime"))]
impl LastDeath {
    pub fn new(dimension:Dimension,block:crate::math::IVec3)->Option<Self> {
        let limit=dimension.coord_limit();
        if !(-limit..=limit).contains(&block.x)||!(-limit..=limit).contains(&block.z) {
            return None;
        }
        // Death below the world is meaningful. Keep its signed Y.
        Some(Self{dimension,block})
    }

    pub fn capture(dimension:Dimension,pos:Vec3)->Option<Self> {
        if ![pos.x,pos.y,pos.z].into_iter().all(|v|
            v.is_finite()&&f64::from(v)>=f64::from(i32::MIN)&&f64::from(v)<=f64::from(i32::MAX)) {return None;}
        Self::new(dimension,pos.block_pos())
    }
}

/// A frame only when the player's saved death target belongs to the
/// current dimension. None requires the separate Java random-spin path.
/// The angle is the existing TechCraft bearing, not Java's visual wobble.
#[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime"))]
pub fn recovery_frame(last:Option<LastDeath>,dimension:Dimension,pos:Vec3,forward:Vec3)->Option<u8>{
    let target=last.filter(|death|death.dimension==dimension)?;
    let p=target.block;
    let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
    Some(frame(Dimension::Overworld,pos,forward,center,0,0))
}
