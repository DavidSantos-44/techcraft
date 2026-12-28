//! B1 holder survey/transfer proof only. No production dispatch, NEO
//! writer, grant, save migration or body admission. Holder observations
//! are not a claim that every normal-world producer is already covered.
use super::*;
use crate::{save::SaveGame,storage::{self,ChestState,ChestHalf,ChestPose},tech::TechState,
    drops::DroppedItem,item::{ItemId,ItemRegistry,ItemStack},spawn_egg,
    math::IVec3};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
enum Place{
    Main(u16),Offhand,Armor(u8),Ender(u8),
    Chest(u8,[i32;3],u8),Drop(u8,u16),
    #[cfg(feature="qa-normal-egg-hopper-ownership")] Hopper(u8,[i32;3],u8),
    Cursor,Craft(u8),CpuGrid(u8),Trade(u8),Smith(u8),
    Other(u8,&'static str,[i32;3],u64,u16),
}
fn xyz(p:IVec3)->[i32;3]{[p.x,p.y,p.z]}
impl Place{
    fn proven(self)->bool{matches!(self,Self::Main(_)|Self::Offhand|Self::Chest(..)|Self::Drop(..))}
    fn transient(self)->bool{matches!(self,Self::Cursor|Self::Craft(_)|Self::CpuGrid(_)|Self::Trade(_)|Self::Smith(_))}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
enum Why{ForeignEgg,Noncanonical,Duplicate,UnknownChest,UnknownDrop,Unsupported,Temporary,Aggregate,Opaque,StaleMirror}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
struct Report{
    rows:BTreeMap<Place,ItemStack>,drops:BTreeMap<Place,[u32;8]>,
    aggregate:BTreeMap<(Place,ItemId),u32>,references:BTreeSet<Place>,
    blockers:BTreeSet<(Place,Why)>,scanned:BTreeSet<(u8,&'static str)>,
}
fn egg(s:ItemStack)->bool{spawn_egg::catalog_by_item(s.item).is_some()}
fn plain_cow(s:ItemStack,items:&ItemRegistry)->bool{
    s.item==spawn_egg::COW&&(1..=64).contains(&s.count)&&s==ItemStack::new(items,s.item,s.count)&&crate::item::persistable_stack(s,items)
}
impl Report{
    fn block(&mut self,p:Place,w:Why){self.blockers.insert((p,w));}
    fn see(&mut self,d:u8,owner:&'static str){self.scanned.insert((d,owner));}
    fn slot(&mut self,p:Place,s:Option<ItemStack>,items:&ItemRegistry){
        let Some(s)=s.filter(|s|egg(*s))else{return};
        if s.item!=spawn_egg::COW{self.block(p,Why::ForeignEgg);}
        else if !plain_cow(s,items){self.block(p,Why::Noncanonical);}
        if self.rows.insert(p,s).is_some(){self.block(p,Why::Duplicate);}
        if p.transient(){self.block(p,Why::Temporary);}
        else if !p.proven(){self.block(p,Why::Unsupported);}
    }
    fn agg(&mut self,p:Place,id:ItemId,n:u32){
        if spawn_egg::catalog_by_item(id).is_none(){return}
        if self.aggregate.insert((p,id),n).is_some(){self.block(p,Why::Duplicate);}
        self.block(p,Why::Aggregate);
    }
    fn ref_item(&mut self,p:Place,id:ItemId){
        if spawn_egg::catalog_by_item(id).is_some(){self.references.insert(p);self.block(p,Why::Unsupported);}
    }
    fn total(&self)->u32{self.rows.values().filter(|s|s.item==spawn_egg::COW).map(|s|u32::from(s.count)).sum()}
    // Only a local candidate adapter; no claim of global completeness.
    // Unknown/aggregate carrier or noncanonical/foreign stack blocks a
    // new transfer. Temporary cursor may move back into a proven owner.
    fn candidate_transfer(&self,from:Place,to:Place,expected:ItemStack,dest_value:Option<ItemStack>,items:&ItemRegistry)->Result<(),Why>{
        if !plain_cow(expected,items)||self.rows.get(&from)!=Some(&expected){return Err(Why::Noncanonical)}
        if !to.proven()&&!matches!(to,Place::Cursor){return Err(Why::Unsupported)}
        if self.rows.get(&to).copied()!=dest_value.filter(|s|egg(*s))||dest_value.is_some_and(|s|!plain_cow(s,items)||u16::from(s.count)+u16::from(expected.count)>64){return Err(Why::Noncanonical)}
        if self.blockers.iter().any(|(p,w)|!(*p==from&&*w==Why::Temporary)){return Err(Why::Opaque)}
        Ok(())
    }
    fn frozen(&self)->Result<(BTreeMap<Place,ItemStack>,BTreeMap<Place,[u32;8]>),Why>{
        if !self.blockers.is_empty()||!self.aggregate.is_empty(){return Err(Why::Opaque)}
        Ok((self.rows.clone(),self.drops.clone()))
    }
}
fn other(d:u8,o:&'static str,p:IVec3,id:u64,slot:u16)->Place{Place::Other(d,o,xyz(p),id,slot)}
fn scalar(d:u8,o:&'static str,id:u64,slot:u16)->Place{other(d,o,IVec3::new(0,0,0),id,slot)}
fn player(r:&mut Report,s:&SurvivalState,items:&ItemRegistry){
    for (i,&v) in s.inventory.slots.iter().enumerate(){r.slot(Place::Main(i as u16),v,items);}
    r.slot(Place::Offhand,s.offhand(),items);
    for (i,&v) in s.armor.iter().enumerate(){r.slot(Place::Armor(i as u8),v,items);}
    if let Some(c)=s.ender_storage(){for (i,&v) in c.slots.iter().enumerate(){r.slot(Place::Ender(i as u8),v,items);}}
    // Opaque inventory payloads are handled through their explicit owner
    // archives, not by interpreting the payload id as an egg slot.
}
fn drop_bits(v:&DroppedItem)->[u32;8]{
    [v.pos.x.to_bits(),v.pos.y.to_bits(),v.pos.z.to_bits(),v.vel.x.to_bits(),v.vel.y.to_bits(),v.vel.z.to_bits(),v.age.to_bits(),v.pickup_delay.to_bits()]
}
fn chests_drops(r:&mut Report,w:&World,chests:&HashMap<IVec3,ChestState>,drops:&[DroppedItem],items:&ItemRegistry){
    let d=w.dimension.id();
    r.see(d,"chests-physical");
    for (&p,c) in chests{
        for (i,&s) in c.slots.iter().enumerate(){let key=Place::Chest(d,xyz(p),i as u8);r.slot(key,s,items);
            if s.is_some_and(egg)&&(!w.is_resident(p)||storage::automation_chest_view(w,p).is_none()){r.block(key,Why::UnknownChest);}
        }
    }
    r.see(d,"drops-live-or-cold");
    for (i,v) in drops.iter().enumerate(){
        if !egg(v.stack){continue}let Ok(i)=u16::try_from(i)else{r.block(scalar(d,"drop-index",0,0),Why::UnknownDrop);continue};
        let key=Place::Drop(d,i);r.slot(key,Some(v.stack),items);
        if !crate::drops::ground_state_valid(v.pos,v.vel,v.age,v.pickup_delay){r.block(key,Why::UnknownDrop);}
        if r.drops.insert(key,drop_bits(v)).is_some(){r.block(key,Why::Duplicate);}
    }
}
fn technology(r:&mut Report,d:u8,t:&TechState,items:&ItemRegistry){
    r.see(d,"tech-physical-aggregate");
    for (&p,m) in &t.machines{for (i,s) in [m.input,m.fuel,m.output].into_iter().enumerate(){r.slot(other(d,"machine",p,0,i as u16),s,items);}}
    for (&p,c) in &t.conduits{r.slot(other(d,"conduit",p,0,0),c.item_buffer,items);}
    for (&p,c) in &t.digital.interfaces{let k=other(d,"interface",p,0,0);r.slot(k,c.buffer,items);if let Some(id)=c.filter{r.ref_item(k,id);}}
    for (&p,drive) in &t.digital.drives{for (i,cell) in drive.cells.iter().enumerate(){for (&id,&n) in &cell.contents{r.agg(other(d,"drive-cell",p,i as u64,0),id,n);}}}
    for (&p,cpu) in &t.digital.cpus{
        for (i,pattern) in cpu.patterns.iter().enumerate(){let k=other(d,"cpu-pattern",p,i as u64,0);r.ref_item(k,pattern.output);for &(id,_) in &pattern.inputs{r.ref_item(k,id);}}
        if let Some(job)=&cpu.job{
            let k=other(d,"cpu-held",p,0,0);
            // Existing held_amounts dedups legacy mirror vs steps. An
            // egg mismatch in the mirror is still an ambiguity, not a
            // second physical stack nor a pass.
            for (id,n) in job.held_amounts(){r.agg(k,id,n);}
            if let Some(s)=job.steps.first(){if s.reserved!=job.reserved||s.output_buffer!=job.output_buffer{
                if job.reserved.iter().chain(s.reserved.iter()).any(|(id,_)|spawn_egg::catalog_by_item(*id).is_some())
                    ||[job.output_buffer,s.output_buffer].into_iter().flatten().any(|(id,_)|spawn_egg::catalog_by_item(id).is_some()){r.block(k,Why::StaleMirror);}
            }}
            r.ref_item(k,job.output);for &(id,_) in job.inputs.iter().chain(&job.missing){r.ref_item(k,id);}
            for step in &job.steps{r.ref_item(k,step.output);for &(id,_) in &step.inputs{r.ref_item(k,id);}}
        }
    }
    for (&p,k) in &t.kinetic.nodes{
        for (i,s) in [k.input,k.output,k.hopper_buffer].into_iter().enumerate(){r.slot(other(d,"kinetic",p,0,i as u16),s,items);}
        for (i,b) in k.belt_items.iter().enumerate(){r.slot(other(d,"belt",p,i as u64,0),Some(b.stack),items);}
        if let Some(slots)=&k.hopper_extra_qa{for (i,&s) in slots.iter().enumerate(){r.slot(other(d,"hopper-tail",p,0,i as u16),s,items);}}
    }
}
fn world_others(r:&mut Report,w:&World,items:&ItemRegistry,live:Option<&[Mob]>){
    let d=w.dimension.id();r.see(d,"other-physical-carriers");
    for (&p,m) in &w.dispensers.inventories{for (i,&s) in m.slots.iter().enumerate(){r.slot(other(d,"dispenser",p,0,i as u16),s,items);}}
    for (i,(p,s)) in w.dispensers.orphaned.iter().enumerate(){r.slot(other(d,"dispenser-orphan",*p,i as u64,0),Some(*s),items);}
    for (i,f) in w.item_frames().iter().enumerate(){r.slot(scalar(d,"item-frame",i as u64,0),f.content,items);}
    for (i,stand) in w.armor_stands().iter().enumerate(){for (j,&s) in stand.armor.iter().enumerate(){r.slot(scalar(d,"armor-stand",i as u64,j as u16),s,items);}}
    for (i,c) in w.campfire_records().iter().enumerate(){for (j,s) in c.slots.iter().enumerate(){let k=scalar(d,"campfire-archive",i as u64,j as u16);let v=s.as_ref().map(|s|s.input);if live.is_some()&&v.is_some_and(egg){r.block(k,Why::StaleMirror);}else{r.slot(k,v,items);}}}
    // FARM/wolf archives are mirrors in live App; any egg in one of
    // these not-yet-certified owners blocks rather than counting both.
    for row in w.farm_records(){let stacks=match row.extra{
        Some(crate::farm_save::FarmExtra::Allay{given,carry})=>[given,carry],
        Some(crate::farm_save::FarmExtra::Fox{held,..})=>[held,None],_=>[None,None]};
        for (j,s) in stacks.into_iter().enumerate(){let k=scalar(d,"farm-archive",row.id,j as u16);if live.is_some()&&s.is_some_and(egg){r.block(k,Why::StaleMirror);}else{r.slot(k,s,items);}}
    }
    for row in w.wolf_records(){let k=scalar(d,"wolf-archive",row.id,0);if live.is_some()&&row.armor.is_some_and(egg){r.block(k,Why::StaleMirror);}else{r.slot(k,row.armor,items);}}
    if let Some(mobs)=live{for m in mobs{for (j,s) in [m.allay_given(),m.allay_carry(),m.fox_held(),m.wolf_armor()].into_iter().enumerate(){r.slot(scalar(d,"mob-held",m.id,j as u16),s,items);}}}
    if let Some(v)=&w.villager_farm{for (&id,inv) in &v.inventories{for (j,&s) in inv.slots.iter().enumerate(){r.slot(scalar(d,"villager",id,j as u16),s,items);}}}
    #[cfg(feature="experimental-jukebox")]
    for (&p,record) in &w.jukeboxes.occupied{r.slot(other(d,"jukebox",p.pos,0,0),Some(record.stack),items);}
    #[cfg(feature="qa-equine-cargo-profile")]
    for row in w.equine_archive(){if let Some(cargo)=&row.cargo{for (j,&s) in cargo.iter().enumerate(){r.slot(scalar(d,"equine",u64::from(row.id),j as u16),s,items);}}}
}
fn station_slots(r:&mut Report,d:u8,f:&HashMap<IVec3,FurnaceState>,en:&HashMap<IVec3,EnchantingState>,an:&HashMap<IVec3,AnvilState>,br:&HashMap<IVec3,BrewingStandState>,end:&EndgameState,items:&ItemRegistry){
    r.see(d,"station-physical");
    for (&p,v) in f{for (j,s) in v.inventory_slots().into_iter().enumerate(){r.slot(other(d,"furnace",p,0,j as u16),s,items);}}
    for (&p,v) in en{for (j,s) in [v.item,v.lapis].into_iter().enumerate(){r.slot(other(d,"enchant",p,0,j as u16),s,items);}}
    for (&p,v) in an{for (j,s) in [v.left,v.right].into_iter().enumerate(){r.slot(other(d,"anvil",p,0,j as u16),s,items);}}
    for (&p,v) in br{for (j,s) in [v.ingredient,v.fuel].into_iter().chain(v.bottles).enumerate(){r.slot(other(d,"brewing",p,0,j as u16),s,items);}}
    for (j,v) in end.projectiles.iter().enumerate(){r.slot(scalar(d,"projectile",j as u64,0),v.arrow_pickup,items);}
}
fn inspect_app(a:&App)->Report{
    let mut r=Report::default();let items=&a.items;
    player(&mut r,&a.survival,items);
    r.slot(Place::Cursor,a.cursor_stack,items);
    for (i,&s) in a.craft_grid.cells.iter().enumerate(){r.slot(Place::Craft(i as u8),s,items);}
    for (i,&s) in a.cpu_grid.iter().enumerate(){r.slot(Place::CpuGrid(i as u8),s,items);}
    for (i,&s) in a.trade_session.inputs.iter().enumerate(){r.slot(Place::Trade(i as u8),s,items);}
    for (i,s) in [a.smithing.template,a.smithing.base,a.smithing.addition].into_iter().enumerate(){r.slot(Place::Smith(i as u8),s,items);}
    let d=a.world.dimension.id();
    for (i,c) in a.campfires.records().enumerate(){for (j,s) in c.slots.iter().enumerate(){r.slot(scalar(d,"campfire-live",i as u64,j as u16),s.as_ref().map(|s|s.input),items);}}
    chests_drops(&mut r,&a.world,&a.chests,&a.drops,items);technology(&mut r,d,&a.tech,items);
    world_others(&mut r,&a.world,items,Some(&a.mobs));station_slots(&mut r,d,&a.furnaces,&a.enchanting,&a.anvils,&a.brewing,&a.endgame,items);
    for d in &a.inactive{let i=d.dimension.id();for (n,c) in d.campfires.records().enumerate(){for (j,s) in c.slots.iter().enumerate(){r.slot(scalar(i,"campfire-live",n as u64,j as u16),s.as_ref().map(|s|s.input),items);}}chests_drops(&mut r,&d.world,&d.chests,&d.drops,items);technology(&mut r,i,&d.tech,items);
        world_others(&mut r,&d.world,items,Some(&d.mobs));station_slots(&mut r,i,&d.furnaces,&d.enchanting,&d.anvils,&d.brewing,&d.endgame,items);}
    if let Some(s)=&a.shulker_session{
        for (&id,row) in &s.boxes.records{for (j,&v) in row.chest.slots.iter().enumerate(){r.slot(scalar(d,"shulker",u64::from(id.get()),j as u16),v,items);}}
    }
    // Explicit owner barriers; do not claim they invalidate ordinary
    // saves with no egg. B1 only examines future egg acquisition/transfer.
    if a.grindstone_qa_open()||a.stonecutter_qa_open(){r.block(scalar(d,"private-station",0,0),Why::Opaque);}
    if a.eco.is_some()||a.eco_texto.is_some(){r.block(scalar(d,"eco-unverified",0,0),Why::Opaque);}
    if a.spawn_egg_room.is_some()||a.shulker_session.is_some()||a.city_profile.is_some(){r.block(scalar(d,"signed-scope",0,0),Why::Opaque);}
    r
}
fn inspect_cold(g:&SaveGame,items:&ItemRegistry)->Report{
    let mut r=Report::default();if let Some(p)=&g.player{player(&mut r,&p.survival,items);}
    let d=g.world.dimension.id();
    chests_drops(&mut r,&g.world,&g.chests,g.world.drop_records(),items);technology(&mut r,d,&g.tech,items);
    world_others(&mut r,&g.world,items,None);station_slots(&mut r,d,&g.furnaces,&g.enchanting,&g.anvils,&g.brewing,&g.endgame,items);
    for d in &g.others{let i=d.world.dimension.id();chests_drops(&mut r,&d.world,&d.chests,d.world.drop_records(),items);technology(&mut r,i,&d.tech,items);
        world_others(&mut r,&d.world,items,None);station_slots(&mut r,i,&d.furnaces,&d.enchanting,&d.anvils,&d.brewing,&d.endgame,items);}
    if g.ecossistema.is_some(){r.block(scalar(d,"eco-unverified",0,0),Why::Opaque);}
    r
}

#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_hopper_projection(r:&mut Report,w:&World,t:&TechState,active:impl Fn(ChunkPos)->bool,items:&ItemRegistry){
    let d=w.dimension.id();r.see(d,"h1-native-hopper-physical");
    for (&p,node) in &t.kinetic.nodes{
        let Some(slots)=node.common_hopper_slots()else{continue};
        if !slots.into_iter().flatten().any(egg){continue}
        let cp=ChunkPos::from_world(p.x,p.z);
        let valid=active(cp)&&w.is_resident(p)&&crate::block::is_hopper_block(w.get_block(p))
            &&w.chunk(cp).is_some_and(|c|c.edited)&&node.common_hopper_valid(items);
        if !valid{
            // Slot0 was already enumerated by the legacy survey. Tails
            // are real but unavailable/unsupported here, never erased.
            r.block(other(d,"h1-invalid-hopper",p,0,0),Why::Opaque);
            for (i,s) in slots.into_iter().enumerate().skip(1){r.slot(other(d,"h1-unavailable-tail",p,0,i as u16),s,items);}
            continue
        }
        for (i,v) in slots.into_iter().enumerate(){
            let Some(stack)=v.filter(|s|egg(*s))else{continue};
            let place=Place::Hopper(d,xyz(p),i as u8);
            if i==0{
                let legacy=other(d,"kinetic",p,0,2);
                // Remove only the same actual slot0 mirror and its one
                // unsupported classification; every other blocker stays.
                if r.rows.get(&legacy)!=Some(&stack)||!r.blockers.remove(&(legacy,Why::Unsupported)){
                    r.block(place,Why::StaleMirror);continue
                }
                r.rows.remove(&legacy);
            }
            r.slot(place,Some(stack),items);
            // Place::proven is deliberately unchanged everywhere else.
            // Only this detached report certifies an exact valid native
            // physical row, with plain Cow and every other blocker intact.
            if plain_cow(stack,items){r.blockers.remove(&(place,Why::Unsupported));}
        }
    }
}
#[cfg(feature="qa-normal-egg-hopper-ownership")]
fn h1_inspect_app(a:&App)->Report{
    let mut r=inspect_app(a);
    h1_hopper_projection(&mut r,&a.world,&a.tech,|cp|a.streamer.is_active(cp),&a.items);
    for dim in &a.inactive{
        // No active owner proof or chunk loading for an inactive hopper.
        h1_hopper_projection(&mut r,&dim.world,&dim.tech,|_|false,&a.items);
    }
    r
}

struct Scratch(std::path::PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn fresh()->(Scratch,Box<App>,crate::shell::WorldEntry){
    let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-normal-egg-holders-{}-{n}",std::process::id()));
    std::fs::create_dir(&root).unwrap();let worlds=root.join("mundos");
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));
    assert!(a.create_world_with_proof(&worlds,"Holder proof",197,GameMode::Survival,None).unwrap(),"{}",a.error_message);
    a.screen=ShellScreen::Playing;a.loading=None;a.grabbed=true;
    assert!(!a.spawn_egg_active()&&a.spawn_egg_room.is_none());
    assert!(a.eco.is_none()&&a.eco_texto.is_none());
    let e=a.current_world.as_ref().unwrap().clone();(Scratch(root),a,e)
}
fn mid((l,b,r,t):crate::hud::Rect)->(f32,f32){((l+r)*0.5,(b+t)*0.5)}
fn stack(a:&App,n:u8)->ItemStack{ItemStack::new(&a.items,spawn_egg::COW,n)}
fn at(a:&App,p:Place,n:u8){assert_eq!(inspect_app(a).rows.get(&p),Some(&stack(a,n)));}
fn total(a:&App,n:u32){assert_eq!(inspect_app(a).total(),n);}
fn no_stock(a:&App){let r=inspect_app(a);assert!(r.rows.is_empty()&&r.aggregate.is_empty(),"{r:?}");}
fn physical_fixture(a:&mut App)->(IVec3,IVec3,IVec3){
    let p=a.player.pos.block_pos();
    let left=p+IVec3::new(2,1,0);let right=left+IVec3::new(1,0,0);let barrel=left+IVec3::new(0,0,2);
    for b in [left,right,barrel]{assert!(a.world.is_resident(b));a.world.set_block_quiet(b+IVec3::new(0,1,0),crate::block::AIR);}
    a.world.set_block_quiet(left,storage::chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Left}));
    a.world.set_block_quiet(right,storage::chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Right}));
    a.world.set_block_quiet(barrel,crate::barrel::Facing(1).id());
    let l=world_chest_view(&a.world,left).unwrap();let r=world_chest_view(&a.world,right).unwrap();
    assert_eq!(l,r);assert_eq!(l.halves(),(left,Some(right)));assert_eq!(l.locate(27),Some((right,0)));
    (left,right,barrel)
}
fn export(name:&str,raw:&[u8]){if let Some(root)=std::env::var_os("TC_NORMAL_EGG_HOLDER_EXPORT"){
    let p=std::path::PathBuf::from(root);std::fs::create_dir_all(&p).unwrap();std::fs::write(p.join(name),raw).unwrap();
}}
fn signed_stack_bytes(raw:&[u8])->(Vec<Vec<u8>>,Vec<u8>){
    assert_eq!(save::save_version_of(raw),Some(save::spawn_egg_profile::VERSION));
    let n=raw.len()-16;let size=u32::from_le_bytes(raw[n..n+4].try_into().unwrap())as usize;let start=n-size;
    let payload=&raw[start..n];let count=u32::from_le_bytes(payload[..4].try_into().unwrap())as usize;
    let mut at=4;let mut rows=Vec::new();
    for _ in 0..count{let n=u16::from_le_bytes(payload[at..at+2].try_into().unwrap())as usize;at+=2;rows.push(payload[at..at+n].to_vec());at+=n;}
    let mut inner=raw[..start].to_vec();inner[4..8].copy_from_slice(&raw[n+4..n+8]);let crc=crate::texpack::crc32(&inner);inner.extend(crc.to_le_bytes());
    (rows,inner)
}
#[test]
fn normal_egg_holder_b1_actual_normal_ui_transfer_and_ordinary_cold(){
    let (_scratch,mut a,e)=fresh();let path=e.save_path.clone();
    no_stock(&a);let before=std::fs::read(&path).unwrap();
    let loaded=save::game_from_bytes(&before).unwrap();assert!(inspect_cold(&loaded,&a.items).rows.is_empty());
    assert!(!save::normal_egg_profile::header(&path));assert_ne!(save::save_version_of(&before),Some(save::spawn_egg_profile::VERSION));
    a.toggle_mode();assert!(a.survival.mode.is_creative());
    a.open_ui(2,2);a.switch_creative_tab(crate::hud::CreativeTab::SpawnEggs,false);
    assert_ne!(a.creative_tab,crate::hud::CreativeTab::SpawnEggs);
    a.switch_creative_tab(crate::hud::CreativeTab::Search,false);a.creative_search.clear();
    assert!(!a.creative_filtered().iter().any(|o|matches!(o,CreativeOffer::Item(id) if *id==spawn_egg::COW)));
    let offer=CreativeOffer::Item(spawn_egg::COW);
    let detached64=offer.pick(None,&a.items,false).unwrap();let detached1=offer.pick(None,&a.items,true).unwrap();
    assert_eq!((detached64.count,detached1.count),(64,1));no_stock(&a);
    a.close_ui();a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Survival);
    let(left,right,barrel)=physical_fixture(&mut a);
    a.survival.inventory.slots[0]=Some(stack(&a,7));
    a.survival.inventory.slots[9]=Some(stack(&a,11));
    let ordinary=ItemStack::new(&a.items,crate::item::ITEM_STONE,13);
    a.survival.inventory.slots[12]=Some(ordinary);
    a.select_hotbar(0);total(&a,18);
    let r=inspect_app(&a);r.candidate_transfer(Place::Main(0),Place::Offhand,stack(&a,7),None,&a.items).unwrap();
    a.swap_secondary();at(&a,Place::Offhand,7);total(&a,18);a.swap_secondary();at(&a,Place::Main(0),7);
    a.open_ui(2,2);let layout=a.personal_inventory_layout();a.mouse_ndc=mid(layout.inventory[9]);
    a.ui_click(true);let r=inspect_app(&a);assert_eq!(r.total(),18);assert!(r.rows.contains_key(&Place::Cursor));assert!(r.frozen().is_err());
    let cursor=a.cursor_stack.unwrap();r.candidate_transfer(Place::Cursor,Place::Main(10),cursor,None,&a.items).unwrap();
    a.mouse_ndc=mid(layout.inventory[10]);a.ui_click(false);assert!(a.cursor_stack.is_none());a.close_ui();total(&a,18);
    // Both logical openings refer to physical slots, no duplicate alias.
    a.open_chest(left);let(layout,_)=a.chest_layout_for(true);
    a.mouse_ndc=mid(layout.inventory[0]);a.ui_click(false);at(&a,Place::Cursor,7);
    let d=a.world.dimension.id();let k=Place::Chest(d,xyz(right),0);
    inspect_app(&a).candidate_transfer(Place::Cursor,k,stack(&a,7),None,&a.items).unwrap();
    a.mouse_ndc=mid(layout.chest[27]);a.ui_click(false);at(&a,k,7);a.close_ui();
    a.open_chest(right);let(layout,_)=a.chest_layout_for(true);a.mouse_ndc=mid(layout.chest[27]);a.ui_click(false);at(&a,Place::Cursor,7);
    a.mouse_ndc=mid(layout.chest[0]);a.ui_click(false);let lk=Place::Chest(d,xyz(left),0);at(&a,lk,7);a.close_ui();total(&a,18);
    a.open_chest(barrel);let(layout,_)=a.chest_layout_for(false);
    let moved=a.survival.inventory.slots[10].unwrap();a.mouse_ndc=mid(layout.inventory[10]);a.ui_click(false);
    a.mouse_ndc=mid(layout.chest[0]);a.ui_click(false);at(&a,Place::Chest(d,xyz(barrel),0),moved.count);a.close_ui();total(&a,18);
    a.survival.inventory.slots.swap(0,9);a.select_hotbar(0);let remaining=a.held_stack().unwrap().count;
    a.drop_key();assert_eq!(a.held_stack().unwrap().count,remaining-1);
    let drop_index=a.drops.iter().position(|v|v.stack.item==spawn_egg::COW).unwrap();let dk=Place::Drop(d,drop_index as u16);
    at(&a,dk,1);let frozen=inspect_app(&a).frozen().unwrap();assert_eq!(frozen.1[&dk],drop_bits(&a.drops[drop_index]));total(&a,18);
    for _ in 0..100{if let Some(drop)=a.drops.iter().find(|v|v.stack.item==spawn_egg::COW){a.player.pos=drop.pos;}
        update_drops(&mut a.drops,&a.world,a.player.pos,&mut a.survival.inventory,&a.items,0.05);
        if a.drops.iter().all(|v|v.stack.item!=spawn_egg::COW){break}
    }
    assert!(a.drops.iter().all(|v|v.stack.item!=spawn_egg::COW));total(&a,18);
    assert_ne!(inspect_app(&a).frozen().unwrap(),frozen);
    a.swap_to_dimension(Dimension::Infernal);assert_eq!(a.world.dimension,Dimension::Infernal);
    at(&a,lk,7);total(&a,18);
    a.swap_to_dimension(Dimension::Overworld);assert_eq!(a.world.dimension,Dimension::Overworld);at(&a,lk,7);total(&a,18);
    assert_eq!(a.survival.inventory.slots[12],Some(ordinary));
    assert_eq!(std::fs::read(&path).unwrap(),before);assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),before);
    a.screen=ShellScreen::Playing;
    for s in &mut a.survival.inventory.slots{if s.is_some_and(egg){*s=None;}}
    for c in a.chests.values_mut(){for s in &mut c.slots{if s.is_some_and(egg){*s=None;}}}
    no_stock(&a);assert!(a.save_game(),"{}",a.error_message);
    let ordinary_raw=std::fs::read(&path).unwrap();let g=save::game_from_bytes(&ordinary_raw).unwrap();
    assert!(inspect_cold(&g,&a.items).rows.is_empty());assert_eq!(g.player.as_ref().unwrap().survival.inventory.slots[12],Some(ordinary));
    let mut cold=Box::new(App::build(AudioEngine::silent_for_test));cold.current_world=Some(e);cold.load_save_from(&path).unwrap();cold.screen=ShellScreen::Playing;no_stock(&cold);
    assert_eq!(cold.survival.inventory.slots[12],Some(ordinary));export("holder-ordinary.dvxl",&ordinary_raw);
    println!("NORMAL_EGG_HOLDER_B1_UI_OK fresh_actual=1 ordinary_creative_hidden=1 detached_offer64_1=1 offhand_swap2=1 personal_split_cursor=1 actual_double_chest_both_sides=1 physical_two_halves=1 barrel=1 q_drop_pickup=1 frozen_drop8bits=1 active_inactive_swap2=1 total18=1 ordinary_egg_write_refused_unchanged=1 ordinary_noegg_cold=1");
}

#[test]
fn normal_egg_holder_b1_temporary_unsupported_and_signed_canonical(){
    let (_scratch,mut a,e)=fresh();let before=std::fs::read(&e.save_path).unwrap();
    let s=stack(&a,4);a.survival.inventory.slots[0]=Some(s);a.open_ui(2,2);
    let keys=[Place::Cursor,Place::Craft(0),Place::CpuGrid(0),Place::Trade(0),Place::Smith(0)];
    a.cursor_stack=Some(s);a.craft_grid.cells[0]=Some(s);a.cpu_grid[0]=Some(s);a.trade_session.inputs[0]=Some(s);a.smithing.template=Some(s);
    let observed=inspect_app(&a);assert_eq!(observed.total(),24);
    for key in keys{assert_eq!(observed.rows[&key],s);assert!(observed.blockers.contains(&(key,Why::Temporary)));}
    assert!(observed.frozen().is_err());
    let snapshot=inspect_app(&a);assert_eq!(snapshot.candidate_transfer(Place::Main(0),Place::CpuGrid(1),s,None,&a.items),Err(Why::Unsupported));assert_eq!(inspect_app(&a),snapshot);
    a.close_ui();total(&a,24);assert!(inspect_app(&a).blockers.is_empty());
    assert!(!crate::shulker_box::optional_contents_supported(s));
    let d=a.world.dimension.id();let item=other(d,"shulker",IVec3::new(0,0,0),1,0);
    let snapshot=inspect_app(&a);let held=a.survival.inventory.slots[0].unwrap();
    assert_eq!(snapshot.candidate_transfer(Place::Main(0),item,held,None,&a.items),Err(Why::Unsupported));assert_eq!(inspect_app(&a),snapshot);
    let wrong=ItemStack::new(&a.items,spawn_egg::PIG,1);a.survival.inventory.slots[30]=Some(wrong);
    assert!(inspect_app(&a).blockers.contains(&(Place::Main(30),Why::ForeignEgg)));
    a.survival.inventory.slots[30]=None;
    let p=IVec3::new(10_000,220,10_000);let mut c=ChestState::new();c.slots[0]=Some(s);a.chests.insert(p,c);
    assert!(!a.world.is_resident(p));let count=a.world.chunk_count();let r=inspect_app(&a);assert!(r.blockers.contains(&(Place::Chest(d,xyz(p),0),Why::UnknownChest)));
    assert_eq!(a.world.chunk_count(),count);a.chests.remove(&p);
    assert_eq!(std::fs::read(&e.save_path).unwrap(),before);
    // Actual SEG1 serializer canonical slot bytes for equal but distinct
    // physical player and ground holders (never ordinary NEO).
    let mut world=World::new(save::spawn_egg_profile::SEED);
    let pos=Vec3::new(4.5,220.,4.5);let mut player=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());
    player.survival.inventory.slots[0]=Some(s);
    let drop=DroppedItem::new(s,pos,Vec3::ZERO);world.set_drop_records(&[drop],&a.items).unwrap();
    let signed=save::game_to_bytes(&world,Some(&player),&HashMap::new());assert!(!signed.is_empty());
    let (canon,stripped)=signed_stack_bytes(&signed);assert_eq!(canon.len(),2);assert_eq!(canon[0],canon[1]);assert!(!canon[0].is_empty());
    let cold=save::game_from_bytes(&signed).unwrap();let view=inspect_cold(&cold,&a.items);
    assert_eq!(view.total(),8);assert_eq!(view.rows[&Place::Main(0)],s);assert_eq!(view.rows[&Place::Drop(0,0)],s);
    assert_eq!(view.drops[&Place::Drop(0,0)],drop_bits(&drop));assert!(save::game_from_bytes(&stripped).is_err());
    let foreign=e.dir.join("foreign-signed.dvxl");std::fs::write(&foreign,&signed).unwrap();assert!(prepare_open(&foreign).is_err());
    export("holder-signed.dvxl",&signed);export("holder-signed-stripped.dvxl",&stripped);
    println!("NORMAL_EGG_HOLDER_B1_TEMP_COLD_OK temporary5=1 actual_close_returns=1 unsupported_transfer_no_mutation=1 existing_shulker_refusal=1 foreign_egg=1 unknown_chest_no_load=1 ordinary_file_unchanged=1 signed_canonical_equal_slots=2 physical_player_drop_cold=2 stripped_refused=1 signed_foreign_App_refused=1");
}

#[test]
fn normal_egg_holder_b1_real_digital_collapse_diagnostic(){
    use crate::{tech::{MachineKind,VoltageTier,TECH_TICK_SECS},block::*};
    let (_scratch,mut a,e)=fresh();let old=std::fs::read(&e.save_path).unwrap();
    // Actual powered network per existing repository integration fixture.
    let at=a.player.pos.block_pos()+IVec3::new(0,2,0);
    let gen=at;let controller=at+IVec3::new(2,0,0);let drive=at+IVec3::new(4,0,0);let terminal=at+IVec3::new(5,0,0);
    for p in [gen,controller,drive,terminal,at+IVec3::new(1,0,0),at+IVec3::new(3,0,0)]{assert!(a.world.is_resident(p));}
    a.world.set_block_quiet(gen,MachineKind::Generator.block());a.tech.ensure_machine(gen,MachineKind::Generator,VoltageTier::Low);
    a.tech.machines.get_mut(&gen).unwrap().fuel=Some(ItemStack::new(&a.items,crate::item::ITEM_COAL,8));
    for x in [1,3]{let p=at+IVec3::new(x,0,0);a.world.set_block_quiet(p,conduit_block(0));a.tech.ensure_conduit(p);}
    a.world.set_block_quiet(controller,STORAGE_CONTROLLER);a.tech.ensure_machine(controller,MachineKind::StorageController,VoltageTier::Low);
    for (p,b) in [(drive,STORAGE_DRIVE),(terminal,STORAGE_TERMINAL)]{a.world.set_block_quiet(p,b);a.tech.ensure_digital_device(p,b);}
    assert!(a.tech.digital.drives.get_mut(&drive).unwrap().insert_cell_item(crate::item::ITEM_STORAGE_CELL_1K));
    for _ in 0..5{a.tech.tick(&mut a.world,&mut a.chests,&mut a.furnaces,TECH_TICK_SECS,&a.items);}
    let status=a.tech.digital.status_for(&a.world,&a.tech.machines,terminal).unwrap();assert!(status.powered);
    let s=stack(&a,9);a.survival.inventory.slots[0]=Some(s);
    let before=inspect_app(&a);assert_eq!(before.total(),9);assert!(before.aggregate.is_empty());
    let target=other(a.world.dimension.id(),"drive-cell",drive,0,0);
    assert_eq!(before.candidate_transfer(Place::Main(0),target,s,None,&a.items),Err(Why::Unsupported));
    assert_eq!(inspect_app(&a),before);assert_eq!(a.survival.inventory.slots[0],Some(s));
    // Legacy method accepts plain Cow. Demonstrate collapse and recovery
    // in detached scratch only, do not claim a runtime fix.
    assert!(crate::digital::is_storable(&s));let detached=a.survival.inventory.slots[0].take().unwrap();
    assert!(a.tech.digital.deposit(&a.world,&a.tech.machines,terminal,detached).is_none());
    let after=inspect_app(&a);assert_eq!(after.total(),0);assert_eq!(after.aggregate.get(&(target,spawn_egg::COW)),Some(&9));
    assert!(after.blockers.contains(&(target,Why::Aggregate)));assert!(after.frozen().is_err());
    let returned=a.tech.digital.withdraw(&a.world,&a.tech.machines,terminal,spawn_egg::COW,64,&a.items).unwrap();assert_eq!(returned,s);
    a.survival.inventory.slots[0]=Some(returned);assert_eq!(inspect_app(&a),before);
    a.survival.inventory.slots[0]=None;assert_eq!(std::fs::read(&e.save_path).unwrap(),old);
    println!("NORMAL_EGG_HOLDER_B1_DIGITAL_OK powered_actual=1 candidate_refused_before_mutation=1 legacy_deposit_collapses_count9=1 aggregate_detected_refused=1 actual_withdraw_conservation9=1 ordinary_file_unchanged=1 no_legacy_runtime_fix_claim=1");
}

#[cfg(feature="qa-normal-egg-acquisition")]
#[path="normal_egg_acquisition.rs"] pub(super) mod acquisition;
