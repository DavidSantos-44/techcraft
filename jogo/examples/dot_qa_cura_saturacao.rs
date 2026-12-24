use jogo_voxel::{
    block::{AIR,GLOWSTONE,STONE}, chunk::ChunkPos,
    eating::{EatingUse,EAT_TICKS}, generation::generate_chunk,
    item::{ItemRegistry,ItemStack,ITEM_APPLE,ITEM_COOKED_BEEF},
    math::{IVec3,Vec3}, save::{load_game,save_game,PlayerSave}, shell::create_world_entry,
    survival::{GameMode,SurvivalState}, world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let dest=PathBuf::from(args.next().ok_or("use dot_qa_cura_saturacao <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&dest)?;
    let seed=20261215;
    let c=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,c));
    for x in 3..=12 {for z in 4..=13 {for y in 146..=154 {
        let wall=x==3||x==12||z==4||z==13;
        w.set_block_quiet(IVec3::new(x,y,z),if wall||y<148||y==154 {STONE}else{AIR});
    }}}
    w.set_block_quiet(IVec3::new(8,153,8),GLOWSTONE);
    w.relight_positions(&[c]);
    let pose=Vec3::new(8.5,148.,9.5);
    let r=ItemRegistry::new();
    for (name,hunger,food,expected) in [
        ("QA cura 1 - bife e fome cheia",12.,ITEM_COOKED_BEEF,11.),
        ("QA cura 2 - maca sem encher a fome",15.,ITEM_APPLE,10.),
    ] {
        let mut p=SurvivalState::new();
        p.health=10.;p.hunger=hunger;p.saturation=0.;
        p.inventory.slots[0]=Some(ItemStack::new(&r,food,1));
        let entry=create_world_entry(&dest.join("mundos"),name,seed,GameMode::Survival.name())?;
        save_game(&w,&PlayerSave::new(pose,0.0,0.0,pose,p),&HashMap::new(),&entry.save_path)?;
        let reopened=load_game(&entry.save_path)?;
        let mut p=reopened.player.ok_or("faltou jogador")?.survival;
        let mut using=EatingUse::default();
        assert!(using.begin(&p,&r));
        for _ in 0..EAT_TICKS-1 {
            assert!(using.advance(0.05,true,&mut p,&r).is_none());
            p.tick(0.05);
        }
        assert!(using.advance(0.05,true,&mut p,&r).unwrap().consumed);
        assert_eq!(p.health,10.);
        for i in 0..10 {
            p.tick(0.05);
            if i<9 {assert_eq!(p.health,10.);}
        }
        assert_eq!(p.health,expected);
        if expected==10. {
            for _ in 10..80 {p.tick(0.05);}
            assert_eq!(p.health,11.);
        }
        println!("{name}: a +0,5 s após terminar de comer, vida 10→{expected}.");
    }
    Ok(())
}
