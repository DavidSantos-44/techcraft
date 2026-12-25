//! QA-only lowland wetland selector compatible with the existing
//! geographic climate. Mojang's swamp description establishes shallow
//! water, oak trees, blue orchids and lily pads. This is NOT the Java
//! 1.21.1 Overworld multi-noise climate sampler; the existing approved
//! watershed terrain and rivers are not altered.
use crate::{biome::{Biome,Climate},block::{AIR,WATER,LILY_PAD},chunk::{Chunk,ChunkPos,CHUNK_SIZE,WORLD_HEIGHT}};
const S:usize=CHUNK_SIZE as usize;
pub fn eligible(climate:Climate,height:i32,sea:i32)->bool{
    (sea..=sea+10).contains(&height)
        &&(0.48..=0.78).contains(&climate.temperature)
        &&climate.humidity>=0.68
        &&climate.erosion>=0.43
        &&climate.weirdness<=0.18
        &&climate.continentalness<=0.78
        // Preserve the existing dark/pale forest habitat. MNS1 ownership
        // is tied to its natural mansion plan and must never disappear.
        && !(height>sea+1&&climate.humidity>=0.73&&climate.temperature<0.57&&climate.weirdness<0.16)
}
fn roll(seed:u64,x:i32,z:i32)->u64{
    let mut a=seed^0x4c49_4c59^(x as i64 as u64).wrapping_mul(0x9E3779B97F4A7C15)^(z as i64 as u64).wrapping_mul(0xC2B2AE3D27D4EB4F);
    a=(a^(a>>30)).wrapping_mul(0xBF58476D1CE4E5B9);a=(a^(a>>27)).wrapping_mul(0x94D049BB133111EB);a^(a>>31)
}
pub(crate) fn decorate_lilies(seed:u64,pos:ChunkPos,chunk:&mut Chunk,heights:&[[i32;S];S],biomes:&[[Biome;S];S],avoid:impl Fn(i32,i32)->bool){
    let(ox,oz)=pos.origin();
    for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
        let (wx,wz)=(ox+x,oz+z);
        if roll(seed,wx,wz)%6!=0{continue;}
        let h=heights[z as usize][x as usize];
        if h<1||h+7>=WORLD_HEIGHT||!(h..=h+6).any(|y|chunk.get(x,y,z)==WATER&&chunk.get(x,y+1,z)==AIR){continue;}
        let swamp_neighbor=[(0,0),(1,0),(-1,0),(0,1),(0,-1),(2,0),(-2,0),(0,2),(0,-2),(3,0),(-3,0),(0,3),(0,-3)].into_iter().any(|(dx,dz)|{
            let(nx,nz)=(x+dx,z+dz);
            let b=if (0..CHUNK_SIZE).contains(&nx)&&(0..CHUNK_SIZE).contains(&nz){biomes[nz as usize][nx as usize]}
                else{crate::biome::biome_at(seed,wx+dx,wz+dz)};
            b==Biome::Swamp
        });
        if !swamp_neighbor||avoid(wx,wz){continue;}
        // Only a shallow actual source surface: never fill/cut a cell.
        if let Some(y)=(h..=h+6).find(|&y|chunk.get(x,y,z)==WATER&&chunk.get(x,y+1,z)==AIR){
            chunk.set(x,y+1,z,LILY_PAD);
        }
    }}
}
#[test]
fn swamp_native_climate_and_surface_decorations_contract(){
    use crate::{block::{STONE,WATER_FLOWING},generation::SEA_LEVEL};
    let sea=SEA_LEVEL;let ideal=Climate{temperature:0.64,humidity:0.8,continentalness:0.5,erosion:0.7,weirdness:0.06};
    assert_eq!(crate::biome::biome_from(ideal,sea+5),Biome::Swamp);
    for (c,h) in [(Climate{humidity:0.2,..ideal},sea+5),(Climate{temperature:0.15,..ideal},sea+5),(Climate{weirdness:0.8,..ideal},sea+5),(ideal,sea+30),(ideal,sea-3)]{
        assert!(!eligible(c,h,sea));
    }
    let pos=ChunkPos::new(2,3);let mut chunk=Chunk::new(pos);let mut biomes=[[Biome::Swamp;S];S];let heights=[[sea+3;S];S];
    for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
        chunk.set(x,sea+3,z,if x<8{WATER}else{WATER_FLOWING});
        if x==0{chunk.set(x,sea+4,z,STONE);}
        if z==0{biomes[z as usize][x as usize]=Biome::Plains;}
    }}
    decorate_lilies(73,pos,&mut chunk,&heights,&biomes,|x,_|x==pos.origin().0+1);
    let mut found=0;
    for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
        if chunk.get(x,sea+4,z)==LILY_PAD{assert!(x>1&&x<8);assert_eq!(chunk.get(x,sea+3,z),WATER);found+=1;}
        if x>=8{assert_eq!(chunk.get(x,sea+3,z),WATER_FLOWING);}
    }}
    assert!(found>2);println!("SWAMP_NATIVE_CORE_OK climate=1 dry_cold_high_ocean_refused=5 water_unchanged=1 source_pads={found}");
}

/// Locator used solely by the reproducible QA stage and census.
pub fn find_wet_site(seed:u64)->Option<ChunkPos>{
    use crate::generation::{terrain_height,SEA_LEVEL};
    for z in (-2048..=2048).step_by(64){for x in (-2048..=2048).step_by(64){
        let h=terrain_height(seed,x,z);
        if (SEA_LEVEL..=SEA_LEVEL+10).contains(&h)&&crate::biome::biome_at(seed,x,z)==Biome::Swamp
            &&[(0,8),(8,0),(-8,0),(0,-8),(0,16),(16,0),(-16,0),(0,-16)].into_iter().any(|(dx,dz)|{
                let n=terrain_height(seed,x+dx,z+dz);
                (SEA_LEVEL-5..SEA_LEVEL).contains(&n)||crate::generation::water_body_at(seed,x+dx,z+dz).is_some()
            }){
            return Some(ChunkPos::new(x.div_euclid(CHUNK_SIZE),z.div_euclid(CHUNK_SIZE)));
        }
    }}
    None
}
#[test]
fn swamp_native_dark_forest_ownership_never_reclassified(){
    use crate::generation::SEA_LEVEL;
    let dark=Climate{temperature:0.54,humidity:0.79,continentalness:0.5,erosion:0.8,weirdness:0.04};
    let pale=Climate{temperature:0.49,humidity:0.85,..dark};
    for h in SEA_LEVEL+2..=SEA_LEVEL+10{
        assert_eq!(crate::biome::biome_from(dark,h),Biome::DarkForest);
        assert_eq!(crate::biome::biome_from(pale,h),Biome::PaleGarden);
    }
}
#[test]
fn swamp_native_generated_landscape_census() {
    use crate::{block::{LOG,LEAVES}, generation::generate_chunk};
    let orchid=crate::vela_corda::flower_block(0);
    let sites:Vec<_>=[73u64,191,404].into_iter().filter_map(|seed|find_wet_site(seed).map(|p|(seed,p))).collect();
    println!("SWAMP_NATIVE_SITES {:?}",sites);
    assert!(sites.len()>=2,"natural swamps found on {} seeds",sites.len());
    let(mut orchids,mut logs,mut leaves,mut pads)=(0,0,0,0);
    for (seed,pos) in sites.iter().copied() {
        let mut positions=Vec::new();
        for dz in -1..=1 {for dx in -1..=1 {
            let(ox,oz)=pos.origin();
            positions.push(ChunkPos::new(ox.div_euclid(CHUNK_SIZE)+dx,oz.div_euclid(CHUNK_SIZE)+dz));
        }}
        let baseline:Vec<_>=positions.iter().map(|&p|generate_chunk(seed,p)).collect();
        for (p,a) in positions.iter().zip(&baseline).rev() {
            let b=generate_chunk(seed,*p);
            assert_eq!(a.blocks(),b.blocks(),"chunk generation order changed");
            for z in 0..CHUNK_SIZE {for x in 0..CHUNK_SIZE {
                let(ox,oz)=p.origin();
                let sw=crate::biome::biome_at(seed,ox+x,oz+z)==Biome::Swamp;
                for y in 1..WORLD_HEIGHT {
                    let id=a.get(x,y,z);
                    if sw {orchids+=usize::from(id==orchid);logs+=usize::from(id==LOG);leaves+=usize::from(id==LEAVES);} else {assert_ne!(id,orchid,"orchid outside swamp");}
                    if id==LILY_PAD {assert_eq!(a.get(x,y-1,z),WATER);pads+=1;}
                }
            }}
        }
    }
    assert!(orchids>0&&logs>0&&leaves>0&&pads>0,"orchids={orchids} logs={logs} leaves={leaves} pads={pads}");
    println!("SWAMP_NATIVE_WORLDGEN_CENSUS seeds={} orchids={orchids} logs={logs} leaves={leaves} pads={pads}",sites.len());
}
