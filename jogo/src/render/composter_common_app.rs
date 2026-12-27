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
        #[cfg(feature="qa-common-hopper-runtime")]
        self.tick_common_composter_hoppers();
    }

    #[cfg(feature="qa-common-hopper-runtime")]
    fn common_hopper_furnace_endpoint(&self,_id:crate::block::BlockId)->bool{
        #[cfg(feature="qa-common-hopper-furnace")]
        {
            let furnace=crate::furnace::FurnaceKind::from_block(_id).is_some();
            #[cfg(feature="qa-common-hopper-brewing")]
            let furnace=furnace||_id==crate::block::BREWING_STAND;
            #[cfg(feature="qa-common-hopper-dispenser")]
            let furnace=furnace||crate::dispenser::state(_id).is_some();
            furnace
        }
        #[cfg(not(feature="qa-common-hopper-furnace"))]
        {false}
    }
    #[cfg(feature="qa-common-hopper-runtime")]
    pub(super) fn common_hopper_furnace_seed(&self,_p:IVec3)->bool{
        #[cfg(feature="qa-common-hopper-furnace")]
        {
            let ends=[_p+IVec3::new(0,1,0),_p+IVec3::new(0,-1,0)];
            ends.into_iter().any(|q|self.common_hopper_furnace_endpoint(self.world.get_block(q)))
                &&ends.into_iter().all(|q|{
                    let id=self.world.get_block(q);(!crate::block::is_kinetic_block(id)||crate::block::is_hopper_block(id))&&crate::block::belt_facing(id).is_none()
                })
        }
        #[cfg(not(feature="qa-common-hopper-furnace"))]
        {false}
    }
    #[cfg(feature="qa-common-hopper-runtime")]
    pub(super) fn common_hopper_chest_seed(&self,_p:IVec3)->bool{
        #[cfg(feature="qa-common-hopper-chest")]
        {
            let Some(facing)=crate::block::hopper_facing(self.world.get_block(_p))else{return false;};
            let ends=[_p+IVec3::new(0,1,0),_p+facing.output_offset()];
            ends.into_iter().any(|q|crate::block::is_chest(self.world.get_block(q)))
                &&ends.into_iter().all(|q|{
                    let id=self.world.get_block(q);
                    (!crate::block::is_kinetic_block(id)||crate::block::is_hopper_block(id))&&crate::block::belt_facing(id).is_none()
                        &&(!self.furnaces.contains_key(&q)||self.common_hopper_furnace_endpoint(id))
                })
        }
        #[cfg(not(feature="qa-common-hopper-chest"))]
        {false}
    }
    #[cfg(feature="qa-common-hopper-drops")]
    pub(super) fn common_hopper_new_down_eligible(&self,p:IVec3)->bool{
        // This is only for a newly placed block. Never convert an old
        // isolated one-slot node simply because a drop passes over it.
        if self.shulker_session.is_some(){return false;}
        #[cfg(any(all(test,feature="qa-composter-app"),feature="qa-composter-runtime"))]
        if self.world.qa_composter.is_some(){return false;}
        [p+IVec3::new(0,1,0),p+IVec3::new(0,-1,0)].into_iter().all(|q|{
            if !self.world.is_resident(q){return false;}
            let id=self.world.get_block(q);
            (!crate::block::is_kinetic_block(id)||crate::block::is_hopper_block(id))&&!crate::block::is_machine(id)
                &&!crate::block::is_digital_device(id)&&crate::block::conduit_tier(id).is_none()
        })
    }
    #[cfg(feature="qa-common-hopper-runtime")]
    fn tick_common_composter_hoppers(&mut self){
        use crate::block::{is_hopper_block,COMPOSTER};
        // Private P and shulker worlds retain their established owners.
        #[cfg(any(all(test,feature="qa-composter-app"),feature="qa-composter-runtime"))]
        if self.world.qa_composter.is_some(){return;}
        if self.shulker_session.is_some(){return;}
        let mut positions=self.tech.kinetic.nodes.keys().copied().filter(|&p|
            self.streamer.is_active(ChunkPos::from_world(p.x,p.z))&&is_hopper_block(self.world.get_block(p))
                &&(self.tech.kinetic.nodes[&p].common_hopper.is_some()||
                    [p+IVec3::new(0,1,0),p+IVec3::new(0,-1,0)].iter().any(|&q|self.world.get_block(q)==COMPOSTER)
                    ||self.common_hopper_furnace_seed(p)||self.common_hopper_chest_seed(p)))
            .collect::<Vec<_>>();
        #[cfg(feature="qa-common-hopper-chain")]
        let (active,mut ticked)={
            use std::collections::HashSet;
            let mut connected:HashSet<_>=positions.iter().copied().collect();
            let mut i=0;
            while i<positions.len(){
                let p=positions[i];i+=1;
                #[cfg(not(feature="qa-common-hopper-oriented-app"))]
                let neighbors=[p+IVec3::new(0,1,0),p+IVec3::new(0,-1,0)];
                #[cfg(feature="qa-common-hopper-oriented-app")]
                let neighbors={
                    let target=p+crate::block::hopper_facing(self.world.get_block(p)).unwrap().output_offset();
                    let mut neighbors=[None;6];
                    neighbors[0]=Some(p+IVec3::new(0,1,0));neighbors[1]=Some(target);
                    for (i,d) in [IVec3::new(1,0,0),IVec3::new(-1,0,0),IVec3::new(0,0,1),IVec3::new(0,0,-1)].into_iter().enumerate(){
                        let q=p+d;
                        if crate::block::hopper_facing(self.world.get_block(q)).is_some_and(|f|q+f.output_offset()==p){neighbors[i+2]=Some(q);}
                    }
                    neighbors.into_iter().flatten()
                };
                for q in neighbors{
                    if is_hopper_block(self.world.get_block(q))&&self.streamer.is_active(ChunkPos::from_world(q.x,q.z))
                        &&self.tech.kinetic.nodes.contains_key(&q)
                        &&{
                            #[cfg(feature="qa-common-hopper-oriented-app")]
                            let target=q+crate::block::hopper_facing(self.world.get_block(q)).unwrap().output_offset();
                            #[cfg(not(feature="qa-common-hopper-oriented-app"))]
                            let target=q+IVec3::new(0,-1,0);
                            [q+IVec3::new(0,1,0),target].into_iter().all(|end|{
                            let id=self.world.get_block(end);
                            (!crate::block::is_kinetic_block(id)||is_hopper_block(id))&&crate::block::belt_facing(id).is_none()
                                &&(!self.furnaces.contains_key(&end)||self.common_hopper_furnace_endpoint(id))
                            })
                        }
                        &&connected.insert(q){positions.push(q);}
                }
            }
            // Claim before any transfers so no peer can use the legacy one-slot path in this tick.
            let mut active=HashSet::new();
            for &p in &positions{
                let node=self.tech.kinetic.nodes.get_mut(&p).unwrap();
                if node.common_hopper.is_some()||node.claim_common_hopper(&self.items){active.insert(p);}
            }
            positions.retain(|p|active.contains(p));
            (active,HashSet::new())
        };
        positions.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        #[cfg(feature="qa-common-hopper-drops")]
        let mut ground=(!self.drops.is_empty()&&!active.is_empty()).then(||crate::common_hopper::GroundIndex::new(&self.drops,&active));
        for p in positions{
            let above=p+IVec3::new(0,1,0);
            #[cfg(not(feature="qa-common-hopper-oriented-app"))]
            let below=p+IVec3::new(0,-1,0);
            #[cfg(feature="qa-common-hopper-oriented-app")]
            let facing=crate::block::hopper_facing(self.world.get_block(p)).unwrap();
            #[cfg(feature="qa-common-hopper-oriented-app")]
            let below=p+facing.output_offset();
            #[cfg(feature="qa-common-hopper-brewing")]
            let brewing_masks=[above,below].map(|q|self.brewing_observer_mask(q));
            #[cfg(not(feature="qa-common-hopper-chain"))]
            let result={
                let node=self.tech.kinetic.nodes.get_mut(&p).unwrap();
                if node.common_hopper.is_none()&&!node.claim_common_hopper(&self.items){continue;}
                let rng=&mut self.farm_rng;
                crate::common_hopper::tick_vertical(&mut self.world,p,node,&mut self.chests,&self.items,
                    ||((rng.next()>>11)as f64)*(1./9007199254740992.))
            };
            #[cfg(feature="qa-common-hopper-chain")]
            let result={
                let mut node=self.tech.kinetic.nodes.remove(&p).unwrap();
                let rng=&mut self.farm_rng;
                #[cfg(not(feature="qa-common-hopper-furnace"))]
                let result=crate::common_hopper::tick_chain(&mut self.world,p,&mut node,&mut self.chests,&self.items,
                    ||((rng.next()>>11)as f64)*(1./9007199254740992.),
                    crate::common_hopper::ChainPeers{nodes:&mut self.tech.kinetic.nodes,active:&active,ticked:&ticked});
                #[cfg(all(feature="qa-common-hopper-furnace",not(feature="qa-common-hopper-oriented-app")))]
                let result=crate::common_hopper::tick_furnace_chain(&mut self.world,p,&mut node,&mut self.chests,&mut self.furnaces,&self.items,
                    ||((rng.next()>>11)as f64)*(1./9007199254740992.),
                    crate::common_hopper::ChainPeers{nodes:&mut self.tech.kinetic.nodes,active:&active,ticked:&ticked});
                #[cfg(all(feature="qa-common-hopper-oriented-app",not(feature="qa-common-hopper-brewing")))]
                let result=crate::common_hopper::tick_facing_chain(&mut self.world,p,&mut node,&mut self.chests,&mut self.furnaces,&self.items,
                    ||((rng.next()>>11)as f64)*(1./9007199254740992.),
                    crate::common_hopper::ChainPeers{nodes:&mut self.tech.kinetic.nodes,active:&active,ticked:&ticked},facing);
                #[cfg(feature="qa-common-hopper-brewing")]
                let result=crate::common_hopper::tick_brewing_chain(&mut self.world,p,&mut node,&mut self.chests,&mut self.furnaces,&mut self.brewing,&self.items,
                    ||((rng.next()>>11)as f64)*(1./9007199254740992.),
                    crate::common_hopper::ChainPeers{nodes:&mut self.tech.kinetic.nodes,active:&active,ticked:&ticked},facing);
                self.tech.kinetic.nodes.insert(p,node);ticked.insert(p);result
            };
            let Some(result)=result else{continue;};
            #[cfg(feature="qa-common-hopper-drops")]
            if !result.powered&&!result.cooling&&!result.pulled{
                if let Some(ground)=ground.as_mut(){
                    let node=self.tech.kinetic.nodes.get_mut(&p).unwrap();
                    if ground.collect(p,&self.world,node,&mut self.drops,&self.items)>0{self.redstone.notify_chest_inventory(&self.world,p);}
                }
            }
            if result.pushed||result.pulled{self.redstone.notify_chest_inventory(&self.world,p);}
            if result.pushed{self.redstone.notify_chest_inventory(&self.world,below);}
            if result.pulled{self.redstone.notify_chest_inventory(&self.world,above);}
            #[cfg(feature="qa-common-hopper-brewing")]
            {
                if result.pulled&&self.world.get_block(above)==crate::block::BREWING_STAND{self.notify_brewing_observer_mask(above,brewing_masks[0]);}
                if result.pushed&&self.world.get_block(below)==crate::block::BREWING_STAND{self.notify_brewing_observer_mask(below,brewing_masks[1]);}
            }
            if let Some(raised)=result.raised{
                self.play_at_block(if raised{Sound::ComposterFillSuccess}else{Sound::ComposterFill},below);
                if raised{self.redstone.notify_furnace_inventory(&self.world,below);self.queue_affected(below);}
            }
            if result.reset_composter{self.redstone.notify_furnace_inventory(&self.world,above);self.queue_affected(above);}
        }
        #[cfg(feature="qa-common-hopper-drops")]
        if let Some(ground)=ground{ground.finish(&mut self.drops);}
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

#[cfg(feature="qa-common-hopper-runtime")]
#[test]
fn common_hopper_actual_app_automation_regular_reopen_without_double_tick(){
    use crate::{block::{AIR,COMPOSTER,HOPPER,CHEST,comparator_block,comparator_state},item::{ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL},save::PlayerSave};
    use std::collections::HashMap;
    let root=std::env::temp_dir().join(format!("tc-common-hopper-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let p=IVec3::new(5,150,8);let top=p+IVec3::new(0,1,0);let bottom=p+IVec3::new(0,-1,0);let src=p+IVec3::new(0,2,0);let dst=p+IVec3::new(0,-2,0);let cmp=top+IVec3::new(1,0,0);
    let mut world=World::new(73);for x in 2..=13{for z in 4..=11{for y in 147..=154{world.set_block_quiet(IVec3::new(x,y,z),if y==147||y==149{STONE}else{AIR});}}}
    for (at,id)in [(p,COMPOSTER),(top,HOPPER),(bottom,HOPPER),(src,CHEST),(dst,CHEST),(cmp,comparator_block(2,false,0))]{world.set_block_quiet(at,id);}
    let items=ItemRegistry::new();let mut chests=HashMap::from([(src,crate::storage::ChestState::new()),(dst,crate::storage::ChestState::new())]);
    chests.get_mut(&src).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,7));
    let mut tech=TechState::new();tech.ensure_kinetic(top);tech.ensure_kinetic(bottom);
    let spawn=Vec3::new(5.5,150.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,crate::survival::SurvivalState::new());
    let (f,t,e,an)=(Default::default(),Default::default(),Default::default(),Default::default());
    let extras=save::SaveExtras{furnaces:&f,chests:&chests,button_timers:&t,enchanting:&e,anvils:&an,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    std::fs::write(&path,save::game_to_bytes_dimensions(73,&world,Some(&player),&extras,&[])).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.eco=None;a};
    let slots=|a:&App,at|a.tech.kinetic.nodes[&at].common_hopper_slots().unwrap();
    let level=|a:&App|a.world.common_composter_state(p).unwrap().level();
    let mut a=open();for _ in 0..4{a.update(0.05);}
    assert_eq!(level(&a),0);assert_eq!(slots(&a,top).iter().flatten().map(|s|u32::from(s.count)).sum::<u32>(),1);
    assert_eq!(a.tech.kinetic.nodes[&top].hopper_cooldown,5,"ordinary tech must not tick the native cooldown twice");
    assert_eq!(comparator_state(a.world.get_block(cmp)).unwrap().output,1);
    for _ in 0..21{a.update(0.05);}let before=(level(&a),slots(&a,top),slots(&a,bottom),a.tech.kinetic.nodes[&top].hopper_cooldown);
    assert!(before.0>0&&before.0<7);assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!((level(&a),slots(&a,top),slots(&a,bottom),a.tech.kinetic.nodes[&top].hopper_cooldown),before);
    for _ in 0..180{a.update(0.05);}
    assert_eq!(level(&a),0);assert!(a.chests[&src].is_empty());
    assert_eq!(a.chests[&dst].slots.iter().flatten().filter(|s|s.item==ITEM_BONE_MEAL).map(|s|u32::from(s.count)).sum::<u32>(),1);
    assert!(slots(&a,top).iter().all(Option::is_none));assert!(slots(&a,bottom).iter().all(Option::is_none));
    assert!(a.save_game());drop(a);let a=open();assert!(slots(&a,top).iter().all(Option::is_none));
    assert_eq!(a.chests[&dst].slots.iter().flatten().filter(|s|s.item==ITEM_BONE_MEAL).map(|s|u32::from(s.count)).sum::<u32>(),1);
    println!("COMMON_HOPPER_ACTUAL_APP_OK ordinary_seed=73 push_pull=1 active_tick=1 no_double_cooldown=1 comparator=1 two_reopens=1 meal_once=1");
}

#[cfg(all(test,feature="qa-common-hopper-chain"))]
#[test]
fn common_hopper_chain_actual_app_four_nodes_and_save(){
    use crate::{block::{AIR,COMPOSTER,HOPPER,CHEST},item::{ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL},save::PlayerSave};
    use std::collections::HashMap;
    let root=std::env::temp_dir().join(format!("tc-native-chain-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let p=IVec3::new(5,150,8);let off=|y|p+IVec3::new(0,y,0);
    let nodes=[off(-2),off(-1),off(1),off(2)];let(src,dst)=(off(3),off(-3));
    let mut world=World::new(73);for x in 2..=13{for z in 4..=11{for y in 145..=155{world.set_block_quiet(IVec3::new(x,y,z),if y==145||y==149{STONE}else{AIR});}}}
    for at in nodes{world.set_block_quiet(at,HOPPER);}for (at,id)in[(src,CHEST),(dst,CHEST),(p,COMPOSTER)]{world.set_block_quiet(at,id);}
    let items=ItemRegistry::new();let mut ch=HashMap::from([(src,crate::storage::ChestState::new()),(dst,crate::storage::ChestState::new())]);
    ch.get_mut(&src).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,7));
    let mut tech=TechState::new();for at in nodes{tech.ensure_kinetic(at);}
    let spawn=Vec3::new(5.5,150.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,crate::survival::SurvivalState::new());
    let(f,t,e,an)=(Default::default(),Default::default(),Default::default(),Default::default());
    let ex=save::SaveExtras{furnaces:&f,chests:&ch,button_timers:&t,enchanting:&e,anvils:&an,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    std::fs::write(&path,save::game_to_bytes_dimensions(73,&world,Some(&player),&ex,&[])).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.eco=None;a};
    let snapshot=|a:&App|(a.world.common_composter_state(p).unwrap().level(),nodes.map(|at|(a.tech.kinetic.nodes[&at].common_hopper_slots().unwrap(),a.tech.kinetic.nodes[&at].hopper_cooldown)));
    let mut a=open();
    for _ in 0..12{a.update(0.05);}
    assert!(nodes.iter().all(|at|a.tech.kinetic.nodes[at].common_hopper.is_some()));
    let prior=snapshot(&a);assert!(prior.1.iter().any(|(s,_)|s.iter().any(Option::is_some)));
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(snapshot(&a),prior);
    let mut delivery=None;
    for t in 13..=240{a.update(0.05);if a.chests[&dst].slots.iter().flatten().any(|s|s.item==ITEM_BONE_MEAL){delivery=Some(t);break;}}
    assert!(delivery.is_some());assert_eq!(a.world.common_composter_state(p).unwrap().level(),0);
    assert!(a.chests[&src].is_empty());assert!(nodes.iter().all(|at|a.tech.kinetic.nodes[at].common_hopper_slots().unwrap().iter().all(Option::is_none)));
    for _ in 0..40{a.update(0.05);}
    assert_eq!(a.chests[&dst].slots.iter().flatten().map(|s|s.count as u32).sum::<u32>(),1);
    assert!(a.save_game());drop(a);let a=open();assert_eq!(a.chests[&dst].slots.iter().flatten().map(|s|s.count as u32).sum::<u32>(),1);
    println!("COMMON_HOPPER_CHAIN_APP_OK hoppers=4 source=7 result=1 two_reopens=2 native_ticks={}",delivery.unwrap());
}

#[cfg(all(test,feature="qa-common-hopper-furnace"))]
#[test]
fn common_hopper_furnace_actual_app_smelts_and_reopens(){
    use crate::{block::{AIR,CHEST,FURNACE,HOPPER},item::{ITEM_RAW_IRON,ITEM_IRON_INGOT,ITEM_LAVA_BUCKET,ITEM_BUCKET},save::PlayerSave};
    use std::collections::HashMap;
    let root=std::env::temp_dir().join(format!("tc-native-furnace-hopper-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let p=IVec3::new(5,150,8);let off=|y|p+IVec3::new(0,y,0);let(top,bottom)=(off(1),off(-1));let(src,dst)=(off(2),off(-2));
    let mut world=World::new(73);for x in 2..=13{for z in 4..=11{for y in 145..=155{world.set_block_quiet(IVec3::new(x,y,z),if y==145||y==149{STONE}else{AIR});}}}
    for(at,id)in[(top,HOPPER),(bottom,HOPPER),(src,CHEST),(dst,CHEST),(p,FURNACE)]{world.set_block_quiet(at,id);}
    let items=ItemRegistry::new();let mut chests=HashMap::from([(src,crate::storage::ChestState::new()),(dst,crate::storage::ChestState::new())]);
    chests.get_mut(&src).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_RAW_IRON,2));
    let mut furnace=FurnaceState::new();furnace.fuel=Some(ItemStack::new(&items,ITEM_LAVA_BUCKET,1));let furnaces=HashMap::from([(p,furnace)]);
    let mut tech=TechState::new();tech.ensure_kinetic(top);tech.ensure_kinetic(bottom);
    let spawn=Vec3::new(5.5,150.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,crate::survival::SurvivalState::new());
    let(t,e,an)=(Default::default(),Default::default(),Default::default());let extras=save::SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&t,enchanting:&e,anvils:&an,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    std::fs::write(&path,save::game_to_bytes_dimensions(73,&world,Some(&player),&extras,&[])).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.eco=None;a};
    let snapshot=|a:&App|(a.furnaces[&p].clone(),a.tech.kinetic.nodes[&top].common_hopper_slots().unwrap(),a.tech.kinetic.nodes[&bottom].common_hopper_slots().unwrap());
    let mut a=open();for _ in 0..100{a.update(0.05);}assert!(a.tech.kinetic.nodes[&top].common_hopper.is_some()&&a.tech.kinetic.nodes[&bottom].common_hopper.is_some());
    assert!(a.furnaces[&p].cook_progress>0.);let before=snapshot(&a);assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(snapshot(&a),before);
    for _ in 0..450{a.update(0.05);}
    let dst_count=|a:&App,id|a.chests[&dst].slots.iter().flatten().filter(|s|s.item==id).map(|s|u32::from(s.count)).sum::<u32>();
    assert_eq!(dst_count(&a,ITEM_IRON_INGOT),2);assert_eq!(dst_count(&a,ITEM_BUCKET),1);assert!(a.chests[&src].is_empty());
    assert!(a.furnaces[&p].input.is_none()&&a.furnaces[&p].output.is_none()&&a.furnaces[&p].fuel.is_none());
    assert!((a.furnaces[&p].xp_pending-1.4).abs()<0.001);assert_eq!(a.survival.experience.total,0);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open();assert_eq!(dst_count(&a,ITEM_IRON_INGOT),2);assert_eq!(dst_count(&a,ITEM_BUCKET),1);assert!((a.furnaces[&p].xp_pending-1.4).abs()<0.001);
    println!("COMMON_HOPPER_FURNACE_APP_OK seed=73 ore=2 ingots=2 lava_bucket_return=1 xp_retained=1 two_reopens=1 no_duplicate=1");
}

#[cfg(all(test,feature="qa-common-hopper-oriented-app"))]
#[test]
fn common_hopper_oriented_actual_app_click_transfer_save_and_lock(){
    use crate::{block::{AIR,CHEST,LEVER_ON,LEVER_OFF,hopper_facing},common_hopper::HopperFacing,item::{ITEM_HOPPER,ITEM_SEEDS},save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-native-oriented-hopper-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let mut world=World::new(73);
    for x in 1..=14{for z in 1..=14{for y in 146..=155{world.set_block_quiet(IVec3::new(x,y,z),if y==147{STONE}else{AIR});}}}
    let cases=[(IVec3::new(5,150,5),HopperFacing::East),(IVec3::new(11,150,5),HopperFacing::West),(IVec3::new(5,150,11),HopperFacing::North),(IVec3::new(11,150,11),HopperFacing::South)];
    let items=ItemRegistry::new();
    let mut sv=crate::survival::SurvivalState::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_HOPPER,4));
    let spawn=Vec3::new(8.5,149.,8.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);
    for (p,f) in cases{world.set_block_quiet(p+f.output_offset(),STONE);}
    std::fs::write(&path,save::game_to_bytes(&world,Some(&player),&Default::default())).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a};
    let mut a=open();
    for (p,f) in cases{
        let d=f.output_offset();let q=p+d;
        a.player.pos=Vec3::new(p.x as f32+0.5-2.*d.x as f32,149.,p.z as f32+0.5-2.*d.z as f32);
        let delta=Vec3::new(q.x as f32+0.5,150.5,q.z as f32+0.5)-a.player.eye();
        a.player.yaw=(-delta.x).atan2(-delta.z);a.player.pitch=delta.y.atan2(delta.x.hypot(delta.z));
        let hit=raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap();assert_eq!((hit.block,hit.place_pos()),(q,p));
        a.use_right(true);assert_eq!(hopper_facing(a.world.get_block(p)),Some(f));
        assert!(a.tech.kinetic.nodes[&p].common_hopper_valid(&a.items));
        for endpoint in [q,p+IVec3::new(0,1,0),p+IVec3::new(0,-1,0)]{a.world.set_block_quiet(endpoint,CHEST);a.chests.insert(endpoint,crate::storage::ChestState::new());}
        a.chests.get_mut(&(p+IVec3::new(0,1,0))).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,3));
    }
    assert_eq!(a.survival.inventory.count_item(ITEM_HOPPER),0);
    let (locked,f)=cases[0];let lever=locked+IVec3::new(0,0,1);a.world.set_block_quiet(lever,LEVER_ON);
    assert!(crate::redstone::power_at(&a.world,locked)>0);
    a.player.pos=spawn;
    for _ in 0..12{a.update(0.05);}
    let count=|a:&App,at|a.chests[&at].slots.iter().flatten().map(|s|u32::from(s.count)).sum::<u32>();
    assert_eq!(count(&a,locked+f.output_offset()),0);assert_eq!(count(&a,locked+IVec3::new(0,1,0)),3);
    let snapshot=|a:&App|cases.map(|(p,f)|(hopper_facing(a.world.get_block(p)),a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap(),a.tech.kinetic.nodes[&p].hopper_cooldown,count(a,p+f.output_offset())));
    let before=snapshot(&a);assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(snapshot(&a),before);
    a.world.set_block_quiet(lever,LEVER_OFF);assert_eq!(crate::redstone::power_at(&a.world,locked),0);
    for _ in 0..60{a.update(0.05);}
    for (p,f) in cases{assert_eq!(count(&a,p+f.output_offset()),3);assert_eq!(count(&a,p+IVec3::new(0,-1,0)),0);assert_eq!(count(&a,p+IVec3::new(0,1,0)),0);}
    assert!(a.save_game(),"{}",a.error_message);let final_state=snapshot(&a);drop(a);let mut a=open();assert_eq!(snapshot(&a),final_state);
    // A horizontal output discovers a previously unowned downward peer,
    // and only that peer transfers to its own bottom chest.
    let peer=locked+f.output_offset();let sink=peer+IVec3::new(0,-1,0);
    a.chests.remove(&peer);a.world.set_block_quiet(peer,crate::block::HOPPER);a.tech.ensure_kinetic(peer);
    a.world.set_block_quiet(sink,CHEST);a.chests.insert(sink,crate::storage::ChestState::new());
    a.chests.get_mut(&(locked+IVec3::new(0,1,0))).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,2));
    for _ in 0..45{a.update(0.05);}
    assert!(a.tech.kinetic.nodes[&peer].common_hopper_valid(&items));assert_eq!(count(&a,sink),2);
    assert_eq!(count(&a,locked+IVec3::new(0,-1,0)),0);
    // Real ray opens the five-slot GUI; the comparator reads a
    // side-facing hopper, and breaking yields one block + contents.
    let cmp=lever;a.world.set_block_quiet(cmp,crate::block::comparator_block(1,false,0));
    a.player.pos=Vec3::new(locked.x as f32-1.5,149.,locked.z as f32+0.5);
    let d=Vec3::new(locked.x as f32+0.5,150.8,locked.z as f32+0.5)-a.player.eye();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.grabbed=true;
    assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap().block,locked);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_STONE,6));
    a.use_right(true);assert_eq!(a.hopper_qa_open,Some(locked));
    let layout=a.hopper_qa_layout();assert_eq!(layout.chest_len,5);let center=|(x0,y0,x1,y1):(f32,f32,f32,f32)|((x0+x1)/2.,(y0+y1)/2.);
    a.mouse_ndc=center(layout.inventory[0]);a.ui_click(false);a.mouse_ndc=center(layout.chest[4]);a.ui_click(false);
    assert_eq!(a.tech.kinetic.nodes[&locked].common_hopper_slots().unwrap()[4].unwrap().count,6);
    for _ in 0..8{a.tick_scoped_redstone(0.05);}
    assert_eq!(crate::block::comparator_state(a.world.get_block(cmp)).unwrap().output,1);
    a.close_ui();a.grabbed=true;a.survival.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_IRON_PICKAXE,1));
    a.survival.inventory.set_selected(0);a.mouse_left=true;
    for _ in 0..200{a.break_tick(0.05);if a.world.get_block(locked)==AIR{break;}}
    a.mouse_left=false;assert_eq!(a.world.get_block(locked),AIR);assert!(!a.tech.kinetic.nodes.contains_key(&locked));
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_HOPPER).map(|d|d.stack.count as u32).sum::<u32>(),1);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_STONE).map(|d|d.stack.count as u32).sum::<u32>(),6);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open();assert_eq!(a.world.get_block(locked),AIR);assert_eq!(count(&a,sink),2);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_HOPPER).count(),1);
    println!("COMMON_HOPPER_ORIENTED_APP_OK real_clicks=4 native_claims=4 push_side=4 pull_above=4 below_decoys=4 powered_lock=1 three_reopens=3 item_debits=4 initial_exact_total=12 peer_chain=1 fifth_slot=1 comparator=1 native_break=1 contents_once=1");
}

#[cfg(all(test,feature="qa-common-hopper-chest"))]
#[test]
fn common_hopper_chest_actual_app_real_double_order_and_lazy_single(){
    use crate::{block::{AIR,HOPPER},item::{ITEM_SEEDS,ITEM_COAL,ITEM_STONE},save::PlayerSave,storage::{ChestPose,ChestFacing,ChestHalf,chest_block,ChestState}};
    use std::collections::HashMap;
    let root=std::env::temp_dir().join(format!("tc-native-double-chest-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let hopper=IVec3::new(16,150,8);let l=|y|IVec3::new(15,y,8);let r=|y|IVec3::new(16,y,8);
    let extra=IVec3::new(12,150,5);let top=extra+IVec3::new(0,1,0);let bottom=extra+IVec3::new(0,-1,0);
    let mut w=World::new(73);
    for x in 9..=21{for z in 2..=13{for y in 146..=155{w.set_block_quiet(IVec3::new(x,y,z),if y==146{STONE}else{AIR});}}}
    for y in [149,151]{
        w.set_block_quiet(l(y),chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Left}));
        w.set_block_quiet(r(y),chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Right}));
    }
    // A solid lid above the left source must not inhibit automation.
    w.set_block_quiet(l(152),STONE);w.set_block_quiet(hopper,HOPPER);w.set_block_quiet(extra,HOPPER);
    for at in [top,bottom]{w.set_block_quiet(at,chest_block(ChestPose{facing:ChestFacing::South,half:ChestHalf::Single}));}
    let items=ItemRegistry::new();let mut ch=HashMap::new();
    let mut left_src=ChestState::new();left_src.slots[26]=Some(ItemStack::new(&items,ITEM_SEEDS,1));ch.insert(l(151),left_src);
    let mut right_src=ChestState::new();right_src.slots[0]=Some(ItemStack::new(&items,ITEM_COAL,2));ch.insert(r(151),right_src);
    let mut left_dst=ChestState::new();left_dst.slots.fill(Some(ItemStack::new(&items,ITEM_STONE,64)));left_dst.slots[26]=None;ch.insert(l(149),left_dst);
    let mut right_dst=ChestState::new();right_dst.slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,3));right_dst.slots[1]=Some(ItemStack::new(&items,ITEM_COAL,4));ch.insert(r(149),right_dst);
    let mut extra_src=ChestState::new();extra_src.slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,2));ch.insert(top,extra_src);
    let mut tech=TechState::new();tech.ensure_kinetic(hopper);tech.ensure_kinetic(extra);
    let spawn=Vec3::new(14.5,148.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,crate::survival::SurvivalState::new());
    let(f,t,e,an)=(Default::default(),Default::default(),Default::default(),Default::default());
    let ex=save::SaveExtras{furnaces:&f,chests:&ch,button_timers:&t,enchanting:&e,anvils:&an,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    std::fs::write(&path,save::game_to_bytes_dimensions(73,&w,Some(&player),&ex,&[])).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.eco=None;a};
    let mut a=open();assert!(!a.chests.contains_key(&bottom));for _ in 0..17{a.update(0.05);}
    assert!(a.tech.kinetic.nodes[&hopper].common_hopper_valid(&items)&&a.tech.kinetic.nodes[&extra].common_hopper_valid(&items));
    assert_eq!(a.chests[&l(149)].slots[26].unwrap().item,ITEM_SEEDS);assert_eq!(a.chests[&r(149)].slots[0].unwrap().count,3);
    let clock=a.tech.kinetic.nodes[&hopper].hopper_cooldown;let slots=a.tech.kinetic.nodes[&hopper].common_hopper_slots().unwrap();assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!((a.tech.kinetic.nodes[&hopper].hopper_cooldown,a.tech.kinetic.nodes[&hopper].common_hopper_slots().unwrap()),(clock,slots));
    for _ in 0..50{a.update(0.05);}
    assert!(a.chests[&l(151)].is_empty()&&a.chests[&r(151)].is_empty());
    assert_eq!(a.chests[&l(149)].slots[26],Some(ItemStack::new(&items,ITEM_SEEDS,1)));
    assert_eq!(a.chests[&r(149)].slots[0],Some(ItemStack::new(&items,ITEM_SEEDS,3)));
    assert_eq!(a.chests[&r(149)].slots[1],Some(ItemStack::new(&items,ITEM_COAL,6)));
    assert_eq!(a.chests[&bottom].slots[0],Some(ItemStack::new(&items,ITEM_SEEDS,2)));
    assert_eq!(a.chests[&l(149)].slots[..26].iter().flatten().map(|s|u32::from(s.count)).sum::<u32>(),26*64);
    assert!(a.save_game());drop(a);let a=open();assert_eq!(a.chests[&r(149)].slots[1].unwrap().count,6);assert_eq!(a.chests[&bottom].slots[0].unwrap().count,2);
    println!("COMMON_HOPPER_CHEST_ACTUAL_OK cross_chunk_double=2 canonical_order=1 earlier_empty=1 closed_lid_ignored=1 lazy_single=1 native_auto_claim=2 two_reopens=2 total_preserved=1");
}

#[cfg(all(test,feature="qa-common-hopper-drops"))]
#[test]
fn common_hopper_drops_actual_app_fresh_down_partial_lock_and_reopen(){
    use crate::{block::{AIR,HOPPER,LEVER_ON,LEVER_OFF},item::{ITEM_HOPPER,ITEM_SEEDS,ITEM_COAL,ITEM_STONE},math::Vec3,save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-native-hopper-ground-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let p=IVec3::new(5,150,8);let mut w=World::new(73);
    for x in 1..=13{for z in 2..=13{for y in 149..=154{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    let items=ItemRegistry::new();let mut sv=crate::survival::SurvivalState::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_HOPPER,1));
    let spawn=Vec3::new(5.5,150.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);
    std::fs::write(&path,save::game_to_bytes(&w,Some(&player),&Default::default())).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a};
    let mut a=open();let d=Vec3::new(5.5,149.9,8.5)-a.player.eye();
    a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
    let hit=raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap();assert_eq!(hit.place_pos(),p);
    a.use_right(true);assert_eq!(a.world.get_block(p),HOPPER);assert!(a.tech.kinetic.nodes[&p].common_hopper_valid(&items));assert_eq!(a.survival.inventory.count_item(ITEM_HOPPER),0);
    let at=Vec3::new(5.5,151.15,8.5);
    let mut first_drop=DroppedItem::new(ItemStack::new(&items,ITEM_SEEDS,20),at,Vec3::ZERO);first_drop.pickup_delay=1.4;
    a.drops.push(first_drop);a.drops.push(DroppedItem::new(ItemStack::new(&items,ITEM_COAL,7),Vec3::new(7.5,150.15,8.5),Vec3::ZERO));
    let lever=p+IVec3::new(1,0,0);a.world.set_block_quiet(lever,LEVER_ON);
    a.player.pos=Vec3::new(10.5,150.,5.5);
    for _ in 0..4{a.update(0.05);}
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_SEEDS).count(),1);assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap(),[None;5]);
    a.world.set_block_quiet(lever,LEVER_OFF);a.update(0.05);
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[0],Some(ItemStack::new(&items,ITEM_SEEDS,20)));assert!(!a.drops.iter().any(|d|d.stack.item==ITEM_SEEDS));
    assert!(a.drops.iter().any(|d|d.stack.item==ITEM_COAL&&d.stack.count==7));assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,8);
    // Partial stack fit: existing metadata and entity state are retained.
    let mut slots=[Some(ItemStack::new(&items,ITEM_STONE,64));5];slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,60));
    let node=a.tech.kinetic.nodes.get_mut(&p).unwrap();assert!(node.replace_common_hopper_slots(slots,&items));node.hopper_cooldown=0;
    let mut partial=DroppedItem::new(ItemStack::new(&items,ITEM_SEEDS,10),at,Vec3::new(0.1,0.2,0.3));partial.age=40.;partial.pickup_delay=0.8;a.drops.push(partial);
    a.tick_common_composter_hoppers();let expected=DroppedItem{stack:ItemStack{count:6,..partial.stack},..partial};
    assert_eq!(a.drops.iter().find(|d|d.stack.item==ITEM_SEEDS),Some(&expected));
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[0].unwrap().count,64);
    assert_eq!(a.tech.kinetic.nodes[&p].hopper_cooldown,0);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open();
    assert_eq!(a.drops.iter().find(|d|d.stack.item==ITEM_SEEDS),Some(&expected));
    let node=a.tech.kinetic.nodes.get_mut(&p).unwrap();let mut slots=node.common_hopper_slots().unwrap();slots[4]=None;assert!(node.replace_common_hopper_slots(slots,&items));
    a.tick_common_composter_hoppers();assert!(!a.drops.iter().any(|d|d.stack.item==ITEM_SEEDS));
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[4],Some(ItemStack::new(&items,ITEM_SEEDS,6)));
    assert!(a.save_game());drop(a);let a=open();assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[4].unwrap().count,6);assert!(a.drops.iter().any(|d|d.stack.item==ITEM_COAL&&d.stack.count==7));
    println!("COMMON_HOPPER_DROPS_APP_OK fresh_down_click=1 lock=1 delayed_stack=20 partial=4 remain=6 metadata_exact=1 neighbor_unchanged=1 two_reopens=2 no_duplicate=1");
}

#[cfg(all(test,feature="qa-common-hopper-brewing"))]
#[test]
fn common_hopper_brewing_actual_app_awkward_observer_and_two_reopens(){
    use crate::{block::{AIR,CHEST,HOPPER,BREWING_STAND,LEVER_ON,LEVER_OFF,oriented_hopper},common_hopper::HopperFacing,
        alchemy::{PotionKind,PotionSpec,PotionVariant,potion_item},item::{ITEM_BLAZE_POWDER,ITEM_NETHER_WART},save::PlayerSave};
    use std::collections::HashMap;
    let root=std::env::temp_dir().join(format!("tc-brew-native-hopper-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let p=IVec3::new(8,151,8);let top=p+IVec3::new(0,1,0);let side=p+IVec3::new(-1,0,0);let bottom=p+IVec3::new(0,-1,0);
    let top_src=top+IVec3::new(0,1,0);let side_src=side+IVec3::new(0,1,0);let sink=bottom+IVec3::new(0,-1,0);
    let obs=p+IVec3::new(1,0,0);let cmp=p+IVec3::new(0,0,1);let lever=bottom+IVec3::new(0,0,1);
    let mut w=World::new(73);for x in 2..=13{for z in 3..=13{for y in 147..=155{w.set_block_quiet(IVec3::new(x,y,z),if y==147{STONE}else{AIR});}}}
    for (at,id) in [(p,BREWING_STAND),(top,HOPPER),(side,oriented_hopper(HopperFacing::East)),(bottom,HOPPER),
        (top_src,CHEST),(side_src,CHEST),(sink,CHEST),(obs,crate::observer::block(3,false)),(cmp,crate::block::comparator_block(1,false,0)),(lever,LEVER_ON)]{w.set_block_quiet(at,id);}
    let items=ItemRegistry::new();let chests=HashMap::from([(top_src,crate::storage::ChestState::new()),(side_src,crate::storage::ChestState::new()),(sink,crate::storage::ChestState::new())]);
    let mut tech=TechState::new();for q in [top,bottom,side]{tech.ensure_kinetic(q);}
    assert!(tech.kinetic.nodes.get_mut(&side).unwrap().claim_common_hopper(&items));
    let spawn=Vec3::new(4.5,148.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,crate::survival::SurvivalState::new());
    let(f,t,e,an)=(Default::default(),Default::default(),Default::default(),Default::default());
    let ex=save::SaveExtras{furnaces:&f,chests:&chests,button_timers:&t,enchanting:&e,anvils:&an,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    std::fs::write(&path,save::game_to_bytes_dimensions(73,&w,Some(&player),&ex,&[])).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.eco=None;a};
    let powered=|a:&App|crate::observer::state(a.world.get_block(obs)).unwrap().powered;
    let signal=|a:&App|crate::block::comparator_state(a.world.get_block(cmp)).unwrap().output;
    let water=potion_item(PotionSpec{kind:PotionKind::Water,variant:PotionVariant::Base,splash:false});
    let awkward=potion_item(PotionSpec{kind:PotionKind::Awkward,variant:PotionVariant::Base,splash:false});
    let mut a=open();for _ in 0..12{a.update(0.05);}assert!(!a.brewing.contains_key(&p));assert!(!powered(&a));assert_eq!(signal(&a),0);
    a.chests.get_mut(&top_src).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_NETHER_WART,1));
    a.chests.get_mut(&side_src).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_BLAZE_POWDER,1));
    for _ in 0..25{a.update(0.05);assert!(!powered(&a),"fuel/reagent must not trigger observer");}
    assert_eq!(a.brewing[&p].ingredient.unwrap().item,ITEM_NETHER_WART);assert_eq!(a.brewing[&p].fuel.unwrap().item,ITEM_BLAZE_POWDER);assert_eq!(signal(&a),1);
    a.chests.get_mut(&side_src).unwrap().slots[0]=Some(ItemStack::new(&items,water,1));
    let mut seen=false;for _ in 0..30{a.update(0.05);seen|=powered(&a);}assert!(seen,"bottle insertion pulse");
    assert_eq!(a.brewing[&p].bottles[0].unwrap().item,water);assert!(a.brewing[&p].brew_remaining>0.);assert_eq!(signal(&a),3);
    let before=a.brewing[&p];assert!(a.chests[&sink].is_empty());assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(a.brewing[&p],before);
    for _ in 0..430{a.update(0.05);}assert_eq!(a.brewing[&p].bottles[0].unwrap().item,awkward);
    assert!(a.brewing[&p].ingredient.is_none());assert_eq!(a.brewing[&p].fuel_charges,19);assert!(a.chests[&sink].is_empty());
    assert!(!powered(&a));a.world.set_block_quiet(lever,LEVER_OFF);
    let mut seen=false;for _ in 0..25{a.update(0.05);seen|=powered(&a);}assert!(seen,"bottle extraction pulse");
    assert!(a.brewing[&p].bottles.iter().all(Option::is_none));assert_eq!(signal(&a),0);assert_eq!(a.chests[&sink].slots[0],Some(ItemStack::new(&items,awkward,1)));
    assert!(a.save_game());drop(a);let a=open();assert_eq!(a.brewing[&p].fuel_charges,19);assert_eq!(a.chests[&sink].slots[0].unwrap().item,awkward);
    println!("COMMON_HOPPER_BREWING_APP_OK native_lazy=1 top_reagent=1 side_fuel=1 side_bottle=1 observer_no_fuel_pulse=1 observer_bottle_pulses=2 brew_reopen=1 output_reopen=1 exact_one=1 comparator=0_1_3_0");
}

#[cfg(all(test,feature="qa-common-hopper-dispenser"))]
#[test]
fn common_hopper_dispenser_actual_app_nine_slots_redstone_and_two_reopens(){
    use crate::{block::{AIR,CHEST,HOPPER,LEVER_ON,LEVER_OFF,oriented_hopper},common_hopper::HopperFacing,dispenser::{self,Kind,State},
        item::{ITEM_COAL,ITEM_SEEDS,ITEM_STONE},save::PlayerSave};
    use std::collections::HashMap;
    let root=std::env::temp_dir().join(format!("tc-native-hopper-dispensers-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let h=IVec3::new(5,150,8);let dropper=h+IVec3::new(1,0,0);let dst=dropper+IVec3::new(1,0,0);let src=h+IVec3::new(0,1,0);
    let lever=dropper+IVec3::new(0,0,-1);let cmp=dropper+IVec3::new(0,0,1);
    let out=IVec3::new(10,150,8);let dispenser=out+IVec3::new(0,1,0);let sink=out+IVec3::new(0,-1,0);
    let mut w=World::new(73);for x in 2..=13{for z in 3..=13{for y in 147..=155{w.set_block_quiet(IVec3::new(x,y,z),if y==147{STONE}else{AIR});}}}
    for (at,id) in [(h,oriented_hopper(HopperFacing::East)),(dropper,dispenser::block(State{kind:Kind::Dropper,facing:2,triggered:false})),(dst,CHEST),(src,CHEST),
        (lever,LEVER_OFF),(cmp,crate::block::comparator_block(1,false,0)),(out,HOPPER),(dispenser,dispenser::block(State{kind:Kind::Dispenser,facing:0,triggered:false})),(sink,CHEST)]{w.set_block_quiet(at,id);}
    let items=ItemRegistry::new();
    let mut chests=HashMap::from([(src,crate::storage::ChestState::new()),(dst,crate::storage::ChestState::new()),(sink,crate::storage::ChestState::new())]);
    chests.get_mut(&src).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_COAL,3));
    assert!(dispenser::prepare_inventory_slot_qa(&mut w,dispenser,0,ItemStack::new(&items,ITEM_STONE,2),&items));
    assert!(dispenser::prepare_inventory_slot_qa(&mut w,dispenser,8,ItemStack::new(&items,ITEM_SEEDS,1),&items));
    let mut tech=TechState::new();tech.ensure_kinetic(h);tech.ensure_kinetic(out);assert!(tech.kinetic.nodes.get_mut(&h).unwrap().claim_common_hopper(&items));
    let spawn=Vec3::new(4.5,148.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,crate::survival::SurvivalState::new());
    let(f,t,e,an)=(Default::default(),Default::default(),Default::default(),Default::default());
    let ex=save::SaveExtras{furnaces:&f,chests:&chests,button_timers:&t,enchanting:&e,anvils:&an,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    std::fs::write(&path,save::game_to_bytes_dimensions(73,&w,Some(&player),&ex,&[])).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.eco=None;a};
    let mut a=open();for _ in 0..12{a.update(0.05);}
    assert!(a.tech.kinetic.nodes[&out].common_hopper_valid(&items));assert!(a.world.dispensers.inventories[&dropper].slots[0].is_some());
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open();
    for _ in 0..60{a.update(0.05);}
    assert_eq!(dispenser::inventory_slot_qa(&a.world,dropper,0),Some(ItemStack::new(&items,ITEM_COAL,3)));
    assert!(a.world.dispensers.inventories[&dispenser].slots.iter().all(Option::is_none));
    assert_eq!(a.chests[&sink].slots[0],Some(ItemStack::new(&items,ITEM_STONE,2)));assert_eq!(a.chests[&sink].slots[1],Some(ItemStack::new(&items,ITEM_SEEDS,1)));
    assert_eq!(crate::block::comparator_state(a.world.get_block(cmp)).unwrap().output,1);
    for expected in 1..=3{
        a.world.set_block_quiet(lever,LEVER_ON);a.redstone.notify(lever);for _ in 0..12{a.update(0.05);}
        assert_eq!(a.chests[&dst].slots[0].unwrap().count,expected);
        a.world.set_block_quiet(lever,LEVER_OFF);a.redstone.notify(lever);for _ in 0..8{a.update(0.05);}
    }
    assert_eq!(crate::block::comparator_state(a.world.get_block(cmp)).unwrap().output,0);
    assert!(a.world.dispensers.inventories[&dropper].slots.iter().all(Option::is_none));assert!(a.chests[&src].is_empty());
    assert!(a.save_game());drop(a);let a=open();assert_eq!(a.chests[&dst].slots[0].unwrap().count,3);assert_eq!(a.chests[&sink].slots[1].unwrap().count,1);
    println!("COMMON_HOPPER_DISPENSER_APP_OK side_dropper=3 lower_dispenser=3 ninth_slot=1 actual_redstone_pulses=3 comparator_rise_fall=1 two_reopens=2 no_duplicate=1");
}
