use std::collections::BTreeMap;
use std::ops::{Add, Mul, Sub};

pub const CHUNK_SIDE: i32 = 16;
pub const HEIGHT: i32 = 256;
const VOLUME: usize = (CHUNK_SIDE * CHUNK_SIDE * HEIGHT) as usize;
pub type ChunkKey = (i32, i32);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }
    pub fn horizontal_length(self) -> f32 {
        self.x.hypot(self.z)
    }
}
impl Add for Vec3 {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        Self::new(self.x + r.x, self.y + r.y, self.z + r.z)
    }
}
impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        Self::new(self.x - r.x, self.y - r.y, self.z - r.z)
    }
}
impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, r: f32) -> Self {
        Self::new(self.x * r, self.y * r, self.z * r)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(u8)]
pub enum Block {
    #[default]
    Air,
    Solid,
    Water,
    Fence,
    Slab,
    Stair,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub width: f32,
    pub height: f32,
    pub step: f32,
    pub jump: f32,
    pub drop: f32,
    pub wade: u8,
    pub swim: bool,
    pub water_cost: f32,
    pub speed: f32,
}
impl Profile {
    pub const SHEEP: Self = Self {
        width: 0.66,
        height: 1.24,
        step: 0.52,
        jump: 1.05,
        drop: 1.8,
        wade: 1,
        swim: false,
        water_cost: 1.7,
        speed: 3.2,
    };
    pub const WOLF: Self = Self {
        width: 0.53,
        height: 0.93,
        step: 0.55,
        jump: 1.16,
        drop: 2.2,
        wade: 1,
        swim: true,
        water_cost: 2.0,
        speed: 4.3,
    };
    pub const VILLAGER: Self = Self {
        width: 0.60,
        height: 1.80,
        step: 0.52,
        jump: 1.08,
        drop: 1.5,
        wade: 1,
        swim: false,
        water_cost: 1.8,
        speed: 2.9,
    };
    pub const MONSTER: Self = Self {
        width: 0.72,
        height: 1.83,
        step: 0.50,
        jump: 1.04,
        drop: 2.3,
        wade: 1,
        swim: true,
        water_cost: 2.3,
        speed: 3.3,
    };
    pub const RABBIT: Self = Self {
        width: 0.33,
        height: 0.48,
        step: 0.48,
        jump: 1.23,
        drop: 1.7,
        wade: 0,
        swim: false,
        water_cost: 2.8,
        speed: 3.5,
    };
    pub fn valid(self) -> bool {
        (0.16..=1.6).contains(&self.width)
            && (0.25..=3.0).contains(&self.height)
            && (0.0..=1.2).contains(&self.step)
            && (0.0..=1.5).contains(&self.jump)
            && (0.0..=5.0).contains(&self.drop)
            && self.wade <= 4
            && (1.0..=8.0).contains(&self.water_cost)
            && (0.25..=10.0).contains(&self.speed)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Edit {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub old: Block,
    pub new: Block,
    pub revision: u64,
}
#[derive(Clone)]
struct Chunk {
    blocks: Box<[Block]>,
    top: [u16; 256],
}
impl Default for Chunk {
    fn default() -> Self {
        Self {
            blocks: vec![Block::Air; VOLUME].into_boxed_slice(),
            top: [0; 256],
        }
    }
}
#[derive(Clone, Default)]
pub struct World {
    chunks: BTreeMap<ChunkKey, Chunk>,
    revision: u64,
}

pub fn chunk_of(x: i32, z: i32) -> ChunkKey {
    (x.div_euclid(CHUNK_SIDE), z.div_euclid(CHUNK_SIDE))
}
fn column(x: i32, z: i32) -> usize {
    (z.rem_euclid(CHUNK_SIDE) * CHUNK_SIDE + x.rem_euclid(CHUNK_SIDE)) as usize
}
impl World {
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn chunks(&self) -> impl Iterator<Item = ChunkKey> + '_ {
        self.chunks.keys().copied()
    }
    pub fn has_chunk(&self, c: ChunkKey) -> bool {
        self.chunks.contains_key(&c)
    }
    pub fn block(&self, x: i32, y: i32, z: i32) -> Block {
        if !(0..HEIGHT).contains(&y) {
            return Block::Air;
        }
        self.chunks.get(&chunk_of(x, z)).map_or(Block::Air, |c| {
            c.blocks[column(x, z) * HEIGHT as usize + y as usize]
        })
    }
    pub fn top(&self, x: i32, z: i32) -> i32 {
        self.chunks
            .get(&chunk_of(x, z))
            .map_or(0, |c| c.top[column(x, z)] as i32)
    }
    pub fn column_blocks(&self, x: i32, z: i32) -> &[Block] {
        let Some(c) = self.chunks.get(&chunk_of(x, z)) else {
            return &[];
        };
        let col = column(x, z);
        let i = col * HEIGHT as usize;
        &c.blocks[i..i + c.top[col] as usize]
    }
    pub fn set(&mut self, x: i32, y: i32, z: i32, new: Block) -> Option<Edit> {
        if !(0..HEIGHT).contains(&y) {
            return None;
        }
        let k = chunk_of(x, z);
        if new == Block::Air && !self.chunks.contains_key(&k) {
            return None;
        }
        let c = self.chunks.entry(k).or_default();
        let col = column(x, z);
        let base = col * HEIGHT as usize;
        let old = c.blocks[base + y as usize];
        if old == new {
            return None;
        }
        c.blocks[base + y as usize] = new;
        if new != Block::Air {
            c.top[col] = c.top[col].max((y + 1) as u16);
        } else if c.top[col] == (y + 1) as u16 {
            c.top[col] = c.blocks[base..base + y as usize]
                .iter()
                .rposition(|b| *b != Block::Air)
                .map_or(0, |i| (i + 1) as u16);
        }
        self.revision += 1;
        Some(Edit {
            x,
            y,
            z,
            old,
            new,
            revision: self.revision,
        })
    }
    pub fn shapes(&self, x: i32, y: i32, z: i32) -> [Option<Aabb>; 2] {
        let p = Vec3::new(x as f32, y as f32, z as f32);
        let shape = |x0, y0, x1, y1| {
            Some(Aabb {
                min: p + Vec3::new(x0, y0, 0.0),
                max: p + Vec3::new(x1, y1, 1.0),
            })
        };
        match self.block(x, y, z) {
            Block::Air | Block::Water => [None, None],
            Block::Solid => [shape(0.0, 0.0, 1.0, 1.0), None],
            Block::Fence => [shape(0.0, 0.0, 1.0, 1.5), None],
            Block::Slab => [shape(0.0, 0.0, 1.0, 0.5), None],
            Block::Stair => [shape(0.0, 0.0, 0.5, 0.5), shape(0.5, 0.0, 1.0, 1.0)],
        }
    }
    pub fn water_depth(&self, pos: Vec3) -> u8 {
        let (x, y, z) = (
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            pos.z.floor() as i32,
        );
        let mut at = if self.block(x, y, z) == Block::Water {
            y
        } else if self.block(x, y - 1, z) == Block::Water {
            y - 1
        } else {
            return 0;
        };
        while self.block(x, at + 1, z) == Block::Water {
            at += 1;
        }
        let top = at;
        while self.block(x, at - 1, z) == Block::Water {
            at -= 1;
        }
        (top - at + 1).min(255) as u8
    }
    pub fn voxel_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.chunks.len() * (VOLUME + std::mem::size_of::<Chunk>())
    }
}

pub fn hash(seed: u64, x: i32, z: i32) -> u64 {
    let mut q = seed
        ^ (x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (z as u64).wrapping_mul(0xbf58476d1ce4e5b9);
    q = (q ^ (q >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    q = (q ^ (q >> 27)).wrapping_mul(0x94d049bb133111eb);
    q ^ (q >> 31)
}

impl World {
    pub fn flat(width: i32, depth: i32) -> Self {
        let mut w = Self::default();
        for z in 0..depth {
            for x in 0..width {
                w.set(x, 0, z, Block::Solid);
            }
        }
        w
    }
    pub fn procedural(seed: u64, chunks_x: i32, chunks_z: i32) -> Self {
        let mut w = Self::default();
        let height = |x: i32, z: i32| 1 + (hash(seed, x.div_euclid(7), z.div_euclid(7)) % 3) as i32;
        for z in 0..chunks_z * 16 {
            for x in 0..chunks_x * 16 {
                let y = height(x, z);
                for deep in 0..y {
                    w.set(x, deep, z, Block::Solid);
                }
                let h = hash(seed ^ 71, x, z) % 103;
                match h {
                    0 => {
                        w.set(x, y, z, Block::Fence);
                    }
                    1 | 2 => {
                        w.set(x, y, z, Block::Slab);
                    }
                    3 => {
                        w.set(x, y, z, Block::Stair);
                    }
                    _ => (),
                }
            }
        }
        w
    }
}
