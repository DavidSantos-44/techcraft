use jogo_voxel::vanilla_structure::load_end_city_jar;
use std::collections::BTreeSet;

fn main() {
    let p = std::env::args_os()
        .nth(1)
        .expect("caminho do jar Java instalado");
    let catalog = load_end_city_jar(std::path::Path::new(&p)).expect("ler os 20 moldes");
    let mut states = BTreeSet::new();
    let mut blocks = 0;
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
    println!(
        "{} peças, {blocks} células e {} nomes de bloco: {states:?}",
        catalog.len(),
        states.len()
    );
}
