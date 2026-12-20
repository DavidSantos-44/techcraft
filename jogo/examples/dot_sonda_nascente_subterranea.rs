//! Sonda de QA: uma nascente da parede não é uma fonte de aquífero
//! acordada pelo streaming. Nenhum gerador ou save normal chama esta sonda.
use jogo_voxel::{
    block::{is_fluid, is_water, BlockId, AIR, DEEPSLATE, DIRT, SNOW_BLOCK, STONE, WATER},
    chunk::{Chunk, ChunkPos},
    fluid::{water_flow_direction, FluidSystem},
    generation::{generate_chunk, terrain_height},
    math::IVec3,
    world::World,
};
use std::collections::HashSet;

const UP: IVec3 = IVec3::new(0, 1, 0);
const DOWN: IVec3 = IVec3::new(0, -1, 0);
const SIDES: [IVec3; 4] = [IVec3::new(1, 0, 0), IVec3::new(-1, 0, 0),
    IVec3::new(0, 0, 1), IVec3::new(0, 0, -1)];
const SAMPLES: [(i32, i32); 7] = [(172,55),(260,90),(106,35),(204,58),(0,0),(-64,96),(160,-64)];
const STEPS: usize = 1200;
const WET_BUDGET: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mouth { origin: IVec3, outlet: IVec3, clear_drop: i32 }

fn spring_support(block: BlockId) -> bool {
    // Subconjunto dos materiais de suporte Java 1.21.1 presentes no
    // registro atual. A sonda procura a boca em rocha, não no solo.
    matches!(block, STONE | DEEPSLATE | DIRT | SNOW_BLOCK)
}

/// Testa só a geometria. A posição conhecida não é uma amostra de
/// frequência nem altera a distribuição de fontes do jogo.
fn mouth(w: &World, p: IVec3) -> Option<IVec3> {
    let get = |q| w.is_resident(q).then(|| w.get_block(q));
    if !get(p + UP).is_some_and(spring_support) || !get(p + DOWN).is_some_and(spring_support)
        || !get(p).is_some_and(|b| b == AIR || spring_support(b)) {
        return None;
    }
    let mut opening = None;
    for side in SIDES {
        let next = p + side;
        match get(next)? {
            AIR if opening.is_none() => opening = Some(next),
            b if spring_support(b) => (),
            _ => return None,
        }
    }
    opening
}

fn volumes(w: &World, seed: u64, center: ChunkPos) -> Vec<Mouth> {
    let (ox, oz) = center.origin();
    let mut options = Vec::new();
    for z in oz-8..oz+24 {
        for x in ox-8..ox+24 {
            let max_y = (terrain_height(seed,x,z)-12).min(60);
            for y in 17..max_y {
                let p=IVec3::new(x,y,z);
                if !matches!(w.get_block(p), STONE | DEEPSLATE) { continue; } // boca de parede submersa não é nascente
                let Some(outlet)=mouth(w,p) else { continue; };
                let drop=(1..=10).take_while(|d| w.get_block(IVec3::new(outlet.x,y-d,outlet.z))==AIR).count() as i32;
                if drop >= 2 {
                    options.push(Mouth {origin:p,outlet,clear_drop:drop});
                }
            }
        }
    }
    options.sort_by_key(|m| (-m.clear_drop,m.origin.y,m.origin.x,m.origin.z));
    options
}

fn loaded(seed: u64, chunks: &[Chunk], order: usize) -> World {
    let mut w = World::new(seed);
    match order {
        0 => w.insert_chunks_batch(chunks.to_vec()),
        1 => w.insert_chunks_batch(chunks.iter().rev().cloned().collect()),
        _ => {
            let mut copy = chunks.to_vec();
            copy.rotate_left(9);
            w.insert_chunks_batch(copy);
        }
    }
    w
}

#[derive(Debug, PartialEq, Eq)]
struct Observation {
    wet: Vec<(i32,i32,i32,u16)>,
    falling: usize,
    max_reach: i32,
    spilled: bool,
}

fn measure(seed: u64, chunks: &[Chunk], initial: &World, site: Mouth, order: usize) -> Observation {
    let mut w=loaded(seed,chunks,order);
    let mut fluid=FluidSystem::new();
    let mut order_of_notices: Vec<_> = chunks.iter().map(|c| c.pos).collect();
    if order == 1 { order_of_notices.reverse(); }
    if order == 2 { order_of_notices.rotate_left(9); }
    for pos in order_of_notices {
        fluid.notify_primed_chunk_border(&w, pos);
    }
    // O surgimento é explícito, uma vez, depois de registrar os vizinhos.
    // Não reativa uma fonte de aquífero existente nem usa wake geral.
    w.set_block_quiet(site.origin,WATER);
    fluid.notify(site.origin);
    let mut affected=HashSet::new();
    let mut escaped=false;
    for _ in 0..STEPS {
        for p in fluid.tick(&mut w,0.05) {
            let before = initial.get_block(p);
            let after = w.get_block(p);
            if p.y > site.origin.y + 2 || SIDES.into_iter().any(|d| !w.is_resident(p+d))
                || (is_fluid(before) && after != before)
                || (before == AIR && after != AIR && !is_water(after))
            {
                escaped = true;
            }
            affected.insert(p);
        }
        // Rejeita a sonda cedo, não corta o fluxo no mundo do jogo.
        if affected.len()>WET_BUDGET*2 || escaped { break; }
    }
    let flowing: Vec<_>=affected.iter().copied().filter(|&p|
        initial.get_block(p)==AIR && is_water(w.get_block(p))).collect();
    let falling=flowing.iter().filter(|&&p| water_flow_direction(&w,p).y < -1e-6).count();
    let max_reach=flowing.iter().map(|p| (p.x-site.origin.x).abs()+(p.z-site.origin.z).abs()).max().unwrap_or(0);
    let mut wet:Vec<_>=flowing.iter().map(|p|(p.x,p.y,p.z,w.get_block(*p).0)).collect();
    wet.sort_unstable();
    Observation { wet, falling, max_reach, spilled: escaped || affected.len()>WET_BUDGET*2 }
}

fn chunks_at(seed: u64, center: ChunkPos) -> Vec<Chunk> {
    (-2..=2).flat_map(|dz| (-2..=2).map(move |dx| generate_chunk(seed,center.offset(dx,dz)))).collect()
}

fn scan(seed:u64)->Option<(ChunkPos,Mouth,Observation)> {
    for (x,z) in SAMPLES {
        let center=ChunkPos::from_world(x,z);
        let chunks=chunks_at(seed,center);
        let initial=loaded(seed,&chunks,0);
        for site in volumes(&initial,seed,center).into_iter().take(64) {
            let obs=measure(seed,&chunks,&initial,site,0);
            if !obs.spilled && obs.falling>=2 && obs.wet.len() <= WET_BUDGET {
                assert_eq!(obs,measure(seed,&chunks,&initial,site,1));
                assert_eq!(obs,measure(seed,&chunks,&initial,site,2));
                return Some((center,site,obs));
            }
        }
    }
    None
}

fn main() {
    for seed in [0,5,7] {
        match scan(seed) {
            Some((c,m,o)) => println!("SPRING_QA seed={seed} chunk={c:?} origin={:?} outlet={:?} fall={} new_water={} reach={} steps={STEPS}",
                m.origin,m.outlet,o.falling,o.wet.len(),o.max_reach),
            None => println!("SPRING_QA seed={seed} no_bounded_outlet_in_sample"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tres_nascentes_contidas_caem_sem_alterar_lago_ou_depender_da_ordem() {
        let cases = [
            (0, ChunkPos::new(10,3), IVec3::new(170,53,42), 69, 13),
            (5, ChunkPos::new(16,5), IVec3::new(253,30,72), 72, 5),
            (7, ChunkPos::new(10,3), IVec3::new(161,29,70), 38, 10),
        ];
        for (seed,center,origin,wet,falling) in cases {
            let chunks=chunks_at(seed,center);
            let initial=loaded(seed,&chunks,0);
            let site=volumes(&initial,seed,center).into_iter().find(|p|p.origin==origin).unwrap();
            let obs=measure(seed,&chunks,&initial,site,0);
            assert!(!obs.spilled, "{seed}: {obs:?}");
            assert_eq!((obs.wet.len(),obs.falling),(wet,falling));
            assert_eq!(obs,measure(seed,&chunks,&initial,site,1));
            assert_eq!(obs,measure(seed,&chunks,&initial,site,2));
            println!("SPRING_STABLE_OK seed={seed} new_water={wet} falling={falling}");
        }
    }

    #[test]
    fn nascente_de_rocha_rejeita_boca_dupla_e_vizinho_ausente() {
        let mut w=World::new(0);
        w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let origin=IVec3::new(7,32,8);
        for delta in SIDES.into_iter().chain([UP,DOWN]) {
            w.set_block_quiet(origin+delta,STONE);
        }
        w.set_block_quiet(origin,DEEPSLATE);
        assert_eq!(mouth(&w,origin),None);
        w.set_block_quiet(origin+SIDES[0],AIR);
        assert_eq!(mouth(&w,origin),Some(origin+SIDES[0]));
        w.set_block_quiet(origin+SIDES[1],AIR);
        assert_eq!(mouth(&w,origin),None);
        let edge=IVec3::new(15,32,8);
        for delta in SIDES.into_iter().skip(1).chain([UP,DOWN]) {
            w.set_block_quiet(edge+delta,STONE);
        }
        assert_eq!(mouth(&w,edge),None,"chunk ausente não é ar");
    }
}
