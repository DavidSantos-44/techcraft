use jogo_voxel::{
    block::{fluid_info, FluidKind, STONE},
    fluid::{empty_bucket, fill_bucket, FluidSystem},
    item::{ITEM_BUCKET, ITEM_WATER_BUCKET},
    math::IVec3,
    world::World,
};
use std::time::Instant;
#[test]
fn balde_cai_dois_patamares_e_seca_quando_retirado() {
    let mut w = World::new(0);
    for x in -12..=12 {
        for z in -12..=12 {
            w.set_block_quiet(IVec3::new(x, 100, z), STONE);
        }
    }
    for x in -2..=2 {
        for z in -2..=2 {
            w.set_block_quiet(IVec3::new(x, 112, z), STONE);
        }
    }
    let source = IVec3::new(0, 119, 0);
    assert_eq!(
        empty_bucket(&mut w, source, ITEM_WATER_BUCKET),
        Some(ITEM_BUCKET)
    );
    let mut f = FluidSystem::new();
    f.notify(source);
    let mut first = [None; 4];
    let mut per_step = 0;
    let mut worst = f32::default();
    let info = |w: &World, x, y, z| fluid_info(w.get_block(IVec3::new(x, y, z)));
    let targets = [(0, 118, 0), (2, 113, 0), (3, 112, 0), (3, 101, 0)];
    for step in 1..=300 {
        let begin = Instant::now();
        per_step = per_step.max(f.tick(&mut w, 0.05).len());
        worst = worst.max(begin.elapsed().as_secs_f32() * 1000.0);
        for (i, (x, y, z)) in targets.into_iter().enumerate() {
            if info(&w, x, y, z).is_some() && first[i].is_none() {
                first[i] = Some(step);
            }
        }
    }
    let tally = |w: &World| {
        let mut n = [0; 10];
        for x in -16..=16 {
            for y in 100..=120 {
                for z in -16..=16 {
                    if let Some((FluidKind::Water, l, fall)) = info(w, x, y, z) {
                        n[if fall { 8 } else { l as usize }] += 1;
                        if y > 119 {
                            n[9] += 1;
                        }
                    }
                }
            }
        }
        n
    };
    let before = tally(&w);
    assert_eq!(fill_bucket(&mut w, source), Some(ITEM_WATER_BUCKET));
    f.notify(source);
    let mut dried = None;
    for step in 1..=300 {
        f.tick(&mut w, 0.05);
        if f.pending() == 0 {
            dried = Some(step);
            break;
        }
    }
    let after = tally(&w);
    println!("CASCATA fases_tick={first:?} níveis_0_7_queda_acima={before:?} secou_tick={dried:?} restos={after:?} pico_edicoes={per_step} pior_tick_vm={worst:.3} ms fila_resto={}",f.pending());
    let [Some(drop1), Some(ledge), Some(drop2), Some(base)] = first else {
        panic!("faltam fases: {first:?}")
    };
    assert!(drop1 < ledge && ledge < drop2 && drop2 < base);
    assert_eq!(before[0], 1);
    assert!(dried.is_some_and(|t| t <= 200));
    assert_eq!(before[9], 0);
    assert_eq!(after, [0; 10]);
}

#[test]
fn fluxo_espera_chunk_e_atravessa_quando_carregado() {
    let mut w = World::new(0);
    for x in 8..=15 {
        for z in 0..=15 {
            w.set_block_quiet(IVec3::new(x, 100, z), STONE);
        }
    }
    let source = IVec3::new(15, 101, 8);
    assert_eq!(
        empty_bucket(&mut w, source, ITEM_WATER_BUCKET),
        Some(ITEM_BUCKET)
    );
    let mut f = FluidSystem::new();
    f.notify(source);
    for _ in 0..100 {
        f.tick(&mut w, 0.05);
    }
    assert_eq!(w.chunk_count(), 1, "água criou chunk vazio");
    for x in 16..=23 {
        for z in 0..=15 {
            w.set_block_quiet(IVec3::new(x, 100, z), STONE);
        }
    }
    for _ in 0..100 {
        f.tick(&mut w, 0.05);
    }
    assert!(matches!(
        fluid_info(w.get_block(IVec3::new(16, 101, 8))),
        Some((FluidKind::Water, 1, false))
    ));
    assert_eq!(w.chunk_count(), 2);
}
