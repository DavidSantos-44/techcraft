//! #12: na seed indicada para a prévia, as quatro pontas longas abaixo tinham
//! ar sobre o último tronco. Usa generate_chunk dos dois lados de
//! cada costura, não uma árvore fabricada pela própria fixture.
use jogo_voxel::{
    block::{ACACIA_LEAVES, ACACIA_LOG},
    chunk::ChunkPos,
    generation::generate_chunk,
};

#[test]
fn copa_da_acacia_cobre_o_corte_do_galho_longo_nas_quatro_costuras() {
    const SEED: u64 = 10972397103727567392;
    for (source, tip, dir) in [
        ((-34, 141, -1435), (-32, 147, -1435), (1, 0)),
        ((-304, 132, -1377), (-306, 139, -1377), (-1, 0)),
        ((-266, 148, -1297), (-266, 154, -1295), (0, 1)),
        ((304, 143, -1295), (304, 150, -1297), (0, -1)),
    ] {
        let (sx, ground, sz) = source;
        let (tx, ty, tz) = tip;
        let a = ChunkPos::from_world(sx, sz);
        let b = ChunkPos::from_world(tx, tz);
        assert_ne!(a, b, "{source:?} -> {tip:?}");
        let first = generate_chunk(SEED, a);
        let second = generate_chunk(SEED, b);
        let read = |x: i32, y: i32, z: i32| {
            let cp = ChunkPos::from_world(x, z);
            let c = if cp == a { &first } else {
                assert_eq!(cp, b, "{x}/{z}");
                &second
            };
            c.get(x.rem_euclid(16), y, z.rem_euclid(16))
        };
        assert_eq!(read(sx, ground + 1, sz), ACACIA_LOG, "{source:?}");
        assert_eq!(read(tx - dir.0, ty - 1, tz - dir.1), ACACIA_LOG, "{tip:?}");
        assert_eq!(read(tx, ty, tz), ACACIA_LOG, "{tip:?}");
        assert_eq!(read(tx, ty + 1, tz), ACACIA_LEAVES, "corte nu em {tip:?}");
        assert_eq!(read(sx, ty, sz), ACACIA_LEAVES, "camada superior em {source:?}");
    }
}
