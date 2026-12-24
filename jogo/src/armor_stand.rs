//! Armor stand, survival Java default (no arms, no command-only poses).
//! Official high-level interaction: https://www.minecraft.net/es-es/article/taking-inventory--armor-stand
//! Yarn Java 1.21.1 ArmorStandEntity equips using actual hit and held
//! stack. The exact hit-height intervals, pose offsets and break cadence
//! are candidates for original comparison, not claimed exact.
//! Item771 and outer save v74 reserved by root. No new BlockId.
use crate::{item::{ArmorSlot,ItemRegistry,ItemStack},math::{Aabb,IVec3,Vec3},world::World,dimension::Dimension,block::BlockId};

pub const QA_SEED:u64=74101;
pub const MAX_STANDS:usize=1024;
const MARKERS:[(IVec3,BlockId);3]=[
    (IVec3::new(1,140,1),crate::block::DIAMOND_BLOCK),
    (IVec3::new(2,140,1),crate::block::EMERALD_BLOCK),
    (IVec3::new(3,140,1),crate::block::GOLD_BLOCK),
];
pub fn mark_arena(w:&mut World){assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);for (p,id) in MARKERS{w.set_block_quiet(p,id);}}
pub fn qa_scope(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)}
pub const HEIGHT_QA:f32=1.975;
pub const WIDTH_QA:f32=0.5;
#[derive(Clone,Debug,PartialEq)]
pub struct Stand {
    pub pos:Vec3,
    /// All ordinary placements are sixteen discrete yaw steps.
    pub rotation:u8,
    pub armor:[Option<ItemStack>;4],
    /// Downward velocity only in this candidate; movement by pistons,
    /// water and slime will need their own verified integration.
    pub vertical:f32,
    pub hit_window:u8,
}
impl Stand{
    pub fn new(pos:Vec3,yaw:f32)->Option<Self>{
        if !pos.x.is_finite()||!pos.y.is_finite()||!pos.z.is_finite()||!yaw.is_finite(){return None;}
        let rotation=(((yaw+std::f32::consts::PI)*16./std::f32::consts::TAU).round()as i32).rem_euclid(16)as u8;
        Some(Self{pos,rotation,armor:[None;4],vertical:0.,hit_window:0})
    }
    /// Dispenser Java 1.21.1: EntityType spawn with align=false/invert=false
    /// at the front block, then Direction.toYRot. Local front is -Z,
    /// so local yaw = PI - Java yaw. Both vertical directions have
    /// data2d=-1, hence Java yaw=270° and local rotation=12.
    pub(crate) fn from_dispenser_qa(target:IVec3,facing:u8)->Option<Self>{
        let rotation=match facing{0=>0,1=>8,2=>12,3=>4,4|5=>12,_=>return None};
        let pos=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+0.5);
        Some(Self{pos,rotation,armor:[None;4],vertical:0.,hit_window:0})
    }
    pub fn yaw(&self)->f32{self.rotation as f32*std::f32::consts::TAU/16.}
    pub fn aabb(&self)->Aabb{
        let r=WIDTH_QA/2.;
        Aabb{min:self.pos-Vec3::new(r,0.,r),max:self.pos+Vec3::new(r,HEIGHT_QA,r)}
    }
    pub fn valid(&self,reg:&ItemRegistry)->bool{
        [self.pos.x,self.pos.y,self.pos.z,self.vertical].into_iter().all(f32::is_finite)&&(-18.0..=0.).contains(&self.vertical)&&self.pos.x.abs()<=30_000_000.&&self.pos.z.abs()<=30_000_000.&&self.pos.y>=-1.&&self.pos.y<=crate::chunk::WORLD_HEIGHT as f32+2.&&self.rotation<16&&self.hit_window<=5
            &&self.armor.iter().enumerate().all(|(i,&slot)|slot.map_or(true,|s|{
                s.count==1&&crate::shulker_box::valid_contents(s,reg)&&reg.get(s.item).and_then(|d|d.armor).is_some_and(|a|a.slot as usize==i)
            }))
    }
    /// Empty hand selects equipped armor by hit height; thresholds need
    /// original calibration. Holding an armor item selects its own slot.
    fn slot_from_hit_qa(&self,height:f32)->Option<usize>{
        if !height.is_finite()||!(0.0..=HEIGHT_QA).contains(&height){return None;}
        let based=if height>=1.65{ArmorSlot::Helmet}else if height>=1.0{ArmorSlot::Chestplate}else if height>=0.5{ArmorSlot::Leggings}else{ArmorSlot::Boots};
        self.armor[based as usize].is_some().then_some(based as usize)
    }
    /// Transactional, moves a single exact stack (incl. name, enchant,
    /// durability). No arms => no hand item/weapon slot. Refusal is
    /// byte-for-byte unchanged. Creative only copies into an empty slot;
    /// survival/empty hand transfer the exact original.
    pub fn interact_qa(&mut self,held:&mut Option<ItemStack>,height:f32,creative:bool,reg:&ItemRegistry)->bool{
        let index=match *held{
            Some(stack)=>match reg.get(stack.item).and_then(|d|d.armor){Some(a)=>a.slot as usize,None=>return false},
            None=>match self.slot_from_hit_qa(height){Some(i)=>i,None=>return false},
        };
        let target=self.armor[index];
        if let Some(mut stack)=*held {
            if stack.count==0||!crate::shulker_box::valid_contents(ItemStack{count:1,..stack},reg){return false;}
            if target.is_some()&&stack.count!=1{return false;}
            if creative&&target.is_none(){self.armor[index]=Some(ItemStack{count:1,..stack});return true;}
            if target.is_none()&&stack.count>1{
                self.armor[index]=Some(ItemStack{count:1,..stack});stack.count-=1;*held=Some(stack);
            }else{self.armor[index]=Some(stack);*held=target;}
        }else{*held=target;self.armor[index]=None;}
        true
    }
}

#[cfg(test)]
mod tests{
 use super::*;
 use crate::item::{ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_SWORD};
 #[test]
 fn suporte_armadura_qa_transacao_sem_duplicar(){
  let reg=ItemRegistry::new();let mut s=Stand::new(Vec3::new(8.5,160.,8.5),0.).unwrap();
  let mut helmet=ItemStack::new(&reg,ITEM_IRON_HELMET,1);helmet.durability=helmet.durability.map(|v|v-3);
  let exact=helmet;let mut held=Some(helmet);assert!(s.interact_qa(&mut held,0.2,false,&reg));assert!(held.is_none());assert_eq!(s.armor[ArmorSlot::Helmet as usize],Some(exact));
  let mut replacement=Some(ItemStack::new(&reg,ITEM_IRON_HELMET,1));let new=replacement;
  assert!(s.interact_qa(&mut replacement,0.2,false,&reg));assert_eq!(replacement,Some(exact));assert_eq!(s.armor[0],new);
  held=None;assert!(s.interact_qa(&mut held,1.8,false,&reg));assert_eq!(held,new);assert!(s.armor[0].is_none());
  held=Some(ItemStack::new(&reg,ITEM_IRON_SWORD,1));let untouched=held;assert!(!s.interact_qa(&mut held,1.8,false,&reg));assert_eq!(held,untouched);
  held=Some(ItemStack::new(&reg,ITEM_IRON_CHESTPLATE,1));let creative=held;assert!(s.interact_qa(&mut held,1.2,true,&reg));assert_eq!(held,creative);assert_eq!(s.armor[1],creative);
  assert!(s.valid(&reg));println!("ARMOR_STAND_TX_QA_OK equip=1 swap=1 retrieve=1 hand_refused=1 creative=1 preserved=1");
 }
}

/// Stand's full collision shape must fit in existing chunks and be clear.
/// Refuse unloaded areas rather than manufacturing an unsupported entity.
pub fn clear_box(w:&World,b:Aabb)->bool{
 let lo=b.min.block_pos();let hi=(b.max-Vec3::new(0.0001,0.0001,0.0001)).block_pos();
 for y in lo.y..=hi.y {for z in lo.z..=hi.z{for x in lo.x..=hi.x{
  let p=IVec3::new(x,y,z);
  if !w.is_resident(p)||crate::block::fluid_info(w.get_block(p)).is_some()||w.collision_boxes(p).iter().any(|c|b.intersects(*c)){return false;}
 }}}
 true
}
impl Stand{
    /// Candidate falling behavior. Subdivide to avoid passing through a
    /// slab on slow frames. No piston/liquid moves in this dry QA.
    pub fn tick_fall_qa(&mut self,w:&World,dt:f32){
        if !(dt.is_finite()&&dt>0.&&dt<=0.1)||!qa_scope(w)||!w.is_resident(self.pos.block_pos()){return;}
        let next_vel=(self.vertical-24.*dt).max(-18.);
        let distance=next_vel*dt;let steps=(distance.abs()/0.05).ceil().max(1.)as usize;let step=distance/steps as f32;
        for _ in 0..steps{
            let mut next=self.clone();next.pos.y+=step;
            if !w.is_resident(next.pos.block_pos()){return;}
            if !clear_box(w,next.aabb()){
                // Binary-search the final clear position, keeping actual
                // collision geometry (including slabs), not center voxel.
                let mut lo=0.;let mut hi=1.;
                for _ in 0..10{let m=(lo+hi)*0.5;next.pos.y=self.pos.y+step*m;if clear_box(w,next.aabb()){lo=m}else{hi=m}}
                self.pos.y+=step*lo;self.vertical=0.;return;
            }
            self.pos=next.pos;
        }
        self.vertical=next_vel;
    }
}

#[cfg(test)]
#[test]
fn suporte_armadura_qa_receita_gravidade_save(){
 use crate::{block::{STONE,AIR},item::{ITEM_ARMOR_STAND,ITEM_STONE_SLAB,ITEM_STICK,ITEM_WOOD_SLAB,ITEM_IRON_HELMET},crafting::{CraftingGrid,recipes},save};
 let reg=ItemRegistry::new();let mut g=CraftingGrid::new(3,3);
 for i in [0,1,2,4,6,8]{g.cells[i]=Some(ItemStack::new(&reg,ITEM_STICK,1));}
 g.cells[7]=Some(ItemStack::new(&reg,ITEM_STONE_SLAB,1));
 let mut wrong=g.clone();wrong.cells[7]=Some(ItemStack::new(&reg,ITEM_WOOD_SLAB,1));assert!(wrong.craft_once(&recipes(),&reg).is_none());
 assert_eq!(g.craft_once(&recipes(),&reg),Some(ItemStack::new(&reg,ITEM_ARMOR_STAND,1)));
 let mut w=World::new(QA_SEED);mark_arena(&mut w);let p=IVec3::new(8,160,8);w.set_block_quiet(p,STONE);
 let player=Aabb::block(IVec3::new(10,161,10));let stand=Stand::new(Vec3::new(8.5,161.,8.5),0.).unwrap();
 assert!(w.place_armor_stand_qa(stand.clone(),player));assert!(!w.place_armor_stand_qa(stand.clone(),player));
 let wet=IVec3::new(5,161,8);w.set_block_quiet(wet,crate::block::WATER);assert!(!w.place_armor_stand_qa(Stand::new(Vec3::new(5.5,161.,8.5),0.).unwrap(),player));
 assert_eq!(w.get_block(wet),crate::block::WATER);
 let mut h=Some(ItemStack::new(&reg,ITEM_IRON_HELMET,1));let expected=h;assert!(w.armor_stands_mut()[0].interact_qa(&mut h,1.8,false,&reg));
 let before=w.armor_stands()[0].pos;for _ in 0..10{w.tick_armor_stands_qa(0.05);}
 assert!((w.armor_stands()[0].pos.y-before.y).abs()<0.001);
 w.set_block_quiet(p,AIR);w.set_block_quiet(IVec3::new(8,157,8),STONE);
 for _ in 0..30{w.tick_armor_stands_qa(0.05);}
 assert!((w.armor_stands()[0].pos.y-158.).abs()<0.001);
 assert_eq!(w.armor_stands()[0].armor[0],expected);
 let bytes=save::world_to_bytes(&w);assert_eq!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_ARMOR_STANDS));
 let back=save::game_from_bytes(&bytes).unwrap().world;assert_eq!(back.armor_stands(),w.armor_stands());
 assert_eq!(save::world_to_bytes(&back),bytes);
 println!("ARMOR_STAND_CORE_QA_OK recipe=1 wrong_slab=0 overlap=0 fall=3 helmet=1 version=74 reopened=1 exact_reencode=1");
}
