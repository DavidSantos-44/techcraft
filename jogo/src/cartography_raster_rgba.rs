//! Byte-exact palette conversion of the source-verified subset of Java
//! 1.21.1 map colors. No texture, item art, GPU upload or background image.
//! Caller retains its own RGBA buffer; unknown valid color IDs never turn
//! into an invented visible color, and failure preserves that buffer.
use crate::cartography_core::{MapState,MapStore,MapId,PIXELS};

pub const RGBA_BYTES:usize=PIXELS*4;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum RgbaError { MissingMap, WrongOutputSize, UnknownColor(u8) }
fn rgb(id:u8)->Option<u32>{Some(match id{
    0|62|63=>0, // 62/63 are unassigned in the Java palette, fall back to NONE.
    1=>0x7FB238,2=>0xF7E9A3,5=>0xA0A0FF,7=>0x007C00,8=>0xFFFFFF,9=>0xA4A8B8,10=>0x976D4D,11=>0x707070,12=>0x4040FF,13=>0x8F7748,15=>0xD87F33,26=>0x664C33,28=>0x993333,34=>0x815631,59=>0x646464,
    _=>return None,
})}
/// Java's packed palette decoder masks to a byte, then produces ABGR
/// 0xFFBBGGRR. Its little-endian bytes are RGBA regardless of host order.
pub fn packed_abgr(packed:u8)->Result<u32,RgbaError>{
    let id=packed>>2;let base=rgb(id).ok_or(RgbaError::UnknownColor(id))?;
    if id==0||id>=62{return Ok(0);}
    let m=[180u32,220,255,135][(packed&3)as usize];
    let r=((base>>16)&255)*m/255;let g=((base>>8)&255)*m/255;let b=(base&255)*m/255;
    Ok(0xff00_0000|(b<<16)|(g<<8)|r)
}
/// Caller-owned fixed image buffer (128×128×4). Preflight distinct material
/// IDs once, then a compact lookup table for the 256 packed bytes. No
/// per-pixel allocation, texture filtering, gamma conversion or alpha guess.
pub fn convert_state(state:&MapState,output:&mut [u8])->Result<(),RgbaError>{
    if output.len()!=RGBA_BYTES{return Err(RgbaError::WrongOutputSize);}
    let mut used=0u64;for &packed in state.colors(){used|=1u64<<(packed>>2);}
    let mut check=used;let mut table=[[0u8;4];256];
    while check!=0{let id=check.trailing_zeros()as u8;check&=check-1;
        for shade in 0..4{let packed=id*4+shade;table[packed as usize]=packed_abgr(packed)?.to_le_bytes();}
    }
    for (&value,dst) in state.colors().iter().zip(output.chunks_exact_mut(4)){dst.copy_from_slice(&table[value as usize]);}
    Ok(())
}
pub fn convert_map(store:&MapStore,id:MapId,output:&mut [u8])->Result<(),RgbaError>{convert_state(store.get(id).ok_or(RgbaError::MissingMap)?,output)}
#[cfg(test)]
mod tests{
    use super::*;use crate::dimension::Dimension;
    #[test]
    fn cartography_raster_rgba_integer_channels_and_host_order(){
        // Independently written witnesses for all fifteen audited non-NONE
        // base codes; highest brightness must preserve each RGB exactly.
        let expected=[(1,[127,178,56,255]),(2,[247,233,163,255]),(5,[160,160,255,255]),(7,[0,124,0,255]),(8,[255,255,255,255]),(9,[164,168,184,255]),(10,[151,109,77,255]),(11,[112,112,112,255]),(12,[64,64,255,255]),(13,[143,119,72,255]),(15,[216,127,51,255]),(26,[102,76,51,255]),(28,[153,51,51,255]),(34,[129,86,49,255]),(59,[100,100,100,255])];
        for (id,rgba) in expected{assert_eq!(packed_abgr(id*4+2).unwrap().to_le_bytes(),rgba);for (shade,m) in [(0,180u16),(1,220),(3,135)]{let expected=[(u16::from(rgba[0])*m/255)as u8,(u16::from(rgba[1])*m/255)as u8,(u16::from(rgba[2])*m/255)as u8,255];assert_eq!(packed_abgr(id*4+shade).unwrap().to_le_bytes(),expected);}}
        assert_eq!(packed_abgr(1*4+2),Ok(0xff38b27f));assert_eq!(packed_abgr(12*4),Ok(0xffb42d2d));
        for (packed,expected) in [(4,[89,125,39,255]),(5,[109,153,48,255]),(7,[67,94,29,255]),(44,[79,79,79,255]),(45,[96,96,96,255]),(46,[112,112,112,255]),(47,[59,59,59,255]),(48,[45,45,180,255]),(49,[55,55,220,255]),(51,[33,33,135,255]),(137,[111,74,42,255])]{assert_eq!(packed_abgr(packed).unwrap().to_le_bytes(),expected);}
        for id in [0,62,63]{for shade in 0..4{assert_eq!(packed_abgr(id*4+shade),Ok(0));}}
        for id in 0..64{if rgb(id).is_none(){for shade in 0..4{assert_eq!(packed_abgr(id*4+shade),Err(RgbaError::UnknownColor(id)));}}}
        println!("CARTOGRAPHY_RGBA_COLOR_OK base_ids=15 brightness_each=4 transparent=12 endian=2 factual_vectors=11 unknown_refused=184");
    }
    #[test]
    fn cartography_raster_rgba_exact_rows_and_refusal_atomic(){
        let mut maps=MapStore::default();let id=maps.create_empty_map_at(0,0,Dimension::Overworld).unwrap();let mut rgba=vec![77;RGBA_BYTES];
        for (x,z,packed) in [(0,0,6),(127,0,10),(0,1,50),(127,127,138)]{maps.update_color(id,Dimension::Overworld,x,z,packed).unwrap();}
        convert_map(&maps,id,&mut rgba).unwrap();for (x,z,expected) in [(0,0,[127,178,56,255]),(127,0,[247,233,163,255]),(0,1,[64,64,255,255]),(127,127,[129,86,49,255]),(1,1,[0;4])]{let i=(z*128+x)*4;assert_eq!(&rgba[i..i+4],&expected);}
        let before=rgba.clone();maps.update_color(id,Dimension::Overworld,127,127,3*4+2).unwrap();
        assert_eq!(convert_map(&maps,id,&mut rgba),Err(RgbaError::UnknownColor(3)));assert_eq!(rgba,before);
        assert_eq!(convert_map(&maps,id,&mut rgba[..9]),Err(RgbaError::WrongOutputSize));assert_eq!(rgba,before);
        assert_eq!(convert_map(&MapStore::default(),id,&mut rgba),Err(RgbaError::MissingMap));assert_eq!(rgba,before);
        maps.update_color(id,Dimension::Overworld,127,127,63*4+3).unwrap();convert_map(&MapStore::decode(&maps.encode()).unwrap(),id,&mut rgba).unwrap();assert_eq!(&rgba[RGBA_BYTES-4..],[0;4]);
        println!("CARTOGRAPHY_RGBA_RASTER_OK pixels=16384 rgba_bytes=65536 corners=4 unknown_atomic=1 wrong_size=1 missing_map=1 reopen=1");
    }
}
