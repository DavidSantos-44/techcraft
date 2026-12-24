use jogo_voxel::{
    dimension::Dimension,
    item::{ItemRegistry, ItemStack, ITEM_DIAMOND, ITEM_IRON_PICKAXE},
    math::IVec3,
    save::{game_from_bytes, world_to_bytes, shulker_box_archive::{decode,encode}},
    shulker_box::{BoxAnchor,BoxError,BoxId,BoxOwner,ShulkerBoxes,SHULKER_BOX_ITEM},
    storage::CHEST_SLOTS,
    world::World,
};

fn spot(dimension: Dimension, x: i32) -> BoxAnchor {
    BoxAnchor {dimension,pos:IVec3::new(x,113,5)}
}

#[test]
fn caixa_preserva_todos_os_slots_da_quebra_ao_save_e_recolocacao() {
    let items = ItemRegistry::new();
    let diamond = ItemStack::new(&items,ITEM_DIAMOND,64);
    let tool = ItemStack::new(&items,ITEM_IRON_PICKAXE,1);
    let mut boxes = ShulkerBoxes::default();
    let id = boxes.create_packed().unwrap();
    let old = spot(Dimension::Final,0);
    let new = spot(Dimension::Overworld,0);
    boxes.place(id,old).unwrap();
    for _ in 0..CHEST_SLOTS-1 { assert!(boxes.insert(old,diamond,&items).is_none()); }
    assert!(boxes.click(old,CHEST_SLOTS-1,Some(tool),false,&items).is_none());
    assert_eq!(boxes.insert(old,diamond,&items),Some(diamond));
    assert_eq!(boxes.pack(old),Ok(id));
    assert_eq!(boxes.pack(old),Err(BoxError::WrongOwner));
    assert_eq!(boxes.insert(old,diamond,&items),Some(diamond));
    let snapshot = encode(&boxes,[(id,BoxOwner::Packed)]).unwrap();
    let mut back = decode(&snapshot,[(id,BoxOwner::Packed)],&items).unwrap();
    assert_eq!(encode(&back,[(id,BoxOwner::Packed)]).unwrap(),snapshot);
    back.place(id,new).unwrap();
    assert_eq!(back.place(id,old),Err(BoxError::WrongOwner));
    assert_eq!(back.extract_one(new,0).unwrap().count,1);
    assert_eq!(back.contents(id).unwrap().slots[0].unwrap().count,63);
    assert_eq!(back.contents(id).unwrap().slots[CHEST_SLOTS-1],Some(tool));
    assert_eq!(back.contents(id).unwrap().slots.iter().flatten().count(),27);
    assert!(back.validate_claims([(id,BoxOwner::Placed(new))]));
}

#[test]
fn caixa_recusa_caixa_interna_e_segundo_dono_sem_perder_pilha() {
    let items = ItemRegistry::new();
    let mut boxes = ShulkerBoxes::default();
    let a = boxes.create_packed().unwrap();
    let b = boxes.create_packed().unwrap();
    let anchor = spot(Dimension::Overworld,3);
    boxes.place(a,anchor).unwrap();
    assert_eq!(boxes.place(b,anchor),Err(BoxError::Occupied));
    assert_eq!(boxes.owner(b),Some(BoxOwner::Packed));
    let nested = ItemStack::new(&items,SHULKER_BOX_ITEM,1);
    assert_eq!(boxes.insert(anchor,nested,&items),Some(nested));
    assert_eq!(boxes.click(anchor,0,Some(nested),false,&items),Some(nested));
    assert!(boxes.contents(a).unwrap().is_empty());
    assert!(encode(&boxes,[(a,BoxOwner::Placed(anchor)),(b,BoxOwner::Packed),(b,BoxOwner::Packed)]).is_err());
    assert!(encode(&boxes,[(a,BoxOwner::Placed(anchor))]).is_err());
    let good = [(a,BoxOwner::Placed(anchor)),(b,BoxOwner::Packed)];
    let blob = encode(&boxes,good).unwrap();
    assert!(decode(&blob,[(a,BoxOwner::Placed(anchor)),(b,BoxOwner::Placed(anchor))],&items).is_err());
    assert!(decode(&blob,[(a,BoxOwner::Placed(anchor)),(BoxId::new(123).unwrap(),BoxOwner::Packed)],&items).is_err());
    assert!(decode(&blob,good,&items).is_ok());
}

#[test]
fn caixa_recusa_corrupcao_e_nao_toca_envelope_sem_caixa() {
    let items = ItemRegistry::new();
    let mut boxes = ShulkerBoxes::default();
    assert!(encode(&boxes,[]).unwrap().is_empty());
    assert!(decode(&[],[],&items).is_ok());
    let normal = world_to_bytes(&World::new(18));
    assert_eq!(world_to_bytes(&game_from_bytes(&normal).unwrap().world),normal);
    let id = boxes.create_packed().unwrap();
    let claim = [(id,BoxOwner::Packed)];
    let blob = encode(&boxes,claim).unwrap();
    for n in [0,1,11,blob.len()-1] { assert!(decode(&blob[..n],claim,&items).is_err()); }
    let mut tampered = blob.clone();
    tampered[14] ^= 1;
    assert!(decode(&tampered,claim,&items).is_err());
    assert!(decode(&blob,[(id,BoxOwner::Placed(spot(Dimension::Final,0)))],&items).is_err());
}
