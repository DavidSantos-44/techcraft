use std::collections::HashMap;
use jogo_voxel::{
    block::{comparator_block, comparator_state, wire_block, wire_power, AIR, STONE},
    chunk::ChunkPos,
    item::{ItemRegistry, ItemStack, ITEM_STONE},
    math::IVec3,
    redstone::Redstone,
    save::{game_from_bytes, game_to_bytes_extras, SaveExtras},
    storage::{chest_analog_signal, detach_chest, place_chest, world_chest_view,
        ChestFacing, ChestJoinMode, ChestState},
    world::World,
};
type Chests = HashMap<IVec3, ChestState>;
fn p(x:i32,z:i32)->IVec3 { IVec3::new(x,81,z) }
fn fixture()->World {
    let mut w=World::new(10);
    for x in 14..18 { for z in 6..11 {
        w.set_block_quiet(p(x,z)+IVec3::new(0,-1,0),STONE);
    }}
    for x in [15,16] {
        w.set_block_quiet(p(x,9),comparator_block(1,false,0));
        w.set_block_quiet(p(x,10),wire_block(0));
    }
    // Os fios correm em circuitos isolados.
    w.set_block_quiet(p(16,10),AIR);
    w
}
fn settle(w:&mut World,r:&mut Redstone,chests:&Chests,items:&ItemRegistry) {
    let furnaces=HashMap::new();
    for _ in 0..40 {
        r.tick_for_containers(w,0.05,&furnaces,chests,items);
        if r.pending()==0 { return; }
    }
    panic!("comparador não convergiu");
}
fn signal(w:&World,x:i32)->u8 { comparator_state(w.get_block(p(x,9))).unwrap().output }
#[test]
fn clique_transferencia_uniao_separacao_e_retorno_dos_itens() {
    let (mut w,mut r,mut chests,items)=(fixture(),Redstone::new(),Chests::new(),ItemRegistry::new());
    let (left,right)=(p(15,8),p(16,8));
    let full=Some(ItemStack::new(&items,ITEM_STONE,64));
    place_chest(&mut w,left,ChestFacing::North,ChestJoinMode::Auto).unwrap();
    r.notify_chest_inventory(&w,left);
    settle(&mut w,&mut r,&chests,&items);
    assert_eq!(signal(&w,15),0);
    let view=world_chest_view(&w,left).unwrap();
    assert_eq!(view.len(),27);
    for i in 0..27 {
        assert_eq!(view.click(&mut chests,i,full,false,&items),None);
        r.notify_chest_inventory(&w,left);
    }
    settle(&mut w,&mut r,&chests,&items);
    assert_eq!(signal(&w,15),15);
    assert_eq!(wire_power(w.get_block(p(15,10))),Some(15));
    let (_,mate)=place_chest(&mut w,right,ChestFacing::North,ChestJoinMode::Auto).unwrap();
    assert_eq!(mate,Some(left));
    r.notify_chest_inventory(&w,right);
    settle(&mut w,&mut r,&chests,&items);
    assert_eq!((signal(&w,15),signal(&w,16)),(8,8));
    let view=world_chest_view(&w,right).unwrap();
    assert_eq!(view.len(),54);
    let mut player=[full;27];
    for i in 0..27 {
        assert!(view.shift_from_inventory(&mut chests,&mut player,i,&items));
        r.notify_chest_inventory(&w,right);
    }
    assert_eq!(player,[None;27]);
    settle(&mut w,&mut r,&chests,&items);
    assert_eq!((signal(&w,15),signal(&w,16)),(15,15));
    assert!(view.shift_to_inventory(&mut chests,27,&mut player,&items));
    r.notify_chest_inventory(&w,left);
    settle(&mut w,&mut r,&chests,&items);
    assert_eq!((signal(&w,15),signal(&w,16)),(14,14));
    // Desmonta um lado e recolhe só os slots daquela célula.
    r.notify_chest_inventory(&w,right);
    assert_eq!(detach_chest(&mut w,right),Some(left));
    w.set_block_quiet(right,AIR);
    let drops=chests.remove(&right).unwrap().take_contents();
    settle(&mut w,&mut r,&chests,&items);
    assert_eq!((signal(&w,15),signal(&w,16)),(15,0));
    assert_eq!(drops.len(),26);
    assert_eq!(world_chest_view(&w,left).unwrap().len(),27);
    let count=chests[&left].slots.iter().flatten().chain(drops.iter()).chain(player.iter().flatten())
        .map(|s|usize::from(s.count)).sum::<usize>();
    assert_eq!(count,54*64);
}
#[test]
fn save_real_duplo_recarrega_e_mate_frio_nao_prende_sinal_com_tampa_bloqueada() {
    let (mut w,mut r,mut chests,items)=(fixture(),Redstone::new(),Chests::new(),ItemRegistry::new());
    let (left,right)=(p(15,8),p(16,8));
    for pos in [left,right] {
        place_chest(&mut w,pos,ChestFacing::North,ChestJoinMode::Auto).unwrap();
    }
    let full=Some(ItemStack::new(&items,ITEM_STONE,64));
    let view=world_chest_view(&w,right).unwrap();
    for i in 27..54 { assert_eq!(view.click(&mut chests,i,full,false,&items),None); }
    w.set_block_quiet(left+IVec3::new(0,1,0),STONE);
    assert!(world_chest_view(&w,right).is_none());
    assert_eq!(chest_analog_signal(&w,left,&chests,&items),8);
    r.notify_chest_inventory(&w,right);
    settle(&mut w,&mut r,&chests,&items);
    let extras=SaveExtras {
        chests:&chests, furnaces:&HashMap::new(), button_timers:&HashMap::new(),
        enchanting:&HashMap::new(), anvils:&HashMap::new(), tech:None, village:None,
        endgame:None, structures:None, brewing:None,wither:None,beacons:None,
    };
    let back=game_from_bytes(&game_to_bytes_extras(&w,None,&extras)).unwrap();
    assert_eq!(back.chests,chests);
    let mut w=back.world;
    let mut r=Redstone::new();
    r.revalidate_loaded_powered_rails(&w);
    settle(&mut w,&mut r,&back.chests,&items);
    assert_eq!((signal(&w,15),signal(&w,16)),(8,8));
    let resident=ChunkPos::new(1,0);
    let cold=w.remove_chunk(resident).unwrap();
    r.revalidate_powered_rails(&w,resident);
    settle(&mut w,&mut r,&back.chests,&items);
    assert_eq!(signal(&w,15),0);
    assert_eq!(wire_power(w.get_block(p(15,10))),Some(0));
    w.insert_chunk(cold);
    r.revalidate_powered_rails(&w,resident);
    settle(&mut w,&mut r,&back.chests,&items);
    assert_eq!((signal(&w,15),signal(&w,16)),(8,8));
    assert_eq!(back.chests,chests);
}
