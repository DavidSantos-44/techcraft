use std::collections::HashMap;

use jogo_voxel::{
    dimension::Dimension,
    drops::{
        update_xp_orbs, DropArchiveError, DroppedItem, XpOrb, DROP_LIFETIME_SECS,
        XP_ORB_ARCHIVE_LIMIT, XP_ORB_MAX_AMOUNT,
    },
    experience::Experience,
    item::{ItemRegistry, ItemStack, ITEM_BUCKET},
    math::Vec3,
    save::{
        game_from_bytes, game_to_bytes_dimensions_weather_ecossistema, world_to_bytes, SaveError,
        SaveExtras,
    },
    texpack::crc32,
    weather::Weather,
    world::World,
};

fn orb(amount: u32) -> XpOrb {
    XpOrb {
        amount,
        pos: Vec3::new(-4.75, 91.5, 16.25),
        vel: Vec3::new(0.5, -3.25, -0.0),
        age: 83.25,
        pickup_delay: 0.15,
    }
}

fn drop(registry: &ItemRegistry) -> DroppedItem {
    DroppedItem {
        stack: ItemStack::new(registry, ITEM_BUCKET, 3),
        pos: Vec3::new(4.5, 81.0, -5.25),
        vel: Vec3::new(0.5, 1.25, 0.0),
        age: 21.75,
        pickup_delay: 0.25,
    }
}

fn save(active: &World, a: &World, b: &World, eco: Option<&str>) -> Vec<u8> {
    let extras = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    game_to_bytes_dimensions_weather_ecossistema(
        91,
        active,
        None,
        &extras,
        &[(a, &extras), (b, &extras)],
        &Weather::new(91),
        eco,
    )
}

fn magic(bytes: &[u8], pattern: &[u8; 4]) -> usize {
    bytes.windows(4).rposition(|w| w == pattern).unwrap()
}

fn with_crc(mut body: Vec<u8>) -> Vec<u8> {
    let correct_crc = crc32(&body);
    body.extend_from_slice(&correct_crc.to_le_bytes());
    body
}

#[test]
fn misto_abre_em_ambas_ordens_e_respeita_cada_dimensao() {
    let registry = ItemRegistry::new();
    let mut active = World::new_dimension(91, Dimension::Infernal);
    let mut a = World::new_dimension(91, Dimension::Final);
    let mut b = World::new(91);
    // A ordem de dimensões na casca não é a ordem do banco do chão.
    let mut abyss = orb(149);
    abyss.pos.y = -5_999.0;
    abyss.vel.y = -20.0;
    abyss.age = 299.75;
    active.set_orb_records(&[orb(617), orb(3)]).unwrap();
    a.set_orb_records(&[abyss]).unwrap();
    b.set_orb_records(&[orb(XP_ORB_MAX_AMOUNT)]).unwrap();
    let d = drop(&registry);
    active.set_drop_records(&[d], &registry).unwrap();
    b.set_drop_records(&[d], &registry).unwrap();
    for eco in [None, Some("fixture local")] {
        let bytes = save(&active, &a, &b, eco);
        let drp = magic(&bytes, b"DRP1");
        let xpo = magic(&bytes, b"XPO1");
        assert!(drp < xpo);
        let mut reversed = bytes[..drp].to_vec();
        reversed.extend_from_slice(&bytes[xpo..bytes.len() - 4]);
        reversed.extend_from_slice(&bytes[drp..xpo]);
        for variant in [bytes.clone(), with_crc(reversed)] {
            let mut loaded = game_from_bytes(&variant).unwrap();
            assert_eq!(loaded.world.dimension, Dimension::Infernal);
            assert_eq!(loaded.world.drop_records(), &[d]);
            assert_eq!(loaded.world.orb_records(), &[orb(617), orb(3)]);
            assert_eq!(
                loaded.world.orb_records()[0].vel.z.to_bits(),
                (-0.0f32).to_bits()
            );
            assert_eq!(loaded.others[0].world.dimension, Dimension::Final);
            assert_eq!(loaded.others[0].world.orb_records(), &[abyss]);
            assert!(loaded.others[0].world.drop_records().is_empty());
            assert_eq!(loaded.others[1].world.dimension, Dimension::Overworld);
            assert_eq!(
                loaded.others[1].world.orb_records(),
                &[orb(XP_ORB_MAX_AMOUNT)]
            );
            assert_eq!(loaded.others[1].world.drop_records(), &[d]);
            assert_eq!(
                save(
                    &loaded.world,
                    &loaded.others[0].world,
                    &loaded.others[1].world,
                    eco
                ),
                bytes
            );
            assert_eq!(loaded.world.take_orb_records(), [orb(617), orb(3)]);
            assert!(loaded.world.take_orb_records().is_empty());
            assert_eq!(loaded.world.drop_records(), &[d]);
            assert_eq!(loaded.others[0].world.take_orb_records(), [abyss]);
            assert!(loaded.others[0].world.take_orb_records().is_empty());
        }
    }
}

#[test]
fn grava_dr1_legado_byte_a_byte_sem_orbes_e_omissao_quando_vazios() {
    let registry = ItemRegistry::new();
    let mut world = World::new(91);
    let empty = world_to_bytes(&world);
    let d = drop(&registry);
    world.set_drop_records(&[d], &registry).unwrap();
    let only_drop = world_to_bytes(&world);

    // Monta os bytes produzidos pelo escritor DRP1 legado v16.
    let mut expected = empty[..empty.len() - 4].to_vec();
    expected.extend_from_slice(b"DRP1");
    expected.extend_from_slice(&[1, 0]); // uma dimensão, Overworld
    expected.extend_from_slice(&44u32.to_le_bytes()); // 2 + slot10 + estado32
    expected.extend_from_slice(&1u16.to_le_bytes()); // uma pilha
    expected.extend_from_slice(&ITEM_BUCKET.0.to_le_bytes());
    expected.push(3);
    expected.extend_from_slice(&0xFFFFu16.to_le_bytes()); // sem desgaste
    expected.extend_from_slice(&0u32.to_le_bytes()); // sem encantamento
    expected.push(0); // sem nome
    for f in [
        d.pos.x,
        d.pos.y,
        d.pos.z,
        d.vel.x,
        d.vel.y,
        d.vel.z,
        d.age,
        d.pickup_delay,
    ] {
        expected.extend_from_slice(&f.to_le_bytes());
    }
    assert_eq!(only_drop, with_crc(expected));
    let legacy = game_from_bytes(&only_drop).unwrap().world;
    assert_eq!(legacy.drop_records(), &[d]);
    assert!(legacy.orb_records().is_empty());

    world.set_orb_records(&[orb(2)]).unwrap();
    let together = world_to_bytes(&world);
    assert_eq!(
        &together[..magic(&together, b"XPO1")],
        &only_drop[..only_drop.len() - 4]
    );
    world.set_orb_records(&[]).unwrap();
    assert_eq!(world_to_bytes(&world), only_drop);
    world.set_drop_records(&[], &registry).unwrap();
    assert_eq!(world_to_bytes(&world), empty);
}

#[test]
fn orbe_atrai_movimenta_e_xp_so_e_coletado_uma_vez() {
    let mut world = World::new(91);
    let player = Vec3::new(0.0, 91.0, 0.0);
    let mut flying = orb(17);
    flying.pos = player + Vec3::new(4.0, 0.9, 0.0);
    flying.vel = Vec3::ZERO;
    flying.age = 17.3;
    flying.pickup_delay = 0.0;
    let mut expiring = flying;
    expiring.pos.x = 0.1; // Mesmo dentro da coleta, expira primeiro.
    expiring.amount = 149;
    expiring.age = DROP_LIFETIME_SECS;
    world.set_orb_records(&[flying, expiring]).unwrap();
    let mut reopened = game_from_bytes(&world_to_bytes(&world)).unwrap().world;
    let mut live = reopened.take_orb_records();
    let mut control = vec![flying, expiring];
    let mut xp = Experience::new();
    let mut first = true;
    for _ in 0..160 {
        let acquired = update_xp_orbs(&mut live, &reopened, player, 0.05);
        assert_eq!(acquired, update_xp_orbs(&mut control, &world, player, 0.05));
        assert_eq!(live, control);
        if first {
            assert_eq!(live.len(), 1);
            assert!(live[0].pos.x < flying.pos.x);
            assert!(live[0].vel.x < 0.0);
            first = false;
        }
        xp.add(acquired);
    }
    assert_eq!(xp.total, 17);
    assert!(live.is_empty());
    assert!(reopened.take_orb_records().is_empty());
    reopened.set_orb_records(&live).unwrap();
    assert!(game_from_bytes(&world_to_bytes(&reopened))
        .unwrap()
        .world
        .orb_records()
        .is_empty());
}

#[test]
fn invalido_ou_truncado_nao_perde_snapshot_e_arquivo_nao_abre_parcial() {
    let mut world = World::new(91);
    let good = orb(17);
    world.set_orb_records(&[good]).unwrap();
    for bad in [
        XpOrb { amount: 0, ..good },
        XpOrb {
            amount: XP_ORB_MAX_AMOUNT + 1,
            ..good
        },
        XpOrb {
            pos: Vec3::new(0.0, f32::INFINITY, 0.0),
            ..good
        },
        XpOrb {
            vel: Vec3::new(f32::NAN, 0.0, 0.0),
            ..good
        },
        XpOrb { age: -0.1, ..good },
        XpOrb {
            pickup_delay: 2.001,
            ..good
        },
    ] {
        assert_eq!(
            world.set_orb_records(&[bad]),
            Err(DropArchiveError::InvalidRecord)
        );
        assert_eq!(world.orb_records(), &[good]);
    }
    assert_eq!(
        world.set_orb_records(&vec![good; XP_ORB_ARCHIVE_LIMIT + 1]),
        Err(DropArchiveError::TooMany)
    );
    assert_eq!(world.orb_records(), &[good]);

    let intact = world_to_bytes(&world);
    let at = magic(&intact, b"XPO1");
    for n in at + 1..intact.len() - 4 {
        let shortened = with_crc(intact[..n].to_vec());
        assert!(matches!(
            game_from_bytes(&shortened),
            Err(SaveError::CorruptChunk | SaveError::Truncated)
        ));
    }
    let mut forged = intact[..intact.len() - 4].to_vec();
    forged[at + 12..at + 16].fill(0); // primeira quantidade no payload
    assert!(matches!(
        game_from_bytes(&with_crc(forged)),
        Err(SaveError::CorruptChunk)
    ));
    let mut duplicate = intact[..intact.len() - 4].to_vec();
    duplicate.extend_from_slice(&intact[at..intact.len() - 4]);
    assert!(matches!(
        game_from_bytes(&with_crc(duplicate)),
        Err(SaveError::CorruptChunk)
    ));
}
