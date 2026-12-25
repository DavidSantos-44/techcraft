use jogo_voxel::{
    compass::*,
    crafting::*,
    dimension::Dimension::*,
    item::*,
    math::{IVec3, Vec3},
    save::*,
    survival::SurvivalState,
    village::*,
    world::World,
};
#[test]
fn receita_e_destino() {
    let mut g = [Some(FRAGMENTO_ECO); 9];
    g[4] = Some(ITEM_COMPASS);
    let r = recipes();
    assert_eq!(find_recipe(&r, &g, 3, 3).unwrap().output, BUSSOLA_RETORNO);
    g[0] = None;
    assert!(find_recipe(&r, &g, 3, 3).is_none());
    let f = Vec3::new(0., 0., -1.);
    for d in [Overworld, Infernal, Final] {
        let morte = Some((d, Vec3::new(20., 10., 0.)));
        assert_eq!(retorno(morte, d, Vec3::ZERO, f, 7, 0), 8);
        for alvo in [None, Some((d.other(), f))] {
            if alvo.is_some_and(|(a, _)| a == d) {
                continue;
            }
            assert_ne!(
                retorno(alvo, d, Vec3::ZERO, f, 7, 0),
                retorno(alvo, d, Vec3::ZERO, f, 7, 2)
            );
        }
    }
}
#[test]
fn mapa_comprado() {
    let p = Profession::from_workstation(jogo_voxel::block::CRAFTING_TABLE).unwrap();
    assert_eq!(p, Profession::Cartografo);
    assert_eq!(Profession::from_id(p.id()), Some(p));
    let z = IVec3::default();
    let mut v = VillagerData::new(Some(p), z, z, z, z);
    let r = ItemRegistry::new();
    let mut i = Inventory::new();
    i.slots[0] = Some(ItemStack::new(&r, ITEM_EMERALD, 12));
    execute_trade(&mut v, 1, &mut i, &r).unwrap();
    assert_eq!(i.count_item(MAPA_FORTALEZA), 1);
    for c in jogo_voxel::endgame::stronghold_centers(7) {
        let a = Vec3::new(c.x as f32 - 9.5, 64., c.z as f32 + 0.5);
        assert_eq!(mapa(7, Overworld, a), Some((10. / 32., 0., 10)));
        assert_eq!(mapa(7, Final, a), None);
    }
}
#[test]
fn salvar_e_reabrir() {
    let r = ItemRegistry::new();
    let w = World::new(7);
    for morte in [None, Some((Infernal, Vec3::new(-21., 36., 12.5)))] {
        let mut s = SurvivalState::new();
        s.ultima_morte = morte;
        for (k, id) in [BUSSOLA_RETORNO, MAPA_FORTALEZA, FRAGMENTO_ECO]
            .into_iter()
            .enumerate()
        {
            s.inventory.slots[k] = Some(ItemStack::new(&r, id, 1));
        }
        let p = PlayerSave::new(Vec3::ZERO, 0., 0., Vec3::ZERO, s);
        let b = game_to_bytes(&w, Some(&p), &Default::default());
        let a = game_from_bytes(&b).unwrap().player.unwrap().survival;
        assert_eq!(a.ultima_morte, morte);
        assert_eq!(a.inventory.slots, p.survival.inventory.slots);
    }
}
