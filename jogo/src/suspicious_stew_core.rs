//! Headless recipe planning for the verified Java 1.21.1 flower effects.
//! No item registration, CraftingGrid mutation, save, assets or effect delivery.

use crate::{crafting::CraftingGrid,item::{ItemId,ItemRegistry,ITEM_BOWL,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM,ITEM_FLOWER}};

/// Only identities in the official item small_flowers tag of the audited version.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Flower {
    Dandelion, Poppy, BlueOrchid, Allium, AzureBluet, RedTulip,
    OrangeTulip, WhiteTulip, PinkTulip, OxeyeDaisy, Cornflower,
    LilyOfTheValley, WitherRose, Torchflower,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum StewEffect { Saturation,NightVision,FireResistance,Blindness,Weakness,Regeneration,Leaping,Poison,Wither }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StewSpec { pub kind:StewEffect,pub ticks:u16 }
impl Flower {
    pub const ALL:[Self;14]=[
        Self::Dandelion,Self::Poppy,Self::BlueOrchid,Self::Allium,Self::AzureBluet,
        Self::RedTulip,Self::OrangeTulip,Self::WhiteTulip,Self::PinkTulip,Self::OxeyeDaisy,
        Self::Cornflower,Self::LilyOfTheValley,Self::WitherRose,Self::Torchflower
    ];
    pub fn spec(self)->StewSpec{
        use StewEffect as E;
        let (kind,ticks)=match self {
            Self::Dandelion|Self::BlueOrchid=>(E::Saturation,7),
            Self::Poppy|Self::Torchflower=>(E::NightVision,100),
            Self::Allium=>(E::FireResistance,80),
            Self::AzureBluet=>(E::Blindness,160),
            Self::RedTulip|Self::OrangeTulip|Self::WhiteTulip|Self::PinkTulip=>(E::Weakness,180),
            Self::OxeyeDaisy=>(E::Regeneration,160),
            Self::Cornflower=>(E::Leaping,120),
            Self::LilyOfTheValley=>(E::Poison,240),
            Self::WitherRose=>(E::Wither,160),
        };
        StewSpec{kind,ticks}
    }
    /// Only the two already represented Java flower identities. Do not infer
    /// a flower from texture, generic color or a similar item.
    pub fn from_registered_item(id:ItemId)->Option<Self>{
        match id{ITEM_FLOWER=>Some(Self::Poppy),crate::dye_palette::DANDELION_ITEM=>Some(Self::Dandelion),_=>None}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Input { Bowl,BrownMushroom,RedMushroom,Flower(Flower),Other }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Plan {
    /// Pure result metadata; not an ItemStack. A future explicit component
    /// codec must prove every carrier before this may enter a real save.
    pub spec:StewSpec,
    pub debit:[usize;4],
}
/// Validate four occupied cells, one each of the two distinct mushrooms,
/// bowl and a specific eligible flower. Permutation-independent, no writes.
pub fn plan_cells(cells:&[Option<Input>])->Option<Plan>{
    if !matches!(cells.len(),4|9){return None;}
    let mut slots=[None;4];let mut flower=None;
    for (index,cell) in cells.iter().enumerate(){
        let Some(cell)=cell else{continue;};
        let kind=match cell {
            Input::Bowl=>0,Input::BrownMushroom=>1,Input::RedMushroom=>2,
            Input::Flower(f)=>{flower=Some(*f);3},Input::Other=>return None,
        };
        if slots[kind].replace(index).is_some(){return None;}
    }
    Some(Plan{spec:flower?.spec(),debit:[slots[0]?,slots[1]?,slots[2]?,slots[3]?]})
}
/// Adapter for the real current crafting grid; refuses unrepresented flowers,
/// invalid counts, malformed dimensions and unsupported carrier metadata.
pub fn plan_current_grid(grid:&CraftingGrid,registry:&ItemRegistry)->Option<Plan>{
    if !matches!((grid.width,grid.height),(2,2)|(3,3))||grid.cells.len()!=grid.width*grid.height{return None;}
    let mut cells=[None;9];
    for (index,stack) in grid.cells.iter().enumerate(){
        let Some(s)=stack else{continue;};
        let def=registry.get(s.item)?;
        if !(1..=def.max_stack).contains(&s.count)||s.durability.is_some()||!s.enchants.is_empty()
            ||s.shulker_box.is_some()||s.hive_payload.is_some()||s.fish_bucket_health.is_some(){return None;}
        cells[index]=Some(match s.item {
            ITEM_BOWL=>Input::Bowl,ITEM_BROWN_MUSHROOM=>Input::BrownMushroom,ITEM_RED_MUSHROOM=>Input::RedMushroom,
            id=>Input::Flower(Flower::from_registered_item(id)?)
        });
    }
    plan_cells(&cells[..grid.cells.len()])
}
