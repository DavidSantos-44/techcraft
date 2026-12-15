use std::collections::HashMap;
use jogo_voxel::{block::{shape_boxes,BlockId,AIR,LANTERN,LANTERN_HANGING},chunk::{Chunk,ChunkPos},generation::generate_chunk,math::IVec3,village::{house_template_shape,village_plan,HouseTemplate,VillageStyle}};
fn support(lower:BlockId,upper:BlockId)->bool {
    if [lower,upper].contains(&AIR) {return false;}
    shape_boxes(lower).iter().any(|&(a,b)| shape_boxes(upper).iter().any(|&(c,d)|
      b[1]==1.+c[1] && b[0].min(d[0])>a[0].max(c[0]) && b[2].min(d[2])>a[2].max(c[2])))
}
fn block_at(map:&mut HashMap<ChunkPos,Chunk>,seed:u64,p:IVec3)->BlockId{
    let cp=ChunkPos::from_world(p.x,p.z);
    map.entry(cp).or_insert_with(||generate_chunk(seed,cp)).get(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16))
}
#[test]
fn torre_sem_pecas_suspensas_em_cinco_estilos_e_quatro_giros() {
    for style in [VillageStyle::Carvalho,VillageStyle::Arenito,VillageStyle::Pinheiro,VillageStyle::Acacia,VillageStyle::Selva] {
        for facing in 0..4 {
            let s=house_template_shape(HouseTemplate::Church,style,facing);
            let blocks:HashMap<_,_>=s.placements.into_iter().collect();
            let cap:Vec<_>=blocks.iter().filter(|(&p,&id)|p.y==11&&id!=AIR).collect();
            assert_eq!(cap.len(),9);
            for (&p,&top) in &cap {
               assert!(support(blocks[&IVec3::new(p.x,p.y-1,p.z)],top),"vão em {p:?}, {style:?}, {facing}");
            }
            let (&p,&id)=blocks.iter().find(|(&p,&id)|p.y==12&&id==LANTERN).unwrap();
            assert!(support(blocks[&IVec3::new(p.x,11,p.z)],id));
        }
    }
}
#[test]
fn poco_e_torre_reais_sem_flutuar() {
  let mut seen=0;
  for seed in [0,1,7,21,42,999,12345,20261212,10972397103727567392] {
    let mut chunks=HashMap::new();let mut count=0;
    for rz in -6..=6 {for rx in -6..=6 {
        if count>=2 {continue}
        let Some(v)=village_plan(seed,(rx,rz)) else {continue}; count+=1; seen+=1;
        let IVec3{x,y,z}=v.center;
        let top=block_at(&mut chunks,seed,IVec3::new(x,y+5,z));
        let roof=block_at(&mut chunks,seed,IVec3::new(x,y+4,z));
        let h=block_at(&mut chunks,seed,IVec3::new(x,y+3,z));
        assert_eq!(h,LANTERN_HANGING);
        assert!(support(h,roof) && support(roof,top));
        let h=v.houses.iter().find(|h|h.template==HouseTemplate::Church).unwrap();
        let (dx,dz)=jogo_voxel::block::facing_offset(h.facing);
        let p=IVec3::new(h.center.x-5*dx,h.center.y+12,h.center.z-5*dz);
        let a=block_at(&mut chunks,seed,p);
        let b=block_at(&mut chunks,seed,IVec3::new(p.x,p.y-1,p.z));
        let c=block_at(&mut chunks,seed,IVec3::new(p.x,p.y-2,p.z));
        assert_eq!(a,LANTERN);
        assert!(support(b,a)&&support(c,b));
    }}
  }
  assert!(seen>=6,"amostra de vilas: {seen}");
  println!("vilas_reais={seen}");
}

#[test]
fn camas_superiores_tem_piso_sem_tampar_escada() {
    use jogo_voxel::block::is_bed;
    for facing in 0..4 {
        let s=house_template_shape(HouseTemplate::TwoStory,VillageStyle::Carvalho,facing);
        assert_eq!(s.beds[0],IVec3::new(-1,5,0));
        let map:HashMap<_,_>=s.placements.into_iter().collect();
        let halves:Vec<_>=map.iter().filter(|(&p,&b)|p.y==5&&is_bed(b)).collect();
        assert_eq!(halves.len(),4);
        for (&p,&b) in halves {
            assert!(support(*map.get(&IVec3::new(p.x,4,p.z)).unwrap_or(&AIR),b));
        }
        for z in -1..=1 {
            assert_eq!(*map.get(&IVec3::new(1,4,z)).unwrap_or(&AIR),AIR);
        }
    }
}
