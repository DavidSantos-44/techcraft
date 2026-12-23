//! QA only: exact data from the player's unmodified Java 1.21.1 client.
//! No spawn calls, no entity construction, no fallback biome distribution.
use crate::{biome::Biome,block::is_water,cod::FishSpecies,dimension::Dimension,
    math::IVec3,vanilla_data::{Json,parse_json},world::World};
use std::{collections::{BTreeMap,BTreeSet},path::Path};
pub mod salmon_plan;
const PREFIX:&str="data/minecraft/worldgen/biome/";
const TAG:&str="data/minecraft/tags/worldgen/biome/allows_tropical_fish_spawns_at_any_height.json";
const REDUCED:&str="data/minecraft/tags/worldgen/biome/reduce_water_ambient_spawns.json";
const RIVER_TAG:&str="data/minecraft/tags/worldgen/biome/is_river.json";
pub const WATER_AMBIENT_CAP:u32=20;
pub const SPAWN_CHUNK_DIVISOR:u32=289;
pub const MIN_PLAYER_DISTANCE_SQ:f64=576.;
pub const MAX_PLAYER_DISTANCE_SQ:f64=4096.;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SpawnRow{pub species:FishSpecies,pub weight:u32,pub min:u8,pub max:u8}
#[derive(Debug)]
pub struct FishSpawnCatalog{
    biomes:BTreeMap<String,Vec<SpawnRow>>,any_height:BTreeSet<String>,reduced:BTreeSet<String>,
}
fn unique<'a>(node:&'a Json,key:&str)->Result<&'a Json,String>{
    let obj=node.as_obj().ok_or_else(||format!("{key}: esperado objeto"))?;
    let mut matches=obj.iter().filter(|(k,_)|k==key);
    let (_,val)=matches.next().ok_or_else(||format!("{key}: ausente"))?;
    if matches.next().is_some(){return Err(format!("{key}: duplicado"));}
    Ok(val)
}
fn integer(node:&Json,max:u32)->Result<u32,String>{
    let x=node.as_f64().ok_or("esperado número inteiro")?;
    if !x.is_finite()||x<0.||x>f64::from(max)||x.fract()!=0.{return Err("inteiro fora do intervalo".into());}
    Ok(x as u32)
}
fn species(id:&str)->Option<FishSpecies>{match id{
    "minecraft:cod"=>Some(FishSpecies::Cod),"minecraft:salmon"=>Some(FishSpecies::Salmon),
    "minecraft:pufferfish"=>Some(FishSpecies::Pufferfish),"minecraft:tropical_fish"=>Some(FishSpecies::Tropical),_=>None
}}
pub fn species_id(s:FishSpecies)->&'static str{match s{
    FishSpecies::Cod=>"minecraft:cod",FishSpecies::Salmon=>"minecraft:salmon",FishSpecies::Pufferfish=>"minecraft:pufferfish",FishSpecies::Tropical=>"minecraft:tropical_fish"
}}
fn parse_biome(bytes:&[u8])->Result<Vec<SpawnRow>,String>{
    let j=parse_json(bytes)?;
    let costs=unique(&j,"spawn_costs")?.as_obj().ok_or("spawn_costs não é objeto")?;
    // Java may have potential/charge rules; this subset refuses them,
    // never treats an unsupported energy budget as a free spawn.
    if costs.iter().any(|(k,_)|species(k).is_some()){return Err("custo de spawn de peixe exige cálculo de energia".into());}
    let list=unique(unique(&j,"spawners")?,"water_ambient")?.as_arr().ok_or("water_ambient não é array")?;
    if list.len()>4{return Err("grupo aquatic contém entradas inesperadas".into());}
    let mut rows=Vec::new();
    for r in list{
        let s=species(unique(r,"type")?.as_str().ok_or("type não é texto")?).ok_or("tipo aquatic não suportado")?;
        if rows.iter().any(|row:&SpawnRow|row.species==s){return Err("espécie duplicada".into());}
        let weight=integer(unique(r,"weight")?,i32::MAX as u32)?;
        let min=integer(unique(r,"minCount")?,8)? as u8;
        let max=integer(unique(r,"maxCount")?,8)? as u8;
        if weight==0||min==0||min>max{return Err("peso ou tamanho de grupo inválido".into());}
        rows.push(SpawnRow{species:s,weight,min,max});
    }
    let total: u64=rows.iter().map(|r|u64::from(r.weight)).sum();
    if total>i32::MAX as u64{return Err("peso total fora do intervalo Java".into());}
    Ok(rows)
}
fn parse_tag(bytes:&[u8])->Result<BTreeSet<String>,String>{
    let j=parse_json(bytes)?;let mut set=BTreeSet::new();
    for val in unique(&j,"values")?.as_arr().ok_or("tag não é array")?{
        let id=val.as_str().ok_or("tag complexa não suportada")?.strip_prefix("minecraft:").ok_or("namespace não suportado")?;
        if !valid_id(id)||!set.insert(id.to_owned()){return Err("id de tag inválido ou duplicado".into());}
    }
    Ok(set)
}
fn resolve_reduced(bytes:&[u8],river:&BTreeSet<String>)->Result<BTreeSet<String>,String>{
    let j=parse_json(bytes)?;let mut out=BTreeSet::new();
    for value in unique(&j,"values")?.as_arr().ok_or("tag redução não é array")?{
        let id=value.as_str().ok_or("tag redução complexa não suportada")?;
        if id=="#minecraft:is_river"{out.extend(river.iter().cloned());}
        else{let id=id.strip_prefix("minecraft:").filter(|s|valid_id(s)).ok_or("tag aninhada desconhecida")?;out.insert(id.to_owned());}
    }Ok(out)
}
fn parse_catalog(pieces:Vec<(String,Vec<u8>)>)->Result<FishSpawnCatalog,String>{
    let mut biomes=BTreeMap::new();let mut any_height=None;let mut reduced=None;let mut rivers=None;let mut version=false;
    for (path,bytes) in pieces{
        if path=="version.json"{
            if version{return Err("version duplicada".into());}
            let j=parse_json(&bytes)?;
            if unique(&j,"id")?.as_str()!=Some("1.21.1")||integer(unique(&j,"world_version")?,u32::MAX)?!=3955
                ||integer(unique(unique(&j,"pack_version")?,"data")?,u32::MAX)?!=48
                ||unique(&j,"stable")?.as_bool()!=Some(true){return Err("version.json incompatível".into());}
            version=true;
        }else if path==TAG{
            if any_height.is_some(){return Err("tag duplicada".into());}
            any_height=Some(parse_tag(&bytes)?);
        }else if path==REDUCED{
            if reduced.is_some(){return Err("tag de redução duplicada".into());}
            reduced=Some(bytes);
        }else if path==RIVER_TAG{
            if rivers.is_some(){return Err("tag is_river duplicada".into());}
            rivers=Some(parse_tag(&bytes)?);
        }else{
            let id=path.strip_prefix(PREFIX).and_then(|p|p.strip_suffix(".json")).filter(|id|valid_id(id)).ok_or("caminho de bioma inválido")?;
            if biomes.insert(id.to_owned(),parse_biome(&bytes)?).is_some(){return Err("bioma duplicado".into());}
        }
    }
    if !version||biomes.len()!=64{return Err("catálogo Java 1.21.1 incompleto".into());}
    let tag=any_height.ok_or("tag de altura ausente")?;
    let rivers=rivers.ok_or("tag is_river ausente")?;
    let reduced=resolve_reduced(&reduced.ok_or("tag de redução ausente")?,&rivers)?;
    if tag.iter().chain(reduced.iter()).chain(rivers.iter()).any(|id|!biomes.contains_key(id)){return Err("tag referencia bioma desconhecido".into());}
    Ok(FishSpawnCatalog{biomes,any_height:tag,reduced})
}
fn valid_id(s:&str)->bool{!s.is_empty()&&s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_')}
impl FishSpawnCatalog{
    pub fn from_local_jar(path:&Path)->Result<Self,String>{parse_catalog(crate::vanilla_data::read_fish_spawn_local_entries(path)?)}
    pub fn profiles(&self)->impl Iterator<Item=(&str,&[SpawnRow])>{self.biomes.iter().map(|(s,r)|(s.as_str(),r.as_slice()))}
    pub fn rows(&self,id:&str)->Option<&[SpawnRow]>{self.biomes.get(id).map(Vec::as_slice)}
    pub fn allows_tropical_any_height(&self,id:&str)->bool{self.any_height.contains(id)}
    pub fn reduced_water_ambient(&self,id:&str)->bool{self.reduced.contains(id)}
    /// Only the aquatic profile is equivalent, not either Java climate ID.
    /// Both river / frozen_river must exist and match byte-for-byte in
    /// semantic rows and any-height tag. Other TechCraft labels are unknown.
    pub fn river_profile(&self,biome:Biome)->Option<&[SpawnRow]>{
        if biome!=Biome::River{return None;}
        let river=self.rows("river")?;let frozen=self.rows("frozen_river")?;
        if river==frozen&&self.allows_tropical_any_height("river")==self.allows_tropical_any_height("frozen_river")
            &&self.reduced_water_ambient("river")==self.reduced_water_ambient("frozen_river")
            &&!river.is_empty(){Some(river)}else{None}
    }
    /// Weighted row and requested group size, not the number of successful
    /// final spawns. Explicit draws avoid inventing the Java random stream.
    pub fn draw(&self,id:&str,mut weight_roll:u32,group_roll:u8)->Option<(FishSpecies,u8)>{
        for r in self.rows(id)?{
            if weight_roll<r.weight{
                let group=r.max-r.min+1;
                return if group_roll<group{Some((r.species,r.min+group_roll))}else{None};
            }
            weight_roll-=r.weight;
        }
        None
    }
    /// Geometry subset of IN_WATER + surface-water predicate. No spawn
    /// writes or automatic biome mapping. TechCraft represents pure water
    /// IDs here; waterlogged blocks remain unsupported/refused.
    pub fn geometry(&self,w:&World,id:&str,s:FishSpecies,p:IVec3)->Result<(),Refusal>{
        if w.dimension!=Dimension::Overworld{return Err(Refusal::Dimension);}
        if !self.rows(id).is_some_and(|r|r.iter().any(|r|r.species==s)){return Err(Refusal::Biome);}
        let y0=p.y.checked_sub(1).ok_or(Refusal::Height)?;let y1=p.y.checked_add(1).ok_or(Refusal::Height)?;
        let sea=crate::generation::SEA_LEVEL;
        if !(s==FishSpecies::Tropical&&self.allows_tropical_any_height(id))&&!(sea-13..=sea).contains(&p.y){return Err(Refusal::Height);}
        for y in [y0,p.y,y1]{
            let b=IVec3::new(p.x,y,p.z);
            if !w.is_resident(b){return Err(Refusal::Unknown);}
            // Java above checks Blocks.WATER, not "source": flowing water
            // shares that block. In TechCraft variants are distinct IDs.
            if !is_water(w.get_block(b)){return Err(Refusal::Water);}
        }
        Ok(())
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Refusal{Dimension,Biome,Height,Water,Unknown,Border,Distance,Chunk,Cap,Collision}
pub fn global_cap(spawnable_chunks:u32)->u32{((u64::from(WATER_AMBIENT_CAP)*u64::from(spawnable_chunks))/u64::from(SPAWN_CHUNK_DIVISOR))as u32}
/// Context of the initial Java category/chunk gate. Counts must already
/// exclude persistence-required / FromBucket fish exactly as createState.
/// It is not a cap per individual in a requested spawn group.
pub fn cap_gate(spawnable_chunks:Option<u32>,counted:Option<u32>,near_player_counts:Option<&[u32]>)->Result<(),Refusal>{
    let cap=global_cap(spawnable_chunks.ok_or(Refusal::Unknown)?);
    let count=counted.ok_or(Refusal::Unknown)?;
    let locals=near_player_counts.ok_or(Refusal::Unknown)?;
    if count>=cap||!locals.iter().any(|&n|n<WATER_AMBIENT_CAP){return Err(Refusal::Cap);}
    Ok(())
}
fn dist2(a:[f64;3],b:[f64;3])->Option<f64>{
    if !a.into_iter().chain(b).all(f64::is_finite){return None;}
    let d=(a[0]-b[0]).powi(2)+(a[1]-b[1]).powi(2)+(a[2]-b[2]).powi(2);
    d.is_finite().then_some(d)
}
/// Exact Java spawn coordinates: (x+.5,y,z+.5). Nearest spawn-eligible
/// player's position and shared-spawn position must be supplied; this does
/// not approximate spectator/ticket selection.
pub(crate) fn pre_selection_distance_gate(p:IVec3,nearest:Option<[f64;3]>,shared_spawn:Option<IVec3>)->Result<f64,Refusal>{
    let a=[f64::from(p.x)+0.5,f64::from(p.y),f64::from(p.z)+0.5];
    let d=dist2(a,nearest.ok_or(Refusal::Unknown)?).ok_or(Refusal::Unknown)?;
    let s=shared_spawn.ok_or(Refusal::Unknown)?;
    let center=[f64::from(s.x)+0.5,f64::from(s.y)+0.5,f64::from(s.z)+0.5];
    let spawn_d=dist2(a,center).ok_or(Refusal::Unknown)?;
    if d<=MIN_PLAYER_DISTANCE_SQ||spawn_d<MIN_PLAYER_DISTANCE_SQ{return Err(Refusal::Distance);}
    Ok(d)
}
pub fn distance_gate(p:IVec3,nearest:Option<[f64;3]>,shared_spawn:Option<IVec3>)->Result<(),Refusal>{
    let d=pre_selection_distance_gate(p,nearest,shared_spawn)?;
    if d>MAX_PLAYER_DISTANCE_SQ{return Err(Refusal::Distance);}Ok(())
}
/// Explicit external gates, not inferred from local chunk residency.
/// A missing proof prevents a positive diagnostic result.
pub fn external_gate(border:Option<bool>,same_or_natural_chunk:Option<bool>,collision_clear:Option<bool>)->Result<(),Refusal>{
    if !border.ok_or(Refusal::Unknown)?{return Err(Refusal::Border);}
    if !same_or_natural_chunk.ok_or(Refusal::Unknown)?{return Err(Refusal::Chunk);}
    if !collision_clear.ok_or(Refusal::Unknown)?{return Err(Refusal::Collision);}
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::block::{AIR,STONE,WATER,WATER_FLOWING};
    // Fully synthetic rows with deliberately different weights from the
    // shipped Minecraft data. No original biome JSON is in the repo.
    const COD:&str=r#"{"type":"minecraft:cod","weight":3,"minCount":2,"maxCount":4}"#;
    const SALMON:&str=r#"{"type":"minecraft:salmon","weight":7,"minCount":1,"maxCount":3}"#;
    const TROPICAL:&str=r#"{"type":"minecraft:tropical_fish","weight":11,"minCount":5,"maxCount":5}"#;
    fn row_json(rows:&str)->Vec<u8>{format!(r#"{{"spawners":{{"water_ambient":[{rows}]}},"spawn_costs":{{}}}}"#).into_bytes()}
    pub(super) fn pieces()->Vec<(String,Vec<u8>)>{
        let mut pieces=vec![
            ("version.json".into(),br#"{"id":"1.21.1","world_version":3955,"pack_version":{"data":48},"stable":true}"#.to_vec()),
            (TAG.into(),br#"{"values":["minecraft:lush_caves"]}"#.to_vec()),
            (RIVER_TAG.into(),br#"{"values":["minecraft:river","minecraft:frozen_river"]}"#.to_vec()),
            (REDUCED.into(),br##"{"values":["#minecraft:is_river"]}"##.to_vec())];
        for (n,r) in [("river",SALMON),("frozen_river",SALMON),("ocean",COD),("warm_ocean",TROPICAL),("lush_caves",TROPICAL)]{
            pieces.push((format!("{PREFIX}{n}.json"),row_json(r)));
        }
        for i in 0..59{pieces.push((format!("{PREFIX}synthetic_{i}.json"),row_json("")));}
        pieces
    }
    #[test]
    fn fish_spawn_catalog_exact_runtime_parser_and_weights(){
        let c=parse_catalog(pieces()).unwrap();assert_eq!(c.profiles().count(),64);
        assert_eq!(c.river_profile(Biome::River).unwrap(),c.rows("frozen_river").unwrap());
        for b in [Biome::Ocean,Biome::DeepOcean,Biome::Lake,Biome::Jungle,Biome::SnowyTaiga,Biome::Plains,Biome::Forest,Biome::Beach,Biome::Desert,Biome::Savanna,Biome::Mountains,Biome::DarkForest]{assert_eq!(c.river_profile(b),None);}
        let mut x=pieces();x.iter_mut().find(|(n,_)|n.ends_with("/ocean.json")).unwrap().1=row_json(&format!("{COD},{TROPICAL}"));
        let c=parse_catalog(x).unwrap();assert_eq!(c.rows("ocean").unwrap().iter().map(|r|r.weight).sum::<u32>(),14);
        for i in 0..14{
            let (s,g)=c.draw("ocean",i,0).unwrap();
            assert_eq!((s,g),if i<3{(FishSpecies::Cod,2)}else{(FishSpecies::Tropical,5)});
        }
        assert_eq!(c.draw("ocean",2,2),Some((FishSpecies::Cod,4)));assert_eq!(c.draw("ocean",3,1),None);
        assert_eq!(c.draw("ocean",0,255),None);assert_eq!(c.draw("ocean",14,0),None);
        let mut x=pieces();x.iter_mut().find(|(n,_)|n.ends_with("/frozen_river.json")).unwrap().1=row_json(COD);
        assert!(parse_catalog(x).unwrap().river_profile(Biome::River).is_none());
        let mut x=pieces();x.pop();assert!(parse_catalog(x).is_err());
        let mut x=pieces();x.push(x[2].clone());assert!(parse_catalog(x).is_err());
        let mut x=pieces();x[0].1=br#"{"id":"1.21.8"}"#.to_vec();assert!(parse_catalog(x).is_err());
        for r in [
            r#"{"type":"minecraft:squid","weight":3,"minCount":1,"maxCount":3}"#,
            r#"{"type":"minecraft:cod","weight":0,"minCount":1,"maxCount":3}"#,
            r#"{"type":"minecraft:cod","weight":3,"minCount":6,"maxCount":3}"#,
            r#"{"type":"minecraft:cod","weight":3.5,"minCount":1,"maxCount":3}"#,
            r#"{"type":"minecraft:cod","weight":3,"weight":7,"minCount":1,"maxCount":3}"#,
            r#"{"type":"minecraft:cod","weight":3,"minCount":1,"maxCount":9}"#
        ]{assert!(parse_biome(&row_json(r)).is_err());}
        assert!(parse_biome(&row_json(&format!("{COD},{COD}"))).is_err());
        assert!(parse_biome(br#"{"spawners":{"water_ambient":[]},"spawn_costs":{"minecraft:cod":{"charge":1,"energy_budget":1}}}"#).is_err());
        // The production entry point must refuse a synthetic/modified JAR.
        let path=std::env::temp_dir().join(format!("tc-fish-spawn-fake-{}.jar",std::process::id()));
        std::fs::write(&path,b"not the official client").unwrap();assert!(FishSpawnCatalog::from_local_jar(&path).is_err());std::fs::remove_file(path).unwrap();
        println!("FISH_SPAWN_CATALOG_OK synthetic=64 weighted_draws=14 river=1 ambiguous=12 malformed=11 hash_guard=1");
    }
    #[test]
    fn fish_spawn_geometry_relative_sea_lush_exception_and_flowing(){
        let catalog=parse_catalog(pieces()).unwrap();
        let mut w=World::new(14);let sea=crate::generation::SEA_LEVEL;
        for y in sea-15..=sea+2{w.set_block_quiet(IVec3::new(8,y,8),WATER);}
        for y in sea-13..=sea{assert_eq!(catalog.geometry(&w,"ocean",FishSpecies::Cod,IVec3::new(8,y,8)),Ok(()));}
        for y in [sea-14,sea+1]{assert_eq!(catalog.geometry(&w,"ocean",FishSpecies::Cod,IVec3::new(8,y,8)),Err(Refusal::Height));}
        let p=IVec3::new(8,sea-4,8);
        for y in [p.y-1,p.y,p.y+1]{
            let at=IVec3::new(8,y,8);w.set_block_quiet(at,STONE);assert_eq!(catalog.geometry(&w,"ocean",FishSpecies::Cod,p),Err(Refusal::Water));
            w.set_block_quiet(at,WATER_FLOWING);assert_eq!(catalog.geometry(&w,"ocean",FishSpecies::Cod,p),Ok(()));
        }
        let low=IVec3::new(8,40,8);for y in 39..=41{w.set_block_quiet(IVec3::new(8,y,8),WATER);}
        assert_eq!(catalog.geometry(&w,"lush_caves",FishSpecies::Tropical,low),Ok(()));
        assert_eq!(catalog.geometry(&w,"warm_ocean",FishSpecies::Tropical,low),Err(Refusal::Height));
        assert_eq!(catalog.geometry(&w,"lush_caves",FishSpecies::Cod,low),Err(Refusal::Biome));
        w.set_block_quiet(IVec3::new(8,41,8),AIR);assert_eq!(catalog.geometry(&w,"lush_caves",FishSpecies::Tropical,low),Err(Refusal::Water));
        assert_eq!(catalog.geometry(&w,"ocean",FishSpecies::Cod,IVec3::new(20_000,sea,20_000)),Err(Refusal::Unknown));
        let other=World::new_dimension(14,Dimension::Final);
        assert_eq!(catalog.geometry(&other,"ocean",FishSpecies::Cod,p),Err(Refusal::Dimension));
        println!("FISH_SPAWN_GEOMETRY_OK band=14 boundaries_refused=2 water_layers=3 flowing=3 lush=1 high_low=1 cold_chunk=1 dimension=1");
    }
    #[test]
    fn fish_spawn_exact_initial_caps_distances_and_external_guards(){
        assert_eq!(global_cap(289),20);assert_eq!(global_cap(144),9);assert_eq!(global_cap(1),0);
        assert_eq!(cap_gate(Some(289),Some(19),Some(&[20,19])),Ok(()));
        assert_eq!(cap_gate(Some(289),Some(20),Some(&[0])),Err(Refusal::Cap));
        assert_eq!(cap_gate(Some(289),Some(19),Some(&[20,20])),Err(Refusal::Cap));
        assert_eq!(cap_gate(Some(289),Some(0),Some(&[])),Err(Refusal::Cap));
        assert_eq!(cap_gate(Some(1),Some(0),Some(&[0])),Err(Refusal::Cap));
        assert_eq!(cap_gate(None,Some(0),Some(&[0])),Err(Refusal::Unknown));
        let p=IVec3::new(0,127,0);let far_spawn=Some(IVec3::new(100,127,0));
        for (x,expected) in [(24.5,Err(Refusal::Distance)),(24.5001,Ok(())),(64.5,Ok(())),(64.5001,Err(Refusal::Distance))]{
            assert_eq!(distance_gate(p,Some([x,127.,0.5]),far_spawn),expected);
        }
        let near=Some([30.5,127.,0.5]);
        assert_eq!(distance_gate(p,near,Some(IVec3::new(23,127,0))),Err(Refusal::Distance));
        assert_eq!(distance_gate(p,near,Some(IVec3::new(24,127,0))),Ok(()));
        assert_eq!(distance_gate(p,None,far_spawn),Err(Refusal::Unknown));
        assert_eq!(distance_gate(p,Some([f64::NAN,127.,0.5]),far_spawn),Err(Refusal::Unknown));
        assert_eq!(external_gate(Some(true),Some(true),Some(true)),Ok(()));
        assert_eq!(external_gate(Some(false),Some(true),Some(true)),Err(Refusal::Border));
        assert_eq!(external_gate(Some(true),Some(false),Some(true)),Err(Refusal::Chunk));
        assert_eq!(external_gate(Some(true),Some(true),Some(false)),Err(Refusal::Collision));
        assert_eq!(external_gate(Some(true),Some(true),None),Err(Refusal::Unknown));
        println!("FISH_SPAWN_GATES_OK cap=20 divisor=289 local=20 distance=24_64 spawn=24 missing=refused");
    }
}
