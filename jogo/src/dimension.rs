//! Dimensões e portais (lógica pura, sem janela/GPU).
//!
//! Três dimensões: a principal (mundo normal, ciclo dia/noite), a
//! infernal (teto e chão de rocha infernal, mares de lava, névoa
//! vermelha, sem dia/noite, água evapora) e a final (ilha do vazio
//! com chefe dragão, céu escuro estrelado, sem dia/noite; ver
//! `endgame.rs`). Cada uma é um
//! `World` próprio, com seed derivada da seed base, chunks/streaming e
//! estado (fornalhas, baús, mobs...) separados — a casca guarda a
//! dimensão inativa num `DimensionState` e troca os dois ao viajar,
//! preservando jogador e inventário (que moram fora das dimensões).
//!
//! Portal no modelo clássico, contido: moldura de obsidiana a partir
//! de 4×5 (cantos opcionais), acesa com isqueiro, interior translúcido
//! que emite luz. Viajar escala as coordenadas 8:1 (principal →
//! infernal divide, volta multiplica), com limite seguro de mundo
//! para a posição nunca sair da faixa jogável. Do outro lado, procura
//! um portal existente perto do destino; se não houver, constrói um
//! 4×5 novo em lugar seguro (com plataforma e cavidade escavada se
//! precisar). Quebrar a moldura apaga o interior.

use std::collections::{HashMap, HashSet};

use crate::alchemy::BrewingStandState;
use crate::block::{is_portal, BlockId, AIR, NETHERRACK, OBSIDIAN, PORTAL_X, PORTAL_Z};
use crate::chunk::{ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::drops::{DroppedItem, XpOrb};
use crate::enchant::{AnvilState, EnchantingState};
use crate::endgame::EndgameState;
use crate::fluid::FluidSystem;
use crate::furnace::FurnaceState;
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, Spawner};
use crate::redstone::Redstone;
use crate::storage::ChestState;
use crate::tech::TechState;
use crate::village::VillageState;
use crate::world::World;

/// Limite seguro de coordenada horizontal na dimensão principal.
/// A infernal usa 1/8 disso, então a escala 8:1 nunca estoura o
/// limite do outro lado. (O clássico usa 30 milhões; aqui o teto é
/// menor de propósito: posição do jogador é f32 e precisão importa.)
pub const WORLD_LIMIT: i32 = 1_000_000;
/// Escala de coordenadas principal:infernal (clássico).
pub const COORD_SCALE: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dimension {
    /// Mundo normal: superfície, dia/noite, água.
    Overworld,
    /// Dimensão infernal: teto/chão de rocha, lava, névoa vermelha.
    Infernal,
    /// Dimensão final: ilha do vazio, pilares/cristais e chefe dragão.
    Final,
}

impl Dimension {
    pub fn id(self) -> u8 {
        match self {
            Dimension::Overworld => 0,
            Dimension::Infernal => 1,
            Dimension::Final => 2,
        }
    }

    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Dimension::Overworld),
            1 => Some(Dimension::Infernal),
            2 => Some(Dimension::Final),
            _ => None,
        }
    }

    /// Par clássico do portal de obsidiana (principal ↔ infernal).
    /// A final não usa obsidiana: entra pelo portal da fortaleza e sai
    /// pelo portal de saída (ver `endgame.rs`); aqui ela volta para a
    /// principal, que é o destino de morte/retorno dela.
    pub fn other(self) -> Self {
        match self {
            Dimension::Overworld => Dimension::Infernal,
            Dimension::Infernal => Dimension::Overworld,
            Dimension::Final => Dimension::Overworld,
        }
    }

    /// Todas as dimensões, na ordem dos IDs (save/troca da casca).
    pub const ALL: [Dimension; 3] = [Dimension::Overworld, Dimension::Infernal, Dimension::Final];

    pub fn name(self) -> &'static str {
        match self {
            Dimension::Overworld => "mundo principal",
            Dimension::Infernal => "dimensao infernal",
            Dimension::Final => "dimensao final",
        }
    }

    /// Seed de geração desta dimensão, derivada da seed base do save:
    /// mesma seed base = mesma dimensão infernal, sempre.
    pub fn seed_for(self, base_seed: u64) -> u64 {
        match self {
            Dimension::Overworld => base_seed,
            Dimension::Infernal => {
                // SplitMix64 da seed base com sal próprio da dimensão.
                let mut h = base_seed ^ 0x1AFE_12A0_2026_1212;
                h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                h ^ (h >> 31)
            }
            Dimension::Final => {
                let mut h = base_seed ^ 0xF17A_12A0_2026_1212;
                h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                h ^ (h >> 31)
            }
        }
    }

    /// Limite horizontal seguro desta dimensão.
    pub fn coord_limit(self) -> i32 {
        match self {
            Dimension::Overworld => WORLD_LIMIT,
            Dimension::Infernal => WORLD_LIMIT / COORD_SCALE,
            Dimension::Final => WORLD_LIMIT,
        }
    }

    /// Luz ambiente (canal "céu") fixa, se a dimensão não tem céu:
    /// a infernal é sempre um lusco-fusco avermelhado, sem dia/noite.
    pub fn ambient_sky_light(self) -> Option<u8> {
        match self {
            Dimension::Overworld => None,
            Dimension::Infernal => Some(7),
            // Final: lusco-fusco frio fixo (dá para enxergar a ilha e
            // os endermen, sem virar dia).
            Dimension::Final => Some(9),
        }
    }

    /// Cor do céu/névoa fixa da dimensão, se ela não segue o ciclo
    /// dia/noite. Névoa vermelha escura na infernal.
    pub fn fixed_sky_color(self) -> Option<[f32; 3]> {
        match self {
            Dimension::Overworld => None,
            Dimension::Infernal => Some([0.32, 0.08, 0.06]),
            // Final: céu quase preto arroxeado (estrelas por cima).
            Dimension::Final => Some([0.03, 0.02, 0.08]),
        }
    }

    /// Multiplicador de luz do ambiente (tinge o canal "céu").
    pub fn fixed_light_color(self) -> Option<[f32; 3]> {
        match self {
            Dimension::Overworld => None,
            Dimension::Infernal => Some([0.85, 0.52, 0.44]),
            Dimension::Final => Some([0.62, 0.60, 0.78]),
        }
    }

    /// Água pode existir aqui? Na infernal ela evapora (clássico).
    pub fn water_evaporates(self) -> bool {
        self == Dimension::Infernal
    }
}

/// Coordenada de destino do portal de obsidiana (principal ↔
/// infernal), na escala 8:1 e presa ao limite seguro do destino. Y é
/// mantido (preso à altura do mundo), como no clássico. A dimensão
/// final não entra aqui: chegada/saída dela são fixas (endgame.rs).
pub fn travel_target(from: Dimension, pos: Vec3) -> Vec3 {
    let dest = from.other();
    let limit = dest.coord_limit() as f32;
    let (x, z) = match from {
        Dimension::Overworld => (pos.x / COORD_SCALE as f32, pos.z / COORD_SCALE as f32),
        Dimension::Infernal => (pos.x * COORD_SCALE as f32, pos.z * COORD_SCALE as f32),
        Dimension::Final => (pos.x, pos.z),
    };
    Vec3::new(
        x.clamp(-limit, limit),
        pos.y.clamp(2.0, WORLD_HEIGHT as f32 - 4.0),
        z.clamp(-limit, limit),
    )
}

/// Estado completo de uma dimensão inativa: mundo + tudo que é por
/// posição/entidade nela. A casca troca ativo ↔ inativo ao viajar;
/// jogador, inventário, vida e XP ficam fora (são do jogador).
pub struct DimensionState {
    pub dimension: Dimension,
    pub world: World,
    pub furnaces: HashMap<IVec3, FurnaceState>,
    pub chests: HashMap<IVec3, ChestState>,
    pub enchanting: HashMap<IVec3, EnchantingState>,
    pub anvils: HashMap<IVec3, AnvilState>,
    /// Suportes de poções colocados nesta dimensão.
    pub brewing: HashMap<IVec3, BrewingStandState>,
    pub mobs: Vec<Mob>,
    pub drops: Vec<DroppedItem>,
    pub falling: crate::falling_blocks::FallingRuntime,
    pub boats: crate::boat::BoatFleet,
    pub carts: crate::minecart::CartFleet,
    pub horses: crate::horse::HorseFleet,
    pub campfires: crate::campfire::Campfires,
    pub cod: crate::cod::CodFleet,
    pub orbs: Vec<XpOrb>,
    pub fluids: FluidSystem,
    pub redstone: Redstone,
    /// Tech unificada desta dimensão (máquinas e conduítes).
    pub tech: TechState,
    /// Vilas já materializadas nesta dimensão (aldeões/baús sem duplicar).
    pub village: VillageState,
    /// Progressão final desta dimensão (chefe/cristais/projéteis).
    pub endgame: EndgameState,
    /// Baús de estrutura já entregues nesta dimensão.
    pub structures: crate::structures::StructureState,
    /// Chefe wither vivo nesta dimensão (invocado pelo T de areia
    /// de almas + crânios; persiste no save v15).
    pub wither: Option<crate::wither::WitherBoss>,
    /// Faróis colocados e o efeito escolhido de cada um (v15).
    pub beacons: HashMap<IVec3, crate::beacon::BeaconState>,
    pub spawner: Spawner,
}

impl DimensionState {
    /// Dimensão nova e vazia a partir da seed base (terreno entra por
    /// streaming quando o jogador chegar lá).
    pub fn new(base_seed: u64, dimension: Dimension) -> Self {
        Self {
            dimension,
            world: World::new_dimension(base_seed, dimension),
            furnaces: HashMap::new(),
            chests: HashMap::new(),
            enchanting: HashMap::new(),
            anvils: HashMap::new(),
            brewing: HashMap::new(),
            mobs: Vec::new(),
            drops: Vec::new(),
            falling: crate::falling_blocks::FallingRuntime::default(),
            boats: crate::boat::BoatFleet::default(),
            carts: crate::minecart::CartFleet::default(),
            horses: crate::horse::HorseFleet::new(base_seed),
            campfires: crate::campfire::Campfires::default(),
            cod: crate::cod::CodFleet::default(),
            orbs: Vec::new(),
            fluids: FluidSystem::new(),
            redstone: Redstone::new(),
            tech: TechState::new(),
            village: VillageState::default(),
            endgame: EndgameState::default(),
            structures: crate::structures::StructureState::default(),
            wither: None,
            beacons: HashMap::new(),
            spawner: Spawner::new(dimension.seed_for(base_seed)),
        }
    }
}

// ---- portal ----

/// Eixo ao longo do qual o plano do portal corre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalAxis {
    /// Moldura no plano X/Y (largura em X, espessura em Z).
    X,
    /// Moldura no plano Z/Y (largura em Z, espessura em X).
    Z,
}

impl PortalAxis {
    pub fn portal_block(self) -> BlockId {
        match self {
            PortalAxis::X => PORTAL_X,
            PortalAxis::Z => PORTAL_Z,
        }
    }

    pub fn from_block(id: BlockId) -> Option<Self> {
        match id {
            PORTAL_X => Some(PortalAxis::X),
            PORTAL_Z => Some(PortalAxis::Z),
            _ => None,
        }
    }
}

/// Moldura de portal encontrada/criada. `min` é o canto inferior do
/// **interior** (menor coordenada no eixo do plano, menor Y, e a
/// coordenada fixa do plano). `width`/`height` incluem a moldura:
/// interior = (width−2) × (height−2), mínimo clássico 4×5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalFrame {
    pub axis: PortalAxis,
    pub min: IVec3,
    pub width: i32,
    pub height: i32,
}

pub const PORTAL_MIN_WIDTH: i32 = 4;
pub const PORTAL_MIN_HEIGHT: i32 = 5;
/// Teto contido do tamanho da moldura (o clássico aceita até 23×23;
/// aqui 10×10 já é portal gigante e mantém a busca de acender barata).
pub const PORTAL_MAX_SIZE: i32 = 10;

impl PortalFrame {
    pub fn interior_width(self) -> i32 {
        self.width - 2
    }
    pub fn interior_height(self) -> i32 {
        self.height - 2
    }

    /// Célula do interior por (deslocamento no eixo, altura).
    pub fn interior_cell(self, along: i32, up: i32) -> IVec3 {
        match self.axis {
            PortalAxis::X => IVec3::new(self.min.x + along, self.min.y + up, self.min.z),
            PortalAxis::Z => IVec3::new(self.min.x, self.min.y + up, self.min.z + along),
        }
    }

    pub fn interior_cells(self) -> Vec<IVec3> {
        let mut cells = Vec::new();
        for up in 0..self.interior_height() {
            for along in 0..self.interior_width() {
                cells.push(self.interior_cell(along, up));
            }
        }
        cells
    }

    /// Centro do interior (onde o jogador sai ao viajar).
    pub fn center(self) -> Vec3 {
        let c = self.interior_cell(self.interior_width() / 2, 0);
        Vec3::new(c.x as f32 + 0.5, self.min.y as f32, c.z as f32 + 0.5)
    }

    /// A moldura está íntegra neste mundo? Lados/topo/base de
    /// obsidiana (os quatro cantos não participam), interior livre
    /// (`allow_portal` aceita o interior já aceso, para revalidar um
    /// portal existente; sem ele, interior tem que ser ar).
    pub fn is_valid(self, world: &World, allow_portal: bool) -> bool {
        if self.width < PORTAL_MIN_WIDTH
            || self.height < PORTAL_MIN_HEIGHT
            || self.width > PORTAL_MAX_SIZE
            || self.height > PORTAL_MAX_SIZE
            || self.min.y < 1
            || self.min.y + self.interior_height() >= WORLD_HEIGHT
        {
            return false;
        }
        let (iw, ih) = (self.interior_width(), self.interior_height());
        // Interior livre (ou aceso com o bloco certo).
        for cell in self.interior_cells() {
            let id = world.get_block(cell);
            let ok = id.is_air()
                || (allow_portal && id == self.axis.portal_block());
            if !ok {
                return false;
            }
        }
        // Laterais da moldura.
        for up in 0..ih {
            if world.get_block(self.interior_cell(-1, up)) != OBSIDIAN
                || world.get_block(self.interior_cell(iw, up)) != OBSIDIAN
            {
                return false;
            }
        }
        // Base e topo.
        for along in 0..iw {
            if world.get_block(self.interior_cell(along, -1)) != OBSIDIAN
                || world.get_block(self.interior_cell(along, ih)) != OBSIDIAN
            {
                return false;
            }
        }
        true
    }
}

/// Procura uma moldura válida com o interior cobrindo `ignition`
/// (a célula onde o isqueiro acende). Prefere a menor moldura que
/// casa, nos dois eixos. None = não há moldura (isqueiro não faz nada).
fn visit_frames(world: &World, ignition: IVec3, mut visit:impl FnMut(PortalFrame)->bool) {
    for axis in [PortalAxis::X, PortalAxis::Z] {
        for width in PORTAL_MIN_WIDTH..=PORTAL_MAX_SIZE {
            for height in PORTAL_MIN_HEIGHT..=PORTAL_MAX_SIZE {
                let (iw, ih) = (width - 2, height - 2);
                // O interior tem que cobrir a célula de ignição.
                for along_off in 0..iw {
                    for up_off in 0..ih {
                        let min = match axis {
                            PortalAxis::X => IVec3::new(
                                ignition.x - along_off,
                                ignition.y - up_off,
                                ignition.z,
                            ),
                            PortalAxis::Z => IVec3::new(
                                ignition.x,
                                ignition.y - up_off,
                                ignition.z - along_off,
                            ),
                        };
                        let frame = PortalFrame { axis, min, width, height };
                        if frame.is_valid(world, false) && !visit(frame){return;}
                    }
                }
            }
        }
    }
}

pub fn find_frame(world: &World, ignition: IVec3) -> Option<PortalFrame> {
    let mut best:Option<PortalFrame>=None;
    visit_frames(world,ignition,|frame|{
        let area=frame.width*frame.height;
        if best.map(|b|area<b.width*b.height).unwrap_or(true){best=Some(frame);}
        true
    });
    best
}

fn fill_portal_frame(world:&mut World,frame:PortalFrame)->PortalFrame {
    let block=frame.axis.portal_block();
    for cell in frame.interior_cells(){world.set_block(cell,block);}
    frame
}

/// Acende o portal cuja moldura cobre `ignition`: preenche o interior
/// com o bloco de portal do eixo. Devolve a moldura acesa.
pub fn ignite_portal(world: &mut World, ignition: IVec3) -> Option<PortalFrame> {
    let frame=find_frame(world,ignition)?;
    Some(fill_portal_frame(world,frame))
}

/// Dispenser places fire in its exact front block in Java 1.21.1;
/// a portal is then formed by the original on-place behavior. Fire itself
/// is unrepresented here, so only the already-supported dry, unique
/// frame with an obsidian floor is admitted. No probing neighboring
/// ignition cells, no unloaded writes, no assumption about larger or
/// intersecting frames.
pub(crate) fn ignite_dispenser_portal_qa(world:&mut World,ignition:IVec3)->Option<PortalFrame>{
    if world.dimension==Dimension::Final||!world.is_resident(ignition)
        ||!world.get_block(ignition).is_air()
        ||world.get_block(ignition+IVec3::new(0,-1,0))!=OBSIDIAN{return None;}
    let mut frame=None;let mut ambiguous=false;
    visit_frames(world,ignition,|candidate|{
        if frame.is_some(){ambiguous=true;false}else{frame=Some(candidate);true}
    });
    if ambiguous{return None;}
    let frame=frame?;
    if !frame.interior_cells().iter().all(|&p|world.is_resident(p)){return None;}
    Some(fill_portal_frame(world,frame))
}

/// Moldura do portal aceso que contém `cell`, se o interior estiver
/// completo e a moldura íntegra.
pub fn portal_frame_at(world: &World, cell: IVec3) -> Option<PortalFrame> {
    let axis = PortalAxis::from_block(world.get_block(cell))?;
    let block = axis.portal_block();
    // Expande o retângulo contíguo de portal a partir da célula.
    let along_of = |p: IVec3| match axis {
        PortalAxis::X => p.x,
        PortalAxis::Z => p.z,
    };
    let (mut lo, mut hi) = (along_of(cell), along_of(cell));
    let (mut bottom, mut top) = (cell.y, cell.y);
    let cell_at = |along: i32, y: i32| match axis {
        PortalAxis::X => IVec3::new(along, y, cell.z),
        PortalAxis::Z => IVec3::new(cell.x, y, along),
    };
    while world.get_block(cell_at(lo - 1, cell.y)) == block {
        lo -= 1;
    }
    while world.get_block(cell_at(hi + 1, cell.y)) == block {
        hi += 1;
    }
    while world.get_block(cell_at(along_of(cell), bottom - 1)) == block {
        bottom -= 1;
    }
    while world.get_block(cell_at(along_of(cell), top + 1)) == block {
        top += 1;
    }
    let min = match axis {
        PortalAxis::X => IVec3::new(lo, bottom, cell.z),
        PortalAxis::Z => IVec3::new(cell.x, bottom, lo),
    };
    let frame = PortalFrame {
        axis,
        min,
        width: hi - lo + 3,
        height: top - bottom + 3,
    };
    // Interior inteiro aceso + moldura íntegra.
    if frame.is_valid(world, true)
        && frame.interior_cells().iter().all(|&c| world.get_block(c) == block)
    {
        Some(frame)
    } else {
        None
    }
}

/// Apaga portais cuja moldura quebrou perto de `changed` (bloco
/// quebrado/colocado). Devolve as células apagadas (para remesh).
/// Interior de portal válido não é tocado.
pub fn extinguish_broken_portals(world: &mut World, changed: IVec3) -> Vec<IVec3> {
    let mut removed = Vec::new();
    let mut visited: HashSet<IVec3> = HashSet::new();
    for dy in -2..=2 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let start = IVec3::new(changed.x + dx, changed.y + dy, changed.z + dz);
                if !is_portal(world.get_block(start)) || visited.contains(&start) {
                    continue;
                }
                if portal_frame_at(world, start).is_some() {
                    continue; // portal íntegro: não apaga
                }
                // Componente contíguo de portal do mesmo eixo: apaga tudo.
                let block = world.get_block(start);
                let mut stack = vec![start];
                while let Some(cell) = stack.pop() {
                    if !visited.insert(cell) || world.get_block(cell) != block {
                        continue;
                    }
                    world.set_block(cell, AIR);
                    removed.push(cell);
                    for d in [
                        IVec3::new(1, 0, 0),
                        IVec3::new(-1, 0, 0),
                        IVec3::new(0, 1, 0),
                        IVec3::new(0, -1, 0),
                        IVec3::new(0, 0, 1),
                        IVec3::new(0, 0, -1),
                    ] {
                        stack.push(cell + d);
                    }
                }
            }
        }
    }
    removed
}

/// Portal aceso existente mais perto de `target` (só chunks já
/// carregados/editados entram na busca — chunk gerado por seed não
/// tem portal, então não precisa gerar nada para procurar).
pub fn find_existing_portal(world: &World, target: Vec3, radius: i32) -> Option<PortalFrame> {
    let mut best: Option<(i64, PortalFrame)> = None;
    for pos in world.chunk_positions() {
        let (ox, oz) = pos.origin();
        // Chunk fora do raio de busca nem é varrido.
        let cx = (ox + CHUNK_SIZE / 2) as f32;
        let cz = (oz + CHUNK_SIZE / 2) as f32;
        if (cx - target.x).abs() > radius as f32 + CHUNK_SIZE as f32
            || (cz - target.z).abs() > radius as f32 + CHUNK_SIZE as f32
        {
            continue;
        }
        let Some(chunk) = world.chunk(pos) else { continue };
        for (i, &id) in chunk.blocks().iter().enumerate() {
            if !is_portal(id) {
                continue;
            }
            let lx = (i % CHUNK_SIZE as usize) as i32;
            let lz = ((i / CHUNK_SIZE as usize) % CHUNK_SIZE as usize) as i32;
            let y = (i / (CHUNK_SIZE as usize * CHUNK_SIZE as usize)) as i32;
            let cell = IVec3::new(ox + lx, y, oz + lz);
            if (cell.x as f32 - target.x).abs() > radius as f32
                || (cell.z as f32 - target.z).abs() > radius as f32
            {
                continue;
            }
            if let Some(frame) = portal_frame_at(world, cell) {
                let c = frame.center();
                let d = ((c.x - target.x) as i64).pow(2)
                    + ((c.z - target.z) as i64).pow(2)
                    + ((c.y - target.y) as i64).pow(2);
                if best.map(|(bd, _)| d < bd).unwrap_or(true) {
                    best = Some((d, frame));
                }
            }
        }
    }
    best.map(|(_, frame)| frame)
}

/// Constrói um portal 4×5 novo perto de `target` (destino sem portal
/// existente): procura coluna com chão e espaço, escava cavidade se
/// precisar, põe plataforma, moldura completa de obsidiana e acende.
/// Gera os chunks da área se ainda não existirem. Devolve a moldura.
pub fn create_portal(world: &mut World, target: Vec3) -> PortalFrame {
    let tx = (target.x.floor() as i32).clamp(
        -world.dimension.coord_limit() + 4,
        world.dimension.coord_limit() - 4,
    );
    let tz = (target.z.floor() as i32).clamp(
        -world.dimension.coord_limit() + 4,
        world.dimension.coord_limit() - 4,
    );
    // Garante terreno gerado ao redor para escolher o lugar e construir.
    let center = ChunkPos::from_world(tx, tz);
    for dz in -1..=1 {
        for dx in -1..=1 {
            world.ensure_chunk(center.offset(dx, dz));
        }
    }
    let want_y = (target.y.floor() as i32).clamp(6, WORLD_HEIGHT - 12);
    let base = if world.dimension == Dimension::Infernal {
        accessible_infernal_portal_site(world, tx, want_y, tz)
    } else {
        None
    }
    .or_else(|| fallback_portal_site(world, tx, want_y, tz))
    .unwrap_or(IVec3::new(tx, want_y, tz));
    // Interior 2×3 com base em `base` (canto inferior esquerdo do
    // interior), moldura 4×5 no eixo X, plataforma embaixo e respiro
    // dos dois lados do plano.
    let frame = PortalFrame {
        axis: PortalAxis::X,
        min: base,
        width: PORTAL_MIN_WIDTH,
        height: PORTAL_MIN_HEIGHT,
    };
    let platform = if world.dimension == Dimension::Infernal {
        NETHERRACK
    } else {
        OBSIDIAN
    };
    for dz in -1..=1 {
        for dx in -2..=3 {
            // Plataforma sob a moldura e respiro (ar) na altura do corpo.
            world.set_block(
                IVec3::new(base.x + dx, base.y - 1, base.z + dz),
                if dz == 0 { OBSIDIAN } else { platform },
            );
            for dy in 0..5 {
                let cell = IVec3::new(base.x + dx, base.y + dy, base.z + dz);
                if dz != 0 {
                    world.set_block(cell, AIR);
                }
            }
        }
    }
    // Moldura completa (com cantos) e interior aceso.
    for up in -1..=3 {
        for along in -1..=2 {
            let cell = frame.interior_cell(along, up);
            let is_frame = along == -1 || along == 2 || up == -1 || up == 3;
            world.set_block(
                cell,
                if is_frame { OBSIDIAN } else { PORTAL_X },
            );
        }
    }
    frame
}

// O gerador do Nether tem um teto grosso de rocha. Piso sólido, sem
// verificar o ar à frente, escolheria a última camada desse teto e
// cortaria só um cubículo. Prefira um piso com saída que já existia
// antes da plataforma; o fallback continua para áreas sem essa opção.
fn accessible_infernal_portal_site(world: &World, tx: i32, want_y: i32, tz: i32) -> Option<IVec3> {
    let mut best: Option<(i64, IVec3)> = None;
    for radius in 0..=8i32 {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() != radius && dz.abs() != radius {
                    continue;
                }
                let (x, z) = (tx + dx, tz + dz);
                let horizontal_cost = (dx as i64).pow(2) + (dz as i64).pow(2);
                for y in 4..WORLD_HEIGHT - 7 {
                    let cost = ((y - want_y) as i64).abs() * 4 + horizontal_cost;
                    if best.is_some_and(|(old, _)| cost >= old) {
                        continue;
                    }
                    // Pés da chegada e da plataforma estão no eixo X+1.
                    let cx = x + 1;
                    let open = |z| {
                        world.get_block(IVec3::new(cx, y, z)).is_air()
                            && world.get_block(IVec3::new(cx, y + 1, z)).is_air()
                    };
                    if !open(z) {
                        continue;
                    }
                    let safe_floor = |p| {
                        let id = world.get_block(p);
                        crate::block::is_full_cube(id) && world.registry.get(id).solid && id != crate::block::MAGMA
                    };
                    if !safe_floor(IVec3::new(cx, y - 1, z)) {
                        continue;
                    }
                    let access = [-1, 1].into_iter().any(|dir| {
                        // A plataforma termina numa célula de distância.
                        // Teste duas células naturais além, não um buraco
                        // que só parecia caminho antes de colocar o portal.
                        [2, 3].into_iter().all(|step| {
                            let zz = z + dir * step;
                            open(zz)
                                && safe_floor(IVec3::new(cx, y - 1, zz))
                                && dry_portal_exit_step(world, IVec3::new(cx, y, zz))
                        })
                    });
                    if access && !lava_perto_do_portal(world, x, y, z) {
                        best = Some((cost, IVec3::new(x, y, z)));
                    }
                }
            }
        }
        if best.is_some() && radius >= 2 {
            break;
        }
    }
    best.map(|(_, pos)| pos)
}

// A margem da cavidade original só cobre |dz| ≤ 1. Os dois passos
// naturais ficam além dela; lá, veja também a lava lateral junto aos
// pés, à cabeça ou ao piso. Executado só ao escolher um novo destino.
fn dry_portal_exit_step(world: &World, step: IVec3) -> bool {
    for dy in -1..=1 {
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            if crate::block::is_lava(world.get_block(step + IVec3::new(dx, dy, dz))) {
                return false;
            }
        }
    }
    true
}

fn lava_perto_do_portal(world: &World, x: i32, y: i32, z: i32) -> bool {
    for dy in -1..=5 {
        for dx in -2..=3 {
            for dz in -1..=1 {
                if crate::block::is_lava(world.get_block(IVec3::new(x + dx, y + dy, z + dz))) {
                    return true;
                }
            }
        }
    }
    false
}

fn fallback_portal_site(world: &World, tx: i32, want_y: i32, tz: i32) -> Option<IVec3> {
    let mut best: Option<(i64, IVec3)> = None; // (custo, base do interior)
    for radius in 0..=8i32 {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() != radius && dz.abs() != radius {
                    continue;
                }
                let (x, z) = (tx + dx, tz + dz);
                // Altura de chão utilizável mais perto do Y desejado:
                // varre a coluna por um vão de 5 com chão embaixo.
                for base_y in (4..WORLD_HEIGHT - 7).rev() {
                    let floor = world.get_block(IVec3::new(x, base_y - 1, z));
                    if !world.registry.get(floor).solid {
                        continue;
                    }
                    if lava_perto_do_portal(world, x, base_y, z) {
                        continue;
                    }
                    let cost = ((base_y - want_y) as i64).abs() * 4
                        + (dx as i64).pow(2)
                        + (dz as i64).pow(2);
                    if best.map(|(bc, _)| cost < bc).unwrap_or(true) {
                        best = Some((cost, IVec3::new(x, base_y, z)));
                    }
                    break; // um candidato por coluna basta
                }
            }
        }
        if best.is_some() && radius >= 2 {
            break;
        }
    }
    best.map(|(_, pos)| pos)
}

/// Temporizador de viagem pelo portal: ficar dentro do interior por
/// `travel_secs` (clássico: ~4 s no survival, instantâneo no
/// criativo) dispara a troca; depois de viajar, só rearma quando o
/// jogador sai do portal (senão voltaria na hora).
#[derive(Clone, Copy, Debug, Default)]
pub struct PortalTravel {
    pub inside_secs: f32,
    pub needs_exit: bool,
}

pub const PORTAL_TRAVEL_SECS: f32 = 4.0;

impl PortalTravel {
    /// Avança um passo; devolve true no instante de trocar de dimensão.
    pub fn tick(&mut self, inside_portal: bool, creative: bool, dt: f32) -> bool {
        if !inside_portal {
            self.inside_secs = 0.0;
            self.needs_exit = false;
            return false;
        }
        if self.needs_exit {
            return false;
        }
        if creative {
            self.needs_exit = true;
            self.inside_secs = 0.0;
            return true;
        }
        self.inside_secs += dt.max(0.0);
        if self.inside_secs >= PORTAL_TRAVEL_SECS - 0.001 {
            self.inside_secs = 0.0;
            self.needs_exit = true;
            return true;
        }
        false
    }
}

/// O jogador está dentro de um bloco de portal? (pés ou cabeça)
pub fn player_in_portal(world: &World, pos: Vec3) -> bool {
    is_portal(world.get_block(pos.block_pos()))
        || is_portal(world.get_block((pos + Vec3::new(0.0, 1.0, 0.0)).block_pos()))
}

#[cfg(test)]
mod dispenser_portal_qa_tests{
    use super::*;
    fn frame(world:&mut World,axis:PortalAxis,min:IVec3)->PortalFrame{
        let f=PortalFrame{axis,min,width:4,height:5};
        for i in -1..=f.interior_width(){
            for y in -1..=f.interior_height(){
                let edge=i==-1||i==f.interior_width()||y==-1||y==f.interior_height();
                world.set_block_quiet(f.interior_cell(i,y),if edge{OBSIDIAN}else{AIR});
            }
        }
        f
    }
    #[test]
    fn dispenser_portal_supported_both_axes_dimensions_refuses_middle_end_cross(){
        for dim in [Dimension::Overworld,Dimension::Infernal]{
            for axis in [PortalAxis::X,PortalAxis::Z]{
                let mut w=World::new_dimension(81,dim);let min=IVec3::new(8,150,8);
                let f=frame(&mut w,axis,min);
                assert!(ignite_dispenser_portal_qa(&mut w,min+IVec3::new(0,1,0)).is_none());
                assert_eq!(ignite_dispenser_portal_qa(&mut w,min),Some(f));
                assert!(f.interior_cells().iter().all(|&p|w.get_block(p)==f.axis.portal_block()));
                assert!(ignite_dispenser_portal_qa(&mut w,min).is_none());
            }
        }
        let min=IVec3::new(8,150,8);
        let mut w=World::new_dimension(81,Dimension::Final);let f=frame(&mut w,PortalAxis::X,min);
        assert!(ignite_dispenser_portal_qa(&mut w,min).is_none());assert!(f.interior_cells().iter().all(|&p|w.get_block(p).is_air()));
        let mut w=World::new(81);let a=frame(&mut w,PortalAxis::X,min);let b=frame(&mut w,PortalAxis::Z,min);
        assert!(a.is_valid(&w,false)&&b.is_valid(&w,false));
        assert!(ignite_dispenser_portal_qa(&mut w,min).is_none());assert!(w.get_block(min).is_air());
        println!("DISPENSER_PORTAL_CORE_OK axes=2 dimensions=2 valid=4 middle_refused=4 end_refused=1 cross_refused=1 repeated=4");
    }
}
