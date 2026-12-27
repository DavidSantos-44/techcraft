//! Ordinary stonecutter IDs are disjoint from authenticated STC1.
//! Geometry and the represented cutting transactions reuse the audited
//! core; fallback assets are original, local assets are optional.
use crate::{block::{BlockDef,BlockId,ToolKind},item::{ItemDef,ItemId,ITEM_IRON_INGOT,ITEM_STONE},stonecutter_geometry::{Facing,State},stonecutter_core::{Catalog,Recipe},math::{IVec3,Vec3,Aabb}};
pub const ITEM:ItemId=ItemId(4194);
pub const MAPPINGS:[(BlockId,&str);4]=[(BlockId(4194),"north"),(BlockId(4195),"south"),(BlockId(4196),"east"),(BlockId(4197),"west")];
const START:u16=crate::texture::ATLAS_LAYERS as u16+9;
pub const TILES:[(u16,&str);4]=[(START,"block/stonecutter_top"),(START+1,"block/stonecutter_side"),(START+2,"block/stonecutter_bottom"),(START+3,"block/stonecutter_saw")];
pub fn state(id:BlockId)->Option<State>{Some(State{facing:match id.0{4194=>Facing::North,4195=>Facing::South,4196=>Facing::East,4197=>Facing::West,_=>return None}})}
pub fn placement(yaw:f32)->Option<BlockId>{Some(match State::placed_by(Some(Facing::from_java_yaw(180.-yaw.to_degrees())?)).facing{Facing::North=>BlockId(4194),Facing::South=>BlockId(4195),Facing::East=>BlockId(4196),Facing::West=>BlockId(4197)})}
pub fn shape_at(id:BlockId,p:IVec3)->Option<Aabb>{Some(state(id)?.collision_at(Vec3::new(p.x as f32,p.y as f32,p.z as f32)))}
pub fn blade(id:BlockId)->Option<([f32;3],[f32;3])>{Some(match state(id)?.facing{Facing::North|Facing::South=>([0.46875,0.5625,0.125],[0.53125,1.,0.875]),Facing::East|Facing::West=>([0.125,0.5625,0.46875],[0.875,1.,0.53125])})}
pub fn block_def()->BlockDef{BlockDef{name:"cortador de pedra",solid:true,opaque:false,breakable:true,colors:[[1.;3];3],alpha:1.,emission:0,light_attenuation:1,tiles:[START,START+1,START+2],hardness:3.5,preferred_tool:Some(ToolKind::Pickaxe),min_tool_tier:1,drop:Some((ITEM,1,1)),xp_drop:(0,0)}}
pub fn item_def()->ItemDef{ItemDef{id:ITEM,name:"cortador de pedra",max_stack:64,places:Some(BlockId(4194)),tool:None,armor:None,food:None,color:[1.;3],tile:START}}
pub fn craft_recipe()->crate::crafting::Recipe{crate::crafting::Recipe{name:"cortador de pedra",pattern:vec![None,Some(ITEM_IRON_INGOT),None,Some(ITEM_STONE),Some(ITEM_STONE),Some(ITEM_STONE)],width:3,height:2,ingredients:Vec::new(),output:ITEM,output_count:1,initial_planks:None}}
pub fn catalog()->Catalog{
    if let Some(local)=crate::vanilla_data::global().map(|d|&d.stonecutting).filter(|c|!c.is_empty()){return local.clone();}
    let mut cat=Catalog::default();
    for (a,b,n) in [("stone","stone_bricks",1),("cobblestone","cobblestone_wall",1),("end_stone","end_stone_bricks",1),("purpur_block","purpur_pillar",1),("purpur_block","purpur_slab",2),("purpur_block","purpur_stairs",1)]{
        let text=format!(r#"{{"type":"minecraft:stonecutting","ingredient":{{"item":"minecraft:{a}"}},"result":{{"id":"minecraft:{b}","count":{n}}}}}"#);
        cat.insert(Recipe::from_java_json(&crate::vanilla_data::parse_json(text.as_bytes()).unwrap()).unwrap());
    }
    cat
}
pub fn append_atlas(out:&mut Vec<u8>){
    let size=crate::texture::TILE_SIZE;
    assert_eq!(out.len(),START as usize*(size*size*4)as usize);
    for layer in 0..4{
        for y in 0..size{for x in 0..size{
            let k=((x/4).wrapping_mul(19)^(y/4).wrapping_mul(37))as u8%18;
            let c=match layer{
                0=>[146+k,146+k,142+k,255],
                1=>{if y<size/5{[130+k,132+k,129+k,255]}else{[92+k,94+k,90+k,255]}},
                2=>[104+k,104+k,99+k,255],
                _=>[188+k,190+k,194+k,255],
            };out.extend_from_slice(&c);
        }}
    }
}
