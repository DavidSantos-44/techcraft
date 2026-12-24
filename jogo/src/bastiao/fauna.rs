use super::*;
use crate::{
    alchemy::{potion_item, EffectKind, PotionKind, PotionSpec, PotionVariant},
    dimension::Dimension,
    math::Aabb,
    mobs::{Mob, MobKind},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Tipo {
    Comum,
    Bruto,
    Javali,
    Filhote,
    Zumbi,
    Montaria,
}
use Tipo::*;
pub const ESPECIES: [Tipo; 6] = [Comum, Bruto, Javali, Filhote, Zumbi, Montaria];
pub const LIMITE: usize = 32;
#[derive(Clone, Debug, PartialEq)]
pub struct Animal {
    pub tipo: Tipo,
    pub pos: Vec3,
    pub vida: f32,
    pub ira: u16,
    pub troca: u16,
    pub fora: u16,
    pub sela: bool,
    pub espera: u16,
    pub yaw: f32,
    pub medo: u16,
    pub brilho: u8,
}
#[derive(Default, Debug, Clone)]
pub struct Estado {
    pub animais: Vec<Animal>,
    pub visitados: u32,
    pub sorte: u64,
    pub recarga: u16,
    pub montado: Option<usize>,
    pub acumulado: f32,
    pub cursor: usize,
    pub fase: u8,
    pub marcas: std::collections::HashMap<u64, u8>,
}
impl Animal {
    pub fn novo(tipo: Tipo, pos: Vec3) -> Self {
        Self {
            tipo,
            pos,
            vida: match tipo {
                Bruto => 50.,
                Javali | Zumbi => 40.,
                Filhote => 8.,
                Montaria => 20.,
                Comum => 16.,
            },
            ira: 0,
            troca: 0,
            fora: 0,
            sela: false,
            espera: 0,
            yaw: 0.,
            medo: 0,
            brilho: 0,
        }
    }
    pub fn caixa(&self) -> Aabb {
        let (r, h) = match self.tipo {
            Bruto => (0.42, 2.),
            Comum => (0.32, 1.85),
            Filhote => (0.3, 0.6),
            _ => (0.56, 1.1),
        };
        Aabb {
            min: self.pos - Vec3::new(r, 0., r),
            max: self.pos + Vec3::new(r, h, r),
        }
    }
    pub fn hostil(&self, ouro: bool) -> bool {
        match self.tipo {
            Comum => self.medo == 0 && self.troca == 0 && (!ouro || self.ira > 0),
            Bruto | Javali | Zumbi => true,
            _ => false,
        }
    }
    pub fn receber(&mut self) -> bool {
        if self.tipo != Comum || self.ira != 0 || self.troca != 0 || self.medo != 0 {
            return false;
        }
        self.troca = 60;
        true
    }
    pub fn selar(&mut self) -> bool {
        if self.tipo != Montaria || self.sela {
            return false;
        }
        self.sela = true;
        true
    }
    pub fn guiar(&mut self, w: &World, d: Vec3, vara: bool, dt: f32) {
        if self.sela && self.tipo == Montaria && vara {
            self.andar(
                w,
                d,
                dt.min(0.1) * if sobre_lava(w, self.pos) { 4.5 } else { 1.6 },
            );
        }
    }
    fn andar(&mut self, w: &World, d: Vec3, passo: f32) {
        let v = Vec3::new(d.x, 0., d.z).normalized();
        if v == Vec3::ZERO {
            return;
        }
        self.yaw = (-v.x).atan2(-v.z);
        let antes = self.pos;
        for dir in [v, Vec3::new(v.x, 0., 0.), Vec3::new(0., 0., v.z)] {
            let p = antes + dir * passo;
            for y in [0., 1., -1.] {
                self.pos = p + Vec3::new(0., y, 0.);
                let baixo = self.pos.block_pos() + IVec3::new(0, -1, 0);
                if !w.is_resident(baixo)
                    || !(w.is_solid(baixo) || self.tipo == Montaria && is_lava(w.get_block(baixo)))
                {
                    continue;
                }
                let mut bb = self.caixa();
                if self.tipo == Montaria {
                    bb.max.y += 1.85;
                }
                if !crate::physics::aabb_collides(w, bb)
                    && !is_lava(w.get_block(self.pos.block_pos()))
                {
                    return;
                }
            }
        }
        self.pos = antes;
    }
}
pub fn sobre_lava(w: &World, p: Vec3) -> bool {
    is_lava(w.get_block(p.block_pos() + IVec3::new(0, -1, 0)))
}
pub fn premio(rolagem: u64) -> (ItemId, u8) {
    let n = (rolagem / 100) as u8;
    match rolagem % 100 {
        0..=7 => (ITEM_ENDER_PEARL, 2 + n % 3),
        8..=17 => (
            potion_item(PotionSpec {
                kind: PotionKind::Effect(EffectKind::FireResistance),
                variant: PotionVariant::Base,
                splash: false,
            }),
            1,
        ),
        18..=32 => (ESPECTRAL, 6 + n % 7),
        33..=46 => (ItemId(CHOROSA.0), 1 + n % 3),
        47..=66 => (ITEM_LEATHER, 2 + n % 4),
        67..=80 => (ITEM_OBSIDIAN, 1),
        81..=90 => (ITEM_STRING, 3 + n % 7),
        _ => (ITEM_GRAVEL, 8 + n % 9),
    }
}
#[derive(Default)]
pub struct Eventos {
    pub itens: Vec<(Vec3, ItemId, u8)>,
    pub golpes: Vec<(f32, Vec3)>,
    pub novos: Vec<Mob>,
}
impl Estado {
    pub fn rolar(&mut self, seed: u64) -> u64 {
        self.sorte = self.sorte.wrapping_add(1);
        hash_region(seed ^ self.sorte, (1, 2), 0x187)
    }
    pub fn alarme(&mut self, p: Vec3) {
        for a in &mut self.animais {
            if matches!(a.tipo, Bruto | Comum) && (a.pos - p).length() <= 18. {
                a.ira = 300;
            }
        }
    }
    pub fn povoar(&mut self, w: &World, t: Variante) {
        let c = centro(w.seed, t);
        let mut pontos = vec![
            (Comum, 0, 21),
            (Montaria, 9, 21),
            (Bruto, 3, 4),
            (Bruto, -3, -4),
        ];
        if t == Variante::Estabulos {
            pontos.extend([(Javali, 16, 14), (Javali, -16, 14), (Filhote, 16, -14)])
        }
        for (i, (tipo, x, z)) in pontos.into_iter().enumerate() {
            let bit = 1u32 << (t as usize * 7 + i);
            let p = c + IVec3::new(x, 1, z);
            if self.visitados & bit == 0
                && w.is_resident(p)
                && w.get_block(p) == AIR
                && self.animais.len() < LIMITE
            {
                self.animais.push(Animal::novo(tipo, meio(p)));
                self.visitados |= bit;
            }
        }
    }
    // Lotes limitados a 10 Hz. A lista do perfil tem teto próprio, independente dos chunks do mundo.
    pub fn passo(
        &mut self,
        w: &World,
        p: Vec3,
        ouro: bool,
        alvo: bool,
        mobs: &mut [Mob],
    ) -> Eventos {
        let mut e = Eventos::default();
        // A conversão pode remover um suíno anterior à sela na lista.
        let montado = self.montado;
        self.fase = self.fase.wrapping_add(1);
        self.recarga = self.recarga.saturating_sub(1);
        self.marcas.retain(|_, t| {
            *t = t.saturating_sub(1);
            *t != 0
        });
        let inferno = w.dimension == Dimension::Infernal;
        if inferno && self.recarga == 0 {
            let g = centro(w.seed, Variante::Tesouro) + IVec3::new(0, 1, 5);
            if (meio(g) - p).length() < 15. && w.get_block(g) == GERADOR {
                self.recarga = 160;
                let q = meio(g) + Vec3::new(2., 0., 0.);
                if w.get_block(q.block_pos()) == AIR
                    && mobs
                        .iter()
                        .filter(|m| m.kind == MobKind::MagmaCube && (m.pos - q).length() < 16.)
                        .take(4)
                        .count()
                        < 4
                {
                    if let Some(m) = Mob::new_slime(MobKind::MagmaCube, q, self.rolar(w.seed), 2) {
                        e.novos.push(m)
                    }
                }
            }
        }
        for i in 0..self.animais.len() {
            self.animais[i].brilho = self.animais[i].brilho.saturating_sub(1);
            if self.montado == Some(i) {
                continue;
            }
            let pos = self.animais[i].pos;
            let dist = (p - pos).length();
            if dist > 48. || !w.is_resident(pos.block_pos()) {
                continue;
            }
            let perigo = if self.animais[i].tipo == Comum && self.fase % 5 == 1 {
                self.animais
                    .iter()
                    .find(|a| a.tipo == Zumbi && (a.pos - pos).length() < 8.)
                    .map(|a| a.pos)
                    .or_else(|| {
                        let q = pos.block_pos();
                        for x in -5..=5 {
                            for z in -5..=5 {
                                let b = q + IVec3::new(x, 0, z);
                                if w.get_block(b) == FOGO {
                                    return Some(meio(b));
                                }
                            }
                        }
                        None
                    })
            } else {
                None
            };
            let a = &mut self.animais[i];
            a.espera = a.espera.saturating_sub(1);
            a.ira = a.ira.saturating_sub(1);
            a.medo = a.medo.saturating_sub(1);
            if a.troca > 0 {
                a.troca -= 1;
                if a.troca == 0 {
                    let (id, n) = premio(self.rolar(w.seed));
                    e.itens.push((pos, id, n))
                }
                continue;
            }
            if inferno {
                a.fora = 0
            } else if matches!(a.tipo, Comum | Bruto | Javali | Filhote) {
                a.fora += 1;
                if a.fora >= 150 {
                    if matches!(a.tipo, Comum | Bruto) {
                        a.vida = 0.;
                        e.novos
                            .push(Mob::new(MobKind::PigZombie, pos, self.rolar(w.seed)));
                        continue;
                    }
                    a.tipo = Zumbi;
                }
            }
            if let Some(q) = perigo {
                a.medo = 20;
                a.andar(w, pos - q, 0.38);
                continue;
            }
            if a.medo > 0 {
                let fuga = Vec3::new(-a.yaw.sin(), 0., -a.yaw.cos());
                a.andar(w, fuga, 0.36);
                continue;
            }
            if a.tipo == Filhote && dist < 9. {
                a.andar(w, pos - p, 0.35);
                continue;
            }
            if a.tipo == Zumbi {
                // Janela rotativa para não percorrer a lista global de mobs.
                let inicio = (self.fase as usize * 16) % mobs.len().max(1);
                if let Some(m) = mobs[inicio..]
                    .iter_mut()
                    .take(16)
                    .filter(|m| m.health > 0. && (m.pos - pos).length() < dist.min(12.))
                    .min_by_key(|m| ((m.pos - pos).length() * 100.) as i32)
                {
                    if (m.pos - pos).length() > 1.8 {
                        a.andar(w, m.pos - pos, 0.32)
                    } else if a.espera == 0 {
                        m.hurt_physical(8., (m.pos - pos).normalized());
                        a.espera = 14
                    }
                    continue;
                }
            }
            if !alvo || !a.hostil(ouro) || dist > if a.ira > 0 { 30. } else { 12. } {
                continue;
            }
            if a.tipo == Comum
                && a.ira == 0
                && crate::raycast::raycast(
                    w,
                    pos + Vec3::new(0., 1.5, 0.),
                    (p - pos).normalized(),
                    dist,
                )
                .is_some()
            {
                continue;
            }
            let javali = matches!(a.tipo, Javali | Zumbi);
            if dist > 1.7 {
                a.andar(w, p - pos, if javali && dist < 7. { 0.65 } else { 0.31 })
            } else if a.espera == 0
                && crate::raycast::raycast(
                    w,
                    pos + Vec3::new(0., 0.8, 0.),
                    (p - pos).normalized(),
                    dist,
                )
                .is_none()
            {
                a.espera = 13;
                let dano = match a.tipo {
                    Bruto => 13.,
                    Comum => 5.,
                    _ => 9.,
                };
                e.golpes.push((
                    dano,
                    if javali {
                        (p - pos).normalized() * 8. + Vec3::new(0., 5., 0.)
                    } else {
                        Vec3::ZERO
                    },
                ));
            }
        }
        if let Some(i) = montado {
            self.montado = Some(self.animais[..i].iter().filter(|a| a.vida > 0.).count());
        }
        self.animais.retain(|a| a.vida > 0.);
        e
    }
}
