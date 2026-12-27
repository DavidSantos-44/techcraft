//! Selected physical arrow embedded in a resident full collision cube.
//! Source-specific life/return/pickup (entity, not a spawned item drop).
use crate::{block::{BlockId,AIR},endgame::Projectile,math::{Vec3,IVec3,Aabb},world::World,item::{Inventory,ItemRegistry},survival::GameMode};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct EmbeddedArrow{pub block:IVec3,pub state:BlockId,pub life:u16,pub shake:u8,pub potion_ticks:u16}
impl EmbeddedArrow{
    pub(crate) fn valid(self,w:&World)->bool{
        self.state!=AIR&&usize::from(self.state.0)<w.registry.len()&&crate::block::is_full_cube(self.state)
            &&(0..crate::chunk::WORLD_HEIGHT).contains(&self.block.y)&&self.block.x.unsigned_abs()<=30_000_000
            &&self.block.z.unsigned_abs()<=30_000_000&&self.life<1200&&self.shake<=7&&self.potion_ticks<600
    }
    pub(crate) fn fits(self,p:&Projectile,w:&World)->bool{
        self.valid(w)&&p.player_gear_arrow.is_some_and(|m|m.fits(p)&&!m.critical)
            &&(p.arrow_effect.is_some()||self.potion_ticks==0)
            &&(p.pos.x-(self.block.x as f32+0.5)).abs()<=0.65&&(p.pos.y-(self.block.y as f32+0.5)).abs()<=0.65
            &&(p.pos.z-(self.block.z as f32+0.5)).abs()<=0.65
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum GroundTick{Embedded,Detached,Expired,Unknown}
pub(crate) fn embed(p:&mut Projectile,w:&World,at:IVec3,id:BlockId,contact:Vec3,dir:Vec3,distance:f32)->bool{
    if p.player_gear_arrow.is_none()||p.player_gear_ground.is_some()||!w.is_resident(at)||w.get_block(at)!=id
        ||!w.registry.get(id).solid||!crate::block::is_full_cube(id)||!distance.is_finite()||distance<0.{return false}
    let g=EmbeddedArrow{block:at,state:id,life:0,shake:7,potion_ticks:0};
    if !g.valid(w){return false}
    let mut next=*p;next.pos=contact-dir*0.05;next.vel=dir*(distance.max(0.001)*20.);
    next.player_gear_arrow.as_mut().unwrap().critical=false;
    next.player_gear_ground=Some(g);
    if !g.fits(&next,w){return false}*p=next;true
}
pub(crate) fn advance(p:&mut Projectile,w:&World)->GroundTick{
    let Some(mut g)=p.player_gear_ground else{return GroundTick::Detached};
    if !g.fits(p,w){return GroundTick::Expired}
    if !w.is_resident(g.block){return GroundTick::Unknown}
    if g.shake>0{g.shake-=1;}
    if w.get_block(g.block)!=g.state&&!crate::drops::overlaps_solid(w,p.pos,0.06){
        let Some(meta)=&mut p.player_gear_arrow else{return GroundTick::Expired};
        let scale=|rng:&mut u64|((super::player_gear_arrow::next(rng)>>40)as f32/16_777_216.)*0.2_f32;
        p.vel=Vec3::new(p.vel.x*scale(&mut meta.rng),p.vel.y*scale(&mut meta.rng),p.vel.z*scale(&mut meta.rng));
        p.player_gear_ground=None;return GroundTick::Detached
    }
    g.life+=1;
    if p.arrow_effect.is_some(){
        g.potion_ticks+=1;
        if g.potion_ticks>=600{
            // Source Arrow.tick replaces the pickup stack with a fresh
            // ordinary arrow, dropping potion contents and custom name.
            let Some(meta)=&mut p.player_gear_arrow else{return GroundTick::Expired};
            meta.ammo=crate::item::ItemStack{item:crate::item::ITEM_ARROW,count:1,durability:None,
                enchants:crate::enchant::EnchantSet::new(),name:None,trim:None,shulker_box:None,hive_payload:None,fish_bucket_health:None,
                components:crate::item::ItemComponents::EMPTY};
            p.arrow_effect=None;g.potion_ticks=0;
        }
    }
    if g.life>=1200{p.age=p.lifetime;p.player_gear_ground=None;return GroundTick::Expired}
    p.player_gear_ground=Some(g);GroundTick::Embedded
}
pub(crate) fn try_pickup(p:&mut Projectile,w:&World,player:Aabb,mode:GameMode,inventory:&mut Inventory,items:&ItemRegistry)->bool{
    let Some(g)=p.player_gear_ground else{return false};let Some(meta)=p.player_gear_arrow else{return false};
    if p.age>=p.lifetime||!g.fits(p,w)||!w.is_resident(g.block)||g.shake!=0{return false}
    let radius=Vec3::new(0.25,0.25,0.25);let min=p.pos-radius;let max=p.pos+radius;
    if player.max.x<=min.x||player.min.x>=max.x||player.max.y<=min.y||player.min.y>=max.y||player.max.z<=min.z||player.min.z>=max.z{return false}
    if meta.intangible{if !mode.is_creative(){return false}}
    else{
        if inventory.room_for(&meta.ammo,items)!=1{return false}
        if inventory.add(meta.ammo,items).is_some(){return false}
    }
    p.player_gear_ground=None;p.age=p.lifetime;true
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{block::STONE,horse::{player_gear_arrow::shot,skeleton_equipment::{Gear,Kind,Levels}},item::{ItemStack,ITEM_ARROW,ITEM_DIRT,ItemName}};
    fn setup()->(World,Projectile,ItemRegistry){
        let items=ItemRegistry::new();let mut w=World::new(956);w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        for x in 4..15{for z in 4..15{for y in 225..235{w.set_block_quiet(IVec3::new(x,y,z),if y==225||x==10{STONE}else{AIR});}}}
        let mut l=[0;11];l[Kind::Power as usize]=2;let levels=Levels::from_bytes(Gear::Bow,l).unwrap();
        let p=shot(Vec3::new(8.5,230.,8.5),Vec3::new(1.,0.,0.),Vec3::ZERO,true,20,levels,
            ItemStack{name:ItemName::new("Flecha QA"),..ItemStack::new(&items,ITEM_ARROW,1)},false,77,||0.5).unwrap();
        (w,p,items)
    }
    #[test]fn skeleton_trap_embedded_tipped_arrow_native_600_tick_conversion(){
        let(w,plain,items)=setup();
        let tipped=crate::tipped_arrow::item_for_key("slowness").unwrap();
        let mut p=shot(plain.pos+Vec3::new(0.,0.1,0.),Vec3::new(1.,0.,0.),Vec3::ZERO,true,20,Levels::default(),
            ItemStack{name:ItemName::new("Poção QA"),..ItemStack::new(&items,tipped,1)},false,9,||0.5).unwrap();
        assert_eq!(crate::bow::step_player_arrow(&mut p,&w,&[],0.05),crate::bow::ArrowEvent::Flying);assert!(p.player_gear_ground.is_some());
        for _ in 0..599{assert_eq!(advance(&mut p,&w),GroundTick::Embedded);}
        assert!(p.arrow_effect.is_some());assert_eq!(p.player_gear_arrow.unwrap().ammo.item,tipped);
        assert_eq!(p.player_gear_ground.unwrap().potion_ticks,599);
        assert_eq!(advance(&mut p,&w),GroundTick::Embedded);assert!(p.arrow_effect.is_none());
        assert_eq!(p.player_gear_arrow.unwrap().ammo,ItemStack::new(&items,ITEM_ARROW,1));assert_eq!(p.player_gear_ground.unwrap().potion_ticks,0);
        assert_eq!(p.player_gear_ground.unwrap().life,600);
        println!("SKELETON_TRAP_EMBEDDED_TIPPED_OK source600=1 actual_native_ammo_replacement=1 no_duplicate=1");
    }
    #[test]fn skeleton_trap_embedded_arrow_actual_block_life_pickup_and_detach(){
        let (mut w,mut p,items)=setup();assert_eq!(crate::bow::step_player_arrow(&mut p,&w,&[],0.05),crate::bow::ArrowEvent::Flying);
        let g=p.player_gear_ground.unwrap();assert_eq!(g.block,IVec3::new(10,229,8));assert_eq!(g.shake,7);assert_eq!(g.life,0);
        assert!(!p.player_gear_arrow.unwrap().critical);
        let pos=p.pos;let bb=Aabb{min:pos-Vec3::new(0.3,0.3,0.3),max:pos+Vec3::new(0.3,0.3,0.3)};
        let mut inv=Inventory::new();assert!(!try_pickup(&mut p,&w,bb,GameMode::Survival,&mut inv,&items));
        for _ in 0..7{assert_eq!(crate::bow::step_player_arrow(&mut p,&w,&[],0.05),crate::bow::ArrowEvent::Flying);}
        assert_eq!(p.pos,pos);assert_eq!(p.player_gear_ground.unwrap().shake,0);assert_eq!(p.player_gear_ground.unwrap().life,7);
        inv.slots.fill(Some(ItemStack::new(&items,ITEM_DIRT,64)));assert!(!try_pickup(&mut p,&w,bb,GameMode::Survival,&mut inv,&items));
        inv.slots[0]=None;let original=p;assert!(try_pickup(&mut p,&w,bb,GameMode::Survival,&mut inv,&items));
        assert_eq!(inv.slots[0],Some(original.player_gear_arrow.unwrap().ammo));assert!(!try_pickup(&mut p,&w,bb,GameMode::Survival,&mut inv,&items));
        let mut expires=original;expires.player_gear_ground.as_mut().unwrap().life=1199;
        assert_eq!(advance(&mut expires,&w),GroundTick::Expired);assert!(expires.player_gear_ground.is_none());
        let mut detached=original;w.set_block_quiet(g.block,AIR);assert_eq!(advance(&mut detached,&w),GroundTick::Detached);
        assert!(detached.player_gear_ground.is_none());assert!(detached.vel.length()<original.vel.length());
        println!("SKELETON_TRAP_EMBEDDED_ARROW_OK actual_wall=1 shake7=1 life1200=1 full_inventory_refuses=1 exact_pickup=1 duplicate_refused=1 block_release=1");
    }
}
