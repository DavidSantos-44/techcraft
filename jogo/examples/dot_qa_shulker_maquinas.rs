//! Disposable signed scene: move one named packed box through two droppers and a chest.
use std::{collections::HashMap,path::PathBuf};
use jogo_voxel::{block::{AIR,STONE,CHEST,LEVER_OFF},chunk::ChunkPos,
    dispenser::{self as d,Kind,State},item::{ItemRegistry,ItemStack,ItemName,ITEM_DIAMOND,ITEM_SHULKER_BOX,ITEM_IRON_PICKAXE},
    math::{IVec3,Vec3},physics::Player,save::{self,PlayerSave,shulker_box_profile::{self,QA_SLUG,Binding,Carrier}},
    shell::create_world_entry,shulker_box::{ShulkerBoxes,BoxAnchor},survival::{GameMode,SurvivalState},world::World};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_shulker_maquinas <pasta-nova>")?);
    if args.next().is_some(){return Err("somente uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let mut w=World::new(781);
    for x in 1..=15{for z in 1..=15{for y in 149..=156{
        w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});
    }}}
    let a=IVec3::new(6,150,7);let b=a+IVec3::new(0,0,-1);let c=b+IVec3::new(0,0,-1);
    let lever_a=a+IVec3::new(-1,0,0);let lever_b=b+IVec3::new(1,0,0);
    for p in [a,b]{w.set_block_quiet(p,d::block(State{kind:Kind::Dropper,facing:0,triggered:false}));}
    for p in [lever_a,lever_b]{w.set_block_quiet(p,LEVER_OFF);}
    w.set_block_quiet(c,CHEST);
    let items=ItemRegistry::new();let mut boxes=ShulkerBoxes::default();
    let id=boxes.create_packed().map_err(|_|"caixa indisponível")?;let mut packed=ItemStack::new(&items,ITEM_SHULKER_BOX,1);packed.shulker_box=Some(id);
    let anchor=BoxAnchor {dimension:w.dimension,pos:IVec3::new(11,150,5)};
    boxes.place_from_slot(&mut w,anchor.pos,&mut Some(packed),&items).map_err(|_|"caixa não colocada")?;
    let expected=std::array::from_fn(|i|{let mut s=ItemStack::new(&items,ITEM_DIAMOND,(i+1) as u8);
        s.name=ItemName::new(&format!("Slot {}",i+1));Some(s)});
    for (i,&stack) in expected.iter().enumerate(){assert!(boxes.click(anchor,i,stack,false,&items).is_none());}
    assert_eq!(boxes.contents(id).unwrap().slots,expected);
    packed=boxes.break_into_drop(&mut w,anchor.pos,&items).map_err(|_|"caixa não recolhida")?.stack;
    packed.name=ItemName::new("Carga exata");
    let mut state=SurvivalState::new();state.mode=GameMode::Survival;
    state.inventory.slots[0]=Some(packed);state.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_IRON_PICKAXE,1));
    let feet=Vec3::new(8.5,150.,8.5);let v=Vec3::new(6.5,150.5,7.5)-Player::new(feet).eye();
    let player=PlayerSave::new(feet,(-v.x).atan2(-v.z),v.y.atan2(v.x.hypot(v.z)),feet,state);
    w.relight_positions(&[ChunkPos::new(0,0)]);
    let entry=create_world_entry(&out.join("mundos"),"QA Caixa Shulker",781,GameMode::Survival.name())?;
    assert_eq!(entry.slug,QA_SLUG);
    let inner=save::game_to_bytes(&w,Some(&player),&HashMap::new());
    let binding=Binding::from_slot(Carrier::Inventory(0),Some(packed))?.ok_or("vínculo ausente")?;
    let bytes=shulker_box_profile::seal(&inner,&boxes,&[binding],&items)?;
    assert!(save::game_from_bytes(&bytes).is_err());std::fs::write(&entry.save_path,&bytes)?;
    let (scope,got)=shulker_box_profile::QaSession::open(&out,&entry.save_path,&items)?;
    assert_eq!(got.player.unwrap().survival.inventory.slots[0],Some(packed));
    assert_eq!(scope.boxes.contents(id).unwrap().slots,expected);
    for p in [a,b]{assert_eq!(d::state(got.world.get_block(p)).unwrap().kind,Kind::Dropper);}
    assert_eq!(got.world.get_block(c),CHEST);
    assert_eq!(std::fs::read(&entry.save_path)?,bytes);
    println!("GENERAL_SHULKER_MACHINE_PREPARE_OK slots=27 named=1 droppers=2 chest=1 reopened=1 ordinary_refused=1 source_unchanged=1");Ok(())
}
