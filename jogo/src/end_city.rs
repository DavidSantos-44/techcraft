//! Materiais e compilação dos moldes locais do End, mais a cidade
//! nativa determinística das ilhas externas, preparada apenas em cena QA.
//! Streaming normal e planos do catálogo local não mudam.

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

    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn update_qa_identity(&self,sha:&mut crate::updater::Sha256){
        use crate::updater::Sha256;
        use crate::vanilla_structure::{BannerLayer,BannerLayers};
        fn len(s:&mut Sha256,n:usize){s.update(&(n as u64).to_le_bytes());}
        fn text(s:&mut Sha256,t:&str){len(s,t.len());s.update(t.as_bytes());}
        fn pos(s:&mut Sha256,p:IVec3){for v in [p.x,p.y,p.z]{s.update(&v.to_le_bytes());}}
        for d in self.size{sha.update(&d.to_le_bytes());}
        len(sha,self.columns.len());
        for column in &self.columns{
            len(sha,column.len());for (y,id) in column{sha.update(&y.to_le_bytes());sha.update(&id.0.to_le_bytes());}
        }
        len(sha,self.markers.len());for (p,name) in &self.markers{pos(sha,*p);text(sha,name);}
        len(sha,self.pending.len());for (p,state) in &self.pending{
            pos(sha,*p);text(sha,&state.name);len(sha,state.properties.len());
            for (k,v) in &state.properties{text(sha,k);text(sha,v);}
        }
        len(sha,self.banners.len());for (p,banner) in &self.banners{
            pos(sha,*p);text(sha,&banner.block);
            sha.update(&match banner.orientation{BannerOrientation::Standing(n)=>[0,n],BannerOrientation::North=>[1,0],BannerOrientation::East=>[2,0],BannerOrientation::South=>[3,0],BannerOrientation::West=>[4,0]});
            match &banner.layers{
                BannerLayers::Missing=>sha.update(&[0]),BannerLayers::Unsupported=>sha.update(&[1]),
                BannerLayers::Layers(layers)=>{sha.update(&[2]);len(sha,layers.len());for layer in layers.iter(){match layer{
                    BannerLayer::Modern{pattern,color}=>{sha.update(&[0]);text(sha,pattern);text(sha,color);}
                    BannerLayer::Legacy{pattern_code,color_id}=>{sha.update(&[1]);text(sha,pattern_code);sha.update(&[*color_id]);}
                }}}
            }
        }
    }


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

// ---- cidade nativa das ilhas externas ----
//
// Causa do defeito "só duas ilhas, sem cidade nem navio": a única
// cidade existente vinha dos moldes do JAR local, atrás de feature
// de compilação + variável de ambiente + mundo novo + JAR encontrado
// (render::shell_ui). Sem qualquer elo, o gerador normal só fazia as
// ilhas com coro e o baú legado. A cidade abaixo é procedural,
// determinística por seed, preservada como preparação descartável.
// Não carimbar o streaming normal: uma estrutura nova num save antigo
// não certifica progresso, e a recompensa legada duplicaria élitros.
// A preparação grava todos os chunks da geometria e os oito centros
// legados, com tombstones de baús, sem mudar envelope ou catálogo.

/// Marcadores de entidade/loot de uma cidade nativa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeCityMarkers {
    pub island: usize,
    /// Moldura com élitros na cabine do navio.
    pub frame: crate::item_frame::ItemFrame,
    /// Célula acima de cada baú de tesouro (torre, torre menor, navio).
    pub treasure_markers: Vec<IVec3>,
    /// Célula de cada shulker sentinela.
    pub sentries: Vec<IVec3>,
}

fn native_hash(seed: u64, island: usize, salt: u64) -> u64 {
    let mut h = seed
        ^ (island as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Rotação da cidade: escolhe a direção que mantém o eixo
/// torre→ponte→torre→navio longe do gateway externo e do desembarque
/// (a ilha do gateway não pode ter a ponte cortada pela estrutura do
/// portal). Empate: direção para fora do centro, depois a seed.
fn native_turn(seed: u64, island: usize, cx: i32, cz: i32) -> usize {
    let gateway = crate::endgame::EndGatewayPair::for_seed(seed);
    let outward = if cx.abs() >= cz.abs() {
        if cx >= 0 { 0 } else { 2 }
    } else if cz >= 0 {
        1
    } else {
        3
    };
    let local = |turn: usize, p: IVec3| {
        let (dx, dz) = (p.x - cx, p.z - cz);
        match turn {
            0 => (dx, dz),
            1 => (dz, -dx),
            2 => (-dx, -dz),
            _ => (-dz, dx),
        }
    };
    let rect_dist = |turn: usize, p: IVec3| {
        let (u, v) = local(turn, p);
        let du = (-7 - u).max(u - 39).max(0);
        let dv = (-7 - v).max(v - 7).max(0);
        du * du + dv * dv
    };
    let gateway_clearance = |turn: usize| {
        [gateway.outer, gateway.outer_landing]
            .into_iter()
            .map(|p| rect_dist(turn, p))
            .min()
            .unwrap_or(0)
    };
    // Também evita apontar o navio para a ilha/cidade vizinha.
    let neighbor_clearance = |turn: usize| {
        crate::endgame::outer_islands(seed)
            .into_iter()
            .enumerate()
            .filter(|&(other, _)| other != island)
            .map(|(_, (ox, oz, _, _))| rect_dist(turn, IVec3::new(ox, 0, oz)))
            .min()
            .unwrap_or(0)
    };
    (0..4)
        .max_by_key(|&turn| {
            (
                gateway_clearance(turn),
                neighbor_clearance(turn),
                usize::from(turn == outward),
                native_hash(seed, island, 0x7E12 + turn as u64),
            )
        })
        .unwrap_or(0)
}

struct NativeBuilder {
    cx: i32,
    cz: i32,
    top: i32,
    turn: usize,
    gateway: crate::endgame::EndGatewayPair,
    cells: std::collections::BTreeMap<(i32, i32, i32), BlockId>,
}

impl NativeBuilder {
    fn world(&self, u: i32, y: i32, v: i32) -> IVec3 {
        let (dx, dz) = match self.turn {
            0 => (u, v),
            1 => (-v, u),
            2 => (-u, -v),
            _ => (v, -u),
        };
        IVec3::new(self.cx + dx, self.top + y, self.cz + dz)
    }

    fn facing_plus_u(&self) -> u8 {
        [2, 1, 3, 0][self.turn]
    }
    fn facing_minus_u(&self) -> u8 {
        [3, 0, 2, 1][self.turn]
    }

    fn put(&mut self, u: i32, y: i32, v: i32, id: BlockId) {
        // Coluna central é do pedestal/baú legado da ilha.
        if u == 0 && v == 0 {
            return;
        }
        let p = self.world(u, y, v);
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return;
        }
        // Nunca ocupa o gateway externo nem o desembarque da pérola.
        for reserved in [self.gateway.outer, self.gateway.outer_landing] {
            if (p.x - reserved.x).abs() <= 3
                && (p.z - reserved.z).abs() <= 3
                && p.y <= self.top + 16
            {
                return;
            }
        }
        self.cells.insert((p.x, p.y, p.z), id);
    }

    fn fill(&mut self, u0: i32, u1: i32, y0: i32, y1: i32, v0: i32, v1: i32, id: BlockId) {
        for u in u0..=u1 {
            for y in y0..=y1 {
                for v in v0..=v1 {
                    self.put(u, y, v, id);
                }
            }
        }
    }

    /// Torre oca com cantos de pilar, faixa de tijolos, janelas de
    /// vidro magenta, pisos internos e telhado com parapeito/varas.
    fn tower(&mut self, uc: i32, half: i32, y_base: i32, y_roof: i32, floors: &[i32]) {
        let (u0, u1, v0, v1) = (uc - half, uc + half, -half, half);
        // Interior livre (limpa coro/terreno que nasceria dentro).
        self.fill(u0 + 1, u1 - 1, y_base, y_roof - 1, v0 + 1, v1 - 1, b::AIR);
        for y in y_base..y_roof {
            for u in u0..=u1 {
                for v in [v0, v1] {
                    let corner = u == u0 || u == u1;
                    let id = if corner {
                        b::PURPUR_PILLAR_Y
                    } else if y % 6 == 0 {
                        b::END_STONE_BRICKS
                    } else if u == uc && y % 6 == 3 {
                        b::MAGENTA_GLASS
                    } else {
                        b::PURPUR_BLOCK
                    };
                    self.put(u, y, v, id);
                }
            }
            for v in v0 + 1..v1 {
                for u in [u0, u1] {
                    let id = if y % 6 == 0 {
                        b::END_STONE_BRICKS
                    } else if v.abs() == half - 1 && y % 6 == 3 {
                        b::MAGENTA_GLASS
                    } else {
                        b::PURPUR_BLOCK
                    };
                    self.put(u, y, v, id);
                }
            }
        }
        for &fy in floors {
            self.fill(u0 + 1, u1 - 1, fy, fy, v0 + 1, v1 - 1, b::PURPUR_BLOCK);
        }
        // Telhado: laje saliente, parapeito e varas do End nos cantos.
        self.fill(u0 - 1, u1 + 1, y_roof, y_roof, v0 - 1, v1 + 1, b::PURPUR_SLAB);
        for u in u0 - 1..=u1 + 1 {
            for v in [v0 - 1, v1 + 1] {
                self.put(u, y_roof + 1, v, b::PURPUR_SLAB);
            }
        }
        for v in v0..=v1 {
            for u in [u0 - 1, u1 + 1] {
                self.put(u, y_roof + 1, v, b::PURPUR_SLAB);
            }
        }
        for u in [u0 - 1, u1 + 1] {
            for v in [v0 - 1, v1 + 1] {
                self.put(u, y_roof + 2, v, BlockId(b::END_ROD.0 + 4));
            }
        }
    }

    fn bridge(&mut self, u0: i32, u1: i32, y: i32) {
        self.fill(u0, u1, y, y, -1, 1, b::PURPUR_BLOCK);
        self.fill(u0, u1, y + 1, y + 1, -2, -2, b::PURPUR_SLAB);
        self.fill(u0, u1, y + 1, y + 1, 2, 2, b::PURPUR_SLAB);
        self.fill(u0, u1, y + 1, y + 3, -1, 1, b::AIR);
        for u in [u0, u1] {
            for v in [-2, 2] {
                self.put(u, y + 2, v, BlockId(b::END_ROD.0 + 4));
            }
        }
        // Pilar de apoio no meio da ponte.
        let mid = (u0 + u1) / 2;
        for v in [-1, 1] {
            self.fill(mid, mid, y - 9, y - 1, v, v, b::PURPUR_PILLAR_Y);
        }
    }

    fn ladder(&mut self, u: i32, v: i32, y0: i32, y1: i32) {
        let id = b::ladder_block(self.facing_plus_u()).unwrap_or(b::PURPUR_BLOCK);
        for y in y0..=y1 {
            self.put(u, y, v, id);
        }
    }

    fn door(&mut self, u: i32, y: i32, v: i32) {
        self.put(u, y, v, b::AIR);
        self.put(u, y + 1, v, b::AIR);
    }
}

/// Geometria + marcadores da cidade de uma ilha externa. Pura e
/// determinística: mesma seed/ilhas, mesma cidade, em qualquer chunk.
fn native_city(seed: u64, island: usize) -> (Vec<(IVec3, BlockId)>, NativeCityMarkers) {
    let (cx, cz, top, _radius) = crate::endgame::outer_islands(seed)[island];
    let turn = native_turn(seed, island, cx, cz);
    let mut bld = NativeBuilder {
        cx,
        cz,
        top,
        turn,
        gateway: crate::endgame::EndGatewayPair::for_seed(seed),
        cells: Default::default(),
    };
    // Plataforma do pátio e fundação até a rocha da ilha.
    bld.fill(-6, 6, 1, 1, -6, 6, b::END_STONE_BRICKS);
    for u in [-6, 0, 6] {
        for v in [-6, 0, 6] {
            bld.fill(u, u, -4, 0, v, v, b::END_STONE_BRICKS);
        }
    }
    for u in [-6, 6] {
        for v in [-6, 6] {
            bld.put(u, 2, v, BlockId(b::END_ROD.0 + 4));
        }
    }
    // Torre principal sobre o centro da ilha (baú legado no térreo).
    bld.tower(0, 4, 2, 19, &[7, 13]);
    bld.door(-4, 2, 0);
    bld.door(4, 14, 0);
    bld.ladder(-3, 3, 2, 18);
    bld.put(-3, 7, 3, b::AIR);
    bld.put(-3, 13, 3, b::AIR);
    bld.put(-3, 14, -3, b::CHEST);
    // Ponte, torre menor suspensa e segunda ponte até o navio.
    bld.bridge(5, 10, 13);
    bld.tower(14, 3, 8, 19, &[7, 13]);
    bld.fill(11, 17, 7, 7, -3, 3, b::PURPUR_BLOCK);
    bld.fill(14, 14, -2, 6, 0, 0, b::PURPUR_PILLAR_Y);
    bld.door(11, 14, 0);
    bld.door(17, 14, 0);
    bld.ladder(12, 2, 8, 18);
    bld.put(12, 13, 2, b::AIR);
    bld.put(16, 8, -2, b::CHEST);
    bld.bridge(18, 22, 13);
    // Navio do End: casco afunilado, convés, cabine, mastro e proa.
    let half_width = |u: i32| match u {
        23 => 2,
        24..=33 => 3,
        34 => 2,
        35 => 1,
        _ => 0,
    };
    for u in 23..=36 {
        let hw = half_width(u);
        bld.fill(u, u, 8, 8, -hw.max(1) + 1, hw.max(1) - 1, b::PURPUR_BLOCK);
        for y in 9..=12 {
            for v in [-hw, hw] {
                bld.put(u, y, v, if y == 12 { b::PURPUR_PILLAR_Y } else { b::PURPUR_BLOCK });
            }
        }
        bld.fill(u, u, 12, 12, -hw, hw, b::PURPUR_BLOCK);
        bld.fill(u, u, 13, 15, -hw + 1, hw - 1, b::AIR);
    }
    // Cabine na popa: porta para a ponte, élitros na parede do fundo.
    bld.fill(24, 28, 13, 16, -2, -2, b::PURPUR_BLOCK);
    bld.fill(24, 28, 13, 16, 2, 2, b::PURPUR_BLOCK);
    bld.fill(24, 24, 13, 16, -1, 1, b::PURPUR_BLOCK);
    bld.fill(28, 28, 13, 16, -1, 1, b::PURPUR_BLOCK);
    bld.fill(24, 28, 17, 17, -2, 2, b::PURPUR_SLAB);
    bld.put(26, 15, -2, b::MAGENTA_GLASS);
    bld.put(26, 15, 2, b::MAGENTA_GLASS);
    bld.door(24, 13, 0);
    bld.put(27, 13, 2 - 1, b::AIR);
    bld.put(27, 13, 1, b::CHEST);
    bld.put(27, 13, -1, b::BREWING_STAND);
    for v in [-3, 3] {
        bld.fill(24, 28, 13, 13, v, v, b::PURPUR_SLAB);
    }
    // Mastro, verga, varas e cabeça de dragão na proa.
    bld.fill(31, 31, 13, 22, 0, 0, b::PURPUR_PILLAR_Y);
    let yard = if turn % 2 == 0 { b::PURPUR_PILLAR_Z } else { b::PURPUR_PILLAR_X };
    bld.fill(31, 31, 20, 20, -2, 2, yard);
    bld.put(31, 23, 0, BlockId(b::END_ROD.0 + 4));
    bld.put(36, 13, 0, BlockId(b::END_ROD.0 + 4));
    let head = b::dragon_head_block(true, bld.facing_plus_u());
    bld.put(37, 12, 0, head);

    let frame_at = bld.world(27, 14, 0);
    let markers = NativeCityMarkers {
        island,
        frame: crate::item_frame::ItemFrame::legacy(
            frame_at,
            bld.facing_minus_u(),
            crate::item_frame::FrameState::Elytra,
        ),
        treasure_markers: vec![
            bld.world(-3, 15, -3),
            bld.world(16, 9, -2),
            bld.world(27, 14, 1),
        ],
        sentries: vec![
            bld.world(0, 8, 0),
            bld.world(14, 8, 0),
            bld.world(32, 13, 0),
        ],
    };
    // O marcador do shulker do térreo cairia na coluna legada; usa a
    // célula ao lado, sobre o piso do segundo andar da torre.
    let mut markers = markers;
    markers.sentries[0] = bld.world(1, 8, 0);
    let cells = bld
        .cells
        .into_iter()
        .map(|((x, y, z), id)| (IVec3::new(x, y, z), id))
        .collect();
    (cells, markers)
}

/// Cache por (seed, ilha): gerar a lista de células uma vez, não a
/// cada chunk do streaming nem a cada chegada de marcador.
fn native_city_cached(
    seed: u64,
    island: usize,
) -> std::sync::Arc<(Vec<(IVec3, BlockId)>, NativeCityMarkers)> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(u64, usize), Arc<(Vec<(IVec3, BlockId)>, NativeCityMarkers)>>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(map) = cache.lock() {
        if let Some(hit) = map.get(&(seed, island)) {
            return Arc::clone(hit);
        }
    }
    let built = Arc::new(native_city(seed, island));
    if let Ok(mut map) = cache.lock() {
        if map.len() > 64 {
            map.clear();
        }
        map.insert((seed, island), Arc::clone(&built));
    }
    built
}

/// Ilhas que recebem cidade. As ilhas externas têm ângulo sorteado
/// na volta inteira e podem nascer coladas umas nas outras; cidade
/// em cada uma sobreporia torres/navios. A ilha do gateway (onde o
/// jogador desembarca) tem prioridade, depois as demais que estejam
/// longe o bastante das já aceitas.
pub fn native_city_islands(seed: u64) -> Vec<usize> {
    let islands = crate::endgame::outer_islands(seed);
    let landing = crate::endgame::EndGatewayPair::for_seed(seed).outer_landing;
    let gateway_island = (0..8)
        .min_by_key(|&i| {
            let (cx, cz, _, _) = islands[i];
            (cx - landing.x).pow(2) + (cz - landing.z).pow(2)
        })
        .unwrap_or(0);
    let mut order = vec![gateway_island];
    order.extend((0..8).filter(|&i| i != gateway_island));
    let mut accepted: Vec<usize> = Vec::new();
    for island in order {
        let (cx, cz, _, _) = islands[island];
        let far = accepted.iter().all(|&other| {
            let (ox, oz, _, _) = islands[other];
            (cx - ox).pow(2) + (cz - oz).pow(2) >= 64 * 64
        });
        if far {
            accepted.push(island);
        }
    }
    accepted.sort_unstable();
    accepted
}

/// Marcadores das cidades nativas da seed.
pub fn native_city_markers(seed: u64) -> Vec<NativeCityMarkers> {
    native_city_islands(seed)
        .into_iter()
        .map(|island| native_city_cached(seed, island).1.clone())
        .collect()
}

/// Carimba no chunk as partes das cidades que o intersectam. Custo
/// limitado: ilha longe do chunk nem gera a lista de células.
pub fn stamp_native_cities(seed: u64, chunk: &mut Chunk) -> usize {
    let (ox, oz) = chunk.pos.origin();
    let mut writes = 0;
    let islands = crate::endgame::outer_islands(seed);
    for island in native_city_islands(seed) {
        let (cx, cz, _top, _radius) = islands[island];
        // Extensão máxima da cidade a partir do centro da ilha: 39.
        if cx + 42 < ox || cx - 42 > ox + CHUNK_SIZE - 1 || cz + 42 < oz || cz - 42 > oz + CHUNK_SIZE - 1 {
            continue;
        }
        let city = native_city_cached(seed, island);
        for &(p, id) in &city.0 {
            let (lx, lz) = (p.x - ox, p.z - oz);
            if Chunk::in_bounds(lx, p.y, lz) {
                chunk.set(lx, p.y, lz, id);
                writes += 1;
            }
        }
    }
    writes
}

/// Conjunto de cena explicitamente novo, separado de qualquer save do jogador.
/// Os oito centros legados são materializados sem recompensa antiga e
/// marcados entregues antes de um jogador entrar. As formas de Muse
/// ficam nos chunks editados; nenhuma dependência de JAR/worker global.
#[cfg(any(test,feature="qa-native-end-procedural"))]
pub struct PreparedNativeEndQa {
    pub world: crate::world::World,
    pub endgame: crate::endgame::EndgameState,
    pub structures: crate::structures::StructureState,
}
#[cfg(any(test,feature="qa-native-end-procedural"))]
pub fn generate_native_end_qa_chunk(seed:u64,at:ChunkPos)->Chunk {
    let mut c=crate::generation::generate_final_chunk_without_legacy_rewards(seed,at);
    stamp_native_cities(seed,&mut c);
    crate::light::compute_chunk_light_ambient(&mut c,&crate::block::BlockRegistry::new(),
        |_|(b::AIR,9,0),Some(9));
    c.dirty=true;c.edited=true;c
}
#[cfg(any(test,feature="qa-native-end-procedural"))]
pub fn prepare_native_end_qa(base_seed:u64)->Option<PreparedNativeEndQa> {
    use crate::{dimension::Dimension,endgame::{self,EndgameState},structures::StructureState,world::World};
    let seed=Dimension::Final.seed_for(base_seed);
    let cities=native_city_markers(seed);
    if cities.is_empty(){return None;}
    let legacy=endgame::outer_island_chest_positions(seed);
    let mut chunks=std::collections::BTreeSet::new();
    for p in legacy {chunks.insert(ChunkPos::from_world(p.x,p.z));}
    for city in &cities {
        for &(p,_) in &native_city_cached(seed,city.island).0 {
            chunks.insert(ChunkPos::from_world(p.x,p.z));
        }
        for p in [city.frame.at,city.frame.support()].into_iter()
            .chain(city.treasure_markers.iter().copied()).chain(city.sentries.iter().copied()) {
            chunks.insert(ChunkPos::from_world(p.x,p.z));
        }
    }
    // Reject instead of returning a partial unproven scene.
    let mut world=World::new_dimension(base_seed,Dimension::Final);
    world.insert_chunks_batch(chunks.iter().map(|&at|generate_native_end_qa_chunk(seed,at)).collect());
    for &at in &chunks {install_native_markers(seed,at,&mut world);}
    let mut endgame=EndgameState::default();
    let sentries=install_native_sentries_resident(seed,&world,&mut endgame);
    if world.item_frames().len()!=cities.len()
        ||world.ship_treasures().len()!=cities.iter().map(|c|c.treasure_markers.len()).sum::<usize>()
        ||sentries!=cities.iter().map(|c|c.sentries.len()).sum::<usize>()
        ||legacy.into_iter().any(|p|b::is_chest(world.get_block(p))) {return None;}
    let structures=StructureState{delivered:legacy.into_iter().collect()};
    Some(PreparedNativeEndQa{world,endgame,structures})
}

/// Materializa uma cena nova de teste com entrada segura na cabine.
/// A rotina só existe no perfil QA e nunca importa/edita save existente.
#[cfg(feature="qa-native-end-procedural")]
pub fn prepare_native_end_qa_save(root:&std::path::Path,base_seed:u64)
    -> Result<crate::shell::WorldEntry,Box<dyn std::error::Error>> {
    use crate::{end_city_scene::ship_progression::ship_cabin_pose,math::Vec3,physics::{aabb_collides,Player},
        vanilla_data::recipe_discovery::DiscoverySave,save::{PlayerSave,SaveExtras,save_game_with_discoveries},
        shell::create_world_entry,survival::{GameMode,SurvivalState},weather::Weather};
    use std::{collections::HashMap,io::Write};
    // Never append to a player's existing directory or overwrite a save.
    std::fs::create_dir(root)?;
    let mut scene=prepare_native_end_qa(base_seed).ok_or("cidade procedural não validou")?;
    let mut pose=None;
    for &frame in scene.world.item_frames(){
        let center=frame.center();let mut feet=Vec::new();
        for dz in -12..=12 {for dx in -12..=12 {for dy in -12..=4 {
            let p=Vec3::new(frame.at.x as f32+0.5+dx as f32*0.25,
                frame.at.y as f32+dy as f32*0.25,frame.at.z as f32+0.5+dz as f32*0.25);
            let pl=Player::new(p);
            if (pl.eye()-center).length()>2.95||(pl.eye()-center).dot(frame.normal())<0.2 {continue;}
            let below=Player::new(p-Vec3::new(0.,0.10,0.));
            if !aabb_collides(&scene.world,pl.aabb())&&aabb_collides(&scene.world,below.aabb()){feet.push(p);}
        }}}
        feet.sort_by(|a,b|(*b-center).length().total_cmp(&(*a-center).length()));
        if let Some(p)=ship_cabin_pose(&scene.world,frame,&feet){pose=Some(p);break;}
    }
    let pose=pose.ok_or("não há cabine com posição alcançável")?;
    scene.endgame.boss_defeated=true;
    let mut s=SurvivalState::new();s.mode=GameMode::Survival;
    let p=PlayerSave::new(pose.pos,pose.yaw,pose.pitch,pose.pos,s);
    let entry=create_world_entry(&root.join("mundos"),"QA End procedural",base_seed,GameMode::Survival.name())?;
    let extras=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:Some(&scene.endgame),structures:Some(&scene.structures),brewing:None,wither:None,beacons:None};
    save_game_with_discoveries(base_seed,&scene.world,&p,&extras,&[],&Weather::new(base_seed),None,
        &DiscoverySave::default(),&entry.save_path)?;
    let g=crate::save::load_game(&entry.save_path)?;
    if g.base_seed!=base_seed||g.dimension!=crate::dimension::Dimension::Final
        ||g.structures.delivered.len()!=8||g.world.item_frames().len()!=scene.world.item_frames().len()
        ||g.player.as_ref().is_none_or(|p|p.pos!=pose.pos) {return Err("save preparado divergiu".into());}
    let mut marker=std::fs::OpenOptions::new().create_new(true).write(true)
        .open(root.join("qa-end-procedural.txt"))?;
    marker.write_all(b"TECHCRAFT QA END PROCEDURAL 1\n")?;
    Ok(entry)
}

/// Registra moldura/élitros e baús de tesouro quando o chunk do
/// marcador (ou do apoio/baú) entra no mundo. Idempotente: tombstone
/// da moldura e registro resolvido do tesouro impedem loot repetido.
pub fn install_native_markers(seed: u64, at: ChunkPos, world: &mut crate::world::World) -> usize {
    if world.dimension != crate::dimension::Dimension::Final || world.seed != seed {
        return 0;
    }
    let near = |p: IVec3| ChunkPos::from_world(p.x, p.z) == at;
    let mut installed = 0;
    for city in native_city_markers(seed) {
        if near(city.frame.at) || near(city.frame.support()) {
            installed += usize::from(world.register_ship_frame(city.frame));
        }
        for marker in city.treasure_markers {
            if near(marker) || near(marker + IVec3::new(0, -1, 0)) {
                installed += usize::from(world.register_ship_treasure(marker));
            }
        }
    }
    installed
}

/// Registra os shulkers das cidades cujos marcadores estão no chunk
/// que chegou. Mortos continuam no save e não revivem.
pub fn install_native_sentries(
    seed: u64,
    at: ChunkPos,
    world: &crate::world::World,
    end: &mut crate::endgame::EndgameState,
) -> usize {
    if world.dimension != crate::dimension::Dimension::Final || world.seed != seed {
        return 0;
    }
    native_city_markers(seed)
        .into_iter()
        .flat_map(|city| city.sentries)
        .filter(|&marker| ChunkPos::from_world(marker.x, marker.z) == at)
        .filter(|&marker| end.shulkers.register(world, marker))
        .count()
}

/// Variante para chunks já residentes (troca de dimensão/load).
pub fn install_native_sentries_resident(
    seed: u64,
    world: &crate::world::World,
    end: &mut crate::endgame::EndgameState,
) -> usize {
    if world.dimension != crate::dimension::Dimension::Final || world.seed != seed {
        return 0;
    }
    native_city_markers(seed)
        .into_iter()
        .flat_map(|city| city.sentries)
        .filter(|&marker| world.is_resident(marker))
        .filter(|&marker| end.shulkers.register(world, marker))
        .count()
}

/// Saque nativo dos baús da cidade quando a tabela vanilla local não
/// está disponível (sem JAR o baú não pode abrir vazio para sempre).
pub fn native_city_loot(
    roll: u64,
    registry: &crate::item::ItemRegistry,
) -> Vec<crate::item::ItemStack> {
    use crate::item::{
        ItemStack, ITEM_CHORUS_FRUIT, ITEM_DIAMOND, ITEM_EMERALD, ITEM_ENDER_PEARL,
        ITEM_GOLDEN_APPLE, ITEM_GOLD_INGOT, ITEM_IRON_INGOT,
    };
    let pick = |salt: u64, span: u64| 1 + ((roll >> salt) % span) as u8;
    let mut loot = vec![
        ItemStack::new(registry, ITEM_DIAMOND, pick(0, 4)),
        ItemStack::new(registry, ITEM_IRON_INGOT, pick(8, 8)),
        ItemStack::new(registry, ITEM_GOLD_INGOT, pick(16, 6)),
        ItemStack::new(registry, ITEM_EMERALD, pick(24, 4)),
        ItemStack::new(registry, ITEM_ENDER_PEARL, pick(32, 4)),
        ItemStack::new(registry, ITEM_CHORUS_FRUIT, pick(40, 6)),
    ];
    if roll % 3 == 0 {
        loot.push(ItemStack::new(registry, ITEM_GOLDEN_APPLE, 1));
    }
    // Molde espiga (~7% clássico da cidade do End).
    if crate::ferraria::template_roll(roll, 7) {
        loot.push(ItemStack::new(registry, crate::item::ITEM_TRIM_SPIRE, 1));
    }
    loot
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::ChunkPos;
    use crate::vanilla_structure::TemplateCell;

    /// Regressão do teste do David (Geral 24): ilhas externas sem
    /// cidade/navio. A cena explícita precisa entregar, por seed,
    /// cidade+navio+élitros+shulkers+baús em todas as ilhas, sem
    /// JAR — e o desembarque do gateway continua livre.
    #[test]
    fn cidade_nativa_qa_gera_em_todas_as_ilhas_externas() {
        use crate::dimension::Dimension;
        use crate::endgame::{build_gateway, gateway_landing, EndGatewayPair, EndgameState};
        use crate::world::World;
        for base_seed in [0u64, 1, 42, 20261223] {
            let seed = Dimension::Final.seed_for(base_seed);
            let cities = native_city_markers(seed);
            assert!(!cities.is_empty(), "seed {base_seed}: nenhuma cidade");
            let n = cities.len();
            // Antes (caminho sem cidade, hoje só a bancada QA): zero purpur.
            let (cx, cz, _top, _r) = crate::endgame::outer_islands(seed)[0];
            let legacy = crate::generation::generate_final_chunk_without_legacy_rewards(
                seed,
                ChunkPos::from_world(cx, cz),
            );
            assert_eq!(
                legacy.blocks().iter().filter(|&&id| id == b::PURPUR_BLOCK).count(),
                0,
                "seed {base_seed}: caminho legado/QA não pode ter cidade nativa"
            );
            let mut world = World::new_dimension(base_seed, Dimension::Final);
            let mut chunks = std::collections::BTreeSet::new();
            for city in &cities {
                for p in [city.frame.at, city.frame.support()]
                    .into_iter()
                    .chain(city.treasure_markers.iter().copied())
                    .chain(city.sentries.iter().copied())
                {
                    chunks.insert(ChunkPos::from_world(p.x, p.z));
                }
                // Geometria determinística e substancial por ilha.
                let (cells, again) = native_city(seed, city.island);
                assert_eq!(&again, city);
                let purpur = cells.iter().filter(|&&(_, id)| id == b::PURPUR_BLOCK).count();
                let heads = cells
                    .iter()
                    .filter(|&&(_, id)| (b::DRAGON_HEAD.0..=b::DRAGON_HEAD_LAST.0).contains(&id.0))
                    .count();
                assert!(purpur > 400, "seed {base_seed} ilha {}: só {purpur} purpur", city.island);
                assert_eq!(heads, 1, "seed {base_seed} ilha {}: proa do navio", city.island);
            }
            for &at in &chunks {
                world.insert_chunk(generate_native_end_qa_chunk(seed,at));
            }
            for &at in &chunks { install_native_markers(seed,at,&mut world); }
            let frames = world
                .item_frames()
                .iter()
                .filter(|f| f.state == crate::item_frame::FrameState::Elytra)
                .count();
            assert_eq!(frames, n, "seed {base_seed}: molduras com élitros");
            assert_eq!(world.ship_treasures().len(), 3 * n, "seed {base_seed}: baús de tesouro");
            let mut end = EndgameState::default();
            let sentries = install_native_sentries_resident(seed, &world, &mut end);
            if sentries != 3 * n {
                for city in &cities {
                    for &marker in &city.sentries {
                        eprintln!(
                            "seed {base_seed} ilha {} marcador {marker:?} bloco={:?} abaixo={:?} residente={}",
                            city.island,
                            world.get_block(marker),
                            world.get_block(marker + IVec3::new(0, -1, 0)),
                            world.is_resident(marker)
                        );
                    }
                }
            }
            assert_eq!(sentries, 3 * n, "seed {base_seed}: shulkers sentinelas");
            assert_eq!(install_native_sentries_resident(seed, &world, &mut end), 0);
            // Gateway continua utilizável com a cidade no lugar.
            let pair = EndGatewayPair::for_seed(seed);
            assert!(gateway_landing(&mut world, pair.outer_landing).is_some(),
                "seed {base_seed}: desembarque externo bloqueado pela cidade");
            assert!(build_gateway(&mut world, pair.outer).is_some(),
                "seed {base_seed}: gateway externo obstruído pela cidade");
            eprintln!(
                "END_CITY_NATIVA seed={base_seed} cidades={n} navios={n} elitros={frames} \
                 bau_tesouro={} shulkers={sentries}",
                world.ship_treasures().len()
            );
        }
    }

    #[test]
    fn procedural_end_prepared_never_duplicates_legacy_elytra_after_reopen(){
        use crate::{dimension::Dimension, endgame::{activate_outer_island_chests,outer_island_chest_positions},
            item::{ItemRegistry,ItemStack,ITEM_DIAMOND}, item_frame::FrameState,
            math::Vec3,save::{game_from_bytes,game_to_bytes_dimensions,SaveExtras},
            ship_treasure::{open_ship_treasure,Outcome}, world::World};
        let base=42;let seed=Dimension::Final.seed_for(base);
        let pos=outer_island_chest_positions(seed)[0];
        // Existing worlds and unaltered new streaming still use G25
        // legacy reward, not a silently regenerated city or frame.
        let mut common=World::new_dimension(base,Dimension::Final);
        common.ensure_chunk(ChunkPos::from_world(pos.x,pos.z));
        assert!(b::is_chest(common.get_block(pos)));
        assert!(common.item_frames().is_empty()&&common.ship_treasures().is_empty());
        assert!(!common.chunks().any(|c|c.blocks().contains(&b::PURPUR_BLOCK)));
        let mut scene=prepare_native_end_qa(base).expect("complete prepared geometry");
        let count=scene.world.item_frames().len();
        assert!(count>0);
        let treasure=scene.world.ship_treasures()[0].at;
        let frame=scene.world.item_frames()[0].at;
        let items=ItemRegistry::new();let mut chests=std::collections::HashMap::new();
        assert_eq!(open_ship_treasure(&mut scene.world,&mut chests,treasure,&items,|_|None),Outcome::Unavailable);
        assert_eq!(open_ship_treasure(&mut scene.world,&mut chests,treasure,&items,
            |_|Some(vec![ItemStack::new(&items,ITEM_DIAMOND,1)])),Outcome::Filled(1));
        assert!(scene.world.take_frame_elytra(frame));
        assert!(!scene.world.take_frame_elytra(frame));
        let legacy=outer_island_chest_positions(seed);
        for p in legacy {
            assert!(scene.structures.delivered.contains(&p));
            assert!(!b::is_chest(scene.world.get_block(p)));
            let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
            assert_eq!(activate_outer_island_chests(seed,&scene.world,&mut chests,&mut scene.structures.delivered,&items,center),0);
        }
        let (furnaces,buttons,enchanting,anvils)=(Default::default(),Default::default(),Default::default(),Default::default());
        let extras=|chests,endgame,structures|SaveExtras{furnaces:&furnaces,chests,
            button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,tech:None,village:None,
            endgame:Some(endgame),structures:Some(structures),brewing:None,wither:None,beacons:None};
        let bytes=game_to_bytes_dimensions(base,&scene.world,None,&extras(&chests,&scene.endgame,&scene.structures),&[]);
        let mut back=game_from_bytes(&bytes).expect("prepared End reopens");
        assert_eq!(back.structures,scene.structures);
        assert_eq!(back.world.item_frames().len(),count);
        assert_eq!(back.world.item_frames().iter().filter(|f|f.state==FrameState::Elytra).count(),count-1);
        assert!(!back.world.take_frame_elytra(frame));
        assert_eq!(open_ship_treasure(&mut back.world,&mut back.chests,treasure,&items,
            |_|panic!("resolved marker re-rolled")),Outcome::AlreadyResolved);
        for p in legacy {
            // Even a new chest at the old site is not a second reward.
            back.world.set_block_quiet(p,b::CHEST);
            assert_eq!(activate_outer_island_chests(seed,&back.world,&mut back.chests,&mut back.structures.delivered,&items,
                Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5)),0);
        }
        assert_eq!(back.chests.len(),1);
        let bytes2=game_to_bytes_dimensions(base,&back.world,None,&extras(&back.chests,&back.endgame,&back.structures),&[]);
        let reopened=game_from_bytes(&bytes2).unwrap();
        assert_eq!(reopened.structures.delivered.len(),8);
        assert_eq!(reopened.world.item_frames().iter().filter(|f|f.state==FrameState::Elytra).count(),count-1);
        assert_eq!(reopened.chests.len(),1);
        println!("NATIVE_END_QA_NO_DUPLICATE_OK seed=42 ships={count} legacy_tombstones=8 local_loot=1 reopens=2 default_unchanged=1");
    }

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
