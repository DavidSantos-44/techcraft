use std::collections::HashMap;
use jogo_voxel::{
    block::{self, CHEST, STONE, AIR}, chunk::ChunkPos,
    hud::{build_chest_ui,chest_hit_test,chest_layout_sized,ChestHit,SlotView},
    item::{Inventory,ItemRegistry,ItemStack,ITEM_CHEST,ITEM_PLANKS,ITEM_STONE}, math::IVec3,
    save::{game_from_bytes,game_to_bytes_extras,SaveExtras},
    storage::{chest_block,chest_pose,detach_chest,place_chest,world_chest_view,ChestFacing,ChestHalf,ChestJoinMode,ChestPose,ChestState},
    world::World,
};
const A:IVec3=IVec3::new(15,88,7);
const B:IVec3=IVec3::new(16,88,7);
const C:IVec3=IVec3::new(17,88,7);
const EAST:IVec3=IVec3::new(1,0,0);
const UP:IVec3=IVec3::new(0,1,0);
fn make_world()->World {
    let mut w=World::new(0);
    for p in [A,B,C] {w.set_block_quiet(IVec3::new(p.x,p.y-1,p.z),STONE);}
    w
}
fn pair()->World {
    let mut w=make_world();
    assert!(place_chest(&mut w,A,ChestFacing::North,ChestJoinMode::Auto).unwrap().1.is_none());
    assert_eq!(place_chest(&mut w,B,ChestFacing::North,ChestJoinMode::Auto).unwrap().1,Some(A));
    w
}
fn extras(chests:&HashMap<IVec3,ChestState>)->SaveExtras<'_> {
    SaveExtras{furnaces:Box::leak(Box::default()),chests,button_timers:Box::leak(Box::default()),
        enchanting:Box::leak(Box::default()),anvils:Box::leak(Box::default()),
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None}
}

#[test]
fn terceiro_nao_invade_par_mesma_ordem_e_tampa_dos_dois_lados() {
    let mut w=pair();
    let before=(w.get_block(A),w.get_block(B));
    assert_eq!(world_chest_view(&w,A),world_chest_view(&w,B));
    assert_eq!(world_chest_view(&w,A).unwrap().halves(),(A,Some(B)));
    assert_eq!(world_chest_view(&w,A).unwrap().len(),54);
    assert_eq!(place_chest(&mut w,C,ChestFacing::North,ChestJoinMode::Auto).unwrap().1,None);
    assert_eq!((w.get_block(A),w.get_block(B)),before);
    assert_eq!(world_chest_view(&w,C).unwrap().len(),27);
    w.set_block(B+UP,STONE);
    assert!(world_chest_view(&w,A).is_none() && world_chest_view(&w,B).is_none());
    w.set_block(B+UP,AIR);
    let chunk=w.remove_chunk(ChunkPos::from_world(B.x,B.z)).unwrap();
    assert!(world_chest_view(&w,A).is_none());
    w.insert_chunk(chunk);
    assert_eq!(world_chest_view(&w,A).unwrap().len(),54);
}

#[test]
fn todos_estados_anexados_e_baus_legados_nao_pareiam_por_vizinhanca() {
    let mut w=make_world();
    w.set_block(A,CHEST);w.set_block(B,CHEST);
    assert_eq!(CHEST.0,32);
    assert_eq!(world_chest_view(&w,A).unwrap().len(),27);
    assert_eq!(world_chest_view(&w,B).unwrap().len(),27);
    let r=ItemRegistry::new();
    for (i,facing) in [ChestFacing::North,ChestFacing::East,ChestFacing::South,ChestFacing::West].into_iter().enumerate(){
        for (j,half) in [ChestHalf::Single,ChestHalf::Left,ChestHalf::Right].into_iter().enumerate(){
            let p=ChestPose{facing,half};
            let id=chest_block(p);
            assert_eq!(id.0,305+i as u16+4*j as u16);
            assert_eq!(chest_pose(id),Some(p));
            assert!(block::is_chest(id) && !block::is_full_cube(id));
            assert_eq!(w.registry.get(id).drop,Some((ITEM_CHEST,1,1)));
        }
    }
    assert_eq!(r.get(ITEM_CHEST).unwrap().places,Some(CHEST));
    // Face incompatível e colocação isolada não conectam.
    w.set_block(A,AIR);w.set_block(B,AIR);
    place_chest(&mut w,A,ChestFacing::South,ChestJoinMode::Isolated).unwrap();
    place_chest(&mut w,B,ChestFacing::North,ChestJoinMode::Auto).unwrap();
    assert_eq!(world_chest_view(&w,A).unwrap().len(),27);
    // A ação de agachar mirando a lateral certa preserva a face do alvo.
    w.set_block(B,AIR);
    place_chest(&mut w,B,ChestFacing::North,ChestJoinMode::Against(A)).unwrap();
    assert_eq!(chest_pose(w.get_block(B)).unwrap().facing,ChestFacing::South);
    assert_eq!(world_chest_view(&w,A).unwrap().len(),54);
}

#[test]
fn shift_clique_preenche_pilha_na_segunda_metade_e_hit_test_seis_linhas() {
    let w=pair();
    let view=world_chest_view(&w,B).unwrap();
    let mut chests=HashMap::new();
    let r=ItemRegistry::new();
    let mut right=ChestState::new();
    right.slots[0]=Some(ItemStack::new(&r,ITEM_PLANKS,61));
    chests.insert(B,right);
    let mut inv=Inventory::new();
    inv.slots[1]=Some(ItemStack::new(&r,ITEM_PLANKS,19));
    let layout=chest_layout_sized(16./9.,true);
    let center=|r:(f32,f32,f32,f32)|((r.0+r.2)*0.5,(r.1+r.3)*0.5);
    for (i,&rect) in layout.chest.iter().enumerate(){
        assert_eq!(chest_hit_test(&layout,center(rect)),Some(ChestHit::Chest(i)));
    }
    for (i,&rect) in layout.inventory.iter().enumerate(){
        assert_eq!(chest_hit_test(&layout,center(rect)),Some(ChestHit::Inventory(i)));
    }
    assert!(view.shift_from_inventory(&mut chests,&mut inv.slots,1,&r));
    assert_eq!(chests[&A].slots[0].unwrap().count,16);
    assert_eq!(chests[&B].slots[0].unwrap().count,64);
    assert!(inv.slots[1].is_none());
    // Sobrante parcial fica na metade física certa.
    inv.slots.fill(Some(ItemStack::new(&r,ITEM_STONE,64)));
    inv.slots[17]=Some(ItemStack::new(&r,ITEM_PLANKS,60));
    assert!(view.shift_to_inventory(&mut chests,27,&mut inv.slots,&r));
    assert_eq!(chests[&B].slots[0].unwrap().count,60);
    assert_eq!(inv.slots[17].unwrap().count,64);
    assert!(!view.shift_to_inventory(&mut chests,27,&mut inv.slots,&r));
    let held=view.click(&mut chests,27,None,true,&r).unwrap();
    assert_eq!(held.count,30);
    assert_eq!(chests[&B].slots[0].unwrap().count,30);
    let slots=[SlotView::default();54];
    assert!(!build_chest_ui(16./9.,&layout,&slots,&[SlotView::default();36],None,(0.,0.)).is_empty());
}

#[test]
fn save_e_quebra_preservam_metade_que_nao_quebrou() {
    let w=pair();
    let mut chests=HashMap::new();
    let r=ItemRegistry::new();
    let mut left=ChestState::new();
    let mut right=ChestState::new();
    left.slots[26]=Some(ItemStack::new(&r,ITEM_PLANKS,28));
    right.slots[26]=Some(ItemStack::new(&r,ITEM_STONE,19));
    chests.insert(A,left);chests.insert(B,right);
    let bytes=game_to_bytes_extras(&w,None,&extras(&chests));
    let mut opened=game_from_bytes(&bytes).unwrap();
    assert_eq!(opened.chests,chests);
    assert_eq!(game_to_bytes_extras(&opened.world,None,&extras(&opened.chests)),bytes);
    assert_eq!(world_chest_view(&opened.world,A).unwrap().slots(&opened.chests).nth(53).flatten().unwrap().count,19);
    assert_eq!(detach_chest(&mut opened.world,A),Some(B));
    opened.world.set_block(A,AIR);
    let falling=opened.chests.remove(&A).unwrap().take_contents();
    assert_eq!(falling,[ItemStack::new(&r,ITEM_PLANKS,28)]);
    assert_eq!(world_chest_view(&opened.world,B).unwrap().len(),27);
    assert_eq!(opened.chests[&B].slots[26].unwrap().count,19);
    assert!(opened.chests.get(&A).is_none());
    assert_eq!(detach_chest(&mut opened.world,A+EAST),None);
    let reopened=game_from_bytes(&game_to_bytes_extras(&opened.world,None,&extras(&opened.chests))).unwrap();
    assert_eq!(reopened.chests.len(),1);
    assert_eq!(reopened.chests[&B].slots[26].unwrap().count,19);
}

#[test]
fn metade_sem_reciprocidade_nao_le_nem_move_slot_do_vizinho() {
    let mut w=pair();
    let r=ItemRegistry::new();
    let mut inventories=HashMap::new();
    let mut other=ChestState::new();
    other.slots[0]=Some(ItemStack::new(&r,ITEM_STONE,17));
    inventories.insert(B,other.clone());
    // Um baú vizinho sem a metade recíproca (ex.: substituído) não
    // empresta seus slots à metade restante.
    w.set_block_quiet(B,chest_block(ChestPose{facing:ChestFacing::East,half:ChestHalf::Single}));
    let visible=world_chest_view(&w,A).unwrap();
    assert_eq!(visible.len(),27);
    assert_eq!(visible.locate(27),None);
    assert!(!visible.shift_to_inventory(&mut inventories,27,&mut Inventory::new().slots,&r));
    assert!(visible.click(&mut inventories,27,None,false,&r).is_none());
    assert_eq!(inventories[&B],other);
    // Com o parceiro real ausente da memória, não abre nem como simples.
    let absent=w.remove_chunk(ChunkPos::from_world(B.x,B.z)).unwrap();
    assert!(world_chest_view(&w,A).is_none());
    w.insert_chunk(absent);
    assert_eq!(inventories[&B].slots[0].unwrap().count,17);
}
