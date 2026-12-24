use std::{collections::HashMap,path::Path};
use jogo_voxel::{
    block::{self, AIR, DRAGON_EGG, FURNACE, GLASS, GLOWSTONE, GOLD_BLOCK, LEVER_OFF, STONE},
    chunk::ChunkPos,
    item::{ItemRegistry,ItemStack,ITEM_BLAZE_ROD,ITEM_CHORUS_FRUIT,ITEM_COAL},
    math::{IVec3,Vec3},
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};

const NAME: &str = "QA Ovo e Fruta do Coro";
const Y: i32 = 210;
fn p(x: i32, y: i32, z: i32) -> IVec3 { IVec3::new(x,Y+y,z) }

fn make(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(root)?;
    let seed = 17284;
    let mut world = World::new(seed);
    for x in -24_i32..=24 {
        for z in -24_i32..=24 {
            let edge = x.abs() == 24 || z.abs() == 24;
            for h in -7..=-2 { world.set_block_quiet(p(x,h,z),STONE); }
            world.set_block_quiet(p(x,-1,z),if x % 8 == 0 && z % 8 == 0 { GLOWSTONE } else { STONE });
            for h in 0..=1 {
                world.set_block_quiet(p(x,h,z), if edge { GLASS } else { AIR });
            }
        }
    }
    for (pos,id) in [
        (p(0,0,0),GOLD_BLOCK),(p(0,1,0),DRAGON_EGG),
        (p(5,0,3),block::piston_block(0,2)),(p(6,0,3),DRAGON_EGG),
        (p(5,0,4),LEVER_OFF),(p(-4,0,3),FURNACE),(p(-5,0,3),block::CRAFTING_TABLE)
    ] {
        world.set_block_quiet(pos,id);
    }
    world.relight_area(ChunkPos::new(0,0));
    let feet = Vec3::new(0.5,Y as f32,4.5);
    let mut survival = SurvivalState::new();
    let items = ItemRegistry::new();
    for (slot,item,count) in [(0,ITEM_CHORUS_FRUIT,12),(1,ITEM_COAL,4),(2,ITEM_BLAZE_ROD,4)] {
        survival.inventory.slots[slot] = Some(ItemStack::new(&items,item,count));
    }
    let player = PlayerSave::new(feet,0.,-0.27,feet,survival);
    let entry = create_world_entry(&root.join("mundos"),NAME,seed,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.world.get_block(p(0,1,0)),DRAGON_EGG);
    assert_eq!(back.world.get_block(p(6,0,3)),DRAGON_EGG);
    assert_eq!(back.world.get_block(p(5,0,4)),LEVER_OFF);
    assert_eq!(back.player.expect("jogador QA").survival.inventory.count_item(ITEM_CHORUS_FRUIT),12);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args.next().ok_or("uso: dot_qa_ovo_coro <pasta-nova>")?;
    if args.next().is_some() { return Err("informe só uma pasta nova".into()); }
    make(Path::new(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn monta_e_reabre_rota_qa_sem_sobrescrever_pasta_existente() {
        let tmp = std::env::temp_dir().join(format!("techcraft-ovo-coro-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        make(&tmp).unwrap();
        assert!(make(&tmp).is_err());
        std::fs::remove_dir_all(tmp).unwrap();
    }
}
