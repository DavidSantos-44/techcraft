use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{
    block::{AIR,DIRT,DIRT_PATH,FARMLAND,GRASS,STONE,WATER},
    chunk::ChunkPos, enchant::Enchantment,farming::use_ground_tool,
    generation::generate_chunk,item::{ItemName,ItemRegistry,ItemStack,ITEM_IRON_HOE,ITEM_IRON_SHOVEL},
    math::{IVec3,Vec3},physics::Player,raycast::raycast,
    save::{load_game,save_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_ferramentas_terreno <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let seed=20261215;
    let chunk=ChunkPos::new(0,0);
    let mut w=World::new(seed);
    w.insert_chunk(generate_chunk(seed,chunk));
    let floor=(5..=11).flat_map(|x|(5..=11).map(move|z|(x,z)))
        .map(|(x,z)|w.surface_height(x,z)).max().unwrap()+3;
    for x in 5..=11 {for z in 5..=11 {for y in floor..=floor+5 {
        w.set_block_quiet(IVec3::new(x,y,z),if y==floor {STONE}else{AIR});
    }}}
    let hang=IVec3::new(8,floor+3,7);
    let ground=IVec3::new(8,floor,8);
    w.set_block(hang,DIRT);
    w.set_block(ground,GRASS);
    let water=ground+IVec3::new(2,0,0);
    w.set_block(water+IVec3::new(0,-1,0),STONE);
    w.set_block(water,WATER);
    w.relight_positions(&[chunk]);
    let r=ItemRegistry::new();
    let start=Vec3::new(8.5,(floor+1) as f32,9.5);
    for (name,id,pitch,expected) in [
        ("QA enxada mirando por baixo",ITEM_IRON_HOE,0.195,FARMLAND),
        ("QA pá cria caminho",ITEM_IRON_SHOVEL,-0.92,DIRT_PATH),
    ] {
        let mut s=SurvivalState::new();
        let label=if id==ITEM_IRON_HOE {"ENXADA TESTE"}else{"PA TESTE"};
        let mut tool=ItemStack {durability:Some(2),name:ItemName::new(label),..ItemStack::new(&r,id,1)};
        tool.enchants.set(Enchantment::Efficiency,2);
        s.inventory.slots[0]=Some(tool);
        let entry=create_world_entry(&out.join("mundos"),name,seed,GameMode::Survival.name())?;
        save_game(&w,&PlayerSave::new(start,0.,pitch,start,s),&HashMap::new(),&entry.save_path)?;
        let mut back=load_game(&entry.save_path)?;
        let mut p=back.player.take().unwrap();
        let mut eye=Player::new(p.pos);
        eye.pitch=p.pitch;
        let first=raycast(&back.world,eye.eye(),eye.look_dir(),5.).ok_or("mira inicial no ar")?;
        if id==ITEM_IRON_HOE {
            assert_eq!((first.block,first.normal),(hang,IVec3::new(0,-1,0)));
            assert!(!use_ground_tool(&mut back.world,first,&mut p.survival,&r));
            assert_eq!(p.survival.inventory.held(),Some(tool));
            assert_eq!(back.world.get_block(hang),DIRT);
            // Mesmo personagem, só mira para baixo na grama.
            eye.pitch=-0.92;
        }
        let good=raycast(&back.world,eye.eye(),eye.look_dir(),5.).ok_or("mira do solo no ar")?;
        assert_eq!((good.block,good.normal),(ground,IVec3::new(0,1,0)));
        assert!(use_ground_tool(&mut back.world,good,&mut p.survival,&r));
        let once=ItemStack {durability:Some(1),..tool};
        assert_eq!(p.survival.inventory.held(),Some(once));
        assert_eq!(back.world.get_block(ground),expected);
        let check=out.join("verificacao-interna.dvxl");
        save_game(&back.world,&p,&HashMap::new(),&check)?;
        let reopened=load_game(&check)?;
        assert_eq!(reopened.world.get_block(ground),expected);
        assert_eq!(reopened.player.unwrap().survival.inventory.held(),Some(once));
        std::fs::remove_file(check)?;
        println!("{name}: primeira mira {:?} normal {:?}, preparo em {:?}, um uso consumido; nome e Eficiência II preservados após reabrir.",first.block,first.normal,ground);
    }
    Ok(())
}
