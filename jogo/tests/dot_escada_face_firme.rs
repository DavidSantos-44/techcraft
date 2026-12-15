use jogo_voxel::{
    block::{facing_offset,stairs_block,ladder_facing,AIR,STONE,STONE_SLAB_BOTTOM},
    building::{ladder_supported,place_ladder,prune_ladders_at_support},
    math::IVec3,save::{save_version_of,world_from_bytes,world_to_bytes},world::World,
};
fn dir(face:u8)->IVec3 {
    let (x,z)=facing_offset(face);
    IVec3::new(x,0,z)
}
#[test]
fn lado_alto_das_quatro_rotacoes_aceita_e_lado_sem_face_inteira_recusa(){
    for stone in [false,true] {for face in 0..4u8 {
        let mut w=World::new(42);
        let support=IVec3::new(if face==3{16}else{15},80,if face==0{16}else{15});
        let stair=stairs_block(stone,face);
        w.set_block_quiet(support,stair);
        for n in 0..4 {
            // Torna o vizinho residente inclusive quando a célula cai
            // do outro lado da fronteira; deixa o destino do degrau livre.
            w.set_block_quiet(support+dir(n)+IVec3::new(0,-1,0),STONE);
        }
        let save=world_to_bytes(&w);
        assert_eq!(save_version_of(&save),Some(16));
        let mut w=world_from_bytes(&save).unwrap();
        for other in 0..4 { if other!=face {
            assert!(place_ladder(&mut w,support,dir(other)).is_none());
        }}
        let at=place_ladder(&mut w,support,dir(face));
        assert_eq!(at,Some(support+dir(face)),"face alta, pedra={stone}, facing={face}");
        let at=at.unwrap();
        assert_eq!(ladder_facing(w.get_block(at)),Some(face));
        assert!(ladder_supported(&w,at));
        let mut back=world_from_bytes(&world_to_bytes(&w)).unwrap();
        assert!(ladder_supported(&back,at));
        assert!(prune_ladders_at_support(&mut back,support).is_empty());
        back.set_block_quiet(support,STONE_SLAB_BOTTOM);
        assert_eq!(prune_ladders_at_support(&mut back,support),vec![at]);
        assert_eq!(back.get_block(at),AIR);
        assert!(prune_ladders_at_support(&mut back,support).is_empty());
    }}
}

#[test]
fn substituir_cubo_por_degrau_so_solto_as_escadas_sem_face_firme() {
    let mut w=World::new(17);
    let support=IVec3::new(8,80,8);
    w.set_block_quiet(support,STONE);
    for f in 0..4 { assert_eq!(place_ladder(&mut w,support,dir(f)),Some(support+dir(f))); }
    w.set_block_quiet(support,stairs_block(true,2));
    assert_eq!(prune_ladders_at_support(&mut w,support),
        [0,1,3].map(|f|support+dir(f)));
    assert!(ladder_supported(&w,support+dir(2)));
    assert!(prune_ladders_at_support(&mut w,support).is_empty());
    w.set_block_quiet(support,stairs_block(true,3));
    assert_eq!(prune_ladders_at_support(&mut w,support),vec![support+dir(2)]);
}

#[test]
fn subir_na_lamina_sobre_degraus_no_outro_chunk_depois_de_reabrir() {
    use jogo_voxel::{math::Vec3,physics::Player,raycast::raycast};
    let mut w=World::new(19);
    for x in 13..=18 {for z in 6..=10 { w.set_block_quiet(IVec3::new(x,79,z),STONE); }}
    for y in 80..=87 {
        let back=IVec3::new(15,y,8);
        w.set_block_quiet(back,stairs_block(true,2));
        assert_eq!(place_ladder(&mut w,back,dir(2)),Some(IVec3::new(16,y,8)));
    }
    let w=world_from_bytes(&world_to_bytes(&w)).unwrap();
    let mut player=Player::new(Vec3::new(16.31,80.,8.5));
    let from=Vec3::new(18.,81.5,8.5);
    let toward=Vec3::new(-1.,0.,0.);
    assert_eq!(raycast(&w,from,toward,5.).unwrap().block,IVec3::new(16,81,8));
    for _ in 0..60 { player.update(&w,toward,false,false,0.02); }
    assert!(player.on_ladder);
    assert!(player.pos.y>84.5,"{:?}",player.pos);
}
