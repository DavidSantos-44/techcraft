//! Test-only carrier: uses actual App frame and click entry points,
//! never the ordinary registry/renderer/save codec.
use super::*;
use crate::small_fauna_qa::{Bat, BatPose, Ocelot};
use crate::item::{ITEM_COD, ITEM_SALMON, ITEM_STICK};

pub(super) struct Trial {
    seed:u64,
    bat:Bat,
    ocelot:Ocelot,
    phase:f32,
    // Explicit controlled outcome for the QA witness. Never ship RNG.
    trust_roll:bool,
}
impl App {
    pub(super) fn step_small_fauna_trial(&mut self,dt:f32) {
        if self.screen!=ShellScreen::Playing||self.survival.is_dead()
            ||self.world.dimension!=Dimension::Overworld{return;}
        let Some(trial)=self.small_fauna_trial.as_mut()else{return;};
        if trial.seed!=self.world.seed||trial.seed!=self.base_seed{return;}
        trial.phase=(trial.phase+dt.max(0.).min(0.1)*1.7)%std::f32::consts::TAU;
        trial.bat.step(&self.world,self.player.pos,dt,trial.phase);
    }
    pub(super) fn use_small_fauna_trial(&mut self,eye:Vec3,dir:Vec3)->bool{
        if self.screen!=ShellScreen::Playing||self.world.dimension!=Dimension::Overworld{return false;}
        let Some(trial)=self.small_fauna_trial.as_mut()else{return false;};
        if trial.seed!=self.world.seed||trial.seed!=self.base_seed{return false;}
        let reach=nearest_mob_hit(&self.mobs,eye,dir,4.).map_or(4.,|(_,d)|d);
        let target=crate::vehicle::target(&self.world,eye,dir,reach,
            std::iter::once((1,trial.ocelot.pos,trial.ocelot.bounds())));
        if target!=Some(1){return false;}
        trial.ocelot.feed(&mut self.survival.inventory,self.survival.mode,trial.trust_roll)
    }
}
struct Scratch(std::path::PathBuf);
impl Drop for Scratch { fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);} }
#[test]
fn small_fauna_g37_app_ambient_roost_and_trust_contract(){
    let root=std::env::temp_dir().join(format!("tc-g37-small-fauna-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let _s=Scratch(root.clone());
    let seed=16137;
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA fauna pequena",seed,GameMode::Survival.name()).unwrap();
    let mut world=World::new(seed);
    for x in 2..=14{for z in 2..=14{
        world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);
        for y in 150..=156{world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let anchor=IVec3::new(5,154,5);
    world.set_block_quiet(anchor,crate::block::STONE);
    let bat=Bat::roost(&world,anchor).expect("roost below solid support");
    assert!(Bat::roost(&world,IVec3::new(4,154,5)).is_none());
    let ocelot=Ocelot{pos:Vec3::new(10.5,150.,10.5),trusting:false};
    let player_pos=Vec3::new(10.5,150.,13.3);
    let player=save::PlayerSave::new(player_pos,0.,0.,player_pos,SurvivalState::new());
    let extras=save::SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    save::save_game_extras(&world,&player,&extras,&entry.save_path).unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;app.ui_open=false;
    // No automatically registered trial after opening an ordinary DVXL.
    assert!(app.small_fauna_trial.is_none());
    app.small_fauna_trial=Some(Trial{seed,bat,ocelot,phase:0.,trust_roll:false});
    app.update(0.05);
    let current=app.small_fauna_trial.as_ref().unwrap().bat;
    assert_eq!(current,bat);
    app.player=Player::new(Vec3::new(5.5,150.,5.5));
    app.update(0.05);
    assert_eq!(app.small_fauna_trial.as_ref().unwrap().bat.pose,BatPose::Flying);
    let start=app.small_fauna_trial.as_ref().unwrap().bat.pos;
    for _ in 0..6{app.update(0.05);}
    let end=app.small_fauna_trial.as_ref().unwrap().bat.pos;
    assert_ne!(start,end);
    assert!(!crate::vehicle::blocked(&app.world,crate::vehicle::body(end,0.25,0.9),true));
    // Actual use_right ray; no wall bypass, no debit for wrong item,
    // consumes exactly once per accepted fish in survival, not in creative.
    app.player=Player::new(player_pos);
    let d=ocelot.pos+Vec3::new(0.,0.35,0.)-app.player.eye();
    app.player.yaw=(-d.x).atan2(-d.z);app.player.pitch=d.y.atan2(d.x.hypot(d.z));
    app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_COD,3));
    app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_STICK,1));
    app.survival.inventory.slots[2]=Some(ItemStack::new(&app.items,ITEM_SALMON,2));
    app.survival.inventory.selected=0;
    assert_eq!(crate::vehicle::target(&app.world,app.player.eye(),app.player.look_dir(),4.,std::iter::once((1,ocelot.pos,ocelot.bounds()))),Some(1));
    for y in 150..=152{app.world.set_block_quiet(IVec3::new(10,y,12),crate::block::STONE);}
    app.use_right(true);assert_eq!(app.survival.inventory.slots[0].unwrap().count,3);
    for y in 150..=152{app.world.set_block_quiet(IVec3::new(10,y,12),crate::block::AIR);}
    app.survival.inventory.selected=1;app.use_right(true);assert_eq!(app.held_stack().unwrap().count,1);
    app.survival.inventory.selected=0;app.use_right(true);
    assert_eq!(app.survival.inventory.slots[0].unwrap().count,2);
    assert!(!app.small_fauna_trial.as_ref().unwrap().ocelot.trusting);
    app.small_fauna_trial.as_mut().unwrap().trust_roll=true;
    app.survival.inventory.selected=2;app.survival.mode=GameMode::Creative;app.use_right(true);
    assert_eq!(app.survival.inventory.slots[2].unwrap().count,2);
    assert!(app.small_fauna_trial.as_ref().unwrap().ocelot.trusting);
    // Diagnostic fauna has no native archive yet. Never silently drop it.
    assert!(!app.save_game());assert!(app.load_save_from(&entry.save_path).is_err());
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    app.small_fauna_trial=None;app.load_save_from(&entry.save_path).unwrap();
    assert!(app.small_fauna_trial.is_none());
    println!("SMALL_FAUNA_G37_APP_OK ordinary_off=1 roost=1 wake=1 flight=1 wall_refused=1 wrong_item=1 survival_debit=1 creative_preserved=1 trust_not_taming=1 unarchived_refused=2 source_unchanged=1");
}
