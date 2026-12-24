use jogo_voxel::{squid::{qa_arena,snapshot},item::{ItemRegistry,ItemStack,ITEM_DIAMOND_SWORD,ITEM_ITEM_FRAME,ITEM_STICK},
    save::{save_game,load_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState}};
use std::{path::PathBuf,collections::HashMap};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_lulas <pasta-nova>")?);
    if args.next().is_some(){return Err("informe somente pasta nova".into());}
    std::fs::create_dir(&out)?;
    let (mut world,mobs,start)=qa_arena();
    assert!(world.set_squid_records(&snapshot(&mobs)));
    let mut s=SurvivalState::new();let items=ItemRegistry::new();
    s.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_DIAMOND_SWORD,1));
    s.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_ITEM_FRAME,2));
    s.inventory.slots[2]=Some(ItemStack::new(&items,ITEM_STICK,2));
    let entry=create_world_entry(&out.join("mundos"),"QA lulas e tinta",world.seed,GameMode::Survival.name())?;
    save_game(&world,&PlayerSave::new(start,0.,0.,start,s),&HashMap::new(),&entry.save_path)?;
    let reopened=load_game(&entry.save_path)?;
    assert_eq!(reopened.world.squid_records(),world.squid_records());
    println!("SQUID_PREPARE_OK ordinary=1 glowing=1 reopened=1 new_folder=1");
    Ok(())
}
