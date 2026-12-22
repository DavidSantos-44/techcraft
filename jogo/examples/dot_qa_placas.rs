use jogo_voxel::{block::{AIR,STONE,PLANKS},chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},
    item::{ItemRegistry,ItemStack,ITEM_OAK_SIGN},save::{save_game,load_game,PlayerSave},shell::create_world_entry,
    sign::SignPose,survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_placas <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);let seed=55101;
    let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 140..=146{
        w.set_block_quiet(IVec3::new(x,y,z),if y==140{STONE}else{AIR});
    }}}
    for x in 6..=10{for y in 141..=143{w.set_block_quiet(IVec3::new(x,y,4),PLANKS);}}
    let stood=IVec3::new(6,141,8);let wall=IVec3::new(8,142,5);
    let stood_pose=SignPose::Standing(8);let wall_pose=SignPose::Wall(1);
    assert!(w.place_sign(stood,stood_pose));assert!(w.place_sign(wall,wall_pose));
    w.set_sign_text(stood,stood_pose.id(),0,["Frente".into(),"Edite aqui".into(),String::new(),String::new()]);
    w.set_sign_text(stood,stood_pose.id(),1,["Verso".into(),String::new(),String::new(),"Açude".into()]);
    w.relight_chunk(cp);
    let p=Vec3::new(6.5,141.,11.5);
    let mut s=SurvivalState::new();let items=ItemRegistry::new();
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_OAK_SIGN,8));
    let entry=create_world_entry(&out.join("mundos"),"QA placas escrevíveis",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(p,0.,-0.1,p,s),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;
    assert_eq!(back.world.sign_texts(),w.sign_texts());
    assert_eq!(back.world.sign_texts().len(),2);
    println!("SIGN_PREPARE_OK standing=1 wall=1 both_sides=1 reopened=1");
    Ok(())
}
