//! First source-backed farm spawn-egg item catalog. Identifiers and tints
//! are engine-owned; local Java sprites are composed by texpack at load.
//! No foreign artwork is distributed. Source facts: run 52037582437.
use crate::{item::{ItemDef,ItemId},mobs::MobKind};
pub(crate) const FIRST:u16=5000;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Egg{
    pub item:ItemId,pub kind:MobKind,pub name:&'static str,pub key:&'static str,pub rgb:[u32;2],
}
pub(crate) const CHICKEN:ItemId=ItemId(FIRST);
pub(crate) const COW:ItemId=ItemId(FIRST+1);
pub(crate) const PIG:ItemId=ItemId(FIRST+2);
pub(crate) const RABBIT:ItemId=ItemId(FIRST+3);
pub(crate) const SHEEP:ItemId=ItemId(FIRST+4);
// Subsequence of the exact Java 1.21.1 SPAWN_EGGS creative display order.
// Only these actual native farm carriers are in this selected slice.
pub(crate) const EGGS:[Egg;5]=[
    Egg{item:CHICKEN,kind:MobKind::Chicken,name:"ovo gerador de galinha",key:"item.minecraft.chicken_spawn_egg",rgb:[10592673,16711680]},
    Egg{item:COW,kind:MobKind::Cow,name:"ovo gerador de vaca",key:"item.minecraft.cow_spawn_egg",rgb:[4470310,10592673]},
    Egg{item:PIG,kind:MobKind::Pig,name:"ovo gerador de porco",key:"item.minecraft.pig_spawn_egg",rgb:[15771042,14377823]},
    Egg{item:RABBIT,kind:MobKind::Rabbit,name:"ovo gerador de coelho",key:"item.minecraft.rabbit_spawn_egg",rgb:[10051392,7555121]},
    Egg{item:SHEEP,kind:MobKind::Sheep,name:"ovo gerador de ovelha",key:"item.minecraft.sheep_spawn_egg",rgb:[15198183,16758197]},
];
impl Egg{
    pub(crate) fn color(self,index:usize)->[u8;3]{
        let rgb=self.rgb[index];[(rgb>>16)as u8,(rgb>>8)as u8,rgb as u8]
    }
    pub(crate) fn primary(self)->[f32;3]{self.color(0).map(|v|f32::from(v)/255.)}
    pub(crate) fn accent(self)->[f32;4]{let [r,g,b]=self.color(1).map(|v|f32::from(v)/255.);[r,g,b,1.]}
    pub(crate) fn definition(self)->ItemDef{
        ItemDef{id:self.item,name:self.name,max_stack:64,places:None,tool:None,armor:None,food:None,color:self.primary(),tile:crate::texture::TILE_WOOL}
    }
}
pub(crate) fn by_item(id:ItemId)->Option<Egg>{
    let index=id.0.checked_sub(FIRST)? as usize;EGGS.get(index).copied().filter(|e|e.item==id)
}
#[cfg(test)]
#[test]
fn spawn_egg_catalog_exact_source_subset_and_native_registry(){
    use crate::{item::ItemRegistry,hud::{CreativeTab,CreativeOffer,creative_tab_offers}};
    let reg=ItemRegistry::new();
    assert_eq!(EGGS.map(|e|e.kind),[MobKind::Chicken,MobKind::Cow,MobKind::Pig,MobKind::Rabbit,MobKind::Sheep]);
    assert_eq!(EGGS[2].color(0),[240,165,162]);assert_eq!(EGGS[2].color(1),[219,99,95]);
    for e in EGGS{let d=reg.get(e.item).unwrap();assert_eq!(d.max_stack,64);assert!(d.places.is_none()&&d.food.is_none());
        assert_eq!(by_item(e.item),Some(e));assert_eq!(crate::vanilla_data::vanilla_keys_for(e.name),Some(&[e.key][..]));
        assert_eq!(reg.ids().filter(|id|*id==e.item).count(),1);}
    let expected=EGGS.map(|e|CreativeOffer::Item(e.item));
    assert_eq!(creative_tab_offers(&reg,CreativeTab::SpawnEggs,"",&str::trim),expected);
    assert_eq!(CreativeTab::SpawnEggs.icon(),PIG);assert_eq!(CreativeTab::SpawnEggs.position(),(1,4));
    for tab in [CreativeTab::Ingredients,CreativeTab::Food,CreativeTab::Combat,CreativeTab::Natural]{
        assert!(creative_tab_offers(&reg,tab,"",&str::trim).into_iter().all(|x|!expected.contains(&x)));}
    let all=creative_tab_offers(&reg,CreativeTab::Search,"ovo gerador",&str::trim);assert_eq!(all,expected);
    println!("SPAWN_EGG_CATALOG_OK source_order=5 distinct_ids=5 stack64=5 tab=1 search=5");
}
