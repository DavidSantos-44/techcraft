//! Actual App input/tick/owner adapter for a disposable signed test room.
//! Compiled only in tests with qa-pearl-kinematics. Ordinary play, renderer,
//! gateway routing and disk formats do not change. No flight may be saved,
//! reloaded or moved to another dimension until an explicit archive exists.
use super::*;
use crate::{damage_window::DamageWindow,pearl_kinematics::{Flight,Cooldown,Impact,SegmentContact,resident_contact,apply_fall_damage_qa}};
const SEED:u64=910121;
const SLUG:&str="qa-pearl-clock";
const ROOT:&str="qa-pearl-root.txt";
const ROOM:&str="qa-pearl-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA PEARL ROOT 1\n";
const ROOM_MAGIC:&[u8]=b"TECHCRAFT QA PEARL ROOM 1\n";
const MARK:[(IVec3,crate::block::BlockId);3]=[
    (IVec3::new(1,141,1),crate::block::GOLD_BLOCK),
    (IVec3::new(2,141,1),crate::block::EMERALD_BLOCK),
    (IVec3::new(3,141,1),crate::block::DIAMOND_BLOCK)];
fn scope(w:&World)->bool{
    w.seed==SEED && w.dimension==Dimension::Overworld
        && MARK.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}
fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(path)else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,bytes:&[u8])->bool{
    real(path,false)&&std::fs::metadata(path).is_ok_and(|m|m.len()==bytes.len()as u64)
        &&std::fs::read(path).ok().as_deref()==Some(bytes)
}
fn v64(v:Vec3)->[f64;3]{[v.x as f64,v.y as f64,v.z as f64]}
fn v32(v:[f64;3])->Vec3{Vec3::new(v[0]as f32,v[1]as f32,v[2]as f32)}
#[derive(Default)]
pub(super) struct Trial{
    flights:Vec<Flight>,
    clock:f64,
    cooldown:Cooldown,
    damage:DamageWindow,
    // QA uses a deterministic independent stream; Java RNG sequence
    // and its persistence are explicitly not being claimed.
    rng:u64,
    ticks:u64,
}
impl Trial{
    pub(super) fn open(root:&Path,path:&Path,world:&World)->Option<Self>{
        let dir=root.join("mundos").join(SLUG);
        if !scope(world)||!real(root,true)||!real(&root.join("mundos"),true)||!real(&dir,true)||!real(path,false)
            ||!marker(&root.join(ROOT),ROOT_MAGIC)||!marker(&dir.join(ROOM),ROOM_MAGIC){return None;}
        if path.canonicalize().ok()?!=dir.join(crate::shell::WORLD_SAVE_FILE).canonicalize().ok()?{return None;}
        Some(Self{rng:SEED,..Self::default()})
    }
    pub(super) fn has_flights(&self)->bool{!self.flights.is_empty()}
    fn sample(&mut self)->f64{
        self.rng=self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.rng>>11)as f64/(1u64<<53)as f64
    }
}
impl App{
    pub(super) fn pearl_test_throw(&mut self){
        if !scope(&self.world)||self.survival.is_dead()||self.player.seated
            ||!self.held_stack().is_some_and(|s|s.item==ITEM_ENDER_PEARL&&s.count>0){return;}
        let Some(t)=self.pearl_test.as_mut()else{return;};
        if !t.cooldown.ready()||t.flights.len()>=16{return;}
        // Build the candidate before debiting inventory. The engine eye
        // anchor is used here; exact Java spawn anchor needs separate proof.
        let mut samples=[0.;6];
        for sample in &mut samples{*sample=t.sample();}
        let Some(f)=Flight::launch(v64(self.player.eye()),v64(self.player.look_dir()),samples,
            v64(self.player.vel*0.05),self.player.on_ground)else{return;};
        if !self.survival.mode.is_creative()&&!self.survival.inventory.consume_from(self.survival.inventory.selected,1){return;}
        assert!(t.cooldown.start());
        t.flights.push(f);
    }
    pub(super) fn pearl_test_tick(&mut self,dt:f32){
        let Some(mut t)=self.pearl_test.take()else{return;};
        if scope(&self.world)&&dt.is_finite()&&dt>0.{
            t.clock+=f64::from(dt.min(0.25));
            while t.clock+1e-8>=0.05{
                t.clock=(t.clock-0.05).max(0.);
                t.ticks+=1;
                t.cooldown.tick();t.damage.tick();
                let flights=std::mem::take(&mut t.flights);
                for f in flights{
                    if self.survival.is_dead(){continue;}
                    match resident_contact(&self.world,f,&self.mobs){
                        SegmentContact::Clear(next)=>t.flights.push(next),
                        // No synthetic wall or owner teleport on missing data.
                        // Gateway/hanging effects are not proven yet, so retain
                        // the flight instead of silently resolving them.
                        SegmentContact::Pending(_)|SegmentContact::Gateway(_)|SegmentContact::Hanging(_)=>t.flights.push(f),
                        SegmentContact::Block(_)|SegmentContact::Mob(_)=>{
                            if let Impact::OwnerTeleport{destination,retained_motion,raw_fall_damage,..}=f.impact(true,v64(self.player.vel)){
                                self.swim_audio.reset();
                                self.player.pos=v32(destination);
                                self.player.vel=v32(retained_motion);
                                self.fall_peak_y=self.player.pos.y;
                                apply_fall_damage_qa(&mut self.survival,&mut t.damage,raw_fall_damage,0);
                            }
                        }
                        SegmentContact::Invalid=>{} // never fabricates an impact
                    }
                }
            }
        }
        self.pearl_test=Some(t);
    }
}
struct Scratch(std::path::PathBuf);
impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn fixture()->(App,Scratch,std::path::PathBuf,Vec<u8>){
    let root=std::env::temp_dir().join(format!("tc-pearl-app-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let cleanup=Scratch(root.clone());
    let room=root.join("mundos").join(SLUG);std::fs::create_dir_all(&room).unwrap();
    let path=room.join(crate::shell::WORLD_SAVE_FILE);
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(SEED);a.base_seed=SEED;a.eco=None;
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for(p,b)in MARK{a.world.set_block_quiet(p,b);}
    for z in 1..5 {for y in 80..85{a.world.set_block_quiet(IVec3::new(8,y,z),crate::block::STONE);}}
    a.player=Player::new(Vec3::new(2.5,80.,2.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;
    a.player.on_ground=true;a.screen=ShellScreen::Playing;
    a.survival=SurvivalState::new();a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_ENDER_PEARL,3));
    a.current_world=Some(WorldEntry{name:"QA perola".into(),slug:SLUG.into(),dir:room.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
    assert!(a.save_game(),"{}",a.error_message);
    std::fs::write(root.join(ROOT),ROOT_MAGIC).unwrap();
    std::fs::write(room.join(ROOM),ROOM_MAGIC).unwrap();
    let original=std::fs::read(&path).unwrap();
    (a,cleanup,path,original)
}
#[test]
fn pearl_clock_app_real_input_tick_impact_and_reopen(){
    let(mut a,root,path,original)=fixture();
    // Same signed world without injected QA root is ordinary play.
    a.load_save_in_preview_scope(&path,None).unwrap();
    assert!(a.pearl_test.is_none());
    a.pearl_test_root=Some(root.0.clone());
    a.load_save_in_preview_scope(&path,None).unwrap();
    assert!(a.pearl_test.is_some());
    a.player.vel=Vec3::new(0.3,0.0,0.2);a.player.on_ground=true;
    let original_vel=a.player.vel;
    let mut armor=ItemStack::new(&a.items,crate::item::ITEM_IRON_CHESTPLATE,1);
    armor.enchants.set(crate::enchant::Enchantment::Protection,2);
    a.survival.armor[1]=Some(armor);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    let flight=a.pearl_test.as_ref().unwrap().flights[0];
    assert!(flight.motion[0]>1.45 && flight.motion[0]<1.56);
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    assert_eq!(a.pearl_test.as_ref().unwrap().flights.len(),1);
    assert!(!a.save_game());assert!(a.load_save_in_preview_scope(&path,None).is_err());
    assert_eq!(std::fs::read(&path).unwrap(),original);
    a.tick_projectiles(0.02,false);assert_eq!(a.pearl_test.as_ref().unwrap().flights[0],flight);
    a.tick_projectiles(0.03,false);
    assert_eq!(a.pearl_test.as_ref().unwrap().flights[0],flight.advance_clear(false).unwrap());
    let mut last=flight;
    for _ in 0..10{
        if !a.pearl_test.as_ref().unwrap().has_flights(){break;}
        last=a.pearl_test.as_ref().unwrap().flights[0];
        a.tick_projectiles(0.05,false);
    }
    assert!(!a.pearl_test.as_ref().unwrap().has_flights());
    assert_eq!(a.player.pos,v32(last.position));
    assert_eq!(a.player.vel,original_vel);assert_eq!(a.fall_peak_y,a.player.pos.y);
    assert!((a.survival.health-15.4).abs()<1e-5);assert_eq!(a.survival.armor[1],Some(armor));
    while a.pearl_test.as_ref().unwrap().cooldown.remaining()>1{a.tick_projectiles(0.05,false);}
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    a.tick_projectiles(0.05,false);assert_eq!(a.pearl_test.as_ref().unwrap().cooldown.remaining(),0);
    assert!(a.save_game(),"{}",a.error_message);
    a.load_save_in_preview_scope(&path,None).unwrap();
    assert_eq!(a.pearl_test.as_ref().unwrap().cooldown.remaining(),0);
    assert!((a.survival.health-15.4).abs()<1e-5);
    assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    assert_eq!(a.survival.armor[1],Some(armor));
    // Negative scope: wrong marker must leave ordinary path off.
    std::fs::write(root.0.join(ROOT),b"wrong").unwrap();
    a.load_save_in_preview_scope(&path,None).unwrap();assert!(a.pearl_test.is_none());
    println!("PEARL_CLOCK_APP_OK signed=1 ordinary_off=1 debit=1 duplicate=0 frame_split=1 contact_pre_move=1 velocity=1 damage=4.6 wear=0 cooldown20=1 flight_save_load_refused=2 settled_reopen=1 bad_marker=1");
}

#[test]
fn pearl_clock_app_creative_mob_and_missing_boundary(){
    let(mut a,root,path,original)=fixture();
    a.pearl_test=Trial::open(&root.0,&path,&a.world);
    assert!(a.pearl_test.is_some());
    a.survival.mode=GameMode::Creative;
    let mob=Mob::new(MobKind::Cow,Vec3::new(5.0,80.5,2.5),53);
    let mob_health=mob.health;
    a.mobs=vec![mob];
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),3);
    let mut last=a.pearl_test.as_ref().unwrap().flights[0];
    for _ in 0..7{
        if !a.pearl_test.as_ref().unwrap().has_flights(){break;}
        last=a.pearl_test.as_ref().unwrap().flights[0];
        a.tick_projectiles(0.05,false);
    }
    assert!(!a.pearl_test.as_ref().unwrap().has_flights());
    assert_eq!(a.player.pos,v32(last.position));
    assert!(a.player.pos.x<5.0);
    assert_eq!(a.mobs[0].health,mob_health);assert_eq!(a.survival.health,20.);
    // Force an already launched flight towards absent data. This is
    // the exact pending branch of the App tick, not an invented hit.
    let p=Flight::new([15.5,81.0,2.5],[1.5,0.,0.]).unwrap();
    assert!(!a.world.is_resident(IVec3::new(16,81,2)));
    a.pearl_test.as_mut().unwrap().flights.push(p);
    let owner=(a.player.pos,a.player.vel,a.survival.health);
    a.tick_projectiles(0.05,false);
    assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[p]);
    assert_eq!((a.player.pos,a.player.vel,a.survival.health),owner);
    assert!(!a.save_game());
    assert_eq!(std::fs::read(&path).unwrap(),original);
    println!("PEARL_CLOCK_APP_CREATIVE_OK mob=1 mob_damage=0 owner_damage=0 debit=0 pending=1 source_unchanged=1");
}
