use jogo_voxel::{
    block::{slab_block,slab_info,STONE},
    math::{IVec3,Vec3},raycast::raycast,
    save::{world_from_bytes,world_to_bytes},world::World,
};

#[test]
fn raio_pela_metade_vazia_acerta_bloco_visivel_apos_reabrir(){
    for stone in [false,true] { for variant in [0u8,1] {
        let mut w=World::new(42);
        let slab=IVec3::new(15,80,8);
        let behind=IVec3::new(17,80,8);
        w.set_block_quiet(slab,slab_block(stone,variant));
        w.set_block_quiet(behind,STONE);
        let w=world_from_bytes(&world_to_bytes(&w)).unwrap();
        assert_eq!(slab_info(w.get_block(slab)),Some((stone,variant)));
        let empty=if variant==0 {80.75}else{80.25};
        let solid=if variant==0 {80.25}else{80.75};
        let dir=Vec3::new(1.,0.,0.);
        let hit=raycast(&w,Vec3::new(13.5,empty,8.5),dir,6.).unwrap();
        assert_eq!(hit.block,behind,"stone={stone}, variant={variant}, hit={hit:?}");
        let hit=raycast(&w,Vec3::new(13.5,solid,8.5),dir,6.).unwrap();
        assert_eq!(hit.block,slab);
        assert_eq!(hit.normal,IVec3::new(-1,0,0));
    }}
}

#[test]
fn vazio_sem_alvo_ou_alvo_fora_do_alcance_nao_acerta_e_dupla_permanece_cheia(){
    let mut w=World::new(1);
    let slab=IVec3::new(15,80,8);
    let behind=IVec3::new(17,80,8);
    let from=Vec3::new(13.5,80.75,8.5);
    let dir=Vec3::new(1.,0.,0.);
    w.set_block_quiet(slab,slab_block(true,0));
    assert!(raycast(&w,from,dir,6.).is_none());
    w.set_block_quiet(behind,STONE);
    assert!(raycast(&w,from,dir,3.49).is_none());
    assert_eq!(raycast(&w,from,dir,3.5).unwrap().block,behind);
    w.set_block_quiet(slab,slab_block(true,2));
    assert_eq!(raycast(&w,from,dir,1.5).unwrap().block,slab);
    assert!(raycast(&w,from,dir,1.49).is_none());
}

#[test]
fn acerto_interno_obliquo_tem_altura_normal_e_funde_laje_do_mesmo_material(){
    use jogo_voxel::building::try_merge_slab;
    for half in [0u8,1] {
        let mut w=World::new(11);
        let slab=IVec3::new(15,80,8);
        w.set_block_quiet(slab,slab_block(false,half));
        let (from,slope,expected)=if half==0 {(Vec3::new(14.,80.8,8.5),-0.2,1)}
            else {(Vec3::new(14.,80.2,8.5),0.2,-1)};
        let dir=Vec3::new(1.,slope,0.).normalized();
        let hit=raycast(&w,from,dir,4.).unwrap();
        let point=from+dir*hit.distance;
        assert_eq!(hit.block,slab);
        assert_eq!(hit.normal,IVec3::new(0,expected,0));
        assert!((point.y-80.5).abs()<0.0001);
        assert!((point.x-15.5).abs()<0.0001);
        assert!(try_merge_slab(&mut w,hit.block,false,hit.normal.y,point.y.fract()));
        assert_eq!(slab_info(w.get_block(slab)),Some((false,2)));
        let restored=world_from_bytes(&world_to_bytes(&w)).unwrap();
        assert_eq!(slab_info(restored.get_block(slab)),Some((false,2)));
    }
}

#[test]
fn dentro_da_metade_vazia_mira_normal_da_face_interna_e_nao_regride_colisao(){
    use jogo_voxel::raycast::raycast_collision;
    for half in [0u8,1] {
        let mut w=World::new(14);
        let slab=IVec3::new(15,80,8);
        w.set_block_quiet(slab,slab_block(true,half));
        let (y,dy,normal)=if half==0 {(80.75,-1.,1)}else{(80.25,1.,-1)};
        let from=Vec3::new(15.5,y,8.5);
        let dir=Vec3::new(0.,dy,0.);
        let expected=IVec3::new(0,normal,0);
        let a=raycast(&w,from,dir,0.3).unwrap();
        let b=raycast_collision(&w,from,dir,0.3).unwrap();
        assert_eq!(a.block,slab);
        assert_eq!(a.normal,expected);
        assert_eq!(a,b);
        assert!((a.distance-0.25).abs()<0.0001);
        assert!(raycast(&w,from,dir,0.24).is_none());
    }
}
