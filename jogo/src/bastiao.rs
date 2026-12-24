//! Bastião (Bastion Remnant) da dimensão infernal, determinístico
//! por seed: fortaleza de tijolos negros polidos (com variante
//! lascada), basalto, pedra negra dourada, blocos de ouro, lanternas
//! de alma, pontes com torres nas pontas, salas laterais conforme a
//! variante (ponte, moradias, estábulos de hoglin, tesouro), baús
//! com saque, gerador de cubos de magma e guardas piglin/bruto
//! (spawn com teto perto da estrutura, ver `mobs::Spawner`).
//!
//! Desenho próprio inspirado no modelo clássico (Java 1.21.1), sem
//! nenhum asset: texturas vêm do pacote do jogador em runtime ou do
//! fallback procedural (`texture::bastion_pixel`).
//!
//! Posição por região de 192 blocos com hash de seed (como mina e
//! vila): mesma seed = mesmo bastião, carimbo em coordenadas de
//! mundo só em chunk novo da dimensão infernal. Longe da fortaleza
//! infernal (blaze) para as duas não se sobreporem. Custo limitado:
//! plano em cache pequeno, ~6 mil colocações, chunk longe de
//! qualquer centro só paga o hash das regiões vizinhas.
//!
//! Piglin neutro com qualquer peça de ouro, alarme de baú/
//! mineração e escambo moram em `fauna_infernal`/`mobs` (porte
//! do PR #155). Limitação assumida: estábulos sem hoglin
//! povoado (hoglin nasce no spawn natural infernal). Saque com
//! molde de focinho, molde de
//! melhoria e netherita nas chances clássicas; a tabela vanilla só
//! entra se converter inteira (e aí os moldes não duplicam).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::block::{
    stairs_block, BlockId, AIR, CHEST, INFERNAL_FUNGUS, CRIMSON_STEM, GOLD_BLOCK, LAVA,
    OAK_FENCE, SOUL_SAND,
};
use crate::chunk::{ChunkPos, CHUNK_SIZE};
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_ARROW, ITEM_COOKED_PORK, ITEM_DIAMOND,
    ITEM_ENCHANTED_GOLDEN_APPLE, ITEM_GLOWSTONE_DUST, ITEM_GOLDEN_CARROT, ITEM_GOLD_INGOT,
    ITEM_GOLD_NUGGET, ITEM_IRON_INGOT, ITEM_LEATHER, ITEM_MAGMA_CREAM, ITEM_OBSIDIAN,
    ITEM_QUARTZ, ITEM_STRING,
};
use crate::math::IVec3;
use crate::storage::ChestState;
use crate::structures::StructureState;
use crate::world::World;

// Blocos do bastião (IDs 1300..=1309, faixa livre após as cavernas
// 1200..=1276; itens em 1300..=1307, ver item.rs). Tiles no fim do
// atlas, depois das cavernas (ver texture.rs).
pub const BLACKSTONE: BlockId = BlockId(1300);
pub const POLISHED_BLACKSTONE: BlockId = BlockId(1301);
pub const POLISHED_BLACKSTONE_BRICKS: BlockId = BlockId(1302);
pub const CRACKED_POLISHED_BLACKSTONE_BRICKS: BlockId = BlockId(1303);
pub const CHISELED_POLISHED_BLACKSTONE: BlockId = BlockId(1304);
pub const BASALT: BlockId = BlockId(1305);
pub const GILDED_BLACKSTONE: BlockId = BlockId(1306);
pub const SOUL_LANTERN: BlockId = BlockId(1307);
pub const SOUL_LANTERN_HANGING: BlockId = BlockId(1308);
/// Gerador de cubos de magma: cubo sólido, sem drop, XP do clássico;
/// quem gera é `mobs::Spawner` (como o da mina/fortaleza).
pub const MAGMA_CUBE_SPAWNER: BlockId = BlockId(1309);
pub const LAST: BlockId = MAGMA_CUBE_SPAWNER;

/// Nome vanilla do bloco (loot/modelo/bloco musical do arquivo do
/// jogador), como `cavernas::vanilla_name`.
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    Some(match id {
        BLACKSTONE => "blackstone",
        POLISHED_BLACKSTONE => "polished_blackstone",
        POLISHED_BLACKSTONE_BRICKS => "polished_blackstone_bricks",
        CRACKED_POLISHED_BLACKSTONE_BRICKS => "cracked_polished_blackstone_bricks",
        CHISELED_POLISHED_BLACKSTONE => "chiseled_polished_blackstone",
        BASALT => "basalt",
        GILDED_BLACKSTONE => "gilded_blackstone",
        SOUL_LANTERN | SOUL_LANTERN_HANGING => "soul_lantern",
        MAGMA_CUBE_SPAWNER => "spawner",
        _ => return None,
    })
}

pub const REGION_SIZE: i32 = 192;
/// Raio máximo do bastião a partir do centro (pré-checagem de chunk).
pub const RADIUS: i32 = 36;
const SALT: u64 = 0xBA57_1A00;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BastionVariant {
    /// Ponte: galerias laterais altas e ouro no telhado.
    Bridge,
    /// Moradias: salas laterais divididas com baús.
    Housing,
    /// Estábulos: cercados laterais de areia de almas.
    Stables,
    /// Tesouro: fosso de lava central com gerador e baús ricos.
    Treasure,
}

impl BastionVariant {
    pub fn name(self) -> &'static str {
        match self {
            BastionVariant::Bridge => "ponte",
            BastionVariant::Housing => "moradias",
            BastionVariant::Stables => "estábulos",
            BastionVariant::Treasure => "tesouro",
        }
    }
}

fn hash_region(seed: u64, region: (i32, i32), salt: u64) -> u64 {
    let mut h = seed
        ^ salt
        ^ (region.0 as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (region.1 as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

pub fn region_of(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(REGION_SIZE), z.div_euclid(REGION_SIZE))
}

/// RNG determinístico do plano (SplitMix64, como o da mina).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut h = self.0;
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^ (h >> 31)
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
}

/// Centro do bastião da região, se houver: (centro do piso térreo,
/// variante, rotação 0..3). ~60% das regiões têm bastião — no
/// clássico ele é estrutura comum do Nether, não raridade. A seed é
/// a da dimensão infernal (derivada, ver `Dimension::seed_for`).
pub fn bastion_center(seed: u64, region: (i32, i32)) -> Option<(IVec3, BastionVariant, u8)> {
    if hash_region(seed, region, SALT ^ 0x01) % 100 >= 60 {
        return None;
    }
    let h = hash_region(seed, region, SALT);
    // Margem de 48: bastião de região vizinha nunca encosta neste.
    let cx = region.0 * REGION_SIZE + 48 + (h % 97) as i32;
    let cz = region.1 * REGION_SIZE + 48 + ((h >> 24) % 97) as i32;
    // Não sobrepor a fortaleza infernal (blaze) da mesma seed.
    let fortress = crate::endgame::infernal_fortress_center(seed);
    let dx = cx - fortress.x;
    let dz = cz - fortress.z;
    if dx * dx + dz * dz < 64 * 64 {
        return None;
    }
    let floor = crate::generation::infernal_floor_height(seed, cx, cz);
    let y = floor.clamp(132, 148);
    let variant = match (h >> 40) % 4 {
        0 => BastionVariant::Bridge,
        1 => BastionVariant::Housing,
        2 => BastionVariant::Stables,
        _ => BastionVariant::Treasure,
    };
    let rot = ((h >> 48) % 4) as u8;
    Some((IVec3::new(cx, y, cz), variant, rot))
}

/// Plano de blocos do bastião (coordenadas de mundo) + baús
/// (posição, é tesouro?), gerador e postos de guarda
/// (posição dos pés, é bruto?).
#[derive(Clone, Debug)]
pub struct BastionPlan {
    pub center: IVec3,
    pub variant: BastionVariant,
    pub rot: u8,
    pub placements: Vec<(IVec3, BlockId)>,
    pub chests: Vec<(IVec3, bool)>,
    pub spawner: IVec3,
    pub guards: Vec<(IVec3, bool)>,
}

/// Construtor em coordenadas locais (u = eixo longo, v = largura,
/// y relativo ao piso térreo), rotacionado para o mundo. Prioridade:
/// escavação (ar) nunca apaga parede/piso/baú já colocados.
struct Builder {
    center: IVec3,
    rot: u8,
    cells: HashMap<IVec3, (u8, BlockId)>,
    chests: Vec<(IVec3, bool)>,
    guards: Vec<(IVec3, bool)>,
}

impl Builder {
    fn world(&self, u: i32, y: i32, v: i32) -> IVec3 {
        let (x, z) = match self.rot % 4 {
            0 => (u, v),
            1 => (-v, u),
            2 => (-u, -v),
            _ => (v, -u),
        };
        IVec3::new(self.center.x + x, self.center.y + y, self.center.z + z)
    }
    fn put(&mut self, u: i32, y: i32, v: i32, prio: u8, block: BlockId) {
        let pos = self.world(u, y, v);
        let entry = self.cells.entry(pos).or_insert((0, AIR));
        if prio >= entry.0 {
            *entry = (prio, block);
        }
    }
    /// Retângulo cheio (piso/teto/parede) numa altura.
    fn slab(&mut self, u0: i32, u1: i32, v0: i32, v1: i32, y: i32, prio: u8, block: BlockId) {
        for u in u0..=u1 {
            for v in v0..=v1 {
                self.put(u, y, v, prio, block);
            }
        }
    }
    /// Volume de ar (interior escavado da rocha infernal).
    fn carve(&mut self, u0: i32, u1: i32, v0: i32, v1: i32, y0: i32, y1: i32) {
        for y in y0..=y1 {
            self.slab(u0, u1, v0, v1, y, 0, AIR);
        }
    }
    /// Parede perimetral de tijolos com lascas/dourado sorteados.
    fn walls(
        &mut self,
        rng: &mut Rng,
        u0: i32,
        u1: i32,
        v0: i32,
        v1: i32,
        y0: i32,
        y1: i32,
    ) {
        for y in y0..=y1 {
            for u in u0..=u1 {
                for v in [v0, v1] {
                    self.wall_block(rng, u, y, v);
                }
            }
            for v in v0..=v1 {
                for u in [u0, u1] {
                    self.wall_block(rng, u, y, v);
                }
            }
        }
    }
    fn wall_block(&mut self, rng: &mut Rng, u: i32, y: i32, v: i32) {
        let block = if rng.chance(2) {
            GILDED_BLACKSTONE
        } else if rng.chance(18) {
            CRACKED_POLISHED_BLACKSTONE_BRICKS
        } else {
            POLISHED_BLACKSTONE_BRICKS
        };
        self.put(u, y, v, 2, block);
    }
    fn chest(&mut self, u: i32, y: i32, v: i32, treasure: bool) {
        self.put(u, y, v, 5, CHEST);
        let pos = self.world(u, y, v);
        if !self.chests.iter().any(|(p, _)| *p == pos) {
            self.chests.push((pos, treasure));
        }
    }
    fn guard(&mut self, u: i32, y: i32, v: i32, brute: bool) {
        self.guards.push((self.world(u, y, v), brute));
    }
    /// Pilar de basalto descendo do piso até o chão/lava da coluna
    /// (teto de 30 blocos; embaixo pode ficar sobre a lava, como no
    /// clássico, onde o bastião paira sobre o mar de lava).
    fn pillar(&mut self, seed: u64, u: i32, v: i32) {
        let pos = self.world(u, 0, v);
        let ground = crate::generation::infernal_floor_height(seed, pos.x, pos.z);
        let bottom = (ground + 1).max(self.center.y - 30).min(self.center.y - 1);
        for y in bottom..self.center.y {
            let local_y = y - self.center.y;
            self.put(u, local_y, v, 1, BASALT);
        }
    }
}

/// Plano completo do bastião da região, se houver. Puro e
/// determinístico: mesma seed/região = mesmo plano, bloco a bloco.
pub fn bastion_plan(seed: u64, region: (i32, i32)) -> Option<BastionPlan> {
    let (center, variant, rot) = bastion_center(seed, region)?;
    let mut rng = Rng(hash_region(seed, region, SALT ^ 0xBEEF));
    let mut b = Builder {
        center,
        rot,
        cells: HashMap::new(),
        chests: Vec::new(),
        guards: Vec::new(),
    };

    // ---- Salão principal (u -12..12, v -8..8) ----
    b.slab(-12, 12, -8, 8, -1, 1, BLACKSTONE); // fundação
    b.slab(-12, 12, -8, 8, 0, 1, POLISHED_BLACKSTONE); // piso térreo
    b.carve(-11, 11, -7, 7, 1, 7);
    b.walls(&mut rng, -12, 12, -8, 8, 1, 7);
    // Cantos de basalto + entalhes decorativos nas paredes longas.
    for u in [-12, 12] {
        for v in [-8, 8] {
            for y in 1..=8 {
                b.put(u, y, v, 3, BASALT);
            }
        }
    }
    for u in [-9, -3, 3, 9] {
        for v in [-8, 8] {
            b.put(u, 4, v, 3, CHISELED_POLISHED_BLACKSTONE);
        }
    }
    // Janelas estreitas nas paredes longas e portas para as pontes.
    for u in [-8, -4, 0, 4, 8] {
        for v in [-8, 8] {
            b.put(u, 3, v, 4, AIR);
            b.put(u, 4, v, 4, AIR);
        }
    }
    for u in [-12, 12] {
        for v in -1..=1 {
            for y in 1..=3 {
                b.put(u, y, v, 4, AIR);
            }
        }
    }
    // Telhado parcial (ruína): faixas laterais + parapeito falhado,
    // centro aberto para a luz avermelhada do Nether.
    b.slab(-12, 12, -8, -5, 8, 2, POLISHED_BLACKSTONE_BRICKS);
    b.slab(-12, 12, 5, 8, 8, 2, POLISHED_BLACKSTONE_BRICKS);
    b.slab(-12, -10, -4, 4, 8, 2, POLISHED_BLACKSTONE_BRICKS);
    b.slab(10, 12, -4, 4, 8, 2, POLISHED_BLACKSTONE_BRICKS);
    for u in -12..=12 {
        for v in [-8, 8] {
            if !rng.chance(30) {
                b.put(u, 9, v, 2, POLISHED_BLACKSTONE_BRICKS);
            }
        }
    }
    for v in -8..=8 {
        for u in [-12, 12] {
            if !rng.chance(30) {
                b.put(u, 9, v, 2, POLISHED_BLACKSTONE_BRICKS);
            }
        }
    }
    // Galeria superior ao longo das paredes longas + colunas.
    b.slab(-11, 11, -7, -6, 5, 2, POLISHED_BLACKSTONE);
    b.slab(-11, 11, 6, 7, 5, 2, POLISHED_BLACKSTONE);
    for u in [-10, -5, 0, 5, 10] {
        for v in [-6, 6] {
            for y in 1..=4 {
                b.put(u, y, v, 3, BASALT);
            }
            b.put(u, 6, v, 4, SOUL_LANTERN);
        }
    }
    // Escada para a galeria (degraus de pedra subindo rumo a -u,
    // encostada na parede v=7; a direção mundial segue a rotação).
    let ascent = [3u8, 0, 2, 1][rot as usize]; // -u no mundo
    for i in 0..4 {
        let (u, y) = (8 - i, 1 + i);
        b.put(u, y, 7, 3, stairs_block(true, ascent));
        for below in 1..y {
            b.put(u, below, 7, 2, POLISHED_BLACKSTONE_BRICKS);
        }
    }
    // Lanternas de alma penduradas no salão.
    for (u, v) in [(-6, 0), (6, 0), (0, -4), (0, 4)] {
        b.put(u, 7, v, 4, SOUL_LANTERN_HANGING);
    }

    // ---- Centro: altar de ouro ou fosso do tesouro ----
    let spawner_local;
    if variant == BastionVariant::Treasure {
        // Fosso de lava com gerador de cubos de magma no meio,
        // passarela cruzando e baús ricos nas bordas.
        b.carve(-4, 4, -4, 4, -2, 0);
        b.slab(-4, 4, -4, 4, -3, 1, LAVA);
        for u in -4..=4 {
            for v in [-4, 4] {
                b.put(u, 0, v, 2, BASALT);
            }
        }
        for v in -4..=4 {
            for u in [-4, 4] {
                b.put(u, 0, v, 2, BASALT);
            }
        }
        b.slab(-4, 4, 0, 0, 0, 3, POLISHED_BLACKSTONE); // passarela
        b.put(0, -2, 0, 3, BASALT);
        b.put(0, -1, 0, 5, MAGMA_CUBE_SPAWNER);
        spawner_local = (0, -1, 0);
        for (u, v) in [(-3, -3), (3, 3)] {
            b.put(u, 1, v, 4, GOLD_BLOCK);
            b.put(u, 2, v, 4, GOLD_BLOCK);
        }
        b.chest(-3, 1, 3, true);
        b.chest(3, 1, -3, true);
    } else {
        // Altar: plataforma com bloco de ouro e lanternas; gerador
        // de magma num nicho do canto, sobre pedestal de basalto.
        b.slab(-2, 2, -2, 2, 1, 2, POLISHED_BLACKSTONE);
        b.put(0, 2, 0, 4, GOLD_BLOCK);
        b.put(0, 3, 0, 4, GOLD_BLOCK);
        for (u, v) in [(-2, -2), (-2, 2), (2, -2), (2, 2)] {
            b.put(u, 2, v, 4, SOUL_LANTERN);
        }
        b.put(11, 1, -7, 3, BASALT);
        b.put(11, 2, -7, 5, MAGMA_CUBE_SPAWNER);
        b.put(10, 1, -7, 3, LAVA);
        b.put(11, 1, -6, 3, LAVA);
        spawner_local = (11, 2, -7);
    }
    let spawner = b.world(spawner_local.0, spawner_local.1, spawner_local.2);

    // Baús do salão e da galeria; ouro guardado nos cantos.
    b.chest(-11, 1, -7, false);
    b.chest(-11, 1, 7, false);
    b.chest(0, 6, -7, false);
    b.put(11, 1, 7, 4, GOLD_BLOCK);
    b.put(-11, 6, 7, 4, GOLD_BLOCK);

    // ---- Pontes e torres nas pontas (eixo u) ----
    for side in [-1i32, 1] {
        let (u0, u1) = if side > 0 { (13, 24) } else { (-24, -13) };
        b.slab(u0, u1, -2, 2, -1, 1, BLACKSTONE);
        b.slab(u0, u1, -2, 2, 0, 1, POLISHED_BLACKSTONE);
        b.carve(u0, u1, -2, 2, 1, 6);
        for u in u0..=u1 {
            for v in [-2, 2] {
                if !rng.chance(12) {
                    b.wall_block(&mut rng, u, 1, v);
                }
            }
        }
        for u in [side * 16, side * 22] {
            for v in [-2, 2] {
                b.put(u, 1, v, 3, BASALT);
                b.put(u, 2, v, 4, SOUL_LANTERN);
            }
        }
        // Torre da ponta.
        let (t0, t1) = if side > 0 { (24, 30) } else { (-30, -24) };
        b.slab(t0, t1, -4, 4, -1, 1, BLACKSTONE);
        b.slab(t0, t1, -4, 4, 0, 1, POLISHED_BLACKSTONE);
        b.carve(t0 + 1, t1 - 1, -3, 3, 1, 6);
        b.walls(&mut rng, t0, t1, -4, 4, 1, 6);
        for u in [t0, t1] {
            for v in [-4, 4] {
                for y in 1..=7 {
                    b.put(u, y, v, 3, BASALT);
                }
            }
        }
        // Porta voltada para a ponte + telhado parcial.
        let door_u = if side > 0 { t0 } else { t1 };
        for v in -1..=1 {
            for y in 1..=3 {
                b.put(door_u, y, v, 4, AIR);
            }
        }
        b.slab(t0, t1, -4, -2, 7, 2, POLISHED_BLACKSTONE_BRICKS);
        b.slab(t0, t1, 2, 4, 7, 2, POLISHED_BLACKSTONE_BRICKS);
        let inner_u = if side > 0 { t1 - 1 } else { t0 + 1 };
        b.chest(inner_u, 1, 0, side > 0);
        b.put(inner_u, 1, 3, 4, GOLD_BLOCK);
        b.put(inner_u, 1, -3, 4, SOUL_LANTERN);
        b.guard(side * 27, 1, 2, false);
        b.guard(side * 18, 1, 0, false);
    }

    // ---- Variante: salas/cercados/galerias laterais ----
    match variant {
        BastionVariant::Bridge => {
            // Balcões laterais altos + ouro no telhado do salão.
            for v_side in [-1i32, 1] {
                let (v0, v1) = if v_side > 0 { (9, 11) } else { (-11, -9) };
                b.slab(-4, 4, v0, v1, 5, 2, POLISHED_BLACKSTONE);
                b.carve(-4, 4, v0, v1, 6, 8);
                for u in -4..=4 {
                    let v_edge = if v_side > 0 { v1 } else { v0 };
                    if !rng.chance(15) {
                        b.wall_block(&mut rng, u, 6, v_edge);
                    }
                }
                for u in [-4, 4] {
                    b.put(u, 6, v_side * 10, 4, SOUL_LANTERN);
                    b.pillar(seed, u, v_side * 11);
                }
                // Porta da galeria para o balcão.
                for y in 6..=7 {
                    b.put(0, y, v_side * 8, 4, AIR);
                }
            }
            b.put(-10, 9, -6, 4, GOLD_BLOCK);
            b.put(10, 9, 6, 4, GOLD_BLOCK);
            b.chest(4, 6, 10, false);
            b.chest(-4, 6, -10, false);
        }
        BastionVariant::Housing => {
            // Moradias: salas laterais divididas, com baú e lanterna.
            for v_side in [-1i32, 1] {
                let (v0, v1) = if v_side > 0 { (9, 14) } else { (-14, -9) };
                b.slab(-9, 9, v0, v1, -1, 1, BLACKSTONE);
                b.slab(-9, 9, v0, v1, 0, 1, POLISHED_BLACKSTONE);
                b.carve(-8, 8, v0 + 1, v1 - 1, 1, 4);
                b.walls(&mut rng, -9, 9, v0, v1, 1, 4);
                b.slab(-9, 9, v0, v1, 5, 2, POLISHED_BLACKSTONE_BRICKS);
                // Divisórias com vão de porta.
                for u in [-3, 3] {
                    for v in (v0 + 1)..v1 {
                        for y in 1..=4 {
                            if v == v_side * 11 && y <= 2 {
                                continue;
                            }
                            b.wall_block(&mut rng, u, y, v);
                        }
                    }
                }
                // Porta para o salão + janelas.
                for y in 1..=3 {
                    b.put(0, y, v_side * 8, 4, AIR);
                    b.put(0, y, v_side * 9, 4, AIR);
                }
                for u in [-6, 6] {
                    b.put(u, 3, v_side * 14, 4, AIR);
                    b.put(u, 4, v_side * 11, 4, SOUL_LANTERN_HANGING);
                }
                b.chest(v_side * 8, 1, v_side * 13, false);
                b.put(-v_side * 8, 1, v_side * 13, 4, GOLD_BLOCK);
            }
        }
        BastionVariant::Stables => {
            // Estábulos: cercados de areia de almas com cerca, postes
            // de tronco carmesim e fungos.
            for v_side in [-1i32, 1] {
                let (v0, v1) = if v_side > 0 { (9, 15) } else { (-15, -9) };
                b.slab(-10, 10, v0, v1, -1, 1, BLACKSTONE);
                b.slab(-10, 10, v0, v1, 0, 1, SOUL_SAND);
                b.carve(-10, 10, v0, v1, 1, 5);
                for u in -10..=10 {
                    for v in [v0, v1] {
                        if u % 5 == 0 {
                            b.put(u, 1, v, 3, BASALT);
                            b.put(u, 2, v, 4, SOUL_LANTERN);
                        } else {
                            b.put(u, 1, v, 3, OAK_FENCE);
                        }
                    }
                }
                for v in v0..=v1 {
                    for u in [-10, 10] {
                        b.put(u, 1, v, 3, OAK_FENCE);
                    }
                }
                // Divisória central com vão.
                for v in v0..=v1 {
                    if v != v_side * 12 {
                        b.put(0, 1, v, 3, OAK_FENCE);
                    }
                }
                for (u, v) in [(-7, 11), (-4, 13), (5, 11), (8, 13)] {
                    let v = v_side * v;
                    for y in 1..=3 {
                        b.put(u, y, v, 3, CRIMSON_STEM);
                    }
                    b.put(u + 1, 1, v, 4, INFERNAL_FUNGUS);
                }
                for y in 1..=3 {
                    b.put(0, y, v_side * 8, 4, AIR);
                }
                b.chest(9, 1, v_side * 14, false);
            }
        }
        BastionVariant::Treasure => {
            // O fosso central já é a variante; laterais ganham
            // nichos de ouro nas paredes do salão.
            for (u, v) in [(-6, -7), (6, 7), (-6, 7), (6, -7)] {
                b.put(u, 1, v, 4, GOLD_BLOCK);
                b.put(u, 2, v, 4, GILDED_BLACKSTONE);
            }
        }
    }

    // Pilares de sustentação até o chão/lava.
    for u in [-12, -6, 0, 6, 12] {
        for v in [-8, 8] {
            b.pillar(seed, u, v);
        }
    }
    for side in [-1i32, 1] {
        for u in [side * 18, side * 24, side * 30] {
            for v in [-2, 2] {
                b.pillar(seed, u, v);
            }
        }
        for v in [-4, 4] {
            b.pillar(seed, side * 27, v);
        }
    }
    if matches!(variant, BastionVariant::Housing | BastionVariant::Stables) {
        for u in [-9, 0, 9] {
            for v in [-14, 14] {
                b.pillar(seed, u, v);
            }
        }
    }

    // Postos de guarda: salão, galeria, pontes/torres (acima) e
    // brutos perto do centro.
    b.guard(-6, 1, -4, false);
    b.guard(6, 1, 4, false);
    b.guard(0, 1, -4, false);
    b.guard(-6, 6, 7, false);
    b.guard(6, 6, -7, false);
    b.guard(4, 1, -3, true);
    b.guard(-4, 1, 3, true);

    let mut placements: Vec<(IVec3, BlockId)> =
        b.cells.into_iter().map(|(pos, (_, id))| (pos, id)).collect();
    placements.sort_unstable_by_key(|(p, _)| (p.y, p.z, p.x));
    Some(BastionPlan {
        center,
        variant,
        rot,
        placements,
        chests: b.chests,
        spawner,
        guards: b.guards,
    })
}

type PlanCache = HashMap<(u64, (i32, i32)), Option<Arc<BastionPlan>>>;
static PLAN_CACHE: OnceLock<Mutex<PlanCache>> = OnceLock::new();

fn cached_plan(seed: u64, region: (i32, i32)) -> Option<Arc<BastionPlan>> {
    let cache = PLAN_CACHE.get_or_init(Default::default);
    if let Some(plan) = cache.lock().unwrap().get(&(seed, region)) {
        return plan.clone();
    }
    let plan = bastion_plan(seed, region).map(Arc::new);
    let mut cache = cache.lock().unwrap();
    if cache.len() >= 64 {
        cache.clear();
    }
    cache.insert((seed, region), plan.clone());
    plan
}

/// Planos que alcançam um chunk (para carimbar na geração infernal).
pub fn plans_intersecting_chunk(seed: u64, pos: ChunkPos) -> Vec<Arc<BastionPlan>> {
    let (ox, oz) = pos.origin();
    let (rx0, rz0) = region_of(ox - RADIUS, oz - RADIUS);
    let (rx1, rz1) = region_of(ox + CHUNK_SIZE + RADIUS, oz + CHUNK_SIZE + RADIUS);
    let mut out = Vec::new();
    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            let Some((center, _, _)) = bastion_center(seed, (rx, rz)) else {
                continue;
            };
            let dx = (center.x - (ox + CHUNK_SIZE / 2)).abs();
            let dz = (center.z - (oz + CHUNK_SIZE / 2)).abs();
            if dx <= RADIUS + CHUNK_SIZE && dz <= RADIUS + CHUNK_SIZE {
                if let Some(plan) = cached_plan(seed, (rx, rz)) {
                    out.push(plan);
                }
            }
        }
    }
    out
}

/// Bastião perto de um ponto (para guardas/gerador no spawner de
/// mobs; plano em cache, regiões 3×3).
pub fn bastion_near(seed: u64, x: i32, z: i32) -> Option<Arc<BastionPlan>> {
    let (rx, rz) = region_of(x, z);
    let mut best: Option<Arc<BastionPlan>> = None;
    for dz in -1..=1 {
        for dx in -1..=1 {
            if let Some(plan) = cached_plan(seed, (rx + dx, rz + dz)) {
                let ddx = plan.center.x - x;
                let ddz = plan.center.z - z;
                let dist2 = ddx * ddx + ddz * ddz;
                let better = best.as_ref().map(|b| {
                    let bx = b.center.x - x;
                    let bz = b.center.z - z;
                    dist2 < bx * bx + bz * bz
                });
                if better.unwrap_or(true) {
                    best = Some(plan);
                }
            }
        }
    }
    best
}

/// Saque do baú do bastião: tabela vanilla (bastion_other /
/// bastion_treasure) quando o arquivo do jogador converte inteira;
/// senão sorteio próprio nos pesos do clássico (sem livros
/// encantados/besta, que não existem aqui).
pub fn chest_loot(
    seed: u64,
    pos: IVec3,
    treasure: bool,
    registry: &ItemRegistry,
) -> Vec<ItemStack> {
    let h = hash_region(seed, (pos.x, pos.z), SALT ^ (pos.y as u64) ^ 0x1007);
    // Moldes clássicos do bastião: focinho nos baús comuns (~8%),
    // melhoria garantida no tesouro e ~10% nos comuns. Só entram se
    // a tabela vanilla (quando converte) já não os trouxe.
    let templates = |loot: &mut Vec<ItemStack>| {
        use crate::item::{ITEM_TRIM_NETHERITE_UPGRADE, ITEM_TRIM_SNOUT};
        if !treasure
            && crate::ferraria::template_roll(h, 8)
            && !loot.iter().any(|st| st.item == ITEM_TRIM_SNOUT)
        {
            loot.push(ItemStack::new(registry, ITEM_TRIM_SNOUT, 1));
        }
        if (treasure || crate::ferraria::template_roll(h ^ 0x9E37, 10))
            && !loot.iter().any(|st| st.item == ITEM_TRIM_NETHERITE_UPGRADE)
        {
            loot.push(ItemStack::new(registry, ITEM_TRIM_NETHERITE_UPGRADE, 1));
        }
    };
    if let Some(data) = crate::vanilla_data::global() {
        let kind = if treasure {
            crate::vanilla_loot::ChestLootKind::BastionTreasure
        } else {
            crate::vanilla_loot::ChestLootKind::BastionOther
        };
        if let Some(mut loot) = data.chest_loot_roll(kind, h, registry) {
            if !loot.is_empty() {
                templates(&mut loot);
                return loot;
            }
        }
    }
    // (item, peso, min, max) — pesos aproximados do bastion_other /
    // bastion_treasure clássicos com os itens que o jogo tem.
    const OTHER: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_GOLD_NUGGET, 12, 2, 6),
        (ITEM_ARROW, 10, 5, 17),
        (ITEM_STRING, 8, 3, 6),
        (ITEM_COOKED_PORK, 8, 1, 1),
        (ITEM_GOLD_INGOT, 6, 1, 3),
        (ITEM_IRON_INGOT, 5, 1, 3),
        (ITEM_LEATHER, 5, 1, 3),
        (ITEM_QUARTZ, 5, 2, 5),
        (ITEM_GLOWSTONE_DUST, 5, 2, 5),
        (ITEM_MAGMA_CREAM, 4, 1, 2),
        (ITEM_GOLDEN_CARROT, 4, 1, 3),
        (ITEM_OBSIDIAN, 3, 1, 2),
        (crate::item::ITEM_NETHERITE_SCRAP, 1, 1, 1),
    ];
    const TREASURE: &[(ItemId, u64, u8, u8)] = &[
        (ITEM_GOLD_INGOT, 12, 2, 5),
        (ITEM_GOLD_NUGGET, 8, 2, 8),
        (ITEM_IRON_INGOT, 8, 2, 5),
        (ITEM_GOLDEN_CARROT, 6, 2, 4),
        (ITEM_DIAMOND, 5, 1, 2),
        (ITEM_MAGMA_CREAM, 5, 2, 4),
        (ITEM_OBSIDIAN, 5, 2, 4),
        (ITEM_QUARTZ, 5, 3, 6),
        (ITEM_COOKED_PORK, 5, 1, 2),
        (ITEM_ARROW, 5, 8, 20),
        (ITEM_ENCHANTED_GOLDEN_APPLE, 1, 1, 1),
        (crate::item::ITEM_NETHERITE_INGOT, 2, 1, 1),
        (crate::item::ITEM_NETHERITE_SCRAP, 3, 1, 2),
    ];
    let table = if treasure { TREASURE } else { OTHER };
    let total: u64 = table.iter().map(|e| e.1).sum();
    let mut rng = Rng(h);
    let rolls = if treasure { rng_range(&mut rng, 4, 6) } else { rng_range(&mut rng, 3, 5) };
    let mut loot = Vec::new();
    for _ in 0..rolls {
        let mut pick = rng.next() % total;
        for &(item, weight, lo, hi) in table {
            if pick < weight {
                let count = lo + (rng.next() % (hi - lo + 1) as u64) as u8;
                loot.push(ItemStack::new(registry, item, count));
                break;
            }
            pick -= weight;
        }
    }
    templates(&mut loot);
    loot
}

fn rng_range(rng: &mut Rng, lo: i32, hi: i32) -> i32 {
    lo + (rng.next() % (hi - lo + 1) as u64) as i32
}

/// Entrega o saque dos baús de bastião perto do jogador, uma única
/// vez (mesmo `StructureState` do templo/mina, por dimensão). Baú
/// quebrado antes de abrir marca como entregue; chunk não carregado
/// não marca. A seed é a da dimensão infernal.
#[allow(clippy::too_many_arguments)]
pub fn activate_bastions(
    seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    state: &mut StructureState,
    registry: &ItemRegistry,
    player_x: f32,
    player_z: f32,
    mut chest_changed: impl FnMut(IVec3),
) -> usize {
    let (rx, rz) = region_of(player_x as i32, player_z as i32);
    let mut delivered_now = 0;
    for dz in -1..=1 {
        for dx in -1..=1 {
            let Some(plan) = cached_plan(seed, (rx + dx, rz + dz)) else {
                continue;
            };
            for &(pos, treasure) in &plan.chests {
                if state.delivered.contains(&pos) {
                    continue;
                }
                let ddx = pos.x as f32 - player_x;
                let ddz = pos.z as f32 - player_z;
                if ddx * ddx + ddz * ddz > 64.0 * 64.0 {
                    continue;
                }
                if world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_none() {
                    continue;
                }
                state.delivered.insert(pos);
                if crate::block::is_chest(world.get_block(pos)) {
                    let entry = chests.entry(pos).or_default();
                    for (slot, stack) in entry
                        .slots
                        .iter_mut()
                        .zip(chest_loot(seed, pos, treasure, registry))
                    {
                        *slot = Some(stack);
                    }
                    delivered_now += 1;
                    chest_changed(pos);
                }
            }
        }
    }
    delivered_now
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::BlockRegistry;
    use crate::chunk::Chunk;
    use crate::dimension::Dimension;

    /// Seed infernal derivada da seed base (como no jogo).
    fn infernal_seed(base: u64) -> u64 {
        Dimension::Infernal.seed_for(base)
    }

    /// Bastião mais perto da origem varrendo regiões ao redor dela.
    fn nearest_bastion(base: u64) -> ((i32, i32), BastionPlan) {
        let seed = infernal_seed(base);
        let mut best: Option<((i32, i32), BastionPlan, i32)> = None;
        for rz in -3..=3 {
            for rx in -3..=3 {
                if let Some(plan) = bastion_plan(seed, (rx, rz)) {
                    let d = plan.center.x * plan.center.x + plan.center.z * plan.center.z;
                    if best.as_ref().map(|(_, _, bd)| d < *bd).unwrap_or(true) {
                        best = Some(((rx, rz), plan, d));
                    }
                }
            }
        }
        let (region, plan, _) = best.expect("seed sem bastião em 7x7 regiões");
        (region, plan)
    }

    fn count(plan: &BastionPlan, id: BlockId) -> usize {
        plan.placements.iter().filter(|(_, b)| *b == id).count()
    }

    #[test]
    fn plano_tem_estrutura_baus_gerador_e_guardas() {
        for base in [1u64, 42, 20261223] {
            let (_, plan) = nearest_bastion(base);
            let bricks = count(&plan, POLISHED_BLACKSTONE_BRICKS)
                + count(&plan, CRACKED_POLISHED_BLACKSTONE_BRICKS);
            assert!(bricks > 600, "seed {base}: poucos tijolos ({bricks})");
            assert!(
                count(&plan, CRACKED_POLISHED_BLACKSTONE_BRICKS) > 40,
                "seed {base}: sem tijolo lascado"
            );
            assert!(count(&plan, BASALT) > 100, "seed {base}: pouco basalto");
            assert!(count(&plan, BLACKSTONE) > 100, "seed {base}: pouca pedra negra");
            assert!(count(&plan, GOLD_BLOCK) >= 4, "seed {base}: pouco ouro");
            let lanterns = count(&plan, SOUL_LANTERN) + count(&plan, SOUL_LANTERN_HANGING);
            assert!(lanterns >= 10, "seed {base}: poucas lanternas de alma ({lanterns})");
            assert!(plan.chests.len() >= 6, "seed {base}: poucos baús");
            assert_eq!(count(&plan, CHEST), plan.chests.len());
            assert_eq!(count(&plan, MAGMA_CUBE_SPAWNER), 1, "seed {base}: gerador");
            let piglins = plan.guards.iter().filter(|(_, brute)| !brute).count();
            let brutes = plan.guards.iter().filter(|(_, brute)| *brute).count();
            assert!(piglins >= 8, "seed {base}: poucos piglins ({piglins})");
            assert_eq!(brutes, 2, "seed {base}: brutos");
            // Custo limitado e tudo dentro do raio.
            assert!(plan.placements.len() < 12_000, "seed {base}: plano grande demais");
            for (p, _) in &plan.placements {
                assert!((p.x - plan.center.x).abs() <= RADIUS);
                assert!((p.z - plan.center.z).abs() <= RADIUS);
                assert!((100..=170).contains(&p.y), "seed {base}: y fora da faixa {p:?}");
            }
        }
    }

    #[test]
    fn relatorio_numeros_seed42() {
        for base in [42u64, 1, 20261223] {
            let (region, plan) = nearest_bastion(base);
            eprintln!(
                "BASTIAO seed_base={base} regiao={region:?} variante={} rot={} centro=({},{},{}) placements={} tijolos={} lascados={} basalto={} pedra_negra={} ouro={} lanternas={} baus={} (tesouro {}) gerador={:?} guardas={} piglins + {} brutos",
                plan.variant.name(), plan.rot,
                plan.center.x, plan.center.y, plan.center.z,
                plan.placements.len(),
                count(&plan, POLISHED_BLACKSTONE_BRICKS),
                count(&plan, CRACKED_POLISHED_BLACKSTONE_BRICKS),
                count(&plan, BASALT), count(&plan, BLACKSTONE),
                count(&plan, GOLD_BLOCK),
                count(&plan, SOUL_LANTERN) + count(&plan, SOUL_LANTERN_HANGING),
                plan.chests.len(),
                plan.chests.iter().filter(|(_, t)| *t).count(),
                plan.spawner,
                plan.guards.iter().filter(|(_, b)| !b).count(),
                plan.guards.iter().filter(|(_, b)| *b).count(),
            );
            eprintln!("BASTIAO-BAUS seed_base={base} {:?}", plan.chests);
            eprintln!("BASTIAO-GUARDAS seed_base={base} {:?}", plan.guards);
        }
        // As quatro variantes existem varrendo seeds/regiões.
        let mut seen = [false; 4];
        for base in 0..30u64 {
            let seed = infernal_seed(base);
            for rz in -2..=2 {
                for rx in -2..=2 {
                    if let Some(plan) = bastion_plan(seed, (rx, rz)) {
                        seen[plan.variant as usize] = true;
                    }
                }
            }
        }
        assert!(seen.iter().all(|s| *s), "variantes faltando: {seen:?}");
    }

    #[test]
    fn plano_deterministico_por_seed() {
        let seed = infernal_seed(42);
        let (region, a) = nearest_bastion(42);
        let b = bastion_plan(seed, region).unwrap();
        assert_eq!(a.placements, b.placements);
        assert_eq!(a.chests, b.chests);
        assert_eq!(a.guards, b.guards);
        assert_eq!(a.spawner, b.spawner);
        assert_eq!(a.center, b.center);
    }

    fn world_with_bastion(base: u64) -> (World, BastionPlan) {
        let seed = infernal_seed(base);
        let (_, plan) = nearest_bastion(base);
        let mut world = World::new_dimension(base, Dimension::Infernal);
        let cpos = ChunkPos::from_world(plan.center.x, plan.center.z);
        let mut chunks = Vec::new();
        for dz in -3..=3 {
            for dx in -3..=3 {
                chunks.push(crate::generation::generate_infernal_chunk(
                    seed,
                    ChunkPos::new(cpos.x + dx, cpos.z + dz),
                ));
            }
        }
        world.insert_chunks_batch(chunks);
        (world, plan)
    }

    #[test]
    fn geracao_infernal_carimba_bastiao_no_chunk() {
        // Antes desta frente: 0 ocorrências. Agora os chunks do
        // centro gerados pelo caminho normal trazem a estrutura.
        let base = 42u64;
        let seed = infernal_seed(base);
        let (_, plan) = nearest_bastion(base);
        let mut found = HashMap::new();
        let cpos = ChunkPos::from_world(plan.center.x, plan.center.z);
        for dz in -3..=3 {
            for dx in -3..=3 {
                let chunk: Chunk = crate::generation::generate_infernal_chunk(
                    seed,
                    ChunkPos::new(cpos.x + dx, cpos.z + dz),
                );
                for lz in 0..16 {
                    for lx in 0..16 {
                        for y in 0..256 {
                            *found.entry(chunk.get(lx, y, lz)).or_insert(0usize) += 1;
                        }
                    }
                }
            }
        }
        assert!(found.get(&POLISHED_BLACKSTONE_BRICKS).copied().unwrap_or(0) > 400);
        assert!(found.get(&BASALT).copied().unwrap_or(0) > 50);
        assert!(found.get(&GOLD_BLOCK).copied().unwrap_or(0) >= 4);
        assert!(found.get(&SOUL_LANTERN).copied().unwrap_or(0) >= 5);
        assert!(found.get(&CHEST).copied().unwrap_or(0) >= 4);
        assert_eq!(found.get(&MAGMA_CUBE_SPAWNER).copied().unwrap_or(0), 1);
        // Determinismo do chunk inteiro (mesma seed+posição).
        let a = crate::generation::generate_infernal_chunk(seed, cpos);
        let b = crate::generation::generate_infernal_chunk(seed, cpos);
        for lz in 0..16 {
            for lx in 0..16 {
                for y in 0..256 {
                    assert_eq!(a.get(lx, y, lz), b.get(lx, y, lz));
                }
            }
        }
    }

    #[test]
    fn saque_do_bastiao_nao_vazio_e_deterministico() {
        let registry = ItemRegistry::new();
        let seed = infernal_seed(7);
        let (_, plan) = nearest_bastion(7);
        for &(chest, treasure) in &plan.chests {
            let loot = chest_loot(seed, chest, treasure, &registry);
            assert!(!loot.is_empty(), "baú {chest:?} vazio");
            assert!(loot.iter().all(|s| s.count > 0));
            let again = chest_loot(seed, chest, treasure, &registry);
            assert_eq!(
                loot.iter().map(|s| (s.item, s.count)).collect::<Vec<_>>(),
                again.iter().map(|s| (s.item, s.count)).collect::<Vec<_>>()
            );
            eprintln!(
                "BASTIAO-LOOT bau={chest:?} tesouro={treasure} itens={:?}",
                loot.iter().map(|s| (s.item.0, s.count)).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn ativacao_entrega_saque_uma_vez() {
        let base = 42u64;
        let seed = infernal_seed(base);
        let (world, plan) = world_with_bastion(base);
        let (chest, _) = plan.chests[0];
        assert_eq!(world.get_block(chest), CHEST);
        let registry = ItemRegistry::new();
        let mut chests: HashMap<IVec3, ChestState> = HashMap::new();
        let mut state = StructureState::default();
        let delivered = activate_bastions(
            seed,
            &world,
            &mut chests,
            &mut state,
            &registry,
            plan.center.x as f32,
            plan.center.z as f32,
            |_| {},
        );
        assert!(delivered >= 4, "entregou só {delivered}");
        for &(pos, _) in &plan.chests {
            if let Some(entry) = chests.get(&pos) {
                assert!(entry.slots.iter().any(|s| s.is_some()), "baú {pos:?} vazio");
            }
        }
        let again = activate_bastions(
            seed,
            &world,
            &mut chests,
            &mut state,
            &registry,
            plan.center.x as f32,
            plan.center.z as f32,
            |_| {},
        );
        assert_eq!(again, 0);
    }

    #[test]
    fn guardas_e_gerador_de_magma_nascem_perto_do_jogador() {
        let base = 42u64;
        let (world, plan) = world_with_bastion(base);
        assert_eq!(world.get_block(plan.spawner), MAGMA_CUBE_SPAWNER);
        let player = crate::math::Vec3::new(
            plan.center.x as f32 + 0.5,
            plan.center.y as f32 + 1.0,
            plan.center.z as f32 + 0.5,
        );
        let mut spawner = crate::mobs::Spawner::new(world.seed);
        let mut mobs: Vec<crate::mobs::Mob> = Vec::new();
        // O spawner tenta a cada 2s de dt acumulado; simula ~3 min.
        for _ in 0..90 {
            if let Some(mob) = spawner.tick_difficulty(&world, &mobs, player, 0.0, 2.0, 12) {
                mobs.push(mob);
            }
        }
        let piglins = mobs.iter().filter(|m| m.kind == crate::mobs::MobKind::Piglin).count();
        let brutes = mobs.iter().filter(|m| m.kind == crate::mobs::MobKind::PiglinBrute).count();
        let magma = mobs.iter().filter(|m| m.kind == crate::mobs::MobKind::MagmaCube).count();
        eprintln!(
            "BASTIAO-SPAWN piglins={piglins} brutos={brutes} magma={magma} total={} kinds={:?}",
            mobs.len(),
            mobs.iter().map(|m| m.kind).collect::<Vec<_>>()
        );
        assert!(piglins >= 3, "poucos piglins guardando: {piglins}");
        assert!(brutes >= 1, "nenhum bruto guardando");
        assert!(magma >= 1, "gerador não gerou cubo de magma");
        // Guardas nascem nos postos (perto do centro), não no vazio.
        for mob in &mobs {
            if mob.kind.is_piglin() {
                let dx = mob.pos.x - plan.center.x as f32;
                let dz = mob.pos.z - plan.center.z as f32;
                assert!(dx * dx + dz * dz < 40.0 * 40.0, "guarda longe: {:?}", mob.pos);
            }
        }
    }

    #[test]
    fn blocos_novos_registrados() {
        let registry = BlockRegistry::new();
        assert!(registry.len() > LAST.0 as usize);
        for id in [
            BLACKSTONE,
            POLISHED_BLACKSTONE,
            POLISHED_BLACKSTONE_BRICKS,
            CRACKED_POLISHED_BLACKSTONE_BRICKS,
            CHISELED_POLISHED_BLACKSTONE,
            BASALT,
            GILDED_BLACKSTONE,
            MAGMA_CUBE_SPAWNER,
        ] {
            let def = registry.get(id);
            assert!(def.solid && def.opaque, "{id:?} deveria ser cubo sólido");
            assert!(crate::block::is_full_cube(id), "{id:?} cubo cheio");
        }
        let lantern = registry.get(SOUL_LANTERN);
        assert_eq!(lantern.emission, 10, "lanterna de alma emite 10");
        assert!(crate::block::is_lantern(SOUL_LANTERN));
        assert!(crate::block::is_lantern(SOUL_LANTERN_HANGING));
        assert!(!crate::block::is_full_cube(SOUL_LANTERN));
        // Itens colocáveis registrados.
        let items = ItemRegistry::new();
        for block in [BLACKSTONE, POLISHED_BLACKSTONE_BRICKS, BASALT, SOUL_LANTERN] {
            assert!(items.item_for_block(block).is_some(), "{block:?} sem item");
        }
    }
}
