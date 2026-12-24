use super::*;
use crate::cave_spider;
use std::path::PathBuf;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn arena()->App{
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(904);a.base_seed=904;a.screen=ShellScreen::Playing;a.eco=None;a.survival=SurvivalState::new();
    for x in 1..=15{for z in 1..=15{a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=157{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    a
}
#[test]
fn cave_spider_app_real_attack_poison_and_save(){
    let p=Vec3::new(7.5,150.,7.5);
    for (d,ticks) in [(crate::shell::Difficulty::Easy,0),(crate::shell::Difficulty::Normal,140),(crate::shell::Difficulty::Hard,300)]{
        let mut a=arena();a.settings.difficulty=d;a.player=Player::new(p);
        let m=Mob::new(MobKind::CaveSpider,p,10401);assert_eq!(m.health,12.);assert_eq!(m.def().half_width,0.35);assert_eq!(m.def().height,0.5);
        a.mobs.push(m);
        let out=crate::mobs::update_mobs(&mut a.mobs,&a.world,p,true,0.,0.05);
        assert!(out.player_damage>0.);assert!(out.player_strikes[0].cave_spider_bite);
        let mut blocked=out.clone();blocked.filter_player_strikes(|_|true);a.apply_cave_spider_poison(&blocked,0.);assert!(!a.survival.effects.has(EffectKind::Poison));
        a.apply_cave_spider_poison(&out,out.player_damage);
        assert_eq!(a.survival.effects.iter().find(|e|e.kind==EffectKind::Poison).map_or(0.,|e|e.remaining),ticks as f32/20.);
        if d==crate::shell::Difficulty::Hard{
            let rows=cave_spider::snapshot(&a.mobs);let dir=std::env::temp_dir().join(format!("tc-cave-spider-app-{}",std::process::id()));
            std::fs::create_dir(&dir).unwrap();let _clean=Scratch(dir.clone());let path=dir.join("mundo.dvxl");
            a.current_world=Some(WorldEntry{name:"QA aranha das cavernas".into(),slug:"qa-cave-spider".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
            assert!(a.save_game(),"{}",a.error_message);assert_eq!(crate::save::save_version_of(&std::fs::read(&path).unwrap()),Some(104));
            let mut b=App::build(AudioEngine::silent_for_test);b.load_save_in_preview_scope(&path,None).unwrap();
            assert_eq!(cave_spider::snapshot(&b.mobs),rows);
            assert_eq!(b.survival.effects.iter().find(|e|e.kind==EffectKind::Poison).unwrap().remaining,15.);
        }
    }
    println!("CAVE_SPIDER_APP_OK easy=0 normal=140 hard=300 shield=0 save=104 reopens=1");
}

#[test]
fn cave_spider_climbs_real_wall_without_teleport(){
    let a=arena();let mut world=a.world;let p=Vec3::new(7.5,150.,7.5);
    for z in 4..=10{for y in 150..=155{world.set_block_quiet(IVec3::new(8,y,z),crate::block::STONE);}}
    let mut mobs=vec![Mob::new(MobKind::CaveSpider,p,10403)];let target=Vec3::new(10.5,154.,7.5);
    let mut max_y=p.y;let mut collision_ok=true;
    for _ in 0..90{
        let before=mobs[0].pos;
        crate::mobs::update_mobs(&mut mobs,&world,target,true,0.,0.05);
        let after=mobs[0].pos;
        assert!((after-before).length()<0.8,"step before={before:?} after={after:?} velocity={:?}",mobs[0].vel);
        max_y=max_y.max(after.y);
        if after.y<155.5&&after.x>8.0&&after.x<9.0{collision_ok=false;}
        if max_y>=p.y+3.{break;}
    }
    assert!(max_y>=p.y+3.);assert!(collision_ok);
    let v=cave_spider::clamp_climb(Vec3::new(9.,-20.,-9.));assert_eq!(v,Vec3::new(3.,-3.,-3.));
    println!("CAVE_SPIDER_CLIMB_OK vertical_lift=4 clamp=3 rise_ge3=1 teleport=0");
}
