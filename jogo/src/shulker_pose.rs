//! Direction/state identified by the voxel; UP retains the legacy ID
//! and signed SHK archives keep the existing location/ownership bytes.
use crate::{block::{BlockId,SHULKER_BOX_QA},math::{Aabb,IVec3,Vec3},world::World};
pub const NORTH:BlockId=BlockId(941);
pub const SOUTH:BlockId=BlockId(942);
pub const EAST:BlockId=BlockId(943);
pub const WEST:BlockId=BlockId(944);
pub const DOWN:BlockId=BlockId(945);
pub const UP:u8=4;
#[cfg(feature="experimental-shulker-lid")]
pub(crate) const QA_MODEL_CAP:usize=64;
pub const IDS:[BlockId;6]=[NORTH,SOUTH,EAST,WEST,SHULKER_BOX_QA,DOWN];

pub fn face(id:BlockId)->Option<u8>{
    match id{NORTH=>Some(0),SOUTH=>Some(1),EAST=>Some(2),WEST=>Some(3),SHULKER_BOX_QA=>Some(4),DOWN=>Some(5),_=>None}
}
pub fn is_box(id:BlockId)->bool{face(id).is_some()}
pub fn block(facing:u8)->Option<BlockId>{IDS.get(facing as usize).copied()}
pub fn from_normal(n:IVec3)->Option<u8>{(0..6).find(|&f|crate::observer::offset(f)==n)}
/// Java DirectionalPlaceContext receives the machine facing as its
/// clicked face only when the block immediately below the target is AIR.
pub fn planned_dispenser_face(world:&World,machine:IVec3,facing:u8)->Option<(IVec3,u8)>{
    block(facing)?;
    let target=machine+crate::observer::offset(facing);
    let below=target+IVec3::new(0,-1,0);
    if !world.is_resident(machine)||!world.is_resident(target)||!world.is_resident(below){return None;}
    Some((target,if world.get_block(below).is_air(){facing}else{UP}))
}
/// Java's AABB delta operation uses the unscaled min/max of its progress
/// arguments; callers explicitly choose half-progress for body geometry.
pub fn delta_local(facing:u8,from:f32,to:f32)->Option<([f64;3],[f64;3])>{
    block(facing)?;
    if !from.is_finite()||!to.is_finite()||!(-1.0..=1.0).contains(&from)||!(-1.0..=1.0).contains(&to){return None;}
    let n=crate::observer::offset(facing);let dir=[n.x,n.y,n.z];
    let near=f64::from(from.min(to));let far=f64::from(from.max(to));
    let mut lo=[0.;3];let mut hi=[1.;3];
    for axis in 0..3{match dir[axis]{1=>{lo[axis]+=1.+near;hi[axis]+=far;},-1=>{lo[axis]-=far;hi[axis]-=1.+near;},_=>{}}}
    Some((lo,hi))
}
pub fn world_bounds(p:IVec3,b:([f64;3],[f64;3]))->Aabb{
    let coord=[p.x,p.y,p.z];
    let v=|a:[f64;3]|Vec3::new((f64::from(coord[0])+a[0])as f32,(f64::from(coord[1])+a[1])as f32,(f64::from(coord[2])+a[2])as f32);
    Aabb{min:v(b.0),max:v(b.1)}
}
pub fn body(p:IVec3,facing:u8,progress:f32)->Option<Aabb>{
    if !(0.0..=1.0).contains(&progress){return None;}
    Some(world_bounds(p,delta_local(facing,-1.,0.5*progress)?))
}
pub fn clearance(p:IVec3,facing:u8)->Option<Aabb>{
    let (mut lo,mut hi)=delta_local(facing,0.,0.5)?;
    for i in 0..3{lo[i]+=1e-6;hi[i]-=1e-6;}
    Some(world_bounds(p,(lo,hi)))
}
pub fn clear_blocks(world:&World,p:IVec3,facing:u8)->bool{
    let Some(b)=clearance(p,facing)else{return false;};
    let target=p+crate::observer::offset(facing);
    world.is_resident(p)&&world.is_resident(target)&&!crate::physics::aabb_collides(world,b)
}
/// Exact cardinal basis equivalent to Java's Direction.getRotation()
/// applied to the canonical UP model. Positive local Y is lid travel.
pub fn rotate(facing:u8,v:Vec3)->Option<Vec3>{
    Some(match facing{
        0=>Vec3::new(-v.x,-v.z,-v.y),1=>Vec3::new(v.x,-v.z,v.y),
        2=>Vec3::new(v.y,-v.z,-v.x),3=>Vec3::new(-v.y,-v.z,v.x),
        4=>v,5=>Vec3::new(v.x,-v.y,-v.z),_=>return None
    })
}

#[cfg(feature="experimental-shulker-lid")]
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub(crate) struct LidMotion{pub previous:f32,pub current:f32,pub opening:bool}
#[cfg(feature="experimental-shulker-lid")]
impl LidMotion{
    pub fn interpolated(self,alpha:f32)->f32{self.previous+(self.current-self.previous)*alpha.clamp(0.,1.)}
    fn tick(&mut self,blocked:bool){
        self.previous=self.current;
        if self.opening {
            if !blocked{self.current=(self.current+0.1).min(1.);}
        }else{self.current=(self.current-0.1).max(0.);}
    }
}
#[cfg(feature="experimental-shulker-lid")]
#[derive(Debug,Default)]
pub(crate) struct LidStates{
    rows:std::collections::HashMap<IVec3,LidMotion>,
    elapsed:f64,
}
#[cfg(feature="experimental-shulker-lid")]
impl LidStates{
    pub fn is_empty(&self)->bool{self.rows.is_empty()}
    pub fn moving(&self)->bool{self.rows.values().any(|s|!s.opening||s.current!=1.||s.previous!=1.)}
    pub fn get(&self,p:IVec3)->Option<LidMotion>{self.rows.get(&p).copied()}
    pub fn positions(&self)->impl Iterator<Item=IVec3>+'_ {self.rows.keys().copied()}
    pub fn remove(&mut self,p:IVec3){self.rows.remove(&p);}
    pub fn remove_chunk(&mut self,chunk:crate::chunk::ChunkPos){self.rows.retain(|p,_|crate::chunk::ChunkPos::from_world(p.x,p.z)!=chunk);}
    pub fn set_open(&mut self,p:IVec3,open:bool){
        if open{self.rows.entry(p).or_default().opening=true;}
        else if let Some(row)=self.rows.get_mut(&p){row.opening=false;}
    }
    pub fn alpha(&self)->f32{(self.elapsed/0.05).clamp(0.,1.)as f32}
    pub fn advance(&mut self,dt:f32,blocked:&std::collections::HashSet<IVec3>){
        if self.rows.is_empty(){self.elapsed=0.;return;}
        if !dt.is_finite()||dt<=0.{return;}
        self.elapsed+=f64::from(dt.min(0.1));
        while self.elapsed>=0.05{
            self.elapsed-=0.05;
            for (&p,row) in &mut self.rows{row.tick(blocked.contains(&p));}
            self.rows.retain(|_,row|row.opening||row.current>0.||row.previous>0.);
        }
        if self.rows.is_empty(){self.elapsed=0.;}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::block::{AIR,STONE,WATER,STONE_SLAB_TOP,STONE_SLAB_BOTTOM,BlockRegistry};
    #[test]
    fn directional_shulker_ids_and_real_targets_proof(){
        let registry=BlockRegistry::new();let p=IVec3::new(8,160,8);let mut w=World::new(781);
        w.set_block_quiet(p,STONE);
        for x in 6..=10{for y in 158..=162{for z in 6..=10{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
        assert_eq!(block(UP),Some(SHULKER_BOX_QA));assert!(block(6).is_none());
        for (face,id) in IDS.into_iter().enumerate(){
            let face=face as u8;assert_eq!(super::face(id),Some(face));assert_eq!(registry.get(id),registry.get(SHULKER_BOX_QA));
            let d=crate::observer::offset(face);assert_eq!(from_normal(d),Some(face));
            let front=p+d;let below=front+IVec3::new(0,-1,0);
            for (below_block,expected) in [(AIR,face),(STONE,UP),(WATER,UP)]{
                w.set_block_quiet(below,below_block);
                assert_eq!(planned_dispenser_face(&w,p,face),Some((front,expected)));
            }
            w.set_block_quiet(below,AIR);
            w.set_block_quiet(p,id);
            assert!(clear_blocks(&w,p,face));w.set_block_quiet(front,STONE);
            assert!(!clear_blocks(&w,p,face));
            for (slab,open) in [(STONE_SLAB_BOTTOM,face==5),(STONE_SLAB_TOP,face==4)]{
                w.set_block_quiet(front,slab);assert_eq!(clear_blocks(&w,p,face),open);
            }
            w.set_block_quiet(front,AIR);
            let n=rotate(face,Vec3::new(0.,1.,0.)).unwrap();
            assert_eq!(n,Vec3::new(d.x as f32,d.y as f32,d.z as f32));
            let x=rotate(face,Vec3::new(1.,0.,0.)).unwrap();let z=rotate(face,Vec3::new(0.,0.,1.)).unwrap();
            assert_eq!(x.cross(n),z);
        }
        assert!(planned_dispenser_face(&w,p,6).is_none());assert!(body(p,4,f32::NAN).is_none());
        println!("DIRECTIONAL_SHULKER_IDS_OK directions=6 reserved=5 legacy_up=565 targets=18 real_shapes=24 cardinal_basis=6");
    }
}

#[cfg(test)]
mod archive_tests{
    use super::*;
    use crate::{item::{ItemRegistry,ItemStack,ITEM_SHULKER_BOX,ITEM_DIAMOND},shulker_box::{ShulkerBoxes,BoxOwner,BoxAnchor},save::{self,PlayerSave,shulker_box_profile,shulker_box_archive},survival::SurvivalState};
    use std::collections::HashMap;
    #[test]
    fn directional_shulker_up_exact_old_bytes(){
        let items=ItemRegistry::new();let mut world=World::new(941);
        let p=IVec3::new(8,160,8);world.set_block_quiet(p,crate::block::STONE);world.set_block_quiet(p,crate::block::AIR);
        let mut boxes=ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
        let mut stack=ItemStack::new(&items,ITEM_SHULKER_BOX,1);stack.shulker_box=Some(id);
        boxes.place_from_slot(&mut world,p,&mut Some(stack),&items).unwrap();
        let feet=Vec3::new(8.5,161.,8.5);let player=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
        let inner=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        let bytes=shulker_box_profile::seal(&inner,&boxes,&[],&items).unwrap();
        assert_eq!(bytes.len(),1125);
        assert_eq!(crate::updater::sha256_hex(&bytes),"891642b36c6b522c759a09861a0ef94731c14abb97c651203810fa4341d4cbff");
        println!("DIRECTIONAL_SHULKER_UP_LEGACY_OK bytes=1125 id=565 sha256_match=1");
    }
    #[test]
    fn directional_shulker_signed_archive_all_faces_and_legacy_rejection(){
        let items=ItemRegistry::new();let mut w=World::new(941);let mut boxes=ShulkerBoxes::default();let mut placed=Vec::new();
        for f in 0..6u8{
            let p=IVec3::new(3+(f/3)as i32*4,160,3+(f%3)as i32*4);
            w.set_block_quiet(p,crate::block::STONE);w.set_block_quiet(p,crate::block::AIR);
            let id=boxes.create_packed().unwrap();let mut packed=ItemStack::new(&items,ITEM_SHULKER_BOX,1);packed.shulker_box=Some(id);
            let stash=Some(ItemStack::new(&items,ITEM_DIAMOND,f+1));boxes.records.get_mut(&id).unwrap().chest.slots[26]=stash;
            assert_eq!(boxes.place_from_slot_facing(&mut w,p,f,&mut Some(packed),&items).unwrap(),id);
            assert_eq!(w.get_block(p),block(f).unwrap());placed.push((p,f,id,stash));
        }
        let feet=Vec3::new(8.5,161.,8.5);let player=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
        let inner=save::game_to_bytes(&w,Some(&player),&HashMap::new());
        let data=shulker_box_profile::seal(&inner,&boxes,&[],&items).unwrap();
        assert_eq!(save::save_version_of(&data),Some(36));assert!(save::game_from_bytes(&data).is_err());
        let claims=placed.iter().map(|&(pos,_,id,_)|(id,BoxOwner::Placed(BoxAnchor{dimension:w.dimension,pos}))).collect::<Vec<_>>();
        let archive=shulker_box_archive::encode(&boxes,claims.iter().copied()).unwrap();
        // Old reader recognizes only ID565 in its bind_dimension scan;
        // the same archive validator must reject its incomplete claim list.
        let legacy_claims=claims.iter().copied().filter(|(_,owner)|match owner{BoxOwner::Placed(a)=>w.get_block(a.pos)==SHULKER_BOX_QA,_=>false});
        assert!(shulker_box_archive::decode(&archive,legacy_claims,&items).is_err());
        let (mut model,mut boxes)=shulker_box_profile::open(&data,&items).unwrap();
        for &(p,f,id,stash) in &placed{assert_eq!(model.world.get_block(p),block(f).unwrap());assert_eq!(boxes.contents(id).unwrap().slots[26],stash);}
        let roundtrip=save::game_to_bytes(&model.world,model.player.as_ref(),&HashMap::new());
        assert_eq!(shulker_box_profile::seal(&roundtrip,&boxes,&[],&items).unwrap(),data);
        let (p,_f,id,stash)=placed[5];let drop=boxes.break_into_drop(&mut model.world,p,&items).unwrap();assert_eq!(drop.stack.shulker_box,Some(id));
        assert_eq!(boxes.owner(id),Some(BoxOwner::Packed));model.world.set_drop_records(&[drop],&items).unwrap();
        let bindings=shulker_box_profile::collect_bindings(model.player.as_ref().unwrap(),[(&model.world,&model.chests)]).unwrap();
        let moved=save::game_to_bytes(&model.world,model.player.as_ref(),&HashMap::new());
        let signed=shulker_box_profile::seal(&moved,&boxes,&bindings,&items).unwrap();
        let (loaded,boxes)=shulker_box_profile::open(&signed,&items).unwrap();
        assert_eq!(loaded.world.get_block(p),crate::block::AIR);assert_eq!(loaded.world.drop_records(),&[drop]);assert_eq!(boxes.contents(id).unwrap().slots[26],stash);
        println!("DIRECTIONAL_SHULKER_ARCHIVE_OK faces=6 bytes_reencode=1 legacy_claims_rejected=1 normal_refused=1 break=1 reopens=2");
    }
}
