use jogo_voxel::{
    block::{fluid_info, FluidKind, STONE, WATER},
    fluid::{empty_bucket, fill_bucket, FluidSystem},
    item::{ITEM_BUCKET, ITEM_WATER_BUCKET},
    math::IVec3,
    world::World,
};
use std::collections::BTreeMap;

fn point(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}
fn wet(w: &World, x: i32, y: i32, z: i32) -> Option<(u8, bool)> {
    match fluid_info(w.get_block(point(x, y, z))) {
        Some((FluidKind::Water, level, falling)) => Some((level, falling)),
        _ => None,
    }
}
fn snapshot(w: &World) -> BTreeMap<(i32, i32, i32), (u8, bool)> {
    let mut out = BTreeMap::new();
    for x in 1..=16 {
        for y in 96..=102 {
            for z in 4..=6 {
                if let Some(v) = wet(w, x, y, z) {
                    out.insert((x, y, z), v);
                }
            }
        }
    }
    out
}

#[test]
fn agua_contorna_obstaculo_desce_e_deixa_o_lago_intacto_ao_recolher_fonte() {
    let mut w = World::new(0);
    for x in 0..=17 {
        let floor = match x {
            1..=6 => 100,
            7..=11 => 98,
            _ => 95,
        };
        for z in 4..=6 {
            for y in 94..=floor {
                w.set_block_quiet(point(x, y, z), STONE);
            }
        }
        for y in 96..=103 {
            for z in [3, 7] {
                w.set_block_quiet(point(x, y, z), STONE);
            }
        }
    }
    for x in [0, 17] {
        for y in 96..=103 {
            for z in 3..=7 {
                w.set_block_quiet(point(x, y, z), STONE);
            }
        }
    }
    let obs = point(4, 101, 5);
    w.set_block_quiet(obs, STONE);
    w.set_block_quiet(point(7, 100, 5), STONE);
    w.set_block_quiet(point(7, 101, 5), STONE);
    let mut fluid = FluidSystem::new();
    for x in 12..=16 {
        for z in 4..=6 {
            let p = point(x, 96, z);
            w.set_block_quiet(p, WATER);
            fluid.notify(p);
        }
    }
    for _ in 0..30 {
        fluid.tick(&mut w, 0.05);
    }
    let lake = snapshot(&w);
    assert_eq!(lake.len(), 15);
    assert!(lake.values().all(|&v| v == (0, false)));

    let source = point(3, 101, 5);
    assert_eq!(
        empty_bucket(&mut w, source, ITEM_WATER_BUCKET),
        Some(ITEM_BUCKET)
    );
    fluid.notify(source);
    let positions = [
        (4, 101, 4),
        (4, 101, 6),
        (7, 99, 4),
        (7, 99, 6),
        (8, 99, 5),
        (12, 97, 5),
    ];
    let mut arrives = [None; 6];
    let mut edits = 0usize;
    for tick in 1..=240 {
        edits = edits.max(fluid.tick(&mut w, 0.05).len());
        for (i, (x, y, z)) in positions.into_iter().enumerate() {
            if wet(&w, x, y, z).is_some() {
                arrives[i].get_or_insert(tick);
            }
        }
    }
    let full = snapshot(&w);
    println!("ENCOSTA chegada={arrives:?} estados={:?} lago={} nova_agua={} fontes_novas={} pico_edicoes={edits}",
        positions.map(|(x,y,z)|wet(&w,x,y,z)),lake.len(),full.len()-lake.len(),
        full.iter().filter(|(p,v)|!lake.contains_key(*p)&&**v==(0,false)).count());
    assert!(arrives.iter().all(Option::is_some));
    assert_eq!(w.get_block(obs), STONE);
    assert_eq!(
        wet(&w, 4, 102, 5),
        None,
        "não pode subir por cima do obstáculo"
    );
    assert_eq!(wet(&w, 7, 99, 4), Some((1, true)));
    assert_eq!(wet(&w, 7, 99, 6), Some((1, true)));
    assert!(matches!(wet(&w, 8, 99, 5), Some((1..=7, false))));
    assert!(lake.iter().all(|(p, v)| full.get(p) == Some(v)));
    assert_eq!(
        full.iter()
            .filter(|(p, v)| !lake.contains_key(*p) && **v == (0, false))
            .count(),
        1
    );
    assert_eq!(fill_bucket(&mut w, source), Some(ITEM_WATER_BUCKET));
    fluid.notify(source);
    let mut dried = None;
    for tick in 1..=300 {
        fluid.tick(&mut w, 0.05);
        if snapshot(&w) == lake && fluid.pending() == 0 {
            dried = Some(tick);
            break;
        }
    }
    println!(
        "ENCOSTA secagem={dried:?} agua_restante={} fila={}",
        snapshot(&w).len(),
        fluid.pending()
    );
    assert!(dried.is_some());
}
