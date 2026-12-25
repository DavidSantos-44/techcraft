//! Native five-slot inventory carrier, independent from private CPS3 /
//! shulker rooms. The legacy first slot/cooldown are preserved; the
//! tail has explicit ownership and a new bounded save envelope.
//! Ordinary vertical endpoints and UI use the same native carrier.
use crate::{kinetic::KineticNodeState,item::{ItemRegistry,ItemStack,persistable_stack}};
pub(crate) fn safe_stack(s:ItemStack,r:&ItemRegistry)->bool{
    persistable_stack(s,r)&&s.shulker_box.is_none()&&s.hive_payload.is_none()
        &&s.fish_bucket_health.is_none()&&s.trim.is_none()
        &&!matches!(s.item.0,3700|3800|4100|4101)
}
fn safe_slots(slots:&[Option<ItemStack>;5],r:&ItemRegistry)->bool{
    slots.iter().flatten().all(|&s|safe_stack(s,r))
}
impl KineticNodeState{
    pub fn common_hopper_slots(&self)->Option<[Option<ItemStack>;5]>{
        let &[a,b,c,d]=self.common_hopper.as_deref()?;Some([self.hopper_buffer,a,b,c,d])
    }
    pub fn claim_common_hopper(&mut self,r:&ItemRegistry)->bool{
        if self.common_hopper.is_some()||self.hopper_extra_qa.is_some()
            ||self.hopper_cooldown>8||self.hopper_buffer.is_some_and(|s|!safe_stack(s,r))
            ||self.input.is_some()||self.output.is_some()||!self.belt_items.is_empty(){return false;}
        self.common_hopper=Some(Box::new([None;4]));true
    }
    pub fn replace_common_hopper_slots(&mut self,slots:[Option<ItemStack>;5],r:&ItemRegistry)->bool{
        let Some(tail)=self.common_hopper.as_deref_mut()else{return false;};
        if !safe_slots(&slots,r)||self.hopper_extra_qa.is_some(){return false;}
        let [a,b,c,d,e]=slots;self.hopper_buffer=a;*tail=[b,c,d,e];true
    }
    pub(crate) fn common_hopper_valid(&self,r:&ItemRegistry)->bool{
        self.common_hopper_slots().is_some_and(|s|safe_slots(&s,r))&&self.hopper_extra_qa.is_none()
            &&self.hopper_cooldown<=8&&self.input.is_none()&&self.output.is_none()&&self.belt_items.is_empty()
    }
}
/// Java container insertion scans slots in ascending order, including
/// an earlier empty ahead of a later compatible stack.
pub fn insert_one(slots:&mut [Option<ItemStack>],source:ItemStack,r:&ItemRegistry)->bool{
    if !safe_stack(source,r){return false;}
    let one=ItemStack{count:1,..source};
    for slot in slots{
        match *slot{
            None=>{*slot=Some(one);return true;}
            Some(s) if safe_stack(s,r)&&s.can_merge(&one,r)&&s.count<r.max_stack(s.item)=>{
                *slot=Some(ItemStack{count:s.count+1,..s});return true;
            }
            _=>{}
        }
    }
    false
}
#[test]
fn common_hopper_slots_order_and_native_ownership(){
    use crate::item::{ITEM_STONE,ITEM_SEEDS,ITEM_PUMPKIN_PIE};
    let r=ItemRegistry::new();let seed=ItemStack::new(&r,ITEM_SEEDS,9);let same=ItemStack::new(&r,ITEM_SEEDS,3);
    let mut slots=[Some(ItemStack::new(&r,ITEM_STONE,64)),None,Some(same),None,Some(ItemStack::new(&r,ITEM_PUMPKIN_PIE,64))];
    assert!(insert_one(&mut slots,seed,&r));assert_eq!(slots[1],Some(ItemStack{count:1,..seed}));assert_eq!(slots[2],Some(same));
    let mut node=KineticNodeState::default();assert!(node.claim_common_hopper(&r));assert!(!node.claim_common_hopper(&r));
    assert!(node.replace_common_hopper_slots(slots,&r));assert_eq!(node.common_hopper_slots(),Some(slots));
    assert_eq!(node.take_contents(),slots.into_iter().flatten().collect::<Vec<_>>());assert!(node.common_hopper_slots().is_none());
    println!("COMMON_HOPPER_NATIVE_SLOTS_OK slots=5 first_empty_before_merge=1 native_ownership=1 drops_once=1");
}

/// Only vertical native endpoints for now: ordinary chest/composter
/// directly above and/or below; optional native vertical peer routing. Unloaded and unsupported endpoints
/// refuse rather than generating terrain or fabricating inventories.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Transfer{pub pushed:bool,pub pulled:bool,pub raised:Option<bool>,pub reset_composter:bool,pub powered:bool,pub cooling:bool}
fn spend(slot:&mut Option<ItemStack>){
    let s=slot.unwrap();*slot=(s.count>1).then_some(ItemStack{count:s.count-1,..s});
}
fn chest_valid(c:&crate::storage::ChestState,r:&ItemRegistry)->bool{
    c.slots.iter().flatten().all(|&s|safe_stack(s,r))
}
#[cfg(feature="qa-common-hopper-chain")]
pub(crate) struct ChainPeers<'a>{
    pub nodes:&'a mut std::collections::HashMap<crate::math::IVec3,KineticNodeState>,
    pub active:&'a std::collections::HashSet<crate::math::IVec3>,
    pub ticked:&'a std::collections::HashSet<crate::math::IVec3>,
}
pub(crate) fn tick_vertical(
    w:&mut crate::world::World,pos:crate::math::IVec3,node:&mut KineticNodeState,
    chests:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    items:&ItemRegistry,roll:impl FnOnce()->f64
)->Option<Transfer>{
    tick_vertical_inner(w,pos,node,chests,items,roll,#[cfg(feature="qa-common-hopper-chain")] None)
}
#[cfg(feature="qa-common-hopper-chain")]
pub(crate) fn tick_chain(
    w:&mut crate::world::World,pos:crate::math::IVec3,node:&mut KineticNodeState,
    chests:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    items:&ItemRegistry,roll:impl FnOnce()->f64,peers:ChainPeers<'_>
)->Option<Transfer>{tick_vertical_inner(w,pos,node,chests,items,roll,Some(peers))}
fn tick_vertical_inner(
    w:&mut crate::world::World,pos:crate::math::IVec3,node:&mut KineticNodeState,
    chests:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    items:&ItemRegistry,roll:impl FnOnce()->f64,
    #[cfg(feature="qa-common-hopper-chain")] mut peers:Option<ChainPeers<'_>>,
)->Option<Transfer>{
    use crate::{block::{CHEST,COMPOSTER,HOPPER},math::IVec3,composter::Attempt,item::ITEM_BONE_MEAL};
    let above=pos+IVec3::new(0,1,0);let below=pos+IVec3::new(0,-1,0);
    if !w.is_resident(pos)||w.get_block(pos)!=HOPPER||!node.common_hopper_valid(items){return None;}
    let mut r=Transfer::default();node.hopper_cooldown=node.hopper_cooldown.saturating_sub(1);r.powered=crate::redstone::power_at(w,pos)>0;
    if node.hopper_cooldown>0{r.cooling=true;return Some(r);}
    if r.powered{return Some(r);}
    let mut slots=node.common_hopper_slots()?;
    // Output first, regardless of whether a pull will also be possible.
    if w.is_resident(below){
        match w.get_block(below){
            CHEST=>{
                if let Some(dst)=chests.get_mut(&below).filter(|c|chest_valid(c,items)){
                    for slot in &mut slots{let Some(s)=*slot else{continue;};
                        if insert_one(&mut dst.slots,s,items){spend(slot);r.pushed=true;break;}
                    }
                }
            }
            #[cfg(feature="qa-common-hopper-chain")]
            HOPPER=>{
                if let Some(peer)=peers.as_mut().filter(|p|p.active.contains(&below)){
                    if let Some(dst)=peer.nodes.get_mut(&below).filter(|n|n.common_hopper_valid(items)){
                        let mut target=dst.common_hopper_slots().unwrap();
                        let empty=target.iter().all(Option::is_none);
                        for slot in &mut slots{
                            let Some(s)=*slot else{continue;};
                            if insert_one(&mut target,s,items){
                                assert!(dst.replace_common_hopper_slots(target,items));spend(slot);r.pushed=true;
                                // Java HopperBlockEntity: a receiver that already ticked this
                                // game time gets 7; otherwise 8, then its own tick decrements.
                                if empty{dst.hopper_cooldown=if peer.ticked.contains(&below){7}else{8};}
                                break;
                            }
                        }
                    }
                }
            }
            COMPOSTER=>{
                let mut roll=Some(roll);
                for src in &mut slots{
                    if !src.is_some_and(|s|crate::composter::chance(s.item).is_some()){continue;}
                    if let Attempt::Accepted{raised}=w.common_composter_hopper_in(below,IVec3::new(0,1,0),src,items,||roll.take().unwrap()()){
                        r.pushed=true;r.raised=Some(raised);
                    }
                    break;
                }
            }
            _=>{}
        }
    }
    // Input second. A completely full container suppresses the pull.
    if !slots.iter().all(|s|s.is_some_and(|s|s.count>=items.max_stack(s.item)))&&w.is_resident(above){
        match w.get_block(above){
            CHEST=>{
                if let Some(src)=chests.get_mut(&above).filter(|c|chest_valid(c,items)){
                    for slot in &mut src.slots{let Some(s)=*slot else{continue;};
                        if insert_one(&mut slots,s,items){spend(slot);r.pulled=true;break;}
                    }
                }
            }
            #[cfg(feature="qa-common-hopper-chain")]
            HOPPER=>{
                if let Some(peer)=peers.as_mut().filter(|p|p.active.contains(&above)){
                    if let Some(src)=peer.nodes.get_mut(&above).filter(|n|n.common_hopper_valid(items)){
                        let mut source=src.common_hopper_slots().unwrap();
                        for slot in &mut source{
                            let Some(s)=*slot else{continue;};
                            if insert_one(&mut slots,s,items){
                                spend(slot);assert!(src.replace_common_hopper_slots(source,items));r.pulled=true;break;
                            }
                        }
                    }
                }
            }
            COMPOSTER=>{
                if w.common_composter_state(above).is_some_and(|s|s.level()==8){
                    let output=ItemStack::new(items,ITEM_BONE_MEAL,1);
                    // Preflight ordered fit before the reset. Do not
                    // duplicate the Java transient-container item-loss edge.
                    if let Some(i)=slots.iter().position(|s|s.is_none_or(|s|s.can_merge(&output,items)&&s.count<items.max_stack(s.item))){
                        r.pulled=w.common_composter_hopper_out(above,IVec3::new(0,-1,0),&mut slots[i],items);r.reset_composter=r.pulled;
                    }
                }
            }
            _=>{}
        }
    }
    if r.pushed||r.pulled{assert!(node.replace_common_hopper_slots(slots,items));node.hopper_cooldown=8;}
    Some(r)
}

#[test]
fn common_hopper_native_vertical_composter_exact_inventory_and_clock(){
    use crate::{block::{COMPOSTER,CHEST,HOPPER,LEVER_ON,AIR},world::World,math::IVec3,item::{ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL},storage::ChestState};
    use std::collections::HashMap;
    let p=IVec3::new(-31,170,16);let top=p+IVec3::new(0,1,0);let bottom=p+IVec3::new(0,-1,0);let src=p+IVec3::new(0,2,0);let dst=p+IVec3::new(0,-2,0);
    let mut w=World::new(73);for (at,id)in [(p,COMPOSTER),(top,HOPPER),(bottom,HOPPER),(src,CHEST),(dst,CHEST)]{w.set_block_quiet(at,id);}
    let items=ItemRegistry::new();let mut ch=HashMap::from([(src,ChestState::new()),(dst,ChestState::new())]);ch.get_mut(&src).unwrap().slots[0]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,7));
    let(mut input,mut output)=(KineticNodeState::default(),KineticNodeState::default());assert!(input.claim_common_hopper(&items)&&output.claim_common_hopper(&items));
    let mut final_tick=None;
    for tick in 1..=200{
        w.common_composter_tick(|_|true);
        tick_vertical(&mut w,bottom,&mut output,&mut ch,&items,||0.).unwrap();
        tick_vertical(&mut w,top,&mut input,&mut ch,&items,||0.).unwrap();
        if ch[&dst].slots.iter().flatten().any(|s|s.item==ITEM_BONE_MEAL){final_tick=Some(tick);break;}
    }
    assert!(final_tick.is_some());assert_eq!(w.common_composter_state(p).unwrap().level(),0);assert!(ch[&src].is_empty());
    assert!(input.common_hopper_slots().unwrap().iter().all(Option::is_none));assert!(output.common_hopper_slots().unwrap().iter().all(Option::is_none));
    assert_eq!(ch[&dst].slots.iter().flatten().map(|s|u32::from(s.count)).sum::<u32>(),1);
    let lever=top+IVec3::new(1,0,0);w.set_block_quiet(lever,LEVER_ON);let mut s=[None;5];s[4]=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,1));assert!(input.replace_common_hopper_slots(s,&items));input.hopper_cooldown=8;
    for _ in 0..8{let r=tick_vertical(&mut w,top,&mut input,&mut ch,&items,||panic!()).unwrap();assert!(r.powered&&!r.pushed);}
    assert_eq!(input.hopper_cooldown,0);assert_eq!(input.common_hopper_slots(),Some(s));w.set_block_quiet(lever,AIR);
    assert!(tick_vertical(&mut w,top,&mut input,&mut ch,&items,||0.).unwrap().pushed);assert_eq!(w.common_composter_state(p).unwrap().level(),1);
    println!("COMMON_HOPPER_VERTICAL_OK actual_composter=1 compost_items=7 delivered_once=1 delivery_tick={} power_decrements=1 fifth_slot=1",final_tick.unwrap());
}

#[cfg(all(test,feature="qa-common-hopper-chain"))]
#[test]
fn common_hopper_chain_receiver_cooldown_and_powered_inventory(){
    use crate::{world::World,block::{HOPPER,CHEST,LEVER_ON,AIR},math::IVec3,item::ITEM_SEEDS,storage::ChestState};
    use std::collections::{HashMap,HashSet};
    let items=ItemRegistry::new();
    let a=IVec3::new(5,150,8);let b=a+IVec3::new(0,-1,0);let dst=b+IVec3::new(0,-1,0);let lever=b+IVec3::new(1,0,0);
    let mut w=World::new(73);
    for(p,id)in[(a,HOPPER),(b,HOPPER),(dst,CHEST),(lever,LEVER_ON)]{w.set_block_quiet(p,id);}
    let mut ch=HashMap::from([(dst,ChestState::new())]);let active=HashSet::from([a,b]);
    for prior in [false,true]{
        let mut nodes=HashMap::from([(a,KineticNodeState::default()),(b,KineticNodeState::default())]);
        for n in nodes.values_mut(){assert!(n.claim_common_hopper(&items));}
        nodes.get_mut(&a).unwrap().replace_common_hopper_slots([None,None,None,None,Some(ItemStack::new(&items,ITEM_SEEDS,2))],&items);
        let ticked=if prior{HashSet::from([b])}else{HashSet::new()};
        let mut donor=nodes.remove(&a).unwrap();
        let r=tick_chain(&mut w,a,&mut donor,&mut ch,&items,||panic!(),ChainPeers{nodes:&mut nodes,active:&active,ticked:&ticked}).unwrap();
        assert!(r.pushed&&!r.pulled);assert_eq!(donor.hopper_cooldown,8);
        assert_eq!(donor.common_hopper_slots().unwrap()[4].unwrap().count,1);
        assert_eq!(nodes[&b].hopper_cooldown,if prior{7}else{8});
        nodes.insert(a,donor);
        if !prior{
            let mut recv=nodes.remove(&b).unwrap();
            assert!(tick_chain(&mut w,b,&mut recv,&mut ch,&items,||panic!(),ChainPeers{nodes:&mut nodes,active:&active,ticked:&HashSet::from([a])}).unwrap().powered);
            nodes.insert(b,recv);assert_eq!(nodes[&b].hopper_cooldown,7);
        }
        assert_eq!(nodes[&b].common_hopper_slots().unwrap()[0].unwrap().count,1);
        w.set_block_quiet(lever,AIR);
        for tick in 1..=7{
            let mut recv=nodes.remove(&b).unwrap();
            let r=tick_chain(&mut w,b,&mut recv,&mut ch,&items,||panic!(),ChainPeers{nodes:&mut nodes,active:&active,ticked:&HashSet::new()}).unwrap();
            assert_eq!((r.pushed,r.pulled),(tick==7,tick==7));
            nodes.insert(b,recv);
        }
        assert_eq!(ch[&dst].slots.iter().flatten().map(|s|s.count as u32).sum::<u32>(),1);
        assert_eq!(nodes[&b].common_hopper_slots().unwrap()[0].unwrap().count,1);
        assert!(nodes[&a].common_hopper_slots().unwrap().iter().all(Option::is_none));
        ch.get_mut(&dst).unwrap().slots.fill(None);w.set_block_quiet(lever,LEVER_ON);
    }
    println!("COMMON_HOPPER_CHAIN_CLOCK_OK receiver_order=2 after8=1 after7=1 powered_external_insert=1 push_then_pull=1 fifth_slot=1 exact_total=2");
}
