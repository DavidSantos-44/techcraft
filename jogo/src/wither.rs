//! Chefe wither contido (lógica pura, sem janela/GPU).
//!
//! Modelo clássico simplificado: monta-se um T de areia de almas
//! (4 blocos) com 3 crânios de wither em cima e o chefe nasce
//! carregando por alguns segundos (invencível), explode ao terminar
//! de carregar, voa perseguindo o alvo mais próximo entre
//! jogador/aldeão/golem, atira crânios explosivos e, abaixo de meia
//! vida, ignora dano de projétil (ainda não há arco; a regra já fica
//! pronta e testada para quando ele existir). Sem pathfinding: direção
//! alvo com aceleração suave, igual ao chefe da dimensão final.
//! Destruição de bloco é contida e depende da dificuldade: explosão
//! inicial e crânio só quebram bloco fora do pacífico, com raio
//! pequeno. Nomes e desenho são próprios.

use crate::block::{SOUL_SAND, WITHER_SKULL};
use crate::endgame::{Projectile, ProjectileKind};
use crate::math::{Aabb, IVec3, Vec3};
use crate::shell::Difficulty;
use crate::world::World;

pub const WITHER_MAX_HEALTH: f32 = 300.0;
pub const WITHER_XP: u32 = 50;
/// Segundos carregando ao nascer (invencível), como no clássico.
pub const WITHER_CHARGE_SECS: f32 = 3.5;
/// Duração da murcha aplicada pelo crânio/golpe, em segundos.
pub const WITHER_EFFECT_SECS: f32 = 10.0;

/// Raio de destruição de bloco por dificuldade (0 = não quebra).
/// Contido de propósito: o clássico destrói muito mais.
pub fn wither_blast_radius(difficulty: Difficulty, initial: bool) -> i32 {
    match (difficulty, initial) {
        (Difficulty::Peaceful, _) => 0,
        (Difficulty::Easy, true) => 2,
        (Difficulty::Easy, false) => 1,
        (Difficulty::Normal, true) => 3,
        (Difficulty::Normal, false) => 1,
        (Difficulty::Hard, true) => 3,
        (Difficulty::Hard, false) => 2,
    }
}

/// As 7 células do T a partir do centro da fileira de cima de areia
/// de almas: (areias, crânios). `axis_x` = fileira corre em X.
fn t_cells(center: IVec3, axis_x: bool) -> ([IVec3; 4], [IVec3; 3]) {
    let (dx, dz) = if axis_x { (1, 0) } else { (0, 1) };
    let sand = [
        IVec3::new(center.x - dx, center.y, center.z - dz),
        center,
        IVec3::new(center.x + dx, center.y, center.z + dz),
        IVec3::new(center.x, center.y - 1, center.z),
    ];
    let skulls = [
        IVec3::new(center.x - dx, center.y + 1, center.z - dz),
        IVec3::new(center.x, center.y + 1, center.z),
        IVec3::new(center.x + dx, center.y + 1, center.z + dz),
    ];
    (sand, skulls)
}

/// Detecta a invocação ao colocar um crânio em `placed`: procura um T
/// completo de areia de almas + 3 crânios que inclua a célula
/// colocada (qualquer um dos 3 crânios pode ser o último, nos dois
/// eixos). Devolve o centro de nascimento e as células para limpar.
pub fn detect_summon(world: &World, placed: IVec3) -> Option<(Vec3, Vec<IVec3>)> {
    if world.get_block(placed) != WITHER_SKULL {
        return None;
    }
    for axis_x in [true, false] {
        // O crânio colocado pode ser o do meio ou um dos lados.
        for offset in [-1, 0, 1] {
            let (dx, dz) = if axis_x { (1, 0) } else { (0, 1) };
            let center = IVec3::new(
                placed.x - dx * offset,
                placed.y - 1,
                placed.z - dz * offset,
            );
            let (sand, skulls) = t_cells(center, axis_x);
            if sand.iter().all(|p| world.get_block(*p) == SOUL_SAND)
                && skulls.iter().all(|p| world.get_block(*p) == WITHER_SKULL)
            {
                let mut cells: Vec<IVec3> = sand.to_vec();
                cells.extend(skulls);
                let spawn = Vec3::new(
                    center.x as f32 + 0.5,
                    center.y as f32 + 1.0,
                    center.z as f32 + 0.5,
                );
                return Some((spawn, cells));
            }
        }
    }
    None
}

/// Alvo possível do chefe: posição do centro e se é o jogador
/// (dano de contato/crânio no jogador a casca aplica; em aldeão/
/// golem o crânio acerta pela proximidade no passo do projétil).
#[derive(Clone, Copy, Debug)]
pub struct WitherTarget {
    pub pos: Vec3,
    pub is_player: bool,
}

/// Escolhe o alvo mais próximo dentro do alcance de percepção.
pub fn pick_target(boss_pos: Vec3, candidates: &[WitherTarget]) -> Option<WitherTarget> {
    candidates
        .iter()
        .copied()
        .filter(|t| (t.pos - boss_pos).length() <= 64.0)
        .min_by(|a, b| {
            (a.pos - boss_pos)
                .length()
                .partial_cmp(&(b.pos - boss_pos).length())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

#[derive(Clone, Copy, Debug)]
pub struct WitherBoss {
    /// Centro do corpo.
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub health: f32,
    /// Carregando ao nascer: invencível e parado subindo devagar.
    pub charge_timer: f32,
    pub shoot_cooldown: f32,
    pub attack_cooldown: f32,
    pub hurt_timer: f32,
    pub age: f32,
}

impl WitherBoss {
    pub fn new(pos: Vec3) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            health: WITHER_MAX_HEALTH,
            charge_timer: WITHER_CHARGE_SECS,
            shoot_cooldown: 1.0,
            attack_cooldown: 0.0,
            hurt_timer: 0.0,
            age: 0.0,
        }
    }

    pub fn health_fraction(&self) -> f32 {
        (self.health / WITHER_MAX_HEALTH).clamp(0.0, 1.0)
    }

    pub fn charging(&self) -> bool {
        self.charge_timer > 0.0
    }

    /// Abaixo de meia vida ganha a armadura clássica contra projétil.
    pub fn projectile_immune(&self) -> bool {
        self.health <= WITHER_MAX_HEALTH * 0.5
    }

    pub fn aabb(&self) -> Aabb {
        Aabb {
            min: self.pos - Vec3::new(0.9, 1.7, 0.9),
            max: self.pos + Vec3::new(0.9, 1.7, 0.9),
        }
    }

    /// Recebe dano. Carregando é invencível; projétil é ignorado
    /// abaixo de meia vida. Devolve true se morreu.
    pub fn hurt(&mut self, damage: f32, ranged: bool) -> bool {
        if damage <= 0.0 || self.health <= 0.0 || self.charging() {
            return false;
        }
        if ranged && self.projectile_immune() {
            return false;
        }
        self.health -= damage;
        self.hurt_timer = 0.35;
        self.health <= 0.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct WitherOutcome {
    /// Dano de contato no jogador neste passo.
    pub player_damage: f32,
    pub player_knockback: Vec3,
    /// Segundos de murcha para aplicar no jogador (contato).
    pub player_wither_secs: f32,
    pub projectile: Option<Projectile>,
    /// Explosão inicial ao terminar de carregar (raio por dificuldade).
    pub initial_blast_radius: Option<i32>,
}

/// Um passo do chefe: carregar, voar atrás do alvo, contato e tiro
/// de crânio. Sem alvo, paira subindo devagar perto de onde nasceu.
pub fn update_wither(
    boss: &mut WitherBoss,
    target: Option<WitherTarget>,
    difficulty: Difficulty,
    dt: f32,
) -> WitherOutcome {
    let dt = dt.min(0.05);
    let mut outcome = WitherOutcome::default();
    boss.age += dt;
    boss.hurt_timer = (boss.hurt_timer - dt).max(0.0);
    boss.attack_cooldown = (boss.attack_cooldown - dt).max(0.0);
    boss.shoot_cooldown = (boss.shoot_cooldown - dt).max(0.0);

    if boss.charging() {
        boss.charge_timer -= dt;
        // Sobe devagar enquanto carrega, como no clássico.
        boss.pos.y += dt * 0.6;
        if boss.charge_timer <= 0.0 {
            boss.charge_timer = 0.0;
            outcome.initial_blast_radius = Some(wither_blast_radius(difficulty, true));
        }
        return outcome;
    }

    // Voo: paira alguns blocos acima do alvo, mantendo distância de
    // tiro; sem alvo, fica onde está com leve balanço.
    let desired = match target {
        Some(t) => {
            let armored=boss.projectile_immune();
            let hover = t.pos + Vec3::new(0.0, if armored {1.5} else {3.5}, 0.0);
            let to_hover = hover - boss.pos;
            let horizontal = (to_hover.x * to_hover.x + to_hover.z * to_hover.z).sqrt();
            if horizontal < 6.0 {
                // Perto demais: recua um pouco para não colar no alvo.
                let away = Vec3::new(-to_hover.x, 0.0, -to_hover.z).normalized();
                away * (if armored {5.0} else {4.0}) + Vec3::new(0.0, to_hover.y.clamp(-2.0, 2.0), 0.0)
            } else {
                to_hover.normalized() * if armored {11.0} else {9.0}
            }
        }
        None => Vec3::new(0.0, (boss.age * 0.8).sin() * 0.6, 0.0),
    };
    let steer = (desired - boss.vel) * (dt * 2.2).min(1.0);
    boss.vel = boss.vel + steer;
    boss.pos = boss.pos + boss.vel * dt;
    // Não afunda no chão do mundo nem foge para o teto.
    boss.pos.y = boss.pos.y.clamp(4.0, 120.0);
    if boss.vel.x.abs() + boss.vel.z.abs() > 0.01 {
        boss.yaw = (-boss.vel.x).atan2(-boss.vel.z);
    } else if let Some(t) = target {
        let d = t.pos - boss.pos;
        boss.yaw = (-d.x).atan2(-d.z);
    }

    if let Some(t) = target {
        let dist = (boss.pos - t.pos).length();
        if t.is_player && dist < 2.6 && boss.attack_cooldown <= 0.0 {
            boss.attack_cooldown = 1.0;
            outcome.player_damage = 8.0;
            outcome.player_wither_secs = WITHER_EFFECT_SECS;
            let dir = Vec3::new(t.pos.x - boss.pos.x, 0.0, t.pos.z - boss.pos.z).normalized();
            outcome.player_knockback = dir * 9.0 + Vec3::new(0.0, 4.0, 0.0);
        }
        if boss.shoot_cooldown <= 0.0 && (4.0..=48.0).contains(&dist) {
            boss.shoot_cooldown = 1.6;
            let vel = (t.pos - boss.pos).normalized() * 20.0;
            outcome.projectile = Some(Projectile::new(
                ProjectileKind::WitherSkull,
                boss.pos + Vec3::new(0.0, 0.6, 0.0),
                vel,
                8.0,
            ).with_origin(crate::endgame::ProjectileOrigin::Wither));
        }
    }
    outcome
}
