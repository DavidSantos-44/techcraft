//! Corrente de ferro NÃO waterlogged, Java 1.21.1.
//! Todas orientações: changelog Java 1.16.2.
//! https://feedback.minecraft.net/hc/en-us/articles/360047630831-Minecraft-Java-Edition-1-16-2
//! Largura 3/16, constantes ChainBlock 6.5f/9.5f:
//! https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/constant-values.html
//! As texturas/modelo são lidos do pacote local. Sem água coexistente
//! e sem inventar receita de decomposição em nuggets.
//! Tempo de quebra e apoio de outros blocos exigem comparação Java.

#[cfg(test)]
mod tests{
    use crate::{block::{self,CHAIN_X,CHAIN_Y,CHAIN_Z,STONE,AIR},math::{IVec3,Vec3},world::World,item::{ItemRegistry,ItemStack,ITEM_CHAIN,ITEM_IRON_INGOT,ITEM_IRON_NUGGET},
        crafting::{CraftingGrid,recipes},save::{self,SAVE_VERSION_CHAINS}};
    #[test]
    fn corrente_qa_receita_eixos_colisao_save(){
        let items=ItemRegistry::new();let recipes=recipes();
        let mut g=CraftingGrid::new(3,3);
        for (i,item) in [(1,ITEM_IRON_NUGGET),(4,ITEM_IRON_INGOT),(7,ITEM_IRON_NUGGET)]{g.cells[i]=Some(ItemStack::new(&items,item,1));}
        assert_eq!(g.craft_once(&recipes,&items),Some(ItemStack::new(&items,ITEM_CHAIN,1)));assert!(g.cells.iter().all(Option::is_none));
        let mut wrong=CraftingGrid::new(3,3);
        for (i,item) in [(3,ITEM_IRON_NUGGET),(4,ITEM_IRON_INGOT),(5,ITEM_IRON_NUGGET)]{wrong.cells[i]=Some(ItemStack::new(&items,item,1));}
        let prior=wrong.clone();assert!(wrong.craft_once(&recipes,&items).is_none());assert_eq!(wrong,prior);
        let mut reverse=CraftingGrid::new(2,2);reverse.cells[0]=Some(ItemStack::new(&items,ITEM_CHAIN,1));
        assert!(reverse.craft_once(&recipes,&items).is_none());
        let mut w=World::new(65101);let p=IVec3::new(8,160,8);let mut records=Vec::new();
        for (i,id) in [CHAIN_X,CHAIN_Y,CHAIN_Z].into_iter().enumerate(){
            let axis=i as u8;assert_eq!(block::chain_axis(id),Some(axis));assert_eq!(block::chain_block(axis),id);
            assert_eq!(items.item_for_block(id),Some(ITEM_CHAIN));assert!(w.registry.get(id).solid&&!w.registry.get(id).opaque);
            assert!(!block::is_full_cube(id));let boxes=block::shape_boxes(id);assert_eq!(boxes.len(),1);
            let (min,max)=boxes[0];for a in 0..3{assert_eq!((min[a],max[a]),if a==i{(0.,1.)}else{(6.5/16.,9.5/16.)});}
            let q=p+IVec3::new(i as i32*2,0,0);w.set_block_quiet(q,id);
            let actual=w.collision_boxes(q);assert_eq!(actual.len(),1);
            let d=actual[0].max-actual[0].min;assert!((d.x-if i==0{1.}else{3./16.}).abs()<0.0001);
            assert!((d.y-if i==1{1.}else{3./16.}).abs()<0.0001);
            assert!((d.z-if i==2{1.}else{3./16.}).abs()<0.0001);
            records.push((q,id));
        }
        let faces=[(IVec3::new(1,0,0),CHAIN_X),(IVec3::new(-1,0,0),CHAIN_X),(IVec3::new(0,1,0),CHAIN_Y),
            (IVec3::new(0,-1,0),CHAIN_Y),(IVec3::new(0,0,1),CHAIN_Z),(IVec3::new(0,0,-1),CHAIN_Z)];
        for (n,id) in faces{assert_eq!(block::chain_from_normal(n),Some(id));}assert_eq!(block::chain_from_normal(IVec3::new(1,1,0)),None);
        let support=p+IVec3::new(0,-1,0);w.set_block_quiet(support,STONE);w.set_block_quiet(support,AIR);
        assert_eq!(w.get_block(p),CHAIN_X);
        let bytes=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_CHAINS));
        let back=save::game_from_bytes(&bytes).unwrap().world;for (q,id) in &records{assert_eq!(back.get_block(*q),*id);}
        let footer=bytes.len()-12;if &bytes[footer+4..footer+8]!=b"CHN1"{panic!("footer")};
        let mut downgrade=bytes[..footer].to_vec();downgrade[4..8].copy_from_slice(&bytes[footer..footer+4]);
        let crc=crate::texpack::crc32(&downgrade).to_le_bytes();downgrade.extend_from_slice(&crc);
        assert!(save::game_from_bytes(&downgrade).is_err());
        for (q,_) in records{w.set_block_quiet(q,AIR);}
        assert_ne!(save::save_version_of(&save::world_to_bytes(&w)),Some(SAVE_VERSION_CHAINS));
        // Mira usa a mesma caixa estreita: um raio lateral afastado
        // não seleciona um cubo imaginário.
        let mut ray_world=World::new(65101);ray_world.set_block_quiet(p,CHAIN_Y);
        let dir=Vec3::new(1.,0.,0.);let origin=Vec3::new(6.,160.5,8.2);
        assert!(crate::raycast::raycast(&ray_world,origin,dir,4.).is_none());
        let hit=crate::raycast::raycast(&ray_world,Vec3::new(6.,160.5,8.5),dir,4.).unwrap();
        assert_eq!(hit.block,p);assert_eq!(hit.normal,IVec3::new(-1,0,0));assert!((hit.distance-2.40625).abs()<1e-5);
        println!("CHAIN_RAY_OK miss=1 hit=1 face=1 exact_depth=1");
        println!("CHAIN_CORE_OK recipe=1 reverse=0 axes=3 faces=6 shape_3_16=1 support_free=1 version=65 reopen=1 downgrade_refused=1 ordinary_unchanged=1");
    }
}

#[cfg(test)]
#[test]
fn corrente_qa_v65_portadores_e_recusa_downgrade(){
    use crate::{item::{ItemRegistry,ItemStack,ITEM_CHAIN},save::{self,SaveExtras,PlayerSave,SAVE_VERSION_CHAINS},
        survival::SurvivalState,tech::TechState,block::{conduit_block,CHEST,HOPPER,STONE},storage::ChestState};
    use std::collections::HashMap;
    use crate::{world::World,math::{IVec3,Vec3},dimension::Dimension};
    let reg=ItemRegistry::new();let mut w=World::new(65101);
    assert_ne!(save::save_version_of(&save::world_to_bytes(&w)),Some(SAVE_VERSION_CHAINS));
    let a=IVec3::new(8,160,8);w.set_block_quiet(a,crate::block::CHAIN_Z);
    let bytes=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_CHAINS));
    assert_eq!(save::game_from_bytes(&bytes).unwrap().world.get_block(a),crate::block::CHAIN_Z);
    let mut removed=bytes[..bytes.len()-12].to_vec();let footer=bytes.len()-12;
    removed[4..8].copy_from_slice(&bytes[footer..footer+4]);let crc=crate::texpack::crc32(&removed).to_le_bytes();removed.extend_from_slice(&crc);
    assert!(save::game_from_bytes(&removed).is_err());
    w.set_block_quiet(a,crate::block::AIR);let c=IVec3::new(8,160,9);w.set_block_quiet(c,conduit_block(0));
    let mut tech=TechState::new();tech.ensure_conduit(c).faces[0].filter=Some(ITEM_CHAIN);
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();let enc=HashMap::new();let anv=HashMap::new();
    let ex=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_dimensions(65101,&w,None,&ex,&[]);
    assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_CHAINS));assert_eq!(save::game_from_bytes(&bytes).unwrap().tech.conduits[&c].faces[0].filter,Some(ITEM_CHAIN));
    let mut s=SurvivalState::new();let stack=ItemStack::new(&reg,ITEM_CHAIN,2);s.inventory.slots[0]=Some(stack);s.replace_ender_slot(1,Some(stack),&reg).unwrap();
    let h=IVec3::new(8,160,10);w.set_block_quiet(h,HOPPER);tech.kinetic.ensure_node(h).hopper_buffer=Some(stack);
    w.set_drop_records(&[crate::drops::DroppedItem::from_block(stack,a)],&reg).unwrap();
    let frame_support=IVec3::new(9,160,8);w.set_block_quiet(frame_support,STONE);
    let frame=crate::item_frame::ItemFrame::placed(frame_support+IVec3::new(1,0,0),IVec3::new(1,0,0)).unwrap();
    assert!(w.place_item_frame(frame));assert!(w.insert_frame_item(frame,ItemStack{count:1,..stack},&reg));
    let mut nether=World::new_dimension(65101,Dimension::Infernal);let chest_pos=IVec3::new(8,160,8);nether.set_block_quiet(chest_pos,CHEST);
    let mut chest=ChestState::new();chest.slots[0]=Some(stack);let ch2=HashMap::from([(chest_pos,chest)]);
    let other=SaveExtras{furnaces:&f,chests:&ch2,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let hive=IVec3::new(7,160,7);w.set_block_quiet(hive,crate::bee::HivePose{nest:true,facing:0,full:false}.id());
    assert!(w.bees.add_inside_qa(hive));let packed=crate::hive_bundle::extract(&mut w,hive,&mut s.hive_bundles,&reg).unwrap();s.inventory.slots[1]=Some(packed);
    let pos=Vec3::new(8.5,161.,11.5);let player=PlayerSave::new(pos,0.,0.,pos,s);
    let ex=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_dimensions(65101,&w,Some(&player),&ex,&[(&nether,&other)]);
    assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_CHAINS));
    let back=save::game_from_bytes(&bytes).unwrap();let p=back.player.unwrap();
    assert_eq!(p.survival.inventory.slots[0],Some(stack));assert_eq!(p.survival.ender_storage().unwrap().slots[1],Some(stack));
    assert_eq!(p.survival.hive_bundles,player.survival.hive_bundles);
    assert_eq!(back.world.drop_records()[0].stack,stack);assert_eq!(back.world.item_frames()[0].content.unwrap().item,ITEM_CHAIN);
    assert_eq!(back.tech.kinetic.nodes[&h].hopper_buffer,Some(stack));assert_eq!(back.others[0].chests[&chest_pos].slots[0],Some(stack));
    println!("CHAIN_SAVE_OK version=65 carriers=6 tech_only=1 dims=2 nested_v60=1 downgrade_refused=1 ordinary_unchanged=1");
}


#[cfg(test)]
#[test]
fn corrente_qa_portadores_de_envelope_shulker_funil(){
    use crate::{item::{ItemRegistry,ItemStack,ITEM_CHAIN,ITEM_SHULKER_BOX},shulker_box::{ShulkerBoxes,BoxAnchor},save::{self,PlayerSave,SaveExtras,shulker_box_profile::{self,HopperExtension}},
        survival::SurvivalState,tech::TechState,block::{STONE,HOPPER}};
    use std::collections::HashMap;
    use crate::{world::World,math::{IVec3,Vec3}};
    let items=ItemRegistry::new();let mut w=World::new(65101);let stack=ItemStack::new(&items,ITEM_CHAIN,2);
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
    assert_ne!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_CHAINS));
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
    println!("CHAIN_EXTERNAL_OK shulker=1 hopper_tail=1 unknown_refused=2");
}
