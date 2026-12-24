use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{FURNACE,SMOKER,STONE},chunk::{Chunk,ChunkPos},furnace::{FurnaceKind,FurnaceState},
    item::{ItemRegistry,ItemStack,ITEM_COAL,ITEM_COOKED_PORK,ITEM_IRON_INGOT,ITEM_RAW_IRON,ITEM_RAW_PORK,ITEM_STONE},
    math::{IVec3,Vec3},physics::Player,raycast::raycast_selection,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,storage::shift_transfer,survival::{GameMode,SurvivalState},world::World,
};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let dir=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_forno_shift <pasta-nova>")?);
    std::fs::create_dir(&dir)?;
    let seed=20261215;
    let reg=ItemRegistry::new();
    for (name,block,kind,ingredient,product,secs,version) in [
        ("QA Retirada da fornalha com Shift",FURNACE,FurnaceKind::Furnace,ITEM_RAW_IRON,ITEM_IRON_INGOT,50.,16),
        ("QA Retirada do defumador com Shift",SMOKER,FurnaceKind::Smoker,ITEM_RAW_PORK,ITEM_COOKED_PORK,25.,27),
    ] {
        let mut w=World::new(seed);
        let cp=ChunkPos::new(0,0);
        w.insert_chunk(Chunk::new(cp));
        let y=131;
        for x in 5..13 {for z in 4..15 {w.set_block_quiet(IVec3::new(x,y-1,z),STONE);}}
        let at=IVec3::new(8,y,8);
        w.set_block_quiet(at,block);
        w.relight_positions(&[cp]);
        let mut f=FurnaceState {
            input:Some(ItemStack::new(&reg,ingredient,5)),
            fuel:Some(ItemStack::new(&reg,ITEM_COAL,5)),
            ..FurnaceState::new()
        };
        assert_eq!(f.tick_for(kind,secs,&reg),5);
        assert_eq!(f.output.unwrap().item,product);
        assert_eq!(f.fuel.unwrap().count,4);
        let mut s=SurvivalState::new();
        s.inventory.slots.fill(Some(ItemStack::new(&reg,ITEM_STONE,64)));
        s.inventory.slots[0]=Some(ItemStack::new(&reg,product,63));
        s.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_COAL,62));
        let feet=Vec3::new(8.5,y as f32,11.5);
        let mut view=Player::new(feet);view.pitch=-0.30;
        let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,s);
        let entry=create_world_entry(&dir.join("mundos"),name,seed,GameMode::Survival.name())?;
        save_game(&w,&player,&HashMap::from([(at,f)]),&entry.save_path)?;
        let mut reopened=load_game(&entry.save_path)?;
        assert_eq!(reopened.versao,version);
        assert_eq!(raycast_selection(&reopened.world,view.eye(),view.look_dir(),6.).unwrap().block,at);
        let mut player=reopened.player.take().unwrap();
        let f=reopened.furnaces.get_mut(&at).unwrap();
        let xp=f.xp_pending;
        assert!(shift_transfer(std::slice::from_mut(&mut f.fuel),0,&mut player.survival.inventory.slots,&reg));
        assert_eq!(f.fuel.unwrap().count,2);
        assert_eq!(f.xp_pending,xp);
        assert!(shift_transfer(std::slice::from_mut(&mut f.output),0,&mut player.survival.inventory.slots,&reg));
        assert_eq!(f.output.unwrap().count,4);
        assert!(!shift_transfer(std::slice::from_mut(&mut f.output),0,&mut player.survival.inventory.slots,&reg));
        assert!(f.claim_player_xp(seed,at,&mut player.survival.use_counter)>0);
        assert_eq!(f.claim_player_xp(seed,at,&mut player.survival.use_counter),0);
        println!("{name}: reabriu v{version}, 2 carvões e 1 produto cabem; sobra no slot, sem segundo XP.");
    }
    Ok(())
}
