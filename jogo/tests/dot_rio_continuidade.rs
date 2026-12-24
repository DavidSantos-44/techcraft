use std::collections::{HashMap, HashSet, VecDeque};
use jogo_voxel::{
    block::{is_water, BlockId, BlockRegistry},
    chunk::{Chunk, ChunkPos},
    generation::generate_chunk,
    geography::{river_at, SEA_LEVEL},
};

type P = (i32, i32, i32);

fn get(map: &HashMap<ChunkPos, Chunk>, (x,y,z): P) -> Option<BlockId> {
    map.get(&ChunkPos::from_world(x,z))
        .map(|c| c.get(x.rem_euclid(16), y, z.rem_euclid(16)))
}

fn water_top(map: &HashMap<ChunkPos, Chunk>, x: i32, z: i32) -> Option<i32> {
    (SEA_LEVEL+1..=232).rev().find(|&y| get(map,(x,y,z)).is_some_and(is_water))
}

#[test]
fn cachoeira_nao_perde_o_eixo_nem_a_face_atravessando_chunk() {
    // Duas descidas reproduzidas com o gerador real. A primeira seed
    // pertence à prévia (não é posição confirmada da captura do jogador).
    let cases = [(10972397103727567392, 379,-231, (383,-232), (384,-232), 46),
                 (7, -127,111, (-129,110), (-128,110), 44)];
    let blocks = BlockRegistry::default();
    for (seed,cx,cz,a,b,expected_axis) in cases {
        let p = ChunkPos::from_world(cx,cz);
        let scope = (-1..=1).flat_map(|z| (-1..=1).map(move |x| p.offset(x,z)));
        let map: HashMap<_,_> = scope.clone().map(|p| (p,generate_chunk(seed,p))).collect();
        let mut axis = Vec::new();
        for z in cz-10..=cz+10 {
            for x in cx-10..=cx+10 {
                let Some(r) = river_at(seed,x,z).filter(|r| r.in_channel() && !r.lake
                    && !r.delta && r.distance<=1.0 && r.level >= (SEA_LEVEL+4) as f32) else { continue; };
                let y = water_top(&map,x,z).unwrap_or_else(|| panic!("seed {seed}: eixo seco em {x},{z}"));
                assert!(y <= r.level.floor() as i32, "água acima do limite do curso");
                let mut floor = y-1;
                while get(&map,(x,floor,z)).is_some_and(is_water) { floor-=1; }
                assert!(get(&map,(x,floor,z)).is_some_and(|p| blocks.get(p).solid),
                    "água sem leito em {x},{y},{z} seed {seed}");
                axis.push((x,y,z));
            }
        }
        assert_eq!(axis.len(), expected_axis);
        let seen = {
            let mut q = VecDeque::from([axis[0]]);
            let mut seen = HashSet::from([axis[0]]);
            while let Some((x,y,z)) = q.pop_front() {
                for (dx,dy,dz) in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)] {
                    let p = (x+dx,y+dy,z+dz);
                    if p.1 > SEA_LEVEL && get(&map,p).is_some_and(is_water) && seen.insert(p) { q.push_back(p); }
                }
            }
            seen
        };
        assert!(axis.iter().all(|p| seen.contains(p)), "bolso desconectado seed {seed}");
        let (a_y,b_y) = (water_top(&map,a.0,a.1).unwrap(), water_top(&map,b.0,b.1).unwrap());
        let y = a_y.min(b_y);
        assert!((a_y-b_y).abs()<=1, "costura seed {seed}: {a_y}->{b_y}");
        assert!(get(&map,(a.0,y,a.1)).is_some_and(is_water)
            && get(&map,(b.0,y,b.1)).is_some_and(is_water), "sem face comum seed {seed}");
        // Inverter a geração prepara primeiro os vizinhos opostos.
        let mut reverse: Vec<_> = scope.collect();
        reverse.reverse();
        for p in reverse {
            assert_eq!(map[&p].blocks(), generate_chunk(seed,p).blocks(), "ordem seed {seed}: {p:?}");
        }
    }
}
