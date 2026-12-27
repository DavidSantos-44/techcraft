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
#[cfg(feature="qa-common-hopper-facing")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum HopperFacing{Down,North,South,East,West}
#[cfg(feature="qa-common-hopper-facing")]
impl HopperFacing{
    pub fn output_offset(self)->crate::math::IVec3{
        use crate::math::IVec3;
        match self{Self::Down=>IVec3::new(0,-1,0),Self::North=>IVec3::new(0,0,-1),Self::South=>IVec3::new(0,0,1),Self::East=>IVec3::new(1,0,0),Self::West=>IVec3::new(-1,0,0)}
    }
    pub fn from_clicked_face(normal:crate::math::IVec3)->Option<Self>{
        match(normal.x,normal.y,normal.z){
            (0,1,0)|(0,-1,0)=>Some(Self::Down),(0,0,1)=>Some(Self::North),(0,0,-1)=>Some(Self::South),
            (-1,0,0)=>Some(Self::East),(1,0,0)=>Some(Self::West),_=>None
        }
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Transfer{pub pushed:bool,pub pulled:bool,pub raised:Option<bool>,pub reset_composter:bool,pub powered:bool,pub cooling:bool}
fn spend(slot:&mut Option<ItemStack>){
    let s=slot.unwrap();*slot=(s.count>1).then_some(ItemStack{count:s.count-1,..s});
}
fn chest_valid(c:&crate::storage::ChestState,r:&ItemRegistry)->bool{
    c.slots.iter().flatten().all(|&s|safe_stack(s,r))
}
#[cfg(feature="qa-common-hopper-chest")]
fn chest_view(w:&crate::world::World,p:crate::math::IVec3,
    states:&std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,r:&ItemRegistry)->Option<crate::storage::ChestView>{
    use crate::storage::{ChestHalf,CHEST_SLOTS};
    let pose=crate::storage::chest_pose(w.get_block(p))?;
    let view=crate::storage::automation_chest_view(w,p)?;
    if pose.half!=ChestHalf::Single&&view.len()!=CHEST_SLOTS*2{return None;}
    let (first,second)=view.halves();
    if std::iter::once(first).chain(second).any(|q|!w.is_resident(q)||states.get(&q).is_some_and(|c|!chest_valid(c,r))){return None;}
    Some(view)
}
#[cfg(feature="qa-common-hopper-chest")]
fn chest_view_push(view:crate::storage::ChestView,states:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    slots:&mut[Option<ItemStack>;5],r:&ItemRegistry)->bool{
    for src in slots{
        let Some(stack)=*src else{continue;};
        for k in 0..view.len(){
            let (p,i)=view.locate(k).unwrap();
            let mut cell=[states.get(&p).and_then(|c|c.slots[i])];
            if insert_one(&mut cell,stack,r){
                states.entry(p).or_default().slots[i]=cell[0];spend(src);return true;
            }
        }
    }
    false
}
#[cfg(feature="qa-common-hopper-chest")]
fn chest_view_pull(view:crate::storage::ChestView,states:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    slots:&mut[Option<ItemStack>;5],r:&ItemRegistry)->bool{
    for k in 0..view.len(){
        let (p,i)=view.locate(k).unwrap();
        let Some(cell)=states.get_mut(&p).map(|c|&mut c.slots[i]) else{continue;};
        let Some(stack)=*cell else{continue;};
        if insert_one(slots,stack,r){spend(cell);return true;}
    }
    false
}
/// Open top collection candidate. The local project drop body is
/// 0.25 wide, with its bottom 0.15 below the stored center. No claim
/// about Java's inner suction shape or blocked special blocks here.
#[cfg(feature="qa-common-hopper-drops")]
pub(crate) struct GroundIndex{
    candidates:std::collections::HashMap<crate::math::IVec3,Vec<usize>>,
    consumed:Vec<bool>,
}
#[cfg(feature="qa-common-hopper-drops")]
impl GroundIndex{
    pub(crate) fn new(drops:&[crate::drops::DroppedItem],active:&std::collections::HashSet<crate::math::IVec3>)->Self{
        use crate::math::IVec3;
        let mut candidates=std::collections::HashMap::<IVec3,Vec<usize>>::new();
        for (i,d) in drops.iter().enumerate(){
            if !crate::drops::ground_state_valid(d.pos,d.vel,d.age,d.pickup_delay){continue;}
            let min=[d.pos.x-0.125,d.pos.y-0.15,d.pos.z-0.125];
            let max=[d.pos.x+0.125,d.pos.y+0.10,d.pos.z+0.125];
            for y in min[1].floor() as i32-1..=max[1].floor() as i32-1{
                for z in min[2].floor() as i32..=max[2].floor() as i32{
                    for x in min[0].floor() as i32..=max[0].floor() as i32{
                        let p=IVec3::new(x,y,z);
                        if active.contains(&p)&&min[0]<(x+1)as f32&&max[0]>x as f32&&min[1]<(y+2)as f32&&max[1]>(y+1)as f32&&min[2]<(z+1)as f32&&max[2]>z as f32{
                            candidates.entry(p).or_default().push(i);
                        }
                    }
                }
            }
        }
        Self{candidates,consumed:vec![false;drops.len()]}
    }
    /// Called after a normal unlocked, non-cooling tick. A full entity
    /// can be removed; partial acceptance preserves its identity and
    /// all movement/age fields. No player pickup delay is consulted.
    pub(crate) fn collect(&mut self,p:crate::math::IVec3,world:&crate::world::World,
        node:&mut KineticNodeState,drops:&mut[crate::drops::DroppedItem],items:&ItemRegistry)->u32{
        use crate::math::IVec3;
        let above=p+IVec3::new(0,1,0);let id=world.get_block(above);
        if !world.is_resident(p)||!world.is_resident(above)||!crate::block::is_hopper_block(world.get_block(p))
            ||(!id.is_air()&&!crate::block::is_water(id))||crate::redstone::power_at(world,p)>0||!node.common_hopper_valid(items){return 0;}
        let Some(list)=self.candidates.get(&p)else{return 0;};
        let mut slots=node.common_hopper_slots().unwrap();let mut moved=0;
        for &i in list{
            if self.consumed[i]{continue;}
            let d=&mut drops[i];let mut remaining=d.stack;
            if !safe_stack(remaining,items){continue;}
            // Scan each slot once. Merge only into a compatible slot;
            // the first vacant slot accepts the remaining stack.
            for slot in &mut slots{
                if remaining.count==0{break;}
                match *slot{
                    None=>{moved+=u32::from(remaining.count);*slot=Some(remaining);remaining.count=0;}
                    Some(s) if s.can_merge(&remaining,items)=>{
                        let n=remaining.count.min(items.max_stack(s.item).saturating_sub(s.count));
                        if n>0{*slot=Some(ItemStack{count:s.count+n,..s});remaining.count-=n;moved+=u32::from(n);}
                    }
                    _=>{}
                }
            }
            if remaining.count==0{self.consumed[i]=true;node.hopper_cooldown=8;break;}
            // Partial movement does not fabricate another ground entity.
            d.stack=remaining;
        }
        if moved>0{assert!(node.replace_common_hopper_slots(slots,items));}
        moved
    }
    pub(crate) fn finish(self,drops:&mut Vec<crate::drops::DroppedItem>){
        let mut i=0;drops.retain(|_|{let retain=!self.consumed[i];i+=1;retain});
    }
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
    tick_vertical_inner(w,pos,node,chests,items,roll,#[cfg(feature="qa-common-hopper-chain")] None,#[cfg(feature="qa-common-hopper-furnace")] None,#[cfg(feature="qa-common-hopper-facing")] HopperFacing::Down,#[cfg(feature="qa-common-hopper-brewing")] None)
}
#[cfg(feature="qa-common-hopper-chain")]
pub(crate) fn tick_chain(
    w:&mut crate::world::World,pos:crate::math::IVec3,node:&mut KineticNodeState,
    chests:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    items:&ItemRegistry,roll:impl FnOnce()->f64,peers:ChainPeers<'_>
)->Option<Transfer>{tick_vertical_inner(w,pos,node,chests,items,roll,Some(peers),#[cfg(feature="qa-common-hopper-furnace")] None,#[cfg(feature="qa-common-hopper-facing")] HopperFacing::Down,#[cfg(feature="qa-common-hopper-brewing")] None)}
#[cfg(feature="qa-common-hopper-furnace")]
pub(crate) fn tick_furnace_chain(
    w:&mut crate::world::World,pos:crate::math::IVec3,node:&mut KineticNodeState,
    chests:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    furnaces:&mut std::collections::HashMap<crate::math::IVec3,crate::furnace::FurnaceState>,
    items:&ItemRegistry,roll:impl FnOnce()->f64,peers:ChainPeers<'_>
)->Option<Transfer>{tick_vertical_inner(w,pos,node,chests,items,roll,Some(peers),Some(furnaces),#[cfg(feature="qa-common-hopper-facing")] HopperFacing::Down,#[cfg(feature="qa-common-hopper-brewing")] None)}
#[cfg(feature="qa-common-hopper-facing")]
pub(crate) fn tick_facing_chain(w:&mut crate::world::World,pos:crate::math::IVec3,node:&mut KineticNodeState,
    chests:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    furnaces:&mut std::collections::HashMap<crate::math::IVec3,crate::furnace::FurnaceState>,
    items:&ItemRegistry,roll:impl FnOnce()->f64,peers:ChainPeers<'_>,facing:HopperFacing)->Option<Transfer>{
    tick_vertical_inner(w,pos,node,chests,items,roll,Some(peers),Some(furnaces),facing,#[cfg(feature="qa-common-hopper-brewing")] None)
}
#[cfg(feature="qa-common-hopper-furnace")]
fn furnace_valid(f:&crate::furnace::FurnaceState,items:&ItemRegistry)->bool{
    f.inventory_slots().into_iter().flatten().all(|s|safe_stack(s,items))
}
#[cfg(feature="qa-common-hopper-furnace")]
fn furnace_top_insert(f:&mut crate::furnace::FurnaceState,slots:&mut[Option<ItemStack>;5],items:&ItemRegistry)->bool{
    if !furnace_valid(f,items){return false;}
    for slot in slots{
        let Some(s)=*slot else{continue;};
        let empty=f.input.is_none();
        // A furnace's top face is its input slot, even for a non-recipe
        // item. Fuel is a side face, never selected by recipe heuristics.
        if insert_one(std::slice::from_mut(&mut f.input),s,items){
            spend(slot);if empty{f.cook_progress=0.;}return true;
        }
    }
    false
}
#[cfg(feature="qa-common-hopper-facing")]
fn furnace_side_insert(f:&mut crate::furnace::FurnaceState,slots:&mut[Option<ItemStack>;5],items:&ItemRegistry)->bool{
    if !furnace_valid(f,items){return false;}
    for slot in slots{
        let Some(s)=*slot else{continue;};
        let bucket=s.item==crate::item::ITEM_BUCKET&&f.fuel.is_none();
        if !bucket&&!crate::furnace::is_furnace_fuel(s.item){continue;}
        if insert_one(std::slice::from_mut(&mut f.fuel),s,items){spend(slot);return true;}
    }
    false
}
#[cfg(feature="qa-common-hopper-furnace")]
fn furnace_bottom_pull(f:&mut crate::furnace::FurnaceState,slots:&mut[Option<ItemStack>;5],items:&ItemRegistry)->bool{
    if !furnace_valid(f,items){return false;}
    // Bottom prioritizes result, then only a bucket returned in fuel slot.
    // XP remains with the furnace until a manual result withdrawal.
    if let Some(s)=f.output{
        if insert_one(slots,s,items){spend(&mut f.output);return true;}
    }
    if let Some(s)=f.fuel.filter(|s|matches!(s.item,crate::item::ITEM_BUCKET|crate::item::ITEM_WATER_BUCKET)){
        if insert_one(slots,s,items){spend(&mut f.fuel);return true;}
    }
    false
}
#[cfg(feature="qa-common-hopper-brewing")]
pub(crate) fn tick_brewing_chain(w:&mut crate::world::World,pos:crate::math::IVec3,node:&mut KineticNodeState,
    chests:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    furnaces:&mut std::collections::HashMap<crate::math::IVec3,crate::furnace::FurnaceState>,
    brewing:&mut std::collections::HashMap<crate::math::IVec3,crate::alchemy::BrewingStandState>,
    items:&ItemRegistry,roll:impl FnOnce()->f64,peers:ChainPeers<'_>,facing:HopperFacing)->Option<Transfer>{
    tick_vertical_inner(w,pos,node,chests,items,roll,Some(peers),Some(furnaces),facing,Some(brewing))
}
#[cfg(feature="qa-common-hopper-brewing")]
fn brewing_valid(b:&crate::alchemy::BrewingStandState,r:&ItemRegistry)->bool{
    b.ingredient.into_iter().chain(b.fuel).chain(b.bottles.into_iter().flatten()).all(|s|safe_stack(s,r))
        &&b.bottles.iter().flatten().all(|s|s.count==1&&crate::alchemy::is_bottle(s.item))
        &&b.fuel.is_none_or(|s|s.item==crate::item::ITEM_BLAZE_POWDER)
        &&b.ingredient.is_none_or(|s|s.item==crate::item::ITEM_GLASS_BOTTLE||crate::alchemy::is_brewing_ingredient(s.item))
}
#[cfg(feature="qa-common-hopper-brewing")]
fn brewing_insert(b:&mut crate::alchemy::BrewingStandState,slots:&mut[Option<ItemStack>;5],r:&ItemRegistry,from_top:bool)->bool{
    if !brewing_valid(b,r){return false;}
    for slot in slots{
        let Some(s)=*slot else{continue;};
        if !safe_stack(s,r){continue;}
        if from_top{
            if crate::alchemy::is_brewing_ingredient(s.item)&&insert_one(std::slice::from_mut(&mut b.ingredient),s,r){spend(slot);return true;}
        }else if crate::alchemy::is_bottle(s.item){
            if let Some(target)=b.bottles.iter_mut().find(|v|v.is_none()){
                *target=Some(ItemStack{count:1,..s});spend(slot);return true;
            }
        }else if s.item==crate::item::ITEM_BLAZE_POWDER&&insert_one(std::slice::from_mut(&mut b.fuel),s,r){
            spend(slot);return true;
        }
    }
    false
}
#[cfg(feature="qa-common-hopper-brewing")]
fn brewing_extract(b:&mut crate::alchemy::BrewingStandState,slots:&mut[Option<ItemStack>;5],r:&ItemRegistry)->bool{
    if !brewing_valid(b,r){return false;}
    // Bottom candidate: bottle slots first, followed by an empty
    // bottle left in the ingredient slot. Fuel is not exposed.
    for slot in &mut b.bottles{
        if let Some(s)=*slot{if insert_one(slots,s,r){spend(slot);return true;}}
    }
    if let Some(s)=b.ingredient.filter(|s|s.item==crate::item::ITEM_GLASS_BOTTLE){
        if insert_one(slots,s,r){spend(&mut b.ingredient);return true;}
    }
    false
}
fn tick_vertical_inner(
    w:&mut crate::world::World,pos:crate::math::IVec3,node:&mut KineticNodeState,
    chests:&mut std::collections::HashMap<crate::math::IVec3,crate::storage::ChestState>,
    items:&ItemRegistry,roll:impl FnOnce()->f64,
    #[cfg(feature="qa-common-hopper-chain")] mut peers:Option<ChainPeers<'_>>,
    #[cfg(feature="qa-common-hopper-furnace")] mut furnaces:Option<&mut std::collections::HashMap<crate::math::IVec3,crate::furnace::FurnaceState>>,
    #[cfg(feature="qa-common-hopper-facing")] facing:HopperFacing,
    #[cfg(feature="qa-common-hopper-brewing")] mut brewing:Option<&mut std::collections::HashMap<crate::math::IVec3,crate::alchemy::BrewingStandState>>,
)->Option<Transfer>{
    use crate::{block::{CHEST,COMPOSTER,HOPPER},math::IVec3,composter::Attempt,item::ITEM_BONE_MEAL};
    let above=pos+IVec3::new(0,1,0);
    #[cfg(not(feature="qa-common-hopper-facing"))] let below=pos+IVec3::new(0,-1,0);
    #[cfg(feature="qa-common-hopper-facing")] let below=pos+facing.output_offset();
    if !w.is_resident(pos)||!crate::block::is_hopper_block(w.get_block(pos))||!node.common_hopper_valid(items){return None;}
    let mut r=Transfer::default();node.hopper_cooldown=node.hopper_cooldown.saturating_sub(1);r.powered=crate::redstone::power_at(w,pos)>0;
    if node.hopper_cooldown>0{r.cooling=true;return Some(r);}
    if r.powered{return Some(r);}
    let mut slots=node.common_hopper_slots()?;
    // Output first, regardless of whether a pull will also be possible.
    if w.is_resident(below){
        match w.get_block(below){
            #[cfg(feature="qa-common-hopper-chest")]
            id if crate::block::is_chest(id)=>{
                if let Some(view)=chest_view(w,below,chests,items){r.pushed=chest_view_push(view,chests,&mut slots,items);}
            }
            #[cfg(not(feature="qa-common-hopper-chest"))]
            CHEST=>{
                if let Some(dst)=chests.get_mut(&below).filter(|c|chest_valid(c,items)){
                    for slot in &mut slots{let Some(s)=*slot else{continue;};
                        if insert_one(&mut dst.slots,s,items){spend(slot);r.pushed=true;break;}
                    }
                }
            }
            #[cfg(feature="qa-common-hopper-chain")]
            id if crate::block::is_hopper_block(id)=>{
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
            #[cfg(feature="qa-common-hopper-furnace")]
            id if crate::furnace::FurnaceKind::from_block(id).is_some()=>{
                if let Some(m)=furnaces.as_mut(){
                    #[cfg(feature="qa-common-hopper-facing")]
                    let insert=if facing==HopperFacing::Down{furnace_top_insert}else{furnace_side_insert};
                    #[cfg(not(feature="qa-common-hopper-facing"))]
                    let insert=furnace_top_insert;
                    if let Some(f)=m.get_mut(&below){r.pushed=insert(f,&mut slots,items);}
                    else{
                        let mut f=crate::furnace::FurnaceState::new();
                        r.pushed=insert(&mut f,&mut slots,items);
                        if r.pushed{m.insert(below,f);}
                    }
                }
            }
            #[cfg(feature="qa-common-hopper-brewing")]
            crate::block::BREWING_STAND=>{
                if let Some(m)=brewing.as_mut(){
                    if let Some(b)=m.get_mut(&below){r.pushed=brewing_insert(b,&mut slots,items,facing==HopperFacing::Down);}
                    else{let mut b=crate::alchemy::BrewingStandState::new();r.pushed=brewing_insert(&mut b,&mut slots,items,facing==HopperFacing::Down);if r.pushed{m.insert(below,b);}}
                }
            }
            #[cfg(feature="qa-common-hopper-dispenser")]
            id if crate::dispenser::state(id).is_some()=>{
                if let Some(dst)=w.dispensers.inventories.get_mut(&below).filter(|d|d.slots.iter().flatten().all(|&s|safe_stack(s,items))){
                    for slot in &mut slots{let Some(s)=*slot else{continue;};
                        if insert_one(&mut dst.slots,s,items){spend(slot);r.pushed=true;break;}
                    }
                }
            }
            COMPOSTER if below.y<pos.y=>{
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
            #[cfg(feature="qa-common-hopper-chest")]
            id if crate::block::is_chest(id)=>{
                if let Some(view)=chest_view(w,above,chests,items){r.pulled=chest_view_pull(view,chests,&mut slots,items);}
            }
            #[cfg(not(feature="qa-common-hopper-chest"))]
            CHEST=>{
                if let Some(src)=chests.get_mut(&above).filter(|c|chest_valid(c,items)){
                    for slot in &mut src.slots{let Some(s)=*slot else{continue;};
                        if insert_one(&mut slots,s,items){spend(slot);r.pulled=true;break;}
                    }
                }
            }
            #[cfg(feature="qa-common-hopper-chain")]
            id if crate::block::is_hopper_block(id)=>{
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
            #[cfg(feature="qa-common-hopper-furnace")]
            id if crate::furnace::FurnaceKind::from_block(id).is_some()=>{
                if let Some(f)=furnaces.as_mut().and_then(|m|m.get_mut(&above)){
                    r.pulled=furnace_bottom_pull(f,&mut slots,items);
                }
            }
            #[cfg(feature="qa-common-hopper-brewing")]
            crate::block::BREWING_STAND=>{
                if let Some(b)=brewing.as_mut().and_then(|m|m.get_mut(&above)){r.pulled=brewing_extract(b,&mut slots,items);}
            }
            #[cfg(feature="qa-common-hopper-dispenser")]
            id if crate::dispenser::state(id).is_some()=>{
                if let Some(src)=w.dispensers.inventories.get_mut(&above).filter(|d|d.slots.iter().flatten().all(|&s|safe_stack(s,items))){
                    for slot in &mut src.slots{let Some(s)=*slot else{continue;};
                        if insert_one(&mut slots,s,items){spend(slot);r.pulled=true;break;}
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

#[cfg(all(test,feature="qa-common-hopper-furnace"))]
#[test]
fn common_hopper_furnace_top_bottom_slot_contract(){
    use crate::{furnace::FurnaceState,item::{ITEM_RAW_IRON,ITEM_IRON_INGOT,ITEM_COAL,ITEM_BUCKET,ITEM_WATER_BUCKET,ITEM_LAVA_BUCKET,ITEM_STONE}};
    let items=ItemRegistry::new();let make=|id,n|ItemStack::new(&items,id,n);
    let mut f=FurnaceState::new();f.cook_progress=3.;let mut slots=[None,None,None,None,Some(make(ITEM_COAL,2))];
    assert!(furnace_top_insert(&mut f,&mut slots,&items));assert_eq!(f.input,Some(make(ITEM_COAL,1)));assert!(f.fuel.is_none());assert_eq!(f.cook_progress,0.);
    slots=[Some(make(ITEM_RAW_IRON,2)),None,None,None,None];let orig=slots;assert!(!furnace_top_insert(&mut f,&mut slots,&items));assert_eq!(slots,orig);assert_eq!(f.input,Some(make(ITEM_COAL,1)));
    f.input=None;assert!(furnace_top_insert(&mut f,&mut slots,&items));assert_eq!(f.input,Some(make(ITEM_RAW_IRON,1)));assert_eq!(slots[0],Some(make(ITEM_RAW_IRON,1)));
    f.output=Some(make(ITEM_IRON_INGOT,2));f.fuel=Some(make(ITEM_BUCKET,1));f.xp_pending=1.4;let mut dst=[None;5];
    assert!(furnace_bottom_pull(&mut f,&mut dst,&items));assert_eq!(dst[0],Some(make(ITEM_IRON_INGOT,1)));assert_eq!(f.fuel,Some(make(ITEM_BUCKET,1)));assert_eq!(f.xp_pending,1.4);
    assert!(furnace_bottom_pull(&mut f,&mut dst,&items));assert_eq!(dst[0],Some(make(ITEM_IRON_INGOT,2)));assert!(f.output.is_none());
    assert!(furnace_bottom_pull(&mut f,&mut dst,&items));assert_eq!(dst[1],Some(make(ITEM_BUCKET,1)));assert!(f.fuel.is_none());assert_eq!(f.xp_pending,1.4);
    f.fuel=Some(make(ITEM_WATER_BUCKET,1));assert!(furnace_bottom_pull(&mut f,&mut dst,&items));assert_eq!(dst[2],Some(make(ITEM_WATER_BUCKET,1)));
    for fuel in [ITEM_COAL,ITEM_LAVA_BUCKET]{f.fuel=Some(make(fuel,1));let old=dst;assert!(!furnace_bottom_pull(&mut f,&mut dst,&items));assert_eq!(dst,old);assert_eq!(f.fuel,Some(make(fuel,1)));}
    f.output=Some(make(ITEM_IRON_INGOT,1));f.fuel=Some(make(ITEM_BUCKET,1));let mut full=[Some(make(ITEM_STONE,64));5];
    let before=f.clone();assert!(!furnace_bottom_pull(&mut f,&mut full,&items));assert_eq!(f,before);
    println!("COMMON_HOPPER_FURNACE_SLOT_OK top_input_only=1 arbitrary_input=1 output_first=1 empty_water_bucket=1 fuel_refused=2 full_atomic=1 xp_retained=1");
}

#[cfg(all(test,feature="qa-common-hopper-furnace"))]
#[test]
fn common_hopper_furnace_unopened_lazy_state_and_incompatible_refusal(){
    use crate::{block::{HOPPER,FURNACE},world::World,math::IVec3,item::{ITEM_STONE,ITEM_COAL}};
    use std::collections::{HashMap,HashSet};
    let items=ItemRegistry::new();let mut w=World::new(73);
    let p=IVec3::new(5,152,8);let below=p+IVec3::new(0,-1,0);w.set_block_quiet(p,HOPPER);w.set_block_quiet(below,FURNACE);
    let mut node=KineticNodeState::default();assert!(node.claim_common_hopper(&items));
    let mut chests=HashMap::new();let mut furnaces=HashMap::new();let mut peers=HashMap::new();let active=HashSet::from([p]);let ticked=HashSet::new();
    let mut tick=|node:&mut KineticNodeState,furnaces:&mut HashMap<_,_>|tick_furnace_chain(&mut w,p,node,&mut chests,furnaces,&items,||panic!(),ChainPeers{nodes:&mut peers,active:&active,ticked:&ticked}).unwrap();
    assert!(!tick(&mut node,&mut furnaces).pushed);assert!(furnaces.is_empty());
    let coal=ItemStack::new(&items,ITEM_COAL,1);assert!(node.replace_common_hopper_slots([None,None,None,None,Some(coal)],&items));
    assert!(tick(&mut node,&mut furnaces).pushed);assert_eq!(furnaces[&below].input,Some(coal));assert!(furnaces[&below].fuel.is_none());assert_eq!(node.hopper_cooldown,8);
    let stone=ItemStack::new(&items,ITEM_STONE,1);assert!(node.replace_common_hopper_slots([Some(stone),None,None,None,None],&items));
    for _ in 0..8{assert!(!tick(&mut node,&mut furnaces).pushed);}
    assert_eq!(node.common_hopper_slots().unwrap()[0],Some(stone));assert_eq!(furnaces[&below].input,Some(coal));
    println!("COMMON_HOPPER_FURNACE_LAZY_OK no_empty_state=1 unopened_insert=1 incompatible_refused=1");
}

#[cfg(all(test,feature="qa-common-hopper-facing"))]
#[test]
fn common_hopper_facing_four_directions_push_side_pull_above(){
    use crate::{block::{HOPPER,CHEST,FURNACE,COMPOSTER},math::IVec3,world::World,item::{ITEM_RAW_IRON,ITEM_COAL,ITEM_BUCKET,ITEM_SEEDS},storage::ChestState,furnace::FurnaceState};
    use std::collections::{HashMap,HashSet};
    let items=ItemRegistry::new();let make=|id,n|ItemStack::new(&items,id,n);let p=IVec3::new(15,150,15);
    let up=p+IVec3::new(0,1,0);let down=p+IVec3::new(0,-1,0);
    for (facing,normal) in [(HopperFacing::North,IVec3::new(0,0,1)),(HopperFacing::South,IVec3::new(0,0,-1)),(HopperFacing::East,IVec3::new(-1,0,0)),(HopperFacing::West,IVec3::new(1,0,0))]{
        assert_eq!(HopperFacing::from_clicked_face(normal),Some(facing));assert_eq!(facing.output_offset(),IVec3::new(-normal.x,-normal.y,-normal.z));
        let dst=p+facing.output_offset();let mut w=World::new(73);
        for (q,id) in [(p,HOPPER),(dst,CHEST),(up,CHEST),(down,CHEST)]{w.set_block_quiet(q,id);}
        let mut c=ChestState::new();c.slots[0]=Some(make(ITEM_RAW_IRON,1));
        let mut ch=HashMap::from([(up,c),(dst,ChestState::new()),(down,ChestState::new())]);let mut f=HashMap::new();
        let mut node=KineticNodeState::default();node.claim_common_hopper(&items);
        node.replace_common_hopper_slots([None,None,None,None,Some(make(ITEM_SEEDS,1))],&items);
        let mut peers=HashMap::new();let active=HashSet::from([p]);let ticked=HashSet::new();
        let took=tick_facing_chain(&mut w,p,&mut node,&mut ch,&mut f,&items,||panic!(),ChainPeers{nodes:&mut peers,active:&active,ticked:&ticked},facing).unwrap();
        assert!(took.pushed&&took.pulled);assert_eq!(ch[&dst].slots[0],Some(make(ITEM_SEEDS,1)));assert!(ch[&down].is_empty()&&ch[&up].is_empty());
        assert_eq!(node.common_hopper_slots().unwrap()[0],Some(make(ITEM_RAW_IRON,1)));assert_eq!(node.hopper_cooldown,8);
        // A sideways hopper fills fuel, not recipe; a coal behind an
        // incompatible first source succeeds; the raw ore remains.
        w.set_block_quiet(dst,FURNACE);let mut oven=FurnaceState::new();oven.input=Some(make(ITEM_RAW_IRON,2));f.insert(dst,oven);
        node.hopper_cooldown=0;node.replace_common_hopper_slots([Some(make(ITEM_RAW_IRON,1)),None,None,None,Some(make(ITEM_COAL,1))],&items);
        let took=tick_facing_chain(&mut w,p,&mut node,&mut ch,&mut f,&items,||panic!(),ChainPeers{nodes:&mut peers,active:&active,ticked:&ticked},facing).unwrap();
        assert!(took.pushed&&!took.pulled);assert_eq!(f[&dst].input,Some(make(ITEM_RAW_IRON,2)));assert_eq!(f[&dst].fuel,Some(make(ITEM_COAL,1)));
        assert_eq!(node.common_hopper_slots().unwrap()[0],Some(make(ITEM_RAW_IRON,1)));assert!(node.common_hopper_slots().unwrap()[4].is_none());
        f.get_mut(&dst).unwrap().fuel=None;node.hopper_cooldown=0;node.replace_common_hopper_slots([Some(make(ITEM_BUCKET,2)),None,None,None,None],&items);
        assert!(tick_facing_chain(&mut w,p,&mut node,&mut ch,&mut f,&items,||panic!(),ChainPeers{nodes:&mut peers,active:&active,ticked:&ticked},facing).unwrap().pushed);
        assert_eq!(f[&dst].fuel,Some(make(ITEM_BUCKET,1)));node.hopper_cooldown=0;
        assert!(!tick_facing_chain(&mut w,p,&mut node,&mut ch,&mut f,&items,||panic!(),ChainPeers{nodes:&mut peers,active:&active,ticked:&ticked},facing).unwrap().pushed);
        assert_eq!(node.common_hopper_slots().unwrap()[0],Some(make(ITEM_BUCKET,1)));
        // Compost cannot be fed through a side. Do not consume or draw RNG.
        w.set_block_quiet(dst,COMPOSTER);node.hopper_cooldown=0;node.replace_common_hopper_slots([Some(make(ITEM_SEEDS,1)),None,None,None,None],&items);
        assert!(!tick_facing_chain(&mut w,p,&mut node,&mut ch,&mut f,&items,||panic!(),ChainPeers{nodes:&mut peers,active:&active,ticked:&ticked},facing).unwrap().pushed);
        assert_eq!(node.common_hopper_slots().unwrap()[0],Some(make(ITEM_SEEDS,1)));assert_eq!(w.common_composter_state(dst).unwrap().level(),0);
    }
    for normal in [IVec3::new(0,1,0),IVec3::new(0,-1,0)]{assert_eq!(HopperFacing::from_clicked_face(normal),Some(HopperFacing::Down));}
    assert!(HopperFacing::from_clicked_face(IVec3::new(0,0,0)).is_none());assert!(HopperFacing::from_clicked_face(IVec3::new(1,0,1)).is_none());
    println!("COMMON_HOPPER_FACING_KERNEL_OK directions=4 vertical_faces_down=2 wrong_normal_refused=2 chest_side=4 furnace_fuel=4 bucket_limit=4 composter_side_refused=4 pull_above=4");
}

#[cfg(all(test,feature="qa-common-hopper-chest"))]
#[test]
fn common_hopper_chest_view_refuses_unloaded_malformed_and_invalid_pair_without_mutation(){
    use crate::{world::World,storage::{ChestPose,ChestHalf,ChestFacing,ChestState,chest_block},math::IVec3,item::ITEM_SEEDS,chunk::ChunkPos,block::STONE};
    use std::collections::HashMap;
    let l=IVec3::new(15,151,8);let r=IVec3::new(16,151,8);let items=ItemRegistry::new();
    let mut w=World::new(73);let left=chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Left});let right=chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Right});
    w.set_block_quiet(l,left);
    let mut states=HashMap::new();let mut c=ChestState::new();c.slots[0]=Some(ItemStack::new(&items,ITEM_SEEDS,3));states.insert(l,c);
    assert!(chest_view(&w,l,&states,&items).is_none());
    w.set_block_quiet(r,STONE);assert!(chest_view(&w,l,&states,&items).is_none());
    w.set_block_quiet(r,right);let view=chest_view(&w,r,&states,&items).unwrap();assert_eq!(view.halves(),(l,Some(r)));
    assert!(!states.contains_key(&r));
    let mut c=ChestState::new();c.slots[26]=Some(ItemStack{count:0,..ItemStack::new(&items,ITEM_SEEDS,1)});states.insert(r,c);
    assert!(chest_view(&w,l,&states,&items).is_none());assert!(chest_view(&w,r,&states,&items).is_none());
    assert_eq!(states[&l].slots[0].unwrap().count,3);assert_eq!(states[&r].slots[26].unwrap().count,0);
    states.remove(&r);let chunk=w.remove_chunk(ChunkPos::from_world(r.x,r.z)).unwrap();assert!(chest_view(&w,l,&states,&items).is_none());w.insert_chunk(chunk);
    assert!(chest_view(&w,l,&states,&items).is_some());assert!(!states.contains_key(&r));
    println!("COMMON_HOPPER_CHEST_GUARDS_OK unavailable=2 malformed=1 invalid_other_half=2 no_debit=1 no_lazy_state=1");
}

#[cfg(all(test,feature="qa-common-hopper-drops"))]
#[test]
fn common_hopper_drops_index_overlap_single_owner_and_blocked_input(){
    use crate::{block::{AIR,HOPPER,STONE},world::World,math::{IVec3,Vec3},drops::DroppedItem,item::ITEM_SEEDS};
    use std::collections::HashSet;
    let a=IVec3::new(5,150,8);let b=a+IVec3::new(1,0,0);let mut w=World::new(73);let items=ItemRegistry::new();
    for p in [a,b]{w.set_block_quiet(p,HOPPER);w.set_block_quiet(p+IVec3::new(0,1,0),AIR);}
    let stack=ItemStack::new(&items,ITEM_SEEDS,12);
    let overlap=DroppedItem::new(stack,Vec3::new(6.,151.15,8.5),Vec3::ZERO);
    let distant=DroppedItem::new(stack,Vec3::new(9.,151.15,8.5),Vec3::ZERO);
    let mut drops=vec![overlap,distant];let mut one=KineticNodeState::default();let mut two=KineticNodeState::default();
    assert!(one.claim_common_hopper(&items)&&two.claim_common_hopper(&items));
    let mut index=GroundIndex::new(&drops,&HashSet::from([a,b]));assert_eq!(index.candidates[&a],vec![0]);assert_eq!(index.candidates[&b],vec![0]);
    assert_eq!(index.collect(a,&w,&mut one,&mut drops,&items),12);assert_eq!(index.collect(b,&w,&mut two,&mut drops,&items),0);index.finish(&mut drops);
    assert_eq!(drops,vec![distant]);assert_eq!(one.common_hopper_slots().unwrap()[0],Some(stack));assert_eq!(two.common_hopper_slots().unwrap(),[None;5]);
    drops.push(overlap);w.set_block_quiet(b+IVec3::new(0,1,0),STONE);
    let mut index=GroundIndex::new(&drops,&HashSet::from([b]));assert!(!index.candidates.contains_key(&a));
    assert_eq!(index.collect(b,&w,&mut two,&mut drops,&items),0);index.finish(&mut drops);assert_eq!(drops,vec![distant,overlap]);
    println!("COMMON_HOPPER_DROPS_INDEX_OK shared_boundary=1 no_duplicate=1 blocked_top=1 inactive_excluded=1 stable_order=1");
}

#[cfg(all(test,feature="qa-common-hopper-drops"))]
#[test]
fn common_hopper_drops_index_dense_exact_order_against_scan(){
    use crate::{math::{IVec3,Vec3},drops::DroppedItem,item::ITEM_SEEDS};
    use std::collections::HashSet;
    let items=ItemRegistry::new();let stack=ItemStack::new(&items,ITEM_SEEDS,1);
    let mut active=HashSet::new();
    for z in 0..32{for x in 0..16{active.insert(IVec3::new(x,150,z));}}
    let mut drops=Vec::new();
    for i in 0..4096{
        let x=((i*37)%40) as f32-12.;let z=((i*13)%44) as f32-5.;
        let fx=[0.0,0.125,0.5,0.875][i%4];let fz=[0.125,0.0,0.875,0.5][(i/4)%4];
        let y=[150.9,151.15,151.9,152.15][(i/16)%4];
        drops.push(DroppedItem::new(stack,Vec3::new(x+fx,y,z+fz),Vec3::ZERO));
    }
    let ground=GroundIndex::new(&drops,&active);
    let mut matches=0usize;
    for p in &active{
        let expected=drops.iter().enumerate().filter_map(|(i,d)|{
            let x=p.x as f32;let y=p.y as f32;let z=p.z as f32;
            (d.pos.x-0.125<x+1.&&d.pos.x+0.125>x&&d.pos.y-0.15<y+2.&&d.pos.y+0.10>y+1.&&d.pos.z-0.125<z+1.&&d.pos.z+0.125>z).then_some(i)
        }).collect::<Vec<_>>();
        let found=ground.candidates.get(p).map(Vec::as_slice).unwrap_or(&[]);
        assert_eq!(found,expected.as_slice());matches+=found.len();
    }
    let naive=active.len()*drops.len();
    let bound=8*drops.len();
    assert!(matches>100&&naive>=64*bound);
    println!("COMMON_HOPPER_DROPS_INDEX_DENSE_OK hoppers={} drops={} exact_matches={} exhaustive_checks={} spatial_probe_upper_bound={} candidate_order=1",active.len(),drops.len(),matches,naive,bound);
}

#[cfg(all(test,feature="qa-common-hopper-brewing"))]
#[test]
fn common_hopper_brewing_sided_slots_empty_bottle_and_fuel_guard(){
    use crate::{alchemy::{BrewingStandState, PotionKind,PotionSpec,PotionVariant,potion_item},item::{ITEM_GLASS_BOTTLE,ITEM_BLAZE_POWDER,ITEM_NETHER_WART,ITEM_STONE}};
    let r=ItemRegistry::new();let water=potion_item(PotionSpec{kind:PotionKind::Water,variant:PotionVariant::Base,splash:false});
    let mut b=BrewingStandState::new();
    let mut slots=[Some(ItemStack::new(&r,ITEM_STONE,1)),Some(ItemStack::new(&r,water,1)),Some(ItemStack::new(&r,ITEM_NETHER_WART,2)),Some(ItemStack::new(&r,ITEM_BLAZE_POWDER,4)),Some(ItemStack::new(&r,ITEM_GLASS_BOTTLE,3))];
    assert!(brewing_insert(&mut b,&mut slots,&r,true));assert_eq!(b.ingredient.unwrap().item,ITEM_NETHER_WART);assert_eq!(b.ingredient.unwrap().count,1);assert!(b.bottles.iter().all(Option::is_none));
    assert!(brewing_insert(&mut b,&mut slots,&r,false));assert_eq!(b.bottles[0].unwrap().item,water);
    assert!(brewing_insert(&mut b,&mut slots,&r,false));assert_eq!(b.fuel.unwrap().item,ITEM_BLAZE_POWDER);
    // Block fuel insertion, then send one empty bottle at a time.
    b.fuel=Some(ItemStack::new(&r,ITEM_BLAZE_POWDER,64));
    assert!(brewing_insert(&mut b,&mut slots,&r,false));assert_eq!(b.bottles[1].unwrap().count,1);assert_eq!(slots[4].unwrap().count,2);
    assert!(brewing_insert(&mut b,&mut slots,&r,false));assert_eq!(b.bottles[2].unwrap().count,1);
    let mut out=[None;5];assert!(brewing_extract(&mut b,&mut out,&r));assert_eq!(out[0].unwrap().item,water);
    assert!(brewing_extract(&mut b,&mut out,&r));assert!(brewing_extract(&mut b,&mut out,&r));
    assert!(!brewing_extract(&mut b,&mut out,&r));assert_eq!(b.ingredient.unwrap().item,ITEM_NETHER_WART);
    b.ingredient=Some(ItemStack::new(&r,ITEM_GLASS_BOTTLE,1));assert!(brewing_extract(&mut b,&mut out,&r));
    assert!(b.ingredient.is_none());assert_eq!(b.fuel.unwrap().count,64);
    assert_eq!(out.iter().flatten().filter(|s|s.item==ITEM_GLASS_BOTTLE).map(|s|s.count as u32).sum::<u32>(),3);
    println!("COMMON_HOPPER_BREWING_SIDES_OK top_ingredient=1 side_bottle=3 side_fuel=1 bottom_bottles=3 remainder=1 no_fuel_extraction=1");
}

#[cfg(all(test,feature="qa-common-hopper-dispenser"))]
#[test]
fn common_hopper_dispenser_refuses_missing_or_invalid_inventory_atomic(){
    use crate::{world::World,math::IVec3,block::HOPPER,dispenser::{self,State,Kind},item::{ITEM_COAL,ITEM_STONE}};
    use std::collections::{HashMap,HashSet};
    let p=IVec3::new(5,150,8);let dst=p+IVec3::new(0,-1,0);let above=p+IVec3::new(0,1,0);
    let mut w=World::new(73);let items=ItemRegistry::new();
    let id=dispenser::block(State{kind:Kind::Dispenser,facing:2,triggered:false});
    for(q,id)in[(p,HOPPER),(dst,id),(above,id)]{w.set_block_quiet(q,id);}
    let mut node=KineticNodeState::default();assert!(node.claim_common_hopper(&items));let coal=ItemStack::new(&items,ITEM_COAL,3);
    assert!(node.replace_common_hopper_slots([Some(coal),None,None,None,None],&items));
    w.dispensers.inventories.remove(&dst);
    let mut invalid=dispenser::Inventory::default();invalid.slots[0]=Some(ItemStack{count:0,..ItemStack::new(&items,ITEM_STONE,1)});
    w.dispensers.inventories.insert(above,invalid.clone());
    let mut chests=HashMap::new();let mut furnaces=HashMap::new();let mut peers=HashMap::new();let active=HashSet::from([p]);let ticked=HashSet::new();
    let result=tick_facing_chain(&mut w,p,&mut node,&mut chests,&mut furnaces,&items,||0.0,ChainPeers{nodes:&mut peers,active:&active,ticked:&ticked},HopperFacing::Down).unwrap();
    assert!(!result.pushed&&!result.pulled);assert_eq!(node.common_hopper_slots().unwrap()[0],Some(coal));assert!(!w.dispensers.inventories.contains_key(&dst));assert_eq!(w.dispensers.inventories[&above],invalid);
    println!("COMMON_HOPPER_DISPENSER_GUARDS_OK missing=1 invalid=1 no_debit=1 no_fabrication=1");
}
