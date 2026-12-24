use jogo_voxel::{
    block::{AIR,GLOWSTONE,IRON_BLOCK,LAVA,STONE},
    building::{bed_exists_near,bed_spawn,place_bed,probe_bed_respawn,BedRespawnProbe},
    chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_cama_removida <pasta-nova>")?);
    if args.next().is_some(){return Err("informe só uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let c=ChunkPos::new(0,0);
    let bed=IVec3::new(6,148,7);
    let start=Vec3::new(9.5,148.0,11.5);
    for (name,remove,cover,expected) in [
        ("QA cama original",false,false,BedRespawnProbe::Ready(Vec3::new(6.5,148.6,7.5))),
        ("QA cama removida com outra perto",true,false,BedRespawnProbe::Missing),
        ("QA cama removida e duas colunas fechadas",true,true,BedRespawnProbe::Missing),
        ("QA cama original e vizinha impedidas",false,true,BedRespawnProbe::Obstructed),
    ] {
        let mut w=World::new(seed);
        w.insert_chunk(generate_chunk(seed,c));
        for x in 1..=14 {for z in 2..=14 {for y in 145..=155 {
            let shell=x==1||x==14||z==2||z==14;
            w.set_block_quiet(IVec3::new(x,y,z),if shell||y<=147 {STONE}else{AIR});
        }}}
        assert!(place_bed(&mut w,bed,0));
        let spawn=bed_spawn(&w,bed).ok_or("faltou cama no registro")?;
        assert!(place_bed(&mut w,IVec3::new(7,148,7),0));
        if remove {
            w.set_block_quiet(bed,AIR);
            w.set_block_quiet(IVec3::new(bed.x,bed.y,bed.z-1),AIR);
        }
        if cover {
            for x in 4..=9 {for z in 4..=9 {w.set_block_quiet(IVec3::new(x,149,z),STONE);}}
        }
        for z in 9..=11 {for x in 10..=12 {
            w.set_block_quiet(IVec3::new(x,147,z),if x==11&&z==10 {LAVA}else{IRON_BLOCK});
        }}
        w.set_block_quiet(IVec3::new(3,150,8),GLOWSTONE);
        w.relight_positions(&[c]);
        let player=PlayerSave::new(start,0.0,-0.12,spawn,SurvivalState::new());
        let entry=create_world_entry(&out.join("mundos"),name,seed,GameMode::Survival.name())?;
        save_game(&w,&player,&HashMap::new(),&entry.save_path)?;
        let reopened=load_game(&entry.save_path)?;
        let player=reopened.player.ok_or("faltou jogador na reabertura")?;
        assert_eq!(player.pos,start,"abrir não move para a cama");
        let spawn=player.spawn;
        assert!(bed_exists_near(&reopened.world,spawn),"legado aceita sempre nos quatro cenários");
        let old_count=reopened.world.chunks().count();
        assert_eq!(probe_bed_respawn(&reopened.world,spawn),expected);
        assert_eq!(reopened.world.chunks().count(),old_count,"sonda apenas residente");
        println!("{name}: legado aceitou ponto; sonda correta {expected:?}");
    }
    Ok(())
}
