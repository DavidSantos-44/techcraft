//! Progressão final contida (lógica pura, sem janela/GPU): fortaleza
//! subterrânea determinística com portal final de 12 olhos, fortaleza
//! infernal pequena com blaze, ilha final com pilares/cristais e chefe
//! dragão do vazio orientado a dados.
//!
//! Modelo clássico, nomes/texturas/estruturas próprios: olho do vazio
//! (pérola do enderman + pó de blaze) localiza a fortaleza e encaixa na
//! moldura; a dimensão final é uma ilha sobre o vazio, sem dia/noite,
//! com cristais que curam o chefe; matar o dragão abre o portal de
//! saída e deixa um ovo decorativo. Nada aqui copia código ou asset de
//! outro jogo/mod — só as mecânicas gerais do gênero.

use crate::block::{
    is_final_frame, BlockId, AIR, BLAZE_SPAWNER, CHEST, CHORUS_FLOWER, CHORUS_STEM,
    DRAGON_EGG, FINAL_FRAME, FINAL_FRAME_EYE, FINAL_PORTAL, GLOWSTONE,
    INFERNAL_BRICKS, LAVA, NETHER_WART_1, NETHER_WART_2, NETHER_WART_3, OBSIDIAN,
    SOUL_SAND, STONE_BRICKS, VOID_STONE,
};
use std::collections::{HashMap, HashSet};

use crate::chunk::ChunkPos;
use crate::item::{
    ItemRegistry, ItemStack, ITEM_CHORUS_FRUIT, ITEM_DIAMOND, ITEM_ELYTRA, ITEM_FIREWORK_ROCKET,
};
use crate::math::{Aabb, IVec3, Vec3};
use crate::storage::ChestState;
use crate::world::World;

/// Raio aproximado da ilha central da dimensão final.
pub const FINAL_ISLAND_RADIUS: i32 = 56;
/// Altura típica do topo da ilha central.
pub const FINAL_ISLAND_TOP_Y: i32 = 160;
/// Chegada na dimensão final: plataforma de obsidiana na borda leste
/// da ilha (ligada por ponte de pedra do vazio à ilha).
pub const FINAL_ARRIVAL: Vec3 = Vec3::new(48.5, 161.0, 0.5);
// Limites em coordenadas internas, relativos à mesma cota usada pela geração.
// A ilha oscila até +2 blocos; a folga cobre o bloco e a meia-altura do corpo.
const DRAGON_MIN_FLIGHT_Y: f32 = FINAL_ISLAND_TOP_Y as f32 + 5.0;
const DRAGON_ORBIT_Y: f32 = FINAL_ISLAND_TOP_Y as f32 + 24.0;
const DRAGON_MAX_FLIGHT_Y: f32 = FINAL_ISLAND_TOP_Y as f32 + 40.0;

/// Vida do chefe (clássico: 200).
pub const DRAGON_MAX_HEALTH: f32 = 200.0;
const DRAGON_PERCH: Vec3 = Vec3::new(0.5, DRAGON_MIN_FLIGHT_Y, 0.5);
/// XP total da primeira morte do chefe (chuva de orbes).
pub const DRAGON_XP: u32 = 12_000;
/// Número de pilares/cristais ao redor da ilha central.
pub const CRYSTAL_COUNT: usize = 10;

fn splitmix(mut h: u64) -> u64 {
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

fn hash_seed(seed: u64, salt: u64, index: u64) -> u64 {
    splitmix(seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ index.wrapping_mul(0xD1B5_4A32_D192_ED03))
}

/// Seleção triangular Java 1.21.1. Nunca confunde chunk ausente com ar.
pub(crate) fn dragon_egg_destination(
    world: &World, origin: IVec3, nonce: u64, active: impl Fn(ChunkPos) -> bool
) -> Option<IVec3> {
    if !world.is_resident(origin) || world.get_block(origin) != DRAGON_EGG {
        return None;
    }
    let seed = hash_seed(world.seed, nonce, origin.x as u64)
        ^ hash_seed(origin.y as u64, 0xD2A6, origin.z as u64);
    (0..1_000).find_map(|attempt| {
        let h = hash_seed(seed, 0x83E6_0043, attempt);
        let delta = |shift: u32, mask: u64| ((h >> shift) & mask) as i32;
        let p = IVec3::new(
            origin.x.checked_add(delta(0,15)-delta(4,15))?,
            origin.y.checked_add(delta(8,7)-delta(11,7))?,
            origin.z.checked_add(delta(14,15)-delta(18,15))?,
        );
        (p.x.abs_diff(0) <= 29_999_983 && p.z.abs_diff(0) <= 29_999_983
            && world.is_resident(p)
            && active(ChunkPos::from_world(p.x,p.z))
            && world.get_block(p) == AIR).then_some(p)
    })
}

fn angle_for(seed: u64, salt: u64, index: u64) -> f32 {
    (hash_seed(seed, salt, index) % 6283) as f32 / 1000.0
}

// ---- fortaleza subterrânea (dimensão principal) ----

/// Centros das 3 fortalezas legadas da seed base: anéis raros a ~720/840/960
/// blocos da origem, ângulo determinístico por seed. Y é o piso da sala
/// do portal (bem abaixo da superfície: o olho/F3 apontam o XZ e o
/// jogador cava para baixo).
pub fn stronghold_centers(base_seed: u64) -> [IVec3; 3] {
    let mut out = [IVec3::new(0, 44, 0); 3];
    for (i, radius) in [720.0f32, 840.0, 960.0].into_iter().enumerate() {
        let angle = angle_for(base_seed, 0x5700_6001, i as u64)
            + i as f32 * std::f32::consts::TAU / 3.0;
        out[i] = IVec3::new(
            (angle.cos() * radius).round() as i32,
            44,
            (angle.sin() * radius).round() as i32,
        );
    }
    out
}

pub mod fortaleza;

/// Fortaleza mais perto de uma posição (centro, distância horizontal).
pub fn nearest_stronghold(base_seed: u64, pos: Vec3) -> (IVec3, f32) {
    fortaleza::centros(base_seed)
        .into_iter()
        .map(|c| {
            let dx = c.x as f32 + 0.5 - pos.x;
            let dz = c.z as f32 + 0.5 - pos.z;
            (c, (dx * dx + dz * dz).sqrt())
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("sempre há fortalezas")
}

/// Posições da moldura do portal final ao redor do centro (anel 5×5
/// sem cantos = 12 molduras), na altura `y`.
pub fn final_frame_positions(center: IVec3) -> [IVec3; 12] {
    let y = center.y + 2;
    let mut out = [center; 12];
    let mut i = 0;
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let ring = dx.abs() == 2 || dz.abs() == 2;
            let corner = dx.abs() == 2 && dz.abs() == 2;
            if ring && !corner {
                out[i] = IVec3::new(center.x + dx, y, center.z + dz);
                i += 1;
            }
        }
    }
    out
}

/// Células internas 3×3 do portal final (onde o jogador entra).
pub fn final_portal_cells(center: IVec3) -> [IVec3; 9] {
    let y = center.y + 2;
    let mut out = [center; 9];
    let mut i = 0;
    for dz in -1..=1i32 {
        for dx in -1..=1i32 {
            out[i] = IVec3::new(center.x + dx, y, center.z + dz);
            i += 1;
        }
    }
    out
}

/// Quantos olhos já vêm encaixados numa fortaleza (1..=4, por seed) e
/// em quais molduras: o resto o jogador crafta (progressão clássica).
pub fn stronghold_prefilled_eyes(base_seed: u64, center: IVec3) -> Vec<IVec3> {
    let frames = final_frame_positions(center);
    let count = 1 + (hash_seed(base_seed, 0xE7E5, center.x as u64 ^ (center.z as u64) << 21) % 4) as usize;
    let mut order: Vec<usize> = (0..12).collect();
    // Embaralha deterministicamente (Fisher-Yates com hash da seed).
    for i in (1..12).rev() {
        let j = (hash_seed(base_seed, 0xE7E6, i as u64) % (i as u64 + 1)) as usize;
        order.swap(i, j);
    }
    order.into_iter().take(count).map(|i| frames[i]).collect()
}

/// Carimbo determinístico da fortaleza em coordenadas de mundo:
/// sala do portal (15×7×15 de tijolos de pedra), plataforma elevada
/// com lava embaixo do portal e quatro alas interligadas. A geração filtra só a parte que cai no chunk novo.
pub fn stronghold_placements(base_seed: u64, center: IVec3) -> Vec<(IVec3, BlockId)> {
    let mut out: Vec<(IVec3, BlockId)> = Vec::new();
    let mut put = |x: i32, y: i32, z: i32, id: BlockId| {
        out.push((IVec3::new(center.x + x, center.y + y, center.z + z), id));
    };
    // Sala principal: casca de tijolos, interior livre.
    for dz in -7..=7i32 {
        for dx in -7..=7i32 {
            for dy in 0..=6i32 {
                let shell = dx.abs() == 7 || dz.abs() == 7 || dy == 0 || dy == 6;
                put(dx, dy, dz, if shell { STONE_BRICKS } else { AIR });
            }
        }
    }
    // Os corredores reabrem os quatro vãos na casca.
    fortaleza::ampliar(base_seed,center,&mut out);
    let mut put = |x,y,z,id|out.push((center+IVec3::new(x,y,z),id));
    // Plataforma do portal: lava embaixo do centro, degrau de tijolos
    // ao redor e a moldura de 12 (algumas já com olho).
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            if dx.abs() <= 1 && dz.abs() <= 1 {
                put(dx, 0, dz, LAVA);
                put(dx, 1, dz, AIR);
            } else if !(dx.abs() == 2 && dz.abs() == 2) {
                put(dx, 1, dz, STONE_BRICKS);
            }
        }
    }
    let prefilled = stronghold_prefilled_eyes(base_seed, center);
    for frame in final_frame_positions(center) {
        let id = if prefilled.contains(&frame) { FINAL_FRAME_EYE } else { FINAL_FRAME };
        put(frame.x - center.x, frame.y - center.y, frame.z - center.z, id);
    }
    // Tochas de pedra luminosa nos cantos da sala.
    for (x, z) in [(-6, -6), (6, -6), (-6, 6), (6, 6)] {
        put(x, 4, z, GLOWSTONE);
    }
    #[cfg(feature="qa-masmorra")]
    {
        let (gerador,infestadas)=fortaleza::pontos_peixe_prata(center);
        put(gerador.x-center.x,gerador.y-center.y,gerador.z-center.z,crate::masmorra::GERADOR);
        for p in infestadas{
            put(p.x-center.x,p.y-center.y,p.z-center.z,crate::masmorra::infestada(2));
        }
    }
    out
}

/// União exata das caixas das peças geradas por stronghold_placements,
/// em coordenadas de bloco internas. Não é um quadrado aproximado em
/// torno do centro; corredores/nichos/andares de fora não contam.
/// O teste de cobertura compara todos os voxels com a geração real.
pub(crate) fn stronghold_piece_contains(center:IVec3,pos:IVec3)->bool{
    let dx=(i64::from(pos.x)-i64::from(center.x)).abs();
    let dz=(i64::from(pos.z)-i64::from(center.z)).abs();
    let dy=i64::from(pos.y)-i64::from(center.y);
    ((0..=6).contains(&dy)&&dx<=7&&dz<=7) ||
        fortaleza::contem(i64::from(pos.x)-i64::from(center.x),dy,i64::from(pos.z)-i64::from(center.z))
}

/// A caixa da fortaleza cruza este chunk? (pré-checagem barata da
/// geração: centro ±28 blocos).
pub fn stronghold_intersects_chunk(center: IVec3, chunk_origin: (i32, i32)) -> bool {
    let (ox, oz) = chunk_origin;
    let r=fortaleza::RAIO;
    center.x+r>=ox && center.x-r<ox+16 && center.z+r>=oz && center.z-r<oz+16
}

/// Centro do portal a partir de uma moldura clicada, se o anel ao
/// redor tiver molduras de verdade (pelo menos 8 das 12).
pub fn final_portal_center(world: &World, frame_pos: IVec3) -> Option<IVec3> {
    if !is_final_frame(world.get_block(frame_pos)) {
        return None;
    }
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let center = IVec3::new(frame_pos.x - dx, frame_pos.y - 2, frame_pos.z - dz);
            let frames = final_frame_positions(center);
            if !frames.contains(&frame_pos) {
                continue;
            }
            let present = frames.iter().filter(|p| is_final_frame(world.get_block(**p))).count();
            if present >= 8 {
                return Some(center);
            }
        }
    }
    None
}

/// Quantos olhos estão encaixados no anel deste centro (0..=12).
pub fn final_portal_eye_count(world: &World, center: IVec3) -> usize {
    final_frame_positions(center)
        .iter()
        .filter(|p| world.get_block(**p) == FINAL_FRAME_EYE)
        .count()
}

/// Resultado de encaixar um olho na moldura.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InsertEyeOutcome {
    pub eyes: usize,
    pub activated: bool,
}

/// Encaixa um olho numa moldura vazia; com os 12, o interior 3×3 vira
/// portal final ativo. None se a célula não é moldura vazia de um anel.
pub fn insert_eye(world: &mut World, frame_pos: IVec3) -> Option<InsertEyeOutcome> {
    if world.get_block(frame_pos) != FINAL_FRAME {
        return None;
    }
    let center = final_portal_center(world, frame_pos)?;
    world.set_block(frame_pos, FINAL_FRAME_EYE);
    let eyes = final_portal_eye_count(world, center);
    let activated = eyes >= 12;
    if activated {
        for cell in final_portal_cells(center) {
            world.set_block_quiet(cell, FINAL_PORTAL);
        }
        world.relight_area(crate::chunk::ChunkPos::from_world(center.x, center.z));
    }
    Some(InsertEyeOutcome { eyes, activated })
}

/// O jogador está dentro do portal final (pés ou cabeça na lâmina)?
pub fn player_in_final_portal(world: &World, pos: Vec3) -> bool {
    let feet = pos.block_pos();
    let head = (pos + Vec3::new(0.0, 1.0, 0.0)).block_pos();
    world.get_block(feet) == FINAL_PORTAL || world.get_block(head) == FINAL_PORTAL
}

/// Dica de localização para F3/olho: direção cardeal + distância.
pub fn locator_hint(from: Vec3, target: IVec3) -> String {
    let dx = target.x as f32 + 0.5 - from.x;
    let dz = target.z as f32 + 0.5 - from.z;
    let dist = (dx * dx + dz * dz).sqrt();
    let dir = if dist < 8.0 {
        if from.y > target.y as f32 + 6. {"AQUI - CAVE PARA BAIXO"} else if from.y < target.y as f32 {"AQUI - SUBA"} else {"AQUI - PROCURE A MOLDURA"}
    } else {
        // 8 rumos: norte = -Z, leste = +X (convenção do jogo).
        let angle = dz.atan2(dx);
        let octant = ((angle / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
        ["LESTE", "SUDESTE", "SUL", "SUDOESTE", "OESTE", "NOROESTE", "NORTE", "NORDESTE"][octant as usize]
    };
    format!("{dir} DIST {dist:.0} X {} Z {} Y {}", target.x, target.z, target.y + 2 - 64)
}

// ---- fortaleza infernal (blaze) ----

/// Centro da fortaleza infernal da seed derivada da dimensão: anel a
/// ~112 blocos da origem da infernal (perto o bastante para achar com
/// F3/olho, longe o bastante para ser viagem).
pub fn infernal_fortress_center(infernal_seed: u64) -> IVec3 {
    let angle = angle_for(infernal_seed, 0xF027_1E55, 0);
    IVec3::new(
        (angle.cos() * 112.0).round() as i32,
        140,
        (angle.sin() * 112.0).round() as i32,
    )
}

/// Posições dos geradores de blaze da fortaleza infernal.
pub fn blaze_spawner_positions(center: IVec3) -> [IVec3; 2] {
    [
        IVec3::new(center.x - 12, center.y + 2, center.z),
        IVec3::new(center.x + 12, center.y + 2, center.z),
    ]
}

/// Carimbo da fortaleza infernal: plataforma de tijolos infernais com
/// parapeito, duas torres com gerador de blaze, ponte central, pilares
/// de apoio e pedra luminosa. Pequena de propósito (orçamento).
pub fn infernal_fortress_placements(center: IVec3) -> Vec<(IVec3, BlockId)> {
    let mut out: Vec<(IVec3, BlockId)> = Vec::new();
    let mut put = |x: i32, y: i32, z: i32, id: BlockId| {
        out.push((IVec3::new(center.x + x, center.y + y, center.z + z), id));
    };
    // Plataforma 31×17 e ar livre acima dela.
    for dz in -8..=8i32 {
        for dx in -15..=15i32 {
            put(dx, 0, dz, INFERNAL_BRICKS);
            for dy in 1..=5i32 {
                put(dx, dy, dz, AIR);
            }
            // Parapeito baixo nas bordas (não cair na lava à toa).
            if dx.abs() == 15 || dz.abs() == 8 {
                put(dx, 1, dz, INFERNAL_BRICKS);
            }
        }
    }
    // Pilares de apoio descendo da plataforma.
    for (x, z) in [(-14, -7), (14, -7), (-14, 7), (14, 7), (0, -7), (0, 7)] {
        for dy in -14..0i32 {
            put(x, dy, z, INFERNAL_BRICKS);
        }
    }
    // Torres nas pontas com o gerador de blaze dentro.
    for tower_x in [-12, 12] {
        for dz in -3..=3i32 {
            for dx in -3..=3i32 {
                for dy in 1..=8i32 {
                    let shell = dx.abs() == 3 || dz.abs() == 3 || dy == 8;
                    // Porta voltada para o centro da plataforma.
                    let door = dz == 0 && dx == if tower_x < 0 { 3 } else { -3 } && dy <= 3;
                    put(
                        tower_x + dx,
                        dy,
                        dz,
                        if shell && !door { INFERNAL_BRICKS } else { AIR },
                    );
                }
            }
        }
        put(tower_x, 2, 0, BLAZE_SPAWNER);
        put(tower_x, 7, 0, GLOWSTONE);
    }
    // Ponte/passarela central elevada e luzes.
    for dx in -9..=9i32 {
        put(dx, 4, 0, INFERNAL_BRICKS);
        if dx % 6 == 0 {
            put(dx, 5, 0, GLOWSTONE);
            for dy in 1..4i32 {
                put(dx, dy, 0, INFERNAL_BRICKS);
            }
        }
    }
    // Dois baús de saque no meio (o saque entra uma vez só, ver
    // fortalezas.rs) e canteiros de verruga infernal em areia de
    // almas dos dois lados, em estágios variados para colher e
    // replantar como no clássico.
    put(0, 1, 5, CHEST);
    put(0, 1, -5, CHEST);
    for side in [6, -6] {
        for (i, dx) in (-3..=3i32).enumerate() {
            put(dx, 0, side, SOUL_SAND);
            let wart = [NETHER_WART_3, NETHER_WART_2, NETHER_WART_3, NETHER_WART_1,
                NETHER_WART_3, NETHER_WART_2, NETHER_WART_3][i];
            put(dx, 1, side, wart);
        }
    }
    out
}

pub fn fortress_intersects_chunk(center: IVec3, chunk_origin: (i32, i32)) -> bool {
    let (ox, oz) = chunk_origin;
    center.x + 16 >= ox && center.x - 16 < ox + 16 && center.z + 9 >= oz && center.z - 9 < oz + 16
}

// ---- ilha final: pilares, cristais, ilhas externas, saída ----

/// Pilares de obsidiana da ilha central: (x, z, topo_y) determinísticos
/// em anel, alturas variadas como no clássico.
pub fn crystal_pillars() -> [(i32, i32, i32); CRYSTAL_COUNT] {
    let mut out = [(0, 0, 0); CRYSTAL_COUNT];
    for i in 0..CRYSTAL_COUNT {
        let angle = i as f32 * std::f32::consts::TAU / CRYSTAL_COUNT as f32 + 0.31;
        let radius = 28.0 + (i % 4) as f32 * 4.0;
        let top = 178 + ((i * 7) % 5) as i32 * 4;
        out[i] = (
            (angle.cos() * radius).round() as i32,
            (angle.sin() * radius).round() as i32,
            top,
        );
    }
    out
}

/// Posição do cristal sobre cada pilar.
pub fn crystal_positions() -> [IVec3; CRYSTAL_COUNT] {
    crystal_pillars().map(|(x, z, top)| IVec3::new(x, top + 1, z))
}

/// Um vínculo ativo por dragão. A busca usa caixa expandida; a escolha,
/// dentre os cristais elegíveis e carregados, usa distância ao quadrado.
#[derive(Clone, Copy, Debug, Default)]
pub struct CrystalLink {
    linked: Option<usize>,
    ticks: u64,
    elapsed: f32,
}

impl CrystalLink {
    pub fn linked(self) -> Option<usize> { self.linked }

    fn alive(mask: u16, index: usize) -> bool {
        index < CRYSTAL_COUNT && (mask & (1 << index)) != 0
    }

    fn one_tick(
        &mut self, boss: &DragonBoss, mask: u16, rescan: bool,
        mut resident_crystal: impl FnMut(IVec3) -> bool,
    ) -> usize {
        self.ticks = self.ticks.wrapping_add(1);
        if let Some(index) = self.linked {
            if !Self::alive(mask, index) {
                self.linked = None;
            }
        }
        // Um vínculo escolhido neste tick só começa a curar no próximo
        // pulso: a aplicação vem antes da busca.
        let heal = usize::from(self.linked.is_some() && self.ticks % 10 == 0);
        if rescan {
            let pad = Vec3::new(32.0, 32.0, 32.0);
            let body = boss.aabb();
            let range = Aabb { min: body.min - pad, max: body.max + pad };
            let mut nearest = f32::INFINITY;
            self.linked = None;
            for (index, pos) in crystal_positions().into_iter().enumerate() {
                if !Self::alive(mask, index) { continue; }
                let center = Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5);
                let crystal = Aabb { min: center - Vec3::new(1.0, 0.0, 1.0),
                    max: center + Vec3::new(1.0, 2.0, 1.0) };
                let delta = center - boss.pos;
                let distance = delta.dot(delta);
                if distance < nearest && range.intersects(crystal) && resident_crystal(pos) {
                    nearest = distance;
                    self.linked = Some(index);
                }
            }
        }
        heal
    }

    pub fn advance(
        &mut self, boss: &DragonBoss, mask: u16, seed: u64, dt: f32,
        mut resident_crystal: impl FnMut(IVec3) -> bool,
    ) -> usize {
        self.elapsed += dt.clamp(0.0, 0.05);
        if self.elapsed < 0.05 { return 0; }
        self.elapsed -= 0.05;
        // Uma chance em dez por tick; sequência estável pela semente do End.
        let rescan = hash_seed(seed, 0xC7A5_7A1, self.ticks) % 10 == 0;
        self.one_tick(boss, mask, rescan, &mut resident_crystal)
    }

    pub fn sever(&mut self, index: usize) -> bool {
        if self.linked != Some(index) { return false; }
        self.linked = None;
        true
    }
}

/// Índice do cristal nesta posição, se for um dos 10 da ilha.
pub fn crystal_index_at(pos: IVec3) -> Option<usize> {
    crystal_positions().iter().position(|p| *p == pos)
}

/// Ilhas externas simples: (centro_x, centro_z, topo_y, raio).
/// Determinísticas por seed da dimensão final; coro nasce nelas.
pub fn outer_islands(final_seed: u64) -> [(i32, i32, i32, i32); 8] {
    let mut out = [(0, 0, 0, 0); 8];
    for i in 0..8 {
        let angle = angle_for(final_seed, 0x0A7E_15A0, i as u64)
            + i as f32 * std::f32::consts::TAU / 8.0;
        let radius = 150.0 + (hash_seed(final_seed, 0x0A7E_15A1, i as u64) % 80) as f32;
        let top = 154 + (hash_seed(final_seed, 0x0A7E_15A2, i as u64) % 10) as i32;
        let island_radius = 16 + (hash_seed(final_seed, 0x0A7E_15A3, i as u64) % 14) as i32;
        out[i] = (
            (angle.cos() * radius).round() as i32,
            (angle.sin() * radius).round() as i32,
            top,
            island_radius,
        );
    }
    out
}


/// Primeiro par do mundo. O anel interno mantém o raio Java; o par
/// externo usa a geografia atual do TechCraft, sem deslocar ilhas/saves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndGatewayPair {
    pub inner: IVec3,
    pub outer: IVec3,
    pub inner_landing: IVec3,
    pub outer_landing: IVec3,
}

impl EndGatewayPair {
    pub fn for_seed(seed: u64) -> Self {
        let index = hash_seed(seed, 0xE0D6_A7E1, 0) % 20;
        let angle = std::f64::consts::TAU * index as f64 / 20.0;
        let radial = |r: f64| ((r * angle.cos()).floor() as i32, (r * angle.sin()).floor() as i32);
        let (x, z) = radial(96.0);
        let (ix, iz) = radial(43.0);
        let (cx, cz, top, _) = outer_islands(seed).into_iter()
            .max_by_key(|(cx, cz, _, _)| {
                let norm = f64::from(cx.pow(2) + cz.pow(2)).sqrt();
                (1_000_000.0 * (f64::from(*cx) * angle.cos() + f64::from(*cz) * angle.sin()) / norm) as i64
            }).expect("ilhas externas fixas");
        // Não toca no baú/chorus central. O ponto seguro é perto do
        // retorno, mas nunca dentro dele.
        let side = if cx >= 0 { 1 } else { -1 };
        Self {
            inner: IVec3::new(x, FINAL_ISLAND_TOP_Y + 11, z),
            outer: IVec3::new(cx + side * 7, top + 11, cz),
            inner_landing: IVec3::new(ix, FINAL_ISLAND_TOP_Y, iz),
            outer_landing: IVec3::new(cx + side * 10, top, cz),
        }
    }

    pub fn route(self, at: IVec3) -> Option<(IVec3, IVec3)> {
        if at == self.inner { Some((self.outer, self.outer_landing)) }
        else if at == self.outer { Some((self.inner, self.inner_landing)) }
        else { None }
    }
}

/// Estrutura 3×5×3. Nunca substitui construção, baú, ou terreno.
/// Só chamada no fim da luta, na reabertura de um End vencido ou
/// na primeira visita externa via pérola.
pub fn build_gateway(world: &mut World, at: IVec3) -> Option<Vec<IVec3>> {
    use crate::block::{BEDROCK, END_GATEWAY};
    use crate::chunk::ChunkPos;
    if world.dimension != crate::dimension::Dimension::Final {
        return None;
    }
    if world.get_block(at) == END_GATEWAY {
        return Some(Vec::new());
    }
    let mut cells = vec![(at, END_GATEWAY)];
    for dy in [-2, -1, 1, 2] {
        for (dx, dz) in [(0i32, 0i32), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            if dy == -2 || dy == 2 {
                if dx != 0 || dz != 0 { continue; }
            }
            cells.push((at + IVec3::new(dx, dy, dz), BEDROCK));
        }
    }
    let mut chunks = Vec::with_capacity(4);
    for (pos, _) in &cells {
        let chunk = ChunkPos::from_world(pos.x, pos.z);
        if !chunks.contains(&chunk) {
            world.ensure_chunk(chunk);
            chunks.push(chunk);
        }
    }
    if cells.iter().any(|&(p, id)| {
        let old = world.get_block(p);
        old != AIR && old != id
    }) {
        return None;
    }
    let changed: Vec<_> = cells.into_iter().filter_map(|(p, id)| {
        (world.set_block_quiet(p, id) != id).then_some(p)
    }).collect();
    if !changed.is_empty() {
        world.relight_positions(&chunks);
    }
    Some(changed)
}

/// A chegada precisa de piso completo e dois blocos livres. Checa o
/// estado residente real, inclusive edições do jogador; nunca escava.
pub fn gateway_landing(world: &mut World, anchor: IVec3) -> Option<Vec3> {
    use crate::chunk::ChunkPos;
    for r in 0i32..=5 {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dz.abs()) != r { continue; }
                let x = anchor.x + dx;
                let z = anchor.z + dz;
                world.ensure_chunk(ChunkPos::from_world(x, z));
                for y in (anchor.y - 8..=anchor.y + 5).rev() {
                    let floor = IVec3::new(x, y, z);
                    if world.get_block(floor) != VOID_STONE
                        || world.get_block(floor + IVec3::new(0, 1, 0)) != AIR
                        || world.get_block(floor + IVec3::new(0, 2, 0)) != AIR {
                        continue;
                    }
                    return Some(Vec3::new(x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5));
                }
            }
        }
    }
    None
}

/// Baú de cada ilha externa (fonte contida dos élitros, já que não
/// há navio/cidade do fim nesta fase): pedestal de pedra do vazio no
/// centro da ilha e baú em cima, em `topo + 3`. A geração carimba o
/// pedestal/baú; o saque entra uma vez só via `delivered` persistido.
pub fn outer_island_chest_positions(final_seed: u64) -> [IVec3; 8] {
    outer_islands(final_seed).map(|(cx, cz, top, _radius)| IVec3::new(cx, top + 3, cz))
}

/// Saque do baú da ilha externa: élitros garantidos (raros por serem
/// 1 por ilha, longe, sobre o vazio), foguetes para voltar voando,
/// fruta do coro e diamantes.
pub fn outer_island_chest_loot(registry: &ItemRegistry) -> Vec<ItemStack> {
    // Tabela vanilla da cidade do fim quando converteu inteira;
    // senão o saque próprio com élitros garantidos abaixo.
    if let Some(data) = crate::vanilla_data::global() {
        if let Some(loot) = data.chest_loot_roll(
            crate::vanilla_loot::ChestLootKind::OuterIsland,
            0xE17A_2026,
            registry,
        ) {
            return loot;
        }
    }
    vec![
        ItemStack::new(registry, ITEM_ELYTRA, 1),
        ItemStack::new(registry, ITEM_FIREWORK_ROCKET, 8),
        ItemStack::new(registry, ITEM_CHORUS_FRUIT, 4),
        ItemStack::new(registry, ITEM_DIAMOND, 2),
    ]
}

/// Entrega o saque dos baús de ilha externa perto do jogador, uma
/// única vez por baú. Baú quebrado antes de abrir marca entregue
/// (não reenche); chunk não carregado não marca.
pub fn activate_outer_island_chests(
    final_seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    delivered: &mut HashSet<IVec3>,
    registry: &ItemRegistry,
    player_pos: Vec3,
) -> usize {
    activate_outer_island_chests_with_chest_events(final_seed, world, chests, delivered, registry, player_pos, |_| {})
}

pub fn activate_outer_island_chests_with_chest_events(
    final_seed: u64,
    world: &World,
    chests: &mut HashMap<IVec3, ChestState>,
    delivered: &mut HashSet<IVec3>,
    registry: &ItemRegistry,
    player_pos: Vec3,
    mut chest_changed: impl FnMut(IVec3),
) -> usize {
    // A cena nova validou o navio antes de desabilitar a recompensa legada.
    // Saves normais e ECP1–4 mantêm exatamente o caminho de progressão anterior.
    if world.has_ship_only_progression() { return 0; }
    let mut delivered_now = 0;
    for pos in outer_island_chest_positions(final_seed) {
        if delivered.contains(&pos) {
            continue;
        }
        let center = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.5);
        if (center - player_pos).length() > 64.0 {
            continue;
        }
        if world.chunk(ChunkPos::from_world(pos.x, pos.z)).is_none() {
            continue;
        }
        delivered.insert(pos);
        if crate::block::is_chest(world.get_block(pos)) {
            let entry = chests.entry(pos).or_default();
            for (slot, stack) in entry.slots.iter_mut().zip(outer_island_chest_loot(registry)) {
                *slot = Some(stack);
            }
            delivered_now += 1;
            chest_changed(pos);
        }
    }
    delivered_now
}

/// Constrói o portal de saída + ovo no centro da ilha (morte do chefe):
/// anel de obsidiana, lâmina de portal ao redor do pilar central e ovo
/// decorativo no topo. Devolve as células mudadas para remesh.
pub fn build_exit_portal(world: &mut World) -> Vec<IVec3> {
    let mut changed = Vec::new();
    let base_y = FINAL_ISLAND_TOP_Y;
    for dz in -2..=2i32 {
        for dx in -2..=2i32 {
            let ring = dx.abs() == 2 || dz.abs() == 2;
            let pos = IVec3::new(dx, base_y, dz);
            world.set_block_quiet(pos, if ring { OBSIDIAN } else { VOID_STONE });
            changed.push(pos);
            // Limpa o ar acima do anel (menos o pilar central).
            for dy in 1..=6i32 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let above = IVec3::new(dx, base_y + dy, dz);
                if world.get_block(above) != AIR {
                    world.set_block_quiet(above, AIR);
                    changed.push(above);
                }
            }
            if dx.abs() <= 1 && dz.abs() <= 1 && !(dx == 0 && dz == 0) {
                let portal = IVec3::new(dx, base_y + 1, dz);
                world.set_block_quiet(portal, FINAL_PORTAL);
                changed.push(portal);
            }
        }
    }
    for dy in 1..=4i32 {
        let pos = IVec3::new(0, base_y + dy, 0);
        world.set_block_quiet(pos, OBSIDIAN);
        changed.push(pos);
    }
    let egg = IVec3::new(0, base_y + 5, 0);
    world.set_block_quiet(egg, DRAGON_EGG);
    changed.push(egg);
    world.relight_area(crate::chunk::ChunkPos::new(0, 0));
    changed
}

/// Orbes da primeira vitória, acima do terreno em volta da saída.
pub fn dragon_victory_orbs() -> Vec<crate::drops::XpOrb> {
    const SECTORS: u32 = 24;
    let y = FINAL_ISLAND_TOP_Y as f32 + 6.0;
    let mut result = Vec::new();
    for i in 0..SECTORS {
        let angle = i as f32 * std::f32::consts::TAU / SECTORS as f32;
        let pos = Vec3::new(angle.cos() * 6.0, y, angle.sin() * 6.0);
        result.extend(crate::drops::split_xp_orbs(DRAGON_XP / SECTORS, pos));
    }
    result
}

/// Planta de coro determinística numa coluna de ilha externa:
/// altura do caule (0 = nenhuma) a partir do hash da posição.
pub fn chorus_height(final_seed: u64, x: i32, z: i32) -> i32 {
    let h = hash_seed(final_seed ^ 0xC040_5001, x as u64, z as u64);
    if h % 37 == 0 {
        3 + (h % 4) as i32
    } else {
        0
    }
}

pub const CHORUS_BLOCKS: (BlockId, BlockId) = (CHORUS_STEM, CHORUS_FLOWER);

// ---- projéteis (blaze, dragão, olho, pérola) ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    BlazeFireball,
    DragonFireball,
    /// Olho jogado: voa para a fortaleza e cai como item.
    Eye,
    /// Pérola jogada: teleporta o jogador ao bater.
    Pearl,
    /// Ovo do jogador: arremesso sem dano.
    Egg,
    /// Bola de fogo do ghast infernal (maior e mais lenta).
    GhastFireball,
    /// Poção arremessável: quebra e aplica efeito em área.
    SplashPotion,
    /// Crânio explosivo do chefe wither (dano + murcha + explosão
    /// contida por dificuldade, aplicada pela casca).
    WitherSkull,
    /// Flecha virtual disparada pelo esqueleto; não é recuperável.
    SkeletonArrow,
    /// Flecha do jogador deste mundo singleplayer; nunca colide com o dono.
    PlayerArrow,
    /// Ambiental: disparada por dispensador, recuperável no mundo.
    DispenserArrow,
    /// Arremessáveis sem jogador-dono, compartilham solver de contato.
    DispenserEgg,
    DispenserSnowball,
    /// Tridente arremessado por afogado equipado (qa-tridente);
    /// nao e recuperavel, igual ao classico.
    #[cfg(feature="qa-tridente")]
    TridenteAfogado,
}

/// Origem congelada no disparo; não depende de o atacante continuar
/// carregado no mundo. O código de persistência não usa discriminantes Rust.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ProjectileOrigin {
    Unknown,
    Player,
    Mob { kind: crate::mobs::MobKind, id: u64 },
    Dispenser { pos: IVec3 },
    Dragon,
    Wither,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projectile {
    #[cfg(feature="qa-ordinary-plain-bow-room")] pub(crate) ordinary_plain_arrow:Option<OrdinaryPlainArrow>,
    #[cfg(feature="qa-ordinary-plain-bow-room")] pub(crate) ordinary_plain_pending:bool,
    #[cfg(feature="qa-skeleton-trap-arrows")] pub(crate) trap_arrow:Option<crate::horse::skeleton_arrow::TrapArrow>,
    #[cfg(feature="qa-skeleton-trap-player-bow")] pub(crate) player_gear_arrow:Option<crate::horse::player_gear_arrow::PlayerGearArrow>,
    #[cfg(feature="qa-skeleton-trap-embedded-arrow")] pub(crate) player_gear_ground:Option<crate::horse::embedded_arrow::EmbeddedArrow>,
    pub kind: ProjectileKind,
    pub origin: ProjectileOrigin,
    pub pos: Vec3,
    pub vel: Vec3,
    pub damage: f32,
    pub age: f32,
    pub lifetime: f32,
    /// Item da poção, só para `SplashPotion` (qual efeito aplicar).
    pub item: Option<crate::item::ItemId>,
    /// Pilha de recuperação não-padrão da flecha do dispensador.
    /// Não participa de dano, física ou decisão de colisão.
    pub(crate) arrow_pickup: Option<crate::item::ItemStack>,
    pub arrow_effect:Option<crate::tipped_arrow::ArrowEffect>,
    pub egg_roll: u64,
    pub recoverable: bool,
    /// A autoria criativa fica no disparo: alterar modo enquanto a
    /// flecha voa não converte munição nem recompensa.
    pub creative_owner: bool,
}

#[cfg(feature="qa-ordinary-plain-bow-room")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct OrdinaryPlainArrow {
    pub flight:crate::horse::player_gear_arrow::PlayerGearArrow,
    pub ground:Option<crate::horse::embedded_arrow::EmbeddedArrow>,
}

impl Projectile {
    pub fn new(kind: ProjectileKind, pos: Vec3, vel: Vec3, damage: f32) -> Self {
        let lifetime = match kind {
            ProjectileKind::Eye => 3.5,
            ProjectileKind::Pearl | ProjectileKind::SplashPotion | ProjectileKind::Egg | ProjectileKind::DispenserEgg | ProjectileKind::DispenserSnowball => 5.0,
            _ => 6.0,
        };
        Self { #[cfg(feature="qa-skeleton-trap-arrows")] trap_arrow:None,#[cfg(feature="qa-skeleton-trap-player-bow")] player_gear_arrow:None,#[cfg(feature="qa-skeleton-trap-embedded-arrow")] player_gear_ground:None,#[cfg(feature="qa-ordinary-plain-bow-room")] ordinary_plain_arrow:None,#[cfg(feature="qa-ordinary-plain-bow-room")] ordinary_plain_pending:false,kind, origin:ProjectileOrigin::Unknown, pos, vel, damage, age: 0.0, lifetime, item: None, arrow_pickup:None, arrow_effect:None, egg_roll: 0, recoverable: false, creative_owner:false }
    }

    pub fn with_origin(mut self,origin:ProjectileOrigin)->Self{self.origin=origin;self}

    /// Poção arremessável com o item que define o efeito.
    pub fn splash(pos: Vec3, vel: Vec3, item: crate::item::ItemId) -> Self {
        let mut p = Self::new(ProjectileKind::SplashPotion, pos, vel, 0.0);
        p.item = Some(item);
        p
    }

    /// Tridente do afogado: mira com compensacao de gravidade,
    /// dano classico de arremesso (8).
    #[cfg(feature="qa-tridente")]
    pub fn tridente_afogado(from: Vec3, target: Vec3) -> Self {
        let delta = target - from;
        let t = (delta.length() / 20.0).max(0.01);
        let vel = delta * (1.0 / t) + Vec3::new(0.0, 6.0 * t, 0.0);
        Self::new(ProjectileKind::TridenteAfogado, from, vel, crate::tridente::DANO_ARREMESSO)
    }

    pub fn skeleton_arrow(from: Vec3, target: Vec3) -> Self {
        let delta = target - from;
        let t = (delta.length() / 24.0).max(0.01);
        let vel = delta * (1.0 / t) + Vec3::new(0.0, 6.0 * t, 0.0);
        Self::new(ProjectileKind::SkeletonArrow, from, vel, 4.0)
    }

    /// Um escudo que já aceitou o impacto devolve a mesma flecha,
    /// fraca e não recuperável. A trajetória usa o sweep do jogador
    /// pois a vítima agora é dona do ricochete e não deve se acertar.
    pub fn deflect_skeleton_arrow(&mut self) -> bool {
        if self.kind != ProjectileKind::SkeletonArrow
            || ![self.vel.x, self.vel.y, self.vel.z].iter().all(|v| v.is_finite())
            || self.vel.dot(self.vel) <= 1e-8 {
            return false;
        }
        self.kind = ProjectileKind::PlayerArrow;
        #[cfg(feature="qa-skeleton-trap-arrows")] {self.trap_arrow=None;} // existing deflection conversion
        self.origin=ProjectileOrigin::Player;
        self.vel = self.vel * -0.10;
        self.damage = 1.0;
        self.recoverable = false;
        self.age = 0.0;
        self.lifetime = 1.0;
        true
    }

    pub(crate) fn gravity(self) -> f32 {
        match self.kind {
            ProjectileKind::Eye => -4.0,
            ProjectileKind::SkeletonArrow | ProjectileKind::PlayerArrow => -12.0,
            #[cfg(feature="qa-tridente")]
            ProjectileKind::TridenteAfogado => -12.0,
            ProjectileKind::DispenserArrow => -20.0,
            ProjectileKind::DispenserEgg | ProjectileKind::DispenserSnowball => -12.0,
            ProjectileKind::Pearl | ProjectileKind::SplashPotion | ProjectileKind::Egg => -18.0,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileEvent {
    Flying,
    HitBlock,
    HitPlayer,
    #[cfg(feature="experimental-jukebox-loot")]
    HitMob(usize),
    HitGateway(IVec3),
    HitItemFrame(crate::item_frame::ItemFrame),
    HitPainting(usize),
    Expired,
}

/// Witch-owned thrown potion only. Java ThrowableProjectile advances
/// position before applying drag (.99 air/.8 water) and potion gravity
/// .05 blocks/tick²; all movement is driven by 20 Hz ticks. The same
/// world shape and mob/player ray helpers as existing projectiles are used.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum WitchImpact{Flying,Expired,Block,Player,Mob(u64)}
pub fn step_witch_splash(p:&mut Projectile,world:&World,player:Option<Aabb>,mobs:&[crate::mobs::Mob],dt:f32)->WitchImpact{
    let owner=match p.origin{ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Witch,id}=>id,_=>return WitchImpact::Expired};
    step_thrown_potion(p,world,player,mobs,Some(owner),dt)
}
pub(crate) fn step_thrown_potion(p:&mut Projectile,world:&World,player:Option<Aabb>,mobs:&[crate::mobs::Mob],owner:Option<u64>,dt:f32)->WitchImpact{
    if p.kind!=ProjectileKind::SplashPotion||!dt.is_finite()||dt<=0.{return WitchImpact::Flying;}
    let before=(p.age*20.+0.0001).floor();
    p.age+=dt.min(0.05);
    if p.age>=p.lifetime{return WitchImpact::Expired;}
    if (p.age*20.+0.0001).floor()<=before{return WitchImpact::Flying;}
    let delta=p.vel*0.05;let length=delta.length();
    if length<=1e-6{p.vel.y-=1.;return WitchImpact::Flying;}
    let ray=delta*(1./length);
    let block=crate::raycast::raycast_collision(world,p.pos,ray,length);
    let mut impact=if block.is_some(){WitchImpact::Block}else{WitchImpact::Flying};
    let mut distance=block.map_or(length,|b|b.distance);
    if let Some(d)=player.and_then(|bb|ray_hit_aabb(bb,p.pos,ray,distance)){
        if d<distance{impact=WitchImpact::Player;distance=d;}
    }
    for m in mobs.iter().filter(|m|Some(m.id)!=owner&&m.health>0.&&m.health.is_finite()&&world.is_resident(m.pos.block_pos())){
        if let Some(d)=ray_hit_aabb(m.aabb(),p.pos,ray,distance){
            if d<distance{impact=WitchImpact::Mob(m.id);distance=d;}
        }
    }
    if impact!=WitchImpact::Flying{p.pos=p.pos+ray*distance;return impact;}
    let wet=crate::block::is_water(world.get_block(p.pos.block_pos()));
    p.pos=p.pos+delta;p.vel=p.vel*if wet{0.8}else{0.99};p.vel.y-=1.;
    WitchImpact::Flying
}

/// Avança um projétil um passo (colisão simples por célula sólida e
/// distância ao jogador). A casca aplica dano/drop/teleporte.
pub fn step_projectile(
    projectile: &mut Projectile,
    world: &World,
    player_pos: Vec3,
    player_targetable: bool,
    dt: f32,
) -> ProjectileEvent {
    step_projectile_inner(projectile,world,player_pos,player_targetable,&[],dt)
}
/// Same original flight and terminal collision calculation; the only
/// new targets are live resident mobs in a known mob-owned skeleton
/// arrow sweep. Unknown legacy shots are deliberately not attributed.
#[cfg(feature="experimental-jukebox-loot")]
pub fn step_projectile_skeleton_targets(projectile:&mut Projectile,world:&World,player_pos:Vec3,
    player_targetable:bool,mobs:&[crate::mobs::Mob],dt:f32)->ProjectileEvent{
    step_projectile_inner(projectile,world,player_pos,player_targetable,mobs,dt)
}
fn step_projectile_inner(projectile:&mut Projectile,world:&World,player_pos:Vec3,player_targetable:bool,mobs:&[crate::mobs::Mob],dt:f32)->ProjectileEvent{
    #[cfg(feature="qa-skeleton-trap-arrows")] if let Some(meta)=projectile.trap_arrow{
        let Ok(mut timer)=crate::native_world_clock::Clock::from_parts(0,0,meta.phase,false)else{return ProjectileEvent::Expired};
        let Ok(ticks)=timer.advance_completed_frame(dt.min(0.1))else{return ProjectileEvent::Expired};
        projectile.trap_arrow.as_mut().unwrap().phase=timer.remainder();
        for _ in 0..ticks{
            let event=step_projectile_core(projectile,world,player_pos,player_targetable,mobs,0.05);
            if event!=ProjectileEvent::Flying{
                #[cfg(feature="experimental-jukebox-loot")] let target=matches!(event,ProjectileEvent::HitPlayer|ProjectileEvent::HitMob(_));
                #[cfg(not(feature="experimental-jukebox-loot"))] let target=event==ProjectileEvent::HitPlayer;
                if target{projectile.damage=meta.impact_damage(projectile.vel.length());}
                return event;
            }
            let inertia=if crate::fluid::water_contains_point(world,projectile.pos){0.6_f32}else{0.99_f32};
            projectile.vel=projectile.vel*inertia;projectile.vel.y-=1.;
        }
        return ProjectileEvent::Flying;
    }
    step_projectile_core(projectile,world,player_pos,player_targetable,mobs,dt)
}
fn step_projectile_core(
    projectile:&mut Projectile,world:&World,player_pos:Vec3,player_targetable:bool,
    _mobs:&[crate::mobs::Mob],dt:f32
)->ProjectileEvent{
    if matches!(projectile.kind,ProjectileKind::PlayerArrow|ProjectileKind::DispenserArrow) {
        let result=if projectile.kind==ProjectileKind::DispenserArrow{
            let player=player_targetable.then(||Aabb{min:player_pos+Vec3::new(-0.30,0.,-0.30),max:player_pos+Vec3::new(0.30,1.8,0.30)});
            crate::bow::step_dispenser_arrow(projectile,world,&[],None,&[],&[],player,dt)
        }else{crate::bow::step_player_arrow(projectile,world,&[],dt)};
        return match result {
            crate::bow::ArrowEvent::Flying => ProjectileEvent::Flying,
            crate::bow::ArrowEvent::HitPlayer {..}=>ProjectileEvent::HitPlayer,
            crate::bow::ArrowEvent::HitItemFrame{frame} => ProjectileEvent::HitItemFrame(frame),
            crate::bow::ArrowEvent::HitPainting{index} => ProjectileEvent::HitPainting(index),
            crate::bow::ArrowEvent::HitBlock { .. } | crate::bow::ArrowEvent::HitCrystal { .. } => ProjectileEvent::HitBlock,
            _ => ProjectileEvent::Expired,
        };
    }
    if matches!(projectile.kind,ProjectileKind::DispenserEgg|ProjectileKind::DispenserSnowball){
        let player=player_targetable.then(||Aabb{min:player_pos+Vec3::new(-0.30,0.,-0.30),max:player_pos+Vec3::new(0.30,1.8,0.30)});
        use crate::dispenser::ThrownEvent;
        return match crate::dispenser::step_thrown(projectile,world,&[],player,dt){
            ThrownEvent::Flying=>ProjectileEvent::Flying,ThrownEvent::Block|ThrownEvent::Crystal(_)=>ProjectileEvent::HitBlock,
            ThrownEvent::Player=>ProjectileEvent::HitPlayer,ThrownEvent::Frame(frame)=>ProjectileEvent::HitItemFrame(frame),
            ThrownEvent::Painting(index)=>ProjectileEvent::HitPainting(index),
            _=>ProjectileEvent::Expired,
        };
    }
    let dt = dt.min(0.05);
    projectile.age += dt;
    if projectile.age >= projectile.lifetime {
        return ProjectileEvent::Expired;
    }
    #[cfg(not(feature="qa-skeleton-trap-arrows"))] {projectile.vel.y += projectile.gravity() * dt;}
    #[cfg(feature="qa-skeleton-trap-arrows")] if projectile.trap_arrow.is_none(){projectile.vel.y += projectile.gravity() * dt;}
    if projectile.kind == ProjectileKind::Pearl && world.dimension == crate::dimension::Dimension::Final {
        let delta = projectile.vel * dt;
        let dist = delta.length();
        if dist > 1e-6 {
            let dir = delta * (1.0 / dist);
            if let Some(hit) = crate::raycast::raycast_pearl(world, projectile.pos, dir, dist) {
                if hit.id == crate::block::END_GATEWAY {
                    if let Some((frame,distance))=world.projectile_hanging_hit(projectile.pos,dir,hit.distance)
                        .filter(|(_,d)|*d<hit.distance){
                        projectile.pos=projectile.pos+dir*distance;
                        return match frame {crate::painting::HangingTarget::Frame(f)=>ProjectileEvent::HitItemFrame(f),crate::painting::HangingTarget::Painting(i)=>ProjectileEvent::HitPainting(i)};
                    }
                    projectile.pos = projectile.pos + dir * hit.distance;
                    return ProjectileEvent::HitGateway(hit.block);
                }
            }
        }
    }
    // Flecha de esqueleto e tridente de afogado: mesmo varrido
    // (bloco/moldura/jogador), dano vem do projetil.
    #[cfg(feature="qa-tridente")]
    let varrido = projectile.kind == ProjectileKind::SkeletonArrow
        || projectile.kind == ProjectileKind::TridenteAfogado;
    #[cfg(not(feature="qa-tridente"))]
    let varrido = projectile.kind == ProjectileKind::SkeletonArrow;
    if varrido {
        let delta = projectile.vel * dt;
        let dist = delta.length();
        if dist <= 1e-6 {
            return ProjectileEvent::Flying;
        }
        let dir = delta * (1.0 / dist);
        let block = crate::raycast::raycast_solid(world, projectile.pos, dir, dist);
        let block_limit=block.map_or(dist,|b|b.distance);
        let frame=world.projectile_hanging_hit(projectile.pos,dir,block_limit)
            .filter(|(_,d)|block.is_none()||*d<block_limit);
        let limit=frame.map_or(block_limit,|(_,d)|d);
        let player_hit=if player_targetable{
            let target=Aabb{
                min:player_pos+Vec3::new(-0.30,0.,-0.30),
                max:player_pos+Vec3::new(0.30,1.8,0.30),
            };
            ray_hit_aabb(target,projectile.pos,dir,dist)
                .filter(|&hit|block.is_none()&&frame.is_none()||hit<limit)
        }else{None};
        #[cfg(feature="experimental-jukebox-loot")]
        if let ProjectileOrigin::Mob{id,..}=projectile.origin{
            let cutoff=player_hit.unwrap_or(limit);
            let terminal=player_hit.is_some()||block.is_some()||frame.is_some();
            let nearest=_mobs.iter().enumerate()
                .filter(|(_,m)|m.id!=id&&m.health>0.)
                .filter_map(|(index,m)|ray_hit_aabb(m.aabb(),projectile.pos,dir,cutoff)
                    .filter(|&distance|(!terminal||distance<cutoff)&&world.is_resident(m.pos.block_pos()))
                    .map(|d|(index,m.id,d)))
                .min_by(|a,b|a.2.total_cmp(&b.2).then(a.1.cmp(&b.1)));
            if let Some((index,_,hit))=nearest{
                projectile.pos=projectile.pos+dir*hit;
                projectile.age=projectile.lifetime; // terminal, never repeats
                return ProjectileEvent::HitMob(index);
            }
        }
        if let Some(hit)=player_hit{
            projectile.pos=projectile.pos+dir*hit;
            return ProjectileEvent::HitPlayer;
        }
        if let Some((frame,hit))=frame{
            projectile.pos=projectile.pos+dir*hit;
            return match frame {crate::painting::HangingTarget::Frame(f)=>ProjectileEvent::HitItemFrame(f),crate::painting::HangingTarget::Painting(i)=>ProjectileEvent::HitPainting(i)};
        }
        if let Some(block) = block {
            projectile.pos = projectile.pos + dir * block.distance;
            return ProjectileEvent::HitBlock;
        }
        projectile.pos = projectile.pos + delta;
        return ProjectileEvent::Flying;
    }
    // Subpassos para projétil rápido não atravessar parede fina.
    let steps = 4;
    for _ in 0..steps {
        let delta=projectile.vel*(dt/steps as f32);
        if (!world.item_frames().is_empty()||!world.paintings().is_empty()) && projectile.kind!=ProjectileKind::Eye{
            let len=delta.length();
            if len.is_finite()&&len>1e-6{
                let dir=delta*(1./len);
                // Só consulta DDA se este segmento cruza moldura.
                // O resto da física dos projéteis não muda.
                if let Some((frame,hit))=world.projectile_hanging_hit(projectile.pos,dir,len){
                    let blocked=crate::raycast::raycast_collision(world,projectile.pos,dir,hit).is_some_and(|h|h.distance<=hit);
                    let player_first=player_targetable&&matches!(projectile.kind,
                        ProjectileKind::BlazeFireball|ProjectileKind::DragonFireball|ProjectileKind::GhastFireball|ProjectileKind::WitherSkull)
                        &&ray_hit_aabb(Aabb{min:player_pos+Vec3::new(-0.3,0.,-0.3),max:player_pos+Vec3::new(0.3,1.8,0.3)},
                            projectile.pos,dir,hit).is_some_and(|d|d<hit);
                    if !blocked && !player_first{
                        projectile.pos=projectile.pos+dir*hit;
                        return match frame {crate::painting::HangingTarget::Frame(f)=>ProjectileEvent::HitItemFrame(f),crate::painting::HangingTarget::Painting(i)=>ProjectileEvent::HitPainting(i)};
                    }
                }
            }
        }
        projectile.pos = projectile.pos + delta;
        if player_targetable
            && (matches!(projectile.kind, ProjectileKind::BlazeFireball | ProjectileKind::DragonFireball | ProjectileKind::GhastFireball | ProjectileKind::WitherSkull)
                ||matches!(projectile.origin,ProjectileOrigin::Mob{kind:crate::mobs::MobKind::Witch,..}))
        {
            let center = player_pos + Vec3::new(0.0, 0.9, 0.0);
            if (projectile.pos - center).length() < 0.9 {
                return ProjectileEvent::HitPlayer;
            }
        }
        let cell = projectile.pos.block_pos();
        if world.is_solid(cell) {
            // O item recuperável fica no lado livre do impacto.
            if projectile.kind==ProjectileKind::Eye {projectile.pos=projectile.pos-delta;}
            return ProjectileEvent::HitBlock;
        }
    }
    ProjectileEvent::Flying
}

/// Velocidade inicial do olho jogado: sobe e voa na direção horizontal
/// da fortaleza. Perto do alvo aponta para a altura da moldura.
pub fn eye_throw_velocity(from: Vec3, target: IVec3) -> Vec3 {
    let dx = target.x as f32 + 0.5 - from.x;
    let dz = target.z as f32 + 0.5 - from.z;
    let dist = (dx * dx + dz * dz).sqrt();
    if dist < 16.0 {
        Vec3::new(dx / 3.5, (target.y as f32 + 2. - from.y).clamp(-8.,8.), dz / 3.5)
    } else {
        Vec3::new(dx / dist * 11.0, 7.0, dz / dist * 11.0)
    }
}

// ---- chefe dragão do vazio ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragonPhase {
    /// Voando em círculo ao redor da ilha.
    Circle,
    /// Mergulhando na direção do jogador.
    Dive,
    /// Subindo de volta ao círculo depois do mergulho.
    Climb,
    /// Aproximando-se da saída central.
    Approach,
    /// Sobre a saída, vulnerável a ataques corpo a corpo.
    Perched,
}

impl DragonPhase {
    pub fn id(self) -> u8 {
        match self {
            DragonPhase::Circle => 0,
            DragonPhase::Dive => 1,
            DragonPhase::Climb => 2,
            DragonPhase::Approach => 3,
            DragonPhase::Perched => 4,
        }
    }
    pub fn from_id(id: u8) -> Self {
        match id {
            1 => DragonPhase::Dive,
            2 => DragonPhase::Climb,
            3 => DragonPhase::Approach,
            4 => DragonPhase::Perched,
            _ => DragonPhase::Circle,
        }
    }
}

/// Chefe contido orientado a dados: voo circular/mergulho por direção
/// alvo (sem pathfinding), cura dos cristais vivos, dano de contato e
/// bola de fogo simples. A casca desenha o modelo de caixas.
#[derive(Clone, Copy, Debug)]
pub struct DragonBoss {
    /// Centro do corpo.
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub phase: DragonPhase,
    pub phase_timer: f32,
    pub angle: f32,
    pub attack_cooldown: f32,
    pub shoot_cooldown: f32,
    pub hurt_timer: f32,
    pub age: f32,
}

impl Default for DragonBoss {
    fn default() -> Self {
        Self::new()
    }
}

impl DragonBoss {
    pub fn new() -> Self {
        Self {
            pos: Vec3::new(34.0, DRAGON_ORBIT_Y, 0.0),
            vel: Vec3::new(0.0, 0.0, 8.0),
            yaw: 0.0,
            health: DRAGON_MAX_HEALTH,
            phase: DragonPhase::Circle,
            phase_timer: 10.0,
            angle: 0.0,
            attack_cooldown: 0.0,
            shoot_cooldown: 3.0,
            hurt_timer: 0.0,
            age: 0.0,
        }
    }

    pub fn health_fraction(&self) -> f32 {
        (self.health / DRAGON_MAX_HEALTH).clamp(0.0, 1.0)
    }

    pub fn aabb(&self) -> Aabb {
        Aabb {
            min: self.pos - Vec3::new(3.0, 1.6, 3.0),
            max: self.pos + Vec3::new(3.0, 1.6, 3.0),
        }
    }

    /// Recebe dano; devolve true se morreu.
    pub fn hurt(&mut self, damage: f32) -> bool {
        if damage <= 0.0 || self.health <= 0.0 {
            return false;
        }
        self.health -= damage;
        self.hurt_timer = 0.35;
        self.health <= 0.0
    }
}

/// Raio contra AABB (método das lajes), para o golpe no chefe.
pub fn ray_hit_aabb(bb: Aabb, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<f32> {
    let mut t_min = 0.0f32;
    let mut t_max = max_dist;
    for (o, d, lo, hi) in [
        (origin.x, dir.x, bb.min.x, bb.max.x),
        (origin.y, dir.y, bb.min.y, bb.max.y),
        (origin.z, dir.z, bb.min.z, bb.max.z),
    ] {
        if d.abs() < 1e-8 {
            if o < lo || o > hi {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let mut t0 = (lo - o) * inv;
            let mut t1 = (hi - o) * inv;
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
            if t_max < t_min {
                return None;
            }
        }
    }
    Some(t_min)
}

#[derive(Clone, Debug, Default)]
pub struct DragonOutcome {
    pub player_damage: f32,
    pub player_knockback: Vec3,
    pub projectile: Option<Projectile>,
    pub perched_breath: Option<Vec3>,
    pub healed: f32,
}

/// Um passo do chefe: cura dos cristais vivos, voo por fase, contato e
/// tiro. `crystals_alive` vem do estado da dimensão (máscara).
pub fn update_dragon(
    boss: &mut DragonBoss,
    healing_pulses: usize,
    player_pos: Vec3,
    player_targetable: bool,
    dt: f32,
) -> DragonOutcome {
    let dt = dt.min(0.05);
    let mut outcome = DragonOutcome::default();
    boss.age += dt;
    boss.hurt_timer = (boss.hurt_timer - dt).max(0.0);
    boss.attack_cooldown = (boss.attack_cooldown - dt).max(0.0);
    boss.shoot_cooldown = (boss.shoot_cooldown - dt).max(0.0);

    if healing_pulses > 0 && boss.health > 0.0 && boss.health < DRAGON_MAX_HEALTH {
        let heal = (healing_pulses as f32).min(DRAGON_MAX_HEALTH - boss.health);
        boss.health += heal;
        outcome.healed = heal;
    }

    let phase_before = boss.phase;
    let timer_before = boss.phase_timer;
    boss.phase_timer -= dt;
    if boss.phase_timer <= 0.0 {
        match boss.phase {
            DragonPhase::Circle => {
                boss.phase = DragonPhase::Dive;
                boss.phase_timer = 4.0;
            }
            DragonPhase::Dive => {
                boss.phase = DragonPhase::Climb;
                boss.phase_timer = 3.0;
            }
            DragonPhase::Climb if boss.age >= 15.0 => {
                boss.phase = DragonPhase::Approach;
                boss.phase_timer = 8.0;
            }
            DragonPhase::Climb | DragonPhase::Perched | DragonPhase::Approach => {
                boss.phase = DragonPhase::Circle;
                boss.phase_timer = 10.0;
            }
        }
    }

    if boss.phase == DragonPhase::Approach && (DRAGON_PERCH - boss.pos).length() <= 0.55 {
        boss.phase = DragonPhase::Perched;
        boss.phase_timer = 10.0;
    }
    if boss.phase == DragonPhase::Perched {
        boss.pos = DRAGON_PERCH;
        boss.vel = Vec3::ZERO;
        if phase_before == DragonPhase::Perched && timer_before > 9.5 && boss.phase_timer <= 9.5 {
            let (sin, cos) = boss.yaw.sin_cos();
            outcome.perched_breath = Some(boss.pos + Vec3::new(-sin * 7.0, 0.0, -cos * 7.0));
        }
        return outcome;
    }

    boss.angle += dt * 0.28;
    let circle_target = Vec3::new(
        boss.angle.cos() * 34.0,
        DRAGON_ORBIT_Y + (boss.age * 0.4).sin() * 3.0,
        boss.angle.sin() * 34.0,
    );
    let (target, speed) = match boss.phase {
        DragonPhase::Circle => (circle_target, 11.0),
        DragonPhase::Dive => (player_pos + Vec3::new(0.0, 2.0, 0.0), 15.0),
        DragonPhase::Climb => (circle_target, 13.0),
        DragonPhase::Approach => (DRAGON_PERCH, ((DRAGON_PERCH - boss.pos).length() * 2.5).min(13.0)),
        DragonPhase::Perched => unreachable!("tratado antes de calcular voo"),
    };
    let desired = (target - boss.pos).normalized() * speed;
    // Direção suave (sem pathfinding): acelera para a velocidade alvo.
    let response = if boss.phase == DragonPhase::Approach { 3.5 } else { 1.8 };
    let steer = (desired - boss.vel) * (dt * response).min(1.0);
    boss.vel = boss.vel + steer;
    boss.pos = boss.pos + boss.vel * dt;
    // Corrige também chefes já salvos abaixo da ilha, sem recriá-los.
    if boss.pos.y < DRAGON_MIN_FLIGHT_Y {
        boss.pos.y = DRAGON_MIN_FLIGHT_Y;
        boss.vel.y = boss.vel.y.max(0.0);
    } else if boss.pos.y > DRAGON_MAX_FLIGHT_Y {
        boss.pos.y = DRAGON_MAX_FLIGHT_Y;
        boss.vel.y = boss.vel.y.min(0.0);
    }
    let horizontal = (boss.pos.x * boss.pos.x + boss.pos.z * boss.pos.z).sqrt();
    if horizontal > 72.0 {
        let scale = 72.0 / horizontal;
        boss.pos.x *= scale;
        boss.pos.z *= scale;
    }
    if boss.vel.x.abs() + boss.vel.z.abs() > 0.01 {
        boss.yaw = (-boss.vel.x).atan2(-boss.vel.z);
    }

    if player_targetable {
        let center = player_pos + Vec3::new(0.0, 0.9, 0.0);
        let dist = (boss.pos - center).length();
        if dist < 4.2 && boss.attack_cooldown <= 0.0 {
            boss.attack_cooldown = 1.0;
            outcome.player_damage = 8.0;
            let dir = Vec3::new(center.x - boss.pos.x, 0.0, center.z - boss.pos.z).normalized();
            outcome.player_knockback = dir * 11.0 + Vec3::new(0.0, 5.0, 0.0);
        }
        if boss.shoot_cooldown <= 0.0 && (12.0..=72.0).contains(&dist) {
            boss.shoot_cooldown = 3.5;
            let vel = (center - boss.pos).normalized() * 17.0;
            outcome.projectile = Some(Projectile::new(
                ProjectileKind::DragonFireball,
                boss.pos + Vec3::new(0.0, -0.5, 0.0),
                vel,
                0.0, // dano vem da nuvem, não do contato
            ).with_origin(ProjectileOrigin::Dragon));
        }
    }
    outcome
}

/// Dano de explosão de cristal por distância (cai com o raio).
pub fn crystal_explosion_damage(distance: f32) -> f32 {
    if distance >= 8.0 {
        0.0
    } else {
        12.0 * (1.0 - distance / 8.0)
    }
}

/// Estado da progressão final numa dimensão (só a final usa de fato;
/// nas outras fica padrão e o save grava igual, sem caso especial).
#[derive(Clone, Debug)]
pub struct EndgameState {
    pub boss_defeated: bool,
    pub exit_portal_built: bool,
    /// Bit i = cristal i vivo (começa com os 10 vivos).
    pub crystal_mask: u16,
    pub boss: Option<DragonBoss>,
    pub projectiles: Vec<Projectile>,
    pub dragon_breath: crate::breath::BreathField,
    pub lingering:crate::lingering::Clouds,
    pub crystal_link: CrystalLink,
    pub gateway_cooldown: f32,
    pub shulkers: crate::shulker::Sentries,
}

impl Default for EndgameState {
    fn default() -> Self {
        Self {
            boss_defeated: false,
            exit_portal_built: false,
            crystal_mask: (1u16 << CRYSTAL_COUNT) - 1,
            boss: None,
            projectiles: Vec::new(),
            dragon_breath: crate::breath::BreathField::default(),lingering:crate::lingering::Clouds::default(),
            crystal_link: CrystalLink::default(),
            gateway_cooldown: 0.0,
            shulkers: crate::shulker::Sentries::default(),
        }
    }
}

impl EndgameState {
    pub fn crystals_alive(&self) -> usize {
        (self.crystal_mask & ((1u16 << CRYSTAL_COUNT) - 1)).count_ones() as usize
    }

    /// Garante o chefe vivo ao entrar na dimensão final (se ainda não
    /// foi derrotado). Devolve true se acabou de nascer.
    pub fn ensure_boss(&mut self) -> bool {
        if self.boss_defeated || self.boss.is_some() {
            return false;
        }
        self.boss = Some(DragonBoss::new());
        true
    }

    /// Cristal quebrado: apaga o bit e devolve o dano de explosão para
    /// quem estiver perto (jogador/chefe), calculado pela casca.
    pub fn break_crystal(&mut self, index: usize) -> bool {
        if index >= CRYSTAL_COUNT || self.crystal_mask & (1u16 << index) == 0 {
            return false;
        }
        self.crystal_mask &= !(1u16 << index);
        self.crystal_link.sever(index);
        true
    }
}

/// Java 1.21.1 ChorusFruitItem: até 16 tentativas; cada horizontal
/// sorteia double em [0,1) e aplica (r-0,5)*16, vertical nextInt(16)-8.
/// O hash local não afirma sequência Java idêntica. A segurança da
/// coluna e o não-carregamento de chunks permanecem regras existentes.
pub const CHORUS_ATTEMPTS:u64=16;
fn chorus_attempt(origin:Vec3,seed:u64,attempt:u64)->Vec3{
    let unit=|h:u64| ((h>>11) as f64)*(1.0/((1u64<<53) as f64));
    let x=(unit(hash_seed(seed,0xC040_7E1E,attempt))-0.5)*16.;
    let z=(unit(hash_seed(seed,0xC040_7E1F,attempt))-0.5)*16.;
    let dy=(hash_seed(seed,0xC040_7E20,attempt)&15) as i32-8;
    Vec3::new((f64::from(origin.x)+x)as f32,origin.y+dy as f32,(f64::from(origin.z)+z)as f32)
}
fn chorus_choose(origin:Vec3,seed:u64,mut landing:impl FnMut(Vec3)->Option<Vec3>)->Option<Vec3>{
    if ![origin.x,origin.y,origin.z].into_iter().all(f32::is_finite){return None;}
    (0..CHORUS_ATTEMPTS).find_map(|attempt|landing(chorus_attempt(origin,seed,attempt)))
}
pub fn chorus_teleport_target(world:&World,player_pos:Vec3,seed:u64)->Option<Vec3>{
    chorus_choose(player_pos,seed,|sample|chorus_landing_precise(world,sample.block_pos(),sample.x,sample.z))
}

#[cfg(test)]
fn chorus_landing_in_column(world:&World,feet:IVec3)->Option<Vec3>{
    chorus_landing_precise(world,feet,feet.x as f32+0.5,feet.z as f32+0.5)
}
fn chorus_landing_precise(world:&World,mut feet:IVec3,x:f32,z:f32)->Option<Vec3>{
    use crate::block::is_fluid;
    use crate::chunk::WORLD_HEIGHT;
    use crate::physics::{aabb_collides,PLAYER_HALF_WIDTH,PLAYER_HEIGHT};
    feet.y=feet.y.min(WORLD_HEIGHT-2);
    if feet.y<=0 || !world.is_resident(feet) { return None; }
    while feet.y>0 {
        let below=feet+IVec3::new(0,-1,0);
        if world.is_solid(below) {
            let a=world.get_block(feet);let b=world.get_block(feet+IVec3::new(0,1,0));
            if [a,b].into_iter().any(|id| id==FINAL_PORTAL || is_fluid(id)) { return None; }
            let pos=Vec3::new(x,feet.y as f32,z);
            let body=Aabb { min:pos-Vec3::new(PLAYER_HALF_WIDTH,0.,PLAYER_HALF_WIDTH),
                max:pos+Vec3::new(PLAYER_HALF_WIDTH,PLAYER_HEIGHT,PLAYER_HALF_WIDTH) };
            // Offset contínuo pode cruzar a costura de uma coluna.
            // Não entrar em célula fria, água ou portal adjacente.
            for bx in body.min.x.floor() as i32..=body.max.x.floor() as i32 {
                for bz in body.min.z.floor() as i32..=body.max.z.floor() as i32 {
                    for by in body.min.y.floor() as i32..=body.max.y.floor() as i32 {
                        let at=IVec3::new(bx,by,bz);
                        if !world.is_resident(at){return None;}
                        let id=world.get_block(at);
                        if id==FINAL_PORTAL || is_fluid(id){return None;}
                    }
                }
            }
            return (!aabb_collides(world,body)).then_some(pos);
        }
        feet.y-=1;
    }
    None
}

#[cfg(test)]
mod tests_fruta_coro {
    use super::*;
    use crate::block::{OAK_FENCE, STONE, WATER};
    use crate::chunk::Chunk;

    #[test]
    fn chorus_java_attempt_count_and_offsets(){
        let origin=Vec3::new(2.25,100.,-3.75);
        let mut visited=0;
        assert!(chorus_choose(origin,99,|_|{visited+=1;None}).is_none());
        assert_eq!(visited,16);
        visited=0;
        let success=chorus_choose(origin,99,|sample|{visited+=1;(visited==4).then_some(sample)});
        assert_eq!(visited,4);assert_eq!(success,Some(chorus_attempt(origin,99,3)));
        let mut vertical=[false;16];let mut continuous=0usize;
        for seed in 0..256{for attempt in 0..CHORUS_ATTEMPTS{
            let p=chorus_attempt(origin,seed,attempt);
            assert!((-8. ..8.).contains(&(p.x-origin.x)));
            assert!((-8. ..8.).contains(&(p.z-origin.z)));
            let y=(p.y-origin.y) as i32;
            assert_eq!(p.y-origin.y,y as f32);assert!((-8..=7).contains(&y));vertical[(y+8)as usize]=true;
            if p.x.fract()!=0.5 && p.z.fract()!=0.5{continuous+=1;}
        }}
        assert!(vertical.into_iter().all(|v|v));assert!(continuous>4000);
        println!("CHORUS_JAVA_ATTEMPTS_OK attempts=16 early=4 samples=4096 vertical=16 continuous=1");
    }

    #[test]
    fn fruta_busca_apoio_abaixo_em_colunas_ja_carregadas_sem_teleportar_no_vazio() {
        let mut world=World::new_dimension(24,crate::dimension::Dimension::Final);
        for z in -1..=0 {
            for x in -1..=0 {
                let mut chunk=Chunk::new(ChunkPos::new(x,z));
                for z in 0..16 {
                    for x in 0..16 { chunk.set(x,12,z,STONE); }
                }
                world.insert_chunk(chunk);
            }
        }
        let from=Vec3::new(0.5,41.75,0.5);
        for seed in 0..64 {
            let found=chorus_teleport_target(&world,from,seed).unwrap();
            assert_eq!(found.y,13.);
            assert!((found.x-from.x).abs()<=8. && (found.z-from.z).abs()<=8.);
        }
        assert!(chorus_teleport_target(&world,Vec3::new(100.,36.,100.),12).is_none());
        assert!(chorus_teleport_target(&world,Vec3::new(0.,-25.,0.),12).is_none());
        assert!(chorus_teleport_target(&world,Vec3::new(f32::NAN,9.,0.),12).is_none());
        assert_eq!(world.chunk_count(),4);
    }

    #[test]
    fn fruta_rejeita_agua_na_cabeca_portal_e_cerca_alta_sem_procurar_por_baixo_do_piso() {
        let mut world=World::new_dimension(19,crate::dimension::Dimension::Final);
        world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let floor=IVec3::new(3,20,3);
        let start=floor+IVec3::new(0,15,0);
        let feet=floor+IVec3::new(0,1,0);
        let head=floor+IVec3::new(0,2,0);
        world.set_block_quiet(floor+IVec3::new(0,-5,0),STONE);
        world.set_block_quiet(floor,STONE);
        assert_eq!(chorus_landing_in_column(&world,start),Some(Vec3::new(3.5,21.,3.5)));
        for (place,id) in [(feet,WATER),(head,WATER),(feet,FINAL_PORTAL)] {
            world.set_block_quiet(place,id);
            assert!(chorus_landing_in_column(&world,start).is_none());
            world.set_block_quiet(place,AIR);
        }
        world.set_block_quiet(floor,OAK_FENCE);
        assert!(chorus_landing_in_column(&world,start).is_none());
    }
}

#[cfg(test)]
mod tests_vinculo_cristal {
    use super::*;

    #[test]
    fn seleciona_um_vinculo_proximo_e_cura_em_pulsos_iguais_com_um_ou_dez() {
        let mut boss = DragonBoss::new();
        let p = crystal_positions()[0];
        boss.pos = Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5);
        for mask in [1, (1 << CRYSTAL_COUNT) - 1] {
            let mut link = CrystalLink::default();
            boss.health = 80.0;
            assert_eq!(link.one_tick(&boss, mask, true, |_| true), 0);
            assert_eq!(link.linked(), Some(0));
            for tick in 2..=30 {
                let heal = link.one_tick(&boss, mask, true, |_| true);
                assert_eq!(heal, usize::from(tick % 10 == 0));
                boss.health += heal as f32;
            }
            assert_eq!(boss.health, 83.0);
        }
    }

    #[test]
    fn sem_cristal_residente_ou_distante_nao_cura() {
        for (x, loaded) in [(0.0, false), (100.0, true)] {
            let mut boss = DragonBoss::new();
            boss.pos.x = x;
            let mut link = CrystalLink::default();
            for _ in 0..20 {
                assert_eq!(link.one_tick(&boss, 1, true, |_| loaded), 0);
                assert!(link.linked().is_none());
            }
        }
    }

    #[test]
    fn ao_quebrar_so_o_vinculado_e_desligado() {
        let mut s = EndgameState::default();
        let mut boss = DragonBoss::new();
        let pos = crystal_positions()[0];
        boss.pos = Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5);
        s.crystal_link.one_tick(&boss, s.crystal_mask, true, |_| true);
        assert_eq!(s.crystal_link.linked(), Some(0));
        assert!(s.break_crystal(1));
        assert_eq!(s.crystal_link.linked(), Some(0));
        assert!(s.break_crystal(0));
        assert_eq!(s.crystal_link.linked(), None);
        assert!(!s.break_crystal(0));
    }
}

#[cfg(test)]
mod tests_gateway_end {
    use super::*;
    use crate::block::{BEDROCK, END_GATEWAY, STONE};
    use crate::dimension::Dimension;

    #[test]
    fn dois_destinos_seguros_e_deterministicos_em_32_seeds() {
        for seed in 0..32 {
            let mut world = World::new_dimension(seed, Dimension::Final);
            let p = EndGatewayPair::for_seed(world.seed);
            assert_eq!(p, EndGatewayPair::for_seed(world.seed));
            assert_eq!(world.get_block(p.inner), AIR);
            for (at, dst_anchor) in [(p.inner, p.outer_landing), (p.outer, p.inner_landing)] {
                let edits = build_gateway(&mut world, at).expect("estrutura em terreno natural");
                assert_eq!(edits.len(), 13);
                assert_eq!(world.get_block(at), END_GATEWAY);
                assert_eq!(world.get_block(at + IVec3::new(0, 1, 0)), BEDROCK);
                assert!(build_gateway(&mut world, at).unwrap().is_empty());
                let dst = gateway_landing(&mut world, dst_anchor).expect("destino seguro");
                assert_eq!(world.get_block(dst.block_pos() + IVec3::new(0,-1,0)), VOID_STONE);
                assert_eq!(world.get_block(dst.block_pos()), AIR);
                assert_eq!(world.get_block(dst.block_pos() + IVec3::new(0,1,0)), AIR);
            }
            assert!(p.route(IVec3::new(0, FINAL_ISLAND_TOP_Y + 1, 0)).is_none());
        }
    }

    #[test]
    fn moldura_nao_sobrescreve_edicao_e_busca_nao_aceita_vazio() {
        let mut world = World::new_dimension(5, Dimension::Final);
        let p = EndGatewayPair::for_seed(world.seed);
        let edited = p.inner + IVec3::new(0, 1, 0);
        world.set_block_quiet(edited, STONE);
        assert!(build_gateway(&mut world, p.inner).is_none());
        assert_eq!(world.get_block(edited), STONE);
        assert_eq!(world.get_block(p.inner), AIR);
        assert!(gateway_landing(&mut world, IVec3::new(1_000_000, 160, 0)).is_none());
    }
}

#[cfg(test)]
#[test]
fn stronghold_piece_membership_exact_generated_footprint(){
    use std::collections::HashSet;
    let mut checks=0usize;
    for seed in [0,7,10972397103727567392]{
        for center in stronghold_centers(seed){
            let positions:HashSet<_>=stronghold_placements(seed,center).into_iter().map(|(p,_)|p).collect();
            for dz in -25..=25{for dx in -25..=25{for dy in -1..=8{
                let p=center+IVec3::new(dx,dy,dz);checks+=1;
                assert_eq!(stronghold_piece_contains(center,p),positions.contains(&p),"seed {seed} center {center:?} pos {p:?}");
            }}}
            assert!(!stronghold_piece_contains(center,center+IVec3::new(16,2,16)));
            assert!(stronghold_piece_contains(center,center+IVec3::new(20,2,1)));
        }
    }
    assert_eq!(checks,234090);println!("STRONGHOLD_PIECES_OK seeds=3 centers=9 voxels={checks} corners=9 exact=1");
}
