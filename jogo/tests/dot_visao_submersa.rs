use std::collections::HashMap;
use jogo_voxel::{block::{fluid_block,FluidKind,AIR,ICE,STONE,WATER}, math::Vec3, meshing::camera_underwater,perf::WaterViewFog};

#[test]
fn camera_submersa_em_oceano_com_gelo_e_saida_por_abertura() {
    let get=|[x,y,z]: [i32; 3]| match (x,y,z) {
      (0|1,42,0)=>STONE,
      (0,127,0)=>ICE,
      (1,127,0)=>WATER,
      (0|1,43..=126,0)=>WATER,
      _=>AIR,
    };
    for y in [43.1,70.,103.9,125.2,126.9]{
        assert!(camera_underwater(get,Vec3::new(0.5,y,0.5)));
        assert!(camera_underwater(get,Vec3::new(1.5,y,0.5)));
    }
    assert!(camera_underwater(get,Vec3::new(1.5,127.9,0.5)));
    assert!(!camera_underwater(get,Vec3::new(1.5,128.05,0.5)));
    assert!(!camera_underwater(get,Vec3::new(0.5,127.3,0.5)));
    assert!(!camera_underwater(get,Vec3::new(3.5,110.0,0.5)));
}

#[test]
fn altura_da_camera_segue_lamina_em_degrau_e_agua_rasa() {
    let water=fluid_block(FluidKind::Water,7,false);
    let blocks=HashMap::from([([-2,42,1],WATER),([-1,41,1],water),([-2,41,1],STONE)]);
    let get=|p| blocks.get(&p).copied().unwrap_or(AIR);
    assert!(camera_underwater(get,Vec3::new(-1.90,42.60,1.5)));
    assert!(!camera_underwater(get,Vec3::new(-1.10,42.60,1.5)));
    assert!(camera_underwater(get,Vec3::new(-0.95,41.75,1.5)));
    assert!(!camera_underwater(get,Vec3::new(-0.10,41.75,1.5)));
}

#[test]
fn nevoa_escurece_em_profundidade_e_visao_noturna_ajuda() {
    let fundo=WaterViewFog::from_light(0,0,1.,false);
    let meio=WaterViewFog::from_light(7,0,1.,false);
    let claro=WaterViewFog::from_light(15,0,1.,false);
    let visao=WaterViewFog::from_light(0,0,1.,true);
    assert_eq!((fundo.start,fundo.end),(0.25,13.));
    assert!(fundo.end<meio.end&&meio.end<claro.end&&visao.end>fundo.end);
    assert!(fundo.color[2]>fundo.color[1]&&fundo.color[1]>fundo.color[0]);
    assert!(claro.color[2]>fundo.color[2]);
}
