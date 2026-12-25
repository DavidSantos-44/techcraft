//! QA-only fixed map identity/data archive. No ItemId, producer, palette,
//! terrain scan, trader, rendering or DVXL format claim.
//! Java 1.21.1 MapState / MapIdComponent shape: center, dimension, scale,
//! decoration flags, lock, 128² color bytes.
use crate::dimension::Dimension;
use std::collections::BTreeMap;

pub const SIDE:usize=128;
pub const PIXELS:usize=SIDE*SIDE;
const MAX_MAPS:usize=256; // QA capacity, not a vanilla limit
const ROW:usize=24+PIXELS;
const HEADER:usize=10;

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct MapId(u32);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum MarkerKind{Ocean=1,Woodland=2,Trial=3,Treasure=4}
impl MarkerKind{
    fn from_id(id:u8)->Option<Self>{
        match id{1=>Some(Self::Ocean),2=>Some(Self::Woodland),3=>Some(Self::Trial),4=>Some(Self::Treasure),_=>None}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Marker{pub kind:MarkerKind,pub x:i32,pub z:i32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MapHeader{
    pub dimension:Dimension,pub center_x:i32,pub center_z:i32,pub scale:u8,
    pub show_decorations:bool,pub unlimited_tracking:bool,pub locked:bool,
    // Fixed QA decoration source coordinates; no structure search or
    // claim about the precise Java decoration component's representation.
    pub marker:Option<Marker>,
}
impl MapHeader{
    fn valid(self)->bool{
        let limit=self.dimension.coord_limit();
        let valid=|v|(-limit..=limit).contains(&v);
        self.scale<=4&&valid(self.center_x)&&valid(self.center_z)
            &&self.marker.is_none_or(|m|self.dimension==Dimension::Overworld&&valid(m.x)&&valid(m.z))
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct MapData{header:MapHeader,colors:Box<[u8;PIXELS]>}
impl MapData{
    pub fn header(&self)->MapHeader{self.header}
    pub fn colors(&self)->&[u8;PIXELS]{&self.colors}
}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub struct MapStore{next:u32,records:BTreeMap<MapId,MapData>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Invalid,Capacity,Unknown,Locked,Coordinate}
impl MapStore{
    pub fn allocate(&mut self,header:MapHeader,colors:Box<[u8;PIXELS]>)->Result<MapId,Error>{
        if !header.valid(){return Err(Error::Invalid);}
        if self.records.len()>=MAX_MAPS{return Err(Error::Capacity);}
        let next=self.next.checked_add(1).ok_or(Error::Capacity)?;
        let id=MapId(self.next);
        if self.records.contains_key(&id){return Err(Error::Invalid);}
        self.records.insert(id,MapData{header,colors});
        self.next=next;Ok(id)
    }
    pub fn get(&self,id:MapId)->Option<&MapData>{self.records.get(&id)}
    pub fn set_color(&mut self,id:MapId,x:usize,z:usize,color:u8)->Result<bool,Error>{
        if x>=SIDE||z>=SIDE{return Err(Error::Coordinate);}
        let data=self.records.get_mut(&id).ok_or(Error::Unknown)?;
        if data.header.locked{return Err(Error::Locked);}
        let pixel=&mut data.colors[z*SIDE+x];let changed=*pixel!=color;*pixel=color;Ok(changed)
    }
    // This is a private bounded QA envelope, not a release map format.
    // Ordered IDs and fixed row length make read/encode byte-exact.
    pub fn encode(&self)->Vec<u8>{
        let mut bytes=Vec::with_capacity(HEADER+ROW*self.records.len()+4);
        bytes.extend_from_slice(b"QMP1");bytes.extend_from_slice(&self.next.to_le_bytes());
        bytes.extend_from_slice(&(self.records.len() as u16).to_le_bytes());
        for (id,data) in &self.records{
            let h=data.header;
            bytes.extend_from_slice(&id.0.to_le_bytes());bytes.push(h.dimension.id());
            bytes.extend_from_slice(&h.center_x.to_le_bytes());bytes.extend_from_slice(&h.center_z.to_le_bytes());
            bytes.push(h.scale);bytes.push(u8::from(h.show_decorations)|u8::from(h.unlimited_tracking)<<1|u8::from(h.locked)<<2);
            let (kind,x,z)=h.marker.map_or((0,0,0),|m|(m.kind as u8,m.x,m.z));
            bytes.push(kind);bytes.extend_from_slice(&x.to_le_bytes());bytes.extend_from_slice(&z.to_le_bytes());
            bytes.extend_from_slice(data.colors.as_ref());
        }
        let crc=crc32(&bytes);bytes.extend_from_slice(&crc.to_le_bytes());bytes
    }
    pub fn decode(bytes:&[u8])->Result<Self,Error>{
        if bytes.len()<HEADER+4||&bytes[..4]!=b"QMP1"{return Err(Error::Invalid);}
        let n=bytes.len()-4;
        if crc32(&bytes[..n])!=u32_at(bytes,n){return Err(Error::Invalid);}
        let next=u32_at(bytes,4);
        let count=u16::from_le_bytes(bytes[8..10].try_into().unwrap())as usize;
        if count>MAX_MAPS||n!=HEADER+count*ROW{return Err(Error::Invalid);}
        let mut records=BTreeMap::new();let mut prev=None;
        for row in bytes[HEADER..n].chunks_exact(ROW){
            let id=MapId(u32_at(row,0));
            if id.0>=next||prev.is_some_and(|p|p>=id){return Err(Error::Invalid);}
            prev=Some(id);
            let dimension=Dimension::from_id(row[4]).ok_or(Error::Invalid)?;
            let flags=row[14];
            if flags&!7!=0{return Err(Error::Invalid);}
            let x=i32_at(row,16);let z=i32_at(row,20);
            let marker=if row[15]==0{if (x,z)!=(0,0){return Err(Error::Invalid);}None}
                else{Some(Marker{kind:MarkerKind::from_id(row[15]).ok_or(Error::Invalid)?,x,z})};
            let header=MapHeader{dimension,center_x:i32_at(row,5),center_z:i32_at(row,9),scale:row[13],
                show_decorations:flags&1!=0,unlimited_tracking:flags&2!=0,locked:flags&4!=0,marker};
            if !header.valid(){return Err(Error::Invalid);}
            let mut colors=Box::new([0;PIXELS]);colors.copy_from_slice(&row[24..]);
            records.insert(id,MapData{header,colors});
        }
        Ok(Self{next,records})
    }
}
fn u32_at(bytes:&[u8],i:usize)->u32{u32::from_le_bytes(bytes[i..i+4].try_into().unwrap())}
fn i32_at(bytes:&[u8],i:usize)->i32{i32::from_le_bytes(bytes[i..i+4].try_into().unwrap())}
fn crc32(bytes:&[u8])->u32{
    let mut crc=!0u32;
    for &b in bytes{crc^=u32::from(b);for _ in 0..8{crc=(crc>>1)^(0xedb88320&0u32.wrapping_sub(crc&1));}}
    !crc
}

#[test]
fn g37_fixed_map_identity_and_archive(){
    let mut store=MapStore::default();
    let marker=Marker{kind:MarkerKind::Trial,x:480,z:-260};
    let h=MapHeader{dimension:Dimension::Overworld,center_x:448,center_z:-320,scale:2,
        show_decorations:true,unlimited_tracking:true,locked:false,marker:Some(marker)};
    let a=store.allocate(h,Box::new([0;PIXELS])).unwrap();
    let alias=a; // reference identity only; not a claim of inventory copy behavior
    let b=store.allocate(MapHeader{center_x:-200,marker:None,locked:true,..h},Box::new([37;PIXELS])).unwrap();
    assert_ne!(a,b);
    assert_eq!(store.set_color(a,127,127,211),Ok(true));
    assert_eq!(store.set_color(alias,127,127,211),Ok(false));
    assert_eq!(store.get(alias).unwrap().colors()[PIXELS-1],211);
    assert_eq!(store.set_color(b,127,127,211),Err(Error::Locked));
    assert_eq!(store.get(b).unwrap().colors()[PIXELS-1],37);
    assert_eq!(store.set_color(a,128,0,0),Err(Error::Coordinate));
    assert_eq!(store.set_color(MapId(99),0,0,0),Err(Error::Unknown));
    let canonical=store.encode();
    let mut reopened=MapStore::decode(&canonical).unwrap();
    assert_eq!(reopened,store);assert_eq!(reopened.encode(),canonical);
    assert_eq!(reopened.get(alias).unwrap().header().marker,Some(marker));
    assert_eq!(reopened.get(alias).unwrap().header().center_x,448);
    let c=reopened.allocate(MapHeader{dimension:Dimension::Infernal,center_x:12,center_z:-8,marker:None,..h},Box::new([0;PIXELS])).unwrap();
    assert_eq!(c,MapId(2));assert_eq!(reopened.get(c).unwrap().header().dimension,Dimension::Infernal);
    assert_eq!(reopened.allocate(MapHeader{scale:5,..h},Box::new([0;PIXELS])),Err(Error::Invalid));
    assert_eq!(reopened.allocate(MapHeader{dimension:Dimension::Final,..h},Box::new([0;PIXELS])),Err(Error::Invalid));
    for corruption in 0..7{
        let mut bad=canonical.clone();
        match corruption{
            0=>bad[HEADER+4]=255,
            1=>bad[HEADER+13]=5,
            2=>bad[HEADER+14]=8,
            3=>bad[HEADER+15]=99,
            4=>bad[HEADER+ROW..HEADER+ROW+4].copy_from_slice(&0u32.to_le_bytes()),
            5=>bad[4..8].copy_from_slice(&1u32.to_le_bytes()),
            _=>bad[8..10].copy_from_slice(&257u16.to_le_bytes()),
        }
        let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(MapStore::decode(&bad),Err(Error::Invalid),"corruption {corruption}");
    }
    assert_eq!(MapStore::decode(&canonical[..canonical.len()-1]),Err(Error::Invalid));
    println!("FIXED_MAP_QA_OK maps=2 pixels={} archive_bytes={} alias=1 locked_refused=1 fixed_marker=1 next_id=2 corrupt=8",PIXELS,canonical.len());
}
