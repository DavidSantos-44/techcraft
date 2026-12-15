use jogo_voxel::{
    anim::ViewmodelAnim,
    item::{ITEM_IRON_SWORD,ITEM_IRON_PICKAXE,ITEM_STICK},
    math::Vec3,
    viewmodel::{pose,sprite_atlas,sprite_transform},
};
fn project(p: Vec3, aspect: f32) -> (f32,f32) {
    let f=1.0/35f32.to_radians().tan();
    (p.x*f/(-p.z*aspect),p.y*f/-p.z)
}
#[test]
fn espada_e_itens_com_vertices_reais() {
    let atlas=sprite_atlas();
    assert!(include_str!("../src/render/mod.rs").contains("preservar_empunhadura(offset, rot)"));
    for item in [ITEM_IRON_SWORD,ITEM_IRON_PICKAXE,ITEM_STICK] {
        let s=&atlas.itens[&item]; let p=pose(s.categoria);
        let mut anim=ViewmodelAnim::new();
        for tick in 0..120 {
            if tick==60 {anim.trigger_swing();anim.trigger_land(1.0);}
            if tick==100 {anim.trigger_equip();}
            let (off,rot)=anim.transform();
            let (origin, rotate)=sprite_transform(p,if item==ITEM_IRON_SWORD {
                jogo_voxel::viewmodel::preservar_empunhadura(off,rot)
            } else {off},rot);
            if tick == 0 && item==ITEM_IRON_SWORD {
                let (x0,y0)=project(origin+rotate(Vec3::new(-0.20,-0.20,0.0)),16./9.);
                let (x1,y1)=project(origin+rotate(Vec3::new(0.20,0.20,0.0)),16./9.);
                let angle=(y1-y0).atan2((x1-x0)*16./9.).to_degrees();
                assert!((40.0..=70.0).contains(&angle), "ângulo={angle}");
                println!("espada repouso inclinação={angle:.2}°");
            }
            for aspect in [4./3.,16./9.,21./9.] {
                let mut bounds=[f32::INFINITY,f32::INFINITY,f32::NEG_INFINITY,f32::NEG_INFINITY];
                for c in s.malha.iter().flat_map(|q| q.corners) {
                    let (x,y)=project(origin+rotate(Vec3::new(c[0],c[1],c[2])),aspect);
                    bounds=[bounds[0].min(x),bounds[1].min(y),bounds[2].max(x),bounds[3].max(y)];
                }
                if item==ITEM_IRON_SWORD {
                    assert!(bounds[1]>=-0.981 && bounds[0]>0.035 && bounds[2]<0.99 && bounds[3]<0.0,
                        "espada fora da composição, tick={tick} aspect={aspect} {bounds:?}");
                }
                if tick==0 || tick==69 {println!("{item:?} tick{tick} aspect={aspect:.3} {bounds:?}");}
            }
            anim.update(1./60.,if tick<1{0.}else{4.3},true);
        }
    }
}
