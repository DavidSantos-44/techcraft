use super::*;
use crate::{
    endgame::{ProjectileOrigin,ProjectileKind},
    item::{ITEM_GUNPOWDER,ItemId},
    jukebox::{disc_id,disc_name},
    vanilla_data::{VanillaData,load_from_path},
};
use std::path::PathBuf;
struct Scratch(PathBuf);
impl Scratch{
    fn new()->Self{
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
        let n=NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        let dir=std::env::temp_dir().join(format!("tc-causal-app-{}-{n}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();Self(dir)
    }
    fn file(&self,rel:&str,body:&str){
        let p=self.0.join(rel);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,body).unwrap();
    }
    fn data(&self)->VanillaData{
        // Synthetic project fixture, explicitly not the Mojang loot table.
        self.file("data/minecraft/tags/entity_type/qa_sources.json",r#"{"values":["minecraft:skeleton"]}"#);
        self.file("data/minecraft/tags/item/qa_discs.json",r#"{"values":["minecraft:music_disc_cat"]}"#);
        self.file("data/minecraft/loot_table/entities/creeper.json",r##"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:gunpowder"}]},
            {"rolls":1,"conditions":[{"condition":"minecraft:damage_source_properties","predicate":{"source_entity":{"type":"#minecraft:qa_sources"},"direct_entity":{"type":"minecraft:arrow"}}}],"entries":[{"type":"minecraft:tag","expand":true,"name":"minecraft:qa_discs"}]}]}"##);
        let data=load_from_path(&self.0).unwrap();
        assert!(data.mob_loot(MobKind::Creeper).is_some());data
    }
}
impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}

fn arena()->App{arena_for_seed(733)}
fn arena_for_seed(seed:u64)->App{
    let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(seed);app.base_seed=seed;
    app.screen=ShellScreen::Playing;app.survival=SurvivalState::new();app.eco=None;
    app.settings.difficulty=crate::shell::Difficulty::Normal;
    app.player=Player::new(Vec3::new(14.5,150.,5.5));
    for x in 2..=15{for z in 3..=8{
        app.world.set_block_quiet(IVec3::new(x,149,z),STONE);
        for y in 150..=153{app.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    app
}
fn creeper(x:f32,id:u64)->Mob{
    let mut m=Mob::new(MobKind::Creeper,Vec3::new(x,150.,5.5),id);m.id=id;m.health=1.;m
}
fn count(app:&App,item:ItemId)->u32{app.drops.iter().filter(|d|d.stack.item==item).map(|d|u32::from(d.stack.count)).sum()}
fn discs(app:&App)->usize{app.drops.iter().filter(|d|disc_name(d.stack.item).is_some()).count()}

#[test]
fn jukebox_causal_app_saved_skeleton_flight_drops_once_no_xp(){
    let scratch=Scratch::new();let data=scratch.data();let mut app=arena();
    let owner=ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:7001};
    let mut source=Mob::new(MobKind::Skeleton,Vec3::new(4.5,150.,5.5),7001);
    source.id=7001;let health=source.health;app.mobs.push(source);
    app.mobs.push(creeper(10.5,7002));
    app.endgame.projectiles.push(Projectile::new(ProjectileKind::SkeletonArrow,Vec3::new(4.5,150.9,5.5),Vec3::new(50.,0.,0.),4.).with_origin(owner));
    app.tick_projectiles_with_loot(0.05,true,Some(&data));
    assert_eq!(app.mobs[0].health,health);assert_eq!(app.endgame.projectiles.len(),1);
    let mid=app.endgame.projectiles[0];assert!(mid.age>0.);assert_eq!(mid.origin,owner);
    assert_eq!(discs(&app),0);
    let dir=scratch.0.join("world");std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA flecha causal".into(),slug:"qa-flecha-causal".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    app.current_world=Some(entry.clone());assert!(app.save_game(),"{}",app.error_message);
    assert_eq!(crate::save::save_version_of(&std::fs::read(&path).unwrap()),Some(78));

    // Reference continuation, same target and owner gone after shot.
    app.mobs.retain(|m|m.id!=7001);
    let trace=|world:&World,mobs:&[Mob],player:Vec3,mut shot:Projectile|{
        for _ in 0..8{
            match crate::endgame::step_projectile_skeleton_targets(&mut shot,world,player,true,mobs,0.05){
                ProjectileEvent::Flying=>{},
                ProjectileEvent::HitMob(i)=>{assert_eq!(mobs[i].id,7002);return shot.pos;},
                other=>panic!("unexpected causal impact {other:?}"),
            }
        }
        panic!("expected impact");
    };
    let expected_impact=trace(&app.world,&app.mobs,app.player.pos,mid);
    for _ in 0..8{if app.endgame.projectiles.is_empty(){break;}app.tick_projectiles_with_loot(0.05,true,Some(&data));}
    assert!(app.endgame.projectiles.is_empty());assert_eq!(discs(&app),1);
    let expected=app.drops.iter().find(|d|disc_name(d.stack.item).is_some()).unwrap().pos;
    assert!(app.orbs.is_empty());

    let mut loaded=App::build(AudioEngine::silent_for_test);loaded.load_save_in_preview_scope(&path,None).unwrap();loaded.eco=None;
    assert_eq!(loaded.endgame.projectiles.as_slice(),&[mid]);
    // Ordinary mobs are not included in the v78 file; restore only the
    // exact synthetic victim, not the shooter. Ownership comes from v78.
    loaded.mobs.clear();loaded.mobs.push(creeper(10.5,7002));
    assert_eq!(trace(&loaded.world,&loaded.mobs,loaded.player.pos,loaded.endgame.projectiles[0]),expected_impact);
    for _ in 0..8{if loaded.endgame.projectiles.is_empty(){break;}loaded.tick_projectiles_with_loot(0.05,true,Some(&data));}
    assert!(loaded.endgame.projectiles.is_empty());assert!(loaded.mobs.is_empty());
    assert_eq!(loaded.survival.health,20.);assert_eq!(discs(&loaded),1);assert_eq!(count(&loaded,disc_id("cat").unwrap()),1);
    assert_eq!(count(&loaded,ITEM_GUNPOWDER),1);assert!(loaded.orbs.is_empty());
    assert_eq!(loaded.drops.iter().find(|d|disc_name(d.stack.item).is_some()).unwrap().pos,expected);
    loaded.current_world=Some(entry.clone());assert!(loaded.save_game(),"{}",loaded.error_message);
    assert_ne!(crate::save::save_version_of(&std::fs::read(&path).unwrap()),Some(78));
    loaded.load_save_in_preview_scope(&path,None).unwrap();loaded.eco=None;
    for _ in 0..3{loaded.tick_projectiles_with_loot(0.05,true,Some(&data));}
    assert_eq!(discs(&loaded),1);assert_eq!(count(&loaded,ITEM_GUNPOWDER),1);assert!(loaded.orbs.is_empty());
    println!("JUKEBOX_CAUSAL_APP_OK owner_excluded=1 absent_owner=1 v78=1 reopens=2 disc=1 gunpowder=1 xp=0 exact_impact=1 duplicate=0 fixture_only=1");
}

#[test]
fn jukebox_causal_app_negative_origins_and_missing_data(){
    let scratch=Scratch::new();let data=scratch.data();
    for (kind,origin,with_data,player_xp) in [
        (ProjectileKind::PlayerArrow,ProjectileOrigin::Player,true,true),
        (ProjectileKind::PlayerArrow,ProjectileOrigin::Unknown,true,false),
        (ProjectileKind::DispenserArrow,ProjectileOrigin::Dispenser{pos:IVec3::new(4,150,5)},true,false),
        (ProjectileKind::SkeletonArrow,ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:7001},false,false),
    ]{
        let mut app=arena();app.mobs.push(creeper(7.5,7002));
        app.endgame.projectiles.push(Projectile::new(kind,Vec3::new(4.5,150.9,5.5),Vec3::new(100.,0.,0.),4.).with_origin(origin));
        app.tick_projectiles_with_loot(0.05,true,with_data.then_some(&data));
        assert!(app.endgame.projectiles.is_empty(),"{kind:?}");assert!(app.mobs.is_empty(),"{kind:?}");
        assert_eq!(discs(&app),0);assert_eq!(!app.orbs.is_empty(),player_xp);
    }
    println!("JUKEBOX_CAUSAL_APP_CONTROLS_OK player=1 unknown=1 dispenser=1 missing_data=1 discs=0 xp_player_only=1");
}

#[test]
fn jukebox_barrel_causal_app_reopens_v78_to_v67_native_v77(){
    use crate::{barrel::{QA_SEED,Facing,mark_arena,qa_scope},item::{ITEM_DIAMOND,ItemName}};
    let scratch=Scratch::new();let data=scratch.data();
    let mut app=arena_for_seed(QA_SEED);mark_arena(&mut app.world);
    let pos=IVec3::new(13,150,7);
    app.world.set_block_quiet(pos,Facing(1).id());
    app.world.set_block_quiet(pos+IVec3::new(0,1,0),STONE);
    let mut diamonds=ItemStack::new(&app.items,ITEM_DIAMOND,3);
    diamonds.name=ItemName::new("Reserva QA");
    app.open_chest(pos);assert_eq!(app.chest_open,Some(pos));
    app.chests.entry(pos).or_default().slots[0]=Some(diamonds);
    app.close_ui();
    let owner=ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:7001};
    app.mobs.push(creeper(10.5,7002));
    app.endgame.projectiles.push(Projectile::new(ProjectileKind::SkeletonArrow,Vec3::new(4.5,150.9,5.5),Vec3::new(50.,0.,0.),4.).with_origin(owner));
    app.tick_projectiles_with_loot(0.05,true,Some(&data));
    let mid=app.endgame.projectiles[0];assert_eq!(mid.origin,owner);
    let dir=scratch.0.join("world");std::fs::create_dir(&dir).unwrap();
    let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA barril e flecha causal".into(),slug:"qa-barril-causal".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    app.current_world=Some(entry.clone());assert!(app.save_game(),"{}",app.error_message);
    let bytes=std::fs::read(&path).unwrap();
    assert_eq!(crate::save::save_version_of(&bytes),Some(78));
    let (base,_)=crate::projectile_archive::split_game(&bytes).unwrap();
    assert_eq!(crate::save::save_version_of(&base),Some(77));

    let mut loaded=App::build(AudioEngine::silent_for_test);
    loaded.current_world=Some(entry.clone());
    loaded.load_save_in_preview_scope(&path,None).unwrap();loaded.eco=None;
    assert!(qa_scope(&loaded.world));assert_eq!(loaded.endgame.projectiles.as_slice(),&[mid]);
    assert_eq!(loaded.chests[&pos].slots[0],Some(diamonds));
    loaded.open_chest(pos);assert_eq!(loaded.chest_open,Some(pos));loaded.close_ui();
    loaded.mobs.clear();loaded.mobs.push(creeper(10.5,7002));
    for _ in 0..8{
        if loaded.endgame.projectiles.is_empty(){break;}
        loaded.tick_projectiles_with_loot(0.05,true,Some(&data));
    }
    assert!(loaded.endgame.projectiles.is_empty()&&loaded.mobs.is_empty());
    assert_eq!(count(&loaded,disc_id("cat").unwrap()),1);
    assert_eq!(count(&loaded,ITEM_GUNPOWDER),1);assert!(loaded.orbs.is_empty());
    assert_eq!(loaded.chests[&pos].slots[0],Some(diamonds));
    loaded.current_world=Some(entry);assert!(loaded.save_game(),"{}",loaded.error_message);
    let bytes=std::fs::read(&path).unwrap();
    assert_eq!(crate::save::save_version_of(&bytes),Some(67));
    let split=crate::jukebox_archive::split_game(&bytes).unwrap();
    assert_eq!(crate::save::save_version_of(split.base.as_ref()),Some(77));
    loaded.load_save_in_preview_scope(&path,None).unwrap();loaded.eco=None;
    for _ in 0..3{loaded.tick_projectiles_with_loot(0.05,true,Some(&data));}
    assert!(qa_scope(&loaded.world));assert_eq!(loaded.world.get_block(pos),Facing(1).id());
    assert_eq!(loaded.chests[&pos].slots[0],Some(diamonds));
    assert_eq!(discs(&loaded),1);assert_eq!(count(&loaded,ITEM_GUNPOWDER),1);assert!(loaded.orbs.is_empty());
    println!("JUKEBOX_BARREL_CAUSAL_APP_OK flight=78 native=77 disc=67 reopens=2 covered=1 named=1 xp=0 duplicate=0 fixture_only=1");
}
