//! Selected actual App completed-tick goat run-up/ram contact adapter.
//! No ordinary activation or save codec. The receiver uses the factual
//! initial source impulse mapped to the engine's velocity units; later
//! drag/trajectory and armored resistance are separate.
use super::*;
use crate::shell::Difficulty;
use crate::{mobs_restantes::{goat_runup_movement::{self as prep},goat_ram_terminal::{self as ram},ram_policy,goat_ram_force},
    damage_window::DamageWindow,player_contact_damage::{self,Contact,ContactKind},
    slime_spawn::{SchedulerRandom,NaturalDraws},shield::ShieldBlock};
enum Phase{Prep(prep::Session),Ram(ram::Ram),Cooldown(ram_policy::Delay),
    #[cfg(feature="qa-goat-repeat-app")] Memory(crate::mobs_restantes::goat_ram_memory::MemoryClock)}
#[derive(Clone,Copy,Debug)]
pub(super) struct Hit{pub raw:f32,pub blocked:bool,pub force:f64,pub old:Vec3,pub initial:Vec3,pub tick:u64}
pub(super) struct Session{id:u64,phase:Phase,window:DamageWindow,pub invalid:bool,pub hit:Option<Hit>,pub terminal:Option<ram::Reason>,pub cooldown:Option<u16>,pub completed:u64,
    #[cfg(feature="qa-goat-repeat-app")] pub(super) repeat:bool,
    #[cfg(feature="qa-goat-repeat-app")] pub(super) encounters:u32}
impl App{
    // No ordinary entry point borrows the selected proof.
    #[cfg(any(test,feature="qa-goat-native-ram-stage"))]
    pub(super) fn start_goat_native_app_proof(&mut self,id:u64)->bool{
        if self.goat_native_session.is_some()||self.world.dimension!=Dimension::Overworld
            ||self.survival.mode!=GameMode::Survival||self.survival.armor.iter().any(Option::is_some){return false;}
        let Some(clock)=self.native_clock else{return false;};
        let target=self.player.pos.block_pos();let streamer=&self.streamer;
        let Some(g)=self.mobs.iter_mut().find(|m|m.id==id&&m.kind==MobKind::Goat)else{return false;};
        let Some(p)=g.start_goat_runup(&self.world,target,clock.simulated_ticks(),|p|streamer.is_active(ChunkPos::from_world(p.x,p.z)))else{return false;};
        g.goat_native_owned=true;
        #[cfg(feature="qa-goat-native-ram-stage")] {g.farm_kept=true;}
        self.goat_native_session=Some(Session{id,phase:Phase::Prep(p),window:DamageWindow::default(),invalid:false,hit:None,terminal:None,cooldown:None,completed:0,#[cfg(feature="qa-goat-repeat-app")] repeat:false,#[cfg(feature="qa-goat-repeat-app")] encounters:0});true
    }
    #[cfg(feature="qa-goat-native-ram-stage")]
    pub(super) fn goat_cooldown_record(&self)->Option<crate::mobs_restantes::goat_cooldown_archive::Record>{
        let s=self.goat_native_session.as_ref()?;if s.invalid{return None;}
        let Phase::Cooldown(delay)=&s.phase else{return None;};
        let clock=self.native_clock?;if delay.last()!=clock.simulated_ticks(){return None;}
        let g=self.mobs.iter().find(|m|m.id==s.id&&m.kind==MobKind::Goat&&m.health>0.&&m.farm_kept&&m.goat_native_owned)?;
        let r=crate::mobs_restantes::goat_cooldown_archive::Record{id:s.id,last:delay.last(),remaining:delay.remaining(),screaming:g.goat_screaming()};
        r.valid().then_some(r)
    }
    #[cfg(feature="qa-goat-native-ram-stage")]
    pub(super) fn restore_goat_cooldown(&mut self,r:crate::mobs_restantes::goat_cooldown_archive::Record)->bool{
        let Some(clock)=self.native_clock else{return false;};
        let Some(g)=self.mobs.iter_mut().find(|m|m.id==r.id&&m.kind==MobKind::Goat&&m.health>0.&&m.farm_kept)else{return false;};
        let Some(delay)=r.restore(g.id,clock.simulated_ticks(),g.goat_screaming())else{return false;};
        g.goat_native_owned=true;
        self.goat_native_session=Some(Session{id:r.id,phase:Phase::Cooldown(delay),window:DamageWindow::default(),invalid:false,hit:None,terminal:None,cooldown:Some(r.remaining),completed:0,#[cfg(feature="qa-goat-repeat-app")] repeat:false,#[cfg(feature="qa-goat-repeat-app")] encounters:0});true
    }
    #[cfg(feature="qa-goat-repeat-app")]
    pub(super) fn restore_goat_repeat(&mut self,id:u64,row:Option<crate::mobs_restantes::goat_ram_memory_archive::Record>)->bool{
        use crate::mobs_restantes::goat_ram_memory::MemoryClock;
        let Some(clock)=self.native_clock else{return false;};
        let Some(g)=self.mobs.iter_mut().find(|m|m.id==id&&m.kind==MobKind::Goat&&m.health>0.&&m.farm_kept)else{return false;};
        let m=match row{Some(r)=>r.restore(id,clock.simulated_ticks()),None=>MemoryClock::restore(clock.simulated_ticks(),None)};
        let Some(m)=m else{return false;};g.goat_native_owned=true;
        self.goat_native_session=Some(Session{id,phase:Phase::Memory(m),window:DamageWindow::default(),invalid:false,hit:None,terminal:None,cooldown:row.map(|r|r.remaining),completed:0,repeat:true,encounters:0});true
    }
    #[cfg(feature="qa-goat-repeat-app")]
    pub(super) fn goat_repeat_record(&self)->Option<Option<crate::mobs_restantes::goat_ram_memory_archive::Record>>{
        let s=self.goat_native_session.as_ref()?;if s.invalid||!s.repeat{return None;}
        let t=self.native_clock?.simulated_ticks();
        if !self.mobs.iter().any(|m|m.id==s.id&&m.kind==MobKind::Goat&&m.health>0.&&m.farm_kept&&m.goat_native_owned){return None;}
        match &s.phase{
            Phase::Memory(m)=>{let(last,remaining)=m.archived();if last!=t{return None;}
                Some(remaining.map(|n|crate::mobs_restantes::goat_ram_memory_archive::Record{id:s.id,last,remaining:n}))},
            // RAM_TARGET/run-up position is source transient, not a durable
            // integer. A cold re-admission replans from the saved body.
            Phase::Prep(_)|Phase::Ram(_)=>Some(None),
            Phase::Cooldown(_)=>None,
        }
    }
    pub(super) fn complete_goat_native_ticks(&mut self,before:u64,advanced:crate::native_world_clock::Clock){
        if self.goat_native_session.is_none(){return;}
        for tick in before+1..=advanced.simulated_ticks(){
            let Some(mut s)=self.goat_native_session.take()else{return;};
            self.goat_native_tick(&mut s,tick);
            self.goat_native_session=Some(s);
        }
    }
    fn goat_native_tick(&mut self,s:&mut Session,tick:u64){
        if s.invalid{return;}
        if self.world.dimension!=Dimension::Overworld||self.survival.is_dead()||self.survival.mode!=GameMode::Survival
            ||self.survival.armor.iter().any(Option::is_some)||self.settings.difficulty==Difficulty::Peaceful{
            s.invalid=true;return;
        }
        s.completed=s.completed.saturating_add(1);s.window.tick();
        let target=self.player.pos.block_pos();let body=self.player.aabb();
        #[cfg(feature="qa-goat-repeat-app")] let tempted=self.held_stack().is_some_and(|st|st.item==crate::item::ITEM_WHEAT);
        let streamer=&self.streamer;
        let active=|p:IVec3|streamer.is_active(ChunkPos::from_world(p.x,p.z));
        let Some(g)=self.mobs.iter_mut().find(|m|m.id==s.id&&m.kind==MobKind::Goat&&m.goat_native_owned&&m.health>0.)else{s.invalid=true;return;};
        match &mut s.phase{
            Phase::Prep(p)=>{
                match g.tick_goat_runup(&self.world,p,target,tick,active){
                    prep::Event::Ready(_)=>{
                        let Some(r)=g.begin_goat_ram(p)else{s.invalid=true;return;};s.phase=Phase::Ram(r);
                    },
                    prep::Event::Approaching|prep::Event::Preparing|prep::Event::Replanned=>{},
                    _=>{
                        #[cfg(feature="qa-goat-repeat-app")]
                        if s.repeat{
                            let at=g.pos.block_pos();let mut rng=SchedulerRandom::for_chunk(self.world.seed^s.id,tick,ChunkPos::from_world(at.x,at.z));
                            let Some(n)=ram_policy::sample_cooldown(g.goat_screaming(),|n|rng.bounded(n))else{s.invalid=true;return;};
                            let Some(memory)=crate::mobs_restantes::goat_ram_memory::MemoryClock::restore(tick,Some(n))else{s.invalid=true;return;};
                            s.phase=Phase::Memory(memory);s.cooldown=Some(n);return;
                        }
                        s.invalid=true;
                    },
                }
            },
            Phase::Ram(r)=>{
                let at=g.pos.block_pos();
                let mut rng=SchedulerRandom::for_chunk(self.world.seed^s.id,tick,ChunkPos::from_world(at.x,at.z));
                let e=g.tick_goat_ram(&self.world,r,tick,Some(body),&mut self.drops,active,|n|rng.bounded(n));
                match e{
                    ram::Event::Running=>{},
                    ram::Event::Finished{reason,cooldown}=>{
                        if s.terminal.is_some(){s.invalid=true;return;}
                        s.terminal=Some(reason);s.cooldown=Some(cooldown);
                        let source=g.pos;
                        let haste=g.effects.amplifier(EffectKind::Speed);
                        let slow=g.effects.amplifier(EffectKind::Slowness);
                        let speed=goat_ram_force::SOURCE_MOVE_ATTRIBUTE*ram_policy::RAM_SPEED_MULTIPLIER*g.effects.speed_multiplier();
                        let baby=g.is_juvenile();
                        if let ram::Reason::Hit{raw_damage,dir}=reason{
                            let contact=Contact{kind:ContactKind::HostileLivingMelee,raw_hp:raw_damage,source_pos:source};
                            let mut shield_rng=SchedulerRandom::for_chunk(self.world.seed^s.id^0x2f8911,tick,ChunkPos::from_world(at.x,at.z));
                            let Some(next)=player_contact_damage::stage_contact(&self.survival,self.shield,s.window,&self.items,self.settings.difficulty,self.player.yaw,self.player.pos,contact,||shield_rng.unit())else{s.invalid=true;return;};
                            let blocked=matches!(next.block,ShieldBlock::Blocked{..});
                            let Some(force)=goat_ram_force::force(speed,haste,slow,blocked,baby)else{s.invalid=true;return;};
                            let old=self.player.vel*0.05;
                            let Some(initial)=goat_ram_force::initial(old,dir,force,0.,self.player.on_ground)else{s.invalid=true;return;};
                            // Commit actual HP, armor/shield and window exactly
                            // once; source impulse converted to engine units.
                            self.survival=next.player;self.shield=next.shield;s.window=next.window;
                            self.player.knockback.x=initial.x*20.;self.player.knockback.z=initial.z*20.;
                            if self.player.on_ground{self.player.knockback.y=(initial.y*20.).max(0.);}
                            s.hit=Some(Hit{raw:raw_damage,blocked,force,old,initial,tick});
                        }
                        #[cfg(feature="qa-goat-repeat-app")]
                        if s.repeat{
                            let Some(memory)=crate::mobs_restantes::goat_ram_memory::MemoryClock::restore(tick,Some(cooldown))else{s.invalid=true;return;};
                            s.phase=Phase::Memory(memory);s.encounters=s.encounters.saturating_add(1);return;
                        }
                        let Some(delay)=ram_policy::Delay::restore(tick,cooldown)else{s.invalid=true;return;};
                        s.phase=Phase::Cooldown(delay);
                    },
                    _=>s.invalid=true,
                }
            },
            Phase::Cooldown(delay)=>{
                if delay.tick(tick).is_none(){s.invalid=true;}
                // One selected encounter only, leave the receipt and delay.
                // Normal target re-admission is a separate step.
            },
            #[cfg(feature="qa-goat-repeat-app")]
            Phase::Memory(memory)=>{
                use crate::mobs_restantes::{goat_ram_memory::{Event,MemoryClock},goat_readmission::{self as readmit,Target,Identity,Memory,Border}};
                let Some(event)=memory.tick(tick)else{s.invalid=true;return;};
                // Erasure finishes this behavior tick; source RAM activity
                // can begin on the next tick when the memory is absent.
                if event!=Event::Absent{return;}
                let from=g.pos+Vec3::new(0.,0.8,0.);let to=self.player.pos+Vec3::new(0.,0.9,0.);let delta=to-from;let dist=delta.length();
                let visible=dist.is_finite()&&dist>0.0001&&raycast(&self.world,from,delta.normalized(),dist).is_none_or(|h|h.distance>=dist-0.001);
                let limit=f64::from(self.world.dimension.coord_limit());
                let mem=Memory{cooldown_absent:memory.absent(),breed_absent:g.courtship_target.is_none(),tempting_absent:!tempted,ram_target_absent:true};
                let candidate=Target{id:Identity::Player,kind:None,feet:self.player.pos,body,alive:!self.survival.is_dead(),visible,attackable:self.survival.mode==GameMode::Survival,effective_range:16.};
                if readmit::nearest(g.id,g.pos,mem,Border{min_x:-limit,max_x:limit,min_z:-limit,max_z:limit},&[candidate]).is_none(){return;}
                if let Some(p)=g.start_goat_runup(&self.world,target,tick,active){
                    s.phase=Phase::Prep(p);s.hit=None;s.terminal=None;s.cooldown=None;
                }else{
                    let at=g.pos.block_pos();let mut rng=SchedulerRandom::for_chunk(self.world.seed^s.id,tick,ChunkPos::from_world(at.x,at.z));
                    let Some(n)=ram_policy::sample_cooldown(g.goat_screaming(),|n|rng.bounded(n))else{s.invalid=true;return;};
                    let Some(m)=MemoryClock::restore(tick,Some(n))else{s.invalid=true;return;};s.phase=Phase::Memory(m);s.cooldown=Some(n);
                }
            }
        }
    }
}
#[cfg(test)]
#[test]
fn goat_native_ram_app_actual_completed_body_hit_shield_and_pause(){
    use crate::{block::{STONE,AIR},item::{ItemStack,ITEM_SHIELD}};
    fn setup(shielded:bool)->Box<App>{
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));
        a.world=World::new(73);a.base_seed=73;a.world.generate_area(ChunkPos::new(0,0),2);
        for x in -6..=22{for z in -6..=22{for y in 219..224{
            a.world.set_block_quiet(IVec3::new(x,y,z),if y==219{STONE}else{AIR});
        }}}
        a.player=Player::new(Vec3::new(8.5,220.,8.5));a.player.on_ground=true;
        a.player.yaw=std::f32::consts::FRAC_PI_2;
        a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
        // Keep natural food regeneration outside this isolated hit/receipt witness.
        a.survival.hunger=17.;a.survival.saturation=0.;
        a.settings.difficulty=Difficulty::Normal;a.eco=None;a.eco_texto=None;a.mobs.clear();a.drops.clear();
        a.mobs.push(Mob::new(MobKind::Goat,Vec3::new(2.5,220.,10.5),21));
        a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.loading=None;
        a.native_clock=Some(crate::native_world_clock::Clock::fresh());
        a.streamer.prime(&mut a.world,ChunkPos::new(0,0),2);
        if shielded{
            a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_SHIELD,1));
            a.mouse_right=true;a.use_right(true);
        }
        assert!(a.start_goat_native_app_proof(21));a
    }
    let mut force:Option<f64>=None;
    for shielded in [false,true]{
        let mut a=setup(shielded);
        a.screen=ShellScreen::Paused;a.update(0.1);
        assert_eq!(a.goat_native_session.as_ref().unwrap().completed,0);
        a.screen=ShellScreen::Playing;
        for _ in 0..200{
            a.update(0.05);
            let scope=a.goat_native_session.as_ref().unwrap();assert!(!scope.invalid);
            if scope.terminal.is_some(){break;}
        }
        let scope=a.goat_native_session.as_ref().unwrap();
        let hit=scope.hit.expect("real body contact");
        assert_eq!(hit.raw,2.);assert_eq!(hit.blocked,shielded);
        assert!(hit.initial.x>0.&&hit.initial.y<=0.4&&hit.tick>20);
        assert_eq!(a.survival.health,if shielded{20.}else{18.});
        if shielded{assert!((hit.force-force.unwrap()*0.5).abs()<1.0e-6);}else{force=Some(hit.force);}
        let before=scope.cooldown.unwrap();
        for _ in 0..20{a.update(0.05);}
        let scope=a.goat_native_session.as_ref().unwrap();assert!(!scope.invalid);
        let Phase::Cooldown(delay)=&scope.phase else{panic!("cooldown missing");};
        assert_eq!(delay.remaining(),before-20);assert_eq!(a.survival.health,if shielded{20.}else{18.});
        assert_eq!(scope.hit.unwrap().tick,hit.tick);
        assert!(!a.save_game(),"no unarchived selected body may silently save");
    }
    println!("GOAT_NATIVE_APP_OK actual_update=1 body_contact=1 unshielded_damage2=1 shield_zero_hp_half_force=1 paused0=1 cooldown20=1 one_receipt=1 save_refusal=1");
}
