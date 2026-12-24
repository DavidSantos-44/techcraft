use std::collections::HashMap;
use jogo_voxel::{
    block::{comparator_block, CHEST, STONE},
    dimension::Dimension,
    drops::DroppedItem,
    enchant::AnvilState,
    falling_blocks::FallRecord,
    item::{ItemRegistry, ItemStack, ITEM_COMPARATOR, ITEM_STONE},
    math::{IVec3, Vec3},
    save::{game_from_bytes, game_to_bytes, game_to_bytes_dimensions, load_game, save_game,
        save_version_of, version_backup_path, PlayerSave, SaveError, SaveExtras, SAVE_VERSION_COMPARATOR_ITEM},
    storage::ChestState, survival::SurvivalState, world::World,
};
const CELL:IVec3=IVec3::new(7,82,8);
fn player() -> PlayerSave {
    let feet=Vec3::new(8.5,83.,8.5);
    PlayerSave::new(feet,0.,0.,feet,SurvivalState::new())
}
fn item() -> ItemStack { ItemStack::new(&ItemRegistry::new(),ITEM_COMPARATOR,7) }
fn flying(w:&mut World) {
    use jogo_voxel::{block::SAND,falling_blocks::FallingBlocks};
    w.set_block_quiet(CELL,STONE);
    let source=CELL+IVec3::new(1,15,0);
    w.set_block_quiet(source,SAND);
    let mut sim=FallingBlocks::new();
    sim.notify_edit(w,source);
    for _ in 0..8 { let _=sim.tick(w); }
    let r:Vec<FallRecord>=sim.saved_records(w).unwrap();
    assert_eq!(r.len(),1);
    assert!(w.set_falling_records(&r));
}

#[test]
fn mochila_e_mao_secundaria_sem_bloco_cada_uma_ativa_v26() {
    let w=World::new(1);
    let reg=ItemRegistry::new();
    for hand in [false,true] {
        let mut p=player();
        if hand { p.survival.set_offhand(Some(item()),&reg).unwrap(); }
        else { p.survival.inventory.slots[35]=Some(item()); }
        let bytes=game_to_bytes(&w,Some(&p),&HashMap::new());
        assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_COMPARATOR_ITEM));
        let back=game_from_bytes(&bytes).unwrap().player.unwrap();
        assert_eq!(back.survival.offhand(),p.survival.offhand());
        assert_eq!(back.survival.inventory.slots,p.survival.inventory.slots);
        assert_eq!(game_to_bytes(&w,Some(&back),&HashMap::new()),bytes);
    }
}

#[test]
fn bau_e_bigorna_na_dimensao_inativa_cada_um_protege() {
    let mut main=World::new(2);
    main.set_block_quiet(CELL,STONE);
    let mut side=World::new_dimension(2,Dimension::Infernal);
    side.set_block_quiet(CELL,CHEST);
    let empty=SaveExtras{
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    };
    for anvil in [false,true] {
        let mut chest=ChestState::new();
        chest.slots[26]=Some(item());
        let chests=if anvil { HashMap::new() } else { HashMap::from([(CELL,chest)]) };
        let anvils=if anvil { HashMap::from([(CELL,AnvilState { left:Some(item()), ..AnvilState::default() })]) }
            else { HashMap::new() };
        let extras=SaveExtras { chests:&chests,anvils:&anvils,village:None,..empty };
        let back=game_from_bytes(&game_to_bytes_dimensions(2,&main,None,&empty,&[(&side,&extras)])).unwrap();
        assert_eq!(back.versao,26);
        assert!(back.chests.is_empty() && back.anvils.is_empty());
        assert_eq!(back.others[0].chests,chests);
        assert_eq!(back.others[0].anvils,anvils);
    }
}

#[test]
fn drop_de_comparador_em_cada_dimensao_coexiste_com_fal1_e_v25() {
    let empty=SaveExtras{
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    };
    let ground=DroppedItem::from_block(item(),CELL);
    for inactive in [false,true] {
        let mut w=World::new(7);
        let mut side=World::new_dimension(7,Dimension::Infernal);
        flying(&mut w);
        let clean=game_to_bytes_dimensions(7,&w,None,&empty,&[(&side,&empty)]);
        assert_eq!(save_version_of(&clean),Some(24));
        if inactive { side.set_drop_records(&[ground],&ItemRegistry::new()).unwrap(); }
        else { w.set_drop_records(&[ground],&ItemRegistry::new()).unwrap(); }
        // Mesmo sem bloco colocado, o drop sozinho é razão suficiente.
        let write=|w:&World,side:&World|game_to_bytes_dimensions(7,w,None,&empty,&[(side,&empty)]);
        let raw=write(&w,&side);
        assert_eq!(save_version_of(&raw),Some(26));
        let placed=CELL+IVec3::new(-1,0,0);
        w.set_block_quiet(placed,comparator_block(1,true,5));
        let both=write(&w,&side);
        let mut restored=game_from_bytes(&both).unwrap();
        assert_eq!(restored.versao,26);
        assert_eq!(restored.world.falling_records(),w.falling_records());
        assert_eq!(restored.world.get_block(placed),comparator_block(1,true,5));
        let drops=if inactive {restored.others[0].world.take_drop_records()} else {restored.world.take_drop_records()};
        assert_eq!(drops.len(),1);
        assert_eq!(drops[0].stack,ground.stack);
        assert_eq!(drops[0].pos,ground.pos);
        assert_eq!(drops[0].vel,ground.vel);
        assert_eq!(save_version_of(&write(&restored.world,&restored.others[0].world)),Some(25));
        restored.world.set_block_quiet(placed,jogo_voxel::block::AIR);
        assert_eq!(write(&restored.world,&restored.others[0].world),clean);
    }
}

fn retag(bytes:&[u8],v:u32)->Vec<u8> {
    let mut out=bytes[..bytes.len()-4].to_vec();
    out[4..8].copy_from_slice(&v.to_le_bytes());
    let mut crc=!0u32;
    for &b in &out { crc^=u32::from(b);for _ in 0..8 {crc=(crc>>1)^(0xedb8_8320&0u32.wrapping_sub(crc&1));}}
    out.extend_from_slice(&(!crc).to_le_bytes());
    out
}
#[test]
fn header_v26_sem_item_e_rejeitado_mas_item_desprotegido_e_importado() {
    let mut world=World::new(9);
    flying(&mut world);
    world.set_block_quiet(CELL,comparator_block(0,false,0));
    let mut p=player();
    let only_block=game_to_bytes(&world,Some(&p),&HashMap::new());
    assert_eq!(save_version_of(&only_block),Some(25));
    assert!(matches!(game_from_bytes(&retag(&only_block,26)),Err(SaveError::CorruptChunk)));
    world.set_block_quiet(CELL,STONE);
    p.survival.inventory.slots[0]=Some(item());
    let guarded=game_to_bytes(&world,Some(&p),&HashMap::new());
    assert_eq!(save_version_of(&guarded),Some(26));
    // v24 contém FAL1 e a flag de ecossistema; o layout já é o mesmo.
    let old=game_from_bytes(&retag(&guarded,24)).unwrap();
    assert_eq!(old.player.as_ref().unwrap().survival.inventory.slots[0],Some(item()));
    assert_eq!(game_to_bytes(&old.world,old.player.as_ref(),&HashMap::new()),guarded);
}

#[test]
fn upgrade_e_recuperacao_do_ultimo_item_deixam_backups_exatos() {
    let mut w=World::new(11);
    flying(&mut w);
    let mut p=player();
    p.survival.inventory.slots[1]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_STONE,7));
    let dir=std::env::temp_dir().join(format!("dot-item-v26-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path=dir.join("mundo.dvxl");
    let furnaces=HashMap::new();
    save_game(&w,&p,&furnaces,&path).unwrap();
    let before=std::fs::read(&path).unwrap();
    p.survival.inventory.slots[0]=Some(item());
    save_game(&w,&p,&furnaces,&path).unwrap();
    let with_item=std::fs::read(&path).unwrap();
    assert_eq!(save_version_of(&with_item),Some(26));
    assert_eq!(std::fs::read(version_backup_path(&path,24)).unwrap(),before);
    let mut reopened=load_game(&path).unwrap();
    let pl=reopened.player.as_mut().unwrap();
    pl.survival.inventory.slots[0]=None;
    save_game(&reopened.world,pl,&furnaces,&path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(),before);
    assert_eq!(std::fs::read(version_backup_path(&path,26)).unwrap(),with_item);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn menu_drena_cursor_para_mochila_ou_drop_sem_campo_novo() {
    use jogo_voxel::crafting::{take_menu_stacks,CraftingGrid};
    let reg=ItemRegistry::new();
    for full in [false,true] {
        let mut p=player();
        let mut w=World::new(3);
        if full {
            p.survival.inventory.slots.fill(Some(ItemStack::new(&reg,ITEM_STONE,64)));
        }
        let mut cursor=Some(item());
        let mut craft=CraftingGrid::new(2,2);
        let mut cpu=[None;9];
        let items=take_menu_stacks(&mut craft,&mut cpu,&mut cursor);
        assert!(cursor.is_none());
        assert_eq!(items,vec![item()]);
        let drops:Vec<_>=items.into_iter().filter_map(|stack|p.survival.inventory.add(stack,&reg))
            .map(|stack|DroppedItem::from_block(stack,CELL)).collect();
        w.set_drop_records(&drops,&reg).unwrap();
        let back=game_from_bytes(&game_to_bytes(&w,Some(&p),&HashMap::new())).unwrap();
        assert_eq!(back.versao,26);
        let slots=back.player.unwrap().survival.inventory.slots;
        let player_count:u8=slots.iter().flatten().filter(|s|s.item==ITEM_COMPARATOR).map(|s|s.count).sum();
        let drop_count:u8=back.world.drop_records().iter().map(|d|d.stack.count).sum();
        assert_eq!((player_count,drop_count),if full {(0,7)}else{(7,0)});
    }
}
