//! Private test process only. No runtime executable, no default registration.
//! Numeric IDs quarantined to this authenticated synthetic fixture.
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
    static PRIVATE_READ: Cell<bool>=const{Cell::new(false)};
}
pub struct Scope;
impl Drop for Scope{
    fn drop(&mut self){CATALOG.with(|s|*s.borrow_mut()=None);ROOT.with(|s|*s.borrow_mut()=None);assert!(!private_read());}
}
impl Scope {
    pub fn enter(root:&Path)->Result<Self,String>{
        let root=root.canonicalize().map_err(|e|e.to_string())?;
        if std::fs::read(root.join("STONECUTTER-QA.txt")).ok().as_deref()!=Some(MARKER.as_bytes()){return Err("marker".into());}
        if active(){return Err("nested scope".into());}
        ROOT.with(|s|*s.borrow_mut()=Some(root.clone()));
        let guard=Self;
        let pack=crate::texpack::load_from_path(&root)?;
        let data=crate::vanilla_data::load_from_path(&root)?;
        // No fallback art: four exact local names and all model states.
        if TILES.iter().any(|&(t,_)|pack.tile(t).is_none())||pack.hud().stonecutter_panel.is_none()
            ||MAPPINGS.iter().any(|&(id,_)|data.models.quads(id).is_none_or(|q|q.is_empty()||q.iter().any(|q|!TILES.iter().any(|(t,_)|*t==q.tile))))
            ||data.stonecutting.is_empty(){return Err("incomplete local asset/recipe evidence".into());}
        CATALOG.with(|s|*s.borrow_mut()=Some(data.stonecutting));
        Ok(guard)
    }
}
pub fn active()->bool{ROOT.with(|s|s.borrow().is_some())}
pub fn private_read()->bool{PRIVATE_READ.with(|s|s.get())}
pub fn with_private_read<T>(f:impl FnOnce()->T)->T{
    struct Reset;impl Drop for Reset{fn drop(&mut self){PRIVATE_READ.with(|s|s.set(false));}}
    assert!(active()&&!private_read());PRIVATE_READ.with(|s|s.set(true));let _reset=Reset;f()
}
pub fn matches(path:&Path)->bool {
    ROOT.with(|s|{
        let r=s.borrow();let Some(root)=r.as_ref()else{return false;};
        path.file_name().and_then(|n|n.to_str())==Some("mundo.dvxl")
            &&path.parent().and_then(|p|p.canonicalize().ok()).as_ref()==Some(&root.join("world"))
            &&std::fs::read(root.join("STONECUTTER-QA.txt")).ok().as_deref()==Some(MARKER.as_bytes())
    })
}
pub fn catalog()->Option<Catalog>{CATALOG.with(|s|s.borrow().clone())}
pub const fn reserved(id:BlockId)->bool{ id.0>=3700&&id.0<=3703 }
pub fn state(id:BlockId)->Option<State>{
    if !active(){return None;}
    Some(State{facing:match id.0{3700=>Facing::North,3701=>Facing::South,3702=>Facing::East,3703=>Facing::West,_=>return None}})
}
pub fn id(state:State)->BlockId{match state.facing{Facing::North=>BlockId(3700),Facing::South=>BlockId(3701),Facing::East=>BlockId(3702),Facing::West=>BlockId(3703)}}
pub fn block_def()->BlockDef{
    BlockDef{name:"cortador de pedra (QA)",solid:true,opaque:false,breakable:false,colors:[[1.;3];3],
        alpha:1.,emission:0,light_attenuation:1,tiles:[START,START+1,START+2],hardness:-1.,
        preferred_tool:None,min_tool_tier:0,drop:None,xp_drop:(0,0)}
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
pub fn no_extra_carriers(w:&crate::world::World)->bool{
    w.farm_records().is_empty()&&w.armor_stands().is_empty()&&w.horse_records().is_empty()
        &&w.boat_records().is_empty()&&w.cart_records().is_empty()&&w.falling_records().is_empty()
        &&w.villager_farm.is_none()
}
pub fn valid_world(w:&crate::world::World)->bool{
    no_extra_carriers(w)&&w.seed==SEED&&w.dimension==crate::dimension::Dimension::Overworld
        &&positions().iter().filter(|&&p|reserved(w.get_block(p))).count()==block_count(w)
}
pub fn placement(yaw:f32)->Option<BlockId>{Some(id(State::placed_by(Some(Facing::from_java_yaw(180.-yaw.to_degrees())?))))}
pub fn shape_at(block:BlockId,p:IVec3)->Option<crate::math::Aabb>{Some(state(block)?.collision_at(Vec3::new(p.x as f32,p.y as f32,p.z as f32)))}
