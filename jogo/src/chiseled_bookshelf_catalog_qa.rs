//! Detached Java 1.21.1 catalog; never queried by ordinary startup.
//! Exact local assets only: no procedural stand-in, no global atlas mutation.
use std::collections::HashMap;
use crate::{vanilla_data::{Json,parse_json},vanilla_model::{BakedQuad,inventory_block_geometry,inventory_block_references,inventory_geometry},
    block::BlockId,texture::{TILE_SIZE,atlas_layers},texpack::Image};
pub const FIRST:u16=3800;
pub const LAST:u16=4055;
const BLOCKSTATE:&str="assets/minecraft/blockstates/chiseled_bookshelf.json";
const RECIPE:&str="data/minecraft/recipe/chiseled_bookshelf.json";
const FACINGS:[&str;4]=["north","east","south","west"];
const SLOTS:[&str;6]=["slot_0_occupied","slot_1_occupied","slot_2_occupied","slot_3_occupied","slot_4_occupied","slot_5_occupied"];
pub fn state(id:BlockId)->Option<[(&'static str,&'static str);7]>{
    let n=id.0.checked_sub(FIRST)?;if n>=256{return None;}
    Some(std::array::from_fn(|i|if i==0{("facing",FACINGS[(n/64) as usize])}else{(SLOTS[i-1],if n&(1<<(i-1))!=0{"true"}else{"false"})}))
}
pub struct Catalog{geometries:Vec<Vec<BakedQuad>>,textures:Vec<(String,Image)>,base_layers:u32,item:Option<Vec<BakedQuad>>,recipe_category:Option<crate::vanilla_data::RecipeBookCategory>}
impl Catalog{
    pub fn quads(&self,id:BlockId)->Option<&[BakedQuad]>{self.geometries.get(id.0.checked_sub(FIRST)? as usize).map(Vec::as_slice)}
    pub fn texture_count(&self)->usize{self.textures.len()}
    pub(crate) fn item_quads(&self)->Option<&[BakedQuad]>{self.item.as_deref()}
    pub(crate) fn recipe_category(&self)->Option<crate::vanilla_data::RecipeBookCategory>{self.recipe_category}
    pub(crate) fn base_layers(&self)->u32{self.base_layers}
    pub(crate) fn append_into(&self,base:&mut Vec<u8>)->Option<()>{
        let stride=(TILE_SIZE*TILE_SIZE*4) as usize;
        if base.len()!=self.base_layers as usize*stride{return None;}
        for (_,p) in &self.textures{let i=p.scaled_nearest(TILE_SIZE,TILE_SIZE);if i.rgba.len()!=stride{return None;}base.extend_from_slice(&i.rgba);}
        Some(())
    }
    pub fn append_atlas(&self,base:&[u8])->Option<Vec<u8>>{
        let stride=(TILE_SIZE*TILE_SIZE*4) as usize;
        if base.len()!=self.base_layers as usize*stride{return None;}
        let mut out=base.to_vec();
        for (_,p) in &self.textures{let i=p.scaled_nearest(TILE_SIZE,TILE_SIZE);if i.rgba.len()!=stride{return None;}out.extend_from_slice(&i.rgba);}
        Some(out)
    }
}
fn json(read:&mut impl FnMut(&str)->Option<Vec<u8>>,path:&str)->Result<Json,String>{
    parse_json(&read(path).ok_or_else(||format!("missing local {path}"))?)
}
fn tag(j:&Json,t:&str)->bool{
    j.as_obj().is_some_and(|o|o.len()==1)&&j.get("tag").and_then(Json::as_str)==Some(t)
        ||j.as_str().and_then(|s|s.strip_prefix('#'))==Some(t)
}
fn recipe(j:&Json)->bool{
    if j.get("type").and_then(Json::as_str)!=Some("minecraft:crafting_shaped"){return false;}
    let Some(rows)=j.get("pattern").and_then(Json::as_arr)else{return false;};if rows.len()!=3{return false;}
    let (Some(a),Some(b))=(rows[0].as_str(),rows[1].as_str())else{return false;};
    if !a.is_ascii()||!b.is_ascii()||a.len()!=3||b.len()!=3||a==b||rows[2].as_str()!=Some(a)
        ||a.as_bytes().iter().any(|&c|c!=a.as_bytes()[0])||b.as_bytes().iter().any(|&c|c!=b.as_bytes()[0]){return false;}
    let Some(k)=j.get("key")else{return false;};
    let Some(r)=j.get("result")else{return false;};
    k.as_obj().is_some_and(|o|o.len()==2)&&k.get(&a[..1]).is_some_and(|v|tag(v,"minecraft:planks"))
        &&k.get(&b[..1]).is_some_and(|v|tag(v,"minecraft:wooden_slabs"))
        &&r.as_obj().is_some_and(|o|o.iter().all(|(k,_)|k=="id"||k=="count"))
        &&r.get("id").and_then(Json::as_str)==Some("minecraft:chiseled_bookshelf")&&r.get("count").map_or(true,|v|v.as_f64()==Some(1.))
}
fn key(r:&str)->Option<&str>{
    let p=match r.split_once(':'){Some(("minecraft",v))=>v,Some(_)=>return None,None=>r};
    ((p.starts_with("block/")||p.starts_with("item/"))&&p.len()<=160&&p.split('/').all(|v|!v.is_empty()&&v!="."&&v!="..")
        &&p.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'/'))).then_some(p)
}
fn acquire(read:&mut impl FnMut(&str)->Option<Vec<u8>>,models:&mut HashMap<String,Json>,r:&str)->Result<(),String>{
    let mut k=key(r).ok_or("invalid local model")?.to_owned();
    for _ in 0..16{
        if models.contains_key(&k){return Ok(());}
        if models.len()>=512{return Err("model cap".into());}
        let j=json(read,&format!("assets/minecraft/models/{k}.json"))?;
        let p=j.get("parent").and_then(Json::as_str).map(str::to_owned);
        models.insert(k,j);let Some(p)=p else{return Ok(());};k=key(&p).ok_or("invalid parent")?.to_owned();
    }
    Err("model depth".into())
}
pub(crate) fn bake_from_local(mut read:impl FnMut(&str)->Option<Vec<u8>>)->Result<Catalog,String>{
    let v=json(&mut read,"version.json")?;
    let version=v.get("id").and_then(Json::as_str).ok_or("missing local version")?;
    if !matches!(version,"1.21.1"|"1.21.8"){return Err("local Java 1.21.1 or 1.21.8 required".into());}
    let recipe_json=json(&mut read,RECIPE)?;
    if !recipe(&recipe_json){return Err("recipe mismatch".into());}
    let recipe_category=crate::vanilla_data::RecipeBookCategory::from_json(&recipe_json);
    let blockstate=json(&mut read,BLOCKSTATE)?;
    let mut models=HashMap::new();let mut geometries=Vec::<Vec<BakedQuad>>::new();
    let mut textures=Vec::<(String,Image)>::new();let mut indices=HashMap::<String,u16>::new();let base_layers=atlas_layers();
    for raw in FIRST..=LAST{
        let props=state(BlockId(raw)).ok_or("state id")?;
        for r in inventory_block_references(&blockstate,&props).ok_or("missing variant")?{acquire(&mut read,&mut models,&r)?;}
        let q=inventory_block_geometry(&blockstate,&props,&models,|path|{
            let path=key(path)?;if let Some(&id)=indices.get(path){return Some(id);}
            if textures.len()>=64{return None;}
            let b=read(&format!("assets/minecraft/textures/{path}.png"))?;
            let i=crate::texpack::decode_png(&b).ok()?;
            if i.width!=16||i.height!=16||i.rgba.len()!=16*16*4||!i.rgba.chunks_exact(4).any(|p|p[3]>=128){return None;}
            let id=(base_layers as usize+textures.len()).try_into().ok()?;
            indices.insert(path.to_owned(),id);textures.push((path.to_owned(),i));Some(id)
        }).ok_or_else(||format!("partial model {raw}"))?;
        if q.iter().any(|q|q.corners.iter().flatten().chain(q.uv.iter().flatten()).any(|v|!v.is_finite()||!(-0.001..=1.001).contains(v))
            ||q.tinted||u32::from(q.tile)<base_layers)||geometries.iter().any(|old|old==&q){return Err("unsupported or duplicate model".into());}
        geometries.push(q);
    }
    if geometries.len()!=256||textures.is_empty(){return Err("incomplete local catalog".into());}
    // Item geometry is an independent local proof. On failure the old
    // pre-placed shelf remains available; no additional atlas allocation.
    // Accept only the exact item model and materials already in the shelf
    // world catalog, never substitute a generic cube or infer item artwork.
    let item=(||{
        let model=if version=="1.21.8"{
            let j=json(&mut read,"assets/minecraft/items/chiseled_bookshelf.json").ok()?;
            let m=j.get("model")?;
            if m.get("type").and_then(Json::as_str)!=Some("minecraft:model")||m.as_obj()?.iter().any(|(k,_)|k!="type"&&k!="model"){return None;}
            key(m.get("model")?.as_str()?)?.to_owned()
        }else{"item/chiseled_bookshelf".to_owned()};
        acquire(&mut read,&mut models,&model).ok()?;
        let (q,_)=inventory_geometry(&models,&model,|raw|indices.get(key(raw)?).copied())?;
        if q.is_empty()||q.len()>64||q.iter().any(|q|q.tinted||q.corners.iter().flatten().chain(q.uv.iter().flatten()).any(|v|!v.is_finite()||!(-0.001..=1.001).contains(v))){return None;}
        Some(q)
    })();
    Ok(Catalog{geometries,textures,base_layers,item,recipe_category})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn png(r:u8)->Vec<u8>{
        let mut raw=Vec::new();for _ in 0..16{raw.push(0);for _ in 0..16{raw.extend_from_slice(&[r,19,53,255]);}}
        let len=raw.len() as u16;let mut z=vec![0x78,0x01,0x01];z.extend_from_slice(&len.to_le_bytes());z.extend_from_slice(&(!len).to_le_bytes());z.extend_from_slice(&raw);
        let(mut a,mut b)=(1u32,0u32);for v in raw{a=(a+v as u32)%65521;b=(b+a)%65521;}z.extend_from_slice(&((b<<16)|a).to_be_bytes());
        let mut out=b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk=|kind:&[u8;4],p:&[u8]|{out.extend_from_slice(&(p.len() as u32).to_be_bytes());let n=out.len();out.extend_from_slice(kind);out.extend_from_slice(p);let crc=crate::texpack::crc32(&out[n..]).to_be_bytes();out.extend_from_slice(&crc);};
        let mut h=vec![];h.extend_from_slice(&16u32.to_be_bytes());h.extend_from_slice(&16u32.to_be_bytes());h.extend_from_slice(&[8,6,0,0,0]);chunk(b"IHDR",&h);chunk(b"IDAT",&z);chunk(b"IEND",&[]);out
    }
    fn fixture()->HashMap<String,Vec<u8>>{
        let mut f=HashMap::new();f.insert("version.json".into(),br#"{"id":"1.21.1"}"#.to_vec());
        f.insert(RECIPE.into(),br#"{"type":"minecraft:crafting_shaped","pattern":["PPP","SSS","PPP"],"key":{"P":{"tag":"minecraft:planks"},"S":{"tag":"minecraft:wooden_slabs"}},"result":{"id":"minecraft:chiseled_bookshelf","count":1}}"#.to_vec());
        let mut parts=vec![];
        for (facing,angle) in [("north",0),("east",90),("south",180),("west",270)]{for slot in 0..6{for occupied in [false,true]{
            let name=format!("qa_{slot}_{}",occupied as u8);
            parts.push(format!(r#"{{"when":{{"facing":"{facing}","slot_{slot}_occupied":"{occupied}"}},"apply":{{"model":"minecraft:block/{name}","y":{angle}}}}}"#));
            let x=slot%3*5;let y=slot/3*8;let tex=if occupied{"full"}else{"empty"};
            f.insert(format!("assets/minecraft/models/block/{name}.json"),format!(r##"{{"textures":{{"face":"minecraft:block/{tex}"}},"elements":[{{"from":[{x},{y},0],"to":[{}, {},1],"faces":{{"north":{{"texture":"#face"}}}}}}]}}"##,x+5,y+8).into_bytes());
        }}}
        f.insert(BLOCKSTATE.into(),format!(r#"{{"multipart":[{}]}}"#,parts.join(",")).into_bytes());
        f.insert("assets/minecraft/textures/block/full.png".into(),png(91));f.insert("assets/minecraft/textures/block/empty.png".into(),png(22));f
    }
    fn archive(rows:&[(String,Vec<u8>)])->Vec<u8>{
        fn u16le(o:&mut Vec<u8>,v:u16){o.extend_from_slice(&v.to_le_bytes());}
        fn u32le(o:&mut Vec<u8>,v:u32){o.extend_from_slice(&v.to_le_bytes());}
        let mut out=Vec::new();let mut cd=Vec::new();
        for (name,b) in rows{let at=out.len() as u32;let crc=crate::texpack::crc32(b);let n=b.len() as u32;let l=name.len() as u16;
            u32le(&mut out,0x04034b50);u16le(&mut out,20);for _ in 0..4{u16le(&mut out,0);}u32le(&mut out,crc);u32le(&mut out,n);u32le(&mut out,n);u16le(&mut out,l);u16le(&mut out,0);out.extend_from_slice(name.as_bytes());out.extend_from_slice(b);
            u32le(&mut cd,0x02014b50);u16le(&mut cd,20);u16le(&mut cd,20);for _ in 0..4{u16le(&mut cd,0);}u32le(&mut cd,crc);u32le(&mut cd,n);u32le(&mut cd,n);u16le(&mut cd,l);for _ in 0..4{u16le(&mut cd,0);}u32le(&mut cd,0);u32le(&mut cd,at);cd.extend_from_slice(name.as_bytes());}
        let offset=out.len() as u32;let size=cd.len() as u32;out.extend(cd);u32le(&mut out,0x06054b50);u16le(&mut out,0);u16le(&mut out,0);u16le(&mut out,rows.len() as u16);u16le(&mut out,rows.len() as u16);u32le(&mut out,size);u32le(&mut out,offset);u16le(&mut out,0);out
    }
    #[test]
    fn chiseled_bookshelf_catalog_exact_fixture_prefix_and_real_adapters(){
        let files=fixture();let a=bake_from_local(|p|files.get(p).cloned()).unwrap();let atlas=crate::texture::generate_atlas();let ext=a.append_atlas(&atlas).unwrap();
        assert_eq!(&ext[..atlas.len()],&atlas);assert_eq!(ext.len()-atlas.len(),2*(TILE_SIZE*TILE_SIZE*4) as usize);
        let mut direct=atlas.clone();assert!(a.append_into(&mut direct).is_some());assert_eq!(direct,ext);
        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        {
            let mut model=crate::vanilla_model::ModelBake::default();
            assert!(model.install_shelf_catalog(&a));assert!(!model.install_shelf_catalog(&a));
            for raw in FIRST..=LAST{assert_eq!(model.quads(BlockId(raw)),a.quads(BlockId(raw)));}
        }
assert!(a.append_atlas(&atlas[..atlas.len()-1]).is_none());
        for raw in FIRST..=LAST{assert_eq!(a.quads(BlockId(raw)).unwrap().len(),6);}
        for missing in [RECIPE,BLOCKSTATE,"assets/minecraft/textures/block/full.png","assets/minecraft/models/block/qa_3_0.json"]{
            assert!(bake_from_local(|p|if p==missing{None}else{files.get(p).cloned()}).is_err());}
        let root=std::env::temp_dir().join(format!("tc-csq-catalog-{}",std::process::id()));
        struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir_all(&root).unwrap();let _c=Clean(root.clone());let dir=root.join("folder");
        for (p,b) in &files{let p=dir.join(p);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,b).unwrap();}
        let catalog=crate::vanilla_data::chiseled_bookshelf_catalog_from_local(&dir).unwrap();assert_eq!(catalog.append_atlas(&atlas).unwrap(),ext);
        let jar=root.join("synthetic.jar");let mut rows:Vec<_>=files.into_iter().collect();rows.sort_by(|a,b|a.0.cmp(&b.0));std::fs::write(&jar,archive(&rows)).unwrap();
        let z=crate::vanilla_data::chiseled_bookshelf_catalog_from_local(&jar).unwrap();assert_eq!(z.append_atlas(&atlas).unwrap(),ext);
        for raw in FIRST..=LAST{assert_eq!(catalog.quads(BlockId(raw)),z.quads(BlockId(raw)));}
        rows.push(rows[0].clone());std::fs::write(&jar,archive(&rows)).unwrap();assert!(crate::vanilla_data::chiseled_bookshelf_catalog_from_local(&jar).is_err());
        std::fs::write(dir.join("version.json"),br#"{"id":"1.21.8"}"#).unwrap();
        let candidate=crate::vanilla_data::chiseled_bookshelf_catalog_from_local(&dir).unwrap();assert_eq!(candidate.append_atlas(&atlas).unwrap(),ext);
        std::fs::write(dir.join("version.json"),br#"{"id":"1.20"}"#).unwrap();assert!(crate::vanilla_data::chiseled_bookshelf_catalog_from_local(&dir).is_err());
        println!("CHISELED_SHELF_CATALOG_OK fixture=1 folder=1 jar=1 states=256 exact_geometry=1 textures={} prefix_exact=1 missing_refused=4 wrong_version=1 duplicate=1 base_sha={}",a.texture_count(),crate::updater::sha256_hex(&atlas));
    }
}
