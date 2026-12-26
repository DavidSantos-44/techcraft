//! Source anomaly: selected weighted biome list category MONSTER, but
//! NaturalSpawner afterSpawn counts actual EntityType.getCategory()
 //! CREATURE. Source factual gate 52012521324. A selected group uses
//! the MONSTER cap at admission, then updates only the actual category.
//! This is a real resident group receipt, not an independent ordinary
//! monster scheduler or a full census assertion.
use crate::{armadillo_natural::SharedOrigin,chunk::ChunkPos,math::{IVec3,Aabb},mobs::Mob,world::World,vehicle,
    ocelot_contract::Habitat,ocelot_site,slime_population::{self,Counts,Eligibility}};
pub(crate) const MONSTER_LIMIT:u16=70;
pub(crate) const CREATURE_LIMIT:u16=10;
#[derive(Clone,Debug)]
pub(crate) struct CrossBudget{eligible:Eligibility,monsters:Counts,creatures:Counts}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Refusal{SelectedCap,OutsideWitness,OtherSpecies,InvalidDraw}
pub(crate) struct Group<'a>{budget:&'a mut CrossBudget,left:u8,origin:SharedOrigin,pick:u32}
impl CrossBudget{
    pub(crate) fn new(eligible:Eligibility,monsters:Counts,creatures:Counts)->Option<Self>{
        if monsters.local>monsters.global||creatures.local>creatures.global{return None;}Some(Self{eligible,monsters,creatures})
    }
    pub(crate) fn counts(&self)->(Counts,Counts){(self.monsters,self.creatures)}
    pub(crate) fn caps(&self)->(u32,u32){
        (slime_population::scaled_cap(MONSTER_LIMIT,self.eligible.count()).unwrap(),slime_population::scaled_cap(CREATURE_LIMIT,self.eligible.count()).unwrap())
    }
    pub(crate) fn begin(&mut self,origin:SharedOrigin,pick:u32,mut draw:impl FnMut(u32)->Option<u32>)->Result<Group<'_>,Refusal>{
        if !self.eligible.contains(origin.origin){return Err(Refusal::OutsideWitness);}
        if self.monsters.global>=self.caps().0||self.monsters.local>=u32::from(MONSTER_LIMIT){return Err(Refusal::SelectedCap);}
        let(total,range)=Habitat::Jungle.weight_interval();
        if pick>=total{return Err(Refusal::InvalidDraw);}if !range.contains(&pick){return Err(Refusal::OtherSpecies);}
        let Some(left)=Habitat::Jungle.group(pick,|bound|draw(bound))else{return Err(Refusal::InvalidDraw);};
        Ok(Group{budget:self,left,origin,pick})
    }
}
impl Group<'_>{
    pub(crate) fn left(&self)->u8{self.left}
    pub(crate) fn member(&mut self,w:&World,mobs:&mut Vec<Mob>,extra:&[Aabb],at:IVec3,id:u64,mut active:impl FnMut(IVec3)->bool,
        draw:impl FnMut(u32)->Option<u32>)->bool{
        let cp=ChunkPos::from_world(at.x,at.z);
        if self.left==0||!self.budget.eligible.contains(cp)||!self.origin.admits(at,|p|self.budget.eligible.contains(p)){return false;}
        let Some(pos)=ocelot_site::site(w,at,false,&mut active)else{return false;};
        let body=vehicle::body(pos,0.30,0.70);if extra.iter().any(|b|b.intersects(body)){return false;}
        // Check arithmetic before body insertion. The group already
        // holds a selected MONSTER cap receipt. Do not apply the CREATURE
        // admission cap; the real body instead updates that census.
        let Some(global)=self.budget.creatures.global.checked_add(1)else{return false;};
        let Some(local)=self.budget.creatures.local.checked_add(1)else{return false;};
        if !ocelot_site::admit(w,at,id,self.pick,1,&mut active,mobs,draw){return false;}
        self.budget.creatures=Counts{global,local};self.left-=1;true
    }
}
#[test]
fn ocelot_cross_category_real_jungle_monster_receipt_creature_count(){
    use crate::{biome::{self,Biome},math::Vec3,streaming::{ChunkStreamer,StreamConfig},mobs::MobKind};
    let seed=73;
    let cp=(-64..=64).find_map(|z|(-64..=64).find_map(|x|{let p=ChunkPos::new(x,z);let(bx,bz)=p.origin();(biome::biome_at(seed,bx+8,bz+8)==Biome::Jungle).then_some(p)})).unwrap();
    let(x,z)=cp.origin();let mut w=World::new(seed);let mut s=ChunkStreamer::new(StreamConfig{radius:3,unload_margin:0,load_budget:2});s.prime(&mut w,cp,3);
    let py=w.surface_height(x+40,z+8)+1;let player=Vec3::new(x as f32+40.5,py as f32,z as f32+8.5);
    let origin=SharedOrigin{player,spawn:IVec3::new(x+512,py,z+512),origin:cp};
    let e=slime_population::engine_eligible(&w,&s,player).unwrap();
    let mut budget=CrossBudget::new(e.clone(),Counts{global:0,local:0},Counts{global:1,local:1}).unwrap();
    assert_eq!(budget.caps(),(11,1)); // creature category already at its cap
    let at=(x..x+16).flat_map(|xx|(z..z+16).map(move|zz|(xx,zz))).find_map(|(xx,zz)|{
        let p=IVec3::new(xx,w.surface_height(xx,zz)+1,zz);
        (origin.admits(p,|c|e.contains(c))&&ocelot_site::site(&w,p,false,|_|true).is_some()).then_some(p)
    }).expect("actual Jungle source site");
    assert!(matches!(budget.begin(origin,514,|_|panic!("other entry not rerolled")),Err(Refusal::OtherSpecies)));
    let mut denied=CrossBudget::new(e,Counts{global:11,local:11},Counts{global:0,local:0}).unwrap();
    assert!(matches!(denied.begin(origin,515,|_|panic!("monster cap")),Err(Refusal::SelectedCap)));
    let mut mobs=Vec::new();let mut group=budget.begin(origin,515,|n|{assert_eq!(n,3);Some(2)}).ok().unwrap();assert_eq!(group.left(),3);
    assert!(!group.member(&w,&mut mobs,&[],at,931001,|_|true,|n|{assert_eq!(n,3);Some(0)}));assert_eq!(group.left(),3);
    let body=vehicle::body(ocelot_site::site(&w,at,false,|_|true).unwrap(),0.30,0.70);
    assert!(!group.member(&w,&mut mobs,&[body],at,931001,|_|true,|_|panic!("other carrier collision")));
    assert!(group.member(&w,&mut mobs,&[],at,931001,|_|true,|n|{assert_eq!(n,3);Some(1)}));assert_eq!(group.left(),2);
    assert_eq!(mobs.len(),1);assert_eq!(mobs[0].kind,MobKind::Ocelot);drop(group);
    assert_eq!(budget.counts(),(Counts{global:0,local:0},Counts{global:2,local:2}));
    println!("OCELOT_CROSS_ADMISSION_OK actual_jungle=1 monster_cap11=1 creature_cap_already_full=1 actual_creature_increment=1 monster_unchanged=1 source_group=1 no_reroll=1 extra_collision=1");
}
