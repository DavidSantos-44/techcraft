use jogo_voxel::{
    block::GRASS,
    farm_save::{decode, encode, restore, snapshot, FarmCodecError, FarmRecord},
    math::{IVec3,Vec3},
    mobs::{update_mobs,MobKind},
    save::{game_from_bytes,world_to_bytes},
    world::World,
};
fn record(kind:MobKind,left:Option<f64>)->FarmRecord{
    FarmRecord{id:11,kind,pos:Vec3::new(8.5,81.,8.5),yaw:0.,health:4.,
        juvenile_ticks:0,cooldown_ticks:0,egg_seconds_left:left,sheared:false,wool_color:jogo_voxel::dye_palette::DyeColor::White, extra:None,}
}
#[test]
fn tempo_salvo_nao_reinicia_e_so_avanca_com_chunk_ativo(){
    let mut world=World::new(7);
    for z in 5..=11 {for x in 5..=11 {world.set_block_quiet(IVec3::new(x,80,z),GRASS);}}
    let a=record(MobKind::Chicken,Some(0.31)); 
    let mut mobs=vec![];
    restore(&mut mobs,&[a],0);
    for _ in 0..4 {assert!(update_mobs(&mut mobs,&world,a.pos,false,0.5,0.05).eggs_laid.is_empty());}
    let interim=snapshot(&mobs,4);
    let remaining=interim[0].egg_seconds_left.unwrap();
    assert!((remaining-0.11).abs()<0.000001);
    world.set_farm_records(&interim).unwrap();
    let back=game_from_bytes(&world_to_bytes(&world)).unwrap();
    let saved=back.world.farm_records();
    assert_eq!(saved,interim); // preserva bits f64
    let mut restarted=vec![];
    restore(&mut restarted,&saved,0);
    for _ in 0..20 {
        let empty=World::new(7);
        assert!(update_mobs(&mut restarted,&empty,a.pos,false,0.5,0.05).eggs_laid.is_empty());
    }
    assert_eq!(restarted[0].egg_remaining_secs(),Some(remaining));
    for _ in 0..2 {assert!(update_mobs(&mut restarted,&back.world,a.pos,false,0.5,0.05).eggs_laid.is_empty());}
    assert_eq!(update_mobs(&mut restarted,&back.world,a.pos,false,0.5,0.05).eggs_laid.len(),1);
    assert!(update_mobs(&mut restarted,&back.world,a.pos,false,0.5,0.05).eggs_laid.is_empty());
}
#[test]
fn sufixo_e_pequeno_validado_e_inexistente_no_legado(){
    let chicken=record(MobKind::Chicken,None);
    let old=encode(&[chicken]).unwrap();
    assert_eq!(old.len(),39);
    assert_eq!(decode(&old).unwrap(),(vec![chicken],39));
    let row=record(MobKind::Chicken,Some(1.25));
    let ext=encode(&[row]).unwrap();
    assert_eq!(ext.len(),old.len()+16);
    assert_eq!(&ext[..39],&old);
    assert_eq!(decode(&ext).unwrap(),(vec![row],55));
    for n in 43..55 {assert!(decode(&ext[..n]).is_err());}
    for value in [0.0,-1.,601.,f64::NAN]{
        assert_eq!(encode(&[record(MobKind::Chicken,Some(value))]),Err(FarmCodecError::InvalidRecord));
    }
    assert_eq!(encode(&[record(MobKind::Sheep,Some(1.25))]),Err(FarmCodecError::InvalidRecord));
}

#[test]
fn sufixo_da_galinha_nao_engole_dimensao_ou_secao_de_drops() {
    use jogo_voxel::{dimension::Dimension,drops::DroppedItem,item::{ItemRegistry,ItemStack,ITEM_BUCKET},save::{game_to_bytes_dimensions,SaveExtras}};
    use std::collections::HashMap;
    let mut a = World::new(69);
    let mut b = World::new_dimension(69,Dimension::Infernal);
    let hen=record(MobKind::Chicken,Some(123.5));
    let sheep=FarmRecord{id:13,..record(MobKind::Sheep,None)};
    a.set_farm_records(&[hen]).unwrap();
    b.set_farm_records(&[sheep]).unwrap();
    let reg = ItemRegistry::new();
    let drop=DroppedItem::new(ItemStack::new(&reg,ITEM_BUCKET,1),Vec3::new(2.,42.,5.),Vec3::ZERO);
    b.set_drop_records(&[drop],&reg).unwrap();
    let ex = SaveExtras {
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:None,structures:None,wither:None,brewing:None,beacons:None,
    };
    let back=game_from_bytes(&game_to_bytes_dimensions(69,&a,None,&ex,&[(&b,&ex)])).unwrap();
    assert_eq!(back.world.farm_records(),[hen]);
    let other=back.others.iter().find(|d|d.dimension==Dimension::Infernal).unwrap();
    assert_eq!(other.world.farm_records(),[sheep]);
    assert_eq!(other.world.drop_records(),[drop]);
}
