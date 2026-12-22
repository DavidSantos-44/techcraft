#![cfg(feature="experimental-jukebox")]
use jogo_voxel::{
    dimension::Dimension,item::{ItemRegistry,ItemStack,ItemName},
    jukebox::{JUKEBOX_BLOCK,JUKEBOX_ITEM,SongCatalog,disc_id},
    save::{PlayerSave,SaveExtras,game_to_bytes_with_discoveries,game_from_bytes,save_version_of},
    math::{Vec3,IVec3},survival::SurvivalState,weather::Weather,world::World,
};
use std::collections::HashMap;
fn fixture()->SongCatalog{
    SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:synthetic","description":"fixture","length_in_seconds":4,"comparator_output":9}"#.to_vec())])
}
#[test]
fn jukebox_world_save_real_dimensoes_relogio_e_itens(){
    let catalog=fixture();let registry=ItemRegistry::new();
    let (furnaces,chests,timers,enchanting,anvils)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,anvils:&anvils,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let mut world=World::new_dimension(9,Dimension::Overworld);
    let mut other=World::new_dimension(9,Dimension::Infernal);
    let pos=IVec3::new(8,151,8);
    let pose=Vec3::new(8.5,152.,10.5);
    let mut player=PlayerSave::new(pose,0.,0.,pose,SurvivalState::new());
    let weather=Weather::default();let progress=Default::default();
    let legacy=game_to_bytes_with_discoveries(9,&world,&player,&extras,&[(&other,&extras)],&weather,None,&progress).unwrap();
    assert_ne!(save_version_of(&legacy),Some(67));
    assert!(game_from_bytes(&legacy).is_ok());
    player.survival.inventory.slots[0]=Some(ItemStack::new(&registry,JUKEBOX_ITEM,1));
    let inventory_only=game_to_bytes_with_discoveries(9,&world,&player,&extras,&[(&other,&extras)],&weather,None,&progress).unwrap();
    assert_eq!(save_version_of(&inventory_only),Some(67));
    let saved=game_from_bytes(&inventory_only).unwrap();
    assert_eq!(saved.player.unwrap().survival.inventory.slots[0].unwrap().item,JUKEBOX_ITEM);
    player.survival.inventory.slots[0]=None;
    let mut disc=ItemStack::new(&registry,disc_id("cat").unwrap(),1);disc.name=ItemName::new("Açude");
    for w in [&mut world,&mut other]{
        w.set_block_quiet(pos,JUKEBOX_BLOCK);w.set_jukebox_catalog(&catalog);
        assert!(w.jukebox_automation_insert(pos,&mut Some(disc)).is_some());
    }
    for _ in 0..17{world.tick_jukeboxes(|_|true);}
    let bytes=game_to_bytes_with_discoveries(9,&world,&player,&extras,&[(&other,&extras)],&weather,None,&progress).unwrap();
    assert_eq!(save_version_of(&bytes),Some(67));
    let raw=jogo_voxel::jukebox_archive::split_game(&bytes).unwrap();
    assert!(game_from_bytes(raw.base.as_ref()).is_err(),"não aceitar conteúdo novo sem rodapé");
    let mut reopened=game_from_bytes(&bytes).unwrap();
    assert_eq!(reopened.world.jukebox_record(pos).unwrap().ticks,17);
    assert_eq!(reopened.others[0].world.jukebox_record(pos).unwrap().ticks,0);
    assert_eq!(reopened.world.jukebox_record(pos).unwrap().stack,disc);
    // Sem JAR local, relógio fica retido; reinstalar a mesma fixture.
    assert_eq!(reopened.world.jukebox_redstone(pos),0);
    reopened.world.set_jukebox_catalog(&catalog);
    reopened.others[0].world.set_jukebox_catalog(&catalog);
    for _ in 17..80{reopened.world.tick_jukeboxes(|_|true);}
    assert!(!reopened.world.jukebox_record(pos).unwrap().playing);
    let mut slots=[None;5];assert!(reopened.world.jukebox_automation_extract(pos,&mut slots));
    assert_eq!(slots[0],Some(disc));assert!(reopened.others[0].world.jukebox_record(pos).unwrap().playing);
    let again=game_to_bytes_with_discoveries(9,&reopened.world,&player,&extras,&[(&reopened.others[0].world,&extras)],&weather,None,&progress).unwrap();
    let mut reopened2=game_from_bytes(&again).unwrap();
    assert!(reopened2.world.jukebox_record(pos).is_none());
    assert_eq!(reopened2.others[0].world.jukebox_record(pos).unwrap().stack,disc);
    println!("JUKEBOX_SAVEGAME_OK dimensions=2 elapsed=17 stopped=80 inventory_only=67 reopens=2 legacy=1 missing_footer_rejected=1");
    // Remoção externa não pode transferir o registro ao bloco recolocado
    // nem deixar o escritor ignorar disco ainda em trânsito.
    let w=&mut reopened2.others[0].world;
    w.set_block_quiet(pos,jogo_voxel::block::AIR);
    w.set_block_quiet(pos,JUKEBOX_BLOCK);
    assert!(w.jukebox_record(pos).is_none());
    assert!(w.has_jukebox_removals());
    assert!(game_to_bytes_with_discoveries(9,&reopened2.world,&player,&extras,&[(&reopened2.others[0].world,&extras)],&weather,None,&progress).is_err());
    let w=&mut reopened2.others[0].world;
    let removed=w.take_jukebox_removals();
    assert_eq!(removed.len(),1);assert_eq!(removed[0].0,pos);assert_eq!(removed[0].1.stack,disc);
    assert!(w.take_jukebox_removals().is_empty());
    let drops=[jogo_voxel::drops::DroppedItem::from_block(disc,pos+IVec3::new(0,1,0))];
    w.set_drop_records(&drops,&registry).unwrap();
    let final_bytes=game_to_bytes_with_discoveries(9,&reopened2.world,&player,&extras,&[(&reopened2.others[0].world,&extras)],&weather,None,&progress).unwrap();
    let final_save=game_from_bytes(&final_bytes).unwrap();
    assert!(final_save.others[0].world.jukebox_record(pos).is_none());
    assert_eq!(final_save.others[0].world.drop_records(),&drops);
    println!("JUKEBOX_REMOVAL_SAVE_OK replacement_empty=1 pending_rejected=1 drop=1 duplicate=0");

}
