//! Native, dimension-local composter records for ordinary worlds.
//! Same approved State solver as P, but no room seed, marker or global
//! clock. This feature is not enrolled into the normal desktop binary
//! until App interactions, meshing, hopper integration and acceptance.
use crate::{block::COMPOSTER,composter::{State,PlayerUse,ManualExtract,ExtractRolls,Attempt,HopperInput,HopperOutput},
    chunk::{ChunkPos,WORLD_HEIGHT},drops::DroppedItem,item::{ItemRegistry,ItemStack},math::IVec3,world::World};
use std::collections::{BTreeMap,BTreeSet};
pub(crate) const LIMIT:usize=65_536;
type Key=(i32,i32,i32);
fn key(p:IVec3)->Key{(p.x,p.y,p.z)}
fn pos((x,y,z):Key)->IVec3{IVec3::new(x,y,z)}
fn valid_pos(p:IVec3)->bool{
    let limit=crate::dimension::WORLD_LIMIT;
    p.x.abs_diff(0)<=limit as u32&&p.z.abs_diff(0)<=limit as u32&&(0..WORLD_HEIGHT).contains(&p.y)
}
fn existing(w:&World,p:IVec3)->bool{valid_pos(p)&&w.is_resident(p)&&w.get_block(p)==COMPOSTER}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub(crate) struct Book{
    rows:BTreeMap<Key,State>,
    pending:BTreeSet<Key>,
}
impl Book{
    pub(crate) fn remove(&mut self,p:IVec3){self.pending.remove(&key(p));self.rows.remove(&key(p));}
    fn put(&mut self,p:IVec3,s:State){
        if s.level()==0{self.remove(p);return;}
        self.rows.insert(key(p),s);
        if s.level()==7{self.pending.insert(key(p));}else{self.pending.remove(&key(p));}
    }
    pub(crate) fn rows(&self)->impl Iterator<Item=(IVec3,State)>+'_{
        self.rows.iter().map(|(&k,&v)|(pos(k),v))
    }
    pub(crate) fn is_empty(&self)->bool{self.rows.is_empty()}
    pub(crate) fn validate(&self,w:&World)->bool{
        self.rows.len()<=LIMIT
            &&self.rows().all(|(p,s)|s.level()>0&&existing(w,p)
                &&w.chunk(ChunkPos::from_world(p.x,p.z)).is_some_and(|c|c.edited))
            &&self.pending.iter().copied().eq(self.rows.iter().filter_map(|(&k,s)|(s.level()==7).then_some(k)))
    }
    pub(crate) fn restore(&mut self,w:&World,p:IVec3,s:State)->bool{
        if self.rows.len()>=LIMIT||self.rows.contains_key(&key(p))||s.level()==0||!existing(w,p)
            ||!w.chunk(ChunkPos::from_world(p.x,p.z)).is_some_and(|c|c.edited){return false;}
        self.put(p,s);true
    }
    fn state(&self,w:&World,p:IVec3)->Option<State>{
        existing(w,p).then(||self.rows.get(&key(p)).copied().unwrap_or_default())
    }
    fn begin(&self,w:&World,p:IVec3)->Option<State>{
        let s=self.state(w,p)?;
        if s.level()==0&&self.rows.len()>=LIMIT{return None;}
        Some(s)
    }
    fn commit(&mut self,w:&mut World,p:IVec3,before:State,after:State){
        if before.level()!=after.level(){
            assert!(w.composter_level_changed(p),"resident composter changed without a source");
        }
        self.put(p,after);
    }
}
impl World {
    pub fn common_composter_state(&self,p:IVec3)->Option<State>{self.common_composters.state(self,p)}
    pub fn common_composter_use(&mut self,p:IVec3,slot:&mut Option<ItemStack>,reg:&ItemRegistry,creative:bool,roll:impl FnOnce()->f64)->PlayerUse{
        let mut book=std::mem::take(&mut self.common_composters);
        let result=if let Some(before)=book.begin(self,p){
            let mut after=before;
            let r=after.player_use_item(self,p,slot,reg,false,creative,roll);
            book.commit(self,p,before,after);r
        }else{PlayerUse::Refused};
        self.common_composters=book;result
    }
    pub fn common_composter_extract(&mut self,p:IVec3,reg:&ItemRegistry,drops:&mut Vec<DroppedItem>,roll:impl FnOnce()->ExtractRolls)->ManualExtract{
        let mut book=std::mem::take(&mut self.common_composters);
        let result=if let Some(before)=book.state(self,p){
            let mut after=before;let r=after.player_use_empty(self,p,reg,drops,false,roll);
            book.commit(self,p,before,after);r
        }else{ManualExtract::Refused};
        self.common_composters=book;result
    }
    pub fn common_composter_hopper_in(&mut self,p:IVec3,face:IVec3,src:&mut Option<ItemStack>,reg:&ItemRegistry,roll:impl FnOnce()->f64)->Attempt {
        let mut book=std::mem::take(&mut self.common_composters);
        let result=if let Some(before)=book.begin(self,p){
            let mut after=before;
            let r=HopperInput::default().transfer(&mut after,self,p,face,src,reg,roll);
            book.commit(self,p,before,after);r
        }else{Attempt::Refused};
        self.common_composters=book;result
    }
    pub fn common_composter_hopper_out(&mut self,p:IVec3,face:IVec3,dst:&mut Option<ItemStack>,reg:&ItemRegistry)->bool{
        let mut book=std::mem::take(&mut self.common_composters);
        let result=if let Some(before)=book.state(self,p){
            let mut after=before;
            let r=HopperOutput::default().transfer(&mut after,self,p,face,dst,reg);
            book.commit(self,p,before,after);r
        }else{false};
        self.common_composters=book;result
    }
    /// An externally supplied game tick and membership of the simulation
    /// set, not frame count or loaded terrain count. Cold edited chunks
    /// retain records without generating anything or advancing timers.
    pub fn common_composter_tick(&mut self,mut active:impl FnMut(ChunkPos)->bool)->Vec<IVec3>{
        let mut book=std::mem::take(&mut self.common_composters);
        let mut ready=Vec::new();
        let pending=book.pending.iter().copied().collect::<Vec<_>>();
        for k in pending{
            let p=pos(k);
            if !active(ChunkPos::from_world(p.x,p.z))||!self.is_resident(p){continue;}
            let Some(before)=book.state(self,p)else{book.remove(p);continue;};
            let mut after=before;
            if after.tick(){ready.push(p);}
            book.commit(self,p,before,after);
        }
        self.common_composters=book;ready
    }
}

#[cfg(all(test,feature="qa-composter-common-shape"))]
#[test]
fn composter_common_native_shapes_and_comparators(){
    use crate::{block::{STONE,comparator_block,comparator_state,facing_offset},item::{ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL},
        math::Vec3,raycast::raycast_selection,redstone::Redstone};
    let mut w=World::new(91);
    let reg=ItemRegistry::new();let mut r=Redstone::new();
    for facing in 0..4{
        let p=IVec3::new(3+facing as i32*5,150,9);
        let(dx,dz)=facing_offset(facing);
        let c=p+IVec3::new(dx,0,dz);
        w.set_block_quiet(p+IVec3::new(0,-1,0),STONE);
        w.set_block_quiet(c+IVec3::new(0,-1,0),STONE);
        w.set_block_quiet(p,COMPOSTER);
        w.set_block_quiet(c,comparator_block(facing,false,0));
        let expected=crate::composter_shape::collision(p).to_vec();
        let output=|w:&World|comparator_state(w.get_block(c)).unwrap().output;
        let mut slot=Some(ItemStack::new(&reg,ITEM_PUMPKIN_PIE,7));
        for level in 0..=8{
            let ray=raycast_selection(&w,Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5),Vec3::new(0.,-1.,0.),3.).unwrap();
            assert_eq!(ray.block,p);
            assert_eq!(ray.normal,IVec3::new(0,1,0));
            assert!((ray.distance-(2.-crate::composter_shape::fill_top(level).unwrap())).abs()<1e-5);
            assert_eq!(w.collision_boxes(p),expected);
            r.notify(p);r.notify(c);
            for _ in 0..3{r.tick(&mut w,0.05);}
            assert_eq!(output(&w),level);
            if level<7{
                assert!(matches!(w.common_composter_use(p,&mut slot,&reg,false,||0.),PlayerUse::Success{raised:Some(true),..}));
            }else if level==7{
                for _ in 0..20{w.common_composter_tick(|_|true);}
            }
        }
        assert!(slot.is_none());
        let mut dest=None;assert!(w.common_composter_hopper_out(p,IVec3::new(0,-1,0),&mut dest,&reg));
        assert_eq!(dest,Some(ItemStack::new(&reg,ITEM_BONE_MEAL,1)));
        r.notify(p);for _ in 0..3{r.tick(&mut w,0.05);}
        assert_eq!(output(&w),0);
    }
    println!("COMPOSTER_COMMON_SHAPE_SIGNAL_OK facings=4 levels=9 rays=36 collision_constant=1 comparator_reset=4 native_world=1");
}
