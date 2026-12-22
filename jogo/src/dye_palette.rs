//! Paleta compartilhada de corantes e lã; referências Java resolvidas uma vez.
use crate::{block::{BlockId,WOOL},item::{ItemId,ITEM_WOOL},texture};

pub const DYE_FIRST: u16=689;
pub const COLORED_WOOL_ITEM_FIRST:u16=705;
pub const COLORED_WOOL_BLOCK_FIRST:u16=598;
pub const DANDELION_BLOCK:BlockId=BlockId(613);
pub const DANDELION_ITEM:ItemId=ItemId(720);
pub const COCOA_BEANS_ITEM:ItemId=ItemId(721);

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
#[repr(u8)]
pub enum DyeColor {White,Orange,Magenta,LightBlue,Yellow,Lime,Pink,Gray,LightGray,Cyan,Purple,Blue,Brown,Green,Red,Black}

#[derive(Clone,Copy)]
pub struct DyeArt {
    pub block_id:&'static str,
    pub dye_id:&'static str,
    pub wool_name:&'static str,
    pub dye_name:&'static str,
    pub rgb:[u8;3],
}

const PALETTE:[DyeArt;16]=[
    DyeArt{block_id:"white_wool",dye_id:"white_dye",wool_name:"la",dye_name:"corante branco",rgb:[249,255,254]},
    DyeArt{block_id:"orange_wool",dye_id:"orange_dye",wool_name:"la laranja",dye_name:"corante laranja",rgb:[249,128,29]},
    DyeArt{block_id:"magenta_wool",dye_id:"magenta_dye",wool_name:"la magenta",dye_name:"corante magenta",rgb:[199,78,189]},
    DyeArt{block_id:"light_blue_wool",dye_id:"light_blue_dye",wool_name:"la azul-clara",dye_name:"corante azul-claro",rgb:[58,179,218]},
    DyeArt{block_id:"yellow_wool",dye_id:"yellow_dye",wool_name:"la amarela",dye_name:"corante amarelo",rgb:[254,216,61]},
    DyeArt{block_id:"lime_wool",dye_id:"lime_dye",wool_name:"la verde-limao",dye_name:"corante verde-limao",rgb:[128,199,31]},
    DyeArt{block_id:"pink_wool",dye_id:"pink_dye",wool_name:"la rosa",dye_name:"corante rosa",rgb:[243,139,170]},
    DyeArt{block_id:"gray_wool",dye_id:"gray_dye",wool_name:"la cinza",dye_name:"corante cinza",rgb:[71,79,82]},
    DyeArt{block_id:"light_gray_wool",dye_id:"light_gray_dye",wool_name:"la cinza-clara",dye_name:"corante cinza-claro",rgb:[157,157,151]},
    DyeArt{block_id:"cyan_wool",dye_id:"cyan_dye",wool_name:"la ciano",dye_name:"corante ciano",rgb:[22,156,156]},
    DyeArt{block_id:"purple_wool",dye_id:"purple_dye",wool_name:"la roxa",dye_name:"corante roxo",rgb:[137,50,184]},
    DyeArt{block_id:"blue_wool",dye_id:"blue_dye",wool_name:"la azul",dye_name:"corante azul",rgb:[60,68,170]},
    DyeArt{block_id:"brown_wool",dye_id:"brown_dye",wool_name:"la marrom",dye_name:"corante marrom",rgb:[131,84,50]},
    DyeArt{block_id:"green_wool",dye_id:"green_dye",wool_name:"la verde",dye_name:"corante verde",rgb:[94,124,22]},
    DyeArt{block_id:"red_wool",dye_id:"red_dye",wool_name:"la vermelha",dye_name:"corante vermelho",rgb:[176,46,38]},
    DyeArt{block_id:"black_wool",dye_id:"black_dye",wool_name:"la preta",dye_name:"corante preto",rgb:[29,29,33]},
];
impl DyeColor {
    pub const ALL:[Self;16]=[Self::White,Self::Orange,Self::Magenta,Self::LightBlue,Self::Yellow,Self::Lime,Self::Pink,Self::Gray,Self::LightGray,Self::Cyan,Self::Purple,Self::Blue,Self::Brown,Self::Green,Self::Red,Self::Black];
    pub fn art(self)->DyeArt {PALETTE[self as usize]}
    pub fn rgb(self)->[f32;3] {self.art().rgb.map(|v|f32::from(v)/255.)}
    pub const fn dye(self)->ItemId {ItemId(DYE_FIRST+self as u16)}
    pub const fn wool(self)->ItemId {if matches!(self,Self::White){ITEM_WOOL}else{ItemId(COLORED_WOOL_ITEM_FIRST+self as u16-1)}}
    pub const fn block(self)->BlockId {if matches!(self,Self::White){WOOL}else{BlockId(COLORED_WOOL_BLOCK_FIRST+self as u16-1)}}
    pub const fn tile(self)->u16 {if matches!(self,Self::White){texture::TILE_WOOL}else{texture::TILE_COLORED_WOOL_FIRST+self as u16-1}}
    pub fn from_block(id:BlockId)->Option<Self> {
        if id==WOOL {return Some(Self::White);}
        id.0.checked_sub(COLORED_WOOL_BLOCK_FIRST).and_then(|n|Self::ALL.get(n as usize+1)).copied()
    }
    pub fn from_wool(item:ItemId)->Option<Self> {
        if item==ITEM_WOOL {return Some(Self::White);}
        item.0.checked_sub(COLORED_WOOL_ITEM_FIRST).and_then(|n|Self::ALL.get(n as usize+1)).copied()
    }
}
