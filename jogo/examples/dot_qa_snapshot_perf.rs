use jogo_voxel::{
    block::{AIR,GOLD_BLOCK,STONE,WATER}, chunk::ChunkPos, fluid::FluidSystem,
    generation::{generate_chunk,terrain_height},
    item::{ItemRegistry,ItemStack,ITEM_WATER_BUCKET}, math::{IVec3,Vec3},
    meshing::{ChunkSnapshot,mesh_snapshot_sections,resident_mask,mask_is_resident},
    save::{load_game,save_game,PlayerSave}, shell::create_world_entry,
    survival::{GameMode,SurvivalState}, world::World,
};
use std::{collections::HashMap,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=std::env::args_os().skip(1);
    let out=PathBuf::from(args.next().ok_or("use dot_qa_snapshot_perf <pasta-nova>")?);
    if args.next().is_some() {return Err("informe apenas uma pasta nova".into());}
    std::fs::create_dir(&out)?;
    let seed=17;
    let center=ChunkPos::new(0,0);
    let chunks:Vec<_>=(-1..=3).flat_map(|x|(-1..=1).map(move|z|ChunkPos::new(x,z))).collect();
    let mut w=World::new(seed);
    w.insert_chunks_batch(chunks.iter().map(|&cp|generate_chunk(seed,cp)).collect());
    let floor=(1..=45).flat_map(|x|(4..=8).map(move|z|terrain_height(seed,x,z))).max().unwrap()+17;
    assert!((17..=240).contains(&floor));
    for x in 1..=45 {for z in 4..=8 {
        let y=floor-(x-10i32).div_euclid(2).clamp(0,14);
        for dy in [-1,0] {w.set_block_quiet(IVec3::new(x,y+dy,z),STONE);}
        for yy in y+1..=floor+4 {
            w.set_block_quiet(IVec3::new(x,yy,z),if z==4||z==8{STONE}else{AIR});
        }
    }}
    let marker=IVec3::new(11,floor,6);
    w.set_block_quiet(marker,GOLD_BLOCK);
    w.relight_positions(&chunks);
    let reg=ItemRegistry::new();
    let mut s=SurvivalState::new();
    s.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM_WATER_BUCKET,1));
    let p=Vec3::new(8.5,floor as f32+1.0,6.5);
    let save=PlayerSave::new(p,-std::f32::consts::FRAC_PI_2,-0.53,p,s);
    let e=create_world_entry(&out.join("mundos"),"QA encosta e fluxo",seed,GameMode::Survival.name())?;
    save_game(&w,&save,&HashMap::new(),&e.save_path)?;
    let mut back=load_game(&e.save_path)?.world;
    assert_eq!(back.get_block(marker),GOLD_BLOCK);
    let source=marker+IVec3::new(0,1,0);
    back.set_block(source,WATER);
    let mut fluid=FluidSystem::new();
    fluid.notify(source);
    let mut moved=0;
    for _ in 0..120 {
        moved+=fluid.tick(&mut back,0.05).len();
        let _=fluid.process_light_units(&mut back,Some(center),2);
    }
    assert!(moved>0);
    let chunk=back.chunk(center).ok_or("faltou chunk central")?;
    let mask=resident_mask(center,|cp|back.chunk(cp).is_some());
    let a=ChunkSnapshot::capture_tinted_resident(chunk,|p|back.get_block(p),|p|back.get_light(p),
        Some(seed),|p|mask_is_resident(mask,center,p));
    let b=ChunkSnapshot::capture_world(chunk,&back,Some(seed));
    assert!(a==b);
    let ma=mesh_snapshot_sections(&a,&back.registry);
    assert_eq!(ma,mesh_snapshot_sections(&b,&back.registry));
    let quads:usize=ma.iter().map(|m|m.quad_count()).sum();
    println!("QA snapshot: encosta reaberta, {moved} edições do balde, {quads} quads e malhas A/B idênticas.");
    Ok(())
}
