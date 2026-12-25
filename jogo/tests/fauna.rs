use jogo_voxel::{
    biome::Biome,
    block::STONE,
    cat_qa::PlayerUse,
    chunk::{Chunk, ChunkPos},
    dye_palette::DyeColor,
    fauna::*,
    horse::HorseFleet,
    item::*,
    math::{IVec3, Vec3},
    mobs::{update_mobs, Mob, MobKind},
    save::*,
    survival::GameMode,
    world::World,
};
use Tipo::*;
fn piso() -> World {
    let mut w = World::new(19);
    let mut c = Chunk::new(ChunkPos::new(0, 0));
    for x in 0..16 {
        for z in 0..16 {
            c.set(x, 99, z, STONE)
        }
    }
    c.set(3, 104, 3, STONE);
    c.edited = true;
    w.insert_chunk(c);
    w
}
fn pos(x: f32) -> Vec3 {
    Vec3::new(x, 100., 6.5)
}
fn mao(i: &mut Inventory, id: ItemId, n: u8) {
    i.slots[0] = Some(ItemStack::new(&ItemRegistry::new(), id, n))
}
#[test]
fn habitat_e_teto() {
    for t in [Papagaio, Jaguatirica] {
        assert!(habitat(t, Biome::Jungle, false, 15));
        assert!(!habitat(t, Biome::Plains, false, 15));
    }
    assert!(habitat(Morcego, Biome::Plains, true, 1));
    assert!(!habitat(Morcego, Biome::Jungle, true, 15));
    let w = piso();
    let mut a = Fauna::default();
    a.novo(Morcego, Vec3::new(3.5, 103., 3.5), 0);
    a.passo(&w, pos(14.), 0.1, None);
    assert!(a.bichos[0].dorme);
    a.passo(&w, pos(3.5), 0.1, None);
    assert!(!a.bichos[0].dorme);
}
#[test]
fn papagaio_ombro_danca_veneno() {
    let mut a = Fauna::default();
    let mut i = Inventory::new();
    let w = piso();
    let p = pos(8.);
    a.novo(Papagaio, p, 4);
    mao(&mut i, ITEM_SEEDS, 1);
    assert!(a.usar(0, &mut i, 0));
    a.passo(&w, p, 0.1, Some(p));
    assert!(a.bichos[0].danca);
    assert!(a.usar(0, &mut i, 0));
    assert!(a.bichos[0].ombro);
    a.novo(Papagaio, p, 1);
    mao(&mut i, ITEM_COOKIE, 1);
    assert!(a.usar(1, &mut i, 0));
    a.passo(&w, p, 0.1, None);
    assert_eq!(a.bichos.len(), 1);
}
#[test]
fn felinos_e_explosivo() {
    let mut w = piso();
    let mut a = Fauna::default();
    let p = pos(6.5);
    a.novo(Jaguatirica, p, 1);
    let mut i = Inventory::new();
    mao(&mut i, ITEM_COD, 1);
    assert!(a.usar(0, &mut i, 0));
    assert!(a.bichos[0].dono.is_some());
    assert!(a.felino(p, true).is_none());
    assert_eq!(a.felino(p, false), Some(p));
    w.fauna = a;
    let mut mobs = vec![Mob::new(MobKind::Creeper, pos(7.5), 8)];
    for _ in 0..35 {
        let o = update_mobs(&mut mobs, &w, pos(8.5), true, 0., 0.05);
        assert!(o.creeper_ignited.is_empty())
    }
    assert!(mobs[0].pos.x > 7.5);
}
#[test]
fn perola_e_alvo() {
    let mut w = piso();
    assert!(!w.fauna.perola(pos(9.), 1));
    assert!(w.fauna.perola(pos(9.), 0));
    let mut mobs = vec![Mob::new(MobKind::Enderman, pos(8.), 4)];
    let o = update_mobs(&mut mobs, &w, pos(4.), true, 0., 0.05);
    assert_eq!(o.golpes_endermite.len(), 1);
    assert_eq!(o.golpes_endermite[0].0, 0);
    assert_eq!(o.player_damage, 0.);
}
#[test]
fn baus_cruzamento_e_armadilha() {
    let w = piso();
    let mut a = Fauna::default();
    let mut h = HorseFleet::new(19);
    let mut i = Inventory::new();
    let burro = h.adicionar(&w, pos(3.), true).unwrap();
    a.registrar(burro, Raca::Burro);
    let cavalo = h.adicionar(&w, pos(6.), true).unwrap();
    mao(&mut i, ITEM_GOLDEN_CARROT, 2);
    assert!(a.cruzar(&w, &mut h, burro, &mut i));
    assert!(a.cruzar(&w, &mut h, cavalo, &mut i));
    assert_eq!(a.montarias[1].raca, Raca::Mula);
    let r = ItemRegistry::new();
    for m in &mut a.montarias {
        mao(&mut i, ITEM_CHEST, 1);
        assert!(!m.carga(&mut i, &r, false));
        assert!(m.carga(&mut i, &r, true));
        mao(&mut i, ITEM_BREAD, 6);
        m.carga(&mut i, &r, true);
        assert!(i.held().is_none());
        m.carga(&mut i, &r, true);
        assert_eq!(i.held().unwrap().count, 6);
    }
    let id = a.montar(&w, &mut h, pos(13.), Raca::Esqueleto).unwrap();
    assert!(a.disparar(h.records(), pos(1.)).is_none());
    assert_eq!(a.disparar(h.records(), pos(10.)).unwrap().0, id);
    assert!(a.disparar(h.records(), pos(10.)).is_none());
    assert!(h.board(&w, id, pos(11.)));
}
#[test]
fn salvar_dono_coleira_ombro_e_carga() {
    let mut w = piso();
    let mut a = Fauna::default();
    let mut h = HorseFleet::new(19);
    let mut i = Inventory::new();
    let u = PlayerUse {
        player: DONO,
        mode: GameMode::Survival,
        eye: Vec3::new(6.5, 100.4, 8.5),
        direction: Vec3::new(0., 0., -1.),
        reach: 4.,
    };
    assert!(a.gato(&w, IVec3::new(6, 100, 6)));
    for id in [ITEM_SALMON, DyeColor::Blue.dye()] {
        mao(&mut i, id, 1);
        assert!(a.usar_gato(0, &w, &mut i, u, 0))
    }
    assert!(a.usar_gato(0, &w, &mut i, u, 0));
    assert!(a.presente(pos(7.), 1).is_some());
    a.novo(Papagaio, pos(4.), 3);
    mao(&mut i, ITEM_SEEDS, 1);
    a.usar(0, &mut i, 0);
    a.usar(0, &mut i, 0);
    let id = h.adicionar(&w, pos(11.), true).unwrap();
    a.registrar(id, Raca::Burro);
    for id in [ITEM_CHEST, ITEM_BREAD] {
        mao(&mut i, id, 1);
        a.montarias[0].carga(&mut i, &ItemRegistry::new(), true);
    }
    assert!(w.set_horse_records(h.records()));
    w.fauna = a;
    let mut b = world_to_bytes(&w);
    let j = world_from_bytes(&b).unwrap();
    assert_eq!(w.fauna, j.fauna);
    assert_eq!(j.horse_records(), w.horse_records());
    assert!(j.fauna.bichos[0].ombro);
    assert_eq!(j.fauna.gatos[0].coleira, DyeColor::Blue);
    assert_eq!(j.fauna.montarias[0].carga[0].item, ITEM_BREAD);
    b[20] ^= 1;
    assert!(world_from_bytes(&b).is_err());
}
#[test]
fn custo_limitado() {
    let mut a = Fauna::default();
    let w = piso();
    for k in 0..LIMITE {
        assert!(a.novo(Papagaio, pos(4. + (k % 8) as f32), k as u8))
    }
    assert!(!a.novo(Morcego, pos(7.), 1));
    let mut amostras = vec![];
    for _ in 0..7 {
        let agora = std::time::Instant::now();
        for _ in 0..1000 {
            a.passo(&w, std::hint::black_box(pos(7.)), 0.1, None);
        }
        amostras.push(agora.elapsed().as_nanos() / 1000)
    }
    amostras.sort();
    println!("32 aves {} ns/passo", amostras[3]);
}
