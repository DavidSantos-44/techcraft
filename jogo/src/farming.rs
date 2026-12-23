//! Agricultura mínima: arar com enxada, plantar sementes em terra
//! arada, trigo crescendo por tempo/luz, muda de folha virando árvore.
//!
//! Crescimento por "random tick" igual ao modelo clássico: a cada passo
//! sorteiam-se poucas posições ao redor do jogador e só elas têm chance
//! de crescer — custo fixo e minúsculo, sem varrer o mundo inteiro.

use crate::block::{
    crop_block, crop_stage, is_crop, is_leaves, is_water, wheat_block, wheat_stage, BlockId,
    PUMPKIN_STEM_0, PUMPKIN, CARROT_0, DIRT, DIRT_PATH, FARMLAND, GRASS, LEAVES, LOG, MELON_BLOCK, MELON_STEM_0, NETHER_WART_0,
    POTATO_0, BEETROOT_0, SAND, SAPLING, SOUL_SAND, SUGAR_CANE,
};
use crate::chunk::{ChunkPos, WORLD_HEIGHT};
use crate::generation::{tree_shape, TreeSpecies};
use crate::item::{
    ITEM_PUMPKIN_SEEDS, ItemId, ItemRegistry, ItemStack, ITEM_CARROT, ITEM_MELON_SEEDS, ITEM_NETHER_WART, ITEM_SEEDS,
    ITEM_POTATO, ITEM_SAPLING, ITEM_WHEAT, ITEM_BEETROOT, ITEM_BEETROOT_SEEDS,
};
use crate::math::IVec3;
use crate::world::World;

/// Arar solo existente, com espaço livre para a cultura.
pub fn till(world: &mut World, pos: IVec3) -> bool {
    matches!(world.get_block(pos), GRASS | DIRT | DIRT_PATH)
        && prepare_if_clear_above(world, pos, FARMLAND)
}

fn prepare_if_clear_above(world: &mut World, pos: IVec3, result: BlockId) -> bool {
    if !world.get_block(pos + IVec3::new(0, 1, 0)).is_air() {
        return false;
    }
    world.set_block(pos, result);
    true
}

/// Clique de preparo com a ferramenta selecionada. A face de baixo
/// não prepara solo; desgaste acontece somente após a mudança.
pub fn use_ground_tool(
    world: &mut World,
    hit: crate::raycast::RayHit,
    player: &mut crate::survival::SurvivalState,
    registry: &ItemRegistry,
) -> bool {
    use crate::block::ToolKind;

    if hit.normal.y < 0 {
        return false;
    }
    let Some(tool) = player.inventory.held().and_then(|stack| registry.get(stack.item))
        .and_then(|def| def.tool)
    else {
        return false;
    };
    let changed = match tool.kind {
        ToolKind::Hoe => till(world, hit.block),
        ToolKind::Shovel if matches!(world.get_block(hit.block), GRASS | DIRT) =>
            prepare_if_clear_above(world, hit.block, DIRT_PATH),
        _ => false,
    };
    if changed {
        crate::survival::damage_held_tool(player, registry);
    }
    changed
}

/// Plantar sementes: precisa de terra arada embaixo e ar no lugar.
pub fn plant_seeds(world: &mut World, pos: IVec3) -> bool {
    let below = IVec3::new(pos.x, pos.y - 1, pos.z);
    if world.get_block(below) == FARMLAND && world.get_block(pos).is_air() {
        world.set_block(pos, wheat_block(0));
        return true;
    }
    false
}

/// Plantar cultura da alquimia: cenoura/semente de melancia em terra
/// arada, verruga infernal em areia de almas. Devolve true se plantou.
pub fn plant_crop(world: &mut World, pos: IVec3, item: ItemId) -> bool {
    if !world.is_resident(pos) || pos.y == 0 {
        return false;
    }
    let below = world.get_block(IVec3::new(pos.x, pos.y - 1, pos.z));
    let base = match item {
        ITEM_CARROT if below == FARMLAND => CARROT_0,
        ITEM_POTATO if below == FARMLAND => POTATO_0,
        ITEM_BEETROOT_SEEDS if below == FARMLAND => BEETROOT_0,
        ITEM_MELON_SEEDS if below == FARMLAND => MELON_STEM_0,
        ITEM_PUMPKIN_SEEDS if below == FARMLAND => PUMPKIN_STEM_0,
        ITEM_NETHER_WART if below == SOUL_SAND => NETHER_WART_0,
        _ => return false,
    };
    if !world.get_block(pos).is_air() {
        return false;
    }
    world.set_block(pos, crop_block(base, 0));
    true
}

/// Drops ao quebrar cultura nova: madura rende 2–4 (verruga/cenoura),
/// verde devolve 1; caule de melancia devolve a semente (o fruto é o
/// bloco ao lado). Quantidade por hash da posição, determinística.
pub fn crop_drops(id: BlockId, pos: IVec3, registry: &ItemRegistry) -> Vec<ItemStack> {
    let Some((base, stage)) = crop_stage(id) else {
        return Vec::new();
    };
    if base == BEETROOT_0 { return beetroot_drops(stage,pos,0,registry); }
    if base == PUMPKIN_STEM_0 {
        let age = [0,2,4,7][stage as usize];
        let count=(0..3).filter(|roll| hash_pos(pos,0xA80B+roll)%15<=age).count() as u8;
        return if count==0 {Vec::new()} else {vec![ItemStack::new(registry,ITEM_PUMPKIN_SEEDS,count)]};
    }
    let item = match base {
        NETHER_WART_0 => ITEM_NETHER_WART,
        CARROT_0 => ITEM_CARROT,
        POTATO_0 => ITEM_POTATO,
        _ => ITEM_MELON_SEEDS,
    };
    let count = if stage >= 3 && base == POTATO_0 {
        // Mesmo RNG determinístico de colheita das outras culturas.
        1 + (hash_pos(pos, 0xB474) % 4) as u8
    } else if stage >= 3 && base != MELON_STEM_0 {
        2 + (hash_pos(pos, 0xC209) % 3) as u8
    } else {
        1
    };
    vec![ItemStack::new(registry, item, count)]
}

/// Imatura devolve só a semente; madura dá uma raiz e sementes.
pub fn beetroot_drops(stage:u8, pos:IVec3, fortune:u8, registry:&ItemRegistry)->Vec<ItemStack>{
    let mut count=1;
    if stage>=3 {
        for roll in 0..3+u64::from(fortune.min(3)) {
            if hash_pos(pos,0xBE37_0A17u64.wrapping_add(roll.wrapping_mul(0x9E37_79B9)))%7<4 {
                count+=1;
            }
        }
        vec![ItemStack::new(registry,ITEM_BEETROOT,1),ItemStack::new(registry,ITEM_BEETROOT_SEEDS,count)]
    } else {
        vec![ItemStack::new(registry,ITEM_BEETROOT_SEEDS,1)]
    }
}

/// Trigo quebrado sem Fortuna.
pub fn wheat_drops(stage: u8, pos: IVec3, registry: &ItemRegistry) -> Vec<ItemStack> {
    wheat_drops_with_fortune(stage, pos, 0, registry)
}

/// O grão do trigo maduro é fixo. A semente base recebe uma tentativa
/// por ponto de Fortuna além das três normais. Verde só devolve semente.
pub fn wheat_drops_with_fortune(
    stage: u8, pos: IVec3, fortune: u8, registry: &ItemRegistry,
) -> Vec<ItemStack> {
    if stage < 3 {
        return vec![ItemStack::new(registry, ITEM_SEEDS, 1)];
    }
    let trials = 3 + u64::from(fortune.min(3));
    let extra = (0..trials).filter(|roll| {
        let h = hash_pos(pos, 0x5EEDu64.wrapping_add(roll.wrapping_mul(0x9E37_79B9)));
        ((h >> 11) as f64 / (1u64 << 53) as f64) < 0.571_428_6
    }).count() as u8;
    vec![
        ItemStack::new(registry, ITEM_WHEAT, 1),
        ItemStack::new(registry, ITEM_SEEDS, 1 + extra),
    ]
}

fn hash_pos(pos: IVec3, salt: u64) -> u64 {
    let mut h = (pos.x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (pos.y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (pos.z as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D)
        ^ salt;
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 32)
}

/// Drop de muda ao quebrar folhas (5%, modelo clássico) e de sementes ao
/// quebrar bloco de grama (15% — é a fonte inicial de sementes nesta
/// fase sem grama alta).
pub fn leaf_sapling_drop(pos: IVec3, registry: &ItemRegistry) -> Option<ItemStack> {
    if hash_pos(pos, 0x5A91) % 20 == 0 {
        Some(ItemStack::new(registry, ITEM_SAPLING, 1))
    } else {
        None
    }
}

pub fn grass_seed_drop(pos: IVec3, registry: &ItemRegistry) -> Option<ItemStack> {
    if hash_pos(pos, 0x6A55) % 100 < 15 {
        Some(ItemStack::new(registry, ITEM_SEEDS, 1))
    } else {
        None
    }
}

/// Gerador simples para o random tick (determinístico por seed).
pub struct FarmRng(u64);

impl FarmRng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0xFA12_9E37 | 1)
    }
    pub(crate) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo).max(1) as u64) as i32
    }
}

/// Um passo de crescimento ao redor do jogador. Sorteia `attempts`
/// posições num raio de 16 blocos; trigo com luz ≥ 9 tem chance de subir
/// um estágio, muda tem chance de virar árvore, terra arada sem planta
/// pode voltar a ser terra. Devolve as posições alteradas (para remesh).
pub fn random_tick(
    world: &mut World,
    center: IVec3,
    attempts: usize,
    rng: &mut FarmRng,
) -> Vec<IVec3> {
    random_tick_inner(world,center,attempts,rng,false)
}

/// Somente perfil QA regional: uma árvore de muda não pode fabricar
/// chunk vazio numa região ainda Pending. A via normal acima não muda.
#[cfg(feature="experimental-natural-springs")]
pub(crate) fn random_tick_resident(
    world:&mut World,center:IVec3,attempts:usize,rng:&mut FarmRng,
)->Vec<IVec3>{
    random_tick_inner(world,center,attempts,rng,true)
}

fn random_tick_inner(world:&mut World,center:IVec3,attempts:usize,rng:&mut FarmRng,resident_only:bool)->Vec<IVec3>{
    let mut changed = Vec::new();
    for _ in 0..attempts {
        let pos = IVec3::new(
            center.x + rng.range(-16, 17),
            center.y + rng.range(-6, 7),
            center.z + rng.range(-16, 17),
        );
        let id = world.get_block(pos);
        if let Some(stage) = wheat_stage(id) {
            if stage < 3 {
                let (sky, block) = world.get_light(pos);
                // Luz efetiva: céu de dia ou luz de bloco (tocha ajuda).
                if sky.max(block) >= 9 && rng.next() % 3 == 0 {
                    world.set_block(pos, wheat_block(stage + 1));
                    changed.push(pos);
                }
            }
        } else if crate::cave_vine::State::from_id(id).is_some(){
            if crate::cave_vine::can_grow(world,pos){
                let roll=rng.next();if roll%10==0{changed.extend(crate::cave_vine::grow(world,pos,roll,rng.next()));}
            }
        } else if crate::sweet_berry::age(id).is_some(){
            if crate::sweet_berry::randomly_grow(world,pos,rng.next()){changed.push(pos);}
        } else if let Some(s)=crate::cocoa::State::from_id(id){
            if s.age<2&&rng.next()%5==0&&crate::cocoa::grow(world,pos){changed.push(pos);}
        } else if let Some((base, stage)) = crop_stage(id) {
            // Verruga cresce sem luz (dimensão infernal); cenoura e
            // melancia pedem luz como o trigo. Caule maduro produz
            // melancia no bloco vizinho livre sobre terra/grama.
            let (sky, block) = world.get_light(pos);
            let lit = base == NETHER_WART_0 || sky.max(block) >= 9;
            if matches!(base,POTATO_0 | BEETROOT_0 | PUMPKIN_STEM_0) && world.get_block(IVec3::new(pos.x, pos.y - 1, pos.z)) != FARMLAND {
                continue;
            }
            if stage < 3 {
                if lit && rng.next() % 3 == 0 {
                    world.set_block(pos, crop_block(base, stage + 1));
                    changed.push(pos);
                }
            } else if base == PUMPKIN_STEM_0 && lit && rng.next() % 4 == 0 {
                if let Some(target)=pumpkin_fruit_target(world,pos,(rng.next()%4) as usize) {
                    world.set_block(target,PUMPKIN);
                    changed.push(target);
                }
            } else if base == MELON_STEM_0 && lit && rng.next() % 4 == 0 {
                let (dx, dz) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    [(rng.next() % 4) as usize];
                let target = IVec3::new(pos.x + dx, pos.y, pos.z + dz);
                let ground = world.get_block(IVec3::new(target.x, target.y - 1, target.z));
                if world.get_block(target).is_air()
                    && matches!(ground, FARMLAND | DIRT | GRASS)
                {
                    world.set_block(target, MELON_BLOCK);
                    changed.push(target);
                }
            }
        } else if id == SAPLING {
            if rng.next() % 6 == 0 {
                if let Some(edits) = tree_edits(world, pos, resident_only) {
                    changed.extend(commit_tree(world, edits));
                }
            }
        } else if id == SUGAR_CANE {
            // Cana cresce para cima até 3 de altura, com luz.
            let above = IVec3::new(pos.x, pos.y + 1, pos.z);
            let mut height = 1;
            let mut y = pos.y - 1;
            while world.get_block(IVec3::new(pos.x, y, pos.z)) == SUGAR_CANE {
                height += 1;
                y -= 1;
            }
            let (sky, block) = world.get_light(above);
            if height < 3
                && world.get_block(above).is_air()
                && sky.max(block) >= 9
                && rng.next() % 4 == 0
            {
                world.set_block(above, SUGAR_CANE);
                changed.push(above);
            }
        } else if id == FARMLAND {
            let above = IVec3::new(pos.x, pos.y + 1, pos.z);
            let above_id = world.get_block(above);
            if wheat_stage(above_id).is_none() && !is_crop(above_id) && rng.next() % 8 == 0 {
                world.set_block(pos, DIRT);
                changed.push(pos);
            }
        }
    }
    changed
}

/// Resultado de um uso; apenas aplicação em alvo válido gasta farinha.
#[derive(Debug, PartialEq, Eq)]
pub enum BoneMealResult {
    Invalid,
    /// Muda válida que falhou no sorteio ou não teve espaço para crescer.
    ConsumedNoGrowth,
    /// Registro exato dos voxels editados, para remesh localizado.
    Grew(Vec<IVec3>),
}

impl BoneMealResult {
    pub fn consumes(&self) -> bool {
        !matches!(self, Self::Invalid)
    }
}

/// Aduba um único alvo. Trigo/cenoura/caule jovem ganham 1–2 dos
/// estágios discretos de TechCraft; cana e verruga não são adubáveis.
/// Mudas válidas tentam crescer sem exigir luz e gastam mesmo na falha.
/// A chance local não implica paridade de estágios/ticks com Java.
pub fn apply_bone_meal(world: &mut World, pos: IVec3, rng: &mut FarmRng) -> BoneMealResult {
    use BoneMealResult::*;
    if !world.is_resident(pos) || pos.y <= 0 {
        return Invalid;
    }
    let id = world.get_block(pos);
    if crate::cave_vine::State::from_id(id).is_some(){
        return if crate::cave_vine::bonemeal(world,pos){Grew(vec![pos])}else{Invalid};
    }
    if crate::sweet_berry::age(id).is_some(){
        return if crate::sweet_berry::grow(world,pos){Grew(vec![pos])}else{Invalid};
    }
    if crate::cocoa::State::from_id(id).is_some(){
        return if crate::cocoa::grow(world,pos){Grew(vec![pos])}else{Invalid};
    }
    let below = world.get_block(IVec3::new(pos.x, pos.y - 1, pos.z));
    if id == SAPLING {
        if !matches!(below, DIRT | GRASS) {
            return Invalid;
        }
        if rng.next() % 100 < 45 {
            if let Some(edits) = tree_edits(world, pos, true) {
                return Grew(commit_tree(world, edits));
            }
        }
        return ConsumedNoGrowth;
    }
    if below != FARMLAND {
        return Invalid;
    }
    let next = if let Some(stage) = wheat_stage(id).filter(|&stage| stage < 3) {
        wheat_block((stage + rng.range(1, 3) as u8).min(3))
    } else if let Some((BEETROOT_0, stage)) = crop_stage(id).filter(|&(base,stage)| base==BEETROOT_0 && stage<3) {
        if rng.next() % 4 == 0 { return ConsumedNoGrowth; }
        crop_block(BEETROOT_0, stage+1)
    } else if let Some((base, stage)) =
        crop_stage(id).filter(|&(base, stage)| matches!(base, CARROT_0 | POTATO_0 | MELON_STEM_0 | PUMPKIN_STEM_0) && stage < 3)
    {
        crop_block(base, stage + rng.range(1, 3) as u8)
    } else {
        return Invalid;
    };
    // Os estágios têm a mesma emissão e o mesmo bloqueio de luz.
    world.set_block_quiet(pos, next);
    Grew(vec![pos])
}

/// A tentativa válida em uma fronteira ainda desconhecida não é uma
/// falha de crescimento: suspende antes do RNG ou do débito. Uma árvore
/// impossibilitada por teto/obstáculo residente conserva a regra normal.
#[cfg(feature="experimental-natural-springs")]
pub(crate) fn apply_bone_meal_resident(world:&mut World,pos:IVec3,rng:&mut FarmRng)->BoneMealResult {
    if world.is_resident(pos) && pos.y>0 && world.get_block(pos)==SAPLING
        && matches!(world.get_block(pos+IVec3::new(0,-1,0)),DIRT|GRASS) {
        let shape=tree_shape(world.seed,TreeSpecies::Oak,pos.x,pos.z);
        let coords=||shape.logs.iter().chain(&shape.leaves).map(|&(x,y,z)|IVec3::new(pos.x+x,pos.y+y,pos.z+z));
        if coords().all(|p|(0..WORLD_HEIGHT).contains(&p.y)) && coords().any(|p|!world.is_resident(p)) {
            return BoneMealResult::Invalid;
        }
    }
    apply_bone_meal(world,pos,rng)
}

/// Tentativa do caule de abóbora maduro: uma face sorteada, depois
/// apenas se não há fruto já ligado a outro lado deste mesmo caule.
pub fn pumpkin_fruit_target(world:&World,pos:IVec3,direction:usize)->Option<IVec3> {
    if !world.is_resident(pos) || crop_stage(world.get_block(pos))!=Some((PUMPKIN_STEM_0,3))
        || world.get_block(pos+IVec3::new(0,-1,0))!=FARMLAND {
        return None;
    }
    let offsets=[IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)];
    if offsets.iter().any(|&d|!world.is_resident(pos+d)||world.get_block(pos+d)==PUMPKIN) {return None;}
    let target=pos+*offsets.get(direction)?;
    let floor=world.get_block(target+IVec3::new(0,-1,0));
    (world.get_block(target).is_air()&&matches!(floor,FARMLAND|DIRT|GRASS)).then_some(target)
}

/// Muda vira árvore usando a mesma forma pura do carvalho gerado no mundo.
pub fn grow_tree(world: &mut World, pos: IVec3) -> bool {
    let Some(edits) = tree_edits(world, pos, false) else { return false };
    !commit_tree(world, edits).is_empty()
}

fn tree_edits(world: &World, pos: IVec3, resident_only: bool) -> Option<Vec<(IVec3, BlockId)>> {
    let shape = tree_shape(world.seed, TreeSpecies::Oak, pos.x, pos.z);
    let absolute = |(dx, dy, dz)| IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
    // Pré-validação sem editar: nada parcial no teto ou em chunk ausente
    // durante o uso do item. A via natural conserva seu contrato anterior.
    for &xyz in shape.logs.iter().chain(&shape.leaves) {
        let at = absolute(xyz);
        if !(0..WORLD_HEIGHT).contains(&at.y) || resident_only && !world.is_resident(at) {
            return None;
        }
    }
    let mut edits = Vec::with_capacity(shape.logs.len() + shape.leaves.len());
    for &xyz in &shape.logs {
        let at = absolute(xyz);
        let id = world.get_block(at);
        if !(id.is_air() || (at == pos && id == SAPLING) || is_leaves(id)) {
            return None;
        }
        edits.push((at, LOG));
    }
    for &xyz in &shape.leaves {
        let at = absolute(xyz);
        if !shape.logs.contains(&xyz) && world.get_block(at).is_air() {
            edits.push((at, LEAVES));
        }
    }
    Some(edits)
}

fn commit_tree(world: &mut World, edits: Vec<(IVec3, BlockId)>) -> Vec<IVec3> {
    let mut changed = Vec::with_capacity(edits.len());
    let mut chunks = Vec::<ChunkPos>::new();
    for (pos, id) in edits {
        if world.set_block_quiet(pos, id) == id {
            continue;
        }
        changed.push(pos);
        for chunk in crate::meshing::affected_chunks(pos) {
            if !chunks.contains(&chunk) {
                chunks.push(chunk);
            }
        }
    }
    // Mesmo halo de luz de set_block, apenas uma vez por árvore.
    let mut relight = chunks.clone();
    for chunk in chunks {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let adjacent = chunk.offset(dx, dz);
            if !relight.contains(&adjacent) {
                relight.push(adjacent);
            }
        }
    }
    world.relight_positions(&relight);
    changed
}

/// Cogumelos pequenos precisam de uma face de chão firme. Os
/// substratos especiais de cultivo em luz alta ainda não existem.
pub fn mushroom_has_support(world: &World, pos: IVec3) -> bool {
    if !world.is_resident(pos) || pos.y <= 0 {
        return false;
    }
    let support = world.get_block(IVec3::new(pos.x, pos.y - 1, pos.z));
    let def = world.registry.get(support);
    def.solid && def.opaque && crate::block::is_full_cube(support)
}

pub fn can_plant_small_mushroom(world: &World, pos: IVec3) -> bool {
    if !world.get_block(pos).is_air() || !mushroom_has_support(world, pos) {
        return false;
    }
    let (sky, block) = world.get_light(pos);
    sky.max(block) < 13
}

/// O bloco é planta que precisa de apoio (some se o apoio sair)?
pub fn needs_support(id: BlockId) -> bool {
    wheat_stage(id).is_some()
        || is_crop(id)
        || id == SAPLING
        || id == crate::block::TORCH
        || id == SUGAR_CANE
        || crate::block::is_plant(id)
        || id == crate::block::CACTUS
        || id == crate::block::SNOW_LAYER
}

/// Cana pode plantar aqui? Areia/terra/grama com água ao lado do apoio
/// (clássico), ou em cima de outra cana.
pub fn can_plant_cane(world: &World, pos: IVec3) -> bool {
    if !world.get_block(pos).is_air() {
        return false;
    }
    let below = IVec3::new(pos.x, pos.y - 1, pos.z);
    let support = world.get_block(below);
    if support == SUGAR_CANE {
        return true;
    }
    if support != SAND && support != DIRT && support != GRASS {
        return false;
    }
    // Água adjacente ao bloco de apoio.
    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
        is_water(world.get_block(IVec3::new(below.x + dx, below.y, below.z + dz)))
    })
}

/// A cana nesta posição ainda tem apoio válido?
pub fn cane_supported(world: &World, pos: IVec3) -> bool {
    let below = IVec3::new(pos.x, pos.y - 1, pos.z);
    let support = world.get_block(below);
    if support == SUGAR_CANE {
        return true;
    }
    (support == SAND || support == DIRT || support == GRASS)
        && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
            is_water(world.get_block(IVec3::new(below.x + dx, below.y, below.z + dz)))
        })
}


/// Apoio da flor: diretamente sobre pedra do End ou caule; uma flor
/// lateral precisa de ar abaixo e exatamente um caule nos quatro lados.
pub fn chorus_flower_supported(world: &World, pos: IVec3) -> bool {
    chorus_flower_support(world,pos)==ChorusSupport::Supported
}

pub(crate) const CHORUS_NEIGHBORS: [IVec3;4] = [
    IVec3::new(0,0,-1),IVec3::new(0,0,1),IVec3::new(-1,0,0),IVec3::new(1,0,0),
];

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum ChorusSupport {
    Supported,
    Unsupported,
    Deferred(crate::chunk::ChunkPos),
}

pub(crate) fn chorus_flower_support(world:&World,pos:IVec3) -> ChorusSupport {
    use crate::block::{CHORUS_STEM,VOID_STONE};
    use crate::chunk::{ChunkPos,WORLD_HEIGHT};
    use ChorusSupport::*;
    if pos.y<=0 || pos.y>=WORLD_HEIGHT { return Unsupported; }
    if !world.is_resident(pos) { return Deferred(ChunkPos::from_world(pos.x,pos.z)); }
    let below=world.get_block(pos+IVec3::new(0,-1,0));
    if matches!(below,VOID_STONE|CHORUS_STEM) { return Supported; }
    if !below.is_air() { return Unsupported; }
    let mut stems=0;
    let mut blocked=false;
    let mut pending=None;
    for d in CHORUS_NEIGHBORS {
        let p=pos+d;
        if !world.is_resident(p) {
            pending=Some(ChunkPos::from_world(p.x,p.z));
            continue;
        }
        let id=world.get_block(p);
        stems+=usize::from(id==CHORUS_STEM);
        blocked|=id!=CHORUS_STEM&&!id.is_air();
    }
    if let Some(chunk)=pending { return Deferred(chunk); }
    if stems==1 && !blocked { Supported } else { Unsupported }
}


#[cfg(all(test,feature="experimental-natural-springs"))]
#[test]
fn provider_pending_tree_core_resident_random_tick(){
    let pos=IVec3::new(15,81,8);let center=ChunkPos::from_world(pos.x,pos.z);
    let east=center.offset(1,0);
    let make=||{
        let mut w=World::new(0);
        w.set_block_quiet(pos+IVec3::new(0,-1,0),DIRT);
        w.set_block_quiet(pos,SAPLING);
        w
    };
    // Seed fixa da própria FarmRng: primeira posição exatamente center,
    // primeira chance de crescimento aceita. Não modifica RNG do jogo.
    let rng_seed=146116;
    let mut legacy=make();
    let changed=random_tick(&mut legacy,pos,1,&mut FarmRng::new(rng_seed));
    assert!(!changed.is_empty());assert!(legacy.contains_chunk(east));
    let mut qa=make();let before=qa.chunk(center).unwrap().blocks().to_vec();
    let rejected=random_tick_resident(&mut qa,pos,1,&mut FarmRng::new(rng_seed));
    assert!(rejected.is_empty());assert_eq!(qa.chunk_count(),1);
    assert_eq!(qa.chunk(center).unwrap().blocks(),before);assert_eq!(qa.get_block(pos),SAPLING);
    assert!(qa.insert_generated_chunk(crate::chunk::Chunk::new(east)));
    let grew=random_tick_resident(&mut qa,pos,1,&mut FarmRng::new(rng_seed));
    assert_eq!(changed,grew);
    for p in [center,east]{
        let a=legacy.chunk(p).unwrap();let b=qa.chunk(p).unwrap();
        assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
    }
    assert_eq!(qa.get_block(pos),LOG);
    println!("SPRING_PENDING_TREE_CORE_OK deferred=1 ready_growth={} legacy=1 chunks=2 identical=1",grew.len());
}

#[cfg(all(test,feature="experimental-natural-springs"))]
#[test]
fn provider_pending_bonemeal_core_rng_exact(){
    use crate::chunk::{Chunk,ChunkPos};
    let mut world=World::new(0);
    let p=IVec3::new(15,81,8);
    let cp=ChunkPos::new(0,0);
    let mut c=Chunk::new(cp);c.set(15,80,8,DIRT);c.set(15,81,8,SAPLING);
    world.insert_chunk(c.clone());
    let mut rng=FarmRng::new(6);let raw=rng.0;
    for _ in 0..8{assert_eq!(apply_bone_meal_resident(&mut world,p,&mut rng),BoneMealResult::Invalid);assert_eq!(rng.0,raw);}
    assert_eq!(world.chunk_count(),1);assert_eq!(world.chunk(cp).unwrap().blocks(),c.blocks());
    let east=cp.offset(1,0);world.insert_chunk(Chunk::new(east));
    let mut reference=World::new(0);reference.insert_chunk(c);reference.insert_chunk(Chunk::new(east));
    let mut expected_rng=FarmRng::new(6);
    let expected=apply_bone_meal(&mut reference,p,&mut expected_rng);
    let got=apply_bone_meal_resident(&mut world,p,&mut rng);
    assert_eq!(got,expected);assert_eq!(rng.0,expected_rng.0);
    let BoneMealResult::Grew(edits)=got else{panic!("controle deve crescer")};
    assert_eq!(edits.len(),57);
    for cp in [cp,east]{let a=world.chunk(cp).unwrap();let b=reference.chunk(cp).unwrap();
        assert_eq!(a.blocks(),b.blocks());assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());}
    println!("SPRING_PENDING_BONEMEAL_CORE_OK deferred=8 rng_exact=1 edits=57 buffers=1");
}
