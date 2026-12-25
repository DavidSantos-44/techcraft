//! Detached Java 1.21.1 map catalog preflight. TEST ONLY.
//! No ItemId registration, normal loader hook, atlas mutation, Java assets
//! bundled, or special first-person map renderer. Fixture verifies the
//! requested contracts; compatibility with David's real JAR is not proven.
use crate::{cartography_core::{MapId,MapStore},cartography_item_carrier::MapItemIds,
    crafting::Recipe,item::{ItemId,ItemRegistry,ITEM_PAPER,ITEM_COMPASS,ITEM_TREASURE_MAP},
    texpack::{Image,HudSpriteMesh,decode_png,crc32},vanilla_data::{Json,parse_json},
    viewmodel::{Mascara,QuadExtrudido,extrudar}};
use std::collections::BTreeMap;

const VERSION:&str="version.json";
const RECIPE:&str="data/minecraft/recipe/map.json";
const GENERATED:&str="assets/minecraft/models/item/generated.json";
const EMPTY:&str="assets/minecraft/models/item/map.json";
const FILLED:&str="assets/minecraft/models/item/filled_map.json";
const ICON_EMPTY:&str="assets/minecraft/textures/item/map.png";
const ICON_FILLED:&str="assets/minecraft/textures/item/filled_map.png";
const ICON_MARKINGS:&str="assets/minecraft/textures/item/filled_map_markings.png";
const BACKGROUND:&str="assets/minecraft/textures/map/map_background.png";
const CHECKER:&str="assets/minecraft/textures/map/map_background_checkerboard.png";
pub(crate) const LOCAL_ENTRIES:[&str;10]=[VERSION,RECIPE,GENERATED,EMPTY,FILLED,ICON_EMPTY,ICON_FILLED,ICON_MARKINGS,BACKGROUND,CHECKER];
fn fields(j:&Json,allowed:Option<&[&str]>)->Result<(),String>{
    let rows=j.as_obj().ok_or("object required")?;
    for(i,(k,_))in rows.iter().enumerate(){
        if allowed.is_some_and(|a|!a.contains(&k.as_str()))||rows[..i].iter().any(|(old,_)|old==k){return Err(format!("unexpected/duplicate field {k}"));}
    }Ok(())
}
fn json(read:&mut impl FnMut(&str)->Result<Vec<u8>,String>,path:&str)->Result<Json,String>{parse_json(&read(path)?)}
fn item(j:&Json,id:&str)->bool{fields(j,Some(&["item"])).is_ok()&&j.get("item").and_then(Json::as_str)==Some(id)}
fn recipe(j:&Json)->Result<(),String>{
    fields(j,Some(&["type","category","group","pattern","key","result","show_notification"]))?;
    if j.get("type").and_then(Json::as_str)!=Some("minecraft:crafting_shaped"){return Err("map recipe type".into());}
    for k in ["category","group"]{if j.get(k).is_some_and(|v|v.as_str().is_none()){return Err("map recipe metadata".into());}}
    if j.get("show_notification").is_some_and(|v|v.as_bool().is_none()){return Err("map notification".into());}
    let p=j.get("pattern").and_then(Json::as_arr).ok_or("map pattern absent")?;
    if p.len()!=3{return Err("map shape must be 3x3".into());}
    let row=|i:usize|p[i].as_str().filter(|s|s.is_ascii()&&s.len()==3).map(str::as_bytes).ok_or("map row shape");
    let(a,b,c)=(row(0)?,row(1)?,row(2)?);let paper=a[0];let compass=b[1];
    if paper==compass||paper==b' '||compass==b' '||a!=[paper;3]||b!=[paper,compass,paper]||c!=a{return Err("eight paper and centre compass required".into());}
    let keys=j.get("key").ok_or("map ingredient key")?;let paper=(paper as char).to_string();let compass=(compass as char).to_string();
    fields(keys,Some(&[&paper,&compass]))?;
    if !keys.get(&paper).is_some_and(|v|item(v,"minecraft:paper"))||!keys.get(&compass).is_some_and(|v|item(v,"minecraft:compass")){return Err("map ingredient mismatch".into());}
    let r=j.get("result").ok_or("map result absent")?;fields(r,Some(&["id","count"]))?;
    if r.get("id").and_then(Json::as_str)!=Some("minecraft:map")||r.get("count").is_some_and(|v|v.as_f64()!=Some(1.)){return Err("only one empty map output".into());}Ok(())
}
fn model_name(s:&str)->&str{s.strip_prefix("minecraft:").unwrap_or(s)}
fn number3(v:&Json)->bool{v.as_arr().is_some_and(|a|a.len()==3&&a.iter().all(|x|x.as_f64().is_some_and(|n|n.is_finite()&&n.abs()<=360.)))}
fn display(j:Option<&Json>)->Result<BTreeMap<String,Json>,String>{
    let Some(j)=j else{return Ok(BTreeMap::new());};
    fields(j,Some(&["thirdperson_righthand","thirdperson_lefthand","firstperson_righthand","firstperson_lefthand","gui","head","ground","fixed"]))?;
    let mut out=BTreeMap::new();
    for(k,v)in j.as_obj().unwrap(){
        fields(v,Some(&["rotation","translation","scale"]))?;
        if v.as_obj().unwrap().iter().any(|(_,s)|!number3(s)){return Err("invalid local display transform".into());}
        out.insert(k.clone(),v.clone());
    }Ok(out)
}
fn generated(j:&Json)->Result<BTreeMap<String,Json>,String>{
    fields(j,Some(&["parent","gui_light","display"]))?;
    if j.get("parent").and_then(Json::as_str).map(model_name)!=Some("builtin/generated")||j.get("gui_light").is_some_and(|v|v.as_str()!=Some("front")){return Err("unsupported generated item parent".into());}
    display(j.get("display"))
}
#[derive(Clone,Debug)]
struct Model{layers:Vec<&'static str>,display:BTreeMap<String,Json>}
fn model(j:&Json,filled:bool,parent:&BTreeMap<String,Json>)->Result<Model,String>{
    fields(j,Some(&["parent","textures","display","gui_light"]))?;
    if j.get("parent").and_then(Json::as_str).map(model_name)!=Some("item/generated")||j.get("gui_light").is_some_and(|v|v.as_str()!=Some("front")){return Err("unsupported map item model".into());}
    let tex=j.get("textures").ok_or("map textures absent")?;
    fields(tex,Some(&["layer0","layer1"]))?;
    let layer0=if filled{"item/filled_map"}else{"item/map"};
    if tex.get("layer0").and_then(Json::as_str).map(model_name)!=Some(layer0){return Err("wrong map layer0".into());}
    let mut layers=vec![if filled{ICON_FILLED}else{ICON_EMPTY}];
    if let Some(t)=tex.get("layer1"){
        if !filled||t.as_str().map(model_name)!=Some("item/filled_map_markings"){return Err("unsupported map layer1".into());}
        layers.push(ICON_MARKINGS);
    }
    let mut inherited=parent.clone();inherited.extend(display(j.get("display"))?);
    Ok(Model{layers,display:inherited})
}
fn png(read:&mut impl FnMut(&str)->Result<Vec<u8>,String>,path:&str,icon:bool)->Result<(Image,String),String>{
    let raw=read(path)?;
    // The generic decoder deliberately tolerates PNG chunk CRC; this
    // local preflight refuses mismatched CRC/trailing data before decoding.
    if raw.len()<33||raw.len()>4*1024*1024||raw.get(..8)!=Some(b"\x89PNG\r\n\x1a\n"){return Err(format!("invalid PNG {path}"));}
    let mut at=8;let mut first=true;let mut final_chunk=false;
    while at<raw.len(){
        let header=raw.get(at..at+8).ok_or("truncated PNG")?;let n=u32::from_be_bytes(header[..4].try_into().unwrap())as usize;
        let end=at.checked_add(8+n).filter(|e|e.checked_add(4).is_some_and(|v|v<=raw.len())).ok_or("PNG bounds")?;
        let kind=&header[4..8];let data=&raw[at+8..end];
        if crc32(&raw[at+4..end]).to_be_bytes()!=raw[end..end+4]{return Err(format!("PNG CRC {path}"));}
        if first{
            if kind!=b"IHDR"||data.len()!=13{return Err("PNG first chunk".into());}
            let w=u32::from_be_bytes(data[..4].try_into().unwrap());let h=u32::from_be_bytes(data[4..8].try_into().unwrap());
            // Only actual unscaled 16px icon art; background retains
            // original square dimensions (not guessed or downsampled).
            if (icon&&(w,h)!=(16,16))||(!icon&&(w!=h||!(16..=512).contains(&w))){return Err(format!("map PNG dimensions {path}"));}
        }else if kind==b"IHDR"{return Err("duplicate IHDR".into());}
        first=false;at=end+4;
        if kind==b"IEND"{if n!=0||at!=raw.len(){return Err("PNG trailing data".into());}final_chunk=true;break;}
    }
    if !final_chunk{return Err("missing IEND".into());}
    let image=decode_png(&raw)?;
    if !image.rgba.chunks_exact(4).any(|q|q[3]>=128){return Err(format!("no visible local art {path}"));}
    Ok((image,crate::updater::sha256_hex(&raw)))
}
struct IconLayer{path:&'static str,sha:String,image:Image,hud:HudSpriteMesh,generic_mesh:Vec<QuadExtrudido>}
impl IconLayer{
    fn load(read:&mut impl FnMut(&str)->Result<Vec<u8>,String>,path:&'static str)->Result<Self,String>{
        let(image,sha)=png(read,path,true)?;
        let p:Vec<[u8;4]>=image.rgba.chunks_exact(4).map(|p|p.try_into().unwrap()).collect();
        // Geometry preflight only, neutral unit sprite without invented
        // first-person transform. Filled-map hand needs special renderer.
        let generic_mesh=extrudar(&Mascara::de_pixels(&p,16),1.,crate::viewmodel::ESPESSURA);
        if generic_mesh.is_empty(){return Err("empty item geometry".into());}
        Ok(Self{path,sha,hud:HudSpriteMesh::bake(&image),image,generic_mesh})
    }
}
pub(crate) struct Catalog{
    empty:Model,filled:Model,icons:Vec<IconLayer>,background:Image,checker:Image,background_sha:String,checker_sha:String,
}
pub(crate) fn bake_from_local(mut read:impl FnMut(&str)->Result<Vec<u8>,String>)->Result<Catalog,String>{
    let v=json(&mut read,VERSION)?;fields(&v,None)?;
    if v.get("id").and_then(Json::as_str)!=Some("1.21.1"){return Err("exact Java 1.21.1 reference required".into());}
    recipe(&json(&mut read,RECIPE)?)?;
    let parent=generated(&json(&mut read,GENERATED)?)?;
    let empty=model(&json(&mut read,EMPTY)?,false,&parent)?;
    let filled=model(&json(&mut read,FILLED)?,true,&parent)?;
    let mut icons=Vec::new();
    for &layer in empty.layers.iter().chain(&filled.layers){icons.push(IconLayer::load(&mut read,layer)?);}
    let(background,background_sha)=png(&mut read,BACKGROUND,false)?;
    let(checker,checker_sha)=png(&mut read,CHECKER,false)?;
    Ok(Catalog{empty,filled,icons,background,checker,background_sha,checker_sha})
}
#[derive(Debug,PartialEq,Eq)]
struct IdPreflight{distinct:bool,item_free:bool,block_namespace_free:bool,known_private_free:bool,test_ids_only:bool}
impl IdPreflight{
    fn inspect(ids:MapItemIds)->Self{
        let values=[ids.empty,ids.filled,ids.glass_pane];
        let reg=ItemRegistry::new();let block_count=crate::block::BlockRegistry::new().len();
        Self{
            distinct:values.iter().enumerate().all(|(i,id)|!id.is_none()&&!values[..i].contains(id)),
            item_free:values.iter().all(|&id|reg.get(id).is_none()),
            block_namespace_free:values.iter().all(|id|usize::from(id.0)>=block_count),
            known_private_free:values.iter().all(|id|!matches!(id.0,3700..=3703|3800..=4055|4100..=4101)),
            test_ids_only:ids.filled==ItemId(65000)&&ids.empty==ItemId(65001)&&ids.glass_pane==ItemId(65002),
        }
    }
    fn fixture_admitted(&self)->bool{self.distinct&&self.item_free&&self.block_namespace_free&&self.known_private_free&&self.test_ids_only}
}
impl Catalog{
    /// Translation ONLY to the existing test registry; never a proposed
    /// production mapping. Empty map remains untyped until user interaction.
    pub(crate) fn fixture_recipe(&self,ids:MapItemIds,reg:&ItemRegistry)->Result<Recipe,String>{
        if !IdPreflight::inspect(ids).fixture_admitted()||reg.get(ids.empty).is_none_or(|d|d.name!="TEST empty map")
            ||reg.get(ids.filled).is_none_or(|d|d.name!="TEST filled map")||reg.get(ids.glass_pane).is_none_or(|d|d.name!="TEST pane"){return Err("fixture registry only".into());}
        let mut pattern=vec![Some(ITEM_PAPER);9];pattern[4]=Some(ITEM_COMPASS);
        Ok(Recipe{name:"TEST local map recipe",pattern,width:3,height:3,ingredients:Vec::new(),output:ids.empty,output_count:1,initial_planks:None})
    }
    /// Preflight after the full existing sprite atlas, never overwrite the
    /// prefix. Background/raster stay separate at native resolution, not
    /// squeezed into a 64px array layer. No actual GPU upload.
    fn append_icon_planes(&self,prefix:&[u8],limit:u32)->Result<(Vec<u8>,Vec<u32>),String>{
        const STRIDE:usize=64*64*4;
        if prefix.len()%STRIDE!=0{return Err("invalid existing atlas prefix".into());}
        let current=u32::try_from(prefix.len()/STRIDE).map_err(|_|"atlas size")?;
        let end=current.checked_add(self.icons.len()as u32).ok_or("atlas overflow")?;
        if end>limit{return Err("atlas cap; no quality reduction".into());}
        let mut out=prefix.to_vec();let mut planes=Vec::new();
        for icon in &self.icons{planes.push((out.len()/STRIDE)as u32);out.extend(icon.image.scaled_nearest(64,64).rgba);}
        Ok((out,planes))
    }
    pub(crate) fn backgrounds(&self)->(&Image,&Image){(&self.background,&self.checker)}
    pub(crate) fn held_inputs<'a>(&'a self,maps:&MapStore,id:MapId)->Result<(&'a Image,&'a Image,Vec<u8>),String>{
        let mut raster=vec![0;crate::cartography_raster_rgba::RGBA_BYTES];
        crate::cartography_raster_rgba::convert_map(maps,id,&mut raster).map_err(|e|format!("{e:?}"))?;
        // No icon tint, map decorations, frame pose or hand drawing here.
        Ok((&self.background,&self.checker,raster))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{cartography_core::MapStore,crafting::CraftingGrid,dimension::Dimension,
        item::{ItemStack,ITEM_GLASS}};
    use std::{collections::HashMap,fs,path::PathBuf};
    // Independently authored synthetic RGBA/ZIP; not client art or data.
    fn png(side:u32,r:u8,icon:bool)->(Vec<u8>,Vec<u8>){
        let mut rgba=Vec::new();let mut raw=Vec::new();
        for y in 0..side{
            raw.push(0);
            for x in 0..side{
                let p=if icon&&(x==0||y==0){[0;4]}else{[r.wrapping_add(x as u8),y as u8,43,255]};
                rgba.extend(p);raw.extend(p);
            }
        }
        let mut z=vec![0x78,0x01];let mut off=0;
        while off<raw.len(){let take=(raw.len()-off).min(65535);z.push(u8::from(off+take==raw.len()));let n=take as u16;z.extend(n.to_le_bytes());z.extend((!n).to_le_bytes());z.extend(&raw[off..off+take]);off+=take;}
        let(mut a,mut b)=(1u32,0u32);
        for v in &raw{a=(a+u32::from(*v))%65521;b=(b+a)%65521;}
        z.extend(((b<<16)|a).to_be_bytes());
        let mut out=b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk=|kind:&[u8;4],p:&[u8]|{out.extend((p.len()as u32).to_be_bytes());let n=out.len();out.extend(kind);out.extend(p);let c=crc32(&out[n..]);out.extend(c.to_be_bytes());};
        let mut h=Vec::new();h.extend(side.to_be_bytes());h.extend(side.to_be_bytes());h.extend([8,6,0,0,0]);
        chunk(b"IHDR",&h);chunk(b"IDAT",&z);chunk(b"IEND",&[]);(out,rgba)
    }
    pub(super) fn fixture()->HashMap<String,Vec<u8>>{
        let mut f=HashMap::new();
        for(path,bytes)in [
            (VERSION,br#"{"id":"1.21.1","name":"synthetic"}"#.as_slice()),
            (RECIPE,br#"{"type":"minecraft:crafting_shaped","category":"misc","pattern":["PPP","PCP","PPP"],"key":{"P":{"item":"minecraft:paper"},"C":{"item":"minecraft:compass"}},"result":{"id":"minecraft:map","count":1}}"#.as_slice()),
            (GENERATED,br#"{"parent":"builtin/generated","gui_light":"front","display":{"firstperson_righthand":{"rotation":[1,2,3],"translation":[4,5,6],"scale":[1,1,1]},"gui":{"rotation":[0,0,0]}}}"#.as_slice()),
            (EMPTY,br#"{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/map"}}"#.as_slice()),
            (FILLED,br#"{"parent":"item/generated","textures":{"layer0":"minecraft:item/filled_map","layer1":"minecraft:item/filled_map_markings"}}"#.as_slice()),
        ]{f.insert(path.into(),bytes.to_vec());}
        for(path,side,r,icon)in [(ICON_EMPTY,16,11,true),(ICON_FILLED,16,44,true),(ICON_MARKINGS,16,81,true),(BACKGROUND,64,95,false),(CHECKER,128,130,false)]{
            f.insert(path.into(),png(side,r,icon).0);
        }f
    }
    pub(super) fn archive(rows:&[(String,Vec<u8>)])->Vec<u8>{
        let mut out=Vec::new();let mut cd=Vec::new();
        for(name,b)in rows{
            let at=out.len()as u32;let crc=crc32(b);let n=b.len()as u32;let l=name.len()as u16;
            out.extend(0x04034b50u32.to_le_bytes());out.extend(20u16.to_le_bytes());for _ in 0..4{out.extend(0u16.to_le_bytes());}
            for x in [crc,n,n]{out.extend(x.to_le_bytes());}out.extend(l.to_le_bytes());out.extend(0u16.to_le_bytes());out.extend(name.as_bytes());out.extend(b);
            cd.extend(0x02014b50u32.to_le_bytes());cd.extend(20u16.to_le_bytes());cd.extend(20u16.to_le_bytes());for _ in 0..4{cd.extend(0u16.to_le_bytes());}
            for x in [crc,n,n]{cd.extend(x.to_le_bytes());}cd.extend(l.to_le_bytes());for _ in 0..4{cd.extend(0u16.to_le_bytes());}
            cd.extend(0u32.to_le_bytes());cd.extend(at.to_le_bytes());cd.extend(name.as_bytes());
        }
        let offset=out.len()as u32;let size=cd.len()as u32;out.extend(cd);out.extend(0x06054b50u32.to_le_bytes());
        out.extend(0u16.to_le_bytes());out.extend(0u16.to_le_bytes());out.extend((rows.len()as u16).to_le_bytes());out.extend((rows.len()as u16).to_le_bytes());
        out.extend(size.to_le_bytes());out.extend(offset.to_le_bytes());out.extend(0u16.to_le_bytes());out
    }
    #[test]
    fn cartography_local_catalog_real_jar_fixture_and_preflight(){
        let f=fixture();let mut rows:Vec<_>=f.iter().map(|(k,v)|(k.clone(),v.clone())).collect();rows.sort_by(|a,b|a.0.cmp(&b.0));
        let tmp=std::env::temp_dir().join(format!("tc-map-catalog-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&tmp).unwrap();let tmp=tmp.canonicalize().unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _guard=Clean(tmp.clone());
        let jar=tmp.join("synthetic-map-catalog.jar");let bytes=archive(&rows);fs::write(&jar,&bytes).unwrap();
        let catalog=crate::vanilla_data::cartography_catalog_from_local(&jar).unwrap();
        assert_eq!(fs::read(&jar).unwrap(),bytes);
        assert_eq!(catalog.empty.layers,vec![ICON_EMPTY]);assert_eq!(catalog.filled.layers,vec![ICON_FILLED,ICON_MARKINGS]);
        assert_eq!(catalog.empty.display,catalog.filled.display);assert!(catalog.empty.display.contains_key("firstperson_righthand"));
        let mut total_quads=0usize;
        for icon in &catalog.icons{
            let mut pixels=vec![0u8;16*16*4];
            for r in &icon.hud.rects{let[x0,y0,x1,y1]=r.xyxy;for y in y0..y1{for x in x0..x1{let i=((y*16+x)*4)as usize;pixels[i..i+4].copy_from_slice(&r.color);}}}
            assert_eq!(pixels,icon.image.rgba);assert_eq!(icon.sha,crate::updater::sha256_hex(&f[icon.path]));
            assert!(icon.generic_mesh.iter().all(|q|q.corners.iter().flatten().all(|v|v.is_finite())&&q.uv.iter().flatten().all(|v|(0.0..=1.0).contains(v))));
            total_quads+=icon.generic_mesh.len();
        }
        let(reg,ids)=ItemRegistry::cartography_test_registry();let ordinary=ItemRegistry::new();
        assert!(IdPreflight::inspect(ids).fixture_admitted());
        assert!(!IdPreflight::inspect(MapItemIds{empty:ITEM_TREASURE_MAP,..ids}).fixture_admitted());
        assert!(!IdPreflight::inspect(MapItemIds{empty:ITEM_GLASS,..ids}).fixture_admitted());
        assert!(!IdPreflight::inspect(MapItemIds{empty:ids.filled,..ids}).fixture_admitted());
        assert!(!IdPreflight::inspect(MapItemIds{empty:ItemId(4100),..ids}).fixture_admitted());
        assert!(!IdPreflight::inspect(MapItemIds{empty:ItemId(64000),..ids}).fixture_admitted());
        assert!(catalog.fixture_recipe(ids,&ordinary).is_err());
        assert_eq!(ordinary.get(ITEM_TREASURE_MAP).unwrap().max_stack,1);assert!(ordinary.get(ids.empty).is_none());
        assert_eq!(crate::vanilla_data::IdResolver::new().item("minecraft:map"),Some(ITEM_TREASURE_MAP));
        assert_eq!(crate::vanilla_data::IdResolver::new().item("minecraft:filled_map"),Some(ITEM_TREASURE_MAP));
        let recipe=catalog.fixture_recipe(ids,&reg).unwrap();let recipes=[recipe];
        let mut grid=CraftingGrid::new(3,3);grid.cells.fill(Some(ItemStack::new(&reg,ITEM_PAPER,2)));grid.cells[4]=Some(ItemStack::new(&reg,ITEM_COMPASS,1));
        let before=grid.clone();let expected=ItemStack::new(&reg,ids.empty,1);
        assert_eq!(grid.preview(&recipes,&reg),Some(expected));assert_eq!(grid,before);
        assert_eq!(grid.craft_once(&recipes,&reg),Some(expected));assert!(expected.components.is_empty());assert!(grid.cells[4].is_none());
        assert!(grid.cells.iter().enumerate().all(|(i,v)|i==4||v.is_some_and(|s|s.item==ITEM_PAPER&&s.count==1)));
        assert!(grid.preview(&recipes,&reg).is_none());assert!(CraftingGrid::new(2,2).preview(&recipes,&reg).is_none());
        // Actual existing world+item atlas prefix, detached append and hard cap.
        let mut prefix=crate::texture::generate_atlas();let sprites=crate::viewmodel::SpriteAtlas::com_pacote(&prefix,None);let base=sprites.total_camadas();
        prefix.extend(sprites.camadas);let(out,planes)=catalog.append_icon_planes(&prefix,2048).unwrap();
        assert_eq!(planes,vec![base,base+1,base+2]);assert_eq!(&out[..prefix.len()],prefix.as_slice());
        assert!(catalog.append_icon_planes(&prefix,base+2).is_err());assert!(catalog.append_icon_planes(&prefix[..prefix.len()-1],2048).is_err());
        for(i,icon)in catalog.icons.iter().enumerate(){let lo=prefix.len()+i*64*64*4;assert_eq!(&out[lo..lo+64*64*4],icon.image.scaled_nearest(64,64).rgba.as_slice());}
        let mut maps=MapStore::default();let id=maps.create_empty_map_at(0,0,Dimension::Overworld).unwrap();
        maps.update_color(id,Dimension::Overworld,1,0,6).unwrap();
        let(bg,checker,raster)=catalog.held_inputs(&maps,id).unwrap();assert_eq!(bg.rgba,png(64,95,false).1);assert_eq!(checker.rgba,png(128,130,false).1);
        assert_eq!(catalog.background_sha,crate::updater::sha256_hex(&f[BACKGROUND]));assert_eq!(catalog.checker_sha,crate::updater::sha256_hex(&f[CHECKER]));
        assert_eq!(&raster[..4],&[0;4]);assert_eq!(&raster[4..8],&[127,178,56,255]);assert_eq!(raster.len(),128*128*4);
        maps.update_color(id,Dimension::Overworld,0,0,3*4+2).unwrap();assert!(catalog.held_inputs(&maps,id).is_err());
        // Negative real ZIP cases: missing entries, duplicate central,
        // changed recipe, unsupported model and wrong version, CRC/dimensions.
        let mut bads=Vec::new();
        for path in [RECIPE,GENERATED,ICON_EMPTY,ICON_FILLED,ICON_MARKINGS,BACKGROUND,CHECKER]{
            bads.push(rows.iter().filter(|(name,_)|name!=path).cloned().collect::<Vec<_>>());
        }
        let mut duplicate=rows.clone();duplicate.push((RECIPE.into(),f[RECIPE].clone()));bads.push(duplicate);
        for(path,data)in [
            (VERSION,br#"{"id":"1.21.8"}"#.to_vec()),
            (RECIPE,String::from_utf8(f[RECIPE].clone()).unwrap().replace("minecraft:map","minecraft:filled_map").into_bytes()),
            (RECIPE,String::from_utf8(f[RECIPE].clone()).unwrap().replace("minecraft:compass","minecraft:paper").into_bytes()),
            (RECIPE,String::from_utf8(f[RECIPE].clone()).unwrap().replace("\"count\":1","\"count\":1,\"count\":2").into_bytes()),
            (FILLED,br#"{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/filled_map","layer1":"minecraft:item/filled_map_markings","layer2":"minecraft:item/map"}}"#.to_vec()),
            (EMPTY,br#"{"parent":"builtin/entity","textures":{"layer0":"minecraft:item/map"}}"#.to_vec()),
            (EMPTY,br#"{"parent":"minecraft:item/generated","textures":{"layer0":"minecraft:item/map","layer0":"minecraft:item/filled_map"}}"#.to_vec()),
            (ICON_EMPTY,png(32,11,true).0),
            (BACKGROUND,{let mut p=f[BACKGROUND].clone();p[29]^=1;p}),
            (CHECKER,{let mut p=f[CHECKER].clone();p.push(0);p}),
        ]{let mut x=rows.clone();x.iter_mut().find(|(k,_)|k==path).unwrap().1=data;bads.push(x);}
        for (i,case)in bads.iter().enumerate(){let p=tmp.join(format!("bad-{i}.jar"));fs::write(&p,archive(case)).unwrap();assert!(crate::vanilla_data::cartography_catalog_from_local(&p).is_err(),"bad case {i}");}
        // Corrupt local name while central entry remains exact.
        let mut tamper=bytes.clone();let at=tamper.windows(ICON_EMPTY.len()).position(|w|w==ICON_EMPTY.as_bytes()).unwrap();tamper[at]^=1;let p=tmp.join("bad-local-name.jar");fs::write(&p,tamper).unwrap();assert!(crate::vanilla_data::cartography_catalog_from_local(&p).is_err());
        // Central CRC mismatch/contents independently of PNG decode.
        let mut tamper=bytes.clone();let at=tamper.windows(4).position(|w|w==0x02014b50u32.to_le_bytes()).unwrap();tamper[at+16]^=1;let p=tmp.join("bad-zip-crc.jar");fs::write(&p,tamper).unwrap();assert!(crate::vanilla_data::cartography_catalog_from_local(&p).is_err());
        assert_eq!(fs::read(&jar).unwrap(),bytes);
        println!("CARTOGRAPHY_LOCAL_MAP_CATALOG_OK version=1.21.1 synthetic=1 empty_recipe=1 paper_debit=8 compass_debit=1 icons=3 hud_exact=3 generic_mesh_quads={total_quads} atlas_prefix_exact=1 layers={base}->{} held_sources_separate=1 raster_bytes=65536 id_refusals=5 malformed={} source_unchanged=1 production_registry=0 held_renderer=0",base+3,bads.len()+2);
    }
}

/// Shared synthetic test-only archive for headless App scope. Never an
/// installation, distribution or replacement for the user's local JAR.
pub(crate) fn synthetic_archive()->Vec<u8>{
    let mut rows:Vec<_>=tests::fixture().into_iter().collect();rows.sort_by(|a,b|a.0.cmp(&b.0));
    tests::archive(&rows)
}

/// Probe potential future IDs without reserving/activating them. On this
/// branch they are absent from the current ordinary registry; scope/private
/// compile registration and external concurrent branches still need audit.
#[test]
fn cartography_local_catalog_future_id_probe_not_registration(){
    let ids=MapItemIds{empty:ItemId(4200),filled:ItemId(4201),glass_pane:ItemId(4202)};
    let status=IdPreflight::inspect(ids);
    assert!(status.distinct&&status.item_free&&status.block_namespace_free&&status.known_private_free);
    assert!(!status.test_ids_only&&!status.fixture_admitted());
    println!("CARTOGRAPHY_FUTURE_ID_PROBE_OK ids=4200,4201,4202 ordinary_free=3 admitted=0 reserved=0");
}

/// On an authorized developer machine only. No network or fallback. CI
/// does not supply a Java archive and must report this as NOT checked.
#[test]
fn cartography_local_catalog_authorized_jar_if_supplied(){
    let Some(path)=std::env::var_os("TECHCRAFT_QA_MAP_LOCAL_JAR")else{
        println!("CARTOGRAPHY_LOCAL_REAL_JAR_NOT_CHECKED no_authorized_archive=1");return;
    };
    let path=std::path::PathBuf::from(path);
    let cat=crate::vanilla_data::cartography_catalog_from_local(&path).expect("local Java catalog did not match the audited subset");
    println!("CARTOGRAPHY_LOCAL_REAL_JAR_OK version=1.21.1 icon_layers={} background={}x{} checker={}x{} registry=0 special_renderer=0",
        cat.icons.len(),cat.background.width,cat.background.height,cat.checker.width,cat.checker.height);
}
