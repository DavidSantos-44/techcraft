//! Source-backed, isolated standing-torch support closure for fictional
//! game terrain. The caller supplies the complete selected-cell order;
//! the projection is not an assertion about Java's global shuffle RNG.
//! Direct and indirect destruction have different loot context. All
//! support observations and archive capacity precede any real edit.
use crate::{block::{self as b,BlockId},math::IVec3,world::World,
    creeper_game_block_effect::Plan,creeper_game_block_commit::{self as mutation,Receipt},
    creeper_game_loot::DropRule,creeper_game_effect::Power,vanilla_data::VanillaData,
    vanilla_loot::{LootContext,block_state_props},item::{ItemRegistry,persistable_stack},
    drops::{DroppedItem,DROP_ARCHIVE_LIMIT,validate_archive}};
use std::collections::{BTreeMap,BTreeSet,HashSet};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum RemovalKind{Direct,LostSupport}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Removal{pub pos:IVec3,pub block:BlockId,pub kind:RemovalKind}
type Key=(i32,i32,i32);
fn key(p:IVec3)->Key{(p.x,p.y,p.z)}
fn pos(k:Key)->IVec3{IVec3::new(k.0,k.1,k.2)}
#[cfg(feature="qa-creeper-plant-support")]
fn ground_plant(id:BlockId)->bool{
    matches!(id,b::FLOWER|b::DANDELION|b::SAPLING|b::TALL_GRASS|crate::betula::SAPLING)
}
#[cfg(feature="qa-creeper-falling-support")]
fn dry_falling(id:BlockId)->bool{matches!(id,b::SAND|b::GRAVEL)}
#[cfg(feature="qa-creeper-falling-support")]
fn observe_dry_falling_ground(world:&World,p:IVec3,seen:&mut BTreeMap<Key,BlockId>)->Option<()>{
    let floor=p+IVec3::new(0,-1,0);
    if floor.y<0||!world.is_resident(floor){return None;}
    let id=world.get_block(floor);
    if id!=b::AIR&&(!safe_neighbor(id)||!b::is_full_cube(id)||!world.registry.get(id).solid){return None;}
    if seen.insert(key(floor),id).is_some_and(|prior|prior!=id){return None;}
    Some(())
}
fn simple_direct(id:BlockId)->bool{
    #[cfg(feature="qa-creeper-plant-support")]
    if ground_plant(id){return true;}
    #[cfg(feature="qa-creeper-falling-support")]
    if dry_falling(id){return true;}
    #[cfg(feature="qa-creeper-ladder-support")]
    if b::ladder_facing(id).is_some(){return true;}
    // Only these stable floor/support materials are proved by this
    // narrow candidate. Falling blocks and callback-bearing blocks
    // are not admitted, even if another old isolated commit did.
    matches!(id,b::STONE|b::COBBLESTONE|b::DEEPSLATE|b::DIRT|b::GRASS|b::GLASS
        |b::PLANKS|b::SANDSTONE|b::STONE_BRICKS|b::TORCH)
}
fn safe_neighbor(id:BlockId)->bool{
    // Only a water source neighboring a removed dry block is admitted.
    // Direct fluid destruction, flowing/lava cells, waterlogging and
    // submerged attachment survival remain separate and are refused.
    #[cfg(feature="qa-creeper-water-bank")]
    if id==b::WATER{return true;}
    simple_direct(id)||matches!(id,b::AIR|b::OBSIDIAN|b::BEDROCK)
}
#[cfg(not(feature="qa-creeper-ladder-support"))]
const NEIGHBORS:[IVec3;6]=[IVec3{x:0,y:1,z:0},IVec3{x:0,y:-1,z:0},IVec3{x:1,y:0,z:0},
    IVec3{x:-1,y:0,z:0},IVec3{x:0,y:0,z:1},IVec3{x:0,y:0,z:-1}];
// Source BlockBehaviour.UPDATE_SHAPE_ORDER: W,E,N,S,D,U.
// Under the narrow dry attachment feature, leaf closures use this
// identified order; no claim about a complete Level neighbor queue.
#[cfg(feature="qa-creeper-ladder-support")]
const NEIGHBORS:[IVec3;6]=[IVec3{x:-1,y:0,z:0},IVec3{x:1,y:0,z:0},IVec3{x:0,y:0,z:-1},
    IVec3{x:0,y:0,z:1},IVec3{x:0,y:-1,z:0},IVec3{x:0,y:1,z:0}];
const UP:IVec3=IVec3{x:0,y:1,z:0};
fn supported_by_delta(id:BlockId,d:IVec3)->bool{
    if d==UP&&id==b::TORCH{return true;}
    #[cfg(feature="qa-creeper-plant-support")]
    if d==UP&&ground_plant(id){return true;}
    #[cfg(feature="qa-creeper-ladder-support")]
    if let Some(facing)=b::ladder_facing(id){
        let(dx,dz)=b::facing_offset(facing);
        return d==IVec3::new(dx,0,dz);
    }
    false
}
fn attachment(id:BlockId)->bool{
    #[cfg(feature="qa-creeper-plant-support")]
    if ground_plant(id){return true;}
    #[cfg(feature="qa-creeper-ladder-support")]
    if b::ladder_facing(id).is_some(){return true;}
    id==b::TORCH
}

/// Java BushBlock.canSurvive checks the block below; mayPlaceOn
/// accepts the DIRT tag or farmland. This carrier only admits the
/// two already known full soil materials, not farmland or other tags.
/// BushBlock.updateShape checks survival on any shape notification,
/// so record a neighboring plant's original support even when that
/// ground cell was not selected by the ray plan.
#[cfg(feature="qa-creeper-plant-support")]
fn observe_plant_ground(world:&World,p:IVec3,seen:&mut BTreeMap<Key,BlockId>)->Option<()>{
    let floor=p+IVec3::new(0,-1,0);
    if !world.is_resident(floor){return None;}
    let id=world.get_block(floor);
    if !matches!(id,b::DIRT|b::GRASS){return None;}
    if seen.insert(key(floor),id).is_some_and(|previous|previous!=id){return None;}
    Some(())
}
/// Source 1.21.1 Util.shuffle uses descending Fisher–Yates with
/// nextInt(i) and the exchange at i-1. The caller explicitly owns
/// the original order and bounded random stream; this does NOT assert
/// that TechCraft's canonical ray set is Java's HashSet iteration order.
pub(crate) fn source_shuffle_order(plan:&Plan,mut draw:impl FnMut(u32)->Option<u32>)->Option<Vec<IVec3>>{
    if plan.cells.len()>32768||plan.cells.windows(2).any(|w|key(w[0].0)>=key(w[1].0)){return None;}
    let mut order:Vec<_>=plan.cells.iter().map(|&(p,_)|p).collect();
    for i in (2..=order.len()).rev(){
        let j=usize::try_from(draw(i as u32)?).ok()?;
        if j>=i{return None;}
        order.swap(i-1,j);
    }
    Some(order)
}

#[derive(Clone,Debug)]
pub(crate) struct SupportPlan{
    original:Plan,
    observed:BTreeMap<Key,BlockId>,
    removals:Vec<Removal>,
    #[cfg(feature="qa-creeper-falling-support")]
    falling:Vec<(IVec3,BlockId)>,
}
impl SupportPlan{
    pub(crate) fn removals(&self)->&[Removal]{&self.removals}
    pub(crate) fn prepare(world:&World,plan:&Plan,order:&[IVec3])->Option<Self>{
        mutation::preflight_with(world,plan,simple_direct)?;
        // Require a permutation including selected air. This lets a
        // later precise shuffle provide its full order, not a guessed
        // hash order or mutable post-drop iteration.
        if order.len()!=plan.cells.len()||order.len()>32768{return None;}
        let all:BTreeSet<Key>=plan.cells.iter().map(|(p,_)|key(*p)).collect();
        let given:BTreeSet<Key>=order.iter().map(|p|key(*p)).collect();
        if all!=given||given.len()!=order.len(){return None;}
        let mut seen=BTreeMap::new();let mut removed=HashSet::new();let mut result=Vec::new();
        #[cfg(feature="qa-creeper-falling-support")]
        let(mut falling,mut falling_seen)=(Vec::new(),HashSet::new());
        for &p in order{
            let id=plan.cells[plan.cells.binary_search_by_key(&key(p),|r|key(r.0)).ok()?].1;
            if id==b::AIR||removed.contains(&p){continue;}
            let mut pending=[None;7];pending[0]=Some(Removal{pos:p,block:id,kind:RemovalKind::Direct});let mut pending_len=1;
            // Source updateShape runs when the support is changed to
            // air, before the next selected block's explosion hit.
            while pending_len>0{
                pending_len-=1;let r=pending[pending_len].take()?;
                if !removed.insert(r.pos){return None;}
                #[cfg(feature="qa-creeper-ladder-support")]
                if b::ladder_facing(r.block).is_some()&&!crate::building::ladder_supported(world,r.pos){return None;}
                #[cfg(feature="qa-creeper-plant-support")]
                if ground_plant(r.block){observe_plant_ground(world,r.pos,&mut seen)?;}
                result.push(r);let mut attached=[None;6];let mut attached_len=0;
                for d in NEIGHBORS{
                    let q=r.pos+d;
                    if !(0..crate::chunk::WORLD_HEIGHT).contains(&q.y){continue;}
                    if !world.is_resident(q){return None;}
                    let original=world.get_block(q);
                    if seen.insert(key(q),original).is_some_and(|prior|prior!=original){return None;}
                    if removed.contains(&q){continue;}
                    if !safe_neighbor(original){return None;}
                    #[cfg(feature="qa-creeper-plant-support")]
                    if ground_plant(original){observe_plant_ground(world,q,&mut seen)?;}
                    #[cfg(feature="qa-creeper-falling-support")]
                    if dry_falling(original)&&falling_seen.insert(q){falling.push((q,original));}
                    if supported_by_delta(original,d){
                        // Dry standing torches and directional ladders
                        // are leaf attachments, not supports themselves.
                        if attachment(r.block){return None;}
                        attached[attached_len]=Some(Removal{pos:q,block:original,kind:RemovalKind::LostSupport});attached_len+=1;
                    }
                }
                if pending_len+attached_len>pending.len(){return None;}
                for next in attached[..attached_len].iter().rev(){pending[pending_len]=*next;pending_len+=1;}
                if result.len()>32768||seen.len()>196608{return None;}
            }
        }
        #[cfg(feature="qa-creeper-falling-support")]
        {
            // A selected sand/gravel removed later by the same terminal
            // must not be scheduled as a surviving game block.
            falling.retain(|(p,_)|!removed.contains(p));
            for &(p,_) in &falling{observe_dry_falling_ground(world,p,&mut seen)?;}
        }
        Some(Self{original:plan.clone(),observed:seen,removals:result,
            #[cfg(feature="qa-creeper-falling-support")] falling})
    }
    fn validate(&self,world:&World)->Option<()>{
        mutation::preflight_with(world,&self.original,simple_direct)?;
        if self.observed.iter().any(|(&k,&id)|!world.is_resident(pos(k))||world.get_block(pos(k))!=id){return None;}
        for r in &self.removals{
            if !world.is_resident(r.pos)||world.get_block(r.pos)!=r.block{return None;}
        }
        Some(())
    }
    fn commit(self,world:&mut World)->Option<Receipt>{
        self.validate(world)?;
        let mut out=Receipt::default();
        for r in self.removals{
            assert_eq!(world.set_block_quiet(r.pos,b::AIR),r.block);
            assert_eq!(world.get_block(r.pos),b::AIR);
            out.changed.push(r.pos);out.destroyed.push((r.pos,r.block));
        }
        Some(out)
    }
}
pub(crate) struct PreparedSupportLoot{support:SupportPlan,drops:Vec<DroppedItem>}
impl PreparedSupportLoot{
    pub(crate) fn removals(&self)->&[Removal]{self.support.removals()}
    pub(crate) fn prepare(world:&World,plan:&Plan,order:&[IVec3],items:&ItemRegistry,data:&VanillaData,
        rule:DropRule,mut seed:impl FnMut()->Option<u64>)->Option<Self>{
        let support=SupportPlan::prepare(world,plan,order)?;
        #[cfg(feature="qa-creeper-plant-support")]
        if support.removals().iter().any(|r|ground_plant(r.block))&&!data.plant_support_catalog(){return None;}
        for r in support.removals(){data.block_loot(r.block)?;}
        let mut drops=Vec::new();
        for r in support.removals(){
            let mut ctx=LootContext::new(seed()?);
            ctx.has_entity=r.kind==RemovalKind::Direct;
            ctx.block_props=block_state_props(r.block);
            ctx.explosion_radius=match (r.kind,rule){
                (RemovalKind::Direct,DropRule::Decay(Power::Ordinary))=>Some(3.),
                (RemovalKind::Direct,DropRule::Decay(Power::Charged))=>Some(6.),
                _=>None,
            };
            for stack in data.roll_loot(data.block_loot(r.block)?,&ctx,items){
                if !persistable_stack(stack,items){return None;}
                drops.push(DroppedItem::from_block(stack,r.pos));
            }
        }
        validate_archive(&drops,items).ok()?;
        Some(Self{support,drops})
    }
    pub(crate) fn commit(self,world:&mut World,items:&ItemRegistry,output:&mut Vec<DroppedItem>)->Option<Receipt>{
        #[cfg(feature="qa-creeper-falling-support")]
        if !self.support.falling.is_empty(){return None;}
        if output.len().checked_add(self.drops.len())?>DROP_ARCHIVE_LIMIT{return None;}
        validate_archive(output,items).ok()?;
        let result=self.support.commit(world)?;
        output.extend(self.drops);
        Some(result)
    }
    #[cfg(feature="qa-creeper-falling-support")]
    pub(crate) fn falling_notices(&self)->&[(IVec3,BlockId)]{&self.support.falling}
    #[cfg(feature="qa-creeper-falling-support")]
    pub(crate) fn commit_with_falling(self,world:&mut World,items:&ItemRegistry,output:&mut Vec<DroppedItem>,
        falling:&mut crate::falling_blocks::FallingRuntime,is_active:impl Fn(crate::chunk::ChunkPos)->bool)->Option<Receipt>{
        if output.len().checked_add(self.drops.len())?>DROP_ARCHIVE_LIMIT{return None;}
        validate_archive(output,items).ok()?;
        let notices=falling.prepare_signed_support(world,&self.support.falling,is_active)?;
        let result=self.support.commit(world)?;
        falling.publish_signed_support(notices);
        output.extend(self.drops);
        Some(result)
    }
}

#[cfg(test)]
fn source_world()->World{
    let mut w=World::new(91);w.ensure_chunk(crate::chunk::ChunkPos::new(0,0));
    for x in 0..16{for z in 0..16{for y in 236..256{w.set_block_quiet(IVec3::new(x,y,z),b::AIR);}}}
    w
}
#[cfg(test)]
fn ordered(plan:&Plan,first:IVec3)->Vec<IVec3>{
    let mut order:Vec<_>=plan.cells.iter().map(|&(p,_)|p).collect();
    let i=order.iter().position(|p|*p==first).unwrap();order.swap(0,i);order
}
#[test]
fn creeper_torch_support_source_selected_order_and_stale_closure(){
    use crate::creeper_game_block_effect::{self as select,Cell};
    let mut world=source_world();
    let base=IVec3::new(8,247,8);let torch=base+UP;
    world.set_block_quiet(base,b::STONE);world.set_block_quiet(torch,b::TORCH);
    assert_eq!(select::actual_cell(&world,torch),Cell::Known{block:b::TORCH,resistance:Some(0.)});
    let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
    assert_eq!(plan.nonempty().count(),2);
    assert!(mutation::preflight_known(&world,&plan).is_none(),"old simple commit must still refuse torch");
    let _=world.drenar_mudancas();
    let order1=ordered(&plan,base);let order2=ordered(&plan,torch);
    let a=SupportPlan::prepare(&world,&plan,&order1).unwrap();
    let b=SupportPlan::prepare(&world,&plan,&order2).unwrap();
    assert_eq!(a.removals(),&[Removal{pos:base,block:crate::block::STONE,kind:RemovalKind::Direct},
        Removal{pos:torch,block:crate::block::TORCH,kind:RemovalKind::LostSupport}]);
    assert_eq!(b.removals(),&[Removal{pos:torch,block:crate::block::TORCH,kind:RemovalKind::Direct},
        Removal{pos:base,block:crate::block::STONE,kind:RemovalKind::Direct}]);
    let mut wrong=order1.clone();wrong[1]=wrong[0];
    assert!(SupportPlan::prepare(&world,&plan,&wrong).is_none());
    assert!(world.drenar_mudancas().0.is_empty());
    let got=a.commit(&mut world).unwrap();
    assert_eq!(got.changed,vec![base,torch]);
    assert_eq!(world.get_block(base),crate::block::AIR);assert_eq!(world.get_block(torch),crate::block::AIR);
    let (journal,overflow)=world.drenar_mudancas();assert!(!overflow);
    assert_eq!(journal.into_iter().filter_map(|m|if let crate::world::MudancaMundo::Edicao(p)=m{Some(p)}else{None}).collect::<Vec<_>>(),got.changed);
    assert!(b.commit(&mut world).is_none());assert!(world.drenar_mudancas().0.is_empty());

    // Find a real ray plan at the edge that reaches soil but never
    // visits the torch above. The attachment must be tracked anyway.
    world.set_block_quiet(base,crate::block::DIRT);world.set_block_quiet(torch,crate::block::TORCH);
    let plan=(0..=40).find_map(|i|{
        let y=244.0+0.05*f64::from(i);
        let p=select::select(Power::Ordinary,[8.5,y,8.5],|v|select::actual_cell(&world,v),||Some(0.)).unwrap();
        (p.nonempty().any(|&(v,_)|v==base)&&!p.observed.iter().any(|&(v,_)|v==torch)).then_some(p)
    }).expect("real edge support-only ray witness");
    let order:Vec<_>=plan.cells.iter().map(|&(p,_)|p).collect();
    let indirect=SupportPlan::prepare(&world,&plan,&order).unwrap();
    assert_eq!(indirect.removals().len(),2);assert_eq!(indirect.removals()[1].kind,RemovalKind::LostSupport);
    let stale=indirect.clone();let _=world.drenar_mudancas();
    world.set_block_quiet(torch,crate::block::AIR);let _=world.drenar_mudancas();
    assert!(plan.still_current(&world),"torch wasn't a source ray observation");
    assert!(stale.commit(&mut world).is_none());assert_eq!(world.get_block(base),crate::block::DIRT);
    assert!(world.drenar_mudancas().0.is_empty());
    world.set_block_quiet(torch,crate::block::TORCH);let _=world.drenar_mudancas();
    assert_eq!(indirect.commit(&mut world).unwrap().changed,vec![base,torch]);
    println!("CREEPER_TORCH_SUPPORT_ORDER_OK source_resistance0=1 old_commit_refuses=1 support_first_indirect=1 direct_first=1 no_duplicate=1 actual_unselected=1 stale_neighbor_refused=1 real_journal=1");
}
#[test]
fn creeper_torch_support_loot_context_and_archive_transaction(){
    use crate::{creeper_game_block_effect as select,item::{ITEM_TORCH,ITEM_DIRT,ItemStack}};
    let mut world=source_world();let base=IVec3::new(8,247,8);let torch=base+UP;
    world.set_block_quiet(base,b::DIRT);world.set_block_quiet(torch,b::TORCH);
    let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
    assert_eq!(plan.nonempty().count(),2);
    let first=ordered(&plan,base);let direct=ordered(&plan,torch);
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-torch-support-{}-{nonce}",std::process::id()));
    let dir=root.join("data/minecraft/loot_table/blocks");std::fs::create_dir_all(&dir).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    // Authored synthetic fixture counts expose the context distinction;
    // no original Java loot table is embedded.
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    std::fs::write(dir.join("dirt.json"),table("dirt",1)).unwrap();
    let items=ItemRegistry::new();
    let partial=crate::vanilla_data::load_from_path(&root).unwrap();let mut draws=0;
    assert!(PreparedSupportLoot::prepare(&world,&plan,&first,&items,&partial,DropRule::Decay(Power::Ordinary),||{draws+=1;Some(7)}).is_none());assert_eq!(draws,0);
    std::fs::write(dir.join("torch.json"),table("torch",16)).unwrap();
    let catalog=crate::vanilla_data::load_from_path(&root).unwrap();
    let support=PreparedSupportLoot::prepare(&world,&plan,&first,&items,&catalog,DropRule::Decay(Power::Ordinary),||Some(7)).unwrap();
    let blast=PreparedSupportLoot::prepare(&world,&plan,&direct,&items,&catalog,DropRule::Decay(Power::Ordinary),||Some(7)).unwrap();
    let count=|r:&PreparedSupportLoot|r.drops.iter().filter(|d|d.stack.item==ITEM_TORCH).map(|d|u32::from(d.stack.count)).sum::<u32>();
    assert_eq!(count(&support),16);assert!(count(&blast)<16);
    let mut ground=vec![DroppedItem::from_block(ItemStack::new(&items,ITEM_DIRT,1),base);DROP_ARCHIVE_LIMIT];
    let _=world.drenar_mudancas();
    assert!(PreparedSupportLoot::prepare(&world,&plan,&first,&items,&catalog,DropRule::Decay(Power::Ordinary),||Some(7)).unwrap().commit(&mut world,&items,&mut ground).is_none());
    assert_eq!(world.get_block(base),b::DIRT);assert_eq!(world.get_block(torch),b::TORCH);
    assert_eq!(ground.len(),DROP_ARCHIVE_LIMIT);assert!(world.drenar_mudancas().0.is_empty());
    ground.clear();support.commit(&mut world,&items,&mut ground).unwrap();
    assert_eq!(ground.iter().filter(|d|d.stack.item==ITEM_TORCH).map(|d|u32::from(d.stack.count)).sum::<u32>(),16);
    let n=ground.len();assert!(blast.commit(&mut world,&items,&mut ground).is_none());assert_eq!(ground.len(),n);
    println!("CREEPER_TORCH_SUPPORT_LOOT_OK actual_local_fixture=1 support_no_decay=16 direct_decay_less=1 missing_no_draw=1 archive_atomic=1 no_replay=1");
}

#[test]
fn creeper_torch_support_source_shuffle_all_selected_air_and_bounds(){
    use crate::creeper_game_block_effect as select;
    use crate::slime_spawn::{NaturalDraws,SchedulerRandom};
    let cells=(0..5).map(|x|(IVec3::new(x,10,0),if x==2{b::TORCH}else{b::AIR})).collect();
    let p=Plan{cells,observed:Vec::new(),draws:1352};
    let mut bounds=Vec::new();let mut values=[0,1,0,1].into_iter();
    let ordered=source_shuffle_order(&p,|n|{bounds.push(n);values.next()}).unwrap();
    assert_eq!(bounds,vec![5,4,3,2]);assert_eq!(ordered.iter().map(|p|p.x).collect::<Vec<_>>(),vec![2,3,4,1,0]);
    assert!(source_shuffle_order(&p,|n|Some(n)).is_none());
    let empty=Plan{cells:vec![],observed:Vec::new(),draws:1352};
    assert!(source_shuffle_order(&empty,|_|panic!("no draw for zero")).unwrap().is_empty());
    let single=Plan{cells:vec![(IVec3::new(0,0,0),b::AIR)],observed:Vec::new(),draws:1352};
    assert_eq!(source_shuffle_order(&single,|_|panic!("no draw for one")).unwrap().len(),1);
    let mut world=source_world();let base=IVec3::new(8,247,8);let torch=base+UP;
    world.set_block_quiet(base,b::STONE);world.set_block_quiet(torch,b::TORCH);
    let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
    let mut support_first=false;let mut torch_first=false;
    for seed in 0..32{
        let mut rng=SchedulerRandom::direct_reference_seed(seed);
        let order=source_shuffle_order(&plan,|n|rng.bounded(n)).unwrap();
        let effect=SupportPlan::prepare(&world,&plan,&order).unwrap();
        let kind=effect.removals().iter().find(|r|r.pos==torch).unwrap().kind;
        support_first|=kind==RemovalKind::LostSupport;torch_first|=kind==RemovalKind::Direct;
        if support_first&&torch_first{break;}
    }
    assert!(support_first&&torch_first);
    println!("CREEPER_TORCH_SUPPORT_SHUFFLE_OK source_descending_bounds=1 selected_air_included=1 no_draw_zero_one=1 invalid_refused=1 actual_both_orders=1 canonical_initial_not_java_hashset=1");
}

#[cfg(all(test,feature="qa-creeper-ladder-support"))]
#[test]
fn creeper_torch_support_source_dry_ladders_all_four_faces_and_leaf_order(){
    use crate::creeper_game_block_effect::{self as select,Cell};
    let mut world=source_world();let base=IVec3::new(8,247,8);
    let west=base+IVec3::new(-1,0,0);let east=base+IVec3::new(1,0,0);
    let north=base+IVec3::new(0,0,-1);let south=base+IVec3::new(0,0,1);let torch=base+UP;
    let attachments=[(west,b::LADDER_WEST),(east,b::LADDER_EAST),(north,b::LADDER_NORTH),(south,b::LADDER_SOUTH),(torch,b::TORCH)];
    world.set_block_quiet(base,b::DIRT);
    for(p,id)in attachments{
        world.set_block_quiet(p,id);
        if b::ladder_facing(id).is_some(){
            assert!(crate::building::ladder_supported(&world,p));
            assert_eq!(select::actual_cell(&world,p),Cell::Known{block:id,resistance:Some(0.4)});
            assert_eq!(crate::creeper_materials::known(id).unwrap().resistance.to_bits(),0x3ecccccd);
            assert!(!crate::creeper_materials::known(id).unwrap().simple_commit);
        }
    }
    let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
    assert!(plan.nonempty().any(|&(p,_)|p==base));assert!(plan.nonempty().any(|&(p,_)|p==west));
    assert!(mutation::preflight_known(&world,&plan).is_none());
    let first=ordered(&plan,base);let direct=ordered(&plan,west);
    let support=SupportPlan::prepare(&world,&plan,&first).unwrap();
    let expected=std::iter::once(Removal{pos:base,block:b::DIRT,kind:RemovalKind::Direct})
        .chain(attachments.into_iter().map(|(p,id)|Removal{pos:p,block:id,kind:RemovalKind::LostSupport})).collect::<Vec<_>>();
    assert_eq!(support.removals(),expected.as_slice());
    let direct_first=SupportPlan::prepare(&world,&plan,&direct).unwrap();
    assert_eq!(direct_first.removals()[0],Removal{pos:west,block:b::LADDER_WEST,kind:RemovalKind::Direct});
    assert_eq!(direct_first.removals().len(),6);
    assert_eq!(direct_first.removals().iter().filter(|r|r.pos==west).count(),1);
    // Actual selected support can reach an outer attachment that was
    // not itself selected. The support closure still owns it.
    let edge=(0..=60).find_map(|i|{
        let x=4.5+0.05*f64::from(i);
        let p=select::select(Power::Ordinary,[x,247.5,8.5],|p|select::actual_cell(&world,p),||Some(0.5))?;
        (p.nonempty().any(|&(p,_)|p==base)&&!p.cells.iter().any(|&(p,_)|p==east)).then_some(p)
    }).expect("actual selected support, unselected far ladder");
    let edged=SupportPlan::prepare(&world,&edge,&ordered(&edge,base)).unwrap();
    assert!(edged.removals().contains(&Removal{pos:east,block:b::LADDER_EAST,kind:RemovalKind::LostSupport}));
    let _=world.drenar_mudancas();
    world.set_block_quiet(east,b::LADDER_NORTH);
    let _=world.drenar_mudancas();assert!(support.commit(&mut world).is_none());assert!(world.drenar_mudancas().0.is_empty());
    world.set_block_quiet(east,b::LADDER_EAST);
    let _=world.drenar_mudancas();
    assert_eq!(direct_first.commit(&mut world).unwrap().destroyed.len(),6);
    for(p,_)in attachments{assert_eq!(world.get_block(p),b::AIR);}
    assert_eq!(world.get_block(base),b::AIR);
    println!("CREEPER_DRY_LADDER_SUPPORT_OK faces=4 source_shape_order=1 actual_unselected=1 direct_once=1 stale_atomic=1 no_orphan=1");
}

#[cfg(all(test,feature="qa-creeper-ladder-support"))]
#[test]
fn creeper_torch_support_dry_ladder_loot_and_unverified_support_refusal(){
    use crate::{creeper_game_block_effect as select,item::{ITEM_LADDER,ITEM_TORCH}};
    let mut world=source_world();let base=IVec3::new(8,247,8);let north=base+IVec3::new(0,0,-1);let torch=base+UP;
    world.set_block_quiet(base,b::DIRT);world.set_block_quiet(north,b::LADDER_NORTH);world.set_block_quiet(torch,b::TORCH);
    let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
    let first=ordered(&plan,base);let direct=ordered(&plan,north);
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-ladder-support-{}-{nonce}",std::process::id()));
    let dir=root.join("data/minecraft/loot_table/blocks");std::fs::create_dir_all(&dir).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    for(name,n)in [("dirt",1),("torch",16),("ladder",16)]{std::fs::write(dir.join(format!("{name}.json")),table(name,n)).unwrap();}
    let items=ItemRegistry::new();let catalog=crate::vanilla_data::load_from_path(&root).unwrap();
    let support=PreparedSupportLoot::prepare(&world,&plan,&first,&items,&catalog,DropRule::Decay(Power::Ordinary),||Some(7)).unwrap();
    let direct=PreparedSupportLoot::prepare(&world,&plan,&direct,&items,&catalog,DropRule::Decay(Power::Ordinary),||Some(7)).unwrap();
    let count=|r:&PreparedSupportLoot,item|r.drops.iter().filter(|d|d.stack.item==item).map(|d|u32::from(d.stack.count)).sum::<u32>();
    assert_eq!(count(&support,ITEM_LADDER),16);assert_eq!(count(&support,ITEM_TORCH),16);
    assert!(count(&direct,ITEM_LADDER)<16);assert_eq!(count(&direct,ITEM_TORCH),16);
    let mut output=Vec::new();
    world.set_block_quiet(base,b::WATER);let _=world.drenar_mudancas();
    assert!(support.commit(&mut world,&items,&mut output).is_none());assert!(output.is_empty()&&world.drenar_mudancas().0.is_empty());
    let bad=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
    assert!(bad.nonempty().any(|&(p,_)|p==north));
    assert!(SupportPlan::prepare(&world,&bad,&ordered(&bad,north)).is_none());
    assert_eq!(world.get_block(north),b::LADDER_NORTH);
    println!("CREEPER_DRY_LADDER_LOOT_OK direct_decay=1 indirect_full=16 torch_full=16 unverified_water_refused=1 stale_no_mutation=1");
}

#[cfg(all(test,feature="qa-creeper-plant-support"))]
#[test]
fn creeper_torch_support_single_ground_plants_source_mapping_and_atomic_support(){
    use crate::{creeper_game_block_effect::{self as select,Cell},vanilla_data::IdResolver,item::{ITEM_FLOWER,ITEM_SAPLING,ITEM_TALL_GRASS}};
    let variants=[
        (b::FLOWER,"poppy",ITEM_FLOWER),
        (b::DANDELION,"dandelion",crate::dye_palette::DANDELION_ITEM),
        (b::SAPLING,"oak_sapling",ITEM_SAPLING),
        (crate::betula::SAPLING,"birch_sapling",crate::betula::ITEM_SAPLING),
        (b::TALL_GRASS,"short_grass",ITEM_TALL_GRASS),
    ];
    assert_eq!(crate::vanilla_loot::block_vanilla_id(b::TALL_GRASS),Some("tall_grass"));
    assert_eq!(IdResolver::new().item("birch_sapling"),Some(ITEM_SAPLING));
    crate::vanilla_data::test_native_plant_mapping(||{
        let resolver=IdResolver::new();
        for (id,name,item) in variants{
            assert_eq!(crate::vanilla_loot::block_vanilla_id(id),Some(name));
            assert_eq!(resolver.item(name),Some(item));
            assert_eq!(resolver.blocks(name),Some([id].as_slice()),"exact variant block membership {name}");
        }
    });
    assert_eq!(crate::vanilla_loot::block_vanilla_id(b::TALL_GRASS),Some("tall_grass"));
    assert_eq!(IdResolver::new().item("birch_sapling"),Some(ITEM_SAPLING));
    let mut world=source_world();
    for (id,_,_) in variants{
        let base=IVec3::new(8,247,8);let above=base+UP;
        world.set_block_quiet(base,b::DIRT);world.set_block_quiet(above,id);
        assert_eq!(select::actual_cell(&world,above),Cell::Known{block:id,resistance:Some(0.)});
        let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
        assert_eq!(plan.nonempty().count(),2);
        assert!(mutation::preflight_known(&world,&plan).is_none(),"old simple commit must still refuse the plant");
        let first=ordered(&plan,base);let direct=ordered(&plan,above);
        let support=SupportPlan::prepare(&world,&plan,&first).unwrap();
        let expected=[Removal{pos:base,block:b::DIRT,kind:RemovalKind::Direct},Removal{pos:above,block:id,kind:RemovalKind::LostSupport}];
        assert_eq!(support.removals(),&expected);
        let direct_first=SupportPlan::prepare(&world,&plan,&direct).unwrap();
        assert_eq!(direct_first.removals()[0].kind,RemovalKind::Direct);
        assert_eq!(direct_first.removals().iter().filter(|r|r.pos==above).count(),1);
        let edge=(0..=40).find_map(|i|{
            let y=244.0+0.05*f64::from(i);
            let p=select::select(Power::Ordinary,[8.5,y,8.5],|p|select::actual_cell(&world,p),||Some(0.5))?;
            (p.nonempty().any(|&(p,_)|p==base)&&!p.cells.iter().any(|&(p,_)|p==above)).then_some(p)
        }).expect("actual selected soil with plant beyond selected cells");
        let edge_support=SupportPlan::prepare(&world,&edge,&ordered(&edge,base)).unwrap();
        assert!(edge_support.removals().contains(&expected[1]));
        world.set_block_quiet(base,b::GRASS);let _=world.drenar_mudancas();
        assert!(support.commit(&mut world).is_none());assert!(world.drenar_mudancas().0.is_empty());
        let grass_plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
        let grass=SupportPlan::prepare(&world,&grass_plan,&ordered(&grass_plan,base)).unwrap();
        assert_eq!(grass.removals()[1],expected[1]);
        grass.commit(&mut world).unwrap();assert_eq!(world.get_block(above),b::AIR);
    }
    // A neighboring plant receives a shape change even if it isn't
    // directly above the removed block. It must have observed ground.
    let base=IVec3::new(8,247,8);let plant=IVec3::new(9,247,8);let plant_floor=plant+IVec3::new(0,-1,0);
    world.set_block_quiet(base,b::DIRT);world.set_block_quiet(plant,b::FLOWER);world.set_block_quiet(plant_floor,b::STONE);
    let plan=select::select(Power::Ordinary,[8.5,247.5,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
    let _=world.drenar_mudancas();
    assert!(SupportPlan::prepare(&world,&plan,&ordered(&plan,base)).is_none());
    assert!(world.drenar_mudancas().0.is_empty());assert_eq!(world.get_block(plant),b::FLOWER);
    println!("CREEPER_SINGLE_PLANT_SUPPORT_OK types=5 actual_edge=5 exact_short_grass=1 exact_birch=1 soil_observed=1 invalid_neighbor_refused=1 stale_atomic=1");
}

#[cfg(all(test,feature="qa-creeper-plant-support"))]
#[test]
fn creeper_torch_support_single_plant_loot_context_no_duplication(){
    use crate::{creeper_game_block_effect as select,item::{ITEM_FLOWER,ITEM_SAPLING,ITEM_TALL_GRASS}};
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-plant-support-{}-{nonce}",std::process::id()));
    let dir=root.join("data/minecraft/loot_table/blocks");std::fs::create_dir_all(&dir).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let table=|name:&str,count:u8|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}","functions":[{{"function":"minecraft:set_count","count":{count}}},{{"function":"minecraft:explosion_decay"}}]}}]}}]}}"#);
    for(name,n)in [("dirt",1),("poppy",16),("dandelion",16),("oak_sapling",16),("birch_sapling",16),("short_grass",16)]{
        std::fs::write(dir.join(format!("{name}.json")),table(name,n)).unwrap();
    }
    // A distinct intentionally authored twin table would yield dirt
    // if the engine accidentally kept its old double-plant mapping.
    std::fs::write(dir.join("tall_grass.json"),table("dirt",1)).unwrap();
    let items=ItemRegistry::new();let ordinary=crate::vanilla_data::load_from_path(&root).unwrap();
    let data=crate::vanilla_data::load_native_plant_support_from_path(&root).unwrap();
    assert!(!ordinary.plant_support_catalog()&&data.plant_support_catalog());
    let mut world=source_world();let base=IVec3::new(8,247,8);let above=base+UP;
    for (id,item) in [(b::FLOWER,ITEM_FLOWER),(b::DANDELION,crate::dye_palette::DANDELION_ITEM),
        (b::SAPLING,ITEM_SAPLING),(crate::betula::SAPLING,crate::betula::ITEM_SAPLING),(b::TALL_GRASS,ITEM_TALL_GRASS)]{
        world.set_block_quiet(base,b::DIRT);world.set_block_quiet(above,id);
        let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
        assert!(PreparedSupportLoot::prepare(&world,&plan,&ordered(&plan,base),&items,&ordinary,DropRule::Decay(Power::Ordinary),||panic!("ordinary catalog must be refused before RNG")).is_none());
        let indirect=PreparedSupportLoot::prepare(&world,&plan,&ordered(&plan,base),&items,&data,DropRule::Decay(Power::Ordinary),||Some(7)).unwrap();
        let direct=PreparedSupportLoot::prepare(&world,&plan,&ordered(&plan,above),&items,&data,DropRule::Decay(Power::Ordinary),||Some(7)).unwrap();
        let count=|r:&PreparedSupportLoot|r.drops.iter().filter(|d|d.stack.item==item).map(|d|u32::from(d.stack.count)).sum::<u32>();
        assert_eq!(count(&indirect),16);assert!(count(&direct)<16);
        let mut output=Vec::new();indirect.commit(&mut world,&items,&mut output).unwrap();let n=output.len();
        assert!(direct.commit(&mut world,&items,&mut output).is_none());assert_eq!(output.len(),n);
        assert_eq!(world.get_block(above),b::AIR);
    }
    println!("CREEPER_SINGLE_PLANT_LOOT_OK types=5 direct_decay=1 indirect_full=16 exact_aliases=1 ordinary_catalog_refused=1 no_replay=1");
}

#[cfg(all(test,feature="qa-creeper-plant-support"))]
#[test]
fn creeper_torch_support_single_plant_exact_local_reference(){
    use crate::{creeper_game_block_effect as select,item::{ITEM_FLOWER,ITEM_SAPLING,ITEM_SEEDS}};
    let Some(path)=std::env::var_os("TECHCRAFT_PLANT_REFERENCE_JAR")else{return;};
    let data=crate::vanilla_data::load_native_plant_support_from_path(&std::path::PathBuf::from(path)).expect("source local plant catalog");
    let items=ItemRegistry::new();let mut world=source_world();let base=IVec3::new(8,247,8);let above=base+UP;
    for (id,item) in [(b::FLOWER,ITEM_FLOWER),(b::DANDELION,crate::dye_palette::DANDELION_ITEM),
        (b::SAPLING,ITEM_SAPLING),(crate::betula::SAPLING,crate::betula::ITEM_SAPLING),(b::TALL_GRASS,ITEM_SEEDS)]{
        world.set_block_quiet(base,b::DIRT);world.set_block_quiet(above,id);
        assert!(data.block_loot(id).is_some(),"source table not converted for {id:?}");
        let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
        let first=ordered(&plan,base);let direct=ordered(&plan,above);
        let count=|order:&[IVec3],seed:u64|{
            let r=PreparedSupportLoot::prepare(&world,&plan,order,&items,&data,DropRule::Decay(Power::Ordinary),||Some(seed)).unwrap();
            let plant_items=r.drops.iter().filter(|d|d.pos.block_pos()==above).collect::<Vec<_>>();
            assert!(plant_items.iter().all(|d|d.stack.item==item),"wrong source item for {id:?}");
            r.drops.iter().filter(|d|d.stack.item==item).map(|d|u32::from(d.stack.count)).sum::<u32>()
        };
        let indirect_count=(0..256).map(|s|count(&first,s)).sum::<u32>();
        let direct_count=(0..256).map(|s|count(&direct,s)).sum::<u32>();
        if id==b::TALL_GRASS{assert!((12..=56).contains(&indirect_count));assert!(direct_count>0&&direct_count<indirect_count);}
        else{assert_eq!(indirect_count,256);assert!((48..=128).contains(&direct_count));}
        println!("CREEPER_SINGLE_PLANT_SOURCE_DISTRIBUTION id={id:?} indirect={indirect_count} direct={direct_count}");
    }
    println!("CREEPER_SINGLE_PLANT_LOCAL_REFERENCE_OK five_exact_tables=1 absent_tool=1 actual_drops=1");
}

#[cfg(all(test,feature="qa-creeper-falling-support"))]
#[test]
fn creeper_torch_support_dry_falling_notice_atomic_two_tick_cold(){
    use crate::{creeper_game_block_effect::{self as select,Cell},falling_blocks::{FallingRuntime,FallRecord},item::{ITEM_SAND,ITEM_GRAVEL}};
    let mut world=source_world();
    let supports=[IVec3::new(8,247,8),IVec3::new(9,247,8)];
    let sands=[supports[0]+UP,supports[1]+UP];
    for (base,id) in supports.into_iter().zip([b::SAND,b::GRAVEL]){
        world.set_block_quiet(base,b::DIRT);world.set_block_quiet(base+UP,id);
        world.set_block_quiet(IVec3::new(base.x,243,base.z),b::BEDROCK);
        assert!(matches!(select::actual_cell(&world,base+UP),Cell::Known{block,..} if block==id));
    }
    // The open-space fixture retains both falling blocks outside the
    // actual selected ray cells while destroying both supports.
    let plan=(0..=80).find_map(|i|{
        let y=244.5+0.025*f64::from(i);
        let p=select::select(Power::Ordinary,[8.9,y,8.5],|p|select::actual_cell(&world,p),||Some(0.5))?;
        (supports.iter().all(|base|p.nonempty().any(|(q,_)|q==base))&&sands.iter().all(|s|!p.cells.iter().any(|(q,_)|q==s))).then_some(p)
    }).expect("actual two selected supports, two surviving falling neighbors");
    let order=ordered(&plan,supports[0]);
    let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root=std::env::temp_dir().join(format!("tc-falling-support-{}-{nonce}",std::process::id()));
    let dir=root.join("data/minecraft/loot_table/blocks");std::fs::create_dir_all(&dir).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let table=|name:&str|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}"}}]}}]}}"#);
    for (key,item) in [("dirt","dirt"),("stone","cobblestone"),("sand","sand"),("gravel","gravel")]{std::fs::write(dir.join(format!("{key}.json")),table(item)).unwrap();}
    let items=ItemRegistry::new();let data=crate::vanilla_data::load_from_path(&root).unwrap();
    let prepare=|w:&World|PreparedSupportLoot::prepare(w,&plan,&order,&items,&data,DropRule::Full,||Some(7)).unwrap();
    let prepared=prepare(&world);let notices=prepared.falling_notices().to_vec();
    assert_eq!(notices.iter().copied().collect::<HashSet<_>>(),HashSet::from([(sands[0],b::SAND),(sands[1],b::GRAVEL)]));
    assert!(prepared.removals().iter().all(|r|!sands.contains(&r.pos)));
    let mut output=Vec::new();let _=world.drenar_mudancas();
    assert!(prepared.commit(&mut world,&items,&mut output).is_none());assert!(output.is_empty()&&world.drenar_mudancas().0.is_empty());
    let prepared=prepare(&world);let mut bounded=FallingRuntime::signed_test_limit(1);
    assert!(prepared.commit_with_falling(&mut world,&items,&mut output,&mut bounded,|_|true).is_none());
    assert!(output.is_empty()&&world.drenar_mudancas().0.is_empty());assert!(bounded.saved_records(&world).unwrap().is_empty());
    assert_eq!(world.get_block(supports[0]),b::DIRT);assert_eq!(world.get_block(supports[1]),b::DIRT);
    let mut falling=FallingRuntime::default();let prepared=prepare(&world);
    assert!(prepared.commit_with_falling(&mut world,&items,&mut output,&mut falling,|_|false).is_none());
    assert!(output.is_empty()&&world.drenar_mudancas().0.is_empty());
    let receipt=prepare(&world).commit_with_falling(&mut world,&items,&mut output,&mut falling,|_|true).unwrap();
    assert!(supports.iter().all(|p|receipt.changed.contains(p)&&world.get_block(*p)==b::AIR));
    assert_eq!(world.get_block(sands[0]),b::SAND);assert_eq!(world.get_block(sands[1]),b::GRAVEL);
    assert!(output.iter().all(|x|!matches!(x.stack.item,ITEM_SAND|ITEM_GRAVEL)));
    let queued=falling.saved_records(&world).unwrap();assert_eq!(queued.len(),2);
    assert!(queued.iter().all(|r|matches!(r,FallRecord::Pending{ticks_left:2,paused:false,..})));
    assert!(falling.advance(&mut world,0.05,|_|true).changed.is_empty());
    let cold=falling.saved_records(&world).unwrap();assert!(cold.iter().all(|r|matches!(r,FallRecord::Pending{ticks_left:1,paused:false,..})));
    let mut falling=FallingRuntime::restore(&cold).unwrap();
    let step=falling.advance(&mut world,0.05,|_|true);
    assert_eq!(step.changed.iter().copied().collect::<HashSet<_>>(),HashSet::from(sands));
    assert!(step.drops.is_empty());assert_eq!(falling.active().len(),2);
    assert!(sands.iter().all(|p|world.get_block(*p)==b::AIR));
    let mut dropped=0;
    for _ in 0..100{let step=falling.advance(&mut world,0.05,|_|true);dropped+=step.drops.len();}
    assert_eq!(dropped,0);assert!(falling.active().is_empty());
    assert_eq!(world.get_block(IVec3::new(8,244,8)),b::SAND);assert_eq!(world.get_block(IVec3::new(9,244,8)),b::GRAVEL);
    println!("CREEPER_DRY_FALL_NOTICE_OK actual_unselected=2 delay=2 cold_pending=1 capacity_atomic=1 inactive_refused=1 no_immediate_loot=1 settled_once=2");
}

#[cfg(all(test,feature="qa-creeper-falling-support"))]
#[test]
fn creeper_torch_support_dry_falling_direct_and_still_supported_notice(){
    use crate::creeper_game_block_effect as select;
    let mut world=source_world();let base=IVec3::new(8,247,8);let above=base+UP;
    world.set_block_quiet(base,b::DIRT);world.set_block_quiet(above,b::SAND);
    let plan=select::select(Power::Ordinary,[8.5,248.2,8.5],|p|select::actual_cell(&world,p),||Some(0.5)).unwrap();
    assert!(plan.nonempty().any(|&(p,_)|p==above));
    assert!(mutation::preflight_known(&world,&plan).is_none());
    let direct=SupportPlan::prepare(&world,&plan,&ordered(&plan,base)).unwrap();
    assert!(direct.falling.is_empty(),"a directly selected falling block must not be scheduled afterward");
    assert!(direct.removals().contains(&Removal{pos:above,block:b::SAND,kind:RemovalKind::Direct}));
    world.set_block_quiet(above,b::AIR);
    let lateral=base+IVec3::new(1,0,0);world.set_block_quiet(lateral,b::GRAVEL);
    let floor=lateral+IVec3::new(0,-1,0);world.set_block_quiet(floor,b::BEDROCK);
    let edge=(0..=80).find_map(|i|{
        let x=5.5+0.025*f64::from(i);
        let p=select::select(Power::Ordinary,[x,247.5,8.5],|p|select::actual_cell(&world,p),||Some(0.5))?;
        (p.nonempty().any(|(q,_)|*q==base)&&!p.cells.iter().any(|(q,_)|*q==lateral)).then_some(p)
    }).expect("actual lateral support shape notice despite intact floor");
    let support=SupportPlan::prepare(&world,&edge,&ordered(&edge,base)).unwrap();
    assert_eq!(support.falling,vec![(lateral,b::GRAVEL)]);
    let mut runtime=crate::falling_blocks::FallingRuntime::default();
    let notice=runtime.prepare_signed_support(&world,&support.falling,|_|true).unwrap();
    support.commit(&mut world).unwrap();runtime.publish_signed_support(notice);
    for _ in 0..2{let step=runtime.advance(&mut world,0.05,|_|true);assert!(step.changed.is_empty()&&step.drops.is_empty());}
    assert_eq!(world.get_block(lateral),b::GRAVEL);assert_eq!(world.get_block(floor),b::BEDROCK);
    assert!(runtime.active().is_empty()&&runtime.saved_records(&world).unwrap().is_empty());
    println!("CREEPER_DRY_FALL_DIRECT_OK selected_direct=1 never_scheduled=1 old_simple_refused=1 lateral_notice=1 still_supported_no_fall=1");
}

#[cfg(all(test,feature="qa-creeper-water-bank"))]
#[test]
fn creeper_source_water_bank_wakes_existing_fluid_runtime(){
    use crate::{creeper_game_block_effect::{self as select,Cell},fluid::FluidSystem};
    use crate::block::{WATER,OBSIDIAN,DIRT,AIR};
    let mut w=source_world();
    let bank=IVec3::new(8,248,8);let source=IVec3::new(9,248,8);
    // Stable solid basin; only the dry bank face will open.
    for x in 7..=11{for z in 6..=10{
        w.set_block_quiet(IVec3::new(x,247,z),OBSIDIAN);
    }}
    for p in [IVec3::new(10,248,8),IVec3::new(9,248,7),IVec3::new(9,248,9)]{
        w.set_block_quiet(p,OBSIDIAN);
    }
    w.set_block_quiet(bank,DIRT);w.set_block_quiet(source,WATER);
    assert_eq!(select::actual_cell(&w,source),Cell::Known{block:WATER,resistance:Some(100.)});
    let plan=select::select(Power::Ordinary,[8.5,248.5,8.5],|p|select::actual_cell(&w,p),||Some(0.5)).unwrap();
    assert!(plan.nonempty().any(|(p,_)|*p==bank));
    assert!(plan.cells.iter().all(|(p,_)|*p!=source));
    // Water is an observation, never part of the direct-removal allowlist.
    assert!(!simple_direct(WATER));assert!(!safe_neighbor(b::WATER_FLOWING));assert!(!safe_neighbor(b::LAVA));
    let order=ordered(&plan,bank);
    let stale=SupportPlan::prepare(&w,&plan,&order).unwrap();
    w.set_block_quiet(source,b::WATER_FLOWING);
    assert!(stale.validate(&w).is_none());assert!(stale.commit(&mut w).is_none());
    assert_eq!(w.get_block(bank),DIRT);
    w.set_block_quiet(source,WATER);
    let current=SupportPlan::prepare(&w,&plan,&order).unwrap();
    assert_eq!(current.removals().len(),1);
    let result=current.commit(&mut w).unwrap();
    assert_eq!(result.changed,vec![bank]);
    assert_eq!(w.get_block(bank),AIR);assert_eq!(w.get_block(source),WATER);
    let mut fluids=FluidSystem::new();
    fluids.notify_external_voxel_light(&mut w,&result.changed);
    for p in result.changed{fluids.notify(p);}
    // The existing approved water runtime wakes from the committed dry
    // edit, rather than altering the source instantaneously.
    assert!(fluids.tick(&mut w,0.05).iter().all(|p|*p!=bank));
    assert_eq!(w.get_block(bank),AIR);
    for _ in 0..4{let _=fluids.tick(&mut w,0.05);}
    assert_eq!(w.get_block(bank),AIR);
    for _ in 0..20{let _=fluids.tick(&mut w,0.05);}
    assert!(b::is_water(w.get_block(bank)));assert_eq!(w.get_block(source),WATER);
    println!("CREEPER_WATER_BANK_OK source_preserved=1 no_direct_fluid=1 stale_atomic=1 native_fluid_wake=1 initial_delay=1");
}
