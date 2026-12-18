//! Materiais e compilação dos moldes locais do End. A cidade ainda não
//! é gerada automaticamente: decoração/loot/mobs pedem suas próprias fases.

use crate::block::{self as b, BlockId};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::math::IVec3;
use crate::texture as t;
use crate::vanilla_structure::{Template, TemplateState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StairShape {
    Straight,
    InnerLeft,
    InnerRight,
    OuterLeft,
    OuterRight,
}

pub fn purpur_stairs(facing: u8, upper: bool, shape: StairShape) -> Option<BlockId> {
    (facing < 4).then(|| {
        BlockId(b::PURPUR_STAIRS.0 + u16::from(facing) + 4 * u16::from(upper) + 8 * shape as u16)
    })
}

fn stairs_geometry(facing: u8, upper: bool, shape: u8) -> Vec<([f32; 3], [f32; 3])> {
    let (dy0, dy1, fy0, fy1) = if upper {
        (0.5, 1., 0., 0.5)
    } else {
        (0., 0.5, 0.5, 1.)
    };
    let (dx, dz) = b::facing_offset(facing);
    // (-dz,dx) é a direita de quem olha para a direção do degrau.
    let (rx, rz) = (-dz, dx);
    let h = |x: i32, z: i32| (x * dx + z * dz) > 0;
    let right = |x: i32, z: i32| (x * rx + z * rz) > 0;
    let mut boxes = Vec::with_capacity(4);
    boxes.push(([0., dy0, 0.], [1., dy1, 1.]));
    let mut mask = [false; 4];
    for iz in 0..2 {
        for ix in 0..2 {
            let (x, z) = (ix as i32 * 2 - 1, iz as i32 * 2 - 1);
            let front = h(x, z);
            let r = right(x, z);
            mask[iz * 2 + ix] = match shape {
                1 => front || !r,
                2 => front || r,
                3 => front && !r,
                4 => front && r,
                _ => front,
            };
        }
    }
    // Funde os quadrantes marcados numa meia face sempre que possível.
    if let Some(iz) = (0..2).find(|&iz| mask[iz * 2] && mask[iz * 2 + 1]) {
        let z = iz as f32 * 0.5;
        boxes.push(([0., fy0, z], [1., fy1, z + 0.5]));
        mask[iz * 2] = false;
        mask[iz * 2 + 1] = false;
    } else if let Some(ix) = (0..2).find(|&ix| mask[ix] && mask[ix + 2]) {
        let x = ix as f32 * 0.5;
        boxes.push(([x, fy0, 0.], [x + 0.5, fy1, 1.]));
        mask[ix] = false;
        mask[ix + 2] = false;
    }
    for (i, set) in mask.into_iter().enumerate() {
        if set {
            let (x, z) = ((i % 2) as f32 * 0.5, (i / 2) as f32 * 0.5);
            boxes.push(([x, fy0, z], [x + 0.5, fy1, z + 0.5]));
        }
    }
    boxes
}

pub fn shape_boxes(id: BlockId) -> Option<Vec<([f32; 3], [f32; 3])>> {
    if (b::PURPUR_STAIRS.0..b::END_ROD.0).contains(&id.0) {
        let n = (id.0 - b::PURPUR_STAIRS.0) as u8;
        return Some(stairs_geometry(n % 4, (n & 4) != 0, n / 8));
    }
    if (b::END_ROD.0..=b::END_ROD.0 + 5).contains(&id.0) {
        let axis = match id.0 - b::END_ROD.0 {
            0 | 1 => 2,
            2 | 3 => 0,
            _ => 1,
        };
        let mut lo = [0.375; 3];
        let mut hi = [0.625; 3];
        lo[axis] = 0.;
        hi[axis] = 1.;
        return Some(vec![(lo, hi)]);
    }
    None
}

pub fn pillar_tile(id: BlockId, face_axis: usize) -> Option<u16> {
    let axis = match id {
        b::PURPUR_PILLAR_X => 0,
        b::PURPUR_PILLAR_Y => 1,
        b::PURPUR_PILLAR_Z => 2,
        _ => return None,
    };
    Some(if face_axis == axis {
        t::TILE_PURPUR_PILLAR_TOP
    } else {
        t::TILE_PURPUR_PILLAR
    })
}

/// Não resolve os adereços sem implementação de inventário/forma.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Block(BlockId),
    Marker,
    Pending,
}

fn facing(s: &str) -> Option<u8> {
    Some(match s {
        "north" => 0,
        "south" => 1,
        "east" => 2,
        "west" => 3,
        _ => return None,
    })
}

pub fn resolve(s: &TemplateState) -> Option<State> {
    use crate::storage::{chest_block, ChestFacing, ChestHalf, ChestPose};
    let prop = |k: &str| s.properties.get(k).map(String::as_str);
    if prop("waterlogged") == Some("true") {
        // Mantém o estado pendente: não substitui água por recipiente seco.
        return (s.name == "minecraft:ender_chest").then_some(State::Pending);
    }
    Some(State::Block(match s.name.as_str() {
        "minecraft:air" => b::AIR,
        "minecraft:obsidian" => b::OBSIDIAN,
        "minecraft:end_stone_bricks" => b::END_STONE_BRICKS,
        "minecraft:purpur_block" => b::PURPUR_BLOCK,
        "minecraft:purpur_pillar" => match prop("axis")? {
            "x" => b::PURPUR_PILLAR_X,
            "y" => b::PURPUR_PILLAR_Y,
            "z" => b::PURPUR_PILLAR_Z,
            _ => return None,
        },
        "minecraft:purpur_slab" => match prop("type")? {
            "bottom" => b::PURPUR_SLAB,
            "top" => b::PURPUR_SLAB_TOP,
            "double" => b::PURPUR_SLAB_DOUBLE,
            _ => return None,
        },
        "minecraft:purpur_stairs" => {
            let upper = match prop("half")? {
                "top" => true,
                "bottom" => false,
                _ => return None,
            };
            let shape = match prop("shape")? {
                "straight" => StairShape::Straight,
                "inner_left" => StairShape::InnerLeft,
                "inner_right" => StairShape::InnerRight,
                "outer_left" => StairShape::OuterLeft,
                "outer_right" => StairShape::OuterRight,
                _ => return None,
            };
            purpur_stairs(facing(prop("facing")?)?, upper, shape)?
        }
        "minecraft:end_rod" => BlockId(
            b::END_ROD.0
                + u16::from(match prop("facing")? {
                    "up" => 4,
                    "down" => 5,
                    f => facing(f)?,
                }),
        ),
        "minecraft:magenta_stained_glass" => b::MAGENTA_GLASS,
        "minecraft:ladder" => b::ladder_block(facing(prop("facing")?)?)?,
        "minecraft:chest" if prop("type") == Some("single") => {
            let face = [
                ChestFacing::North,
                ChestFacing::South,
                ChestFacing::East,
                ChestFacing::West,
            ][facing(prop("facing")?)? as usize];
            chest_block(ChestPose {
                facing: face,
                half: ChestHalf::Single,
            })
        }
        // Estado físico existe; garrafas cheias são responsabilidade do marcador de sala.
        "minecraft:brewing_stand" => b::BREWING_STAND,
        "minecraft:structure_block" if prop("mode") == Some("data") => return Some(State::Marker),
        "minecraft:ender_chest" => {
            let face = [ChestFacing::North, ChestFacing::South, ChestFacing::East, ChestFacing::West]
                [facing(prop("facing")?)? as usize];
            crate::storage::ender_chest_block(face)
        }
        "minecraft:dragon_wall_head" => b::dragon_head_block(true, facing(prop("facing")?)?),
        name if crate::vanilla_structure::is_banner_state(name) => return Some(State::Pending),
        _ => return None,
    }))
}

/// Estado do bloco já rotacionado no catálogo, antes do carimbo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerOrientation {
    Standing(u8),
    North,
    East,
    South,
    West,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerDescriptor {
    pub block: String,
    pub orientation: BannerOrientation,
    pub layers: crate::vanilla_structure::BannerLayers,
}

impl BannerDescriptor {
    pub(crate) fn valid_base(&self) -> bool {
        use crate::vanilla_structure::token;
        let Some(name) = self.block.strip_prefix("minecraft:") else { return false; };
        match self.orientation {
            BannerOrientation::Standing(n) => n < 16 && !name.ends_with("_wall_banner")
                && name.strip_suffix("_banner").is_some_and(|c| token(c, 32)),
            _ => name.strip_suffix("_wall_banner").is_some_and(|c| token(c, 32)),
        }
    }

    fn from_state(state: &TemplateState, layers: &crate::vanilla_structure::BannerLayers) -> Option<Self> {
        use BannerOrientation::*;
        let orientation = if state.name.ends_with("_wall_banner") {
            match state.properties.get("facing")?.as_str() {
                "north" => North,
                "east" => East,
                "south" => South,
                "west" => West,
                _ => return None,
            }
        } else {
            Standing(state.properties.get("rotation")?.parse().ok()?)
        };
        let out = Self { block:state.name.clone(), orientation, layers:layers.clone() };
        out.valid_base().then_some(out)
    }
}

#[derive(Debug)]
pub struct BakedPiece {
    size: [i32; 3],
    /// Colunas x/z -> células y para carimbar sem percorrer a peça toda.
    columns: Vec<Vec<(i32, BlockId)>>,
    pub markers: Vec<(IVec3, String)>,
    pub pending: Vec<(IVec3, TemplateState)>,
    /// Metadados do molde para o futuro renderizador. Não carimba nem
    /// distribui a estampa antes de saber resolvê-la.
    pub banners: Vec<(IVec3, BannerDescriptor)>,
}

impl BakedPiece {
    pub fn dimensions(&self) -> [i32; 3] { self.size }

    pub fn compile(template: &Template) -> Result<Self, String> {
        let [sx, sy, sz] = template.size;
        if ![sx, sy, sz].into_iter().all(|d| (1..=64).contains(&d)) {
            return Err("tamanho de peça inválido".into());
        }
        let palette = template
            .palette
            .iter()
            .map(|s| {
                resolve(s).ok_or_else(|| {
                    format!(
                        "estado de cidade não suportado: {} {:?}",
                        s.name, s.properties
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut out = Self {
            size: template.size,
            columns: vec![Vec::new(); (sx * sz) as usize],
            markers: Vec::new(),
            pending: Vec::new(),
            banners: Vec::new(),
        };
        for cell in &template.cells {
            let [x, y, z] = cell.pos;
            if !(0..sx).contains(&x) || !(0..sy).contains(&y) || !(0..sz).contains(&z) {
                return Err("célula de peça fora da caixa".into());
            }
            let pos = IVec3::new(x, y, z);
            match palette
                .get(cell.state)
                .copied()
                .ok_or("paleta fora da caixa")?
            {
                State::Block(id) => out.columns[(z * sx + x) as usize].push((y, id)),
                State::Marker => {
                    if let Some(tag) = &cell.marker {
                        out.markers.push((pos, tag.clone()));
                    }
                }
                State::Pending => {
                    let state = &template.palette[cell.state];
                    if let Some(descriptor) = template.banners.get(&cell.pos)
                        .and_then(|layers| BannerDescriptor::from_state(state, layers)) {
                        out.banners.push((pos, descriptor));
                    }
                    out.pending.push((pos, state.clone()));
                }
            }
        }
        Ok(out)
    }

    /// Para geração, chamada com o chunk ainda novo, não para aplicar
    /// em save existente. `carve` decide se o ar do molde limpa terreno
    /// (peça base/fechada) ou preserva outra peça (sobreposições).
    pub fn stamp_chunk(&self, chunk: &mut Chunk, origin: IVec3, carve: bool) -> usize {
        self.visit_chunk_cells(chunk.pos, origin, carve, |x,y,z,id| chunk.set(x,y,z,id))
    }

    pub(crate) fn visit_chunk_cells(
        &self, at: ChunkPos, origin: IVec3, carve: bool,
        mut visit: impl FnMut(i32, i32, i32, BlockId),
    ) -> usize {
        let (ox, oz) = at.origin();
        let [sx, _, sz] = self.size;
        let bx = i64::from(ox) - i64::from(origin.x);
        let bz = i64::from(oz) - i64::from(origin.z);
        let overlap = |a: i64, len: i32| {
            let start = a.clamp(0, i64::from(len)) as i32;
            let end = (a + i64::from(CHUNK_SIZE)).clamp(0, i64::from(len)) as i32;
            start..end
        };
        let mut writes = 0;
        for z in overlap(bz, sz) {
            for x in overlap(bx, sx) {
                for &(dy, id) in &self.columns[(z * sx + x) as usize] {
                    if id.is_air() && !carve {
                        continue;
                    }
                    let Some(y) = origin.y.checked_add(dy) else {
                        continue;
                    };
                    if !(0..WORLD_HEIGHT).contains(&y) {
                        continue;
                    }
                    visit(
                        (i64::from(x) - bx) as i32,
                        y,
                        (i64::from(z) - bz) as i32,
                        id,
                    );
                    writes += 1;
                }
            }
        }
        writes
    }
}

/// Prepara as quatro rotações uma vez. O futuro gerador recebe apenas
/// material interno e colunas compiladas, não toca no ZIP por chunk.
pub fn load_baked_catalog(
    installed_jar: &std::path::Path,
) -> Result<std::collections::BTreeMap<String, [BakedPiece; 4]>, String> {
    crate::vanilla_structure::load_end_city_jar(installed_jar)?
        .into_iter()
        .map(|(name, t0)| {
            let t1 = t0.rotated_clockwise();
            let t2 = t1.rotated_clockwise();
            let t3 = t2.rotated_clockwise();
            let variants = [t0, t1, t2, t3]
                .iter()
                .map(BakedPiece::compile)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("{name}: {e}"))?;
            let [a, b, c, d]: [BakedPiece; 4] = variants
                .try_into()
                .map_err(|_| "catálogo do End sem quatro rotações")?;
            Ok((name, [a, b, c, d]))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::ChunkPos;
    use crate::vanilla_structure::TemplateCell;

    fn state(name: &str, fields: &[(&str, &str)]) -> TemplateState {
        TemplateState {
            name: format!("minecraft:{name}"),
            properties: fields
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    fn contains(boxes: &[([f32; 3], [f32; 3])], point: [f32; 3]) -> bool {
        boxes
            .iter()
            .any(|(a, b)| (0..3).all(|i| point[i] > a[i] && point[i] < b[i]))
    }

    #[test]
    fn quarenta_degraus_tem_caixas_distintas_e_rodam_com_o_modelo() {
        let mut tested = std::collections::BTreeSet::new();
        for (f, dir) in ["north", "south", "east", "west"].into_iter().enumerate() {
            for (upper, half) in [(false, "bottom"), (true, "top")] {
                for (shape, name, volume) in [
                    (StairShape::Straight, "straight", 0.75),
                    (StairShape::InnerLeft, "inner_left", 0.875),
                    (StairShape::InnerRight, "inner_right", 0.875),
                    (StairShape::OuterLeft, "outer_left", 0.625),
                    (StairShape::OuterRight, "outer_right", 0.625),
                ] {
                    let s = state(
                        "purpur_stairs",
                        &[("facing", dir), ("half", half), ("shape", name)],
                    );
                    let id = purpur_stairs(f as u8, upper, shape).unwrap();
                    assert!(tested.insert(id.0));
                    assert_eq!(resolve(&s), Some(State::Block(id)));
                    assert!(!b::is_full_cube(id));
                    let local = b::shape_boxes(id);
                    let v: f32 = local
                        .iter()
                        .map(|(a, b)| (0..3).map(|i| b[i] - a[i]).product::<f32>())
                        .sum();
                    assert_eq!(v, volume);
                    let rotated = purpur_stairs([2, 3, 1, 0][f], upper, shape).unwrap();
                    for x in [0.25, 0.75] {
                        for y in [0.25, 0.75] {
                            for z in [0.25, 0.75] {
                                assert_eq!(
                                    contains(&local, [x, y, z]),
                                    contains(&b::shape_boxes(rotated), [1. - z, y, x])
                                );
                            }
                        }
                    }
                }
            }
        }
        let north_left = b::shape_boxes(purpur_stairs(0, false, StairShape::OuterLeft).unwrap());
        assert!(contains(&north_left, [0.25, 0.75, 0.25]));
        assert!(!contains(&north_left, [0.75, 0.75, 0.25]));
        assert!(!contains(&north_left, [0.25, 0.75, 0.75]));
    }

    #[test]
    fn texturas_e_colisao_de_laje_pilar_vidro_e_vara() {
        let defs = b::BlockRegistry::new();
        let items = crate::item::ItemRegistry::new();
        for id in b::END_STONE_BRICKS.0..=b::MAGENTA_GLASS.0 {
            let d = defs.get(BlockId(id));
            assert!(d.solid);
            assert!(d.tiles.iter().all(|i| u32::from(*i) < t::TILE_BASE_COUNT));
            if let Some((drop, ..)) = d.drop {
                assert!(items.get(drop).is_some());
            }
        }
        assert!(contains(
            &b::shape_boxes(b::PURPUR_SLAB_TOP),
            [0.25, 0.75, 0.25]
        ));
        assert!(!contains(
            &b::shape_boxes(b::PURPUR_SLAB_TOP),
            [0.25, 0.25, 0.25]
        ));
        assert_eq!(
            pillar_tile(b::PURPUR_PILLAR_X, 0),
            Some(t::TILE_PURPUR_PILLAR_TOP)
        );
        assert_eq!(
            pillar_tile(b::PURPUR_PILLAR_X, 1),
            Some(t::TILE_PURPUR_PILLAR)
        );
        assert_eq!(defs.get(BlockId(b::END_ROD.0 + 4)).emission, 14);
        assert!(!defs.get(b::MAGENTA_GLASS).opaque);
    }

    #[test]
    fn cabeca_da_proa_preserva_direcao_ao_girar_molde() {
        let template = Template {
            size:[2,2,2], palette:vec![state("dragon_wall_head",&[("facing","north")])],
            cells:vec![TemplateCell {pos:[0,1,1],state:0,marker:None}],entities:vec![],banners:std::collections::BTreeMap::new(),
        };
        let turned=template.rotated_clockwise();
        let piece=BakedPiece::compile(&turned).unwrap();
        assert!(piece.pending.is_empty() && piece.markers.is_empty());
        let mut chunk=Chunk::new(ChunkPos::new(0,0));
        assert_eq!(piece.stamp_chunk(&mut chunk,IVec3::new(4,170,5),false),1);
        assert_eq!(b::dragon_head_pose(chunk.get(4,171,5)),Some((true,2)));
        assert!(resolve(&state("dragon_wall_head", &[("facing","up")])).is_none());
    }

    #[test]
    fn peça_corta_costura_em_quatro_chunks_e_separa_marcadores_sem_apagar_o_outro_lado() {
        let template = Template {
            size: [2, 2, 2],
            palette: vec![
                state("purpur_block", &[]),
                state("air", &[]),
                state("structure_block", &[("mode", "data")]),
                state("ender_chest", &[("facing","east"),("waterlogged","false")]),
            ],
            cells: vec![
                TemplateCell {
                    pos: [0, 0, 0],
                    state: 0,
                    marker: None,
                },
                TemplateCell {
                    pos: [1, 0, 0],
                    state: 0,
                    marker: None,
                },
                TemplateCell {
                    pos: [0, 0, 1],
                    state: 1,
                    marker: None,
                },
                TemplateCell {
                    pos: [1, 0, 1],
                    state: 0,
                    marker: None,
                },
                TemplateCell {
                    pos: [1, 1, 1],
                    state: 2,
                    marker: Some("Elytra".into()),
                },
                TemplateCell {
                    pos: [0, 1, 1],
                    state: 3,
                    marker: None,
                },
            ],
            banners: std::collections::BTreeMap::new(),
            entities: Vec::new(),
        };
        let b = BakedPiece::compile(&template).unwrap();
        assert_eq!(b.markers, vec![(IVec3::new(1, 1, 1), "Elytra".into())]);
        assert!(b.pending.is_empty());
        let origin = IVec3::new(-1, 160, -1);
        for (x, z, expected) in [(-1, -1, true), (0, -1, true), (-1, 0, false), (0, 0, true)] {
            let mut c = Chunk::new(ChunkPos::new(x, z));
            let (lx, lz) = (if x < 0 { 15 } else { 0 }, if z < 0 { 15 } else { 0 });
            c.set(lx, 160, lz, b::STONE);
            let ender = x == -1 && z == 0;
            assert_eq!(b.stamp_chunk(&mut c, origin, false), usize::from(expected) + usize::from(ender));
            assert_eq!(
                c.get(lx, 160, lz),
                if expected { b::PURPUR_BLOCK } else { b::STONE }
            );
            assert_eq!(b.stamp_chunk(&mut c, origin, true), 1 + usize::from(ender));
            assert_eq!(
                c.get(lx, 160, lz),
                if expected { b::PURPUR_BLOCK } else { b::AIR }
            );
            let chest = crate::storage::ender_chest_block(crate::storage::ChestFacing::East);
            assert_eq!(c.get(lx, 161, lz), if ender {chest} else {b::AIR});
            assert!(!b::is_chest(chest));
        }
    }
}
