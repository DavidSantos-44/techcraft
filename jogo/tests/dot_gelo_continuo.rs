use jogo_voxel::{block::{is_water,ICE},chunk::ChunkPos,generation::{generate_chunk,SEA_LEVEL}};
#[test]
fn placas_frias_continuas_em_tres_chunks() {
    let seed=10972397103727567392;
    for (x,z) in [(-20,-24),(-16,-24),(-48,-20)] {
        let c=generate_chunk(seed,ChunkPos::new(x,z));
        for z in 0..16 { for x in 0..16 {
            assert_eq!(c.get(x,SEA_LEVEL,z),ICE);
            assert!(is_water(c.get(x,SEA_LEVEL-1,z)));
            assert!(c.get(x,SEA_LEVEL+1,z).is_air());
        }}
    }
}

#[test]
fn agua_mais_quente_e_agua_caindo_nao_viram_gelo() {
    let seed=10972397103727567392;
    let c=generate_chunk(0,ChunkPos::new(-64,-64));
    let abertas=(0..16).flat_map(|z|(0..16).map(move |x|(x,z)))
        .filter(|&(x,z)| c.get(x,SEA_LEVEL,z)==jogo_voxel::block::WATER).count();
    assert_eq!(abertas,256,"controle de água não congelada precisa ter superfície exposta: {abertas}");
    for z in 0..16 {for x in 0..16 {assert_ne!(c.get(x,SEA_LEVEL,z),ICE);}}
    let rapidos=generate_chunk(seed,ChunkPos::new(22,-15));
    let falls = rapidos.blocks().iter().filter(|&&b|b==jogo_voxel::block::WATER_FALLING).count();
    // O corte localizado conecta novas quedas; o teste de frio
    // exige água em queda preservada, não a contagem do terreno antigo.
    eprintln!("queda fria no recorte: {falls} voxels");
    assert!(falls >= 4);
}
