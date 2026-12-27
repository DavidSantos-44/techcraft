//! Opt-in App bridge for ordinary precise pearl flight; signed QA stays
//! independent. No native default until special contacts, cross-dimension
//! tickets, and shared damage admission have been verified.
#[cfg(feature="qa-ordinary-player-window-audit")]
#[path="ordinary_player_window_audit.rs"]
mod ordinary_player_window_audit;
use super::*;
use crate::{damage_window::DamageWindow,pearl_kinematics::{Flight,Impact,Cooldown,Vec3d,apply_fall_damage_qa},
    pearl_ordinary_core::{Clock,Collection,Row,Snapshot,Notice,ImpactReceipt},endermite_ordinary::{self,OwnerPose}};

#[derive(Default)]
pub(super) struct Runtime{
    clock:Clock,cooldown:Cooldown,damage:DamageWindow,previous:Vec<(u64,Vec3d)>,
    #[cfg(feature="qa-pearl-stream-tickets")] pending_tickets:Vec<ChunkPos>,
    #[cfg(feature="qa-pearl-end-transit-native")] pending_end:Vec<(Dimension,Row)>,
    #[cfg(feature="qa-pearl-end-ticket-hot")] remote:crate::pearl_ordinary_core::RemoteEnd,
}
impl Runtime{
    pub(super) fn reset_view(&mut self){self.previous.clear();#[cfg(feature="qa-pearl-stream-tickets")] self.pending_tickets.clear();}
}
fn v64(v:Vec3)->Vec3d{[v.x as f64,v.y as f64,v.z as f64]}
fn v32(v:Vec3d)->Vec3{Vec3::new(v[0]as f32,v[1]as f32,v[2]as f32)}
/// The previously approved TechCraft platform is a void-stone interior
/// bordered in obsidian, including the east rail at x=52. Do not require
/// an obsidian center (that would refuse the genuine generated world),
/// or accept arbitrary unsupported terrain as a valid arrival.
#[cfg(feature="qa-pearl-end-transit-native")]
fn native_end_pearl_arrival(world:&mut World)->Option<Vec3>{
    if world.dimension!=Dimension::Final{return None;}
    let landing=FINAL_ARRIVAL+Vec3::new(0.,1.,0.);
    let p=landing.block_pos();let border=IVec3::new(52,crate::endgame::FINAL_ISLAND_TOP_Y,0);
    world.ensure_chunk(ChunkPos::from_world(p.x,p.z));
    if !world.is_resident(p)||!world.is_resident(border)||
        world.get_block(p)!=crate::block::AIR||world.get_block(p+IVec3::new(0,-1,0))!=crate::block::AIR||
        world.get_block(p+IVec3::new(0,-2,0))!=crate::block::VOID_STONE||
        world.get_block(border)!=crate::block::OBSIDIAN{return None;}
    Some(landing)
}

// Original independent replay-stable stream; never uses time or number of
// rendered frames. Identity and dimension are persistent. Not Java RNG.
fn mix(mut n:u64)->u64{
    n=(n^(n>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n=(n^(n>>27)).wrapping_mul(0x94d049bb133111eb);
    n^(n>>31)
}
fn key(seed:u64,dim:Dimension,id:u64)->u64{
    let d=match dim{Dimension::Overworld=>0,Dimension::Infernal=>1,Dimension::Final=>2};
    mix(seed^mix(id)^mix(d+0xCE4416F234B))
}
fn draw(k:u64)->f32{(mix(k^0xEA51DFD7AE1A93B3)>>40)as f32/(1u32<<24)as f32}
impl App{
    pub(super) fn ordinary_pearl_scope(&self)->bool{
        self.ordinary_endermite_scope()&&self.city_profile.is_none()&&self.shulker_session.is_none()
    }
    pub(super) fn has_ordinary_pearl_archive(&self)->bool{
        self.world.native_pearl_archive().is_some()||self.inactive.iter().any(|d|d.world.native_pearl_archive().is_some())
    }
    /// True means the ordinary adapter owns input even if cooldown or
    /// scope rules refuse the throw. An already-existing legacy carrier
    /// drains on its own path; the two live representations never mix.
    pub(super) fn ordinary_pearl_throw(&mut self)->bool{
        if !self.ordinary_pearl_scope(){return false;}
        let old=self.world.native_pearl_archive();
        let legacy=self.endgame.projectiles.iter().any(|p|matches!(p.kind,ProjectileKind::Pearl));
        if legacy{return old.is_some_and(|s|!s.flights.rows().is_empty());}
        if self.survival.is_dead()||self.player.seated||!self.native_pearl.cooldown.ready()
            ||!self.held_stack().is_some_and(|s|s.item==ITEM_ENDER_PEARL&&s.count>0){return true;}
        let mut candidate=old.cloned().unwrap_or(Snapshot{flights:Collection::default(),clock:self.native_pearl.clock});
        #[cfg(feature="qa-pearl-end-transit-native")]
        let high=candidate.flights.highwater().max(self.inactive.iter().filter_map(|d|d.world.native_pearl_archive().map(|s|s.flights.highwater())).max().unwrap_or(0));
        #[cfg(not(feature="qa-pearl-end-transit-native"))]
        let high=candidate.flights.highwater();
        let Some(id)=high.checked_add(1)else{return true;};
        let seed=key(self.base_seed,self.world.dimension,id);
        let samples=std::array::from_fn(|i|(mix(seed.wrapping_add(i as u64))>>11)as f64/(1u64<<53)as f64);
        let Some(f)=Flight::launch(v64(self.player.eye()),v64(self.player.look_dir()),samples,v64(self.player.vel*0.05),self.player.on_ground)else{return true;};
        #[cfg(feature="qa-pearl-end-transit-native")]
        if !candidate.flights.insert_global(self.world.dimension,Row{id,flight:f},high){return true;}
        #[cfg(not(feature="qa-pearl-end-transit-native"))]
        if !candidate.flights.insert(self.world.dimension,Row{id,flight:f}){return true;}
        if !self.survival.mode.is_creative()&&!self.survival.inventory.consume_from(self.survival.inventory.selected,1){return true;}
        assert!(self.world.set_native_pearl_archive(Some(candidate)));
        assert!(self.native_pearl.cooldown.start());self.native_pearl.previous.push((id,f.position));
        #[cfg(feature="qa-pearl-end-ticket-hot")] self.native_pearl.remote.remember(id);
        true
    }
    fn ordinary_pearl_impact(&mut self,r:ImpactReceipt){
        #[cfg(feature="qa-pearl-end-ticket-hot")] self.native_pearl.remote.forget(r.id);
        let valid=!self.survival.is_dead();
        let Impact::OwnerTeleport{destination,retained_motion,raw_fall_damage,..}=r.owner_impact(valid,v64(self.player.vel))else{return;};
        let pose=OwnerPose{pos:self.player.pos,yaw:self.player.yaw,pitch:self.player.pitch};
        let k=key(self.base_seed,self.world.dimension,r.id);
        if let Some(p)=endermite_ordinary::pearl_origin(true,valid,true,true,true,pose,||draw(k)){
            // Bounded storage, explicit identity collision refusal before
            // adding a body. The world has no configurable gamerule yet;
            // existing default spawning applies. No natural scheduler.
            let id=(mix(k^0x793DC7B4E881A177)&!(1<<63))|1;
            if id!=crate::endermite_native::ID&&!self.mobs.iter().any(|m|m.id==id)
                &&!self.inactive.iter().any(|d|d.mobs.iter().any(|m|m.id==id))
                &&self.mobs.iter().filter(|m|m.kind==MobKind::Endermite&&m.health>0.).count()<endermite_ordinary::CAP{
                let mut body=Mob::new(MobKind::Endermite,p.pos,id);body.yaw=p.yaw;
                #[cfg(feature="qa-slime-census-native")] body.mark_ordinary_endermite();
                self.mobs.push(body);
            }
        }
        self.detach_vehicle();self.swim_audio.reset();self.player.pos=v32(destination);self.player.vel=v32(retained_motion);
        self.fall_peak_y=self.player.pos.y;
        apply_fall_damage_qa(&mut self.survival,&mut self.native_pearl.damage,raw_fall_damage,0);
    }
    #[cfg(feature="qa-pearl-stream-tickets")]
    pub(super) fn ordinary_pearl_tickets(&mut self){
        let mut rows=self.native_pearl.pending_tickets.clone();
        if let Some(s)=self.world.native_pearl_archive(){
            for row in s.flights.rows(){
                let p=v32(row.flight.position).block_pos();rows.push(ChunkPos::from_world(p.x,p.z));
            }
            if s.flights.rows().is_empty(){rows.clear();}
        }else{rows.clear();}
        // At most one current and one blocked chunk per live row.
        assert!(self.streamer.set_collision_tickets(rows));
    }
    #[cfg(feature="qa-pearl-end-transit-native")]
    fn process_end_transit(&mut self,state:&mut Snapshot){
        let dim=self.world.dimension;
        let pending=std::mem::take(&mut self.native_pearl.pending_end);
        for(from,row)in pending{
            if from!=dim{self.native_pearl.pending_end.push((from,row));continue;}
            if dim==Dimension::Final||self.survival.is_dead()||
                !state.flights.rows().contains(&row)||!state.flights.global_ids().contains(&row.id){continue;}
            // Source End→Overworld requires seenCredits for a player
            // owner; current game has no persistent credit witness, so
            // do not invent the reverse transition.
            let d=self.inactive_mut(Dimension::Final);
            if d.endgame.projectiles.iter().any(|p|matches!(p.kind,ProjectileKind::Pearl)){continue;}
            let mut dest=d.world.native_pearl_archive().cloned().unwrap_or(Snapshot{flights:Collection::default(),clock:Clock::default()});
            if dest.flights.rows().len()>=crate::pearl_ordinary_core::MAX_LIVE{continue;}
            // Reference non-player End arrival is one block above the
            // player-adjusted arrival. Use the approved engine mapping,
            // generate the true destination chunk (Java sync or fallback).
            let Some(landing)=native_end_pearl_arrival(&mut d.world)else{continue;};
            if state.flights.transfer_to_end(dim,row,&mut dest.flights,v64(landing)){
                assert!(d.world.set_native_pearl_archive(Some(dest)));
                self.native_pearl.previous.retain(|(id,_)|*id!=row.id);
                #[cfg(feature="qa-pearl-end-ticket-hot")] {
                    let p=landing.block_pos();self.native_pearl.remote.issue(ChunkPos::from_world(p.x,p.z));
                }
            }
            // Without the explicit ticket adapter, the inactive destination
            // remains dormant until actually entered.
        }
    }
    #[cfg(not(feature="qa-pearl-end-ticket-hot"))]
    pub(super) fn ordinary_pearl_tick(&mut self,dt:f32){
        if self.screen!=ShellScreen::Playing{return;}
        let Some(mut state)=self.world.take_native_pearl_archive()else{
            for _ in 0..self.native_pearl.clock.due(dt){
                self.native_pearl.cooldown.tick();self.native_pearl.damage.tick();
            }
            return;
        };
        // No filesystem access in hot tick/render. Scope was authenticated
        // on load or at input; saves subsequently check it again.
        let steps=state.clock.due(dt);self.native_pearl.clock=state.clock;
        for _ in 0..steps{
            self.native_pearl.cooldown.tick();self.native_pearl.damage.tick();
            self.ordinary_pearl_step_state(&mut state);
        }
        assert!(self.world.set_native_pearl_archive(Some(state)));
    }
    #[cfg(feature="qa-pearl-end-ticket-hot")]
    pub(super) fn ordinary_pearl_tick(&mut self,dt:f32){
        if self.screen!=ShellScreen::Playing{return;}
        let mut clock=self.world.native_pearl_archive().map_or(self.native_pearl.clock,|s|s.clock);
        let steps=clock.due(dt);self.native_pearl.clock=clock;
        // The frame's phase belongs to the actual completed tick stream.
        // Restore the active snapshot before any remote receipt swaps worlds.
        if steps==0{
            if let Some(mut state)=self.world.take_native_pearl_archive(){state.clock=clock;assert!(self.world.set_native_pearl_archive(Some(state)));}
            return;
        }
        for _ in 0..steps{
            self.native_pearl.remote.completed_tick(self.world.dimension);
            self.native_pearl.cooldown.tick();self.native_pearl.damage.tick();
            if let Some(mut state)=self.world.take_native_pearl_archive(){
                state.clock=clock;self.ordinary_pearl_step_state(&mut state);
                assert!(self.world.set_native_pearl_archive(Some(state)));
            }
            self.ordinary_pearl_remote_end_step();
            // Keep only live globally qualified rows. No unbounded cache
            // and no cross-world ownership inferred from legacy IDs.
            let w=&self.world;let inactive=&self.inactive;
            self.native_pearl.remote.retain_hot(|id|w.native_pearl_archive().is_some_and(|s|s.flights.global_ids().contains(&id))||
                inactive.iter().any(|d|d.world.native_pearl_archive().is_some_and(|s|s.flights.global_ids().contains(&id))));
        }
    }
    #[cfg(feature="qa-pearl-end-ticket-hot")]
    fn ordinary_pearl_remote_end_step(&mut self){
        if self.world.dimension==Dimension::Final||self.survival.is_dead(){return;}
        let remote=&self.native_pearl.remote;
        let Some(d)=self.inactive.iter_mut().find(|d|d.dimension==Dimension::Final)else{return;};
        if !d.world.native_pearl_archive().is_some_and(|s|s.flights.rows().iter().any(|r|remote.allows(r))){return;}
        let Some(mut state)=d.world.take_native_pearl_archive()else{return;};
        let ids=state.flights.global_ids().to_vec();
        let mut notices=Vec::new();
        state.flights.step_where(&d.world,&d.mobs,true,true,&mut notices,|r|ids.binary_search(&r.id).is_ok()&&remote.allows(r));
        state.clock=self.native_pearl.clock;
        assert!(d.world.set_native_pearl_archive(Some(state)));
        // This slice simulates only resident collisions in the existing
        // ticket area. Missing chunks and gateway/hanging contacts retain
        // the flight; no fake remote world tick or synchronous generation.
        for notice in notices{
            match notice{
                Notice::Terminal(r)=>{
                    let valid=self.native_pearl.remote.hot(r.id)&&!self.survival.is_dead();
                    self.native_pearl.remote.forget(r.id);
                    if !valid{continue;} // no cold cross-dimension lookup
                    self.swap_to_dimension(Dimension::Final);
                    if self.world.dimension!=Dimension::Final{continue;}
                    self.ordinary_pearl_impact(r);
                    self.reset_streaming_around_player();
                }
                Notice::Discarded(id)=>self.native_pearl.remote.forget(id),
                _=>{}
            }
        }
    }
    fn ordinary_pearl_step_state(&mut self,state:&mut Snapshot){
            #[cfg(feature="qa-pearl-end-ticket-hot")]
            for &id in state.flights.global_ids(){self.native_pearl.remote.remember(id);}
            #[cfg(feature="qa-pearl-end-transit-native")] self.process_end_transit(state);
            if !state.flights.rows().is_empty(){
                self.native_pearl.previous.clear();
                #[cfg(feature="qa-pearl-stream-tickets")] self.native_pearl.pending_tickets.clear();
                self.native_pearl.previous.extend(state.flights.rows().iter().map(|r|(r.id,r.flight.position)));
                let mut notices=Vec::new();state.flights.step(&self.world,&self.mobs,!self.survival.is_dead(),true,&mut notices);
                for n in notices{
                    if self.survival.is_dead(){break;}
                    match n{
                        Notice::Terminal(r)=>self.ordinary_pearl_impact(r),
                        #[cfg(feature="qa-pearl-end-transit-native")]
                        Notice::EndContact(row)=>{
                            let dim=self.world.dimension;
                            self.native_pearl.pending_end.retain(|(d,r)|*d!=dim||r.id!=row.id);
                            self.native_pearl.pending_end.push((dim,row));
                        }
                        Notice::Gateway(token)=>{
                            // Move flight, not player; cooldown owner is
                            // existing gateway carrier. Missing destination
                            // or unresolved special effect retains the row.
                            if self.world.dimension!=Dimension::Final||!self.endgame.boss_defeated||self.endgame.gateway_cooldown>0.
                               ||self.world.get_block(token.block)!=crate::block::END_GATEWAY{continue;}
                            #[cfg(feature="qa-end-java-runtime")]
                            let dest=if self.java_end_active(){self.java_gateway_arrival(token.block)}else{self.legacy_gateway_arrival(token.block)};
                            #[cfg(not(feature="qa-end-java-runtime"))]
                            let dest=self.legacy_gateway_arrival(token.block);
                            if let Some(p)=dest{if state.flights.resolve_gateway(self.world.dimension,token,v64(p)){self.endgame.gateway_cooldown=2.;self.native_pearl.previous.clear();}}
                        }
                        Notice::Hanging(token)=>{
                            // Java 1.21.1 pearl is a zero-damage thrown
                            // source: occupied ordinary frame ejects only
                            // content; empty frame/painting breaks. Verify
                            // actual current contact immediately before
                            // mutation, retain if prior effects changed it.
                            if !state.flights.hanging_current(&self.world,&self.mobs,token){continue;}
                            let creative=self.survival.mode.is_creative();
                            let committed=match token.target{
                                crate::painting::HangingTarget::Frame(f)=>self.strike_item_frame(f,creative),
                                crate::painting::HangingTarget::Painting(i)=>{
                                    if let Some(p)=self.world.paintings().get(i).cloned(){
                                        if self.world.remove_painting(&p).is_some(){if !creative{self.drop_painting(&p);}true}else{false}
                                    }else{false}
                                }
                            };
                            if let Some(r)=state.flights.resolve_hanging(token,committed){self.ordinary_pearl_impact(r);}
                        }
                        #[cfg(feature="qa-pearl-stream-tickets")]
                        Notice::Pending(at)=>self.native_pearl.pending_tickets.push(ChunkPos::from_world(at.x,at.z)),
                        Notice::Discarded(_id)=>{#[cfg(feature="qa-pearl-end-ticket-hot")] self.native_pearl.remote.forget(_id);}
                    }
                }
                if self.survival.is_dead(){state.flights.discard_all();self.native_pearl.previous.clear();}
            }
    }
    pub(super) fn ordinary_pearl_owner_dead(&mut self){
        fn discard(w:&mut World){
            if let Some(mut s)=w.take_native_pearl_archive(){s.flights.discard_all();assert!(w.set_native_pearl_archive(Some(s)));}
        }
        discard(&mut self.world);for d in &mut self.inactive{discard(&mut d.world);}
        #[cfg(feature="qa-pearl-end-ticket-hot")]
        let mut remote=std::mem::take(&mut self.native_pearl.remote);
        self.native_pearl=Default::default();
        #[cfg(feature="qa-pearl-end-ticket-hot")] {remote.discard_owner();self.native_pearl.remote=remote;}
    }
    pub(super) fn ordinary_pearl_vertices(&self,out:&mut Vec<GpuVertex>,view:Option<&Frustum>){
        let Some(t)=self.world.native_pearl_archive()else{return;};
        if t.flights.rows().is_empty(){return;}
        let atlas=crate::viewmodel::sprite_atlas();let limit=self.gfx.as_ref().map_or(u32::MAX,|g|g.drop_layer_limit);
        let tile=atlas.drop_layers.get(&ITEM_ENDER_PEARL).copied().filter(|&t|u32::from(t)<limit)
            .or_else(||atlas.itens.get(&ITEM_ENDER_PEARL).and_then(|s|u16::try_from(s.camada).ok()))
            .unwrap_or(crate::texture::TILE_ENDER_PEARL);
        let fwd=self.player.look_dir();let(s,c)=self.player.yaw.sin_cos();let side=Vec3::new(c,0.,-s)*0.14;
        let up=Vec3::new(c,0.,-s).cross(fwd)*0.14;let alpha=(t.clock.phase()/0.05).clamp(0.,1.);
        for p in t.flights.rows(){
            let prev=self.native_pearl.previous.iter().find(|(id,_)|*id==p.id).map_or(p.flight.position,|(_,p)|*p);
            let center=v32(std::array::from_fn(|i|prev[i]+(p.flight.position[i]-prev[i])*alpha));
            if view.is_some_and(|v|outside_entity_sides(v,center,0.25)){continue;}
            let corners=[center-side-up,center+side-up,center+side+up,center-side+up];let uv=[[0.,1.],[1.,1.],[1.,0.],[0.,0.]];
            let light=self.light_at(center);
            for(sign,order)in [(1.,[0,1,2,0,2,3]),(-1.,[0,2,1,0,3,2])]{for j in order{let p=corners[j];out.push(GpuVertex{
                position:[p.x,p.y,p.z],normal:[-fwd.x*sign,-fwd.y*sign,-fwd.z*sign],color:[1.;4],uv:uv[j],tile:u32::from(tile),light
            });}}
        }
    }
}

/// Real executable, ordinary disposable world. Test proof intentionally
/// supplies a seed with one positive origin draw, not production RNG bias.
pub fn pearl_ordinary_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-pearl-ordinary-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==38)
       ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT PEARL ORDINARY DISPOSABLE 1\n"){return Err("Disposable proof marker required".into());}
    let worlds=root.join("mundos");if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let seed=(199..10000).find(|s|draw(key(*s,Dimension::Overworld,1))<0.05).unwrap();
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-pearl-audio.cfg"))));
    if !a.create_world_with_proof(&worlds,"Ordinary pearl carrier",seed,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("New world absent")?;
    assert!(a.ordinary_pearl_scope());a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.mobs.clear();
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    let feet=Vec3::new(2.5,250.,2.5);a.world.ensure_chunk(ChunkPos::new(0,0));
    for x in 1..11{for z in 1..6{
        a.world.set_block_quiet(IVec3::new(x,249,z),crate::block::STONE);
        for y in 250..255{a.world.set_block_quiet(IVec3::new(x,y,z),if x==8{crate::block::STONE}else{crate::block::AIR});}
    }}
    a.player=Player::new(feet);a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    a.survival=SurvivalState::new();a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_ENDER_PEARL,3));
    a.use_right(true);a.use_right(true);
    assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    let initial=a.world.native_pearl_archive().unwrap().flights.rows()[0];
    assert_eq!(initial.id,1);assert!(initial.flight.motion[0]>1.45&&initial.flight.motion[0]<1.56);
    a.tick_projectiles(0.02,false);
    assert_eq!(a.world.native_pearl_archive().unwrap().flights.rows(),&[initial]);
    a.tick_projectiles(0.03,false);
    let next=Row{id:1,flight:initial.flight.advance_clear(false).unwrap()};
    assert_eq!(a.world.native_pearl_archive().unwrap().flights.rows(),&[next]);
    let mut vertices=Vec::new();a.ordinary_pearl_vertices(&mut vertices,None);assert_eq!(vertices.len(),12);
    let first=vertices[0].position;a.tick_projectiles(0.025,false);
    vertices.clear();a.ordinary_pearl_vertices(&mut vertices,None);assert_eq!(vertices.len(),12);assert_ne!(vertices[0].position,first);
    let snapshot=a.world.native_pearl_archive().unwrap().clone();
    assert!(a.save_game(),"{}",a.error_message);
    let witness=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    #[cfg(feature="qa-pearl-end-transit-native")]
    assert_eq!(crate::save::save_version_of(&witness),Some(u32::from_le_bytes(*b"PXT1")));
    #[cfg(not(feature="qa-pearl-end-transit-native"))]
    assert_eq!(crate::save::save_version_of(&witness),Some(u32::from_le_bytes(*b"PON1")));
    let open=||->Result<Box<App>,String>{
        let mut b=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-pearl-audio.cfg"))));
        b.current_world=Some(entry.clone());b.load_save_from(&entry.save_path)?;
        b.eco=None;b.eco_texto=None;b.screen=ShellScreen::Playing;b.settings.difficulty=crate::shell::Difficulty::Normal;Ok(b)
    };
    drop(a);let mut a=open()?;
    assert_eq!(a.world.native_pearl_archive(),Some(&snapshot));
    assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    assert!(a.native_pearl.cooldown.ready());
    a.player.vel=Vec3::new(0.3,0.,0.2);let origin=a.player.pos;let velocity=a.player.vel;
    let mut last=next.flight;
    for i in 0..12{
        let Some(row)=a.world.native_pearl_archive().unwrap().flights.rows().first()else{break;};
        last=row.flight;a.tick_projectiles(if i==0{0.025}else{0.05},false);
    }
    assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
    assert_eq!(a.player.pos,v32(last.position));assert_eq!(a.player.vel,velocity);assert_eq!(a.fall_peak_y,a.player.pos.y);
    assert_eq!(a.survival.health,15.);
    #[cfg(feature="qa-ordinary-player-window-audit")]
    {
        use crate::damage_window::Admission;
        let observed=a.observe_ordinary_player_damage_owner();let survival=a.survival.clone();
        let live=a.world.native_pearl_archive().cloned();let chunks=a.world.chunk_count();
        assert!(observed.ordinary_pearl_scope&&!observed.shared_ordinary_ready);
        assert_eq!(observed.pearl_window.remaining(),20);assert_eq!(observed.pearl_window.last_hurt(),5.);
        let lower=a.compare_hypothetical_explosion_window(4.,false).expect("actual private window, hypothetical lower");
        let higher=a.compare_hypothetical_explosion_window(8.,false).expect("actual private window, hypothetical higher");
        let blocked=a.compare_hypothetical_explosion_window(8.,true).expect("actual private window, hypothetical blocked");
        assert_eq!(lower.admission,None);assert_eq!(lower.before,lower.hypothetical_after);
        assert_eq!(higher.admission,Some(Admission::Difference(3.)));assert_eq!(higher.hypothetical_after.remaining(),20);
        assert_eq!(higher.hypothetical_after.last_hurt(),8.);assert_eq!(blocked.admission,None);
        assert_eq!(a.observe_ordinary_player_damage_owner(),observed);assert_eq!(a.survival,survival);
        assert_eq!(a.world.native_pearl_archive().cloned(),live);assert_eq!(a.world.chunk_count(),chunks);
        println!("ORDINARY_PLAYER_PEARL_WINDOW_PREVIEW_OK actual_ray_hit_raw5=1 private_remaining20=1 lower_refused=1 higher_difference3=1 blocked_zero_refused=1 no_hp_armor_shield_inventory_clock_or_archive_mutation=1 no_shared_ready=1");
    }
    let body=a.mobs.iter().find(|m|m.kind==MobKind::Endermite).expect("actual origin draw");
    #[cfg(feature="qa-slime-census-native")] assert_eq!(body.native_census_persistence(),crate::slime_population::Persistence::No);
    assert_eq!(body.pos,origin);let id=body.id;assert_eq!(a.mobs.iter().filter(|m|m.kind==MobKind::Endermite).count(),1);
    let after=a.player.pos;a.tick_projectiles(0.2,false);assert_eq!(a.player.pos,after);assert_eq!(a.survival.health,15.);
    #[cfg(feature="qa-ordinary-player-window-audit")] assert_eq!(a.observe_ordinary_player_damage_owner().pearl_window.remaining(),16);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    #[cfg(feature="qa-ordinary-player-window-audit")]
    {
        let observed=a.observe_ordinary_player_damage_owner();assert_eq!(observed.pearl_window,DamageWindow::fresh_after_nbt());
        assert_eq!(a.survival.health,15.);assert!(!observed.shared_ordinary_ready);
        println!("ORDINARY_PLAYER_WINDOW_COLD_OK actual_prior_pearl_damage=1 cold_window_fresh=1 health_preserved=1 shared_history_not_invented=1");
    }
    assert_eq!(a.world.native_pearl_archive().unwrap().flights.highwater(),1);
    assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
    assert!(a.mobs.iter().any(|m|m.kind==MobKind::Endermite&&m.id==id&&m.pos==origin));
    #[cfg(feature="qa-slime-census-native")] assert_eq!(a.mobs.iter().find(|m|m.id==id).unwrap().native_census_persistence(),crate::slime_population::Persistence::No);
    assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);assert_eq!(a.survival.health,15.);
    // Creative throws do not debit. Clearing on owner death preserves
    // the watermark and must not emit another terminal impact.
    a.player.pos=feet;a.player.on_ground=true;a.survival.mode=GameMode::Creative;
    a.use_right(true);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    assert_eq!(a.world.native_pearl_archive().unwrap().flights.rows()[0].id,2);
    a.ordinary_pearl_owner_dead();assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
    #[cfg(feature="qa-ordinary-player-window-audit")] assert_eq!(a.observe_ordinary_player_damage_owner().pearl_window,DamageWindow::fresh_after_nbt());
    assert_eq!(a.world.native_pearl_archive().unwrap().flights.highwater(),2);
    // Distinct real input/contact proof for Java 1.21.1 hanging sources.
    // Prior body already persisted in its own proof; clear fixture-only
    // roaming bodies before the intentional target in each next throw.
    use crate::{item_frame::ItemFrame,painting::{Painting,Variant},item::{ITEM_IRON_INGOT,ITEM_ITEM_FRAME,ITEM_PAINTING}};
    let wall_frame=IVec3::new(7,251,2);let normal=IVec3::new(-1,0,0);
    let frame=ItemFrame::placed(wall_frame,normal).unwrap();
    a.mobs.clear();a.drops.clear();a.survival.mode=GameMode::Survival;a.survival.health=20.;
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_ENDER_PEARL,5));
    assert!(a.world.place_item_frame(frame));assert!(a.world.insert_frame_item(frame,ItemStack::new(&a.items,ITEM_IRON_INGOT,1),&a.items));
    fn fire(a:&mut App,feet:Vec3){
        use crate::pearl_kinematics::{self,SegmentContact};
        // Wait through the real cooldown; no direct reset.
        for _ in 0..20{if a.native_pearl.cooldown.ready(){break;}a.tick_projectiles(0.05,false);}
        assert!(a.native_pearl.cooldown.ready());
        a.mobs.clear();a.player=Player::new(feet);a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
        a.use_right(true);let mut hanging=false;
        for _ in 0..12{
            let Some(row)=a.world.native_pearl_archive().unwrap().flights.rows().first()else{break;};
            hanging|=matches!(pearl_kinematics::resident_contact(&a.world,row.flight,&a.mobs),SegmentContact::Hanging(_));
            a.tick_projectiles(0.05,false);
        }
        assert!(hanging,"actual hanging contact, not wall");
        assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
    }
    let count_drop=|a:&App,id|a.drops.iter().filter(|d|d.stack.item==id).map(|d|u32::from(d.stack.count)).sum::<u32>();
    fire(&mut a,feet);assert_eq!(a.world.item_frames(),&[frame]);assert_eq!(count_drop(&a,ITEM_IRON_INGOT),1);
    assert_eq!(count_drop(&a,ITEM_ITEM_FRAME),0);assert_eq!(a.survival.health,15.);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(a.world.item_frames(),&[frame]);assert_eq!(count_drop(&a,ITEM_IRON_INGOT),1);
    fire(&mut a,feet);assert!(a.world.item_frames().is_empty());assert_eq!(count_drop(&a,ITEM_ITEM_FRAME),1);assert_eq!(a.survival.health,10.);
    let painting=Painting::new(wall_frame,normal,&Variant{id:"aztec".into(),width:1,height:1}).unwrap();
    assert!(a.world.place_painting(painting));fire(&mut a,feet);
    assert!(a.world.paintings().is_empty());assert_eq!(count_drop(&a,ITEM_PAINTING),1);assert_eq!(a.survival.health,5.);
    assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    // Creative causing player suppresses an ordinary content drop while
    // still emptying the frame; existing unique hive payload exception is
    // retained to avoid losing its only owner in TechCraft.
    a.survival.mode=GameMode::Creative;
    assert!(a.world.place_item_frame(frame));assert!(a.world.insert_frame_item(frame,ItemStack::new(&a.items,ITEM_IRON_INGOT,1),&a.items));
    fire(&mut a,feet);assert_eq!(a.world.item_frames(),&[frame]);assert_eq!(count_drop(&a,ITEM_IRON_INGOT),1);
    assert_eq!(a.survival.health,5.);assert_eq!(a.survival.inventory.count_item(ITEM_ENDER_PEARL),2);
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(a.world.item_frames(),&[frame]);assert!(a.world.paintings().is_empty());
    assert_eq!(count_drop(&a,ITEM_IRON_INGOT),1);assert_eq!(count_drop(&a,ITEM_ITEM_FRAME),1);assert_eq!(count_drop(&a,ITEM_PAINTING),1);
    let p=a.player.pos;a.tick_projectiles(0.2,false);assert_eq!(a.player.pos,p);assert_eq!(a.survival.health,5.);
    println!("PEARL_ORDINARY_HANGING_APP_OK occupied=1 empty=1 painting=1 creative=1 cold_reopens=2 exact_drops=3 terminal_once=1");
    #[cfg(feature="qa-pearl-stream-tickets")]
    {
        fn await_resident(a:&mut App,p:ChunkPos){
            for _ in 0..1200{
                a.plan_streaming();
                a.insert_ready(&mut FrameBudget::new([true,false,false],crate::streaming::STREAM_EST_FLOOR_MS));
                if a.world.contains_chunk(p){return;}
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("real worker did not resolve pearl collision ticket");
        }
        // Inject a disposable flight beyond display radius, to isolate
        // the actual worker/ticket path without moving the owner.
        let owner=a.player.pos;
        let p=owner.block_pos();let far=ChunkPos::from_world(p.x,p.z).offset(25,0);
        assert!(!a.world.contains_chunk(far));let mut snapshot=a.world.take_native_pearl_archive().unwrap();
        let id=snapshot.flights.highwater()+1;let flight=Flight::new([f64::from(far.x)*16.+8.5,250.5,f64::from(far.z)*16.+8.5],[0.5,0.,0.]).unwrap();
        assert!(snapshot.flights.insert(Dimension::Overworld,Row{id,flight}));assert!(a.world.set_native_pearl_archive(Some(snapshot)));
        a.tick_projectiles(0.1,false);assert_eq!(a.player.pos,owner);
        assert_eq!(a.world.native_pearl_archive().unwrap().flights.rows()[0].flight,flight);
        await_resident(&mut a,far);assert!(!a.streamer.is_active(far));
        assert!(!a.mesh_queued.contains(&far));
        a.tick_projectiles(0.05,false);assert_eq!(a.world.native_pearl_archive().unwrap().flights.rows()[0].flight,flight.advance_clear(false).unwrap());
        assert_eq!(a.player.pos,owner);a.ordinary_pearl_owner_dead();a.plan_streaming();assert!(!a.world.contains_chunk(far));
        println!("PEARL_COLLISION_WORKER_OK pending_frozen=1 async_resident=1 no_mesh=1 real_resume=1 release=1");
        // Gateway from the genuine fallback End route, with actual pearl
        // input and safe arrival. An in-flight cold reopen must not move
        // its owner or cause a second origin event at the gateway.
        a.swap_to_dimension(Dimension::Final);a.survival.mode=GameMode::Creative;a.mobs.clear();
        let pair=crate::endgame::EndGatewayPair::for_seed(a.world.seed);let at=pair.inner;
        a.endgame.boss_defeated=true;a.endgame.boss=None;a.endgame.crystal_mask=0;
        for dx in -5..=1{for dz in -1..=1{for dy in -2..=2{
            let p=at+IVec3::new(dx,dy,dz);a.world.ensure_chunk(ChunkPos::from_world(p.x,p.z));a.world.set_block_quiet(p,crate::block::AIR);
        }}}
        assert!(crate::endgame::build_gateway(&mut a.world,at).is_some());
        let stand=Vec3::new(at.x as f32-3.5,at.y as f32+0.5-(a.player.eye().y-a.player.pos.y),at.z as f32+0.5);
        a.player=Player::new(stand);a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
        a.reset_streaming_around_player();
        let from=a.player.pos;a.use_right(true);
        let mut moved=None;
        for _ in 0..8{
            a.tick_projectiles(0.05,false);
            assert_eq!(a.player.pos,from,"gateway cannot teleport the owner itself");
            let row=a.world.native_pearl_archive().unwrap().flights.rows()[0];
            if row.flight.motion==[0.,-1.,0.]{moved=Some(row);break;}
        }
        let moved=moved.expect("actual gateway flight transfer");assert_eq!(a.endgame.gateway_cooldown,2.);
        assert!((v32(moved.flight.position)-from).length()>32.);
        assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
        assert_eq!(a.world.dimension,Dimension::Final);assert_eq!(a.player.pos,from);
        assert_eq!(a.world.native_pearl_archive().unwrap().flights.rows(),&[moved]);
        let d=v32(moved.flight.position).block_pos();let dest=ChunkPos::from_world(d.x,d.z);
        if !a.world.contains_chunk(dest){await_resident(&mut a,dest);}
        a.tick_projectiles(0.05,false);
        assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
        assert_eq!(a.player.pos,v32(moved.flight.position));
        assert_eq!(a.survival.health,5.); // creative fall damage suppressed
        let arrived=a.player.pos;a.tick_projectiles(0.2,false);assert_eq!(a.player.pos,arrived);
        println!("PEARL_GATEWAY_REAL_APP_OK fallback_gateway=1 pearl_only=1 cooldown40=1 cold_reopen=1 actual_floor=1 terminal_once=1");
        #[cfg(feature="qa-pearl-end-transit-native")]
        {
            a.ordinary_pearl_owner_dead();a.swap_to_dimension(Dimension::Overworld);a.mobs.clear();
            // Use the real previous End, not a fabricated platform. The
            // mapped non-player position is one block above player arrival.
            let end=&mut a.inactive_mut(Dimension::Final).world;
            let place=FINAL_ARRIVAL+Vec3::new(0.,1.,0.);
            assert_eq!(native_end_pearl_arrival(end),Some(place));
            let floor=place.block_pos()+IVec3::new(0,-2,0);
            assert_eq!(end.get_block(floor),crate::block::VOID_STONE);
            let border=IVec3::new(52,crate::endgame::FINAL_ISLAND_TOP_Y,0);
            assert_eq!(end.get_block(border),crate::block::OBSIDIAN);
            end.set_block_quiet(border,crate::block::AIR);assert!(native_end_pearl_arrival(end).is_none());
            end.set_block_quiet(border,crate::block::OBSIDIAN);
            end.set_block_quiet(place.block_pos(),STONE);assert!(native_end_pearl_arrival(end).is_none());
            end.set_block_quiet(place.block_pos(),crate::block::AIR);
            assert_eq!(native_end_pearl_arrival(end),Some(place));
            let portal=IVec3::new(5,250,5);
            for x in 2..10{for z in 3..8{for y in 249..255{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
            a.world.set_block_quiet(portal,crate::block::FINAL_PORTAL);
            let eye_gap=a.player.eye().y-a.player.pos.y;
            a.player=Player::new(Vec3::new(3.8,250.50-eye_gap,5.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;
            a.player.on_ground=true;a.reset_streaming_around_player();let owner=a.player.pos;
            a.survival.inventory.slots[a.survival.inventory.selected]=Some(ItemStack::new(&a.items,ITEM_ENDER_PEARL,3));
            a.use_right(true);
            let id=a.world.native_pearl_archive().unwrap().flights.rows()[0].id;
            a.tick_projectiles(0.05,false);assert_eq!(a.player.pos,owner);
            let contact=a.world.native_pearl_archive().unwrap().flights.rows()[0];
            assert!(crate::pearl_kinematics::end_portal_contact(&a.world,contact.flight));
            assert!(a.native_pearl.pending_end.is_empty()); // not a swept portal hit
            a.tick_projectiles(0.05,false);assert_eq!(a.player.pos,owner);
            let after=a.world.native_pearl_archive().unwrap().flights.rows()[0];
            assert_eq!(a.native_pearl.pending_end,&[(Dimension::Overworld,after)]);
            a.tick_projectiles(0.05,false);
            assert_eq!(a.player.pos,owner);assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
            let dest=a.inactive.iter().find(|d|d.dimension==Dimension::Final).unwrap();
            let row=dest.world.native_pearl_archive().unwrap().flights.rows().iter().find(|r|r.id==id).copied().expect("real End flight destination");
            assert_eq!(row.flight.motion,after.flight.motion);assert_eq!(v32(row.flight.position),FINAL_ARRIVAL+Vec3::new(0.,1.,0.));
            assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
            assert_eq!(a.player.pos,owner);assert_eq!(a.world.dimension,Dimension::Overworld);
            #[cfg(feature="qa-pearl-end-ticket-hot")] assert!(!a.native_pearl.remote.hot(row.id));
            assert!(a.native_pearl.pending_end.is_empty());a.tick_projectiles(0.05,false);
            assert_eq!(a.inactive.iter().find(|d|d.dimension==Dimension::Final).unwrap().world.native_pearl_archive().unwrap().flights.rows(),&[row]);
            a.travel_through_final_portal();assert_eq!(a.world.dimension,Dimension::Final);
            let at=v32(row.flight.position).block_pos()+IVec3::new(1,0,0);
            // The preserved flight is already falling, so the ray may
            // cross x+1 just below the integer arrival Y. A real two-high
            // wall intersects either height; explicitly prove the kernel
            // sees the collision before asserting the terminal receipt.
            a.world.set_block_quiet(at,STONE);
            a.world.set_block_quiet(at+IVec3::new(0,-1,0),STONE);
            assert!(matches!(crate::pearl_kinematics::resident_contact(&a.world,row.flight,&a.mobs),crate::pearl_kinematics::SegmentContact::Block(_)),"actual arrival wall must intersect preserved flight {:?}",row.flight);
            let previous_health=a.survival.health;a.tick_projectiles(0.05,false);
            assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
            assert_eq!(a.player.pos,v32(row.flight.position));assert_eq!(a.survival.health,previous_health);
            let arrived=a.player.pos;a.tick_projectiles(0.2,false);assert_eq!(a.player.pos,arrived);
            println!("PEARL_END_TRANSIT_APP_OK pre_move_contact=1 next_tick=1 same_id=1 motion=1 inactive_dormant=1 cold_reopen=1 owner_enters=1 terminal_once=1 genuine_platform=1 missing_border_refused=1 occupied_arrival_refused=1 two_height_ray=1");
            #[cfg(feature="qa-pearl-end-ticket-hot")]
            {
                // Recently visited End, actual resident wall, genuine
                // input in Overworld: no owner travel until the ticketed
                // inactive flight has produced a terminal receipt.
                a.ordinary_pearl_owner_dead();a.swap_to_dimension(Dimension::Overworld);a.mobs.clear();
                assert_eq!(a.world.get_block(portal),crate::block::FINAL_PORTAL);
                a.player=Player::new(Vec3::new(3.8,250.50-eye_gap,5.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;
                a.player.on_ground=true;a.reset_streaming_around_player();let owner=a.player.pos;
                a.survival.mode=GameMode::Survival;a.survival.health=20.;
                a.survival.inventory.slots[a.survival.inventory.selected]=Some(ItemStack::new(&a.items,ITEM_ENDER_PEARL,3));
                a.use_right(true);assert_eq!(a.held_stack().unwrap().count,2);
                let hot=a.world.native_pearl_archive().unwrap().flights.rows()[0].id;
                assert!(a.native_pearl.remote.hot(hot));
                for _ in 0..3{a.tick_projectiles(0.05,false);assert_eq!(a.player.pos,owner);assert_eq!(a.world.dimension,Dimension::Overworld);}
                let remote=a.inactive.iter().find(|d|d.dimension==Dimension::Final).unwrap();
                let flight=remote.world.native_pearl_archive().unwrap().flights.rows()[0];assert_eq!(flight.id,hot);
                assert_eq!(v32(flight.flight.position),place);assert_eq!(remote.world.get_block(at),STONE);
                assert_eq!(remote.world.get_block(at+IVec3::new(0,-1,0)),STONE);
                assert!(matches!(crate::pearl_kinematics::resident_contact(&remote.world,flight.flight,&remote.mobs),crate::pearl_kinematics::SegmentContact::Block(_)),"actual resident remote wall must intersect preserved flight {:?}",flight.flight);
                a.tick_projectiles(0.05,false);
                assert_eq!(a.world.dimension,Dimension::Final);assert_eq!(a.player.pos,place);
                assert_eq!(a.survival.health,15.);assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
                assert!(!a.native_pearl.remote.hot(hot));let arrived=a.player.pos;
                a.tick_projectiles(0.2,false);assert_eq!(a.player.pos,arrived);assert_eq!(a.survival.health,15.);
                assert!(a.save_game(),"{}",a.error_message);drop(a);let a=open()?;
                assert_eq!(a.world.dimension,Dimension::Final);assert_eq!(a.player.pos,arrived);
                assert_eq!(a.survival.health,15.);assert!(!a.native_pearl.remote.hot(hot));
                assert!(a.world.native_pearl_archive().unwrap().flights.rows().is_empty());
                println!("PEARL_REMOTE_END_APP_OK hot_owner=1 actual_inactive_collision=1 no_player_portal=1 raw5=1 debit1=1 terminal_once=1 cold_reopen=1");
            }
        }

    }
    #[cfg(feature="qa-pearl-end-transit-native")]
    if let Some(path)=std::env::var_os("TECHCRAFT_PEARL_TRANSIT_WITNESS"){std::fs::write(path,&witness).map_err(|e|e.to_string())?;}
    #[cfg(not(feature="qa-pearl-end-transit-native"))]
    if let Some(path)=std::env::var_os("TECHCRAFT_NATIVE_PEARL_WITNESS"){std::fs::write(path,witness).map_err(|e|e.to_string())?;}
    println!("PEARL_ORDINARY_APP_OK ordinary=1 debit=1 cooldown20=1 split=1 sprite=12 interpolation=1 cold_reopens=2 terminal=1 fall_raw5=1 endermite_preteleport=1 persisted=1 no_replay=1 creative=1 death_discard=1 watermark=2");
    Ok(())
}
