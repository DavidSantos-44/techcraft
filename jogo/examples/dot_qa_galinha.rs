//! Cena original para testar galinhas e arremesso de ovos.
use jogo_voxel::{
    block::{AIR, GLASS, GRASS, OAK_FENCE},
    chunk::ChunkPos,
    eggs::{hatch, hatch_roll},
    endgame::{step_projectile, Projectile, ProjectileEvent, ProjectileKind},
    farm_save::{restore, snapshot, FarmRecord},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_EGG, ITEM_SEEDS},
    math::{IVec3, Vec3},
    mobs::MobKind,
    physics::Player,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main() -> Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let target=PathBuf::from(args.next().ok_or("use dot_qa_galinha <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&target)?;
    let seed=20261212;
    let cp=ChunkPos::from_world(8,8);
    let mut world=World::new(seed);
    world.insert_chunk(generate_chunk(seed,cp));
    let y=(2..=13).flat_map(|z|(2..=13).map(move|x|(x,z)))
        .map(|(x,z)|world.surface_height(x,z)).max().ok_or("sem chão")?+2;
    for z in 2..=13 { for x in 2..=13 {
        let edge=x==2||x==13||z==2||z==13;
        let fence=(x==6||x==9)&&(5..=8).contains(&z);
        let glass=(z==5||z==8)&&(6..=9).contains(&x);
        world.set_block_quiet(IVec3::new(x,y,z),GRASS);
        world.set_block_quiet(IVec3::new(x,y+1,z),if glass {GLASS} else if edge||fence {OAK_FENCE} else {AIR});
        world.set_block_quiet(IVec3::new(x,y+2,z),if glass||fence {GLASS} else {AIR});
        world.set_block_quiet(IVec3::new(x,y+3,z),AIR);
    }}
    world.relight_positions(&[cp]);
    let hen=FarmRecord{id:(1<<63)|9,kind:MobKind::Chicken,pos:Vec3::new(7.5,(y+1) as f32,6.45),yaw:3.14,health:4.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:jogo_voxel::dye_palette::DyeColor::White,egg_seconds_left: None, extra:None,};
    let hen_b=FarmRecord{id:hen.id+2,pos:Vec3::new(8.3,hen.pos.y,7.20),..hen};
    world.set_farm_records(&[hen,hen_b]).map_err(|e|format!("{e:?}"))?;
    let mut player=Player::new(Vec3::new(5.05,hen.pos.y,10.5));
    player.pitch=-0.50;
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_EGG,16));
    state.inventory.slots[1]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_SEEDS,8));
    let entry=create_world_entry(&target.join("mundos"),"QA galinhas e ovos",seed,GameMode::Survival.name())?;
    save_game(&world,&PlayerSave::new(player.pos,player.yaw,player.pitch,player.pos,state),&HashMap::new(),&entry.save_path)?;
    let mut back=load_game(&entry.save_path)?;
    let mut mobs=Vec::new();
    restore(&mut mobs,&back.world.farm_records(),0);
    let direction=player.look_dir();
    let mut total=0;
    let mut first=0;
    for nonce in 1..=16 {
        let mut proj=Projectile::new(ProjectileKind::Egg,player.eye()+direction*0.35,direction*18.,0.);
        let impact=(1..=100).find_map(|_|(step_projectile(&mut proj,&back.world,player.pos,true,0.05)==ProjectileEvent::HitBlock).then_some(proj.pos))
            .ok_or("ovo não acertou grama no caminho")?;
        let n=hatch(&mut mobs,&back.world,impact,hatch_roll(seed,nonce),nonce);
        if n>0&&first==0 { first=nonce; }
        total+=n;
    }
    assert!(total>0);
    assert_eq!(mobs.iter().filter(|m|m.is_juvenile()).count(),total);
    back.world.set_farm_records(&snapshot(&mobs,17)).map_err(|e|format!("{e:?}"))?;
    let saved=jogo_voxel::save::game_from_bytes(&jogo_voxel::save::world_to_bytes(&back.world))?;
    assert_eq!(saved.world.farm_records().len(),2+total);
    println!("QA galinhas e ovos: {total} pintinhos em 16 arremessos, primeiro no ovo {first}, {} aves persistidas.",2+total);
    Ok(())
}
