use jogo_voxel::end_city_scene::ship_progression::{replay, walk};
use jogo_voxel::block::AIR;
use jogo_voxel::dimension::Dimension;
use jogo_voxel::end_city::load_baked_catalog;
use jogo_voxel::end_city_scene::qa_layout;
use jogo_voxel::math::IVec3;
use jogo_voxel::world::World;

fn main() {
    let path = std::env::args_os().nth(1).expect("caminho do JAR local");
    let catalog = load_baked_catalog(std::path::Path::new(&path)).expect("catálogo da instalação");
    use jogo_voxel::vanilla_loot::ChestLootKind;
    let source = jogo_voxel::vanilla_data::load_from_path(std::path::Path::new(&path))
        .expect("dados da instalação");
    if source.chest_loot(ChestLootKind::OuterIsland).is_some() {
        println!("Tabela oficial do baú integralmente reconhecida.");
    } else {
        println!(
            "Tabela oficial do baú não reconhecida: {:?}",
            source
                .loot
                .chest_fallback_reasons
                .get(&ChestLootKind::OuterIsland)
        );
    }
    for seed in [0, 1, 2, 3, 4, 5, 91, 117] {
        let mut world = World::new_dimension(seed, Dimension::Final);
        let scene = qa_layout(world.seed, &catalog).expect("montagem QA");
        let chunks = scene.chunks();
        let count = chunks.len();
        world.insert_chunks_batch(chunks);
        assert_eq!(scene.install_ship_frames(&mut world), 1);
        assert_eq!(scene.install_ship_frames(&mut world), 0);
        let frame = world.item_frames()[0];
        assert_eq!(
            world.get_block(frame.support()),
            jogo_voxel::block::PURPUR_BLOCK
        );
        let guards = scene.install_shulker_sentries(&world);
        let n_guards = guards.guards.len();
        assert!(n_guards >= 3);
        println!("seed {seed}: {n_guards} sentinelas ancorados");
        assert_eq!(scene.install_ship_treasures(&mut world), 2);
        assert_eq!(scene.install_ship_treasures(&mut world), 0);
        let m = scene.markers();
        let start = scene.entrance.expect("porta da sala inicial");
        let goal = m.iter().find(|(_, n)| *n == "Elytra").unwrap().0 + IVec3::new(0, -1, 0);
        let route = walk(&world, start, goal)
            .unwrap_or_else(|| panic!("seed {seed}: rota sala→porão não encontrada"));
        let ticks = replay(&world, start, &route)
            .unwrap_or_else(|e| panic!("seed {seed}: replay de física: {e}"));
        println!(
            "seed {seed}: rota {} passos; física {ticks} ticks a 40 Hz",
            route.len()
        );
        for &(p, n) in &m {
            let block = world.get_block(p);
            if n == "Elytra" {
                assert_eq!(block, AIR, "marker no navio substituído por bloco");
            }
        }
        assert_eq!(m.iter().filter(|(_, n)| *n == "Elytra").count(), 1);
        assert_eq!(m.iter().filter(|(_, n)| *n == "Chest").count(), 2);
        for (x, z, top, _) in jogo_voxel::endgame::outer_islands(world.seed) {
            let a = IVec3::new(x, top + 3, z);
            if world.is_resident(a) {
                assert_eq!(
                    world.get_block(a),
                    jogo_voxel::block::CHEST,
                    "baú provisório em {a:?}"
                );
            }
        }
        println!(
            "seed {seed}: {count} chunks; origem {:?}; marcas {m:?}",
            scene.foundation().origin
        );
    }
}
