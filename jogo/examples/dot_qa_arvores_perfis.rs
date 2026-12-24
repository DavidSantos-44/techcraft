//! Três câmeras em terreno natural, sem editar a geração ou ler mundos reais.
use std::{collections::{HashMap, HashSet}, path::PathBuf};
use jogo_voxel::{block::{AIR, is_leaves, SPRUCE_LOG, JUNGLE_LOG, DARK_OAK_LOG}, chunk::ChunkPos,
    generation::{generate_chunk, terrain_height, tree_shape, TreeSpecies}, math::{IVec3,Vec3},
    physics::Player, raycast::raycast, save::{save_game, load_game, PlayerSave},
    shell::{create_world_entry, list_worlds}, survival::{GameMode, SurvivalState}, world::World};

const SEED: u64 = 0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_arvores_perfis <pasta-nova>")?);
    if args.next().is_some(){return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let worlds=out.join("mundos");
    let cases=[
        ("QA Pinheiro alto",TreeSpecies::Spruce,SPRUCE_LOG,IVec3::new(-1965,145,-3058),13),
        ("QA Selva gigante",TreeSpecies::GiantJungle,JUNGLE_LOG,IVec3::new(966,132,-814),27),
        ("QA Floresta escura",TreeSpecies::DarkOak,DARK_OAK_LOG,IVec3::new(2365,130,-1968),7),
    ];
    let mut expected=HashSet::new();
    for (name,species,log,base,height) in cases {
        let cp=ChunkPos::from_world(base.x,base.z);
        let mut world=World::new(SEED);
        world.insert_chunks_batch((-2..=2).flat_map(|z|(-2..=2).map(move |x|generate_chunk(SEED,cp.offset(x,z)))).collect());
        let shape=tree_shape(SEED,species,base.x,base.z);
        assert_eq!(shape.trunk_height,height);
        let logs:HashSet<_>=shape.logs.iter().map(|&(x,y,z)|base+IVec3::new(x,y,z)).collect();
        assert!(logs.iter().all(|&p|world.get_block(p)==log));
        assert!((0..shape.trunk_width).all(|x|(0..shape.trunk_width).all(|z|
            world.is_solid(base+IVec3::new(x,-1,z)) &&
            is_leaves(world.get_block(base+IVec3::new(x,height,z))))));
        let leaves:Vec<_>=shape.leaves.iter().map(|&(x,y,z)|base+IVec3::new(x,y,z))
            .filter(|&p|is_leaves(world.get_block(p))).collect();
        let crown:HashSet<_>=leaves.iter().copied().collect();
        let center=Vec3::new(base.x as f32+shape.trunk_width as f32/2.,
            (base.y+height) as f32-1.5, base.z as f32+shape.trunk_width as f32/2.);
        let mut best=None;
        for dz in -25i32..=25 {for dx in -25i32..=25 {
            let dist=(dx*dx+dz*dz) as f32;
            if !(144. ..=625.).contains(&dist){continue;}
            let x=base.x+dx; let z=base.z+dz; let y=terrain_height(SEED,x,z)+1;
            if !world.is_solid(IVec3::new(x,y-1,z)) ||
                [y,y+1,y+2].into_iter().any(|h|world.get_block(IVec3::new(x,h,z))!=AIR) {continue;}
            let mut p=Player::new(Vec3::new(x as f32+0.5,y as f32,z as f32+0.5));
            let d=center-p.eye();
            p.yaw=(-d.x).atan2(-d.z); p.pitch=d.y.atan2((d.x*d.x+d.z*d.z).sqrt());
            if p.pitch.abs()>0.92 ||
                !raycast(&world,p.eye(),p.look_dir(),d.length()+1.).is_some_and(|h|crown.contains(&h.block)) {continue;}
            let far=(0..shape.trunk_width).flat_map(|x|(0..shape.trunk_width).map(move |z|(x,z)))
                .filter(|&(x,z)| [1,shape.layers[0].0.saturating_sub(1)].into_iter().any(|dy|{
                    let t=base+IVec3::new(x,dy,z);
                    let v=Vec3::new(t.x as f32+0.5,t.y as f32+0.5,t.z as f32+0.5)-p.eye();
                    raycast(&world,p.eye(),v,v.length()+1.).is_some_and(|h|logs.contains(&h.block))
                })).count();
            if far==0{continue;}
            let score=far as f32*3.-(d.length()-19.).abs()*0.10-p.pitch.abs();
            if best.as_ref().is_none_or(|(s,_)|score>*s){best=Some((score,p));}
        }}
        let (_,mut p)=best.ok_or_else(||format!("sem câmera natural com fuste e copa visíveis para {name}"))?;
        let initial=p.pos;
        for _ in 0..20 {p.update(&world,Vec3::ZERO,false,false,0.05);}
        assert!(p.on_ground && (p.pos-initial).length()<0.05 && !p.in_water && !p.in_lava);
        let mut state=SurvivalState::new(); state.mode=GameMode::Creative;
        let save=PlayerSave::new(initial,p.yaw,p.pitch,initial,state);
        let entry=create_world_entry(&worlds,name,SEED,GameMode::Creative.name())?;
        save_game(&world,&save,&HashMap::new(),&entry.save_path)?;
        let back=load_game(&entry.save_path)?;
        assert_eq!(back.base_seed,SEED);
        assert_eq!(back.player.as_ref(),Some(&save));
        assert_eq!(back.world.chunk_count(),0,"cena não grava chunks editados");
        assert!(expected.insert(name.to_owned()));
        println!("{name}: fuste {height}×{}×{}, camera ({:.1}, {:.1}, {:.1}), yaw {:.3}, pitch {:.3}; reapareceu em chão firme",
            shape.trunk_width,shape.trunk_width,initial.x,initial.y-64.,initial.z,p.yaw,p.pitch);
    }
    assert_eq!(list_worlds(&worlds).into_iter().map(|x|x.name).collect::<HashSet<_>>(),expected);
    println!("QA perfis: 3/3 saves em Criativo, fuste e copa visíveis no raycast, física de spawn e reabertura verificadas.");
    Ok(())
}
