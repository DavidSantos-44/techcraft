//! CPS5: dimension-local fixed-tick phase and deterministic TechCraft
//! random stream on the exact CPS4 native envelope. Technical QA only;
//! no normal App registration, elapsed wall time or Java RNG claim.
use crate::{
    composter_world_rack::{self as cps4, WorldRacks}, dimension::Dimension,
    world::World, streaming::ChunkStreamer, composter_rack::Tick, save::SaveGame,
};
const STEP:f64=0.05f32 as f64;
const MAX_FRAME:f64=0.1f32 as f64;
const MAX_FILE:usize=128*1024*1024+3*4096*15+512;
const GAMMA:u64=0x9E3779B97F4A7C15;
const DOMAIN:u64=0x435053355f524e47;

#[derive(Clone,Copy,Debug,Default,PartialEq)]
struct Phase { seconds:f64, draws:u64 }
impl Phase {
    fn checked(seconds:f64,draws:u64)->Option<Self>{
        (seconds.is_finite()&&seconds>=0.&&seconds<STEP&&!seconds.is_sign_negative()
            &&draws<=u64::MAX-8).then_some(Self{seconds,draws})
    }
    fn advance(self,dt:f32)->Option<(Self,u8)> {
        if !dt.is_finite()||dt<0.{return None;}
        let mut left=self.seconds+f64::from(dt).min(MAX_FRAME);
        let mut due=0;
        while left>=STEP {left-=STEP;due+=1;}
        if due>2{return None;}
        Some((Self::checked(left,self.draws)?,due))
    }
    fn next(&mut self,seed:u64,dim:Dimension)->Option<f64>{
        let count=self.draws.checked_add(1)?;
        Self::checked(self.seconds,count)?;
        let mut x=(seed^DOMAIN^u64::from(dim.id()).wrapping_mul(GAMMA)).wrapping_add(count.wrapping_mul(GAMMA));
        x=(x^(x>>30)).wrapping_mul(0xBF58476D1CE4E5B9);
        x=(x^(x>>27)).wrapping_mul(0x94D049BB133111EB);
        x^=x>>31;
        self.draws=count;
        Some((x>>11) as f64*(1./9007199254740992.))
    }
}
#[derive(Clone,Debug,PartialEq)]
pub struct WorldClock {base_seed:u64, phases:[Phase;3]}
impl WorldClock{
    pub fn new(base_seed:u64)->Self{Self{base_seed,phases:[Phase::default();3]}}
    fn admits(&self,w:&World)->bool{w.seed==w.dimension.seed_for(self.base_seed)}
    pub fn phase(&self,dim:Dimension)->(f64,u64){let p=self.phases[dim.id()as usize];(p.seconds,p.draws)}
    /// Explicit draw only: the caller must request it after validating the
    /// transaction. A refused world never advances the stream.
    pub fn uniform(&mut self,w:&World)->Option<f64>{
        if !self.admits(w){return None;}
        self.phases[w.dimension.id()as usize].next(self.base_seed,w.dimension)
    }
    /// Only the supplied active native dimension advances. Dormant chunks
    /// remain frozen according to CPS4's real streaming admission. Paused
    /// frames do not advance any dimension. The caller owns and supplies
    /// the actual streamer for this world; ChunkStreamer has no dimension tag.
    pub fn advance(&mut self,racks:&mut WorldRacks,w:&World,stream:&ChunkStreamer,dt:f32,paused:bool)->Option<Vec<Tick>>{
        if !self.admits(w)||racks.base_seed()!=self.base_seed||racks.rack(w).is_none(){return None;}
        let i=w.dimension.id()as usize;
        let (next,n)=self.phases[i].advance(dt)?;
        if paused{return Some(Vec::new());}
        let mut ticks=Vec::with_capacity(n as usize);
        for _ in 0..n {ticks.push(racks.tick_active(w,stream)?);}
        self.phases[i]=next;
        Some(ticks)
    }
}
#[cfg(feature="qa-composter-world-actions")]
impl WorldClock {
    /// Copies the tiny draw cursor, never the world/rack/inventory. Commit
    /// only after the underlying native transaction has actually accepted.
    /// No draw on first item, client prediction, level 7, invalid item or
    /// rejected transfer. This remains the TechCraft scoped QA RNG.
    pub fn player_use(&mut self,racks:&mut WorldRacks,w:&mut World,p:crate::math::IVec3,slot:&mut Option<crate::item::ItemStack>,items:&crate::item::ItemRegistry,client:bool,creative:bool)->crate::composter::PlayerUse {
        use crate::composter::PlayerUse;
        if !self.admits(w)||racks.base_seed()!=self.base_seed{return PlayerUse::Refused;}
        let dim=w.dimension;let i=dim.id() as usize;let mut candidate=self.phases[i];
        let result=racks.player_use(w,p,slot,items,client,creative,||candidate.next(self.base_seed,dim).unwrap_or(f64::NAN));
        if matches!(result,PlayerUse::Success{..})&&!client{self.phases[i]=candidate;}
        result
    }
    pub fn hopper_in(&mut self,racks:&mut WorldRacks,w:&mut World,p:crate::math::IVec3,face:crate::math::IVec3,view:&mut crate::composter::HopperInput,slot:&mut Option<crate::item::ItemStack>,items:&crate::item::ItemRegistry)->crate::composter::Attempt {
        use crate::composter::Attempt;
        if !self.admits(w)||racks.base_seed()!=self.base_seed{return Attempt::Refused;}
        let dim=w.dimension;let i=dim.id() as usize;let mut candidate=self.phases[i];
        let result=racks.hopper_input(w,p,face,view,slot,items,||candidate.next(self.base_seed,dim).unwrap_or(f64::NAN));
        if matches!(result,Attempt::Accepted{..}){self.phases[i]=candidate;}
        result
    }
    pub fn extract(&mut self,racks:&mut WorldRacks,w:&World,p:crate::math::IVec3,items:&crate::item::ItemRegistry,drops:&mut Vec<crate::drops::DroppedItem>,client:bool)->crate::composter::ManualExtract {
        use crate::composter::{ExtractRolls,ManualExtract};
        if !self.admits(w)||racks.base_seed()!=self.base_seed{return ManualExtract::Refused;}
        let Some(rack)=racks.rack_mut(w)else{return ManualExtract::Refused;};
        let dim=w.dimension;let i=dim.id() as usize;let mut candidate=self.phases[i];
        let result=rack.extract(w,p,items,drops,client,||{
            let offset=std::array::from_fn(|_|candidate.next(self.base_seed,dim).map_or(f32::NAN,|d|((d*16777216.).floor() as f32)/16777216.));
            let motion=std::array::from_fn(|_|candidate.next(self.base_seed,dim).unwrap_or(f64::NAN));
            ExtractRolls{offset,motion}
        });
        if matches!(result,ManualExtract::Success{spawned:true,..})&&!client{self.phases[i]=candidate;}
        result
    }
}
pub fn seal(native:&[u8],racks:&WorldRacks,clock:&WorldClock)->Option<Vec<u8>> {
    if racks.base_seed()!=clock.base_seed{return None;}
    let inner=cps4::seal(native,racks)?;
    let mut b=b"CPS5".to_vec();
    b.extend_from_slice(&u32::try_from(inner.len()).ok()?.to_le_bytes());
    b.extend_from_slice(&inner);
    for p in clock.phases {
        Phase::checked(p.seconds,p.draws)?;
        b.extend_from_slice(&p.seconds.to_bits().to_le_bytes());
        b.extend_from_slice(&p.draws.to_le_bytes());
    }
    b.extend_from_slice(crate::updater::sha256_hex(&b).as_bytes());
    b.extend_from_slice(&crate::texpack::crc32(&b).to_le_bytes());
    (b.len()<=MAX_FILE).then_some(b)
}
pub fn open_bytes(bytes:&[u8])->Option<(Vec<u8>,SaveGame,WorldRacks,WorldClock)> {
    if bytes.len()>MAX_FILE{return None;}
    let (hashed,crc)=bytes.split_at_checked(bytes.len().checked_sub(4)?)?;
    if crate::texpack::crc32(hashed)!=u32::from_le_bytes(crc.try_into().ok()?){return None;}
    let (body,digest)=hashed.split_at_checked(hashed.len().checked_sub(64)?)?;
    if crate::updater::sha256_hex(body).as_bytes()!=digest||body.get(..4)?!=b"CPS5"{return None;}
    let n=u32::from_le_bytes(body.get(4..8)?.try_into().ok()?)as usize;
    let end=8usize.checked_add(n)?;
    if body.len()!=end.checked_add(48)?{return None;}
    let (native,game,racks)=cps4::open_bytes(body.get(8..end)?)?;
    let mut clock=WorldClock::new(game.base_seed);
    for (i,p) in clock.phases.iter_mut().enumerate(){
        let at=end+i*16;
        let seconds=f64::from_bits(u64::from_le_bytes(body.get(at..at+8)?.try_into().ok()?));
        let draws=u64::from_le_bytes(body.get(at+8..at+16)?.try_into().ok()?);
        *p=Phase::checked(seconds,draws)?;
    }
    Some((native,game,racks,clock))
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::COMPOSTER,math::IVec3,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE},
        chunk::ChunkPos,streaming::StreamConfig,save::{self,SaveExtras}};
    use std::collections::HashMap;
    fn native(seed:u64,w:&[World;3])->Vec<u8>{
        let e=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        save::game_to_bytes_dimensions(seed,&w[0],None,&e,&[(&w[1],&e),(&w[2],&e)])
    }
    #[test]
    fn composter_world_clock_cps5_scope_reopen(){
        let seed=0x9167;let p=IVec3::new(4,150,4);let items=ItemRegistry::new();
        let mut w=Dimension::ALL.map(|d|World::new_dimension(seed,d));
        let mut racks=WorldRacks::new(seed);let mut clock=WorldClock::new(seed);
        let mut stream=ChunkStreamer::new(StreamConfig{radius:0,unload_margin:0,load_budget:1});
        for world in &mut w {
            world.set_block_quiet(p,COMPOSTER);
            let mut slot=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,7));
            for _ in 0..7 {racks.player_use(world,p,&mut slot,&items,false,false,||0.);}
            assert!(slot.is_none());
        }
        stream.plan(&mut w[0],ChunkPos::new(0,0),1);
        assert_eq!(clock.advance(&mut racks,&w[0],&stream,0.025,false).unwrap().len(),0);
        assert_eq!(clock.advance(&mut racks,&w[0],&stream,0.025,true).unwrap().len(),0);
        let a=clock.uniform(&w[0]).unwrap();
        let b=clock.uniform(&w[1]).unwrap();
        assert_ne!(a,b);
        assert_eq!(clock.advance(&mut racks,&w[0],&stream,0.025,false).unwrap().len(),1);
        assert_eq!(racks.rack(&w[0]).unwrap().pending_ticks(&w[0],p),Some(19));
        assert_eq!(racks.rack(&w[1]).unwrap().pending_ticks(&w[1],p),Some(20));
        let mut nether_stream=ChunkStreamer::new(StreamConfig{radius:0,unload_margin:0,load_budget:1});
        nether_stream.plan(&mut w[1],ChunkPos::new(0,0),1);
        for _ in 0..10 {assert_eq!(clock.advance(&mut racks,&w[1],&nether_stream,3.,false).unwrap().len(),2);}
        assert_eq!(racks.rack(&w[1]).unwrap().analog(&w[1],p),Some(8));
        assert_eq!(racks.rack(&w[0]).unwrap().pending_ticks(&w[0],p),Some(19));
        let end_stream=ChunkStreamer::new(StreamConfig{radius:0,unload_margin:0,load_budget:1});
        assert_eq!(clock.advance(&mut racks,&w[2],&end_stream,0.025,false).unwrap().len(),0);
        let old=clock.clone();let old_r=racks.clone();
        let wrong=World::new_dimension(seed+1,Dimension::Overworld);
        assert!(clock.advance(&mut racks,&wrong,&stream,1.,false).is_none());
        assert!(clock.uniform(&wrong).is_none());
        assert!(clock.advance(&mut racks,&w[0],&stream,f32::NAN,false).is_none());
        assert_eq!(clock,old);assert_eq!(racks,old_r);
        let n=native(seed,&w);
        let old_cps4=cps4::seal(&n,&racks).unwrap();
        let sealed=seal(&n,&racks,&clock).unwrap();
        let (nn,g,rr,mut reopened)=open_bytes(&sealed).unwrap();
        assert_eq!(nn,n);assert_eq!(rr,racks);assert_eq!(reopened,clock);
        assert_eq!(cps4::seal(&nn,&rr).unwrap(),old_cps4);
        assert_eq!(clock.uniform(&g.world),reopened.uniform(&g.world));
        assert_eq!(clock.phase(Dimension::Final).0,f64::from(0.025f32));
        assert!(cps4::open_bytes(&sealed).is_none());assert!(open_bytes(&old_cps4).is_none());
        assert!(save::game_from_bytes(&sealed).is_err());
        let mut forged=sealed[..sealed.len()-68].to_vec();
        let at=forged.len()-48;
        forged[at..at+8].copy_from_slice(&f64::NAN.to_bits().to_le_bytes());
        forged.extend_from_slice(crate::updater::sha256_hex(&forged).as_bytes());
        forged.extend_from_slice(&crate::texpack::crc32(&forged).to_le_bytes());
        assert!(open_bytes(&forged).is_none());
        let mut exhausted=Phase::checked(0.,u64::MAX-8).unwrap();
        let old=exhausted;
        assert!(exhausted.next(seed,Dimension::Final).is_none());assert_eq!(exhausted,old);
        println!("COMPOSTER_WORLD_CPS5_OK dimensions=3 native_exact=1 cps4_exact=1 phase_independent=1 paused_frozen=1 rng_replay=1 wrong_seed_refused=1 ordinary_refused=1 invalid_phase_refused=1");
    }
    #[cfg(feature="qa-composter-world-actions")]
    #[test]
    fn composter_world_actions_native_draw_transactions(){
        use crate::{composter::{Attempt,PlayerUse,ManualExtract,HopperInput},item::{ITEM_STONE,ITEM_BONE_MEAL}};
        let seed=0x6743_12;let p=IVec3::new(4,150,4);let items=ItemRegistry::new();
        let mut worlds=Dimension::ALL.map(|d|World::new_dimension(seed,d));
        for w in &mut worlds{w.set_block_quiet(p,COMPOSTER);}
        let mut racks=WorldRacks::new(seed);let mut clock=WorldClock::new(seed);
        let mut pie=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,8));
        let mut stone=Some(ItemStack::new(&items,ITEM_STONE,1));
        let w=&mut worlds[0];
        assert_eq!(clock.player_use(&mut racks,w,p,&mut stone,&items,false,false),PlayerUse::PassToDefault);
        assert!(matches!(clock.player_use(&mut racks,w,p,&mut pie,&items,true,false),PlayerUse::Success{raised:None,..}));
        assert_eq!(pie.unwrap().count,8);assert_eq!(clock.phase(w.dimension).1,0);
        assert!(matches!(clock.player_use(&mut racks,w,p,&mut pie,&items,false,false),PlayerUse::Success{raised:Some(true),..}));
        assert_eq!(pie.unwrap().count,7);assert_eq!(clock.phase(w.dimension).1,0);
        let mut view=HopperInput::default();
        assert_eq!(clock.hopper_in(&mut racks,w,p,IVec3::new(1,0,0),&mut view,&mut pie,&items),Attempt::Refused);
        assert_eq!(clock.phase(w.dimension).1,0);
        assert_eq!(clock.hopper_in(&mut racks,w,p,IVec3::new(0,1,0),&mut view,&mut pie,&items),Attempt::Accepted{raised:true});
        assert_eq!(clock.phase(w.dimension).1,1);assert_eq!(pie.unwrap().count,6);
        assert_eq!(clock.hopper_in(&mut racks,w,p,IVec3::new(0,1,0),&mut view,&mut pie,&items),Attempt::Refused);
        assert_eq!(clock.phase(w.dimension).1,1);
        for _ in 0..5 {assert!(matches!(clock.player_use(&mut racks,w,p,&mut pie,&items,false,false),PlayerUse::Success{raised:Some(true),..}));}
        assert_eq!(pie.unwrap().count,1);assert_eq!(clock.phase(w.dimension).1,6);
        assert!(matches!(clock.player_use(&mut racks,w,p,&mut pie,&items,false,false),PlayerUse::Success{raised:None,..}));
        assert_eq!(clock.phase(w.dimension).1,6);
        let mut stream=ChunkStreamer::new(StreamConfig{radius:0,unload_margin:0,load_budget:1});
        stream.plan(w,ChunkPos::new(0,0),1);
        for _ in 0..10{clock.advance(&mut racks,w,&stream,0.1,false).unwrap();}
        assert_eq!(racks.rack(w).unwrap().analog(w,p),Some(8));
        assert_eq!(clock.phase(Dimension::Infernal).1,0);
        let data=native(seed,&worlds);let b=seal(&data,&racks,&clock).unwrap();
        let (_,g,mut r2,mut c2)=open_bytes(&b).unwrap();
        let mut left=Vec::new();let mut right=Vec::new();
        assert!(matches!(clock.extract(&mut racks,&worlds[0],p,&items,&mut left,true),ManualExtract::Success{spawned:false,..}));
        assert!(left.is_empty());assert_eq!(clock.phase(Dimension::Overworld).1,6);
        assert!(matches!(clock.extract(&mut racks,&worlds[0],p,&items,&mut left,false),ManualExtract::Success{spawned:true,..}));
        assert!(matches!(c2.extract(&mut r2,&g.world,p,&items,&mut right,false),ManualExtract::Success{spawned:true,..}));
        assert_eq!(left.len(),1);assert_eq!(right.len(),1);
        assert_eq!(left[0].stack.item,ITEM_BONE_MEAL);assert_eq!(left[0].pos,right[0].pos);assert_eq!(left[0].vel,right[0].vel);
        assert_eq!(clock,c2);assert_eq!(clock.phase(Dimension::Overworld).1,11);
        assert_eq!(c2.extract(&mut r2,&g.world,p,&items,&mut right,false),ManualExtract::Pass);
        assert_eq!(right.len(),1);assert_eq!(c2.phase(Dimension::Overworld).1,11);
        let w=&mut worlds[1];let mut pie=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,2));
        assert!(matches!(clock.player_use(&mut racks,w,p,&mut pie,&items,false,false),PlayerUse::Success{raised:Some(true),..}));
        clock.phases[1].draws=u64::MAX-8;
        let old=racks.clone();let old_clock=clock.clone();
        assert_eq!(clock.player_use(&mut racks,w,p,&mut pie,&items,false,false),PlayerUse::Refused);
        assert_eq!(racks,old);assert_eq!(clock,old_clock);assert_eq!(pie.unwrap().count,1);
        println!("COMPOSTER_WORLD_ACTIONS_OK zero_draw_first=1 client_no_draw=1 invalid_no_draw=1 accepted_draws=6 extraction_draws=5 exact_reopen_drop=1 duplicate_refused=1 exhausted_atomic=1 native_dimensions=3");
    }

}
