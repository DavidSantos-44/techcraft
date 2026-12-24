//! Isolated semantic loom transactions, pending exact local banner catalog and
//! real banner/item carriers. No new block/item IDs or save schema.
use crate::{dye_palette::DyeColor,item::{ItemRegistry,ItemStack,persistable_stack}};
use std::{collections::{HashMap,HashSet},num::NonZeroU8};
pub const MAX_LAYERS:usize=6;
/// Opaque validated key from a future local 1.21.1 catalog. No hardcoded list.
#[derive(Debug,Clone,PartialEq,Eq,Hash)]
pub struct Key(String);
impl Key{
    pub fn from_local(value:&str)->Option<Self>{
        let path=value.strip_prefix("minecraft:")?;
        (!path.is_empty()&&path.len()<=128&&path.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'||b==b'/')
            &&path.split('/').all(|part|!part.is_empty())).then(||Self(value.to_owned()))
    }
    pub fn as_str(&self)->&str{&self.0}
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Layer{pub pattern:Key,pub color:DyeColor}
/// All non-pattern metadata is transported opaquely; this type is not an
/// ItemStack or a save carrier. No assumed vanilla stack maximum.
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Banner<M>{pub base:DyeColor,pub layers:Vec<Layer>,pub metadata:M}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct BannerStack<M>{pub banner:Banner<M>,pub count:NonZeroU8}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct PatternToken<M>{pub item:Key,pub metadata:M,pub count:NonZeroU8}
/// Caller must provide actual resolved catalog/tag contents; this constructor
/// validates shape, not provenance. Missing/unknown entries refuse.
#[derive(Debug)]
pub struct Catalog{known:HashSet<Key>,generic:Vec<Key>,special:HashMap<Key,Vec<Key>>}
impl Catalog {
    pub fn from_resolved_local(known:Vec<Key>,generic:Vec<Key>,special:Vec<(Key,Vec<Key>)>)->Option<Self>{
        let set:HashSet<_>=known.iter().cloned().collect();
        if set.len()!=known.len()||set.is_empty(){return None;}
        let valid=|v:&Vec<Key>|!v.is_empty()&&v.iter().all(|k|set.contains(k))&&v.iter().collect::<HashSet<_>>().len()==v.len();
        if !valid(&generic){return None;}
        let mut groups=HashMap::new();
        for (token,patterns) in special{if !valid(&patterns)||groups.insert(token,patterns).is_some(){return None;}}
        Some(Self{known:set,generic,special:groups})
    }
    fn allowed<M>(&self,token:Option<&PatternToken<M>>)->Option<&[Key]>{
        match token{None=>Some(&self.generic),Some(t)=>self.special.get(&t.item).map(Vec::as_slice)}
    }
    pub fn preview<B:Clone,P>(&self,input:&BannerStack<B>,dye:ItemStack,pattern:Option<&PatternToken<P>>,selected:&Key,items:&ItemRegistry)->Option<BannerStack<B>>{
        if input.banner.layers.len()>=MAX_LAYERS||input.banner.layers.iter().any(|layer|!self.known.contains(&layer.pattern))||!persistable_stack(dye,items){return None;}
        let color=DyeColor::from_dye(dye.item)?;
        if !self.allowed(pattern)?.contains(selected){return None;}
        let mut banner=input.banner.clone();banner.layers.push(Layer{pattern:selected.clone(),color});
        Some(BannerStack{banner,count:NonZeroU8::new(1).unwrap()})
    }
    /// Only after successful output admission does one banner and one dye
    /// leave their source stacks. Pattern token is immutable and preserved.
    /// Recompute preview: a stale selection cannot debit changed inputs.
    pub fn take<B:Clone+PartialEq,P>(&self,input:&mut Option<BannerStack<B>>,dye:&mut Option<ItemStack>,
        token:Option<&PatternToken<P>>,selected:&Key,expected:&BannerStack<B>,destination:&mut Option<BannerStack<B>>,items:&ItemRegistry)->bool{
        if destination.is_some(){return false;}
        let Some(banner)=input.as_ref()else{return false;};let Some(color)=*dye else{return false;};
        let Some(output)=self.preview(banner,color,token,selected,items)else{return false;};
        if &output!=expected{return false;}
        *input=NonZeroU8::new(banner.count.get()-1).map(|count|BannerStack{banner:banner.banner.clone(),count});
        *dye=if color.count==1{None}else{Some(ItemStack{count:color.count-1,..color})};
        *destination=Some(output);true
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::item::{ItemName,ITEM_STONE};
    fn key(s:&str)->Key{Key::from_local(s).unwrap()}
    fn fixture()->(Catalog,Key,Key,Key){
        // Synthetic identifiers, not assertions about original tag membership.
        let generic=key("minecraft:qa_generic");let special=key("minecraft:qa_special");let token=key("minecraft:qa_pattern_item");
        let c=Catalog::from_resolved_local(vec![generic.clone(),special.clone()],vec![generic.clone()],vec![(token.clone(),vec![special.clone()])]).unwrap();
        (c,generic,special,token)
    }
    fn banner()->BannerStack<[u8;4]>{BannerStack{banner:Banner{base:DyeColor::White,layers:vec![],metadata:[7,3,21,8]},count:NonZeroU8::new(2).unwrap()}}
    #[test]
    fn loom_java_six_layers_transaction(){
        let items=ItemRegistry::new();let(c,g,s,t)=fixture();let token=PatternToken{item:t,metadata:[9,7],count:NonZeroU8::new(1).unwrap()};let token_copy=token.clone();
        let initial=banner();let mut input=Some(initial.clone());let mut dye=Some(ItemStack{name:ItemName::new("QA tinta"),..ItemStack::new(&items,DyeColor::Blue.dye(),6)});let named=dye.unwrap();
        let mut out=None;let preview=c.preview(input.as_ref().unwrap(),dye.unwrap(),None::<&PatternToken<[u8;2]>>,&g,&items).unwrap();
        assert_eq!(input,Some(initial.clone()));assert_eq!(dye,Some(named));assert_eq!(preview.banner.layers.len(),1);
        assert!(c.take(&mut input,&mut dye,None::<&PatternToken<[u8;2]>>,&g,&preview,&mut out,&items));
        assert_eq!(input.as_ref().unwrap().banner,initial.banner);assert_eq!(input.as_ref().unwrap().count.get(),1);assert_eq!(dye,Some(ItemStack{count:5,..named}));
        let mut built=out.take();
        for layer in 2..=6{
            let pattern=if layer%2==0{&s}else{&g};let supplied=(layer%2==0).then_some(&token);
            let expected=c.preview(built.as_ref().unwrap(),dye.unwrap(),supplied,pattern,&items).unwrap();
            assert!(c.take(&mut built,&mut dye,supplied,pattern,&expected,&mut out,&items));assert!(built.is_none());built=out.take();
            assert_eq!(built.as_ref().unwrap().banner.layers.len(),layer);assert_eq!(built.as_ref().unwrap().banner.metadata,initial.banner.metadata);assert_eq!(built.as_ref().unwrap().banner.base,DyeColor::White);
        }
        assert_eq!(token,token_copy);assert!(dye.is_none());
        assert_eq!(built.as_ref().unwrap().banner.layers.iter().map(|l|l.pattern.as_str()).collect::<Vec<_>>(),[g.as_str(),s.as_str(),g.as_str(),s.as_str(),g.as_str(),s.as_str()]);
        let mut dye=Some(named);let old=built.clone();assert!(c.preview(built.as_ref().unwrap(),named,Some(&token),&s,&items).is_none());
        assert!(!c.take(&mut built,&mut dye,Some(&token),&s,old.as_ref().unwrap(),&mut out,&items));assert_eq!(built,old);assert_eq!(dye,Some(named));assert!(out.is_none());
        println!("LOOM_SEMANTIC_LAYERS_OK max=6 dye_spent=6 banner_spent=1 second_banner_preserved=1 token_unchanged=1 metadata_exact=1 seventh_refused=1 real_banner_ids=0");
    }
    #[test]
    fn loom_java_catalog_and_stale_refusals(){
        let items=ItemRegistry::new();let(c,g,s,t)=fixture();let token=PatternToken{item:t,metadata:(),count:NonZeroU8::new(1).unwrap()};let initial=banner();
        for color in DyeColor::ALL{
            let dye=ItemStack::new(&items,color.dye(),1);
            let out=c.preview(&initial,dye,None::<&PatternToken<()>>,&g,&items).unwrap();assert_eq!(out.banner.layers[0].color,color);
            assert!(c.preview(&initial,dye,None::<&PatternToken<()>>,&s,&items).is_none());assert!(c.preview(&initial,dye,Some(&token),&g,&items).is_none());
        }
        let red=ItemStack::new(&items,DyeColor::Red.dye(),1);let blue=ItemStack::new(&items,DyeColor::Blue.dye(),1);
        let expected=c.preview(&initial,red,None::<&PatternToken<()>>,&g,&items).unwrap();
        let mut input=Some(initial.clone());let mut dye=Some(blue);let mut out=None;
        assert!(!c.take(&mut input,&mut dye,None::<&PatternToken<()>>,&g,&expected,&mut out,&items));assert_eq!(input,Some(initial.clone()));assert_eq!(dye,Some(blue));assert!(out.is_none());
        let mut dye=Some(red);let mut out=Some(initial.clone());assert!(!c.take(&mut input,&mut dye,None::<&PatternToken<()>>,&g,&expected,&mut out,&items));assert_eq!(input,Some(initial.clone()));assert_eq!(dye,Some(red));assert_eq!(out,Some(initial.clone()));
        assert!(c.preview(&initial,ItemStack::new(&items,ITEM_STONE,1),None::<&PatternToken<()>>,&g,&items).is_none());
        assert!(Catalog::from_resolved_local(vec![g.clone()],vec![s.clone()],vec![]).is_none());assert!(Catalog::from_resolved_local(vec![g.clone()],vec![g.clone(),g.clone()],vec![]).is_none());
        for value in ["","other:foo","minecraft:../foo","minecraft:/a","minecraft:Upper","minecraft:a//b"]{assert!(Key::from_local(value).is_none());}
        println!("LOOM_CATALOG_CONSERVATION_OK dyes=16 special_without_token_refused=16 generic_with_special_refused=16 stale_preview_refused=1 full_output_refused=1 malformed_keys=6 missing_data_refused=2 local_catalog=0");
    }
}
