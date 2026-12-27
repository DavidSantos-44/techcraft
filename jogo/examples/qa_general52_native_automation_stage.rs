//! One disposable ordinary world, with two automation stations and an
//! untouched, naturally generated swamp nearby. No external resources.
use jogo_voxel::{
    alchemy::{PotionKind,PotionSpec,PotionVariant,potion_item},
    block::{AIR,STONE,CHEST,HOPPER,BREWING_STAND,LEVER_ON,LEVER_OFF,LILY_PAD,WATER,oriented_hopper},
    chunk::{ChunkPos,CHUNK_SIZE,WORLD_HEIGHT},
    common_hopper::HopperFacing,
    dispenser::{self,Kind,State},
    generation::{terrain_height,SEA_LEVEL},
    item::{ItemRegistry,ItemStack,ITEM_BLAZE_POWDER,ITEM_NETHER_WART,ITEM_COAL,ITEM_SEEDS,ITEM_STONE,ITEM_OAK_BOAT,ITEM_LILY_PAD,ITEM_BUCKET},
    math::{IVec3,Vec3},save::{self,PlayerSave,SaveExtras},shell::create_world_entry,
    storage::ChestState,survival::{GameMode,SurvivalState},tech::TechState,world::World,
};
use std::{collections::{HashMap,BTreeSet},io::Write,path::PathBuf};
fn main()->Result<(),Box<dyn std::error::Error>>{
    let root=PathBuf::from(std::env::args_os().nth(1).ok_or("raiz nova absoluta")?);
    if !root.is_absolute()||std::env::args_os().count()!=2{return Err("raiz nova absoluta".into());}
    std::fs::create_dir(&root)?;
    let items=ItemRegistry::new();
    // Find real wetland sites independently of old fixed coordinates,
    // then choose one with at least one generated pad. The stage is
    // separated from its natural 3x3 census neighborhood.
    let mut found=None;
    'seed: for seed in [191u64,404,73]{
        let Some(natural)=jogo_voxel::swamp_native::find_wet_site(seed)else{continue;};
        let mut w=World::new(seed);
        for dz in -1..=1{for dx in -1..=1{
            let p=ChunkPos::new(natural.x+dx,natural.z+dz);let chunk=w.ensure_chunk(p);let(ox,oz)=p.origin();
            for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{for y in 1..WORLD_HEIGHT{
                if chunk.get(x,y,z)==LILY_PAD{
                    assert_eq!(chunk.get(x,y-1,z),WATER);
                    found=Some((seed,natural,w,IVec3::new(ox+x,y,oz+z)));
                    break 'seed;
                }
            }}}
        }}
    }
    let(seed,natural,mut w,pad)=found.ok_or("nenhuma vitoria-regia natural nas seeds selecionadas")?;
    let(ox,oz)=natural.origin();
    let(bx,bz)=(ox-52,oz+2);
    let mut high=SEA_LEVEL;
    for x in bx..=bx+27{for z in bz..=bz+12{high=high.max(terrain_height(seed,x,z));}}
    let floor=high+3;
    let at=|x:i32,y:i32,z:i32|IVec3::new(bx+x,floor+y,bz+z);
    let mut modified=BTreeSet::new();
    for x in 0..=27{for z in 0..=12{
        let q=at(x,0,z);
        modified.insert(ChunkPos::from_world(q.x,q.z));
        // Sides and floor are purpose-built test fixtures, not worldgen.
        for y in 0..=6{w.set_block_quiet(at(x,y,z),if y==0{STONE}else{AIR});}
        if (x==0||x==27)&&(z==0||z==12){
            for y in terrain_height(seed,q.x,q.z)+1..floor{w.set_block_quiet(IVec3::new(q.x,y,q.z),STONE);}
        }
    }}
    let mut tech=TechState::new();let mut chests=HashMap::new();
    let stand=at(6,3,6);let top=stand+IVec3::new(0,1,0);let side=stand+IVec3::new(-1,0,0);let bottom=stand+IVec3::new(0,-1,0);
    let top_src=top+IVec3::new(0,1,0);let side_src=side+IVec3::new(0,1,0);let brew_sink=bottom+IVec3::new(0,-1,0);
    for (q,id) in [(stand,BREWING_STAND),(top,HOPPER),(side,oriented_hopper(HopperFacing::East)),(bottom,HOPPER),
        (top_src,CHEST),(side_src,CHEST),(brew_sink,CHEST),
        (stand+IVec3::new(1,0,0),jogo_voxel::observer::block(3,false)),
        (stand+IVec3::new(0,0,1),jogo_voxel::block::comparator_block(1,false,0)),
        (bottom+IVec3::new(0,0,1),LEVER_ON)]{w.set_block_quiet(q,id);}
    for q in [top_src,side_src,brew_sink]{chests.insert(q,ChestState::new());}
    // Second station: side-fed dropper and independent downward dispenser.
    let h=at(15,2,6);let dropper=h+IVec3::new(1,0,0);let dst=dropper+IVec3::new(1,0,0);let src=h+IVec3::new(0,1,0);
    let out=at(22,2,6);let disp=out+IVec3::new(0,1,0);let sink=out+IVec3::new(0,-1,0);
    for (q,id) in [(h,oriented_hopper(HopperFacing::East)),(dropper,dispenser::block(State{kind:Kind::Dropper,facing:2,triggered:false})),
        (dst,CHEST),(src,CHEST),(dropper+IVec3::new(0,0,-1),LEVER_OFF),
        (dropper+IVec3::new(0,0,1),jogo_voxel::block::comparator_block(1,false,0)),
        (out,HOPPER),(disp,dispenser::block(State{kind:Kind::Dispenser,facing:0,triggered:false})),(sink,CHEST)]{w.set_block_quiet(q,id);}
    for q in [src,dst,sink]{chests.insert(q,ChestState::new());}
    chests.get_mut(&src).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_COAL,3));
    assert!(dispenser::prepare_inventory_slot_qa(&mut w,disp,0,ItemStack::new(&items,ITEM_STONE,2),&items));
    assert!(dispenser::prepare_inventory_slot_qa(&mut w,disp,8,ItemStack::new(&items,ITEM_SEEDS,1),&items));
    for q in [top,side,bottom,h,out]{tech.ensure_kinetic(q);assert!(tech.kinetic.nodes.get_mut(&q).unwrap().claim_common_hopper(&items));}
    for q in modified{w.relight_chunk(q);}
    let feet=Vec3::new((bx+3) as f32+0.5,(floor+1)as f32,(bz+2)as f32+0.5);
    let mut sv=SurvivalState::new();sv.mode=GameMode::Creative;
    let water=potion_item(PotionSpec{kind:PotionKind::Water,variant:PotionVariant::Base,splash:false});
    for(i,(id,n))in [(ITEM_NETHER_WART,1),(ITEM_BLAZE_POWDER,1),(water,1),(ITEM_OAK_BOAT,1),(ITEM_LILY_PAD,3),(ITEM_BUCKET,1)].into_iter().enumerate(){sv.inventory.slots[i]=Some(ItemStack::new(&items,id,n));}
    let player=PlayerSave::new(feet,0.,0.,feet,sv);
    let (furnaces,timers,enchant,anvils)=(Default::default(),Default::default(),Default::default(),Default::default());
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchant,anvils:&anvils,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let entry=create_world_entry(&root.join("mundos"),"Automacao e pantano",seed,GameMode::Creative.name())?;
    let bytes=save::game_to_bytes_dimensions(seed,&w,Some(&player),&extras,&[]);
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&entry.save_path)?;f.write_all(&bytes)?;f.sync_all()?;
    let mut loaded=save::load_game(&entry.save_path)?;
    assert_eq!(loaded.world.get_block(stand),BREWING_STAND);
    assert_eq!(loaded.tech.kinetic.nodes.len(),5);
    assert_eq!(loaded.chests[&src].slots[0].unwrap().count,3);
    assert_eq!(dispenser::inventory_slot_qa(&loaded.world,disp,8),Some(ItemStack::new(&items,ITEM_SEEDS,1)));
    // Natural chunk need not be serialized; reproduce its source and pad.
    loaded.world.ensure_chunk(ChunkPos::from_world(pad.x,pad.z));
    assert_eq!(loaded.world.get_block(pad),LILY_PAD);
    let route=format!("A: suporte de pocoes x={} z={}\nB: ejetor x={} z={}; dispensador x={} z={}\nC: vitoria-regia NATURAL x={} z={}\nVoe em criativo da plataforma ate C.\n",stand.x,stand.z,dropper.x,dropper.z,disp.x,disp.z,pad.x,pad.z);
    std::fs::write(root.join("COORDENADAS.txt"),route)?;
    println!("GENERAL52_STAGE_OK seed={seed} stations=2 native_hoppers=5 swamp_pad={},{},{} ordinary=1 native_reopen=1",pad.x,pad.y,pad.z);
    Ok(())
}
