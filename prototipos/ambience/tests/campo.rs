use techcraft_ambience::{
    Biome, ChunkKey, Environment, Exposure, Field, FrontView, Millis, SaveError, Session, Smoothed,
    Terrain, CELLS, DAY_MS, EPOCH_MS,
};
const SEED: u64 = 0x5445434843524146;
fn terrain() -> Terrain {
    Terrain {
        altitude: 64.0,
        ..Terrain::default()
    }
}
fn witness(f: Field, t: Millis) -> FrontView {
    f.prepare(1024, 1024, t)
        .fronts()
        .find(|v| v.center.iter().all(|a| (400.0..1600.0).contains(a)))
        .expect("frente no interior da macro")
}
fn city(f: Field, t: Millis) -> (i32, i32) {
    let v = witness(f, t);
    (v.center[0].round() as i32, v.center[1].round() as i32)
}

#[test]
fn moving_front_continuous_through_region() {
    let f = Field::new(SEED);
    let t = 620_000;
    let v = witness(f, t);
    let b = f
        .prepare(1024, 1024, t + 120_000)
        .fronts()
        .find(|w| w.id == v.id)
        .unwrap();
    let dx = b.center[0] - v.center[0];
    let dz = b.center[1] - v.center[1];
    let displacement = dx.hypot(dz);
    assert!((60.0..=108.0).contains(&displacement));
    assert!((dx - 120.0 * v.velocity[0] as f64).abs() < 0.002);
    let (x, z) = city(f, t);
    let p = f.sample(x, z, t, terrain());
    let mut last = p.rain;
    let mut jump = 0.0_f32;
    for s in 1..=600 {
        let next = f.sample(x, z, t + s * 1000, terrain()).rain;
        jump = jump.max((last - next).abs());
        last = next;
    }
    assert!(p.rain > 0.3 && last < p.rain * 0.65 && jump < 0.015);
    println!("frente:id={:016x}; passo_120s_m={displacement:.4}; chuva_inicial={:.5}; depois_600s={last:.5}; max_delta_1s={jump:.6}",v.id,p.rain);
}

#[test]
fn terrain_changes_lee_and_precipitation_phase_at_same_clock() {
    let f = Field::new(SEED);
    let ms = 620_000;
    let (x, z) = city(f, ms);
    let p = f.sample(x, z, ms, terrain());
    let len = p.wind[0].hypot(p.wind[1]);
    let slope = p.wind.map(|s| 0.38 * s / len);
    let windward = f.sample(x, z, ms, Terrain { slope, ..terrain() });
    let leeward = f.sample(
        x,
        z,
        ms,
        Terrain {
            slope: slope.map(|s| -s),
            ridges: [92.0; 4],
            ..terrain()
        },
    );
    assert!(windward.precipitation > 2.3 * leeward.precipitation);
    let peak = f.sample(
        x,
        z,
        ms,
        Terrain {
            altitude: 310.0,
            ..terrain()
        },
    );
    let zero = f.sample(
        x,
        z,
        ms,
        Terrain {
            altitude: 64.0 + p.temperature_c / 0.083,
            ..terrain()
        },
    );
    assert!(p.rain > 0.2 && p.snow == 0.0);
    assert!(peak.snow > 0.2 && peak.rain == 0.0);
    assert!(
        zero.rain > 0.12
            && zero.snow > 0.12
            && (zero.rain + zero.snow - zero.precipitation).abs() < 1e-6
    );
    println!("relevo:barlavento={:.5}; sotavento={:.5}; vale_temp={:.3}; vale_chuva={:.5}; pico_temp={:.3}; pico_neve={:.5}; mistura_razao_neve={:.5}",
        windward.precipitation,leeward.precipitation,p.temperature_c,p.rain,peak.temperature_c,peak.snow,zero.snow_fraction);
}

#[test]
fn seasons_shift_same_slope_at_same_hour() {
    let f = Field::new(SEED);
    let t = Terrain {
        biome: Biome::Boreal,
        ..terrain()
    };
    let summer = f.sample(180, 430, 12 * DAY_MS + DAY_MS / 2, t);
    let winter = f.sample(180, 430, 36 * DAY_MS + DAY_MS / 2, t);
    assert!(
        summer.temperature_c > 15.0
            && winter.temperature_c < 0.0
            && summer.temperature_c - winter.temperature_c > 23.0
    );
    println!(
        "estacoes:verao_c={:.4}; inverno_c={:.4}",
        summer.temperature_c, winter.temperature_c
    );
}

#[test]
fn wet_surface_dries_after_front_and_roof_stays_dry() {
    let f = Field::new(SEED);
    let t = 620_000;
    let (x, z) = city(f, t);
    let key = ChunkKey {
        x: x.div_euclid(16),
        z: z.div_euclid(16),
    };
    let feature = Terrain {
        biome: Biome::Desert,
        ..terrain()
    };
    let mut s = Session::new(SEED, t);
    let mut local = [feature; CELLS];
    local[0].exposure = Exposure {
        sky: 0.2,
        rain: 0.0,
        wind: 0.15,
    };
    for i in 1..=8 {
        let ms = t + i * 18_000;
        assert!(s.advance_to(ms));
        assert!(s.update_surface(&f.prepare(x, z, ms), key, &local, 18_000));
    }
    let wet = s.surfaces()[&key].cells[1].wet;
    assert!(wet > 0.5 && s.surfaces()[&key].cells[0].wet == 0.0);
    let [qx, qz] = key.center(1).unwrap();
    let dry = (1_000_000..DAY_MS * 8)
        .step_by(30_000)
        .find(|&m| {
            (0..8).all(|i| {
                let a = f.sample(qx, qz, m + i * 30_000, feature);
                a.rain < 0.015 && a.solar > 0.35
            })
        })
        .expect("sol sem chuva por 240 segundos");
    for i in 0..8 {
        let m = dry + i * 30_000;
        assert!(s.advance_to(m));
        assert!(s.update_surface(&f.prepare(x, z, m), key, &local, 30_000));
    }
    let end = s.surfaces()[&key].cells[1].wet;
    assert!(end < wet * 0.35);
    println!(
        "solo:molhado={wet:.6}; cobertura={:.6}; seca_240s={end:.6}; janela_seca_ms={dry}",
        s.surfaces()[&key].cells[0].wet
    );
}
#[test]
fn snow_accumulates_then_melts_coupled_to_heat() {
    let f = Field::new(SEED);
    let t = 620_000;
    let (x, z) = city(f, t);
    let k = ChunkKey {
        x: x.div_euclid(16),
        z: z.div_euclid(16),
    };
    let mut s = Session::new(SEED, t);
    let biome = Terrain {
        altitude: 286.0,
        ..terrain()
    };
    for i in 1..=10 {
        let ms = t + i * 12_000;
        s.advance_to(ms);
        assert!(s.update_surface(&f.prepare(x, z, ms), k, &[biome; CELLS], 12_000));
    }
    let snow = s.surfaces()[&k].cells[1].snow;
    assert!(snow > 0.25);
    let t = 12 * DAY_MS + DAY_MS / 2;
    for i in 1..=8 {
        let ms = t + i * 15_000;
        s.advance_to(ms);
        assert!(s.update_surface(&f.prepare(x, z, ms), k, &[biome; CELLS], 15_000));
    }
    let v = s.surfaces()[&k].cells[1];
    assert!(v.snow < snow * 0.35);
    println!(
        "neve:acumulada={snow:.6}; depois_120s_verao={:.6}; umidade={:.6}",
        v.snow, v.wet
    );
}

#[test]
fn cache_order_macro_boundary_and_negative_coordinates() {
    let f = Field::new(SEED);
    let sites = [
        (-2049, 2047),
        (-2048, 2048),
        (-1, 0),
        (0, -1),
        (0, 0),
        (2047, 2047),
        (2048, 2048),
        (2049, 2049),
        (i32::MIN, i32::MAX),
        (i32::MAX, i32::MAX),
        (1024, 1024),
    ];
    for ms in [
        0,
        100_000,
        EPOCH_MS - 1,
        EPOCH_MS,
        EPOCH_MS + 1,
        EPOCH_MS * 619 + 733_102,
        u64::MAX - 42,
    ] {
        let flat: Vec<_> = sites
            .iter()
            .map(|&(x, z)| f.sample(x, z, ms, terrain()))
            .collect();
        for ((x, z), (i, &v)) in sites
            .iter()
            .copied()
            .rev()
            .zip(flat.iter().enumerate().rev())
        {
            let p = f.prepare(sites[i / 2].0, sites[i / 2].1, ms);
            assert_eq!(p.sample(x, z, terrain()), v);
        }
    }
    let (x, z) = (2047, 1040);
    let ms = 620_000;
    let on = f.sample(x, z, ms, terrain());
    let across = f.sample(x + 1, z, ms, terrain());
    assert!((on.precipitation - across.precipitation).abs() < 0.006);
    assert_ne!(
        f.sample(1024, 1024, 620_000, terrain()),
        Field::new(4).sample(1024, 1024, 620_000, terrain())
    );
    println!("determinismo:77 consultas em ordem inversa, inclusive fronteiras e i32 extremos");
}
fn drive(s: &mut Session, ms: Millis, k: ChunkKey) {
    assert!(s.advance_to(ms));
    let [x, z] = k.center(0).unwrap();
    let p = s.field().prepare(x, z, ms);
    s.sample_listener(&p, x, z, terrain()).unwrap();
    assert!(s.update_surface(&p, k, &[terrain(); CELLS], 3000));
}
#[test]
fn save_replay_without_loaded_chunks_has_exact_continuation() {
    let k = ChunkKey { x: 64, z: 48 };
    let mut a = Session::new(SEED, 620_000);
    for i in 1..=30 {
        drive(&mut a, 620_000 + i * 3000, k);
    }
    let bytes = a.save();
    let mut b = Session::load(&bytes).unwrap();
    assert_eq!(bytes, b.save());
    assert_eq!(a, b);
    // Simula o relógio avançando 40 dias, sem atualizar nenhuma célula.
    let now = 40 * DAY_MS + 900_000;
    assert!(a.advance_to(now) && b.advance_to(now));
    assert_eq!(a.surfaces()[&k].last, 710_000);
    let [x, z] = k.center(0).unwrap();
    assert_eq!(
        a.field().sample(x, z, now, terrain()),
        b.field().sample(x, z, now, terrain())
    );
    let last = a.take_surface(k).unwrap();
    assert!(a.restore_surface(k, last));
    for i in 1..=40 {
        drive(&mut a, now + 3000 * i, k);
        drive(&mut b, now + 3000 * i, k);
        assert_eq!(a.save(), b.save());
    }
    let mut changed = bytes;
    changed[10] ^= 0x55;
    assert!(matches!(
        Session::load(&changed),
        Err(SaveError::Corruption)
    ));
    assert!(Session::load(&changed[..7]).is_err());
    println!(
        "save:bytes={}; 40 dias descarregados e 40 passos de replay idênticos",
        a.save().len()
    );
}
#[test]
fn filter_time_constants_are_distinct_and_stale_inputs_rejected() {
    let mut s = Smoothed::default();
    let a = Environment::default();
    let b = Environment {
        temperature_c: 10.0,
        wind: [10.0, 0.0],
        humidity: 1.0,
        precipitation: 1.0,
        rain: 1.0,
        snow_fraction: 0.0,
        ..a
    };
    assert_eq!(s.update(10_000, a), Some(a));
    let sample = s.update(11_000, b).unwrap();
    assert!(
        sample.wind[0] / 10.0 > sample.precipitation
            && sample.precipitation > sample.temperature_c / 10.0
            && sample.temperature_c / 10.0 > sample.humidity
    );
    assert_eq!(s.update(10_900, b), None);
    let mut state = Session::new(SEED, 10_000);
    let k = ChunkKey { x: 0, z: 0 };
    let good = state.field().prepare(0, 0, 10_000);
    assert!(state.update_surface(&good, k, &[terrain(); CELLS], 1000));
    assert!(!state.update_surface(&good, k, &[terrain(); CELLS], 1000));
    assert!(!state.update_surface(
        &Field::new(5).prepare(0, 0, 10_000),
        k,
        &[terrain(); CELLS],
        1000
    ));
}
