use jogo_voxel::{
    block::{AIR,DIRT,DIRT_PATH,FARMLAND,GRASS,STONE,WATER},
    item::{ItemRegistry,ItemStack,ITEM_IRON_HOE,ITEM_IRON_SHOVEL},
    math::{IVec3,Vec3},
    raycast::{raycast,RayHit},
    survival::SurvivalState,
    world::World,
};
const AT:IVec3=IVec3::new(8,81,8);

fn tool(r:&ItemRegistry,id:jogo_voxel::item::ItemId)->SurvivalState {
    let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack {durability:Some(2),..ItemStack::new(r,id,1)});
    s
}
fn top(w:&World)->RayHit {
    let hit=raycast(w,Vec3::new(8.5,84.,8.5),Vec3::new(0.,-1.,0.),4.).unwrap();
    assert_eq!((hit.block,hit.normal),(AT,IVec3::new(0,1,0)));
    hit
}
fn bottom(w:&World)->RayHit {
    let hit=raycast(w,Vec3::new(8.5,79.5,8.5),Vec3::new(0.,1.,0.),4.).unwrap();
    assert_eq!((hit.block,hit.normal),(AT,IVec3::new(0,-1,0)));
    hit
}
fn side(w:&World)->RayHit {
    let hit=raycast(w,Vec3::new(5.5,81.45,8.5),Vec3::new(1.,0.,0.),4.).unwrap();
    assert_eq!((hit.block,hit.normal),(AT,IVec3::new(-1,0,0)));
    hit
}

use jogo_voxel::farming::use_ground_tool as use_action;

#[test]
fn enxada_nao_ara_face_de_baixo_nem_perde_o_primeiro_uso() {
    let r=ItemRegistry::new();
    let mut w=World::new(1);
    w.set_block(AT,DIRT);
    assert_eq!(w.get_block(AT+IVec3::new(0,1,0)),AIR);
    let mut s=tool(&r,ITEM_IRON_HOE);
    let hit=bottom(&w);
    let changed=use_action(&mut w,hit,&mut s,&r);
    assert_eq!((changed,w.get_block(AT),s.inventory.held().unwrap().durability,s.use_counter),(false,DIRT,Some(2),0));
}

#[test]
fn pa_pode_criar_caminho_com_um_uso_e_sem_repetir() {
    let r=ItemRegistry::new();
    let mut w=World::new(1);
    w.set_block(AT,GRASS);
    let mut s=tool(&r,ITEM_IRON_SHOVEL);
    let hit=top(&w);
    let changed=use_action(&mut w,hit,&mut s,&r);
    assert_eq!((changed,w.get_block(AT),s.inventory.held().unwrap().durability,s.use_counter),(true,DIRT_PATH,Some(1),1));
    let hit=side(&w);
    assert!(!use_action(&mut w,hit,&mut s,&r));
    assert_eq!(s.inventory.held().unwrap().durability,Some(1));
}

#[test]
fn so_fontes_corretas_com_teto_livre_e_faces_superior_ou_lateral() {
    let r=ItemRegistry::new();
    for (kind,from,to) in [
        (ITEM_IRON_HOE,DIRT,FARMLAND),(ITEM_IRON_HOE,GRASS,FARMLAND),
        (ITEM_IRON_HOE,DIRT_PATH,FARMLAND),(ITEM_IRON_SHOVEL,DIRT,DIRT_PATH),
        (ITEM_IRON_SHOVEL,GRASS,DIRT_PATH),
    ] {
        for upper in [true,false] {
            let mut w=World::new(1);
            for blocked in [STONE,WATER] {
                w.set_block(AT,from);
                w.set_block(AT+IVec3::new(0,1,0),blocked);
                let mut s=tool(&r,kind);
                let hit=side(&w);
                assert!(!use_action(&mut w,hit,&mut s,&r));
                assert_eq!((w.get_block(AT),w.get_block(AT+IVec3::new(0,1,0)),s.use_counter),(from,blocked,0));
                assert_eq!(s.inventory.held().unwrap().durability,Some(2));
            }
            w.set_block(AT+IVec3::new(0,1,0),AIR);
            let mut s=tool(&r,kind);
            let hit=bottom(&w);
            assert!(!use_action(&mut w,hit,&mut s,&r));
            assert_eq!(s.use_counter,0);
            let hit=if upper {top(&w)}else{side(&w)};
            assert!(use_action(&mut w,hit,&mut s,&r));
            assert_eq!((w.get_block(AT),s.inventory.held().unwrap().durability,s.use_counter),(to,Some(1),1));
        }
    }
    for kind in [ITEM_IRON_HOE,ITEM_IRON_SHOVEL] {
        for not_source in [FARMLAND,STONE] {
            let mut w=World::new(1);
            w.set_block(AT,not_source);
            let mut s=tool(&r,kind);
            let hit=top(&w);
            assert!(!use_action(&mut w,hit,&mut s,&r));
            assert_eq!((w.get_block(AT),s.use_counter),(not_source,0));
        }
    }
}

#[test]
fn salvo_nome_encanto_e_desgaste_e_apenas_sobrevivencia_consume() {
    use std::collections::HashMap;
    use jogo_voxel::{
        enchant::Enchantment,item::ItemName,
        save::{game_from_bytes,game_to_bytes,PlayerSave},
        survival::{GameMode,unbreaking_spares},
    };
    let r=ItemRegistry::new();
    for (kind,target) in [(ITEM_IRON_SHOVEL,DIRT_PATH),(ITEM_IRON_HOE,FARMLAND)] {
        let mut pristine=World::new(1);
        pristine.set_block(AT,GRASS);
        let mut s=tool(&r,kind);
        s.inventory.slots[0].as_mut().unwrap().name=ItemName::new("Ferramenta do canteiro");
        s.inventory.slots[0].as_mut().unwrap().enchants.set(Enchantment::Unbreaking,1);
        s.inventory.slots[0].as_mut().unwrap().enchants.set(Enchantment::Efficiency,2);
        s.use_counter=(0..128).find(|&n|!unbreaking_spares(1,n)).unwrap();
        let start_counter=s.use_counter;
        let before=s.inventory.held().unwrap();
        let p=Vec3::new(8.5,84.,8.5);
        let payload=game_to_bytes(&pristine,Some(&PlayerSave::new(p,0.,0.,p,s)),&HashMap::new());
        let mut loaded=game_from_bytes(&payload).unwrap();
        let mut saved=loaded.player.take().unwrap();
        let hit=top(&loaded.world);
        assert!(use_action(&mut loaded.world,hit,&mut saved.survival,&r));
        let new=game_to_bytes(&loaded.world,Some(&saved),&HashMap::new());
        assert_eq!(&new[4..8],&payload[4..8]);
        let after=game_from_bytes(&new).unwrap();
        assert_eq!(after.world.get_block(AT),target);
        let p=after.player.unwrap().survival;
        assert_eq!(p.inventory.held().unwrap(),ItemStack {durability:Some(1),..before});
        assert_eq!(p.use_counter,start_counter+1);

        let mut s=tool(&r,kind);
        s.inventory.slots[0].as_mut().unwrap().durability=Some(1);
        let invalid=bottom(&pristine);
        assert!(!use_action(&mut pristine,invalid,&mut s,&r));
        assert_eq!((s.inventory.held().unwrap().durability,s.use_counter),(Some(1),0));
        let hit=top(&pristine);
        assert!(use_action(&mut pristine,hit,&mut s,&r));
        assert_eq!(pristine.get_block(AT),target);
        assert!(s.inventory.held().is_none());

        pristine.set_block(AT,GRASS);
        s.inventory.slots[0]=Some(before);
        s.mode=GameMode::Creative;
        let hit=top(&pristine);
        assert!(use_action(&mut pristine,hit,&mut s,&r));
        assert_eq!(s.inventory.held(),Some(before));
        assert_eq!(s.use_counter,1);
    }
}
