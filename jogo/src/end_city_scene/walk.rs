//! Caminho discreto seguido de replay com Player::update. Não aciona
//! câmera, render, ataques, mob ou periférico; usa a física real a 40 Hz.
use crate::math::{Aabb, IVec3, Vec3};
use crate::physics::{PLAYER_HALF_WIDTH, PLAYER_HEIGHT};
use crate::world::World;
use std::{cmp::Reverse, collections::{BinaryHeap, HashMap, VecDeque}};

type Pos = [i32; 3]; // pontos em quarto de bloco

struct Walker<'a> {
    world: &'a World,
    cache: HashMap<IVec3, Vec<Aabb>>,
}
impl Walker<'_> {
    fn clear(&mut self, p: Pos) -> bool {
        let [x, y, z] = p.map(|n| n as f32 * 0.25);
        let body = Aabb {
            min: Vec3::new(x - PLAYER_HALF_WIDTH, y, z - PLAYER_HALF_WIDTH),
            max: Vec3::new(
                x + PLAYER_HALF_WIDTH,
                y + PLAYER_HEIGHT,
                z + PLAYER_HALF_WIDTH,
            ),
        };
        // Centro deve pertencer a chunk gerado, não aceita ausência como ar.
        if !self.world.is_resident(Vec3::new(x, y, z).block_pos()) {
            return false;
        }
        let lo = body.min.block_pos();
        let hi = body.max.block_pos();
        for by in lo.y..=hi.y {
            for bz in lo.z..=hi.z {
                for bx in lo.x..=hi.x {
                    let c = IVec3::new(bx, by, bz);
                    if self
                        .cache
                        .entry(c)
                        .or_insert_with(|| self.world.collision_boxes(c))
                        .iter()
                        .any(|b| b.intersects(body))
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn ground(&mut self, p: Pos) -> bool {
        self.clear(p) && !self.clear([p[0], p[1] - 1, p[2]])
    }

    fn edge(&mut self, from: Pos, to: Pos) -> bool {
        self.ground(to)
            && (to[1] <= from[1] || self.clear([from[0], to[1], from[2]]))
            && (to[1] >= from[1] || (to[1] + 1..=from[1]).all(|y| self.clear([to[0], y, to[2]])))
    }
}

pub fn walk(world: &World, entry: IVec3, target: IVec3) -> Option<Vec<Vec3>> {
    let point = |p: IVec3| [p.x * 4 + 2, p.y * 4, p.z * 4 + 2];
    let from = point(entry);
    let goal = point(target);
    let mut d = HashMap::from([(from, from)]);
    let mut todo = VecDeque::from([from]);
    let mut w = Walker {
        world,
        cache: HashMap::new(),
    };
    if !w.ground(from) || !w.ground(goal) {
        return None;
    }
    while let Some(p) = todo.pop_front() {
        if p == goal {
            let mut path = Vec::new();
            let mut at = p;
            while at != from {
                let [x, y, z] = at.map(|n| n as f32 * 0.25);
                path.push(Vec3::new(x, y, z));
                at = d[&at];
            }
            path.reverse();
            return Some(path);
        }
        if d.len() > 190_000 {
            return None;
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for dy in [0, 2, -2, 1, -1, 3, 4, -3, -4, -5, -6, -7, -8] {
                let n = [p[0] + dx, p[1] + dy, p[2] + dz];
                if (n[1] - from[1]).abs() > 80
                    || (n[0] - from[0]).abs() > 230
                    || (n[2] - from[2]).abs() > 230
                    || d.contains_key(&n)
                    || !w.edge(p, n)
                {
                    continue;
                }
                d.insert(n, p);
                todo.push_back(n);
            }
        }
    }
    None
}

/// Busca longa de bancada, só em chunks já residentes. Mantém o mesmo
/// teste geométrico; a rota ainda precisa passar pelo replay da física.
pub(super) fn walk_corridor(world: &World, entry: IVec3, target: IVec3) -> Option<Vec<Vec3>> {
    const NODE_LIMIT: usize = 190_000;
    let point = |p: IVec3| [p.x * 4 + 2, p.y * 4, p.z * 4 + 2];
    let from = point(entry);
    let goal = point(target);
    let h = |p: Pos| (p[0] - goal[0]).abs() + (p[2] - goal[2]).abs();
    let mut w = Walker { world, cache: HashMap::new() };
    if !w.ground(from) || !w.ground(goal) {
        return None;
    }
    let mut best = HashMap::from([(from, (0, from))]);
    let mut open = BinaryHeap::from([Reverse((h(from), h(from), from))]);
    while let Some(Reverse((f, estimate, p))) = open.pop() {
        let g = f - estimate;
        if best[&p].0 != g {
            continue;
        }
        if p == goal {
            let mut path = Vec::new();
            let mut at = p;
            while at != from {
                let [x, y, z] = at.map(|n| n as f32 * 0.25);
                path.push(Vec3::new(x, y, z));
                at = best[&at].1;
            }
            path.reverse();
            return Some(path);
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for dy in [0, 2, -2, 1, -1, 3, 4, -3, -4, -5, -6, -7, -8] {
                let n = [p[0] + dx, p[1] + dy, p[2] + dz];
                if (n[1] - from[1]).abs() > 80
                    || best.get(&n).is_some_and(|(old, _)| *old <= g + 1)
                    || !w.edge(p, n)
                {
                    continue;
                }
                if best.len() >= NODE_LIMIT && !best.contains_key(&n) {
                    return None;
                }
                best.insert(n, (g + 1, p));
                open.push(Reverse((g + 1 + h(n), h(n), n)));
            }
        }
    }
    None
}

pub fn replay(world: &World, start: IVec3, path: &[Vec3]) -> Result<usize, String> {
    replay_player(world, start, path).map(|(_, ticks)| ticks)
}

pub(super) fn replay_player(
    world: &World, start: IVec3, path: &[Vec3],
) -> Result<(crate::physics::Player, usize), String> {
    let mut p = crate::physics::Player::new(Vec3::new(
        start.x as f32 + 0.5,
        start.y as f32,
        start.z as f32 + 0.5,
    ));
    let mut ticks = 0;
    p.update(world, Vec3::ZERO, false, false, 0.025);
    for (i, &target) in path.iter().enumerate() {
        let jump_at_first = target.y - p.pos.y > 0.60;
        let success = (0..48).any(|_| {
            let v = target - p.pos;
            if (v.x * v.x + v.z * v.z) < 0.025 * 0.025 && v.y.abs() < 0.18 && p.on_ground {
                return true;
            }
            let direction = Vec3::new(v.x, 0.0, v.z) * 8.0;
            let jump = jump_at_first && p.on_ground && v.y > 0.55;
            p.update(world, direction, jump, false, 0.025);
            ticks += 1;
            false
        });
        if !success {
            return Err(format!(
                "ponto {i} / {}, real {:?}, alvo {target:?}",
                path.len(),
                p.pos
            ));
        }
    }
    Ok((p, ticks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block::{AIR, VOID_STONE}, chunk::{Chunk, ChunkPos}, dimension::Dimension};

    #[test]
    fn caminho_end_nao_confunde_um_vazio_com_piso() {
        let mut world = World::new_dimension(81, Dimension::Final);
        let mut chunk = Chunk::new(ChunkPos::new(0, 0));
        for x in 3..=12 {
            for z in 7..=9 {
                chunk.set(x, 78, z, VOID_STONE);
            }
        }
        world.insert_chunk(chunk);
        let start = IVec3::new(4, 79, 8);
        let goal = IVec3::new(11, 79, 8);
        let path = walk(&world, start, goal).unwrap();
        let (player, ticks) = replay_player(&world, start, &path).unwrap();
        assert!(ticks > 0 && player.on_ground);
        assert_eq!(player.pos.block_pos(), goal);
        for x in 7..=9 {
            for z in 7..=9 {
                world.set_block_quiet(IVec3::new(x, 78, z), AIR);
            }
        }
        assert!(walk(&world, start, goal).is_none());
        assert!(replay_player(&world, start, &path).is_err());
    }
    #[test]
    fn corredor_de_112_blocos_preserva_vazio_e_replay() {
        let mut world = World::new_dimension(81, Dimension::Final);
        // Inclui coordenadas/chunks negativos e fronteiras de seção.
        for cx in -4..=3 {
            let mut chunk = Chunk::new(ChunkPos::new(cx, -1));
            for x in 0..16 {
                for z in 6..=10 {
                    chunk.set(x, 78, z, VOID_STONE);
                }
            }
            world.insert_chunk(chunk);
        }
        let start = IVec3::new(-56, 79, -8);
        let end = IVec3::new(56, 79, -8);
        assert!(walk(&world, start, end).is_none());
        let route = walk_corridor(&world, start, end).unwrap();
        assert_eq!(route.len(), 448);
        assert_eq!(walk_corridor(&world, start, end).unwrap(), route);
        let (player, ticks) = replay_player(&world, start, &route).unwrap();
        assert_eq!(player.pos.block_pos(), end);
        assert!(player.on_ground);
        for x in 0..5 {
            for z in -10..=-6 {
                world.set_block_quiet(IVec3::new(x, 78, z), AIR);
            }
        }
        assert!(walk_corridor(&world, start, end).is_none());
        assert!(replay_player(&world, start, &route).is_err());
        println!("END_LONG_CORRIDOR_OK blocks=112 steps=448 ticks={ticks} void_rejected=1");
    }

}
