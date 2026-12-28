// This test-only code is included in B2 and appended unchanged to the
// exact previous R3 reader in CI for deterministic byte comparison.
#[test]
fn normal_egg_holder_legacy_control_exact(){
    use crate::{block::{CHEST,STORAGE_DRIVE},chunk::{Chunk,ChunkPos},tech::{MachineKind,VoltageTier}};
    let _scope=fixture().unwrap();let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128;
    let seed=197;let pos=Vec3::new(4.5,220.,4.5);let mut world=World::new(seed);
    let nether=World::new_dimension(seed,Dimension::Infernal);let end=World::new_dimension(seed,Dimension::Final);
    world.set_normal_egg_farm_schema(&[],Some(instance)).unwrap();
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let empty=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let mut player=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());let reg=ItemRegistry::new();
    let zero=Ledger{instance,highwater:9,claims:vec![],pending:None};
    let bare=game_to_bytes_with_discoveries(seed,&world,&player,&empty,&[(&nether,&empty),(&end,&empty)],&Weather::new(seed),None,&Default::default()).unwrap();
    let zero_bytes=wrap(&bare,&zero).unwrap();assert_eq!(read_owned(&zero_bytes).unwrap().1,zero);assert!(game_from_bytes(&bare).is_err());
    let pending=Ledger{instance,highwater:0,claims:vec![],pending:Some(PendingStock::ONE)};
    player.survival.inventory.slots[0]=Some(PendingStock::stack());
    let pending_bare={
        let _w=begin_pending(&PENDING_WRITE,instance).unwrap();
        game_to_bytes_with_discoveries(seed,&world,&player,&empty,&[(&nether,&empty),(&end,&empty)],&Weather::new(seed),None,&Default::default()).unwrap()
    };
    let pending_bytes=wrap(&pending_bare,&pending).unwrap();assert_eq!(read_owned(&pending_bytes).unwrap().1,pending);
    assert!(game_from_bytes(&pending_bare).is_err());
    let signed_world=World::new(crate::save::spawn_egg_profile::SEED);
    let signed=game_to_bytes(&signed_world,Some(&player),&f);
    assert_eq!(save_version_of(&signed),Some(crate::save::spawn_egg_profile::VERSION));assert!(game_from_bytes(&signed).is_ok());
    // Ordinary non-egg machine/chest/digital cell plus an actual dormant
    // ECO model remains readable/byte-exact; it is never enrolled in NEO.
    player.survival.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,3));
    let mut ordinary=World::new(seed);let mut chunk=Chunk::new(ChunkPos::new(0,0));chunk.edited=true;ordinary.insert_chunk(chunk);
    let cp=IVec3::new(4,220,4);let dp=IVec3::new(6,220,4);let gp=IVec3::new(8,220,4);
    ordinary.set_block_quiet(cp,CHEST);ordinary.set_block_quiet(dp,STORAGE_DRIVE);ordinary.set_block_quiet(gp,MachineKind::Generator.block());
    let mut chest=ChestState::new();chest.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,13));let chests=HashMap::from([(cp,chest)]);
    let mut tech=TechState::new();tech.ensure_machine(gp,MachineKind::Generator,VoltageTier::Low);
    tech.machines.get_mut(&gp).unwrap().fuel=Some(ItemStack::new(&reg,crate::item::ITEM_COAL,3));tech.ensure_digital_device(dp,STORAGE_DRIVE);
    let drive=tech.digital.drives.get_mut(&dp).unwrap();assert!(drive.insert_cell_item(crate::item::ITEM_STORAGE_CELL_1K));assert_eq!(drive.cells[0].insert(crate::item::ITEM_STONE,29),0);
    let ex=SaveExtras{furnaces:&f,chests:&chests,button_timers:&t,enchanting:&e,anvils:&a,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let eco=crate::ecossistema::EcoWorld::new(seed).save_text();
    let ordinary_bytes=game_to_bytes_with_discoveries(seed,&ordinary,&player,&ex,&[(&nether,&empty),(&end,&empty)],&Weather::new(seed),Some(&eco),&Default::default()).unwrap();
    let g=game_from_bytes(&ordinary_bytes).unwrap();assert_eq!(g.ecossistema.as_deref(),Some(eco.as_str()));assert_eq!(g.chests[&cp].slots[0].unwrap().count,13);assert_eq!(g.tech.machines[&gp].fuel.unwrap().count,3);assert_eq!(g.tech.digital.drives[&dp].cells[0].count(crate::item::ITEM_STONE),29);
    if let Some(root)=std::env::var_os("TC_NORMAL_EGG_HOLDER_LEGACY_EXPORT"){
        let p=std::path::PathBuf::from(root);std::fs::create_dir_all(&p).unwrap();
        for (n,b) in [("neo1-zero.dvxl",zero_bytes),("neo1-pending.dvxl",pending_bytes),("signed-seg1.dvxl",signed),("ordinary-mixed-eco.dvxl",ordinary_bytes)]{std::fs::write(p.join(n),b).unwrap();}
    }
    println!("NORMAL_EGG_HOLDER_B2_LEGACY_CONTROL_OK NEO1_pending=1 zero=1 SEG1=1 ordinary_mixed_machine_cell_chest_ECO=1");
}
#[test]
fn normal_egg_holder_legacy_prior_refuses_new(){
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_HOLDER_B2_PRIOR")else{return};
    let root=std::path::PathBuf::from(root);let _scope=fixture().unwrap();
    for label in ["full","zero","retired"]{for prefix in ["outer","stripped"]{
        let raw=std::fs::read(root.join(format!("holder-{prefix}-{label}.dvxl"))).unwrap();
        assert!(game_from_bytes(&raw).is_err(),"prior scoped NEO1 accepted {prefix}-{label}");
    }}
    println!("NORMAL_EGG_HOLDER_B2_PRIOR_NEO1_OK scoped_full_stripped6=1 zero_anchor_refused=1");
}
