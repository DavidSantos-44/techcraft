//! Actual App regression of the two supported direct arrow sources.
//! No new damage type registry, game clock, RNG or item metadata.
use super::*;
use crate::{enchant::Enchantment,endgame::ProjectileOrigin,item::{
    ITEM_SHIELD,ITEM_DIAMOND_HELMET,ITEM_DIAMOND_CHESTPLATE,
    ITEM_DIAMOND_LEGGINGS,ITEM_DIAMOND_BOOTS}};
const FEET:Vec3=Vec3::new(8.5,160.,8.5);

fn fixture()->App{
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(910333);a.base_seed=910333;a.eco=None;
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.screen=ShellScreen::Playing;a.grabbed=true;a.keys.clear();a.mobs.clear();
    a.player=Player::new(FEET);a.survival=SurvivalState::new();a
}
fn gear(a:&mut App,protection:u8){
    a.survival=SurvivalState::new();
    for(i,item)in[ITEM_DIAMOND_HELMET,ITEM_DIAMOND_CHESTPLATE,ITEM_DIAMOND_LEGGINGS,ITEM_DIAMOND_BOOTS]
        .into_iter().enumerate(){
        let mut stack=ItemStack::new(&a.items,item,1);
        stack.enchants.set(Enchantment::Protection,protection);
        a.survival.armor[i]=Some(stack);
    }
    a.player=Player::new(FEET);
    a.shield.cancel();a.endgame.projectiles.clear();
}
fn raised(a:&mut App){
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_SHIELD,1));
    a.survival.inventory.selected=0;
    assert!(a.shield.begin_in_hand(&a.survival,crate::shield::ShieldHand::Main));
    for _ in 0..4{a.shield.advance_hands(&a.survival,0.05);}
    assert!(!a.shield.is_blocking_in_hands(&a.survival));
    a.shield.advance_hands(&a.survival,0.05);
    assert!(a.shield.is_blocking_in_hands(&a.survival));
}
fn shoot(a:&mut App,kind:ProjectileKind,source:Vec3,velocity:Vec3,raw:f32){
    let origin=match kind{
        ProjectileKind::SkeletonArrow=>ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:42},
        ProjectileKind::DispenserArrow=>ProjectileOrigin::Dispenser{pos:source.block_pos()},
        _=>panic!("direct arrow fixture"),
    };
    a.endgame.projectiles.push(Projectile::new(kind,source,velocity,raw).with_origin(origin));
    a.tick_projectiles(0.05,true); // swept real contact; no fake damage call
}
fn near(a:f32,b:f32){assert!((a-b).abs()<1e-5,"{a} != {b}");}

#[test]
fn direct_arrow_combat_source_position_and_shield_thresholds(){
    let mut a=fixture();
    for kind in [ProjectileKind::SkeletonArrow,ProjectileKind::DispenserArrow]{
        // Both swept rays hit the left side of the AABB. Reverse motion
        // points opposite actual source hemisphere in each case.
        gear(&mut a,0);raised(&mut a);
        let back=FEET+Vec3::new(-0.45,0.9,0.02);
        let vel=Vec3::new(15.,0.,0.6);
        assert!(crate::shield::is_frontal(a.player.look_dir(),vel*-1.0));
        assert!(!crate::shield::is_frontal(a.player.look_dir(),back-FEET));
        let armor=a.survival.armor;
        let shield=a.held_stack().unwrap();
        shoot(&mut a,kind,back,vel,2.);
        assert!(a.endgame.projectiles.is_empty());
        assert!(a.survival.health<20.);
        assert_eq!(a.held_stack().unwrap(),shield);
        for(i,slot)in a.survival.armor.iter().enumerate(){
            assert_eq!(slot.unwrap().durability,armor[i].unwrap().durability.map(|d|d-1));
        }

        gear(&mut a,0);raised(&mut a);
        let front=FEET+Vec3::new(-0.45,0.9,-0.02);
        let vel=Vec3::new(15.,0.,-0.6);
        assert!(!crate::shield::is_frontal(a.player.look_dir(),vel*-1.0));
        assert!(crate::shield::is_frontal(a.player.look_dir(),front-FEET));
        let armor=a.survival.armor;let shield=a.held_stack().unwrap();
        // Dispenser damage is ceil(speed*0.1), not its constructor field.
        // At this post-drag speed it is exactly 2; skeleton can be fractional.
        let below=if kind==ProjectileKind::DispenserArrow{2.}else{2.99};
        shoot(&mut a,kind,front,vel,below);
        assert_eq!(a.survival.health,20.);assert_eq!(a.survival.armor,armor);
        assert_eq!(a.held_stack().unwrap(),shield);
        assert_eq!(a.endgame.projectiles.len(),1); // shield deflection, not hit damage
        a.endgame.projectiles.clear();
        shoot(&mut a,kind,front,Vec3::new(25.,0.,-1.),3.);
        assert_eq!(a.survival.health,20.);assert_eq!(a.survival.armor,armor);
        assert_eq!(a.held_stack().unwrap().durability,shield.durability.map(|d|d-4));
        assert_eq!(a.endgame.projectiles.len(),1);
        a.endgame.projectiles.clear();
    }
    println!("DIRECT_ARROW_SHIELD_SOURCE_OK sources=2 grazing_front=2 grazing_back=2 threshold3=2 below3_wear0=2 armor_blocked_wear0=4 raise5=2");
}

#[test]
fn direct_arrow_combat_armor_minimum_and_ordinary_reopen(){
    let mut a=fixture();
    for kind in [ProjectileKind::SkeletonArrow,ProjectileKind::DispenserArrow]{
        let raws=if kind==ProjectileKind::DispenserArrow{[1.,2.,3.,4.,5.,7.,8.]}else{[0.25f32,1.,2.5,3.99,4.,7.99,8.]};
        for raw in raws{
            gear(&mut a,1);
            a.survival.effects.apply(EffectKind::Resistance,0,100.);
            let before=a.survival.armor;
            assert_eq!(a.survival.armor_points(&a.items),20);
            assert_eq!(a.survival.armor_toughness(&a.items),8.);
            let armor=(20.-raw/(2.+8./4.)).clamp(20.*0.2,20.);
            let expected=raw*(1.-armor/25.)*(20./25.)*(1.-4./25.);
            let speed=if kind==ProjectileKind::DispenserArrow{raw*10.-5.}else{50.};
            if kind==ProjectileKind::DispenserArrow{
                let post_drag=Vec3::new(0.,-1.,-speed*0.99);
                assert_eq!((post_drag.length()*0.1).ceil(),raw);
            }
            shoot(&mut a,kind,FEET+Vec3::new(0.,0.9,0.45),Vec3::new(0.,0.,-speed),raw);
            assert!(a.endgame.projectiles.is_empty());
            near(20.-a.survival.health,expected);
            let wear=(raw/4.).max(1.) as u16;
            for(i,slot)in a.survival.armor.iter().enumerate(){
                let mut expected=before[i].unwrap();
                expected.durability=expected.durability.map(|d|d-wear);
                assert_eq!(*slot,Some(expected));
            }
            let armor=a.survival.armor;let hp=a.survival.health;
            a.tick_projectiles(0.05,true);
            assert_eq!(a.survival.armor,armor);assert_eq!(a.survival.health,hp);
        }
    }
    let (armor,hp)=(a.survival.armor,a.survival.health);
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-direct-arrow-{}-{nonce}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path=root.join("mundo.dvxl");
    a.current_world=Some(WorldEntry{name:"QA direct arrow".into(),slug:"qa-direct-arrow".into(),
        dir:root.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(a.save_game(),"{}",a.error_message);
    let plain=std::fs::read(&path).unwrap();
    let loaded=save::load_game(&path).unwrap().player.unwrap();
    assert_eq!((loaded.survival.armor,loaded.survival.health),(armor,hp));
    a.load_save_in_preview_scope(&path,None).unwrap();
    assert_eq!((a.survival.armor,a.survival.health),(armor,hp));
    assert_eq!(std::fs::read(&path).unwrap(),plain);
    std::fs::remove_dir_all(root).unwrap();
    // Other source callers still use their old approximation; do not
    // silently change fire, falling or aggregate melee on this proof.
    gear(&mut a,0);let old=a.survival.armor;
    a.survival.damage_reduced(2.,&a.items);
    assert_eq!(a.survival.armor,old);
    println!("DIRECT_ARROW_ARMOR_OK sources=2 raw_cases=14 under4=7 at_least4=7 armor20=1 toughness8=1 protection4=1 resistance1=1 duplicate=0 reopens=1 old_source_unchanged=1");
}
