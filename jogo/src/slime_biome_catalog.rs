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
impl Biome{
    fn parse(bytes:&[u8])->Result<Self,String>{
        if bytes.len()>MAX_BYTES{return Err("oversize biome".into());}
        let root=parse_json(bytes)?;
        let spawners=unique(&root,"spawners").ok_or("spawners missing/duplicate")?;
        let list=unique(spawners,"monster").and_then(Json::as_arr).ok_or("monster list absent")?;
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
    pub fn bake(version:&[u8],entries:impl IntoIterator<Item=(String,Vec<u8>)>)->Result<Self,String>{
        if version.len()>MAX_BYTES{return Err("oversize version".into());}
        let version=parse_json(version)?;
        if unique(&version,"id").and_then(Json::as_str)!=Some("1.21.1"){return Err("Java 1.21.1 required".into());}
        let mut biomes=BTreeMap::new();
        for(path,bytes)in entries{
            let name=path.strip_prefix(PREFIX).and_then(|p|p.strip_suffix(".json")).filter(|s|bare(s)).ok_or("invalid biome metadata path")?;
            if biomes.len()>=MAX_BIOMES||biomes.contains_key(name){return Err("duplicate/oversize biome catalog".into());}
            biomes.insert(name.to_owned(),Biome::parse(&bytes)?);
        }
        if biomes.is_empty(){return Err("empty local biome catalog".into());}
        Ok(Self{biomes})
    }
    pub fn biome(&self,key:&str)->Option<&Biome>{self.biomes.get(key)}
    pub fn count(&self)->usize{self.biomes.len()}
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
