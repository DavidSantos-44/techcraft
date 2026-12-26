//! Native hay bale. Three physical axis states share one inventory item.
//! Fallback artwork is original; exact local art is imported only at runtime.
use crate::{block::{BlockDef,BlockId,ToolKind},item::{ItemDef,ItemId},texture};
pub const ITEM:ItemId=ItemId(4200);
pub const NAME:&str="fardo de feno";
pub const TOP:u16=texture::ATLAS_LAYERS as u16+18;
pub const MAPPINGS:[(BlockId,&str);3]=[(BlockId(4200),"x"),(BlockId(4201),"y"),(BlockId(4202),"z")];
pub fn axis(id:BlockId)->Option<u8>{
    let n=id.0.checked_sub(MAPPINGS[0].0.0)?;
    (n<3).then_some(n as u8)
}
pub fn block(axis:u8)->BlockId{MAPPINGS[usize::from(axis)].0}
pub fn face_tile(id:BlockId,face_axis:usize)->Option<u16>{
    let axis=usize::from(axis(id)?);
    Some(if axis==face_axis{TOP}else{texture::TILE_STRAW})
}
pub fn grain_uv(id:BlockId,face_axis:usize,p:[f32;3])->Option<[f32;2]>{
    let axis=usize::from(axis(id)?);
    if axis==1||axis==face_axis||face_axis>2{return None;}
    Some([p[3-axis-face_axis],-p[axis]])
}
/// Raw landing multiplier; apply before rounding and before armor/effects.
#[cfg(feature="qa-hay-interactions")]
pub(crate) fn signal_support(world:&crate::world::World,pos:crate::math::IVec3)->bool{
    let below=pos+crate::math::IVec3::new(0,-1,0);
    world.is_resident(below)&&axis(world.get_block(below)).is_some()
}
pub fn fall_damage(distance_after_jump_boost:f32)->f32{
    ((distance_after_jump_boost-3.)*0.2).ceil().max(0.)
}
pub fn block_def()->BlockDef{
    BlockDef{name:NAME,solid:true,opaque:true,breakable:true,colors:[[1.;3];3],alpha:1.,emission:0,
        light_attenuation:15,tiles:[TOP,texture::TILE_STRAW,TOP],hardness:0.5,
        preferred_tool:Some(ToolKind::Hoe),min_tool_tier:0,drop:Some((ITEM,1,1)),xp_drop:(0,0)}
}
pub fn item_def()->ItemDef{
    ItemDef{id:ITEM,name:NAME,max_stack:64,places:Some(block(1)),tool:None,armor:None,food:None,color:[1.;3],tile:TOP}
}
pub fn append_atlas(out:&mut Vec<u8>){
    let size=texture::TILE_SIZE;assert_eq!(out.len(),usize::from(TOP)*(size*size*4) as usize);
    // Original stylized straw ends, not sampled from a client asset.
    for y in 0..size{for x in 0..size{
        let cell=(x/4).wrapping_mul(47)^(y/4).wrapping_mul(73);
        let k=(cell%49)as u8;
        let edge=x%4==0||y%4==0;
        let color=if edge{[112+k,84+k,20+k/3,255]}else{[169+k,130+k,38+k/2,255]};
        out.extend_from_slice(&color);
    }}
}
#[test]
fn hay_native_registry_and_crafting(){
    use crate::{block::{BlockRegistry,is_full_cube},item::{ItemRegistry,ItemStack,ITEM_WHEAT},crafting::{CraftingGrid,recipes}};
    let blocks=BlockRegistry::new();let items=ItemRegistry::new();
    assert_eq!(items.ids().filter(|id|*id==ITEM).count(),1);
    assert_eq!(items.get(ITEM).unwrap().places,Some(block(1)));
    for a in 0..3u8{
        let id=block(a);assert_eq!(axis(id),Some(a));assert_eq!(items.item_for_block(id),Some(ITEM));
        assert!(is_full_cube(id));let def=blocks.get(id);assert_eq!(def.drop,Some((ITEM,1,1)));
        assert_eq!(def.preferred_tool,Some(ToolKind::Hoe));assert_eq!(def.min_tool_tier,0);
        for f in 0..3{assert_eq!(face_tile(id,f),Some(if f==usize::from(a){TOP}else{texture::TILE_STRAW}));}
        assert_eq!(crate::vanilla_loot::block_state_props(id),vec![("axis",MAPPINGS[usize::from(a)].1)]);
    }
    assert_eq!(axis(BlockId(4199)),None);assert_eq!(axis(BlockId(4203)),None);
    let recipes=recipes();let mut grid=CraftingGrid::new(3,3);
    for cell in &mut grid.cells{*cell=Some(ItemStack::new(&items,ITEM_WHEAT,2));}
    let original=grid.clone();assert_eq!(grid.preview(&recipes,&items).unwrap().item,ITEM);assert_eq!(grid,original);
    let result=grid.craft_once(&recipes,&items).unwrap();assert_eq!(result.item,ITEM);assert_eq!(result.count,1);
    assert!(grid.cells.iter().all(|c|c.unwrap().count==1));
    let mut inv=CraftingGrid::new(2,2);inv.cells[3]=Some(result);
    let wheat=inv.craft_once(&recipes,&items).unwrap();assert_eq!(wheat.item,ITEM_WHEAT);assert_eq!(wheat.count,9);assert!(inv.cells.iter().all(Option::is_none));
    assert_eq!(crate::vanilla_data::IdResolver::new().item("minecraft:hay_block"),Some(ITEM));
    assert_eq!(crate::texpack::tile_for_texture_path("block/hay_block_top"),Some(TOP));
    let bytes=texture::generate_atlas();assert_eq!(bytes.len(),(texture::atlas_layers()*texture::TILE_SIZE*texture::TILE_SIZE*4)as usize);
    println!("HAY_NATIVE_CORE_OK axes=3 faces=9 recipes=2 wheat_debit=9 wheat_return=9 local_mapping=1 atlas_append=1");
}

#[test]
fn hay_native_mesh_separate_axis_caps(){
    use crate::{block::{BlockRegistry,AIR},chunk::{Chunk,ChunkPos},meshing::mesh_chunk};
    for a in 0..3u8{
        let mut c=Chunk::new(ChunkPos::new(0,0));c.set(8,160,8,block(a));
        let mesh=mesh_chunk(&c,&BlockRegistry::new(),|_|AIR,|_|(15,0));
        assert_eq!(mesh.quad_count(),6);
        assert_eq!(mesh.vertices.len(),24);
        for v in mesh.vertices{
            let cap=v.normal[usize::from(a)].abs()==1.;
            assert_eq!(v.tile,u32::from(if cap{TOP}else{texture::TILE_STRAW}));
        }
    }
    assert_eq!(fall_damage(3.),0.);assert_eq!(fall_damage(8.),1.);assert_eq!(fall_damage(8.01),2.);
    println!("HAY_NATIVE_MESH_OK axes=3 quads=18 caps=6 raw_fall=3");
}

#[cfg(all(test,feature="qa-hay-interactions"))]
#[test]
fn hay_native_compost_and_banjo_live_registry(){
    use crate::{composter::{Attempt,PlayerUse},math::IVec3,world::World,item::{ItemRegistry,ItemStack},block::{COMPOSTER,AIR},note_block::{self,Instrument}};
    let mut world=World::new(7);let pos=IVec3::new(8,170,8);
    world.set_block_quiet(pos,COMPOSTER);let reg=ItemRegistry::new();
    assert_eq!(crate::composter::chance(ITEM),Some(0.85_f32));
    for a in 0..3{assert_eq!(note_block::selected(block(a),AIR),Some(Instrument::Banjo));}
    let mut stack=Some(ItemStack::new(&reg,ITEM,3));
    assert!(matches!(world.common_composter_use(pos,&mut stack,&reg,false,||panic!("first drew RNG")),PlayerUse::Success{debit:true,raised:Some(true),..}));
    assert_eq!(world.common_composter_state(pos).unwrap().level(),1);assert_eq!(stack.unwrap().count,2);
    let bound=f64::from(0.85_f32);
    assert!(matches!(world.common_composter_use(pos,&mut stack,&reg,false,||bound),PlayerUse::Success{debit:true,raised:Some(false),..}));
    assert_eq!(world.common_composter_state(pos).unwrap().level(),1);assert_eq!(stack.unwrap().count,1);
    assert_eq!(world.common_composter_hopper_in(pos,IVec3::new(0,1,0),&mut stack,&reg,||f64::from_bits(bound.to_bits()-1)),Attempt::Accepted{raised:true});
    assert_eq!(world.common_composter_state(pos).unwrap().level(),2);assert!(stack.is_none());
    println!("HAY_NATIVE_INTERACTIONS_OK first_no_rng=1 exact_threshold_fail=1 hopper_below_threshold=1 debit=3 banjo_axes=3");
}
