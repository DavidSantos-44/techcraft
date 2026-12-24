use jogo_voxel::{
    block::{
        self, BlockId, AIR, BEETROOT_0, BEETROOT_LAST, LANTERN, LANTERN_HANGING, OAK_FENCE, STONE,
    },
    chunk::ChunkPos,
    generation::{generate_chunk, terrain_height},
    math::IVec3,
    save::{world_from_bytes, world_to_bytes},
    village::{village_plan, PoiKind, Profession},
    world::World,
};
use std::collections::HashMap;
const SEED: u64 = 20261212;

#[test]
fn miolo_do_poco_encosta_na_cumeeira_sem_mudar_pois_e_profissoes() {
    let plan = village_plan(SEED, (0, 0)).unwrap();
    let p = plan.center;
    assert_eq!(p, IVec3::new(53, 146, 75));
    let map = plan.placements.iter().copied().collect::<HashMap<_, _>>();
    let get = |y| map[&IVec3::new(p.x, p.y + y, p.z)];
    assert_eq!(get(3), LANTERN_HANGING);
    assert_eq!(block::slab_info(get(4)).map(|x| x.1), Some(2));
    assert_eq!(block::slab_info(get(5)).map(|x| x.1), Some(0));
    for h in &plan.houses {
        assert!(block::is_bed(map[&h.bed]));
        assert_eq!(
            Profession::from_workstation(map[&h.workstation]),
            Some(h.profession)
        );
    }
    let farm = plan.poi(PoiKind::Farm).unwrap().pos;
    let row = (farm.x - 4..=farm.x + 4)
        .map(|x| map[&IVec3::new(x, farm.y, farm.z + 2)])
        .collect::<Vec<BlockId>>();
    assert_eq!(row[4], BEETROOT_LAST);
    assert!(row
        .iter()
        .all(|id| (BEETROOT_0.0..=BEETROOT_LAST.0).contains(&id.0)));
}

#[test]
fn postes_nao_terminam_no_ar_abaixo_da_fundacao() {
    let mut checked = 0;
    for z in -7..=7 {
        for x in -7..=7 {
            let Some(plan) = village_plan(SEED, (x, z)) else {
                continue;
            };
            let map = plan.placements.iter().copied().collect::<HashMap<_, _>>();
            for (&p, &id) in &map {
                let at = |dy| IVec3::new(p.x, p.y + dy, p.z);
                if id != LANTERN
                    || map.get(&at(-1)) != Some(&OAK_FENCE)
                    || map.get(&at(-2)) != Some(&OAK_FENCE)
                {
                    continue;
                }
                let ground = terrain_height(SEED, p.x, p.z);
                for y in (ground + 1)..p.y {
                    assert!(
                        map.get(&IVec3::new(p.x, y, p.z))
                            .is_some_and(|id| *id != AIR),
                        "poste em {p:?}, y={y}, terreno={ground}"
                    );
                }
                checked += 1;
            }
        }
    }
    eprintln!("postes com apoios conferidos: {checked}");
    assert!(checked >= 20, "{checked}");
}

#[test]
fn reabrir_preserva_edicao_na_peca_e_nao_regenera_vila_no_chunk_salvo() {
    let p = IVec3::new(53, 150, 75);
    let cp = ChunkPos::from_world(p.x, p.z);
    let generated = generate_chunk(SEED, cp);
    assert_eq!(
        block::slab_info(generated.get(p.x.rem_euclid(16), p.y, p.z.rem_euclid(16))).map(|x| x.1),
        Some(2)
    );
    let mut w = World::new(SEED);
    w.insert_chunk(generated);
    w.set_block(p, STONE);
    let reopened = world_from_bytes(&world_to_bytes(&w)).unwrap();
    assert_eq!(reopened.get_block(p), STONE);
    assert_eq!(
        reopened.get_block(IVec3::new(p.x, p.y - 1, p.z)),
        LANTERN_HANGING
    );
}
