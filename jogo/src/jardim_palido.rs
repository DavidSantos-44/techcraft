//! Jardim pálido completo: conjunto de madeira de carvalho pálido,
//! resina (aglomerado/tijolos/bloco), musgo pálido pendurado e em
//! tapete, flor-olho (fecha de dia, abre à noite) e muda. A base
//! (bioma, tronco 2×2, folhas, tábuas, bloco de musgo, coração e o
//! rangente) já existia em `mobs_novos.rs` (blocos 1700..=1704).
//! Código e desenho próprios; texturas dos arquivos do jogador em
//! runtime pelos nomes vanilla, com fallback procedural.
//!
//! IDs reservados desta frente: blocos e itens 2300..=2399. Os 100
//! blocos estão todos usados (ver layout abaixo); itens 2300..=2324
//! (2324 = ensopado de flor-olho, item próprio da união no merge
//! com a vela/corda). Tiles novos no fim do atlas em 1172..=1187
//! (16 tiles, deslocados +73 no merge).
//!
//! Limitações declaradas (orçamento de 100 IDs):
//! - Sem placa suspensa pálida (36 IDs) nem barco pálido (o sistema
//!   só tem barco de carvalho).
//! - Porta pálida não tem faixa "energizada" separada (16 IDs): a
//!   redstone abre/fecha o próprio estado aberto, como o portão.
//! - Lenha/lenha descascada só no eixo Y (tronco e descascado têm
//!   os três eixos, como o carvalho).
//! - Aglomerado de resina é de uma face só (o clássico é multiface).
//! - Musgo pendurado sem variante de ponta (tip).

use crate::block::BlockId;
use crate::item::ItemId;
use crate::math::IVec3;
use crate::world::World;

// ---- Layout de blocos 2300..=2399 ----------------------------------------
// Tronco pálido nos eixos X/Z (o Y é o 1700 de `mobs_novos`).
pub const PALE_LOG_X: BlockId = BlockId(2300);
pub const PALE_LOG_Z: BlockId = BlockId(2301);
// Tronco descascado: X, Y, Z.
pub const STRIPPED_LOG_FIRST: BlockId = BlockId(2302);
/// Lenha (casca em todas as faces) e lenha descascada, eixo Y.
pub const PALE_WOOD: BlockId = BlockId(2305);
pub const STRIPPED_WOOD: BlockId = BlockId(2306);
// Escada (direção 0..3) e laje (baixo/cima/dupla).
pub const STAIRS_FIRST: BlockId = BlockId(2307);
pub const SLAB_FIRST: BlockId = BlockId(2311);
pub const FENCE: BlockId = BlockId(2314);
// Portão: fechado 2315..=2318, aberto 2319..=2322 (direção 0..3).
pub const GATE_CLOSED_FIRST: BlockId = BlockId(2315);
pub const GATE_OPEN_FIRST: BlockId = BlockId(2319);
// Porta: metade × aberto × direção, mesma ordem da porta de carvalho
// (baixo fechada, cima fechada, baixo aberta, cima aberta).
pub const DOOR_FIRST: BlockId = BlockId(2323);
// Alçapão: metade × aberto × dobradiça, mesma ordem do de carvalho.
pub const TRAPDOOR_FIRST: BlockId = BlockId(2339);
pub const BUTTON_OFF: BlockId = BlockId(2355);
pub const BUTTON_ON: BlockId = BlockId(2356);
pub const PLATE_OFF: BlockId = BlockId(2357);
pub const PLATE_ON: BlockId = BlockId(2358);
// Placa: 16 rotações no piso + 4 de parede (como a de carvalho).
pub const SIGN_FIRST: BlockId = BlockId(2359);
pub const WALL_SIGN_FIRST: BlockId = BlockId(2375);
// Aglomerado de resina: direção do apoio (0 norte, 1 sul, 2 leste,
// 3 oeste, 4 cima, 5 baixo — o aglomerado gruda nessa face).
pub const RESIN_CLUMP_FIRST: BlockId = BlockId(2379);
pub const RESIN_BRICKS: BlockId = BlockId(2385);
pub const RESIN_BRICK_STAIRS_FIRST: BlockId = BlockId(2386);
pub const RESIN_BRICK_SLAB_FIRST: BlockId = BlockId(2390);
pub const RESIN_BRICK_WALL: BlockId = BlockId(2393);
pub const RESIN_BLOCK: BlockId = BlockId(2394);
pub const HANGING_MOSS: BlockId = BlockId(2395);
pub const MOSS_CARPET: BlockId = BlockId(2396);
pub const EYEBLOSSOM_CLOSED: BlockId = BlockId(2397);
pub const EYEBLOSSOM_OPEN: BlockId = BlockId(2398);
pub const SAPLING: BlockId = BlockId(2399);
pub const LAST: BlockId = SAPLING;

pub fn is_pale_block(id: BlockId) -> bool {
    (PALE_LOG_X.0..=LAST.0).contains(&id.0)
}

/// (descascado?, eixo 0=X 1=Y 2=Z) do tronco pálido, incluindo o
/// tronco Y original (1700). Lenha não entra (só Y, sem eixo).
pub fn log_state(id: BlockId) -> Option<(bool, u8)> {
    match id {
        PALE_LOG_X => Some((false, 0)),
        x if x == crate::mobs_novos::PALE_OAK_LOG => Some((false, 1)),
        PALE_LOG_Z => Some((false, 2)),
        x if (STRIPPED_LOG_FIRST.0..STRIPPED_LOG_FIRST.0 + 3).contains(&x.0) => {
            Some((true, (x.0 - STRIPPED_LOG_FIRST.0) as u8))
        }
        _ => None,
    }
}
pub fn log_block(stripped: bool, axis: u8) -> BlockId {
    match (stripped, axis % 3) {
        (false, 0) => PALE_LOG_X,
        (false, 1) => crate::mobs_novos::PALE_OAK_LOG,
        (false, _) => PALE_LOG_Z,
        (true, axis) => BlockId(STRIPPED_LOG_FIRST.0 + axis as u16),
    }
}
/// O que o machado faz neste bloco, se descasca (tronco e lenha).
pub fn stripped_of(id: BlockId) -> Option<BlockId> {
    if id == PALE_WOOD {
        return Some(STRIPPED_WOOD);
    }
    let (stripped, axis) = log_state(id)?;
    (!stripped).then(|| log_block(true, axis))
}

pub fn stairs(facing: u8) -> BlockId {
    BlockId(STAIRS_FIRST.0 + (facing % 4) as u16)
}
pub fn slab(position: u8) -> BlockId {
    BlockId(SLAB_FIRST.0 + position.min(2) as u16)
}
pub fn gate(open: bool, facing: u8) -> BlockId {
    let base = if open { GATE_OPEN_FIRST } else { GATE_CLOSED_FIRST };
    BlockId(base.0 + (facing % 4) as u16)
}
pub fn door(upper: bool, open: bool, facing: u8) -> BlockId {
    let group = (open as u16) * 8 + (upper as u16) * 4;
    BlockId(DOOR_FIRST.0 + group + (facing % 4) as u16)
}
pub fn is_door(id: BlockId) -> bool {
    (DOOR_FIRST.0..DOOR_FIRST.0 + 16).contains(&id.0)
}
pub fn trapdoor(top: bool, open: bool, facing: u8) -> BlockId {
    let group = (open as u16) * 8 + (top as u16) * 4;
    BlockId(TRAPDOOR_FIRST.0 + group + (facing % 4) as u16)
}
pub fn is_trapdoor(id: BlockId) -> bool {
    (TRAPDOOR_FIRST.0..TRAPDOOR_FIRST.0 + 16).contains(&id.0)
}
pub fn is_gate(id: BlockId) -> bool {
    (GATE_CLOSED_FIRST.0..GATE_OPEN_FIRST.0 + 4).contains(&id.0)
}
pub fn is_sign(id: BlockId) -> bool {
    (SIGN_FIRST.0..WALL_SIGN_FIRST.0 + 4).contains(&id.0)
}
pub fn resin_clump(support_dir: u8) -> BlockId {
    BlockId(RESIN_CLUMP_FIRST.0 + (support_dir % 6) as u16)
}
/// Direção do apoio do aglomerado (0..5), se for aglomerado.
pub fn is_resin_clump(id: BlockId) -> bool {
    (RESIN_CLUMP_FIRST.0..=RESIN_CLUMP_FIRST.0 + 5).contains(&id.0)
}

pub fn clump_dir(id: BlockId) -> Option<u8> {
    let n = id.0.checked_sub(RESIN_CLUMP_FIRST.0)?;
    (n < 6).then_some(n as u8)
}
pub fn resin_brick_stairs(facing: u8) -> BlockId {
    BlockId(RESIN_BRICK_STAIRS_FIRST.0 + (facing % 4) as u16)
}
pub fn resin_brick_slab(position: u8) -> BlockId {
    BlockId(RESIN_BRICK_SLAB_FIRST.0 + position.min(2) as u16)
}
pub fn is_eyeblossom(id: BlockId) -> bool {
    matches!(id, EYEBLOSSOM_CLOSED | EYEBLOSSOM_OPEN)
}

/// Deslocamento até o apoio, pela direção do aglomerado.
pub fn dir_offset(dir: u8) -> IVec3 {
    match dir % 6 {
        0 => IVec3::new(0, 0, -1),
        1 => IVec3::new(0, 0, 1),
        2 => IVec3::new(1, 0, 0),
        3 => IVec3::new(-1, 0, 0),
        4 => IVec3::new(0, 1, 0),
        _ => IVec3::new(0, -1, 0),
    }
}
/// Direção do apoio a partir da normal da face clicada (o bloco novo
/// fica do lado da normal; o apoio está no sentido contrário).
pub fn clump_dir_from_normal(normal: IVec3) -> Option<u8> {
    match (normal.x, normal.y, normal.z) {
        (0, 0, 1) => Some(0),
        (0, 0, -1) => Some(1),
        (-1, 0, 0) => Some(2),
        (1, 0, 0) => Some(3),
        (0, -1, 0) => Some(4),
        (0, 1, 0) => Some(5),
        _ => None,
    }
}

/// Nome vanilla do bloco (loot/modelo/textura dos arquivos do jogador).
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    Some(match id {
        PALE_LOG_X | PALE_LOG_Z => "pale_oak_log",
        x if (STRIPPED_LOG_FIRST.0..STRIPPED_LOG_FIRST.0 + 3).contains(&x.0) => {
            "stripped_pale_oak_log"
        }
        PALE_WOOD => "pale_oak_wood",
        STRIPPED_WOOD => "stripped_pale_oak_wood",
        x if (STAIRS_FIRST.0..STAIRS_FIRST.0 + 4).contains(&x.0) => "pale_oak_stairs",
        x if (SLAB_FIRST.0..SLAB_FIRST.0 + 3).contains(&x.0) => "pale_oak_slab",
        FENCE => "pale_oak_fence",
        x if is_gate(x) => "pale_oak_fence_gate",
        x if is_door(x) => "pale_oak_door",
        x if is_trapdoor(x) => "pale_oak_trapdoor",
        BUTTON_OFF | BUTTON_ON => "pale_oak_button",
        PLATE_OFF | PLATE_ON => "pale_oak_pressure_plate",
        x if (SIGN_FIRST.0..WALL_SIGN_FIRST.0).contains(&x.0) => "pale_oak_sign",
        x if (WALL_SIGN_FIRST.0..WALL_SIGN_FIRST.0 + 4).contains(&x.0) => {
            "pale_oak_wall_sign"
        }
        x if clump_dir(x).is_some() => "resin_clump",
        RESIN_BRICKS => "resin_bricks",
        x if (RESIN_BRICK_STAIRS_FIRST.0..RESIN_BRICK_STAIRS_FIRST.0 + 4).contains(&x.0) => {
            "resin_brick_stairs"
        }
        x if (RESIN_BRICK_SLAB_FIRST.0..RESIN_BRICK_SLAB_FIRST.0 + 3).contains(&x.0) => {
            "resin_brick_slab"
        }
        RESIN_BRICK_WALL => "resin_brick_wall",
        RESIN_BLOCK => "resin_block",
        HANGING_MOSS => "pale_hanging_moss",
        MOSS_CARPET => "pale_moss_carpet",
        EYEBLOSSOM_CLOSED => "closed_eyeblossom",
        EYEBLOSSOM_OPEN => "open_eyeblossom",
        SAPLING => "pale_oak_sapling",
        _ => return None,
    })
}

/// Item canônico de qualquer estado desta frente (drop/pegada/Toque
/// Suave), ou None fora da faixa.
pub fn item_for_block(id: BlockId) -> Option<ItemId> {
    use crate::item as it;
    Some(match id {
        PALE_LOG_X | PALE_LOG_Z => it::ITEM_PALE_OAK_LOG,
        x if (STRIPPED_LOG_FIRST.0..STRIPPED_LOG_FIRST.0 + 3).contains(&x.0) => {
            it::ITEM_STRIPPED_PALE_OAK_LOG
        }
        PALE_WOOD => it::ITEM_PALE_OAK_WOOD,
        STRIPPED_WOOD => it::ITEM_STRIPPED_PALE_OAK_WOOD,
        x if (STAIRS_FIRST.0..STAIRS_FIRST.0 + 4).contains(&x.0) => {
            it::ITEM_PALE_OAK_STAIRS
        }
        x if (SLAB_FIRST.0..SLAB_FIRST.0 + 3).contains(&x.0) => it::ITEM_PALE_OAK_SLAB,
        FENCE => it::ITEM_PALE_OAK_FENCE,
        x if is_gate(x) => it::ITEM_PALE_OAK_FENCE_GATE,
        x if is_door(x) => it::ITEM_PALE_OAK_DOOR,
        x if is_trapdoor(x) => it::ITEM_PALE_OAK_TRAPDOOR,
        BUTTON_OFF | BUTTON_ON => it::ITEM_PALE_OAK_BUTTON,
        PLATE_OFF | PLATE_ON => it::ITEM_PALE_OAK_PRESSURE_PLATE,
        x if is_sign(x) => it::ITEM_PALE_OAK_SIGN,
        x if clump_dir(x).is_some() => it::ITEM_RESIN_CLUMP,
        RESIN_BRICKS => it::ITEM_RESIN_BRICKS,
        x if (RESIN_BRICK_STAIRS_FIRST.0..RESIN_BRICK_STAIRS_FIRST.0 + 4).contains(&x.0) => {
            it::ITEM_RESIN_BRICK_STAIRS
        }
        x if (RESIN_BRICK_SLAB_FIRST.0..RESIN_BRICK_SLAB_FIRST.0 + 3).contains(&x.0) => {
            it::ITEM_RESIN_BRICK_SLAB
        }
        RESIN_BRICK_WALL => it::ITEM_RESIN_BRICK_WALL,
        RESIN_BLOCK => it::ITEM_RESIN_BLOCK,
        HANGING_MOSS => it::ITEM_PALE_HANGING_MOSS,
        MOSS_CARPET => it::ITEM_PALE_MOSS_CARPET,
        EYEBLOSSOM_CLOSED => it::ITEM_CLOSED_EYEBLOSSOM,
        EYEBLOSSOM_OPEN => it::ITEM_OPEN_EYEBLOSSOM,
        SAPLING => it::ITEM_PALE_OAK_SAPLING,
        _ => return None,
    })
}

// ---- Resina ao redor do coração ------------------------------------------

/// Faces do tronco onde a resina pode brotar: células de ar encostadas
/// em tronco/lenha pálidos (ou no próprio coração) num raio curto do
/// coração. Devolve (posição, direção do apoio).
pub fn resin_candidates(world: &World, heart: IVec3) -> Vec<(IVec3, u8)> {
    let mut out = Vec::new();
    for dy in -2..=2 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let pos = IVec3::new(heart.x + dx, heart.y + dy, heart.z + dz);
                if !world.get_block(pos).is_air() {
                    continue;
                }
                for dir in 0..6u8 {
                    let support = world.get_block(pos + dir_offset(dir));
                    if log_state(support).is_some()
                        || matches!(support, PALE_WOOD | STRIPPED_WOOD)
                        || support == crate::mobs_novos::CREAKING_HEART
                    {
                        out.push((pos, dir));
                        break;
                    }
                }
            }
        }
    }
    out
}

/// O rangente foi ferido/ativado: aglomerados de resina brotam no
/// tronco ao redor do coração (regra clássica aproximada: algumas
/// faces livres sorteadas, sem sobrescrever bloco existente).
/// Devolve as posições alteradas (remesh).
pub fn spawn_resin_around_heart(
    world: &mut World,
    heart: IVec3,
    roll: &mut dyn FnMut() -> u64,
) -> Vec<IVec3> {
    if world.get_block(heart) != crate::mobs_novos::CREAKING_HEART {
        return Vec::new();
    }
    let mut candidates = resin_candidates(world, heart);
    // Embaralha determinístico pelo sorteio do chamador e planta
    // 2..=5 aglomerados (o clássico espalha alguns por ativação).
    for i in (1..candidates.len()).rev() {
        let j = (roll() % (i as u64 + 1)) as usize;
        candidates.swap(i, j);
    }
    let want = 2 + (roll() % 4) as usize;
    let mut changed = Vec::new();
    for (pos, dir) in candidates.into_iter().take(want) {
        if world.is_resident(pos) && world.get_block(pos).is_air() {
            world.set_block(pos, resin_clump(dir));
            changed.push(pos);
        }
    }
    changed
}

/// O aglomerado continua grudado? (apoio sólido na direção dele)
pub fn clump_supported(world: &World, pos: IVec3) -> bool {
    let Some(dir) = clump_dir(world.get_block(pos)) else {
        return true;
    };
    world.is_solid(pos + dir_offset(dir))
}

// ---- Flor-olho ------------------------------------------------------------

/// Aberta à noite, fechada de dia. `sun` é a elevação do sol
/// (-1..1, como `DayCycle::sun_elevation`); o clássico abre ao
/// anoitecer e fecha ao amanhecer.
pub fn eyeblossom_open(sun: f32) -> bool {
    sun < 0.0
}

/// Acerta as flores-olho ao redor do centro para o horário atual
/// (varredura pequena, como os ovos de farejador). Devolve as
/// posições alteradas.
pub fn tick_eyeblossoms(world: &mut World, center: IVec3, sun: f32) -> Vec<IVec3> {
    #[cfg(feature="qa-eyeblossom-row")]
    { tick_eyeblossoms_row(world,center,sun) }
    #[cfg(not(feature="qa-eyeblossom-row"))]
    { tick_eyeblossoms_legacy(world,center,sun) }
}
#[cfg(any(test,not(feature="qa-eyeblossom-row")))]
fn tick_eyeblossoms_legacy(world: &mut World, center: IVec3, sun: f32) -> Vec<IVec3> {
    let want = if eyeblossom_open(sun) {
        EYEBLOSSOM_OPEN
    } else {
        EYEBLOSSOM_CLOSED
    };
    let mut changed = Vec::new();
    for dz in -16..=16 {
        for dy in -6..=6 {
            for dx in -16..=16 {
                let pos = IVec3::new(center.x + dx, center.y + dy, center.z + dz);
                let id = world.get_block(pos);
                if is_eyeblossom(id) && id != want {
                    world.set_block_quiet(pos, want);
                    changed.push(pos);
                }
            }
        }
    }
    changed
}

/// Same exact dz/dy/dx order, scan only resident chunk spans. Each
/// span uses one world lookup and reads a contiguous row of block IDs.
/// No spatial-index cache, feature change, scan-radius reduction, RNG,
/// mutation or light side effect before the original ordered edits.
#[cfg(any(test,feature="qa-eyeblossom-row"))]
fn tick_eyeblossoms_row(world:&mut World,center:IVec3,sun:f32)->Vec<IVec3>{
    use crate::chunk::{ChunkPos,CHUNK_SIZE,WORLD_HEIGHT};
    let (want,other)=if eyeblossom_open(sun){(EYEBLOSSOM_OPEN,EYEBLOSSOM_CLOSED)}
        else{(EYEBLOSSOM_CLOSED,EYEBLOSSOM_OPEN)};
    let (xmin,xmax)=(center.x-16,center.x+16);
    let (ymin,ymax)=((center.y-6).max(0),(center.y+6).min(WORLD_HEIGHT-1));
    let mut changed=Vec::new();
    for z in center.z-16..=center.z+16 {
        let lz=z.rem_euclid(CHUNK_SIZE);
        for y in ymin..=ymax {
            let mut x=xmin;
            while x<=xmax {
                let at=ChunkPos::from_world(x,z);
                let lx=x.rem_euclid(CHUNK_SIZE);
                let n=(CHUNK_SIZE-lx).min(xmax-x+1);
                if let Some(chunk)=world.chunk(at){
                    let i=(y*CHUNK_SIZE*CHUNK_SIZE+lz*CHUNK_SIZE+lx) as usize;
                    for (j,&id) in chunk.blocks()[i..i+n as usize].iter().enumerate(){
                        if id==other {changed.push(IVec3::new(x+j as i32,y,z));}
                    }
                }
                x+=n;
            }
        }
    }
    // Quiet flower state edits do not modify other blocks; applying the
    // identical ordered set preserves observers, dirty flags, and edits.
    for &p in &changed {world.set_block_quiet(p,want);}
    changed
}

// ---- Musgo pendurado --------------------------------------------------------

/// Pendura sob bloco sólido (folha, tronco, pedra...) ou sob outro
/// musgo pendurado, como a trepadeira do clássico.
pub fn hanging_moss_supported(world: &World, pos: IVec3) -> bool {
    let above = IVec3::new(pos.x, pos.y + 1, pos.z);
    world.get_block(above) == HANGING_MOSS || world.is_solid(above)
}

/// Um passo de crescimento (random tick): a ponta desce um bloco se
/// houver ar e a coluna não estiver longa demais. Devolve a posição
/// nova, se cresceu.
pub fn grow_hanging_moss(world: &mut World, pos: IVec3, roll: u64) -> Option<IVec3> {
    if world.get_block(pos) != HANGING_MOSS || roll % 4 != 0 {
        return None;
    }
    // Só a ponta cresce (embaixo não há outro musgo).
    let below = IVec3::new(pos.x, pos.y - 1, pos.z);
    if !world.get_block(below).is_air() {
        return None;
    }
    // Comprimento da coluna acima: teto clássico aproximado.
    let mut len = 1;
    let mut y = pos.y + 1;
    while world.get_block(IVec3::new(pos.x, y, pos.z)) == HANGING_MOSS && len < 12 {
        len += 1;
        y += 1;
    }
    if len >= 8 {
        return None;
    }
    world.set_block(below, HANGING_MOSS);
    Some(below)
}

/// Solo onde flor-olho, tapete e muda se apoiam (grama/terra/musgo).
pub fn pale_ground(id: BlockId) -> bool {
    matches!(
        id,
        crate::block::GRASS
            | crate::block::DIRT
            | crate::block::FARMLAND
            | crate::mobs_novos::PALE_MOSS_BLOCK
            | crate::cavernas::MOSS_BLOCK
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arena() -> World {
        let mut world = World::new(7);
        for x in -24..=24 {
            for z in -24..=24 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::GRASS);
            }
        }
        world
    }

    #[test]
    fn layout_2300_completo_e_nomes() {
        assert_eq!(PALE_LOG_X.0, 2300);
        assert_eq!(LAST.0, 2399);
        for raw in 2300..=2399u16 {
            let id = BlockId(raw);
            assert!(is_pale_block(id));
            assert!(vanilla_name(id).is_some(), "sem nome vanilla: {raw}");
            assert!(item_for_block(id).is_some(), "sem item: {raw}");
        }
        assert!(!is_pale_block(BlockId(2299)));
        assert!(!is_pale_block(BlockId(2400)));
        // Registro cobre a faixa inteira sem buraco.
        let registry = crate::block::BlockRegistry::new();
        assert_eq!(registry.len(), if cfg!(feature="qa-mycelium-native"){4206}else if cfg!(feature="qa-spawn-egg-spawner-profile"){4204}else if cfg!(feature="qa-hay-native"){4203}else if cfg!(feature="qa-stonecutter-native"){4198}else if cfg!(feature="qa-common-hopper-oriented-block"){4194}else if cfg!(feature="qa-end-chorus-runtime"){3780}else{crate::endgame::fortaleza::porta(true,true).0 as usize+1}); // cerco ate 3600 (fauna 3500) // betula até 3003
        for raw in 2300..=2399u16 {
            assert_ne!(registry.get(BlockId(raw)).name, "ar", "id {raw} sem def");
        }
    }

    #[test]
    fn estados_da_madeira_batem_com_o_sistema() {
        use crate::block as b;
        // Predicados genéricos enxergam a espécie pálida.
        assert_eq!(b::door_info(door(false, false, 2)), Some((false, false, 2)));
        assert_eq!(b::door_info(door(true, true, 3)), Some((true, true, 3)));
        assert_eq!(b::gate_info(gate(true, 1)), Some((true, 1)));
        assert_eq!(b::trapdoor_info(trapdoor(true, false, 0)), Some((true, false, 0)));
        assert_eq!(b::stairs_info(stairs(2)), Some((false, 2)));
        assert_eq!(b::stairs_info(resin_brick_stairs(3)), Some((true, 3)));
        assert_eq!(b::slab_half(slab(1)), Some(1));
        assert_eq!(b::slab_half(resin_brick_slab(2)), Some(2));
        assert!(b::is_log(PALE_LOG_X) && b::is_log(STRIPPED_LOG_FIRST));
        // Construtores "like" preservam a espécie.
        assert_eq!(b::door_block_like(door(false, false, 0), true, true, 1, false), door(true, true, 1));
        assert_eq!(b::gate_block_like(gate(false, 0), true, 2), gate(true, 2));
        assert_eq!(
            b::trapdoor_block_like(trapdoor(false, false, 0), true, true, 3),
            trapdoor(true, true, 3)
        );
        // Carvalho continua carvalho.
        assert_eq!(b::door_block_like(b::door_block(false, false, 0), true, true, 1, false), b::door_block(true, true, 1));
        // Machado descasca tronco e lenha, preservando o eixo.
        assert_eq!(stripped_of(crate::mobs_novos::PALE_OAK_LOG), Some(log_block(true, 1)));
        assert_eq!(stripped_of(PALE_LOG_Z), Some(log_block(true, 2)));
        assert_eq!(stripped_of(PALE_WOOD), Some(STRIPPED_WOOD));
        assert_eq!(stripped_of(STRIPPED_WOOD), None);
    }

    #[test]
    fn resina_brota_ao_redor_do_coracao() {
        let mut world = arena();
        // Tronco 2×2 com coração no meio, como o gerado.
        for y in 101..=108 {
            for dx in 0..2 {
                for dz in 0..2 {
                    world.set_block_quiet(
                        IVec3::new(10 + dx, y, dz),
                        crate::mobs_novos::PALE_OAK_LOG,
                    );
                }
            }
        }
        let heart = IVec3::new(10, 104, 0);
        world.set_block_quiet(heart, crate::mobs_novos::CREAKING_HEART);
        let mut roll = 0u64;
        let changed = spawn_resin_around_heart(&mut world, heart, &mut || {
            roll = roll.wrapping_mul(6364136223846793005).wrapping_add(1);
            roll >> 33
        });
        assert!((2..=5).contains(&changed.len()), "aglomerados: {}", changed.len());
        for pos in &changed {
            let id = world.get_block(*pos);
            assert!(clump_dir(id).is_some(), "não é aglomerado: {id:?}");
            assert!(clump_supported(&world, *pos), "sem apoio em {pos:?}");
            assert!((pos.x - heart.x).abs() <= 2 && (pos.y - heart.y).abs() <= 2);
        }
        // Sem coração, nada brota.
        let mut world = arena();
        assert!(spawn_resin_around_heart(&mut world, heart, &mut || 1).is_empty());
    }

    #[test]
    fn flor_olho_abre_a_noite_e_fecha_de_dia() {
        let mut world = arena();
        let pos = IVec3::new(3, 101, 3);
        world.set_block_quiet(pos, EYEBLOSSOM_CLOSED);
        // Meio-dia: continua fechada, sem mudança.
        assert!(tick_eyeblossoms(&mut world, IVec3::new(0, 101, 0), 0.9).is_empty());
        assert_eq!(world.get_block(pos), EYEBLOSSOM_CLOSED);
        // Noite: abre.
        let changed = tick_eyeblossoms(&mut world, IVec3::new(0, 101, 0), -0.5);
        assert_eq!(changed, vec![pos]);
        assert_eq!(world.get_block(pos), EYEBLOSSOM_OPEN);
        // Amanhecer: fecha de novo.
        let changed = tick_eyeblossoms(&mut world, IVec3::new(0, 101, 0), 0.2);
        assert_eq!(changed, vec![pos]);
        assert_eq!(world.get_block(pos), EYEBLOSSOM_CLOSED);
    }

    #[test]
    fn musgo_pendurado_cresce_e_para() {
        let mut world = arena();
        world.set_block_quiet(IVec3::new(0, 110, 0), crate::mobs_novos::PALE_OAK_LEAVES);
        let top = IVec3::new(0, 109, 0);
        world.set_block_quiet(top, HANGING_MOSS);
        assert!(hanging_moss_supported(&world, top));
        // Cresce para baixo com o sorteio certo; sem sorteio, não.
        assert_eq!(grow_hanging_moss(&mut world, top, 1), None);
        assert_eq!(grow_hanging_moss(&mut world, top, 4), Some(IVec3::new(0, 108, 0)));
        // Só a ponta cresce.
        assert_eq!(grow_hanging_moss(&mut world, top, 4), None);
        // Coluna longa para de crescer.
        for y in 101..=108 {
            world.set_block_quiet(IVec3::new(0, y, 0), HANGING_MOSS);
        }
        world.set_block_quiet(IVec3::new(0, 100, 0), crate::block::AIR);
        assert_eq!(grow_hanging_moss(&mut world, IVec3::new(0, 101, 0), 4), None);
    }

    #[test]
    fn receitas_do_conjunto_palido_e_resina() {
        use crate::crafting::{find_recipe, recipes};
        use crate::item as it;
        let all = recipes();
        let grid = |cells: &[Option<it::ItemId>]| {
            find_recipe(&all, cells, 3, 3).map(|r| (r.output, r.output_count))
        };
        let p = Some(it::ITEM_PALE_OAK_PLANKS);
        let log = Some(it::ITEM_PALE_OAK_LOG);
        let stick = Some(it::ITEM_STICK);
        let n = None;
        // Madeira pálida nas formas clássicas.
        assert_eq!(grid(&[p, n, n, p, p, n, p, p, p]), Some((it::ITEM_PALE_OAK_STAIRS, 4)));
        assert_eq!(grid(&[p, p, p, n, n, n, n, n, n]), Some((it::ITEM_PALE_OAK_SLAB, 6)));
        assert_eq!(grid(&[p, stick, p, p, stick, p, n, n, n]), Some((it::ITEM_PALE_OAK_FENCE, 3)));
        assert_eq!(grid(&[stick, p, stick, stick, p, stick, n, n, n]), Some((it::ITEM_PALE_OAK_FENCE_GATE, 1)));
        assert_eq!(grid(&[p, p, n, p, p, n, p, p, n]), Some((it::ITEM_PALE_OAK_DOOR, 3)));
        assert_eq!(grid(&[p, p, p, p, p, p, n, n, n]), Some((it::ITEM_PALE_OAK_TRAPDOOR, 2)));
        assert_eq!(grid(&[p, n, n, n, n, n, n, n, n]), Some((it::ITEM_PALE_OAK_BUTTON, 1)));
        assert_eq!(grid(&[p, p, n, n, n, n, n, n, n]), Some((it::ITEM_PALE_OAK_PRESSURE_PLATE, 1)));
        assert_eq!(grid(&[p, p, p, p, p, p, n, stick, n]), Some((it::ITEM_PALE_OAK_SIGN, 3)));
        assert_eq!(grid(&[log, log, n, log, log, n, n, n, n]), Some((it::ITEM_PALE_OAK_WOOD, 3)));
        // Tapete de musgo pálido: 2 blocos de musgo → 3.
        let moss = Some(it::ITEM_PALE_MOSS_BLOCK);
        assert_eq!(grid(&[moss, moss, n, n, n, n, n, n, n]), Some((it::ITEM_PALE_MOSS_CARPET, 3)));
        // Resina: bloco de 9 aglomerados, tijolos de 4 tijolos,
        // coração fabricável tronco/bloco de resina/tronco.
        let clump = Some(it::ITEM_RESIN_CLUMP);
        assert_eq!(grid(&[clump; 9]), Some((it::ITEM_RESIN_BLOCK, 1)));
        let brick = Some(it::ITEM_RESIN_BRICK);
        assert_eq!(grid(&[brick, brick, n, brick, brick, n, n, n, n]), Some((it::ITEM_RESIN_BRICKS, 1)));
        let bricks = Some(it::ITEM_RESIN_BRICKS);
        assert_eq!(grid(&[bricks, bricks, bricks, bricks, bricks, bricks, n, n, n]), Some((it::ITEM_RESIN_BRICK_WALL, 6)));
        assert_eq!(
            grid(&[log, n, n, Some(it::ITEM_RESIN_BLOCK), n, n, log, n, n]),
            Some((it::ITEM_CREAKING_HEART, 1))
        );
        // Ensopado suspeito de flor-olho.
        let stew = grid(&[
            Some(it::ITEM_BROWN_MUSHROOM), Some(it::ITEM_RED_MUSHROOM),
            Some(it::ITEM_CLOSED_EYEBLOSSOM), Some(it::ITEM_BOWL),
            n, n, n, n, n,
        ]);
        assert_eq!(stew, Some((it::ITEM_EYEBLOSSOM_STEW, 1)));
        // Forno: aglomerado funde em tijolo de resina.
        assert_eq!(
            crate::furnace::own_smelt_recipe(it::ITEM_RESIN_CLUMP).map(|r| r.output),
            Some(it::ITEM_RESIN_BRICK)
        );
    }

    #[test]
    fn geracao_palida_deterministica_com_itens_novos() {
        use crate::biome::{biome_at, Biome};
        use crate::chunk::ChunkPos;
        let seed = 20261223u64;
        // Acha chunks de jardim pálido varrendo o bioma.
        let mut chunks: Vec<ChunkPos> = Vec::new();
        'outer: for x in (-6000..6000).step_by(53) {
            for z in (-6000..6000).step_by(59) {
                if biome_at(seed, x, z) == Biome::PaleGarden {
                    let pos = ChunkPos::new(x.div_euclid(16), z.div_euclid(16));
                    if !chunks.contains(&pos) {
                        chunks.push(pos);
                    }
                    if chunks.len() >= 6 {
                        break 'outer;
                    }
                }
            }
        }
        assert!(!chunks.is_empty(), "nenhum chunk de jardim pálido");
        let count_new = |chunk: &crate::chunk::Chunk| {
            let mut counts = [0usize; 5];
            for x in 0..16 {
                for z in 0..16 {
                    for y in 0..crate::chunk::WORLD_HEIGHT {
                        match chunk.get(x, y, z) {
                            HANGING_MOSS => counts[0] += 1,
                            MOSS_CARPET => counts[1] += 1,
                            EYEBLOSSOM_CLOSED => counts[2] += 1,
                            id if is_resin_clump(id) => counts[3] += 1,
                            id if id == crate::mobs_novos::PALE_OAK_LOG => counts[4] += 1,
                            _ => {}
                        }
                    }
                }
            }
            counts
        };
        let mut total = [0usize; 5];
        for pos in &chunks {
            let a = crate::generation::generate_chunk(seed, *pos);
            let b = crate::generation::generate_chunk(seed, *pos);
            // Mesma seed, mesmo chunk: contagens idênticas.
            assert_eq!(count_new(&a), count_new(&b), "chunk {pos:?} não determinístico");
            for (t, c) in total.iter_mut().zip(count_new(&a)) {
                *t += c;
            }
        }
        // O conjunto novo realmente nasce no mundo.
        assert!(total[4] > 0, "sem tronco pálido: {total:?}");
        assert!(total[0] > 0, "sem musgo pendurado: {total:?}");
        assert!(total[1] > 0, "sem tapete de musgo: {total:?}");
        assert!(total[3] > 0, "sem aglomerado de resina: {total:?}");
    }
}

#[cfg(test)]
mod eyeblossom_row_tests {
    use super::*;
    use crate::chunk::{Chunk,ChunkPos,CHUNK_SIZE,WORLD_HEIGHT};
    use std::time::Instant;
    fn fixture(center:IVec3,mode:u8)->World{
        let mut world=World::new(207);
        let x0=(center.x-16).div_euclid(CHUNK_SIZE);let x1=(center.x+16).div_euclid(CHUNK_SIZE);
        let z0=(center.z-16).div_euclid(CHUNK_SIZE);let z1=(center.z+16).div_euclid(CHUNK_SIZE);
        let mut chunks=Vec::new();
        for cz in z0..=z1 {for cx in x0..=x1 {
            if mode==3&&(cx+cz).rem_euclid(3)==0{continue;}
            let at=ChunkPos::new(cx,cz);let mut c=Chunk::new(at);
            for z in 0..CHUNK_SIZE {for x in 0..CHUNK_SIZE {
                for y in (center.y-6).max(0)..=(center.y+6).min(WORLD_HEIGHT-1) {
                    let wx=cx*CHUNK_SIZE+x;let wz=cz*CHUNK_SIZE+z;
                    if (wx-center.x).abs()>16||(wz-center.z).abs()>16{continue;}
                    let q=(wx*17+wz*23+y*5).rem_euclid(97);
                    if mode==2 || (mode!=0&&q==0) {
                        let id=if (wx+wz+y).rem_euclid(2)==0{EYEBLOSSOM_CLOSED}else{EYEBLOSSOM_OPEN};
                        c.set(x,y,z,id);
                    } else { c.set(x,y,z,crate::block::STONE); }
                }
            }}
            chunks.push(c);
        }}
        world.insert_chunks_batch(chunks);
        let _=world.drenar_mudancas();
        world
    }
    fn check(a:&mut World,b:&mut World,center:IVec3,sun:f32){
        let x=tick_eyeblossoms_legacy(a,center,sun);
        let y=tick_eyeblossoms_row(b,center,sun);
        assert_eq!(x,y,"exact mutation order");
        assert_eq!(a.drenar_mudancas(),b.drenar_mudancas(),"exact observer dirtiness queue");
        assert_eq!(crate::save::world_to_bytes(a),crate::save::world_to_bytes(b),"exact saved blocks/claims");
        assert_eq!(a.chunk_count(),b.chunk_count());
        for at in a.chunk_positions(){
            let ca=a.chunk(at).unwrap();let cb=b.chunk(at).unwrap();
            assert_eq!(ca.blocks(),cb.blocks());
            assert_eq!(ca.section_summaries(),cb.section_summaries());
            assert_eq!(ca.sky_light(),cb.sky_light());assert_eq!(ca.block_light(),cb.block_light());
            assert_eq!((ca.dirty,ca.edited),(cb.dirty,cb.edited));
            assert_eq!(a.external_light_revision(at),b.external_light_revision(at));
        }
    }
    #[test]
    fn eyeblossom_row_exact_reference_across_chunk_edges_and_cold(){
        let centers=[IVec3::new(0,80,0),IVec3::new(-17,80,-1),IVec3::new(15,1,15),IVec3::new(-16,WORLD_HEIGHT-2,16)];
        let mut cases=0;
        for c in centers{for mode in 0..4{
            let mut a=fixture(c,mode);let mut b=fixture(c,mode);
            for sun in [1.,-1.,-1.,0.,f32::NAN]{check(&mut a,&mut b,c,sun);cases+=1;}
        }}
        assert_eq!(cases,80);
        println!("EYEBLOSSOM_ROW_EXACT_OK cases=80 order=1 events=1 dvxl=1 cold=1 quality=unchanged");
    }
    fn micros(t:Instant)->f64{t.elapsed().as_secs_f64()*1e6}
    fn stats(v:&mut [f64])->(f64,f64){v.sort_by(f64::total_cmp);(v[v.len()/2],v[(v.len()*95/100).min(v.len()-1)])}
    #[test]
    fn eyeblossom_row_cpu_ab(){
        let center=IVec3::new(-17,88,15);
        for (mode,rounds) in [(0,128),(1,64),(2,12)]{
            let mut a=fixture(center,mode);let mut b=fixture(center,mode);
            let (mut old,mut new)=(Vec::new(),Vec::new());
            for i in 0..rounds{
                let sun=if i%2==0{-1.}else{1.};
                let (x,y)=if i%2==0{
                    let t=Instant::now();let x=tick_eyeblossoms_legacy(&mut a,center,sun);old.push(micros(t));
                    let t=Instant::now();let y=tick_eyeblossoms_row(&mut b,center,sun);new.push(micros(t));(x,y)
                }else{
                    let t=Instant::now();let y=tick_eyeblossoms_row(&mut b,center,sun);new.push(micros(t));
                    let t=Instant::now();let x=tick_eyeblossoms_legacy(&mut a,center,sun);old.push(micros(t));(x,y)
                };
                assert_eq!(std::hint::black_box(x),std::hint::black_box(y));
                assert_eq!(a.drenar_mudancas(),b.drenar_mudancas());
            }
            assert_eq!(crate::save::world_to_bytes(&a),crate::save::world_to_bytes(&b));
            let (a50,a95)=stats(&mut old);let (b50,b95)=stats(&mut new);
            let pass=if mode<2{b50<=a50*0.85}else{b50<=a50*1.10};
            println!("EYEBLOSSOM_ROW_CPU mode={mode} rounds={rounds} old_p50_us={a50:.3} old_p95_us={a95:.3} row_p50_us={b50:.3} row_p95_us={b95:.3} candidate={} exact=1",if pass{"pass"}else{"veto"});
        }
    }
}
