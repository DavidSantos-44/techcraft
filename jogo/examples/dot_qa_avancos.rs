//! Mundo descartável para testar avanços por coleta, comida e portal, com
//! catálogo da instalação Java em runtime. Não incorpora dados locais.
use jogo_voxel::{advancement_qa,dimension::create_portal,math::Vec3,save::{save_game,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},world::World,
    item::{ItemRegistry,ItemStack,ITEM_CRAFTING_TABLE,ITEM_BREAD,ITEM_PLANKS},drops::DroppedItem};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let root=std::path::PathBuf::from(args.next().ok_or("use dot_qa_avancos <pasta-nova>")?);
    if args.next().is_some(){return Err("pasta nova única".into());}
    std::fs::create_dir(&root)?;
    let seed=693;let mut w=World::new(seed);
    let portal=create_portal(&mut w,Vec3::new(8.5,160.,8.5));
    let pos=Vec3::new(portal.min.x as f32+0.5,portal.min.y as f32,portal.min.z as f32+1.5);
    // Os itens começam no chão, não no histórico de critérios. O
    // jogador coleta de verdade, come e atravessa o portal para revelar
    // as abas do catálogo original que corresponderem a esses eventos.
    let items=ItemRegistry::new();
    let drops=[
        DroppedItem::new(ItemStack::new(&items,ITEM_CRAFTING_TABLE,1),pos+Vec3::new(0.,0.2,0.),Vec3::ZERO),
        DroppedItem::new(ItemStack::new(&items,ITEM_BREAD,2),pos+Vec3::new(0.25,0.2,0.15),Vec3::ZERO),
        DroppedItem::new(ItemStack::new(&items,ITEM_PLANKS,6),pos+Vec3::new(-0.25,0.2,0.15),Vec3::ZERO),
    ];
    w.set_drop_records(&drops,&items).map_err(|e|format!("itens: {e:?}"))?;
    let mut survival=SurvivalState::new();survival.hunger=12.;survival.saturation=2.;
    let p=PlayerSave::new(pos,0.,0.,pos,survival);
    let entry=create_world_entry(&root.join("mundos"),"QA avanços",seed,GameMode::Survival.name())?;
    save_game(&w,&p,&Default::default(),&entry.save_path)?;
    advancement_qa::sign_new(&root,&entry.save_path)?;
    assert!(advancement_qa::is_qa_save(&root,&entry.save_path));
    let (session,game)=advancement_qa::Session::open(&root,&entry.save_path)?;
    assert!(session.progress.obtained.is_empty());
    let player=game.player.ok_or("jogador ausente")?;
    assert_eq!(player.survival.hunger,12.);
    assert_eq!(player.survival.inventory.count_item(ITEM_CRAFTING_TABLE),0);
    assert_eq!(game.world.drop_records().len(),3);
    assert_eq!(game.world.drop_records().iter().map(|d|d.stack.count as usize).sum::<usize>(),9);
    println!("ADVANCEMENT_QA_PREPARE_OK portal=1 signed=1 empty=1");
    println!("ADVANCEMENT_SCREEN_SCENE_OK drops=3 units=9 table=1 bread=2 hunger=12 progress=0");
    Ok(())
}
