//! Stonecutter numeric states only in a dedicated authenticated Geral29 C/T process.
//! No default registration; no global DVXL version.
use crate::{block::{BlockId,BlockDef},item::{ItemId,ItemDef,ItemStack},math::{IVec3,Vec3},stonecutter_geometry::{Facing,State},stonecutter_core::Catalog};
use std::{cell::{Cell,RefCell},path::{Path,PathBuf}};
pub const ITEM:ItemId=ItemId(3700);
pub const SEED:u64=370021;
pub const MARKER:&str="STONECUTTER-PRIVATE-2026-12-24\n";
pub const MAPPINGS:[(BlockId,&str);4]=[(BlockId(3700),"north"),(BlockId(3701),"south"),(BlockId(3702),"east"),(BlockId(3703),"west")];
const START:u16=crate::texture::ATLAS_LAYERS as u16;
pub const TILES:[(u16,&str);4]=[(START,"block/stonecutter_top"),(START+1,"block/stonecutter_side"),(START+2,"block/stonecutter_bottom"),(START+3,"block/stonecutter_saw")];
thread_local! {
    static ROOT: RefCell<Option<PathBuf>>=const{RefCell::new(None)};
    static CATALOG: RefCell<Option<Catalog>>=const{RefCell::new(None)};
    static CRAFT: RefCell<Option<crate::crafting::Recipe>>=const{RefCell::new(None)};
    static PRIVATE_READ: Cell<bool>=const{Cell::new(false)};
}
#[cfg(test)]
pub struct Scope;
#[cfg(test)]
impl Drop for Scope{
    fn drop(&mut self){CRAFT.with(|s|*s.borrow_mut()=None);CATALOG.with(|s|*s.borrow_mut()=None);ROOT.with(|s|*s.borrow_mut()=None);assert!(!private_read());}
}
#[cfg(test)]
impl Scope {
    pub fn enter(root:&Path)->Result<Self,String>{
        let root=root.canonicalize().map_err(|e|e.to_string())?;
        if std::fs::read(root.join("STONECUTTER-QA.txt")).ok().as_deref()!=Some(MARKER.as_bytes()){return Err("marker".into());}
        if active(){return Err("nested scope".into());}
        ROOT.with(|s|*s.borrow_mut()=Some(root.clone()));
        let guard=Self;
        let (_pack,data)=validate_local(&root)?;
        CRAFT.with(|s|*s.borrow_mut()=data.stonecutter_acquisition);
        CATALOG.with(|s|*s.borrow_mut()=Some(data.stonecutting));
        Ok(guard)
    }
}

fn validate_local(source:&Path)->Result<(crate::texpack::TexturePack,crate::vanilla_data::VanillaData),String>{
        let pack=crate::texpack::load_from_path(source)?;
        let data=crate::vanilla_data::load_from_path(source)?;
        // No fallback art: four exact local names and all model states.
        if TILES.iter().any(|&(t,_)|pack.tile(t).is_none())||pack.hud().stonecutter_panel.is_none()
            ||MAPPINGS.iter().any(|&(id,_)|data.models.quads(id).is_none_or(|q|q.is_empty()||q.iter().any(|q|!TILES.iter().any(|(t,_)|*t==q.tile))))
            ||data.stonecutting.is_empty()||data.stonecutter_acquisition.is_none()||!data.stonecutter_break_verified
            ||MAPPINGS.iter().any(|&(id,_)|data.tool_for_block(id)!=Some((crate::block::ToolKind::Pickaxe,0))||data.block_loot(id).is_none()){return Err("incomplete local asset/recipe evidence".into());}
    Ok((pack,data))
}
#[cfg(feature="qa-stonecutter-runtime")]
struct RuntimeScope{root:PathBuf,pack:crate::texpack::TexturePack,data:crate::vanilla_data::VanillaData}
#[cfg(feature="qa-stonecutter-runtime")]
static RUNTIME:std::sync::OnceLock<RuntimeScope>=std::sync::OnceLock::new();
pub fn runtime_active()->bool{
    #[cfg(feature="qa-stonecutter-runtime")]
    {return RUNTIME.get().is_some();}
    #[cfg(not(feature="qa-stonecutter-runtime"))]
    {false}
}
#[cfg(feature="qa-stonecutter-runtime")]
pub(crate) fn runtime_pack()->Option<&'static crate::texpack::TexturePack>{RUNTIME.get().map(|s|&s.pack)}
#[cfg(feature="qa-stonecutter-runtime")]
pub(crate) fn runtime_data()->Option<&'static crate::vanilla_data::VanillaData>{RUNTIME.get().map(|s|&s.data)}
#[cfg(feature="qa-stonecutter-runtime")]
pub fn initialize_runtime()->Result<bool,String>{
    let Some((root,jar))=crate::launch_root::authenticated_stonecutter_scope()else{return Ok(false);};
    if RUNTIME.get().is_some()||ROOT.with(|s|s.borrow().is_some()){return Err("nested stonecutter runtime".into());}
    struct Clear;impl Drop for Clear{fn drop(&mut self){ROOT.with(|s|*s.borrow_mut()=None);}}
    ROOT.with(|s|*s.borrow_mut()=Some(root.to_path_buf()));let _clear=Clear;
    let (pack,data)=validate_local(jar)?;
    RUNTIME.set(RuntimeScope{root:root.to_path_buf(),pack,data}).map_err(|_|"runtime already installed".to_string())?;
    Ok(true)
}
pub fn active()->bool{
    if runtime_active(){return true;}
    #[cfg(test)]
    if ROOT.with(|s|s.borrow().is_some()){return true;}
    #[cfg(feature="qa-stonecutter-runtime")]
    if crate::launch_root::authenticated_stonecutter_scope().is_some(){return ROOT.with(|s|s.borrow().is_some());}
    false
}
pub fn private_read()->bool{PRIVATE_READ.with(|s|s.get())}
pub fn with_private_read<T>(f:impl FnOnce()->T)->T{
    struct Reset;impl Drop for Reset{fn drop(&mut self){PRIVATE_READ.with(|s|s.set(false));}}
    assert!(active()&&!private_read());PRIVATE_READ.with(|s|s.set(true));let _reset=Reset;f()
}
pub fn matches(path:&Path)->bool {
    #[cfg(feature="qa-stonecutter-runtime")]
    if let Some(scope)=RUNTIME.get(){
        return path.file_name().and_then(|n|n.to_str())==Some("mundo.dvxl")
            &&path.parent().and_then(|p|p.canonicalize().ok()).as_ref()==Some(&scope.root.join("mundos/qa-cortador-pedra"))
            &&std::fs::read(scope.root.join("qa-stonecutter-root.txt")).ok().as_deref()==Some(b"TECHCRAFT STONECUTTER QA RUNTIME 1\n")
            &&std::fs::read(scope.root.join("mundos/qa-cortador-pedra/qa-stonecutter-world.txt")).ok().as_deref()==Some(b"TECHCRAFT STONECUTTER QA ROOM 1\n");
    }
    ROOT.with(|s|{
        let r=s.borrow();let Some(root)=r.as_ref()else{return false;};
        path.file_name().and_then(|n|n.to_str())==Some("mundo.dvxl")
            &&path.parent().and_then(|p|p.canonicalize().ok()).as_ref()==Some(&root.join("world"))
            &&std::fs::read(root.join("STONECUTTER-QA.txt")).ok().as_deref()==Some(MARKER.as_bytes())
    })
}
pub fn catalog()->Option<Catalog>{
    #[cfg(feature="qa-stonecutter-runtime")]
    if let Some(scope)=RUNTIME.get(){return Some(scope.data.stonecutting.clone());}
    CATALOG.with(|s|s.borrow().clone())
}
pub const fn reserved(id:BlockId)->bool{ id.0>=3700&&id.0<=3703 }
pub fn state(id:BlockId)->Option<State>{
    if !reserved(id)||!active(){return None;}
    Some(State{facing:match id.0{3700=>Facing::North,3701=>Facing::South,3702=>Facing::East,3703=>Facing::West,_=>return None}})
}
pub fn id(state:State)->BlockId{match state.facing{Facing::North=>BlockId(3700),Facing::South=>BlockId(3701),Facing::East=>BlockId(3702),Facing::West=>BlockId(3703)}}
pub fn block_def()->BlockDef{
    BlockDef{name:"cortador de pedra (QA)",solid:true,opaque:false,breakable:true,colors:[[1.;3];3],
        alpha:1.,emission:0,light_attenuation:1,tiles:[START,START+1,START+2],hardness:3.5,
        preferred_tool:Some(crate::block::ToolKind::Pickaxe),min_tool_tier:1,drop:Some((ITEM,1,1)),xp_drop:(0,0)}
}
pub fn item_def()->ItemDef{
    ItemDef{id:ITEM,name:"cortador de pedra (QA)",max_stack:64,places:Some(BlockId(3700)),tool:None,armor:None,food:None,color:[1.;3],tile:START}
}
pub fn plain(stack:ItemStack)->bool{stack.item==ITEM&&stack.count>0&&stack.count<=64&&stack.durability.is_none()&&stack.name.is_none()
        &&stack.enchants.is_empty()&&stack.trim.is_none()&&stack.shulker_box.is_none()&&stack.hive_payload.is_none()&&stack.fish_bucket_health.is_none()}
pub const fn allowed(p:IVec3)->bool {p.y==90&&p.z==6&&(p.x==2||p.x==5||p.x==8||p.x==11)}
pub fn positions()->[IVec3;4]{[IVec3::new(2,90,6),IVec3::new(5,90,6),IVec3::new(8,90,6),IVec3::new(11,90,6)]}
pub fn block_count(w:&crate::world::World)->usize{
    w.chunks().filter(|c|c.edited).map(|c|c.blocks().iter().filter(|&&id|reserved(id)).count()).sum()
}
pub fn no_extra_carriers(w:&crate::world::World)->bool{crate::save::private_station_no_extra_claims(w)}
pub fn valid_world(w:&crate::world::World)->bool{
    no_extra_carriers(w)&&w.seed==SEED&&w.dimension==crate::dimension::Dimension::Overworld
        &&positions().iter().filter(|&&p|reserved(w.get_block(p))).count()==block_count(w)
        &&(!runtime_active()||room_valid(w))
}
pub fn placement(yaw:f32)->Option<BlockId>{Some(id(State::placed_by(Some(Facing::from_java_yaw(180.-yaw.to_degrees())?))))}
pub fn shape_at(block:BlockId,p:IVec3)->Option<crate::math::Aabb>{Some(state(block)?.collision_at(Vec3::new(p.x as f32,p.y as f32,p.z as f32)))}

pub fn craft_recipe()->Option<crate::crafting::Recipe>{
    #[cfg(feature="qa-stonecutter-runtime")]
    if let Some(scope)=RUNTIME.get(){return scope.data.stonecutter_acquisition.clone();}
    CRAFT.with(|r|r.borrow().clone())
}
/// Accept exactly the local Java recipe semantics, with no tag aliases or
/// arbitrary component/result changes. 1.21.1's compact ingredient
/// object and string spelling are both parsed as an exact singleton ID.
pub fn acquisition_recipe(j:&crate::vanilla_data::Json)->Option<crate::crafting::Recipe>{
    use crate::item::{ITEM_IRON_INGOT,ITEM_STONE};use crate::vanilla_data::Json;
    if j.get("type")?.as_str()? != "minecraft:crafting_shaped"{return None;}
    let result=j.get("result")?;let fields=result.as_obj()?;
    if fields.iter().filter(|(k,_)|k=="id").count()!=1||fields.iter().filter(|(k,_)|k=="count").count()>1
        ||fields.iter().any(|(k,_)|k!="id"&&k!="count")||result.get("id")?.as_str()? !="minecraft:stonecutter"
        ||result.get("count").map_or(Some(1.),Json::as_f64)?!=1.{return None;}
    let rows=j.get("pattern")?.as_arr()?;if rows.len()!=2{return None;}
    let keys=j.get("key")?.as_obj()?;if keys.len()!=2||keys[0].0==keys[1].0{return None;}
    let mut pat=Vec::with_capacity(6);
    for row in rows{
        let row=row.as_str()?;if row.chars().count()!=3{return None;}
        for ch in row.chars(){
            if ch==' '{pat.push(None);continue;}
            let k=keys.iter().find(|(name,_)|name==&ch.to_string()).map(|(_,x)|x)?;
            let item=match k{Json::Str(v)=>v.as_str(),Json::Obj(v)if v.len()==1&&v[0].0=="item"=>v[0].1.as_str()?,_=>return None};
            pat.push(Some(match item{"minecraft:stone"=>ITEM_STONE,"minecraft:iron_ingot"=>ITEM_IRON_INGOT,_=>return None}));
        }
    }
    if pat!=[None,Some(ITEM_IRON_INGOT),None,Some(ITEM_STONE),Some(ITEM_STONE),Some(ITEM_STONE)]{return None;}
    Some(crate::crafting::Recipe{name:"cortador de pedra (QA)",pattern:pat,width:3,height:2,ingredients:Vec::new(),output:ITEM,output_count:1,initial_planks:None})
}
#[test]
fn stonecutter_acquisition_exact_local_shape_components_and_output(){
    let parse=|b:&[u8]|crate::vanilla_data::parse_json(b).unwrap();
    let valid=br#"{"type":"minecraft:crafting_shaped","pattern":[" I ","SSS"],"key":{"I":{"item":"minecraft:iron_ingot"},"S":{"item":"minecraft:stone"}},"result":{"id":"minecraft:stonecutter","count":1}}"#;
    let recipe=acquisition_recipe(&parse(valid)).unwrap();assert_eq!(recipe.output,ITEM);assert_eq!(recipe.output_count,1);
    let raw=std::str::from_utf8(valid).unwrap();
    for bad in [raw.replace("minecraft:stone\"","minecraft:cobblestone\""),raw.replace("minecraft:iron_ingot","minecraft:iron_nugget"),raw.replace("SSS","S S"),raw.replace("\"count\":1","\"count\":2"),raw.replace("\"count\":1","\"count\":1,\"components\":{}"),raw.replace("minecraft:crafting_shaped","other:crafting_shaped")]{
        assert!(acquisition_recipe(&parse(bad.as_bytes())).is_none());
    }
    println!("STONECUTTER_ACQUISITION_OK exact=1 rejects=6");
}

/// Exact local Java1.21.1 single-item loot, ordinary break only; no
/// additional conditions/functions or alternate output.
pub fn exact_loot(j:&crate::vanilla_data::Json)->bool{
    let Some(fields)=j.as_obj()else{return false;};
    if fields.iter().any(|(k,_)|!matches!(k.as_str(),"type"|"pools"|"random_sequence"))||fields.iter().filter(|(k,_)|k=="type").count()!=1
        ||j.get("type").and_then(|v|v.as_str())!=Some("minecraft:block")
        ||j.get("random_sequence").is_some_and(|v|v.as_str()!=Some("minecraft:blocks/stonecutter")){return false;}
    let Some([pool])=j.get("pools").and_then(|v|v.as_arr())else{return false;};
    let Some(pf)=pool.as_obj()else{return false;};
    if pf.len()!=4||pf.iter().any(|(k,_)|!matches!(k.as_str(),"bonus_rolls"|"rolls"|"entries"|"conditions"))
        ||pool.get("bonus_rolls").and_then(|v|v.as_f64())!=Some(0.)||pool.get("rolls").and_then(|v|v.as_f64())!=Some(1.){return false;}
    let Some([condition])=pool.get("conditions").and_then(|v|v.as_arr())else{return false;};
    if condition.as_obj().is_none_or(|o|o.len()!=1)||condition.get("condition").and_then(|v|v.as_str())!=Some("minecraft:survives_explosion"){return false;}
    let Some([entry])=pool.get("entries").and_then(|v|v.as_arr())else{return false;};
    entry.as_obj().is_some_and(|o|o.len()==2)&&entry.get("type").and_then(|v|v.as_str())==Some("minecraft:item")
        &&entry.get("name").and_then(|v|v.as_str())==Some("minecraft:stonecutter")
}
pub fn exact_tool_tags(tags:&crate::vanilla_data::TagBake)->bool{
    let has=|name:&str|tags.get("block",name).map(|t|t.raw_ids.contains("stonecutter"));
    has("mineable/pickaxe")==Some(true)
        &&["mineable/axe","mineable/hoe","mineable/shovel","needs_stone_tool","needs_iron_tool","needs_diamond_tool"].into_iter().all(|n|has(n)==Some(false))
}

pub const ROOM_TABLE:IVec3=IVec3::new(3,90,3);
pub fn room_block(p:IVec3)->BlockId{
    use crate::block::{STONE,AIR,GLOWSTONE,CRAFTING_TABLE};
    if p.y==89||p.x==0||p.x==15||p.z==0||p.z==15{STONE}
    else if p.y==95{if ((p.x+p.z)&3)==0{GLOWSTONE}else{STONE}}
    else if p==ROOM_TABLE{CRAFTING_TABLE}else{AIR}
}
pub fn room_valid(w:&crate::world::World)->bool{
    (89..=95).all(|y|(0..16).all(|x|(0..16).all(|z|{
        let p=IVec3::new(x,y,z);let b=w.get_block(p);
        if allowed(p){b.is_air()||reserved(b)}else{b==room_block(p)}
    })))
}
pub fn room_player(p:Vec3)->bool{p.x.is_finite()&&p.y.is_finite()&&p.z.is_finite()&&(1.0..=15.0).contains(&p.x)&&(89.5..=95.).contains(&p.y)&&(1.0..=15.0).contains(&p.z)}

#[test]
fn stonecutter_atlas_after_exact_species_caps(){
    assert_eq!(TILES.map(|(id,_)|id),[START,START+1,START+2,START+3]);
    assert_eq!(u32::from(START),crate::texture::ATLAS_LAYERS);
    let ordinary_extra=crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA;
    assert_eq!(START,crate::texture::TILE_PORTA_FERRO_TOPO+1+ordinary_extra as u16);
    if cfg!(feature="qa-local-log-ends"){assert_eq!(crate::texture::TILE_JUNGLE_LOG_TOP,START-4-ordinary_extra as u16);assert_eq!(crate::texture::TILE_ACACIA_LOG_TOP,START-3-ordinary_extra as u16);}
    println!("STONECUTTER_CAP_ANCHOR_OK caps={} start={} base={}",crate::texture::SPECIES_LOG_END_LAYERS,START,crate::texture::ATLAS_LAYERS);
}
