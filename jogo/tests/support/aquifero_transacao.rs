//! Offline QA transaction. Not linked into the game, the streaming worker,
//! or normal loading. The candidate is an isolated world, never a mutation
//! of the visible world until its entire before-image is revalidated.
use super::aquifero_util::{delta_allowed, snapshot, stream, wet_budget_box};
use jogo_voxel::{
    block::{fluid_info, BlockId, FluidKind, AIR, WATER},
    chunk::{Chunk, ChunkPos},
    generation::generate_chunk,
    math::IVec3,
    world::World,
};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicU64, Ordering},
};

const SEED: u64 = 0;
const SOURCE: IVec3 = IVec3::new(239, 29, 25);
const SHAFT: IVec3 = IVec3::new(240, 29, 25);
const FLOOR_DROP: IVec3 = IVec3::new(240, 27, 25);
const DELTA: usize = 12;
const TIMEOUT_TICKS: usize = 640;

#[derive(Debug, PartialEq, Eq)]
enum Rejected {
    AlreadyPending,
    AlreadyActivated,
    WrongWorld,
    PartialArea,
    SourceChanged,
    ChangedTerrain,
    EscapedPocket,
    UnexpectedFootprint,
    NotQuiescent,
}

#[derive(Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Prepared,
    Activated,
}

struct QaWorld {
    nonce: u64,
    stage: Stage,
    original: Vec<Chunk>,
    natural: Vec<BlockId>,
    world: World,
}

struct Prepared {
    nonce: u64,
    after: Option<World>,
    wet: usize,
}

impl QaWorld {
    fn new(reverse: bool) -> Self {
        static INSTANCE: AtomicU64 = AtomicU64::new(1);
        let center = ChunkPos::from_world(SOURCE.x, SOURCE.z);
        let original: Vec<_> = (-1..=1)
            .flat_map(|z| (-1..=1).map(move |x| generate_chunk(SEED, center.offset(x, z))))
            .collect();
        let (world, clock) = stream(SEED, original.clone(), reverse);
        assert_eq!(clock.pending(), 0);
        let mut natural = Vec::new();
        for c in &original {
            natural.extend_from_slice(c.blocks());
        }
        // The two load orders must present the same unedited natural world.
        assert!(snapshot(&world, &original) == natural);
        Self {
            nonce: INSTANCE.fetch_add(1, Ordering::Relaxed),
            stage: Stage::Idle,
            original,
            natural,
            world,
        }
    }

    fn validate_natural(&self) -> Result<(), Rejected> {
        if self.world.chunk_count() != self.original.len()
            || self
                .original
                .iter()
                .any(|c| !self.world.contains_chunk(c.pos))
        {
            return Err(Rejected::PartialArea);
        }
        if self.world.get_block(SOURCE) != WATER {
            return Err(Rejected::SourceChanged);
        }
        // Reject any before-image difference, including a removed wall,
        // a still-wet target, lava, or a blocker far above the cave.
        if snapshot(&self.world, &self.original) != self.natural {
            return Err(Rejected::ChangedTerrain);
        }
        Ok(())
    }

    fn prepare(&mut self, reverse: bool) -> Result<Prepared, Rejected> {
        match self.stage {
            Stage::Idle => {}
            Stage::Prepared => return Err(Rejected::AlreadyPending),
            Stage::Activated => return Err(Rejected::AlreadyActivated),
        }
        self.validate_natural()?;

        let (mut after, mut clock) = stream(SEED, self.original.clone(), reverse);
        if clock.pending() != 0 || snapshot(&after, &self.original) != self.natural {
            return Err(Rejected::NotQuiescent);
        }
        let pocket = wet_budget_box(&after, SHAFT);
        let mut footprint = HashSet::new();
        clock.notify(SOURCE);
        for _ in 0..TIMEOUT_TICKS {
            for p in clock.tick(&mut after, 0.05) {
                if !pocket.contains(&p)
                    || !matches!(
                        fluid_info(after.get_block(p)),
                        Some((FluidKind::Water, _, _))
                    )
                {
                    return Err(Rejected::EscapedPocket);
                }
                footprint.insert(p);
                if footprint.len() > DELTA {
                    return Err(Rejected::UnexpectedFootprint);
                }
            }
        }
        if clock.pending() != 0 {
            return Err(Rejected::NotQuiescent);
        }
        if after.get_block(SOURCE) != WATER
            || !matches!(
                fluid_info(after.get_block(FLOOR_DROP)),
                Some((FluidKind::Water, _, true))
            )
            || footprint.len() != DELTA
            || !delta_allowed(&after, &self.original, &self.natural, &footprint)
            || footprint.iter().any(|&p| after.get_block(p) == AIR)
        {
            return Err(Rejected::UnexpectedFootprint);
        }
        self.stage = Stage::Prepared;
        Ok(Prepared {
            nonce: self.nonce,
            after: Some(after),
            wet: footprint.len(),
        })
    }

    fn commit(&mut self, plan: &mut Prepared) -> Result<usize, Rejected> {
        if self.nonce != plan.nonce {
            return Err(Rejected::WrongWorld);
        }
        if self.stage != Stage::Prepared {
            return Err(Rejected::AlreadyActivated);
        }
        self.validate_natural()?;
        let after = plan.after.take().ok_or(Rejected::AlreadyActivated)?;
        // A single ownership transfer. No per-cell writes via the game loop.
        self.world = after;
        self.stage = Stage::Activated;
        Ok(plan.wet)
    }
}

#[test]
fn publica_os_12_voxels_em_uma_unica_transacao_sem_alterar_fora() {
    let mut a = QaWorld::new(false);
    let mut b = QaWorld::new(true);
    let mut ap = a.prepare(false).unwrap();
    let mut bp = b.prepare(true).unwrap();
    assert!(snapshot(&a.world, &a.original) == a.natural);
    assert!(snapshot(&b.world, &b.original) == b.natural);
    assert_eq!(a.commit(&mut ap), Ok(DELTA));
    assert_eq!(b.commit(&mut bp), Ok(DELTA));
    let actual = snapshot(&a.world, &a.original);
    assert!(actual == snapshot(&b.world, &b.original));
    assert_eq!(
        a.natural
            .iter()
            .zip(&actual)
            .filter(|(x, y)| x != y)
            .count(),
        DELTA
    );
    assert_eq!(a.world.get_block(SOURCE), WATER);
    assert!(matches!(
        fluid_info(a.world.get_block(FLOOR_DROP)),
        Some((FluidKind::Water, _, true))
    ));
}

#[test]
fn recusa_area_parcial_mudanca_na_fonte_lava_e_abertura_sem_efeitos() {
    use jogo_voxel::block::{LAVA, STONE};
    let mut partial = QaWorld::new(false);
    partial
        .world
        .remove_chunk(ChunkPos::from_world(SHAFT.x, SHAFT.z));
    assert!(matches!(partial.prepare(false), Err(Rejected::PartialArea)));
    let mut source = QaWorld::new(false);
    source.world.set_block_quiet(SOURCE, STONE);
    assert!(matches!(
        source.prepare(false),
        Err(Rejected::SourceChanged)
    ));
    let mut lava = QaWorld::new(false);
    lava.world.set_block_quiet(SHAFT, LAVA);
    assert!(matches!(lava.prepare(false), Err(Rejected::ChangedTerrain)));
    let mut opening = QaWorld::new(false);
    // Choose a genuinely solid cell alongside the drop, so this adds a real opening.
    let wall = super::NEIGHBORS
        .into_iter()
        .map(|d| FLOOR_DROP + d)
        .find(|&p| opening.world.is_solid(p))
        .unwrap();
    opening.world.set_block_quiet(wall, AIR);
    assert!(matches!(
        opening.prepare(false),
        Err(Rejected::ChangedTerrain)
    ));
    for rejected in [&source, &lava, &opening] {
        assert_eq!(rejected.world.get_block(FLOOR_DROP), AIR);
        assert_eq!(rejected.stage, Stage::Idle);
    }
}

#[test]
fn recusa_duplo_preparo_outro_mundo_mesma_seed_e_alteracao_entre_etapas() {
    use jogo_voxel::block::OBSIDIAN;
    let mut a = QaWorld::new(false);
    let mut b = QaWorld::new(false);
    let mut p = a.prepare(false).unwrap();
    assert!(matches!(a.prepare(false), Err(Rejected::AlreadyPending)));
    assert_eq!(b.commit(&mut p), Err(Rejected::WrongWorld));
    a.world.set_block_quiet(SHAFT, OBSIDIAN);
    let edited = snapshot(&a.world, &a.original);
    assert_eq!(a.commit(&mut p), Err(Rejected::ChangedTerrain));
    assert_eq!(snapshot(&a.world, &a.original), edited);
    a.world.set_block_quiet(SHAFT, AIR);
    assert_eq!(a.commit(&mut p), Ok(DELTA));
    assert_eq!(a.commit(&mut p), Err(Rejected::AlreadyActivated));
}

#[test]
#[ignore = "CPU offline da cópia e validação; não é tempo por quadro"]
fn custo_qa_transacional() {
    use std::time::Instant;
    let mut samples = Vec::new();
    for n in 0..10 {
        let mut world = QaWorld::new(n % 2 == 0);
        let start = Instant::now();
        let mut plan = world.prepare(n % 2 == 0).unwrap();
        assert_eq!(world.commit(&mut plan), Ok(DELTA));
        samples.push(start.elapsed().as_micros());
    }
    samples.sort_unstable();
    println!(
        "custo da transação QA: {} amostras, mediana {} µs, máximo {} µs",
        samples.len(),
        samples[samples.len() / 2],
        samples[samples.len() - 1]
    );
}

#[test]
fn bancada_tem_ponto_seco_de_onde_a_queda_fica_visivel() {
    use jogo_voxel::{math::Vec3, physics::EYE_HEIGHT, raycast::raycast};
    let before = QaWorld::new(false);
    let mut after = QaWorld::new(true);
    let mut p = after.prepare(true).unwrap();
    after.commit(&mut p).unwrap();
    let mut witnesses = Vec::new();
    for y in SHAFT.y - 10..=SHAFT.y + 4 {
        for x in SHAFT.x - 12..=SHAFT.x + 12 {
            for z in SHAFT.z - 12..=SHAFT.z + 12 {
                let foot = IVec3::new(x, y, z);
                if ![&before.world, &after.world].into_iter().all(|w| {
                    w.get_block(foot) == AIR
                        && w.get_block(foot + IVec3::new(0, 1, 0)) == AIR
                        && w.is_solid(foot + IVec3::new(0, -1, 0))
                }) {
                    continue;
                }
                let eye = Vec3::new(x as f32 + 0.5, y as f32 + EYE_HEIGHT, z as f32 + 0.5);
                let mut visible = Vec::new();
                for target in [SHAFT + IVec3::new(0, -1, 0), FLOOR_DROP] {
                    let delta = Vec3::new(
                        target.x as f32 + 0.5,
                        target.y as f32 + 0.55,
                        target.z as f32 + 0.5,
                    ) - eye;
                    if !(0.9..=9.0).contains(&delta.length()) {
                        continue;
                    }
                    if raycast(&before.world, eye, delta, delta.length()).is_some() {
                        continue;
                    }
                    if raycast(&after.world, eye, delta, delta.length()).is_some_and(|hit| {
                        before.world.get_block(hit.block) == AIR
                            && matches!(fluid_info(hit.id), Some((FluidKind::Water, _, true)))
                    }) {
                        visible.push(target);
                    }
                }
                if !visible.is_empty() {
                    witnesses.push((foot, visible));
                }
            }
        }
    }
    let (feet, target) = witnesses
        .first()
        .expect("a bancada deve mostrar a coluna de água a partir de piso seco");
    println!(
        "Ponto de câmera seco: pés {feet:?} (F3 Y {}); vê {target:?} na queda. {} opções.",
        feet.y - 64,
        witnesses.len()
    );
}

/// 12 cells come from a real solver run, not a hand-authored waterfall.
#[allow(dead_code)]
pub fn worlds_for_visual_compare() -> (World, World, Vec<Chunk>) {
    let before = QaWorld::new(false);
    let mut after = QaWorld::new(true);
    let mut plan = after.prepare(true).unwrap();
    assert_eq!(after.commit(&mut plan), Ok(DELTA));
    (before.world, after.world, before.original)
}
