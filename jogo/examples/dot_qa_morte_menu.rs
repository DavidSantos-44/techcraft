use jogo_voxel::{
    block::{AIR,GLOWSTONE,STONE,WATER},chunk::ChunkPos,crafting::CraftingGrid,
    drops::player_death_drops, generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_APPLE,ITEM_COBBLESTONE,ITEM_IRON_HELMET,ITEM_PLANKS,ITEM_SHIELD},
    math::{IVec3,Vec3},physics::Player,save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let dest=PathBuf::from(args.next().ok_or("use dot_qa_morte_menu <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&dest)?;
    let seed=20261215;
    let c=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,c));
    for x in 2..=13 {for z in 3..=14 {for y in 146..=154 {
        let wall=x==2||x==13||z==3||z==14;
        let pool=(5..=11).contains(&x)&&(5..=9).contains(&z);
        w.set_block_quiet(IVec3::new(x,y,z),if wall||y<148||y==154 {STONE}
                         else if pool&&y<151 {WATER}
                         else if !pool&&y<151 {STONE}
                         else {AIR});
    }}}
    w.set_block_quiet(IVec3::new(8,153,12),GLOWSTONE);
    w.relight_positions(&[c]);
    let position=Vec3::new(8.5,148.0,7.5);
    let dry=Vec3::new(8.5,151.0,11.5);
    let r=ItemRegistry::new();
    let mut p=SurvivalState::new();
    p.health=4.;p.hunger=16.;
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_APPLE,4));
    p.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_PLANKS,6));
    p.inventory.slots[2]=Some(ItemStack::new(&r,ITEM_COBBLESTONE,7));
    p.armor[0]=Some(ItemStack::new(&r,ITEM_IRON_HELMET,1));
    p.set_offhand(Some(ItemStack::new(&r,ITEM_SHIELD,1)),&r).unwrap();
    let entry=create_world_entry(&dest.join("mundos"),"QA morte com inventario aberto",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(position,0.,0.,dry,p),&HashMap::new(),&entry.save_path)?;
    let reopened=load_game(&entry.save_path)?;
    let save=reopened.player.ok_or("faltou jogador")?;
    assert_eq!(save.spawn,dry);
    let mut p=save.survival;
    let mut grid=CraftingGrid::new(2,2);
    grid.cells[0]=p.inventory.slots[1].take();
    let mut cursor=p.inventory.click_slot(0,None,false,&r);
    let mut player=Player::new(save.pos);
    let mut frame=0;
    while !p.is_dead()&&frame<440 {
        player.update(&reopened.world,Vec3::ZERO,false,false,0.05);
        p.tick_environment(0.05,player.in_water,player.head_in_water,player.in_lava,&r);
        frame+=1;
    }
    assert!(p.is_dead());
    assert!(frame>300,"janela para mover pilhas no inventário");
    let drops=player_death_drops(&mut p,&mut grid,&mut [],&mut cursor,player.pos);
    assert_eq!(drops.len(),5);
    assert!(p.inventory.slots.iter().all(Option::is_none));
    assert!(p.offhand().is_none()&&p.armor.iter().all(Option::is_none));
    assert!(grid.cells.iter().all(Option::is_none)&&cursor.is_none());
    println!("PASSOU: reabriu a bancada, afogamento em {:.2}s, cinco pilhas no local e inventário de renascer vazio.",frame as f32*0.05);
    Ok(())
}
