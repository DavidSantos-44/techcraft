//! Dropper/dispenser block entity and scheduled activation. Minecraft Java
//! 1.21.1: six facings, nine slots, four-game-tick rising-edge delay.
//! No per-frame scan of inventories.
use crate::{block::BlockId,item::{ItemId,ItemRegistry,ItemStack,add_to_slots},math::{IVec3,Vec3},drops::DroppedItem};
use std::collections::{HashMap,BTreeSet};
pub const FIRST:BlockId=BlockId(660);
pub const LAST:BlockId=BlockId(683);
pub const DELAY_US:u64=200_000;
pub const SLOTS:usize=9;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{Dropper,Dispenser}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State{pub kind:Kind,pub facing:u8,pub triggered:bool}
pub fn block(s:State)->BlockId{
    assert!(s.facing<6);
    BlockId(FIRST.0+if s.kind==Kind::Dropper{0}else{12}+s.facing as u16*2+u16::from(s.triggered))
}
pub fn state(id:BlockId)->Option<State>{
    if !(FIRST.0..=LAST.0).contains(&id.0){return None;}
    let n=id.0-FIRST.0;Some(State{kind:if n<12{Kind::Dropper}else{Kind::Dispenser},facing:(n%12/2)as u8,triggered:n%2!=0})
}
pub fn item(kind:Kind)->ItemId{match kind{Kind::Dropper=>crate::item::ITEM_DROPPER,Kind::Dispenser=>crate::item::ITEM_DISPENSER}}
pub fn placement(id:BlockId,look:Vec3)->BlockId{
    let mut s=state(id).expect("dispenser");s.triggered=false;
    // The opening points toward the placer, opposite their nearest
    // look direction (unlike the observer, whose face points away).
    s.facing=if look.y.abs()>look.x.abs().max(look.z.abs()) {
        if look.y>0. {5}else{4}
    } else {crate::block::facing_from_look(look)^1};
    block(s)
}
#[derive(Clone,Debug,PartialEq)]
pub struct Inventory{pub slots:[Option<ItemStack>;SLOTS]}
impl Default for Inventory{fn default()->Self{Self{slots:[None;SLOTS]}}}
impl Inventory{
    pub fn add(&mut self,stack:ItemStack,items:&ItemRegistry)->Option<ItemStack>{add_to_slots(&mut self.slots,stack,items)}
    pub fn insert_one(&mut self,stack:ItemStack,items:&ItemRegistry)->bool{
        self.slots.iter_mut().any(|slot|insert_one(slot,stack,items))
    }
    pub fn analog(&self,items:&ItemRegistry)->u8{
        let weight=self.slots.iter().flatten().map(|&stack|crate::item::analog_stack_weight(stack,items)).sum();
        crate::item::inventory_analog_signal(weight,SLOTS as u32)
    }
    pub fn choose(&self,random:u64)->Option<usize>{
        let n=self.slots.iter().filter(|s|s.is_some()).count();
        if n==0{return None;}
        self.slots.iter().enumerate().filter(|(_,s)|s.is_some()).nth(((random as u128*n as u128)>>64)as usize).map(|(i,_)|i)
    }
    pub fn one(&self,slot:usize)->Option<ItemStack>{let mut x=self.slots.get(slot).copied().flatten()?;x.count=1;Some(x)}
    pub fn consume(&mut self,slot:usize){if let Some(x)=&mut self.slots[slot]{x.count-=1;if x.count==0{self.slots[slot]=None;}}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
struct Deadline{at:u64,x:i32,y:i32,z:i32}
impl Deadline{fn new(at:u64,p:IVec3)->Self{Self{at,x:p.x,y:p.y,z:p.z}}fn pos(self)->IVec3{IVec3::new(self.x,self.y,self.z)}}
#[derive(Debug,Default)]
#[cfg_attr(test,derive(Clone))]
pub struct Machines{
    pub inventories:HashMap<IVec3,Inventory>,
    pub orphaned:Vec<(IVec3,ItemStack)>,
    clock:u64, pending:HashMap<IVec3,(u64,Kind)>, due:BTreeSet<Deadline>,
}
impl Machines{
    pub fn edit(&mut self,p:IVec3,before:BlockId,after:BlockId){
        if state(before).map(|s|s.kind)==state(after).map(|s|s.kind){return;}
        if let Some((at,_))=self.pending.remove(&p){self.due.remove(&Deadline::new(at,p));}
        if let Some(i)=self.inventories.remove(&p){self.orphaned.extend(i.slots.into_iter().flatten().map(|s|(p,s)));}
        if state(after).is_some(){self.inventories.insert(p,Inventory::default());}
    }
    pub fn schedule(&mut self,p:IVec3,kind:Kind){
        if self.pending.contains_key(&p){return;}
        let at=self.clock.saturating_add(DELAY_US);
        self.pending.insert(p,(at,kind));self.due.insert(Deadline::new(at,p));
    }
    pub fn advance(&mut self,dt:f32){
        self.clock=self.clock.saturating_add((f64::from(dt.max(0.))*1_000_000.).round()as u64);
    }
    pub fn take_due(&mut self)->Option<(IVec3,Kind)>{
        let d=*self.due.first()?;if d.at>self.clock{return None;}
        self.due.remove(&d);let p=d.pos();let (_,kind)=self.pending.remove(&p)?;
        Some((p,kind))
    }
    pub fn records(&self)->impl Iterator<Item=(IVec3,u32,Kind)>+'_{
        self.pending.iter().map(|(&p,&(at,kind))|(p,at.saturating_sub(self.clock).min(DELAY_US)as u32,kind))
    }
    pub fn restore(&mut self,p:IVec3,left:u32,kind:Kind)->bool{
        if u64::from(left)>DELAY_US||self.pending.contains_key(&p){return false;}
        let at=self.clock+u64::from(left);self.pending.insert(p,(at,kind));self.due.insert(Deadline::new(at,p));true
    }
    pub fn valid(&self,world:&crate::world::World,items:&ItemRegistry)->bool{self.valid_with_packed(world,items,false)}
    pub(crate) fn valid_with_packed(&self,world:&crate::world::World,items:&ItemRegistry,packed:bool)->bool{
        self.orphaned.is_empty()&&self.inventories.len()<=100_000
        &&self.inventories.iter().all(|(&p,i)|state(world.get_block(p)).is_some()&&world.is_resident(p)
            &&i.slots.iter().flatten().all(|s|crate::item::persistable_stack(*s,items)&&(s.shulker_box.is_none()||packed)))
        &&self.pending.iter().all(|(&p,&(at,k))|self.inventories.contains_key(&p)&&state(world.get_block(p)).is_some_and(|s|s.kind==k)
            &&at.saturating_sub(self.clock)<=DELAY_US)
    }
    pub fn random(&self,seed:u64,p:IVec3)->u64{
        let mut x=seed^self.clock.rotate_left(17)^(p.x as u64).wrapping_mul(0x9e3779b97f4a7c15)^(p.y as u64).rotate_left(37)^(p.z as u64).rotate_left(11);
        x=(x^(x>>30)).wrapping_mul(0xbf58476d1ce4e5b9);x=(x^(x>>27)).wrapping_mul(0x94d049bb133111eb);x^(x>>31)
    }
}
/// Fixture/preparador local: inicializa um slot vazio de máquina já
/// residente. Não cria inventário e não sobrescreve item existente.
#[doc(hidden)]
pub fn prepare_inventory_slot_qa(world:&mut crate::world::World,p:IVec3,index:usize,stack:ItemStack,items:&ItemRegistry)->bool{
    if !world.is_resident(p)||state(world.get_block(p)).is_none()||stack.shulker_box.is_some()
        || !crate::item::persistable_stack(stack,items){return false;}
    let Some(slot)=world.dispensers.inventories.get_mut(&p).and_then(|i|i.slots.get_mut(index))else{return false;};
    if slot.is_some(){return false;}*slot=Some(stack);true
}
#[doc(hidden)]
pub fn inventory_slot_qa(world:&crate::world::World,p:IVec3,index:usize)->Option<ItemStack>{
    world.dispensers.inventories.get(&p)?.slots.get(index).copied().flatten()
}

pub fn insert_one(slot:&mut Option<ItemStack>,one:ItemStack,items:&ItemRegistry)->bool{
    debug_assert_eq!(one.count,1);
    if let Some(s)=slot{
        if !s.can_merge(&one,items)||s.count>=items.max_stack(s.item){return false;}
        s.count+=1;
    }else{*slot=Some(one);}
    true
}
pub fn face_tile(id:BlockId,axis:usize,sign:i32)->Option<u16>{
    use crate::texture::*;
    let s=state(id)?;let n=crate::observer::offset(s.facing);
    Some(if [n.x,n.y,n.z][axis]==sign {
        match (s.kind,s.facing>=4){(Kind::Dropper,false)=>TILE_DROPPER_FRONT,(Kind::Dropper,true)=>TILE_DROPPER_VERTICAL,(Kind::Dispenser,false)=>TILE_DISPENSER_FRONT,(Kind::Dispenser,true)=>TILE_DISPENSER_VERTICAL}
    }else if axis==1||s.facing>=4&&axis==2{TILE_FURNACE_TOP}else{TILE_FURNACE_SIDE})
}
/// Explicit audited subset of Java 1.21.1 default item ejection. The
/// corresponding vanilla item has no registered default special behavior;
/// unclassified or unsupported special items must stay fail-closed.
/// The table is consulted only once per activation (no per-frame scan).
pub(crate) fn verified_generic_ejection(item:ItemId)->bool{
    use crate::item::*;
    // Every local color is a proven Java DyeItem or wool BlockItem;
    // white wool was already covered by the explicit catalog.
    if crate::dye_palette::DyeColor::from_dye(item).is_some()
        ||crate::dye_palette::DyeColor::from_wool(item).is_some(){return true;}
    // Java PotionItem has a dedicated handler, but for non-water contents
    // it immediately delegates to DefaultDispenseItemBehavior.dispense.
    // Water may convert blocks in CONVERTABLE_TO_MUD (not represented
    // here), and projectile potions have their own behavior: retain.
    if crate::alchemy::potion_spec(item).is_some_and(|s|!s.splash&&s.kind!=crate::alchemy::PotionKind::Water){return true;}
    #[cfg(feature="experimental-jukebox")]
    if crate::jukebox::disc_name(item).is_some(){return true;}
    matches!(item,
        ITEM_COAL|ITEM_CHARCOAL|ITEM_RAW_COPPER|ITEM_RAW_IRON|ITEM_RAW_GOLD
        |ITEM_LAPIS|ITEM_DIAMOND|ITEM_IRON_INGOT|ITEM_COPPER_INGOT|ITEM_GOLD_INGOT
        |ITEM_FLINT|ITEM_WHEAT|ITEM_PAPER|ITEM_SALMON|ITEM_COOKED_SALMON
        |ITEM_TROPICAL_FISH|ITEM_LEATHER|ITEM_SUGAR|ITEM_BRICK|ITEM_CLAY_BALL
        |ITEM_EMERALD|ITEM_QUARTZ|ITEM_GLOWSTONE_DUST|ITEM_BLAZE_POWDER|ITEM_BLAZE_ROD
        |ITEM_GHAST_TEAR|ITEM_MAGMA_CREAM|ITEM_SPIDER_EYE|ITEM_FERMENTED_SPIDER_EYE|ITEM_RABBIT_HIDE
        |ITEM_RABBIT_FOOT|ITEM_PHANTOM_MEMBRANE|ITEM_BONE|ITEM_FEATHER|ITEM_GUNPOWDER
        |ITEM_APPLE|ITEM_GOLDEN_APPLE|ITEM_BREAD|ITEM_RAW_BEEF|ITEM_COOKED_BEEF
        |ITEM_RAW_PORK|ITEM_COOKED_PORK|ITEM_RAW_CHICKEN|ITEM_COOKED_CHICKEN|ITEM_RAW_MUTTON
        |ITEM_COOKED_MUTTON|ITEM_RAW_RABBIT|ITEM_COOKED_RABBIT|ITEM_BAKED_POTATO|ITEM_BEETROOT
        |ITEM_COD|ITEM_COOKED_COD|ITEM_PUFFERFISH|ITEM_MELON_SLICE|ITEM_STICK
        |ITEM_GRASS|ITEM_DIRT|ITEM_STONE|ITEM_SAND|ITEM_LOG
        |ITEM_LEAVES|ITEM_PLANKS|ITEM_GLASS|ITEM_COBBLESTONE|ITEM_DEEPSLATE
        |ITEM_GRAVEL|ITEM_CRAFTING_TABLE|ITEM_SMOOTH_STONE|ITEM_WOOL|ITEM_WOOD_SLAB
        |ITEM_STONE_SLAB|ITEM_WOOD_STAIRS|ITEM_STONE_STAIRS|ITEM_SAPLING|ITEM_LEVER
        |ITEM_STONE_BUTTON|ITEM_REDSTONE_LAMP|ITEM_PISTON|ITEM_BOOKSHELF|ITEM_ENCHANTING_TABLE
        |ITEM_ANVIL|ITEM_OBSIDIAN|ITEM_SUGAR_CANE|ITEM_IRON_BLOCK|ITEM_COAL_ORE
        |ITEM_HONEYCOMB_BLOCK|ITEM_HONEY_BLOCK|ITEM_CHAIN|ITEM_STRIPPED_OAK_LOG|ITEM_OBSERVER
        |ITEM_FLOWER_POT|ITEM_CLAY|ITEM_REDSTONE|ITEM_FURNACE|ITEM_DROPPER|ITEM_DISPENSER
        |ITEM_ACACIA_LEAVES|ITEM_ACACIA_LOG|ITEM_ACTIVATOR_RAIL|ITEM_BEACON
        |ITEM_BOWL|ITEM_BREWING_STAND|ITEM_CACTUS|ITEM_CAMPFIRE
        |ITEM_CAULDRON|ITEM_COBBLESTONE_WALL|ITEM_COMPOSTER|ITEM_COPPER_ORE
        |ITEM_CRIMSON_STEM|ITEM_DARK_OAK_LEAVES|ITEM_DARK_OAK_LOG|ITEM_DEEPSLATE_COAL_ORE
        |ITEM_DEEPSLATE_COPPER_ORE|ITEM_DEEPSLATE_DIAMOND_ORE|ITEM_DEEPSLATE_EMERALD_ORE|ITEM_DEEPSLATE_GOLD_ORE
        |ITEM_DEEPSLATE_IRON_ORE|ITEM_DEEPSLATE_LAPIS_ORE|ITEM_DEEPSLATE_REDSTONE_ORE|ITEM_DETECTOR_RAIL
        |ITEM_DIAMOND_BLOCK|ITEM_DIAMOND_ORE|ITEM_EMERALD_BLOCK|ITEM_EMERALD_ORE
        |ITEM_ENDER_CHEST|ITEM_END_ROD|ITEM_END_STONE_BRICKS|ITEM_GLISTENING_MELON
        |ITEM_GOLDEN_CARROT|ITEM_GOLD_BLOCK|ITEM_GOLD_NUGGET|ITEM_GOLD_ORE
        |ITEM_GRINDSTONE|ITEM_HOPPER|ITEM_ICE|ITEM_IRON_NUGGET
        |ITEM_IRON_ORE|ITEM_JUNGLE_LEAVES|ITEM_JUNGLE_LOG|ITEM_LADDER
        |ITEM_LANTERN|ITEM_LAPIS_ORE|ITEM_LECTERN|ITEM_MAGENTA_GLASS
        |ITEM_MAGMA|ITEM_MOSSY_COBBLESTONE|ITEM_NETHERRACK|ITEM_QUARTZ_ORE
        |ITEM_NETHER_STAR|ITEM_OAK_FENCE|ITEM_OAK_FENCE_GATE|ITEM_OAK_TRAPDOOR
        |ITEM_POPPED_CHORUS_FRUIT|ITEM_POWERED_RAIL|ITEM_PURPUR_BLOCK|ITEM_PURPUR_PILLAR
        |ITEM_PURPUR_SLAB|ITEM_PURPUR_STAIRS|ITEM_QUARTZ_BLOCK|ITEM_RAIL
        |ITEM_REDSTONE_ORE|ITEM_ROTTEN_FLESH|ITEM_SANDSTONE|ITEM_SHULKER_SHELL
        |ITEM_SMOKER|ITEM_SNOW_BLOCK|ITEM_SOUL_SAND|ITEM_SPRUCE_LEAVES
        |ITEM_SPRUCE_LOG|ITEM_SPRUCE_PLANKS|ITEM_STONE_BRICKS
        // Mais 81 registros 1.21.1: Items e Blocks, interface e
        // cadeia de construtores auditados. Sem registro especial.
        |ITEM_BARREL|ITEM_BEEHIVE|ITEM_BEETROOT_SEEDS|ITEM_BEETROOT_SOUP
        |ITEM_BEE_NEST|ITEM_BOOK|ITEM_BOW|ITEM_BROWN_MUSHROOM
        |ITEM_CAKE|ITEM_CARROT|ITEM_CARROT_ON_A_STICK|ITEM_CHORUS_FLOWER
        |ITEM_CHORUS_FRUIT|ITEM_CHORUS_STEM|crate::dye_palette::COCOA_BEANS_ITEM|ITEM_COMPARATOR
        |ITEM_COMPASS|ITEM_COOKIE|ITEM_INFERNAL_FUNGUS|ITEM_DEAD_BUSH
        |ITEM_DIAMOND_AXE|ITEM_DIAMOND_HOE|ITEM_DIAMOND_PICKAXE|ITEM_DIAMOND_SHOVEL
        |ITEM_DIAMOND_SWORD|ITEM_DIRT_PATH|ITEM_DRAGON_BREATH|ITEM_DRAGON_EGG
        |ITEM_ENCHANTED_BOOK|ITEM_EYE_OF_ENDER|ITEM_ENDER_PEARL|ITEM_END_CRYSTAL
        |ITEM_FINAL_FRAME|ITEM_FISHING_ROD|ITEM_GLOW_INK_SAC|ITEM_GLOW_ITEM_FRAME
        |ITEM_HONEY_BOTTLE|ITEM_INK_SAC|ITEM_IRON_AXE|ITEM_IRON_HOE
        |ITEM_IRON_PICKAXE|ITEM_IRON_SHOVEL|ITEM_IRON_SWORD|ITEM_ITEM_FRAME
        |ITEM_JACK_O_LANTERN|ITEM_MELON_BLOCK|ITEM_MELON_SEEDS|ITEM_MILK_BUCKET
        |ITEM_MUSHROOM_STEW|ITEM_INFERNAL_BRICKS|ITEM_NETHER_WART|ITEM_CRIMSON_LEAVES
        |ITEM_WOODEN_DOOR|ITEM_OAK_HANGING_SIGN|ITEM_OAK_SIGN|ITEM_PAINTING
        |ITEM_POISONOUS_POTATO|ITEM_FLOWER|ITEM_POTATO|ITEM_PUMPKIN
        |ITEM_PUMPKIN_PIE|ITEM_PUMPKIN_SEEDS|ITEM_RABBIT_STEW|ITEM_REDSTONE_TORCH
        |ITEM_BED|ITEM_RED_MUSHROOM|ITEM_REPEATER|ITEM_STONE_AXE
        |ITEM_STONE_HOE|ITEM_STONE_PICKAXE|ITEM_PRESSURE_PLATE|ITEM_STONE_SHOVEL
        |ITEM_STONE_SWORD|ITEM_STRING|ITEM_TORCH|ITEM_SEEDS
        |ITEM_WOODEN_AXE|ITEM_WOODEN_HOE|ITEM_WOODEN_PICKAXE|ITEM_WOODEN_SHOVEL
        |ITEM_WOODEN_SWORD
        // Java 1.21.1: newly present ordinary items; BRUSH, SALMON_BUCKET
        // and WOLF_ARMOR register specialized behaviors and remain out.
        |ITEM_ARMADILLO_SCUTE|ITEM_GLOW_BERRIES|ITEM_SWEET_BERRIES|ITEM_NOTE_BLOCK
    )
}
pub fn ejection(stack:ItemStack,p:IVec3,facing:u8,random:u64)->DroppedItem{
    let o=crate::observer::offset(facing);let d=Vec3::new(o.x as f32,o.y as f32,o.z as f32);
    let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
    let speed=2.+((random>>32)as u32 as f32/u32::MAX as f32);
    DroppedItem::new(stack,center+d*0.7-Vec3::new(0.,if o.y!=0{0.125}else{0.15625},0.),d*speed+Vec3::new(0.,1.5,0.))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn queue_does_not_cancel_falling_edge_or_duplicate(){
        let p=IVec3::new(1,2,3);let mut machines=Machines::default();
        machines.schedule(p,Kind::Dropper);
        for _ in 0..3{machines.advance(0.05);machines.schedule(p,Kind::Dropper);assert_eq!(machines.take_due(),None);}
        machines.advance(0.05);assert_eq!(machines.take_due(),Some((p,Kind::Dropper)));assert_eq!(machines.take_due(),None);
        machines.schedule(p,Kind::Dropper);machines.edit(p,block(State{kind:Kind::Dropper,facing:0,triggered:true}),crate::block::AIR);
        machines.advance(0.2);assert_eq!(machines.take_due(),None);
        println!("DROPPER_QUEUE_OK delay=4 duplicate=0 broken=0");
    }
}

#[cfg(test)]
mod registry_tests{
    use super::*;
    #[test]
    fn registry_faces_and_inventory_weights(){
        use crate::{block::BlockRegistry,texture::*,item::{ItemRegistry,ItemStack,ITEM_DIAMOND}};
        let blocks=BlockRegistry::new();let items=ItemRegistry::new();
        for kind in [Kind::Dropper,Kind::Dispenser]{for face in 0..6{for triggered in [false,true]{
            let s=State{kind,facing:face,triggered};let id=block(s);assert_eq!(state(id),Some(s));
            assert!(blocks.get(id).solid&&blocks.get(id).opaque);
            assert_eq!(items.pick_item_for_block(id),Some(item(kind)));
            let d=crate::observer::offset(face);let a=[d.x,d.y,d.z];let axis=a.iter().position(|&x|x!=0).unwrap();
            let tile=face_tile(id,axis,a[axis]).unwrap();
            assert!((TILE_DROPPER_FRONT..=TILE_DISPENSER_VERTICAL).contains(&tile));
            let look=Vec3::new(-d.x as f32,-d.y as f32,-d.z as f32);
            assert_eq!(placement(id,look),block(State{triggered:false,..s}));
        }}}
        let mut inv=Inventory::default();assert_eq!(inv.analog(&items),0);
        inv.slots[0]=Some(ItemStack::new(&items,ITEM_DIAMOND,1));assert_eq!(inv.analog(&items),1);
        inv.slots.fill(Some(ItemStack::new(&items,ITEM_DIAMOND,64)));assert_eq!(inv.analog(&items),15);
        let mut sparse=Inventory::default();for i in [0,3,8]{sparse.slots[i]=Some(ItemStack::new(&items,ITEM_DIAMOND,64));}
        let mut seen=[0;9];for i in 0..9000u64{let r=Machines::default().random(i,IVec3::new(0,0,0));seen[sparse.choose(r).unwrap()]+=1;}
        assert_eq!(seen.iter().sum::<u32>(),9000);
        for (i,&n) in seen.iter().enumerate(){if [0,3,8].contains(&i){assert!((2800..3200).contains(&n));}else{assert_eq!(n,0);}}
        println!("DROPPER_REGISTRY_OK states=24 facings=6 comparator=15 random_slots=3");
    }
}

/// Java 1.21.1 ArrowItem.asProjectile supplies a copyWithCount(1)
/// to the arrow constructor. Only non-default pickup data needs a V98
/// record; plain arrows keep the identical V78 code and save layout.
pub(crate) fn arrow_pickup_metadata(stack:ItemStack,items:&ItemRegistry)->Option<Option<ItemStack>>{
    if !crate::tipped_arrow::is_ammo(stack.item)||stack.count!=1||stack.durability.is_some()
        ||stack.hive_payload.is_some()||stack.shulker_box.is_some()
        ||!crate::item::persistable_stack(stack,items){return None;}
    Some((stack!=ItemStack::new(items,stack.item,1)).then_some(stack))
}

/// Dispenser-native projectile; never converted into a generic dropped
/// item. The six directions share one launch path, without a player owner.
pub fn projectile(item:ItemId,p:IVec3,facing:u8,random:u64)->Option<crate::endgame::Projectile>{
    use crate::{endgame::{Projectile,ProjectileKind},item::{ITEM_ARROW,ITEM_EGG,ITEM_SNOWBALL}};
    let kind=match item{ITEM_ARROW=>ProjectileKind::DispenserArrow,other if crate::tipped_arrow::definition(other).is_some()||other==crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL=>ProjectileKind::DispenserArrow,ITEM_EGG=>ProjectileKind::DispenserEgg,
        ITEM_SNOWBALL=>ProjectileKind::DispenserSnowball,_=>return None};
    let delta=crate::observer::offset(facing);
    let direction=Vec3::new(delta.x as f32,delta.y as f32,delta.z as f32);
    let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
    // Classic dispenser launch estimate: default directional power and
    // triangular spread. Java private initialization is not distributed;
    // calibration against the installed 1.21.1 is a separate visual gate.
    let triangular=|axis:u64|{
        let a=crate::eggs::hatch_roll(random,axis*2+1);
        let b=crate::eggs::hatch_roll(random,axis*2+2);
        let unit=|bits:u64|(bits>>40)as f32/(1u32<<24)as f32;
        (unit(a)-unit(b))*0.0172275*6.
    };
    let launch=(direction+Vec3::new(0.,0.1,0.)).normalized()+Vec3::new(triangular(0),triangular(1),triangular(2));
    let mut shot=Projectile::new(kind,center+direction*0.7,launch*22.,if kind==ProjectileKind::DispenserArrow{3.}else{0.}).with_origin(crate::endgame::ProjectileOrigin::Dispenser{pos:p});
    shot.recoverable=kind==ProjectileKind::DispenserArrow;
    shot.arrow_effect=crate::tipped_arrow::effect(item);
    if item==crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL{
        shot.arrow_pickup=Some(crate::item::ItemStack{item,count:1,durability:None,
            enchants:crate::enchant::EnchantSet::new(),name:None,trim:None,
            shulker_box:None,hive_payload:None,fish_bucket_health:None, #[cfg(feature="qa-item-components-live")] components:crate::item::ItemComponents::EMPTY});
    }
    // The owner is a block, never a creative player.
    shot.creative_owner=false;
    Some(shot)
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum ThrownEvent{
    Flying,Expired,Block,Crystal(IVec3),Player,Mob(usize),Frame(crate::item_frame::ItemFrame),Painting(usize),
}
/// Nearest-contact solver for ownerless thrown egg/snowball. Block
/// wins ties; unlike player egg, the player may be an actual target.
pub fn step_thrown(
    p:&mut crate::endgame::Projectile,world:&crate::world::World,mobs:&[crate::mobs::Mob],
    player:Option<crate::math::Aabb>,dt:f32,
)->ThrownEvent{
    use crate::endgame::{ProjectileKind,ray_hit_aabb};
    if !matches!(p.kind,ProjectileKind::DispenserEgg|ProjectileKind::DispenserSnowball)||p.age>=p.lifetime{return ThrownEvent::Expired;}
    if !dt.is_finite()||dt<=0.{return ThrownEvent::Flying;}
    let dt=dt.min(0.05);p.age+=dt;
    if p.age>=p.lifetime{return ThrownEvent::Expired;}
    let drag=if crate::block::is_water(world.get_block(p.pos.block_pos())){0.8_f32}else{0.99_f32};
    p.vel=p.vel*drag.powf(dt*20.0);p.vel.y+=p.gravity()*dt;
    let delta=p.vel*dt;let len=delta.length();
    if !len.is_finite()||len<=1e-6{return ThrownEvent::Flying;}
    let dir=delta*len.recip();
    let block=crate::raycast::raycast_collision(world,p.pos,dir,len);
    let mut max=block.map_or(len,|hit|hit.distance);
    let mut event=if let Some(hit)=block{
        if hit.id==crate::block::END_CRYSTAL&&world.is_resident(hit.block){ThrownEvent::Crystal(hit.block)}else{ThrownEvent::Block}
    }else{ThrownEvent::Flying};
    if let Some((frame,distance))=world.projectile_hanging_hit(p.pos,dir,max)
        .filter(|(_,d)|block.is_none()||*d<max){
        max=distance;event=match frame{crate::painting::HangingTarget::Frame(f)=>ThrownEvent::Frame(f),crate::painting::HangingTarget::Painting(i)=>ThrownEvent::Painting(i)};
    }
    for (i,mob) in mobs.iter().enumerate().filter(|(_,m)|m.health>0.&&world.is_resident(m.pos.block_pos())){
        if let Some(d)=ray_hit_aabb(mob.aabb(),p.pos,dir,max).filter(|&d|event==ThrownEvent::Flying||d<max){
            max=d;event=ThrownEvent::Mob(i);
        }
    }
    if let Some(d)=player.and_then(|bb|ray_hit_aabb(bb,p.pos,dir,max)).filter(|&d|event==ThrownEvent::Flying||d<max){
        max=d;event=ThrownEvent::Player;
    }
    p.pos=p.pos+dir*max;
    if event!=ThrownEvent::Flying{p.age=p.lifetime;}
    event
}

#[cfg(test)]
mod projectile_tests{
    use super::*;
    use crate::{endgame::ProjectileKind,item::{ITEM_ARROW,ITEM_EGG,ITEM_SNOWBALL},world::World,block::STONE,mobs::{Mob,MobKind},bow::ArrowEvent,math::Aabb};
    #[test]
    fn six_faces_real_projectiles_and_first_contact(){
        let p=IVec3::new(8,150,8);let center=Vec3::new(8.5,150.5,8.5);
        for (item,kind) in [(ITEM_ARROW,ProjectileKind::DispenserArrow),(ITEM_EGG,ProjectileKind::DispenserEgg),(ITEM_SNOWBALL,ProjectileKind::DispenserSnowball)]{
            for face in 0..6{
                let q=crate::observer::offset(face);let d=Vec3::new(q.x as f32,q.y as f32,q.z as f32);
                for roll in 0..16{
                    let shot=projectile(item,p,face,roll).unwrap();
                    assert_eq!(shot.kind,kind);assert!((shot.pos-center-d*0.7).length()<0.0001);
                    assert!(shot.vel.normalized().dot(d)>0.95);assert_eq!(shot.recoverable,item==ITEM_ARROW);assert!(!shot.creative_owner);
                }
            }
        }
        // All terminal contacts are single-use. A solid wall excludes a
        // nearer-than-other-mob player when it is behind that wall.
        let mut w=World::new(8);w.set_block_quiet(IVec3::new(11,150,8),STONE);
        let mob=Mob::new(MobKind::Cow,Vec3::new(12.5,150.,8.5),1);
        let player=Aabb{min:Vec3::new(10.0,150.,8.2),max:Vec3::new(10.6,151.8,8.8)};
        let mut arrow=projectile(ITEM_ARROW,p,2,0).unwrap();
        let mut hit=ArrowEvent::Flying;
        for _ in 0..6{
            hit=crate::bow::step_dispenser_arrow(&mut arrow,&w,std::slice::from_ref(&mob),None,&[],&[],Some(player),0.05);
            if hit!=ArrowEvent::Flying{break;}
        }
        assert!(matches!(hit,ArrowEvent::HitPlayer{damage}if damage>0.));
        assert_eq!(crate::bow::step_dispenser_arrow(&mut arrow,&w,&[],None,&[],&[],Some(player),0.05),ArrowEvent::Expired);
        let mut egg=projectile(ITEM_EGG,p,2,0).unwrap();let mut event=ThrownEvent::Flying;
        let behind=Aabb{min:Vec3::new(12.2,150.,8.2),max:Vec3::new(12.8,151.8,8.8)};
        for _ in 0..6{event=step_thrown(&mut egg,&w,std::slice::from_ref(&mob),Some(behind),0.05);if event!=ThrownEvent::Flying{break;}}
        assert_eq!(event,ThrownEvent::Block);assert_eq!(step_thrown(&mut egg,&w,&[],Some(behind),0.05),ThrownEvent::Expired);
        println!("DISPENSER_PROJECTILE_DIRECTIONS_OK kinds=3 faces=6 samples=288 nearest_player=1 wall=1 terminal=2");
    }
}
