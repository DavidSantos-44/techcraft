use jogo_voxel::vanilla_structure::load_end_city_jar;
use jogo_voxel::{
    chunk::{Chunk, ChunkPos},
    end_city::load_baked_catalog,
    math::IVec3,
};
use std::collections::BTreeSet;

fn main() {
    let p = std::env::args_os()
        .nth(1)
        .expect("caminho do jar Java instalado");
    let catalog = load_end_city_jar(std::path::Path::new(&p)).expect("ler os 20 moldes");
    let baked_catalog = load_baked_catalog(std::path::Path::new(&p)).expect("compilar rotações");
    let mut states = BTreeSet::new();
    let mut blocks = 0;
    let mut baked_pending = 0;
    let mut baked_markers = 0;
    let mut stamp_total = 0;
    for (name, part) in &catalog {
        blocks += part.cells.len();
        let mut rotated = part.clone();
        for _ in 0..4 {
            rotated = rotated.rotated_clockwise();
            assert!(rotated.cells.iter().all(|c| c
                .pos
                .into_iter()
                .zip(rotated.size)
                .all(|(p, d)| (0..d).contains(&p))));
        }
        assert_eq!(&rotated, part);
        let baked = &baked_catalog[name][0];
        let mut stamped = 0;
        for z in -1..4 {
            for x in -1..4 {
                let mut chunk = Chunk::new(ChunkPos::new(x, z));
                stamped += baked.stamp_chunk(&mut chunk, IVec3::new(-1, 160, -1), true);
            }
        }
        assert_eq!(
            stamped + baked.pending.len() + baked.markers.len(),
            part.cells.len(),
            "{name}"
        );
        baked_pending += baked.pending.len();
        baked_markers += baked.markers.len();
        stamp_total += stamped;
        states.extend(part.palette.iter().map(|s| s.name.as_str()));
        let markers: Vec<_> = part
            .cells
            .iter()
            .filter_map(|b| b.marker.as_deref())
            .collect();
        let entities: Vec<_> = part
            .entities
            .iter()
            .map(|e| (e.name.as_str(), e.item.as_deref(), e.facing))
            .collect();
        println!(
            "{name}: {:?} {} blocos; marcadores={markers:?}; entidades={entities:?}",
            part.size,
            part.cells.len()
        );
    }
    println!("Baked: {stamp_total} células de terreno/ar, {baked_markers} marcadores e {baked_pending} adereços pendentes.");
    println!(
        "{} peças, {blocks} células e {} nomes de bloco: {states:?}",
        catalog.len(),
        states.len()
    );
}
