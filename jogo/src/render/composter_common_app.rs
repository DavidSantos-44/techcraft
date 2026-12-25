//! Native regular click/clock adapter, separate from the signed P room.
//! Shared game ticks and active simulation chunks, no QA seeds/markers.
use super::*;
use crate::{composter::{PlayerUse,ManualExtract,ExtractRolls},raycast::RayHit};
impl App{
    pub(super) fn use_common_composter(&mut self,hit:Option<RayHit>)->bool{
        if self.survival.is_dead()||sneak_pressed(self.mod_keys()){return false;}
        let Some(h)=hit.filter(|h|h.id==crate::block::COMPOSTER&&h.distance<=if self.survival.mode.is_creative(){5.}else{4.5})else{return false;};
        let before=self.world.common_composter_state(h.block).map(|s|s.level());
        let reg=&self.items;let rng=&mut self.farm_rng;let mut slot=self.survival.inventory.held();
        let result=self.world.common_composter_use(h.block,&mut slot,reg,self.survival.mode.is_creative(),||((rng.next()>>11)as f64)*(1./9007199254740992.));
        let mut changed=false;
        match result{
            PlayerUse::Success{level_event_1500,..}=>{
                self.survival.inventory.slots[self.survival.inventory.selected]=slot;
                if let Some(data)=level_event_1500{self.play_at_block(if data==1{Sound::ComposterFillSuccess}else{Sound::ComposterFill},h.block);}
                changed=true;
            }
            PlayerUse::PassToDefault=>{
                let rng=&mut self.farm_rng;
                match self.world.common_composter_extract(h.block,&self.items,&mut self.drops,||ExtractRolls{
                    offset:std::array::from_fn(|_|((rng.next()>>40)as f32)*(1./16777216.)),
                    motion:std::array::from_fn(|_|((rng.next()>>11)as f64)*(1./9007199254740992.)),
                }){
                    ManualExtract::Pass=>return false,
                    ManualExtract::Success{spawned:true,..}=>{self.play_at_block(Sound::ComposterEmpty,h.block);changed=true;}
                    _=>{}
                }
            }
            PlayerUse::Refused=>return true,
        }
        if changed&&self.world.common_composter_state(h.block).map(|s|s.level())!=before{
            self.redstone.notify_furnace_inventory(&self.world,h.block);self.queue_affected(h.block);
        }
        true
    }
    pub(super) fn tick_common_composters(&mut self){
        let streamer=&self.streamer;
        for at in self.world.common_composter_tick(|p|streamer.is_active(p)){
            self.play_at_block(Sound::ComposterReady,at);
            self.redstone.notify_furnace_inventory(&self.world,at);self.queue_affected(at);
        }
    }
}

#[test]
fn composter_common_app_actual_regular_click_tick_and_save(){
    use crate::{block::{AIR,COMPOSTER,comparator_block,comparator_state},item::{ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL,ITEM_STONE},save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-common-composter-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let pa=IVec3::new(5,150,8);let pb=IVec3::new(10,150,8);let ca=pa+IVec3::new(1,0,0);let cb=pb+IVec3::new(1,0,0);
    let mut world=World::new(73);
    for x in 2..=13{for z in 4..=11{for y in 149..=154{world.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    for p in [pa,pb]{world.set_block_quiet(p,COMPOSTER);}for p in [ca,cb]{world.set_block_quiet(p,comparator_block(2,false,0));}
    let items=ItemRegistry::new();let mut sv=crate::survival::SurvivalState::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,16));sv.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_STONE,2));
    let spawn=Vec3::new(5.5,150.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);
    std::fs::write(&path,save::game_to_bytes(&world,Some(&player),&Default::default())).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a};
    let click=|a:&mut App,p:IVec3|{
        a.player.pos=Vec3::new(p.x as f32+0.5,150.,5.5);let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.6,p.z as f32)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap().block,p);a.use_right(true);
    };
    let settle=|a:&mut App|{for _ in 0..8{a.redstone.tick_for_containers(&mut a.world,0.05,&a.furnaces,&a.chests,&a.items);}};
    let state=|a:&App,p|a.world.common_composter_state(p).unwrap();
    let signal=|a:&App,p|comparator_state(a.world.get_block(p)).unwrap().output;
    let mut a=open();a.survival.inventory.set_selected(0);
    for i in 1..=7{click(&mut a,pa);settle(&mut a);assert_eq!(state(&a,pa).level(),i);assert_eq!(signal(&a,ca),i);}
    for _ in 0..10{a.update(0.025);}
    assert_eq!(state(&a,pa).pending_ticks(),15);
    for i in 1..=7{click(&mut a,pb);settle(&mut a);assert_eq!(state(&a,pb).level(),i);assert_eq!(signal(&a,cb),i);}
    assert_eq!(a.survival.inventory.count_item(ITEM_PUMPKIN_PIE),2);assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(state(&a,pa).pending_ticks(),15);assert_eq!(state(&a,pb).pending_ticks(),20);
    for _ in 0..14{a.update(0.05);}assert_eq!(state(&a,pa).level(),7);a.update(0.05);settle(&mut a);assert_eq!((signal(&a,ca),signal(&a,cb)),(8,7));
    a.survival.inventory.set_selected(1);click(&mut a,pa);settle(&mut a);assert_eq!(state(&a,pa).level(),0);assert_eq!(signal(&a,ca),0);
    assert_eq!(a.survival.inventory.count_item(ITEM_STONE),2);assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    for _ in 0..5{a.update(0.05);}settle(&mut a);assert_eq!(state(&a,pb).level(),8);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open();assert_eq!((state(&a,pa).level(),state(&a,pb).level()),(0,8));assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).count(),1);
    assert!(!root.join("qa-compoteira-root.txt").exists());assert_eq!(a.world.seed,73);
    println!("COMPOSTER_COMMON_APP_OK ordinary_seed=73 real_rays=15 active_world_ticks=20 comparator=1 save_reopen=2 manual_drop_once=1 marker_required=0");
}
