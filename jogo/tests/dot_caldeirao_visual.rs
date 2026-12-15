use jogo_voxel::{
    block::{cauldron_block, shape_boxes, BlockRegistry, AIR, CAULDRON, CAULDRON_WATER},
    chunk::{Chunk, ChunkPos}, meshing::mesh_chunk_with_models, texture::TILE_WATER,
};

#[test]
fn cada_nivel_vaza_zero_colisao_e_desenha_um_plano_interno() {
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    for level in 0..=3 {
        let id = cauldron_block(level).unwrap();
        assert_eq!(shape_boxes(id), shape_boxes(CAULDRON));
        chunk.set(2 + 3 * i32::from(level), 65, 4, id);
    }
    assert_eq!(cauldron_block(0), Some(CAULDRON));
    assert_eq!(cauldron_block(3), Some(CAULDRON_WATER));
    let mesh = mesh_chunk_with_models(&chunk, &BlockRegistry::new(), |_| AIR, |_| (15, 0), None);
    assert_eq!(mesh.transparent_vertices.len(), 12);
    assert_eq!(mesh.transparent_indices.len(), 18);
    assert!(mesh.vertices.iter().all(|v| v.tile != u32::from(TILE_WATER)));
    for (index, height) in [6.0 / 16.0, 9.0 / 16.0, 12.0 / 16.0].into_iter().enumerate() {
        let x0 = (5 + 3 * index) as f32;
        let vertices = &mesh.transparent_vertices[4 * index..4 * index + 4];
        assert!(vertices.iter().all(|v| v.tile == u32::from(TILE_WATER)
            && v.position[1] == 65.0 + height
            && (x0 + 0.125..=x0 + 0.875).contains(&v.position[0])
            && (4.125..=4.875).contains(&v.position[2])
            && v.normal == [0.0, 1.0, 0.0]));
        let (a, b, c) = (vertices[0].position, vertices[1].position, vertices[2].position);
        let vertical_normal = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
        assert!(vertical_normal > 0.0, "winding do topo");
    }
}
