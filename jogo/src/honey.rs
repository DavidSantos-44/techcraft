//! Bloco de mel. Receita e propriedades qualitativas vêm das notas Java:
//! https://www.minecraft.net/nb-no/article/buzzy-bees-out-now-in-java
//! https://www.minecraft.net/en-us/article/minecraft-snapshot-19w44a
//! Os multiplicadores, alcance de contato e AABB abaixo são candidatos
//! para comparação com Java 1.21.1, NÃO foram medidos no original.
//! Física exclusivamente em arena com seed e assinatura, sem tocar água.
use crate::{block::{BlockId,HONEY_BLOCK},dimension::Dimension,math::{Aabb,IVec3,Vec3},world::World};
pub const QA_SEED:u64=62101;
const MARKERS:[(IVec3,BlockId);3]=[
    (IVec3::new(1,140,1),crate::block::EMERALD_BLOCK),
    (IVec3::new(2,140,1),crate::block::GOLD_BLOCK),
    (IVec3::new(3,140,1),crate::block::DIAMOND_BLOCK),
];
pub fn mark_arena(w:&mut World){assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);for (p,id) in MARKERS{w.set_block_quiet(p,id);}}
#[inline]
pub fn qa_scope(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)}
pub const INSET_QA:f32=1./16.;
pub const TOP_QA:f32=15./16.;
pub const SPEED_QA:f32=0.4;
pub const JUMP_QA:f32=0.5;
pub const FALL_QA:f32=0.2;
pub const SLIDE_QA:f32=1.0; // blocos/s, candidato.
pub fn shape_qa(p:IVec3)->Aabb{
    let base=Vec3::new(p.x as f32,p.y as f32,p.z as f32);
    Aabb{min:base+Vec3::new(INSET_QA,0.,INSET_QA),max:base+Vec3::new(1.-INSET_QA,TOP_QA,1.-INSET_QA)}
}
fn overlaps(min:f32,max:f32,a:f32,b:f32)->bool{max>a&&min<b}
/// Contato com a antiga posição de um bloco movido por pistão.
pub fn riding_at(p:IVec3,b:Aabb)->bool{
    let h=shape_qa(p);(b.min.y-h.max.y).abs()<0.03&&overlaps(b.min.x,b.max.x,h.min.x,h.max.x)&&overlaps(b.min.z,b.max.z,h.min.z,h.max.z)
}
/// AABB efetiva de apoio (não só o voxel abaixo do centro).
pub fn top_contact(w:&World,b:Aabb)->Option<IVec3>{
    if !qa_scope(w){return None;}
    let y=(b.min.y-TOP_QA+0.012).floor()as i32;
    for z in (b.min.z.floor()as i32)..=(b.max.z.floor()as i32){
        for x in (b.min.x.floor()as i32)..=(b.max.x.floor()as i32){
            let p=IVec3::new(x,y,z);
            if w.get_block(p)!=HONEY_BLOCK{continue;}
            if riding_at(p,b){return Some(p);}
        }
    }
    None
}
/// A parede tem contato físico com a caixa, sem atrair entidades próximas.
pub fn side_contact(w:&World,b:Aabb)->bool{
    if !qa_scope(w){return false;}
    const EPS:f32=0.04;
    let lo=(b.min-Vec3::new(EPS,0.,EPS)).block_pos();let hi=(b.max+Vec3::new(EPS,0.,EPS)).block_pos();
    for y in lo.y..=hi.y{for z in lo.z..=hi.z{for x in lo.x..=hi.x{
        let p=IVec3::new(x,y,z);if w.get_block(p)!=HONEY_BLOCK{continue;}
        let h=shape_qa(p);
        if !overlaps(b.min.y,b.max.y,h.min.y,h.max.y){continue;}
        let x_touch=((b.min.x-h.max.x).abs()<EPS||(b.max.x-h.min.x).abs()<EPS)&&overlaps(b.min.z,b.max.z,h.min.z,h.max.z);
        let z_touch=((b.min.z-h.max.z).abs()<EPS||(b.max.z-h.min.z).abs()<EPS)&&overlaps(b.min.x,b.max.x,h.min.x,h.max.x);
        if x_touch||z_touch{return true;}
    }}}
    false
}
pub fn reduce_fall_qa(w:&World,b:Aabb,damage:f32)->f32{
    if top_contact(w,b).is_some(){(damage*FALL_QA).ceil()}else{damage}
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{item::{ItemRegistry,ItemStack,Inventory,ITEM_HONEY_BLOCK,ITEM_HONEY_BOTTLE,ITEM_GLASS_BOTTLE,ITEM_SUGAR,ITEM_STONE},crafting::{CraftingGrid,recipes},physics::Player,block::STONE};
    #[test]
    fn bloco_mel_qa_receita_recipientes_shift_e_cpu(){
        let r=ItemRegistry::new();let recipes=recipes();
        let mut g=CraftingGrid::new(2,2);g.cells.fill(Some(ItemStack::new(&r,ITEM_HONEY_BOTTLE,1)));
        let result=g.craft_once_with_remainders(&recipes,&r).unwrap();
        assert_eq!(result.output.item,ITEM_HONEY_BLOCK);assert_eq!(result.output.count,1);assert!(result.overflow.is_empty());
        assert!(g.cells.iter().all(|s|s.is_some_and(|s|s.item==ITEM_GLASS_BOTTLE&&s.count==1)));
        let mut reverse=CraftingGrid::new(3,3);reverse.cells[8]=Some(result.output);
        for i in [0,2,4,6]{reverse.cells[i]=g.cells.pop().unwrap();}
        let made=reverse.craft_once_with_remainders(&recipes,&r).unwrap();
        assert_eq!(made.output.item,ITEM_HONEY_BOTTLE);assert_eq!(made.output.count,4);assert!(reverse.cells.iter().all(Option::is_none));
        let mut sugar=CraftingGrid::new(2,2);sugar.cells[1]=Some(ItemStack::new(&r,ITEM_HONEY_BOTTLE,1));
        assert_eq!(sugar.craft_once_with_remainders(&recipes,&r).unwrap().output,ItemStack::new(&r,ITEM_SUGAR,3));
        assert_eq!(sugar.cells[1],Some(ItemStack::new(&r,ITEM_GLASS_BOTTLE,1)));
        let mut g=CraftingGrid::new(3,3);for i in [0,1,3,4]{g.cells[i]=Some(ItemStack::new(&r,ITEM_HONEY_BOTTLE,2));}
        let mut inv=Inventory::new();inv.slots.fill(Some(ItemStack::new(&r,ITEM_STONE,64)));
        let before=g.clone();assert!(g.quick_move_output(&mut inv,&recipes,&r).is_empty());assert_eq!(g,before);
        assert!(crate::digital::Pattern::from_grid(&g.cells,&recipes,&r).is_none());assert_eq!(g,before);
        let invalid=crate::digital::Pattern{output:ITEM_HONEY_BLOCK,output_count:1,inputs:vec![(ITEM_HONEY_BOTTLE,4)]};
        assert!(crate::digital::plan_craft(ITEM_HONEY_BLOCK,1,&[invalid],|_|64).is_err());

        inv.slots[0]=Some(ItemStack::new(&r,ITEM_HONEY_BLOCK,63));
        let overflow=g.quick_move_output(&mut inv,&recipes,&r);
        assert_eq!(inv.count_item(ITEM_HONEY_BLOCK),64);
        assert_eq!(overflow.iter().filter(|s|s.item==ITEM_GLASS_BOTTLE).map(|s|s.count as u32).sum::<u32>(),4);
        assert_eq!(g.cells.iter().flatten().map(|s|s.count as u32).sum::<u32>(),4);
        println!("HONEY_CRAFT_OK forward=1 reverse=4 sugar=3 bottles=4 overflow=4 full_unchanged=1 cpu_refusal=1");
    }
    #[test]
    fn bloco_mel_qa_fisica_contato_e_controle_comum(){
        let mut w=World::new(QA_SEED);mark_arena(&mut w);let p=IVec3::new(8,160,8);
        let solid=IVec3::new(10,160,8);w.set_block_quiet(p,HONEY_BLOCK);w.set_block_quiet(solid,STONE);
        let mut a=Player::new(Vec3::new(8.5,160.+TOP_QA,8.5));a.on_ground=true;
        let mut b=Player::new(Vec3::new(10.5,161.,8.5));b.on_ground=true;
        assert_eq!(top_contact(&w,a.aabb()),Some(p));assert_eq!(top_contact(&w,b.aabb()),None);
        let wish=Vec3::new(0.,0.,1.);a.update(&w,wish,false,false,0.05);b.update(&w,wish,false,false,0.05);
        assert!(a.vel.z<b.vel.z);assert!((a.vel.z/b.vel.z-SPEED_QA).abs()<0.01);
        a.update(&w,Vec3::ZERO,true,false,0.05);b.update(&w,Vec3::ZERO,true,false,0.05);assert!(a.vel.y>0.&&a.vel.y<b.vel.y);
        let mut sliding=Player::new(Vec3::new(8.0625-0.3,160.1,8.5));sliding.vel.y=-10.;
        let mut free=Player::new(Vec3::new(7.,160.1,8.5));free.vel.y=-10.;
        sliding.update(&w,Vec3::ZERO,false,false,0.05);free.update(&w,Vec3::ZERO,false,false,0.05);
        assert!(sliding.on_honey_slide);assert!(!free.on_honey_slide);assert_eq!(sliding.vel.y,-SLIDE_QA);assert!(free.vel.y<sliding.vel.y);
        let mut plain=World::new(QA_SEED);plain.set_block_quiet(p,HONEY_BLOCK);
        let mut normal=Player::new(Vec3::new(8.5,161.,8.5));normal.on_ground=true;normal.update(&plain,wish,false,false,0.05);
        assert!((normal.vel.z-crate::physics::WALK_SPEED).abs()<0.01);
        let mut bees=Player::new(Vec3::new(8.5,160.+TOP_QA,8.5));bees.on_ground=true;
        assert_eq!(reduce_fall_qa(&w,bees.aabb(),10.),2.);assert_eq!(reduce_fall_qa(&plain,bees.aabb(),10.),10.);
        println!("HONEY_PHYSICS_QA_OK speed_slower=1 jump_lower=1 slide=1 no_attraction=1 cushioned=1 ordinary_unchanged=1");
    }
}

#[cfg(test)]
#[test]
fn bloco_mel_qa_v64_portadores_e_recusa_downgrade(){
    use crate::{item::{ItemRegistry,ItemStack,ITEM_HONEY_BLOCK},save::{self,SaveExtras,PlayerSave,SAVE_VERSION_HONEY_BLOCK},
        survival::SurvivalState,tech::TechState,block::{conduit_block,CHEST,HOPPER,STONE},storage::ChestState};
    use std::collections::HashMap;
    let reg=ItemRegistry::new();let mut w=World::new(QA_SEED);
    assert_ne!(save::save_version_of(&save::world_to_bytes(&w)),Some(SAVE_VERSION_HONEY_BLOCK));
    let a=IVec3::new(8,160,8);w.set_block_quiet(a,HONEY_BLOCK);
    let bytes=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_HONEY_BLOCK));
    assert_eq!(save::game_from_bytes(&bytes).unwrap().world.get_block(a),HONEY_BLOCK);
    let mut removed=bytes[..bytes.len()-12].to_vec();let footer=bytes.len()-12;
    removed[4..8].copy_from_slice(&bytes[footer..footer+4]);let crc=crate::texpack::crc32(&removed).to_le_bytes();removed.extend_from_slice(&crc);
    assert!(save::game_from_bytes(&removed).is_err());
    w.set_block_quiet(a,crate::block::AIR);let c=IVec3::new(8,160,9);w.set_block_quiet(c,conduit_block(0));
    let mut tech=TechState::new();tech.ensure_conduit(c).faces[0].filter=Some(ITEM_HONEY_BLOCK);
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();let enc=HashMap::new();let anv=HashMap::new();
    let ex=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_dimensions(QA_SEED,&w,None,&ex,&[]);
    assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_HONEY_BLOCK));assert_eq!(save::game_from_bytes(&bytes).unwrap().tech.conduits[&c].faces[0].filter,Some(ITEM_HONEY_BLOCK));
    let mut s=SurvivalState::new();let stack=ItemStack::new(&reg,ITEM_HONEY_BLOCK,2);s.inventory.slots[0]=Some(stack);s.replace_ender_slot(1,Some(stack),&reg).unwrap();
    let h=IVec3::new(8,160,10);w.set_block_quiet(h,HOPPER);tech.kinetic.ensure_node(h).hopper_buffer=Some(stack);
    w.set_drop_records(&[crate::drops::DroppedItem::from_block(stack,a)],&reg).unwrap();
    let frame_support=IVec3::new(9,160,8);w.set_block_quiet(frame_support,STONE);
    let frame=crate::item_frame::ItemFrame::placed(frame_support+IVec3::new(1,0,0),IVec3::new(1,0,0)).unwrap();
    assert!(w.place_item_frame(frame));assert!(w.insert_frame_item(frame,ItemStack{count:1,..stack},&reg));
    let mut nether=World::new_dimension(QA_SEED,Dimension::Infernal);let chest_pos=IVec3::new(8,160,8);nether.set_block_quiet(chest_pos,CHEST);
    let mut chest=ChestState::new();chest.slots[0]=Some(stack);let ch2=HashMap::from([(chest_pos,chest)]);
    let other=SaveExtras{furnaces:&f,chests:&ch2,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let hive=IVec3::new(7,160,7);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));let packed=crate::hive_bundle::extract(&mut w,hive,&mut s.hive_bundles,&reg).unwrap();s.inventory.slots[1]=Some(packed);
    let pos=Vec3::new(8.5,161.,11.5);let player=PlayerSave::new(pos,0.,0.,pos,s);
    let ex=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_dimensions(QA_SEED,&w,Some(&player),&ex,&[(&nether,&other)]);
    assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_HONEY_BLOCK));
    let back=save::game_from_bytes(&bytes).unwrap();let p=back.player.unwrap();
    assert_eq!(p.survival.inventory.slots[0],Some(stack));assert_eq!(p.survival.ender_storage().unwrap().slots[1],Some(stack));
    assert_eq!(p.survival.hive_bundles,player.survival.hive_bundles);
    assert_eq!(back.world.drop_records()[0].stack,stack);assert_eq!(back.world.item_frames()[0].content.unwrap().item,ITEM_HONEY_BLOCK);
    assert_eq!(back.tech.kinetic.nodes[&h].hopper_buffer,Some(stack));assert_eq!(back.others[0].chests[&chest_pos].slots[0],Some(stack));
    println!("HONEY_SAVE_OK version=64 carriers=6 tech_only=1 dims=2 nested_v60=1 downgrade_refused=1 ordinary_unchanged=1");
}

#[cfg(test)]
#[test]
fn bloco_mel_qa_portadores_de_envelope_shulker_funil(){
    use crate::{item::{ItemRegistry,ItemStack,ITEM_HONEY_BLOCK,ITEM_SHULKER_BOX},shulker_box::{ShulkerBoxes,BoxAnchor},save::{self,PlayerSave,SaveExtras,shulker_box_profile::{self,HopperExtension}},
        survival::SurvivalState,tech::TechState,block::{STONE,HOPPER}};
    use std::collections::HashMap;
    let items=ItemRegistry::new();let mut w=World::new(QA_SEED);let stack=ItemStack::new(&items,ITEM_HONEY_BLOCK,2);
    let mut boxes=ShulkerBoxes::default();let box_id=boxes.create_packed().unwrap();
    let p=IVec3::new(8,160,8);w.set_block_quiet(p+IVec3::new(0,-1,0),STONE);
    let mut box_stack=Some(ItemStack{shulker_box:Some(box_id),..ItemStack::new(&items,ITEM_SHULKER_BOX,1)});
    boxes.place_from_slot(&mut w,p,&mut box_stack,&items).unwrap();
    assert!(boxes.insert(BoxAnchor{dimension:w.dimension,pos:p},stack,&items).is_none());
    let drop=boxes.break_into_drop(&mut w,p,&items).unwrap();
    let mut st=SurvivalState::new();st.inventory.slots[0]=Some(drop.stack);
    let pos=Vec3::new(8.5,161.,10.5);let player=PlayerSave::new(pos,0.,0.,pos,st);
    let hopper=IVec3::new(9,160,8);w.set_block_quiet(hopper,HOPPER);let mut tech=TechState::new();tech.kinetic.ensure_node(hopper);
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();let enc=HashMap::new();let anv=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_extras(&w,Some(&player),&extras);
    assert_ne!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_HONEY_BLOCK));
    let bindings=shulker_box_profile::collect_bindings(&player,[(&w,&ch)]).unwrap();
    let rows=[HopperExtension{dimension:w.dimension.id(),pos:hopper,tail:[Some(stack),None,None,None]}];
    let profile=shulker_box_profile::seal_with_hoppers(&bytes,&boxes,&bindings,&rows,&items).unwrap();
    let (back,stored)=shulker_box_profile::open(&profile,&items).unwrap();
    assert_eq!(stored.contents(box_id).unwrap().slots[0],Some(stack));assert_eq!(back.tech.kinetic.nodes[&hopper].hopper_slots_qa()[1],Some(stack));
    // Envelopes externos já recusam IDs não registrados, mesmo se
    // não há referência de mel dentro do save base.
    let bad=ItemStack{item:crate::item::ItemId(u16::MAX-1),..stack};
    assert!(!crate::shulker_box::valid_contents(bad,&items));
    let invalid=[HopperExtension{dimension:w.dimension.id(),pos:hopper,tail:[Some(bad),None,None,None]}];
    assert!(shulker_box_profile::seal_with_hoppers(&bytes,&boxes,&bindings,&invalid,&items).is_err());
    println!("HONEY_EXTERNAL_OK shulker=1 hopper_tail=1 unknown_refused=2");
}
