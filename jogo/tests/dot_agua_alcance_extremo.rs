use jogo_voxel::{
    block::{fluid_info, FluidKind, STONE},
    fluid::{empty_bucket, fill_bucket, FluidSystem},
    item::{ITEM_BUCKET, ITEM_WATER_BUCKET},
    math::IVec3,
    world::World,
};

fn water(w: &World, x: i32, y: i32) -> Option<(u8, bool)> {
    match fluid_info(w.get_block(IVec3::new(x, y, 1))) {
        Some((FluidKind::Water, level, falling)) => Some((level, falling)),
        _ => None,
    }
}

#[test]
fn queda_reinicia_alcance_sem_criar_fonte_e_seca_sem_alimentacao() {
    let src = IVec3::new(1, 101, 1);
    for distance in 1..=8 {
        let drop_x = 1 + distance;
        let mut w = World::new(0);
        for x in 0..=22 {
            let floor = if x < drop_x { 100 } else { 98 };
            for y in 96..=floor {
                w.set_block_quiet(IVec3::new(x, y, 1), STONE);
            }
            for y in 99..=102 {
                for z in [0, 2] {
                    w.set_block_quiet(IVec3::new(x, y, z), STONE);
                }
            }
        }
        for x in [0, 22] {
            for y in 99..=102 {
                w.set_block_quiet(IVec3::new(x, y, 1), STONE);
            }
        }
        let mut f = FluidSystem::new();
        assert_eq!(
            empty_bucket(&mut w, src, ITEM_WATER_BUCKET),
            Some(ITEM_BUCKET)
        );
        f.notify(src);
        let positions = [
            (2, 101),
            (drop_x, 101),
            (drop_x, 100),
            (drop_x, 99),
            (drop_x + 1, 99),
            (drop_x + 7, 99),
        ];
        let mut arrival = [None; 6];
        for tick in 1..=180 {
            f.tick(&mut w, 0.05);
            for (i, (x, y)) in positions.into_iter().enumerate() {
                if arrival[i].is_none() && water(&w, x, y).is_some() {
                    arrival[i] = Some(tick);
                }
            }
        }
        let tally = |w: &World| {
            (1..22)
                .flat_map(|x| (99..=101).map(move |y| (x, y)))
                .filter_map(|(x, y)| water(w, x, y))
                .fold([0usize; 3], |mut a, (l, fall)| {
                    a[if fall {
                        2
                    } else if l == 0 {
                        0
                    } else {
                        1
                    }] += 1;
                    a
                })
        };
        let before = tally(&w);
        assert_eq!(
            before[0], 1,
            "a base da queda não pode se tornar fonte renovável"
        );
        for step in 1..=distance.min(7) {
            assert_eq!(water(&w, 1 + step, 101), Some((step as u8, false)));
        }
        if distance <= 7 {
            assert_eq!(water(&w, drop_x, 100), Some((1, true)));
            assert_eq!(water(&w, drop_x, 99), Some((1, true)));
            for step in 1..=7 {
                assert_eq!(water(&w, drop_x + step, 99), Some((step as u8, false)));
            }
            assert_eq!(water(&w, drop_x + 8, 99), None);
        } else {
            assert_eq!(water(&w, drop_x, 101), None);
            assert_eq!(before[2], 0);
        }
        assert_eq!(fill_bucket(&mut w, src), Some(ITEM_WATER_BUCKET));
        f.notify(src);
        let mut last_wet = [None; 6];
        let mut first_dry = [None; 6];
        let mut rewetted = [false; 6];
        let mut dry = None;
        let mut trace = Vec::new();
        for tick in 1..=180 {
            f.tick(&mut w, 0.05);
            for (i, (x, y)) in positions.into_iter().enumerate() {
                if water(&w, x, y).is_some() {
                    last_wet[i] = Some(tick);
                    rewetted[i] |= first_dry[i].is_some();
                } else if arrival[i].is_some() && first_dry[i].is_none() {
                    first_dry[i] = Some(tick);
                }
            }
            if tick % 10 == 0 {
                trace.push((tick, tally(&w).iter().sum::<usize>()));
            }
            if tally(&w) == [0; 3] && f.pending() == 0 {
                dry = Some(tick);
                break;
            }
        }
        assert!(
            dry.is_some(),
            "perdeu a fonte mas restou água ou fila no corredor"
        );
        if distance == 7 {
            println!("BORDA primeiro_seco={first_dry:?} reflush={rewetted:?} ultimo_molhado={last_wet:?}");
            assert!(
                first_dry[0] <= first_dry[1]
                    && last_wet[1] < last_wet[2]
                    && last_wet[2] < last_wet[3]
                    && last_wet[3] < last_wet[5]
            );
        }
        println!("queda={distance} antes={before:?} primeira_chegada={arrival:?} primeiro_seco={first_dry:?} voltou_a_molhar={rewetted:?} ultimo_tick_molhado={last_wet:?} secou={dry:?} amostra_dez_ticks={trace:?}");
    }
}
