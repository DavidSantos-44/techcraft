//! Uma amostra repetida nos dois modos: colocado, soltado e nos menus.
use std::{collections::HashMap, path::Path};

use jogo_voxel::{
    block::{door_block, BlockId, ANVIL, FURNACE, SMOKER, STONE, GRASS, SNOW_LAYER, SPRUCE_LOG},
    chunk::ChunkPos, drops::DroppedItem, generation::terrain_height,
    enchant::Enchantment,
    furnace::FurnaceState,
    item::{ItemId, ItemRegistry, ItemStack, ITEM_DARK_OAK_LOG, ITEM_FURNACE, ITEM_GRASS,
           ITEM_LOG, ITEM_PUMPKIN, ITEM_SMOKER, ITEM_STONE_SLAB, ITEM_WOOD_STAIRS, ITEM_WOODEN_DOOR},
    item::{ITEM_ACTIVATOR_RAIL, ITEM_DETECTOR_RAIL, ITEM_LADDER, ITEM_POWERED_RAIL,
           ITEM_RAIL, ITEM_REDSTONE_TORCH, ITEM_TORCH, ITEM_OAK_TRAPDOOR, ITEM_OAK_FENCE_GATE, ITEM_OAK_FENCE, ITEM_COBBLESTONE_WALL},
    item::{ITEM_ENCHANTED_BOOK, ITEM_IRON_BOOTS, ITEM_IRON_CHESTPLATE, ITEM_IRON_HELMET,
           ITEM_IRON_LEGGINGS, ITEM_IRON_SWORD, ITEM_DIAMOND, ITEM_WHEAT, ITEM_BREAD, ITEM_SHULKER_BOX},
    math::{IVec3, Vec3}, save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};

const SEED: u64 = 0x4152_5445_2026;
const Y: i32 = 210;
const SAMPLE: [ItemId; 12] = [
    ITEM_LOG, ITEM_DARK_OAK_LOG, ITEM_GRASS, ITEM_PUMPKIN, ITEM_FURNACE,
    ITEM_STONE_SLAB, ITEM_WOOD_STAIRS, ITEM_SMOKER, ITEM_OAK_FENCE, ITEM_COBBLESTONE_WALL,
    ITEM_OAK_FENCE_GATE, ITEM_WOODEN_DOOR,
];

// Fileira separada dos fornos e dos blocos já comparados.
const EXTRA_DROPS: [ItemId; 8] = [
    ITEM_TORCH, ITEM_REDSTONE_TORCH, ITEM_LADDER, ITEM_OAK_TRAPDOOR,
    ITEM_RAIL, ITEM_POWERED_RAIL, ITEM_DETECTOR_RAIL, ITEM_ACTIVATOR_RAIL,
];

// Série de itens que não devem reutilizar minérios ou outros blocos.
// Fica perto da entrada para comparar antes de recolher e abrir o inventário.
const ITEM_DROPS: [ItemId; 5] = [ITEM_DIAMOND, ITEM_WHEAT, ITEM_BREAD, ITEM_IRON_SWORD, ITEM_SHULKER_BOX];

fn make(out: &Path, include_snow: bool) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(out)?;
    let items = ItemRegistry::new();
    let mut world = World::new(SEED);
    for x in -12..=12 {
        for z in -10..=8 {
            world.set_block_quiet(IVec3::new(x,Y,z),STONE);
        }
    }
    let start = Vec3::new(0.5, (Y+1) as f32, -8.5);
    let sample: Vec<(IVec3, BlockId)> = SAMPLE.iter().enumerate().map(|(i,id)| {
        let x = i as i32 * 2 - 11;
        (IVec3::new(x,Y+1,-1), items.get(*id).unwrap().places.unwrap())
    }).collect();
    let mut drops = Vec::new();
    for ((at, block), id) in sample.iter().zip(SAMPLE) {
        world.set_block_quiet(*at,*block);
        if id == ITEM_WOODEN_DOOR {
            world.set_block_quiet(*at + IVec3::new(0,1,0), door_block(true,false,0));
        }
        drops.push(DroppedItem::new(
            ItemStack::new(&items,id,1), Vec3::new(at.x as f32+0.5, (Y+1) as f32+0.15, -2.5), Vec3::ZERO,
        ));
    }
    // Duas estações já queimando à frente; as outras na fileira
    // continuam apagadas para comparação sem esperar nem fabricar.
    let mut furnaces = HashMap::new();
    for (x, block) in [(-2, FURNACE), (2, SMOKER)] {
        let pos = IVec3::new(x,Y+1,-5);
        world.set_block_quiet(pos,block);
        let mut f = FurnaceState::new();
        f.burn_total = 80.0;
        f.burn_remaining = f.burn_total;
        furnaces.insert(pos, f);
    }
    for (i, id) in EXTRA_DROPS.into_iter().enumerate() {
        let x = i as f32 * 2.0 - 6.5;
        drops.push(DroppedItem::new(
            ItemStack::new(&items, id, 1), Vec3::new(x, (Y+1) as f32 + 0.15, -3.5), Vec3::ZERO,
        ));
    }
    for (i, id) in ITEM_DROPS.into_iter().enumerate() {
        drops.push(DroppedItem::new(
            ItemStack::new(&items, id, 1), Vec3::new(i as f32 - 1.0, (Y+1) as f32 + 0.15, -6.2), Vec3::ZERO,
        ));
    }
    let anvil = IVec3::new(-5,Y+1,-7);
    world.set_block_quiet(anvil, ANVIL);
    world.set_drop_records(&drops,&items).map_err(|e|format!("itens: {e:?}"))?;
    for (mode,title) in [(GameMode::Survival,"QA Texturas no Mundo"),(GameMode::Creative,"QA Texturas no Criativo")] {
        let mut s = SurvivalState::new();
        s.mode = mode;
        for (i,id) in SAMPLE.into_iter().enumerate() {
            s.inventory.slots[if i < 9 { 9+i } else { 27+i-9 }] = Some(ItemStack::new(&items,id,1));
        }
        for (i, id) in EXTRA_DROPS.into_iter().enumerate() {
            s.inventory.slots[18 + i] = Some(ItemStack::new(&items, id, 1));
        }
        if mode == GameMode::Survival {
            s.experience.add(139); // 10 níveis para a bancada da bigorna.
            for (i, id) in [ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_LEGGINGS,
                ITEM_IRON_BOOTS,ITEM_IRON_SWORD,ITEM_ENCHANTED_BOOK].into_iter().enumerate() {
                let mut item = ItemStack::new(&items,id,1);
                if id == ITEM_ENCHANTED_BOOK { item.enchants.set(Enchantment::Sharpness, 2); }
                s.inventory.slots[30+i] = Some(item);
            }
        }
        let entry = create_world_entry(&out.join("mundos"),title,SEED,mode.name())?;
        save_game(&world,&PlayerSave::new(start,std::f32::consts::PI,-0.13,start,s),&furnaces,&entry.save_path)?;
        let back = load_game(&entry.save_path)?;
        let p = back.player.unwrap();
        assert_eq!(p.survival.mode,mode);
        assert_eq!(back.world.get_block(anvil), ANVIL);
        if mode == GameMode::Survival {
            assert_eq!(p.survival.inventory.slots[30].unwrap().item, ITEM_IRON_HELMET);
            let book = p.survival.inventory.slots[35].unwrap();
            assert_eq!(book.item, ITEM_ENCHANTED_BOOK);
            assert_eq!(book.enchants.level(Enchantment::Sharpness),2);
            assert!(p.survival.experience.level >= 2);
        }
        assert_eq!(back.furnaces.len(), 2);
        for (&at, f) in &back.furnaces {
            assert_eq!(f.burn_remaining, 80.0);
            assert_eq!(back.world.get_block(at),world.get_block(at));
        }
        let door = sample[SAMPLE.len()-1].0;
        assert_eq!(back.world.get_block(door + IVec3::new(0,1,0)),door_block(true,false,0));
        assert_eq!(back.world.drop_records().len(),SAMPLE.len() + EXTRA_DROPS.len() + ITEM_DROPS.len());
        for (i,(at,id)) in sample.iter().enumerate() {
            assert_eq!(back.world.get_block(*at),*id);
            assert_eq!(p.survival.inventory.slots[if i < 9 { 9+i } else { 27+i-9 }].unwrap().item,SAMPLE[i]);
        }
        let mut actual: Vec<_> = back.world.drop_records().iter().map(|d| d.stack.item.0).collect();
        actual.sort_unstable();
        for (i, id) in EXTRA_DROPS.into_iter().enumerate() {
            assert_eq!(p.survival.inventory.slots[18 + i].unwrap().item, id);
        }
        let mut expected: Vec<_> = SAMPLE.into_iter().chain(EXTRA_DROPS).chain(ITEM_DROPS).map(|id| id.0).collect();
        expected.sort_unstable();
        assert_eq!(actual,expected);
    }
    if include_snow { make_snow_scene(out)?; }
    Ok(())
}

/// O save contém a câmera, não uma réplica editada da floresta.
/// O jogo regenera a taiga natural com o gerador da própria prévia.
fn make_snow_scene(out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let seed = 0;
    let (x, z) = (-107, -2319);
    let y = terrain_height(seed, x, z);
    let mut world = World::new(seed);
    world.generate_area(ChunkPos::from_world(x,z), 1);
    let tree = IVec3::new(x, y+1, z);
    assert_eq!(world.get_block(tree), SPRUCE_LOG);
    let clear = |px: i32, pz: i32| {
        let h = terrain_height(seed, px, pz);
        (h-y).abs() <= 1
            && world.get_block(IVec3::new(px,h,pz)) == GRASS
            && matches!(world.get_block(IVec3::new(px,h+1,pz)), SNOW_LAYER | jogo_voxel::block::AIR)
            && world.get_block(IVec3::new(px,h+2,pz)).is_air()
    };
    let (dx, dz, distance) = (3..=5).find_map(|distance| {
        [(1,0),(-1,0),(0,1),(0,-1)].into_iter()
            .find(|&(dx,dz)| (1..=distance).all(|d| clear(x+dx*d,z+dz*d)))
            .map(|(dx,dz)| (dx,dz,distance))
    }).ok_or("sem ponto com visão da base na taiga de QA")?;
    let (px, pz) = (x+dx*distance,z+dz*distance);
    let camera = Vec3::new(px as f32+0.5, terrain_height(seed,px,pz) as f32+1.2, pz as f32+0.5);
    let yaw = (dx as f32).atan2(dz as f32);
    let pitch = (y as f32+1.4-camera.y-1.62).atan2(distance as f32);
    let mode = GameMode::Creative;
    let mut player = SurvivalState::new();
    player.mode = mode;
    let entry = create_world_entry(&out.join("mundos"),"QA Arvores na Neve",seed,mode.name())?;
    save_game(&world,&PlayerSave::new(camera,yaw,pitch,camera,player),&HashMap::new(),&entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.world.chunk_count(), 0);
    assert_eq!(back.player.unwrap().pos, camera);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args.next().ok_or("uso: dot_qa_quatro_texturas <pasta nova>")?;
    let include_snow = match args.next() {
        None => false,
        Some(flag) if flag == "--neve" => true,
        Some(_) => return Err("opção desconhecida; use --neve para incluir a taiga".into()),
    };
    if args.next().is_some() { return Err("parâmetros demais".into()); }
    make(Path::new(&out), include_snow)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cenas_reabrem_quatro_formas_chamas_e_taiga_natural() {
        let dir=std::env::temp_dir().join(format!("tc-quatro-texturas-{}",std::process::id()));
        make(&dir, true).unwrap();
        assert!(make(&dir, true).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
