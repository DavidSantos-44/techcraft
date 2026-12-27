//! Geographical swamp/jungle vegetation pass. The structure, water,
//! tree stamps and climate have already been resolved. Only actual
//! air is decorated, never a tree or water cell. Source support is
//! local to the generated chunk (no speculative neighboring canopy).
//! This is deterministic TechCraft density, not exact Java feature RNG.
use crate::{
    biome::Biome,block::{BlockId,AIR,LOG,LEAVES,JUNGLE_LOG,JUNGLE_LEAVES},
    chunk::{Chunk,ChunkPos,CHUNK_SIZE,WORLD_HEIGHT},
    vine_native::{Side,Vine},
};
const S:usize=CHUNK_SIZE as usize;
fn roll(seed:u64,x:i32,y:i32,z:i32)->u64{
    let mut a=seed^0x5649_4e45^(x as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^(z as i64 as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)^(y as i64 as u64).wrapping_mul(0xd6e8_feb8_6659_fd93);
    a=(a^(a>>30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);a=(a^(a>>27)).wrapping_mul(0x94d0_49bb_1331_11eb);a^(a>>31)
}
fn habitat(b:Biome)->bool{matches!(b,Biome::Swamp|Biome::Jungle)}
fn woody_support(b:Biome,id:BlockId)->bool{
    match b{Biome::Swamp=>matches!(id,LOG|LEAVES),Biome::Jungle=>matches!(id,JUNGLE_LOG|JUNGLE_LEAVES),_=>false}
}
pub(crate) fn decorate(seed:u64,pos:ChunkPos,chunk:&mut Chunk,heights:&[[i32;S];S],biomes:&[[Biome;S];S],avoid:impl Fn(i32,i32)->bool){
    if !biomes.iter().flatten().copied().any(habitat){return;}
    let(ox,oz)=pos.origin();
    let sides=[Side::North,Side::South,Side::East,Side::West];
    for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
        // A vine can hang over a neighboring column of a wetland.
        // Only an actual leaf/trunk in the same chunk is an anchor.
        let h=heights[z as usize][x as usize];
        let mut possible=0u8;
        let mut ceiling=h;
        for (i,s) in sides.into_iter().enumerate(){
            let d=s.offset();let(nx,nz)=(x+d.x,z+d.z);
            if !(0..CHUNK_SIZE).contains(&nx)||!(0..CHUNK_SIZE).contains(&nz){continue;}
            let b=biomes[nz as usize][nx as usize];
            if habitat(b){possible|=1<<i;ceiling=ceiling.max(heights[nz as usize][nx as usize]);}
        }
        if possible==0{continue;}
        let floor=(h+1).max(1);let top=(ceiling+35).min(WORLD_HEIGHT-1);
        for y in (floor..=top).rev(){
            if chunk.get(x,y,z)!=AIR{continue;}
            let a=roll(seed,ox+x,y,oz+z);if a%11!=0{continue;}
            let mut support=None;
            for j in 0..4{
                let i=((a>>8)as usize+j)%4;if possible&(1<<i)==0{continue;}
                let side=sides[i];let d=side.offset();let(nx,nz)=(x+d.x,z+d.z);
                let b=biomes[nz as usize][nx as usize];let id=chunk.get(nx,y,nz);
                if woody_support(b,id){
                    // Slightly lower density in oak wetland than tropical canopy.
                    if b==Biome::Swamp&&(a>>16)%2!=0{continue;}
                    support=Some((side,b,nx,nz));break;
                }
            }
            let Some((side,b,nx,nz))=support else{continue;};
            if avoid(ox+x,oz+z)||avoid(ox+nx,oz+nz){continue;}
            // Start at the proven side; all lower segments inherit the same
            // bit from the segment above. Never cut ground, flowers or fluid.
            let length=1+((a>>24)%if b==Biome::Jungle{5}else{3})as i32;
            let id=Vine::from_mask(side.bit()).unwrap().block();
            for yy in ((y-length+1).max(floor)..=y).rev(){
                if chunk.get(x,yy,z)!=AIR{break;}
                chunk.set(x,yy,z,id);
            }
        }
    }}
}
#[cfg(test)]
fn assert_supported(chunk:&Chunk)->(usize,usize){
    let(mut count,mut hanging)=(0,0);
    for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{for y in 1..WORLD_HEIGHT{
        let Some(v)=Vine::from_block(chunk.get(x,y,z))else{continue;};count+=1;
        for s in Side::ALL{
            if !v.has(s){continue;}
            let d=s.offset();assert!(Chunk::in_bounds(x+d.x,y+d.y,z+d.z));
            let anchor=chunk.get(x+d.x,y+d.y,z+d.z);
            if !matches!(anchor,LOG|LEAVES|JUNGLE_LOG|JUNGLE_LEAVES){
                assert!(y+1<WORLD_HEIGHT&&Vine::from_block(chunk.get(x,y+1,z)).is_some_and(|a|a.has(s)),"unanchored vine {x},{y},{z}");
                hanging+=1;
            }
        }
    }}}
    (count,hanging)
}
#[cfg(test)]
#[test]
fn vine_worldgen_synthetic_no_terrain_water_or_structure_overwrite(){
    use crate::block::{STONE,WATER,FLOWER};
    let p=ChunkPos::new(-1,2);let mut chunk=Chunk::new(p);let mut biomes=[[Biome::Jungle;S];S];
    let heights=[[60;S];S];
    for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
        chunk.set(x,60,z,STONE);
        if x<8{biomes[z as usize][x as usize]=Biome::Swamp;}
        if x%4==0{
            let leaf=if x<8{LEAVES}else{JUNGLE_LEAVES};let log=if x<8{LOG}else{JUNGLE_LOG};
            if z%4==0{for y in 61..=67{chunk.set(x,y,z,log);}}
            for y in 68..=75{chunk.set(x,y,z,leaf);}
        }
        if x==2{chunk.set(x,65,z,WATER);}
        if x==6{chunk.set(x,61,z,FLOWER);}
    }}
    let before=chunk.blocks().to_vec();let avoid_column=p.origin().0+5;
    decorate(73,p,&mut chunk,&heights,&biomes,|x,_|x==avoid_column);
    let (n,hanging)=assert_supported(&chunk);assert!(n>8&&hanging>0,"vines={n} inherited={hanging}");
    for (i,(&old,&new)) in before.iter().zip(chunk.blocks()).enumerate(){
        if old!=new{assert_eq!(old,AIR);assert!(Vine::from_block(new).is_some());assert_ne!(i%CHUNK_SIZE as usize,5);}
    }
    println!("VINE_WORLDGEN_SYNTHETIC_OK vines={n} inherited={hanging} exact_existing_voxels=1 protected_column=1");
}
#[cfg(test)]
#[test]
fn vine_worldgen_real_sites_and_chunk_order(){
    use crate::generation::generate_chunk;
    let swamp=crate::swamp_native::find_wet_site(191).unwrap();let jungle=crate::generation::vine_worldgen_jungle_site(7).unwrap();
    let(mut swamp_count,mut jungle_count,mut hanging)=(0,0,0);
    for(seed,site,count)in [(191,swamp,&mut swamp_count),(7,jungle,&mut jungle_count)]{
        let mut positions=Vec::new();for dz in -1..=1{for dx in -1..=1{positions.push(site.offset(dx,dz));}}
        let baseline:Vec<_>=positions.iter().map(|&p|generate_chunk(seed,p)).collect();
        for (p,a) in positions.iter().zip(&baseline).rev(){
            let b=generate_chunk(seed,*p);assert_eq!(a.blocks(),b.blocks());
            let(n,h)=assert_supported(a);*count+=n;hanging+=h;
        }
    }
    assert!(swamp_count>0&&jungle_count>0&&hanging>0);
    println!("VINE_WORLDGEN_REAL_OK swamp={swamp_count} jungle={jungle_count} inherited={hanging} chunk_order_exact=18 real_habitats=2");
}
