//! Transaction on the actual selected main-hand stack and a confirmed
//! native body. Caller must first establish real entity targeting and
//! reach. Fire charge is not registered, so never substitute another item.
use crate::{item::{ItemRegistry,ITEM_FLINT_AND_STEEL,persistable_stack},mobs::Mob,survival::{GameMode,SurvivalState,damage_held_tool}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Receipt{pub creative:bool,pub broke:bool}
pub(crate) fn use_flint(mob:&mut Mob,state:&mut SurvivalState,items:&ItemRegistry)->Option<Receipt>{
    if state.is_dead()||!matches!(state.mode,GameMode::Creative|GameMode::Survival){return None;}
    let stack=state.inventory.held()?;
    if stack.item!=ITEM_FLINT_AND_STEEL||stack.count!=1||stack.durability.is_none_or(|d|d==0)
        ||!persistable_stack(stack,items){return None;}
    if !mob.ignite_native_creeper(){return None;}
    let creative=state.mode.is_creative();
    let broke=if creative{false}else{damage_held_tool(state,items)};
    Some(Receipt{creative,broke})
}
#[test]
fn creeper_ignite_held_native_inventory_and_repeated_latch(){
    use crate::{creeper_finalize,item::{ItemStack,ITEM_STICK},math::Vec3,mobs::MobKind,slime_spawn::SchedulerRandom};
    let registry=ItemRegistry::new();
    let mut m=Mob::new(MobKind::Creeper,Vec3::new(1.,95.,3.),913);
    let mut rng=SchedulerRandom::direct_reference_seed(11);assert!(creeper_finalize::apply(&mut m,&mut rng));
    let mut s=SurvivalState::new();s.mode=GameMode::Survival;s.inventory.selected=3;
    s.inventory.slots[3]=Some(ItemStack::new(&registry,ITEM_FLINT_AND_STEEL,1));
    let before=s.inventory.slots.clone();
    assert!(use_flint(&mut m,&mut s,&registry).is_none());assert_eq!(s.inventory.slots,before);
    m.positive_ordinary_spawn();
    let mut state=s.inventory.held().unwrap();state.durability=Some(3);s.inventory.slots[3]=Some(state);
    assert_eq!(use_flint(&mut m,&mut s,&registry),Some(Receipt{creative:false,broke:false}));
    assert_eq!(s.inventory.held().unwrap().durability,Some(2));
    assert!(m.native_creeper_fuse_state().unwrap().ignited); // same actual body
    assert_eq!(use_flint(&mut m,&mut s,&registry),Some(Receipt{creative:false,broke:false}));
    assert_eq!(s.inventory.held().unwrap().durability,Some(1));
    assert_eq!(use_flint(&mut m,&mut s,&registry),Some(Receipt{creative:false,broke:true}));
    assert!(s.inventory.held().is_none());assert!(use_flint(&mut m,&mut s,&registry).is_none());
    s.inventory.slots[3]=Some(ItemStack::new(&registry,ITEM_STICK,1));
    assert!(use_flint(&mut m,&mut s,&registry).is_none());
    s.inventory.slots[3]=Some(state);s.mode=GameMode::Creative;let before=s.inventory.slots.clone();
    assert_eq!(use_flint(&mut m,&mut s,&registry),Some(Receipt{creative:true,broke:false}));assert_eq!(s.inventory.slots,before);
    m.health=0.;assert!(use_flint(&mut m,&mut s,&registry).is_none());assert_eq!(s.inventory.slots,before);
    println!("CREEPER_IGNITE_HELD_OK actual_stack=1 native_only=1 cost_each_use=1 breaks_last=1 creative_unchanged=1 invalid_refused=1");
}
