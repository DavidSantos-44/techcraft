//! Núcleo discreto das nuvens do dragão, independente da janela e do gerenciador de entidades.
//! Uma atualização representa um tick de mundo (20 Hz); o chamador mantém a origem e o ciclo da luta.
use crate::math::{Aabb, Vec3};

const WAIT_TICKS: u16 = 20;
const CHECK_TICKS: u16 = 5;
const REAPPLICATION_TICKS: u16 = 20;
const HEIGHT: f32 = 0.5;
const BOTTLE_REACH: f32 = 2.0;
const BOTTLE_SHRINK: f32 = 0.5;

/// Shared Java AreaEffectCloud spatial test: thin AABB and horizontal
/// center radius. Dragon breath uses exactly its previous geometry.
pub(crate) fn cloud_bounds(pos:Vec3,radius:f32)->Aabb{
    Aabb{min:pos-Vec3::new(radius,0.,radius),max:pos+Vec3::new(radius,HEIGHT,radius)}
}
pub(crate) fn cloud_contact(pos:Vec3,radius:f32,target:Aabb)->bool{
    if !cloud_bounds(pos,radius).intersects(target){return false;}
    let x=(target.min.x+target.max.x)*0.5-pos.x;
    let z=(target.min.z+target.max.z)*0.5-pos.z;
    x*x+z*z<=radius*radius
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreathSource {
    Fireball,
    PerchedFlame,
}
impl BreathSource {
    fn duration(self) -> u16 {
        match self {
            Self::Fireball => 600,
            Self::PerchedFlame => 200,
        }
    }
    fn initial_radius(self) -> f32 {
        match self {
            Self::Fireball => 3.0,
            Self::PerchedFlame => 5.0,
        }
    }
    fn growth(self) -> f32 {
        match self {
            Self::Fireball => 4.0 / 600.0,
            Self::PerchedFlame => 0.0,
        }
    }
    fn damage(self) -> f32 {
        match self {
            Self::Fireball => 6.0,
            Self::PerchedFlame => 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DragonBreath {
    pub source: BreathSource,
    pub pos: Vec3,
    age: u16,
    radius: f32,
    removed: bool,
}

impl DragonBreath {
    pub fn new(source: BreathSource, pos: Vec3) -> Self {
        Self {
            source,
            pos,
            age: 0,
            radius: source.initial_radius(),
            removed: false,
        }
    }
    pub fn age(self) -> u16 {
        self.age
    }
    pub fn radius(self) -> f32 {
        self.radius
    }
    pub fn is_alive(self) -> bool {
        !self.removed
    }
    pub fn is_waiting(self) -> bool {
        !self.removed && self.age < WAIT_TICKS
    }

    /// O sopro pousado é removido quando a fase de chama termina, mesmo
    /// se a duração interna da área ainda não tiver acabado.
    pub fn on_flame_phase_end(&mut self) {
        if self.source == BreathSource::PerchedFlame {
            self.removed = true;
        }
    }

    pub fn tick(&mut self) {
        if self.removed {
            return;
        }
        self.age += 1;
        if self.age >= WAIT_TICKS + self.source.duration() {
            self.removed = true;
        } else if !self.is_waiting() && self.source.growth() != 0.0 {
            let radius = self.radius + self.source.growth();
            if radius < 0.5 {
                self.removed = true;
            } else {
                self.radius = radius.min(32.0);
            }
        }
    }

    pub fn bounds(self)->Aabb{cloud_bounds(self.pos,self.radius)}
    /// Prazo de reaplicação é independente por vítima e por nuvem.
    /// O chamador guarda o marco junto ao identificador da vítima.
    pub fn damage_at(self, target: Aabb, next_allowed: &mut u16) -> Option<f32> {
        if !self.is_alive()
            || self.is_waiting()
            || self.age % CHECK_TICKS != 0
            || self.age < *next_allowed
            || !cloud_contact(self.pos,self.radius,target)
        {
            return None;
        }
        *next_allowed = self.age + REAPPLICATION_TICKS;
        Some(self.source.damage())
    }

    /// O jogo só deve chamar após escolher esta nuvem na consulta de uso
    /// do frasco. Essa consulta é espacial, não um teste de mira.
    pub fn can_bottle(self, player: Aabb) -> bool {
        let reach = Vec3::new(BOTTLE_REACH, BOTTLE_REACH, BOTTLE_REACH);
        self.is_alive()
            && self.bounds().intersects(Aabb {
                min: player.min - reach,
                max: player.max + reach,
            })
    }
    pub fn bottle(&mut self, player: Aabb) -> bool {
        if !self.can_bottle(player) {
            return false;
        }
        self.radius = (self.radius - BOTTLE_SHRINK).max(0.0);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(x: f32, y: f32, z: f32) -> Aabb {
        Aabb {
            min: Vec3::new(x - 0.3, y, z - 0.3),
            max: Vec3::new(x + 0.3, y + 1.8, z + 0.3),
        }
    }

    #[test]
    fn impacto_aereo_espera_20_ticks_e_dano_reaplica_por_vitima() {
        let mut cloud = DragonBreath::new(BreathSource::Fireball, Vec3::ZERO);
        let mut a = 0;
        let mut b = 0;
        for _ in 0..19 {
            cloud.tick();
            assert_eq!(cloud.damage_at(actor(0.0, 0.0, 0.0), &mut a), None);
        }
        cloud.tick();
        assert_eq!(cloud.damage_at(actor(0.0, 0.0, 0.0), &mut a), Some(6.0));
        assert_eq!(cloud.damage_at(actor(0.5, 0.0, 0.0), &mut b), Some(6.0));
        for _ in 0..19 {
            cloud.tick();
            assert_eq!(cloud.damage_at(actor(0.0, 0.0, 0.0), &mut a), None);
        }
        cloud.tick();
        assert_eq!(cloud.damage_at(actor(0.0, 0.0, 0.0), &mut a), Some(6.0));
    }

    #[test]
    fn raio_aereo_cresce_ate_a_expiracao() {
        let mut cloud = DragonBreath::new(BreathSource::Fireball, Vec3::ZERO);
        for _ in 0..19 {
            cloud.tick();
        }
        assert_eq!(cloud.radius(), 3.0);
        cloud.tick();
        assert!((cloud.radius() - (3.0 + 4.0 / 600.0)).abs() < 0.0001);
        for _ in 20..619 {
            cloud.tick();
        }
        assert!(cloud.is_alive() && (cloud.radius() - 7.0).abs() < 0.001);
        cloud.tick();
        assert_eq!(cloud.age(), 620);
        assert!(!cloud.is_alive());
    }

    #[test]
    fn pouso_tem_raio_fixo_dano_menor_e_fim_da_fase_remove_nuvem() {
        let mut cloud = DragonBreath::new(BreathSource::PerchedFlame, Vec3::ZERO);
        for _ in 0..20 {
            cloud.tick();
        }
        assert_eq!(cloud.radius(), 5.0);
        assert_eq!(cloud.damage_at(actor(4.0, 0.0, 0.0), &mut 0), Some(3.0));
        cloud.on_flame_phase_end();
        assert!(!cloud.is_alive());
        assert!(!cloud.bottle(actor(0.0, 0.0, 0.0)));
    }

    #[test]
    fn alcance_de_frasco_nao_e_raio_de_dano_e_reduz_meio_bloco() {
        let mut cloud = DragonBreath::new(BreathSource::PerchedFlame, Vec3::ZERO);
        let outside = actor(6.9, 0.0, 0.0);
        assert!(cloud.bottle(outside));
        assert_eq!(cloud.radius(), 4.5);
        assert!(!cloud.bottle(outside));
        for _ in 0..20 {
            cloud.tick();
        }
        assert_eq!(cloud.damage_at(actor(4.3, 0.0, 4.3), &mut 0), None);
        assert_eq!(cloud.damage_at(actor(0.0, 0.75, 0.0), &mut 0), None);
    }

    #[test]
    fn reduzir_area_aerea_demais_a_remove_ao_ativar() {
        let mut cloud = DragonBreath::new(BreathSource::Fireball, Vec3::ZERO);
        for _ in 0..6 {
            assert!(cloud.bottle(actor(0., 0., 0.)));
        }
        assert_eq!(cloud.radius(), 0.);
        for _ in 0..20 {
            cloud.tick();
        }
        assert!(!cloud.is_alive());
    }

    #[test]
    fn fim_do_pouso_nao_remove_as_nuvens_do_ar() {
        let mut cloud = DragonBreath::new(BreathSource::Fireball, Vec3::ZERO);
        cloud.on_flame_phase_end();
        assert!(cloud.is_alive());
    }
}

#[derive(Clone, Debug, Default)]
pub struct BreathField {
    clouds: Vec<(DragonBreath, u16)>,
    elapsed: f32,
}

impl BreathField {
    pub fn clouds(&self) -> impl Iterator<Item = &DragonBreath> {
        self.clouds.iter().map(|(cloud, _)| cloud)
    }

    pub fn emit(&mut self, source: BreathSource, pos: Vec3) {
        // Limite contra acúmulo excepcional: o ciclo natural emite bem menos.
        if self.clouds.len() == 16 { self.clouds.remove(0); }
        self.clouds.push((DragonBreath::new(source, pos), 0));
    }

    pub fn stop_perched(&mut self) {
        for (cloud, _) in &mut self.clouds { cloud.on_flame_phase_end(); }
        self.clouds.retain(|(cloud, _)| cloud.is_alive());
    }

    pub fn bottle(&mut self, player: Aabb) -> bool {
        self.clouds.iter_mut().any(|(cloud, _)| cloud.bottle(player))
    }

    pub fn tick_player(&mut self, dt: f32, player: Option<Aabb>) -> f32 {
        if self.clouds.is_empty() {
            self.elapsed = 0.0;
            return 0.0;
        }
        let mut damage = 0.0;
        self.elapsed += dt.clamp(0.0, 0.25);
        while self.elapsed >= 0.05 {
            self.elapsed -= 0.05;
            for (cloud, cooldown) in &mut self.clouds {
                cloud.tick();
                if let Some(player) = player {
                    damage += cloud.damage_at(player, cooldown).unwrap_or(0.0);
                }
            }
            self.clouds.retain(|(cloud, _)| cloud.is_alive());
        }
        damage
    }
}
