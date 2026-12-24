//! Signed, single-owner/no-vehicle snowball QA. Only clear and plain
//! stone block contact are implemented. Entity hits, gateway, hanging
//! objects, owner contact after separation and unknown data are retained.
use super::*;
use crate::{player_snowball_qa::{PlayerSnowball,IMPACT_EVENT},snowball_flight_qa::{self as archive,Archive},pearl_kinematics::{Flight,SegmentContact,resident_contact},item::ITEM_SNOWBALL};
use std::io::{Read,Write};
const SLUG:&str=archive::SLUG;
const MAX:u64=33*1024*1024;
fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(path)else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,expected:&[u8])->bool{real(path,false)&&std::fs::metadata(path).is_ok_and(|m|m.len()==expected.len()as u64)&&std::fs::read(path).ok().as_deref()==Some(expected)}
fn bounded(path:&Path)->Result<Vec<u8>,String>{
    if !real(path,false){return Err("Arquivo ordinário esperado".into());}
    let f=std::fs::File::open(path).map_err(|e|e.to_string())?;
    let mut bytes=Vec::new();f.take(MAX+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()as u64>MAX{return Err("Arquivo de neve QA grande demais".into());}Ok(bytes)
}
fn v64(v:Vec3)->[f64;3]{[f64::from(v.x),f64::from(v.y),f64::from(v.z)]}
fn v32(v:[f64;3])->Vec3{Vec3::new(v[0]as f32,v[1]as f32,v[2]as f32)}
/// Java 1.21.1 EntityType snowball width/height 0.25, Projectile
/// checkLeftOwner: getBoundingBox.expandTowards(delta).inflate(1).
/// In this one-owner unmounted room, the only matching root vehicle
/// is that owner, standing and pickable. No multi-entity proof claimed.
fn owner_sweep_clear(f:Flight,owner:crate::math::Aabb)->bool{
    let p=f.position;let d=f.motion;
    let lo=[p[0]-0.125,p[1],p[2]-0.125];let hi=[p[0]+0.125,p[1]+0.25,p[2]+0.125];
    let min=v64(owner.min);let max=v64(owner.max);
    (0..3).any(|i|hi[i]+d[i].max(0.)+1.<=min[i]||lo[i]+d[i].min(0.)-1.>=max[i])
}
fn live_supported(a:&App)->bool{
    archive::room_valid(&a.world)&&!a.player.seated&&!a.player.sneaking&&!a.player.gliding&&!a.survival.is_dead()
        &&a.pig_mount.is_none()&&a.boats.records().len()==0&&a.carts.records().len()==0&&a.horses.records().is_empty()
        &&a.mobs.is_empty()&&a.endgame.projectiles.is_empty()
}
fn checked(bytes:&[u8],items:&ItemRegistry)->Result<(save::SaveGame,Archive),String>{
    let(base,a)=archive::split(bytes,items)?;let game=save::game_from_bytes(base).map_err(|e|e.to_string())?;
    if game.base_seed!=archive::SEED||game.dimension!=Dimension::Overworld||!archive::room_valid(&game.world)
        ||game.player.is_none()||!game.world.boat_records().is_empty()||!game.world.cart_records().is_empty()
        ||!game.world.horse_records().is_empty()||!game.world.farm_records().is_empty()||!game.village_mobs.is_empty()
        ||!game.endgame.projectiles.is_empty()||game.others.iter().any(|d|!d.endgame.projectiles.is_empty()
            ||!d.world.boat_records().is_empty()||!d.world.cart_records().is_empty()||!d.world.horse_records().is_empty()){
        return Err("Snapshot não pertence à sala de neve QA".into());
    }
    Ok((game,a))
}
pub(super) struct Trial{archive:Archive,archived:Archive,clock:f64,rng:u64,events:Vec<(u64,u8)>,prev:Vec<(u64,[f64;3])>}
impl Trial{
    pub(super) fn room_path(root:&Path,path:&Path)->bool{
        if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE){return false;}
        let Some(dir)=path.parent()else{return false;};
        dir.file_name().and_then(|n|n.to_str())==Some(SLUG)&&dir.parent().and_then(|p|p.canonicalize().ok()).zip(root.join("mundos").canonicalize().ok()).is_some_and(|(a,b)|a==b)
    }
    fn signed(root:&Path,path:&Path)->bool{
        let dir=root.join("mundos").join(SLUG);
        Self::room_path(root,path)&&real(root,true)&&real(&root.join("mundos"),true)&&real(&dir,true)&&real(path,false)
            &&marker(&root.join("qa-snowball-root.txt"),archive::ROOT_MAGIC)&&marker(&dir.join("qa-snowball-world.txt"),archive::ROOM_MAGIC)
            &&path.canonicalize().ok().zip(dir.join(crate::shell::WORLD_SAVE_FILE).canonicalize().ok()).is_some_and(|(a,b)|a==b)
    }
    pub(super) fn read(root:&Path,path:&Path,items:&ItemRegistry)->Result<(save::SaveGame,Self),String>{
        if !Self::signed(root,path){return Err("Raiz QA de neve não autenticada".into());}
        let(game,a)=checked(&bounded(path)?,items)?;
        let prev=a.entries.iter().map(|e|(e.id,e.snowball.flight.position)).collect();
        let rng=archive::SEED^a.next_id;
        Ok((game,Self{archived:a.clone(),archive:a,clock:0.,rng,events:Vec::new(),prev}))
    }
    pub(super) fn unarchived(&self)->bool{self.archive.entries!=self.archived.entries}
    pub(super) fn persist(&mut self,root:&Path,path:&Path,base:&[u8],items:&ItemRegistry)->Result<(),String>{
        if !Self::signed(root,path){return Err("Raiz QA de neve não autenticada".into());}
        let old=bounded(path)?;checked(&old,items)?;
        let bytes=archive::wrap(base,&self.archive,items)?;
        let opened=checked(&bytes,items)?.1;
        if opened.entries!=self.archive.entries||(!opened.entries.is_empty()&&opened.next_id!=self.archive.next_id){return Err("Voo não reabre exatamente".into());}
        let tmp=path.with_extension("snowball-qa.tmp");
        let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e|e.to_string())?;
        let written=f.write_all(&bytes).and_then(|_|f.sync_all());drop(f);
        let result=written.map_err(|e|e.to_string()).and_then(|_|{
            if !Self::signed(root,path)||bounded(path)?!=old{return Err("Snapshot anterior mudou".into());}
            std::fs::rename(&tmp,path).map_err(|e|e.to_string())
        });
        if result.is_err(){let _=std::fs::remove_file(&tmp);}result?;
        self.archived=self.archive.clone();Ok(())
    }
}
impl App{
    pub(super) fn snowball_qa_throw(&mut self){
        if !live_supported(self){return;}
        let Some(t)=self.snowball_trial.as_mut()else{return;};
        if !t.archive.can_add(){return;}
        // Build and validate an exact, count-one candidate before committing
        // inventory or RNG state. QA stream only, no Java RNG-order claim.
        let mut rng=t.rng;let mut samples=[0.;6];
        for s in &mut samples{rng=rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);*s=(rng>>11)as f64/(1u64<<53)as f64;}
        let mut candidate=self.survival.clone();
        let Some(s)=PlayerSnowball::use_held(&mut candidate,&self.items,v64(self.player.eye()),v64(self.player.look_dir()),samples,v64(self.player.vel*0.05),self.player.on_ground)else{return;};
        let Some(id)=t.archive.add(s,&self.items)else{return;};
        self.survival.inventory=candidate.inventory;t.rng=rng;t.prev.push((id,s.flight.position));
    }
    pub(super) fn snowball_qa_tick(&mut self,dt:f32){
        if self.snowball_trial.is_none()||!live_supported(self)||!dt.is_finite()||dt<=0.{return;}
        let mut t=self.snowball_trial.take().unwrap();
        t.clock+=f64::from(dt.min(0.25));
        while t.clock+1e-8>=0.05{
            t.clock=(t.clock-0.05).max(0.);t.prev.clear();
            let owner=self.player.aabb();
            t.archive.entries.retain_mut(|e|{
                let s=e.snowball;let f=s.flight;t.prev.push((e.id,f.position));
                // Once separated, an uncertain owner contact must not be
                // silently ignored. This block-only QA never damages owner.
                let clear=owner_sweep_clear(f,owner);
                if s.left_owner&&!clear{return true;}
                match resident_contact(&self.world,f,&self.mobs){
                    SegmentContact::Clear(next)=>{
                        let water=crate::block::is_water(self.world.get_block(v32(f.position).block_pos()));
                        if let Some(advanced)=s.advance_clear(water,clear){assert_eq!(advanced.flight,next);e.snowball=advanced;}
                        true
                    },
                    SegmentContact::Block(hit) if hit.id==crate::block::STONE=>{
                        // Actual solid block terminal, exact Java event
                        // 3/discard. Existing item particles only; no new sound.
                        let event=s.hit_block();assert_eq!(event,IMPACT_EVENT);
                        if t.events.len()<64{t.events.push((e.id,event));}
                        if let Some(def)=self.items.get(ITEM_SNOWBALL){self.particles.burst_hit(v32(f.position),def.tile);}
                        false
                    }
                    _=>true, // unknown/unsupported contact retained; no zero-damage approximation.
                }
            });
        }
        self.snowball_trial=Some(t);
    }
    pub(super) fn snowball_qa_vertices(&self,out:&mut Vec<GpuVertex>,view:Option<&Frustum>){
        let Some(t)=self.snowball_trial.as_ref()else{return;};
        let Some(def)=self.items.get(ITEM_SNOWBALL)else{return;};
        let atlas=crate::viewmodel::sprite_atlas();let limit=self.gfx.as_ref().map_or(u32::MAX,|g|g.drop_layer_limit);
        let tile=atlas.drop_layers.get(&ITEM_SNOWBALL).copied().filter(|&t|u32::from(t)<limit)
            .or_else(||atlas.itens.get(&ITEM_SNOWBALL).and_then(|s|u16::try_from(s.camada).ok())).unwrap_or(def.tile);
        let fwd=self.player.look_dir();let(s,c)=self.player.yaw.sin_cos();let side=Vec3::new(c,0.,-s)*0.125;
        let up=Vec3::new(c,0.,-s).cross(fwd)*0.125;let alpha=(t.clock/0.05).clamp(0.,1.);
        for e in &t.archive.entries{
            let p=e.snowball.flight.position;let prev=t.prev.iter().find(|(id,_)|*id==e.id).map(|(_,p)|*p).unwrap_or(p);
            let center=v32(std::array::from_fn(|i|prev[i]+(p[i]-prev[i])*alpha));
            if view.is_some_and(|v|outside_entity_sides(v,center,0.25)){continue;}
            let corners=[center-side-up,center+side-up,center+side+up,center-side+up];let uv=[[0.,1.],[1.,1.],[1.,0.],[0.,0.]];
            let light=self.light_at(center);
            for(sign,order)in [(1.,[0,1,2,0,2,3]),(-1.,[0,2,1,0,3,2])]{for j in order{
                let p=corners[j];out.push(GpuVertex{position:[p.x,p.y,p.z],normal:[-fwd.x*sign,-fwd.y*sign,-fwd.z*sign],color:[1.;4],uv:uv[j],tile:u32::from(tile),light});
            }}
        }
    }
}
/// Real executable proof through the same list/open-world menu path,
/// actual use_right, tick_projectiles and save_game.
pub fn snowball_process_probe()->Result<(),String>{
    let root=crate::launch_root::authenticated_snowball_root().ok_or("Neve QA exige T autenticado")?;
    let mut a=App::build(||AudioEngine::without_output_for_qa(root.join("snowball-probe-audio.cfg")));
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|w|w.slug==SLUG).ok_or("Sala ausente")?;
    let path=entry.save_path.clone();a.open_world(entry.clone());
    assert_eq!(a.screen,ShellScreen::Playing);assert!(a.snowball_trial.is_some());a.eco=None;
    // Test-only ordinary snapshot under another T room slug: an authenticated
    // combined package must not lock the world's menu to one room.
    let control=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|w|w.slug=="qa-neve-controle").ok_or("Controle ausente")?;
    let control_save=std::fs::read(&control.save_path).map_err(|e|e.to_string())?;
    a.open_world(control.clone());assert_eq!(a.screen,ShellScreen::Playing);assert!(a.snowball_trial.is_none());
    assert_eq!(std::fs::read(&control.save_path).unwrap(),control_save);
    a.open_world(entry.clone());assert!(a.snowball_trial.is_some());a.eco=None;
    assert_eq!(a.survival.inventory.count_item(ITEM_SNOWBALL),3);assert!(live_supported(&a));
    // Exercise the ordinary frame/streaming route before using the item.
    for _ in 0..20{a.update(0.05);}
    assert!(live_supported(&a));a.player.on_ground=true;a.use_right(true);a.use_right(true);
    let entries=&a.snowball_trial.as_ref().unwrap().archive.entries;
    assert_eq!(entries.len(),2);assert_ne!(entries[0].id,entries[1].id);assert_eq!(a.survival.inventory.count_item(ITEM_SNOWBALL),1);
    let first=entries[0].snowball;assert_eq!(first.item.count,1);assert_eq!(first.item.name.unwrap().as_str(),"Neve QA");
    assert!(!first.left_owner&&!first.has_been_shot);assert!(!owner_sweep_clear(first.flight,a.player.aabb()));
    a.tick_projectiles(0.02,false);assert_eq!(a.snowball_trial.as_ref().unwrap().archive.entries[0].snowball,first);
    a.tick_projectiles(0.03,false);
    assert_eq!(a.snowball_trial.as_ref().unwrap().archive.entries[0].snowball,first.advance_clear(false,false).unwrap());
    for _ in 0..3{a.tick_projectiles(0.05,false);}
    let archived=a.snowball_trial.as_ref().unwrap().archive.clone();
    assert_eq!(archived.entries.len(),2);assert!(archived.entries.iter().all(|e|e.snowball.left_owner&&e.snowball.has_been_shot));
    let mut vertices=Vec::new();a.snowball_qa_vertices(&mut vertices,None);assert_eq!(vertices.len(),24);
    assert!(a.load_save_from(&path).is_err()); // unarchived flight cannot be discarded
    for _ in 0..2{
        assert!(a.save_game(),"{}",a.error_message);let bytes=std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"SBQ1"));assert!(save::load_game(&path).is_err());
        a.open_world(control.clone());assert_eq!(a.screen,ShellScreen::Playing);assert!(a.snowball_trial.is_none());
        assert_eq!(std::fs::read(&control.save_path).unwrap(),control_save);
        a.open_world(entry.clone());assert_eq!(a.screen,ShellScreen::Playing);
        assert_eq!(a.snowball_trial.as_ref().unwrap().archive,archived);assert_eq!(a.survival.inventory.count_item(ITEM_SNOWBALL),1);
    }
    // Same actual room: refuse an unsupported entity encounter without
    // calling hurt(0) or silently fabricating impact. No combat assertion.
    let cow=Mob::new(MobKind::Cow,v32(archived.entries[0].snowball.flight.position),1842);
    a.mobs.push(cow);a.tick_projectiles(0.05,false);assert_eq!(a.snowball_trial.as_ref().unwrap().archive,archived);
    assert_eq!(a.mobs[0].health,a.mobs[0].def().max_health);a.mobs.clear();
    for _ in 0..20{if a.snowball_trial.as_ref().unwrap().archive.entries.is_empty(){break;}a.tick_projectiles(0.05,false);}
    let trial=a.snowball_trial.as_ref().unwrap();assert!(trial.archive.entries.is_empty());
    assert!(a.load_save_from(&path).is_err());
    let trial=a.snowball_trial.as_ref().unwrap();assert_eq!(trial.events.len(),2);assert!(trial.events.iter().all(|(_,ev)|*ev==3));assert_ne!(trial.events[0].0,trial.events[1].0);
    assert!(a.save_game(),"{}",a.error_message);assert!(save::load_game(&path).is_ok());a.open_world(entry.clone());
    assert!(a.snowball_trial.as_ref().unwrap().archive.entries.is_empty());assert_eq!(a.survival.inventory.count_item(ITEM_SNOWBALL),1);
    println!("PLAYER_SNOWBALL_PROCESS_APP_OK menu=1 no_cooldown=1 debit2=1 named=1 ids=2 owner_sweep=1 frame_split=1 flight_reopens=2 ordinary_refused=2 unarchived_refused=1 unsupported_entity_retained=1 event3=2 discard=2 settled_plain=1 sprites=24 other_t_open=3 control_unchanged=1");
    Ok(())
}
