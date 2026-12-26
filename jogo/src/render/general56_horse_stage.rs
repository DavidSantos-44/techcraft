//! One ordinary disposable field for the newly implemented horse and hay
//! interactions. No game assets are copied, no QA marker in the world.
use super::*;
use crate::{block::{AIR,STONE,GRASS,OAK_FENCE,gate_block,CAMPFIRE_LIT,COMPOSTER,CRAFTING_TABLE},
    generation::{find_dry_spawn,terrain_height},horse::HorseRecord,
    horse_breeding::{Archive,Record,Life,Phenotype,Attributes},native_world_clock::{self,Clock},
    shell::create_world_entry,save::{PlayerSave,SaveExtras},item::{ITEM_GOLDEN_CARROT,ITEM_WHEAT,ITEM_IRON_HOE}};
use std::io::Write;

pub fn prepare_general56_horse_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("nova raiz absoluta obrigatoria".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;
    let seed=199;let(x,_,z)=find_dry_spawn(seed).ok_or("spawn seco")?;
    let mut w=World::new(seed);w.generate_area(ChunkPos::from_world(x,z),3);
    let mut high=0;for dx in -17..=17{for dz in -11..=11{high=high.max(terrain_height(seed,x+dx,z+dz));}}
    let floor=high+2;if floor+36>=crate::chunk::WORLD_HEIGHT{return Err("altura do campo".into());}
    let at=|dx,y,dz|IVec3::new(x+dx,floor+y,z+dz);
    let pos=|dx:f32,dz:f32|Vec3::new(x as f32+dx,(floor+1)as f32,z as f32+dz);
    let mut touched=std::collections::BTreeSet::new();
    // Stable real ground, collision and support; fence on platform edge.
    for dx in -17..=17{for dz in -11..=11{
        let p=at(dx,0,dz);touched.insert(ChunkPos::from_world(p.x,p.z));
        for y in -2..=16{w.set_block_quiet(at(dx,y,dz),if y<0{STONE}else if y==0{GRASS}else{AIR});}
        if dx.abs()==17||dz.abs()==11{w.set_block_quiet(at(dx,1,dz),OAK_FENCE);}
    }}
    // Two accessible pens along the north edge. Adults are six blocks
    // apart; the foal is isolated so its growth is easy to observe.
    for (lo,hi,gate) in [(-16,-2,-9),(2,16,9)]{
        for dx in lo..=hi{for dz in -10..=-1{
            if dx==lo||dx==hi||dz==-10||dz==-1{
                w.set_block_quiet(at(dx,1,dz),if dx==gate&&dz==-1{gate_block(false,0)}else{OAK_FENCE});
            }
        }}
    }
    // Two distinct supports and campfires at identical heights. The
    // crafting table and composter sit in the central walkway.
    w.set_block_quiet(at(11,1,2),STONE);w.set_block_quiet(at(11,2,2),CAMPFIRE_LIT);
    w.set_block_quiet(at(14,1,2),crate::hay_native::block(1));w.set_block_quiet(at(14,2,2),CAMPFIRE_LIT);
    w.set_block_quiet(at(3,1,2),CRAFTING_TABLE);let comp=at(6,1,2);w.set_block_quiet(comp,COMPOSTER);
    for p in touched{w.relight_chunk(p);}
    let horse=|id,dx,dz,health,tamed,saddled|HorseRecord{id,pos:pos(dx,dz),yaw:0.,temper:if tamed{100}else{3},tamed,saddled,health,armor:None};
    let rows=[horse(61,-13.5,-5.5,24.,true,false),horse(63,-7.5,-5.5,26.,true,false),
        horse(65,9.5,-5.5,5.,false,false),horse(67,-10.5,6.5,24.,true,true),horse(69,0.5,6.5,24.,true,true)];
    let native=|id,age,color,markings,health,jump_strength,movement_speed|Record{
        id,life:Life{age,love:0},phenotype:Phenotype{color,markings},attributes:Attributes{health,jump_strength,movement_speed}};
    let archive=Archive{records:vec![
        native(61,0,0,0,24.,0.65,0.18),native(63,0,4,2,26.,0.70,0.20),
        native(65,-5000,6,3,24.,0.65,0.18),native(67,0,2,1,24.,0.45,0.13),native(69,0,5,4,24.,0.95,0.32)],phase:0.};
    if !w.set_horse_records(&rows)||!w.set_horse_life_archive(Some(archive.clone())){return Err("estado nativo de cavalos".into());}
    assert!(native_world_clock::prepare_ordinary_preview(&mut w,Clock::fresh()));
    let items=ItemRegistry::new();let mut sv=SurvivalState::new();sv.mode=GameMode::Survival;
    for(slot,id,count)in [(0,ITEM_GOLDEN_CARROT,2),(1,crate::hay_native::ITEM,8),(2,ITEM_WHEAT,18),(3,ITEM_IRON_HOE,1)]{
        sv.inventory.slots[slot]=Some(ItemStack::new(&items,id,count));
    }
    let feet=pos(0.5,2.5);
    let entry=create_world_entry(&root.join("mundos"),"Cavalos e feno",seed,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let player=PlayerSave::new(feet,0.,0.,feet,sv);
    let (f,c,t,e,a)=(std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let raw=save::game_to_bytes_extras(&w,Some(&player),&extras);
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&entry.save_path).map_err(|e|e.to_string())?;
    f.write_all(&raw).and_then(|_|f.sync_all()).map_err(|e|e.to_string())?;
    let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(loaded.world.horse_life_archive(),Some(&archive));assert_eq!(loaded.world.horse_records(),&rows);
    assert_eq!(loaded.world.get_block(comp),COMPOSTER);assert_eq!(loaded.world.get_block(at(14,1,2)),crate::hay_native::block(1));
    assert_eq!(loaded.player.unwrap().survival.inventory.count_item(crate::hay_native::ITEM),8);
    let mut guide=String::new();
    for(label,dx,dz)in[("Casal, portao esquerda",-9,-1),("Potro, portao direita",9,-1),("Cavalo lento",-10,6),("Cavalo rapido",0,6),("Bancada",3,2),("Composteira",6,2),("Fogueiras",11,2)]{
        guide.push_str(&format!("{label}: x={} y={} z={}\n",x+dx,floor+1,z+dz));
    }
    std::fs::write(root.join("COORDENADAS.txt"),guide).map_err(|e|e.to_string())?;
    println!("GENERAL56_STAGE_OK worlds=1 ordinary=1 native_horses=5 hay=8 craft=1 composter=1 two_fires=1 save_reopen=1");
    Ok(())
}

/// Executed only against a disposable copied package whose marker is
/// deliberately created by the workflow. This is the real ordinary App load.
pub fn general56_horse_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch")?;
    if std::fs::read(root.join("qa-general56-open-proof.txt")).ok().as_deref()!=Some(b"TECHCRAFT GENERAL56 DISPOSABLE 1\n"){
        return Err("disposable marker required".into());
    }
    let worlds=crate::shell::list_worlds(&root.join("mundos"));
    if worlds.len()!=1||worlds[0].name!="Cavalos e feno"{return Err("unexpected world".into());}
    let entry=worlds[0].clone();
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g56-audio.cfg"))));
        a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;
        a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;Ok(a)
    };
    let mut a=open()?;
    for(id,age)in[(61,0),(63,0),(65,-5000),(67,0),(69,0)]{
        assert_eq!(a.horses.native_record(id).unwrap().life.age,age);
    }
    let p=a.horses.records().iter().find(|m|m.id==65).unwrap().pos;
    a.player=Player::new(p+Vec3::new(-3.,0.,0.));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=-0.4;
    assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(65));
    a.survival.inventory.set_selected(1);a.use_right(true);
    assert_eq!(a.horses.native_record(65).unwrap().life.age,-1400);assert_eq!(a.survival.inventory.count_item(crate::hay_native::ITEM),7);
    // Actual ray click at native composter, not the World method alone.
    let comp=IVec3::new((p.x-3.5).floor()as i32,p.y as i32,(p.z+8.0).floor()as i32);
    assert_eq!(a.world.get_block(comp),COMPOSTER);
    let center=Vec3::new(comp.x as f32+0.5,comp.y as f32+0.5,comp.z as f32+0.5);
    a.player=Player::new(center+Vec3::new(0.,-0.5,3.));let d=center-a.player.eye();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    a.use_right(true);
    assert_eq!(a.survival.inventory.count_item(crate::hay_native::ITEM),6);
    assert_eq!(a.world.common_composter_state(comp).unwrap().level(),1);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let b=open()?;
    assert_eq!(b.horses.native_record(65).unwrap().life.age,-1400);
    assert_eq!(b.world.common_composter_state(comp).unwrap().level(),1);
    assert_eq!(b.survival.inventory.count_item(crate::hay_native::ITEM),6);
    println!("GENERAL56_OPEN_OK actual_stage=1 hay_feed=1 composter_click=1 cold_reopen=1");
    Ok(())
}
