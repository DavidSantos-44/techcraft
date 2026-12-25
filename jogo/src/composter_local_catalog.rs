//! Detached nine-state geometry from a user-selected local Java archive.
//! No registered IDs, renderer hooks, world-state or global atlas mutation.
use std::collections::HashMap;
use crate::{vanilla_data::{Json,parse_json},vanilla_model::{BakedQuad,inventory_block_geometry,inventory_block_references},texture::TILE_SIZE,texpack::Image};
const STATES:[&str;9]=["0","1","2","3","4","5","6","7","8"];
const BLOCKSTATE:&str="assets/minecraft/blockstates/composter.json";
pub struct Catalog {geometries:Vec<Vec<BakedQuad>>,textures:Vec<(String,Image)>,base_layers:u32}
impl Catalog{
    pub fn quads(&self,level:u8)->Option<&[BakedQuad]>{self.geometries.get(level as usize).map(Vec::as_slice)}
    pub fn texture_count(&self)->usize{self.textures.len()}
    pub fn base_layers(&self)->u32{self.base_layers}
    pub fn append_atlas(&self,base:&[u8])->Option<Vec<u8>>{
        let stride=(TILE_SIZE*TILE_SIZE*4)as usize;if base.len()!=self.base_layers as usize*stride{return None;}
        let mut result=base.to_vec();for(_,img)in &self.textures{let i=img.scaled_nearest(TILE_SIZE,TILE_SIZE);if i.rgba.len()!=stride{return None;}result.extend_from_slice(&i.rgba);}Some(result)
    }
}
fn key(r:&str)->Option<&str>{let p=match r.split_once(':'){Some(("minecraft",v))=>v,Some(_)=>return None,None=>r};
    (p.starts_with("block/")&&p.len()<=160&&p.split('/').all(|v|!v.is_empty()&&v!="."&&v!="..")&&p.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'/'))).then_some(p)
}
fn json(read:&mut impl FnMut(&str)->Option<Vec<u8>>,path:&str)->Result<Json,String>{parse_json(&read(path).ok_or_else(||format!("missing local {path}"))?)}
fn acquire(read:&mut impl FnMut(&str)->Option<Vec<u8>>,models:&mut HashMap<String,Json>,r:&str)->Result<(),String>{
    let mut k=key(r).ok_or("invalid model path")?.to_owned();let mut chain=Vec::new();
    for _ in 0..16{if chain.contains(&k){return Err("model parent cycle".into());}if models.contains_key(&k){return Ok(());}if models.len()>=128{return Err("model cap".into());}
        let j=json(read,&format!("assets/minecraft/models/{k}.json"))?;let parent=j.get("parent").and_then(Json::as_str).map(str::to_owned);chain.push(k.clone());models.insert(k,j);
        let Some(p)=parent else{return Ok(());};k=key(&p).ok_or("invalid parent")?.to_owned();
    }Err("model depth".into())
}
/// Missing, duplicate, nonlocal, tinted or overflowing assets refuse the
/// entire catalogue; no partial state or fallback texture is published.
pub(crate) fn bake_from_local(base_layers:u32,cap:u32,mut read:impl FnMut(&str)->Option<Vec<u8>>)->Result<Catalog,String>{
    if base_layers==0||base_layers>=cap||cap>2048{return Err("atlas bounds".into());}
    let v=json(&mut read,"version.json")?;if !matches!(v.get("id").and_then(Json::as_str),Some("1.21.1"|"1.21.8")){return Err("local Java version 1.21.1 or 1.21.8 required".into());}
    let blockstate=json(&mut read,BLOCKSTATE)?;let mut models=HashMap::new();let mut geometries=Vec::new();let mut textures=Vec::new();let mut indices=HashMap::<String,u16>::new();
    for level in STATES{let props=[("level",level)];
        for model in inventory_block_references(&blockstate,&props).ok_or("missing level model")?{acquire(&mut read,&mut models,&model)?;}
        let q=inventory_block_geometry(&blockstate,&props,&models,|raw|{
            let p=key(raw)?;if let Some(&id)=indices.get(p){return Some(id);}if textures.len()>=16||base_layers+textures.len()as u32>=cap{return None;}
            let data=read(&format!("assets/minecraft/textures/{p}.png"))?;let img=crate::texpack::decode_png(&data).ok()?;
            if img.width!=16||img.height!=16||img.rgba.len()!=1024||!img.rgba.chunks_exact(4).any(|px|px[3]>=128){return None;}
            let id=u16::try_from(base_layers+textures.len()as u32).ok()?;indices.insert(p.to_owned(),id);textures.push((p.to_owned(),img));Some(id)
        }).ok_or_else(||format!("incomplete local level {level}"))?;
        if q.iter().any(|q|q.tinted||u32::from(q.tile)<base_layers||q.corners.iter().flatten().chain(q.uv.iter().flatten()).any(|v|!v.is_finite()||!(-0.001..=1.001).contains(v)))||geometries.iter().any(|old|old==&q){return Err(format!("unsupported or duplicate level {level}"));}
        geometries.push(q);
    }
    if geometries.len()!=9||textures.is_empty(){return Err("incomplete local composter catalog".into());}
    Ok(Catalog{geometries,textures,base_layers})
}
#[cfg(test)]
pub(crate) mod tests{
    use super::*;
    fn png(r:u8)->Vec<u8>{let mut raw=Vec::new();for _ in 0..16{raw.push(0);for _ in 0..16{raw.extend_from_slice(&[r,19,53,255]);}}
        let n=raw.len()as u16;let mut z=vec![0x78,0x01,0x01];z.extend_from_slice(&n.to_le_bytes());z.extend_from_slice(&(!n).to_le_bytes());z.extend_from_slice(&raw);let(mut a,mut b)=(1u32,0u32);for v in raw{a=(a+v as u32)%65521;b=(b+a)%65521;}z.extend_from_slice(&((b<<16)|a).to_be_bytes());
        let mut out=b"\x89PNG\r\n\x1a\n".to_vec();let mut chunk=|k:&[u8;4],p:&[u8]|{out.extend_from_slice(&(p.len()as u32).to_be_bytes());let at=out.len();out.extend_from_slice(k);out.extend_from_slice(p);let c=crate::texpack::crc32(&out[at..]);out.extend_from_slice(&c.to_be_bytes());};let mut h=Vec::new();h.extend_from_slice(&16u32.to_be_bytes());h.extend_from_slice(&16u32.to_be_bytes());h.extend_from_slice(&[8,6,0,0,0]);chunk(b"IHDR",&h);chunk(b"IDAT",&z);chunk(b"IEND",&[]);out}
    pub(crate) fn fixture()->HashMap<String,Vec<u8>>{
        let mut rows=HashMap::new();rows.insert("version.json".into(),br#"{"id":"1.21.1"}"#.to_vec());
        let mut parts=vec![r#"{"apply":{"model":"minecraft:block/qa_base"}}"#.to_owned()];
        rows.insert("assets/minecraft/models/block/qa_base.json".into(),br##"{"textures":{"side":"minecraft:block/qa_side"},"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"north":{"texture":"#side"},"south":{"texture":"#side"},"west":{"texture":"#side"},"east":{"texture":"#side"},"down":{"texture":"#side"}}}]}"##.to_vec());
        for level in 1..=8{let h=(level.min(7)*2)as u8;let t=if level==8{"qa_ready"}else{"qa_fill"};parts.push(format!(r#"{{"when":{{"level":"{level}"}},"apply":{{"model":"minecraft:block/qa_level_{level}"}}}}"#));rows.insert(format!("assets/minecraft/models/block/qa_level_{level}.json"),format!(r##"{{"textures":{{"fill":"minecraft:block/{t}"}},"elements":[{{"from":[2,{h},2],"to":[14,{},14],"faces":{{"up":{{"texture":"#fill"}}}}}}]}}"##,h+1).into_bytes());}
        rows.insert(BLOCKSTATE.into(),format!(r#"{{"multipart":[{}]}}"#,parts.join(",")).into_bytes());
        for(n,k)in [("qa_side",11),("qa_fill",22),("qa_ready",33)]{rows.insert(format!("assets/minecraft/textures/block/{n}.png"),png(k));}rows
    }
    fn bake(rows:&HashMap<String,Vec<u8>>,cap:u32)->Result<Catalog,String>{bake_from_local(3,cap,|p|rows.get(p).cloned())}
    #[test]
    fn composter_catalog_exact_nine_states_atlas_prefix_and_missing_refusal(){
        let f=fixture();let c=bake(&f,16).unwrap();assert_eq!(c.texture_count(),3);assert_eq!(c.quads(0).unwrap().len(),5);for level in 1..=8{assert_eq!(c.quads(level).unwrap().len(),6);}
        for level in 1..=7{assert_ne!(c.quads(level),c.quads(level-1));}assert_ne!(c.quads(8),c.quads(7));assert!(c.quads(9).is_none());
        // Synthetic level7 and 8 geometry same top, but distinct ready tile.
        assert_eq!(c.quads(7).unwrap()[5].corners,c.quads(8).unwrap()[5].corners);assert_ne!(c.quads(7).unwrap()[5].tile,c.quads(8).unwrap()[5].tile);
        let stride=(TILE_SIZE*TILE_SIZE*4)as usize;let prefix=vec![73;3*stride];let added=c.append_atlas(&prefix).unwrap();assert_eq!(&added[..prefix.len()],prefix.as_slice());assert_eq!(added.len(),6*stride);assert!(c.append_atlas(&prefix[..stride]).is_none());
        for missing in [BLOCKSTATE,"assets/minecraft/models/block/qa_level_8.json","assets/minecraft/textures/block/qa_ready.png","version.json"]{let mut f=f.clone();f.remove(missing);assert!(bake(&f,16).is_err());}
        assert!(bake(&f,5).is_err());let mut duplicate=f.clone();duplicate.insert("assets/minecraft/models/block/qa_level_8.json".into(),f["assets/minecraft/models/block/qa_level_7.json"].clone());assert!(bake(&duplicate,16).is_err());
        let mut bad=f.clone();bad.insert("version.json".into(),br#"{"id":"1.22"}"#.to_vec());assert!(bake(&bad,16).is_err());
        println!("COMPOSTER_LOCAL_CATALOG_OK levels=9 base_faces=5 fill_faces=6 ready_distinct=1 textures=3 prefix_exact=1 missing=4 cap_refused=1 duplicate_refused=1 wrong_version=1 synthetic_only=1");
    }
    fn stored_zip(rows:&[(String,Vec<u8>)])->Vec<u8>{
        fn u16l(out:&mut Vec<u8>,v:u16){out.extend_from_slice(&v.to_le_bytes());}fn u32l(out:&mut Vec<u8>,v:u32){out.extend_from_slice(&v.to_le_bytes());}
        let mut out=Vec::new();let mut cd=Vec::new();for(name,data)in rows{let at=out.len()as u32;let crc=crate::texpack::crc32(data);let size=data.len()as u32;let len=name.len()as u16;
            u32l(&mut out,0x04034b50);u16l(&mut out,20);for _ in 0..4{u16l(&mut out,0);}u32l(&mut out,crc);u32l(&mut out,size);u32l(&mut out,size);u16l(&mut out,len);u16l(&mut out,0);out.extend_from_slice(name.as_bytes());out.extend_from_slice(data);
            u32l(&mut cd,0x02014b50);u16l(&mut cd,20);u16l(&mut cd,20);for _ in 0..4{u16l(&mut cd,0);}u32l(&mut cd,crc);u32l(&mut cd,size);u32l(&mut cd,size);u16l(&mut cd,len);for _ in 0..4{u16l(&mut cd,0);}u32l(&mut cd,0);u32l(&mut cd,at);cd.extend_from_slice(name.as_bytes());}
        let offset=out.len()as u32;let size=cd.len()as u32;out.extend(cd);u32l(&mut out,0x06054b50);u16l(&mut out,0);u16l(&mut out,0);u16l(&mut out,rows.len()as u16);u16l(&mut out,rows.len()as u16);u32l(&mut out,size);u32l(&mut out,offset);u16l(&mut out,0);out
    }
    #[test]
    fn composter_catalog_real_local_zip_preflight_and_corruption(){
        use std::{fs,path::PathBuf,time::{SystemTime,UNIX_EPOCH}};let root=std::env::temp_dir().join(format!("tc-composter-local-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir(&root).unwrap();struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _g=Guard(root.clone());
        let mut rows:Vec<_>=fixture().into_iter().collect();rows.sort_by(|a,b|a.0.cmp(&b.0));let bytes=stored_zip(&rows);let jar=root.join("local-synthetic.jar");fs::write(&jar,&bytes).unwrap();
        let c=crate::vanilla_data::composter_catalog_from_local_jar(&jar,3,16).unwrap();let memory=bake(&fixture(),16).unwrap();for l in 0..=8{assert_eq!(c.quads(l),memory.quads(l));}assert_eq!(c.texture_count(),3);
        assert_eq!(fs::read(&jar).unwrap(),bytes);let mut dup=rows.clone();dup.push(rows[0].clone());let d=root.join("duplicate.jar");fs::write(&d,stored_zip(&dup)).unwrap();assert!(crate::vanilla_data::composter_catalog_from_local_jar(&d,3,16).is_err());
        // Alter only the local header entry name, central name stays exact.
        let mut wrong=bytes.clone();wrong[30]^=1;let d=root.join("wrong-name.jar");fs::write(&d,&wrong).unwrap();assert!(crate::vanilla_data::composter_catalog_from_local_jar(&d,3,16).is_err());
        let mut corrupt=bytes.clone();let len=rows[0].0.len();corrupt[30+len]^=1;let d=root.join("wrong-crc.jar");fs::write(&d,&corrupt).unwrap();assert!(crate::vanilla_data::composter_catalog_from_local_jar(&d,3,16).is_err());
        assert!(crate::vanilla_data::composter_catalog_from_local_jar(std::path::Path::new("relative.jar"),3,16).is_err());
        println!("COMPOSTER_LOCAL_ZIP_OK actual_archive=1 levels=9 duplicate_refused=1 header_name_refused=1 crc_refused=1 relative_refused=1 unchanged=1 synthetic_only=1");
    }
    #[test]
    fn composter_catalog_explicit_real_jar_optional(){
        let Some(path)=std::env::var_os("TECHCRAFT_QA_COMPOSTER_LOCAL_JAR")else{println!("COMPOSTER_REAL_JAR_NOT_CHECKED no_local_reference=1");return;};
        let c=crate::vanilla_data::composter_catalog_from_local_jar(std::path::Path::new(&path),crate::texture::atlas_layers(),2048).expect("explicit local composter catalogue");
        assert!((0..=8).all(|l|c.quads(l).is_some_and(|q|!q.is_empty())));println!("COMPOSTER_REAL_JAR_LOCAL_OK levels=9 textures={}",c.texture_count());
    }

}
