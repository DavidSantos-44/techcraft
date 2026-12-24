//! Calls the actual entity/precipitation composer with a frozen simulation.
//! GPU, window, game tick, chunk generation, and checksums are not timed.
use super::*;
use std::hint::black_box;

fn fixture() -> App {
    let mut app = App::build(AudioEngine::silent_for_test);
    let (seed, x, ground, z) = [61, 0, 5, 7, 19]
        .into_iter()
        .find_map(|seed| {
            let (x, y, z) = crate::generation::find_dry_spawn(seed)?;
            let biome = crate::biome::biome_at(seed, x, z);
            (precipitation_at(crate::weather::WeatherKind::Rain, biome) == Precipitation::Rain)
                .then_some((seed, x, y, z))
        })
        .expect("seed com chuva líquida");
    app.world = World::new(seed);
    app.base_seed = seed;
    let cp = ChunkPos::from_world(x, z);
    app.world.generate_area(cp, 2);
    app.player = Player::new(Vec3::new(
        x as f32 + 0.5,
        ground as f32 + 4.0,
        z as f32 + 0.5,
    ));
    app.screen = ShellScreen::Playing;
    app.config.preset = GraphicsPreset::Bonito;
    app.config.radius = 6;
    app.weather = crate::weather::Weather::from_save(crate::weather::WeatherKind::Rain, 300.0, 61);
    app.amb_env.precipitacao = 1.0;
    app.amb_env.fracao_neve = 0.0;
    app.amb_ms = 4500;
    let stack = ItemStack::new(&app.items, crate::item::ITEM_DIAMOND, 1);
    for i in 0..12 {
        let offset = Vec3::new((i % 6) as f32 * 0.4, 0.75, -(i / 6 + 1) as f32);
        app.drops
            .push(DroppedItem::new(stack, app.player.pos + offset, Vec3::ZERO));
    }
    app
}

fn render_sample(app: &mut App, time: f32) -> (Vec<GpuVertex>, u128) {
    let start = Instant::now();
    let vertices = app.take_entity_frame(time);
    (vertices, start.elapsed().as_nanos())
}

fn return_sample(app: &mut App, vertices: Vec<GpuVertex>) {
    app.recycle_entity_frame(vertices);
}

#[test]
#[ignore = "Medicao CPU A/B de QA: GPU, FPS e espera do monitor nao entram"]
fn chuva_cpu_ab() {
    const FRAMES: usize = 240;
    println!("CHUVA_IMPLEMENTACAO integrada");
    let mut app = fixture();
    let (wet, _) = render_sample(&mut app, 0.75);
    let wet_count = wet.len();
    return_sample(&mut app, wet);
    let wet_weather = app.weather;
    app.weather.kind = crate::weather::WeatherKind::Clear;
    let (dry, _) = render_sample(&mut app, 0.75);
    let dry_count = dry.len();
    return_sample(&mut app, dry);
    app.weather = wet_weather;
    assert!(
        wet_count >= dry_count + 20 * 36,
        "chuva insuficiente: {wet_count} vs {dry_count}"
    );
    for n in 0..30 {
        let (v, _) = render_sample(&mut app, n as f32 / 60.0);
        return_sample(&mut app, v);
    }
    let mut times = Vec::with_capacity(FRAMES);
    let mut count = 0;
    let mut fingerprint = 0xcbf29ce484222325u64;
    for n in 0..FRAMES {
        let (vertices, ns) = render_sample(&mut app, black_box(n as f32 / 60.0));
        count += vertices.len();
        let bytes: &[u8] = bytemuck::cast_slice(&vertices);
        for byte in (vertices.len() as u32)
            .to_le_bytes()
            .into_iter()
            .chain(bytes.iter().copied())
        {
            fingerprint = (fingerprint ^ byte as u64).wrapping_mul(0x100000001b3);
        }
        let recycle_start = Instant::now();
        return_sample(&mut app, vertices);
        times.push(ns + recycle_start.elapsed().as_nanos());
    }
    times.sort_unstable();
    println!("CHUVA_GEOMETRIA {fingerprint:016x} {count} {FRAMES} {wet_count} {dry_count}");
    println!(
        "CHUVA_CPU_NS {} {}",
        times[FRAMES / 2],
        times[(FRAMES * 95 / 100) - 1]
    );
}
