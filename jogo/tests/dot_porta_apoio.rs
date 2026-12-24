use jogo_voxel::{
    block::{door_info, AIR, STONE, STONE_SLAB_BOTTOM, STONE_SLAB_TOP, STONE_SLAB_DOUBLE},
    building::place_door,
    math::IVec3,
    save::{world_from_bytes, world_to_bytes},
    world::World,
};
fn p(x:i32,y:i32)->IVec3 { IVec3::new(x,y,2) }

#[test]
fn laje_inferior_nao_pode_deixar_porta_flutuante_apos_reabrir() {
    let mut w=World::new(20261215);
    let mut accepted=Vec::new();
    for (x, support) in [(2,STONE_SLAB_BOTTOM),(4,STONE_SLAB_TOP),(6,STONE_SLAB_DOUBLE),(8,STONE)] {
        w.set_block_quiet(p(x,81),support);
        accepted.push(place_door(&mut w,p(x,82),1));
    }
    let w=world_from_bytes(&world_to_bytes(&w)).unwrap();
    let observed:Vec<_>=[2,4,6,8].into_iter().map(|x|
        (door_info(w.get_block(p(x,82))).is_some(),door_info(w.get_block(p(x,83))).is_some())
    ).collect();
    assert_eq!(accepted,[false,true,true,true],"metades após reabrir: {observed:?}");
    assert_eq!(observed,[(false,false),(true,true),(true,true),(true,true)]);
    assert_eq!(w.get_block(p(2,82)),AIR);
}

#[test]
fn piso_removido_da_porta_aberta_retira_o_par_e_nao_toca_porta_vizinha() {
    use jogo_voxel::building::{prune_door_at_support,toggle_door};
    let mut w=World::new(20261215);
    for x in [2,3] {
        w.set_block_quiet(p(x,81),STONE);
        assert!(place_door(&mut w,p(x,82),1));
    }
    assert_eq!(toggle_door(&mut w,p(2,83)),Some(true));
    let mut w=world_from_bytes(&world_to_bytes(&w)).unwrap();
    assert!(prune_door_at_support(&mut w,p(2,81)).is_none());
    w.set_block(p(2,81),AIR);
    let removed=prune_door_at_support(&mut w,p(2,81)).unwrap();
    assert_eq!(removed.lower,p(2,82));
    assert_eq!(removed.upper,Some(p(2,83)));
    assert!(prune_door_at_support(&mut w,p(2,81)).is_none(),"sem segunda queda/item");
    let w=world_from_bytes(&world_to_bytes(&w)).unwrap();
    for y in [82,83] {
        assert_eq!(w.get_block(p(2,y)),AIR);
        assert!(door_info(w.get_block(p(3,y))).is_some());
    }
}

#[test]
fn escada_normal_e_cerca_nao_sao_piso_continuo() {
    use jogo_voxel::block::{stairs_block,OAK_FENCE};
    let mut w=World::new(42);
    for (i,support) in (0..4).map(|d|stairs_block(true,d)).chain([OAK_FENCE]).enumerate() {
        let floor=p(2+i as i32*2,81);
        w.set_block_quiet(floor,support);
        let lower=floor+IVec3::new(0,1,0);
        assert!(!place_door(&mut w,lower,1));
        assert_eq!(w.get_block(lower),AIR);
    }
}
