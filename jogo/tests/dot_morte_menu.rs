use jogo_voxel::{
    block::STONE, crafting::{take_menu_stacks,CraftingGrid}, drops::{player_death_drops,update_drops},
    item::{ItemRegistry,ItemStack,ITEM_APPLE,ITEM_COBBLESTONE,ITEM_IRON_HELMET,ITEM_PLANKS,ITEM_SHIELD,ITEM_STICK},
    math::{IVec3,Vec3}, save::{game_from_bytes,game_to_bytes,PlayerSave},survival::SurvivalState,world::World,
};
fn scene(r:&ItemRegistry)->(SurvivalState,CraftingGrid,[Option<ItemStack>;9],Option<ItemStack>){
    let mut state=SurvivalState::new();
    state.health=0.;
    state.inventory.slots[0]=Some(ItemStack::new(r,ITEM_COBBLESTONE,7));
    state.inventory.slots[1]=Some(ItemStack::new(r,ITEM_APPLE,4));
    state.inventory.slots[2]=Some(ItemStack::new(r,ITEM_PLANKS,6));
    let mut helmet=ItemStack::new(r,ITEM_IRON_HELMET,1);
    helmet.durability=Some(37);state.armor[0]=Some(helmet);
    let mut shield=ItemStack::new(r,ITEM_SHIELD,1);
    shield.durability=Some(40);state.set_offhand(Some(shield),r).unwrap();
    let cursor=state.inventory.click_slot(1,None,false,r);
    let mut grid=CraftingGrid::new(2,2);
    grid.cells[0]=state.inventory.slots[2].take();
    let mut scratch=[None;9];
    scratch[1]=Some(ItemStack::new(r,ITEM_STICK,3));
    (state,grid,scratch,cursor)
}
#[test]
fn morte_com_menu_aberto_coloca_as_seis_pilhas_no_chao_so_uma_vez(){
    let r=ItemRegistry::new();
    let (mut old,mut grid0,mut scratch0,mut cursor0)=scene(&r);
    // Reprodução da ordem antiga real: drenar mochila, depois fechar
    // e devolver os temporários ao inventário já renascido.
    assert_eq!(old.die_and_respawn().len(),3);
    for s in take_menu_stacks(&mut grid0,&mut scratch0,&mut cursor0){
        assert!(old.inventory.add(s,&r).is_none());
    }
    assert_eq!(old.inventory.count_item(ITEM_APPLE),4);
    assert_eq!(old.inventory.count_item(ITEM_PLANKS),6);
    let (mut p,mut grid,mut scratch,mut cursor)=scene(&r);
    p.experience.add(27);
    let at=Vec3::new(7.5,90.,8.5);
    let mut drops=player_death_drops(&mut p,&mut grid,&mut scratch,&mut cursor,at);
    assert!(p.inventory.slots.iter().all(Option::is_none));
    assert!(p.armor.iter().all(Option::is_none) && p.offhand().is_none());
    assert!(take_menu_stacks(&mut grid,&mut scratch,&mut cursor).is_empty(),"close_ui depois não repõe nada");
    assert_eq!(p.experience.total,27,"XP é processado pela casca, não pelo helper");
    assert_eq!(drops.len(),6);
    assert_eq!(drops.iter().map(|d|u16::from(d.stack.count)).sum::<u16>(),22);
    assert!(drops.iter().all(|d|d.pos==at+Vec3::new(0.,0.5,0.) && d.pickup_delay==1.));
    assert!(drops.iter().any(|d|d.stack.item==ITEM_IRON_HELMET&&d.stack.durability==Some(37)));
    assert!(drops.iter().any(|d|d.stack.item==ITEM_SHIELD&&d.stack.durability==Some(40)));
    let mut w=World::new(17);
    w.set_block_quiet(IVec3::new(7,89,8),STONE);
    w.set_drop_records(&drops,&r).unwrap();
    let save=PlayerSave::new(at,0.,0.,at,p);
    let reopened=game_from_bytes(&game_to_bytes(&w,Some(&save),&Default::default())).unwrap();
    assert_eq!(reopened.world.drop_records(),drops);
    assert!(reopened.player.unwrap().survival.inventory.slots.iter().all(Option::is_none));
    let mut inventory=save.survival.inventory;
    assert_eq!(update_drops(&mut drops,&w,at,&mut inventory,&r,0.05),0,"mesmo atraso de coleta");
    let total:u32=(0..100).map(|_|update_drops(&mut drops,&w,at,&mut inventory,&r,0.05)).sum();
    assert_eq!(total,22);
    assert!(drops.is_empty());
    assert_eq!(inventory.count_item(ITEM_APPLE),4);
    assert_eq!(inventory.count_item(ITEM_PLANKS),6);
    assert_eq!(inventory.count_item(ITEM_STICK),3);
}

#[test]
fn fechar_menu_vivo_devolve_as_pilhas_sem_tocar_equipamento(){
    let r=ItemRegistry::new();
    let (mut p,mut grid,mut scratch,mut cursor)=scene(&r);
    p.health=20.0;
    for s in take_menu_stacks(&mut grid,&mut scratch,&mut cursor){
        assert!(p.inventory.add(s,&r).is_none());
    }
    assert!(take_menu_stacks(&mut grid,&mut scratch,&mut cursor).is_empty());
    assert_eq!(p.inventory.count_item(ITEM_APPLE),4);
    assert_eq!(p.inventory.count_item(ITEM_PLANKS),6);
    assert_eq!(p.inventory.count_item(ITEM_COBBLESTONE),7);
    assert_eq!(p.offhand().unwrap().durability,Some(40));
    assert_eq!(p.armor[0].unwrap().durability,Some(37));
}
