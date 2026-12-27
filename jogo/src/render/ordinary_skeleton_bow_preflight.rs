//! Isolated typed MAINHAND slot prerequisite. NOT an ordinary equipment
//! archive or scheduler; the observed ordinary producer remains legacy.
use super::*;
use crate::{horse::{skeleton_arrow::native_shot,skeleton_equipment::Levels},
    endgame::{ProjectileEvent,ProjectileOrigin},item::ITEM_BOW};

#[derive(Clone,Copy,Debug,PartialEq)]
struct MainhandBow {
    owner:u64,
    stack:ItemStack,
}
impl MainhandBow {
    // Exact source method AbstractSkeleton.populateDefaultEquipmentSlots
    // -> setItemSlot(MAINHAND, BOW). Caller explicitly selects the method;
    // this doesn't assert that a common engine body's finalizeSpawn ran.
    fn selected(mobs:&[Mob],owner:u64,items:&ItemRegistry)->Option<Self>{
        if owner==0||owner&1==0{return None}
        let mut found=mobs.iter().filter(|m|m.id==owner);
        let m=found.next()?;
        if found.next().is_some()||m.kind!=MobKind::Skeleton||m.health<=0.||!m.health.is_finite()
            ||m.trap_rider||m.trap_equipment.is_some(){return None}
        let stack=ItemStack::new(items,ITEM_BOW,1);
        if stack.count!=1||stack.item!=ITEM_BOW||!stack.components.is_empty(){return None}
        Some(Self{owner,stack})
    }
    fn observe_legacy(&self,mobs:&[Mob],shot:&Projectile,items:&ItemRegistry)->bool{
        Self::selected(mobs,self.owner,items)==Some(*self)
            &&shot.kind==ProjectileKind::SkeletonArrow
            &&shot.origin==(ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:self.owner})
            &&shot.trap_arrow.is_none()&&!shot.recoverable
            &&shot.item.is_none()&&shot.arrow_effect.is_none()&&shot.arrow_pickup.is_none()
            &&!shot.creative_owner
    }
    // Scratch projection ONLY: same already-audited native selected shot
    // arithmetic. The ephemeral result carries trap-arrow metadata, so it
    // must never enter the ordinary App archive/projectile vector.
    fn source_preview(&self,mobs:&[Mob],legacy:&Projectile,items:&ItemRegistry,feet:Vec3,
        difficulty:u8,draw:impl FnMut()->f64)->Option<Projectile>{
        if !self.observe_legacy(mobs,legacy,items){return None}
        native_shot(self.owner,legacy.pos,feet,1.8,1.,difficulty,Levels::default(),draw)
    }
}

#[test]
fn ordinary_skeleton_mainhand_actual_producer_and_scratch_sweep(){
    use crate::{block::{AIR,STONE},chunk::{Chunk,ChunkPos},mobs::update_mobs};
    let mut app=Box::new(App::build(AudioEngine::silent_for_test));
    app.world=World::new(73);
    app.world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let feet=Vec3::new(11.5,230.,8.5);
    app.player=Player::new(feet);
    app.survival.mode=GameMode::Survival;
    app.screen=ShellScreen::Playing;
    for x in 1..15{for z in 1..15{for y in 229..236{
        app.world.set_block_quiet(IVec3::new(x,y,z),if y==229{STONE}else{AIR});
    }}}
    let mut body=Mob::new(MobKind::Skeleton,Vec3::new(4.5,230.,8.5),81);
    body.shoot_cooldown=0.;
    app.mobs=vec![body];
    let slot=MainhandBow::selected(&app.mobs,81,&app.items).unwrap();
    assert_eq!(slot.stack,ItemStack::new(&app.items,ITEM_BOW,1));
    let mut duplicate=app.mobs.clone();duplicate.push(body);
    assert!(MainhandBow::selected(&duplicate,81,&app.items).is_none());
    duplicate=vec![Mob::new(MobKind::Zombie,body.pos,81)];
    assert!(MainhandBow::selected(&duplicate,81,&app.items).is_none());
    duplicate=vec![body];duplicate[0].trap_rider=true;
    assert!(MainhandBow::selected(&duplicate,81,&app.items).is_none());
    duplicate=vec![body];duplicate[0].health=0.;
    assert!(MainhandBow::selected(&duplicate,81,&app.items).is_none());
    assert!(MainhandBow::selected(&app.mobs,83,&app.items).is_none());
    let outcome=update_mobs(&mut app.mobs,&app.world,feet,true,-1.,0.05);
    assert_eq!(outcome.projectiles.len(),1);
    let legacy=outcome.projectiles[0];
    assert!(slot.observe_legacy(&app.mobs,&legacy,&app.items));
    let mut wrong=legacy;wrong.origin=ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:83};
    assert!(slot.source_preview(&app.mobs,&wrong,&app.items,feet,2,||panic!("wrong owner drew RNG")).is_none());
    let inv=app.survival.inventory.clone();
    let mut draws=0;let projected=slot.source_preview(&app.mobs,&legacy,&app.items,feet,2,||{draws+=1;0.5}).unwrap();
    assert_eq!(draws,8);assert_eq!(projected.origin,legacy.origin);
    assert!((projected.vel.length()-32.).abs()<1e-5);
    let meta=projected.trap_arrow.unwrap();assert_eq!(meta.power,0);assert_eq!(meta.punch,0);assert!(!meta.flame);
    assert!((meta.base-2.57425).abs()<1e-9);
    assert_ne!(projected.vel,legacy.vel);
    assert_eq!(legacy.damage,4.);assert_ne!(projected.damage,legacy.damage);
    assert!(app.endgame.projectiles.is_empty());
    assert_eq!(slot,MainhandBow::selected(&app.mobs,81,&app.items).unwrap());
    assert_eq!(app.survival.inventory.slots,inv.slots);
    // Both real collision paths use the same resident wall; the source
    // projection stays a local value, not an inserted ordinary arrow.
    for z in 6..11{for y in 230..236{app.world.set_block_quiet(IVec3::new(8,y,z),STONE);}}
    for p in [legacy,projected]{
        let mut trial=p;let mut hit=false;
        for _ in 0..20{
            let event=crate::endgame::step_projectile(&mut trial,&app.world,feet,true,0.05);
            if event==ProjectileEvent::HitBlock{hit=true;break}
            assert_eq!(event,ProjectileEvent::Flying);
        }
        assert!(hit,"actual sweep missed resident wall");
    }
    // Legacy shot alone goes into actual App; no native metadata attached,
    // no selected gear transferred and no ammo/debit on player's inventory.
    app.endgame.projectiles.push(legacy);
    let hp=app.survival.health;
    for _ in 0..20{app.tick_projectiles(0.05,true);}
    assert_eq!(app.survival.health,hp);
    assert!(app.endgame.projectiles.iter().all(|p|p.trap_arrow.is_none()));
    assert_eq!(app.survival.inventory.slots,inv.slots);
    assert!(app.mobs.iter().all(|m|!m.trap_rider&&m.trap_equipment.is_none()));
    println!("ORDINARY_SKELETON_BOW_PREFLIGHT_OK actual_body=1 actual_legacy_shot=1 owner=81 mainhand_bow=1 native_preview_draws=8 native_preview_wall=1 legacy_wall=1 no_native_insertion=1 no_debit=1");
}
