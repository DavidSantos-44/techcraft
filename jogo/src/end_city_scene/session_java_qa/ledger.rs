//! Sparse, native-record ledger for the procedural End profile. Legacy
//! SHULKER_ARCHIVE and its 32-record limit are unchanged. Each visited
//! marker is stored once, including dead and dormant records; only
//! resident live entities enter the simulation vector.
use super::*;
use crate::shulker::{Sentries,SentryPlacement,SentryRecord};
#[cfg(feature="visual-shulker-astra")]use crate::shulker::SentryExtension;
use crate::texpack::crc32;
const ACTIVE:usize=512;
const TOTAL:usize=65536;
const MAGIC:[u8;4]=*b"ESL1";
#[cfg(feature="visual-shulker-astra")]const EXT_MAGIC:[u8;4]=*b"ESL2";
const ROW:usize=24;
type Key=(i32,i32,i32);
fn key(p:IVec3)->Key{(p.x,p.y,p.z)}
#[derive(Default)]
pub(super) struct Ledger{
    rows:BTreeMap<Key,SentryRecord>,
    #[cfg(feature="visual-shulker-astra")] ext:BTreeMap<Key,SentryExtension>,
    #[cfg(feature="visual-shulker-astra")] occupied:BTreeMap<Key,Key>,
    #[cfg(feature="visual-shulker-astra")] owners:BTreeMap<Key,Key>,
    #[cfg(feature="visual-shulker-astra")] relocated:BTreeMap<ChunkPos,BTreeSet<Key>>,
}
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
    #[cfg(not(feature="visual-shulker-astra"))]
    pub(super) fn capture_where(&mut self,world:&World,end:&mut EndgameState,active:impl FnMut(ChunkPos)->bool)->Result<(),Error>{
        let current=end.shulkers.records().collect::<Vec<_>>();
        if current.iter().filter(|r|!self.rows.contains_key(&key(r.marker))).count()+self.rows.len()>TOTAL{return Err(Error::LegacyCapacity);}
        for r in &current{
            if self.rows.get(&key(r.marker)).is_some_and(|old|(old.dy,old.side)!=(r.dy,r.side)||old.health<=0.0&&r.health>0.0){return Err(Error::ForeignSession);}
        }
        for r in end.shulkers.qa_capture_region_records_where(world,active){self.rows.insert(key(r.marker),r);}
        Ok(())
    }
    #[cfg(feature="visual-shulker-astra")]
    fn cells(&self,r:SentryRecord)->Option<(IVec3,IVec3)>{
        match self.ext.get(&key(r.marker)){Some(e)=>e.cells(r),None=>r.cells()}
    }
    #[cfg(feature="visual-shulker-astra")]
    fn chunks(row:SentryRecord,ext:SentryExtension)->Option<[ChunkPos;2]>{
        let (p,s)=ext.cells(row)?;
        if row.cells()==Some((p,s)){return None;}
        Some([ChunkPos::from_world(p.x,p.z),ChunkPos::from_world(s.x,s.z)])
    }
    #[cfg(feature="visual-shulker-astra")]
    fn forget_index(&mut self,k:Key){
        if let Some(&r)=self.rows.get(&k){
            if let Some((p,_))=self.cells(r){self.occupied.remove(&key(p));}
            if let Some(e)=self.ext.remove(&k){
                if let Some(chunks)=Self::chunks(r,e){for at in chunks{
                    if let Some(keys)=self.relocated.get_mut(&at){keys.remove(&k);}
                    if self.relocated.get(&at).is_some_and(BTreeSet::is_empty){self.relocated.remove(&at);}
                }}
            }
        }
    }
    #[cfg(feature="visual-shulker-astra")]
    fn insert_checked(&mut self,row:SentryRecord,ext:Option<SentryExtension>){
        let k=key(row.marker);let (owner,_)=row.cells().expect("canonical row");
        self.owners.insert(key(owner),k);
        let (p,_)=ext.map_or_else(||row.cells(),|e|e.cells(row)).expect("validated current cells");
        self.occupied.insert(key(p),k);self.rows.insert(k,row);
        if let Some(e)=ext{
            self.ext.insert(k,e);
            if let Some(chunks)=Self::chunks(row,e){for at in chunks{self.relocated.entry(at).or_default().insert(k);}}
        }
    }
    #[cfg(feature="visual-shulker-astra")]
    pub(super) fn bind_dormant(&self,end:&mut EndgameState)->Result<(),Error>{
        let active=end.shulkers.records().map(|r|key(r.marker)).collect::<BTreeSet<_>>();
        let mut rows=Vec::new();
        for r in self.rows.values().filter(|r|!active.contains(&key(r.marker))){
            let (p,_)=self.cells(*r).ok_or(Error::ForeignSession)?;rows.push((r.marker,p));
        }
        end.shulkers.reset_dormant(rows);Ok(())
    }
    #[cfg(feature="visual-shulker-astra")]
    pub(super) fn capture_where(&mut self,world:&World,end:&mut EndgameState,active:impl FnMut(ChunkPos)->bool)->Result<(),Error>{
        let current=end.shulkers.records().collect::<Vec<_>>();
        let extensions=end.shulkers.extensions().into_iter().map(|e|(key(e.marker),e)).collect::<BTreeMap<_,_>>();
        if current.iter().filter(|r|!self.rows.contains_key(&key(r.marker))).count()+self.rows.len()>TOTAL{return Err(Error::LegacyCapacity);}
        let mut seen=BTreeSet::new();let mut occupied=BTreeSet::new();let mut owners=BTreeSet::new();
        let keys=current.iter().map(|r|key(r.marker)).collect::<BTreeSet<_>>();
        let mut positions=Vec::with_capacity(current.len());
        for &r in &current{
            let k=key(r.marker);let (owner,_)=r.cells().ok_or(Error::ForeignSession)?;
            if !Sentries::qa_valid_record(r)||!seen.insert(k)||!owners.insert(key(owner)){return Err(Error::ForeignSession);}
            if self.owners.get(&key(owner)).is_some_and(|old|*old!=k){return Err(Error::ForeignSession);}
            if self.rows.get(&k).is_some_and(|old|(old.dy,old.side)!=(r.dy,r.side)||old.health<=0.0&&r.health>0.0){return Err(Error::ForeignSession);}
            let e=extensions.get(&k).copied();
            let (p,_)=e.map_or_else(||r.cells(),|e|e.cells(r)).ok_or(Error::ForeignSession)?;
            if !occupied.insert(key(p))||self.occupied.get(&key(p)).is_some_and(|old|*old!=k&&!keys.contains(old))
                ||end.shulkers.dormant_owner(p).is_some_and(|old|old!=r.marker){return Err(Error::ForeignSession);}
            positions.push((r,p,e));
        }
        if extensions.keys().any(|k|!keys.contains(k)){return Err(Error::ForeignSession);}
        // All validations finish before changing the ledger or active set.
        for &r in &current{self.forget_index(key(r.marker));}
        let captured=end.shulkers.qa_capture_region_records_where(world,active);
        debug_assert_eq!(captured,current);
        let live=end.shulkers.records().map(|r|key(r.marker)).collect::<BTreeSet<_>>();
        for (r,p,e) in positions{
            if !live.contains(&key(r.marker)){
                // Preflight above rejected foreign reservations.
                let reserved=end.shulkers.reserve_dormant(r.marker,p);debug_assert!(reserved);
            }
            self.insert_checked(r,e);
        }
        Ok(())
    }
    #[cfg(not(feature="visual-shulker-astra"))]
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
    #[cfg(feature="visual-shulker-astra")]
    pub(super) fn arrive(&mut self,world:&World,end:&mut EndgameState,plan:&EndCityWorkerPlan,at:ChunkPos)->Result<(),Error>{
        self.capture(world,end)?;
        for &p in plan.sentry_dependencies.get(&at).into_iter().flatten(){
            let k=key(p.marker);
            if end.shulkers.records().any(|r|key(r.marker)==k){continue;}
            let Some((owner,_))=p.cells()else{continue;};
            let row=self.rows.get(&k).copied().unwrap_or(SentryRecord{marker:p.marker,dy:p.dy,side:p.side,health:crate::shulker::HP,cooldown:20,sequence:0});
            if (row.dy,row.side)!=(p.dy,p.side)||self.owners.get(&key(owner)).is_some_and(|old|*old!=k){return Err(Error::ForeignSession);}
            if row.health<=0.0{continue;}
            let ext=self.ext.get(&k).copied();
            let (pos,support)=ext.map_or_else(||row.cells(),|e|e.cells(row)).ok_or(Error::ForeignSession)?;
            if !world.is_resident(pos)||!world.is_resident(support){continue;}
            if self.occupied.get(&key(pos)).is_some_and(|old|*old!=k){continue;}
            if end.shulkers.guards.len()>=ACTIVE{return Err(Error::LegacyCapacity);}
            if end.shulkers.qa_register_region_extended(world,row,ext,ACTIVE){self.insert_checked(row,ext);}
        }
        self.reactivate_at(world,end,at)
    }
    #[cfg(feature="visual-shulker-astra")]
    pub(super) fn reactivate_at(&mut self,world:&World,end:&mut EndgameState,at:ChunkPos)->Result<(),Error>{
        // Only the indexed relocated owners whose actual cell/support is
        // in this arriving chunk, not a scan of the full history.
        let Some(keys)=self.relocated.get(&at)else{return Ok(());};
        for k in keys{
            let row=*self.rows.get(k).ok_or(Error::ForeignSession)?;
            if row.health<=0.||end.shulkers.records().any(|r|key(r.marker)==*k){continue;}
            let ext=*self.ext.get(k).ok_or(Error::ForeignSession)?;
            let (p,s)=ext.cells(row).ok_or(Error::ForeignSession)?;
            if !world.is_resident(p)||!world.is_resident(s){continue;}
            if self.occupied.get(&key(p))!=Some(k){return Err(Error::ForeignSession);}
            if end.shulkers.guards.len()>=ACTIVE{return Err(Error::LegacyCapacity);}
            end.shulkers.qa_register_region_extended(world,row,Some(ext),ACTIVE);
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
        #[cfg(feature="visual-shulker-astra")]bytes.extend(if self.ext.is_empty(){MAGIC}else{EXT_MAGIC});
        #[cfg(not(feature="visual-shulker-astra"))]bytes.extend(MAGIC);bytes.extend((self.rows.len()as u32).to_le_bytes());
        for r in self.rows.values(){
            for v in [r.marker.x,r.marker.y,r.marker.z]{bytes.extend(v.to_le_bytes());}
            bytes.extend([r.dy as u8,r.side]);bytes.extend(r.health.to_le_bytes());
            bytes.extend(r.cooldown.to_le_bytes());bytes.extend(r.sequence.to_le_bytes());
        }
        #[cfg(feature="visual-shulker-astra")] if !self.ext.is_empty(){bytes.extend((self.ext.len()as u32).to_le_bytes());for e in self.ext.values(){e.write(&mut bytes);}}
        bytes.extend(crc32(&bytes).to_le_bytes());bytes
    }
    #[cfg(not(feature="visual-shulker-astra"))]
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
    #[cfg(feature="visual-shulker-astra")]
    pub(super) fn decode(bytes:&[u8])->Option<Self>{
        if bytes.len()<12||bytes[0..4]!=MAGIC&&bytes[0..4]!=EXT_MAGIC{return None;}
        let extended=bytes[0..4]==EXT_MAGIC;
        let n=u32::from_le_bytes(bytes[4..8].try_into().ok()?)as usize;
        if n>TOTAL||bytes[bytes.len()-4..]!=crc32(&bytes[..bytes.len()-4]).to_le_bytes(){return None;}
        let row_end=8usize.checked_add(n.checked_mul(ROW)?)?;
        if row_end>bytes.len()-4{return None;}
        let mut rows=BTreeMap::new();let mut owners=BTreeSet::new();let mut last=None;
        for raw in bytes[8..row_end].chunks_exact(ROW){
            let coord=|i:usize|i32::from_le_bytes(raw[i..i+4].try_into().unwrap());
            let r=SentryRecord{marker:IVec3::new(coord(0),coord(4),coord(8)),dy:raw[12]as i8,side:raw[13],
                health:f32::from_le_bytes(raw[14..18].try_into().ok()?),cooldown:u16::from_le_bytes(raw[18..20].try_into().ok()?),
                sequence:u32::from_le_bytes(raw[20..24].try_into().ok()?)};
            if !Sentries::qa_valid_record(r){return None;}
            let k=key(r.marker);if last.is_some_and(|old|old>=k)||!owners.insert(key(r.cells()?.0)){return None;}
            rows.insert(k,r);last=Some(k);
        }
        let mut ext=BTreeMap::new();
        if extended{
            let count=u32::from_le_bytes(bytes.get(row_end..row_end+4)?.try_into().ok()?)as usize;
            if count==0||count>n||bytes.len()!=row_end+8+count*SentryExtension::WIDTH{return None;}
            let mut prev=None;
            for raw in bytes[row_end+4..bytes.len()-4].chunks_exact(SentryExtension::WIDTH){
                let e=SentryExtension::read(raw)?;let k=key(e.marker);
                if prev.is_some_and(|p|p>=k){return None;}
                e.cells(*rows.get(&k)?)?;ext.insert(k,e);prev=Some(k);
            }
        }else if bytes.len()!=row_end+4{return None;}
        let mut ledger=Self::default();let mut occupied=BTreeSet::new();
        for (k,row) in rows{
            let e=ext.get(&k).copied();let (p,_)=e.map_or_else(||row.cells(),|e|e.cells(row))?;
            if !occupied.insert(key(p)){return None;}ledger.insert_checked(row,e);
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

#[cfg(all(test,feature="visual-shulker-astra"))]
mod extension_tests{
    use super::*;
    use crate::{block::{AIR,PURPUR_BLOCK},dimension::Dimension};
    #[test]
    fn shulker_esl2_map_dormant_destination_and_invalid_envelope(){
        let marker=IVec3::new(15,160,7);
        let row=SentryRecord{marker,dy:0,side:0,health:30.,cooldown:20,sequence:0};
        let other=SentryRecord{marker:IVec3::new(15,161,7),dy:0,side:0,health:0.,cooldown:20,sequence:0};
        let mut legacy=Ledger::default();legacy.insert_checked(row,None);
        let legacy_bytes=legacy.encode();assert_eq!(&legacy_bytes[..4],b"ESL1");
        assert_eq!(Ledger::decode(&legacy_bytes).unwrap().encode(),legacy_bytes);
        let ext=SentryExtension{marker,offset:64,side:5,tint:3};let (dest,support)=ext.cells(row).unwrap();assert_eq!(dest,IVec3::new(16,160,7));
        let mut initial=Ledger::default();initial.insert_checked(row,Some(ext));initial.insert_checked(other,None);
        let bytes=initial.encode();assert_eq!(&bytes[..4],b"ESL2");
        let mut cold=Ledger::decode(&bytes).unwrap();assert_eq!(cold.encode(),bytes);
        let mut w=World::new_dimension(42,Dimension::Final);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));w.insert_chunk(Chunk::new(ChunkPos::new(1,0)));
        w.set_block_quiet(dest,AIR);w.set_block_quiet(support,PURPUR_BLOCK);
        let mut end=EndgameState::default();cold.bind_dormant(&mut end).unwrap();
        assert_eq!(end.shulkers.dormant_owner(dest),Some(marker));
        // Another identity cannot take a currently dormant destination.
        let competing=SentryRecord{marker:IVec3::new(16,160,7),dy:0,side:5,health:30.,cooldown:20,sequence:0};
        assert!(!end.shulkers.qa_register_region_extended(&w,competing,None,ACTIVE));assert!(end.shulkers.guards.is_empty());
        cold.reactivate_at(&w,&mut end,ChunkPos::new(1,0)).unwrap();assert_eq!(end.shulkers.guards.len(),1);
        assert_eq!(end.shulkers.guards[0].pos,dest);assert_eq!(end.shulkers.guards[0].tint,3);
        assert_eq!(end.shulkers.records().collect::<Vec<_>>(),[row]);assert!(end.shulkers.dormant_owner(dest).is_none());
        // Current (not original owner) support/position activity owns removal.
        cold.capture_where(&w,&mut end,|c|c!=ChunkPos::new(1,0)).unwrap();
        assert!(end.shulkers.guards.is_empty());assert_eq!(end.shulkers.dormant_owner(dest),Some(marker));assert_eq!(cold.encode(),bytes);
        cold.reactivate_at(&w,&mut end,ChunkPos::new(1,0)).unwrap();
        assert_eq!(end.shulkers.guards.len(),1);assert!(end.shulkers.guards[0].hurt(1000.,false));
        cold.capture(&w,&mut end).unwrap();assert!(end.shulkers.guards.is_empty());
        cold.reactivate_at(&w,&mut end,ChunkPos::new(1,0)).unwrap();assert!(end.shulkers.guards.is_empty());
        assert!(cold.record(marker).is_some_and(|r|r.health==0.));assert!(!initial.preserves_history(&cold));
        let finish=|mut b:Vec<u8>|{b.extend(crc32(&b).to_le_bytes());b};
        let row_end=8+2*ROW;let stripped=finish(bytes[..row_end].to_vec());assert!(Ledger::decode(&stripped).is_none());
        let mut zero=bytes[..bytes.len()-4].to_vec();zero[row_end..row_end+4].copy_from_slice(&0u32.to_le_bytes());assert!(Ledger::decode(&finish(zero)).is_none());
        for (i,v) in [(12,35),(13,6),(14,16),(15,1)]{
            let mut bad=bytes[..bytes.len()-4].to_vec();bad[row_end+4+i]=v;assert!(Ledger::decode(&finish(bad)).is_none());
        }
        // Valid canonical owners but conflicting live cells: refuse.
        let mut collision=bytes[..bytes.len()-4].to_vec();
        collision[row_end..row_end+4].copy_from_slice(&2u32.to_le_bytes());
        let duplicate_dest=SentryExtension{marker:other.marker,offset:65,side:5,tint:10};duplicate_dest.write(&mut collision);
        assert!(Ledger::decode(&finish(collision)).is_none());
        if let Some(p)=std::env::var_os("TECHCRAFT_SHULKER_EXT_WITNESS"){
            let root=std::path::PathBuf::from(p);std::fs::write(root.join("legacy-esl1.bin"),legacy_bytes).unwrap();
            std::fs::write(root.join("positive-esl2.bin"),bytes).unwrap();std::fs::write(root.join("stripped-esl2.bin"),stripped).unwrap();
        }
        println!("SHULKER_ESL2_DORMANT_OK legacy_exact=1 canonical_owner=1 cross_chunk=1 dormant_reserve=1 duplicate_refused=1 inactive_reactivate=1 dead_no_replay=1 stripped=1 malformed=5 current_collision_refused=1");
    }
}
#[cfg(all(test,not(feature="visual-shulker-astra")))]
#[test]
fn shulker_esl2_previous_reader_exact(){
    let Some(p)=std::env::var_os("TECHCRAFT_SHULKER_EXT_WITNESS")else{return;};
    let root=std::path::PathBuf::from(p);
    let old=std::fs::read(root.join("legacy-esl1.bin")).unwrap();
    assert_eq!(Ledger::decode(&old).unwrap().encode(),old);
    for f in ["positive-esl2.bin","stripped-esl2.bin"]{assert!(Ledger::decode(&std::fs::read(root.join(f)).unwrap()).is_none());}
    println!("SHULKER_ESL2_PREVIOUS_READER_OK legacy_exact=1 positive_refused=1 stripped_refused=1");
}
