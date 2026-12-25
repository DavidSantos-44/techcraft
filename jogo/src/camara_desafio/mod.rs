//! Câmara da Pátina. Perfil experimental para mundos separados.
use crate::{
    block::{BlockId, AIR},
    chunk::{Chunk, ChunkPos},
    item::*,
    math::{IVec3, Vec3},
    world::World,
};
use std::collections::{BTreeMap, BTreeSet};
pub mod combate;
pub const BASE: u16 = 1000;
pub const CHAVE: ItemId = ItemId(1100);
pub const SOMBRIA: ItemId = ItemId(1101);
pub const HASTE: ItemId = ItemId(1102);
pub const NUCLEO: ItemId = ItemId(1103);
pub const MACA: ItemId = ItemId(1104);
pub const PRESSAGIO: ItemId = ItemId(1105);
// CAM1 represents a level-I bottle only; no level metadata was assigned.
// Preserve remaining legacy ticks, but new conversions last 15 minutes.
pub const TRIAL_OMEN_I_TICKS: u32 = crate::omen_qa::TRIAL_TICKS_PER_LEVEL;
pub const ITENS: [&str; 6] = [
    "Chave de pátina",
    "Chave de eclipse",
    "Haste de ar",
    "Núcleo denso",
    "Maça de impacto",
    "Frasco de presságio",
];
// 8 estados por família: oxidação 0..3 + bit de cera.
pub const FAMILIAS: [&str; 10] = [
    "Cobre gravado",
    "Grade de cobre",
    "Porta de cobre",
    "Lâmpada de cobre",
    "Alçapão de cobre",
    "Porta aberta",
    "Lâmpada acesa",
    "Alçapão aberto",
    "Cobre polido",
    "Cobre recortado",
];
pub const FIXOS: [&str; 6] = [
    "Tufo polido",
    "Tijolos de tufo",
    "Tufo gravado",
    "Matriz de ondas",
    "Cofre de pátina",
    "Cofre de eclipse",
];
pub const MATRIZ: BlockId = BlockId(BASE + 83);
pub const COFRE: BlockId = BlockId(BASE + 84);
pub const ECLIPSE: BlockId = BlockId(BASE + 85);
pub fn nome(i: u16) -> &'static str {
    if i < 80 {
        FAMILIAS[i as usize / 8]
    } else {
        FIXOS[i as usize - 80]
    }
}
pub fn fechado(i: u16) -> u16 {
    if (40..64).contains(&i) {
        i - 24
    } else {
        i
    }
}
pub fn tile(i: u16) -> u16 {
    crate::texture::TILE_COBWEB + 1 + i
}
pub fn pixel(i: u16, x: u32, y: u32) -> [u8; 4] {
    // Ícones ocupam uma camada cada. As superfícies repetem o motivo.
    if i >= 86 {
        let (x, y) = (x / 4, y / 4);
        let d = x.abs_diff(5) + y.abs_diff(5);
        let metal = [238, 184, 91, 255];
        let jade = [59, 212, 187, 255];
        let aço = [155, 178, 202, 255];
        return match i {
            86 | 87
                if (3..=4).contains(&d)
                    || x >= 7 && x <= 14 && x.abs_diff(y) <= 1
                    || (x == 10 || x == 13) && y >= x && y <= x + 2 =>
            {
                if i == 86 {
                    metal
                } else {
                    jade
                }
            }
            88 if (2..=13).contains(&x) && (x + y).abs_diff(15) <= 1 => jade,
            89 if x.abs_diff(8).max(y.abs_diff(8)) <= 5 => {
                if x.abs_diff(8) + y.abs_diff(8) < 4 {
                    jade
                } else {
                    aço
                }
            }
            90 if (2..=13).contains(&x) && (2..=6).contains(&y) => aço,
            90 if x.abs_diff(8) <= 1 && (7..=14).contains(&y) => metal,
            91 if x.abs_diff(8) <= 2 && (1..=5).contains(&y) => metal,
            91 if x.abs_diff(8) + y.abs_diff(9) <= 5 => [161, 73, 214, 255],
            _ => [0; 4],
        };
    }
    let (x, y) = (x % 16, y % 16);
    if i < 80 && (i / 8 == 1 && x > 2 && y > 2) {
        return [0; 4];
    }
    let c: [u8; 3] = match i {
        80..=82 => [93, 108, 98],
        83 => [150, 81, 206],
        84 => [244, 180, 65],
        85 => [58, 188, 210],
        48..=55 => [255, 216, 112],
        _ => [
            [189, 95, 53],
            [151, 115, 77],
            [74, 151, 127],
            [49, 159, 145],
        ][(i % 4) as usize],
    };
    let edge = x == 0
        || y == 0
        || match i {
            81 => y == 8,
            82.. => x.abs_diff(8) + y.abs_diff(8) == 5,
            _ => match i / 8 {
                0 | 9 => x == y,
                2 | 4 => x == 4,
                3 | 6 => x == 8 || y == 8,
                _ => false,
            },
        };
    let [r, g, b] = c.map(|v| {
        if edge {
            v / 2
        } else {
            v.saturating_sub(((x * 7 + y * 3) % 9) as u8)
        }
    });
    [r, g, b, 255]
}
// O estado energizado guarda a borda do sinal no próprio bloco, inclusive no save.
pub const ENERGIZADO: u16 = BASE + 86;
pub const fn folha(b: BlockId) -> Option<([f32; 3], [f32; 3])> {
    let i = if b.0 >= ENERGIZADO && b.0 < ENERGIZADO + 48 {
        b.0 - ENERGIZADO + 16
    } else if b.0 >= BASE && b.0 < BASE + 80 {
        b.0 - BASE
    } else {
        return None;
    };
    let e = 3. / 16.;
    match i / 8 {
        2 | 7 => Some(([0., 0., 0.], [1., 1., e])),
        4 => Some(([0., 0., 0.], [1., e, 1.])),
        5 => Some(([0., 0., 0.], [e, 1., 1.])),
        _ => None,
    }
}
pub fn condutor(b: BlockId) -> bool {
    (BASE + 16..BASE + 64).contains(&b.0) || (ENERGIZADO..ENERGIZADO + 48).contains(&b.0)
}
pub fn sinal(b: BlockId, alto: bool) -> Option<BlockId> {
    if !condutor(b) || alto == (b.0 >= ENERGIZADO) {
        return None;
    }
    let i = if alto {
        b.0 - BASE
    } else {
        b.0 - ENERGIZADO + 16
    };
    let off = fechado(i);
    let ativo = if off / 8 == 3 { (i >= 40) ^ alto } else { alto };
    Some(BlockId(
        (if alto { ENERGIZADO - 16 } else { BASE }) + off + if ativo { 24 } else { 0 },
    ))
}
pub fn oxidar(b: BlockId) -> BlockId {
    if (BASE..BASE + 80).contains(&b.0) && (b.0 - BASE) % 8 < 3 {
        BlockId(b.0 + 1)
    } else {
        b
    }
}
pub fn usar(b: BlockId, cera: bool) -> Option<BlockId> {
    if (ENERGIZADO..ENERGIZADO + 48).contains(&b.0) {
        return usar(BlockId(b.0 - ENERGIZADO + BASE + 16), cera)
            .map(|v| BlockId(v.0 + ENERGIZADO - BASE - 16));
    }
    let i = b.0.checked_sub(BASE).filter(|&i| i < 80)?;
    if cera {
        return (i % 8 < 4).then_some(BlockId(b.0 + 4));
    }
    match i / 8 {
        2..=4 => Some(BlockId(b.0 + 24)),
        5..=7 => Some(BlockId(b.0 - 24)),
        _ => None,
    }
}
pub fn plano(seed: u64, rx: i32, rz: i32) -> (ChunkPos, i32, bool) {
    let h = crate::structures::hash_region(seed, (rx, rz), 0xca4a_da57);
    (
        ChunkPos::new(
            rx * 16 + 2 + (h % 12) as i32,
            rz * 16 + 2 + ((h >> 8) % 12) as i32,
        ),
        32 + ((h >> 16) % 28) as i32,
        h >> 63 != 0,
    )
}
pub fn gerar(seed: u64, c: &mut Chunk) {
    let (p, y, espelho) = plano(seed, c.pos.x.div_euclid(16), c.pos.z.div_euclid(16));
    if p != c.pos {
        // Corredor de entrada enterrado (promoção ao normal): a
        // galeria sul abre para um corredor de 8 blocos no chunk
        // vizinho ao sul, como a entrada soterrada clássica. Quem
        // minera ou acha a caverna que cruza o corredor entra sem
        // quebrar a caixa; o fim é a rocha natural, sem porta para
        // a superfície. O deslocamento do plano (2..=13) garante o
        // vizinho na mesma região, então o plano é o mesmo aqui.
        if c.pos == p.offset(0, 1) {
            for lz in 0..8 {
                for x in 6..=9 {
                    c.set(x, y + 2, lz, BlockId(BASE + 81));
                    c.set(x, y + 5, lz, BlockId(BASE + 81));
                    for a in y + 3..=y + 4 {
                        c.set(x, a, lz, if x == 6 || x == 9 { BlockId(BASE + 80) } else { AIR });
                    }
                }
            }
        }
        return;
    }
    // Galeria sul e salão ligados por escadaria central. Tudo cabe no chunk.
    for z in 0..16 {
        for x in 0..16 {
            let piso = y + (z - 9i32).clamp(0, 2);
            for a in y..=y + 8 {
                let h = a - piso;
                let b = if h == 0 && (10..=11).contains(&z) && (6..=9).contains(&x) {
                    crate::block::stairs_block(true, 1)
                } else if h <= 0 || a == y + 8 {
                    BlockId(BASE + 81)
                } else if x == 0
                    || x == 15
                    || z == 0
                    || z == 15
                    || ((9..=11).contains(&z) && !(6..=9).contains(&x))
                {
                    if h == 3 && (x + z) % 4 == 0 {
                        BlockId(BASE + 48)
                    } else if h == 2 {
                        BlockId(BASE + 82)
                    } else {
                        BlockId(BASE + 80)
                    }
                } else if h == 1 {
                    match (x, z) {
                        (8, 5) => MATRIZ,
                        (6 | 9, 10) => BlockId(BASE + 16),
                        (2 | 13, 12) => BlockId(BASE + 32),
                        (1 | 14, 1 | 8) => BlockId(BASE + 72),
                        (6 | 9, 2) if (seed ^ y as u64) & 1 == 1 => BlockId(BASE + 64),
                        (2, 13) => COFRE,
                        (13, 13) => ECLIPSE,
                        (3 | 12, 3 | 7) => BlockId(BASE + ((seed & 3) as u16)),
                        (4 | 11, 13) => BlockId(BASE + 8),
                        _ => AIR,
                    }
                } else if h == 2 && matches!((x, z), (3 | 12, 3 | 7)) {
                    BlockId(BASE + 48)
                } else {
                    AIR
                };
                c.set(if espelho { 15 - x } else { x }, a, z, b);
            }
        }
    }
    // Porta da galeria para o corredor sul (par simétrico ao
    // espelho: 7<->8). O piso da galeria fica em y+2.
    for x in [7, 8] {
        for a in y + 3..=y + 4 {
            c.set(x, a, 15, AIR);
        }
    }
}
pub const RECARGA: u32 = 30 * 60 * 20;
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Ciclo {
    pub participantes: BTreeSet<u64>,
    pub abertos: BTreeSet<(bool, u64)>,
    pub restantes: u16,
    pub vivos: u16,
    pub espera: u32,
    pub(crate) ultimo_tick: u64,
    pub sombrio: bool,
    pub pausa: u16,
}
impl Ciclo {
    // Desconta o tempo fora da sala apenas na visita ou no snapshot.
    pub(crate) fn recarga_em(&self, agora: u64) -> u32 {
        self.espera
            .saturating_sub(agora.saturating_sub(self.ultimo_tick).min(RECARGA as u64) as u32)
    }
    pub fn entrar(&mut self, id: u64, pressagio: bool) {
        if self.espera != 0 {
            return;
        }
        if pressagio && !self.sombrio {
            self.sombrio = true;
            self.restantes += 2;
        }
        if self.participantes.len() < 64 && self.participantes.insert(id) {
            self.restantes += if self.participantes.len() == 1 { 6 } else { 2 };
        }
    }
    pub fn onda(&mut self) -> bool {
        if self.espera > 0 {
            self.espera -= 1;
            return false;
        }
        if self.pausa > 0 {
            self.pausa -= 1;
            return false;
        }
        if self.restantes == 0 || self.vivos >= 1 + self.participantes.len() as u16 {
            return false;
        }
        self.vivos += 1;
        self.restantes -= 1;
        self.pausa = if self.sombrio { 20 } else { 40 };
        true
    }
    pub fn baixa(&mut self) -> Option<[(ItemId, u8); 2]> {
        self.vivos = self.vivos.checked_sub(1)?;
        if self.vivos + self.restantes != 0 {
            return None;
        }
        let n = self.participantes.len() as u8;
        self.participantes.clear();
        self.espera = RECARGA;
        self.pausa = 0;
        let chave = if self.sombrio { SOMBRIA } else { CHAVE };
        self.sombrio = false;
        Some([(chave, n), (ITEM_BREAD, n)])
    }
    fn registrar_abertura(&mut self, id: u64, escuro: bool, chave: ItemId) -> bool {
        chave == if escuro { SOMBRIA } else { CHAVE } && self.abertos.insert((escuro, id))
    }
    /// Saque fixo legado da cena QA; o jogo normal usa
    /// `abrir_sorteado` (tabela ponderada determinística).
    pub fn abrir(&mut self, id: u64, escuro: bool, chave: ItemId) -> Option<[(ItemId, u8); 2]> {
        if !self.registrar_abertura(id, escuro, chave) {
            return None;
        }
        Some(if escuro {
            [(NUCLEO, 1), (ITEM_DIAMOND, 3)]
        } else {
            [(ITEM_IRON_INGOT, 4), (PRESSAGIO, 1)]
        })
    }
    /// Cofre do jogo normal: tabela ponderada no espírito da
    /// clássica (esmeralda/comida/minério comuns; diamante, maçã
    /// dourada e frasco de presságio raros no cofre comum; núcleo
    /// denso e moldes fluxo/parafuso só no de eclipse, raros).
    /// `sorteio` vem de (seed, chunk da sala, nº de aberturas), então
    /// o mesmo cofre sorteia igual após save/load e jogadores
    /// seguintes não repetem o saque do primeiro.
    pub fn abrir_sorteado(
        &mut self,
        id: u64,
        escuro: bool,
        chave: ItemId,
        sorteio: u64,
    ) -> Option<Vec<(ItemId, u8)>> {
        if !self.registrar_abertura(id, escuro, chave) {
            return None;
        }
        // (item, peso, mínimo, máximo)
        const COMUM: &[(ItemId, u64, u8, u8)] = &[
            (ITEM_EMERALD, 20, 2, 4),
            (ITEM_ARROW, 15, 8, 16),
            (ITEM_BREAD, 15, 2, 4),
            (ITEM_IRON_INGOT, 12, 2, 4),
            (ITEM_COPPER_INGOT, 12, 2, 4),
            (ITEM_HONEY_BOTTLE, 8, 1, 2),
            (PRESSAGIO, 8, 1, 1),
            (ITEM_DIAMOND, 6, 1, 2),
            (ITEM_GOLDEN_APPLE, 4, 1, 1),
        ];
        const ECLIPSE_TABELA: &[(ItemId, u64, u8, u8)] = &[
            (ITEM_EMERALD, 15, 3, 6),
            (ITEM_DIAMOND, 12, 2, 3),
            (ITEM_ARROW, 10, 8, 16),
            (ITEM_BREAD, 8, 2, 4),
            (ITEM_GOLDEN_APPLE, 10, 1, 2),
            (NUCLEO, 3, 1, 1),
            (ITEM_TRIM_BOLT, 2, 1, 1),
            (ITEM_TRIM_FLOW, 2, 1, 1),
            (ITEM_ENCHANTED_GOLDEN_APPLE, 2, 1, 1),
        ];
        let tabela = if escuro { ECLIPSE_TABELA } else { COMUM };
        let total: u64 = tabela.iter().map(|t| t.1).sum();
        let mut estado = sorteio ^ if escuro { 0xec11_95e } else { 0xc0f7_e };
        let mut proximo = move || {
            estado = estado.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = estado;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        };
        let rolagens = if escuro { 4 } else { 3 };
        let mut saque: Vec<(ItemId, u8)> = Vec::new();
        for _ in 0..rolagens {
            let mut r = proximo() % total;
            let (item, _, min, max) = tabela
                .iter()
                .find(|t| {
                    if r < t.1 {
                        true
                    } else {
                        r -= t.1;
                        false
                    }
                })
                .copied()
                .unwrap();
            let n = min + (proximo() % u64::from(max - min + 1)) as u8;
            if let Some(e) = saque.iter_mut().find(|e| e.0 == item) {
                e.1 = e.1.saturating_add(n);
            } else {
                saque.push((item, n));
            }
        }
        Some(saque)
    }
}
#[derive(Default)]
pub struct Estado {
    pub salas: BTreeMap<(i32, i32), Ciclo>,
    pub pressagio: bool,
    pub agouro: u32,
    #[cfg(feature="qa-omen-app")] pub(crate) saved_omen:Option<crate::omen_qa::SavedOmen>,
    pub(crate) tick: u64,
    pub(crate) arena: combate::Arena,
}
pub fn local(w: &World, pos: Vec3) -> Option<(ChunkPos, i32)> {
    if w.dimension != crate::dimension::Dimension::Overworld {
        return None;
    }
    let v = pos.block_pos();
    let (p, y, _) = plano(w.seed, v.x.div_euclid(256), v.z.div_euclid(256));
    ((v.x.div_euclid(16), v.z.div_euclid(16)) == (p.x, p.z) && (y + 1..y + 8).contains(&v.y))
        .then_some((p, y))
}
