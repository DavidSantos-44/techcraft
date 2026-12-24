use std::collections::HashMap;
use jogo_voxel::{
    block::{comparator_block, STONE, SMOKER},
    dimension::Dimension,
    drops::DroppedItem,
    furnace::{FurnaceKind,FurnaceState},
    item::{ItemRegistry,ItemStack,ITEM_COAL,ITEM_COMPARATOR,ITEM_RAW_BEEF,ITEM_SMOKER},
    math::{IVec3,Vec3},
    save::{game_from_bytes,game_to_bytes,game_to_bytes_dimensions,save_game,save_version_of,
        version_backup_path,world_to_bytes,PlayerSave,SaveError,SaveExtras,SAVE_VERSION_SMOKER},
    survival::SurvivalState,
    texpack::crc32,
    world::World,
};
const CELL: IVec3 = IVec3::new(8, 100, 8);
fn player() -> PlayerSave {
    let p = Vec3::new(8.5, 101.0, 8.5);
    PlayerSave::new(p, 0.0, 0.0, p, SurvivalState::new())
}

#[test]
fn defumador_colocado_protege_fur_e_reabre_progresso() {
    let r=ItemRegistry::new();
    let mut w=World::new(7);
    w.set_block_quiet(CELL,SMOKER);
    let mut state=FurnaceState::new();
    state.input=Some(ItemStack::new(&r,ITEM_RAW_BEEF,4));
    state.fuel=Some(ItemStack::new(&r,ITEM_COAL,2));
    state.tick_for(FurnaceKind::Smoker,7.5,&r);
    let furnaces=HashMap::from([(CELL,state)]);
    let bytes=game_to_bytes(&w,None,&furnaces);
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_SMOKER));
    let old=game_from_bytes(&bytes).unwrap();
    assert_eq!(old.world.get_block(CELL),SMOKER);
    assert_eq!(old.furnaces[&CELL],state);
    let mut resume=old.furnaces[&CELL];
    assert_eq!(resume.tick_for(FurnaceKind::Smoker,2.5,&r),1);
    assert_eq!(resume.output.unwrap().count,2);
}

#[test]
fn item_v27_sozinho_no_inventario_na_mao_ou_no_chao() {
    let r=ItemRegistry::new();
    let stack=ItemStack::new(&r,ITEM_SMOKER,1);
    let mut w=World::new(8);
    for offhand in [false,true] {
        let mut p=player();
        if offhand { p.survival.set_offhand(Some(stack),&r).unwrap(); }
        else { p.survival.inventory.slots[12]=Some(stack); }
        let bytes=game_to_bytes(&w,Some(&p),&HashMap::new());
        assert_eq!(save_version_of(&bytes),Some(27));
        let back=game_from_bytes(&bytes).unwrap().player.unwrap();
        assert_eq!(back.survival.inventory.slots,p.survival.inventory.slots);
        assert_eq!(back.survival.offhand(),p.survival.offhand());
    }
    let drop=DroppedItem::from_block(stack,CELL);
    w.set_drop_records(&[drop],&r).unwrap();
    let bytes=world_to_bytes(&w);
    assert_eq!(save_version_of(&bytes),Some(27));
    assert_eq!(game_from_bytes(&bytes).unwrap().world.drop_records(),[drop]);
}

#[test]
fn bloco_em_dimensao_inativa_tambem_ativa_protecao() {
    let w=World::new(9);
    let mut other=World::new_dimension(9,Dimension::Infernal);
    other.set_block_quiet(CELL,SMOKER);
    let extras=SaveExtras {
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:None,structures:None,wither:None,brewing:None,beacons:None,
    };
    let bytes=game_to_bytes_dimensions(9,&w,None,&extras,&[(&other,&extras)]);
    assert_eq!(save_version_of(&bytes),Some(27));
    assert_eq!(game_from_bytes(&bytes).unwrap().others[0].world.get_block(CELL),SMOKER);
}

#[test]
fn remover_defumador_volta_aos_bytes_v26_v25_ou_v16() {
    let r=ItemRegistry::new();
    let mut w=World::new(10);
    w.set_block_quiet(CELL,STONE);
    for version in [16,25,26] {
        let mut p=player();
        if version==25 { w.set_block_quiet(CELL,comparator_block(2,false,0)); }
        if version==26 { p.survival.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_COMPARATOR,1)); }
        let previous=w.get_block(CELL);
        let start=game_to_bytes(&w,Some(&p),&HashMap::new());
        assert_eq!(save_version_of(&start),Some(version));
        w.set_block_quiet(CELL,SMOKER);
        assert_eq!(save_version_of(&game_to_bytes(&w,Some(&p),&HashMap::new())),Some(27));
        w.set_block_quiet(CELL,previous);
        assert_eq!(game_to_bytes(&w,Some(&p),&HashMap::new()),start);
    }
}

#[test]
fn v27_sem_marcador_nao_e_canonico_e_backup_preserva_bytes() {
    let w=World::new(11);
    // Use layout recente válido, não um v16 sem flag de ecossistema.
    let mut legacy=player();
    legacy.survival.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_COMPARATOR,1));
    let mut forged=game_to_bytes(&w,Some(&legacy),&HashMap::new());
    assert_eq!(save_version_of(&forged),Some(26));
    forged[4..8].copy_from_slice(&27u32.to_le_bytes());
    let n=forged.len()-4;
    let crc=crc32(&forged[..n]);
    forged[n..].copy_from_slice(&crc.to_le_bytes());
    assert!(matches!(game_from_bytes(&forged),Err(SaveError::CorruptChunk)));
    let root=std::env::temp_dir().join(format!("techcraft-smoker-v27-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let dst=root.join("mundo.dvxl");
    let mut p=player();
    p.survival.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_SMOKER,1));
    save_game(&w,&p,&HashMap::new(),&dst).unwrap();
    let prior=std::fs::read(&dst).unwrap();
    assert_eq!(save_version_of(&prior),Some(27));
    p.survival.inventory.slots[0]=None;
    save_game(&w,&p,&HashMap::new(),&dst).unwrap();
    assert_eq!(std::fs::read(version_backup_path(&dst,27)).unwrap(),prior);
    assert_eq!(save_version_of(&std::fs::read(&dst).unwrap()),Some(16));
    std::fs::remove_dir_all(root).unwrap();
}
