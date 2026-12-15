//! Cena descartável: dois tipos de item e três orbes, fora do alcance inicial.
use jogo_voxel::{
    block::{AIR,CRAFTING_TABLE,GLASS,PLANKS},chunk::ChunkPos,
    drops::{update_drops,update_xp_orbs,DroppedItem,XpOrb},generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_BUCKET,ITEM_DIAMOND},math::{IVec3,Vec3},
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let output=PathBuf::from(args.next().ok_or("use dot_qa_salvar_chao <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&output)?;
    let seed=20261212;
    let cp=ChunkPos::from_world(8,8);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,cp));
    let floor=(0..=15).flat_map(|z|(4..=12).map(move|x|(x,z)))
        .map(|(x,z)|w.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 0..=15 {for x in 4..=12 {
        w.set_block_quiet(IVec3::new(x,floor,z),PLANKS);
        let edge=x==4||x==12||z==0||z==15;
        for yy in 1..=3 {
            w.set_block_quiet(IVec3::new(x,floor+yy,z),if yy==1&&edge{GLASS}else{AIR});
        }
    }}
    w.set_block_quiet(IVec3::new(6,floor+1,13),CRAFTING_TABLE);
    w.relight_positions(&[cp]);
    let y=(floor+1) as f32;
    let spawn=Vec3::new(8.5,y,13.8);
    let registry=ItemRegistry::new();
    let items=[
        DroppedItem::new(ItemStack::new(&registry,ITEM_DIAMOND,4),Vec3::new(8.25,y+0.24,11.3),Vec3::ZERO),
        DroppedItem::new(ItemStack::new(&registry,ITEM_BUCKET,3),Vec3::new(8.75,y+0.24,11.3),Vec3::ZERO),
    ];
    let orbs=[(3,-0.22),(7,0.22),(17,0.0)].map(|(amount,dx)|XpOrb{
        amount, pos:Vec3::new(spawn.x+dx,y+0.19,2.8), vel:Vec3::ZERO,
        age:0.0, pickup_delay:0.0,
    });
    w.set_drop_records(&items,&registry).map_err(|e|format!("itens: {e:?}"))?;
    w.set_orb_records(&orbs).map_err(|e|format!("orbes: {e:?}"))?;
    let player=PlayerSave::new(spawn,0.0,-0.20,spawn,SurvivalState::new());
    let entry=create_world_entry(&output.join("mundos"),"QA salvar itens e XP no chão",
        seed,GameMode::Survival.name())?;
    save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
    let mut reopened=load_game(&entry.save_path)?;
    let mut dropped=reopened.world.take_drop_records();
    let mut xp=reopened.world.take_orb_records();
    assert_eq!(dropped,items);
    assert_eq!(xp,orbs);
    let mut survival=reopened.player.take().unwrap().survival;
    for _ in 0..100 {
        assert_eq!(update_drops(&mut dropped,&reopened.world,spawn,&mut survival.inventory,&registry,0.05),0);
        assert_eq!(update_xp_orbs(&mut xp,&reopened.world,spawn,0.05),0);
    }
    assert_eq!((dropped.len(),xp.len()),(2,3));
    println!("QA reaberta: 2 pilhas (7 itens) e 3 orbes (27 XP); sem recolher parado por 5 s.");
    Ok(())
}
