use std::{collections::HashMap, path::PathBuf};
use jogo_voxel::{
    block::{comparator_block, comparator_state, AIR, PLANKS, REDSTONE_LAMP_OFF,
        REDSTONE_LAMP_ON, STONE},
    chunk::ChunkPos, generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_IRON_AXE, ITEM_STONE},
    math::{IVec3, Vec3}, physics::Player, raycast::raycast, redstone::Redstone,
    save::{load_game, save_game_extras, PlayerSave, SaveExtras},
    shell::create_world_entry,
    storage::{detach_chest, place_chest, world_chest_view, ChestFacing, ChestJoinMode},
    survival::{GameMode, SurvivalState}, world::World,
};
const Y:i32=152;
const SEED:u64=20261215;
fn p(x:i32,z:i32)->IVec3 { IVec3::new(x,Y,z) }

fn main()->Result<(),Box<dyn std::error::Error>> {
    let out=PathBuf::from(std::env::args_os().nth(1).ok_or("use dot_qa_comparador_bau <pasta-nova>")?);
    std::fs::create_dir(&out)?;
    let cp=ChunkPos::new(0,0);
    let mut w=World::new(SEED);
    w.insert_chunk(generate_chunk(SEED,cp));
    for x in 3..14 { for z in 3..14 {
        w.set_block_quiet(IVec3::new(x,Y-1,z),STONE);
        for y in Y..Y+7 { w.set_block_quiet(IVec3::new(x,y,z),AIR); }
    }}
    let left=p(7,7);
    let right=p(8,7);
    for (i,pos) in [left,right].into_iter().enumerate() {
        place_chest(&mut w,pos,ChestFacing::North,ChestJoinMode::Auto)
            .ok_or("colocação de baú inválida")?;
        let x=pos.x;
        w.set_block_quiet(p(x,8),comparator_block(1,false,0));
        // Lâmpadas em ramificações espelhadas. Nada de pó ligando os dois
        // canais: cada sinal sai à frente para um sólido próprio.
        w.set_block_quiet(p(x,9),STONE);
        w.set_block_quiet(p(if i==0 { x-1 } else { x+1 },9),REDSTONE_LAMP_OFF);
        for z in [5,6,10,11] { w.set_block_quiet(IVec3::new(x,Y-1,z),PLANKS); }
    }
    w.relight_chunk(cp);
    let (lamp_left,lamp_right)=(p(6,9),p(9,9));
    let feet=Vec3::new(7.75,Y as f32,5.0);
    let mut view=Player::new(feet);
    view.yaw=std::f32::consts::PI;
    view.pitch=-0.43;
    let items=ItemRegistry::new();
    let stone=Some(ItemStack::new(&items,ITEM_STONE,64));
    let mut state=SurvivalState::new();
    state.inventory.slots[0]=stone;
    state.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_IRON_AXE,1));
    let player=PlayerSave::new(feet,view.yaw,view.pitch,feet,state);
    let entry=create_world_entry(&out.join("mundos"),"QA Comparador de bau duplo",SEED,GameMode::Survival.name())?;
    let extras=SaveExtras {
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    };
    save_game_extras(&w,&player,&extras,&entry.save_path)?;
    let bytes=std::fs::read(&entry.save_path)?;
    assert_eq!(u16::from_le_bytes(bytes[4..6].try_into()?),25);
    let back=load_game(&entry.save_path)?;
    let mut w=back.world;
    let mut chests=back.chests;
    assert_eq!(raycast(&w,view.eye(),view.look_dir(),5.).unwrap().block,left);
    let view=world_chest_view(&w,left).unwrap();
    assert_eq!(view.len(),54);
    assert_eq!(world_chest_view(&w,right),Some(view));
    let mut red=Redstone::new();
    red.revalidate_loaded_powered_rails(&w);
    let settle=|r:&mut Redstone,w:&mut World,c:&_|{
        for _ in 0..20 { r.tick_for_containers(w,0.05,&back.furnaces,c,&items); }
        assert_eq!(r.pending(),0);
    };
    let signals=|w:&World| [7,8].map(|x|comparator_state(w.get_block(p(x,8))).unwrap().output);
    let lamps=|w:&World| [lamp_left,lamp_right].map(|p|w.get_block(p));
    settle(&mut red,&mut w,&chests);
    assert_eq!(signals(&w),[0,0]);
    assert_eq!(lamps(&w),[REDSTONE_LAMP_OFF;2]);
    assert!(view.click(&mut chests,27,stone,false,&items).is_none());
    red.notify_chest_inventory(&w,left);
    settle(&mut red,&mut w,&chests);
    assert_eq!(signals(&w),[1,1]);
    assert_eq!(lamps(&w),[REDSTONE_LAMP_ON;2]);
    let cursor=view.click(&mut chests,27,None,false,&items);
    assert_eq!(cursor,stone);
    red.notify_chest_inventory(&w,right);
    settle(&mut red,&mut w,&chests);
    assert_eq!(lamps(&w),[REDSTONE_LAMP_OFF;2]);
    assert!(view.click(&mut chests,0,cursor,false,&items).is_none());
    red.notify_chest_inventory(&w,right);
    assert_eq!(detach_chest(&mut w,right),Some(left));
    w.set_block_quiet(right,AIR);
    assert!(chests.remove(&right).is_none_or(|c|c.is_empty()));
    settle(&mut red,&mut w,&chests);
    assert_eq!(signals(&w),[1,0]);
    assert_eq!(lamps(&w),[REDSTONE_LAMP_ON,REDSTONE_LAMP_OFF]);
    assert_eq!(world_chest_view(&w,left).unwrap().len(),27);
    assert_eq!(chests[&left].slots[0],stone);
    println!("v25 reaberto: 54 slots; sinais [0,0] → [1,1] → [0,0]; ao separar, [1,0] e 27 slots intactos.");
    Ok(())
}
