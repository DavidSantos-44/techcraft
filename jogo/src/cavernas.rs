//! Cavernas especiais do Java 1.21.1: geodos de ametista, lush caves
//! e dripstone caves. Os IDs começam em 1200 (941..=946 reservados/QA,
//! 947/948 são teia/gerador da mina abandonada e 1000..=1133 são as
//! Câmaras de Desafio QA); estados moram no próprio ID, como
//! o resto do jogo, então save/malha não ganham formato novo.
//!
//! Geração (em `generation.rs`): geodo é elipsoide determinístico por
//! chunk (vizinhos 3×3 carimbam a interseção, sem costura), lush e
//! dripstone são regiões de ruído por coluna que decoram as cavernas
//! normais já escavadas — nada de cena QA/opt-in.

use crate::{
    block::{BlockId, AIR},
    math::IVec3,
    world::World,
};

pub const SMOOTH_BASALT: BlockId = BlockId(1200);
pub const CALCITE: BlockId = BlockId(1201);
pub const AMETHYST_BLOCK: BlockId = BlockId(1202);
pub const BUDDING_AMETHYST: BlockId = BlockId(1203);
pub const TINTED_GLASS: BlockId = BlockId(1204);
pub const DRIPSTONE_BLOCK: BlockId = BlockId(1205);
pub const MOSS_BLOCK: BlockId = BlockId(1206);
pub const MOSS_CARPET: BlockId = BlockId(1207);
pub const ROOTED_DIRT: BlockId = BlockId(1208);
pub const HANGING_ROOTS: BlockId = BlockId(1209);
pub const AZALEA: BlockId = BlockId(1210);
pub const FLOWERING_AZALEA: BlockId = BlockId(1211);
pub const AZALEA_LEAVES: BlockId = BlockId(1212);
pub const FLOWERING_AZALEA_LEAVES: BlockId = BlockId(1213);
pub const SPORE_BLOSSOM: BlockId = BlockId(1214);
/// Gotejamento pontiagudo: direção (cima/baixo) × espessura
/// (ponta, ponta fundida, tronco, meio, base) = 1215..=1224.
pub const POINTED_FIRST: BlockId = BlockId(1215);
pub const POINTED_LAST: BlockId = BlockId(1224);
/// Broto/cristal de ametista: estágio (pequeno, médio, grande,
/// aglomerado) × face (norte, sul, leste, oeste, cima, baixo).
pub const BUD_FIRST: BlockId = BlockId(1225);
pub const BUD_LAST: BlockId = BlockId(1248);
/// Folha grande (dripleaf): direção × inclinação
/// (nenhuma, instável, parcial, total) = 1249..=1264.
pub const BIG_DRIPLEAF_FIRST: BlockId = BlockId(1249);
pub const BIG_DRIPLEAF_LAST: BlockId = BlockId(1264);
pub const BIG_DRIPLEAF_STEM_FIRST: BlockId = BlockId(1265);
pub const BIG_DRIPLEAF_STEM_LAST: BlockId = BlockId(1268);
/// Folha pequena: direção × metade (baixo/cima) = 1269..=1276.
pub const SMALL_DRIPLEAF_FIRST: BlockId = BlockId(1269);
pub const SMALL_DRIPLEAF_LAST: BlockId = BlockId(1276);
pub const LAST: BlockId = SMALL_DRIPLEAF_LAST;

pub const FACE_DIRS: [IVec3; 6] = [
    IVec3::new(0, 0, -1),
    IVec3::new(0, 0, 1),
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 1, 0),
    IVec3::new(0, -1, 0),
];
pub const FACE_NAMES: [&str; 6] = ["north", "south", "east", "west", "up", "down"];

pub fn face_from_normal(n: IVec3) -> Option<u8> {
    FACE_DIRS.iter().position(|&d| d == n).map(|i| i as u8)
}

/// Espessura do gotejamento pontiagudo, da ponta à base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thickness {
    Tip,
    TipMerge,
    Frustum,
    Middle,
    Base,
}

impl Thickness {
    pub fn name(self) -> &'static str {
        match self {
            Self::Tip => "tip",
            Self::TipMerge => "tip_merge",
            Self::Frustum => "frustum",
            Self::Middle => "middle",
            Self::Base => "base",
        }
    }
    /// Meia-largura da caixa (fração do bloco) na extremidade larga.
    fn half_width(self) -> f32 {
        match self {
            Self::Tip | Self::TipMerge => 3.0 / 16.0,
            Self::Frustum => 5.0 / 16.0,
            Self::Middle => 6.0 / 16.0,
            Self::Base => 7.0 / 16.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointed {
    pub up: bool,
    pub thickness: Thickness,
}

impl Pointed {
    pub fn from_id(id: BlockId) -> Option<Self> {
        let n = id.0.checked_sub(POINTED_FIRST.0)?;
        if n > 9 {
            return None;
        }
        let thickness = match n % 5 {
            0 => Thickness::Tip,
            1 => Thickness::TipMerge,
            2 => Thickness::Frustum,
            3 => Thickness::Middle,
            _ => Thickness::Base,
        };
        Some(Self { up: n < 5, thickness })
    }
    pub fn id(self) -> BlockId {
        let t = match self.thickness {
            Thickness::Tip => 0,
            Thickness::TipMerge => 1,
            Thickness::Frustum => 2,
            Thickness::Middle => 3,
            Thickness::Base => 4,
        };
        BlockId(POINTED_FIRST.0 + if self.up { 0 } else { 5 } + t)
    }
    /// Caixa afunilada em dois degraus (colisão/seleção e malha
    /// procedural; o modelo Java local desenha a forma exata).
    pub fn bounds(self) -> Vec<([f32; 3], [f32; 3])> {
        let wide = self.thickness.half_width();
        let narrow = (wide - 2.0 / 16.0).max(1.0 / 16.0);
        let box_at = |half: f32, y0: f32, y1: f32| {
            ([0.5 - half, y0, 0.5 - half], [0.5 + half, y1, 0.5 + half])
        };
        if self.up {
            vec![box_at(wide, 0.0, 0.55), box_at(narrow, 0.55, 1.0)]
        } else {
            vec![box_at(narrow, 0.0, 0.45), box_at(wide, 0.45, 1.0)]
        }
    }
    pub fn tile(self) -> u16 {
        let t = match self.thickness {
            Thickness::Tip | Thickness::TipMerge => 0,
            Thickness::Frustum => 1,
            Thickness::Middle => 2,
            Thickness::Base => 3,
        };
        crate::texture::TILE_POINTED_FIRST + if self.up { 0 } else { 4 } + t
    }
    pub fn is_tip(self) -> bool {
        matches!(self.thickness, Thickness::Tip | Thickness::TipMerge)
    }
}

/// Dano de cair sobre estalagmite (ponta para cima): o Java aplica o
/// multiplicador 2 sobre a queda além da distância segura de 3.
pub fn stalagmite_fall_damage(distance: f32) -> f32 {
    if distance <= 3.0 {
        0.0
    } else {
        ((distance - 3.0) * 2.0).ceil()
    }
}

/// Broto de ametista: estágio 0..=3 (pequeno/médio/grande/aglomerado)
/// crescendo para fora da face `facing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bud {
    pub stage: u8,
    pub facing: u8,
}

impl Bud {
    pub fn from_id(id: BlockId) -> Option<Self> {
        let n = id.0.checked_sub(BUD_FIRST.0)?;
        if n > 23 {
            return None;
        }
        Some(Self { stage: (n / 6) as u8, facing: (n % 6) as u8 })
    }
    pub fn id(self) -> BlockId {
        BlockId(BUD_FIRST.0 + u16::from(self.stage.min(3)) * 6 + u16::from(self.facing % 6))
    }
    pub fn name(self) -> &'static str {
        ["small_amethyst_bud", "medium_amethyst_bud", "large_amethyst_bud", "amethyst_cluster"]
            [self.stage.min(3) as usize]
    }
    pub fn emission(self) -> u8 {
        [1, 2, 4, 5][self.stage.min(3) as usize]
    }
    pub fn tile(self) -> u16 {
        crate::texture::TILE_AMETHYST_BUD_FIRST + u16::from(self.stage.min(3))
    }
    pub fn bounds(self) -> ([f32; 3], [f32; 3]) {
        // Altura do cristal por estágio, encostado na face de apoio.
        let len = [3.0, 4.0, 5.0, 7.0][self.stage.min(3) as usize] / 16.0;
        let half = [2.0, 3.0, 3.0, 4.0][self.stage.min(3) as usize] / 16.0;
        let (mut lo, mut hi) = ([0.5 - half; 3], [0.5 + half; 3]);
        let d = FACE_DIRS[self.facing as usize];
        for axis in 0..3 {
            let dir = [d.x, d.y, d.z][axis];
            if dir > 0 {
                lo[axis] = 0.0;
                hi[axis] = len;
            } else if dir < 0 {
                lo[axis] = 1.0 - len;
                hi[axis] = 1.0;
            }
        }
        (lo, hi)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BigDripleaf {
    pub facing: u8,
    /// 0 nenhuma, 1 instável, 2 parcial, 3 total.
    pub tilt: u8,
}

impl BigDripleaf {
    pub fn from_id(id: BlockId) -> Option<Self> {
        let n = id.0.checked_sub(BIG_DRIPLEAF_FIRST.0)?;
        if n > 15 {
            return None;
        }
        Some(Self { facing: (n / 4) as u8, tilt: (n % 4) as u8 })
    }
    pub fn id(self) -> BlockId {
        BlockId(
            BIG_DRIPLEAF_FIRST.0 + u16::from(self.facing % 4) * 4 + u16::from(self.tilt.min(3)),
        )
    }
    pub fn tilt_name(self) -> &'static str {
        ["none", "unstable", "partial", "full"][self.tilt.min(3) as usize]
    }
    pub fn bounds(self) -> ([f32; 3], [f32; 3]) {
        // Lâmina no topo da célula; inclinação abaixa a borda livre.
        let drop = [0.0, 1.0, 3.0, 6.0][self.tilt.min(3) as usize] / 16.0;
        ([0.0, 0.8125 - drop, 0.0], [1.0, 0.9375 - drop, 1.0])
    }
}

pub fn big_dripleaf_stem(facing: u8) -> BlockId {
    BlockId(BIG_DRIPLEAF_STEM_FIRST.0 + u16::from(facing % 4))
}
pub fn stem_facing(id: BlockId) -> Option<u8> {
    let n = id.0.checked_sub(BIG_DRIPLEAF_STEM_FIRST.0)?;
    (n <= 3).then_some(n as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmallDripleaf {
    pub facing: u8,
    pub upper: bool,
}

impl SmallDripleaf {
    pub fn from_id(id: BlockId) -> Option<Self> {
        let n = id.0.checked_sub(SMALL_DRIPLEAF_FIRST.0)?;
        if n > 7 {
            return None;
        }
        Some(Self { facing: (n / 2) as u8, upper: n % 2 == 1 })
    }
    pub fn id(self) -> BlockId {
        BlockId(
            SMALL_DRIPLEAF_FIRST.0 + u16::from(self.facing % 4) * 2 + u16::from(self.upper),
        )
    }
    pub fn bounds(self) -> ([f32; 3], [f32; 3]) {
        if self.upper {
            ([0.0625, 0.0, 0.0625], [0.9375, 0.75, 0.9375])
        } else {
            ([0.25, 0.0, 0.25], [0.75, 1.0, 0.75])
        }
    }
}

/// Inclinação da folha grande pelo tempo contínuo em pé sobre ela
/// (Java: instável ~0,5 s, parcial ~1 s, total ~1,5 s e cai).
pub fn dripleaf_tilt_after_standing(seconds: f32) -> u8 {
    if seconds >= 1.5 {
        3
    } else if seconds >= 1.0 {
        2
    } else if seconds >= 0.5 {
        1
    } else {
        0
    }
}

pub fn is_cavern_block(id: BlockId) -> bool {
    (SMOOTH_BASALT.0..=LAST.0).contains(&id.0)
}

/// Nome vanilla do bloco (loot/modelo/instrumento), se houver.
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    Some(match id {
        SMOOTH_BASALT => "smooth_basalt",
        CALCITE => "calcite",
        AMETHYST_BLOCK => "amethyst_block",
        BUDDING_AMETHYST => "budding_amethyst",
        TINTED_GLASS => "tinted_glass",
        DRIPSTONE_BLOCK => "dripstone_block",
        MOSS_BLOCK => "moss_block",
        MOSS_CARPET => "moss_carpet",
        ROOTED_DIRT => "rooted_dirt",
        HANGING_ROOTS => "hanging_roots",
        AZALEA => "azalea",
        FLOWERING_AZALEA => "flowering_azalea",
        AZALEA_LEAVES => "azalea_leaves",
        FLOWERING_AZALEA_LEAVES => "flowering_azalea_leaves",
        SPORE_BLOSSOM => "spore_blossom",
        _ if Pointed::from_id(id).is_some() => "pointed_dripstone",
        _ => {
            if let Some(b) = Bud::from_id(id) {
                return Some(b.name());
            }
            if BigDripleaf::from_id(id).is_some() {
                return Some("big_dripleaf");
            }
            if stem_facing(id).is_some() {
                return Some("big_dripleaf_stem");
            }
            if SmallDripleaf::from_id(id).is_some() {
                return Some("small_dripleaf");
            }
            return None;
        }
    })
}

/// Propriedades de estado no vocabulário vanilla.
pub fn state_props(id: BlockId) -> Vec<(&'static str, &'static str)> {
    if let Some(p) = Pointed::from_id(id) {
        return vec![
            ("vertical_direction", if p.up { "up" } else { "down" }),
            ("thickness", p.thickness.name()),
            ("waterlogged", "false"),
        ];
    }
    if let Some(b) = Bud::from_id(id) {
        return vec![("facing", FACE_NAMES[b.facing as usize]), ("waterlogged", "false")];
    }
    if let Some(d) = BigDripleaf::from_id(id) {
        return vec![
            ("facing", FACE_NAMES[d.facing as usize]),
            ("tilt", d.tilt_name()),
            ("waterlogged", "false"),
        ];
    }
    if let Some(f) = stem_facing(id) {
        return vec![("facing", FACE_NAMES[f as usize]), ("waterlogged", "false")];
    }
    if let Some(s) = SmallDripleaf::from_id(id) {
        return vec![
            ("facing", FACE_NAMES[s.facing as usize]),
            ("half", if s.upper { "upper" } else { "lower" }),
            ("waterlogged", "false"),
        ];
    }
    if id == HANGING_ROOTS || id == SPORE_BLOSSOM {
        return vec![("waterlogged", "false")];
    }
    if id == AZALEA_LEAVES || id == FLOWERING_AZALEA_LEAVES {
        return vec![("distance", "1"), ("persistent", "true"), ("waterlogged", "false")];
    }
    Vec::new()
}

fn full_face_support(world: &World, pos: IVec3) -> bool {
    if !world.is_resident(pos) {
        return false;
    }
    let id = world.get_block(pos);
    world.registry.get(id).solid && crate::block::is_full_cube(id)
}

/// O bloco nesta posição ainda tem o apoio que o Java exige?
/// Blocos sem exigência devolvem `true`.
pub fn supported(world: &World, pos: IVec3) -> bool {
    let id = world.get_block(pos);
    let below = pos + IVec3::new(0, -1, 0);
    let above = pos + IVec3::new(0, 1, 0);
    if let Some(b) = Bud::from_id(id) {
        let d = FACE_DIRS[b.facing as usize];
        let support = pos + IVec3::new(-d.x, -d.y, -d.z);
        return full_face_support(world, support);
    }
    if let Some(p) = Pointed::from_id(id) {
        // Segmento apoia no vizinho da base: bloco cheio ou outro
        // segmento na mesma direção (coluna de estalagmite/estalactite).
        let support = if p.up { below } else { above };
        if !world.is_resident(support) {
            return false;
        }
        let s = world.get_block(support);
        return full_face_support(world, support)
            || Pointed::from_id(s).is_some_and(|q| q.up == p.up);
    }
    match id {
        HANGING_ROOTS | SPORE_BLOSSOM => full_face_support(world, above),
        MOSS_CARPET | AZALEA | FLOWERING_AZALEA => {
            world.is_resident(below) && world.is_solid(below)
        }
        _ if BigDripleaf::from_id(id).is_some() => {
            // Folha apoia no caule ou em solo (folha rente ao chão).
            let s = world.get_block(below);
            stem_facing(s).is_some() || full_face_support(world, below)
        }
        _ if stem_facing(id).is_some() => {
            let s = world.get_block(below);
            stem_facing(s).is_some()
                || matches!(s, MOSS_BLOCK | ROOTED_DIRT | crate::block::CLAY)
                || full_face_support(world, below)
        }
        _ => {
            if let Some(s) = SmallDripleaf::from_id(id) {
                if s.upper {
                    return SmallDripleaf::from_id(world.get_block(below))
                        .is_some_and(|q| !q.upper);
                }
                let ground = world.get_block(below);
                return matches!(ground, MOSS_BLOCK | crate::block::CLAY)
                    || full_face_support(world, below);
            }
            true
        }
    }
}

/// Depois de uma edição, derruba vizinhos que perderam apoio
/// (cristais, colunas pontiagudas, raízes, folhas...). Devolve os
/// blocos perdidos para a casca dropar. Limitado e iterativo: uma
/// coluna inteira pode cair de uma vez, sem varrer o mundo.
pub fn reconcile_edit(world: &mut World, edited: IVec3) -> Vec<(IVec3, BlockId)> {
    let mut lost = Vec::new();
    let mut frontier: Vec<IVec3> = FACE_DIRS.iter().map(|&d| edited + d).collect();
    let mut seen: Vec<IVec3> = Vec::new();
    while let Some(pos) = frontier.pop() {
        if seen.contains(&pos) || lost.len() >= 256 {
            continue;
        }
        seen.push(pos);
        if !world.is_resident(pos) {
            continue;
        }
        let id = world.get_block(pos);
        if id.is_air() || !is_cavern_block(id) || supported(world, pos) {
            continue;
        }
        world.set_block_quiet(pos, AIR);
        lost.push((pos, id));
        for &d in &FACE_DIRS {
            frontier.push(pos + d);
        }
    }
    lost
}

/// Crescimento do cristal: ametista brotante tem 20% por random tick
/// de fazer nascer/crescer um broto numa face sorteada (só ar; o
/// Java também aceita água com waterlog, que não temos aqui).
/// Devolve a posição alterada.
pub fn grow_bud(world: &mut World, pos: IVec3, roll: u64) -> Option<IVec3> {
    if world.get_block(pos) != BUDDING_AMETHYST || roll % 5 != 0 {
        return None;
    }
    let facing = ((roll / 5) % 6) as u8;
    let target = pos + FACE_DIRS[facing as usize];
    if !world.is_resident(target) {
        return None;
    }
    let current = world.get_block(target);
    if current.is_air() {
        world.set_block_quiet(target, Bud { stage: 0, facing }.id());
        Some(target)
    } else if let Some(b) = Bud::from_id(current).filter(|b| b.facing == facing && b.stage < 3) {
        world.set_block_quiet(target, Bud { stage: b.stage + 1, facing }.id());
        Some(target)
    } else {
        None
    }
}

/// Crescimento do gotejamento: estalactite com água sobre o bloco de
/// dripstone que a sustenta pinga e alonga a coluna (e a estalagmite
/// embaixo, se houver ponta alinhada). Chance ~1/88 por random tick,
/// como o Java. Devolve posições alteradas.
pub fn grow_dripstone(world: &mut World, pos: IVec3, roll: u64) -> Vec<IVec3> {
    let mut changed = Vec::new();
    let Some(p) = Pointed::from_id(world.get_block(pos)) else {
        return changed;
    };
    if p.up || !p.is_tip() || roll % 88 != 0 {
        return changed;
    }
    // Sobe a coluna até o bloco de dripstone; acima dele precisa água.
    let mut top = pos;
    loop {
        let above = top + IVec3::new(0, 1, 0);
        match Pointed::from_id(world.get_block(above)) {
            Some(q) if !q.up => top = above,
            _ => break,
        }
        if top.y - pos.y > 16 {
            return changed;
        }
    }
    let support = top + IVec3::new(0, 1, 0);
    if world.get_block(support) != DRIPSTONE_BLOCK
        || !crate::block::is_water(world.get_block(support + IVec3::new(0, 1, 0)))
    {
        return changed;
    }
    // Alongar para baixo se houver ar; a ponta antiga vira tronco.
    let below = pos + IVec3::new(0, -1, 0);
    if world.is_resident(below) && world.get_block(below).is_air() {
        world.set_block_quiet(
            pos,
            Pointed { up: false, thickness: Thickness::Frustum }.id(),
        );
        world.set_block_quiet(
            below,
            Pointed { up: false, thickness: Thickness::Tip }.id(),
        );
        changed.push(pos);
        changed.push(below);
        return changed;
    }
    // Sem espaço embaixo: a estalagmite alinhada cresce para cima.
    let mut probe = below;
    for _ in 0..12 {
        let id = world.get_block(probe);
        if Pointed::from_id(id).is_some_and(|q| q.up && q.is_tip()) {
            let above = probe + IVec3::new(0, 1, 0);
            if world.get_block(above).is_air() {
                world.set_block_quiet(
                    probe,
                    Pointed { up: true, thickness: Thickness::Frustum }.id(),
                );
                world.set_block_quiet(
                    above,
                    Pointed { up: true, thickness: Thickness::Tip }.id(),
                );
                changed.push(probe);
                changed.push(above);
            }
            break;
        }
        if !id.is_air() {
            break;
        }
        probe = probe + IVec3::new(0, -1, 0);
    }
    changed
}

/// Farinha de osso no musgo: espalha musgo/tapete e brota azaleia ou
/// folha pequena nos arredores (aproximação do Java, determinística
/// pelo `roll`). Devolve posições alteradas.
pub fn bonemeal_moss(world: &mut World, pos: IVec3, roll: u64) -> Vec<IVec3> {
    let mut changed = Vec::new();
    if world.get_block(pos) != MOSS_BLOCK {
        return changed;
    }
    let mut state = roll | 1;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for dz in -2..=2 {
        for dx in -2..=2 {
            if dx * dx + dz * dz > 6 {
                continue;
            }
            // Acha a superfície perto do nível do musgo adubado.
            for dy in [0, 1, -1, 2, -2] {
                let at = IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
                if !world.is_resident(at) {
                    continue;
                }
                let ground = world.get_block(at);
                let above = at + IVec3::new(0, 1, 0);
                if !world.get_block(above).is_air() {
                    continue;
                }
                let convertible = matches!(
                    ground,
                    crate::block::STONE
                        | crate::block::DEEPSLATE
                        | crate::block::DIRT
                        | crate::block::GRASS
                        | ROOTED_DIRT
                        | crate::block::CLAY
                        | crate::block::GRAVEL
                );
                if !convertible && ground != MOSS_BLOCK {
                    continue;
                }
                if convertible && next() % 100 < 55 {
                    world.set_block_quiet(at, MOSS_BLOCK);
                    changed.push(at);
                }
                if world.get_block(at) == MOSS_BLOCK {
                    match next() % 100 {
                        0..=24 => {
                            world.set_block_quiet(above, MOSS_CARPET);
                            changed.push(above);
                        }
                        25..=29 => {
                            let bush = if next() % 2 == 0 { AZALEA } else { FLOWERING_AZALEA };
                            world.set_block_quiet(above, bush);
                            changed.push(above);
                        }
                        30..=34 => {
                            let facing = (next() % 4) as u8;
                            world.set_block_quiet(
                                above,
                                SmallDripleaf { facing, upper: false }.id(),
                            );
                            let top = above + IVec3::new(0, 1, 0);
                            if world.get_block(top).is_air() {
                                world.set_block_quiet(
                                    top,
                                    SmallDripleaf { facing, upper: true }.id(),
                                );
                                changed.push(top);
                            }
                            changed.push(above);
                        }
                        _ => {}
                    }
                }
                break;
            }
        }
    }
    changed
}

/// Árvore de azaleia a partir do arbusto (farinha de osso): terra
/// enraizada, tronco de carvalho e copa de folhas de azaleia com
/// flores e raízes pendentes. Só escreve em ar/folha/arbusto.
pub fn grow_azalea_tree(world: &mut World, pos: IVec3, roll: u64) -> Vec<IVec3> {
    let mut changed = Vec::new();
    if !matches!(world.get_block(pos), AZALEA | FLOWERING_AZALEA) {
        return changed;
    }
    let ground = pos + IVec3::new(0, -1, 0);
    if !world.is_resident(ground) {
        return changed;
    }
    let trunk = 3 + (roll % 2) as i32;
    // Espaço livre para tronco e copa mínima.
    for dy in 1..=trunk + 1 {
        let at = pos + IVec3::new(0, dy, 0);
        let id = world.get_block(at);
        if !id.is_air() && !crate::block::is_leaves(id) {
            return changed;
        }
    }
    if matches!(
        world.get_block(ground),
        crate::block::GRASS | crate::block::DIRT | MOSS_BLOCK
    ) {
        world.set_block_quiet(ground, ROOTED_DIRT);
        changed.push(ground);
    }
    for dy in 0..trunk {
        let at = pos + IVec3::new(0, dy, 0);
        world.set_block_quiet(at, crate::block::LOG);
        changed.push(at);
    }
    let top = pos.y + trunk;
    for dy in -1..=1 {
        let radius: i32 = if dy == 1 { 1 } else { 2 };
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() == radius && dz.abs() == radius && (roll >> (dx + dz + 8)) % 2 == 0 {
                    continue;
                }
                let at = IVec3::new(pos.x + dx, top + dy, pos.z + dz);
                if !world.is_resident(at) {
                    continue;
                }
                let id = world.get_block(at);
                if id.is_air() || crate::block::is_leaves(id) {
                    let flowering = (roll >> ((dx * 3 + dz * 5 + dy * 7).rem_euclid(24))) % 4 == 0;
                    world.set_block_quiet(
                        at,
                        if flowering { FLOWERING_AZALEA_LEAVES } else { AZALEA_LEAVES },
                    );
                    changed.push(at);
                    // Raízes pendentes sob a borda da copa.
                    if dy == -1 && (dx.abs() == 2 || dz.abs() == 2) {
                        let under = at + IVec3::new(0, -1, 0);
                        if world.is_resident(under)
                            && world.get_block(under).is_air()
                            && (roll >> ((dx - dz).rem_euclid(20))) % 3 == 0
                        {
                            world.set_block_quiet(under, HANGING_ROOTS);
                            changed.push(under);
                        }
                    }
                }
            }
        }
    }
    changed
}

/// Variante colocada pelo jogador: cristal aponta para fora da face
/// clicada, gotejamento sobe/desce conforme a face, folhas olham
/// para onde o jogador olha. `None` = colocação recusada.
pub fn placement(block: BlockId, normal: IVec3, facing: u8) -> Option<BlockId> {
    if Bud::from_id(block).is_some() {
        let face = face_from_normal(normal)?;
        return Some(Bud { stage: 3, facing: face }.id());
    }
    if Pointed::from_id(block).is_some() {
        // Face de cima do apoio: estalagmite; teto: estalactite;
        // parede: decide pelo apoio (a casca confere o suporte).
        return Some(
            Pointed {
                up: normal.y >= 0,
                thickness: Thickness::Tip,
            }
            .id(),
        );
    }
    if BigDripleaf::from_id(block).is_some() {
        return Some(BigDripleaf { facing, tilt: 0 }.id());
    }
    if SmallDripleaf::from_id(block).is_some() {
        return Some(SmallDripleaf { facing, upper: false }.id());
    }
    Some(block)
}

/// A colocação manual tem apoio válido na posição alvo?
pub fn placement_supported(world: &World, pos: IVec3, block: BlockId) -> bool {
    if !is_cavern_block(block) {
        return true;
    }
    // Folha pequena ocupa duas células: a de cima precisa estar livre.
    if SmallDripleaf::from_id(block).is_some()
        && !world.get_block(pos + IVec3::new(0, 1, 0)).is_air()
    {
        return false;
    }
    // Testa o apoio como se já estivesse colocado, sem escrever.
    let below = pos + IVec3::new(0, -1, 0);
    let above = pos + IVec3::new(0, 1, 0);
    if let Some(b) = Bud::from_id(block) {
        let d = FACE_DIRS[b.facing as usize];
        return full_face_support(world, pos + IVec3::new(-d.x, -d.y, -d.z));
    }
    if let Some(p) = Pointed::from_id(block) {
        let support = if p.up { below } else { above };
        let s = world.get_block(support);
        return full_face_support(world, support)
            || Pointed::from_id(s).is_some_and(|q| q.up == p.up);
    }
    match block {
        HANGING_ROOTS | SPORE_BLOSSOM => full_face_support(world, above),
        MOSS_CARPET | AZALEA | FLOWERING_AZALEA => world.is_solid(below),
        _ if BigDripleaf::from_id(block).is_some() => {
            stem_facing(world.get_block(below)).is_some()
                || matches!(world.get_block(below), MOSS_BLOCK | crate::block::CLAY)
                || full_face_support(world, below)
        }
        _ if SmallDripleaf::from_id(block).is_some() => {
            matches!(world.get_block(below), MOSS_BLOCK | crate::block::CLAY)
                || full_face_support(world, below)
        }
        _ => true,
    }
}
