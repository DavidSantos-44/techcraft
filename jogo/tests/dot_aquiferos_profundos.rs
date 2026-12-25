use jogo_voxel::{
    block::{AIR, LAVA, WATER},
    chunk::ChunkPos,
    generation::{generate_chunk, terrain_height, SEA_LEVEL},
    geography::find_spawn,
};

#[test]
fn terra_firme_tem_cavernas_profundas_e_aquiferos() {
    let (mut dry, mut wet, mut lava) = (0, 0, 0);
    for seed in [0, 5, 7] {
        let (x, z) = find_spawn(seed);
        let first = ChunkPos::from_world(x, z).offset(-2, -2);
        for dz in 0..4 {
            for dx in 0..4 {
                let c = generate_chunk(seed, first.offset(dx, dz));
                let (ox, oz) = c.pos.origin();
                for z in 0..16 {
                    for x in 0..16 {
                        let h = terrain_height(seed, ox + x, oz + z);
                        if h <= SEA_LEVEL {
                            continue;
                        }
                        for y in 8..48 {
                            match c.get(x, y, z) {
                                AIR if y >= 20 => dry += 1,
                                WATER if y >= 10 => {
                                    wet += 1;
                                    assert_ne!(c.get(x, y - 1, z), AIR, "água suspensa na caverna");
                                }
                                LAVA if y <= 9 => lava += 1,
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!("Y exibido −44..−17: {dry} ar; aquífero −54..−17: {wet}; lava no fundo: {lava}");
    assert!(dry > 64, "cavernas sob a terra permanecem afogadas");
    assert!(wet > 1_000, "drenagem total eliminou aquíferos");
    assert!(lava > 0, "lava profunda desapareceu");
}

#[test]
fn oceano_permanece_cheio_e_recarga_independe_da_ordem() {
    let seed = 0;
    let p = ChunkPos::new(-64, -64);
    let a = generate_chunk(seed, p);
    let _neighbor = generate_chunk(seed, p.offset(-1, 0));
    let b = generate_chunk(seed, p);
    assert_eq!(a.blocks(), b.blocks());
    let (ox, oz) = p.origin();
    for z in 0..16 {
        for x in 0..16 {
            let h = terrain_height(seed, ox + x, oz + z);
            assert!(h < SEA_LEVEL);
            assert_eq!(a.get(x, SEA_LEVEL, z), WATER);
            let bottom=a.get(x,h+1,z);
            if bottom==jogo_voxel::tartaruga::SEAGRASS{
                // New aquatic plant legitimately occupies the floor cell;
                // require the immediately overlying natural source water.
                assert_eq!(a.get(x,h+2,z),WATER);
            }else{assert_eq!(bottom,WATER);}
        }
    }
}
