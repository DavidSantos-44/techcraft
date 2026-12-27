//! Local 1.21.1 CREATURE row admission and selected mycelium body site.
//! The source Mooshroom ground tag and raw light >8 were audited by
//! 52047948081; 4ea21f58's source receipt verifies red default and adult
//! dimensions. Full natural age/group finalization and Mushroom Fields
//! biome projection remain separate: this module never inserts mobs.
use crate::{armadillo_natural::SharedOrigin,block::{self,AIR},chunk::{ChunkPos,WORLD_HEIGHT},dimension::Dimension,math::{Aabb,IVec3,Vec3},
    mobs::{Mob,MobKind},mycelium_native as m,slime_biome_catalog::CreatureCatalog,slime_spawn::NaturalDraws,world::World};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Selected{Mooshroom,Other,Costed}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct GroupChoice{row:usize,attempts:u8,selected:Selected}
impl GroupChoice{
    pub(crate) fn row(self)->usize{self.row}
    pub(crate) fn attempts(self)->u8{self.attempts}
    pub(crate) fn selected(self)->Selected{self.selected}
}
/// Caller must have an actual Mushroom Fields projection; no comparison
/// of existing Ocean/Mountains height or terrain colors claims it.
/// An unsupported or costed row consumes its group draw and is never
/// rerolled into a Mooshroom.
pub(crate) fn choose_group(c:&CreatureCatalog,biome_key:&str,rng:&mut impl NaturalDraws)->Option<GroupChoice>{
    if biome_key!="mushroom_fields"{return None;}
    let b=c.biome(biome_key)?;if b.total_weight()==0{return None;}
    let (index,row)=b.choose(rng.bounded(b.total_weight())?)?;
    let width=u32::from(row.max-row.min)+1;let n=rng.bounded(width).filter(|&v|v<width)?;
    let selected=if b.has_cost(&row.id){Selected::Costed}else if row.id=="mooshroom"{Selected::Mooshroom}else{Selected::Other};
    Some(GroupChoice{row:index,attempts:row.min+n as u8,selected})
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct AdultSite{pub pos:Vec3,pub bounds:Aabb}
/// Actual resident geometry and source substrate/brightness. Only
/// known empty cells are accepted, and no spawn finalization is implied.
pub(crate) fn adult_site(w:&World,mobs:&[Mob],extra:&[Aabb],choice:GroupChoice,at:IVec3,sky_darken:u8,id:u64,
    origin:SharedOrigin,active:impl Fn(ChunkPos)->bool)->Option<AdultSite>{
    if choice.selected!=Selected::Mooshroom||w.dimension!=Dimension::Overworld||sky_darken>15
        ||at.y<=0||at.y>=WORLD_HEIGHT-1{return None;}
    let limit=i64::from(w.dimension.coord_limit());
    if i64::from(at.x).abs()>=limit||i64::from(at.z).abs()>=limit||!active(ChunkPos::from_world(at.x,at.z))||!origin.admits(at,&active){return None;}
    let below=at+IVec3::new(0,-1,0);let head=at+IVec3::new(0,1,0);
    if [below,at,head].into_iter().any(|p|!w.is_resident(p)){return None;}
    let substrate=w.get_block(below);
    if m::snowy(substrate).is_none()||!block::is_full_cube(substrate)||w.get_block(at)!=AIR||w.get_block(head)!=AIR{return None;}
    let(sky,light)=w.get_light(at);if sky.saturating_sub(sky_darken).max(light)<=8{return None;}
    let pos=Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
    let body=Mob::new(MobKind::MooshroomRed,pos,id);
    let bounds=body.aabb();
    if crate::physics::aabb_collides(w,bounds)||mobs.iter().any(|v|v.id==body.id||(v.health>0.&&bounds.intersects(v.aabb())))||extra.iter().any(|b|b.intersects(bounds)){return None;}
    Some(AdultSite{pos,bounds})
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{chunk::{Chunk,ChunkPos},block::{DIRT,STONE,GRASS}};
    const V:&[u8]=br#"{"id":"1.21.1"}"#;
    // Deliberately authored fixture numbers, not embedded source biome.
    const ROW:&[u8]=br#"{"spawners":{"creature":[{"type":"minecraft:mooshroom","weight":2,"minCount":4,"maxCount":8},{"type":"minecraft:qa_unknown","weight":3,"minCount":1,"maxCount":1},{"type":"minecraft:mooshroom","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{"minecraft:qa_unknown":{"charge":1,"energy_budget":2}}}"#;
    fn catalog()->CreatureCatalog{CreatureCatalog::bake(V,[("data/minecraft/worldgen/biome/mushroom_fields.json".into(),ROW.to_vec())]).unwrap()}
    struct Script{draws:std::collections::VecDeque<(u32,u32)>,seen:Vec<u32>}
    impl Script{fn new(v:impl IntoIterator<Item=(u32,u32)>)->Self{Self{draws:v.into_iter().collect(),seen:vec![]}}}
    impl NaturalDraws for Script{
        fn unit(&mut self)->Option<f32>{panic!("no float draw in weighted entry/group selection")}
        fn bounded(&mut self,n:u32)->Option<u32>{self.seen.push(n);let(k,v)=self.draws.pop_front()?;assert_eq!(k,n);Some(v)}
    }
    #[test]
    fn mooshroom_natural_site_weighted_no_reroll_and_exact_group(){
        let c=catalog();let mut r=Script::new([(6,0),(5,4)]);
        let q=choose_group(&c,"mushroom_fields",&mut r).unwrap();assert_eq!((q.row(),q.attempts(),q.selected()),(0,8,Selected::Mooshroom));assert_eq!(r.seen,[6,5]);
        let mut r=Script::new([(6,3),(1,0)]);let q=choose_group(&c,"mushroom_fields",&mut r).unwrap();assert_eq!((q.row(),q.attempts(),q.selected()),(1,1,Selected::Costed));assert_eq!(r.seen,[6,1]);
        let mut r=Script::new([(6,5),(1,0)]);let q=choose_group(&c,"mushroom_fields",&mut r).unwrap();assert_eq!((q.row(),q.attempts(),q.selected()),(2,1,Selected::Mooshroom));
        let mut r=Script::new([]);assert!(choose_group(&c,"plains",&mut r).is_none());assert!(r.seen.is_empty());
        let mut r=Script::new([(6,6)]);assert!(choose_group(&c,"mushroom_fields",&mut r).is_none());
        println!("MOOSHROOM_CREATURE_GROUP_OK fixture_weighted=1 duplicate_entry_distinct=1 group_draw_once=1 costed_no_reroll=1 unknown_biome_no_draw=1");
    }
    #[test]
    fn mooshroom_natural_site_actual_mycelium_light_and_body_clearance(){
        let c=catalog();let mut r=Script::new([(6,0),(5,0)]);let choice=choose_group(&c,"mushroom_fields",&mut r).unwrap();
        let cp=ChunkPos::new(-3,7);let mut w=World::new(73);w.insert_chunk(Chunk::new(cp));let(x,z)=cp.origin();
        let at=IVec3::new(x+8,220,z+8);let under=at+IVec3::new(0,-1,0);let head=at+IVec3::new(0,1,0);let pos=Vec3::new(at.x as f32+0.5,220.,at.z as f32+0.5);
        let origin=SharedOrigin{player:pos+Vec3::new(35.,0.,0.),spawn:at+IVec3::new(0,0,35),origin:cp};
        let candidate=|w:&World,sky:u8,mobs:&[Mob],extra:&[Aabb]|adult_site(w,mobs,extra,choice,at,sky,123,origin,|p|p==cp);
        w.set_block_quiet(under,m::DRY);w.relight_area(cp);
        let site=candidate(&w,0,&[],&[]).unwrap();assert_eq!(site.pos,pos);
        assert!((site.bounds.max.x-site.bounds.min.x-0.9).abs()<0.0001);assert!((site.bounds.max.y-site.bounds.min.y-1.4).abs()<0.0001);
        assert!(candidate(&w,15,&[],&[]).is_none());
        for bad in [DIRT,GRASS]{w.set_block_quiet(under,bad);assert!(candidate(&w,0,&[],&[]).is_none());}
        w.set_block_quiet(under,m::DRY);w.set_block_quiet(head,STONE);assert!(candidate(&w,0,&[],&[]).is_none());w.set_block_quiet(head,AIR);w.relight_area(cp);
        let other=Mob::new(MobKind::Cow,pos,125);assert!(candidate(&w,0,&[other],&[]).is_none());assert!(candidate(&w,0,&[],&[site.bounds]).is_none());
        assert!(adult_site(&w,&[],&[],choice,at,0,123,origin,|_|false).is_none());
        let near=SharedOrigin{player:pos, ..origin};assert!(adult_site(&w,&[],&[],choice,at,0,123,near,|_|true).is_none());
        assert_eq!(w.chunk_count(),1);assert_eq!(w.get_block(at),AIR);
        println!("MOOSHROOM_NATURAL_SITE_OK actual_mycelium=1 brightness=1 exact_adult_body=1 dirt_grass_dark_head_collision_refused=6 no_load=1 no_insertion=1");
    }
}
