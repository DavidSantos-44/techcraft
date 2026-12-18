use std::{collections::HashMap, path::Path};
use jogo_voxel::{
    block::{CRAFTING_TABLE,GLOWSTONE,STONE},
    chunk::ChunkPos,
    item::{ItemRegistry,ItemStack,ITEM_CHEST,ITEM_DIAMOND,ITEM_IRON_PICKAXE,ITEM_SHULKER_SHELL},
    math::{IVec3,Vec3},
    save::{self,PlayerSave,shulker_box_profile::{self,QA_SLUG}},
    shell::create_world_entry,
    shulker_box::{BoxAnchor,ShulkerBoxes},
    survival::{GameMode,SurvivalState},
    world::World,
};

const NAME: &str = "QA Caixa Shulker";
const SEED: u64 = 17285;
fn cell(x: i32, y: i32, z: i32) -> IVec3 { IVec3::new(x,210+y,z) }

fn make_new(root:&Path) -> Result<(),Box<dyn std::error::Error>> {
    std::fs::create_dir(root)?;
    let items=ItemRegistry::new();
    let mut world=World::new(SEED);
    for x in -10..=10 {
        for z in -10..=10 {
            world.set_block_quiet(cell(x,-1,z),if x%5==0 && z%5==0 {GLOWSTONE} else {STONE});
            if x==-10 || x==10 || z==-10 || z==10 { world.set_block_quiet(cell(x,0,z),STONE); }
        }
    }
    let placed=cell(0,0,0);
    world.set_block_quiet(cell(2,0,0),CRAFTING_TABLE);
    let mut boxes=ShulkerBoxes::default();
    let mut ingredients=[
        Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
        Some(ItemStack::new(&items,ITEM_CHEST,1)),
        Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
    ];
    let stack=boxes.craft_packed(&mut ingredients,&items)
        .map_err(|_|"receita da estação não montada")?;
    let id=boxes.place_from_slot(&mut world,placed,&mut Some(stack),&items)
        .map_err(|_|"caixa QA não colocada")?;
    let diamonds=ItemStack::new(&items,ITEM_DIAMOND,3);
    let anchor=BoxAnchor {dimension:world.dimension,pos:placed};
    if boxes.insert(anchor,diamonds,&items).is_some() { return Err("conteúdo QA não coube".into()); }
    world.relight_area(ChunkPos::new(0,0));
    let feet=Vec3::new(0.5,210.,4.5);
    let mut survival=SurvivalState::new();
    survival.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_IRON_PICKAXE,1));
    survival.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,2));
    survival.inventory.slots[2]=Some(ItemStack::new(&items,ITEM_CHEST,1));
    let player=PlayerSave::new(feet,0.,-0.30,feet,survival);
    let entry=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,QA_SLUG);
    let inner=save::game_to_bytes(&world,Some(&player),&HashMap::new());
    let bytes=shulker_box_profile::seal(&inner,&boxes,&[],&items)?;
    std::fs::write(&entry.save_path,bytes)?;
    let (opened,game)=shulker_box_profile::QaSession::open(root,&entry.save_path,&items)?;
    assert_eq!(game.world.get_block(placed),jogo_voxel::block::SHULKER_BOX_QA);
    assert_eq!(opened.boxes.contents(id).unwrap().slots[0],Some(diamonds));
    Ok(())
}

fn main() -> Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let dest=args.next().ok_or("uso: dot_qa_caixa_shulker <diretório-novo>")?;
    if args.next().is_some() {return Err("informe somente um diretório novo".into());}
    make_new(Path::new(&dest))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qa_gera_reabre_e_nao_sobrescreve_cenario_existente() {
        let root=std::env::temp_dir().join(format!("tc-prev-shulker-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        make_new(&root).unwrap();
        assert!(make_new(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
