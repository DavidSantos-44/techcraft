//! Ordinary disposable world with a real natural swamp hut and natural vines.
//! The nearby wall/bed platform is the only manually built test station.
use jogo_voxel::{
    block::{AIR,STONE},building::place_bed,chunk::{ChunkPos,CHUNK_SIZE,WORLD_HEIGHT},
    estruturas_menores::{minor_plan,MinorKind},generation::terrain_height,
    item::{ItemRegistry,ItemStack,ITEM_VINE,ITEM_SHEARS},
    math::{IVec3,Vec3},mobs::MobKind,native_world_clock::{self,Clock,DAY_TICKS},
    save::{self,PlayerSave},shell::create_world_entry,survival::{GameMode,SurvivalState},
    vine_native::{Side,Vine},world::World,
};
use std::{collections::BTreeSet,io::Write,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=PathBuf::from(std::env::args_os().nth(1).ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||std::env::args_os().count()!=2{return Err("raiz nova absoluta".into());}
    std::fs::create_dir(&root)?;
    let seed=191u64;
    let hut=(-5..=5).flat_map(|z|(-5..=5).map(move|x|(x,z)))
        .find_map(|region|minor_plan(seed,region,MinorKind::WitchHut)).ok_or("cabana natural ausente")?;
    let center=ChunkPos::from_world(hut.center.x,hut.center.z);
    let cat=hut.mobs.iter().find(|(kind,_)|*kind==MobKind::Cat).ok_or("residente natural ausente")?.1;
    let mut world=World::new(seed);
    world.generate_area(center,3);
    let mut vine=None;
    'search: for dz in -3..=3{for dx in -3..=3{
        let cp=ChunkPos::new(center.x+dx,center.z+dz);let(ox,oz)=cp.origin();
        let chunk=world.ensure_chunk(cp);
        for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{for y in 1..WORLD_HEIGHT{
            if let Some(v)=Vine::from_block(chunk.get(x,y,z)){vine=Some((IVec3::new(ox+x,y,oz+z),v));break 'search;}
        }}}
    }}
    let (natural,v)=vine.ok_or("trepadeira natural ausente no bairro da cabana")?;
    // Choose an independent position beside the hut, not within its
    // placements or natural vine chunk.
    let base=[(32,0),(-32,0),(0,32),(0,-32)].into_iter().find_map(|(dx,dz)|{
        let x=hut.center.x+dx;let z=hut.center.z+dz;
        let hits=|p:IVec3|p.x>=x-5&&p.x<=x+5&&p.z>=z-5&&p.z<=z+5;
        if hits(natural)||hut.placements.iter().any(|(p,_)|hits(*p)){None}else{Some((x,z))}
    }).ok_or("plataforma sem local independente")?;
    let (x,z)=base;let mut high=0;
    for dx in -5..=5{for dz in -5..=5{high=high.max(terrain_height(seed,x+dx,z+dz));}}
    let floor=high+2;
    let at=|dx:i32,y:i32,dz:i32|IVec3::new(x+dx,floor+y,z+dz);
    let mut modified=BTreeSet::new();
    for dx in -5..=5{for dz in -5..=5{
        let p=at(dx,0,dz);modified.insert(ChunkPos::from_world(p.x,p.z));
        for y in 0..=6{world.set_block_quiet(at(dx,y,dz),if y==0{STONE}else{AIR});}
    }}
    let bed=at(-3,1,0);assert!(place_bed(&mut world,bed,0));
    // Column with supported, manually placed vines for climbing.
    for y in 1..=5{world.set_block_quiet(at(1,y,1),STONE);
        assert!(jogo_voxel::vine_native::try_attach(&mut world,at(1,y,2),Side::North));}
    // Separate corner for adding a second face.
    for p in [at(3,1,-2),at(2,1,-3)]{world.set_block_quiet(p,STONE);}
    assert!(jogo_voxel::vine_native::try_attach(&mut world,at(2,1,-2),Side::East));
    for p in modified{world.relight_chunk(p);}
    let clock=Clock::from_parts(2*DAY_TICKS+18000,0,0,true).map_err(|_|"relogio invalido")?;
    assert!(native_world_clock::prepare_ordinary_preview(&mut world,clock));
    let feet=Vec3::new(x as f32-1.5,(floor+1)as f32,z as f32+0.5);
    let mut sv=SurvivalState::new();sv.mode=GameMode::Creative;
    let items=ItemRegistry::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_VINE,8));
    sv.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_SHEARS,1));
    let player=PlayerSave::new(feet,0.,0.,feet,sv);
    let entry=create_world_entry(&root.join("mundos"),"Cabana, trepadeiras e relogio",seed,GameMode::Creative.name())?;
    let bytes=save::game_to_bytes(&world,Some(&player),&Default::default());
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&entry.save_path)?;
    file.write_all(&bytes)?;file.sync_all()?;
    let mut loaded=save::load_game(&entry.save_path)?;
    assert_eq!(native_world_clock::archived(&loaded.world),Some(clock));
    assert!(jogo_voxel::block::is_bed(loaded.world.get_block(bed)));
    assert_eq!(Vine::from_block(loaded.world.get_block(at(1,3,2))).unwrap().mask(),Side::North.bit());
    loaded.world.ensure_chunk(ChunkPos::from_world(natural.x,natural.z));
    assert_eq!(Vine::from_block(loaded.world.get_block(natural)),Some(v));
    let route=format!("A: cama na plataforma x={} z={}\nB: coluna de trepadeiras x={} z={}; canto x={} z={}\nC: cabana NATURAL x={} z={}; gato residente previsto x={} z={}\nTrepadeira natural x={} y={} z={}\n",bed.x,bed.z,x+1,z+2,x+2,z-2,hut.center.x,hut.center.z,cat.x,cat.z,natural.x,natural.y-64,natural.z);
    std::fs::write(root.join("COORDENADAS.txt"),route)?;
    println!("GENERAL53_STAGE_OK ordinary=1 native_clock=1 natural_hut=1 natural_vine=1 same_save_reopen=1 cat_site={},{} vine_site={},{}",cat.x,cat.z,natural.x,natural.z);
    Ok(())
}
