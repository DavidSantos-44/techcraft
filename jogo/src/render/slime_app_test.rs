use super::*;
use crate::slime;
use std::path::PathBuf;
struct Scratch(PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn arena()->App{
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(901);a.base_seed=901;a.screen=ShellScreen::Playing;a.eco=None;a.survival=SurvivalState::new();
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    for x in 1..=15{for z in 1..=15{a.world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=157{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    a
}
fn aim(a:&mut App,target:Vec3){
    a.player=Player::new(Vec3::new(target.x,target.y, target.z+2.4));
    let d=target+Vec3::new(0.,0.4,0.)-a.player.eye();
    a.player.yaw=0.;a.player.pitch=d.y.atan2(-d.z);a.attack_cooldown=0.;
}
#[test]
fn slime_split_real_melee_and_save(){
    let mut a=arena();let parent=Vec3::new(7.5,150.,7.5);
    let mut s=Mob::new_slime(MobKind::Slime,parent,10001,4).unwrap();
    s.health=1.;a.mobs.push(s);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_IRON_SWORD,1));
    aim(&mut a,parent);
    assert!(a.attack_tick());
    assert!((2..=4).contains(&a.mobs.len()));assert!(a.mobs.iter().all(|m|m.kind==MobKind::Slime&&m.slime_size()==Some(2)&&m.health==4.));
    for (i,m) in a.mobs.iter().enumerate(){assert_eq!(m.pos,slime::child_position(parent,4,i as u8));}
    assert!(a.drops.iter().all(|d|d.stack.item!=crate::item::ITEM_SLIME_BALL));
    assert_eq!(a.orbs.iter().map(|o|o.amount).sum::<u32>(),4);
    let rows=slime::snapshot(&a.mobs);
    let dir=std::env::temp_dir().join(format!("tc-slime-app-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();let _clean=Scratch(dir.clone());let path=dir.join("mundo.dvxl");
    a.current_world=Some(WorldEntry{name:"QA slimes".into(),slug:"qa-slimes".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(a.save_game(),"{}",a.error_message);
    let bytes=std::fs::read(&path).unwrap();assert_eq!(crate::save::save_version_of(&bytes),Some(100));
    let mut b=App::build(AudioEngine::silent_for_test);b.load_save_in_preview_scope(&path,None).unwrap();b.eco=None;
    assert_eq!(slime::snapshot(&b.mobs),rows);
    #[cfg(feature="experimental-jukebox-loot")]
    {
        let shot=Projectile::new(ProjectileKind::PlayerArrow,parent,Vec3::new(2.,0.,0.),20.).with_origin(crate::endgame::ProjectileOrigin::Player);
        let medium=b.mobs.iter().position(|m|m.kind==MobKind::Slime&&m.slime_size()==Some(2)).unwrap();
        b.hit_causal_arrow_mob(medium,20.,&shot,None);
        let tiny:Vec<_>=b.mobs.iter().filter(|m|m.slime_size()==Some(1)).map(|m|m.id).collect();
        assert!((2..=4).contains(&tiny.len()));
        let i=b.mobs.iter().position(|m|m.id==tiny[0]).unwrap();
        let n=b.mobs.len();b.hit_causal_arrow_mob(i,20.,&shot,None);assert_eq!(b.mobs.len(),n-1);
        assert!(b.mobs.iter().all(|m|m.id!=tiny[0]));
        assert!(b.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_SLIME_BALL).map(|d|u32::from(d.stack.count)).sum::<u32>()<=2);
    }
    println!("SLIME_APP_OK melee=1 size_split=1 child_positions=1 save=100 reopens=1");
}
#[test]
fn slime_jump_and_contact_small_vs_magma(){
    let a=arena();let world=&a.world;let p=Vec3::new(7.5,150.,7.5);
    let mut heights=[0.0f32;2];
    for (index,kind) in [MobKind::Slime,MobKind::MagmaCube].into_iter().enumerate(){
        let mut mobs=vec![Mob::new_slime(kind,p,10003+2*index as u64,1).unwrap()];
        let mut damage=0.;
        for _ in 0..12{
            let out=crate::mobs::update_mobs(&mut mobs,world,p,true,1.,0.05);
            damage+=out.player_damage;
            heights[index]=heights[index].max(mobs[0].pos.y-p.y);
        }
        if kind==MobKind::Slime{assert_eq!(damage,0.);}else{assert!(damage>=3.);}
    }
    assert!(heights[1]>heights[0]);println!("SLIME_JUMP_CONTACT_OK tiny_damage=0 magma_damage=1 higher_jump=1");
}
