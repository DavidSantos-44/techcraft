//! Este teste usa voxels gerados, sem render e sem estimar a altura pelo shader.
use jogo_voxel::block::{fluid_info, FluidKind};
use jogo_voxel::chunk::{ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use jogo_voxel::generation::{generate_chunk, terrain_height};
use jogo_voxel::geography::river_at;

#[test]
fn coluna_de_cachoeira_nao_cria_agua_acima_do_nivel_do_curso() {
    // Repro isolado na v12: mesma seed e coluna da sonda da issue #7.
    let (seed, x, z) = (0, -436, -272);
    let info = river_at(seed, x, z).expect("a coluna do caso deve continuar no rio");
    assert!(info.in_channel() && !info.lake, "caso deixou de ser canal");
    let leito = terrain_height(seed, x, z);
    let referencia = info.level.floor() as i32;
    let chunk = generate_chunk(seed, ChunkPos::from_world(x, z));
    let (lx, lz) = (x.rem_euclid(CHUNK_SIZE), z.rem_euclid(CHUNK_SIZE));
    let agua: Vec<_> = ((leito + 1)..WORLD_HEIGHT)
        .filter(|&y| {
            matches!(
                fluid_info(chunk.get(lx, y, lz)),
                Some((FluidKind::Water, _, _))
            )
        })
        .collect();
    eprintln!("seed={seed} x={x} z={z} leito={leito} referencia={referencia} fluido={agua:?}");
    assert!(!agua.is_empty(), "não vale corrigir secando a coluna");
    assert!(
        agua.last().is_some_and(|&y| y <= referencia),
        "fluido acima da superfície do curso"
    );
    assert!(
        agua.windows(2).all(|par| par[1] == par[0] + 1),
        "coluna com lacuna vertical no fluido"
    );
}
