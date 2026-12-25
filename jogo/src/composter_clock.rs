//! Independent TechCraft clock and deterministic draw stream for signed
//! composter CPS2 rooms. Not Java RNG sequence or world scheduler parity.
//! CPS1 remains byte-identical and its reader refuses CPS2.
use std::path::Path;
use crate::{composter::ExtractRolls,composter_rack::{self as qa,Rack},save::SaveGame};
const STEP:f64=0.05f32 as f64;
const MAX_FRAME:f64=0.1f32 as f64;
const GAMMA:u64=0x9E3779B97F4A7C15;
const DOMAIN:u64=0x435053325F524E47;
const MAX_FILE:usize=128*1024*1024+4096*14+256;
pub const ROOT:&[u8]=b"TECHCRAFT CPS2 QA ROOT\n";
pub const ROOM:&[u8]=b"TECHCRAFT CPS2 QA ROOM\n";
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct State{phase:f64,draws:u64}
impl Default for State{fn default()->Self{Self{phase:0.,draws:0}}}
impl State{
    pub fn phase(self)->f64{self.phase}
    pub fn draws(self)->u64{self.draws}
    fn checked(phase:f64,draws:u64)->Option<Self>{
        // No signed negative zero, NaN, infinity, or already-due tick.
        (phase.is_finite()&&phase>=0.&&phase<STEP&&!phase.is_sign_negative()&&draws<=u64::MAX-8).then_some(Self{phase,draws})
    }
    /// Same clamped frame budget as TechCraft's existing fixed 20 Hz
    /// simulation, but a separate persisted phase; no wall-time catch-up.
    /// A paused/invalid frame must be filtered by the session caller.
    pub fn advance(&mut self,dt:f32)->Option<u8>{
        if !dt.is_finite()||dt<0.{return None;}
        let v=self.phase+f64::from(dt).min(MAX_FRAME);
        let mut left=v;let mut n=0;
        while left>=STEP{left-=STEP;n+=1;}
        if n>2||Self::checked(left,self.draws).is_none(){return None;}
        self.phase=left;Some(n)
    }
    /// SplitMix64's output permutation. Each draw is indexed by persistent
    /// monotonic count; no reroll from title/reopen. Original TechCraft
    /// RNG, not the Minecraft world/random implementation.
    fn next(&mut self)->u64{
        assert!(self.draws<u64::MAX-8,"CPS2 draw stream exhausted");
        self.draws+=1;
        let mut x=(qa::SEED^DOMAIN).wrapping_add(self.draws.wrapping_mul(GAMMA));
        x=(x^(x>>30)).wrapping_mul(0xBF58476D1CE4E5B9);
        x=(x^(x>>27)).wrapping_mul(0x94D049BB133111EB);
        x^(x>>31)
    }
    pub fn can_draw(self,n:u64)->bool{self.draws.checked_add(n).is_some_and(|v|v<=u64::MAX-8)}
    pub fn uniform(&mut self)->f64{((self.next()>>11)as f64)*(1./9007199254740992.)}
    pub fn extraction(&mut self)->ExtractRolls{
        let offset=std::array::from_fn(|_|((self.next()>>40)as f32)*(1./16777216.));
        let motion=std::array::from_fn(|_|self.uniform());
        ExtractRolls{offset,motion}
    }
}
pub(crate) fn encode(native:&[u8],rack:&Rack,state:State)->Option<Vec<u8>>{
    State::checked(state.phase,state.draws)?;
    let inner=qa::encode(native,rack)?;
    let mut b=b"CPS2".to_vec();b.extend_from_slice(&(u32::try_from(inner.len()).ok()?).to_le_bytes());b.extend_from_slice(&inner);
    b.extend_from_slice(&state.phase.to_bits().to_le_bytes());b.extend_from_slice(&state.draws.to_le_bytes());
    b.extend_from_slice(crate::updater::sha256_hex(&b).as_bytes());b.extend_from_slice(&crate::texpack::crc32(&b).to_le_bytes());
    (b.len()<=MAX_FILE).then_some(b)
}
pub(crate) fn decode(bytes:&[u8])->Option<(Vec<u8>,SaveGame,Rack,State)>{
    if bytes.len()>MAX_FILE{return None;}
    let (hashed,crc)=bytes.split_at_checked(bytes.len().checked_sub(4)?)?;
    if crate::texpack::crc32(hashed)!=u32::from_le_bytes(crc.try_into().ok()?){return None;}
    let (body,digest)=hashed.split_at_checked(hashed.len().checked_sub(64)?)?;
    if crate::updater::sha256_hex(body).as_bytes()!=digest||body.get(..4)?!=b"CPS2"{return None;}
    let n=u32::from_le_bytes(body.get(4..8)?.try_into().ok()?)as usize;
    let end=8usize.checked_add(n)?;if body.len()!=end.checked_add(16)?{return None;}
    let phase=f64::from_bits(u64::from_le_bytes(body.get(end..end+8)?.try_into().ok()?));
    let draws=u64::from_le_bytes(body.get(end+8..)?.try_into().ok()?);
    let state=State::checked(phase,draws)?;
    let (native,game,rack)=qa::decode(body.get(8..end)?)?;
    Some((native,game,rack,state))
}
pub fn matches(root:&Path,path:&Path)->bool{
    let Ok(root)=root.canonicalize()else{return false;};
    let want=root.join("mundos/qa-compoteira-tempo/mundo.dvxl");
    let Some(dir)=path.parent()else{return false;};
    if path.file_name()!=want.file_name()||dir.canonicalize().ok().as_deref()!=want.parent(){return false;}
    if path.exists()&&path.canonicalize().ok().as_deref()!=Some(want.as_path()){return false;}
    for (p,m) in [(root.join("qa-compoteira-tempo-root.txt"),ROOT),(dir.join("qa-compoteira-tempo-world.txt"),ROOM)]{
        let Ok(meta)=std::fs::symlink_metadata(&p)else{return false;};
        if !meta.file_type().is_file()||meta.len()!=m.len() as u64||std::fs::read(p).ok().as_deref()!=Some(m){return false;}
    }true
}
pub fn open(root:&Path,path:&Path)->Result<(Vec<u8>,SaveGame,Rack,State),String>{
    if !matches(root,path){return Err("unsigned CPS2 room".into());}
    if std::fs::metadata(path).map_err(|e|e.to_string())?.len()>MAX_FILE as u64{return Err("oversize CPS2 room".into());}
    decode(&std::fs::read(path).map_err(|e|e.to_string())?).ok_or("invalid CPS2 room".into())
}
pub fn persist(root:&Path,path:&Path,native:&[u8],rack:&Rack,state:State)->Result<(),String>{
    if !matches(root,path){return Err("unsigned CPS2 room".into());}
    if path.exists(){open(root,path)?;}
    let bytes=encode(native,rack,state).ok_or("invalid CPS2 snapshot")?;
    decode(&bytes).ok_or("invalid CPS2 encoded snapshot")?;
    let temp=path.with_extension("cps2-tmp");
    use std::io::Write;
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
    let result=(||{file.write_all(&bytes)?;file.sync_all()?;drop(file);std::fs::rename(&temp,path)})();
    if result.is_err(){let _=std::fs::remove_file(temp);}
    result.map_err(|e|e.to_string())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn composter_clock_split_ticks_rng_and_envelope(){
        let mut s=State::default();
        assert_eq!(s.advance(0.025),Some(0));assert_eq!(s.phase(),f64::from(0.025f32));
        let a=s.uniform();let mut control=s;let expect=control.extraction();assert_eq!(control.draws(),6);
        let w=crate::world::World::new(qa::SEED);let native=crate::save::world_to_bytes(&w);let rack=Rack::default();
        let old=qa::encode(&native,&rack).unwrap();
        let b=encode(&native,&rack,s).unwrap();let (n,_,r,mut reopened)=decode(&b).unwrap();
        assert_eq!(reopened,s);assert_eq!(n,native);assert_eq!(r,rack);
        assert_eq!(reopened.extraction(),expect);assert_eq!(reopened.draws(),6);
        assert!((0.0..1.0).contains(&a));assert_eq!(reopened.advance(0.025),Some(1));assert_eq!(reopened.phase(),0.);
        assert_eq!(reopened.advance(3.0),Some(2));assert_eq!(reopened.phase(),0.);
        let before=reopened;for invalid in [f32::NAN,f32::INFINITY,-1.] {assert_eq!(reopened.advance(invalid),None);assert_eq!(reopened,before);}
        assert!(crate::save::game_from_bytes(&b).is_err());assert!(qa::decode(&b).is_none());assert!(decode(&old).is_none());assert_eq!(qa::encode(&native,&rack).unwrap(),old);
        let mut bad=Vec::new();let raw=b[..b.len()-68].to_vec();let end=raw.len();
        for bits in [f64::NAN.to_bits(),(-0.0f64).to_bits(),STEP.to_bits(),(-1.0f64).to_bits()]{let mut q=raw.clone();q[end-16..end-8].copy_from_slice(&bits.to_le_bytes());bad.push(q);}
        let mut q=raw.clone();q[end-8..].copy_from_slice(&u64::MAX.to_le_bytes());bad.push(q);
        let mut q=raw.clone();q[8]^=1;bad.push(q);
        for mut q in bad{q.extend_from_slice(crate::updater::sha256_hex(&q).as_bytes());q.extend_from_slice(&crate::texpack::crc32(&q).to_le_bytes());assert!(decode(&q).is_none());}
        let mut edge=State::checked(0.,u64::MAX-9).unwrap();assert!(edge.can_draw(1));assert!(!edge.can_draw(2));let _=edge.uniform();assert!(!edge.can_draw(1));
        println!("COMPOSTER_CPS2_CLOCK_OK native_exact=1 cps1_exact=1 split_phase=1 bounded2=1 rng_replay=1 draws6=1 invalid_frames=3 malformed6=1 exhausted_refused=1 ordinary_refused=1");
    }
}
