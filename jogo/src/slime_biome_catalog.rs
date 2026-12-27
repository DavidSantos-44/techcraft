//! Local Java 1.21.1 biome monster weights. Preserve even repeated entity
//! rows and unsupported entity IDs; deleting them biases the slime roll.
//! This is metadata admission and a weighted selector, not a spawner.
use crate::vanilla_data::{parse_json,Json};
use std::collections::{BTreeMap,BTreeSet};
pub const PREFIX:&str="data/minecraft/worldgen/biome/";
pub const VERSION:&str="version.json";
pub const MAX_BYTES:usize=512*1024;
pub const MAX_BIOMES:usize=256;
const MAX_ROWS:usize=128;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Entry{pub id:String,pub weight:u32,pub min:u8,pub max:u8}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Biome{rows:Vec<Entry>,total:u32,costed:BTreeSet<String>}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Catalog{biomes:BTreeMap<String,Biome>}
fn unique<'a>(j:&'a Json,key:&str)->Option<&'a Json>{
    let mut hits=j.as_obj()?.iter().filter(|(k,_)|k==key);let (_,v)=hits.next()?;
    if hits.next().is_some(){return None;}Some(v)
}
fn bare(s:&str)->bool{!s.is_empty()&&s.len()<=96&&s.bytes().all(|v|v.is_ascii_lowercase()||v.is_ascii_digit()||v==b'_')}
fn entity_id(s:&str)->Option<String>{let n=s.strip_prefix("minecraft:")?;bare(n).then(||n.to_string())}
fn integer(r:&Json,key:&str,max:u32)->Option<u32>{
    let v=unique(r,key)?.as_f64()?;if !v.is_finite()||v.fract()!=0.||v<1.||v>f64::from(max){return None;}Some(v as u32)
}
fn parse_rows(list:&[Json])->Result<(Vec<Entry>,u32),String>{
    if list.len()>MAX_ROWS{return Err("oversize monster list".into());}
    let mut rows=Vec::with_capacity(list.len());let mut total=0u32;
    for source in list{
        let id=unique(source,"type").and_then(Json::as_str).and_then(entity_id).ok_or("unsupported entity identifier")?;
        let weight=integer(source,"weight",1_000_000).ok_or("invalid weight")?;
        let min=integer(source,"minCount",64).ok_or("invalid minimum")? as u8;
        let max=integer(source,"maxCount",64).ok_or("invalid maximum")? as u8;
        if min>max{return Err("inverted group".into());}
        total=total.checked_add(weight).filter(|&w|w<=i32::MAX as u32).ok_or("weight overflow")?;
        rows.push(Entry{id,weight,min,max});
    }
    Ok((rows,total))
}
impl Biome{
    fn parse_for(bytes:&[u8],category:&'static str)->Result<Self,String>{
        if bytes.len()>MAX_BYTES{return Err("oversize biome".into());}
        let root=parse_json(bytes)?;
        let spawners=unique(&root,"spawners").ok_or("spawners missing/duplicate")?;
        let list=unique(spawners,category).and_then(Json::as_arr).ok_or("selected category list absent")?;
        let (rows,total)=parse_rows(list)?;
        // Java mob spawn costs are separate from weights; mark costed
        // types to prevent a later scheduler from silently ignoring them.
        let mut costed=BTreeSet::new();
        let costs=unique(&root,"spawn_costs").and_then(Json::as_obj).ok_or("spawn costs absent/duplicate")?;
        if costs.len()>MAX_ROWS{return Err("oversize costs".into());}
        for(k,v)in costs{
            let id=entity_id(k).ok_or("invalid cost entity")?;
            for key in ["charge","energy_budget"]{
                let n=unique(v,key).and_then(Json::as_f64).ok_or("invalid spawn cost")?;
                if !n.is_finite()||n<0.{return Err("invalid spawn cost".into());}
            }
            if !costed.insert(id){return Err("duplicate cost entry".into());}
        }
        Ok(Self{rows,total,costed})
    }
    pub fn rows(&self)->&[Entry]{&self.rows}
    pub fn total_weight(&self)->u32{self.total}
    pub fn has_cost(&self,id:&str)->bool{self.costed.contains(id)}
    /// Integer draw in [0,total). Never reroll unsupported entity.
    pub fn choose(&self,mut draw:u32)->Option<(usize,&Entry)>{
        if draw>=self.total{return None;}
        for(i,row)in self.rows.iter().enumerate(){
            if draw<row.weight{return Some((i,row));}draw-=row.weight;
        }None
    }
}
impl Catalog{
    pub fn bake(version:&[u8],entries:impl IntoIterator<Item=(String,Vec<u8>)>)->Result<Self,String>{Self::bake_for(version,entries,"monster")}
    fn bake_for(version:&[u8],entries:impl IntoIterator<Item=(String,Vec<u8>)>,category:&'static str)->Result<Self,String>{
        if version.len()>MAX_BYTES{return Err("oversize version".into());}
        let version=parse_json(version)?;
        if unique(&version,"id").and_then(Json::as_str)!=Some("1.21.1"){return Err("Java 1.21.1 required".into());}
        let mut biomes=BTreeMap::new();
        for(path,bytes)in entries{
            let name=path.strip_prefix(PREFIX).and_then(|p|p.strip_suffix(".json")).filter(|s|bare(s)).ok_or("invalid biome metadata path")?;
            if biomes.len()>=MAX_BIOMES||biomes.contains_key(name){return Err("duplicate/oversize biome catalog".into());}
            biomes.insert(name.to_owned(),Biome::parse_for(&bytes,category)?);
        }
        if biomes.is_empty(){return Err("empty local biome catalog".into());}
        Ok(Self{biomes})
    }
    pub fn biome(&self,key:&str)->Option<&Biome>{self.biomes.get(key)}
    pub fn count(&self)->usize{self.biomes.len()}
    #[cfg(feature="qa-creeper-scheduler-native")]
    pub(crate) fn has_uncosted_creeper(&self)->bool{
        self.biomes.values().any(|b|!b.has_cost("creeper")&&b.rows().iter().any(|r|r.id=="creeper"))
    }
}
/// Creature rows are a distinct type: a monster catalogue cannot be
/// accidentally supplied to the native creature group selector.
#[cfg(feature="qa-native-creature-catalog")]
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct CreatureCatalog(Catalog);
#[cfg(feature="qa-native-creature-catalog")]
impl CreatureCatalog{
    pub(crate) fn bake(version:&[u8],entries:impl IntoIterator<Item=(String,Vec<u8>)>)->Result<Self,String>{
        Catalog::bake_for(version,entries,"creature").map(Self)
    }
    pub(crate) fn biome(&self,key:&str)->Option<&Biome>{self.0.biome(key)}
    pub(crate) fn count(&self)->usize{self.0.count()}
}
#[cfg(all(test,feature="qa-native-creature-catalog"))]
#[test]
fn native_creature_catalog_separates_categories_and_preserves_duplicate_rows(){
    const V:&[u8]=br#"{"id":"1.21.1"}"#;
    // Authored fixture weights, not an embedded Java biome definition.
    let bytes=br#"{"spawners":{"monster":[{"type":"minecraft:creeper","weight":9,"minCount":4,"maxCount":4}],"creature":[{"type":"minecraft:mooshroom","weight":2,"minCount":4,"maxCount":8},{"type":"minecraft:qa_unknown","weight":3,"minCount":1,"maxCount":1},{"type":"minecraft:mooshroom","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{"minecraft:qa_unknown":{"charge":1,"energy_budget":2}}}"#;
    let path=format!("{PREFIX}mushroom_fields.json");
    let a=Catalog::bake(V,[(path.clone(),bytes.to_vec())]).unwrap();
    let b=CreatureCatalog::bake(V,[(path.clone(),bytes.to_vec())]).unwrap();
    assert_eq!(a.biome("mushroom_fields").unwrap().total_weight(),9);
    let b=b.biome("mushroom_fields").unwrap();assert_eq!(b.total_weight(),6);assert_eq!(b.rows().len(),3);
    assert_eq!(b.choose(0).unwrap().0,0);assert_eq!(b.choose(1).unwrap().1.min,4);assert_eq!(b.choose(2).unwrap().0,1);assert_eq!(b.choose(5).unwrap().0,2);assert!(b.choose(6).is_none());
    assert!(b.has_cost("qa_unknown"));assert!(!b.has_cost("mooshroom"));
    let bad=br#"{"spawners":{"creature":[],"creature":[]},"spawn_costs":{}}"#;
    assert!(CreatureCatalog::bake(V,[(path.clone(),bad.to_vec())]).is_err());
    assert!(CreatureCatalog::bake(br#"{"id":"1.21.8"}"#,[(path.clone(),bytes.to_vec())]).is_err());
    assert!(CreatureCatalog::bake(V,[(path.clone(),br#"{"spawners":{"monster":[]},"spawn_costs":{}}"#.to_vec())]).is_err());
    println!("NATIVE_CREATURE_CATALOG_OK separate_categories=1 source_version=1 duplicate_rows=1 cost=1 no_monster_fallback=1");
}
#[test]
fn slime_biome_catalog_preserves_duplicate_ids_exact_boundaries_and_unknowns(){
    const V:&[u8]=br#"{"id":"1.21.1"}"#;
    // Deliberately artificial weights/IDs. Do not embed Mojang tables.
    let r=br#"{"spawners":{"monster":[{"type":"minecraft:slime","weight":7,"minCount":2,"maxCount":3},{"type":"minecraft:qa_unimplemented","weight":9,"minCount":1,"maxCount":1},{"type":"minecraft:slime","weight":2,"minCount":1,"maxCount":1}]},"spawn_costs":{"minecraft:qa_unimplemented":{"charge":1.2,"energy_budget":0.7}}}"#;
    let empty=br#"{"spawners":{"monster":[]},"spawn_costs":{}}"#;
    let p=|bytes:&[u8]|(format!("{PREFIX}qa_fixture.json"),bytes.to_vec());
    let cat=Catalog::bake(V,[p(r),(format!("{PREFIX}qa_empty.json"),empty.to_vec())]).unwrap();
    let b=cat.biome("qa_fixture").unwrap();assert_eq!(b.total_weight(),18);assert_eq!(b.rows().len(),3);
    let counts=(0..18).fold([0;3],|mut a,d|{a[b.choose(d).unwrap().0]+=1;a});
    assert_eq!(counts,[7,9,2]);assert_eq!(b.choose(7).unwrap().1.id,"qa_unimplemented");assert!(b.has_cost("qa_unimplemented"));
    assert_eq!(b.choose(16).unwrap().1.min,1);assert_eq!(b.choose(0).unwrap().1.max,3);
    assert!(b.choose(18).is_none());assert!(cat.biome("qa_empty").unwrap().choose(0).is_none());assert!(cat.biome("missing").is_none());
    assert!(Catalog::bake(br#"{"id":"1.21.8"}"#,[p(r)]).is_err());
    assert!(Catalog::bake(V,[p(r),p(r)]).is_err());
    for (a,b) in [("\"weight\":7","\"weight\":0"),("\"weight\":7","\"weight\":1.5"),
        ("\"minCount\":2","\"minCount\":5"),("\"weight\":7","\"weight\":7,\"weight\":8"),
        ("\"charge\":1.2","\"charge\":-1.")]{let s=std::str::from_utf8(r).unwrap().replace(a,b);assert!(Catalog::bake(V,[p(s.as_bytes())]).is_err());}
    println!("SLIME_BIOME_CATALOG_OK duplicate_ids=2 intervals=7,9,2 unsupported_preserved=1 costed=1 empty=1 invalid=7");
}

/// Exact local monster-list metadata for Java 1.21.1 structure overrides.
/// Distinguish full structure from piece bounds; an empty override is
/// intentionally empty, not fallback to the surrounding biome.
#[cfg(feature="qa-slime-structure-catalog")]
pub mod structure{
    use super::*;
    pub const PREFIX:&str="data/minecraft/worldgen/structure/";
    pub const KEYS:[&str;6]=["pillager_outpost","swamp_hut","monument","trial_chambers","ancient_city","fortress"];
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub enum BoxKind{Full,Piece}
    #[derive(Clone,Debug,PartialEq,Eq)]
    pub struct Override{pub bounds:BoxKind,table:Biome}
    impl Override{
        pub fn rows(&self)->&[Entry]{self.table.rows()}
        pub fn total_weight(&self)->u32{self.table.total_weight()}
        pub fn choose(&self,draw:u32)->Option<(usize,&Entry)>{self.table.choose(draw)}
        fn parse(bytes:&[u8])->Result<Self,String>{
            if bytes.len()>MAX_BYTES{return Err("oversize structure metadata".into());}
            let root=parse_json(bytes)?;
            let overrides=unique(&root,"spawn_overrides").ok_or("spawn_overrides absent/duplicate")?;
            let monster=unique(overrides,"monster").ok_or("monster override absent/duplicate")?;
            let bounds=match unique(monster,"bounding_box").and_then(Json::as_str){
                Some("full")=>BoxKind::Full,Some("piece")=>BoxKind::Piece,_=>return Err("unknown structure bounds".into())
            };
            let source=unique(monster,"spawns").and_then(Json::as_arr).ok_or("structure spawns absent/duplicate")?;
            let (rows,total)=parse_rows(source)?;
            // Costs remain properties of the actual biome and are NOT
            // decided by this structure list. It has no admission API.
            Ok(Self{bounds,table:Biome{rows,total,costed:BTreeSet::new()}})
        }
    }
    #[derive(Clone,Debug,PartialEq,Eq)]
    pub struct StructureCatalog{rows:BTreeMap<String,Override>}
    pub fn selected_path(path:&str)->bool{
        path.strip_prefix(PREFIX).and_then(|s|s.strip_suffix(".json")).is_some_and(|key|KEYS.contains(&key))
    }
    impl StructureCatalog{
        pub fn bake(version:&[u8],entries:impl IntoIterator<Item=(String,Vec<u8>)>)->Result<Self,String>{
            if version.len()>MAX_BYTES{return Err("oversize version".into());}
            let version=parse_json(version)?;
            if unique(&version,"id").and_then(Json::as_str)!=Some("1.21.1"){return Err("Java 1.21.1 required".into());}
            let mut rows=BTreeMap::new();
            for(path,bytes)in entries{
                if !selected_path(&path){return Err("unselected structure metadata".into());}
                let name=path.strip_prefix(PREFIX).unwrap().strip_suffix(".json").unwrap();
                if rows.contains_key(name){return Err("duplicate structure metadata".into());}
                rows.insert(name.to_string(),Override::parse(&bytes)?);
            }
            Ok(Self{rows})
        }
        pub fn get(&self,key:&str)->Option<&Override>{self.rows.get(key)}
        pub fn count(&self)->usize{self.rows.len()}
    }
    #[test]
    fn slime_structure_catalog_exact_bounds_and_empty(){
        let v=br#"{"id":"1.21.1"}"#;
        // Authored artificial data only. No reference weight tables embedded.
        let full=br#"{"spawn_overrides":{"monster":{"bounding_box":"full","spawns":[{"type":"minecraft:qa_a","weight":3,"minCount":3,"maxCount":5},{"type":"minecraft:slime","weight":2,"minCount":1,"maxCount":2}]}}}"#;
        let piece=br#"{"spawn_overrides":{"monster":{"bounding_box":"piece","spawns":[]}}}"#;
        let item=|key:&str,b:&[u8]|(format!("{PREFIX}{key}.json"),b.to_vec());
        let c=StructureCatalog::bake(v,[item("pillager_outpost",full),item("trial_chambers",piece)]).unwrap();
        let a=c.get("pillager_outpost").unwrap();assert_eq!(a.bounds,BoxKind::Full);assert_eq!(a.total_weight(),5);
        assert_eq!(a.choose(0).unwrap().1.id,"qa_a");assert_eq!(a.choose(2).unwrap().1.max,5);
        assert_eq!(a.choose(3).unwrap().1.id,"slime");assert!(a.choose(5).is_none());
        let e=c.get("trial_chambers").unwrap();assert_eq!(e.bounds,BoxKind::Piece);assert!(e.rows().is_empty());assert!(e.choose(0).is_none());
        assert!(c.get("swamp_hut").is_none());assert!(StructureCatalog::bake(v,[item("pillager_outpost",full),item("pillager_outpost",full)]).is_err());
        for (a,b) in [("\"full\"","\"unknown\""),("\"weight\":3","\"weight\":0"),("\"spawns\":","\"missing\":"),("\"monster\":","\"creature\":")]{
            let bad=std::str::from_utf8(full).unwrap().replace(a,b);assert!(StructureCatalog::bake(v,[item("pillager_outpost",bad.as_bytes())]).is_err());
        }
        assert!(StructureCatalog::bake(v,[item("unknown_structure",full)]).is_err());
        assert!(StructureCatalog::bake(br#"{"id":"1.21.8"}"#,[item("pillager_outpost",full)]).is_err());
        println!("SLIME_STRUCTURE_CATALOG_OK full=1 piece=1 empty_distinct_missing=1 weighted=5 invalid=7 no_cost_claim=1");
    }
}
