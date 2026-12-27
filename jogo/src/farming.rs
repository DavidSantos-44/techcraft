//! Agricultura mínima: arar com enxada, plantar sementes em terra
//! arada, trigo crescendo por tempo/luz, muda de folha virando árvore.
//!
//! Crescimento por "random tick" igual ao modelo clássico: a cada passo
//! sorteiam-se poucas posições ao redor do jogador e só elas têm chance
//! de crescer — custo fixo e minúsculo, sem varrer o mundo inteiro.

use crate::block::{
    crop_block, crop_stage, is_crop, is_leaves, is_water, wheat_block, wheat_stage, BlockId,
    PUMPKIN_STEM_0, PUMPKIN, CARROT_0, DIRT, DIRT_PATH, FARMLAND, GRASS, MELON_BLOCK, MELON_STEM_0, NETHER_WART_0,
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
        // Sementes antigas do farejador, em terra arada.
        crate::item::ITEM_TORCHFLOWER_SEEDS if below == FARMLAND => {
            if !world.get_block(pos).is_air() { return false; }
            world.set_block(pos, crate::mobs_novos::torchflower_crop(0));
            return true;
        }
        crate::item::ITEM_PITCHER_POD if below == FARMLAND => {
            if !world.get_block(pos).is_air() { return false; }
            world.set_block(pos, crate::mobs_novos::pitcher_crop(0));
            return true;
        }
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
        } else if crate::mobs_novos::ancient_crop(id).is_some() {
            if crate::mobs_novos::grow_ancient_crop(world, pos, rng.next()) {
                changed.push(pos);
            }
        } else if id == crate::cavernas::BUDDING_AMETHYST {
            // Cristal cresce na face sorteada (20% por random tick).
            if let Some(at) = crate::cavernas::grow_bud(world, pos, rng.next()) {
                changed.push(at);
            }
        } else if crate::cavernas::Pointed::from_id(id).is_some() {
            changed.extend(crate::cavernas::grow_dripstone(world, pos, rng.next()));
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
        } else if id == SAPLING || id == crate::betula::SAPLING {
            if rng.next() % 6 == 0 {
                let edits = if id == SAPLING { tree_edits(world, pos, false) }
                    else { tree_edits_species(world, pos, false, crate::betula::SAPLING, crate::betula::LOG, crate::betula::LEAVES) };
                if let Some(edits) = edits {
                    changed.extend(commit_tree(world, edits));
                }
            }
        } else if id == crate::jardim_palido::SAPLING {
            // Muda pálida só cresce em 2×2, como no clássico.
            if rng.next() % 6 == 0 {
                changed.extend(grow_pale_sapling(world, pos));
            }
        } else if crate::cobre::oxidavel(id) {
            // Cobre exposto oxida devagar (cera para; vizinhos
            // menos oxidados seguram — ver cobre.rs). Mesmo
            // orçamento de tentativas do resto do random tick.
            let (roll, roll2) = (rng.next(), rng.next());
            changed.extend(crate::cobre::tentar_oxidar(world, pos, roll, roll2));
        } else if id == crate::jardim_palido::HANGING_MOSS {
            if let Some(at) = crate::jardim_palido::grow_hanging_moss(world, pos, rng.next()) {
                changed.push(at);
            }
        } else if crate::panda::eh_bambu(id) {
            // Bambu cresce rápido com luz (clássico aprox.).
            let (sky, block) = world.get_light(pos);
            if sky.max(block) >= 9 && rng.next() % 3 == 0 {
                changed.extend(crate::panda::crescer_bambu(world, pos));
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
    if crate::panda::eh_bambu(id) {
        // Adubo estica o bambu alguns segmentos (clássico).
        let mut changed = Vec::new();
        let mut top = pos;
        while crate::panda::eh_bambu(
            world.get_block(IVec3::new(top.x, top.y + 1, top.z))) {
            top = IVec3::new(top.x, top.y + 1, top.z);
        }
        for _ in 0..3 {
            let grown = crate::panda::crescer_bambu(world, top);
            if grown.is_empty() { break; }
            top = *grown.last().unwrap();
            changed.extend(grown);
        }
        return if changed.is_empty() { ConsumedNoGrowth } else { Grew(changed) };
    }
    if id == crate::cavernas::MOSS_BLOCK {
        let changed = crate::cavernas::bonemeal_moss(world, pos, rng.next());
        return if changed.is_empty() { ConsumedNoGrowth } else { Grew(changed) };
    }
    if id == crate::mobs_novos::PALE_MOSS_BLOCK {
        let changed = bonemeal_pale_moss(world, pos, rng);
        return if changed.is_empty() { ConsumedNoGrowth } else { Grew(changed) };
    }
    if id == crate::jardim_palido::HANGING_MOSS {
        // Adubo estica o musgo pendurado para baixo.
        let mut changed = Vec::new();
        let mut tip = pos;
        while world.get_block(IVec3::new(tip.x, tip.y - 1, tip.z))
            == crate::jardim_palido::HANGING_MOSS
        {
            tip = IVec3::new(tip.x, tip.y - 1, tip.z);
        }
        for _ in 0..3 {
            match crate::jardim_palido::grow_hanging_moss(world, tip, 4) {
                Some(at) => {
                    changed.push(at);
                    tip = at;
                }
                None => break,
            }
        }
        return if changed.is_empty() { ConsumedNoGrowth } else { Grew(changed) };
    }
    if crate::jardim_palido::is_eyeblossom(id) {
        // Adubo espalha flor-olho pelo musgo/grama ao redor.
        let mut changed = Vec::new();
        for _ in 0..8 {
            let dx = rng.range(-2, 3);
            let dz = rng.range(-2, 3);
            let at = IVec3::new(pos.x + dx, pos.y, pos.z + dz);
            let ground = world.get_block(IVec3::new(at.x, at.y - 1, at.z));
            if world.get_block(at).is_air() && crate::jardim_palido::pale_ground(ground) {
                world.set_block(at, id);
                changed.push(at);
            }
        }
        return if changed.is_empty() { ConsumedNoGrowth } else { Grew(changed) };
    }
    if id == crate::jardim_palido::SAPLING {
        if rng.next() % 100 < 45 {
            let changed = grow_pale_sapling(world, pos);
            if !changed.is_empty() {
                return Grew(changed);
            }
        }
        return ConsumedNoGrowth;
    }
    if matches!(id, crate::cavernas::AZALEA | crate::cavernas::FLOWERING_AZALEA) {
        // Azaleia florida sempre vira árvore; a comum, ~45%.
        if id == crate::cavernas::AZALEA && rng.next() % 100 >= 45 {
            return ConsumedNoGrowth;
        }
        let changed = crate::cavernas::grow_azalea_tree(world, pos, rng.next());
        return if changed.is_empty() { ConsumedNoGrowth } else { Grew(changed) };
    }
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
    if id == SAPLING || id == crate::betula::SAPLING {
        if !matches!(below, DIRT | GRASS) {
            return Invalid;
        }
        if rng.next() % 100 < 45 {
            let edits = if id == SAPLING { tree_edits(world, pos, true) }
                else { tree_edits_species(world, pos, true, crate::betula::SAPLING, crate::betula::LOG, crate::betula::LEAVES) };
            if let Some(edits) = edits {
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

/// Canto mínimo do 2×2 de mudas pálidas que contém `pos`, se houver.
fn pale_sapling_corner(world: &World, pos: IVec3) -> Option<IVec3> {
    for dx in [-1, 0] {
        for dz in [-1, 0] {
            let corner = IVec3::new(pos.x + dx, pos.y, pos.z + dz);
            let full = [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().all(|(ox, oz)| {
                world.get_block(IVec3::new(corner.x + ox, corner.y, corner.z + oz))
                    == crate::jardim_palido::SAPLING
            });
            if full {
                return Some(corner);
            }
        }
    }
    None
}

/// Muda pálida 2×2 vira carvalho pálido (forma do carvalho escuro,
/// tronco/folhas pálidos, musgo pendurado sob parte da copa).
/// Devolve as posições alteradas; vazio = não cresceu.
pub fn grow_pale_sapling(world: &mut World, pos: IVec3) -> Vec<IVec3> {
    let Some(corner) = pale_sapling_corner(world, pos) else {
        return Vec::new();
    };
    // Solo firme sob as quatro mudas.
    for (ox, oz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let below = world.get_block(IVec3::new(corner.x + ox, corner.y - 1, corner.z + oz));
        if !crate::jardim_palido::pale_ground(below) {
            return Vec::new();
        }
    }
    let shape = tree_shape(world.seed, TreeSpecies::DarkOak, corner.x, corner.z);
    let absolute = |(dx, dy, dz)| IVec3::new(corner.x + dx, corner.y + dy, corner.z + dz);
    for &xyz in shape.logs.iter().chain(&shape.leaves) {
        let at = absolute(xyz);
        if !(0..WORLD_HEIGHT).contains(&at.y) || !world.is_resident(at) {
            return Vec::new();
        }
        let id = world.get_block(at);
        if !(id.is_air() || id == crate::jardim_palido::SAPLING || is_leaves(id)) {
            return Vec::new();
        }
    }
    let mut edits = Vec::new();
    for &xyz in &shape.logs {
        edits.push((absolute(xyz), crate::mobs_novos::PALE_OAK_LOG));
    }
    for &xyz in &shape.leaves {
        if !shape.logs.contains(&xyz) {
            edits.push((absolute(xyz), crate::mobs_novos::PALE_OAK_LEAVES));
        }
    }
    let mut changed = commit_tree(world, edits);
    // Musgo pendurado sob folhas sorteadas da copa nova.
    let mut roll = (corner.x as u64).wrapping_mul(0x9E37_79B9)
        ^ (corner.z as u64).wrapping_mul(0x85EB_CA6B)
        ^ world.seed;
    for &xyz in &shape.leaves {
        let at = absolute(xyz);
        let below = IVec3::new(at.x, at.y - 1, at.z);
        roll ^= roll << 13;
        roll ^= roll >> 7;
        if roll % 5 == 0 && world.get_block(below).is_air() {
            world.set_block_quiet(below, crate::jardim_palido::HANGING_MOSS);
            changed.push(below);
        }
    }
    changed
}

/// Farinha de osso no bloco de musgo pálido: espalha tapete de musgo
/// pálido e flor-olho fechada pela superfície ao redor (clássico
/// aproximado).
fn bonemeal_pale_moss(world: &mut World, pos: IVec3, rng: &mut FarmRng) -> Vec<IVec3> {
    let mut changed = Vec::new();
    for dz in -2..=2 {
        for dx in -2..=2 {
            if dx * dx + dz * dz > 6 {
                continue;
            }
            for dy in [0, 1, -1] {
                let at = IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz);
                let above = IVec3::new(at.x, at.y + 1, at.z);
                if !world.is_resident(at) || !world.get_block(above).is_air() {
                    continue;
                }
                let ground = world.get_block(at);
                if !crate::jardim_palido::pale_ground(ground) {
                    continue;
                }
                let roll = rng.next() % 100;
                let plant = if roll < 18 {
                    Some(crate::jardim_palido::EYEBLOSSOM_CLOSED)
                } else if roll < 70 {
                    Some(crate::jardim_palido::MOSS_CARPET)
                } else {
                    None
                };
                if let Some(plant) = plant {
                    world.set_block(above, plant);
                    changed.push(above);
                }
                break;
            }
        }
    }
    changed
}

/// Muda vira árvore usando a mesma forma pura do carvalho gerado no mundo.
pub fn grow_tree(world: &mut World, pos: IVec3) -> bool {
    let Some(edits) = tree_edits(world, pos, false) else { return false };
    !commit_tree(world, edits).is_empty()
}

fn tree_edits(world: &World, pos: IVec3, resident_only: bool) -> Option<Vec<(IVec3, BlockId)>> {
    tree_edits_species(world, pos, resident_only, SAPLING, crate::block::LOG, crate::block::LEAVES)
}
fn tree_edits_species(world: &World, pos: IVec3, resident_only: bool, sapling: BlockId, log: BlockId, leaves: BlockId) -> Option<Vec<(IVec3, BlockId)>> {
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
        if !(id.is_air() || (at == pos && id == sapling) || is_leaves(id)) {
            return None;
        }
        edits.push((at, log));
    }
    for &xyz in &shape.leaves {
        let at = absolute(xyz);
        if !shape.logs.contains(&xyz) && world.get_block(at).is_air() {
            edits.push((at, leaves));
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
    #[cfg(feature="qa-mycelium-small-mushroom")]
    {
        let support=world.get_block(IVec3::new(pos.x,pos.y-1,pos.z));
        // Mojang's own mycelium and Mushroom Fields guides confirm
        // small mushrooms grow here regardless of the light level.
        // Other grow-substrate tags are not introduced by this slice.
        if crate::mycelium_native::snowy(support).is_some(){return true}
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
        || crate::panda::eh_bambu(id)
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

#[cfg(all(test,feature="qa-mycelium-small-mushroom"))]
#[test]
fn mycelium_small_mushroom_full_light_actual_native_substrate(){
    use crate::{chunk::{Chunk,ChunkPos},mycelium_native as m};
    let cp=ChunkPos::new(0,0);let mut w=World::new(73);w.insert_chunk(Chunk::new(cp));
    let a=IVec3::new(5,220,5);let b=IVec3::new(6,220,5);
    w.set_block_quiet(a+IVec3::new(0,-1,0),m::DRY);
    w.set_block_quiet(b+IVec3::new(0,-1,0),crate::block::DIRT);
    w.relight_area(cp);
    assert!(w.get_light(a).0>=13);assert!(w.get_light(b).0>=13);
    assert!(can_plant_small_mushroom(&w,a));assert!(!can_plant_small_mushroom(&w,b));
    w.set_block_quiet(a,crate::block::RED_MUSHROOM);assert!(!can_plant_small_mushroom(&w,a));
    w.set_block_quiet(a,crate::block::AIR);w.set_block_quiet(a+IVec3::new(0,-1,0),crate::block::AIR);assert!(!can_plant_small_mushroom(&w,a));
    println!("MYCELIUM_SMALL_MUSHROOM_NATIVE_OK real_high_sky=1 mycelium_allowed=1 dirt_refused=1 occupancy_support_refused=2");
}
