//! Masmorras inteiras no chunk de origem. O índice é reconstruído na
//! inserção, não no desenho. Relógios usam passos de 250 ms de simulação.
use crate::{
    block::*,
    chunk::{Chunk, ChunkPos},
    item::*,
    math::{Aabb, IVec3 as P, Vec3},
    mobs::{Mob, MobKind},
    storage::ChestState,
    structures::{hash_region, StructureState},
    world::World,
};
use std::collections::{BTreeMap, HashMap};
/// Faixa livre na base G31: sino 3600, cortador QA 3700..=3703.
/// Gerador 3610, infestadas 3611..=3616, etiqueta item 3617.
pub const GERADOR: BlockId = BlockId(3610);
pub const ETIQUETA: ItemId = ItemId(3617);
pub const NOMES: [&str; 6] = [
    "Pedra infestada",
    "Pedregulho infestado",
    "Tijolos infestados",
    "Tijolos musgosos infestados",
    "Tijolos rachados infestados",
    "Tijolos talhados infestados",
];
pub const CAMINHOS: [&str; 4] = [
    "block/spawner",
    "block/cracked_stone_bricks",
    "block/chiseled_stone_bricks",
    "item/name_tag",
];
pub fn infestada(i: usize) -> BlockId {
    BlockId(GERADOR.0 + 1 + i as u16)
}
pub fn infestacao(id: BlockId) -> Option<usize> {
    let n = id.0.checked_sub(GERADOR.0 + 1)? as usize;
    (n < NOMES.len()).then_some(n)
}
pub fn tile(i: u16) -> u16 {
    // Depois da reserva de 4 camadas do cortador QA, que comeca em
    // ATLAS_LAYERS; sem colisao com os dois perfis ligados.
    crate::texture::ATLAS_LAYERS as u16 + 4 + i
}
pub fn textura(i: usize) -> u16 {
    use crate::texture::*;
    [
        TILE_STONE,
        TILE_COBBLESTONE,
        TILE_STONE_BRICKS,
        TILE_MOSSY_COBBLESTONE,
        tile(1),
        tile(2),
    ][i]
}
pub fn texturas(out: &mut Vec<u8>, n: u32) {
    for i in 0..4 {
        for y in 0..n {
            for x in 0..n {
                let (u, v) = ((x * 16 / n) as i32, (y * 16 / n) as i32);
                let d = (u - 7).abs().max((v - 7).abs());
                let pixel = match i {
                    0 if u % 5 == 0 || v % 5 == 0 => {
                        if (x + y) % 5 == 0 {
                            [107, 147, 151, 255]
                        } else {
                            [43, 56, 68, 255]
                        }
                    }
                    1 if v % 5 == 0 || u == (v * 3 % 5) + 5 || (u + v / 5 * 4) % 8 == 0 => {
                        [52, 54, 49, 255]
                    }
                    2 if d == 5 || d == 2 || u == 15 || v == 15 => [75, 76, 73, 255],
                    1 | 2 => [136, 135, 129, 255],
                    3 if (3..=12).contains(&u) && (2..14).contains(&v) && u + v >= 8 => {
                        if v == 4 || v == 10 {
                            [103, 75, 39, 255]
                        } else {
                            [232, 203, 144, 255]
                        }
                    }
                    _ => [0; 4],
                };
                out.extend(pixel);
            }
        }
    }
}
pub const TIPOS: [MobKind; 4] = [
    MobKind::Zombie,
    MobKind::Skeleton,
    MobKind::Spider,
    MobKind::CaveSpider,
];
fn chave(seed: u64, c: ChunkPos) -> u64 {
    hash_region(seed, (c.x, c.z), 0x4d41534d)
}
pub fn candidata(seed: u64, c: ChunkPos) -> bool {
    chave(seed, c) % 19 == 0
}
fn centro(q: P) -> Vec3 {
    Vec3::new(q.x as f32 + 0.5, q.y as f32, q.z as f32 + 0.5)
}
fn cp(q: P) -> ChunkPos {
    ChunkPos::from_world(q.x, q.z)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sala {
    pub p: P,
    pub raio: i32,
    pub portas: u8,
    pub tipo: MobKind,
    pub baus: [Option<P>; 2],
}
impl Sala {
    pub fn nova(seed: u64, p: P) -> Self {
        let h = chave(seed, cp(p));
        let raio = 3 + ((h >> 8) & 1) as i32;
        let canto = raio - 1;
        Self {
            p,
            raio,
            portas: 1 + ((h >> 12) & 1) as u8,
            tipo: TIPOS[(h >> 16) as usize % 4],
            baus: [
                Some(p + P::new(canto, 0, -canto)),
                (h & 32 == 0).then_some(p + P::new(-canto, 0, canto)),
            ],
        }
    }
    fn bloco(self, x: i32, y: i32, z: i32, id: BlockId, ch: &mut Chunk) {
        ch.set(8 + x, self.p.y + y, 8 + z, id)
    }
    pub fn construir(self, ch: &mut Chunk) {
        let r = self.raio;
        for x in -r..=r {
            for z in -r..=r {
                for y in -1..=4 {
                    let parede = x.abs().max(z.abs()) == r;
                    let porta = x == 0 && (z == r || z == -r && self.portas == 2) && y < 3;
                    let id = if y == -1 {
                        if (x * 7 + z * 3 + self.p.y).rem_euclid(4) == 0 {
                            COBBLESTONE
                        } else {
                            MOSSY_COBBLESTONE
                        }
                    } else if y == 4 {
                        COBBLESTONE
                    } else if parede && !porta {
                        if y == 0 && x.abs() == r && z.abs() <= 1 {
                            infestada((z + 1 + if x > 0 { 3 } else { 0 }) as usize)
                        } else {
                            COBBLESTONE
                        }
                    } else {
                        AIR
                    };
                    self.bloco(x, y, z, id, ch);
                }
            }
        }
        for p in self.baus.into_iter().flatten() {
            self.bloco(p.x - self.p.x, 0, p.z - self.p.z, CHEST, ch);
        }
        self.bloco(0, 0, 0, GERADOR, ch);
    }
}
/// A abertura sul deve dar em dois voxels livres de uma caverna seca.
/// Exige rocha no teto e abaixo da sala para evitar a superfície.
pub fn gerar(seed: u64, ch: &mut Chunk) -> Option<Sala> {
    if !candidata(seed, ch.pos) {
        return None;
    }
    let (x, z) = ch.pos.origin();
    let inicio = ((chave(seed, ch.pos) >> 20) % 86) as i32;
    for i in 0..86 {
        let y = 24 + (inicio + i) % 86;
        let s = Sala::nova(seed, P::new(x + 8, y, z + 8));
        let b = 9 + s.raio;
        if ch.get(8, y, b) != AIR
            || ch.get(8, y + 1, b) != AIR
            || !matches!(ch.get(8, y + 5, 8), STONE | DEEPSLATE)
            || !matches!(ch.get(8, y - 2, 8), STONE | DEEPSLATE)
        {
            continue;
        }
        if (y - 1..=y + 4).any(|h| {
            (-s.raio..=s.raio).any(|a| {
                (-s.raio..=s.raio).any(|b| {
                    let id = ch.get(8 + a, h, 8 + b);
                    is_chest(id) || is_fluid(id) || id == BEDROCK
                })
            })
        }) {
            continue;
        }
        s.construir(ch);
        return Some(s);
    }
    None
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gerador {
    pub tipo: MobKind,
    pub espera: u16,
    pub onda: u32,
}
impl Gerador {
    pub fn novo(tipo: MobKind) -> Self {
        Self {
            tipo,
            espera: 8,
            onda: 0,
        }
    }
    pub fn ativo(w: &World, p: P, jogador: Vec3) -> bool {
        if (centro(p) - jogador).length() > 16. || w.get_block(p) != GERADOR {
            return false;
        }
        let (a, b) = w.get_light(p);
        a.max(b) < 8
    }
    pub fn passo(
        &mut self,
        w: &World,
        p: P,
        jogador: Vec3,
        mobs: &mut Vec<Mob>,
        orcamento: usize,
    ) -> usize {
        if orcamento == 0 || !Self::ativo(w, p, jogador) {
            return 0;
        }
        if self.espera > 0 {
            self.espera -= 1;
            return 0;
        }
        self.espera = 8;
        // O vetor ativo só é consultado na tentativa de onda, nunca por frame.
        if mobs.len() >= 128 {
            return 0;
        }
        let c = centro(p);
        let perto = mobs
            .iter()
            .filter(|m| m.health > 0. && (m.pos - c).length() <= 9.)
            .take(6)
            .count();
        let limite = (6 - perto).min(orcamento).min(3).min(128 - mobs.len());
        let h = hash_region(w.seed, (p.x, p.z), ((p.y as u64) << 32) | self.onda as u64);
        let mut criados = 0;
        let pontos = [
            (-2, 0),
            (2, 0),
            (0, 2),
            (0, -2),
            (-1, 2),
            (1, -2),
            (2, 1),
            (-2, -1),
        ];
        for j in 0..8 {
            if criados == limite {
                break;
            }
            let (x, z) = pontos[((h as usize & 7) + j) & 7];
            let q = p + P::new(x, 0, z);
            let pos = centro(q);
            if (pos - jogador).length() < 1.5 || !w.is_solid(q + P::new(0, -1, 0)) {
                continue;
            }
            let (a, b) = w.get_light(q);
            if a.max(b) >= 8 {
                continue;
            }
            let m = Mob::new(self.tipo, pos, h.wrapping_add(2 * j as u64) | 1);
            let bb = m.aabb();
            let lo = bb.min.block_pos();
            let hi = bb.max.block_pos();
            if (lo.x..=hi.x).any(|x| {
                (lo.z..=hi.z).any(|z| (lo.y..=hi.y).any(|y| w.get_block(P::new(x, y, z)) != AIR))
            }) || mobs.iter().any(|v| v.id == m.id || bb.intersects(v.aabb()))
            {
                continue;
            }
            let mut m = m;
            m.de_gerador = true;
            mobs.push(m);
            criados += 1;
        }
        if criados > 0 {
            self.onda = self.onda.wrapping_add(1);
            self.espera = 40 + (h % 81) as u16
        }
        criados
    }
}
#[derive(Default)]
pub struct Estado {
    pub(crate) perfil: bool,
    pub geradores: BTreeMap<(i32, i32, i32), Gerador>,
    salas: HashMap<ChunkPos, P>,
    pub peixes: Vec<Peixe>,
    pub tempo: f32,
    pub(crate) registros: Vec<(u8, crate::cave_spider::Record, f32)>,
}
fn k(p: P) -> (i32, i32, i32) {
    (p.x, p.z, p.y)
}
impl Estado {
    pub fn indexar(&mut self, ch: &Chunk) {
        let (x, z) = ch.pos.origin();
        for y in 24..110 {
            if ch.get(8, y, 8) == GERADOR {
                self.perfil = true;
                self.salas.insert(ch.pos, P::new(x + 8, y, z + 8));
                break;
            }
        }
    }
    pub fn editar(&mut self, p: P, antigo: BlockId, novo: BlockId) {
        if infestacao(novo).is_some() || novo == GERADOR {
            self.perfil = true;
        }
        if antigo == GERADOR {
            self.geradores.remove(&k(p));
        }
        if novo == GERADOR {
            self.configurar(p, MobKind::Zombie);
        }
    }
    pub fn configurar(&mut self, p: P, tipo: MobKind) -> bool {
        if !TIPOS.contains(&tipo) {
            return false;
        }
        self.geradores.insert(k(p), Gerador::novo(tipo));
        true
    }
    pub fn vizinhos(&self, q: P) -> impl Iterator<Item = (P, &Gerador)> {
        (q.x - 16..=q.x + 16)
            .flat_map(move |x| {
                self.geradores
                    .range((x, q.z - 16, i32::MIN)..=(x, q.z + 16, i32::MAX))
            })
            .filter_map(move |(&(x, z, y), g)| {
                ((y - q.y).abs() <= 16).then_some((P::new(x, y, z), g))
            })
    }
    pub fn visitar(
        &mut self,
        w: &World,
        jogador: Vec3,
        caixas: &mut HashMap<P, ChestState>,
        s: &mut StructureState,
        r: &ItemRegistry,
    ) -> Vec<P> {
        let mut novos = vec![];
        let c = cp(jogador.block_pos());
        for a in -1..=1 {
            for b in -1..=1 {
                let Some(&p) = self.salas.get(&c.offset(a, b)) else {
                    continue;
                };
                if !w.is_resident(p) || (centro(p) - jogador).length() > 24. {
                    continue;
                }
                let sala = Sala::nova(w.seed, p);
                if w.get_block(p) == GERADOR {
                    self.geradores
                        .entry(k(p))
                        .or_insert_with(|| Gerador::novo(sala.tipo));
                }
                for q in sala.baus.into_iter().flatten() {
                    if !is_chest(w.get_block(q)) || !s.delivered.insert(q) {
                        continue;
                    }
                    let h = hash_region(w.seed, (q.x, q.z), q.y as u64);
                    let premio = [
                        ITEM_SADDLE,
                        ITEM_IRON_HORSE_ARMOR,
                        ITEM_GOLDEN_HORSE_ARMOR,
                        ItemId(crate::jukebox::DISC_FIRST),
                        ITEM_DIAMOND_HORSE_ARMOR,
                        ETIQUETA,
                    ][h as usize % 6];
                    let caixa = caixas.entry(q).or_default();
                    for (id, n) in [
                        (premio, 1),
                        (ITEM_WHEAT, 2 + (h % 6) as u8),
                        (ITEM_IRON_INGOT, 1 + (h % 3) as u8),
                    ] {
                        caixa.add(ItemStack::new(r, id, n), r);
                    }
                    novos.push(q);
                }
            }
        }
        novos
    }
    pub fn ondas(&mut self, w: &World, jogador: Vec3, mobs: &mut Vec<Mob>) -> usize {
        let mut n = 0;
        let q = jogador.block_pos();
        for x in q.x - 16..=q.x + 16 {
            for (&(_, z, y), g) in self
                .geradores
                .range_mut((x, q.z - 16, i32::MIN)..=(x, q.z + 16, i32::MAX))
            {
                if (q.y - y).abs() <= 16 {
                    n += g.passo(w, P::new(x, y, z), jogador, mobs, 4 - n);
                }
                if n == 4 {
                    return n;
                }
            }
        }
        n
    }
    pub fn guardar(&mut self, mobs: &[Mob]) {
        self.registros.clear();
        for m in mobs
            .iter()
            .filter(|m| m.de_gerador && m.health > 0. && m.kind != MobKind::CaveSpider)
        {
            if let Some(i) = TIPOS.iter().position(|&t| t == m.kind) {
                self.registros
                    .push((i as u8, m.registro_corpo(), m.shoot_cooldown));
            }
        }
    }
    pub fn restaurar(&mut self, mobs: &mut Vec<Mob>) {
        for (i, r, tiro) in self.registros.drain(..) {
            let mut m = Mob::de_registro_corpo(TIPOS[i as usize], r);
            m.de_gerador = true;
            m.shoot_cooldown = tiro;
            mobs.push(m)
        }
    }
}

pub const MAX_PEIXES: usize = 24;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peixe {
    pub pos: Vec3,
    pub vida: f32,
    pub pausa: u8,
    pub ocioso: u8,
}
impl Peixe {
    pub fn caixa(self) -> Aabb {
        Aabb {
            min: self.pos - Vec3::new(0.23, 0., 0.23),
            max: self.pos + Vec3::new(0.23, 0.33, 0.23),
        }
    }
}
impl Estado {
    pub fn liberar(&mut self, p: P) -> bool {
        if self.peixes.len() >= MAX_PEIXES {
            return false;
        }
        self.peixes.push(Peixe {
            pos: centro(p),
            vida: 8.,
            pausa: 0,
            ocioso: 0,
        });
        true
    }
    pub fn alvo(&self, o: Vec3, d: Vec3, limite: f32) -> Option<(usize, f32)> {
        self.peixes
            .iter()
            .enumerate()
            .filter_map(|(i, g)| {
                crate::endgame::ray_hit_aabb(g.caixa(), o, d, limite).map(|t| (i, t))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// Consulta de vizinhança somente no evento de dano. No máximo quatro
    /// saídas, sem apagar pedra se não houver vaga para seu ocupante.
    pub fn ferir(&mut self, w: &mut World, i: usize, dano: f32) -> Vec<P> {
        let p = self.peixes[i].pos.block_pos();
        self.peixes[i].vida -= dano;
        if self.peixes[i].vida <= 0. {
            self.peixes.swap_remove(i);
        }
        let mut edits = vec![];
        for raio in 0i32..=4 {
            for x in -raio..=raio {
                for z in -raio..=raio {
                    if x.abs().max(z.abs()) != raio {
                        continue;
                    }
                    for y in [0, 1, -1] {
                        let q = p + P::new(x, y, z);
                        if infestacao(w.get_block(q)).is_some() && self.liberar(q) {
                            w.set_block_quiet(q, AIR);
                            edits.push(q);
                            if edits.len() == 4 {
                                return edits;
                            }
                        }
                    }
                }
            }
        }
        edits
    }
    pub fn esconder(&mut self, w: &mut World, i: usize) -> Option<P> {
        let p = self.peixes[i].pos.block_pos();
        for (x, y, z) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)] {
            let q = p + P::new(x, y, z);
            let n = match w.get_block(q) {
                STONE => 0,
                COBBLESTONE => 1,
                STONE_BRICKS => 2,
                MOSSY_COBBLESTONE => 3,
                _ => continue,
            };
            w.set_block_quiet(q, infestada(n));
            self.peixes.swap_remove(i);
            return Some(q);
        }
        None
    }
    pub fn mover(&mut self, w: &mut World, jogador: Vec3, ativo: bool) -> (f32, Vec<P>) {
        let mut dano = 0.;
        let mut edits = vec![];
        for i in (0..self.peixes.len()).rev() {
            let g = &mut self.peixes[i];
            let p = g.pos.block_pos();
            if !w.is_resident(p) {
                continue;
            }
            let v = jogador - g.pos;
            g.pausa = g.pausa.saturating_sub(1);
            if !w.is_solid(p + P::new(0, -1, 0)) && p.y > 0 {
                g.pos.y = (p.y - 1) as f32;
                continue;
            }
            if !ativo || v.length() > 10. {
                g.ocioso = g.ocioso.saturating_add(1);
                if g.ocioso >= 12 {
                    g.ocioso = 0;
                    if let Some(q) = self.esconder(w, i) {
                        edits.push(q)
                    }
                }
                continue;
            }
            g.ocioso = 0;
            let dir = Vec3::new(v.x, 0., v.z).normalized();
            if v.length() <= 1.2 {
                if g.pausa == 0
                    && crate::raycast::raycast_solid(
                        w,
                        g.pos + Vec3::new(0., 0.2, 0.),
                        v.normalized(),
                        v.length(),
                    )
                    .is_none()
                {
                    dano += 1.;
                    g.pausa = 4;
                }
            } else {
                let mut alvo = g.pos + dir * 0.95;
                if w.is_solid(alvo.block_pos()) {
                    alvo.y += 1.;
                    if w.is_solid(p + P::new(0, 1, 0)) {
                        continue;
                    }
                }
                if w.is_resident(alvo.block_pos()) && !w.is_solid(alvo.block_pos()) {
                    g.pos = alvo
                }
            }
        }
        (dano, edits)
    }
}
