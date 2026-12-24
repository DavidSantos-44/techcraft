use jogo_voxel::{
    block::{AIR, CAMPFIRE_LIT, STONE, WATER},
    campfire::{CampfireRecord, FoodSlot},
    chunk::ChunkPos,
    cod::{submerged, CodFleet},
    dimension::Dimension,
    horse::HorseRecord,
    item::*,
    math::{IVec3, Vec3},
    save::{
        game_from_bytes, game_to_bytes, save_version_of, world_to_bytes, PlayerSave,
        SAVE_VERSION_COD,
    },
    survival::SurvivalState,
    world::World,
};
const CELL: IVec3 = IVec3::new(8, 80, 8);
const EYE: Vec3 = Vec3::new(8.5, 80.4, 11.5);
const DIR: Vec3 = Vec3::new(0., 0., -1.);
fn inv(r: &ItemRegistry, id: ItemId) -> Inventory {
    let mut i = Inventory::new();
    i.slots[0] = Some(ItemStack::new(r, id, 1));
    i
}
fn tank() -> World {
    let mut w = World::new(9);
    for x in 6..=10 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, 80, z), WATER);
        }
    }
    w
}
#[test]
fn mira_bloqueada_e_balde_troca_exatamente_um_slot() {
    let mut w = tank();
    let reg = ItemRegistry::new();
    let mut f = CodFleet::default();
    let mut i = inv(&reg, ITEM_COD_BUCKET);
    i.slots[1] = Some(ItemStack::new(&reg, ITEM_STONE, 64));
    assert_eq!(
        f.release_selected(&mut w, &mut i, &reg, CELL)
            .unwrap()
            .changed,
        None
    );
    assert_eq!(i.held().unwrap().item, ITEM_BUCKET);
    assert!(f.release_selected(&mut w, &mut i, &reg, CELL).is_none());
    i.slots[0] = Some(ItemStack::new(&reg, ITEM_WATER_BUCKET, 1));
    let wall = IVec3::new(8, 80, 10);
    w.set_block_quiet(wall, STONE);
    assert!(f.capture_selected(&w, &mut i, &reg, EYE, DIR).is_none());
    assert_eq!(i.held().unwrap().item, ITEM_WATER_BUCKET);
    w.set_block_quiet(wall, WATER);
    assert!(f.capture_selected(&w, &mut i, &reg, EYE, DIR).is_some());
    assert_eq!(i.held().unwrap().item, ITEM_COD_BUCKET);
    assert_eq!(i.slots[1].unwrap().count, 64);
    assert_eq!(f.records().count(), 0);
    assert!(f.capture_selected(&w, &mut i, &reg, EYE, DIR).is_none());
}

#[test]
fn soltar_em_ar_cria_fonte_e_destino_invalido_nao_muda_nada() {
    let mut w = tank();
    let reg = ItemRegistry::new();
    let mut f = CodFleet::default();
    let mut i = inv(&reg, ITEM_COD_BUCKET);
    let pos = IVec3::new(12, 80, 8);
    w.set_block_quiet(IVec3::new(12, 79, 8), STONE);
    w.set_block_quiet(pos, STONE);
    assert!(f.release_selected(&mut w, &mut i, &reg, pos).is_none());
    assert!(f
        .release_selected(&mut w, &mut i, &reg, IVec3::new(99, 80, 8))
        .is_none());
    let mut nether = World::new_dimension(9, Dimension::Infernal);
    nether.set_block_quiet(IVec3::new(12, 79, 8), STONE);
    let mut nf=CodFleet::default();
    nether.set_block_quiet(pos,AIR);
    nether.set_block_quiet(pos+IVec3::new(0,0,1),AIR);
    let evap=nf.release_selected(&mut nether,&mut i,&reg,pos).unwrap();
    assert!(evap.evaporated);assert_eq!(evap.changed,None);
    assert_eq!(nether.get_block(pos), AIR);
    assert_eq!(i.held().unwrap().item, ITEM_BUCKET);
    i.slots[0]=Some(ItemStack::new(&reg,ITEM_WATER_BUCKET,1));
    assert!(nf.capture_selected(&nether,&mut i,&reg,Vec3::new(12.5,80.4,9.5),DIR).is_some());
    assert_eq!(nf.records().count(),0);
    assert_eq!(i.held().unwrap().item,ITEM_COD_BUCKET);
    w.set_block_quiet(pos, AIR);
    assert_eq!(
        f.release_selected(&mut w, &mut i, &reg, pos)
            .unwrap()
            .changed,
        Some(pos)
    );
    assert_eq!(w.get_block(pos), WATER);
    assert_eq!(f.records().count(), 1);
}

#[test]
fn nadador_respeita_superficie_paredes_e_sufoca_quando_molhado_acaba() {
    let mut w = tank();
    let mut f = CodFleet::default();
    let reg = ItemRegistry::new();
    let mut i = inv(&reg, ITEM_COD_BUCKET);
    f.release_selected(&mut w, &mut i, &reg, CELL).unwrap();
    let near = Vec3::new(8.5, 80.3, 8.5);
    let before = f.records().next().unwrap().pos;
    for _ in 0..900 {
        assert!(f.tick(&w, near, 0.1).is_empty());
        let p = f.records().next().unwrap().pos;
        assert!(submerged(&w, p) && p.y + 0.24 < 80.8751);
    }
    assert_ne!(f.records().next().unwrap().pos, before);
    for x in 6..=10 {
        for z in 6..=10 {
            w.set_block_quiet(IVec3::new(x, 80, z), AIR);
        }
    }
    let mut count = 0;
    for _ in 0..90 {
        count += f.tick(&w, near, 0.1).len();
    }
    assert_eq!(count, 1);
    assert_eq!(f.records().count(), 0);
}

#[test]
fn save_cod1_preserva_hor1_cfi1_off1_far2_e_retorna_um_peixe() {
    let reg = ItemRegistry::new();
    let mut w = tank();
    let mut f = CodFleet::default();
    assert!(!world_to_bytes(&w).windows(4).any(|x| x == b"COD1"));
    let mut i = inv(&reg, ITEM_COD_BUCKET);
    f.release_selected(&mut w, &mut i, &reg, CELL).unwrap();
    assert!(w.set_cod_records(&f.archive()));
    let p = IVec3::new(9, 81, 12);
    w.set_block_quiet(p, CAMPFIRE_LIT);
    let mut slots = [None; 4];
    slots[0] = Some(FoodSlot {
        input: ItemStack::new(&reg, ITEM_COD, 1),
        recipe: jogo_voxel::campfire::own_recipe(ITEM_COD).unwrap(),
        elapsed: 1,
    });
    assert!(w.set_campfire_records(&[CampfireRecord { pos: p, slots }], &reg));
    assert!(w.set_horse_records(&[HorseRecord {
        id: 7,
        pos: EYE,
        yaw: 0.,
        temper: 0,
        tamed: true,
        saddled: true,
        health: 20., armor: None
    }]));
    let sheep = jogo_voxel::farm_save::FarmRecord {
        id: 51,
        kind: jogo_voxel::mobs::MobKind::Sheep,
        pos: Vec3::new(9.5, 81., 10.5), yaw: 0., health: 8.,
        juvenile_ticks: 0, cooldown_ticks: 0, egg_seconds_left: None, sheared: true,
        wool_color: jogo_voxel::dye_palette::DyeColor::White,
        extra: None,
    };
    w.set_farm_records(&[sheep]).unwrap();
    let mut player = SurvivalState::new();
    let mut shears = ItemStack::new(&reg, ITEM_SHEARS, 1);
    shears.durability = Some(237);
    player.inventory.slots[0] = Some(shears);
    let shield = ItemStack::new(&reg, ITEM_SHIELD, 1);
    player.set_offhand(Some(shield), &reg).unwrap();
    let player = PlayerSave::new(EYE, 0., 0., EYE, player);
    let bytes = game_to_bytes(&w, Some(&player), &Default::default());
    assert_eq!(save_version_of(&bytes), Some(SAVE_VERSION_COD));
    let recovered = game_from_bytes(&bytes).unwrap();
    assert_eq!(recovered.world.cod_records(), w.cod_records());
    assert_eq!(recovered.world.horse_records(), w.horse_records());
    assert_eq!(recovered.world.campfire_records(), w.campfire_records());
    assert_eq!(recovered.world.farm_records(), vec![sheep]);
    assert!(bytes.windows(4).any(|x| x == b"FAR2"));
    let again = game_to_bytes(&recovered.world, recovered.player.as_ref(), &recovered.furnaces);
    assert_eq!(again,bytes);
    let state = recovered.player.unwrap().survival;
    assert_eq!(state.offhand(), Some(shield));
    assert_eq!(state.inventory.held(), Some(shears));
    let mut restored = CodFleet::default();
    assert!(restored.restore(recovered.world.cod_records()));
    let mut i = inv(&reg, ITEM_WATER_BUCKET);
    assert!(restored
        .capture_selected(&recovered.world, &mut i, &reg, EYE, DIR)
        .is_some());
    assert!(restored.archive().is_empty());
    assert!(restored
        .capture_selected(&recovered.world, &mut i, &reg, EYE, DIR)
        .is_none());
}

#[test]
fn id_natural_removido_nao_pode_voltar_na_recarga() {
    let reg = ItemRegistry::new();
    let mut f = CodFleet::default();
    let (mut w, c) = (-96..96)
        .flat_map(|z| (-96..96).map(move |x| ChunkPos::new(x * 3, z * 3)))
        .filter(|&c| jogo_voxel::cod::spawn_site(7, c).is_some())
        .find_map(|c| {
            f = CodFleet::default();
            let mut w = World::new(7);
            w.insert_chunk(jogo_voxel::generation::generate_chunk(7, c));
            (f.spawn_chunk(&w, c) >= 3).then_some((w, c))
        })
        .expect("escola em oceano moderado");
    let initial = f.records().count();
    assert!((3..=6).contains(&initial));
    let p = f.records().next().unwrap().pos;
    let mut i = inv(&reg, ITEM_WATER_BUCKET);
    let caught = f
        .capture_selected(&w, &mut i, &reg, p + Vec3::new(0., 0.12, 0.42), DIR)
        .unwrap();
    assert_eq!(f.archive().len(), 1);
    assert!(f.archive().iter().any(|r| r.id == caught && r.health == 0));
    assert!(w.set_cod_records(&f.archive()));
    let recovered = game_from_bytes(&world_to_bytes(&w)).unwrap();
    let mut anew = CodFleet::default();
    assert!(anew.restore(recovered.world.cod_records()));
    assert_eq!(anew.spawn_chunk(&w, c), initial - 1);
    anew.unload_chunk(c);
    assert_eq!(anew.spawn_chunk(&w, c), initial - 1);
    assert!(!anew.records().any(|r| r.id == caught));
}

#[test]
fn fish_identity_two_reopens_and_creative_repeats(){
    use jogo_voxel::{cod::{CodRecord,BucketFishHealth},survival::GameMode,save::SAVE_VERSION_FISH_BUCKET};
    let reg=ItemRegistry::new();
    let mut w=tank();
    let mut f=CodFleet::default();
    let name=ItemName::new("Nemo").unwrap();
    let fish=CodRecord{species:jogo_voxel::cod::FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:1,pos:Vec3::new(8.5,80.3,8.5),yaw:0.,health:1,name:Some(name)};
    assert!(f.restore(&[fish]));
    let mut player=SurvivalState::new();
    player.inventory=inv(&reg,ITEM_WATER_BUCKET);
    assert!(f.capture_selected(&w,&mut player.inventory,&reg,EYE,DIR).is_some());
    let bucket=player.inventory.held().unwrap();
    assert_eq!(bucket.name,Some(name));
    assert_eq!(bucket.fish_bucket_health,BucketFishHealth::new(1));
    assert!(w.set_cod_records(&f.archive()));
    let p=PlayerSave::new(EYE,0.,0.,EYE,player);
    let bytes=game_to_bytes(&w,Some(&p),&Default::default());
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_FISH_BUCKET));
    let mut recovered=game_from_bytes(&bytes).unwrap();
    assert_eq!(bytes,game_to_bytes(&recovered.world,recovered.player.as_ref(),&recovered.furnaces));
    // Exercise real resident cells in the reopened dimension.
    for x in 6..=10 {for z in 6..=10 {recovered.world.set_block_quiet(IVec3::new(x,80,z),WATER);}}
    let mut state=recovered.player.take().unwrap().survival;
    assert_eq!(state.inventory.held(),Some(bucket));
    assert!(f.restore(recovered.world.cod_records()));
    assert!(f.release_selected(&mut recovered.world,&mut state.inventory,&reg,CELL).is_some());
    assert_eq!(state.inventory.held().unwrap().item,ITEM_BUCKET);
    assert_eq!(f.records().next().unwrap().health,1);
    assert_eq!(f.records().next().unwrap().name,Some(name));
    assert!(recovered.world.set_cod_records(&f.archive()));
    let p=PlayerSave::new(EYE,0.,0.,EYE,state);
    let bytes2=game_to_bytes(&recovered.world,Some(&p),&Default::default());
    assert_eq!(save_version_of(&bytes2),Some(SAVE_VERSION_FISH_BUCKET));
    let recovered2=game_from_bytes(&bytes2).unwrap();
    assert_eq!(bytes2,game_to_bytes(&recovered2.world,recovered2.player.as_ref(),&recovered2.furnaces));
    assert_eq!(recovered2.world.cod_records()[0].name,Some(name));
    assert!(f.restore(recovered2.world.cod_records()));
    let water=ItemStack::new(&reg,ITEM_WATER_BUCKET,1);
    let stone=ItemStack::new(&reg,ITEM_STONE,64);
    let mut creative=inv(&reg,ITEM_WATER_BUCKET);
    for _ in 0..2 {
        assert!(f.restore(&[fish]));
        assert!(f.capture_selected_mode(&w,&mut creative,&reg,EYE,DIR,GameMode::Creative).unwrap().overflow.is_none());
    }
    assert_eq!(creative.held(),Some(water));
    assert_eq!(creative.slots.iter().filter(|x|**x==Some(bucket)).count(),2);
    creative.slots[1..].fill(Some(stone));
    assert!(f.restore(&[fish]));
    let overflow=f.capture_selected_mode(&w,&mut creative,&reg,EYE,DIR,GameMode::Creative).unwrap().overflow;
    assert_eq!(overflow,Some(bucket));assert_eq!(creative.held(),Some(water));
    creative.slots[0]=overflow;
    assert!(f.release_selected_mode(&mut w,&mut creative,&reg,CELL,GameMode::Creative).is_some());
    assert_eq!(creative.held(),Some(bucket));
    assert_eq!(f.records().next().unwrap().health,1);
    assert_eq!(f.records().next().unwrap().name,Some(name));
    println!("FISH_IDENTITY_OK survival=1 creative_duplicate=2 overflow=1 release=1 reopens=2");
}

#[test]
fn fish_codec_refuses_wrong_marker_and_stripped_outer(){
    use jogo_voxel::cod::{BucketFishHealth,CodRecord};
    let reg=ItemRegistry::new();
    let mut w=tank();
    assert!(w.set_cod_records(&[CodRecord{species:jogo_voxel::cod::FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:9,pos:Vec3::new(8.5,80.3,8.5),yaw:0.,health:2,name:ItemName::new("Rio")}]));
    let mut s=SurvivalState::new();
    let legacy=game_to_bytes(&tank(),Some(&PlayerSave::new(EYE,0.,0.,EYE,s.clone())),&Default::default());
    assert_eq!(legacy,game_to_bytes(&game_from_bytes(&legacy).unwrap().world,game_from_bytes(&legacy).unwrap().player.as_ref(),&Default::default()));
    let mut bucket=ItemStack::new(&reg,ITEM_COD_BUCKET,1);
    bucket.fish_bucket_health=BucketFishHealth::new(2);s.inventory.slots[0]=Some(bucket);
    let bytes=game_to_bytes(&w,Some(&PlayerSave::new(EYE,0.,0.,EYE,s)),&Default::default());
    let footer=bytes.len()-16;
    let n=u32::from_le_bytes(bytes[footer..footer+4].try_into().unwrap())as usize;
    let start=footer-n;assert_eq!(&bytes[start..start+4],b"FSH1");
    let repair=|v:&mut Vec<u8>|{let tail=v.len()-4;let crc=jogo_voxel::texpack::crc32(&v[..tail]);v[tail..].copy_from_slice(&crc.to_le_bytes());};
    for index in [start,start+4,start+8,start+16,start+17,footer+4,footer+8] {
        let mut mutated=bytes.clone();mutated[index]^=0x80;repair(&mut mutated);
        assert!(game_from_bytes(&mutated).is_err(),"corrupted byte {index}");
    }
    let mut naked=bytes[..start].to_vec();
    naked[4..8].copy_from_slice(&bytes[footer+4..footer+8]);
    naked.extend_from_slice(&[0;4]);repair(&mut naked);
    assert!(game_from_bytes(&naked).is_err());
    let pattern=[ITEM_COD_BUCKET.0 as u8,(ITEM_COD_BUCKET.0>>8)as u8,1,2,0xf1];
    let slot=bytes.windows(pattern.len()).position(|b|b==pattern).unwrap();
    for (offset,b) in [(2,0),(3,0),(3,4),(4,0xf0),(5,0x80),(9,1)]{
        let mut mutated=bytes.clone();mutated[slot+offset]=b;repair(&mut mutated);
        assert!(game_from_bytes(&mutated).is_err(),"bad slot {offset}");
    }
    println!("FISH_CODEC_OK corrupt_outer=7 corrupt_slot=6 naked=1 legacy=1");
}

#[test]
fn fish_payload_across_dimensions_storage_and_drop(){
    use std::collections::HashMap;
    use jogo_voxel::{save::{SaveExtras,game_to_bytes_dimensions_weather_ecossistema,SAVE_VERSION_FISH_BUCKET},weather::Weather,cod::{BucketFishHealth,CodRecord},drops::DroppedItem,storage::ChestState};
    let reg=ItemRegistry::new();
    let mut w=tank();
    let mut e=World::new_dimension(9,Dimension::Final);
    let (name_a,name_b)=(ItemName::new("Um"),ItemName::new("Dois"));
    let named=|name|CodRecord{species:jogo_voxel::cod::FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:7,pos:EYE,yaw:0.,health:1,name};
    assert!(w.set_cod_records(&[named(name_a)]));assert!(e.set_cod_records(&[named(name_b)]));
    let mut bucket=ItemStack::new(&reg,ITEM_COD_BUCKET,1);bucket.name=name_b;bucket.fish_bucket_health=BucketFishHealth::new(2);
    let pos=IVec3::new(10,81,10);e.set_block_quiet(pos,jogo_voxel::block::CHEST);
    let mut chest=ChestState::new();chest.slots[3]=Some(bucket);
    let es=HashMap::from([(pos,chest)]);
    let d=DroppedItem::new(bucket,EYE,Vec3::ZERO);assert!(e.set_drop_records(&[d],&reg).is_ok());
    let mut player=SurvivalState::new();player.set_offhand(Some(bucket),&reg).unwrap();
    let p=PlayerSave::new(EYE,0.,0.,EYE,player);
    let extras=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let ee=SaveExtras{furnaces:extras.furnaces,chests:&es,button_timers:extras.button_timers,enchanting:extras.enchanting,anvils:extras.anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=game_to_bytes_dimensions_weather_ecossistema(9,&w,Some(&p),&extras,&[(&e,&ee)],&Weather::new(9),None);
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_FISH_BUCKET));
    let back=game_from_bytes(&bytes).unwrap();
    assert_eq!(back.world.cod_records()[0].name,name_a);
    assert_eq!(back.player.unwrap().survival.offhand(),Some(bucket));
    let ee=back.others.iter().find(|d|d.dimension==Dimension::Final).unwrap();
    assert_eq!(ee.world.cod_records()[0].name,name_b);
    assert_eq!(ee.world.drop_records()[0].stack,bucket);
    assert_eq!(ee.chests[&pos].slots[3],Some(bucket));
    println!("FISH_STORAGE_OK named_dimension=2 chest=1 drop=1 offhand=1");
}

#[test]
fn salmon_and_cod_same_fleet_distinct_buckets_v96_two_reopens(){
    use jogo_voxel::{cod::{CodRecord,FishSpecies,BucketFishHealth},survival::GameMode,save::{SAVE_VERSION_FISH_BUCKET,SAVE_VERSION_FISH_SPECIES}};
    let reg=ItemRegistry::new();assert_eq!(reg.max_stack(ITEM_SALMON_BUCKET),1);
    let mut w=tank();let mut f=CodFleet::default();
    let cod=CodRecord{species:FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:1,pos:Vec3::new(8.5,80.3,8.5),yaw:0.,health:2,name:ItemName::new("Nemo")};
    let salmon=CodRecord{species:FishSpecies::Salmon,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:2,pos:Vec3::new(10.5,80.3,8.5),yaw:0.,health:1,name:ItemName::new("Rio")};
    assert!(w.set_cod_records(&[cod,salmon]));
    let start=world_to_bytes(&w);assert_eq!(save_version_of(&start),Some(SAVE_VERSION_FISH_SPECIES));
    let loaded=game_from_bytes(&start).unwrap();assert_eq!(loaded.world.cod_records(),&[cod,salmon]);
    assert_eq!(start,world_to_bytes(&loaded.world));
    // A salmon record is explicit even with no bucket, so a stripped
    // V96 cannot silently reinterpret it as a cod record.
    let strip=|bytes:&[u8]|{let footer=bytes.len()-16;let n=u32::from_le_bytes(bytes[footer..footer+4].try_into().unwrap())as usize;
        let mut naked=bytes[..footer-n].to_vec();naked[4..8].copy_from_slice(&bytes[footer+4..footer+8]);
        let crc=jogo_voxel::texpack::crc32(&naked);naked.extend_from_slice(&crc.to_le_bytes());naked};
    assert!(game_from_bytes(&strip(&start)).is_err());
    let footer=start.len()-16;let n=u32::from_le_bytes(start[footer..footer+4].try_into().unwrap())as usize;let p=footer-n;
    for i in [p,p+4,p+8,p+12,p+16,p+17,p+21]{
        let mut bad=start.clone();bad[i]^=0x80;let end=bad.len()-4;let crc=jogo_voxel::texpack::crc32(&bad[..end]);
        bad[end..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&bad).is_err(),"bad V96 byte {i}");
    }
    assert!(f.restore(loaded.world.cod_records()));
    let eye=salmon.pos+Vec3::new(0.,0.1,2.);
    let mut state=SurvivalState::new();state.inventory=inv(&reg,ITEM_WATER_BUCKET);
    let caught=f.capture_selected_mode(&w,&mut state.inventory,&reg,eye,DIR,GameMode::Survival).unwrap();
    assert_eq!(caught.item,ITEM_SALMON_BUCKET);assert_eq!(f.records().next(),Some(&cod));
    let sb=state.inventory.held().unwrap();assert_eq!(sb.name,salmon.name);assert_eq!(sb.fish_bucket_health,BucketFishHealth::new(1));
    assert!(w.set_cod_records(&f.archive()));
    let p=PlayerSave::new(EYE,0.,0.,EYE,state);
    let b=game_to_bytes(&w,Some(&p),&Default::default());
    let mut back=game_from_bytes(&b).unwrap();assert_eq!(save_version_of(&b),Some(SAVE_VERSION_FISH_SPECIES));
    assert_eq!(b,game_to_bytes(&back.world,back.player.as_ref(),&back.furnaces));
    let mut state=back.player.take().unwrap().survival;assert_eq!(state.inventory.held(),Some(sb));
    assert!(f.restore(back.world.cod_records()));
    f.release_selected(&mut w,&mut state.inventory,&reg,salmon.pos.block_pos()).unwrap();
    assert_eq!(state.inventory.held().unwrap().item,ITEM_BUCKET);
    assert!(f.records().any(|r|r.species==FishSpecies::Salmon&&r.health==1&&r.name==salmon.name));
    assert!(f.records().any(|r|r==&cod));
    // Creative keeps source and captures the actual species, not a cod.
    state.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_WATER_BUCKET,1));
    assert_eq!(f.capture_selected_mode(&w,&mut state.inventory,&reg,eye,DIR,GameMode::Creative).unwrap().item,ITEM_SALMON_BUCKET);
    assert_eq!(f.capture_selected_mode(&w,&mut state.inventory,&reg,EYE,DIR,GameMode::Creative).unwrap().item,ITEM_COD_BUCKET);
    assert_eq!(state.inventory.held().unwrap().item,ITEM_WATER_BUCKET);
    assert!(state.inventory.slots.iter().flatten().any(|s|s.item==ITEM_COD_BUCKET&&s.name==cod.name&&s.fish_bucket_health==BucketFishHealth::new(2)));
    assert!(state.inventory.slots.iter().flatten().any(|s|*s==sb));
    assert!(w.set_cod_records(&f.archive()));
    let p=PlayerSave::new(EYE,0.,0.,EYE,state);
    let b=game_to_bytes(&w,Some(&p),&Default::default());
    let mut back=game_from_bytes(&b).unwrap();assert_eq!(save_version_of(&b),Some(SAVE_VERSION_FISH_SPECIES));
    assert_eq!(b,game_to_bytes(&back.world,back.player.as_ref(),&back.furnaces));
    let mut state=back.player.take().unwrap().survival;
    state.inventory.selected=state.inventory.slots.iter().position(|s|*s==Some(sb)).unwrap();
    let id=f.release_selected_mode(&mut w,&mut state.inventory,&reg,salmon.pos.block_pos(),GameMode::Creative).unwrap().id;
    assert_eq!(state.inventory.held(),Some(sb));assert_eq!(f.hurt(id,1).unwrap().species.loot(),ITEM_SALMON);
    // Cod-only legacy V94 remains the exact same outer format.
    assert!(w.set_cod_records(&[cod]));
    let cod_only=world_to_bytes(&w);assert_eq!(save_version_of(&cod_only),Some(SAVE_VERSION_FISH_BUCKET));
    assert_eq!(cod_only,world_to_bytes(&game_from_bytes(&cod_only).unwrap().world));
    println!("FISH_SPECIES_V96_OK species=2 survival=1 creative=2 loot=1 reopens=3 stripped=1 corrupt=7 legacy94=1");
}

#[test]
fn salmon_plain_bucket_v96_storage_and_legacy_refusal(){
    use std::collections::HashMap;
    use jogo_voxel::{save::{SaveExtras,game_to_bytes_dimensions_weather_ecossistema,SAVE_VERSION_FISH_SPECIES},weather::Weather,cod::{CodRecord,FishSpecies,BucketFishHealth},drops::DroppedItem,storage::ChestState};
    let reg=ItemRegistry::new();let mut w=tank();let mut e=World::new_dimension(9,Dimension::Final);
    let cod=CodRecord{species:FishSpecies::Cod,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:7,pos:EYE,yaw:0.,health:2,name:None};
    let salmon=CodRecord{species:FishSpecies::Salmon,puff:jogo_voxel::pufferfish::PuffState::Small,tropical:None,id:7,pos:EYE,yaw:0.,health:1,name:None};
    assert!(w.set_cod_records(&[cod]));assert!(e.set_cod_records(&[salmon]));
    let plain=ItemStack::new(&reg,ITEM_SALMON_BUCKET,1);
    let mut wounded=plain;wounded.fish_bucket_health=BucketFishHealth::new(1);wounded.name=ItemName::new("Rio");
    let pos=IVec3::new(10,81,10);e.set_block_quiet(pos,jogo_voxel::block::CHEST);
    let mut chest=ChestState::new();chest.slots[3]=Some(wounded);let es=HashMap::from([(pos,chest)]);
    assert!(e.set_drop_records(&[DroppedItem::new(plain,EYE,Vec3::ZERO)],&reg).is_ok());
    let mut player=SurvivalState::new();player.set_offhand(Some(plain),&reg).unwrap();let p=PlayerSave::new(EYE,0.,0.,EYE,player);
    let x=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let y=SaveExtras{furnaces:x.furnaces,chests:&es,button_timers:x.button_timers,enchanting:x.enchanting,anvils:x.anvils,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=game_to_bytes_dimensions_weather_ecossistema(9,&w,Some(&p),&x,&[(&e,&y)],&Weather::new(9),None);
    let b=game_from_bytes(&bytes).unwrap();assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_FISH_SPECIES));
    assert_eq!(b.world.cod_records(),&[cod]);assert_eq!(b.player.unwrap().survival.offhand(),Some(plain));
    let dim=b.others.iter().find(|d|d.dimension==Dimension::Final).unwrap();assert_eq!(dim.world.cod_records(),&[salmon]);
    assert_eq!(dim.chests[&pos].slots[3],Some(wounded));assert_eq!(dim.world.drop_records()[0].stack,plain);
    // Even a plain catalog bucket requires V96, without entity/health.
    let mut s=SurvivalState::new();s.inventory.slots[0]=Some(plain);let player=PlayerSave::new(EYE,0.,0.,EYE,s);
    let bytes=game_to_bytes(&tank(),Some(&player),&Default::default());
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_FISH_SPECIES));
    let foot=bytes.len()-16;let n=u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
    let mut naked=bytes[..foot-n].to_vec();naked[4..8].copy_from_slice(&bytes[foot+4..foot+8]);
    let crc=jogo_voxel::texpack::crc32(&naked);naked.extend_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&naked).is_err());
    println!("FISH_SALMON_STORAGE_OK same_id_dims=2 chest=1 drop=1 offhand=1 plain_marker=1");
}
