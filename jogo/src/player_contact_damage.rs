//! Shared player hurt-admission candidate for two identified hostile
//! contact sources and the existing Creeper explosion source. The
//! caller owns one transient window across those sources. No ordinary
//! combat loop, piercing, projectile deflection, contact knockback or
//! status-effect ownership is silently migrated here.
use crate::{creeper_game_damage::{self as damage,Receipt},damage_window::DamageWindow,
    item::ItemRegistry,math::Vec3,shell::Difficulty,shield::{ShieldBlock,ShieldUse},survival::SurvivalState};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum ContactKind{
    /// The actual causing living entity is non-player.
    HostileLivingMelee,
    /// Actual causing living entity is non-player, no piercing.
    HostileLivingArrowNonPiercing,
}
#[derive(Clone,Copy,Debug)]
pub(crate) struct Contact{
    pub kind:ContactKind,
    pub raw_hp:f32,
    pub source_pos:Vec3,
}
pub(crate) struct StagedContact{
    pub player:SurvivalState,
    pub shield:ShieldUse,
    pub window:DamageWindow,
    pub receipt:Receipt,
    pub block:ShieldBlock,
    pub source:ContactKind,
}
/// Stage actual shield/equipment/HP/absorption on copies. Source
/// mob_attack/arrow scale with difficulty only when caused by a living
/// non-player; the typed variants keep player/dispenser/unknown and
/// piercing arrows out. Contact motion/effects belong to the caller.
pub(crate) fn stage_contact(original:&SurvivalState,held:ShieldUse,window:DamageWindow,
    items:&ItemRegistry,difficulty:Difficulty,yaw:f32,feet:Vec3,contact:Contact,
    draw:impl FnMut()->Option<f32>)->Option<StagedContact>{
    if original.is_dead()||original.mode.is_creative(){return None;}
    let mut player=original.clone();let mut shield=held;let mut window=window;
    let scaled=damage::scaled_player_hp(contact.raw_hp,difficulty)?;
    let block=shield.block_game_frontal_in_hands(&mut player,yaw,feet,contact.source_pos,scaled,draw)?;
    let receipt=damage::admit_player_contact(contact.raw_hp,&mut player,items,&mut window,difficulty,matches!(block,ShieldBlock::Blocked{..}))?;
    Some(StagedContact{player,shield,window,receipt,block,source:contact.kind})
}

#[test]
fn player_shared_contact_damage_melee_arrow_explosion_same_actual_window(){
    use crate::{creeper_game_effect::{Receipt as Geometry,Coverage},damage_window::Admission};
    let items=ItemRegistry::new();let player=SurvivalState::new();let feet=Vec3::ZERO;let held=ShieldUse::default();
    let contact=|kind,raw_hp|Contact{kind,raw_hp,source_pos:Vec3::new(0.,0.,-3.)};
    let melee=ContactKind::HostileLivingMelee;let arrow=ContactKind::HostileLivingArrowNonPiercing;
    let no_draw=||->Option<f32>{panic!("unexpected shield RNG")};
    let first=stage_contact(&player,held,DamageWindow::default(),&items,Difficulty::Normal,0.,feet,contact(melee,4.),no_draw).unwrap();
    assert_eq!(first.source,melee);assert_eq!(first.receipt.admission,Some(Admission::Full(4.)));
    assert_eq!(first.player.health,16.);assert_eq!(first.player.exhaustion,0.1);assert_eq!(player.health,20.);
    let second=stage_contact(&first.player,first.shield,first.window,&items,Difficulty::Normal,0.,feet,contact(arrow,3.),no_draw).unwrap();
    assert_eq!(second.source,arrow);assert_eq!(second.receipt.admission,None);assert_eq!(second.player.health,16.);assert_eq!(second.window,first.window);
    let(mut p,mut window)=(second.player,second.window);
    let geometry=Geometry{coverage:Coverage{visible:45,total:45},distance_fraction:0.5,raw_hp:6.,game_motion:[0.25,0.,0.]};
    let explosion=damage::admit_player(geometry,&mut p,&items,&mut window,Difficulty::Normal,false).unwrap();
    assert_eq!(explosion.admission,Some(Admission::Difference(2.)));assert_eq!(p.health,14.);
    assert_eq!(explosion.motion,[0.25,0.,0.]);
    for _ in 0..10{window.tick();}
    let after=stage_contact(&p,held,window,&items,Difficulty::Easy,0.,feet,contact(melee,4.),no_draw).unwrap();
    assert_eq!(after.receipt.adjusted_raw,3.);assert_eq!(after.receipt.admission,Some(Admission::Full(3.)));assert_eq!(after.player.health,11.);
    let hard=stage_contact(&player,held,DamageWindow::default(),&items,Difficulty::Hard,0.,feet,contact(arrow,6.),no_draw).unwrap();
    assert_eq!(hard.player.health,11.);assert_eq!(hard.receipt.adjusted_raw,9.);
    println!("PLAYER_SHARED_CONTACT_WINDOW_OK actual_melee=1 weaker_arrow_refused=1 explosion_difference=1 after10_full=1 easy_hard_source_scale=1 original_state_unchanged=1");
}

#[test]
fn player_shared_contact_damage_real_shield_armor_and_refusal(){
    use crate::{damage_window::Admission,item::{ItemStack,ITEM_SHIELD,ITEM_IRON_HELMET},enchant::Enchantment,
        shield::ShieldHand,alchemy::EffectKind};
    let items=ItemRegistry::new();let feet=Vec3::ZERO;
    let contact=|kind,raw_hp,source_pos|Contact{kind,raw_hp,source_pos};
    let melee=ContactKind::HostileLivingMelee;let arrow=ContactKind::HostileLivingArrowNonPiercing;
    let front=Vec3::new(0.,0.,-3.);let back=Vec3::new(0.,0.,3.);
    let no_draw=||->Option<f32>{panic!("unexpected shield RNG")};
    let mut player=SurvivalState::new();let mut shield=ShieldUse::default();
    let original=ItemStack::new(&items,ITEM_SHIELD,1);player.inventory.slots[0]=Some(original);
    assert!(shield.begin_in_hand(&player,ShieldHand::Main));for _ in 0..5{shield.advance_hands(&player,0.05);}
    let first=stage_contact(&player,shield,DamageWindow::default(),&items,Difficulty::Normal,0.,feet,contact(melee,4.,front),no_draw).unwrap();
    assert_eq!(first.block,ShieldBlock::Blocked{broke:false});assert_eq!(first.receipt.admission,Some(Admission::Full(0.)));
    assert_eq!(first.player.health,20.);assert_eq!(first.player.inventory.held().unwrap().durability,Some(original.durability.unwrap()-5));
    assert_eq!(player.inventory.held(),Some(original));assert_eq!(player.health,20.);
    let second=stage_contact(&first.player,first.shield,first.window,&items,Difficulty::Normal,0.,feet,contact(arrow,2.,front),no_draw).unwrap();
    assert_eq!(second.block,ShieldBlock::Blocked{broke:false});assert_eq!(second.receipt.admission,None);
    assert_eq!(second.player.inventory.held(),first.player.inventory.held());
    let third=stage_contact(&second.player,second.shield,second.window,&items,Difficulty::Normal,0.,feet,contact(arrow,2.,back),no_draw).unwrap();
    assert_eq!(third.block,ShieldBlock::Miss);assert_eq!(third.receipt.admission,Some(Admission::Difference(2.)));assert_eq!(third.player.health,18.);
    let peaceful=stage_contact(&player,shield,DamageWindow::default(),&items,Difficulty::Peaceful,0.,feet,contact(melee,30.,front),no_draw).unwrap();
    assert_eq!(peaceful.window,DamageWindow::default());assert_eq!(peaceful.player.health,20.);assert_eq!(peaceful.player.inventory.held(),Some(original));
    let mut geared=SurvivalState::new();let helmet=ItemStack::new(&items,ITEM_IRON_HELMET,1);geared.armor[0]=Some(helmet);
    geared.effects.apply(EffectKind::Absorption,0,30.);assert!(geared.restore_absorption(4.));
    let out=stage_contact(&geared,ShieldUse::default(),DamageWindow::default(),&items,Difficulty::Normal,0.,feet,contact(arrow,9.,back),no_draw).unwrap();
    assert_eq!(out.receipt.reduced,9.*geared.damage_factor_for(9.,&items));
    assert_eq!(out.receipt.absorbed,4.);assert_eq!(out.player.armor[0].unwrap().durability,Some(helmet.durability.unwrap()-2));
    assert_eq!(geared.armor[0],Some(helmet));assert_eq!(geared.absorption(),4.);
    let mut enchanted=original;enchanted.enchants.set(Enchantment::Unbreaking,3);player.inventory.slots[0]=Some(enchanted);
    assert!(shield.begin_in_hand(&player,ShieldHand::Main));for _ in 0..5{shield.advance_hands(&player,0.05);}
    assert!(stage_contact(&player,shield,DamageWindow::default(),&items,Difficulty::Normal,0.,feet,contact(melee,4.,front),||Some(f32::NAN)).is_none());
    assert_eq!(player.inventory.held(),Some(enchanted));assert!(shield.is_blocking_in_hands(&player));
    println!("PLAYER_SHARED_CONTACT_EQUIPMENT_OK actual_shield_wear=5 blocked_zero=1 rear_difference=1 peaceful=1 actual_armor_floor2=1 absorption=1 invalid_rng_atomic=1");
}
