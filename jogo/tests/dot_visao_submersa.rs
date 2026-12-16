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
    for y in [43.1,70.,103.9,125.2,126.8]{
        assert!(camera_underwater(get,Vec3::new(0.5,y,0.5)));
        assert!(camera_underwater(get,Vec3::new(1.5,y,0.5)));
    }
    // Sob gelo há apenas a altura própria; sob a abertura, água acima.
    assert!(!camera_underwater(get,Vec3::new(0.5,126.90,0.5)));
    assert!(camera_underwater(get,Vec3::new(1.5,126.99,0.5)));
    assert!(camera_underwater(get,Vec3::new(1.5,127.88,0.5)));
    assert!(!camera_underwater(get,Vec3::new(1.5,127.90,0.5)));
    assert!(!camera_underwater(get,Vec3::new(1.5,128.05,0.5)));
    assert!(!camera_underwater(get,Vec3::new(0.5,127.3,0.5)));
    assert!(!camera_underwater(get,Vec3::new(3.5,110.0,0.5)));
}

#[test]
fn camera_usa_altura_do_voxel_nao_os_cantos_da_malha() {
    let water=fluid_block(FluidKind::Water,7,false);
    let blocks=HashMap::from([([-2,42,1],WATER),([-1,41,1],water),([-2,41,1],STONE)]);
    let get=|p| blocks.get(&p).copied().unwrap_or(AIR);
    assert!(camera_underwater(get,Vec3::new(-1.90,42.60,1.5)));
    assert!(camera_underwater(get,Vec3::new(-1.10,42.60,1.5)));
    assert!(!camera_underwater(get,Vec3::new(-1.10,42.90,1.5)));
    assert!(camera_underwater(get,Vec3::new(-0.95,41.10,1.5)));
    assert!(camera_underwater(get,Vec3::new(-0.10,41.10,1.5)));
    assert!(!camera_underwater(get,Vec3::new(-0.95,41.12,1.5)));
    assert!(!camera_underwater(get,Vec3::new(-0.10,41.12,1.5)));
}

#[test]
fn nevoa_escurece_em_profundidade_e_visao_noturna_ajuda() {
    let fundo=WaterViewFog::from_light(0,0,1.,false);
    let meio=WaterViewFog::from_light(7,0,1.,false);
    let claro=WaterViewFog::from_light(15,0,1.,false);
    let visao=WaterViewFog::from_light(0,0,1.,true);
    assert_eq!((fundo.start,fundo.end),(0.25,6.5));
    assert!(fundo.end<meio.end&&meio.end<claro.end&&visao.end>fundo.end);
    assert!(fundo.color[2]>fundo.color[1]&&fundo.color[1]>fundo.color[0]);
    assert!(claro.color[2]>fundo.color[2]);
}

#[test]
fn limite_exato_e_consultas_sem_vizinhos_laterais() {
    use std::cell::Cell;
    let read = Cell::new(0);
    let get = |[x,y,z]: [i32;3]| {
        read.set(read.get()+1);
        assert_eq!((x,z),(-2,1),"a neblina não deve ler os cantos da malha");
        if y == 42 { WATER } else { AIR }
    };
    let height = 42.0 + 8.0 / 9.0;
    assert!(camera_underwater(get, Vec3::new(-1.7,height-0.001,1.5)));
    assert_eq!(read.replace(0),2);
    assert!(!camera_underwater(get, Vec3::new(-1.7,height,1.5)));
    assert_eq!(read.replace(0),2);
    assert!(!camera_underwater(get, Vec3::new(-1.7,43.0,1.5)));
    assert_eq!(read.get(),1);
}

#[test]
fn nevoa_preserva_os_blocos_proximos_e_opacifica_ao_longe() {
    let escuro = WaterViewFog::from_light(0, 0, 1.0, false);
    let lampada = WaterViewFog::from_light(0, 15, 1.0, false);
    let aberto = WaterViewFog::from_light(15, 0, 1.0, false);
    let pocao = WaterViewFog::from_light(0, 0, 1.0, true);
    // Mesma curva da névoa no WGSL, sem exigir janela nem GPU.
    let opacity = |fog: WaterViewFog, distance: f32| {
        let t = ((distance - fog.start) / (fog.end - fog.start)).clamp(0.0, 1.0);
        (t * t * (3.0 - 2.0 * t)).powf(1.35)
    };
    assert!(opacity(escuro, 2.0) < 0.15);
    assert_eq!(opacity(escuro, 6.5), 1.0);
    assert!(opacity(aberto, 10.0) > 0.80);
    assert_eq!(opacity(aberto, 13.0), 1.0);
    assert!(opacity(pocao, 10.0) < opacity(lampada, 10.0));
    assert!(aberto.color[2] < 0.25 && aberto.color[1] < 0.135);
}
