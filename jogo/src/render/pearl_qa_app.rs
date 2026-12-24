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
    #[cfg(feature="qa-pearl-flight-envelope")] archived_flights:Vec<Flight>,
    #[cfg(feature="qa-pearl-runtime")] render_prev:Vec<[f64;3]>,
}
impl Trial{
    pub(super) fn open(root:&Path,path:&Path,world:&World)->Option<Self>{
        if !scope(world)||!Self::matches_path(root,path){return None;}
        Some(Self{rng:SEED,..Self::default()})
    }
    fn matches_path(root:&Path,path:&Path)->bool{
        let dir=root.join("mundos").join(SLUG);
        real(root,true)&&real(&root.join("mundos"),true)&&real(&dir,true)&&real(path,false)
            &&marker(&root.join(ROOT),ROOT_MAGIC)&&marker(&dir.join(ROOM),ROOM_MAGIC)
            &&path.canonicalize().ok().zip(dir.join(crate::shell::WORLD_SAVE_FILE).canonicalize().ok()).is_some_and(|(a,b)|a==b)
    }
    pub(super) fn has_flights(&self)->bool{!self.flights.is_empty()}
    #[cfg(feature="qa-pearl-flight-envelope")]
    pub(super) fn has_unarchived_flights(&self)->bool{self.has_flights()&&self.flights!=self.archived_flights}
    #[cfg(not(feature="qa-pearl-flight-envelope"))]
    pub(super) fn has_unarchived_flights(&self)->bool{self.has_flights()}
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
        #[cfg(feature="qa-pearl-runtime")] t.render_prev.push(f.position);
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
                #[cfg(feature="qa-pearl-runtime")] t.render_prev.clear();
                t.flights.retain_mut(|f|{
                    if self.survival.is_dead(){return false;}
                    #[cfg(feature="qa-pearl-runtime")] let prior=f.position;
                    let keep=match resident_contact(&self.world,*f,&self.mobs){
                        SegmentContact::Clear(next)=>{*f=next;true},
                        // No synthetic wall or owner teleport on missing data.
                        // Gateway/hanging effects are not proven yet, so retain
                        // the flight instead of silently resolving them.
                        SegmentContact::Pending(_)|SegmentContact::Gateway(_)|SegmentContact::Hanging(_)=>true,
                        SegmentContact::Block(_)|SegmentContact::Mob(_)=>{
                            if let Impact::OwnerTeleport{destination,retained_motion,raw_fall_damage,..}=f.impact(true,v64(self.player.vel)){
                                self.swim_audio.reset();
                                self.player.pos=v32(destination);
                                self.player.vel=v32(retained_motion);
                                self.fall_peak_y=self.player.pos.y;
                                apply_fall_damage_qa(&mut self.survival,&mut t.damage,raw_fall_damage,0);
                            }
                            false
                        }
                        SegmentContact::Invalid=>false // never fabricates an impact
                    };
                    #[cfg(feature="qa-pearl-runtime")] if keep{t.render_prev.push(prior);}
                    keep
                });
            }
        }
        self.pearl_test=Some(t);
    }
}
#[cfg(test)]
struct Scratch(std::path::PathBuf);
#[cfg(test)]
impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
#[cfg(test)]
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
#[cfg(not(feature="qa-pearl-flight-envelope"))]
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
#[cfg(not(feature="qa-pearl-flight-envelope"))]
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

/// The distinct QA envelope never allocates a DVXL version and is not
/// accepted by the common reader. It contains the complete unchanged
/// ordinary snapshot plus ordered double-precision flight records.
#[cfg(feature="qa-pearl-flight-envelope")]
mod flight_envelope {
    use super::*;
    const MAGIC:&[u8;4]=b"PRL1";
    const LIMIT:usize=32*1024*1024;
    const RECORD:usize=48;
    const HEADER:usize=12;
    fn valid(f:Flight)->bool{
        Flight::new(f.position,f.motion).is_some()
            && f.position[0].abs()<=30_000_000. && f.position[2].abs()<=30_000_000.
            && (0.0..f64::from(crate::chunk::WORLD_HEIGHT)).contains(&f.position[1])
            && f.motion.iter().all(|v|v.abs()<=16.)
    }
    fn wrap(base:&[u8],flights:&[Flight])->Result<Vec<u8>,String>{
        if base.len()>LIMIT||flights.len()>16||flights.iter().any(|&f|!valid(f)){return Err("Estado de pérola QA inválido".into());}
        if flights.is_empty(){return Ok(base.to_vec());}
        let mut bytes=Vec::with_capacity(HEADER+flights.len()*RECORD+base.len()+4);
        bytes.extend(MAGIC);
        bytes.extend((base.len()as u32).to_le_bytes());
        bytes.extend((flights.len()as u32).to_le_bytes());
        for f in flights{for x in f.position.into_iter().chain(f.motion){bytes.extend(x.to_le_bytes());}}
        bytes.extend(base);
        bytes.extend(crate::texpack::crc32(&bytes).to_le_bytes());
        Ok(bytes)
    }
    fn split(bytes:&[u8])->Result<(&[u8],Vec<Flight>),String>{
        if !bytes.starts_with(MAGIC){
            if bytes.len()>LIMIT{return Err("Snapshot QA grande demais".into());}
            return Ok((bytes,Vec::new()));
        }
        if bytes.len()<HEADER+4{return Err("Envelope de pérola truncado".into());}
        let base_len=u32::from_le_bytes(bytes[4..8].try_into().unwrap())as usize;
        let n=u32::from_le_bytes(bytes[8..12].try_into().unwrap())as usize;
        if base_len>LIMIT||n==0||n>16{return Err("Limite de envelope de pérola".into());}
        let off=HEADER+n*RECORD;
        if off+base_len+4!=bytes.len(){return Err("Comprimento de envelope de pérola inválido".into());}
        let body=&bytes[..bytes.len()-4];
        if crate::texpack::crc32(body)!=u32::from_le_bytes(bytes[bytes.len()-4..].try_into().unwrap()){
            return Err("Checksum de pérola inválido".into());
        }
        let mut fs=Vec::with_capacity(n);
        for record in bytes[HEADER..off].chunks_exact(RECORD){
            let a:[f64;6]=std::array::from_fn(|i|f64::from_le_bytes(record[i*8..(i+1)*8].try_into().unwrap()));
            let f=Flight{position:a[..3].try_into().unwrap(),motion:a[3..].try_into().unwrap()};
            if !valid(f){return Err("Trajetória de pérola inválida".into());}
            fs.push(f);
        }
        Ok((&bytes[off..off+base_len],fs))
    }
    fn read_bounded(path:&Path)->Result<Vec<u8>,String>{
        use std::io::Read;
        let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
        let max=(LIMIT+HEADER+16*RECORD+4)as u64;
        if file.metadata().map_err(|e|e.to_string())?.len()>max{return Err("Snapshot QA grande demais".into());}
        let mut bytes=Vec::new();file.take(max+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
        if bytes.len()as u64>max{return Err("Snapshot QA grande demais".into());}
        Ok(bytes)
    }
    fn checked_game(bytes:&[u8])->Result<(save::SaveGame,Vec<Flight>),String>{
        let (base,flights)=split(bytes)?;
        let game=save::game_from_bytes(base).map_err(|e|e.to_string())?;
        if game.base_seed!=SEED||game.dimension!=Dimension::Overworld||!scope(&game.world)||game.player.is_none()
            ||game.endgame.projectiles.iter().any(|p|p.kind==ProjectileKind::Pearl)
            ||game.others.iter().any(|d|d.endgame.projectiles.iter().any(|p|p.kind==ProjectileKind::Pearl)){
            return Err("Snapshot não pertence à bancada de pérola".into());
        }
        Ok((game,flights))
    }
    impl Trial{
        #[cfg(feature="qa-pearl-runtime")]
        pub(in crate::render) fn claims_path(root:&Path,path:&Path)->bool{Self::matches_path(root,path)}
        /// Identify the designated room without trusting its marker or
        /// following the save file itself. A damaged room must fail
        /// closed rather than silently loading as ordinary gameplay.
        pub(in crate::render) fn is_room_path(root:&Path,path:&Path)->bool{
            if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE){return false;}
            let Some(dir)=path.parent()else{return false;};
            if dir.file_name().and_then(|n|n.to_str())!=Some(SLUG){return false;}
            dir.parent().and_then(|d|d.canonicalize().ok()).zip(root.join("mundos").canonicalize().ok())
                .is_some_and(|(a,b)|a==b)
        }
        pub(in crate::render) fn read(root:&Path,path:&Path)->Result<(save::SaveGame,Self),String>{
            if !Self::matches_path(root,path){return Err("Raiz QA de pérola não autenticada".into());}
            let (game,flights)=checked_game(&read_bounded(path)?)?;
            let mut trial=Self::open(root,path,&game.world).ok_or("Bancada de pérola inválida")?;
            trial.archived_flights=flights.clone();
            #[cfg(feature="qa-pearl-runtime")] {trial.render_prev=flights.iter().map(|f|f.position).collect();}
            trial.flights=flights;
            // Cooldown, damage window and fractional frame clock are
            // transient; previously launched trajectories remain exact.
            Ok((game,trial))
        }
        pub(in crate::render) fn persist(&mut self,root:&Path,path:&Path,base:&[u8])->Result<(),String>{
            use std::io::Write;
            if !Self::matches_path(root,path){return Err("Raiz QA de pérola não autenticada".into());}
            let old=read_bounded(path)?;
            let _=checked_game(&old)?; // never replace a corrupt or foreign original
            let bytes=wrap(base,&self.flights)?;
            if checked_game(&bytes)?.1!=self.flights{return Err("Trajetória não reabre exatamente".into());}
            let tmp=path.with_extension("pearl-qa.tmp");
            let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e|e.to_string())?;
            let written=file.write_all(&bytes).and_then(|_|file.sync_all());drop(file);
            let result=written.map_err(|e|e.to_string()).and_then(|_|{
                if !Self::matches_path(root,path)||read_bounded(path)?!=old{return Err("Snapshot anterior mudou".into());}
                std::fs::rename(&tmp,path).map_err(|e|e.to_string())
            });
            if result.is_err(){let _=std::fs::remove_file(&tmp);}
            result?;
            self.archived_flights=self.flights.clone();
            Ok(())
        }
    }
    #[test]
    fn pearl_gateway_unresolved_retains_flight_across_real_app_reopens() {
        let(mut a,root,path,original)=fixture();
        a.pearl_test_root=Some(root.0.clone());
        a.load_save_in_preview_scope(&path,None).unwrap();
        assert!(a.pearl_test.is_some());
        a.player.on_ground=true;a.use_right(true);a.use_right(true);
        assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
        assert_eq!(a.pearl_test.as_ref().unwrap().flights.len(),1);
        let initial=a.pearl_test.as_ref().unwrap().flights[0];
        // Find the real first wall contact of this actual throw. Only
        // replace that one voxel: no synthetic flight or arbitrary ray.
        let mut expected=initial;
        let cell=loop{
            match resident_contact(&a.world,expected,&a.mobs){
                SegmentContact::Clear(next)=>{expected=next;assert!(expected.position[0]<9.);},
                SegmentContact::Block(hit)=>break hit.block,
                _=>panic!("fixture must hit its stone wall"),
            }
        };
        assert_eq!(a.world.get_block(cell),crate::block::STONE);
        a.world.set_block_quiet(cell,crate::block::END_GATEWAY);
        // This Overworld fake has NO authenticated Java exit record.
        // Both false transfer and false ordinary hit must be refused.
        assert!(matches!(resident_contact(&a.world,expected,&a.mobs),SegmentContact::Gateway(hit) if hit.block==cell));
        let owner=(a.world.dimension,a.player.pos,a.player.vel,a.survival.health);
        for _ in 0..20{a.tick_projectiles(0.05,false);}
        assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[expected]);
        assert_eq!(a.pearl_test.as_ref().unwrap().cooldown.remaining(),0);
        assert_eq!((a.world.dimension,a.player.pos,a.player.vel,a.survival.health),owner);
        assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
        assert_eq!(std::fs::read(&path).unwrap(),original);
        for _ in 0..2{
            assert!(a.save_game(),"{}",a.error_message);
            let archived=std::fs::read(&path).unwrap();
            let(base,fs)=split(&archived).unwrap();
            assert_eq!(fs,&[expected]);assert!(save::load_game(&path).is_err());
            let stored=save::game_from_bytes(base).unwrap();
            assert_eq!(stored.world.get_block(cell),crate::block::END_GATEWAY);
            assert_eq!(stored.player.unwrap().survival.inventory.count_item(ITEM_ENDER_PEARL),2);
            a.load_save_in_preview_scope(&path,None).unwrap();
            for _ in 0..4{a.tick_projectiles(0.05,false);}
            assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[expected]);
            assert_eq!((a.world.dimension,a.player.pos,a.player.vel,a.survival.health),owner);
        }
        // If the unknown gateway is removed/replaced by known geometry,
        // exactly one genuine impact can now resolve the original flight.
        a.world.set_block_quiet(cell,crate::block::STONE);
        a.tick_projectiles(0.05,false);
        assert!(!a.pearl_test.as_ref().unwrap().has_flights());
        assert_eq!(a.player.pos,v32(expected.position));assert_eq!(a.survival.health,15.);
        a.tick_projectiles(0.25,false);
        assert_eq!(a.survival.health,15.);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
        assert!(a.save_game());assert!(save::load_game(&path).is_ok());
        a.load_save_in_preview_scope(&path,None).unwrap();
        assert!(!a.pearl_test.as_ref().unwrap().has_flights());
        assert_eq!(a.survival.health,15.);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
        println!("PEARL_GATEWAY_REFUSAL_APP_OK fake_gateway=1 unresolved=1 owner_unchanged=1 reopens=2 exact_flight=2 debit=1 ordinary_refused=2 cooldown20=1 terminal_known=1 impact5_once=1 settled_plain=1");
    }

    #[test]
    fn pearl_envelope_two_real_app_reopens_and_rejects_foreign_data(){
        let(mut a,root,path,original)=fixture();
        a.pearl_test_root=Some(root.0.clone());
        a.load_save_in_preview_scope(&path,None).unwrap();assert!(a.pearl_test.is_some());
        a.player.on_ground=true;a.use_right(true);
        let initial=a.pearl_test.as_ref().unwrap().flights[0];
        assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
        assert!(a.load_save_in_preview_scope(&path,None).is_err());assert_eq!(std::fs::read(&path).unwrap(),original);
        assert!(a.save_game(),"{}",a.error_message);
        let archived=std::fs::read(&path).unwrap();
        assert!(archived.starts_with(MAGIC));
        assert!(save::load_game(&path).is_err()); // never normal DVXL
        let(base,fs)=split(&archived).unwrap();assert_eq!(fs,&[initial]);
        assert_eq!(save::game_from_bytes(base).unwrap().player.unwrap().survival.inventory.count_item(ITEM_ENDER_PEARL),2);
        let (_,mut invalid_trial)=Trial::read(&root.0,&path).unwrap();
        invalid_trial.flights[0].motion[0]=f64::NAN;
        assert!(invalid_trial.persist(&root.0,&path,base).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),archived);
        let (_,mut valid_trial)=Trial::read(&root.0,&path).unwrap();
        let occupied_temp=path.with_extension("pearl-qa.tmp");
        std::fs::write(&occupied_temp,b"existing temp").unwrap();
        assert!(valid_trial.persist(&root.0,&path,base).is_err());
        assert_eq!(std::fs::read(&occupied_temp).unwrap(),b"existing temp");
        assert_eq!(std::fs::read(&path).unwrap(),archived);
        std::fs::remove_file(occupied_temp).unwrap();
        let mut bad=archived.clone();bad[HEADER]^=1;assert!(split(&bad).is_err());
        assert!(split(&archived[..archived.len()-1]).is_err());
        let mut bad=archived.clone();bad[HEADER..HEADER+8].copy_from_slice(&f64::NAN.to_le_bytes());
        let crc=crate::texpack::crc32(&bad[..bad.len()-4]);let n=bad.len();bad[n-4..].copy_from_slice(&crc.to_le_bytes());assert!(split(&bad).is_err());
        let other=root.0.join("mundos").join("outra");std::fs::create_dir(&other).unwrap();
        std::fs::copy(&path,other.join(crate::shell::WORLD_SAVE_FILE)).unwrap();
        std::fs::write(other.join(ROOM),ROOM_MAGIC).unwrap();
        assert!(Trial::read(&root.0,&other.join(crate::shell::WORLD_SAVE_FILE)).is_err());
        a.load_save_in_preview_scope(&path,None).unwrap();
        assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[initial]);assert_eq!(a.pearl_test.as_ref().unwrap().cooldown.remaining(),0);
        a.tick_projectiles(0.05,false);
        let next=initial.advance_clear(false).unwrap();
        assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[next]);
        assert!(a.load_save_in_preview_scope(&path,None).is_err());
        assert!(a.save_game());a.load_save_in_preview_scope(&path,None).unwrap();
        assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[next]);
        let mut last=next;
        for _ in 0..10{if !a.pearl_test.as_ref().unwrap().has_flights(){break;}
            last=a.pearl_test.as_ref().unwrap().flights[0];a.tick_projectiles(0.05,false);}
        assert!(!a.pearl_test.as_ref().unwrap().has_flights());assert_eq!(a.player.pos,v32(last.position));
        assert_eq!(a.survival.health,15.);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
        assert!(a.save_game());let plain=std::fs::read(&path).unwrap();assert!(!plain.starts_with(MAGIC));
        assert!(save::load_game(&path).is_ok());a.load_save_in_preview_scope(&path,None).unwrap();
        assert!(!a.pearl_test.as_ref().unwrap().has_flights());assert_eq!(a.survival.health,15.);
        let marker_path=path.parent().unwrap().join(ROOM);
        std::fs::write(&marker_path,b"wrong").unwrap();
        assert!(a.load_save_in_preview_scope(&path,None).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),plain);
        std::fs::write(marker_path,ROOM_MAGIC).unwrap();
        println!("PEARL_ENVELOPE_APP_OK reopens_in_flight=2 exact_records=2 transient_cooldown=1 debit=1 impact=1 duplicate=0 ordinary_refused=1 corruption=3 foreign=1 write_refused=2 source_unchanged=2 unsaved_load_refused=2 settled_plain=1");
    }
}

#[cfg(feature="qa-pearl-runtime")]
impl App {
    pub(super) fn pearl_qa_owner_dead(&mut self){
        if let Some(t)=self.pearl_test.as_mut(){
            // The signed arena does not retain flights belonging to a
            // dead owner. No owner can be synthesized after respawn.
            t.flights.clear();t.render_prev.clear();
        }
    }
    pub(super) fn pearl_qa_vertices(&self,out:&mut Vec<GpuVertex>,view:Option<&Frustum>){
        let Some(t)=self.pearl_test.as_ref()else{return;};
        if t.flights.is_empty(){return;}
        let atlas=crate::viewmodel::sprite_atlas();
        let limit=self.gfx.as_ref().map_or(u32::MAX,|g|g.drop_layer_limit);
        let tile=atlas.drop_layers.get(&ITEM_ENDER_PEARL).copied().filter(|&t|u32::from(t)<limit)
            .or_else(||atlas.itens.get(&ITEM_ENDER_PEARL).and_then(|s|u16::try_from(s.camada).ok()))
            .unwrap_or(crate::texture::TILE_ENDER_PEARL);
        let fwd=self.player.look_dir();
        let(s,c)=self.player.yaw.sin_cos();
        let side=Vec3::new(c,0.,-s)*0.14;
        let up=Vec3::new(c,0.,-s).cross(fwd)*0.14;
        let alpha=(t.clock/0.05).clamp(0.,1.);
        for(i,p)in t.flights.iter().enumerate(){
            let prev=t.render_prev.get(i).copied().unwrap_or(p.position);
            let center=v32(std::array::from_fn(|k|prev[k]+(p.position[k]-prev[k])*alpha));
            if view.is_some_and(|v|outside_entity_sides(v,center,0.25)){continue;}
            // Flat, camera-facing use of the same item sprite already
            // baked from the player's local installation. No new asset.
            let corners=[center-side-up,center+side-up,center+side+up,center-side+up];
            let uv=[[0.,1.],[1.,1.],[1.,0.],[0.,0.]];
            let light=self.light_at(center);
            for(sign,order)in [(1.,[0,1,2,0,2,3]),(-1.,[0,2,1,0,3,2])]{
                for j in order{let p=corners[j];out.push(GpuVertex{
                    position:[p.x,p.y,p.z],normal:[-fwd.x*sign,-fwd.y*sign,-fwd.z*sign],
                    color:[1.;4],uv:uv[j],tile:u32::from(tile),light
                });}
            }
        }
    }
}
/// Explicit headless process probe. Executable main must already have
/// authenticated the T binding. It never creates worlds or selects a
/// path from environment/arguments; the disposable room is fixed.
#[cfg(feature="qa-pearl-runtime")]
#[doc(hidden)]
pub fn pearl_process_probe()->Result<(),String>{
    let root=crate::launch_root::authenticated_general_root("T").ok_or("Pérola QA exige modo T autenticado")?;
    let path=root.join("mundos").join(SLUG).join(crate::shell::WORLD_SAVE_FILE);
    if !Trial::claims_path(root,&path){return Err("Sala QA de pérola não assinada".into());}
    let mut a=App::build(||AudioEngine::without_output_for_qa(root.join("pearl-probe-audio.cfg")));
    a.current_world=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|w|w.slug==SLUG);
    if a.current_world.is_none(){return Err("Sala de pérola ausente".into());}
    a.load_save_from(&path)?;
    if !a.pearl_test.as_ref().is_some_and(|t|!t.has_flights())||a.survival.inventory.count_item(ITEM_ENDER_PEARL)!=3{
        return Err("Fixture QA de pérola não está no estado de fábrica".into());
    }
    a.player.on_ground=true;
    a.use_right(true);a.use_right(true);
    if a.survival.inventory.count_item(ITEM_ENDER_PEARL)!=2{return Err("Débito de pérola inválido".into());}
    let initial=a.pearl_test.as_ref().unwrap().flights[0];
    a.tick_projectiles(0.05,false);
    let next=initial.advance_clear(false).ok_or("Trajetória inválida")?;
    assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[next]);
    let mut vertices=Vec::new();a.pearl_qa_vertices(&mut vertices,None);
    assert_eq!(vertices.len(),12);
    let first=vertices[0].position;
    a.tick_projectiles(0.025,false);
    let mut later=Vec::new();a.pearl_qa_vertices(&mut later,None);
    assert_eq!(later.len(),12);assert_ne!(first,later[0].position);
    assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[next]);
    if !a.save_game(){return Err(a.error_message.clone());}
    assert!(save::load_game(&path).is_err());
    a.load_save_from(&path)?;
    assert_eq!(a.pearl_test.as_ref().unwrap().flights,&[next]);
    assert_eq!(a.pearl_test.as_ref().unwrap().cooldown.remaining(),0);
    for _ in 0..10{
        if !a.pearl_test.as_ref().unwrap().has_flights(){break;}
        a.tick_projectiles(0.05,false);
    }
    assert!(!a.pearl_test.as_ref().unwrap().has_flights());
    assert_eq!(a.survival.health,15.);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    let state=(a.world.dimension,a.player.pos);
    a.travel_through_portal();a.travel_through_final_portal();
    assert_eq!((a.world.dimension,a.player.pos),state);
    if !a.save_game(){return Err(a.error_message.clone());}
    assert!(save::load_game(&path).is_ok());
    a.load_save_from(&path)?;
    assert_eq!(a.survival.health,15.);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    println!("PEARL_RUNTIME_PROCESS_OK authenticated_t=1 debit=1 cooldown=1 sprite_vertices=12 interpolation=1 prl1_reopen=1 impact=1 damage5=1 portal_refused=2 settled_plain=1");
    Ok(())
}
