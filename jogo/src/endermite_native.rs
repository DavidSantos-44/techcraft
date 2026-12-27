//! Exact 2400-tick lifespan and scoped native identity, independent of
//! the pearl owner. No spawn RNG is guessed from Astra's adaptation.
use crate::{math::Vec3,mobs::{Mob,MobKind},save,dimension::Dimension,vehicle,item::ItemName};
pub const SEED:u64=910163;
pub const SLUG:&str="qa-endermite-nativo";
pub const NAME:&str="QA Endermite Nativo";
pub const ID:u64=91016301;
pub const ROOT_MARK:&str="qa-endermite-root.txt";
pub const ROOM_MARK:&str="qa-endermite-world.txt";
pub const ROOT_BYTES:&[u8]=b"TECHCRAFT ENDERMITE QA ROOT 1\n";
pub const ROOM_BYTES:&[u8]=b"TECHCRAFT ENDERMITE QA ROOM 1\n";
// Yarn 1.21.1 DESPAWN_TIME=2400. Native tick cadence, not seconds/frames.
pub const LIFETIME:u16=2400;
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub struct Life{pub ticks:u16,pub phase:f64,pub name:Option<ItemName>}
impl Life{
    pub fn advance(&mut self,dt:f32)->bool{
        if self.name.is_some(){return false;}
        if !dt.is_finite()||dt<=0.{return false;}
        self.phase+=f64::from(dt.min(0.05));
        while self.phase+1e-8>=0.05 {
            self.phase=(self.phase-0.05).max(0.);
            self.ticks=self.ticks.saturating_add(1);
            if self.ticks>=LIFETIME{return true;}
        }
        false
    }
    pub(crate) fn valid(self)->bool{self.ticks<LIFETIME&&self.phase.is_finite()&&(0.0..0.05).contains(&self.phase)&&self.name.is_none_or(|n|!n.is_empty())}
}
pub fn prepared(pos:Vec3,near_expiry:bool)->Mob{let mut m=Mob::new(MobKind::Endermite,pos,ID);if near_expiry{m.endermite_lifetime.ticks=LIFETIME-2;}m}
fn valid(m:&Mob)->bool{
    m.kind==MobKind::Endermite&&m.id==ID&&vehicle::finite(m.pos)&&m.pos.x.abs()<30_000_000.
        &&m.pos.z.abs()<30_000_000.&&(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&m.pos.y)
        &&m.age.is_finite()&&m.age>=0.&&m.health.is_finite()&&m.health>0.&&m.health<=8.&&m.yaw.is_finite()
        &&m.eco_id.is_none()&&m.leash.is_none()&&!m.farm_kept&&m.effects.is_empty()&&m.endermite_lifetime.valid()
}
const MAGIC:&[u8]=b"EMQ1";const MAX:usize=64*1024*1024;const ROW:usize=24+2+8+1+24;
fn checked_game(base:&[u8])->Result<save::SaveGame,String>{
    let g=save::game_from_bytes(base).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.world.seed!=SEED||g.dimension!=Dimension::Overworld||g.player.is_none()||g.village_mobs.iter().any(|m|m.id==ID)
        ||g.world.farm_records().iter().any(|m|m.id==ID)
        ||g.world.squid_records().iter().any(|m|m.id==ID)||g.world.wolf_records().iter().any(|m|m.id==ID)
        ||g.world.armadillo_records().iter().any(|m|m.id==ID)||g.world.witch_records().iter().any(|m|m.id==ID)
        ||g.world.slime_records().iter().any(|m|m.id==ID)||g.world.husk_records().iter().any(|m|m.id==ID)
        ||g.world.cave_spider_records().iter().any(|m|m.id==ID)||g.world.stray_records().iter().any(|m|m.body.id==ID){return Err("EMQ1 foreign scene".into());}
    Ok(g)
}
pub fn seal(base:&[u8],body:Option<&Mob>)->Result<Vec<u8>,String>{
    checked_game(base)?;
    if base.len()>MAX||body.is_some_and(|m|!valid(m)){return Err("EMQ1 malformed record".into());}
    let mut out=Vec::with_capacity(9+base.len()+ROW+64);
    out.extend_from_slice(MAGIC);out.extend_from_slice(&(base.len()as u32).to_le_bytes());out.push(u8::from(body.is_some()));out.extend_from_slice(base);
    if let Some(m)=body{
        for f in [m.pos.x,m.pos.y,m.pos.z,m.yaw,m.health,m.age]{out.extend_from_slice(&f.to_le_bytes());}
        let l=m.endermite_lifetime;out.extend_from_slice(&l.ticks.to_le_bytes());out.extend_from_slice(&l.phase.to_le_bytes());
        let mut row=[0u8;24];let mut len=0;
        if let Some(n)=l.name{let raw=n.as_str().as_bytes();len=raw.len();row[..len].copy_from_slice(raw);}
        out.push(len as u8);out.extend_from_slice(&row);
    }
    out.extend_from_slice(crate::updater::sha256_hex(&out).as_bytes());Ok(out)
}
pub fn open(raw:&[u8])->Result<(save::SaveGame,Option<Mob>),String>{
    if raw.len()<73||!raw.starts_with(MAGIC){return Err("EMQ1 signature".into());}
    let n=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;let c=raw[8] as usize;
    if n>MAX||c>1||9+n+ROW*c+64!=raw.len(){return Err("EMQ1 extent".into());}
    let end=raw.len()-64;if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err("EMQ1 hash".into());}
    let g=checked_game(&raw[9..9+n])?;
    let body=if c==1{
        let row=&raw[9+n..end];let f=|i:usize|f32::from_le_bytes(row[i..i+4].try_into().unwrap());
        let mut m=Mob::new(MobKind::Endermite,Vec3::new(f(0),f(4),f(8)),ID);m.yaw=f(12);m.health=f(16);m.age=f(20);
        let ticks=u16::from_le_bytes(row[24..26].try_into().unwrap());let phase=f64::from_le_bytes(row[26..34].try_into().unwrap());
        let len=row[34]as usize;
        if len>24||row[35+len..].iter().any(|&b|b!=0){return Err("EMQ1 name padding".into());}
        let name=if len!=0{let raw=std::str::from_utf8(&row[35..35+len]).map_err(|_|"EMQ1 name utf8")?;
            Some(ItemName::new(raw).filter(|n|n.as_str()==raw).ok_or("EMQ1 noncanonical name")?)
        }else{None};
        m.endermite_lifetime=Life{ticks,phase,name};
        if !valid(&m){return Err("EMQ1 invalid record".into());}Some(m)
    }else{None};Ok((g,body))
}
#[cfg(test)] mod tests{use super::*;
#[test]fn exact_lifetime_no_frame_or_named_timer(){
 let mut l=Life::default();for _ in 0..2399{assert!(!l.advance(0.05));}assert_eq!(l.ticks,2399);assert!(l.advance(0.05));
 let mut l=Life{ticks:2399,..Life::default()};assert!(!l.advance(0.02));assert!(l.advance(0.03));
 let mut l=Life{ticks:2399,name:ItemName::new("QA Name"),phase:0.01};for _ in 0..2500{assert!(!l.advance(0.05));}assert_eq!(l.ticks,2399);assert_eq!(l.phase,0.01);
}}
