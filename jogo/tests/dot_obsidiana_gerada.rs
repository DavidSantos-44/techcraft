use jogo_voxel::{
    block::{is_water, LAVA, OBSIDIAN},
    chunk::{ChunkPos, CHUNK_SIZE},
    dimension::Dimension,
    generation::{generate_chunk, generate_chunk_for},
};

#[test]
fn fundo_natural_ja_solidifica_so_onde_agua_toca_lava_por_cima() {
    let mut contacts = 0;
    let mut lava = 0;
    for seed in [0, 7, 17, 10972397103727567392] {
        for n in 0..9 {
            let p = ChunkPos::new(n % 3 - 1, n / 3 - 1);
            let c = generate_chunk(seed, p);
            assert!(!c.edited);
            for x in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    if is_water(c.get(x, 10, z)) {
                        assert_ne!(c.get(x, 9, z), LAVA);
                        contacts += usize::from(c.get(x, 9, z) == OBSIDIAN);
                    }
                    lava += (0..10).filter(|&y| c.get(x, y, z) == LAVA).count();
                }
            }
        }
    }
    assert!(contacts > 100 && lava > 100);
    // Não suponha que um único chunk específico contenha uma lagoa.
    let seed = Dimension::Infernal.seed_for(20261212);
    let mut lava_infernal = 0;
    for z in -3..=3 {
        for x in -3..=3 {
            let c = generate_chunk_for(Dimension::Infernal, seed, ChunkPos::new(x, z));
            lava_infernal += c.blocks().iter().filter(|&&b| b == LAVA).count();
            assert!(!c.blocks().iter().copied().any(is_water));
        }
    }
    assert!(lava_infernal > 0);
}
