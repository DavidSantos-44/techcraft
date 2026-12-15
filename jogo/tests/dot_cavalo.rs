use jogo_voxel::{
    block::{AIR, STONE},
    horse::{HorseFleet, HorseRecord, RidingEvent, RidingInput},
    math::{IVec3, Vec3},
    world::World,
};

fn fixture(tamed: bool, saddled: bool) -> (World, HorseFleet) {
    let mut w = World::new(7);
    for x in 1..15 {
        for z in 1..15 {
            w.set_block_quiet(IVec3::new(x, 79, z), STONE);
        }
    }
    let mut fleet = HorseFleet::new(7);
    assert!(fleet.restore(&[HorseRecord {
        id: 1,
        pos: Vec3::new(8.5, 80., 8.5),
        yaw: 0.,
        temper: 0,
        tamed,
        saddled,
        health: 21
    }]));
    (w, fleet)
}

#[test]
fn temper_doma_mas_nao_controla_sem_sela() {
    let (w, mut f) = fixture(false, false);
    assert!(!f.equip_saddle(1));
    let mut bucked = 0;
    let mut tamed = false;
    for _ in 0..22 {
        assert!(f.board(&w, 1, Vec3::new(8.5, 80., 10.5)));
        for _ in 0..55 {
            match f.tick(
                &w,
                RidingInput {
                    forward: 1.,
                    ..Default::default()
                },
                0.05,
            ) {
                RidingEvent::Bucked(_) => {
                    bucked += 1;
                    break;
                }
                RidingEvent::Tamed => {
                    tamed = true;
                    break;
                }
                RidingEvent::None => {}
            }
        }
        if tamed {
            break;
        }
    }
    assert!(tamed && bucked > 0);
    assert_eq!(f.records()[0].pos.z, 8.5);
    assert!(f.equip_saddle(1));
    assert!(!f.equip_saddle(1));
    for _ in 0..16 {
        f.tick(
            &w,
            RidingInput {
                forward: 1.,
                ..Default::default()
            },
            0.05,
        );
    }
    assert!(f.records()[0].pos.z < 7.);
}

#[test]
fn salto_carrega_e_nao_cruza_parede() {
    let (mut w, mut f) = fixture(true, true);
    assert!(f.board(&w, 1, Vec3::new(8.5, 80., 10.5)));
    for x in 1..15 {
        for y in 80..90 {
            w.set_block_quiet(IVec3::new(x, y, 5), STONE);
        }
    }
    for _ in 0..40 {
        f.tick(
            &w,
            RidingInput {
                forward: 1.,
                ..Default::default()
            },
            0.05,
        );
    }
    assert!(f.records()[0].pos.z >= 6.68);
    for _ in 0..12 {
        f.tick(
            &w,
            RidingInput {
                jump: true,
                ..Default::default()
            },
            0.05,
        );
    }
    let mut high = 80.;
    for _ in 0..30 {
        f.tick(&w, RidingInput::default(), 0.05);
        high = f.records()[0].pos.y.max(high);
    }
    assert!(high > 81., "{high}");
}

#[test]
fn sem_saida_segura_preserva_assento() {
    let (mut w, mut f) = fixture(true, true);
    assert!(f.board(&w, 1, Vec3::new(8.5, 80., 10.5)));
    for p in [(7, 8), (9, 8), (8, 7), (8, 9)] {
        for y in 79..85 {
            w.set_block_quiet(IVec3::new(p.0, y, p.1), STONE);
        }
    }
    assert!(f.disembark(&w).is_none());
    assert_eq!(f.ridden(), Some(1));
    for y in 80..85 {
        w.set_block_quiet(IVec3::new(7, y, 8), AIR);
    }
    assert!(f.disembark(&w).is_some());
}

#[test]
fn save_v19_so_com_cavalo_e_sela_cai_uma_vez() {
    let (mut w, mut f) = fixture(true, true);
    let a = jogo_voxel::save::world_to_bytes(&w);
    assert!(!a.windows(4).any(|v| v == b"HOR1"));
    assert!(w.set_horse_records(f.records()));
    let bytes = jogo_voxel::save::world_to_bytes(&w);
    let loaded = jogo_voxel::save::world_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.horse_records(), f.records());
    assert!(f.hurt(1, 30));
    assert!(!f.hurt(1, 30));
    assert_eq!(f.records()[0].health, 0);
    assert!(!f.board(&w, 1, Vec3::new(8.5, 80., 10.5)));
}

#[test]
fn spawn_reabre_sem_duplicar_id() {
    use jogo_voxel::{chunk::ChunkPos, generation::generate_chunk};
    let mut f = HorseFleet::new(7);
    let mut found = None;
    for n in 0..14_400 {
        // Dois anéis de coordenadas; gera só um chunk por vez.
        let p = ChunkPos::new(n % 120 - 60, n / 120 - 60);
        if jogo_voxel::horse::spawn_site(7, p).is_none() {
            continue;
        }
        let mut w = World::new(7);
        w.insert_chunk(generate_chunk(7, p));
        if f.spawn_chunk(&w, p) > 0 {
            found = Some((w, p));
            break;
        }
    }
    let (mut w, p) = found.expect("planície/savana elegível na área");
    assert!(w.set_horse_records(f.records()));
    let mut reloaded = HorseFleet::new(7);
    assert!(reloaded.restore(w.horse_records()));
    assert_eq!(reloaded.spawn_chunk(&w, p), 0);
    assert_eq!(reloaded.records(), f.records());
}

#[test]
fn cavalo_e_secundaria_coexistem_no_mesmo_save() {
    use jogo_voxel::{
        item::{ItemRegistry, ItemStack, ITEM_SHIELD},
        save::{game_from_bytes, game_to_bytes, save_version_of, PlayerSave, SAVE_VERSION_HORSE},
        survival::SurvivalState,
    };
    let (mut w, f) = fixture(true, true);
    assert!(w.set_horse_records(f.records()));
    let mut s = SurvivalState::new();
    let ri = ItemRegistry::new();
    let shield = ItemStack::new(&ri, ITEM_SHIELD, 1);
    s.set_offhand(Some(shield), &ri).unwrap();
    let pos = Vec3::new(8.5, 80., 11.);
    let save = PlayerSave::new(pos, 0., 0., pos, s);
    let bytes = game_to_bytes(&w, Some(&save), &Default::default());
    assert_eq!(save_version_of(&bytes), Some(SAVE_VERSION_HORSE));
    let loaded = game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.player.unwrap().survival.offhand(), Some(shield));
    assert_eq!(loaded.world.horse_records(), f.records());
}
