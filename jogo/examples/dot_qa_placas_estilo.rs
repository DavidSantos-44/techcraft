//! Teste descartável de cor, luminosidade e cera. Nunca sobrescreve.
use jogo_voxel::{block::{AIR,GRASS},chunk::ChunkPos,generation::generate_chunk,math::{IVec3,Vec3},item::{ItemRegistry,ItemStack,ITEM_OAK_SIGN,ITEM_INK_SAC,ITEM_GLOW_INK_SAC,ITEM_HONEYCOMB},dye_palette::DyeColor as C,
    sign::{SignPose,StyleAction},save::{save_game,load_game,PlayerSave,SAVE_VERSION_SIGN_STYLE},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World};
use std::{path::PathBuf,collections::HashMap};
#[path="support/prepared_save_identity.rs"] mod prepared_save_identity;

fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);let out=PathBuf::from(args.next().ok_or("use dot_qa_placas_estilo <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=61101;let cp=ChunkPos::new(0,0);let mut w=World::new(seed);w.insert_chunk(generate_chunk(seed,cp));
    for x in 2..=13{for z in 2..=13{for y in 149..=157{w.set_block_quiet(IVec3::new(x,y,z),if y==149{GRASS}else{AIR});}}}
    let a=IVec3::new(6,150,7);let b=IVec3::new(10,150,7);let pose=SignPose::Standing(8);
    for p in [a,b]{assert!(w.place_sign(p,pose));assert!(w.set_sign_text(p,pose.id(),0,["Frente".into(),"Açude".into(),String::new(),String::new()]));
        assert!(w.set_sign_text(p,pose.id(),1,["Verso".into(),String::new(),String::new(),String::new()]));}
    assert!(w.apply_sign_style(b,0,StyleAction::Dye(C::Yellow)));assert!(w.apply_sign_style(b,0,StyleAction::Glow(true)));
    assert!(w.apply_sign_style(b,1,StyleAction::Dye(C::Blue)));assert!(w.apply_sign_style(b,0,StyleAction::Wax));w.relight_chunk(cp);
    let pos=Vec3::new(8.5,150.,11.5);let items=ItemRegistry::new();let mut st=SurvivalState::new();
    for (i,(item,count)) in [(C::Red.dye(),8),(C::Blue.dye(),8),(C::Black.dye(),8),(C::White.dye(),8),(ITEM_GLOW_INK_SAC,8),(ITEM_INK_SAC,8),(ITEM_HONEYCOMB,8),(ITEM_OAK_SIGN,8)].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&items,item,count));}
    let entry=create_world_entry(&out.join("mundos"),"QA placas cor brilho e cera",seed,GameMode::Survival.name())?;
    save_game(&w,&PlayerSave::new(pos,0.,0.,pos,st),&HashMap::new(),&entry.save_path)?;
    let back=load_game(&entry.save_path)?;prepared_save_identity::assert_legacy_or_persisted_seagrass(&std::fs::read(&entry.save_path)?,SAVE_VERSION_SIGN_STYLE,&w,back.versao);assert_eq!(back.world.sign_texts(),w.sign_texts());
    println!("SIGN_STYLE_PREPARE_OK signs=2 editable=1 waxed=1 version=61 reopened=1");Ok(())
}
