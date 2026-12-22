use jogo_voxel::{biome::{Biome,biome_at},block::{GRASS,SNOW_BLOCK,SNOW_LAYER,DIRT,STONE,WATER},math::{IVec3,Vec3},
    mobs::Mob,wolf_spawn::{self,Site},wolf_variant::WolfVariant,world::World,save,wolf};
use std::collections::HashMap;
fn fixture(biome:Biome)->(World,[Site;4]){
    let seed=202612u64;
    let (x,z)=(-2048..=2048).step_by(32).flat_map(|z|(-2048..=2048).step_by(32).map(move|x|(x+8,z+8)))
        .find(|&(x,z)|[(0,0),(2,0),(0,2),(2,2)].into_iter().all(|(dx,dz)|biome_at(seed,x+dx,z+dz)==biome)).unwrap();
    let mut world=World::new(seed);
    let sites=std::array::from_fn(|i|{
        let x=x+(i%2)as i32*2;let z=z+(i/2)as i32*2;
        world.set_block_quiet(IVec3::new(x,149,z),GRASS);
        Site{pos:Vec3::new(x as f32+0.5,150.,z as f32+0.5),seed:801+i as u64*2,id:(1u64<<63)|801+i as u64*2,reference_eligible:true}
    });
    (world,sites)
}
#[test]
fn wolf_table_exact_and_incomplete_biomes_not_reweighted(){
    for (biome,variant,weight,total) in [(Biome::Forest,WolfVariant::Woods,5,45),(Biome::SnowyTaiga,WolfVariant::Ashen,8,60)]{
        let o=wolf_spawn::offer(biome).unwrap();assert_eq!((o.variant,o.weight,o.total,o.group),(variant,weight,total,4));
        assert_eq!((0..total).filter(|&r|wolf_spawn::selected(biome,r).is_some()).count(),weight as usize);
        assert!(wolf_spawn::selected(biome,total).is_none());
    }
    for b in [Biome::Plains,Biome::Desert,Biome::Jungle,Biome::Savanna,Biome::Ocean,Biome::DeepOcean,
        Biome::Beach,Biome::River,Biome::Lake,Biome::Mountains,Biome::DarkForest]{
        assert!(wolf_spawn::offer(b).is_none());
    }
    for b in [GRASS,SNOW_BLOCK,SNOW_LAYER]{assert!(wolf_spawn::represented_surface(b));}
    for b in [DIRT,STONE,WATER]{assert!(!wolf_spawn::represented_surface(b));}
    println!("WOLF_SPAWN_TABLE_OK forest=5/45 snowy=8/60 groups=4 unsupported=11 surfaces=3");
}
#[test]
fn wolf_pack_qa_atomic_budget_collision_and_save(){
    for biome in [Biome::Forest,Biome::SnowyTaiga]{
        let(mut world,sites)=fixture(biome);let mut mobs:Vec<Mob>=vec![];
        assert!(!wolf_spawn::place_pack_qa(&world,&mut mobs,biome,40,sites,3));
        let mut bad=sites;bad[0].reference_eligible=false;
        assert!(!wolf_spawn::place_pack_qa(&world,&mut mobs,biome,40,bad,4));
        bad=sites;bad[0].id=bad[1].id;
        assert!(!wolf_spawn::place_pack_qa(&world,&mut mobs,biome,40,bad,4));
        bad=sites;bad[0].pos.y+=0.5;
        assert!(!wolf_spawn::place_pack_qa(&world,&mut mobs,biome,40,bad,4));
        bad=sites;bad[0].pos=bad[1].pos;
        assert!(!wolf_spawn::place_pack_qa(&world,&mut mobs,biome,40,bad,4));
        world.set_block_quiet(sites[0].pos.block_pos(),STONE);
        assert!(!wolf_spawn::place_pack_qa(&world,&mut mobs,biome,40,sites,4));assert!(mobs.is_empty());
        world.set_block_quiet(sites[0].pos.block_pos(),jogo_voxel::block::AIR);
        assert!(wolf_spawn::place_pack_qa(&world,&mut mobs,biome,40,sites,4));
        assert_eq!(mobs.len(),4);assert!(mobs.iter().all(|m|!m.wolf_tamed()&&m.wolf_variant()==wolf_spawn::offer(biome).unwrap().variant));
        assert!(!wolf_spawn::place_pack_qa(&world,&mut mobs,biome,40,sites,4));assert_eq!(mobs.len(),4);
        let before=wolf::snapshot(&mobs);assert!(world.set_wolf_records(&before));
        let bytes=save::game_to_bytes(&world,None,&HashMap::new());let loaded=save::game_from_bytes(&bytes).unwrap();
        assert_eq!(loaded.versao,82);assert_eq!(loaded.world.wolf_records(),before.as_slice());
        let mut reopened=vec![];assert!(wolf::restore(&mut reopened,loaded.world.wolf_records()));
        assert_eq!(wolf::snapshot(&reopened),before);
        assert!(!wolf_spawn::place_pack_qa(&loaded.world,&mut reopened,biome,40,sites,4));
    }
    println!("WOLF_SPAWN_PACK_QA_OK biomes=2 groups=2 wolves=8 rejected_each=7 reopened=2 duplicates=0 scheduler=off");
}
