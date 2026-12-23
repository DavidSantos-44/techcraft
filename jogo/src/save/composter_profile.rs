//! Native V114 proof: reserved IDs and exact local pending countdown.
//! No registered block, placement, rendering, or ordinary runtime
//! authorization. The outer certificate prevents older readers from
//! interpreting reserved native IDs as air.
use super::*;
const FIRST:u16=982;
const LAST:u16=989;
pub(super) const VERSION:u32=114;
const TAG:&[u8;4]=b"CPQ1";
const FOOT:&[u8;4]=b"CPQF";
const MAX_ROWS:usize=65_536;
type Row=(u8,i32,i32,u32,u8); // dimension, chunk x/z, linear index, value

fn raw_value(id:BlockId)->Option<u8>{
    (FIRST..=LAST).contains(&id.0).then(||(id.0-FIRST+1)as u8)
}
fn raw_rows<'a>(worlds:impl Iterator<Item=&'a World>)->Vec<Row>{
    let mut rows=Vec::new();
    for w in worlds{
        for c in w.chunks().filter(|c|c.edited){
            for (section,_) in c.section_summaries().iter().enumerate().filter(|(_,s)|s.any_id(|id|raw_value(id).is_some())){
                let start=section*crate::chunk::SECTION_VOLUME;
                for (index,&id) in c.blocks()[start..start+crate::chunk::SECTION_VOLUME].iter().enumerate(){
                    if let Some(level)=raw_value(id){rows.push((w.dimension.id(),c.pos.x,c.pos.z,(start+index)as u32,level));}
                }
            }
        }
    }
    rows.sort_unstable();rows
}
pub(super) fn has_claims(g:&SaveGame)->bool{
    std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)).any(|w|w.chunks().filter(|c|c.edited)
        .any(|c|c.section_summaries().iter().any(|s|s.any_id(|id|raw_value(id).is_some()))))
}
pub(super) fn enabled()->bool{
    #[cfg(feature="qa-composter-state")]
    {crate::composter::native_qa_enabled()}
    #[cfg(not(feature="qa-composter-state"))]
    {false}
}
fn timer_rows<'a>(worlds:impl Iterator<Item=&'a World>)->Vec<Row>{
    #[cfg(feature="qa-composter-state")]
    {
        let mut rows=Vec::new();
        for w in worlds{
            for (&p,&ticks) in &w.qa_composters_pending{
                let c=ChunkPos::from_world(p.x,p.z);
                let index=if (0..crate::chunk::WORLD_HEIGHT).contains(&p.y){
                    Chunk::cell_index(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16))as u32
                }else{u32::MAX};
                rows.push((w.dimension.id(),c.x,c.z,index,ticks));
            }
        }
        rows.sort_unstable();rows
    }
    #[cfg(not(feature="qa-composter-state"))]
    {let _=worlds;Vec::new()}
}
fn append_rows(out:&mut Vec<u8>,rows:&[Row]){
    out.extend_from_slice(&(rows.len()as u32).to_le_bytes());
    for &(d,x,z,i,v) in rows{out.push(d);out.extend_from_slice(&x.to_le_bytes());out.extend_from_slice(&z.to_le_bytes());out.extend_from_slice(&i.to_le_bytes());out.push(v);}
}
pub(super) fn wrap(mut bytes:Vec<u8>,world:&World,others:&[(&World,&SaveExtras)])->Vec<u8>{
    let worlds=||std::iter::once(world).chain(others.iter().map(|(w,_)|*w));
    let raw=raw_rows(worlds());let timers=timer_rows(worlds());
    if raw.is_empty()&&timers.is_empty(){return bytes;}
    let inner=save_version_of(&bytes).unwrap();
    bytes.truncate(bytes.len()-4);
    let start=bytes.len();bytes.extend_from_slice(TAG);append_rows(&mut bytes,&raw);append_rows(&mut bytes,&timers);
    let len=(bytes.len()-start)as u32;
    bytes.extend_from_slice(&len.to_le_bytes());bytes.extend_from_slice(&inner.to_le_bytes());bytes.extend_from_slice(FOOT);
    bytes[4..8].copy_from_slice(&VERSION.to_le_bytes());bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());bytes
}
#[cfg(feature="qa-composter-state")]
fn read_rows(r:&mut Reader,limit:u8)->Result<Vec<Row>,SaveError>{
    let n=r.u32()?as usize;if n>MAX_ROWS{return Err(SaveError::CorruptChunk);}
    let mut out=Vec::with_capacity(n);
    for _ in 0..n{
        let row=(r.u8()?,r.i32()?,r.i32()?,r.u32()?,r.u8()?);
        if row.0>2||row.3 as usize>=Chunk::volume()||!(1..=limit).contains(&row.4)
            ||out.last().is_some_and(|p:&Row|(p.0,p.1,p.2,p.3)>=(row.0,row.1,row.2,row.3)){
            return Err(SaveError::CorruptChunk);
        }
        out.push(row);
    }
    Ok(out)
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if !enabled(){return Err(SaveError::UnsupportedVersion(VERSION));}
    #[cfg(feature="qa-composter-state")]
    {
        if bytes.len()<32||save_version_of(bytes)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
        let(body,crc)=bytes.split_at(bytes.len()-4);
        if crc32(body)!=u32::from_le_bytes(crc.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
        let f=body.len()-12;
        if &body[f+8..]!=FOOT{return Err(SaveError::CorruptChunk);}
        let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
        if n>12+28*MAX_ROWS{return Err(SaveError::CorruptChunk);}
        let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
        if inner==VERSION||!supported_disk_version(inner){return Err(SaveError::CorruptChunk);}
        let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
        let payload=&body[start..f];let mut r=Reader{data:payload,at:0};
        if r.take(4)?!=TAG{return Err(SaveError::CorruptChunk);}
        let raw=read_rows(&mut r,8)?;let timers=read_rows(&mut r,20)?;
        if raw.is_empty()||r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
        let pending:Vec<_>=raw.iter().filter(|row|row.4==7).map(|row|(row.0,row.1,row.2,row.3)).collect();
        if !pending.into_iter().eq(timers.iter().map(|row|(row.0,row.1,row.2,row.3))){return Err(SaveError::CorruptChunk);}
        let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());
        let mut g=game_from_bytes_outer(&base)?;
        let loaded=raw_rows(std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)));
        if loaded!=raw{return Err(SaveError::CorruptChunk);}
        for (dim,cx,cz,i,ticks) in timers{
            let w=if g.world.dimension.id()==dim{&mut g.world}else{
                &mut g.others.iter_mut().find(|d|d.dimension.id()==dim).ok_or(SaveError::CorruptChunk)?.world
            };
            let x=cx.checked_mul(16).and_then(|x|x.checked_add((i%16)as i32)).ok_or(SaveError::CorruptChunk)?;
            let z=cz.checked_mul(16).and_then(|z|z.checked_add(((i/16)%16)as i32)).ok_or(SaveError::CorruptChunk)?;
            let pos=IVec3::new(x,(i/(16*16))as i32,z);
            if w.get_block(pos)!=BlockId(988)||w.qa_composters_pending.insert(pos,ticks).is_some(){return Err(SaveError::CorruptChunk);}
        }
        g.versao=VERSION;Ok(g)
    }
    #[cfg(not(feature="qa-composter-state"))]
    {let _=bytes;Err(SaveError::UnsupportedVersion(VERSION))}
}

#[cfg(all(test,feature="qa-composter-state"))]
mod tests{
    use super::*;
    use crate::{composter::{State,store_qa,load_qa},block::{COMPOSTER,AIR}};
    fn encode(w:&World,n:&World,e:&World)->Vec<u8>{
        let extras=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
            enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,
            brewing:None,wither:None,beacons:None};
        game_to_bytes_dimensions(28315,w,None,&extras,&[(n,&extras),(e,&extras)])
    }
    fn recalc(bytes:&mut Vec<u8>){let n=bytes.len()-4;let c=crc32(&bytes[..n]);bytes[n..].copy_from_slice(&c.to_le_bytes());}
    #[test]
    fn composter_v114_native_state_exact_three_dimensions(){
        let mut w=World::new(28315);let mut n=World::new_dimension(28315,Dimension::Infernal);let mut e=World::new_dimension(28315,Dimension::Final);
        let p=|i|IVec3::new(-17+i,150,32);
        let q=IVec3::new(16,222,-33);
        for i in 1..=8{w.set_block_quiet(p(i),COMPOSTER);}
        n.set_block_quiet(q,COMPOSTER);e.set_block_quiet(q,COMPOSTER);
        let legacy=encode(&w,&n,&e);assert_ne!(save_version_of(&legacy),Some(VERSION));
        for i in 1..=8{store_qa(&mut w,p(i),State::checked(i as u8,if i==7{20}else{0}).unwrap());}
        store_qa(&mut n,q,State::checked(7,10).unwrap());
        store_qa(&mut e,q,State::checked(7,1).unwrap());
        let bytes=encode(&w,&n,&e);assert_eq!(save_version_of(&bytes),Some(VERSION));
        let mut g=game_from_bytes(&bytes).unwrap();
        let (mut nn,mut ee)=(None,None);
        for other in g.others.drain(..){if other.dimension==Dimension::Infernal{nn=Some(other.world);}else{ee=Some(other.world);}}
        n=nn.unwrap();e=ee.unwrap();w=g.world;
        assert_eq!(encode(&w,&n,&e),bytes);
        for i in 1..=8{assert_eq!(load_qa(&w,p(i)).unwrap().level(),i as u8);}
        assert_eq!(load_qa(&w,p(7)).unwrap().pending_ticks(),20);
        assert_eq!(load_qa(&n,q).unwrap().pending_ticks(),10);assert_eq!(load_qa(&e,q).unwrap().pending_ticks(),1);
        let mut state=load_qa(&e,q).unwrap();assert!(state.tick());store_qa(&mut e,q,state);
        assert_eq!(load_qa(&e,q).unwrap().level(),8);
        let mut state=load_qa(&n,q).unwrap();for _ in 0..5{assert!(!state.tick());}store_qa(&mut n,q,state);
        let bytes2=encode(&w,&n,&e);let mut g=game_from_bytes(&bytes2).unwrap();
        let (mut nn,mut ee)=(None,None);
        for other in g.others.drain(..){if other.dimension==Dimension::Infernal{nn=Some(other.world);}else{ee=Some(other.world);}}
        n=nn.unwrap();e=ee.unwrap();w=g.world;
        assert_eq!(encode(&w,&n,&e),bytes2);assert_eq!(load_qa(&n,q).unwrap().pending_ticks(),5);
        assert_eq!(load_qa(&e,q).unwrap().level(),8);
        // Replacing a pending composter cancels only its own local timer.
        n.set_block_quiet(q,AIR);assert!(n.qa_composters_pending.is_empty());
        n.set_block_quiet(q,COMPOSTER);e.set_block_quiet(q,COMPOSTER);
        for i in 1..=8{w.set_block_quiet(p(i),COMPOSTER);}
        assert!(w.qa_composters_pending.is_empty());assert_eq!(encode(&w,&n,&e),legacy);
        let f=bytes.len()-16;let size=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-size;
        let mut stripped=bytes[..start].to_vec();stripped[4..8].copy_from_slice(&bytes[f+4..f+8]);stripped.extend_from_slice(&crc32(&stripped).to_le_bytes());
        assert!(matches!(game_from_bytes(&stripped),Err(SaveError::CorruptChunk)));
        let count=u32::from_le_bytes(bytes[start+4..start+8].try_into().unwrap())as usize;assert_eq!(count,10);
        let timer0=start+8+14*count+4;
        for (offset,value) in [(start,0),(start+8,9),(start+8+13,0),(timer0+13,0),(timer0+13,21),(f+4,114),(f+8,0)]{
            let mut bad=bytes.clone();bad[offset]=value;recalc(&mut bad);assert!(game_from_bytes(&bad).is_err(),"offset {offset}");
        }
        let mut duplicate=bytes.clone();let row=duplicate[timer0..timer0+14].to_vec();duplicate[timer0+14..timer0+28].copy_from_slice(&row);recalc(&mut duplicate);assert!(game_from_bytes(&duplicate).is_err());
        let mut checksum=bytes.clone();checksum[start]^=1;assert!(matches!(game_from_bytes(&checksum),Err(SaveError::ChecksumMismatch)));
        assert!(game_from_bytes(&bytes[..bytes.len()-1]).is_err());
        println!("COMPOSTER_V114_OK native=10 levels=8 timers=3 dimensions=3 negative_chunk=1 reopens=2 exact=2 legacy_exact=1 stripped_refused=1 corrupt=10");
    }
    #[test]
    fn composter_v114_refuses_unmatched_pending(){
        let mut w=World::new(28315);let p=IVec3::new(8,150,8);
        w.set_block_quiet(p,BlockId(988)); // raw level7 with missing timer
        let missing=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&missing),Some(VERSION));assert!(game_from_bytes(&missing).is_err());
        w.set_block_quiet(p,COMPOSTER);w.qa_composters_pending.insert(p,10);
        let stale=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&stale),Some(VERSION));assert!(game_from_bytes(&stale).is_err());
        println!("COMPOSTER_V114_BAD_TIMER_OK missing=1 stale=1");
    }
    #[test]
    #[ignore="generate read-only rejection fixture under new explicit QA dir"]
    fn composter_v114_prepare_off_fixture(){
        let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_COMPOSTER_ROOT").expect("new root"));
        assert!(root.is_absolute());std::fs::create_dir(&root).unwrap();
        let p=IVec3::new(8,150,8);let mut w=World::new(28315);w.set_block_quiet(p,COMPOSTER);
        let legacy=game_to_bytes(&w,None,&HashMap::new());
        store_qa(&mut w,p,State::checked(7,13).unwrap());
        let native=game_to_bytes(&w,None,&HashMap::new());assert_eq!(save_version_of(&native),Some(VERSION));
        assert_eq!(load_qa(&game_from_bytes(&native).unwrap().world,p).unwrap().pending_ticks(),13);
        let f=native.len()-16;let size=u32::from_le_bytes(native[f..f+4].try_into().unwrap())as usize;
        let mut stripped=native[..f-size].to_vec();stripped[4..8].copy_from_slice(&native[f+4..f+8]);stripped.extend_from_slice(&crc32(&stripped).to_le_bytes());
        assert!(game_from_bytes(&stripped).is_err());
        for (name,bytes) in [("legacy.dvxl",legacy),("v114.dvxl",native),("stripped.dvxl",stripped)]{std::fs::write(root.join(name),bytes).unwrap();}
        println!("COMPOSTER_V114_OFF_FIXTURE_OK files=3 pending=13");
    }
}
