use jogo_voxel::{
    block::STONE,
    chunk::{Chunk, ChunkPos},
    math::{IVec3, Vec3},
    physics::Player,
    world::World,
};

fn bridge() -> World {
    let mut w = World::new(17);
    w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    for z in 2..14 {
        for x in 2..14 {
            w.set_block_quiet(IVec3::new(x, 80, z), STONE);
        }
    }
    // Ponte de um bloco sobre uma queda de 14 blocos.
    for x in 5..=9 {
        w.set_block_quiet(IVec3::new(x, 94, 8), STONE);
    }
    w
}

fn on_bridge(w: &World) -> Player {
    let mut p = Player::new(Vec3::new(8.5, 95., 8.5));
    p.update(w, Vec3::ZERO, false, false, 1. / 60.);
    assert!(p.on_ground);
    p
}

#[test]
fn control_na_ponte_protege_mesmo_mantendo_movimento_na_borda() {
    let w = bridge();
    let mut p = on_bridge(&w);
    p.sneaking = true;
    for _ in 0..120 {
        p.update(&w, Vec3::new(0., 0., 1.), false, true, 1. / 60.);
    }
    eprintln!(
        "Control+andar na ponte: pés {:?}, chão={}",
        p.pos, p.on_ground
    );
    assert_eq!(p.pos.y, 95.);
    assert!(p.pos.z >= 9.2 && p.pos.z <= 9.3 && p.on_ground);
    p.sneaking = false;
    for _ in 0..90 {
        p.update(&w, Vec3::new(0., 0., 1.), false, false, 1. / 60.);
    }
    assert!(p.pos.y < 90., "soltar Control permite sair normalmente");
}

#[test]
fn em_diagonal_preserva_eixo_paralelo_e_segura_no_canto() {
    let w = bridge();
    let mut p = on_bridge(&w);
    p.sneaking = true;
    for _ in 0..180 {
        p.update(&w, Vec3::new(1., 0., 1.), false, true, 1. / 60.);
    }
    // Avançou tanto na direção do vão da lateral quanto ao longo
    // da ponte até o fim geométrico; nenhum eixo ganhou quina falsa.
    eprintln!("diagonal: {:?}", p.pos);
    assert!(p.on_ground);
    assert_eq!(p.pos.y, 95.);
    assert!((10.2..=10.3).contains(&p.pos.x));
    assert!((9.2..=9.3).contains(&p.pos.z));
}

#[test]
fn laje_e_escada_permitem_meio_degrau_mas_seguram_na_borda_real() {
    use jogo_voxel::block::{stairs_block, STONE_SLAB_BOTTOM};
    let mut w = bridge();
    // Laje e degrau na altura de apoio 0,5 abaixo da ponte alta.
    // A direção norte da escada põe o meio degrau alto voltado para
    // a ponte e o degrau baixo no lado que sai dela.
    w.set_block_quiet(IVec3::new(8, 94, 9), stairs_block(true, 0));
    for z in 10..=11 {
        w.set_block_quiet(IVec3::new(8, 94, z), STONE_SLAB_BOTTOM);
    }
    let mut p = on_bridge(&w);
    p.sneaking = true;
    for _ in 0..240 {
        p.update(&w, Vec3::new(0., 0., 1.), false, true, 1. / 60.);
    }
    eprintln!("escada + laje: {:?}", p.pos);
    assert!(p.on_ground);
    assert_eq!(p.pos.y, 94.5);
    assert!((12.2..=12.3).contains(&p.pos.z));
}

#[test]
fn salto_e_queda_iniciada_nao_recebem_piso_invisivel() {
    let w = bridge();
    let mut p = on_bridge(&w);
    p.sneaking = true;
    p.update(&w, Vec3::ZERO, true, true, 1. / 60.);
    assert!(!p.on_ground && p.pos.y > 95.);
    for _ in 0..90 {
        p.update(&w, Vec3::new(0., 0., 1.), false, true, 1. / 60.);
    }
    assert!(p.pos.y < 90.);
    // Pressionar Control tarde demais também não teleporta para a ponte.
    let mut falling = Player::new(Vec3::new(8.5, 94.8, 9.5));
    falling.sneaking = true;
    for _ in 0..90 {
        falling.update(&w, Vec3::ZERO, false, true, 1. / 60.);
    }
    assert_eq!(falling.pos.y, 81.);
}
