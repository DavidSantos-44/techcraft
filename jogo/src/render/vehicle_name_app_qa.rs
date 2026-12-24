//! Real App save/load and use/attack routes for the private TVN1 fixture.
//! No ordinary executable can activate this test-only session.
use super::*;
use crate::{save::vehicle_name_qa::{self as q,Scope,Ledger,Kind,Key},item::{ITEM_OAK_BOAT,ITEM_MINECART}};
pub(super) struct Session{scope:Scope,pub ledger:Ledger}
impl Session{
    #[cfg(feature="qa-minecart-dispenser")]
    pub(super) fn permits_machine(&self,path:&Path)->bool{self.scope.matches(path)}
    pub(super) fn persist(&mut self,path:&Path,bytes:Vec<u8>)->Result<(),String>{
        if !self.scope.matches(path){return Err("Bancada nomes: mundo diferente".into());}
        q::write(&self.scope,bytes,&mut self.ledger).map_err(|e|e.to_string())
    }
}
impl App{
    pub(super) fn open_vehicle_names_test(&self,path:&Path)->Result<Option<(Session,save::SaveGame)>,String>{
        let Some(root)=self.vehicle_name_test_root.as_ref()else{return Ok(None);};
        let scope=Scope::test_root(root,path).ok_or("Bancada nomes sem assinatura")?;
        let q::Loaded{game,ledger,..}=q::load(&scope).map_err(|e|e.to_string())?;
        Ok(Some((Session{scope,ledger},game)))
    }
}
#[test]
fn vehicle_names_app_real_use_attack_save_reopen(){
    use crate::{save::PlayerSave,item::ItemName};
    let root=std::env::temp_dir().join(format!("tc-vehicle-names-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA nomes veiculos",q::SEED,GameMode::Survival.name()).unwrap();
    let w=q::fixture_world(Dimension::Overworld);let n=q::fixture_world(Dimension::Infernal);let e=q::fixture_world(Dimension::Final);
    let reg=ItemRegistry::new();let named=|id,text|ItemStack{name:ItemName::new(text),..ItemStack::new(&reg,id,1)};
    let boat=named(ITEM_OAK_BOAT,"Mesmo");let cart=named(ITEM_MINECART,"Carrinho");let other=named(ITEM_MINECART,"Outro");let creative=named(ITEM_OAK_BOAT,"Criativo");
    let mut s=SurvivalState::new();s.inventory.slots.fill(None);for (slot,stack)in [boat,boat,cart,other,creative].into_iter().enumerate(){s.inventory.slots[slot]=Some(stack);}
    let pos=Vec3::new(2.5,151.,2.5);let player=PlayerSave::new(pos,0.,0.,pos,s);
    let furnaces=HashMap::new();let chests=HashMap::new();let button_timers=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
    let extras=save::SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&button_timers,enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let initial=save::game_to_bytes_dimensions(q::SEED,&w,Some(&player),&extras,&[(&n,&extras),(&e,&extras)]);
    std::fs::write(&entry.save_path,&initial).unwrap();
    std::fs::write(root.join("qa-vehicle-names-root.txt"),b"TECHCRAFT QA VEHICLE NAMES ROOT 1\n").unwrap();
    std::fs::write(entry.dir.join("qa-vehicle-names-world.txt"),b"TECHCRAFT QA VEHICLE NAMES WORLD 1\n").unwrap();
    let open=||{
        let mut app=App::build(AudioEngine::silent_for_test);app.vehicle_name_test_root=Some(root.clone());
        app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app
    };
    let down=Vec3::new(0.,-1.,0.);let eye=|x,z|Vec3::new(x,154.,z);
    let mut app=open();
    app.survival.inventory.selected=0;assert!(app.use_boat(eye(4.5,4.5),down));assert!(app.survival.inventory.slots[0].is_none());
    app.survival.inventory.selected=1;assert!(app.use_boat(eye(8.5,4.5),down));assert!(app.survival.inventory.slots[1].is_none());
    app.survival.inventory.selected=2;assert!(app.use_cart(eye(12.5,4.5),down));assert!(app.survival.inventory.slots[2].is_none());
    app.swap_to_dimension(Dimension::Infernal);app.survival.inventory.selected=3;
    assert!(app.use_cart(eye(5.5,5.5),down));assert!(app.survival.inventory.slots[3].is_none());
    assert_eq!(app.carts.records().next().unwrap().id,1);
    app.swap_to_dimension(Dimension::Overworld);app.survival.mode=GameMode::Creative;app.survival.inventory.selected=4;
    assert!(app.use_boat(eye(8.5,8.5),down));assert_eq!(app.survival.inventory.slots[4],Some(creative));
    app.survival.mode=GameMode::Survival;
    let b1=Key::new(Dimension::Overworld,Kind::Boat,1);let b2=Key::new(Dimension::Overworld,Kind::Boat,2);let b3=Key::new(Dimension::Overworld,Kind::Boat,3);
    let c1=Key::new(Dimension::Overworld,Kind::Cart,1);let n1=Key::new(Dimension::Infernal,Kind::Cart,1);
    let ledger=&app.vehicle_name_session.as_ref().unwrap().ledger;
    assert_eq!(ledger.name(b1),boat.name);assert_eq!(ledger.name(b2),boat.name);assert_eq!(ledger.name(b3),creative.name);assert_eq!(ledger.name(c1),cart.name);assert_eq!(ledger.name(n1),other.name);
    assert!(app.save_game(),"{}",app.error_message);let first=std::fs::read(&entry.save_path).unwrap();assert!(first.starts_with(b"TVN1"));drop(app);
    let mut normal=App::build(AudioEngine::silent_for_test);assert!(normal.load_save_in_preview_scope(&entry.save_path,None).is_err());assert!(normal.vehicle_name_session.is_none());drop(normal);
    let mut app=open();let ledger=&app.vehicle_name_session.as_ref().unwrap().ledger;
    assert_eq!(ledger.name(b1),boat.name);assert_eq!(ledger.name(b2),boat.name);assert_eq!(ledger.name(n1),other.name);
    app.survival.inventory.selected=0; // empty hand, existing hull damage
    let p=app.boats.records().find(|r|r.id==1).unwrap().pos+Vec3::new(0.,2.,0.);
    for _ in 0..5{app.break_cooldown=0.;assert!(app.attack_boat(p,down));}
    assert!(app.boats.records().all(|r|r.id!=1));app.break_cooldown=0.;assert!(!app.attack_boat(p,down));
    let p=app.carts.records().find(|r|r.id==1).unwrap().pos+Vec3::new(0.,2.,0.);
    app.break_cooldown=0.;assert!(app.attack_cart(p,down));app.break_cooldown=0.;assert!(!app.attack_cart(p,down));
    app.survival.mode=GameMode::Creative;app.survival.inventory.selected=4;
    let p=app.boats.records().find(|r|r.id==3).unwrap().pos+Vec3::new(0.,2.,0.);
    app.break_cooldown=0.;assert!(app.attack_boat(p,down));assert_eq!(app.survival.inventory.slots[4],Some(creative));
    app.survival.mode=GameMode::Survival;
    assert_eq!(app.drops.iter().filter(|d|d.stack==boat).count(),1);assert_eq!(app.drops.iter().filter(|d|d.stack==cart).count(),1);
    assert!(!app.drops.iter().any(|d|d.stack==creative));
    let drops=app.drops.clone();app.drops.retain(|d|d.stack!=boat);
    assert!(!app.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),first);app.drops=drops;
    assert!(app.save_game(),"{}",app.error_message);let second=std::fs::read(&entry.save_path).unwrap();assert_ne!(second,first);drop(app);
    let mut app=open();let ledger=&app.vehicle_name_session.as_ref().unwrap().ledger;
    assert_eq!(ledger.name(b1),None);assert_eq!(ledger.name(c1),None);assert_eq!(ledger.name(b3),None);
    assert_eq!(ledger.name(b2),boat.name);assert_eq!(ledger.name(n1),other.name);
    assert_eq!(app.drops.iter().filter(|d|d.stack==boat).count(),1);assert_eq!(app.drops.iter().filter(|d|d.stack==cart).count(),1);
    assert_eq!(app.survival.inventory.slots[4],Some(creative));
    app.swap_to_dimension(Dimension::Infernal);assert_eq!(app.carts.records().next().unwrap().id,1);
    assert_eq!(app.vehicle_name_session.as_ref().unwrap().ledger.name(n1),other.name);
    assert_eq!(std::fs::read(entry.save_path.with_extension("vehicle-names-original.dvxl.bak")).unwrap(),initial);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),second);
    println!("VEHICLE_NAMES_QA_APP_OK real_use=5 real_attacks=3 reopens=2 named_drops=2 equal_boats=2 dimension_switch=3 creative_no_drop=1 missing_drop_refused=1 normal_off=1 original_backup=1");
}


#[cfg(feature="qa-minecart-dispenser")]
#[test]
fn named_minecart_machine_transfers_exact_identity_two_reopens(){
    use crate::{save::PlayerSave,item::ItemName,block::{AIR,RAIL,STONE,LEVER_OFF},dispenser::{self,Kind as MachineKind}};
    let root=std::env::temp_dir().join(format!("tc-named-machine-cart-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA nomes veiculos",q::SEED,GameMode::Survival.name()).unwrap();
    let mut w=q::fixture_world(Dimension::Overworld);let n=q::fixture_world(Dimension::Infernal);let e=q::fixture_world(Dimension::Final);
    let reg=ItemRegistry::new();let named=ItemStack{name:ItemName::new("Carrinho idêntico"),..ItemStack::new(&reg,ITEM_MINECART,1)};
    let other=ItemStack{name:ItemName::new("Saída direta"),..named};
    let p1=IVec3::new(5,150,12);let p2=IVec3::new(11,150,12);let p3=IVec3::new(5,150,14);
    for x in 3..=14{for z in 11..=15{for y in 148..=153{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let east=IVec3::new(1,0,0);let ctl=IVec3::new(0,0,1);
    for p in [p1,p2,p3]{
        w.set_block_quiet(p,dispenser::block(dispenser::State{kind:MachineKind::Dispenser,facing:2,triggered:false}));
        w.set_block_quiet(p+ctl,LEVER_OFF);
        if p!=p3{for rail in [p+east,p+east+east]{w.set_block_quiet(rail+IVec3::new(0,-1,0),STONE);w.set_block_quiet(rail,RAIL);}}
    }
    w.dispensers.inventories.get_mut(&p1).unwrap().slots[0]=Some(named);
    w.dispensers.inventories.get_mut(&p1).unwrap().slots[1]=Some(named);
    w.dispensers.inventories.get_mut(&p2).unwrap().slots[0]=Some(named);
    w.dispensers.inventories.get_mut(&p3).unwrap().slots[0]=Some(other);
    let mut s=SurvivalState::new();s.inventory.slots.fill(None);
    let pos=Vec3::new(2.5,151.,2.5);let player=PlayerSave::new(pos,0.,0.,pos,s);
    let empty=HashMap::new();let buttons=HashMap::new();let ench=HashMap::new();let anvils=HashMap::new();let chests=HashMap::new();
    let extras=save::SaveExtras{furnaces:&empty,chests:&chests,button_timers:&buttons,enchanting:&ench,anvils:&anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let initial=save::game_to_bytes_dimensions(q::SEED,&w,Some(&player),&extras,&[(&n,&extras),(&e,&extras)]);
    std::fs::write(&entry.save_path,&initial).unwrap();
    std::fs::write(root.join("qa-vehicle-names-root.txt"),b"TECHCRAFT QA VEHICLE NAMES ROOT 1\n").unwrap();
    std::fs::write(entry.dir.join("qa-vehicle-names-world.txt"),b"TECHCRAFT QA VEHICLE NAMES WORLD 1\n").unwrap();
    let open=||{
        let mut a=App::build(AudioEngine::silent_for_test);a.vehicle_name_test_root=Some(root.clone());
        a.load_save_in_preview_scope(&entry.save_path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;a.screen=ShellScreen::Playing;a
    };
    let pulse=|a:&mut App,p:IVec3,ticks:usize|{
        assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctl),Some(true));a.tick_scoped_redstone(0.);
        for _ in 0..ticks{a.tick_scoped_redstone(0.05);}
    };
    let off=|a:&mut App,p:IVec3|{assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctl),Some(false));a.tick_scoped_redstone(0.);};
    let count=|a:&App,p:IVec3|a.world.dispensers.inventories[&p].slots.iter().flatten().count();
    let mut a=open();pulse(&mut a,p1,2);assert_eq!(count(&a,p1),2);assert!(a.carts.carts().is_empty());
    assert!(a.save_game(),"{}",a.error_message);let pending=std::fs::read(&entry.save_path).unwrap();assert!(pending.starts_with(b"DVXL"));drop(a);
    let mut a=open();a.tick_scoped_redstone(0.05);assert!(a.carts.carts().is_empty());
    a.tick_scoped_redstone(0.05);assert_eq!(count(&a,p1),1);assert_eq!(a.carts.records().len(),1);
    let first=a.carts.records().next().unwrap();assert_eq!(first.pos,Vec3::new(6.625,150.1,12.5));
    off(&mut a,p1);pulse(&mut a,p1,4);assert_eq!(count(&a,p1),1);assert_eq!(a.carts.records().len(),1);off(&mut a,p1);
    // Creative player does not exempt the machine from debit/ownership.
    a.survival.mode=GameMode::Creative;
    pulse(&mut a,p2,4);assert_eq!(count(&a,p2),0);assert_eq!(a.carts.records().len(),2);off(&mut a,p2);
    pulse(&mut a,p3,4);assert_eq!(count(&a,p3),0);assert_eq!(a.drops.iter().filter(|d|d.stack==other).count(),1);off(&mut a,p3);
    a.survival.mode=GameMode::Survival;
    let rows=a.carts.records().collect::<Vec<_>>();
    assert_ne!(rows[0].id,rows[1].id);let key=|id|Key::new(Dimension::Overworld,Kind::Cart,id);
    for row in &rows{assert_eq!(a.vehicle_name_session.as_ref().unwrap().ledger.name(key(row.id)),named.name);}
    assert!(a.save_game(),"{}",a.error_message);let envelope=std::fs::read(&entry.save_path).unwrap();assert!(envelope.starts_with(b"TVN1"));drop(a);
    let mut ordinary=App::build(AudioEngine::silent_for_test);
    assert!(ordinary.load_save_in_preview_scope(&entry.save_path,None).is_err());drop(ordinary);
    let mut a=open();assert_eq!(a.carts.records().collect::<Vec<_>>(),rows);
    for row in &rows{assert_eq!(a.vehicle_name_session.as_ref().unwrap().ledger.name(key(row.id)),named.name);}
    let down=Vec3::new(0.,-1.,0.);
    for row in &rows{a.break_cooldown=0.;assert!(a.attack_cart(row.pos+Vec3::new(0.,2.,0.),down));}
    assert!(a.carts.carts().is_empty());assert_eq!(a.drops.iter().filter(|d|d.stack==named).count(),2);
    let original_drops=a.drops.clone();let missing=a.drops.iter().position(|d|d.stack==named).unwrap();a.drops.remove(missing);
    assert!(!a.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),envelope);a.drops=original_drops;
    assert!(a.save_game(),"{}",a.error_message);let final_bytes=std::fs::read(&entry.save_path).unwrap();assert!(final_bytes.starts_with(b"DVXL"));drop(a);
    let a=open();assert!(a.carts.carts().is_empty());assert_eq!(a.drops.iter().filter(|d|d.stack==named).count(),2);
    assert_eq!(a.drops.iter().filter(|d|d.stack==other).count(),1);assert_eq!(count(&a,p1),1);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),final_bytes);
    assert_eq!(std::fs::read(entry.save_path.with_extension("vehicle-names-original.dvxl.bak")).unwrap(),pending);
    println!("MINECART_NAMED_MACHINE_OK equal_names=2 distinct_ids=2 occupied_refused=1 creative_debit=1 fallback_named=1 pending_reopen=1 recovered_drops=2 loss_refused=1 legacy_empty=1 normal_refused=1 final_reopen=1");
}
