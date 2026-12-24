#![cfg(feature="qa-camaras")]
use jogo_voxel::{
    block::STONE,camara_desafio::PRESSAGIO,cerco::{Estado,Evento},
    chunk::{Chunk,ChunkPos},item::{ItemRegistry,ItemStack,ITEM_BUCKET,ITEM_GLASS_BOTTLE,ITEM_MILK_BUCKET,ITEM_STONE},
    math::{IVec3,Vec3},milk::BucketUse,mobs::{Mob,MobKind},
    omen_qa::{Omen,Phase,Expired,BAD_TICKS,RAID_TICKS,TRIAL_TICKS_PER_LEVEL},
    shell::Difficulty,survival::SurvivalState,village::{Profession,VillagerData,village_center},
    world::World,
};
fn center()->IVec3{village_center(1000,(0,0)).unwrap()}
fn eye(dx:f32)->Vec3{let c=center();Vec3::new(c.x as f32+0.5+dx,c.y as f32+1.,c.z as f32+0.5)}
fn resident_village()->(World,Vec<Mob>){
    let mut w=World::new(1000);let c=center();let cp=ChunkPos::from_world(c.x,c.z);
    let mut chunks=vec![];
    for x in -2..=2{for z in -2..=2{
        let mut ch=Chunk::new(cp.offset(x,z));
        for a in 0..16{for b in 0..16{ch.set(a,c.y,b,STONE);}}
        ch.edited=true;chunks.push(ch);
    }}
    w.insert_chunks_batch(chunks);
    let mut m=Mob::new(MobKind::Villager,eye(1.),781);
    m.villager=Some(VillagerData::new(Some(Profession::Farmer),c,c,c,c));
    (w,vec![m])
}

#[test]
fn omen_qa_bottle_death_and_expiry_origin() {
    let r=ItemRegistry::new();
    assert_eq!(r.max_stack(PRESSAGIO),64);
    let (w,mut mobs)=resident_village();
    let mut raid=Estado::default();let mut o=Omen::default();
    let mut captain=Mob::new(MobKind::Pillager,eye(4.),99);
    captain.cerco.capitao=true;
    assert!(o.captain_bottle_level_one(&captain,&raid,&r).is_none());
    captain.health=0.;
    captain.cerco.onda=true;
    assert!(o.captain_bottle_level_one(&captain,&raid,&r).is_none());
    captain.cerco.onda=false;
    let bottle=o.captain_bottle_level_one(&captain,&raid,&r).unwrap();
    assert_eq!(bottle.item,PRESSAGIO);
    assert_eq!(o.phase(),Phase::None);assert_eq!(raid.pressagio,0.);
    assert_eq!(raid.vila(&w,eye(0.),Difficulty::Normal,&mut mobs),Evento::Nada);
    let mut p=SurvivalState::new();
    p.inventory.slots[0]=Some(ItemStack{count:2,..bottle});
    p.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_STONE,4));
    assert!(o.consume_bottle_level_one(&mut p,&r));
    assert_eq!(p.inventory.count_item(PRESSAGIO),1);
    assert_eq!(p.inventory.count_item(ITEM_GLASS_BOTTLE),0);
    assert_eq!(p.inventory.count_item(ITEM_STONE),4);
    assert_eq!(o.phase(),Phase::Bad{level:1,ticks:BAD_TICKS});
    assert!(!o.consume_bottle_level_one(&mut p,&r));
    assert_eq!(p.inventory.count_item(PRESSAGIO),1);
    assert!(!o.try_raid(&raid,&w,eye(80.),Difficulty::Normal,&mobs));
    assert!(!o.try_raid(&raid,&w,eye(0.),Difficulty::Peaceful,&mobs));
    assert!(!o.try_raid(&raid,&w,eye(0.),Difficulty::Normal,&[]));
    let acquired=eye(2.);
    assert!(o.try_raid(&raid,&w,acquired,Difficulty::Normal,&mobs));
    assert_eq!(o.phase(),Phase::Raid{level:1,ticks:RAID_TICKS,origin:acquired,center:center()});
    assert!(!o.try_trial(true));
    for _ in 0..599{assert_eq!(o.tick(),Expired::None);assert!(raid.invasao.is_none());}
    // The player has moved away, but the expiration token retains location.
    assert_eq!(raid.vila(&w,eye(80.),Difficulty::Normal,&mut mobs),Evento::Nada);
    let Expired::Raid(event)=o.tick() else{panic!("600th tick")};
    assert_eq!(event.origin(),acquired);assert_eq!(event.center(),center());assert_eq!(event.level(),1);
    assert_eq!(o.phase(),Phase::None);
    assert_eq!(event.activate(&mut raid,&w,Difficulty::Normal,&mobs),Evento::Comecou);
    assert_eq!(raid.invasao.unwrap().centro,center());
    assert_eq!(raid.invasao.unwrap().total,5);
    assert_eq!(o.tick(),Expired::None);
    // Reuse existing wave code: no additional fake raid engine.
    assert_eq!(raid.vila(&w,eye(0.),Difficulty::Normal,&mut mobs),Evento::Onda(1));
    assert!(mobs.iter().any(|m|m.cerco.onda));
    println!("OMEN_QA_RAID_OK captain_drop=1 direct_bad=0 debit=1 glass=0 invalid_village=3 wait=599 expiry=600 original_anchor=1 existing_wave=1 duplicate=0");
}

#[test]
fn omen_qa_milk_and_shared_trial_clock(){
    let r=ItemRegistry::new();let (w,mobs)=resident_village();let raid=Estado::default();
    let mut p=SurvivalState::new();let mut o=Omen::default();
    p.inventory.slots[0]=Some(ItemStack::new(&r,PRESSAGIO,1));
    assert!(o.consume_bottle_level_one(&mut p,&r));assert!(p.inventory.held().is_none());
    assert!(o.try_raid(&raid,&w,eye(0.),Difficulty::Normal,&mobs));
    for _ in 0..599{assert_eq!(o.tick(),Expired::None);}
    assert_eq!(o.finish_milk(&mut p,&r),BucketUse::Rejected);
    assert!(matches!(o.phase(),Phase::Raid{ticks:1,..}));
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_MILK_BUCKET,1));
    assert_eq!(o.finish_milk(&mut p,&r),BucketUse::Applied);
    assert_eq!(p.inventory.held().unwrap().item,ITEM_BUCKET);
    assert_eq!(o.tick(),Expired::None);assert_eq!(o.phase(),Phase::None);
    assert!(raid.invasao.is_none());
    for level in 1..=5{
        assert!(o.grant_verified_bad(level));
        assert!(!o.try_trial(false));
        assert!(o.try_trial(true));
        assert!(o.trial_active());assert!(!o.try_raid(&raid,&w,eye(0.),Difficulty::Normal,&mobs));
        let n=TRIAL_TICKS_PER_LEVEL*u32::from(level);
        assert_eq!(o.phase(),Phase::Trial{level,ticks:n});
        for _ in 1..n{assert_eq!(o.tick(),Expired::None);}
        assert_eq!(o.tick(),Expired::Trial);assert_eq!(o.phase(),Phase::None);
    }
    assert!(!o.grant_verified_bad(0));assert!(!o.grant_verified_bad(6));
    assert!(o.grant_verified_bad(1));
    for _ in 1..BAD_TICKS{assert_eq!(o.tick(),Expired::None);}
    assert_eq!(o.tick(),Expired::Bad);assert_eq!(o.tick(),Expired::None);
    assert!(o.grant_verified_bad(1));assert!(o.try_trial(true));
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_MILK_BUCKET,1));
    assert_eq!(o.finish_milk(&mut p,&r),BucketUse::Applied);
    assert!(!o.trial_active());
    println!("OMEN_QA_CLOCK_OK bad_ticks=120000 trial_levels=5 trial_total_ticks=270000 raid_milk_tick599=1 rejected_milk=1 trial_milk=1 exclusive=1");
}
