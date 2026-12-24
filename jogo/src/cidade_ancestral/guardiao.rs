//! Sentinela de basalto. A mira vem do último estímulo e do olfato,
//! independentemente da câmera e da orientação do jogador.
use super::*;
use crate::math::Aabb;
pub const VIDA: f32 = 500.;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ataque {
    Golpe,
    Sonico,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interesse {
    pub id: u64,
    pub local: Vec3,
    pub ira: u8,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Guardiao {
    pub pos: Vec3,
    pub vida: f32,
    pub alvos: Vec<Interesse>,
    pub emergindo: u8,
    pub silencio: u16,
    pub espera: u16,
    pub idade: u32,
    pub yaw: f32,
    pub ferido: u8,
}
fn livre(w: &World, v: Vec3) -> bool {
    let p = v.block_pos();
    w.is_resident(p)
        && w.is_solid(p + IVec3::new(0, -1, 0))
        && (0..3).all(|dy| !w.is_solid(p + IVec3::new(0, dy, 0)))
}
impl Guardiao {
    pub fn nascer(w: &World, p: IVec3) -> Option<Self> {
        for r in 2i32..=5 {
            for (dx, dz) in [(r, 0), (-r, 0), (0, r), (0, -r)] {
                let pos = meio(p + IVec3::new(dx, 0, dz)) - Vec3::new(0., 0.5, 0.);
                if livre(w, pos) {
                    return Some(Self {
                        pos,
                        vida: VIDA,
                        alvos: vec![],
                        emergindo: 60,
                        silencio: 0,
                        espera: 0,
                        idade: 0,
                        yaw: 0.,
                        ferido: 0,
                    });
                }
            }
        }
        None
    }
    pub fn irritar(&mut self, id: u64, local: Vec3, valor: u8) {
        if self.emergindo != 0 || self.silencio >= 1200 {
            return;
        }
        self.silencio = 0;
        if let Some(a) = self.alvos.iter_mut().find(|a| a.id == id) {
            a.local = local;
            a.ira = a.ira.saturating_add(valor).min(150);
        } else {
            if self.alvos.len() == 8 {
                let i = self
                    .alvos
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, a)| a.ira)
                    .unwrap()
                    .0;
                self.alvos.swap_remove(i);
            }
            self.alvos.push(Interesse {
                id,
                local,
                ira: valor.min(150),
            });
        }
    }
    pub fn ouvir(&mut self, p: Vec3, tipo: Evento) {
        // Flechas distraem sem revelar o atirador.
        if tipo == Evento::Impacto {
            self.irritar(0, p, 20)
        } else {
            self.irritar(1, p, if tipo == Evento::Corrida { 50 } else { 35 })
        }
    }
    pub fn sumiu(&self) -> bool {
        self.silencio >= 1260 || self.vida <= 0.
    }
    pub fn altura(&self) -> f32 {
        1. - (self.emergindo as f32 + self.silencio.saturating_sub(1200) as f32) / 60.
    }
    pub fn caixa(&self) -> Aabb {
        Aabb {
            min: self.pos - Vec3::new(0.48, 0., 0.48),
            max: self.pos + Vec3::new(0.48, 2.85, 0.48),
        }
    }
    pub fn ferir(&mut self, dano: f32, origem: Vec3) -> bool {
        if self.emergindo > 0 || self.silencio >= 1200 || self.ferido > 0 || self.vida <= 0. {
            return false;
        }
        self.vida = (self.vida - dano.max(0.)).max(0.);
        self.irritar(1, origem, 100);
        self.ferido = 8;
        self.vida == 0.
    }
    pub fn tick(&mut self, w: &World, jogador: Option<Vec3>) -> Option<Ataque> {
        self.idade = self.idade.wrapping_add(1);
        if self.emergindo > 0 {
            self.emergindo -= 1;
            return None;
        }
        self.silencio += 1;
        if self.silencio >= 1200 {
            return None;
        }
        self.espera = self.espera.saturating_sub(1);
        self.ferido = self.ferido.saturating_sub(1);
        if self.idade % 20 == 0 {
            for a in &mut self.alvos {
                a.ira = a.ira.saturating_sub(2)
            }
            self.alvos.retain(|a| a.ira != 0);
        }
        if self.idade % 50 == 0 {
            if let Some(v) = jogador.filter(|&v| (v - self.pos).length() < 6.) {
                self.irritar(1, v, 25)
            }
        }
        let a = *self.alvos.iter().max_by_key(|a| a.ira)?;
        let d = a.local - self.pos;
        self.yaw = (-d.x).atan2(-d.z);
        if a.id == 1 && a.ira >= 80 && self.espera == 0 {
            if let Some(v) = jogador.filter(|v| (*v - a.local).length() < 3.) {
                let dist = (v - self.pos).length();
                if dist <= 2.6
                    && crate::raycast::raycast_solid(
                        w,
                        self.pos + Vec3::new(0., 1., 0.),
                        (v - self.pos).normalized(),
                        dist,
                    )
                    .is_none()
                {
                    self.espera = 20;
                    return Some(Ataque::Golpe);
                }
                if dist <= 15. {
                    self.espera = 60;
                    return Some(Ataque::Sonico);
                }
            }
        }
        let dir = Vec3::new(d.x, 0., d.z);
        if dir.length() > 1.4 {
            let passo = dir.normalized() * if a.ira >= 80 { 0.18 } else { 0.085 };
            for deslocamento in [
                passo,
                Vec3::new(passo.x, 0., 0.),
                Vec3::new(0., 0., passo.z),
            ] {
                if deslocamento.length() < 0.001 {
                    continue;
                }
                for dy in [0., 1., -1.] {
                    let p = self.pos + deslocamento + Vec3::new(0., dy, 0.);
                    if livre(w, p) {
                        self.pos = p;
                        return None;
                    }
                }
            }
        }
        None
    }
}
