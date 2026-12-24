//! Java 1.21.1 TropicalFish packed variant: body, pattern, two dye IDs.
//! Compact internal index is bijective over the 3,072 supported combinations.
use crate::dye_palette::DyeColor;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Hash)]
pub struct TropicalVariant(u16);
impl TropicalVariant {
    pub const COUNT:u16=3072;
    pub const PATTERNS:[&str;12]=["kob","sunstreak","snooper","dasher","brinely","spotty","flopper","stripey","glitter","blockfish","betty","clayfish"];
    pub fn new(body:u8,pattern:u8,base:DyeColor,paint:DyeColor)->Option<Self>{
        if body>1||pattern>5{return None;}
        Some(Self(((u16::from(body)*6+u16::from(pattern))*16+base as u16)*16+paint as u16))
    }
    pub fn from_index(v:u16)->Option<Self>{(v<Self::COUNT).then_some(Self(v))}
    pub fn index(self)->u16{self.0}
    pub fn body(self)->u8{(self.0/1536)as u8}
    pub fn pattern(self)->u8{((self.0/256)%6)as u8}
    pub fn base(self)->DyeColor{DyeColor::ALL[((self.0/16)%16)as usize]}
    pub fn paint(self)->DyeColor{DyeColor::ALL[(self.0%16)as usize]}
    pub fn packed(self)->u32{u32::from(self.body())|(u32::from(self.pattern())<<8)|((self.base()as u32)<<16)|((self.paint()as u32)<<24)}
    pub fn from_packed(raw:u32)->Option<Self>{
        let [body,pattern,base,paint]=raw.to_le_bytes();
        Self::new(body,pattern,*DyeColor::ALL.get(base as usize)?,*DyeColor::ALL.get(paint as usize)?)
    }
    pub fn title(self)->&'static str{Self::PATTERNS[self.body()as usize*6+self.pattern()as usize]}
}
/// Untagged bucket spawn: 90% one of the 22 common combinations;
/// otherwise one of twelve patterns and each of sixteen dyes independently.
/// The entropy is TechCraft's own persisted world seed/entity sequence,
/// not a claim that its random stream matches Java.
pub fn untagged(mut draw:impl FnMut(u32)->u32)->TropicalVariant{
    // IDs in the 1.21.1 common catalogue, stored as compact facts.
    const COMMON:[[u8;3];22]=[
        [7,1,7],[6,7,7],[6,7,11],[11,0,7],[1,11,7],[0,1,0],
        [5,6,3],[9,10,4],[11,0,14],[5,0,4],[8,0,7],[11,0,1],
        [3,9,6],[4,5,3],[10,14,0],[2,7,14],[9,14,0],[6,0,4],
        [0,14,0],[1,7,0],[3,9,4],[6,4,4]
    ];
    let [p,b,c]=if draw(10)<9{COMMON[draw(22)as usize]}else{[draw(12)as u8,draw(16)as u8,draw(16)as u8]};
    TropicalVariant::new(p/6,p%6,DyeColor::ALL[b as usize],DyeColor::ALL[c as usize]).unwrap()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn tropical_packed_bijection(){
        let mut seen=std::collections::HashSet::new();
        for i in 0..TropicalVariant::COUNT{let v=TropicalVariant::from_index(i).unwrap();
            assert_eq!(TropicalVariant::from_packed(v.packed()),Some(v));assert!(seen.insert(v.packed()));
        }
        for raw in [2,6<<8,16<<16,16<<24,u32::MAX]{assert_eq!(TropicalVariant::from_packed(raw),None);}
        assert_eq!(TropicalVariant::from_index(3072),None);
        use crate::{cod::BucketFishHealth,item::{ITEM_COD_BUCKET,ITEM_TROPICAL_FISH_BUCKET}};
        assert_eq!(std::mem::size_of::<Option<BucketFishHealth>>(),2);
        let mut slots=std::collections::HashSet::new();
        for i in 0..TropicalVariant::COUNT{for hp in 1..=3{
            let v=TropicalVariant::from_index(i).unwrap();let h=BucketFishHealth::tropical(hp,v).unwrap();let raw=h.encode();
            assert!(slots.insert(raw));
            assert_eq!(BucketFishHealth::decode(raw,ITEM_TROPICAL_FISH_BUCKET),Some(h));
            assert_eq!(BucketFishHealth::decode(raw,ITEM_COD_BUCKET),None);
            assert!(!h.compatible(ITEM_COD_BUCKET));
        }}
        for hp in 1..=3{let h=BucketFishHealth::new(hp).unwrap();assert_eq!(h.encode(),0xF100|u16::from(hp));assert_eq!(BucketFishHealth::decode(h.encode(),ITEM_TROPICAL_FISH_BUCKET),None);}
        println!("TROPICAL_VARIANTS_OK combinations=3072 payloads=9216 malformed=6 legacy=exact");
    }
}
