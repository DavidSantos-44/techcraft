use std::{hint::black_box, time::Instant};
use techcraft_ambience::{Biome, ChunkKey, Field, Prepared, Session, Smoothed, Terrain, CELLS};
const SEED: u64 = 0x5445434843524146;
const MS: u64 = 620_000;
const REPETITIONS: usize = 100;
const QUERIES: usize = 512;
const SURFACE_CALLS: usize = 256;

fn execute(case: &str, batch: usize, mut f: impl FnMut(usize)) {
    for i in 0..batch {
        f(i);
    }
    let mut samples = Vec::with_capacity(REPETITIONS);
    for rep in 0..REPETITIONS {
        let start = Instant::now();
        for i in 0..batch {
            f(i);
        }
        let elapsed = start.elapsed().as_nanos();
        samples.push(elapsed);
        println!("{case},{rep},{batch},{elapsed}");
    }
    samples.sort_unstable();
    let q = |p: usize| samples[(REPETITIONS * p).div_ceil(100) - 1] as f64 / batch as f64;
    eprintln!(
        "{case}: n={REPETITIONS}x{batch}; p50_ns={:.1}; p95_ns={:.1}; p99_ns={:.1}; max_ns={:.1}",
        q(50),
        q(95),
        q(99),
        q(100)
    );
}
fn main() {
    let f = Field::new(SEED);
    let site = |i: usize| (950 + (i % 128) as i32, 950 + ((i / 4) % 128) as i32);
    let terrain = |i: usize| Terrain {
        altitude: 60.0 + (i % 100) as f32,
        canopy: 0.55,
        water: 0.2,
        valley: 0.45,
        biome: Biome::Temperate,
        slope: [0.16, -0.07],
        ridges: [28.0, 0.0, 0.0, 28.0],
        ..Terrain::default()
    };
    let cached = f.prepare(1024, 1024, MS);
    let mut filter = Smoothed::default();
    let mut time = MS;
    let mut surface = Session::new(SEED, MS);
    let cells = [terrain(0); CELLS];
    let key = ChunkKey { x: 64, z: 64 };
    println!("case,rep,ops,batch_ns");
    execute("prepare_macro", QUERIES, |i| {
        let (x, z) = site(i);
        black_box(f.prepare(black_box(x), black_box(z), black_box(MS)));
    });
    execute("sample_pura", QUERIES, |i| {
        let (x, z) = site(i);
        black_box(f.sample(
            black_box(x),
            black_box(z),
            black_box(MS),
            black_box(terrain(i)),
        ));
    });
    execute("sample_preparada", QUERIES, |i| {
        let (x, z) = site(i);
        black_box(cached.sample(black_box(x), black_box(z), black_box(terrain(i))));
    });
    let target = cached.sample(1023, 1002, terrain(0));
    execute("filtro", QUERIES, |_| {
        time += 100;
        black_box(filter.update(time, black_box(target)).unwrap());
    });
    time = MS;
    execute("passo_16_celulas", SURFACE_CALLS, |_| {
        time += 1000;
        let p = f.prepare(1024, 1024, time);
        surface.advance_to(time);
        assert!(surface.update_surface(&p, key, black_box(&cells), 1000));
    });
    let mut pack = Session::new(SEED, MS);
    time = MS;
    let mut current = Smoothed::default();
    execute("lote_8_chunks_16_sondas", 64, |_| {
        time += 1000;
        pack.advance_to(time);
        let prepared = f.prepare(1024, 1024, time);
        for i in 0..16 {
            let (x, z) = site(i);
            black_box(prepared.sample(black_box(x), black_box(z), black_box(terrain(i))));
        }
        current
            .update(time, prepared.sample(1020, 1018, terrain(0)))
            .unwrap();
        for z in 64..66 {
            for x in 64..68 {
                assert!(pack.update_surface(&prepared, ChunkKey { x, z }, black_box(&cells), 1000));
            }
        }
    });
    eprintln!("prepared_size_bytes={}; listener_size_bytes={}; surface_size_bytes={}; save_8_chunks_bytes={}; fronts_reference={}",
        std::mem::size_of::<Prepared>(),std::mem::size_of::<Smoothed>(),std::mem::size_of::<techcraft_ambience::Surface>(),
        pack.save().len(),cached.fronts().count());
}
