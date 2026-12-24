use jogo_voxel::{
    farm_save::{decode, encode, FarmCodecError, FarmRecord},
    math::Vec3,
    mobs::MobKind,
};
fn sheep(id: u64) -> FarmRecord {
    FarmRecord {
        id,
        kind: MobKind::Sheep,
        pos: Vec3::new(-7.5, 146., 32.5),
        yaw: -1.,
        health: 4.,
        juvenile_ticks: 23999,
        cooldown_ticks: 0, sheared: false, wool_color: jogo_voxel::dye_palette::DyeColor::White, egg_seconds_left: None,
        extra: None,
    }
}
#[test]
fn seção_determinística_e_delimitada() {
    let a = sheep(10);
    let b = FarmRecord {
        kind: MobKind::Rabbit,
        health: 2.,
        id: 99,
        ..a
    };
    let mut data = encode(&[b, a]).unwrap();
    let n = data.len();
    assert_eq!(data, encode(&[a, b]).unwrap());
    assert_eq!(n, 72);
    data.extend_from_slice(b"RIV1");
    assert_eq!(decode(&data), Ok((vec![a, b], n)));
    assert_eq!(encode(&[]).unwrap(), Vec::<u8>::new());
}
#[test]
fn rejeita_entrada_invalida_sem_criar_animais() {
    let a = sheep(2);
    assert_eq!(encode(&[a, a]), Err(FarmCodecError::Duplicate));
    assert_eq!(encode(&[FarmRecord { cooldown_ticks: 1, ..a }]), Err(FarmCodecError::InvalidRecord));
    assert_eq!(
        encode(&[FarmRecord {
            kind: MobKind::Zombie,
            ..a
        }]),
        Err(FarmCodecError::InvalidRecord)
    );
    assert_eq!(
        encode(&[FarmRecord {
            pos: Vec3::new(f32::INFINITY, 140., 0.),
            ..a
        }]),
        Err(FarmCodecError::InvalidRecord)
    );
    let mut data = encode(&[a]).unwrap();
    let n = data.len();
    data[n - 2] = 4;
    assert_eq!(
        decode(&data[..data.len() - 1]),
        Err(FarmCodecError::Truncated)
    );
    let mut bad = encode(&[a]).unwrap();
    bad[6] = 33;
    assert_eq!(decode(&bad), Err(FarmCodecError::InvalidRecord));
    assert_eq!(decode(b"FAR1\xff\xff"), Err(FarmCodecError::TooMany));
}

#[test]
fn curral_reabre_em_dimensao_inativa_e_save_antigo_fica_igual() {
    use jogo_voxel::{
        dimension::Dimension,
        save::{game_from_bytes, game_to_bytes_dimensions, world_to_bytes, SaveExtras},
        world::World,
    };
    use std::collections::HashMap;
    let mut terra = World::new(13);
    let old = world_to_bytes(&terra);
    assert!(!old.windows(4).any(|w| w == b"FAC1"));
    assert!(game_from_bytes(&old)
        .unwrap()
        .world
        .farm_records()
        .is_empty());
    terra.set_farm_records(&[sheep(91)]).unwrap();
    let linux = world_to_bytes(&terra);
    assert_eq!(
        game_from_bytes(&linux).unwrap().world.farm_records(),
        [sheep(91)]
    );
    assert_eq!(linux, world_to_bytes(&terra));
    let other = World::new_dimension(13, Dimension::Infernal);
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
    let bytes = game_to_bytes_dimensions(13, &other, None, &extras, &[(&terra, &extras)]);
    let read = game_from_bytes(&bytes).unwrap();
    assert_eq!(read.world.dimension, Dimension::Infernal);
    assert!(read.world.farm_records().is_empty());
    assert_eq!(read.others[0].world.farm_records(), [sheep(91)]);
    terra.set_farm_records(&[]).unwrap();
    assert_eq!(
        old,
        world_to_bytes(&terra),
        "curral vazio não altera o save antigo"
    );
}

#[test]
fn far2_aceita_apenas_flag_ovelha_adulta_e_far1_nao_carreia_flag() {
    let adult = FarmRecord { juvenile_ticks:0, ..sheep(19) };
    let shorn = FarmRecord { sheared:true, ..adult };
    let far1=encode(&[adult]).unwrap();
    let mut far2=encode(&[shorn]).unwrap();
    assert_eq!(&far1[..4],b"FAR1");
    assert_eq!(&far2[..4],b"FAR2");
    assert_eq!(far1.len(),far2.len());
    assert_eq!(&far1[7..],&far2[7..]);
    assert_eq!(far1[6] ^ far2[6],0x80);
    assert_eq!(encode(&[FarmRecord { juvenile_ticks:1, ..shorn }]),Err(FarmCodecError::InvalidRecord));
    assert_eq!(encode(&[FarmRecord { kind:MobKind::Cow, ..shorn }]),Err(FarmCodecError::InvalidRecord));
    far2[..4].copy_from_slice(b"FAR1");
    assert_eq!(decode(&far2),Err(FarmCodecError::InvalidRecord));
}

#[test]
fn cores_do_curral_ficam_no_registro_sem_mudar_tamanho_legado() {
    use jogo_voxel::{dye_palette::DyeColor as C, save::{game_from_bytes,world_to_bytes},world::World};
    let a=sheep(2);
    let old=encode(&[a]).unwrap();
    assert_eq!(&old[..4],b"FAR1");
    assert_eq!(old[6],1);
    assert_eq!(decode(&old).unwrap().0[0].wool_color,C::White);
    let mut world=World::new(33);world.set_farm_records(&[a]).unwrap();
    let old_bytes=world_to_bytes(&world);
    assert_eq!(world_to_bytes(&game_from_bytes(&old_bytes).unwrap().world),old_bytes);
    let mut colors=Vec::new();
    for color in C::ALL{
        colors.push(FarmRecord{id:10+color as u64,juvenile_ticks:0,sheared:color!=C::White,wool_color:color,..a});
    }
    let data=encode(&colors).unwrap();
    assert_eq!(&data[..4],b"FAR3");
    assert_eq!(data.len(),6+16*33);
    assert_eq!(decode(&data),Ok((colors.clone(),data.len())));
    world.set_farm_records(&colors).unwrap();
    let new=world_to_bytes(&world);assert_eq!(u32::from_le_bytes(new[4..8].try_into().unwrap()),58);
    let reopened=game_from_bytes(&new).unwrap();assert_eq!(reopened.versao,58);
    assert_eq!(reopened.world.farm_records(),colors);
    assert_eq!(world_to_bytes(&reopened.world),new);
    assert_eq!(encode(&[FarmRecord{kind:MobKind::Cow,wool_color:C::Red,..a}]),Err(FarmCodecError::InvalidRecord));
    let mut invalid=data.clone();invalid[6+33]=2|8;
    assert_eq!(decode(&invalid),Err(FarmCodecError::InvalidRecord));
    println!("SHEEP_COLOR_SAVE_OK colors=16 rows=16 row_bytes=33 legacy=1 reopened=1");
}
