use jogo_voxel::block::{BlockRegistry, AIR, BEDROCK, GLASS, GRASS, STONE};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::generation;
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::meshing::mesh_chunk;
use jogo_voxel::physics::Player;
use jogo_voxel::raycast::raycast;
use jogo_voxel::save::{world_from_bytes, world_to_bytes};
use jogo_voxel::world::World;

#[test]
fn chunk_get_set_e_coordenadas_negativas() {
    let mut world = World::new(42);
    world.set_block(IVec3::new(-1, 40, -1), STONE);
    world.set_block(IVec3::new(-17, 40, 3), GRASS);
    assert_eq!(world.get_block(IVec3::new(-1, 40, -1)), STONE);
    assert_eq!(world.get_block(IVec3::new(-17, 40, 3)), GRASS);
    assert_eq!(world.get_block(IVec3::new(0, 40, 0)), AIR);
    assert_eq!(ChunkPos::from_world(-1, -1), ChunkPos::new(-1, -1));
    assert_eq!(ChunkPos::from_world(-16, 15), ChunkPos::new(-1, 0));
}

#[test]
fn geracao_deterministica_por_seed() {
    let a = generation::generate_chunk(1234, ChunkPos::new(2, -3));
    let b = generation::generate_chunk(1234, ChunkPos::new(2, -3));
    let c = generation::generate_chunk(9999, ChunkPos::new(2, -3));
    assert_eq!(a.blocks(), b.blocks(), "mesma seed tem que gerar o mesmo chunk");
    assert_ne!(a.blocks(), c.blocks(), "seed diferente tem que mudar o terreno");
    assert_eq!(a.get(0, 0, 0), BEDROCK);
}

#[test]
fn meshing_bloco_unico_seis_faces() {
    let registry = BlockRegistry::new();
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(8, 40, 8, STONE);
    let mesh = mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0));
    assert_eq!(mesh.quad_count(), 6);
    assert_eq!(mesh.vertices.len(), 24);
    // Normal de cada quad tem que apontar para fora (winding correto).
    for quad in mesh.indices.chunks(6) {
        let (a, b, c) = (
            mesh.vertices[quad[0] as usize],
            mesh.vertices[quad[1] as usize],
            mesh.vertices[quad[2] as usize],
        );
        let ab = Vec3::new(
            b.position[0] - a.position[0],
            b.position[1] - a.position[1],
            b.position[2] - a.position[2],
        );
        let ac = Vec3::new(
            c.position[0] - a.position[0],
            c.position[1] - a.position[1],
            c.position[2] - a.position[2],
        );
        let n = ab.cross(ac);
        let declared = Vec3::new(a.normal[0], a.normal[1], a.normal[2]);
        assert!(n.dot(declared) > 0.0, "winding invertido: {n:?} vs {declared:?}");
    }
}

#[test]
fn meshing_greedy_funde_faces_e_oculta_internas() {
    let registry = BlockRegistry::new();
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    // Plataforma 4x4: topo e fundo viram 1 quad cada (greedy),
    // laterais 1 quad por lado => 6 quads no total, não 4*4*6.
    for x in 0..4 {
        for z in 0..4 {
            chunk.set(x, 40, z, GRASS);
        }
    }
    let mesh = mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0));
    assert_eq!(mesh.quad_count(), 6);

    // Vidro encostado em vidro não desenha face interna.
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(0, 40, 0, GLASS);
    chunk.set(1, 40, 0, GLASS);
    let mesh = mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0));
    assert_eq!(mesh.quad_count(), 6, "caixa 2x1x1 de vidro = 6 lados fundidos");
}

#[test]
fn raycast_acerta_bloco_e_normal() {
    let mut world = World::new(1);
    world.set_block(IVec3::new(5, 40, 0), STONE);
    let hit = raycast(&world, Vec3::new(0.5, 40.5, 0.5), Vec3::new(1.0, 0.0, 0.0), 10.0)
        .expect("tinha que acertar");
    assert_eq!(hit.block, IVec3::new(5, 40, 0));
    assert_eq!(hit.normal, IVec3::new(-1, 0, 0));
    assert_eq!(hit.place_pos(), IVec3::new(4, 40, 0));
    assert!((hit.distance - 4.5).abs() < 0.01);

    // Para cima, e alcance curto não acerta.
    world.set_block(IVec3::new(0, 45, 0), STONE);
    let hit = raycast(&world, Vec3::new(0.5, 40.5, 0.5), Vec3::new(0.0, 1.0, 0.0), 10.0).unwrap();
    assert_eq!(hit.normal, IVec3::new(0, -1, 0));
    assert!(raycast(&world, Vec3::new(0.5, 40.5, 0.5), Vec3::new(1.0, 0.0, 0.0), 2.0).is_none());
}

#[test]
fn colisao_jogador_pousa_no_chao_e_bate_na_parede() {
    let mut world = World::new(1);
    for x in -2..=2 {
        for z in -2..=2 {
            world.set_block(IVec3::new(x, 39, z), STONE);
        }
    }
    world.set_block(IVec3::new(2, 40, 0), STONE);
    world.set_block(IVec3::new(2, 41, 0), STONE);

    let mut player = Player::new(Vec3::new(0.5, 45.0, 0.5));
    for _ in 0..240 {
        player.update(&world, Vec3::ZERO, false, false, 1.0 / 60.0);
    }
    assert!(player.on_ground);
    assert!((player.pos.y - 40.0).abs() < 0.01, "pés em y={}, esperado 40", player.pos.y);

    // Anda para +X: tem que parar encostado na parede em x=2 (centro em 1.7).
    for _ in 0..240 {
        player.update(&world, Vec3::new(1.0, 0.0, 0.0), false, false, 1.0 / 60.0);
    }
    assert!(player.pos.x < 1.71 && player.pos.x > 1.6, "x={}", player.pos.x);

    // Pulo sai do chão.
    player.update(&world, Vec3::ZERO, true, false, 1.0 / 60.0);
    for _ in 0..10 {
        player.update(&world, Vec3::ZERO, false, false, 1.0 / 60.0);
    }
    assert!(player.pos.y > 40.2, "não pulou: y={}", player.pos.y);
}

#[test]
fn save_load_round_trip() {
    let mut world = World::new(777);
    world.generate_area(ChunkPos::new(0, 0), 1);
    world.set_block(IVec3::new(3, 60, -2), GLASS);
    world.set_block(IVec3::new(-20, 41, 9), STONE);

    let bytes = world_to_bytes(&world);
    let loaded = world_from_bytes(&bytes).expect("save válido tem que carregar");
    assert_eq!(loaded.seed, 777);
    // Só os chunks editados vão para o save (o terreno a seed recria):
    // vidro em (3,60,-2) -> chunk (0,-1); pedra em (-20,41,9) -> chunk (-2,0).
    assert_eq!(loaded.chunk_count(), 2);
    assert_eq!(loaded.get_block(IVec3::new(3, 60, -2)), GLASS);
    assert_eq!(loaded.get_block(IVec3::new(-20, 41, 9)), STONE);
    for chunk in loaded.chunks() {
        let original = world.chunk(chunk.pos).expect("chunk editado sumiu");
        assert_eq!(chunk.blocks(), original.blocks());
        assert!(chunk.edited);
    }

    // Byte adulterado tem que ser detectado pelo checksum.
    let mut corrupted = bytes.clone();
    let mid = corrupted.len() / 2;
    corrupted[mid] ^= 0xFF;
    assert!(world_from_bytes(&corrupted).is_err());
}
