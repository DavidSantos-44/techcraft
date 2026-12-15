use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{CRAFTING_TABLE,STONE},chunk::{Chunk,ChunkPos},crafting::{recipes,CraftingGrid},
    item::{Inventory,ItemRegistry,ItemStack,ITEM_LOG,ITEM_PLANKS,ITEM_STONE},math::{IVec3,Vec3},
    physics::Player,raycast::raycast_selection,save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let target=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_craft_shift <pasta-nova>")?);
    std::fs::create_dir(&target)?;
    let seed=20261215;
    let cp=ChunkPos::new(0,0);
    let mut world=World::new(seed);world.insert_chunk(Chunk::new(cp));
    let y=131;
    for x in 4..14 {for z in 4..15 {world.set_block_quiet(IVec3::new(x,y-1,z),STONE);}}
    let workbench=IVec3::new(8,y,8);
    world.set_block_quiet(workbench,CRAFTING_TABLE);
    world.relight_positions(&[cp]);
    let items=ItemRegistry::new();
    let stone=ItemStack::new(&items,ITEM_STONE,64);
    let mut st=SurvivalState::new();
    st.inventory.slots.fill(Some(stone));
    st.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PLANKS,59));
    st.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_LOG,4));
    let feet=Vec3::new(8.5,y as f32,11.5);
    let mut view=Player::new(feet);view.pitch=-0.30;
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,st);
    let entry=create_world_entry(&target.join("mundos"),"QA Fabricacao com Shift",seed,GameMode::Survival.name())?;
    save_game(&world,&player,&HashMap::new(),&entry.save_path)?;
    let saved=load_game(&entry.save_path)?;
    assert_eq!(saved.versao,16);
    assert_eq!(raycast_selection(&saved.world,view.eye(),view.look_dir(),6.).unwrap().block,workbench);
    let mut bag=saved.player.unwrap().survival.inventory;
    let mut grid=CraftingGrid::new(3,3);
    let logs=bag.slots[1].unwrap();
    bag.slots[1]=Some(ItemStack{count:1,..logs});
    grid.cells[0]=Some(ItemStack{count:3,..logs});
    let recipes=recipes();
    let spilled=grid.quick_move_output(&mut bag,&recipes,&items);
    assert_eq!(bag.count_item(ITEM_PLANKS),64);
    assert_eq!(spilled,vec![ItemStack::new(&items,ITEM_PLANKS,3)]);
    assert_eq!(grid.cells[0],Some(ItemStack{count:1,..logs}));
    assert!(grid.quick_move_output(&mut bag,&recipes,&items).is_empty());
    for free in 0_u8..=64 {
        let mut bag=Inventory::new();
        bag.slots.fill(Some(stone));
        let initial=64-free;
        bag.slots[0]=(initial!=0).then(||ItemStack::new(&items,ITEM_PLANKS,initial));
        let mut grid=CraftingGrid::new(2,2);
        grid.cells[0]=Some(ItemStack{count:3,..logs});
        let spilled=grid.quick_move_output(&mut bag,&recipes,&items);
        let batches=free.div_ceil(4).min(3);
        let output=batches*4;
        assert_eq!(bag.count_item(ITEM_PLANKS),u32::from(initial+output.min(free)));
        assert_eq!(spilled.iter().map(|s|s.count).sum::<u8>(),output.saturating_sub(free));
        assert_eq!(grid.cells[0].map_or(0,|s|s.count),3-batches);
    }
    println!("Mundo v16 reaberto. 65 capacidades: sem perda, duplicação ou consumo extra. Bancada: 5 tábuas no inventário, 3 no chão, 1 tronco na grade.");
    Ok(())
}
