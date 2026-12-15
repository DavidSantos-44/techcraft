use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{AIR,FURNACE,SMOKER,STONE},chunk::ChunkPos,
    drops::{split_xp_orbs,update_xp_orbs},furnace::{FurnaceKind,FurnaceState},
    generation::generate_chunk,item::{ItemRegistry,ItemStack,ITEM_COAL,ITEM_RAW_BEEF},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,
    survival::{GameMode,SurvivalState},world::World,
};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_forno_xp <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let r=ItemRegistry::new();
    for (name,block,kind,cook) in [
        ("QA XP em uma porção forno",FURNACE,FurnaceKind::Furnace,10.),
        ("QA XP em uma porção defumador",SMOKER,FurnaceKind::Smoker,5.),
    ] {
        let mut w=World::new(seed);
        w.insert_chunk(generate_chunk(seed,chunk));
        let floor=(5..=11).flat_map(|x|(5..=11).map(move|z|(x,z)))
            .map(|(x,z)|w.surface_height(x,z)).max().unwrap()+3;
        for x in 5..=11 {for z in 5..=11 {for y in floor..=floor+4 {
            w.set_block_quiet(IVec3::new(x,y,z),if y==floor {STONE}else{AIR});
        }}}
        let station=IVec3::new(8,floor+1,7);
        w.set_block(station,block);
        w.relight_positions(&[chunk]);
        let mut cooking=FurnaceState {
            input:Some(ItemStack::new(&r,ITEM_RAW_BEEF,1)),
            fuel:Some(ItemStack::new(&r,ITEM_COAL,1)),
            ..FurnaceState::default()
        };
        assert_eq!(cooking.tick_for(kind,cook,&r),1);
        assert_eq!(cooking.xp_pending.floor(),0.);
        let mut s=SurvivalState::new();
        // Escolhe um caso didático reproduzível onde a fração paga 1.
        s.use_counter=(0..1024).find(|&initial|{
            let mut c=initial;
            let mut probe=cooking;
            probe.claim_player_xp(seed,station,&mut c)==1
        }).ok_or("nenhum sorteio positivo")?;
        let start=Vec3::new(8.5,(floor+1) as f32,9.6);
        let pitch=-0.44;
        let entry=create_world_entry(&out.join("mundos"),name,seed,GameMode::Survival.name())?;
        save_game(&w,&PlayerSave::new(start,0.,pitch,start,s),&HashMap::from([(station,cooking)]),&entry.save_path)?;
        let mut reopened=load_game(&entry.save_path)?;
        assert_eq!(reopened.furnaces[&station],cooking);
        let mut p=reopened.player.take().unwrap();
        let mut body=Player::new(p.pos);
        body.pitch=p.pitch;
        assert_eq!(raycast(&reopened.world,body.eye(),body.look_dir(),6.).unwrap().block,station);
        let f=reopened.furnaces.get_mut(&station).unwrap();
        assert_eq!(f.output.take().unwrap().count,1);
        let xp=f.claim_player_xp(seed,station,&mut p.survival.use_counter);
        let mut orbs=split_xp_orbs(xp,p.pos+Vec3::new(0.,0.5,0.));
        let earned:u32=(0..10).map(|_|update_xp_orbs(&mut orbs,&reopened.world,p.pos,0.05)).sum();
        p.survival.experience.add(earned);
        let check=out.join("verificacao-interna.dvxl");
        assert_eq!(earned,1);
        assert_eq!(f.xp_pending,0.);
        save_game(&reopened.world,&p,&reopened.furnaces,&check)?;
        let mut after=load_game(&check)?;
        let mut player=after.player.take().unwrap();
        assert_eq!(player.survival.experience.total,1);
        assert_eq!(after.furnaces.get_mut(&station).unwrap().claim_player_xp(seed,station,&mut player.survival.use_counter),0);
        std::fs::remove_file(check)?;
        println!("{name}: reabriu voltado à estação; uma porção .35 XP -> orbe de 1 observado neste sorteio, com save pós-uso XP 1 e zero repetição.");
    }
    Ok(())
}
