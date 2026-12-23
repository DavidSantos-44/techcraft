//! QA-only split of regular stone from the visually smooth legacy slab.
//! Mojang Java Village & Pillage 1.14: old slabs became smooth stone
//! slabs without visual change, and separately added regular slabs.
//! Runtime registration only in authenticated T with its own capability.
//! Outside that process all reserved IDs remain absent.
use crate::block::BlockId;
pub const BOTTOM:BlockId=BlockId(990);
pub const TOP:BlockId=BlockId(991);
pub const DOUBLE:BlockId=BlockId(992);
pub const ITEM:crate::item::ItemId=crate::item::ItemId(974);
pub const REGULAR_NAME:&str="laje de pedra comum";
pub const SMOOTH_NAME:&str="laje de pedra lisa";
pub fn enabled()->bool{
    #[cfg(not(feature="qa-regular-stone-slab"))]{false}
    #[cfg(feature="qa-regular-stone-slab")]{
        #[cfg(test)]
        if std::env::var_os("TECHCRAFT_QA_REGULAR_SLAB").is_none()&&std::env::var_os("TECHCRAFT_QA_REGULAR_SLAB_ROOT").is_none(){return true;}
        crate::launch_root::authenticated_regular_slab_scope()
    }
}
pub const fn raw_state(id:BlockId)->Option<u8>{
    if id.0>=BOTTOM.0&&id.0<=DOUBLE.0{Some((id.0-BOTTOM.0)as u8)}else{None}
}
pub fn state(id:BlockId)->Option<u8>{raw_state(id).filter(|_|enabled())}
pub fn block(half:u8)->Option<BlockId>{
    if !enabled(){return None;}
    match half{0=>Some(BOTTOM),1=>Some(TOP),2=>Some(DOUBLE),_=>None}
}
/// Same dry slab geometry as the existing placement solver. Only
/// regular stone can combine; smooth stone and all other variants
/// never enter this route.
pub fn merge(world:&mut crate::world::World,pos:crate::math::IVec3,face_y:i32,frac_y:f32)->bool{
    let Some(half)=state(world.get_block(pos))else{return false;};
    if !(half==0&&(face_y>0||(face_y==0&&frac_y>=0.5))
        ||half==1&&(face_y<0||(face_y==0&&frac_y<0.5))){return false;}
    world.set_block(pos,DOUBLE);true
}

#[cfg(all(test,feature="qa-regular-stone-slab"))]
mod tests{
    use super::*;
    use crate::{block::{self,BlockRegistry,AIR,STONE_SLAB_BOTTOM,STONE_SLAB_TOP,STONE_SLAB_DOUBLE},
        item::{ItemRegistry,ITEM_STONE_SLAB,ITEM_STONE,ITEM_SMOOTH_STONE},math::IVec3,
        world::World,crafting::{recipes,find_recipe},texture::{TILE_STONE,TILE_SMOOTH_STONE,TILE_SMOOTH_STONE_SLAB_SIDE}};
    #[test]
    fn regular_stone_slab_java_recipe_shapes_models_and_merge(){
        let reg=BlockRegistry::new();let items=ItemRegistry::new();
        assert_eq!(reg.len(),993);
        for raw in 941..=989{if raw!=946||!crate::block::qa_redstone_block_enabled(){assert_eq!(reg.get(BlockId(raw)),reg.get(AIR));}}
        let old=[STONE_SLAB_BOTTOM,STONE_SLAB_TOP,STONE_SLAB_DOUBLE];
        for (half,new) in [BOTTOM,TOP,DOUBLE].into_iter().enumerate(){
            assert_eq!(block(half as u8),Some(new));assert_eq!(state(new),Some(half as u8));
            assert_eq!(block::slab_half(new),Some(half as u8));assert_eq!(block::shape_boxes(new),block::shape_boxes(old[half]));
            assert_eq!(block::is_full_cube(new),half==2);assert_eq!(reg.get(new).solid,true);
            assert_eq!(reg.get(new).opaque,half==2);
            assert_eq!(reg.get(new).tiles,[TILE_STONE;3]);
            let count=if half==2{2}else{1};
            assert_eq!(reg.get(new).drop,Some((ITEM,count,count)));
            assert_eq!(reg.get(old[half]).drop,Some((ITEM_STONE_SLAB,count,count)));
            assert_eq!(items.item_for_block(new),Some(ITEM));assert_eq!(items.pick_item_for_block(new),Some(ITEM));
            assert_eq!(items.pick_item_for_block(old[half]),Some(ITEM_STONE_SLAB));
            assert_eq!(crate::vanilla_loot::block_vanilla_id(new),Some("stone_slab"));
            assert_eq!(crate::vanilla_loot::block_vanilla_id(old[half]),Some("smooth_stone_slab"));
            assert_eq!(crate::vanilla_loot::block_state_props(new),vec![("type",["bottom","top","double"][half]),("waterlogged","false")]);
        }
        assert_eq!(reg.get(STONE_SLAB_BOTTOM).tiles,[TILE_SMOOTH_STONE,TILE_SMOOTH_STONE_SLAB_SIDE,TILE_SMOOTH_STONE]);
        assert_eq!(items.get(ITEM).unwrap().places,Some(BOTTOM));assert_eq!(items.get(ITEM_STONE_SLAB).unwrap().places,Some(STONE_SLAB_BOTTOM));
        assert_eq!(items.get(ITEM).unwrap().name,REGULAR_NAME);assert_eq!(items.get(ITEM_STONE_SLAB).unwrap().name,SMOOTH_NAME);
        let r=recipes();for (input,output) in [(ITEM_STONE,ITEM),(ITEM_SMOOTH_STONE,ITEM_STONE_SLAB)]{
            let recipe=find_recipe(&r,&[Some(input);3],3,1).unwrap();assert_eq!((recipe.output,recipe.output_count),(output,6));
        }
        assert!(find_recipe(&r,&[Some(ITEM_STONE),Some(ITEM_SMOOTH_STONE),Some(ITEM_STONE)],3,1).is_none());
        assert!(!find_recipe(&r,&[Some(ITEM_STONE);2],2,1).is_some_and(|r|r.output==ITEM||r.output==ITEM_STONE_SLAB));
        let p=IVec3::new(8,150,8);let mut w=World::new(28441);
        for half in [BOTTOM,TOP]{
            for (face,frac,expected) in [(1,0.5,half==BOTTOM),(-1,0.5,half==TOP),(0,0.49,half==TOP),(0,0.5,half==BOTTOM)]{
                w.set_block_quiet(p,half);assert_eq!(merge(&mut w,p,face,frac),expected);
                assert_eq!(w.get_block(p),if expected{DOUBLE}else{half});
            }
        }
        for other in old{w.set_block_quiet(p,other);assert!(!merge(&mut w,p,1,0.5));assert_eq!(w.get_block(p),other);}
        w.set_block_quiet(p,BOTTOM);assert!(!crate::building::try_merge_slab(&mut w,p,true,1,0.5));assert_eq!(w.get_block(p),BOTTOM);
        assert!(crate::vanilla_model::block_mappings().iter().any(|m|m.block==BOTTOM));
        println!("REGULAR_SLAB_CORE_OK old=3 new=3 recipes=2 yields=6 merge_cases=8 cross_refused=4 geometry=3 texture=stone old_texture=smooth holes={}",if crate::block::qa_redstone_block_enabled(){48}else{49});
    }
}
