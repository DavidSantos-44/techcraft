//! Isolated cactus and cane age transaction using real TechCraft World; not a scheduler,
//! registry, save format, new generation or game default. Scope only clear
//! cardinal air, resident sand/cactus columns or sunlit cane with local water and soil.
//! Existing block IDs only.
use jogo_voxel::{block::{BlockId, AIR, CACTUS, SAND, STONE, SUGAR_CANE, DIRT, GRASS, ICE, WATER, WATER_FLOWING, WATER_FALLING, is_water}, chunk::WORLD_HEIGHT,
    math::IVec3, world::{World,MudancaMundo}};
use std::collections::HashMap;

const UP: IVec3=IVec3::new(0,1,0);
const DOWN: IVec3=IVec3::new(0,-1,0);
const SIDES: [IVec3;4]=[IVec3::new(1,0,0),IVec3::new(-1,0,0),
    IVec3::new(0,0,1),IVec3::new(0,0,-1)];

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum ResultTick { Refused, Age(u8), Grew }

/// Owns the disposable fixture, so replace/remove cannot leave a stale age
/// on a newly placed cactus. No caller can edit the world outside this owner.
struct GrowthWorld {
    world: World,
    ages: HashMap<IVec3,u8>,
}
impl GrowthWorld {
    fn new()->Self{Self{world:World::new(17),ages:HashMap::new()}}
    fn fixture_edit(&mut self,p:IVec3,id:BlockId) {
        // All fixture creation is deliberate, never done by a refused tick.
        self.ages.remove(&p);
        self.world.set_block(p,id);
        if matches!(id,CACTUS|SUGAR_CANE) && self.world.get_block(p)==id {self.ages.insert(p,0);}
    }
    fn age(&self,p:IVec3)->Option<u8>{self.ages.get(&p).copied()}
    fn air_resident(&self,p:IVec3)->bool{
        self.world.is_resident(p)&&self.world.get_block(p)==AIR
    }
    fn clear_sides(&self,p:IVec3)->bool{
        SIDES.iter().all(|&d|self.air_resident(p+d))
    }
    /// Explicit single random-tick event. Timing distribution not modeled.
    /// Height max3 and 15 -> new block/reset0 are verified vanilla facts.
    /// Non-air neighbors (even potentially valid non-solid ones) fail closed
    /// because exact collision/liquid neighbor predicates were not established.
    fn tick(&mut self,p:IVec3)->ResultTick {
        if !(-30_000_000..=30_000_000).contains(&p.x)
            || !(-30_000_000..=30_000_000).contains(&p.z)
            || !(1..WORLD_HEIGHT-2).contains(&p.y) {return ResultTick::Refused;}
        let Some(age)=self.age(p) else{return ResultTick::Refused;};
        let plant=self.world.get_block(p);
        if !matches!(plant,CACTUS|SUGAR_CANE) || !self.air_resident(p+UP) {
            return ResultTick::Refused;
        }
        if plant==CACTUS && (!self.air_resident(p+UP+UP) ||
            !self.clear_sides(p) || !self.clear_sides(p+UP)) {
            return ResultTick::Refused;
        }
        // Cane's exact surrounding randomTick admission is not proven.
        // Restrict QA to unambiguous sunlit cases; this is NOT a game light rule.
        if plant==SUGAR_CANE && self.world.get_light(p+UP).0!=15 {
            return ResultTick::Refused;
        }
        let mut support=p+DOWN;
        let mut height=1;
        while self.world.is_resident(support)&&self.world.get_block(support)==plant{
            height+=1;
            if height>=3{return ResultTick::Refused;}
            if plant==CACTUS && !self.clear_sides(support){return ResultTick::Refused;}
            support=support+DOWN;
        }
        if !self.world.is_resident(support){return ResultTick::Refused;}
        let soil=self.world.get_block(support);
        match plant{
            CACTUS if soil!=SAND => return ResultTick::Refused,
            SUGAR_CANE => {
                if !matches!(soil,SAND|DIRT|GRASS) ||
                    !SIDES.iter().all(|&d|self.world.is_resident(support+d)) ||
                    !SIDES.iter().any(|&d|is_water(self.world.get_block(support+d))) {
                    return ResultTick::Refused;
                }
            }
            _=>{}
        }
        if age<15 {
            self.ages.insert(p,age+1);return ResultTick::Age(age+1);
        }
        // Preflight above ensures the target is resident AIR; actual block
        // write goes through World, including normal light/dirty bookkeeping.
        let above=p+UP;
        assert_eq!(self.world.set_block(above,plant),AIR);
        assert_eq!(self.world.get_block(above),plant);
        self.ages.insert(p,0);self.ages.insert(above,0);
        ResultTick::Grew
    }
}
fn cactus_probe(){
    let p=IVec3::new(5,64,5);
    let mut q=GrowthWorld::new();
    q.fixture_edit(p+DOWN,SAND);q.fixture_edit(p,CACTUS);
    let chunks=q.world.chunk_count();
    q.world.drenar_mudancas();
    for level in 0..2 {
        let head=IVec3::new(p.x,p.y+level,p.z);
        for n in 1..=15{
            assert_eq!(q.tick(head),ResultTick::Age(n));
            assert_eq!(q.age(head),Some(n));
            assert_eq!(q.world.get_block(head+UP),AIR);
            assert_eq!(q.world.drenar_mudancas(),(vec![],false));
        }
        assert_eq!(q.tick(head),ResultTick::Grew);
        assert_eq!(q.age(head),Some(0));assert_eq!(q.age(head+UP),Some(0));
        assert_eq!(q.world.get_block(head+UP),CACTUS);
        assert_eq!(q.world.drenar_mudancas(),(vec![MudancaMundo::Edicao(head+UP)],false));
    }
    let top=p+UP+UP;
    for _ in 0..32{assert_eq!(q.tick(top),ResultTick::Refused);}
    assert_eq!(q.age(top),Some(0));assert_eq!(q.world.get_block(top+UP),AIR);
    assert_eq!(q.world.drenar_mudancas(),(vec![],false));
    assert_eq!(q.world.chunk_count(),chunks);
    println!("CACTUS_QA_GROWTH_OK increments=30 growth=2 max_column=3 parent_resets=2 child_age0=2 max_refusals=32 real_edits=2 age_only_edits=0 extra_chunks=0 native_ids=0");

    let p=IVec3::new(5,64,5);let mut q=GrowthWorld::new();
    q.fixture_edit(p+DOWN,SAND);q.fixture_edit(p,CACTUS);
    for n in 1..=15{assert_eq!(q.tick(p),ResultTick::Age(n));}
    let before=q.world.chunk_count();
    let negatives=[
        (p+UP,STONE),(p+UP+UP,STONE),
        (p+IVec3::new(1,0,0),STONE),(p+IVec3::new(0,1,-1),STONE),
        (p+DOWN,STONE),(p+UP, jogo_voxel::block::WATER),
    ];
    for (cell,id) in negatives {
        let original=q.world.get_block(cell);
        q.fixture_edit(cell,id);q.world.drenar_mudancas();
        assert_eq!(q.tick(p),ResultTick::Refused);assert_eq!(q.age(p),Some(15));
        assert_eq!(q.world.drenar_mudancas(),(vec![],false));
        q.fixture_edit(cell,original);
    }
    assert_eq!(q.world.get_block(p+UP),AIR);
    assert_eq!(q.world.chunk_count(),before);
    assert_eq!(q.tick(p),ResultTick::Grew);
    // Explicit removal/replacement resets age; never inherits a mature state.
    let head=p+UP;
    for n in 1..=15{assert_eq!(q.tick(head),ResultTick::Age(n));}
    q.fixture_edit(head,AIR);assert_eq!(q.age(head),None);
    assert_eq!(q.tick(head),ResultTick::Refused);
    q.fixture_edit(head,CACTUS);assert_eq!(q.age(head),Some(0));
    assert_eq!(q.tick(head),ResultTick::Age(1));
    // Edge next to unloaded chunk and top world bound: never generate chunks.
    let edge=IVec3::new(0,64,5);
    q.fixture_edit(edge+DOWN,SAND);q.fixture_edit(edge,CACTUS);
    assert_eq!(q.tick(edge),ResultTick::Refused);assert_eq!(q.age(edge),Some(0));
    let ceiling=IVec3::new(5,WORLD_HEIGHT-1,5);
    q.fixture_edit(ceiling+DOWN,SAND);q.fixture_edit(ceiling,CACTUS);
    assert_eq!(q.tick(ceiling),ResultTick::Refused);assert_eq!(q.age(ceiling),Some(0));
    assert_eq!(q.tick(IVec3::new(i32::MAX,64,5)),ResultTick::Refused);
    assert_eq!(q.world.chunk_count(),before);
    println!("CACTUS_QA_REFUSALS_OK fixtures=6 unchanged_age15=6 restored_growth=1 replacement_reset=1 missing_chunk=1 ceiling=1 overflow_guard=1 extra_chunks=0");
}


fn cane_probe(){
    let p=IVec3::new(6,64,6);
    let water=p+DOWN+IVec3::new(1,0,0);
    for (soil,fluid) in [(SAND,WATER),(DIRT,WATER_FLOWING),(GRASS,WATER_FALLING)]{
        let mut q=GrowthWorld::new();
        q.fixture_edit(p+DOWN,soil);q.fixture_edit(water,fluid);q.fixture_edit(p,SUGAR_CANE);
        q.world.drenar_mudancas();
        let chunks=q.world.chunk_count();
        for level in 0..2{
            let head=IVec3::new(p.x,p.y+level,p.z);
            assert_eq!(q.world.get_light(head+UP).0,15);
            for n in 1..=15{
                assert_eq!(q.tick(head),ResultTick::Age(n));
                assert_eq!(q.age(head),Some(n));
                assert_eq!(q.world.drenar_mudancas(),(vec![],false));
                assert_eq!(q.world.get_block(head+UP),AIR);
            }
            assert_eq!(q.tick(head),ResultTick::Grew);
            assert_eq!(q.world.drenar_mudancas(),(vec![MudancaMundo::Edicao(head+UP)],false));
            assert_eq!(q.age(head),Some(0));assert_eq!(q.age(head+UP),Some(0));
            assert_eq!(q.world.get_block(head+UP),SUGAR_CANE);
        }
        let top=p+UP+UP;
        assert_eq!(q.tick(top),ResultTick::Refused);
        assert_eq!(q.age(top),Some(0));
        assert_eq!(q.world.get_block(top+UP),AIR);
        assert_eq!(q.world.get_block(water),fluid);
        assert_eq!(q.world.get_block(p+DOWN),soil);
        assert_eq!(q.world.chunk_count(),chunks);
    }
    println!("CANE_QA_AGE_OK cases=3 increments=90 growth=6 real_edits=6 age_only_edits=0 max_column=3 support_preserved=3 water_preserved=3 native_ids=0");

    let mut q=GrowthWorld::new();
    q.fixture_edit(p+DOWN,SAND);q.fixture_edit(water,WATER);q.fixture_edit(p,SUGAR_CANE);
    for n in 1..=15{assert_eq!(q.tick(p),ResultTick::Age(n));}
    let chunks=q.world.chunk_count();
    for (cell,id) in [(water,AIR),(water,ICE),(water,STONE),(p+DOWN,STONE),(p+UP,STONE),(p+UP,CACTUS)]{
        let original=q.world.get_block(cell);
        q.fixture_edit(cell,id);q.world.drenar_mudancas();
        assert_eq!(q.tick(p),ResultTick::Refused);assert_eq!(q.age(p),Some(15));
        assert_eq!(q.world.drenar_mudancas(),(vec![],false));
        q.fixture_edit(cell,original);
    }
    assert_eq!(q.tick(p),ResultTick::Grew);assert_eq!(q.world.get_block(water),WATER);
    let head=p+UP;
    for n in 1..=15{assert_eq!(q.tick(head),ResultTick::Age(n));}
    q.fixture_edit(head,AIR);assert_eq!(q.age(head),None);
    q.fixture_edit(head,SUGAR_CANE);assert_eq!(q.age(head),Some(0));
    // No water support is read from an absent neighbor, even if AIR is returned.
    let edge=IVec3::new(0,64,5);
    q.fixture_edit(edge+DOWN,DIRT);q.fixture_edit(edge+DOWN+IVec3::new(1,0,0),WATER);
    q.fixture_edit(edge,SUGAR_CANE);
    assert_eq!(q.tick(edge),ResultTick::Refused);
    assert_eq!(q.world.chunk_count(),chunks);
    println!("CANE_QA_REFUSED unsupported=6 age_preserved=6 exact_restoration=1 no_frosted_ice_alias=1 replacement_reset=1 missing_chunk=1 extra_chunks=0");
}
fn main(){cactus_probe();cane_probe();}
