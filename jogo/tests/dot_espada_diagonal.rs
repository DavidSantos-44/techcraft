use jogo_voxel::{
    anim::ViewmodelAnim, item::{ITEM_IRON_PICKAXE, ITEM_IRON_SWORD},
    math::Vec3, mob_model::rotate, viewmodel::{
        centro_braco_espada, espada_na_mao, pose, sprite_atlas, BRACO_ESPADA_PITCH, BRACO_ESPADA_YAW,
    },
};

fn perto(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 0.000_02, "{a:?} != {b:?}");
}

#[test]
fn repouso_e_golpe_seguem_pose_3d_da_referencia_java() {
    // Amostras independentes: cadeia de matrizes da mão direita Java 1.21.1,
    // sem bob, equip ou inclinação da câmera. Dados geométricos, não assets.
    let cases = [
        (0.0, [0.630625,-0.32,-0.649375], [0.630625,0.07761467,-0.50465509]),
        (0.125, [0.12635958,-0.21083393,-0.94421055], [-0.13445964,0.03199372,-1.17235381]),
        (0.25, [0.07623101,-0.39493529,-1.02670099], [-0.19818484,-0.20035428,-1.28336312]),
        (0.50, [0.21448671,-0.5413531,-1.06087805], [0.0336568,-0.25541831,-1.31501014]),
        (0.75, [0.41484673,-0.44915709,-0.89659778], [0.31827432,-0.0486583,-0.99311599]),
        (1.0, [0.630625,-0.32,-0.649375], [0.630625,0.07761467,-0.50465509]),
    ];
    for (t,[x,y,z],[a,b,c]) in cases {
        let model = espada_na_mao(t,[0.;3],[0.;3]);
        perto(model.centro,Vec3::new(x,y,z));
        perto(model.centro+model.vetor(Vec3::new(0.44,0.44,0.)*0.68),Vec3::new(a,b,c));
    }
    perto(espada_na_mao(0.,[0.;3],[0.;3]).eixos[2],Vec3::new(-1.,0.,0.));
}

#[test]
fn espada_e_palma_compartilham_a_mesma_pose_sem_mudar_picareta() {
    let atlas = sprite_atlas();
    let sprite = &atlas.itens[&ITEM_IRON_SWORD];
    let grip = sprite.ponto_cabo.unwrap() * (0.68 / pose(sprite.categoria).tamanho);
    assert!(atlas.itens[&ITEM_IRON_PICKAXE].ponto_cabo.is_none());
    let mut anim = ViewmodelAnim::new();
    for frame in 0..120 {
        if frame == 24 { anim.trigger_equip(); }
        if frame == 56 { anim.trigger_swing(); anim.trigger_land(1.); }
        let (offset,rest) = anim.transform_without_swing();
        let m = espada_na_mao(anim.swing_progress().unwrap_or_default(),offset,rest);
        let target = m.centro + m.vetor(grip);
        let palm = centro_braco_espada(target);
        perto(palm+rotate(Vec3::new(0.,0.,-0.235),BRACO_ESPADA_PITCH,BRACO_ESPADA_YAW,0.),target);
        assert!(m.eixos.iter().all(|v| (v.length() - 1.).abs() < 0.00001));
        anim.update(1./60., if frame > 26 { 4.3 } else { 0. },true);
    }
}
