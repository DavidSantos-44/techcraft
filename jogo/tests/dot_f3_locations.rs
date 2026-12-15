use jogo_voxel::{perf::F3SpatialCache, structures::nearest_structure, village::nearest_village};
#[test]
fn f3_cache_nao_muda_localizacao_empates_ou_distancia() {
    let mut cache=F3SpatialCache::default();
    for seed in [10972397103727567392, 0, 21, 6688295476068342632] {
        for base in [-641,-321,-161,-1,159,319,639] {
            for delta in 0..8 {
                let (x,z)=(base+delta,-base+2*delta);
                assert_eq!(cache.structure(seed,x,z),nearest_structure(seed,x,z));
                assert_eq!(cache.village(seed,x,z),nearest_village(seed,x,z));
            }
        }
    }
    // Mudança de seed na mesma região invalida ambas as listas.
    for seed in [10972397103727567392, 0, 21, 10972397103727567392] {
        assert_eq!(cache.structure(seed, 336,-248),nearest_structure(seed,336,-248));
        assert_eq!(cache.village(seed, 336,-248),nearest_village(seed,336,-248));
    }
}
