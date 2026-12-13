//! Fixtures pequenas e adversariais, sem assets.
use crate::world::{Block, World};

pub fn ditch() -> World {
    let mut w = World::flat(10, 1);
    for x in 0..10 {
        for z in [-1, 1] {
            for y in 0..6 {
                w.set(x, y, z, Block::Solid);
            }
        }
        let (h, half) = match x {
            0..=2 => (0, false),
            3 => (0, true),
            4 => (1, false),
            5 => (1, true),
            _ => (2, false),
        };
        for y in 1..=h {
            w.set(x, y, 0, Block::Solid);
        }
        if half {
            w.set(x, h + 1, 0, Block::Slab);
        }
    }
    w
}
pub fn trap() -> World {
    let mut w = World::flat(9, 9);
    for a in 2..=6 {
        for (x, z) in [(a, 2), (a, 6), (2, a), (6, a)] {
            w.set(x, 1, z, Block::Fence);
        }
    }
    w
}
pub fn lane() -> World {
    let mut w = World::flat(24, 9);
    for x in 8..=15 {
        for z in 0..9 {
            if z != 4 {
                for y in 1..=4 {
                    w.set(x, y, z, Block::Solid);
                }
            }
        }
    }
    w
}
#[derive(Clone, Copy, Debug)]
pub enum River {
    Bridge,
    Shallow,
    Deep,
    NoBank,
}
pub fn river(kind: River) -> World {
    let mut w = World::flat(14, 3);
    for x in 0..14 {
        for z in 0..3 {
            let river = (5..9).contains(&x);
            match kind {
                River::Shallow => {
                    if river {
                        w.set(x, 1, z, Block::Water);
                    }
                }
                River::Bridge | River::Deep => {
                    for y in 1..=3 {
                        w.set(x, y, z, if river { Block::Water } else { Block::Solid });
                        if river && z == 1 && y == 3 && matches!(kind, River::Bridge) {
                            w.set(x, y, z, Block::Solid);
                        }
                    }
                }
                River::NoBank => {
                    for y in 1..=3 {
                        w.set(x, y, z, Block::Water);
                    }
                }
            }
        }
    }
    w
}
pub fn stacked() -> World {
    let mut w = World::flat(22, 8);
    for x in 0..22 {
        for z in 0..8 {
            w.set(x, 4, z, Block::Solid);
        }
    }
    w
}
pub fn diagonal() -> World {
    let mut w = World::flat(6, 6);
    for y in 1..=3 {
        w.set(2, y, 1, Block::Solid);
        w.set(1, y, 2, Block::Solid);
    }
    w
}
pub fn low_ceiling() -> World {
    let mut w = World::flat(6, 1);
    w.set(2, 1, 0, Block::Solid);
    w.set(1, 2, 0, Block::Solid);
    w.set(1, 3, 0, Block::Solid);
    for x in 0..6 {
        for z in [-1, 1] {
            for y in 0..5 {
                w.set(x, y, z, Block::Solid);
            }
        }
    }
    w
}
