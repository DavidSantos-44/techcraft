use jogo_voxel::{
    block::{AIR,GLOWSTONE,STONE,WATER},chunk::ChunkPos,
    drops::{split_xp_orbs,update_xp_orbs},generation::generate_chunk,
    item::ItemRegistry,math::{IVec3,Vec3},physics::Player,
    save::{load_game,save_game,PlayerSave},
    shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_orbe_pouso <pasta-nova>")?);
    if args.next().is_some(){return Err("informe só uma pasta nova".into());}
    std::fs::create_dir(&out)?;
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
    let at=Vec3::new(8.5,148.0,7.5);
    let dry=Vec3::new(8.5,151.0,10.5);
    let r=ItemRegistry::new();
    for (name,level,xp,expected) in [("QA orbes com respawn perto",10,160,70)] {
        let mut p=SurvivalState::new();
        p.health=4.;p.hunger=16.;p.experience.add(xp);
        let entry=create_world_entry(&out.join("mundos"),name,seed,GameMode::Survival.name())?;
        save_game(&w,&PlayerSave::new(at,0.,0.,dry,p),&HashMap::new(),&entry.save_path)?;
        let mut reopened=load_game(&entry.save_path)?;
        let save=reopened.player.take().ok_or("faltou jogador")?;
        let mut p=save.survival;
        assert_eq!(p.experience.level,level);
        let mut body=Player::new(save.pos);
        let mut frame=0;
        while !p.is_dead()&&frame<440 {
            body.update(&reopened.world,Vec3::ZERO,false,false,0.05);
            p.tick_environment(0.05,body.in_water,body.head_in_water,body.in_lava,&r);
            frame+=1;
        }
        assert!(p.is_dead());
        let drop=p.experience.die();
        assert_eq!(drop,expected);
        assert_eq!(p.experience.total,0);
        let mut orbs=split_xp_orbs(drop,body.pos+Vec3::new(0.,0.5,0.));
        for orb in &mut orbs {orb.pickup_delay=2.;}
        reopened.world.set_orb_records(&orbs).unwrap();
        let check=out.join("verificacao-interna.sav");
        save_game(&reopened.world,&PlayerSave::new(dry,0.,0.,dry,p),&HashMap::new(),&check)?;
        let mut again=load_game(&check)?;
        assert_eq!(again.player.unwrap().survival.experience.total,0);
        let mut orbs=again.world.take_orb_records();
        assert!((dry-body.pos).length()<8.0);
        for _ in 0..39 {
            assert_eq!(update_xp_orbs(&mut orbs,&again.world,dry,0.05),0);
            assert!(orbs.iter().all(|o|o.pos.y>=148.0 && (o.pos-dry).length()<8.0));
        }
        let total:u32=(0..120).map(|_|update_xp_orbs(&mut orbs,&again.world,body.pos,0.05)).sum();
        assert_eq!(total,expected);
        assert_eq!(update_xp_orbs(&mut orbs,&again.world,body.pos,0.05),0);
        std::fs::remove_file(check)?;
        println!("{name}: 39 passos perto sem coletar ou atravessar piso; {total} XP recolhido uma vez após o atraso.");
    }
    Ok(())
}
