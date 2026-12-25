//! Extensão das três fortalezas originais. Os portais antigos mantêm suas coordenadas.
use super::{angle_for, hash_seed, stronghold_centers};
use crate::{block::*, item::*, math::IVec3};
pub const RAIO: i32 = 28;
pub const MUSGOSO: BlockId = BlockId(947);
pub const RACHADO: BlockId = BlockId(948);
pub fn porta(superior: bool, aberta: bool) -> BlockId {
    BlockId(949 + superior as u16 + 2 * aberta as u16)
}
pub fn ferro(id: BlockId) -> bool {
    (949..=952).contains(&id.0)
}

// Uma única entrada por thread de geração, independente do número de mundos visitados.
thread_local! {static CACHE:std::cell::Cell<Option<(u64,[IVec3;18])>>=const{std::cell::Cell::new(None)};}
pub fn centros(seed: u64) -> [IVec3; 18] {
    CACHE.with(|cache| {
        if let Some((s, a)) = cache.get() {
            if s == seed {
                return a;
            }
        }
        let mut a = [IVec3::new(0, 0, 0); 18];
        a[..3].copy_from_slice(&stronghold_centers(seed));
        let (x, z) = crate::geography::find_spawn(seed);
        for (inicio, n, r) in [(3, 6, 2400.), (9, 9, 3700.)] {
            let fase = angle_for(seed, 0xfee7, inicio as u64);
            for j in 0..n {
                let ang = fase + std::f32::consts::TAU * j as f32 / n as f32;
                let h = hash_seed(seed, 0xfa51, (inicio + j) as u64);
                let raio = r + (h % 161) as f32 - 80.;
                a[inicio + j] = IVec3::new(
                    x + (ang.cos() * raio).round() as i32,
                    20 + ((h >> 8) % 37) as i32,
                    z + (ang.sin() * raio).round() as i32,
                );
            }
        }
        cache.set(Some((seed, a)));
        a
    })
}
// Não calcula o spawn em chunks da região inicial.
pub fn proximos(seed: u64, x: i32, z: i32) -> impl Iterator<Item = IVec3> {
    let d = (x as f64).hypot(z as f64);
    let antigos = (580.0..=1100.)
        .contains(&d)
        .then(|| stronghold_centers(seed));
    let novos = (1200.0..=4850.).contains(&d).then(|| centros(seed));
    antigos
        .into_iter()
        .flatten()
        .chain(novos.into_iter().flatten().skip(3))
}
#[derive(Clone, Copy)]
pub enum Saque {
    Biblioteca,
    Altar,
    Deposito,
    Corredor,
}
pub fn baus(c: IVec3) -> [(IVec3, Saque); 5] {
    use Saque::*;
    [
        (c + IVec3::new(21, 1, 0), Biblioteca),
        (c + IVec3::new(25, 1, 4), Biblioteca),
        (c + IVec3::new(-24, 3, 0), Altar),
        (c + IVec3::new(4, 1, 23), Deposito),
        (c + IVec3::new(1, 1, -12), Corredor),
    ]
}
pub fn saque(seed: u64, p: IVec3, t: Saque, r: &ItemRegistry) -> [ItemStack; 2] {
    let h = hash_seed(seed, p.x as u64, p.z as u64);
    let (a, b) = match t {
        Saque::Biblioteca => (ITEM_BOOK, ITEM_PAPER),
        Saque::Altar => (
            ITEM_GOLDEN_APPLE,
            if h % 3 == 0 {
                ITEM_DIAMOND
            } else {
                ITEM_ENDER_PEARL
            },
        ),
        Saque::Deposito => (ITEM_IRON_INGOT, ITEM_BREAD),
        Saque::Corredor => (ITEM_BREAD, ITEM_IRON_INGOT),
    };
    [
        ItemStack::new(r, a, 1),
        ItemStack::new(r, b, 1 + (h % 3) as u8),
    ]
}
/// Posições para o integrador do gerador e da pedra infestada.
pub fn pontos_peixe_prata(c: IVec3) -> (IVec3, [IVec3; 2]) {
    (
        c + IVec3::new(0, 1, 4),
        [c + IVec3::new(-3, 0, 4), c + IVec3::new(3, 0, 4)],
    )
}
// Caixas inclusivas, com piso e teto. A mesma lista alimenta os avanços.
const PECAS: [[i32; 5]; 8] = [
    [7, 15, -2, 2, 5],
    [-15, -7, -2, 2, 5],
    [-2, 2, 7, 15, 5],
    [-2, 2, -15, -7, 5],
    [15, 28, -7, 7, 8],
    [-28, -15, -6, 6, 7],
    [-6, 6, 15, 27, 6],
    [-6, 6, -27, -15, 6],
];
pub(super) fn contem(x: i64, y: i64, z: i64) -> bool {
    PECAS.iter().any(|&[a, b, c, d, h]| {
        (a as i64..=b as i64).contains(&x)
            && (c as i64..=d as i64).contains(&z)
            && (0..=h as i64).contains(&y)
    })
}
pub(super) fn ampliar(seed: u64, c: IVec3, out: &mut Vec<(IVec3, BlockId)>) {
    let mut put = |x, y, z, id| out.push((c + IVec3::new(x, y, z), id));
    for [a, b, d, e, h] in PECAS {
        for x in a..=b {
            for z in d..=e {
                for y in 0..=h {
                    let id = if x == a || x == b || z == d || z == e || y == 0 || y == h {
                        match hash_seed(
                            seed,
                            (c.x + x) as u64,
                            ((c.z + z) as u64).rotate_left(12) ^ y as u64,
                        ) % 12
                        {
                            0 => MUSGOSO,
                            1 => RACHADO,
                            _ => STONE_BRICKS,
                        }
                    } else {
                        AIR
                    };
                    put(x, y, z, id);
                }
            }
        }
        put((a + b) / 2, h, (d + e) / 2, GLOWSTONE);
    }
    // Abre as duas paredes de cada ligação, inclusive a da sala do portal.
    for n in [7, 15] {
        for s in -1..=1 {
            for y in 1..=3 {
                for (x, z) in [(n, s), (-n, s), (s, n), (s, -n)] {
                    put(x, y, z, AIR)
                }
            }
        }
    }
    let meio = 19 + (hash_seed(seed, c.x as u64, c.z as u64) % 2) as i32;
    for x in [17, meio, meio + 3, 26] {
        for z in -6i32..=6 {
            if z.abs() > 1 && z.abs() < 6 {
                for y in 1..=5 {
                    put(x, y, z, BOOKSHELF)
                }
            }
        }
    }
    for x in 16..=27 {
        for z in [-6, 6] {
            put(x, 1, z, BOOKSHELF)
        }
    }
    // Escadaria e altar elevado no oeste.
    for x in -27..=-20 {
        for z in -5..=5 {
            for y in 1..=2 {
                put(x, y, z, STONE_BRICKS)
            }
        }
    }
    for z in -2..=2 {
        put(-18, 1, z, stairs_block(true, 3));
        put(-19, 1, z, STONE_BRICKS);
        put(-19, 2, z, stairs_block(true, 3));
    }
    for z in [-2, 2] {
        for y in 3..=5 {
            put(-25, y, z, STONE_BRICKS)
        }
        put(-25, 6, z, GLOWSTONE)
    }
    // Celas e antecâmara com botões nos dois lados da porta.
    for x in [-2, 2] {
        for z in -26..=-19 {
            for y in 1..=5 {
                put(x, y, z, OAK_FENCE)
            }
        }
    }
    for x in -1..=1 {
        for y in 1..=3 {
            put(x, y, -15, STONE_BRICKS)
        }
    }
    for u in [false, true] {
        put(0, 1 + u as i32, -15, porta(u, false))
    }
    for z in [-14, -16] {
        put(0, 1, z, BUTTON_OFF)
    }
    // Fonte contida e depósito ao sul.
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            put(
                x,
                1,
                21 + z,
                if x.abs() == 2 || z.abs() == 2 {
                    STONE_BRICKS
                } else {
                    WATER
                },
            )
        }
    }
    put(0, 1, 21, GLOWSTONE);
    put(0, 2, 21, COBBLESTONE_WALL);
    for x in [-5, 5] {
        for z in [18, 24] {
            for y in 1..=2 {
                put(x, y, z, PLANKS)
            }
        }
    }
    for (p, _) in baus(c) {
        put(p.x - c.x, p.y - c.y, p.z - c.z, CHEST)
    }
}
pub fn quebra(sorteio: u64) -> bool {
    sorteio % 5 == 0
}

// O carimbo inteiro é compartilhado pelos chunks consecutivos na mesma thread.
// Só mantém o último centro e nunca guarda blocos editados pelo jogador.
type Carimbo = std::collections::HashMap<crate::chunk::ChunkPos, Vec<(IVec3, BlockId)>>;
thread_local! {static ULTIMO:std::cell::RefCell<Option<(u64,IVec3,Carimbo)>>=const{std::cell::RefCell::new(None)};}
pub(crate) fn carimbar(seed: u64, c: IVec3, ch: &mut crate::chunk::Chunk) {
    use crate::chunk::ChunkPos;
    ULTIMO.with(|cache| {
        let mut slot = cache.borrow_mut();
        if !matches!(&*slot,Some((s,p,_)) if *s==seed&&*p==c) {
            let mut mapa = Carimbo::new();
            for (p, id) in super::stronghold_placements(seed, c) {
                mapa.entry(ChunkPos::from_world(p.x, p.z))
                    .or_default()
                    .push((p, id));
            }
            *slot = Some((seed, c, mapa));
        }
        let (ox, oz) = ch.pos.origin();
        if let Some(lista) = slot.as_ref().unwrap().2.get(&ch.pos) {
            for &(p, id) in lista {
                ch.set(p.x - ox, p.y, p.z - oz, id)
            }
        }
    })
}

pub(crate) fn texturas(out: &mut Vec<u8>) {
    use crate::texture::{TILE_IRON_BLOCK, TILE_SIZE, TILE_STONE_BRICKS};
    let n = TILE_SIZE as usize;
    for parte in 0..4 {
        let base = if parte < 2 {
            TILE_STONE_BRICKS
        } else {
            TILE_IRON_BLOCK
        } as usize
            * n
            * n
            * 4;
        for y in 0..n {
            for x in 0..n {
                let i = base + 4 * (y * n + x);
                let mut cor: [u8; 4] = out[i..i + 4].try_into().unwrap();
                let ruido = hash_seed(42, (x / 3) as u64, (y / 3) as u64);
                match parte {
                    0 if ruido % 7 < 2 || y % 16 < 2 => {
                        cor[0] /= 2;
                        cor[1] = cor[1].saturating_add(16);
                        cor[2] /= 3;
                    }
                    1 if x.abs_diff(15 + y / 2 + (y / 5 * 7) % 9) < 2
                        || (y > 30 && x.abs_diff(65 - y) < 2) =>
                    {
                        cor = [53, 49, 45, 255]
                    }
                    2 | 3 if x < 4 || x >= n - 4 || y % 32 < 3 => cor = [77, 85, 91, 255],
                    3 if (12..52).contains(&x) && (10..28).contains(&y) && x % 12 > 2 => {
                        cor = [36, 49, 54, 255]
                    }
                    2 if x > 47 && x < 57 && y < 9 => cor = [182, 127, 50, 255],
                    _ => {}
                }
                out.extend(cor);
            }
        }
    }
}
