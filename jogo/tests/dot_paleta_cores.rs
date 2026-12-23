use std::collections::HashSet;
use jogo_voxel::{
    block::{BlockRegistry,WOOL,DANDELION}, chunk::{Chunk,ChunkPos},
    crafting::{recipes,CraftingGrid}, dye_palette::{DyeColor as C,DANDELION_ITEM,COCOA_BEANS_ITEM},
    furnace::own_smelt_recipe, item::{ItemRegistry,ItemStack,ITEM_WOOL,ITEM_CACTUS,ITEM_FLOWER,ITEM_LAPIS,ITEM_BONE_MEAL},
    math::IVec3, meshing::{mesh_snapshot,ChunkSnapshot}, save::{world_to_bytes,game_from_bytes},
    texture::{generate_atlas,ATLAS_LAYERS,TILE_SIZE},vanilla_loot::block_vanilla_id, world::World,
};

#[test]
fn paleta_registro_luz_modelo_drop_e_save() {
    let blocks=BlockRegistry::new();let items=ItemRegistry::new();
    let wool=blocks.get(WOOL);
    let mut ids=HashSet::new();let mut tile=HashSet::new();let mut item_ids=HashSet::new();
    let model_map=jogo_voxel::vanilla_model::block_mappings();
    let mut world=World::new(71);
    world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    for (i,c) in C::ALL.into_iter().enumerate(){
        assert!(ids.insert(c.block()));assert!(tile.insert(c.tile()));
        assert!(item_ids.insert(c.dye()));assert!(item_ids.insert(c.wool()));
        let def=blocks.get(c.block());assert_eq!(def.hardness,wool.hardness);
        assert_eq!((def.solid,def.opaque,def.preferred_tool),(wool.solid,wool.opaque,wool.preferred_tool));
        assert_eq!(def.drop,Some((c.wool(),1,1)));assert_eq!(def.tiles,[c.tile();3]);
        assert_eq!(items.get(c.wool()).unwrap().places,Some(c.block()));
        assert_eq!(items.item_for_block(c.block()),Some(c.wool()));
        assert!(items.get(c.dye()).unwrap().places.is_none());
        assert_eq!(block_vanilla_id(c.block()),Some(c.art().block_id));
        assert!(model_map.iter().any(|m|m.block==c.block()&&m.blockstate==c.art().block_id));
        assert_eq!(C::from_block(c.block()),Some(c));assert_eq!(C::from_wool(c.wool()),Some(c));
        world.set_block_quiet(IVec3::new(i as i32,150,2),c.block());
    }
    assert_eq!(C::White.block(),WOOL);assert_eq!(C::White.wool(),ITEM_WOOL);
    for id in 578..598 {
        let id=jogo_voxel::block::BlockId(id);
        assert!(jogo_voxel::sign::SignPose::from_id(id).is_some());
        assert_eq!(blocks.get(id).name,"placa de carvalho");
    }
    assert!(jogo_voxel::block::is_plant(DANDELION));
    assert_eq!(block_vanilla_id(DANDELION),Some("dandelion"));
    assert_eq!(items.get(DANDELION_ITEM).unwrap().places,Some(DANDELION));
    let reopened=game_from_bytes(&world_to_bytes(&world)).unwrap().world;
    for (i,c) in C::ALL.into_iter().enumerate(){assert_eq!(reopened.get_block(IVec3::new(i as i32,150,2)),c.block());}
    let snapshot=ChunkSnapshot::capture_world(reopened.chunk(ChunkPos::new(0,0)).unwrap(),&reopened,None);
    let mesh=mesh_snapshot(&snapshot,&blocks);
    let found:HashSet<u32>=mesh.vertices.iter().map(|v|v.tile).collect();
    assert!(tile.iter().all(|&id|found.contains(&u32::from(id))));
    let atlas=generate_atlas();
    assert_eq!(atlas.len(),(jogo_voxel::texture::atlas_layers()*TILE_SIZE*TILE_SIZE*4) as usize);
    let n=TILE_SIZE as usize*TILE_SIZE as usize*4;
    let mut colors=HashSet::new();
    for t in tile {colors.insert(&atlas[t as usize*n..(t as usize+1)*n]);}
    assert_eq!(colors.len(),16);
    println!("DYE_WOOL_SAVE_OK colors=16 tiles=16 drops=16 reopens=1 legacy_white=1");
}

#[test]
fn todas_as_recoloracoes_consumem_exatamente_dois_ingredientes() {
    let r=ItemRegistry::new();let all=recipes();
    let mut count=0;
    for a in C::ALL{for b in C::ALL{
        let mut g=CraftingGrid::new(2,2);
        g.cells[0]=Some(ItemStack::new(&r,a.wool(),2));
        g.cells[3]=Some(ItemStack::new(&r,b.dye(),2));
        let out=g.craft_once(&all,&r);
        if a==b {
            assert!(out.is_none());assert_eq!(g.cells[0].unwrap().count,2);assert_eq!(g.cells[3].unwrap().count,2);
        } else {
            let out=out.unwrap();assert_eq!((out.item,out.count),(b.wool(),1));
            assert_eq!(g.cells[0].unwrap().count,1);assert_eq!(g.cells[3].unwrap().count,1);
            count+=1;
        }
    }}
    assert_eq!(count,240);
    println!("DYE_RECOLOR_OK conversions=240 rejected_same=16 consumed=2");
}

#[test]
fn fontes_e_misturas_nao_confundem_flores_nem_consumem_a_mais() {
    let r=ItemRegistry::new();let all=recipes();
    for (input,color) in [(ITEM_FLOWER,C::Red),(DANDELION_ITEM,C::Yellow),(ITEM_LAPIS,C::Blue),(ITEM_BONE_MEAL,C::White),(COCOA_BEANS_ITEM,C::Brown)] {
        let mut g=CraftingGrid::new(2,2);g.cells[2]=Some(ItemStack::new(&r,input,2));
        assert_eq!(g.craft_once(&all,&r).unwrap().item,color.dye());
        assert_eq!(g.cells[2].unwrap().count,1);
    }
    {
        let mut g=CraftingGrid::new(2,2);
        for cell in &mut g.cells {*cell=Some(ItemStack::new(&r,jogo_voxel::item::ITEM_STRING,1));}
        assert_eq!(g.craft_once(&all,&r).unwrap().item,ITEM_WOOL);
        assert!(g.cells.iter().all(Option::is_none));
    }
    let smelt=own_smelt_recipe(ITEM_CACTUS).unwrap();assert_eq!((smelt.output,smelt.xp),(C::Green.dye(),1.));
    let mut g=CraftingGrid::new(2,2);
    for (slot,c) in [C::Red,C::Red,C::Blue,C::White].into_iter().enumerate() {g.cells[slot]=Some(ItemStack::new(&r,c.dye(),3));}
    let out=g.craft_once(&all,&r).unwrap();assert_eq!((out.item,out.count),(C::Magenta.dye(),4));
    assert!(g.cells.iter().all(|s|s.unwrap().count==2));
    println!("DYE_MIX_OK raw=5 cactus=1 magenta=4 consumed=4");
}

#[test]
fn livro_agrupa_as_recoloracoes_sem_esconder_a_fabricavel() {
    use jogo_voxel::{crafting::book::BookSession,item::Inventory};
    let r=ItemRegistry::new();let all=recipes();let grid=CraftingGrid::new(2,2);
    let mut inventory=Inventory::new();
    inventory.slots[0]=Some(ItemStack::new(&r,C::Blue.wool(),3));
    inventory.slots[1]=Some(ItemStack::new(&r,C::Red.dye(),3));
    let mut book=BookSession::default();book.only_craftable=false;
    book.refresh(&all,&inventory,&grid,&r,None);
    let grouped:Vec<_>=book.available.iter().copied().filter(|&i|{
        let recipe=&all[i];
        C::from_wool(recipe.output).is_some_and(|c|recipe.ingredients.len()==2 && recipe.ingredients.contains(&c.dye()))
    }).collect();
    assert_eq!(grouped.len(),16);
    let red=*grouped.iter().find(|&&i|all[i].output==C::Red.wool()).unwrap();
    assert!(all[red].ingredients.contains(&C::Blue.wool()));
    assert!(book.craftable.contains(&red));
    println!("DYE_BOOK_GROUP_OK groups=16 ready_representative=1");
}

#[test]
fn criativo_coloca_cada_paleta_na_aba_correta() {
    use jogo_voxel::hud::{creative_tab_offers,CreativeTab,CreativeOffer};
    let r=ItemRegistry::new();
    let colored=creative_tab_offers(&r,CreativeTab::Colored,"",&|x|x);
    let ingredients=creative_tab_offers(&r,CreativeTab::Ingredients,"",&|x|x);
    let natural=creative_tab_offers(&r,CreativeTab::Natural,"",&|x|x);
    for c in C::ALL {
        assert!(colored.contains(&CreativeOffer::Item(c.wool())));
        assert!(ingredients.contains(&CreativeOffer::Item(c.dye())));
    }
    assert!(natural.contains(&CreativeOffer::Item(DANDELION_ITEM)));
    println!("DYE_CREATIVE_TABS_OK blocks=16 dyes=16 flower=1");
}

#[test]
fn corante_preto_usa_tinta_normal_de_lula_sem_confundir_brilhante(){
    let r=ItemRegistry::new();let all=recipes();let mut g=CraftingGrid::new(2,2);
    g.cells[0]=Some(ItemStack::new(&r,jogo_voxel::item::ITEM_INK_SAC,2));
    assert_eq!(g.craft_once(&all,&r).unwrap().item,C::Black.dye());
    assert_eq!(g.cells[0].unwrap().count,1);
    g.cells[0]=Some(ItemStack::new(&r,jogo_voxel::item::ITEM_GLOW_INK_SAC,1));
    assert!(g.craft_once(&all,&r).is_none());
    assert_eq!(g.cells[0].unwrap().count,1);
    println!("DYE_BLACK_INK_OK normal=1 glowing_rejected=1");
}
