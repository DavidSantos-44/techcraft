//! Voo com élitros contido (lógica pura, sem janela/GPU).
//!
//! Modelo clássico simplificado e seguro: com os élitros vestidos no
//! peito, apertar pulo no ar abre as asas e o jogador plana na
//! direção do olhar — mergulhar ganha velocidade, subir perde e
//! afunda devagar; foguete de papel dá empurrão na direção do olhar
//! por alguns segundos. Pousar, entrar na água ou tirar os élitros
//! fecha as asas. Durabilidade gasta 1 por segundo planando e os
//! élitros quebrados (durabilidade 1) não planam. A física em si
//! mora em `physics.rs`; aqui ficam as regras e os números.

/// Velocidade mínima de planar (não cai como pedra).
pub const GLIDE_MIN_SPEED: f32 = 7.0;
/// Velocidade máxima em mergulho/foguete (teto seguro p/ streaming).
pub const GLIDE_MAX_SPEED: f32 = 38.0;
/// Segundos de empurrão de um foguete de papel.
pub const ROCKET_BOOST_SECS: f32 = 1.2;

/// Os élitros nesta durabilidade ainda planam? (1 = quebrados, como
/// no clássico eles param de funcionar antes de sumir.)
pub fn elytra_usable(durability: Option<u16>) -> bool {
    durability.map(|d| d > 1).unwrap_or(true)
}

/// Velocidade alvo do planar pela inclinação do olhar: olhando para
/// baixo acelera, para cima desacelera até o mínimo e afunda.
pub fn glide_target_speed(pitch: f32, rocket_active: bool) -> f32 {
    // pitch positivo = olhando para cima.
    let base = 13.0 - pitch * 16.0;
    let boosted = if rocket_active { base + 14.0 } else { base };
    boosted.clamp(GLIDE_MIN_SPEED, GLIDE_MAX_SPEED)
}

/// Um passo da velocidade planando: aproxima a velocidade atual da
/// direção do olhar na velocidade alvo, com inércia leve. Devolve a
/// nova velocidade; a colisão continua sendo a do `Player`.
pub fn glide_velocity(current: crate::math::Vec3, look: crate::math::Vec3, pitch: f32, rocket_active: bool, dt: f32) -> crate::math::Vec3 {
    let target_speed = glide_target_speed(pitch, rocket_active);
    let target = look.normalized() * target_speed;
    // Sem foguete, planar nunca sustenta subida forte: o componente
    // vertical positivo é cortado e vira afundamento suave.
    let target = if !rocket_active && target.y > 1.5 {
        crate::math::Vec3::new(target.x, 1.5, target.z)
    } else {
        target
    };
    let blend = (dt * if rocket_active { 3.2 } else { 1.8 }).min(1.0);
    current + (target - current) * blend
}
