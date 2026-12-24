//! Pré-posiciona uma cena natural, sem editar blocos nem povoar mobs.
use jogo_voxel::{
    block::{is_full_cube, AIR},
    chunk::ChunkPos,
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_IRON_SWORD},
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::{create_world_entry, list_worlds},
    survival::{GameMode, SurvivalState},
    village::village_plan,
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_espada <pasta-da-bancada>")?);
    if args.next().is_some() { return Err("informe só a pasta da bancada".into()); }
    let seed = 20261212;
    let center = village_plan(seed,(0,0)).ok_or("vila natural ausente")?.center;
    assert_eq!(center,IVec3::new(53,146,75));
    let cp = ChunkPos::from_world(center.x,center.z);
    let mut world = World::new(seed);
    world.insert_chunks_batch((-1..=1).flat_map(|dz|(-1..=1).map(move |dx| cp.offset(dx,dz)))
        .map(|p| generate_chunk(seed,p)).collect());
    let mut point = None;
    // Praça do poço: buscar uma faixa de cinco células e teto de 4 blocos
    // livres, para o jogador pular e golpear no ar sem mirar criatura.
    'search: for radius in 2_i32..=7 {
        for oz in -radius..=radius { for ox in -radius..=radius {
            if ox.abs().max(oz.abs()) != radius { continue; }
            for y in (center.y+1)..=(center.y+2) {
                for (dx,dz) in [(1_i32,0),(-1,0),(0,1),(0,-1)] {
                    let (x,z)=(center.x+ox,center.z+oz);
                    let clear=(0..5).all(|n| {
                        let (a,b)=(x+n*dx,z+n*dz);
                        let q=IVec3::new(a,y-1,b);
                        world.is_solid(q) && is_full_cube(world.get_block(q)) &&
                            (0..4).all(|h| world.get_block(IVec3::new(a,y+h,b))==AIR)
                    });
                    if clear {
                        point=Some((Vec3::new(x as f32+0.5,y as f32,z as f32+0.5),
                            (-(dx as f32)).atan2(-(dz as f32)),dx,dz));
                        break 'search;
                    }
                }
            }
        }}
    }
    let (pos,yaw,dx,dz)=point.ok_or("sem espaço natural para pular na praça")?;
    let mut state=SurvivalState::new();
    state.mode=GameMode::Creative;
    state.inventory.selected=0;
    state.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_IRON_SWORD,1));
    let save=PlayerSave::new(pos,yaw,0.,pos,state);
    let title="QA espada na praca";
    if list_worlds(&out.join("mundos")).iter().any(|m| m.name==title) {
        return Err("a cena QA espada já existe; não sobrescrevi".into());
    }
    let entry=create_world_entry(&out.join("mundos"),title,seed,GameMode::Creative.name())?;
    save_game(&world,&save,&HashMap::new(),&entry.save_path)?;
    let loaded=load_game(&entry.save_path)?;
    assert_eq!(loaded.player,Some(save));
    assert_eq!(loaded.world.chunk_count(),0, "não persistir chunks naturais intactos");
    println!("QA espada reaberta: seed {seed} {pos:?}, olhar ({dx},{dz}), Criativo, espada de ferro no slot 0, 5 células com piso cheio e teto livre por 4 blocos; {} bytes",std::fs::metadata(&entry.save_path)?.len());
    Ok(())
}
