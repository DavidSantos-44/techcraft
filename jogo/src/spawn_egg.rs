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
#[cfg(feature="qa-spawn-egg-mooshroom")] pub(crate) const MOOSHROOM:ItemId=ItemId(FIRST+5);
#[cfg(feature="qa-spawn-egg-polar-bear")] pub(crate) const POLAR_BEAR:ItemId=ItemId(FIRST+6);
#[cfg(feature="qa-spawn-egg-goat-native")] pub(crate) const GOAT:ItemId=ItemId(FIRST+7);
#[cfg(feature="qa-parrot-egg-native")] pub(crate) const PARROT:ItemId=ItemId(FIRST+8);
#[cfg(feature="qa-ocelot-egg-native")] pub(crate) const OCELOT:ItemId=ItemId(FIRST+9);
#[cfg(feature="qa-creeper-egg-direct")] pub(crate) const CREEPER:ItemId=ItemId(FIRST+10);
// Subsequence of the exact Java 1.21.1 SPAWN_EGGS creative display order.
// Only these actual native farm carriers are in this selected slice.
pub(crate) const EGGS:[Egg;5+cfg!(feature="qa-spawn-egg-mooshroom") as usize+cfg!(feature="qa-spawn-egg-polar-bear") as usize+cfg!(feature="qa-spawn-egg-goat-native") as usize+cfg!(feature="qa-parrot-egg-native") as usize+cfg!(feature="qa-ocelot-egg-native") as usize+cfg!(feature="qa-creeper-egg-direct") as usize]=[
    Egg{item:CHICKEN,kind:MobKind::Chicken,name:"ovo gerador de galinha",key:"item.minecraft.chicken_spawn_egg",rgb:[10592673,16711680]},
    Egg{item:COW,kind:MobKind::Cow,name:"ovo gerador de vaca",key:"item.minecraft.cow_spawn_egg",rgb:[4470310,10592673]},
    #[cfg(feature="qa-creeper-egg-direct")]
    Egg{item:CREEPER,kind:MobKind::Creeper,name:"ovo gerador de creeper",key:"item.minecraft.creeper_spawn_egg",rgb:[10592673,894731]},
    #[cfg(feature="qa-spawn-egg-goat-native")]
    Egg{item:GOAT,kind:MobKind::Goat,name:"ovo gerador de cabra",key:"item.minecraft.goat_spawn_egg",rgb:[10851452,5589310]},
    #[cfg(feature="qa-spawn-egg-mooshroom")]
    Egg{item:MOOSHROOM,kind:MobKind::MooshroomRed,name:"ovo gerador de coguvaca",key:"item.minecraft.mooshroom_spawn_egg",rgb:[10489616,12040119]},
    #[cfg(feature="qa-ocelot-egg-native")]
    Egg{item:OCELOT,kind:MobKind::Ocelot,name:"ovo gerador de jaguatirica",key:"item.minecraft.ocelot_spawn_egg",rgb:[15720061,5653556]},
    #[cfg(feature="qa-parrot-egg-native")]
    Egg{item:PARROT,kind:MobKind::Parrot,name:"ovo gerador de papagaio",key:"item.minecraft.parrot_spawn_egg",rgb:[894731,16711680]},
    Egg{item:PIG,kind:MobKind::Pig,name:"ovo gerador de porco",key:"item.minecraft.pig_spawn_egg",rgb:[15771042,14377823]},
    #[cfg(feature="qa-spawn-egg-polar-bear")]
    Egg{item:POLAR_BEAR,kind:MobKind::PolarBear,name:"ovo gerador de urso polar",key:"item.minecraft.polar_bear_spawn_egg",rgb:[15658718,14014157]},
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
    EGGS.iter().copied().find(|e|e.item==id)
}
#[cfg(test)]
#[test]
fn spawn_egg_catalog_exact_source_subset_and_native_registry(){
    use crate::{item::ItemRegistry,hud::{CreativeTab,CreativeOffer,creative_tab_offers}};
    let reg=ItemRegistry::new();
    let mut kinds=vec![MobKind::Chicken,MobKind::Cow,MobKind::Pig,MobKind::Rabbit,MobKind::Sheep];
    #[cfg(feature="qa-spawn-egg-mooshroom")] kinds.insert(2,MobKind::MooshroomRed);
    #[cfg(feature="qa-spawn-egg-polar-bear")] {let i=kinds.iter().position(|k|*k==MobKind::Rabbit).unwrap();kinds.insert(i,MobKind::PolarBear);}
    #[cfg(feature="qa-spawn-egg-goat-native")] kinds.insert(2,MobKind::Goat);
    #[cfg(feature="qa-parrot-egg-native")] {let i=kinds.iter().position(|k|*k==MobKind::Pig).unwrap();kinds.insert(i,MobKind::Parrot);}
    #[cfg(feature="qa-ocelot-egg-native")] {let i=kinds.iter().position(|k|*k==MobKind::Parrot||*k==MobKind::Pig).unwrap();kinds.insert(i,MobKind::Ocelot);}
    #[cfg(feature="qa-creeper-egg-direct")] {
        kinds.insert(2,MobKind::Creeper);
        let e=by_item(CREEPER).unwrap();assert_eq!(e.item,ItemId(5010));assert_eq!(e.rgb,[10592673,894731]);
    }
    assert_eq!(EGGS.map(|e|e.kind).as_slice(),kinds.as_slice());
    let pig=by_item(PIG).unwrap();assert_eq!(pig.color(0),[240,165,162]);assert_eq!(pig.color(1),[219,99,95]);
    for e in EGGS{let d=reg.get(e.item).unwrap();assert_eq!(d.max_stack,64);assert!(d.places.is_none()&&d.food.is_none());
        assert_eq!(by_item(e.item),Some(e));assert_eq!(crate::vanilla_data::vanilla_keys_for(e.name),Some(&[e.key][..]));
        assert_eq!(reg.ids().filter(|id|*id==e.item).count(),1);}
    let expected:Vec<_>=catalog().map(|e|CreativeOffer::Item(e.item)).collect();
    assert_eq!(creative_tab_offers(&reg,CreativeTab::SpawnEggs,"",&str::trim),expected);
    assert_eq!(CreativeTab::SpawnEggs.icon(),PIG);assert_eq!(CreativeTab::SpawnEggs.position(),(1,4));
    for tab in [CreativeTab::Ingredients,CreativeTab::Food,CreativeTab::Combat,CreativeTab::Natural]{
        assert!(creative_tab_offers(&reg,tab,"",&str::trim).into_iter().all(|x|!expected.contains(&x)));}
    #[cfg(feature="qa-skeleton-egg-app")] {
        let horse=catalog_by_item(SKELETON_HORSE).unwrap();assert!(matches!(horse.carrier,Carrier::Equine(crate::equine_cargo::Species::Skeleton)));assert!(by_item(SKELETON_HORSE).is_none());assert_eq!(reg.ids().filter(|id|*id==SKELETON_HORSE).count(),1);assert!(reg.get(SKELETON_HORSE).is_some_and(|d|d.max_stack==64&&d.places.is_none()));
    }
    let all=creative_tab_offers(&reg,CreativeTab::Search,"ovo gerador",&str::trim);assert_eq!(all,expected);
    println!("SPAWN_EGG_CATALOG_OK source_order={} distinct_ids={} stack64={} tab=1 search={}",EGGS.len(),EGGS.len(),EGGS.len(),EGGS.len());
}

#[path="spawn_egg_source_catalog.rs"] pub(crate) mod source_catalog;

#[cfg(feature="qa-skeleton-egg-app")]
pub(crate) const SKELETON_HORSE:ItemId=ItemId(FIRST+11);
/// Presentation/registry type; existing Egg remains the Mob-only
/// gameplay route for cages, farm transactions and dispensers.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Carrier{Mob(MobKind),#[cfg(feature="qa-skeleton-egg-app")] Equine(crate::equine_cargo::Species)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct CatalogEgg{pub item:ItemId,pub name:&'static str,pub key:&'static str,pub rgb:[u32;2],pub carrier:Carrier}
impl From<Egg> for CatalogEgg{fn from(e:Egg)->Self{Self{item:e.item,name:e.name,key:e.key,rgb:e.rgb,carrier:Carrier::Mob(e.kind)}}}
#[cfg(feature="qa-skeleton-egg-app")]
const HORSE_EGG:CatalogEgg=CatalogEgg{item:SKELETON_HORSE,name:"ovo gerador de cavalo-esqueleto",key:"item.minecraft.skeleton_horse_spawn_egg",rgb:[6842447,15066584],carrier:Carrier::Equine(crate::equine_cargo::Species::Skeleton)};
impl CatalogEgg{
    pub(crate) fn color(self,index:usize)->[u8;3]{let rgb=self.rgb[index];[(rgb>>16)as u8,(rgb>>8)as u8,rgb as u8]}
    pub(crate) fn primary(self)->[f32;3]{self.color(0).map(|v|f32::from(v)/255.)}
    pub(crate) fn accent(self)->[f32;4]{let [r,g,b]=self.color(1).map(|v|f32::from(v)/255.);[r,g,b,1.]}
    pub(crate) fn definition(self)->ItemDef{ItemDef{id:self.item,name:self.name,max_stack:64,places:None,tool:None,armor:None,food:None,color:self.primary(),tile:crate::texture::TILE_WOOL}}
}
pub(crate) fn catalog()->impl Iterator<Item=CatalogEgg>{
    let mob=EGGS.into_iter().map(CatalogEgg::from);
    #[cfg(feature="qa-skeleton-egg-app")] let mob=mob.chain(std::iter::once(HORSE_EGG));
    mob
}
pub(crate) fn catalog_by_item(id:ItemId)->Option<CatalogEgg>{
    #[cfg(feature="qa-skeleton-egg-app")] if id==SKELETON_HORSE{return Some(HORSE_EGG)}
    by_item(id).map(CatalogEgg::from)
}
