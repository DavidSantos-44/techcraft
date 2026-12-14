// Experimento de geração, sem edição de mundo, sem relight, sem tick normal.
// Não é a simulação dinâmica completa nem um oráculo do Minecraft.
use jogo_voxel::{
    block::{fluid_info, FluidKind},
    chunk::ChunkPos,
    geography::{river_at, SEA_LEVEL},
    math::IVec3,
    world::World,
};
use std::{collections::BTreeMap, time::Instant};

const N: i32 = 16;
const LO: i32 = SEA_LEVEL + 1;
const HI: i32 = 185;
const HEIGHT: usize = (HI - LO + 1) as usize;
const OPEN: u8 = 1;
const SOLID: u8 = 2;
const SOURCE: u8 = 8;
const FALL: u8 = 9;
type Pos = (i32, i32, i32);
#[derive(Clone, Copy)]
struct Bounds(i32, i32, i32, i32);
impl Bounds {
    fn expand(self, n: i32) -> Self {
        Self(self.0 - n, self.1 + n, self.2 - n, self.3 + n)
    }
}
// Os índices da chave são Y/Z/X: pop_last garante que todo aporte de cima
// seja aplicado antes do bloco inferior, igual à varredura densa.
fn sparse(
    area: Bounds,
    seeds: &[Pos],
    horizon: i32,
    sample: impl Fn(Pos) -> u8,
) -> (BTreeMap<(i32, i32, i32), u8>, [usize; 2]) {
    let valid = |x, y, z| {
        (area.0..=area.1).contains(&x) && (area.2..=area.3).contains(&z) && (LO..=HI).contains(&y)
    };
    let mut cur = BTreeMap::new();
    let mut next = BTreeMap::<_, u8>::new();
    let mut best = BTreeMap::<_, u8>::new();
    let mut expanded = BTreeMap::<_, u8>::new();
    let mut max_keys = 0;
    let mut visits = 0;
    for &(x, y, z) in seeds {
        if valid(x, y, z) && sample((x, y, z)) == OPEN {
            cur.insert((y, z, x), SOURCE);
        }
    }
    for pass in 0..=horizon {
        if cur.is_empty() {
            break;
        }
        while let Some(((y, z, x), how)) = cur.pop_last() {
            visits += 1;
            let out = best.entry((y, z, x)).or_default();
            if *out != SOURCE {
                *out = if how == SOURCE {
                    SOURCE
                } else {
                    (*out).max(how)
                }
            }
            // Em passe posterior, a célula tem menos alcance restante.
            // Só reexpanda se ganhou força; queda e fonte oferecem 7.
            let reach = how.min(SOURCE);
            let previous = expanded.entry((y, z, x)).or_default();
            if *previous >= reach {
                continue;
            }
            *previous = reach;
            match sample((x, y - 1, z)) {
                OPEN if y > LO => {
                    let out = cur.entry((y - 1, z, x)).or_default();
                    if *out != SOURCE {
                        *out = FALL;
                    }
                }
                SOLID if pass < horizon => {
                    let strength = if how == FALL { 7 } else { how - 1 };
                    if strength > 0 {
                        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            if valid(x + dx, y, z + dz) && sample((x + dx, y, z + dz)) == OPEN {
                                let out = next.entry((y, z + dz, x + dx)).or_default();
                                *out = (*out).max(strength);
                            }
                        }
                    }
                }
                _ => {}
            }
            max_keys = max_keys.max(cur.len() + next.len() + best.len() + expanded.len());
        }
        std::mem::swap(&mut cur, &mut next);
    }
    (best, [max_keys, visits])
}

struct Grid {
    area: Bounds,
    nx: usize,
    nz: usize,
    blocks: Vec<u8>,
    sea_floor: Vec<u8>,
}
impl Grid {
    fn new(
        area: Bounds,
        at: impl Fn(i32, i32, i32) -> u8,
        allowed: impl Fn(i32, i32) -> bool,
    ) -> Self {
        let nx = (area.1 - area.0 + 1) as usize;
        let nz = (area.3 - area.2 + 1) as usize;
        let mut s = Self {
            area,
            nx,
            nz,
            blocks: vec![0; nx * nz * HEIGHT],
            sea_floor: vec![0; nx * nz],
        };
        for z in area.2..=area.3 {
            for x in area.0..=area.1 {
                if !allowed(x, z) {
                    continue;
                }
                let base = s.index((x, LO, z)).unwrap();
                s.sea_floor[base] = at(x, LO - 1, z);
                for y in LO..=HI {
                    let i = s.index((x, y, z)).unwrap();
                    s.blocks[i] = at(x, y, z);
                }
            }
        }
        s
    }
    fn index(&self, (x, y, z): Pos) -> Option<usize> {
        if !(self.area.0..=self.area.1).contains(&x)
            || !(self.area.2..=self.area.3).contains(&z)
            || !(LO..=HI).contains(&y)
        {
            return None;
        }
        Some(
            ((y - LO) as usize * self.nz + (z - self.area.2) as usize) * self.nx
                + (x - self.area.0) as usize,
        )
    }
    fn solve(&self, seeds: &[Pos], horizon: i32) -> Vec<u8> {
        let len = self.blocks.len();
        let plane = self.nx * self.nz;
        let mut cur = vec![0; len];
        let mut next = vec![0; len];
        let mut best = vec![0; len];
        for &p in seeds {
            if let Some(i) = self.index(p) {
                if self.blocks[i] == OPEN {
                    cur[i] = SOURCE;
                }
            }
        }
        for pass in 0..=horizon {
            let mut work = false;
            for i in (0..len).rev() {
                let how = cur[i];
                if how == 0 {
                    continue;
                }
                work = true;
                if best[i] != SOURCE {
                    best[i] = if how == SOURCE {
                        SOURCE
                    } else {
                        best[i].max(how)
                    };
                }
                let below = i.checked_sub(plane);
                let support = below.map_or_else(|| self.sea_floor[i], |b| self.blocks[b]);
                match support {
                    OPEN if below.is_some() => {
                        let below = below.unwrap();
                        if cur[below] != SOURCE {
                            cur[below] = FALL;
                        }
                    }
                    SOLID if pass < horizon => {
                        let strength = if how == FALL { 7 } else { how - 1 };
                        if strength == 0 {
                            continue;
                        }
                        let z = (i / self.nx) % self.nz;
                        let x = i % self.nx;
                        for neighbor in [
                            (x > 0).then(|| i - 1),
                            (x + 1 < self.nx).then(|| i + 1),
                            (z > 0).then(|| i - self.nx),
                            (z + 1 < self.nz).then(|| i + self.nx),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            if self.blocks[neighbor] == OPEN {
                                next[neighbor] = next[neighbor].max(strength);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if !work {
                break;
            }
            std::mem::swap(&mut cur, &mut next);
            next.fill(0);
        }
        best
    }
}

#[test]
fn balde_em_canal_de_dois_niveis_no_bake() {
    let z = 100;
    let at = |x, y, _| {
        if y <= if x < 5 { LO + 2 } else { LO } {
            SOLID
        } else {
            OPEN
        }
    };
    let g = Grid::new(Bounds(-2, 24, 98, 102), at, |x, zz| x >= 1 && zz == z);
    let out = g.solve(&[(1, LO + 3, z)], N);
    let level = |x, y| out[g.index((x, y, z)).unwrap()];
    assert_eq!(level(5, LO + 3), 4);
    assert_eq!(level(5, LO + 2), FALL);
    assert_eq!(level(5, LO + 1), FALL);
    assert_eq!(level(6, LO + 1), 7);
    assert_eq!(level(12, LO + 1), 1);
    assert_eq!(level(13, LO + 1), 0);
}

#[test]
fn foz_aguenta_corrente_sem_gerar_fonte_no_mar() {
    let z = 0;
    let at = |_, y, _| if y == LO - 1 { SOLID } else { OPEN };
    let area = Bounds(0, 15, 0, 0);
    let g = Grid::new(area, at, |_, _| true);
    let out = g.solve(&[(1, LO, z)], N);
    assert_eq!(out[g.index((8, LO, z)).unwrap()], 1);
    assert_eq!(out[g.index((9, LO, z)).unwrap()], 0);
    assert_eq!(out.iter().filter(|&&v| v == SOURCE).count(), 1);
    assert!(
        g.index((1, LO - 1, z)).is_none(),
        "mar é leitura, nunca saída"
    );
}

#[test]
fn cenas_com_apoio_na_foz_teto_e_bordas() {
    let seed = 15519864123447623592;
    let (cx, cz) = (-359, -333);
    let at_chunk = ChunkPos::new(-23, -21);
    let mut w = World::new(seed);
    w.generate_area(at_chunk, 3);
    let mut feeds = Vec::new();
    let mut natural = BTreeMap::new();
    for z in cz - 12..=cz + 12 {
        for x in cx - 12..=cx + 12 {
            let Some(r) = river_at(seed, x, z).filter(|r| r.in_channel() && !r.lake && !r.delta)
            else {
                continue;
            };
            let [dx, dz] = r.downstream;
            let inlet = (x == cx - 12 && dx > 0.35)
                || (x == cx + 12 && dx < -0.35)
                || (z == cz - 12 && dz > 0.35)
                || (z == cz + 12 && dz < -0.35);
            for y in (SEA_LEVEL - 7..=HI).rev() {
                if let Some((FluidKind::Water, l, f)) = fluid_info(w.get_block(IVec3::new(x, y, z)))
                {
                    natural.insert((x, z), y);
                    if l == 0 && !f && inlet && y >= LO {
                        feeds.push((x, y, z));
                    }
                    break;
                }
            }
        }
    }
    let mut allowed = BTreeMap::new();
    let xmin = (at_chunk.x - 1) * 16;
    let xmax = (at_chunk.x + 2) * 16 - 1;
    let zmin = (at_chunk.z - 1) * 16;
    let zmax = (at_chunk.z + 2) * 16 - 1;
    let interior = Bounds(xmin, xmax, zmin, zmax);
    let outer = interior.expand(32);
    for z in outer.2..=outer.3 {
        for x in outer.0..=outer.1 {
            if let Some(r) = river_at(seed, x, z).filter(|r| r.in_channel() && !r.lake && !r.delta)
            {
                allowed.insert((x, z), r.distance);
            }
        }
    }
    let at = |mode, (x, y, z)| {
        let p = IVec3::new(x, y, z);
        let id = w.get_block(p);
        let old = fluid_info(id);
        if y < LO {
            return if mode > 0 && (w.is_solid(p) || old == Some((FluidKind::Water, 0, false))) {
                SOLID
            } else {
                0
            };
        }
        if w.is_solid(p) {
            return SOLID;
        }
        if mode == 2 && natural.get(&(x, z)).is_some_and(|&head| y > head) {
            return 0;
        }
        if id.is_air() || matches!(old, Some((FluidKind::Water, _, _))) {
            OPEN
        } else {
            0
        }
    };
    let grid_for = |area, mode| {
        Grid::new(
            area,
            |x, y, z| at(mode, (x, y, z)),
            |x, z| allowed.contains_key(&(x, z)),
        )
    };
    for mode in 0..=2 {
        let mk = |area| grid_for(area, mode);
        let full = mk(outer);
        let a = full.solve(&feeds, N);
        let h32 = full.solve(&feeds, 32);
        let h64 = full.solve(&feeds, 64);
        let mut diff = [0usize; 2];
        for x in cx - 12..=cx + 12 {
            for z in cz - 12..=cz + 12 {
                for y in LO..=HI {
                    let i = full.index((x, y, z)).unwrap();
                    diff[0] += usize::from(h32[i] != a[i]);
                    diff[1] += usize::from(h64[i] != a[i]);
                }
            }
        }
        let mut capped = [0usize; 2];
        for (&(x, z), &d) in allowed.range((cx - 12, i32::MIN)..=(cx + 12, i32::MAX)) {
            if !(cz - 12..=cz + 12).contains(&z) || d > 1.0 {
                continue;
            }
            let base = natural.get(&(x, z)).is_some_and(|&y| y < LO);
            for (k, b) in [&h32, &h64].iter().enumerate() {
                capped[k] +=
                    usize::from(base || (LO..=HI).any(|y| b[full.index((x, y, z)).unwrap()] > 0));
            }
        }
        println!("HORIZONTE modo={mode} dif_16_32_64={diff:?} eixo_32_64={capped:?}");

        let lim = if mode == 0 { N } else { 32 };
        let expected = if mode == 0 { &a } else { &h32 };
        let mut checked = 0;
        let mut equal_wet = 0;
        let mut samples = Vec::new();
        let mut fast_samples = Vec::new();
        let mut max_keys = 0;
        let mut max_visits = 0;
        for rep in 0..8 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let x = (at_chunk.x + dx) * 16;
                    let z = (at_chunk.z + dz) * 16;
                    let own = Bounds(x, x + 15, z, z + 15);
                    let started = Instant::now();
                    let local = mk(own.expand(lim));
                    let b = local.solve(&feeds, lim);
                    samples.push(started.elapsed().as_secs_f64() * 1e3);
                    let started = Instant::now();
                    let (fast, [keys, visits]) = sparse(own.expand(lim), &feeds, lim, |p| {
                        if !allowed.contains_key(&(p.0, p.2)) {
                            0
                        } else {
                            at(mode, p)
                        }
                    });
                    fast_samples.push(started.elapsed().as_secs_f64() * 1e3);
                    max_keys = max_keys.max(keys);
                    max_visits = max_visits.max(visits);
                    if rep == 0 {
                        assert_eq!(fast.len(), b.iter().filter(|&&v| v != 0).count());
                        for (&(yy, zz, xx), &v) in &fast {
                            assert_eq!(
                                b[local.index((xx, yy, zz)).unwrap()],
                                v,
                                "esparso divergiu em ({xx},{yy},{zz})"
                            );
                        }
                    }
                    if rep > 0 {
                        continue;
                    }
                    for y in LO..=HI {
                        for zz in z..z + 16 {
                            for xx in x..x + 16 {
                                let p = (xx, y, zz);
                                let aa = expected[full.index(p).unwrap()];
                                let bb = b[local.index(p).unwrap()];
                                assert_eq!(aa, bb, "voxel {p:?}");
                                assert!(bb == 0 || allowed.contains_key(&(xx, zz)));
                                checked += 1;
                                equal_wet += usize::from(bb > 0);
                            }
                        }
                    }
                }
            }
        }
        let (mut axis, mut axis_wet, mut lateral, mut falls, mut dry_prior, mut raised) =
            (0, 0, 0, 0, 0, 0);
        for x in cx - 12..=cx + 12 {
            for z in cz - 12..=cz + 12 {
                let Some(&dist) = allowed.get(&(x, z)) else {
                    continue;
                };
                let highest = (LO..=HI)
                    .rev()
                    .find(|&y| expected[full.index((x, y, z)).unwrap()] > 0);
                axis += usize::from(dist <= 1.0);
                axis_wet += usize::from(
                    dist <= 1.0
                        && (highest.is_some() || natural.get(&(x, z)).is_some_and(|&y| y < LO)),
                );
                if let Some(y) = highest {
                    lateral += usize::from(expected[full.index((x, y, z)).unwrap()] < SOURCE);
                    raised += usize::from(natural.get(&(x, z)).is_none_or(|&old| y > old));
                } else {
                    dry_prior += usize::from(natural.get(&(x, z)).is_some_and(|&old| old >= LO));
                }
                for y in LO..=HI {
                    falls += usize::from(expected[full.index((x, y, z)).unwrap()] == FALL);
                }
            }
        }
        samples.sort_by(f64::total_cmp);
        println!("BAKE modo={mode} halo={lim} feeds={feeds:?} iguais={checked} molhados={equal_wet} eixo={axis_wet}/{axis} lateral={lateral} queda={falls} seco_original_acima_mar={dry_prior} elevadas={raised} buffers_por_chunk={} B p50={:.3} p95={:.3} max={:.3} ms",((16+2*lim) as usize).pow(2)*(4*HEIGHT + 1),samples[samples.len()/2],samples[samples.len()*95/100],samples[samples.len()-1]);
        fast_samples.sort_by(f64::total_cmp);
        println!("ESPARSO modo={mode} P50={:.4} P95={:.4} max={:.4} ms chaves_max={max_keys} visitas_max={max_visits}", 
            fast_samples[fast_samples.len()/2],fast_samples[fast_samples.len()*95/100],fast_samples[fast_samples.len()-1]);
        assert!(equal_wet > 0);
    }
}
