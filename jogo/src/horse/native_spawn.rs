//! Native initial traits and first group age semantics at the existing
//! validated legacy horse spawn sites. This does NOT yet replace the
//! game's natural animal group spawn scheduler or weights.
use super::*;
use crate::{horse_breeding::{self as n,Archive,Attributes,Life,Phenotype,Record},end_city_region_qa::Java48};
fn double(r:&mut Java48)->f64{
    ((u64::from(r.bits(26))<<27)+u64::from(r.bits(27)))as f64/9_007_199_254_740_992.
}
fn float(r:&mut Java48)->f32{r.bits(24) as f32 /16_777_216.}
struct Group{rng:Java48,coat:u8,count:u8}
impl Group{
    fn new(seed:u64)->Self{
        let mut rng=Java48::new(seed);let coat=rng.bounded(7).unwrap()as u8;
        Self{rng,coat,count:0}
    }
    fn next(&mut self,id:HorseId)->Record{
        // Horse.finalizeSpawn chooses group coat then each horse marking.
        // AbstractHorse randomizes attributes before AgeableMob chooses age.
        let markings=self.rng.bounded(5).unwrap() as u8;
        let health=n::generate_health(|b|self.rng.bounded(b).unwrap()).unwrap();
        let jump_strength=n::generate_jump(||double(&mut self.rng)).unwrap();
        let movement_speed=n::generate_speed(||double(&mut self.rng)).unwrap();
        // HorseGroupData calls AgeableMobGroupData(true), whose chance
        // is binary32 .05. Only a member after the first can be a baby;
        // the reference uses <= (not <).
        let baby=self.count>0&&float(&mut self.rng)<=0.05_f32;
        self.count=self.count.saturating_add(1);
        Record{id,life:if baby{Life::baby()}else{Life::default()},phenotype:Phenotype{color:self.coat,markings},
            attributes:Attributes{health,jump_strength,movement_speed}}
    }
}
impl HorseFleet{
    pub(crate) fn set_native_spawn(&mut self,enabled:bool){self.native_spawn_enabled=enabled;}
    pub(crate) fn native_spawn_active(&self)->bool{self.native_spawn_enabled}
    pub(super) fn spawn_chunk_native(&mut self,world:&World,chunk:ChunkPos)->usize{
        if world.dimension!=Dimension::Overworld||!self.native_spawn_enabled{return 0;}
        let Some((x,z))=spawn_site(world.seed,chunk)else{return 0;};
        let h=mix(world.seed^(chunk.x as u32 as u64)<<32^chunk.z as u32 as u64);
        let mut group=Group::new(mix(h^0xA13D_47A2_0D56_832B));
        let mut added=0;
        for i in 0..2{
            let id=(mix(h^(i as u64+1))as u32).max(1);
            // A committed row (including a dead tombstone or legacy
            // unknown) occupies its planned place. Replay the group's
            // draw sequence but never assign traits retrospectively.
            if self.rows.iter().any(|r|r.id==id){let _=group.next(id);continue;}
            if self.rows.len()>=CAP{break;}
            let x=x+3*i;let y=crate::generation::terrain_height(world.seed,x,z)+1;
            let p=Vec3::new(x as f32+0.5,y as f32,z as f32+0.5);
            // Before finalizeSpawn the type is the adult's dimensions.
            if world.get_block(IVec3::new(x,y-1,z))!=GRASS
                ||vehicle::blocked(world,vehicle::body(p,1.396484375_f32*0.5,1.6),true){continue;}
            let record=group.next(id);
            let scale=if record.life.age<0{0.5}else{1.};
            if vehicle::blocked(world,vehicle::body(p,1.396484375_f32*0.5*scale,1.6*scale),true){continue;}
            if self.rows.try_reserve(1).is_err(){break;}
            let s=self.native_life.get_or_insert_with(||Archive{records:Vec::new(),phase:0.});
            if s.records.try_reserve(1).is_err(){if s.records.is_empty(){self.native_life=None;}break;}
            let insert=s.records.binary_search_by_key(&id,|r|r.id).unwrap_err();
            let row=HorseRecord{id,pos:p,yaw:0.,temper:0,tamed:false,saddled:false,health:record.attributes.health as f32,armor:None};
            self.rows.push(row);s.records.insert(insert,record);added+=1;
            debug_assert!(validate_records(&self.rows)&&s.valid(&self.rows));
        }
        added
    }
}
#[test]
fn horse_native_spawn_group_reference_order(){
    let mut babies=0;
    for seed in 0..4096u64{
        // Explicit independent Java48 stream per group; source ordering
        // and bound semantics exactly, not the world's Java RNG sequence.
        let mut g=Group::new(mix(seed));let a=g.next(1);let b=g.next(2);
        assert_eq!(a.life,Life::default());
        assert_eq!(a.phenotype.color,b.phenotype.color);
        assert!(a.phenotype.valid()&&b.phenotype.valid());
        assert!((15. ..=30.).contains(&a.attributes.health));
        babies+=usize::from(b.life.age<0);
        let mut clone=Group::new(mix(seed));assert_eq!(clone.next(1),a);assert_eq!(clone.next(2),b);
        // Independent draw sequence through plain RNG calls.
        let mut r=Java48::new(mix(seed));
        assert_eq!(a.phenotype.color,r.bounded(7).unwrap()as u8);
        assert_eq!(a.phenotype.markings,r.bounded(5).unwrap()as u8);
        assert_eq!(a.attributes.health,f64::from(15+r.bounded(8).unwrap()+r.bounded(9).unwrap()));
        for _ in 0..6{let _=double(&mut r);}
        assert_eq!(b.phenotype.markings,r.bounded(5).unwrap()as u8);
        assert_eq!(b.attributes.health,f64::from(15+r.bounded(8).unwrap()+r.bounded(9).unwrap()));
        for _ in 0..6{let _=double(&mut r);}
        assert_eq!(b.life.age<0,float(&mut r)<=0.05_f32);
    }
    assert!((130..280).contains(&babies),"babies={babies}");
    println!("HORSE_NATIVE_SPAWN_GROUP_OK seeds=4096 first_adults=4096 second_babies={babies} shared_coat=1 stable_draw_order=1");
}

#[cfg(test)]
fn find_generated_site(seed:u64)->Option<(World,ChunkPos,HorseFleet)>{
    // Same bounded coordinate window as the prior accepted dot_cavalo
    // integration test (seed 7), and actual spawn predicate, not a
    // heuristic over terrain labels or hand-added grass.
    for n in 0..14_400{
        let cp=ChunkPos::new(n%120-60,n/120-60);
        if spawn_site(seed,cp).is_none(){continue;}
        let mut world=World::new(seed);world.insert_chunk(crate::generation::generate_chunk(seed,cp));
        let mut legacy=HorseFleet::new(seed);
        if legacy.spawn_chunk(&world,cp)>0{return Some((world,cp,legacy));}
    }
    None
}
/// For the signed disposable ordinary-world proof only, find a real
/// generated candidate using the same actual legacy admission predicate.
pub(crate) fn qa_generated_spawn_candidate(seed:u64)->Option<(ChunkPos,Vec3)>{
    for n in 0..14_400{
        let cp=ChunkPos::new(n%120-60,n/120-60);
        if spawn_site(seed,cp).is_none(){continue;}
        let mut world=World::new(seed);world.insert_chunk(crate::generation::generate_chunk(seed,cp));
        let mut legacy=HorseFleet::new(seed);
        if legacy.spawn_chunk(&world,cp)>0{return Some((cp,legacy.records()[0].pos));}
    }
    None
}
#[test]
fn horse_native_spawn_existing_legacy_is_not_reidentified(){
    let seed=7;
    let (world,chunk,mut legacy)=find_generated_site(seed).expect("natural candidate");
    let original=legacy.records().to_vec();
    legacy.set_native_spawn(true);legacy.spawn_chunk(&world,chunk);
    for row in &original{
        assert!(legacy.native_record(row.id).is_none());
        assert!(legacy.records().contains(row));
    }
    let mut new=HorseFleet::new(seed);new.set_native_spawn(true);
    let count=new.spawn_chunk(&world,chunk);assert!(count>0);
    let first=new.native_archive().unwrap();assert_eq!(first.records.len(),count);
    assert_eq!(new.spawn_chunk(&world,chunk),0);assert_eq!(new.native_archive(),Some(first));
    println!("HORSE_NATIVE_SPAWN_RECORDS_OK natural_generated=1 legacy_unchanged={} native={} duplicate=0",original.len(),count);
}
