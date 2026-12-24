//! Java 1.21.1 horizontal plain oak-boat dispenser QA. The factual
//! audited launch offsets are independent of the engine's ordinary
//! player placement/surface snap. Named/configured boat spawn remains
//! blocked pending entity metadata; dry fallback preserves the stack.
//! No IDs, save formats, App hooks, generation or water changes.
use crate::{block,boat::{BoatFleet,BoatId},
    dispenser::{self,Kind},drops::DroppedItem,item::{ItemRegistry,ItemStack,ITEM_OAK_BOAT},
    math::{IVec3,Vec3},world::World};

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Plan {
    Spawn{position:Vec3,yaw:f32},
    Eject,
    Unsupported,
}
pub fn plan(world:&World,p:IVec3,facing:u8)->Plan{
    if facing>=4||!world.is_resident(p){return Plan::Unsupported;}
    let d=crate::observer::offset(facing);
    let front=p+d;
    if !world.is_resident(front){return Plan::Unsupported;}
    let id=world.get_block(front);
    let y_offset=if block::is_water(id){1.0}
        else if !id.is_air(){return Plan::Eject;}
        else{
            let below=front+IVec3::new(0,-1,0);
            if !world.is_resident(below){return Plan::Unsupported;}
            if !block::is_water(world.get_block(below)){return Plan::Eject;}
            0.0
        };
    // Horizontal displacement 1.25 blocks from dispenser center;
    // vertical direction term is zero for this restricted domain.
    let x=f64::from(p.x)+0.5+f64::from(d.x)*1.25;
    let y=f64::from(p.y)+0.5+y_offset;
    let z=f64::from(p.z)+0.5+f64::from(d.z)*1.25;
    let pos=Vec3::new(x as f32,y as f32,z as f32);
    // No rounding to an inaccurate pose at extreme coordinates.
    if f64::from(pos.x)!=x||f64::from(pos.y)!=y||f64::from(pos.z)!=z{return Plan::Unsupported;}
    let yaw=(-(d.x as f32)).atan2(-(d.z as f32)).rem_euclid(std::f32::consts::TAU);
    Plan::Spawn{position:pos,yaw}
}
fn plain(stack:ItemStack,items:&ItemRegistry)->bool{
    stack==ItemStack::new(items,ITEM_OAK_BOAT,1)
}

#[derive(Debug)]
pub enum Outcome{
    Spawned(BoatId),
    Ejected(DroppedItem),
    Refused,
}
/// Caller supplies the activation's already computed random value.
/// Selection is the real dispenser inventory selection; no unrelated
/// item is handled by this scoped adapter. Debit only after a known
/// successful spawn or exact fallback ejection.
pub fn activate(world:&mut World,fleet:&mut BoatFleet,p:IVec3,items:&ItemRegistry,random:u64)->Outcome{
    if !world.is_resident(p){return Outcome::Refused;}
    let Some(state)=dispenser::state(world.get_block(p)).filter(|s|s.kind==Kind::Dispenser)else{return Outcome::Refused;};
    let Some(inv)=world.dispensers.inventories.get(&p)else{return Outcome::Refused;};
    let Some(slot)=inv.choose(random)else{return Outcome::Refused;};
    let Some(original)=inv.slots[slot]else{return Outcome::Refused;};
    if original.item!=ITEM_OAK_BOAT||!crate::item::persistable_stack(original,items){return Outcome::Refused;}
    let one=inv.one(slot).expect("occupied validated");
    let outcome=match plan(world,p,state.facing){
        Plan::Spawn{position,yaw} if plain(one,items)=>{
            let Some(id)=fleet.spawn_exact_qa(world,position,yaw)else{return Outcome::Refused;};
            Outcome::Spawned(id)
        }
        Plan::Eject=>Outcome::Ejected(dispenser::ejection(one,p,state.facing,random)),
        _=>return Outcome::Refused,
    };
    // All inputs above are synchronous immutable reads or fleet edits;
    // no other system can mutate this inventory during the activation.
    let inv=world.dispensers.inventories.get_mut(&p).expect("same machine");
    assert_eq!(inv.slots[slot],Some(original));
    inv.consume(slot);
    outcome
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{AIR,STONE,WATER,WATER_FLOWING,WATER_FALLING},chunk::{Chunk,ChunkPos},dispenser::State,item::ItemName};
    fn room(p:IVec3,facing:u8,items:&ItemRegistry,stack:ItemStack)->World{
        let mut w=World::new(910122);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        w.set_block(p,dispenser::block(State{kind:Kind::Dispenser,facing,triggered:false}));
        assert!(dispenser::prepare_inventory_slot_qa(&mut w,p,2,stack,items));
        w
    }
    #[test]
    fn exact_launch_delay_and_real_archive_plain_boats(){
        let items=ItemRegistry::new();
        let p=IVec3::new(8,80,8);
        let one=ItemStack::new(&items,ITEM_OAK_BOAT,1);
        for facing in 0..4{
            let d=crate::observer::offset(facing);let front=p+d;
            for (mode,fluid) in [(0,WATER),(1,WATER_FLOWING),(2,WATER),(3,WATER_FALLING)]{
                let mut w=room(p,facing,&items,one);let mut fleet=BoatFleet::default();
                let offset=if mode==2{w.set_block_quiet(front+IVec3::new(0,-1,0),fluid);0.0}else{w.set_block_quiet(front,fluid);1.0};
                w.dispensers.schedule(p,Kind::Dispenser);
                for _ in 0..3{w.dispensers.advance(0.05);assert!(w.dispensers.take_due().is_none());}
                w.dispensers.advance(0.05);assert_eq!(w.dispensers.take_due(),Some((p,Kind::Dispenser)));
                let Outcome::Spawned(id)=activate(&mut w,&mut fleet,p,&items,0)else{panic!("valid placement {facing}/{mode}");};
                assert!(dispenser::inventory_slot_qa(&w,p,2).is_none());
                let row=fleet.boats()[0].record;assert_eq!(row.id,id);
                assert_eq!(row.pos,Vec3::new(p.x as f32+0.5+d.x as f32*1.25,p.y as f32+0.5+offset,p.z as f32+0.5+d.z as f32*1.25));
                let forward=Vec3::new(-row.yaw.sin(),0.,-row.yaw.cos());
                assert!((forward-Vec3::new(d.x as f32,0.,d.z as f32)).length()<1e-5);
                assert!(matches!(activate(&mut w,&mut fleet,p,&items,0),Outcome::Refused));
                let rows:Vec<_>=fleet.records().collect();w.set_boat_records(&rows).unwrap();
                let bytes=crate::save::game_to_bytes(&w,None,&std::collections::HashMap::new());
                let game=crate::save::game_from_bytes(&bytes).unwrap();
                assert_eq!(game.world.boat_records(),&[row]);
                assert!(dispenser::inventory_slot_qa(&game.world,p,2).is_none());
                let mut restored=BoatFleet::default();assert!(restored.restore(game.world.boat_records()));
                assert_eq!(restored.boats()[0].record,row);
                assert_eq!(restored.remove(row.id),Some(row));assert!(restored.remove(row.id).is_none());
                let initial=row.pos;fleet.tick(&w,row.pos,Vec3::ZERO,0.05);
                assert!(fleet.boats()[0].record.pos.y<initial.y); // actual settling, not launch snap
            }
        }
        println!("BOAT_DISPENSER_QA_OK horizontal=4 water_cases=4 delay_ticks=4 real_spawn=16 real_archive=16 no_duplicate=16 settling=16");
    }
    #[test]
    fn dry_fallback_and_unrepresentable_states_never_lose_stack(){
        let items=ItemRegistry::new();let p=IVec3::new(8,80,8);
        let mut named=ItemStack::new(&items,ITEM_OAK_BOAT,1);named.name=ItemName::new("Nau QA");
        let plain=ItemStack::new(&items,ITEM_OAK_BOAT,1);
        let front=p+IVec3::new(1,0,0);
        for id in [AIR,STONE]{
            let mut w=room(p,2,&items,named);w.set_block_quiet(front,id);let mut fleet=BoatFleet::default();
            let Outcome::Ejected(drop)=activate(&mut w,&mut fleet,p,&items,0)else{panic!("dry fallback");};
            assert_eq!(drop.stack,named);assert!(fleet.boats().is_empty());
            assert!(dispenser::inventory_slot_qa(&w,p,2).is_none());
        }
        let mut w=room(p,2,&items,named);w.set_block_quiet(front,WATER);let mut fleet=BoatFleet::default();
        assert!(matches!(activate(&mut w,&mut fleet,p,&items,0),Outcome::Refused));
        assert_eq!(dispenser::inventory_slot_qa(&w,p,2),Some(named));
        let mut w=room(p,2,&items,plain);w.set_block_quiet(front,WATER);
        w.set_block_quiet(p+IVec3::new(2,1,0),STONE);
        assert!(matches!(activate(&mut w,&mut fleet,p,&items,0),Outcome::Refused));
        assert_eq!(dispenser::inventory_slot_qa(&w,p,2),Some(plain));assert!(fleet.boats().is_empty());
        for facing in [4,5]{
            let mut w=room(p,facing,&items,plain);
            assert!(matches!(activate(&mut w,&mut fleet,p,&items,0),Outcome::Refused));
            assert_eq!(dispenser::inventory_slot_qa(&w,p,2),Some(plain));
        }
        let edge=IVec3::new(15,80,8);let mut w=room(edge,2,&items,plain);
        let chunks=w.chunk_count();
        assert!(matches!(activate(&mut w,&mut fleet,edge,&items,0),Outcome::Refused));
        assert_eq!(w.chunk_count(),chunks);assert_eq!(dispenser::inventory_slot_qa(&w,edge,2),Some(plain));
        let state=State{kind:Kind::Dropper,facing:2,triggered:false};
        let mut w=World::new(1);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        w.set_block(p,dispenser::block(state));assert!(dispenser::prepare_inventory_slot_qa(&mut w,p,2,plain,&items));
        assert!(matches!(activate(&mut w,&mut fleet,p,&items,0),Outcome::Refused));
        assert_eq!(dispenser::inventory_slot_qa(&w,p,2),Some(plain));
        println!("BOAT_DISPENSER_NEGATIVES_OK named_eject=2 named_spawn_refused=1 collision=1 vertical=2 missing=1 dropper=1 extra_chunks=0");
    }
}
