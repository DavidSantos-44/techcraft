//! Observador: face sensora oposta à saída, estado na célula e prazo
//! de pulso localizado. Eventos vêm das edições reais, nunca da fila
//! genérica de revalidação de vizinhança / entrada de chunk.
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::{block::BlockId, math::{IVec3,Vec3}};
use crate::chunk::{Chunk,CHUNK_SIZE,WORLD_HEIGHT,SECTION_HEIGHT};

pub const FIRST: BlockId = BlockId(634);
pub const LAST: BlockId = BlockId(645);
pub const DELAY_US: u64 = 100_000;
pub const MAX_RECORDS: usize = 1_000_000;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State { pub facing:u8, pub powered:bool }

pub fn state(id: BlockId) -> Option<State> {
    let d=id.0.checked_sub(FIRST.0)?;
    (d<12).then_some(State {facing:(d/2) as u8,powered:d&1!=0})
}
pub fn block(facing:u8,powered:bool)->BlockId {
    BlockId(FIRST.0+u16::from(facing%6)*2+u16::from(powered))
}
/// Face sensora. 0/1 Z, 2/3 X, 4/5 Y.
pub fn offset(facing:u8)->IVec3 {
    match facing {0=>IVec3::new(0,0,-1),1=>IVec3::new(0,0,1),2=>IVec3::new(1,0,0),
        3=>IVec3::new(-1,0,0),4=>IVec3::new(0,1,0),_=>IVec3::new(0,-1,0)}
}
pub fn placement(look:Vec3)->BlockId {
    let facing=if look.y.abs()>look.x.abs().max(look.z.abs()) {
        if look.y>0. {5}else{4}
    } else {crate::block::facing_from_look(look)^1};
    block(facing,false)
}
pub fn output_to(id:BlockId,source:IVec3,target:IVec3)->u8 {
    state(id).filter(|s|s.powered&&source+offset(s.facing^1)==target).map_or(0, |_|15)
}
pub fn face_tile(id:BlockId,axis:usize,sign:i32)->Option<u16> {
    use crate::texture::*;
    let s=state(id)?;
    let n=offset(s.facing);
    let c=[n.x,n.y,n.z];
    Some(if c[axis]==sign {TILE_OBSERVER_FRONT}
        else if c[axis]==-sign {if s.powered{TILE_OBSERVER_BACK_ON}else{TILE_OBSERVER_BACK}}
        else if axis==1||s.facing>=4&&axis==2 {TILE_OBSERVER_TOP}
        else {TILE_OBSERVER_SIDE})
}

/// A carga consulta somente as seções com IDs possivelmente novos. Nada
/// é enfileirado; o save fornece os prazos pendentes separadamente.
pub(crate) fn positions(chunk:&Chunk)->impl Iterator<Item=IVec3>+'_ {
    let (ox,oz)=chunk.pos.origin();
    chunk.section_summaries().iter().enumerate().filter(|(_,s)|s.has_unknown_id || s.id_mask.get(9).is_some_and(|w|w&(!0u64<<58)!=0) || s.id_mask.get(10).is_some_and(|w|w&0x3f!=0))
        .flat_map(move |(sec,_)|{
            let y0=sec as i32*SECTION_HEIGHT;
            (y0..(y0+SECTION_HEIGHT).min(WORLD_HEIGHT)).flat_map(move |y|
                (0..CHUNK_SIZE).flat_map(move |z|
                    (0..CHUNK_SIZE).filter_map(move |x|state(chunk.get(x,y,z)).map(|_|IVec3::new(ox+x,y,oz+z)))))
        })
}

#[derive(Default,Debug)]
pub(crate) struct ObserverQueue {
    poses: HashSet<IVec3>,
    pub(crate) dirty_outputs:HashSet<IVec3>,
    pending: HashMap<IVec3,u64>,
    deadlines: BTreeSet<(u64,i32,i32,i32)>,
    seconds:f64,
}
impl ObserverQueue {
    pub fn is_empty(&self)->bool {self.poses.is_empty()}
    pub fn contains(&self,p:IVec3)->bool {self.poses.contains(&p)}
    fn now(&self)->u64 {(self.seconds*1_000_000.).round() as u64}
    pub fn insert(&mut self,p:IVec3){self.poses.insert(p);}
    pub fn remove(&mut self,p:IVec3){self.poses.remove(&p);self.cancel(p);}
    fn cancel(&mut self,p:IVec3){
        if let Some(at)=self.pending.remove(&p){self.deadlines.remove(&(at,p.x,p.y,p.z));}
    }
    pub fn schedule(&mut self,p:IVec3) {
        if self.contains(p)&&!self.pending.contains_key(&p){
            let at=self.now().saturating_add(DELAY_US);
            self.pending.insert(p,at);self.deadlines.insert((at,p.x,p.y,p.z));
        }
    }
    pub fn advance(&mut self,dt:f32){
        if self.pending.is_empty(){self.seconds=0.;return;}
        if dt.is_finite()&&dt>0.{self.seconds+=f64::from(dt);}
    }
    pub fn take_due(&mut self)->Option<IVec3>{
        let &(at,x,y,z)=self.deadlines.first()?;
        if self.now()<at{return None;}
        let p=IVec3::new(x,y,z);
        self.cancel(p);
        Some(p)
    }
    /// Determinístico, inclusive depois de reabrir no meio de um pulso.
    pub fn records(&self)->impl Iterator<Item=(IVec3,u32)>+'_{
        let now=self.now();
        self.pending.iter().map(move |(&p,&at)|(p,at.saturating_sub(now).min(DELAY_US) as u32))
    }
    pub fn restore(&mut self,p:IVec3,remaining:u32)->bool{
        if !self.contains(p)||self.pending.contains_key(&p)||u64::from(remaining)>DELAY_US {return false;}
        let at=self.now()+u64::from(remaining);
        self.pending.insert(p,at);self.deadlines.insert((at,p.x,p.y,p.z));true
    }
    pub fn valid(&self,get:impl Fn(IVec3)->BlockId)->bool{
        self.pending.len()<=MAX_RECORDS&&self.poses.iter().all(|&p|state(get(p)).is_some_and(|s|!s.powered||self.pending.contains_key(&p)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block::{AIR,STONE,DIRT,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,wire_block},redstone::{Redstone,power_at},world::World};
    fn powered(w:&World,p:IVec3)->bool{state(w.get_block(p)).unwrap().powered}
    fn t(r:&mut Redstone,w:&mut World){r.tick(w,0.05);}

    #[test]
    fn observer_six_faces_exact_edges_and_coalescing(){
        let p=IVec3::new(8,150,8);
        for face in 0..6{
            let mut w=World::new(21);let mut r=Redstone::new();
            let front=p+offset(face);let back=p+offset(face^1);
            w.set_block_quiet(p,block(face,false));
            w.set_block_quiet(back,REDSTONE_LAMP_OFF);
            // Colocação / notificação genérica nunca arma por si só.
            r.notify(front);r.notify(p);for _ in 0..4{t(&mut r,&mut w)}
            assert!(!powered(&w,p));
            for s in (0..6).filter(|&s|s!=face&&s!=(face^1)){
                w.set_block_quiet(p+offset(s),DIRT);r.notify(p+offset(s));
            }
            for _ in 0..4{t(&mut r,&mut w)}
            assert!(!powered(&w,p));
            w.set_block_quiet(front,DIRT);
            t(&mut r,&mut w);assert!(!powered(&w,p));
            // Voltar antes do pulso não cancela seu prazo.
            w.set_block_quiet(front,AIR);
            t(&mut r,&mut w);assert!(powered(&w,p));
            for output in 0..6{
                assert_eq!(output_to(w.get_block(p),p,p+offset(output)),if output==face^1{15}else{0});
            }
            assert_eq!(w.get_block(back),REDSTONE_LAMP_ON);
            w.set_block_quiet(front,STONE);
            t(&mut r,&mut w);assert!(powered(&w,p));
            w.set_block_quiet(front,AIR);
            t(&mut r,&mut w);assert!(!powered(&w,p));assert_eq!(w.get_block(back),REDSTONE_LAMP_OFF);
            for _ in 0..5{t(&mut r,&mut w)}
            assert!(!powered(&w,p));assert_eq!(power_at(&w,back),0);
        }
        println!("OBSERVER_TIMING_OK faces=6 delay=2 pulse=2 coalesce=1 no_false=1");
    }

    #[test]
    fn observer_strong_power_through_cube_and_break(){
        let p=IVec3::new(8,150,8);
        for face in 0..6{
            let mut w=World::new(22);let mut r=Redstone::new();
            let front=p+offset(face);let back=p+offset(face^1);
            let terminal=back+offset(face^1);
            w.set_block_quiet(p,block(face,false));w.set_block_quiet(back,STONE);
            w.set_block_quiet(terminal,REDSTONE_LAMP_OFF);w.set_block_quiet(front,DIRT);
            t(&mut r,&mut w);t(&mut r,&mut w);
            assert_eq!(w.get_block(terminal),REDSTONE_LAMP_ON,"face {face}");
            assert_eq!(power_at(&w,terminal),15);
            w.set_block_quiet(p,AIR);r.notify(p);r.tick(&mut w,0.);
            assert_eq!(w.get_block(terminal),REDSTONE_LAMP_OFF,"face {face}");
        }
        // A saída para pó no mesmo nível propaga 15, o outro lado não.
        let mut w=World::new(23);let mut r=Redstone::new();
        w.set_block_quiet(p,block(0,false));
        let wire=p+offset(1);w.set_block_quiet(wire,wire_block(0));
        w.set_block_quiet(wire+offset(5),STONE);w.set_block_quiet(p+offset(0),DIRT);
        t(&mut r,&mut w);t(&mut r,&mut w);
        assert_eq!(crate::block::wire_power(w.get_block(wire)),Some(15));
        println!("OBSERVER_STRONG_OK faces=6 break=6 wire=15");
    }

    #[test]
    fn observer_save_pending_and_on_then_idle_and_cold_border(){
        use crate::{save,chunk::ChunkPos};
        let p=IVec3::new(15,150,8);let front=p+offset(2);
        let mut w=World::new(17);let mut r=Redstone::new();
        w.set_block_quiet(p,block(2,false));
        let border=ChunkPos::from_world(front.x,front.z);
        let mut c=Chunk::new(border);c.set(0,150,8,DIRT);
        w.insert_chunk(c.clone());r.revalidate_powered_rails(&w,border);for _ in 0..4{t(&mut r,&mut w)}
        assert!(!powered(&w,p));
        w.remove_chunk(border);w.insert_chunk(c);r.revalidate_powered_rails(&w,border);
        for _ in 0..4{t(&mut r,&mut w)}assert!(!powered(&w,p));
        w.set_block_quiet(front,STONE);t(&mut r,&mut w);
        let bytes=save::world_to_bytes(&w);
        assert_eq!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_OBSERVER));
        w=save::world_from_bytes(&bytes).unwrap();r=Redstone::new();
        assert_eq!(save::world_to_bytes(&w),bytes);
        assert!(!powered(&w,p));t(&mut r,&mut w);assert!(powered(&w,p));
        t(&mut r,&mut w);
        let bytes=save::world_to_bytes(&w);
        w=save::world_from_bytes(&bytes).unwrap();r=Redstone::new();
        assert_eq!(save::world_to_bytes(&w),bytes);
        assert!(powered(&w,p));t(&mut r,&mut w);assert!(!powered(&w,p));
        for _ in 0..8{t(&mut r,&mut w)}assert!(!powered(&w,p));
        let bytes=save::world_to_bytes(&w);
        w=save::world_from_bytes(&bytes).unwrap();
        assert_eq!(save::world_to_bytes(&w),bytes);
        // Save sem observador não recebe rodapé novo.
        let old=save::world_to_bytes(&World::new(17));
        assert_ne!(save::save_version_of(&old),Some(save::SAVE_VERSION_OBSERVER));
        assert_eq!(old,save::world_to_bytes(&save::world_from_bytes(&old).unwrap()));
        println!("OBSERVER_SAVE_OK wait=1 on=1 idle=1 cold=2 legacy=1");
    }

    #[test]
    fn observer_recipe_models_and_item_canonical(){
        use crate::{crafting::{recipes,CraftingGrid},item::{ItemRegistry,ItemStack,ITEM_COBBLESTONE,ITEM_REDSTONE,ITEM_QUARTZ,ITEM_OBSERVER},vanilla_model,texture};
        let items=ItemRegistry::new();let mut grid=CraftingGrid::new(3,3);
        let pattern=[ITEM_COBBLESTONE,ITEM_COBBLESTONE,ITEM_COBBLESTONE,ITEM_REDSTONE,ITEM_REDSTONE,ITEM_QUARTZ,ITEM_COBBLESTONE,ITEM_COBBLESTONE,ITEM_COBBLESTONE];
        for (i,item) in pattern.into_iter().enumerate(){grid.cells[i]=Some(ItemStack::new(&items,item,1));}
        assert_eq!(grid.craft_once(&recipes(),&items).unwrap().item,ITEM_OBSERVER);
        assert!(grid.cells.iter().all(|x|x.is_none()));
        let maps=vanilla_model::block_mappings();
        for face in 0..6{
            let p=offset(face);
            assert_eq!(state(placement(Vec3::new(-(p.x as f32),-(p.y as f32),-(p.z as f32)))).unwrap().facing,face);
            for power in [false,true]{
                let id=block(face,power);assert_eq!(items.item_for_block(id),Some(ITEM_OBSERVER));
                let m=maps.iter().find(|m|m.block==id).unwrap();
                assert_eq!(m.blockstate,"observer");
                let mut seen_front=0;let mut seen_back=0;
                for axis in 0..3{for sign in [-1,1]{
                    let tile=face_tile(id,axis,sign).unwrap();
                    if tile==texture::TILE_OBSERVER_FRONT{seen_front+=1}
                    if tile==if power{texture::TILE_OBSERVER_BACK_ON}else{texture::TILE_OBSERVER_BACK}{seen_back+=1;}
                }}
                assert_eq!((seen_front,seen_back),(1,1));
            }
        }
        println!("OBSERVER_REGISTRY_OK variants=12 recipe=1 faces=72 local_models=12");
    }
}
