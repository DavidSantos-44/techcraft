use jogo_voxel::{
    block::{fluid_block, BlockId, FluidKind, AIR, LAVA, STONE, STONE_SLAB_BOTTOM, WATER},
    chunk::{Chunk, ChunkPos},
    math::{IVec3, Vec3},
    physics::Player,
    survival::{fall_damage, SurvivalState},
    world::World,
};

fn landing(id: BlockId, under_x: i32, player_x: f32, dt: f32) -> (f32, usize, bool) {
    descent(id, under_x, player_x, dt, false)
}

fn descent(id: BlockId, under_x: i32, player_x: f32, dt: f32, raised: bool) -> (f32, usize, bool) {
    let mut w = World::new(17);
    w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    for x in 5..=10 {
        w.set_block_quiet(IVec3::new(x, 93, 8), STONE);
    }
    w.set_block_quiet(IVec3::new(under_x, 94, 8), id);
    if raised {
        w.set_block_quiet(IVec3::new(9, 94, 8), STONE_SLAB_BOTTOM);
    }
    let mut p = Player::new(Vec3::new(player_x, 109., 8.5));
    let mut s = SurvivalState::new();
    let mut peak = p.pos.y;
    for frame in 1..=240 {
        p.update(&w, Vec3::ZERO, false, false, dt);
        if p.water_cushions_fall(&w, peak - p.pos.y) || p.on_ladder {
            peak = p.pos.y;
        }
        if p.on_ground {
            let amount = fall_damage(peak - p.pos.y);
            if amount > 0. {
                s.damage(amount);
            }
            return (s.health, frame, p.head_in_water);
        }
        peak = peak.max(p.pos.y);
    }
    panic!("piso não alcançado");
}

#[test]
fn uma_camada_de_agua_amortece_no_frame_da_colisao() {
    let dry = landing(AIR, 8, 8.5, 0.05);
    let wet = landing(WATER, 8, 8.5, 0.05);
    eprintln!("seco={dry:?} fonte={wet:?}");
    assert_eq!(dry.0, 8.);
    assert_eq!(wet.0, 20.);
    assert!(!wet.2);
}

#[test]
fn corpo_em_agua_lateral_amortece_mas_contato_de_face_nao() {
    let dry = landing(WATER, 8, 9.3, 1. / 60.);
    let wet = landing(WATER, 8, 9.19, 1. / 60.);
    eprintln!("face={dry:?} sobreposição={wet:?}");
    assert_eq!(dry.0, 8.);
    assert_eq!(wet.0, 20.);
    assert!(!wet.2);
}

#[test]
fn a_lamina_fraca_so_amortece_abaixo_da_superficie() {
    let thin = fluid_block(FluidKind::Water, 7, false);
    let inside = descent(thin, 8, 9.19, 1. / 60., false);
    let over = descent(thin, 8, 9.19, 1. / 60., true);
    let dry = descent(AIR, 8, 9.19, 1. / 60., true);
    eprintln!("lâmina abaixo={over:?}, interceptada={inside:?}, laje seca={dry:?}");
    assert_eq!(inside.0, 20.);
    assert_eq!(over.0, dry.0);
    assert_eq!(over.0, 9.);
}

#[test]
fn lava_lateral_nao_e_amortecedor_de_agua() {
    let lava = landing(LAVA, 8, 9.19, 1. / 60.);
    let dry = landing(AIR, 8, 9.19, 1. / 60.);
    assert_eq!(lava, dry);
    assert_eq!(lava.0, 8.);
}

#[test]
fn amostra_antiga_na_celula_molhada_nao_basta_acima_da_lamina() {
    let mut w = World::new(17);
    w.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    w.set_block_quiet(
        IVec3::new(8, 94, 8),
        fluid_block(FluidKind::Water, 7, false),
    );
    let mut p = Player::new(Vec3::new(8.5, 94.4, 8.5));
    p.update(&w, Vec3::ZERO, false, false, 0.);
    assert!(!p.in_water); // a caixa está no ar, acima da superfície real
    assert!(!p.water_cushions_fall(&w, 5.));
}
