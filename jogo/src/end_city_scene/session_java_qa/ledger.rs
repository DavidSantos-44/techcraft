//! Sparse, native-record ledger for the procedural End profile. Legacy
//! SHULKER_ARCHIVE and its 32-record limit are unchanged. Each visited
//! marker is stored once, including dead and dormant records; only
//! resident live entities enter the simulation vector.
use super::*;
use crate::shulker::{Sentries,SentryPlacement,SentryRecord};
use crate::texpack::crc32;
const ACTIVE:usize=512;
const TOTAL:usize=65536;
const MAGIC:[u8;4]=*b"ESL1";
const ROW:usize=24;
type Key=(i32,i32,i32);
fn key(p:IVec3)->Key{(p.x,p.y,p.z)}
#[derive(Default)]
pub(super) struct Ledger{rows:BTreeMap<Key,SentryRecord>}
impl Ledger{
    pub(super) fn capacity<'a>(&self,_world:&World,end:&EndgameState,plans:impl IntoIterator<Item=&'a EndCityWorkerPlan>)->Result<(),Error>{
        let mut keys=self.rows.keys().copied().collect::<BTreeSet<_>>();
        keys.extend(end.shulkers.records().map(|r|key(r.marker)));
        let mut active=end.shulkers.records().filter(|r|r.health>0.0).map(|r|key(r.marker)).collect::<BTreeSet<_>>();
        for p in plans{
            for s in p.sentry_dependencies.values().flatten(){
                let k=key(s.marker);keys.insert(k);
                if self.rows.get(&k).is_none_or(|r|r.health>0.0){
                    active.insert(k);
                }
            }
        }
        if keys.len()>TOTAL||active.len()>ACTIVE{return Err(Error::LegacyCapacity);}
        Ok(())
    }
    pub(super) fn capture(&mut self,world:&World,end:&mut EndgameState)->Result<(),Error>{self.capture_where(world,end,|_|true)}
    pub(super) fn capture_where(&mut self,world:&World,end:&mut EndgameState,active:impl FnMut(ChunkPos)->bool)->Result<(),Error>{
        let current=end.shulkers.records().collect::<Vec<_>>();
        if current.iter().filter(|r|!self.rows.contains_key(&key(r.marker))).count()+self.rows.len()>TOTAL{return Err(Error::LegacyCapacity);}
        for r in &current{
            if self.rows.get(&key(r.marker)).is_some_and(|old|(old.dy,old.side)!=(r.dy,r.side)||old.health<=0.0&&r.health>0.0){return Err(Error::ForeignSession);}
        }
        for r in end.shulkers.qa_capture_region_records_where(world,active){self.rows.insert(key(r.marker),r);}
        Ok(())
    }
    pub(super) fn arrive(&mut self,world:&World,end:&mut EndgameState,plan:&EndCityWorkerPlan,at:ChunkPos)->Result<(),Error>{
        self.capture(world,end)?;
        for &p in plan.sentry_dependencies.get(&at).into_iter().flatten(){
            let k=key(p.marker);
            let already=end.shulkers.records().any(|r|key(r.marker)==k);
            if already{continue;}
            let Some((pos,support))=p.cells()else{continue;};
            if !world.is_resident(pos)||!world.is_resident(support){continue;}
            let row=self.rows.get(&k).copied().unwrap_or(SentryRecord{marker:p.marker,dy:p.dy,side:p.side,health:crate::shulker::HP,cooldown:20,sequence:0});
            // Stored marker orientation cannot be changed by a conflicting
            // generation owner. A dead record never becomes an active mob.
            if (row.dy,row.side)!=(p.dy,p.side){return Err(Error::ForeignSession);}
            if row.health<=0.0{continue;}
            if end.shulkers.guards.len()>=ACTIVE{return Err(Error::LegacyCapacity);}
            if end.shulkers.qa_register_region_record(world,row,ACTIVE){self.rows.insert(k,row);}
        }
        Ok(())
    }
    pub(super) fn preserves_history(&self,previous:&Self)->bool{
        previous.rows.iter().all(|(k,old)|self.rows.get(k).is_some_and(|r|
            (r.dy,r.side)==(old.dy,old.side)&&(old.health>0.0||r.health==0.0)))
    }
    pub(super) fn len(&self)->usize{self.rows.len()}
    pub(super) fn record(&self,p:IVec3)->Option<SentryRecord>{self.rows.get(&key(p)).copied()}
    pub(super) fn encode(&self)->Vec<u8>{
        let mut bytes=Vec::with_capacity(12+self.rows.len()*ROW);
        bytes.extend(MAGIC);bytes.extend((self.rows.len()as u32).to_le_bytes());
        for r in self.rows.values(){
            for v in [r.marker.x,r.marker.y,r.marker.z]{bytes.extend(v.to_le_bytes());}
            bytes.extend([r.dy as u8,r.side]);bytes.extend(r.health.to_le_bytes());
            bytes.extend(r.cooldown.to_le_bytes());bytes.extend(r.sequence.to_le_bytes());
        }
        bytes.extend(crc32(&bytes).to_le_bytes());bytes
    }
    pub(super) fn decode(bytes:&[u8])->Option<Self>{
        if bytes.len()<12||bytes[..4]!=MAGIC{return None;}
        let n=u32::from_le_bytes(bytes[4..8].try_into().ok()?)as usize;
        if n>TOTAL||bytes.len()!=12+n*ROW||bytes[bytes.len()-4..]!=crc32(&bytes[..bytes.len()-4]).to_le_bytes(){return None;}
        let mut ledger=Self::default();let mut last=None;let mut occupied=BTreeSet::new();
        for raw in bytes[8..bytes.len()-4].chunks_exact(ROW){
            let coord=|i:usize|i32::from_le_bytes(raw[i..i+4].try_into().unwrap());
            let r=SentryRecord{marker:IVec3::new(coord(0),coord(4),coord(8)),dy:raw[12]as i8,side:raw[13],
                health:f32::from_le_bytes(raw[14..18].try_into().ok()?),cooldown:u16::from_le_bytes(raw[18..20].try_into().ok()?),
                sequence:u32::from_le_bytes(raw[20..24].try_into().ok()?)};
            if !Sentries::qa_valid_record(r){return None;}
            let k=key(r.marker);if last.is_some_and(|old|old>=k){return None;}
            let (pos,_)=SentryPlacement{marker:r.marker,dy:r.dy,side:r.side}.cells()?;
            if !occupied.insert(key(pos)){return None;}
            ledger.rows.insert(k,r);last=Some(k);
        }
        Some(ledger)
    }
    pub(super) fn verify_owners(&self,resolver:&Resolver)->Result<(),Error>{
        let mut last:Option<(ChunkPos,Arc<EndCityWorkerPlan>)>=None;
        for r in self.rows.values(){
            let at=ChunkPos::from_world(r.marker.x,r.marker.z);
            if last.as_ref().is_none_or(|(old,_)|*old!=at){last=Some((at,resolver.plan_for_chunk(at).map_err(Error::Resolve)?.ok_or(Error::ForeignSession)?));}
            let p=&last.as_ref().unwrap().1;
            if !p.sentry_dependencies.values().flatten().any(|s|s.marker==r.marker&&(s.dy,s.side)==(r.dy,r.side)){return Err(Error::ForeignSession);}
        }
        Ok(())
    }
}
