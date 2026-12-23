//! QA App transaction adapter for the future beacon screen. No screen
//! is registered here until geometry is measured from Java 1.21.1.
//! Inventory/cursor/drop ownership is the same as other menus.
use super::*;
use crate::beacon_session::BeaconSession;

#[allow(dead_code)]
impl App{
    pub(super) fn start_beacon_session(&self,pos:IVec3)->Option<BeaconSession>{
        BeaconSession::open(&self.world,pos,self.beacons.get(&pos).copied())
    }
    pub(super) fn confirm_beacon_session(&mut self,session:&mut BeaconSession)->bool{
        let Some(state)=session.confirm(&self.world)else{return false;};
        self.beacons.insert(session.position(),state);
        self.audio.play(Sound::UiClick,0.8);
        true
    }
    pub(super) fn close_beacon_session(&mut self,session:&mut BeaconSession){
        if let Some(stack)=session.close(){
            if let Some(leftover)=self.survival.inventory.add(stack,&self.items){self.drop_stack(leftover,0.0);}
        }
    }
    pub(super) fn drop_beacon_payment(&mut self,session:&mut BeaconSession){
        if let Some(stack)=session.drop_payment(self.cursor_stack.is_none()){self.drop_stack(stack,0.0);}
    }
}

#[cfg(test)]
#[test]
fn beacon_session_app_confirm_cancel_q_no_loss(){
    use crate::{beacon::{BeaconSecondary,BeaconSelection},block::{BEACON,IRON_BLOCK},item::{ITEM_IRON_INGOT,ITEM_STONE}};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(83);app.screen=ShellScreen::Playing;app.survival.mode=GameMode::Survival;
    let pos=IVec3::new(8,190,8);
    for depth in 1..=4{for dx in -depth..=depth{for dz in -depth..=depth{
        app.world.set_block_quiet(pos+IVec3::new(dx,-depth,dz),IRON_BLOCK);
    }}}
    app.world.set_block_quiet(pos,BEACON);
    for y in 191..crate::chunk::WORLD_HEIGHT{app.world.set_block_quiet(IVec3::new(8,y,8),crate::block::AIR);}
    app.player=Player::new(Vec3::new(8.5,191.,9.5));
    app.survival.inventory.slots.fill(None);
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_IRON_INGOT,4));
    let mut first=app.start_beacon_session(pos).unwrap();
    assert!(first.shift_from_inventory(&mut app.survival.inventory,0,&app.items));
    assert!(first.select_primary(&app.world,EffectKind::Haste));
    app.close_beacon_session(&mut first);app.close_beacon_session(&mut first);
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),4);
    assert!(app.beacons.is_empty());assert!(app.drops.is_empty());
    let mut second=app.start_beacon_session(pos).unwrap();
    assert!(second.shift_from_inventory(&mut app.survival.inventory,0,&app.items));
    app.cursor_stack=Some(ItemStack::new(&app.items,ITEM_STONE,1));
    app.drop_beacon_payment(&mut second);assert!(app.drops.is_empty());assert!(second.payment().is_some());
    app.cursor_stack=None;app.drop_beacon_payment(&mut second);app.drop_beacon_payment(&mut second);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_IRON_INGOT).count(),1);
    app.close_beacon_session(&mut second);assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),3);
    let mut third=app.start_beacon_session(pos).unwrap();
    assert!(third.shift_from_inventory(&mut app.survival.inventory,0,&app.items));
    assert!(third.select_primary(&app.world,EffectKind::Haste));
    assert!(third.select_secondary(&app.world,BeaconSecondary::Regeneration));
    assert!(app.confirm_beacon_session(&mut third));assert!(!app.confirm_beacon_session(&mut third));
    app.close_beacon_session(&mut third);
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),2);
    let state=app.beacons.get(&pos).copied().unwrap();
    assert_eq!(state.selection(),Some(BeaconSelection{primary:EffectKind::Haste,secondary:BeaconSecondary::Regeneration}));
    let mut fourth=app.start_beacon_session(pos).unwrap();assert_eq!(fourth.draft(),state.selection());
    assert!(fourth.shift_from_inventory(&mut app.survival.inventory,0,&app.items));
    // Fill backpack without destroying the one iron item still present.
    for slot in &mut app.survival.inventory.slots{if slot.is_none(){*slot=Some(ItemStack::new(&app.items,ITEM_STONE,64));}}
    let remaining=app.survival.inventory.slots.iter_mut().flatten().find(|s|s.item==ITEM_IRON_INGOT).unwrap();
    remaining.count=64;
    app.close_beacon_session(&mut fourth);app.close_beacon_session(&mut fourth);
    let drops=app.drops.iter().filter(|d|d.stack.item==ITEM_IRON_INGOT).collect::<Vec<_>>();
    assert_eq!(drops.len(),2);assert!(drops.iter().all(|d|d.stack.count==1));
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),64);
    assert_eq!(app.beacons.get(&pos),Some(&state));
    println!("BEACON_SESSION_APP_OK cancel_return=1 q_drop=1 full_drop=1 paid=1 no_repeat=1 previous_state=1");
}
