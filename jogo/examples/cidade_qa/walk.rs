//! Navegação de diagnóstico; usa a caixa de jogador e a colisão de blocos
//! do jogo, mas não simula combate nem controles visuais.
use jogo_voxel::math::{Aabb, IVec3, Vec3};
use jogo_voxel::physics::{PLAYER_HALF_WIDTH, PLAYER_HEIGHT};
use jogo_voxel::world::World;
use std::collections::{HashMap, VecDeque};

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
}

pub fn walk(world: &World, entry: IVec3, target: IVec3) -> Option<usize> {
    let point = |p: IVec3| [p.x * 4 + 2, p.y * 4, p.z * 4 + 2];
    let from = point(entry);
    let goal = point(target);
    let mut d = HashMap::from([(from, 0)]);
    let mut todo = VecDeque::from([from]);
    let mut w = Walker {
        world,
        cache: HashMap::new(),
    };
    if !w.ground(from) || !w.ground(goal) {
        return None;
    }
    while let Some(p) = todo.pop_front() {
        let dist = d[&p];
        if p == goal {
            return Some(dist);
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
                    || !w.ground(n)
                {
                    continue;
                }
                // Na subida cabe no ponto de partida elevado; na descida,
                // os pés só baixam depois de sair da coluna anterior.
                if dy > 0 && !w.clear([p[0], n[1], p[2]]) {
                    continue;
                }
                if dy < 0 && !(n[1] + 1..=p[1]).all(|y| w.clear([n[0], y, n[2]])) {
                    continue;
                }
                d.insert(n, dist + 1);
                todo.push_back(n);
            }
        }
    }
    None
}
