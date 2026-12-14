use jogo_voxel::{
    chunk::ChunkPos,
    dimension::Dimension,
    generation::{generate_chunk, generate_chunk_for, generate_chunk_with_river_flow},
    jobs::GenerationPool,
    world::World,
};

#[test]
fn modo_experimental_e_explicito_e_compartilhado_pelos_workers() {
    let exe = std::env::current_exe().unwrap();
    if let Ok(mode) = std::env::var("TECHCRAFT_RIO_LAB_EXPECTED_TEST") {
        let seed = 15519864123447623592;
        let pos = ChunkPos::new(-23, -21);
        let legacy = generate_chunk(seed, pos);
        let candidate = generate_chunk_with_river_flow(seed, pos);
        assert_ne!(
            legacy.blocks(),
            candidate.blocks(),
            "a cena precisa distinguir os dois modos"
        );
        let expected = if mode == "experimental" {
            &candidate
        } else {
            &legacy
        };
        assert_eq!(
            generate_chunk_for(Dimension::Overworld, seed, pos).blocks(),
            expected.blocks()
        );
        let mut world = World::new(seed);
        assert_eq!(world.ensure_chunk(pos).blocks(), expected.blocks());
        let mut pool = GenerationPool::new(1);
        pool.submit(seed, pos);
        let start = std::time::Instant::now();
        loop {
            if let Some((dimension, returned_seed, generated)) = pool.try_recv() {
                assert_eq!(
                    (dimension, returned_seed, generated.pos),
                    (Dimension::Overworld, seed, pos)
                );
                assert_eq!(generated.blocks(), expected.blocks());
                break;
            }
            assert!(
                start.elapsed() < std::time::Duration::from_secs(15),
                "worker não respondeu"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        return;
    }
    for (flag, expected) in [
        (None, "normal"),
        (Some("0"), "normal"),
        (
            Some("1"),
            if cfg!(feature = "river-lab") {
                "experimental"
            } else {
                "normal"
            },
        ),
    ] {
        let mut child = std::process::Command::new(&exe);
        child
            .args([
                "--exact",
                "modo_experimental_e_explicito_e_compartilhado_pelos_workers",
                "--nocapture",
            ])
            .env("TECHCRAFT_RIO_LAB_EXPECTED_TEST", expected)
            .env_remove("TECHCRAFT_RIO_LAB");
        if let Some(flag) = flag {
            child.env("TECHCRAFT_RIO_LAB", flag);
        }
        let got = child.output().unwrap();
        assert!(
            got.status.success(),
            "flag={flag:?}\n{}\n{}",
            String::from_utf8_lossy(&got.stdout),
            String::from_utf8_lossy(&got.stderr)
        );
    }
}
