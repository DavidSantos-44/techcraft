use super::*;
use crate::{
    endgame::Projectile,
    math::Aabb,
    mobs::{Mob, MobKind},
    shell::Difficulty,
};
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Tipo {
    Besteiro,
    Vingador,
    Invocador,
    Devastador,
    Espirito,
}
use Tipo::*;
pub const TIPOS: [Tipo; 5] = [Besteiro, Vingador, Invocador, Devastador, Espirito];
pub const LIMITE: usize = 32;
pub const ORCAMENTO: usize = 12;
#[derive(Clone, Debug, PartialEq)]
pub struct Guarda {
    pub tipo: Tipo,
    pub pos: Vec3,
    pub vida: f32,
    pub recarga: u16,
    pub tempo: u16,
    pub capitao: bool,
    pub onda: bool,
    pub brilho: u16,
    pub yaw: f32,
    pub patrulha: bool,
}
impl Guarda {
    pub fn novo(tipo: Tipo, pos: Vec3) -> Self {
        Self {
            tipo,
            pos,
            vida: match tipo {
                Devastador => 90.,
                Espirito => 12.,
                _ => 24.,
            },
            recarga: 5,
            tempo: if tipo == Espirito { 250 } else { 0 },
            capitao: false,
            onda: false,
            brilho: 0,
            yaw: 0.,
            patrulha: false,
        }
    }
    pub fn caixa(&self) -> Aabb {
        let (r, h) = match self.tipo {
            Devastador => (0.77, 2.6),
            Espirito => (0.27, 0.85),
            _ => (0.34, 1.94),
        };
        Aabb {
            min: self.pos - Vec3::new(r, 0., r),
            max: self.pos + Vec3::new(r, h, r),
        }
    }
    fn andar(&mut self, w: &World, d: Vec3, vel: f32) {
        if self.tipo == Espirito {
            self.pos = self.pos + d.normalized() * vel;
            return;
        }
        let v = Vec3::new(d.x, 0., d.z).normalized();
        let inicio = self.pos;
        for dir in [v, Vec3::new(v.x, 0., 0.), Vec3::new(0., 0., v.z)] {
            if dir.length() < 0.01 {
                continue;
            }
            for y in [0., 1., -1.] {
                self.pos = inicio + dir * vel + Vec3::new(0., y, 0.);
                let p = self.pos.block_pos();
                if w.is_resident(p)
                    && w.is_solid(p + IVec3::new(0, -1, 0))
                    && !crate::physics::aabb_collides(w, self.caixa())
                {
                    return;
                }
            }
        }
        self.pos = inicio
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Invasao {
    pub centro: IVec3,
    pub onda: u8,
    pub total: u8,
    pub espera: u8,
    pub bruxa: Option<u64>,
    pub inicial: u8,
}
#[derive(Default, Clone, Debug)]
pub struct Estado {
    pub guardas: Vec<Guarda>,
    pub residentes: u16,
    pub pressagio: u32,
    pub heroi: u32,
    pub invasao: Option<Invasao>,
    pub derrota: bool,
    pub relogio: u32,
    pub acumulado: f32,
    pub alvos: Vec<(usize, u64, Vec3)>,
    pub ultimo_sino: Option<(Vec3, u8)>,
    pub presas: Vec<(Vec3, u8)>,
}
#[derive(Default)]
pub struct Eventos {
    pub dano: f32,
    pub impulso: Vec3,
    pub flechas: Vec<Projectile>,
    pub quebrar: Vec<IVec3>,
    pub impactos: Vec<Vec3>,
}
fn livre(w: &World, c: IVec3) -> Option<Vec3> {
    for y in [1, 2, 0, 3, -1, 4, -2] {
        let p = c + IVec3::new(0, y, 0);
        if w.is_resident(p)
            && w.is_solid(p + IVec3::new(0, -1, 0))
            && (0..3).all(|h| !w.is_solid(p + IVec3::new(0, h, 0)))
        {
            return Some(meio(p));
        }
    }
    None
}
pub fn ondas(d: Difficulty) -> u8 {
    match d {
        Difficulty::Peaceful => 0,
        Difficulty::Easy => 3,
        Difficulty::Normal => 5,
        Difficulty::Hard => 7,
    }
}
pub fn presas(origem: Vec3, alvo: Vec3) -> Vec<Vec3> {
    let d = alvo - origem;
    if d.length() < 4. {
        (0..12)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 12.;
                origem + Vec3::new(a.cos(), 0., a.sin()) * 2.
            })
            .collect()
    } else {
        (1..=12)
            .map(|i| origem + d.normalized() * (i as f32 * 1.25))
            .collect()
    }
}
impl Estado {
    pub fn povoar(&mut self, w: &World, mobs: &mut Vec<Mob>, jogador: Vec3) {
        let Some(pl) = disponivel(w.seed) else { return };
        let mut colocar = |bit: u16, tipo: Tipo, p: IVec3, capitao: bool| {
            if self.residentes & (1 << bit) != 0
                || self.guardas.len() >= LIMITE - ORCAMENTO
                || !w.is_resident(p)
                || (meio(p) - jogador).length() > 64.
            {
                return;
            }
            let mut g = Guarda::novo(tipo, meio(p));
            g.capitao = capitao;
            self.guardas.push(g);
            self.residentes |= 1 << bit;
        };
        if let Some(c) = pl.casa {
            for (i, (tipo, x, y, z)) in [
                (Besteiro, 0, 1, 13),
                (Vingador, -11, 1, 9),
                (Vingador, 9, 1, -6),
                (Invocador, 0, 7, 4),
                (Vingador, 10, 7, 10),
            ]
            .into_iter()
            .enumerate()
            {
                colocar(i as u16, tipo, c + IVec3::new(x, y, z), i == 0)
            }
        }
        let c = pl.posto;
        for (i, (x, y, z)) in [(2, 13, -2), (-3, 1, 4), (3, 1, 5)].into_iter().enumerate() {
            colocar(5 + i as u16, Besteiro, c + IVec3::new(x, y, z), i == 0)
        }
        let cela = c + IVec3::new(9, 1, 0);
        if self.residentes & 256 == 0
            && w.is_resident(cela)
            && (meio(cela) - jogador).length() < 48.
        {
            let mut g = Mob::new(
                MobKind::Golem,
                meio(cela),
                hash_region(w.seed, (c.x, c.z), 900),
            );
            g.home_center = Some(c);
            mobs.push(g);
            self.residentes |= 256;
        }
    }
    pub fn patrulhar(&mut self, w: &World, p: Vec3) {
        if self.invasao.is_some()
            || self.guardas.len() + 3 > LIMITE - ORCAMENTO
            || self.guardas.iter().any(|g| g.patrulha)
        {
            return;
        }
        let h = hash_region(w.seed, (p.x as i32, p.z as i32), self.relogio as u64);
        let x = p.x as i32 + if h % 2 == 0 { 26 } else { -26 };
        let mut primeiro = true;
        for i in 0..3 {
            let z = p.z as i32 + i * 2;
            let q = IVec3::new(x, terrain_height(w.seed, x, z), z);
            if let Some(pos) = livre(w, q) {
                let mut g = Guarda::novo(Besteiro, pos);
                g.patrulha = true;
                g.capitao = primeiro;
                primeiro = false;
                self.guardas.push(g)
            }
        }
    }
    pub fn tocar(&mut self, p: Vec3) {
        self.ultimo_sino = Some((p, 60));
        for a in &mut self.guardas {
            if (a.pos - p).length() <= 48. {
                a.brilho = 60
            }
        }
    }
    pub fn ferir(&mut self, i: usize, dano: f32, jogador: bool) -> Option<(Vec3, ItemId)> {
        let g = self.guardas.get_mut(i)?;
        g.vida -= dano;
        if g.vida > 0. {
            return None;
        }
        let g = self.guardas.swap_remove(i);
        if g.capitao && jogador && self.invasao.is_none() {
            self.pressagio = 60000
        }
        if g.tipo == Devastador && g.onda {
            let mut cavaleiro = Guarda::novo(Besteiro, g.pos);
            cavaleiro.onda = true;
            self.guardas.push(cavaleiro)
        }
        Some((
            g.pos,
            match g.tipo {
                Invocador => TOTEM,
                Devastador => ITEM_SADDLE,
                Vingador => ITEM_IRON_AXE,
                Besteiro => ITEM_ARROW,
                Espirito => ITEM_IRON_SWORD,
            },
        ))
    }
    pub fn restantes(&self) -> usize {
        self.guardas
            .iter()
            .filter(|a| a.onda && a.tipo != Espirito)
            .count()
            + usize::from(self.invasao.as_ref().is_some_and(|r| r.bruxa.is_some()))
    }
    pub fn progresso(&self) -> Option<(String, f32)> {
        let r = self.invasao.as_ref()?;
        Some((
            format!("INVASAO  {}/{}", r.onda, r.total),
            (self.restantes() as f32 / r.inicial.max(1) as f32).min(1.),
        ))
    }
    // Uma atualização por segundo junto da ativação das vilas. O passo da IA
    // usa índices validados pelo id estável, nunca procura a população inteira.
    pub fn vila(&mut self, w: &World, p: Vec3, d: Difficulty, mobs: &mut Vec<Mob>) {
        self.alvos.clear();
        // Um vingador que saiu da mansão também persegue moradores fora do cerco.
        if self.invasao.is_none()
            && self.pressagio == 0
            && self
                .guardas
                .iter()
                .any(|a| a.tipo == Vingador && (a.pos - p).length() < 40.)
        {
            self.alvos.extend(
                mobs.iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        m.kind == MobKind::Villager && m.health > 0. && (m.pos - p).length() < 48.
                    })
                    .take(16)
                    .map(|(i, m)| (i, m.id, m.pos)),
            );
            return;
        }
        let centro = if let Some(r) = &self.invasao {
            r.centro
        } else if self.pressagio > 0 && ondas(d) > 0 {
            let q = p.block_pos();
            let Some(c) =
                crate::village::village_center(w.seed, crate::village::region_of(q.x, q.z))
            else {
                return;
            };
            if (meio(c) - p).length() > 32. {
                return;
            }
            c
        } else {
            return;
        };
        if (meio(centro) - p).length() > 64. || !w.is_resident(centro) {
            return;
        }
        let mut bruxa_viva = false;
        for (i, m) in mobs.iter().enumerate() {
            if m.health <= 0. {
                continue;
            }
            if m.kind == MobKind::Villager && m.villager.is_some_and(|v| v.village_center == centro)
            {
                self.alvos.push((i, m.id, m.pos))
            }
            if m.kind == MobKind::Witch
                && self.invasao.as_ref().is_some_and(|r| r.bruxa == Some(m.id))
            {
                bruxa_viva = true
            }
        }
        if self.invasao.is_none() {
            if self.alvos.is_empty() {
                return;
            }
            self.pressagio = 0;
            self.derrota = false;
            self.invasao = Some(Invasao {
                centro,
                onda: 0,
                total: ondas(d),
                espera: 0,
                bruxa: None,
                inicial: 0,
            })
        }
        if self.alvos.is_empty() || d == Difficulty::Peaceful {
            self.derrota = self.alvos.is_empty();
            self.guardas.retain(|g| !g.onda);
            self.invasao = None;
            self.presas.clear();
            return;
        }
        if !bruxa_viva {
            self.invasao.as_mut().unwrap().bruxa = None
        }
        if self.restantes() != 0 {
            return;
        }
        let r = self.invasao.as_mut().unwrap();
        if r.onda == r.total {
            self.heroi = 24000;
            self.invasao = None;
            self.guardas.retain(|g| !g.onda);
            self.presas.clear();
            return;
        }
        if r.espera > 0 {
            r.espera -= 1;
            return;
        }
        self.guardas.retain(|g| !g.onda);
        let n = r.onda + 1;
        let qtd = 2 + n as usize / 2;
        let mut pontos = vec![];
        for i in 0..32 {
            let a = (i as f32 * 0.618 + n as f32) * std::f32::consts::TAU;
            let q = centro + IVec3::new((a.cos() * 14.) as i32, 0, (a.sin() * 14.) as i32);
            if let Some(pos) = livre(w, q) {
                pontos.push(pos)
            }
            if pontos.len() == qtd + 1 {
                break;
            }
        }
        if pontos.len() <= qtd || self.guardas.len() + qtd + 1 > LIMITE {
            return;
        }
        r.onda = n;
        r.espera = 3;
        r.inicial = qtd as u8;
        for (i, &pos) in pontos[..qtd].iter().enumerate() {
            let tipo = match i {
                0 if n >= 3 => Devastador,
                1 if n >= 3 => Invocador,
                0 | 2 => Vingador,
                _ => Besteiro,
            };
            let mut g = Guarda::novo(tipo, pos);
            g.onda = true;
            self.guardas.push(g)
        }
        if n >= 2 {
            let id = hash_region(w.seed, (centro.x, centro.z), self.relogio as u64 + n as u64);
            let m = Mob::new(MobKind::Witch, pontos[qtd], id);
            r.bruxa = Some(m.id);
            r.inicial += 1;
            mobs.push(m);
        }
    }
    pub fn passo(&mut self, w: &World, p: Vec3, alvo: bool, mobs: &mut [Mob]) -> Eventos {
        self.relogio = self.relogio.wrapping_add(1);
        self.ultimo_sino = self
            .ultimo_sino
            .and_then(|(p, t)| if t > 1 { Some((p, t - 1)) } else { None });
        self.pressagio = self.pressagio.saturating_sub(1);
        self.heroi = self.heroi.saturating_sub(1);
        let mut e = Eventos::default();
        self.presas.retain_mut(|(q, t)| {
            *t = t.saturating_sub(1);
            if *t > 0 {
                return true;
            }
            e.impactos.push(*q);
            if alvo && (*q - p).length() < 1.4 {
                e.dano = e.dano.max(6.)
            }
            for &(i, id, _) in &self.alvos {
                if let Some(m) = mobs
                    .get_mut(i)
                    .filter(|m| m.id == id && (m.pos - *q).length() < 1.)
                {
                    m.hurt(6., Vec3::ZERO);
                }
            }
            false
        });
        let mut novos = vec![];
        let mut vagas = (LIMITE - self.guardas.len())
            .min(ORCAMENTO.saturating_sub(self.guardas.iter().filter(|a| a.onda).count() + 1));
        for g in &mut self.guardas {
            g.brilho = g.brilho.saturating_sub(1);
            if g.tipo == Espirito {
                g.tempo = g.tempo.saturating_sub(1);
                if g.tempo == 0 {
                    g.vida = 0.;
                    continue;
                }
            }
            let dist = (g.pos - p).length();
            if g.patrulha && dist > 72. {
                g.vida = 0.;
                continue;
            }
            if dist > 64. || !w.is_resident(g.pos.block_pos()) {
                continue;
            }
            g.recarga = g.recarga.saturating_sub(1);
            let mut vitima = None;
            let mut q = p;
            let mut alcance = if alvo { dist } else { f32::MAX };
            if g.onda || g.tipo == Vingador {
                for &(i, id, _) in &self.alvos {
                    if let Some(m) = mobs.get(i).filter(|m| m.id == id && m.health > 0.) {
                        let d = (m.pos - g.pos).length();
                        if d < alcance {
                            q = m.pos;
                            vitima = Some(i);
                            alcance = d
                        }
                    }
                }
            }
            if alcance
                > if g.onda {
                    80.
                } else if g.patrulha {
                    36.
                } else {
                    16.
                }
            {
                continue;
            }
            let d = q - g.pos;
            g.yaw = (-d.x).atan2(-d.z);
            let olho = g.pos + Vec3::new(0., 1.45, 0.);
            let visivel = crate::raycast::raycast(w, olho, d.normalized(), alcance).is_none();
            if g.tipo == Espirito {
                g.andar(w, d + Vec3::new(0., 1., 0.), 0.52)
            } else if g.tipo == Besteiro && visivel && alcance < 15. {
                if g.recarga == 0 {
                    if let Some(i) = vitima {
                        mobs[i].hurt(4., d.normalized());
                    } else {
                        e.flechas
                            .push(Projectile::skeleton_arrow(olho, q + Vec3::new(0., 1., 0.)))
                    }
                    g.recarga = 24
                }
                continue;
            } else if g.tipo == Invocador && alcance < 15. && visivel {
                if g.recarga == 0 {
                    if self.presas.len() <= 36 {
                        for (i, v) in presas(g.pos, q).into_iter().enumerate() {
                            if let Some(base) = livre(w, v.block_pos() + IVec3::new(0, -1, 0)) {
                                self.presas.push((base, 4 + i as u8 / 2))
                            }
                        }
                    }
                    for s in [-1., 1.] {
                        if vagas > 0 {
                            let mut a = Guarda::novo(Espirito, g.pos + Vec3::new(s, 1., 0.));
                            a.onda = g.onda;
                            novos.push(a);
                            vagas -= 1
                        }
                    }
                    g.recarga = 70
                }
                continue;
            } else if alcance > 1.65 {
                g.andar(
                    w,
                    d,
                    if g.tipo == Devastador && alcance < 10. {
                        0.65
                    } else {
                        0.28
                    },
                )
            }
            if g.tipo == Devastador {
                for x in -1..=1 {
                    for z in -1..=1 {
                        let cell = g.pos.block_pos() + IVec3::new(x, 0, z);
                        if plantacao(w.get_block(cell)) {
                            e.quebrar.push(cell)
                        }
                    }
                }
            }
            if g.recarga == 0
                && alcance < if g.tipo == Devastador { 3. } else { 1.95 }
                && (visivel || g.tipo == Espirito)
            {
                let dano = match g.tipo {
                    Vingador => 12.,
                    Devastador => 14.,
                    _ => 5.,
                };
                if g.tipo == Devastador {
                    if dist < 3. && alvo {
                        e.dano = e.dano.max(dano);
                        e.impulso = (p - g.pos).normalized() * 9. + Vec3::new(0., 4., 0.)
                    }
                    for &(i, id, _) in &self.alvos {
                        if let Some(m) = mobs
                            .get_mut(i)
                            .filter(|m| m.id == id && (m.pos - g.pos).length() < 3.)
                        {
                            m.hurt(dano, d.normalized());
                        }
                    }
                } else if let Some(i) = vitima {
                    mobs[i].hurt(dano, d.normalized());
                } else {
                    e.dano = e.dano.max(dano)
                }
                g.recarga = 15;
            }
        }
        self.guardas.retain(|g| g.vida > 0.);
        self.guardas.extend(novos);
        e
    }
}
