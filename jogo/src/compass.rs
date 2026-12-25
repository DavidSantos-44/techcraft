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
// registration here. Display animation is separate from the saved target.
#[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-common-death"))]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct LastDeath {
    pub dimension: Dimension,
    pub block: crate::math::IVec3,
}

#[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-common-death"))]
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
/// current dimension. None uses the separate client-side spin path.
/// The angle is the existing TechCraft bearing, not Java's visual wobble.
#[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-common-death"))]
pub fn recovery_frame(last:Option<LastDeath>,dimension:Dimension,pos:Vec3,forward:Vec3)->Option<u8>{
    let target=last.filter(|death|death.dimension==dimension)?;
    let p=target.block;
    let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
    Some(frame(Dimension::Overworld,pos,forward,center,0,0))
}


// Mojang documents random spin when the last death is absent or in a
// different dimension. This original client visual interpolation uses
// TechCraft's frame clock and deterministic random targets; no claim of
// Java's exact RNG or angle interpolator sequence. Never writes a target.
#[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-common-death"))]
pub fn recovery_spin_frame(seed:u64,dimension:Dimension,tick:u64)->u8{
    const PERIOD:u64=8;
    let target=|t:u64|{
        let mut x=seed^u64::from(dimension.id()).wrapping_mul(0x9e3779b97f4a7c15)
            ^t.wrapping_mul(0xd1b54a32d192ed03)^0x5245435f5350494e;
        x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x=(x^(x>>27)).wrapping_mul(0x94d049bb133111eb);
        ((x^(x>>31))&31)as i32
    };
    let epoch=tick/PERIOD;
    let a=target(epoch);let b=target(epoch.wrapping_add(1));
    let delta=(b-a+16).rem_euclid(32)-16;
    let offset=(f64::from(delta)*(tick%PERIOD)as f64/PERIOD as f64).round()as i32;
    (a+offset).rem_euclid(32)as u8
}
#[cfg(any(all(test,feature="qa-recovery-compass-death"),feature="qa-recovery-compass-runtime",feature="qa-recovery-common-death"))]
pub fn recovery_visual_frame(last:Option<LastDeath>,dimension:Dimension,pos:Vec3,forward:Vec3,seed:u64,tick:u64)->u8{
    recovery_frame(last,dimension,pos,forward).unwrap_or_else(||recovery_spin_frame(seed,dimension,tick))
}
#[cfg(all(test,any(feature="qa-recovery-compass-death",feature="qa-recovery-compass-runtime")))]
#[test]
fn recovery_spin_visual_stable_clock_and_target(){
    let target=LastDeath::new(Dimension::Overworld,crate::math::IVec3::new(10,80,0));
    let north=Vec3::new(0.,0.,-1.);let p=Vec3::new(0.5,80.,0.5);
    let sequence=|d| (0..160).map(|t|recovery_visual_frame(None,d,p,north,55,t)).collect::<Vec<_>>();
    let a=sequence(Dimension::Overworld);assert_eq!(a,sequence(Dimension::Overworld));assert_ne!(a,sequence(Dimension::Infernal));
    assert!(a.iter().all(|&x|x<32));
    assert!(a.iter().collect::<std::collections::HashSet<_>>().len()>12);
    assert!(a.windows(2).all(|w|{let delta=(i32::from(w[1])-i32::from(w[0])+16).rem_euclid(32)-16;delta.abs()<=2}));
    for t in 0..160{
        assert_eq!(recovery_visual_frame(target,Dimension::Overworld,p,north,55,t),8);
        assert_eq!(recovery_visual_frame(target,Dimension::Infernal,p,north,55,t),recovery_spin_frame(55,Dimension::Infernal,t));
    }
    assert_eq!(recovery_frame(None,Dimension::Overworld,p,north),None);
    println!("RECOVERY_VISUAL_SPIN_OK stable_tick=1 distinct_dimension=1 smooth=1 same_dimension_bearing=1 absent_target_persist_none=1");
}
