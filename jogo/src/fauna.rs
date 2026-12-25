//! Grupos limitados de animais pequenos e atributos adicionais da frota existente.
use crate::{
    biome::Biome,
    cat_qa::{use_cat, Cat, CatUse, PlayerUse},
    dye_palette::DyeColor,
    horse::{HorseFleet, HorseRecord},
    item::*,
    math::{Aabb, IVec3, Vec3},
    world::World,
};
use std::num::{NonZeroU32, NonZeroU64};
pub const LIMITE: usize = 32;
pub const GATOS: usize = 12;
pub const DONO: NonZeroU64 = NonZeroU64::MIN;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Tipo {
    Morcego,
    Papagaio,
    Jaguatirica,
    Endermite,
}
use Tipo::*;
#[derive(Clone, Debug, PartialEq)]
pub struct Bicho {
    pub tipo: Tipo,
    pub pos: Vec3,
    pub cor: u8,
    pub dono: Option<NonZeroU64>,
    pub ombro: bool,
    pub dorme: bool,
    pub vida: f32,
    pub tempo: f32,
    pub danca: bool,
}
impl Bicho {
    pub fn caixa(&self) -> Aabb {
        crate::vehicle::body(
            self.pos,
            0.32,
            match self.tipo {
                Endermite => 0.34,
                Jaguatirica => 0.7,
                _ => 0.82,
            },
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Gato {
    pub gato: Cat,
    pub coleira: DyeColor,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Raca {
    Burro,
    Mula,
    Esqueleto,
    Zumbi,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Montaria {
    pub id: u32,
    pub raca: Raca,
    pub bau: bool,
    pub carga: Vec<ItemStack>,
    pub armadilha: bool,
}
impl Montaria {
    pub fn nova(id: u32, raca: Raca) -> Self {
        Self {
            id,
            raca,
            bau: false,
            carga: vec![],
            armadilha: raca == Raca::Esqueleto,
        }
    }
    pub fn carga(&mut self, i: &mut Inventory, r: &ItemRegistry, domado: bool) -> bool {
        if !domado || !matches!(self.raca, Raca::Burro | Raca::Mula) {
            return false;
        }
        if !self.bau {
            if i.held().is_some_and(|s| s.item == ITEM_CHEST) {
                self.bau = i.consume_from(i.selected, 1);
                return true;
            }
            return false;
        }
        if let Some(s) = i.held() {
            if self.carga.len() < 15
                && s.shulker_box.is_none()
                && s.hive_payload.is_none()
                && s.fish_bucket_health.is_none()
            {
                self.carga.push(s);
                i.slots[i.selected] = None;
            }
        } else if let Some(&s) = self.carga.last() {
            if i.room_for(&s, r) >= s.count {
                i.add(s, r);
                self.carga.pop();
            }
        }
        true
    }
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Fauna {
    pub bichos: Vec<Bicho>,
    pub gatos: Vec<Gato>,
    pub montarias: Vec<Montaria>,
    pub par: Option<(u32, f32)>,
    pub intervalo: f32,
    pub(crate) pulso: f32,
    pub(crate) cavaleiro: Option<(u64, u32, Vec3)>,
    pub(crate) musica: Option<Vec3>,
    pub(crate) ciclo: u32,
}
pub fn habitat(t: Tipo, b: Biome, subsolo: bool, luz: u8) -> bool {
    match t {
        Morcego => subsolo && luz <= 3,
        Papagaio | Jaguatirica => !subsolo && b == Biome::Jungle,
        Endermite => false,
    }
}
fn perto(a: Vec3, b: Vec3, r: f32) -> bool {
    let d = a - b;
    d.dot(d) <= r * r
}
fn andar(w: &World, p: Vec3, d: Vec3, passo: f32) -> Vec3 {
    let q = p + Vec3::new(d.x, 0., d.z).normalized() * passo;
    for dy in [0., 1., -1.] {
        let s = q + Vec3::new(0., dy, 0.);
        let b = s.block_pos();
        if w.is_resident(b)
            && w.is_solid(b + IVec3::new(0, -1, 0))
            && !crate::vehicle::blocked(w, crate::vehicle::body(s, 0.3, 0.75), true)
        {
            return s;
        }
    }
    p
}
impl Fauna {
    pub fn novo(&mut self, t: Tipo, p: Vec3, cor: u8) -> bool {
        if self.bichos.len() >= LIMITE || !crate::vehicle::finite(p) {
            return false;
        }
        self.bichos.push(Bicho {
            tipo: t,
            pos: p,
            cor: cor % 5,
            dono: None,
            ombro: false,
            dorme: t == Morcego,
            vida: match t {
                Jaguatirica => 10.,
                Endermite => 8.,
                _ => 6.,
            },
            tempo: 0.,
            danca: false,
        });
        true
    }
    pub fn perola(&mut self, p: Vec3, sorte: u64) -> bool {
        sorte % 20 == 0 && self.novo(Endermite, p, 0)
    }
    pub fn gato(&mut self, w: &World, p: IVec3) -> bool {
        if self.gatos.len() >= GATOS {
            return false;
        }
        let mut id = NonZeroU32::MIN;
        while self.gatos.iter().any(|g| g.gato.id() == id) {
            id = NonZeroU32::new(id.get() + 1).unwrap()
        }
        let Some(gato) = Cat::spawn(w, id, p) else {
            return false;
        };
        self.gatos.push(Gato {
            gato,
            coleira: DyeColor::Red,
        });
        true
    }
    pub fn usar_gato(
        &mut self,
        k: usize,
        w: &World,
        i: &mut Inventory,
        u: PlayerUse,
        sorte: u8,
    ) -> bool {
        let Some(g) = self.gatos.get_mut(k) else {
            return false;
        };
        if let Some(c) = i.held().and_then(|s| DyeColor::from_dye(s.item)) {
            if g.gato.pet().is_some_and(|p| p.owner == u.player)
                && g.coleira != c
                && (u.mode.is_creative() || i.consume_from(i.selected, 1))
            {
                g.coleira = c;
                return true;
            }
        }
        use_cat(w, std::slice::from_mut(&mut g.gato), i, u, || sorte % 3) != CatUse::Ignored
    }
    pub fn usar(&mut self, k: usize, i: &mut Inventory, sorte: u8) -> bool {
        let Some(b) = self.bichos.get_mut(k) else {
            return false;
        };
        let item = i.held().map(|s| s.item);
        match (b.tipo, item) {
            (Papagaio, Some(ITEM_COOKIE)) => {
                i.consume_from(i.selected, 1);
                b.vida = 0.;
            }
            (
                Papagaio,
                Some(ITEM_SEEDS | ITEM_PUMPKIN_SEEDS | ITEM_BEETROOT_SEEDS | ITEM_MELON_SEEDS),
            )
            | (Jaguatirica, Some(ITEM_COD | ITEM_SALMON))
                if b.dono.is_none() =>
            {
                if i.consume_from(i.selected, 1) && sorte % 3 == 0 {
                    b.dono = Some(DONO)
                }
            }
            (Papagaio, None) if b.dono == Some(DONO) => {
                for x in &mut self.bichos {
                    x.ombro = false
                }
                self.bichos[k].ombro = true
            }
            _ => return false,
        }
        true
    }
    pub fn felino(&self, p: Vec3, so_gato: bool) -> Option<Vec3> {
        self.gatos
            .iter()
            .filter(|g| g.gato.alive())
            .map(|g| g.gato.pos())
            .find(|&q| perto(p, q, if so_gato { 16. } else { 6. }))
            .or_else(|| {
                if so_gato {
                    return None;
                }
                self.bichos
                    .iter()
                    .find(|b| b.tipo == Jaguatirica && b.vida > 0. && perto(b.pos, p, 6.))
                    .map(|b| b.pos)
            })
    }
    pub fn isca(&self, p: Vec3) -> Option<(usize, Vec3)> {
        self.bichos
            .iter()
            .enumerate()
            .filter(|(_, b)| b.tipo == Endermite && b.vida > 0. && perto(b.pos, p, 32.))
            .min_by(|(_, a), (_, b)| (a.pos - p).length().total_cmp(&(b.pos - p).length()))
            .map(|(k, b)| (k, b.pos))
    }
    pub fn presente(&self, p: Vec3, sorte: u64) -> Option<ItemId> {
        if sorte % 10 >= 7 {
            return None;
        }
        self.gatos
            .iter()
            .any(|g| {
                g.gato
                    .pet()
                    .is_some_and(|v| v.owner == DONO && !v.ordered_sit)
                    && perto(p, g.gato.pos(), 12.)
            })
            .then_some([ITEM_STRING, ITEM_FEATHER, ITEM_COD][(sorte / 10 % 3) as usize])
    }
    pub fn passo(&mut self, w: &World, p: Vec3, dt: f32, musica: Option<Vec3>) {
        self.intervalo = (self.intervalo - dt).max(0.);
        if let Some((_, t)) = &mut self.par {
            *t -= dt;
            if *t <= 0. {
                self.par = None
            }
        }
        for g in &mut self.gatos {
            let q = g.gato.pos();
            if g.gato
                .pet()
                .is_some_and(|v| !v.ordered_sit && v.owner == DONO)
                && perto(q, p, 32.)
                && !perto(q, p, 2.)
            {
                g.gato.caminhar(w, andar(w, q, p - q, dt * 3.5))
            }
        }
        for b in &mut self.bichos {
            b.tempo += dt;
            if b.ombro {
                b.pos = p + Vec3::new(0.38, 1.4, 0.);
                continue;
            }
            if !perto(b.pos, p, 48.) || !w.is_resident(b.pos.block_pos()) {
                continue;
            }
            let d = p - b.pos;
            let a = b.tempo * 1.7 + f32::from(b.cor);
            match b.tipo {
                Morcego | Papagaio => {
                    if b.dorme {
                        if perto(b.pos, p, 5.)
                            || !w.is_solid((b.pos + Vec3::new(0., 1., 0.)).block_pos())
                        {
                            b.dorme = false;
                            b.tempo = 0.
                        } else {
                            continue;
                        }
                    }
                    b.danca = b.tipo == Papagaio && musica.is_some_and(|q| perto(q, b.pos, 12.));
                    if b.danca {
                        continue;
                    }
                    let v = if b.dono.is_some() && d.length() > 2. {
                        d.normalized() * 3.
                    } else {
                        Vec3::new(a.cos(), (a * 2.).sin() * 0.6, a.sin()) * 1.7
                    };
                    let q = b.pos + v * dt;
                    if w.is_resident(q.block_pos())
                        && !crate::vehicle::blocked(w, crate::vehicle::body(q, 0.24, 0.74), true)
                    {
                        b.pos = q
                    }
                    if b.tipo == Morcego
                        && b.tempo > 8.
                        && !perto(q, p, 6.)
                        && w.is_solid((b.pos + Vec3::new(0., 1., 0.)).block_pos())
                    {
                        b.dorme = true
                    }
                }
                Jaguatirica if b.dono.is_none() && d.length() < 6. => {
                    b.pos = andar(w, b.pos, d * (-1.), dt * 3.)
                }
                Endermite if d.length() > 0.7 => b.pos = andar(w, b.pos, d, dt * 1.8),
                _ => {}
            }
        }
        self.bichos.retain(|b| {
            b.vida > 0.
                && (b.tipo != Endermite || b.tempo < 120.)
                && (b.dono.is_some() || perto(b.pos, p, 96.))
        });
        self.gatos.retain(|g| g.gato.alive())
    }
    pub fn registrar(&mut self, id: u32, r: Raca) -> bool {
        if self.montarias.len() >= LIMITE || self.montarias.iter().any(|m| m.id == id) {
            return false;
        }
        self.montarias.push(Montaria::nova(id, r));
        true
    }
    pub fn montar(&mut self, w: &World, h: &mut HorseFleet, p: Vec3, r: Raca) -> Option<u32> {
        if self.montarias.len() >= LIMITE {
            return None;
        }
        let id = h.adicionar(w, p, matches!(r, Raca::Esqueleto | Raca::Zumbi))?;
        self.registrar(id, r);
        Some(id)
    }
    pub fn cruzar(&mut self, w: &World, h: &mut HorseFleet, id: u32, i: &mut Inventory) -> bool {
        if self.intervalo > 0.
            || !i
                .held()
                .is_some_and(|s| matches!(s.item, ITEM_GOLDEN_CARROT | ITEM_GOLDEN_APPLE))
        {
            return false;
        }
        let adulto = |id| {
            h.records()
                .iter()
                .find(|r| r.id == id && r.tamed && r.health > 0.)
                .copied()
        };
        let Some(a) = adulto(id) else { return false };
        let raca = |id| self.montarias.iter().find(|m| m.id == id).map(|m| m.raca);
        if !matches!(raca(id), None | Some(Raca::Burro)) {
            return false;
        }
        let Some((outro, _)) = self.par else {
            self.par = Some((id, 30.));
            i.consume_from(i.selected, 1);
            return true;
        };
        let Some(b) = adulto(outro) else {
            self.par = None;
            return false;
        };
        if raca(id) == raca(outro) || !perto(a.pos, b.pos, 8.) {
            return false;
        }
        for d in [
            Vec3::new(2., 0., 0.),
            Vec3::new(-2., 0., 0.),
            Vec3::new(0., 0., 2.),
            Vec3::new(0., 0., -2.),
        ] {
            if self.montar(w, h, a.pos + d, Raca::Mula).is_some() {
                i.consume_from(i.selected, 1);
                self.par = None;
                self.intervalo = 300.;
                return true;
            }
        }
        false
    }
    pub fn disparar(&mut self, registros: &[HorseRecord], p: Vec3) -> Option<(u32, Vec3)> {
        for m in &mut self.montarias {
            if !m.armadilha {
                continue;
            }
            if let Some(h) = registros
                .iter()
                .find(|h| h.id == m.id && h.health > 0. && perto(h.pos, p, 10.))
            {
                m.armadilha = false;
                return Some((m.id, h.pos));
            }
        }
        None
    }
}
