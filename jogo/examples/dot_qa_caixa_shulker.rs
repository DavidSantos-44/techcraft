use std::{collections::HashMap, path::Path};
use jogo_voxel::{
    block::{comparator_block,CHEST,CRAFTING_TABLE,GLOWSTONE,HOPPER,LEVER_ON,REDSTONE_LAMP_OFF,STONE},
    chunk::ChunkPos,
    item::{ItemRegistry,ItemStack,ITEM_CHEST,ITEM_COBBLESTONE,ITEM_DIAMOND,ITEM_IRON_PICKAXE,ITEM_SHULKER_SHELL},
    math::{IVec3,Vec3},
    save::{self,PlayerSave,SaveExtras,shulker_box_profile::{self,QA_SLUG}},
    shell::create_world_entry,
    shulker_box::{BoxAnchor,ShulkerBoxes},
    storage::ChestState,
    survival::{GameMode,SurvivalState},
    tech::TechState,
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
    // Segunda estação isolada: funil da fonte enche a caixa; o
    // funil inferior começa travado pela alavanca para a lâmpada
    // permanecer visível até o jogador liberar a saída.
    let source=cell(5,4,-3);
    let inlet=cell(5,3,-3);
    let relay_box=cell(5,2,-3);
    let outlet=cell(5,1,-3);
    let sink=cell(5,0,-3);
    let toggle=cell(5,1,-2);
    let lamp=cell(7,2,-3);
    for (pos,id) in [(source,CHEST),(inlet,HOPPER),(outlet,HOPPER),(sink,CHEST),
                     (toggle,LEVER_ON),(cell(5,0,-2),STONE),(cell(6,1,-3),STONE),
                     (cell(6,2,-3),comparator_block(2,false,0)),(lamp,REDSTONE_LAMP_OFF)] {
        world.set_block_quiet(pos,id);
    }
    let mut second=[Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
                    Some(ItemStack::new(&items,ITEM_CHEST,1)),
                    Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1))];
    let stack=boxes.craft_packed(&mut second,&items).map_err(|_|"segunda caixa QA inválida")?;
    boxes.place_from_slot(&mut world,relay_box,&mut Some(stack),&items)
        .map_err(|_|"estação de funis inválida")?;
    let mut stock=ChestState::new();
    stock.slots[0]=Some(ItemStack::new(&items,ITEM_COBBLESTONE,3));
    let chests=HashMap::from([(source,stock)]);
    let mut tech=TechState::new();
    tech.ensure_kinetic(inlet);
    tech.ensure_kinetic(outlet);
    // Funil sem outro recipiente: o jogador pode trocar as cinco
    // pilhas e confirmar persistência sem a automação mover o alvo.
    let display=cell(-4,0,2);
    world.set_block_quiet(display,HOPPER);
    let demo=tech.kinetic.ensure_node(display);
    let distinct=[ITEM_DIAMOND,ITEM_COBBLESTONE,ITEM_CHEST,ITEM_SHULKER_SHELL,ITEM_IRON_PICKAXE]
        .map(|item|Some(ItemStack::new(&items,item,1)));
    demo.hopper_buffer=distinct[0];
    demo.hopper_extra_qa=Some(Box::new([distinct[1],distinct[2],distinct[3],distinct[4]]));
    world.relight_area(ChunkPos::new(0,0));
    let feet=Vec3::new(0.5,210.,4.5);
    let mut survival=SurvivalState::new();
    survival.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_IRON_PICKAXE,1));
    survival.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,2));
    survival.inventory.slots[2]=Some(ItemStack::new(&items,ITEM_CHEST,1));
    let player=PlayerSave::new(feet,0.,-0.30,feet,survival);
    let entry=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name())?;
    assert_eq!(entry.slug,QA_SLUG);
    let extras=SaveExtras {furnaces:&HashMap::new(),chests:&chests,button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:Some(&tech),village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let inner=save::game_to_bytes_dimensions(SEED,&world,Some(&player),&extras,&[]);
    let hoppers=shulker_box_profile::collect_hopper_extensions([(&world,&tech)])?;
    let bytes=shulker_box_profile::seal_with_hoppers(&inner,&boxes,&[],&hoppers,&items)?;
    std::fs::write(&entry.save_path,bytes)?;
    let (opened,game)=shulker_box_profile::QaSession::open(root,&entry.save_path,&items)?;
    assert_eq!(game.world.get_block(placed),jogo_voxel::block::SHULKER_BOX_QA);
    assert_eq!(opened.boxes.contents(id).unwrap().slots[0],Some(diamonds));
    assert!(game.tech.kinetic.nodes.contains_key(&inlet) && game.tech.kinetic.nodes.contains_key(&outlet));
    assert_eq!(game.world.get_block(toggle),LEVER_ON);
    assert_eq!(game.world.get_block(lamp),REDSTONE_LAMP_OFF);
    assert_eq!(game.chests[&source].slots[0].unwrap().count,3);
    assert_eq!(game.tech.kinetic.nodes[&display].hopper_slots_qa(),distinct);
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
