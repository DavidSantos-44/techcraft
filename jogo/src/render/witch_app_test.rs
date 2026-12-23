use super::*;
use crate::{witch::{self,Drink},endgame::ProjectileOrigin};
use std::path::PathBuf;
struct Scratch(PathBuf);
impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn arena()->App{
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(733);app.base_seed=733;app.screen=ShellScreen::Playing;
    app.survival=SurvivalState::new();app.eco=None;app.settings.difficulty=crate::shell::Difficulty::Normal;
    app.player=Player::new(Vec3::new(12.5,150.,5.5));
    for x in 2..=15{for z in 3..=8{
        app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=154{app.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    app
}
fn ai(app:&mut App){
    let target=witch::Target{pos:app.player.pos,velocity:app.player.vel,health:app.survival.health,effects:app.survival.effects};
    let out=crate::mobs::update_mobs_weather_with_witch_target(&mut app.mobs,&app.world,app.player.pos,true,1.,0.05,false,None,Some(target),|_|{});
    app.play_witch_actions(&out.witch_sounds);
    app.endgame.projectiles.extend(out.projectiles);
}
#[test]
fn witch_uses_existing_potions_and_persists_in_app(){
    let mut app=arena();let id=7101;
    let mut w=Mob::new(MobKind::Witch,Vec3::new(5.5,150.,5.5),id);
    w.witch.attack_left=1;app.mobs.push(w);
    let _=app.audio.drain_test_events();let voices=app.audio.active_voices();
    ai(&mut app);
    assert_eq!(app.audio.drain_test_events(),vec![Sound::WitchThrow]);
    assert_eq!(app.audio.active_voices(),voices);
    assert_eq!(app.endgame.projectiles.len(),1);
    let shot=app.endgame.projectiles[0];
    assert_eq!(shot.origin,ProjectileOrigin::Mob{kind:MobKind::Witch,id});
    assert_eq!(shot.item,Some(witch::splash_item(EffectKind::Poison)));
    for _ in 0..50{if app.endgame.projectiles.is_empty(){break;}app.tick_projectiles(0.05,true);}
    assert!(app.endgame.projectiles.is_empty());assert!(app.survival.effects.has(EffectKind::Poison));
    assert_eq!(app.mobs[0].health,26.);
    app.mobs[0].health=15.;app.mobs[0].witch.drink.begin(Drink::Healing);
    for _ in 0..12{ai(&mut app);}
    let original=app.mobs[0].witch_record().unwrap();assert_eq!(original.runtime.drink.remaining,20);
    let dir=std::env::temp_dir().join(format!("tc-witch-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let _clean=Scratch(dir.clone());
    let path=dir.join("mundo.dvxl");
    app.current_world=Some(WorldEntry{name:"QA bruxa".into(),slug:"qa-bruxa".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(app.save_game(),"{}",app.error_message);
    let bytes=std::fs::read(&path).unwrap();assert_eq!(crate::save::save_version_of(&bytes),Some(95));
    let decoded=crate::save::game_from_bytes(&bytes).unwrap();assert_eq!(decoded.world.witch_records(),&[original]);
    let mut reopened=App::build(AudioEngine::silent_for_test);reopened.load_save_in_preview_scope(&path,None).unwrap();reopened.eco=None;
    assert_eq!(reopened.mobs.iter().find(|m|m.id==id).unwrap().witch_record(),Some(original));
    for _ in 0..21{ai(&mut reopened);}
    assert_eq!(reopened.mobs.iter().find(|m|m.id==id).unwrap().health,19.);
    let m=reopened.mobs.remove(reopened.mobs.iter().position(|m|m.id==id).unwrap());
    let _=reopened.audio.drain_test_events();let before=reopened.audio.active_voices();
    reopened.mob_loot(MobKind::Witch,m.pos,Some(m),true);
    assert_eq!(reopened.audio.drain_test_events(),vec![Sound::WitchDeath]);assert_eq!(reopened.audio.active_voices(),before);
    let redstone:u32=reopened.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_REDSTONE).map(|d|u32::from(d.stack.count)).sum();
    assert!((4..=8).contains(&redstone));assert_eq!(reopened.orbs.iter().map(|o|o.amount).sum::<u32>(),5);
    assert!(reopened.mobs.iter().all(|m|m.kind!=MobKind::Witch));
    println!("WITCH_APP_OK throw=1 poison=1 drink=32 heal=4 save=95 redstone={redstone} xp=5 reopens=1");
}

#[test]
fn witch_walks_around_wall_and_waits_for_sight(){
    let mut app=arena();
    for x in 2..=15{for z in 2..=10{
        app.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=153{app.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    for z in 4..=6{for y in 150..=152{app.world.set_block_quiet(IVec3::new(9,y,z),crate::block::STONE);}}
    let mut w=Mob::new(MobKind::Witch,Vec3::new(6.5,150.,5.5),7113);w.witch.attack_left=1;app.mobs.push(w);
    let _=app.audio.drain_test_events();ai(&mut app);assert!(app.endgame.projectiles.is_empty(),"occluded expiry must not fire");
    let start=app.mobs[0].pos;let mut detour=false;let mut has_thrown=false;
    for _ in 0..240{
        let before=app.mobs[0].pos;
        ai(&mut app);
        let pos=app.mobs[0].pos;
        assert!((pos-before).length()<1.,"never teleport");
        detour|=(pos.z-start.z).abs()>1.2;
        if !app.endgame.projectiles.is_empty(){has_thrown=true;break;}
    }
    assert!(detour&&has_thrown,"detoured={detour} shot={has_thrown} pos={:?}",app.mobs[0].pos);
    for z in 4..=6{for y in 150..=152{assert_eq!(app.world.get_block(IVec3::new(9,y,z)),crate::block::STONE);}}
    println!("WITCH_ROUTE_APP_OK wall=1 detour=1 teleport=0 attack=1");
}
#[test]
fn witch_drink_sound_once_and_cooldown_suppressed(){
    let mut app=arena();let mut w=Mob::new(MobKind::Witch,Vec3::new(5.5,150.,5.5),7117);
    w.health=15.;w.witch.attack_left=1;app.mobs.push(w);
    let _=app.audio.drain_test_events();let voices=app.audio.active_voices();
    ai(&mut app);
    assert_eq!(app.audio.drain_test_events(),vec![Sound::WitchDrink]);
    assert_eq!(app.audio.active_voices(),voices);
    assert!(app.endgame.projectiles.is_empty());
    assert_eq!(app.mobs[0].witch.attack_left,60);assert_eq!(app.mobs[0].witch.drink.active,Some(Drink::Healing));
    for _ in 0..33{ai(&mut app);}
    assert_eq!(app.mobs[0].health,19.);
    assert!(app.endgame.projectiles.is_empty());
    assert!(app.audio.drain_test_events().is_empty());
    println!("WITCH_DRINK_AUDIO_APP_OK drink=1 throw_during=0 cooldown=60 heal=4 voice_fallback=0");
}
