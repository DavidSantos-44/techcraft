//! Experimental feature-stage ledger. Readers provide the frozen terrain
//! and structure stage, including its motion predicate and fuzzy biome.
//! Exactly-once source owners, including empty owners, are separate from
//! destination chunks; no ordinary world/save path uses this module yet.
use super::*;
use crate::{chunk::ChunkPos,dimension::WORLD_LIMIT,texpack::crc32};
use std::{collections::{BTreeMap,BTreeSet},sync::Arc};

const OWNER_LIMIT:usize=65_536;
const CELL_LIMIT:usize=2_097_152;
const CHUNK_LIMIT:usize=OWNER_LIMIT*9;
const HEADER:usize=56;
type Sparse=BTreeMap<ChunkPos,BTreeMap<u16,Cell>>;
pub(super) trait Input {
    fn identity(&self)->(u64,[u8;32]);
    fn cell(&self,p:IVec3)->Option<Cell>;
    fn motion(&self,p:IVec3)->Option<bool>;
    fn height(&self,x:i32,z:i32)->Option<i32>;
    fn highlands(&self,p:IVec3)->Option<bool>;
}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum Error{Bounds,WrongSource,Unknown,Capacity,Stale,Foreign,Invalid}
pub(super) struct Book {
    seed:u64,source:[u8;32],epoch:Arc<()>,revision:u64,
    owners:BTreeSet<ChunkPos>,cells:Sparse,total:usize,
}
pub(super) struct Prepared {
    epoch:Arc<()>,revision:u64,target:ChunkPos,
    owners:BTreeSet<ChunkPos>,cells:Sparse,pub(super) accepted:usize,
}
impl Prepared {
    pub(super) fn written(&self)->impl Iterator<Item=(IVec3,Cell)>+'_{
        self.cells.iter().flat_map(|(&c,rows)|{
            let(x,z)=c.origin();
            rows.iter().map(move |(&i,&cell)|(IVec3::new(x+i32::from(i%16),i32::from(i/256),z+i32::from((i/16)%16)),cell))
        })
    }
}
fn valid_chunk(p:ChunkPos)->bool{
    let max=WORLD_LIMIT/16;(-max..=max).contains(&p.x)&&(-max..=max).contains(&p.z)
}
fn neighbors(target:ChunkPos)->Option<Vec<ChunkPos>>{
    if !valid_chunk(target){return None;}
    let mut out=Vec::with_capacity(9);
    for dz in -1..=1{for dx in -1..=1{
        let p=target.offset(dx,dz);if !valid_chunk(p){return None;}out.push(p);
    }}
    Some(out)
}
fn slot(p:IVec3)->Option<(ChunkPos,u16)>{
    let chunk=ChunkPos::from_world(p.x,p.z);
    if !valid_chunk(chunk)||!(0..256).contains(&p.y){return None;}
    let i=p.y*256+p.z.rem_euclid(16)*16+p.x.rem_euclid(16);
    Some((chunk,i as u16))
}
fn lookup(s:&Sparse,p:IVec3)->Option<Cell>{
    let(c,i)=slot(p)?;s.get(&c)?.get(&i).copied()
}
fn insert(s:&mut Sparse,p:IVec3,cell:Cell)->Result<(),Error>{
    let(c,i)=slot(p).ok_or(Error::Bounds)?;
    match cell{Cell::Stem(0..=63)|Cell::Flower(5)=>{},_=>return Err(Error::Invalid)}
    s.entry(c).or_default().insert(i,cell);Ok(())
}
fn tag(c:Cell)->Option<u8>{match c{Cell::Stem(n @ 0..=63)=>Some(n),Cell::Flower(5)=>Some(64),_=>None}}
fn untag(t:u8)->Option<Cell>{match t{0..=63=>Some(Cell::Stem(t)),64=>Some(Cell::Flower(5)),_=>None}}
impl Book{
    pub(super) fn new(seed:u64,source:[u8;32])->Self{
        Self{seed,source,epoch:Arc::new(()),revision:0,owners:BTreeSet::new(),cells:BTreeMap::new(),total:0}
    }
    fn ready(&self,c:ChunkPos)->bool{neighbors(c).is_some_and(|owners|owners.iter().all(|p|self.owners.contains(p)))}
    fn cell(&self,p:IVec3)->Option<Cell>{lookup(&self.cells,p)}
    pub(super) fn prepare(&self,target:ChunkPos,view:&impl Input)->Result<Prepared,Error>{
        if view.identity()!=(self.seed,self.source){return Err(Error::WrongSource);}
        let owners=neighbors(target).ok_or(Error::Bounds)?;
        let mut next=Prepared{epoch:Arc::clone(&self.epoch),revision:self.revision,target,owners:BTreeSet::new(),cells:BTreeMap::new(),accepted:0};
        for owner in owners{
            if self.owners.contains(&owner){continue;}
            if self.owners.len()+next.owners.len()>=OWNER_LIMIT{return Err(Error::Capacity);}
            let (ox,oz)=owner.origin();
            let prior=|p|lookup(&next.cells,p).or_else(||self.cell(p));
            let height=|x,z|adjusted_height(x,z,view.height(x,z)?,|p|prior(p).is_some(),|p|view.motion(p));
            let d=decorate(self.seed,ox,oz,height,|p|view.highlands(p),
                |p|prior(p).or_else(||view.cell(p)),|p|if prior(p).is_some(){Some(false)}else{view.motion(p)})
                .ok_or(Error::Unknown)?;
            next.accepted+=d.candidates.iter().filter(|(_,o)|*o==Outcome::Placed).count();
            for (p,cell) in d.writes{
                let (dest,_)=slot(p).ok_or(Error::Bounds)?;
                if dest.chebyshev(owner)>1||self.ready(dest){return Err(Error::Invalid);}
                insert(&mut next.cells,p,cell)?;
            }
            next.owners.insert(owner);
        }
        let additional=next.cells.iter().map(|(c,rows)|rows.keys().filter(|i|self.cells.get(c).is_none_or(|old|!old.contains_key(i))).count()).sum::<usize>();
        if self.total.checked_add(additional).is_none_or(|v|v>CELL_LIMIT){return Err(Error::Capacity);}
        Ok(next)
    }
    #[cfg(feature="qa-end-chorus-runtime")]
    pub(super) fn projected_chunk(&self,p:&Prepared)->Result<Vec<(u16,Cell)>,Error>{
        if !Arc::ptr_eq(&self.epoch,&p.epoch)||p.revision!=self.revision{return Err(Error::Stale);}
        if !neighbors(p.target).ok_or(Error::Bounds)?.iter().all(|x|self.owners.contains(x)||p.owners.contains(x)){return Err(Error::Invalid);}
        let mut out=self.cells.get(&p.target).cloned().unwrap_or_default();
        if let Some(next)=p.cells.get(&p.target){out.extend(next.iter().map(|(&i,&c)|(i,c)));}
        Ok(out.into_iter().collect())
    }
    pub(super) fn commit(&mut self,p:Prepared)->Result<usize,Error>{
        if !Arc::ptr_eq(&self.epoch,&p.epoch){return Err(Error::Foreign);}
        if p.revision!=self.revision{return Err(Error::Stale);}
        if p.owners.is_empty(){return Ok(0);}
        let n=p.owners.len();
        self.revision=self.revision.checked_add(1).ok_or(Error::Capacity)?;
        self.owners.extend(p.owners);
        for(c,rows)in p.cells{
            let current=self.cells.entry(c).or_default();
            let before=current.len();current.extend(rows);self.total+=current.len()-before;
        }
        assert!(self.ready(p.target));Ok(n)
    }
    #[cfg(feature="qa-end-chorus-runtime")]
    pub(super) fn preserves_history(&self,old:&Self)->bool{
        self.seed==old.seed&&self.source==old.source&&old.owners.is_subset(&self.owners)
            &&old.owners.iter().filter(|&&p|old.ready(p)).all(|p|old.cells.get(p)==self.cells.get(p))
    }
    #[cfg(feature="qa-end-chorus-runtime")]
    pub(super) fn empty(&self)->bool{self.owners.is_empty()&&self.total==0}
    pub(super) fn export_chunk(&self,c:ChunkPos)->Result<Vec<(u16,Cell)>,Error>{
        if !self.ready(c){return Err(Error::Invalid);}
        Ok(self.cells.get(&c).map_or_else(Vec::new,|rows|rows.iter().map(|(&i,&v)|(i,v)).collect()))
    }
    pub(super) fn encode(&self)->Vec<u8>{
        let mut bytes=Vec::with_capacity(HEADER+self.owners.len()*8+self.cells.len()*12+self.total*3+4);
        bytes.extend(b"CHQ1");bytes.extend(self.seed.to_le_bytes());bytes.extend(self.source);
        for count in [self.owners.len(),self.cells.len(),self.total]{bytes.extend((count as u32).to_le_bytes());}
        assert_eq!(bytes.len(),HEADER);
        for p in &self.owners{bytes.extend(p.x.to_le_bytes());bytes.extend(p.z.to_le_bytes());}
        for (c,rows) in &self.cells{
            bytes.extend(c.x.to_le_bytes());bytes.extend(c.z.to_le_bytes());bytes.extend((rows.len()as u32).to_le_bytes());
            for (&i,&cell) in rows{bytes.extend(i.to_le_bytes());bytes.push(tag(cell).expect("generated state"));}
        }
        bytes.extend(crc32(&bytes).to_le_bytes());bytes
    }
    pub(super) fn decode(seed:u64,source:[u8;32],bytes:&[u8])->Result<Self,Error>{
        if bytes.len()<HEADER+4||bytes[..4]!=*b"CHQ1"||bytes[4..12]!=seed.to_le_bytes()||bytes[12..44]!=source{return Err(Error::WrongSource);}
        let mut r=Reader{bytes,at:44};
        let owners=r.u32()? as usize;let chunks=r.u32()? as usize;let cells=r.u32()? as usize;
        if owners>OWNER_LIMIT||chunks>CHUNK_LIMIT||cells>CELL_LIMIT||chunks>cells||
            bytes.len()!=HEADER+owners*8+chunks*12+cells*3+4{return Err(Error::Invalid);}
        if crc32(&bytes[..bytes.len()-4])!=u32::from_le_bytes(bytes[bytes.len()-4..].try_into().unwrap()){return Err(Error::Invalid);}
        let mut out=Self::new(seed,source);let mut prev=None;
        for _ in 0..owners{
            let p=r.chunk()?;
            if !valid_chunk(p)||prev.is_some_and(|q|q>=p){return Err(Error::Invalid);}
            prev=Some(p);out.owners.insert(p);
        }
        prev=None;
        for _ in 0..chunks{
            let c=r.chunk()?;let n=r.u32()? as usize;
            if !valid_chunk(c)||prev.is_some_and(|p|p>=c)||n==0||n>65536||out.total+n>cells||
                !( -1..=1).any(|dx|(-1..=1).any(|dz|out.owners.contains(&c.offset(dx,dz)))){return Err(Error::Invalid);}
            prev=Some(c);let mut rows=BTreeMap::new();let mut prior=None;
            for _ in 0..n{
                let i=r.u16()?;let state=untag(r.u8()?).ok_or(Error::Invalid)?;
                if prior.is_some_and(|old|old>=i){return Err(Error::Invalid);}
                prior=Some(i);rows.insert(i,state);
            }
            out.total+=n;out.cells.insert(c,rows);
        }
        if out.total!=cells||r.at!=bytes.len()-4{return Err(Error::Invalid);}
        if out.encode()!=bytes{return Err(Error::Invalid);}
        Ok(out)
    }
}
struct Reader<'a>{bytes:&'a[u8],at:usize}
impl Reader<'_>{
    fn take<const N:usize>(&mut self)->Result<[u8;N],Error>{
        let end=self.at.checked_add(N).ok_or(Error::Invalid)?;
        let b=self.bytes.get(self.at..end).ok_or(Error::Invalid)?.try_into().unwrap();self.at=end;Ok(b)
    }
    fn u8(&mut self)->Result<u8,Error>{Ok(self.take::<1>()?[0])}
    fn u16(&mut self)->Result<u16,Error>{Ok(u16::from_le_bytes(self.take()?))}
    fn u32(&mut self)->Result<u32,Error>{Ok(u32::from_le_bytes(self.take()?))}
    fn chunk(&mut self)->Result<ChunkPos,Error>{Ok(ChunkPos::new(i32::from_le_bytes(self.take()?),i32::from_le_bytes(self.take()?)))}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::end_blended_java_qa::{EndTerrainDensity,EndChunkMask};
    use crate::end_island_java_qa::EndBiome;
    use std::cell::RefCell;
    const SOURCE:[u8;32]=[19;32];
    struct Flat{seed:u64,missing:bool}
    impl Input for Flat{
        fn identity(&self)->(u64,[u8;32]){(self.seed,SOURCE)}
        fn cell(&self,p:IVec3)->Option<Cell>{if self.missing{return None;}Some(if p.y<=6&&p.y>=0{Cell::EndStone}else{Cell::Air})}
        fn motion(&self,p:IVec3)->Option<bool>{Some(self.cell(p)?==Cell::EndStone)}
        fn height(&self,_:i32,_:i32)->Option<i32>{Some(7)}
        fn highlands(&self,_:IVec3)->Option<bool>{Some(true)}
    }
    struct Terrain{seed:u64,density:EndTerrainDensity,zoom:u64,masks:RefCell<BTreeMap<ChunkPos,EndChunkMask>>}
    impl Terrain{
        fn new(seed:u64)->Self{Self{seed,density:EndTerrainDensity::new(seed),zoom:zoom_seed(seed),masks:RefCell::new(BTreeMap::new())}}
        fn query<T>(&self,c:ChunkPos,f:impl FnOnce(&EndChunkMask)->T)->Option<T>{
            let mut masks=self.masks.borrow_mut();
            if !masks.contains_key(&c){masks.insert(c,self.density.chunk_mask(c)?);}
            Some(f(masks.get(&c)?))
        }
    }
    impl Input for Terrain{
        fn identity(&self)->(u64,[u8;32]){(self.seed,SOURCE)}
        fn cell(&self,p:IVec3)->Option<Cell>{
            if !(0..256).contains(&p.y){return None;}
            let c=ChunkPos::from_world(p.x,p.z);
            self.query(c,|m|if p.y<128&&m.solid(p.x.rem_euclid(16)as usize,p.y as usize,p.z.rem_euclid(16)as usize){Cell::EndStone}else{Cell::Air})
        }
        fn motion(&self,p:IVec3)->Option<bool>{Some(self.cell(p)?==Cell::EndStone)}
        fn height(&self,x:i32,z:i32)->Option<i32>{self.query(ChunkPos::from_world(x,z),|m|(0..128).rev().find(|&y|m.solid(x.rem_euclid(16)as usize,y,z.rem_euclid(16)as usize)).map_or(0,|y|y as i32+1))}
        fn highlands(&self,p:IVec3)->Option<bool>{let q=zoom_quart(self.zoom,p)?;Some(self.density.biome(q.x.checked_mul(4)?,q.z.checked_mul(4)?)==EndBiome::Highlands)}
    }
    fn fixed_crc(b:&mut[u8]){let n=b.len();let crc=crc32(&b[..n-4]);b[n-4..].copy_from_slice(&crc.to_le_bytes());}
    #[test]
    fn end_chorus_stage_preflight_commit_and_replay(){
        let source=Flat{seed:42,missing:false};let mut book=Book::new(42,SOURCE);
        let target=ChunkPos::new(-3,4);let other=target.offset(1,0);
        assert_eq!(book.export_chunk(target),Err(Error::Invalid));
        let initial=book.encode();
        assert!(matches!(book.prepare(target,&Flat{seed:43,missing:false}),Err(Error::WrongSource)));
        assert!(matches!(book.prepare(target,&Flat{seed:42,missing:true}),Err(Error::Unknown)));
        assert_eq!(book.encode(),initial);
        let a=book.prepare(target,&source).unwrap();let b=book.prepare(other,&source).unwrap();
        let foreign=Book::new(42,SOURCE);
        let rejected=foreign.prepare(target,&source).unwrap();assert_eq!(book.commit(rejected),Err(Error::Foreign));
        assert_eq!(book.commit(a),Ok(9));assert_eq!(book.commit(b),Err(Error::Stale));
        assert!(book.ready(target));assert!(!book.ready(other));let first=book.export_chunk(target).unwrap();
        assert!(first.len()>0);
        let replay=book.prepare(target,&source).unwrap();assert_eq!(replay.accepted,0);assert_eq!(book.commit(replay),Ok(0));
        let second=book.prepare(other,&source).unwrap();assert_eq!(second.owners.len(),3);assert_eq!(book.commit(second),Ok(3));
        assert_eq!(book.export_chunk(target).unwrap(),first);assert!(book.ready(other));
        let bytes=book.encode();let mut restored=Book::decode(42,SOURCE,&bytes).unwrap();
        assert_eq!(restored.encode(),bytes);assert_eq!(restored.export_chunk(target).unwrap(),first);assert_eq!(restored.export_chunk(other).unwrap(),book.export_chunk(other).unwrap());
        assert!(Book::decode(42,[20;32],&bytes).is_err());
        assert!(Book::decode(43,SOURCE,&bytes).is_err());
        let mut bad=bytes.clone();let n=bad.len();bad[n-5]=99;fixed_crc(&mut bad);assert!(Book::decode(42,SOURCE,&bad).is_err());
        bad=bytes.clone();bad[HEADER+8..HEADER+16].copy_from_slice(&bytes[HEADER..HEADER+8]);fixed_crc(&mut bad);assert!(Book::decode(42,SOURCE,&bad).is_err());
        let future=other.offset(0,1);let a=restored.prepare(future,&source).unwrap();let b=book.prepare(future,&source).unwrap();
        assert_eq!(restored.commit(a),book.commit(b));assert_eq!(restored.encode(),book.encode());
        assert_eq!(restored.export_chunk(target).unwrap(),first);
        assert_eq!(foreign.encode(),initial);
        println!("END_CHORUS_STAGE_OK owners={} cells={} bytes={} stale=1 foreign=1 atomic_unknown=1 replay=1 future=1 crc_correct_forged_refused=2",
            book.owners.len(),book.total,book.encode().len());
    }
    #[test]
    fn end_chorus_stage_native_outer_terrain(){
        let source=Terrain::new(42);let mut book=Book::new(42,SOURCE);
        // Find a highlands target using the native terrain and the jittered
        // block-position biome, not an injected terrain or forced root.
        let mut found=None;
        'find:for z in -90..=-65{for x in -90..=-65{
            let c=ChunkPos::new(x,z);let (ox,oz)=c.origin();
            let y=source.height(ox+8,oz+8).unwrap();
            if y>0&&source.highlands(IVec3::new(ox+8,y,oz+8))==Some(true){found=Some(c);break 'find;}
        }}
        let c=found.expect("existing outer highlands");source.masks.borrow_mut().clear();
        let p=book.prepare(c,&source).unwrap();let plants=p.accepted;
        assert!(plants>0);assert_eq!(book.commit(p),Ok(9));
        let cells=book.export_chunk(c).unwrap();assert!(!cells.is_empty());
        let count=source.masks.borrow().len();assert!(count<=25);
        let next=c.offset(1,0);let p=book.prepare(next,&source).unwrap();
        assert_eq!(book.commit(p),Ok(3));assert_eq!(book.export_chunk(c).unwrap(),cells);
        let archive=book.encode();let replay=Book::decode(42,SOURCE,&archive).unwrap();
        assert_eq!(replay.export_chunk(c).unwrap(),cells);
        assert!(book.total>0&&book.cells.len()<=25);
        println!("END_CHORUS_NATIVE_TERRAIN_STAGE_OK target={},{} owners={} cells={} candidates={} first_stage_masks={} archive_bytes={} ready_unchanged=1",c.x,c.z,book.owners.len(),book.total,plants,count,archive.len());
    }
}
