//! Um sítio submerso por mundo. Só a geração resolve a busca geográfica.
//! Cada chunk recorta o plano independentemente da ordem de chegada.
use crate::{
    biome::{biome_at, Biome},
    block::*,
    chunk::Chunk,
    generation::SEA_LEVEL as MAR,
    item::*,
    math::{Aabb, IVec3 as P, Vec3},
    storage::ChestState,
    structures::{hash_region, naufragio, StructureState},
    world::World,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};
pub const PRISMA: BlockId = BlockId(1300);
pub const TIJOLO: BlockId = BlockId(1301);
pub const ESCURO: BlockId = BlockId(1302);
pub const LUZ: BlockId = BlockId(1303);
pub const ESPONJA: BlockId = BlockId(1304);
pub const MOLHADA: BlockId = BlockId(1305);
pub const DURABILIDADE: u16 = 250;
pub const TRIDENTE: ItemId = ItemId(1306);
pub const MAPA: ItemId = ItemId(1307);
pub const CORACAO: ItemId = ItemId(1308);
pub const CONCHA: ItemId = ItemId(1309);
pub const FRAGMENTO: ItemId = ItemId(1310);
pub const CRISTAL: ItemId = ItemId(1311);
pub const NOMES: [&str; 12] = [
    "Prismarinho",
    "Tijolos de prismarinho",
    "Prismarinho escuro",
    "Lanterna do mar",
    "Esponja",
    "Esponja molhada",
    "Tridente",
    "Mapa do tesouro",
    "Coração do mar",
    "Concha náutilo",
    "Fragmento de prismarinho",
    "Cristal de prismarinho",
];
pub const CAMINHOS: [&str; 12] = [
    "block/prismarinho",
    "block/tijolos_prismarinho",
    "block/prismarinho_escuro",
    "block/lanterna_mar",
    "block/esponja",
    "block/esponja_molhada",
    "item/tridente",
    "item/mapa_tesouro",
    "item/coracao_mar",
    "item/concha_nautilo",
    "item/fragmento_prismarinho",
    "item/cristal_prismarinho",
];
pub fn tile(i: u16) -> u16 {
    crate::texture::TILE_REDSTONE_BLOCK + qa_redstone_block_enabled() as u16 + i
}
pub fn texturas(out: &mut Vec<u8>, n: u32) {
    let cores: [[u8; 3]; 12] = [
        [36, 156, 142],
        [74, 184, 177],
        [18, 76, 83],
        [152, 239, 235],
        [226, 189, 65],
        [152, 118, 35],
        [55, 212, 199],
        [239, 206, 147],
        [29, 124, 242],
        [255, 166, 127],
        [62, 163, 142],
        [135, 248, 251],
    ];
    for (i, cor) in cores.into_iter().enumerate() {
        for v in 0..n {
            for u in 0..n {
                let (x, y) = ((u * 16 / n) as i32, (v * 16 / n) as i32);
                let a = x - 8;
                let b = y - 8;
                let vis = match i {
                    6 => a == 0 || y == 5 && a.abs() <= 3 || a.abs() == 3 && y < 5,
                    7 => x > 1 && x < 14 && y > 0 && y < 15,
                    8 | 9 => a * a + b * b < 47,
                    10 | 11 => a.abs() * 2 + b.abs() < 8,
                    _ => true,
                };
                let dark = match i {
                    1 | 2 => y % 4 == 0 || (x + y / 4 * 4) % 8 == 0,
                    3 => a.abs() + b.abs() > 10,
                    7 => a.abs() == b.abs() && a.abs() < 4,
                    9 => (a * a + b * b) % 9 < 3,
                    _ => (x * 13 + y * 17 + x * y) % 7 < 2,
                };
                out.extend(cor.map(|c| if dark { c / 2 } else { c }));
                out.push(if vis { 255 } else { 0 });
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plano {
    pub centro: P,
    pub quente: bool,
    baus: [P; 3],
}
impl Plano {
    pub fn em(self, x: i32, y: i32, z: i32) -> P {
        self.centro + P::new(x, y, z)
    }
    pub fn tesouro(self) -> P {
        self.em(-36, -1, 0)
    }
    pub fn ruina(self) -> P {
        self.em(36, 1, 0)
    }
    pub fn casco(self) -> P {
        self.em(0, 0, 39)
    }
}
type Entrada = Arc<OnceLock<Option<Plano>>>;
static PLANOS: OnceLock<Mutex<HashMap<u64, Entrada>>> = OnceLock::new();
pub fn plano(seed: u64) -> Option<Plano> {
    let entrada = {
        let mut cache = PLANOS.get_or_init(Default::default).lock().unwrap();
        if cache.len() >= 128 && !cache.contains_key(&seed) {
            cache.clear();
        }
        cache.entry(seed).or_default().clone()
    };
    *entrada.get_or_init(|| {
        for i in 0..4096 {
            let h = hash_region(seed, (i, 17), 4719);
            let r = if i < 256 { 2048 } else { 16384 };
            let x = (h as i32).rem_euclid(r) - r / 2;
            let z = ((h >> 32) as i32).rem_euclid(r) - r / 2;
            if crate::geography::base_height(seed, x, z) < (MAR - 12) as f32
                && biome_at(seed, x, z) == Biome::DeepOcean
                && [(36, 0), (-36, 0), (0, 40), (0, -24)]
                    .into_iter()
                    .all(|(a, b)| crate::generation::terrain_height(seed, x + a, z + b) < MAR - 6)
            {
                let centro = P::new(x, MAR - 18, z);
                let baus = naufragio(seed, centro + P::new(0, 0, 39))
                    .chests
                    .try_into()
                    .expect("naufrágio com três baús");
                return Some(Plano {
                    centro,
                    quente: crate::biome::climate_at(seed, x + 36, z).temperature >= 0.5,
                    baus,
                });
            }
        }
        None
    })
}
pub fn disponivel(seed: u64) -> Option<Plano> {
    *PLANOS.get()?.try_lock().ok()?.get(&seed)?.get()?
}
pub fn gerar(seed: u64, ch: &mut Chunk) {
    let Some(p) = plano(seed) else { return };
    let (ox, oz) = ch.pos.origin();
    let (dx, dz) = (ox - p.centro.x, oz - p.centro.z);
    if !(-56..=41).contains(&dx) || !(-39..=48).contains(&dz) {
        return;
    }
    for x in 0..16 {
        for z in 0..16 {
            let (a, b) = (dx + x, dz + z);
            let (u, v) = (a.abs(), b.abs());
            let d = u.max(v);
            let ru = (a - 36).abs().max(v);
            let areia = (a + 36).abs().max(v);
            if d > 24 && ru > 5 && areia > 4 && !(u <= 9 && (30..=48).contains(&b)) {
                continue;
            }
            for y in -4..=17 {
                let id = if d <= 24 {
                    let teto = if d <= 8 {
                        13
                    } else if d <= 16 {
                        10
                    } else {
                        7
                    };
                    let parede = (u % 8 == 0 && u != 0 && v % 8 != 0 && v % 8 != 1 && v % 8 != 7)
                        || (v % 8 == 0 && v != 0 && u % 8 != 0 && u % 8 != 1 && u % 8 != 7);
                    match y {
                        ..=0 => {
                            if y == 0 && (u + v) % 6 == 0 {
                                LUZ
                            } else {
                                PRISMA
                            }
                        }
                        1..=2 if u <= 1 && v <= 1 => GOLD_BLOCK,
                        4..=6 if u == 4 && v <= 2 => MOLHADA,
                        _ if y == teto && d >= 2 => {
                            if (u + v) % 5 == 0 {
                                LUZ
                            } else {
                                TIJOLO
                            }
                        }
                        _ if y < teto
                            && (u == 8 || u == 16 || u == 24 || v == 8 || v == 16 || v == 24)
                            && (y >= 5 || parede || u > 0 && u % 8 == 0 && v > 0 && v % 8 == 0) =>
                        {
                            if y == 4 {
                                LUZ
                            } else if y % 3 == 0 {
                                ESCURO
                            } else {
                                TIJOLO
                            }
                        }
                        _ => WATER,
                    }
                } else if ru <= 5 {
                    if ru == 0 && y == 1 {
                        CHEST
                    } else if y <= 0 || ru == 4 && y <= 2 + (u * v) % 4 && v > 1 {
                        if p.quente {
                            SANDSTONE
                        } else {
                            MOSSY_COBBLESTONE
                        }
                    } else {
                        WATER
                    }
                } else if areia <= 4 {
                    if areia == 0 && y == -1 {
                        CHEST
                    } else if y <= 1 {
                        SAND
                    } else {
                        WATER
                    }
                } else if y <= 0 {
                    SAND
                } else {
                    WATER
                };
                ch.set(x, p.centro.y + y, z, id);
            }
        }
    }
    if dx <= 9 && dx >= -24 && dz >= 15 {
        for (q, id) in naufragio(seed, p.casco()).placements {
            if Chunk::in_bounds(q.x - ox, q.y, q.z - oz) {
                ch.set(q.x - ox, q.y, q.z - oz, id);
            }
        }
    }
}
pub fn abastecer(
    w: &World,
    p: Plano,
    caixas: &mut HashMap<P, ChestState>,
    s: &mut StructureState,
    r: &ItemRegistry,
) -> Vec<P> {
    let mut novos = vec![];
    let mut entregar = |q: P, itens: &[(ItemId, u16)]| {
        if w.is_resident(q) && is_chest(w.get_block(q)) && s.delivered.insert(q) {
            let c = caixas.entry(q).or_default();
            for &(id, n) in itens {
                c.add(ItemStack::new(r, id, n as _), r);
            }
            novos.push(q);
        }
    };
    entregar(
        p.tesouro(),
        &[(CORACAO, 1), (ITEM_GOLD_INGOT, 5), (CONCHA, 2)],
    );
    entregar(p.ruina(), &[(MAPA, 1), (CONCHA, 2)]);
    for (q, itens) in p.baus.into_iter().zip([
        [(ITEM_GOLD_INGOT, 4), (CONCHA, 4)],
        [(ITEM_BREAD, 6), (ITEM_IRON_INGOT, 3)],
        [(MAPA, 1), (ITEM_COD, 3)],
    ]) {
        entregar(q, &itens);
    }
    novos
}
pub fn absorver(w: &mut World, p: P) -> Vec<P> {
    if w.get_block(p) != ESPONJA {
        return vec![];
    }
    let mut fila = vec![(p, 0)];
    let mut i = 0;
    while i < fila.len() && fila.len() <= 64 {
        let (q, d) = fila[i];
        i += 1;
        if d == 6 {
            continue;
        }
        for (a, b, c) in [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            let n = q + P::new(a, b, c);
            if is_water(w.get_block(n)) {
                w.set_block_quiet(n, AIR);
                fila.push((n, d + 1));
                if fila.len() == 65 {
                    break;
                }
            }
        }
    }
    if fila.len() > 1 {
        w.set_block_quiet(p, MOLHADA);
    } else {
        fila.clear()
    }
    fila.into_iter().map(|x| x.0).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Anciao,
    Guardiao,
    Afogado(bool),
}
#[derive(Clone, Copy, Debug)]
pub struct Habitante {
    pub id: u8,
    pub tipo: Tipo,
    pub pos: Vec3,
    pub vida: f32,
    pub carga: u8,
    pub pausa: u8,
}
impl Habitante {
    pub fn caixa(self) -> Aabb {
        let r = match self.tipo {
            Tipo::Anciao => Vec3::new(0.95, 0.95, 0.95),
            Tipo::Guardiao => Vec3::new(0.5, 0.5, 0.5),
            _ => Vec3::new(0.35, 0.9, 0.35),
        };
        Aabb {
            min: self.pos - r,
            max: self.pos + r,
        }
    }
    pub fn saque(self, sorte: u64) -> Vec<ItemId> {
        match self.tipo {
            Tipo::Afogado(armado) => {
                let mut itens = vec![ITEM_COPPER_INGOT];
                if sorte % 4 == 0 {
                    itens.push(CONCHA)
                }
                if armado && sorte % 12 == 1 {
                    itens.push(TRIDENTE)
                }
                itens
            }
            tipo => {
                let mut itens = vec![FRAGMENTO, CRISTAL, ITEM_COD];
                if tipo == Tipo::Anciao {
                    itens.push(ItemId(MOLHADA.0))
                }
                itens
            }
        }
    }
}
#[derive(Default)]
pub struct Estado {
    pub visitado: bool,
    pub mortos: u16,
    pub fadiga: u16,
    pub habitantes: Vec<Habitante>,
    pub tempo: f32,
    pub ciclo: u32,
    pub tiros: Vec<Tiro>,
    pub lancado: Option<(ItemStack, Tiro)>,
}
#[derive(Debug, Clone, Copy)]
pub struct Tiro {
    pub pos: Vec3,
    pub passo: Vec3,
    pub restante: u8,
}
impl Estado {
    pub fn ativar(&mut self, p: Plano) {
        self.visitado = true;
        if !self.habitantes.is_empty() {
            return;
        }
        for i in 0..12 {
            if self.mortos & (1 << i) == 0 {
                self.habitantes.push(Self::residente(p, i));
            }
        }
    }
    // A patrulha da ruína pode voltar fora do campo imediato do jogador.
    // Sem reposição dos três anciões. O tridente raro continua obtenível.
    pub fn repor_afogado(&mut self, p: Plano, w: &World, olho: Vec3) {
        for i in 9..12 {
            if self.mortos & (1 << i) == 0 {
                continue;
            }
            let g = Self::residente(p, i);
            if (16.0..=48.0).contains(&(olho - g.pos).length())
                && is_water(w.get_block(g.pos.block_pos()))
            {
                self.mortos &= !(1 << i);
                self.habitantes.push(g);
                break;
            }
        }
    }
    fn residente(p: Plano, i: usize) -> Habitante {
        let (x, y, z) = [
            (0, 9, 0),
            (-12, 4, 0),
            (12, 4, 0),
            (5, 4, 5),
            (-5, 3, -5),
            (0, 3, 20),
            (0, 3, -20),
            (20, 3, 0),
            (-20, 3, 0),
            (34, 3, 0),
            (3, 6, 39),
            (-34, 4, 1),
        ][i];
        let q = p.em(x, y, z);
        let tipo = match i {
            0..=2 => Tipo::Anciao,
            3..=8 => Tipo::Guardiao,
            _ => Tipo::Afogado(i != 10),
        };
        Habitante {
            id: i as u8,
            tipo,
            pos: Vec3::new(q.x as f32 + 0.5, q.y as f32 + 0.5, q.z as f32 + 0.5),
            vida: match tipo {
                Tipo::Anciao => 80.,
                Tipo::Guardiao => 30.,
                _ => 20.,
            },
            carga: 0,
            pausa: 0,
        }
    }
    pub fn alvo(&self, o: Vec3, d: Vec3, alcance: f32) -> Option<(usize, f32)> {
        self.habitantes
            .iter()
            .enumerate()
            .filter_map(|(i, g)| {
                crate::endgame::ray_hit_aabb(g.caixa(), o, d, alcance).map(|t| (i, t))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
    pub fn ferir(&mut self, i: usize, dano: f32) -> Option<Habitante> {
        self.habitantes[i].vida -= dano;
        if self.habitantes[i].vida > 0. {
            return None;
        }
        let g = self.habitantes.swap_remove(i);
        self.mortos |= 1 << g.id;
        Some(g)
    }
    // Passo fixo de 100 ms. Reserva no máximo três raios por passo;
    // a ordem circular também dá vez a quem está atrás de paredes.
    pub fn passo(&mut self, w: &World, olho: Vec3, ativo: bool) -> f32 {
        self.ciclo = self.ciclo.wrapping_add(1);
        self.fadiga = self.fadiga.saturating_sub(1);
        if !ativo {
            self.tiros.clear();
            for g in &mut self.habitantes {
                g.carga = 0
            }
            return 0.;
        }
        let mut dano = 0.;
        let mut raios = 3;
        let n = self.habitantes.len();
        for j in 0..n {
            let g = &mut self.habitantes[(self.ciclo as usize * 3 + j) % n];
            let v = olho - g.pos;
            let dist = v.length();
            if dist > 48. || !w.is_resident(g.pos.block_pos()) {
                g.carga = 0;
                continue;
            }
            if g.tipo == Tipo::Anciao && self.fadiga <= 200 {
                self.fadiga = 800
            }
            if dist > 16. {
                g.carga = 0;
                continue;
            }
            g.pausa = g.pausa.saturating_sub(1);
            let dir = v.normalized();
            if dist > 6. || matches!(g.tipo, Tipo::Afogado(false)) && dist > 1.4 {
                let nova = g.pos + dir * 0.16;
                if is_water(w.get_block(nova.block_pos())) {
                    let corpo = Habitante { pos: nova, ..*g }.caixa();
                    let a = corpo.min.block_pos();
                    let b = corpo.max.block_pos();
                    if !(a.x..=b.x).any(|x| {
                        (a.y..=b.y).any(|y| (a.z..=b.z).any(|z| w.is_solid(P::new(x, y, z))))
                    }) {
                        g.pos = nova
                    }
                }
            }
            if g.pausa != 0 {
                continue;
            }
            if raios == 0 {
                continue;
            }
            raios -= 1;
            if crate::raycast::raycast_solid(w, g.pos, dir, dist).is_some() {
                g.carga = 0;
                continue;
            }
            match g.tipo {
                Tipo::Afogado(true) => {
                    if self.tiros.len() < 4 {
                        self.tiros.push(Tiro {
                            pos: g.pos,
                            passo: dir * 1.3,
                            restante: 16,
                        });
                    }
                    g.pausa = 30
                }
                Tipo::Afogado(false) => {
                    if dist < 1.6 {
                        dano += 3.;
                        g.pausa = 12
                    }
                }
                _ => {
                    if dist < 1.4 {
                        dano += 2.;
                        g.pausa = 10;
                        g.carga = 0;
                        continue;
                    }
                    g.carga += 1;
                    if g.carga >= 16 {
                        dano += if g.tipo == Tipo::Anciao { 8. } else { 6. };
                        g.pausa = 24;
                        g.carga = 0;
                    }
                }
            }
        }
        self.tiros.retain_mut(|t| {
            let dir = t.passo.normalized();
            let alcance = t.passo.length();
            let vis = crate::raycast::raycast_solid(w, t.pos, dir, alcance)
                .map_or(alcance, |h| h.distance);
            let r = Vec3::new(0.4, 0.9, 0.4);
            let centro = olho - Vec3::new(0., 0.65, 0.);
            if crate::endgame::ray_hit_aabb(
                Aabb {
                    min: centro - r,
                    max: centro + r,
                },
                t.pos,
                dir,
                vis,
            )
            .is_some()
            {
                dano += 8.;
                return false;
            }
            t.pos = t.pos + t.passo;
            t.restante -= 1;
            t.restante > 0 && vis == alcance
        });
        dano
    }
}
