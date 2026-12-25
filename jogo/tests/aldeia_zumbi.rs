#![cfg(feature = "qa-aldeia")]
use jogo_voxel::{
    alchemy::EffectKind, aldeia_zumbi::*, block::*, chunk::*, item::*, math::Vec3, mobs::MobKind,
    save::*, village::*, world::World,
};
use std::collections::HashMap;
fn vila() -> (u64, VillagePlan) {
    (1..100000)
        .filter(|&s| aldeia_zumbi(s, (0, 0)))
        .find_map(|s| village_plan(s, (0, 0)).map(|v| (s, v)))
        .unwrap()
}
fn piso() -> World {
    let mut w = World::new(1);
    let mut ch = Chunk::new(ChunkPos::new(0, 0));
    for x in 0..16 {
        for z in 0..16 {
            ch.set(x, 100, z, STONE)
        }
    }
    w.insert_chunk(ch);
    w
}
#[test]
fn determinismo() {
    let (s, v) = vila();
    println!("seed={s}");
    assert_eq!(v.placements, village_plan(s, (0, 0)).unwrap().placements);
    assert!(v.placements.iter().any(|p| p.1 == TEIA));
    assert!(v.placements.iter().all(
        |p| !matches!(p.1, GLASS | TORCH | LANTERN | LANTERN_HANGING) && door_info(p.1).is_none()
    ));
    let n = (0..10000).filter(|&s| aldeia_zumbi(s, (0, 0))).count();
    assert!((120..280).contains(&n));
}
#[test]
fn moradores_e_cura() {
    let (s, v) = vila();
    let mut w = World::new(s);
    for h in &v.houses {
        w.insert_chunk(Chunk::new(ChunkPos::from_world(h.center.x, h.center.z)))
    }
    w.insert_chunk(Chunk::new(ChunkPos::from_world(v.center.x, v.center.z)));
    let mut state = VillageState::default();
    let mut mobs = vec![];
    let mut chests = HashMap::new();
    let r = ItemRegistry::new();
    for _ in 0..2 {
        activate_villages(
            s,
            &w,
            &mut state,
            &mut mobs,
            &mut chests,
            v.houses[0].spawn,
            &r,
        );
    }
    assert_eq!(mobs.len(), v.houses.len());
    assert!(mobs
        .iter()
        .all(|m| m.kind == MobKind::ZombieVillager && m.villager.unwrap().profession.is_some()));
    let m = &mut mobs[0];
    let id = m.id;
    let oficio = m.villager.unwrap().profession;
    let mut i = Inventory::new();
    i.slots[0] = Some(ItemStack::new(&r, ITEM_GOLDEN_APPLE, 1));
    assert!(!curar(m, &mut i));
    m.effects.apply(EffectKind::Weakness, 0, 30.);
    assert!(curar(m, &mut i));
    assert!(i.held().is_none());
    assert_eq!(m.id, id);
    let b = game_to_bytes_extras(
        &w,
        None,
        &SaveExtras {
            furnaces: &HashMap::new(),
            chests: &chests,
            button_timers: &HashMap::new(),
            enchanting: &HashMap::new(),
            anvils: &HashMap::new(),
            tech: None,
            village: Some(VillageSave {
                state: &state,
                mobs: &mobs,
            }),
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        },
    );
    let j = game_from_bytes(&b).unwrap();
    assert_eq!(j.village_state, state);
    assert_eq!(j.village_mobs.len(), mobs.len());
    for m in j.village_mobs {
        if m.id == id {
            assert_eq!(m.kind, MobKind::Villager);
            assert_eq!(m.villager.unwrap().profession, oficio)
        } else {
            assert_eq!(m.kind, MobKind::ZombieVillager)
        }
    }
}
#[test]
fn ambulante() {
    let mut a = Estado::default();
    let w = piso();
    let p = Vec3::new(1.5, 101., 5.5);
    a.ciclo(&w, p, 0.51, false);
    assert_eq!(a.lhamas.len(), 2);
    assert_eq!(a.ciclo(&w, p, 0.1, true), Some(Bebida::Invisibilidade));
    assert!(a.visita.as_ref().unwrap().invisivel);
    assert_eq!(a.ciclo(&w, p, 0.1, false), Some(Bebida::Leite));
    let mut i = Inventory::new();
    let r = ItemRegistry::new();
    i.slots[0] = Some(ItemStack::new(&r, ITEM_EMERALD, 30));
    let v = a.visita.as_mut().unwrap();
    for _ in 0..5 {
        assert!(v.usar(&mut i, &r))
    }
    assert!(!v.usar(&mut i, &r));
    assert_eq!(i.count_plain_item(ITEM_EMERALD), 15);
    a.lhamas[0].domada = true;
    a.ciclo(&w, p, 3., false);
    assert!(a.visita.is_none());
    assert_eq!(a.lhamas.len(), 1)
}
#[test]
fn caravana_e_arquivo() {
    let mut w = piso();
    let mut a = Estado::default();
    let p = Vec3::new(6.5, 101., 6.5);
    a.chegar(p, 1);
    let mut i = Inventory::new();
    let r = ItemRegistry::new();
    for l in &mut a.lhamas {
        for id in [ITEM_WHEAT, ITEM_CHEST, ITEM_RED_CARPET, ITEM_ICE] {
            i.slots[0] = Some(ItemStack::new(&r, id, 1));
            l.usar(&mut i, &r);
        }
        assert!(l.domada && l.cor==Some(jogo_voxel::dye_palette::DyeColor::Red));
        assert_eq!(l.red_carpet_paid,Some(true));
        assert_eq!(l.capacidade(), 3 * l.forca as usize);
        assert_eq!(l.carga.len(), 1);
    }
    a.lider = Some(1);
    let antes = a.lhamas[0].pos;
    a.caravana(&w, Vec3::new(13., 101., 6.5), 0.1);
    assert!(a.lhamas[0].pos.x > antes.x && a.lhamas[1].pos.x > 8.5);
    a.visita.as_mut().unwrap().usos[2] = 2;
    w.aldeia = a;
    let mut b = game_to_bytes(&w, None, &HashMap::new());
    assert_eq!(game_from_bytes(&b).unwrap().world.aldeia, w.aldeia);
    b[13] ^= 1;
    assert!(game_from_bytes(&b).is_err());
}
#[test]
fn custo() {
    use std::{hint::black_box, time::Instant};
    let (s, _) = vila();
    let w = piso();
    let mut a = Estado::default();
    let p = Vec3::new(6.5, 101., 6.5);
    a.chegar(p, 1);
    for l in &mut a.lhamas {
        l.domada = true
    }
    a.lider = Some(0);
    let mut amostras = vec![];
    for _ in 0..9 {
        let t = Instant::now();
        for _ in 0..100000 {
            black_box(a.ciclo(&w, p, 0., false));
            a.caravana(&w, black_box(p), 0.016);
        }
        amostras.push(t.elapsed().as_nanos() / 100000);
    }
    amostras.sort();
    println!("ciclo + duas lhamas paradas {} ns", amostras[4]);
    let t = Instant::now();
    for _ in 0..100 {
        black_box(village_plan(s, (0, 0)));
    }
    println!("plano quente {} us", t.elapsed().as_micros() / 100);
}

#[test]
fn estoque_atomico_e_limites() {
    let r = ItemRegistry::new();
    let mut i = Inventory::new();
    i.slots.fill(Some(ItemStack::new(&r, ITEM_WHEAT, 64)));
    i.slots[0] = Some(ItemStack::new(&r, ITEM_EMERALD, 32));
    let mut a = Estado::default();
    let p = Vec3::new(0., 101., 0.);
    assert!(a.chegar(p, 0));
    let v = a.visita.as_mut().unwrap();
    let antes = i.clone();
    assert!(!v.usar(&mut i, &r));
    assert_eq!(antes, i);
    assert_eq!(v.usos, [0; 4]);
    i.slots[0] = None;
    v.usar(&mut i, &r);
    assert_eq!(v.indice, 1);
    let l = &mut a.lhamas[0];
    l.domada = true;
    l.bau = true;
    for _ in 0..l.capacidade() {
        i.slots[0] = Some(ItemStack::new(&r, ITEM_WHEAT, 64));
        l.usar(&mut i, &r);
        assert!(i.held().is_none());
    }
    i.slots[0] = Some(ItemStack::new(&r, ITEM_ICE, 1));
    l.usar(&mut i, &r);
    assert_eq!(i.held().unwrap().item, ITEM_ICE);
    i.slots[0] = None;
    l.usar(&mut i, &r);
    assert_eq!(i.held().unwrap().count, 64);
    assert_eq!(l.carga.len() + 1, l.capacidade());
}
#[test]
fn teia_no_atlas() {
    use jogo_voxel::texture::*;
    assert!(atlas_layers() + 256 <= 2048);
    let b = generate_atlas();
    let n = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let t = &b[tile() as usize * n..(tile() as usize + 1) * n];
    assert!(t.chunks_exact(4).any(|p| p[3] == 0));
    assert!(t.chunks_exact(4).any(|p| p[3] > 0));
    assert!(jogo_voxel::note_block::below(TEIA).is_some());
    println!("{} camadas", atlas_layers());
}

#[test]
fn legacy_wool_decorations_preserve_old_alz1_without_car1(){
    let mut w=World::new(993);
    let mut l=Lhama::nova(Vec3::new(6.5,101.,6.5),2);
    l.domada=true;l.cor=Some(jogo_voxel::dye_palette::DyeColor::Blue);
    assert!(l.red_carpet_paid.is_none());
    w.aldeia.lhamas.push(l);
    let bytes=game_to_bytes(&w,None,&HashMap::new());
    assert!(!bytes.windows(4).any(|m|m==b"CAR1"));
    let decoded=game_from_bytes(&bytes).unwrap();
    assert_eq!(decoded.world.aldeia,w.aldeia);
    assert_eq!(game_to_bytes(&decoded.world,None,&HashMap::new()),bytes);
    println!("ALDEIA_CARPET_LEGACY_OK no_trailer=1 exact_roundtrip=1 wool_preserved=1");
}

#[test]
fn g39_typed_alz1_legacy_bytes_and_native_loot_dispatch(){
    use jogo_voxel::mobs::{Mob,MobKind};
    let world=World::new(993);let state=VillageState::default();
    let pos=Vec3::new(8.5,150.,8.5);let at=pos.block_pos();let reg=ItemRegistry::new();
    let mut old=Mob::new(MobKind::Villager,pos,44);
    old.villager=Some(VillagerData::new(Some(Profession::Farmer),at,at,at,at));
    old.home_center=Some(at);old.kind=MobKind::Zombie; // exact pre-G39 legacy representation
    let mut typed=old.clone();infectar(&mut typed);
    let encode=|m:&Mob|game_to_bytes_extras(&world,None,&SaveExtras{
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,
        village:Some(VillageSave{state:&state,mobs:std::slice::from_ref(m)}),endgame:None,
        structures:None,brewing:None,wither:None,beacons:None,
    });
    let prior=encode(&old);let new=encode(&typed);
    assert_eq!(prior,new); // never reinterpret bytes as a different on-disk type
    assert_eq!(save_version_of(&new),Some(u32::from_le_bytes(*b"ALZ1")));
    let decoded=game_from_bytes(&prior).unwrap();let m=&decoded.village_mobs[0];
    assert_eq!(m.kind,MobKind::ZombieVillager);
    assert_eq!(m.id,old.id);assert_eq!(m.villager.unwrap().profession,old.villager.unwrap().profession);
    assert_eq!(encode(m),prior);
    // A genuine ordinary Zombie and an untagged native igloo resident
    // remain outside the QA tag. Their existing cure path is unchanged.
    let mut z=Mob::new(MobKind::Zombie,pos,45);let mut igloo=Mob::new(MobKind::ZombieVillager,pos,46);
    assert!(!infectado(&z));assert!(!infectado(&igloo));
    igloo.effects.apply(EffectKind::Weakness,0,90.);
    assert!(igloo.try_start_cure(ITEM_GOLDEN_APPLE));
    assert!(igloo.cure_timer>0.);
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let temp=Temp(std::env::temp_dir().join(format!("tc-g39-native-zv-loot-{}",std::process::id())));
    let dir=temp.0.join("data/minecraft/loot_table/entities");
    std::fs::create_dir_all(&dir).unwrap();
    // Synthetic discriminator tables, NOT original drop content.
    std::fs::write(dir.join("zombie.json"),r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:potato"}]}]}"#).unwrap();
    std::fs::write(dir.join("zombie_villager.json"),r#"{"pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:apple"}]}]}"#).unwrap();
    let catalog=jogo_voxel::vanilla_data::load_from_path(&temp.0).unwrap();
    assert_eq!(z.death_loot_with(Some(&catalog),&reg,true).0,vec![ItemStack::new(&reg,ITEM_POTATO,1)]);
    assert_eq!(typed.death_loot_with(Some(&catalog),&reg,true).0,vec![ItemStack::new(&reg,ITEM_APPLE,1)]);
    assert_eq!(igloo.death_loot_with(Some(&catalog),&reg,true).0,vec![ItemStack::new(&reg,ITEM_APPLE,1)]);
    println!("G39_TYPED_ALZ1_OK exact_legacy=1 canonical_roundtrip=1 id_preserved=1 loot_dispatch=3 untagged_native_timer=1");
}

#[test]
fn g41_trader_invalid_quote_fails_closed(){
    let mut a=Estado::default();assert!(a.chegar(Vec3::new(8.5,101.,8.5),993));
    let v=a.visita.as_mut().unwrap();let mut i=Inventory::new();let r=ItemRegistry::new();
    v.indice=255;
    assert_eq!(v.estado_compra(&i,&r),CompraEstado::Indisponivel);
    assert!(!v.usar(&mut i,&r));assert_eq!(v.indice,255);
    i.slots[0]=Some(ItemStack::new(&r,ITEM_EMERALD,64));let before=i.clone();
    assert_eq!(v.estado_compra(&i,&r),CompraEstado::Indisponivel);
    assert!(!v.usar(&mut i,&r));assert_eq!(i,before);assert_eq!(v.usos,[0;4]);
    v.indice=0;v.invisivel=true;
    assert_eq!(v.estado_compra(&i,&r),CompraEstado::Indisponivel);
    assert!(!v.usar(&mut i,&r));assert_eq!(i,before);assert_eq!(v.usos,[0;4]);
    println!("G41_TRADER_REFUSAL_OK invalid_index_empty=1 invalid_index_paid=1 invisible=1 unchanged=1");
}
