//! Auditoria reproduzível, sem abrir nem editar mundo persistido.
use jogo_voxel::{
    biome::{biome_from, climate_at_height, Biome},
    block::{is_leaves, is_log, BlockRegistry, DARK_OAK_LOG, JUNGLE_LOG, SPRUCE_LOG},
    chunk::{ChunkPos, WORLD_HEIGHT},
    generation::{generate_chunk, is_tree_at, terrain_height, tree_shape, TreeSpecies},
};
use std::collections::{HashSet,VecDeque};

fn main() {
    let seeds=[0,7,21,20261212];
    let blocks=BlockRegistry::new();
    for (biome,id,species,min,width) in [
        (Biome::SnowyTaiga,SPRUCE_LOG,TreeSpecies::Spruce,11,1),
        (Biome::Jungle,JUNGLE_LOG,TreeSpecies::GiantJungle,16,2),
        (Biome::DarkForest,DARK_OAK_LOG,TreeSpecies::DarkOak,6,2),
    ] {
        for seed in seeds {
            let mut count=0;
            let mut canopy=0; let mut attached=0;
            let mut height=(i32::MAX,0); let mut exposure=(i32::MAX,0);
            for x in -12..12 {for z in -12..12 {
                let s=tree_shape(seed,species,x,z);
                height.0=height.0.min(s.trunk_height); height.1=height.1.max(s.trunk_height);
                exposure.0=exposure.0.min(s.layers[0].0); exposure.1=exposure.1.max(s.layers[0].0);
                assert_eq!(s.trunk_width,width);
                let leaves:HashSet<_>=s.leaves.iter().copied().collect();
                let logs:HashSet<_>=s.logs.iter().copied().collect();
                assert!(leaves.is_disjoint(&logs));
                let capped=(0..width).all(|dx|(0..width).all(|dz|leaves.contains(&(dx,s.trunk_height,dz))));
                canopy+=usize::from(capped);
                let mut visit=VecDeque::from([(0,0,0)]);
                let mut seen=HashSet::new();
                while let Some(p)=visit.pop_front() {
                    if !seen.insert(p) {continue;}
                    let (x,y,z)=p;
                    for q in [(x+1,y,z),(x-1,y,z),(x,y+1,z),(x,y-1,z),(x,y,z+1),(x,y,z-1)] {
                        if (logs.contains(&q)||leaves.contains(&q))&&!seen.contains(&q){visit.push_back(q);}
                    }
                }
                attached += usize::from(seen.len()==leaves.len()+logs.len());
                count+=1;
            }}
            assert_eq!((canopy,attached),(count,count));
            print!("{species:?} seed={seed} shape n={count} altura={height:?} larg={width} fuste={exposure:?} topo={canopy}/{count} conectadas={attached}/{count}");
            let mut generated=0;
            let mut examples=vec![];
            'world: for z in (-3072..=3072).step_by(48) {for x in (-3072..=3072).step_by(48) {
                let h=terrain_height(seed,x+8,z+8);
                if biome_from(climate_at_height(seed,x+8,z+8,h),h)!=biome {continue;}
                let p=ChunkPos::from_world(x,z);
                let c=generate_chunk(seed,p);
                for zz in 0..=16-width {for xx in 0..=16-width {
                    let wx=p.x*16+xx; let wz=p.z*16+zz;
                    for y in 116..WORLD_HEIGHT-min {
                        if c.get(xx,y,zz)!=id||is_log(c.get(xx,y-1,zz)) {continue;}
                        // Desambigua a âncora verdadeira: dois fustes
                        // 2×2 vizinhos podem parecer outro 2×2 deslocado.
                        if !is_tree_at(seed,wx,wz).is_some_and(|(b,log,_)|b==biome && log==id)
                            || terrain_height(seed,wx,wz)!=y-1 {continue;}
                        let s=tree_shape(seed,species,wx,wz);
                        let full=(0..width).all(|dx|(0..width).all(|dz|
                            (0..s.trunk_height).all(|dy|c.get(xx+dx,y+dy,zz+dz)==id)));
                        if !full {continue;}
                        assert!((0..width).all(|dx|(0..width).all(|dz|
                            blocks.get(c.get(xx+dx,y-1,zz+dz)).solid)),
                            "{species:?} seed {seed} fuste flutuante {wx},{y},{wz}");
                        assert!((0..width).all(|dx|(0..width).all(|dz|is_leaves(c.get(xx+dx,y+s.trunk_height,zz+dz)))),
                            "{species:?} seed {seed} topo vazado {wx},{y},{wz}: {:?}",
                            (0..width).flat_map(|dx|(0..width).map(move |dz|(dx,dz)))
                                .map(|(dx,dz)|c.get(xx+dx,y+s.trunk_height,zz+dz)).collect::<Vec<_>>());
                        examples.push((wx,y,wz,s.trunk_height));
                        generated+=1;
                        if generated>=3 {break 'world;}
                    }
                }}
            }}
            println!(" | geradas topo/solo={generated}/{generated} {examples:?}");
            assert!(generated>=1, "sem amostra materializada para {species:?} seed={seed}");
        }
    }
}
