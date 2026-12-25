//! Java 1.21.1 GrindstoneMenu, exact ordinary represented subset.
//! No new item IDs, curse bits or save version. Unsupported components
//! never enter the operation. The menu is transient, never a block inventory.
use crate::{enchant::{EnchantSet,Enchantment},item::*};

pub fn min_cost(e:Enchantment,level:u8)->Option<u32>{
    let (base,step,max)=match e{
        Enchantment::Efficiency=>(1,10,5),Enchantment::Unbreaking=>(5,8,3),
        Enchantment::Fortune=>(15,9,3),Enchantment::SilkTouch=>(15,0,1),
        Enchantment::Sharpness=>(1,11,5),Enchantment::Protection=>(1,11,4),
        #[allow(unreachable_patterns)] _=>return None,
    };
    (1..=max).contains(&level).then(||base+step*u32::from(level-1))
}
fn standard_max(id:ItemId)->Option<u16>{
    // Existing precise standard registry families only; unsupported QA
    // aliases and additional special tools must be independently verified.
    match id{
        ITEM_WOODEN_PICKAXE|ITEM_WOODEN_AXE|ITEM_WOODEN_SHOVEL|ITEM_WOODEN_SWORD|ITEM_WOODEN_HOE=>Some(59),
        ITEM_STONE_PICKAXE|ITEM_STONE_AXE|ITEM_STONE_SHOVEL|ITEM_STONE_SWORD|ITEM_STONE_HOE=>Some(131),
        ITEM_IRON_PICKAXE|ITEM_IRON_AXE|ITEM_IRON_SHOVEL|ITEM_IRON_SWORD|ITEM_IRON_HOE=>Some(250),
        ITEM_DIAMOND_PICKAXE|ITEM_DIAMOND_AXE|ITEM_DIAMOND_SHOVEL|ITEM_DIAMOND_SWORD|ITEM_DIAMOND_HOE=>Some(1561),
        ITEM_NETHERITE_PICKAXE|ITEM_NETHERITE_AXE|ITEM_NETHERITE_SHOVEL|ITEM_NETHERITE_SWORD|ITEM_NETHERITE_HOE=>Some(2031),
        ITEM_LEATHER_HELMET=>Some(55),ITEM_LEATHER_CHESTPLATE=>Some(80),ITEM_LEATHER_LEGGINGS=>Some(75),ITEM_LEATHER_BOOTS=>Some(65),
        ITEM_IRON_HELMET|ITEM_CHAINMAIL_HELMET=>Some(165),ITEM_IRON_CHESTPLATE|ITEM_CHAINMAIL_CHESTPLATE=>Some(240),
        ITEM_IRON_LEGGINGS|ITEM_CHAINMAIL_LEGGINGS=>Some(225),ITEM_IRON_BOOTS|ITEM_CHAINMAIL_BOOTS=>Some(195),
        ITEM_GOLDEN_HELMET=>Some(77),ITEM_GOLDEN_CHESTPLATE=>Some(112),ITEM_GOLDEN_LEGGINGS=>Some(105),ITEM_GOLDEN_BOOTS=>Some(91),
        ITEM_DIAMOND_HELMET=>Some(363),ITEM_DIAMOND_CHESTPLATE=>Some(528),ITEM_DIAMOND_LEGGINGS=>Some(495),ITEM_DIAMOND_BOOTS=>Some(429),
        ITEM_NETHERITE_HELMET=>Some(407),ITEM_NETHERITE_CHESTPLATE=>Some(592),ITEM_NETHERITE_LEGGINGS=>Some(555),ITEM_NETHERITE_BOOTS=>Some(481),
        ITEM_FISHING_ROD=>Some(64),ITEM_BOW=>Some(384),ITEM_SHIELD=>Some(336),
        _=>None,
    }
}
/// Six ordinary noncurse enchantments are known. No curse representation
/// exists in this build; do not interpret unknown QA or typed components as
/// removals. Legacy durable stacks with absent remaining value are refused.
pub fn accepts(s:ItemStack,items:&ItemRegistry)->bool{
    let valid=persistable_stack(s,items);
    #[cfg(feature="qa-mending-native-grindstone")]
    let valid=valid||crate::save::native_mending_stack_valid(s,items);
    if !valid||s.trim.is_some()||s.shulker_box.is_some()
        ||s.hive_payload.is_some()||s.fish_bucket_health.is_some()
        ||!s.enchants.iter().all(|(e,l)|min_cost(e,l).is_some()){return false;}
    if s.item==ITEM_ENCHANTED_BOOK{return s.durability.is_none()&&!s.enchants.is_empty();}
    standard_max(s.item).is_some_and(|max|items.get(s.item).and_then(ItemDef::max_durability)==Some(max)
        &&s.durability.is_some_and(|left|left>0&&left<=max))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Preview{pub output:ItemStack,pub removed_cost:u32}
impl Preview{
    pub fn xp_base(self)->u32{self.removed_cost.div_ceil(2)}
    pub fn xp_bounds(self)->(u32,u32){
        let n=self.xp_base();if n==0{(0,0)}else{(n,2*n-1)}
    }
    fn xp(self,draw:&mut impl FnMut(u32)->u32)->Option<u32>{
        let n=self.xp_base();if n==0{return Some(0);}
        let roll=draw(n);(roll<n).then_some(n+roll)
    }
}
fn enchant_cost(s:ItemStack)->u32{
    let ordinary:u32=s.enchants.iter().map(|(e,l)|min_cost(e,l).expect("accepted ordinary enchant")).sum();
    // The audited 1.21.1 Mending I minimum is 25. See QA-ROD-TREASURE.md.
    // Only the typed Mending I subset passed accepts(); curses remain refused.
    #[cfg(feature="qa-mending-native-grindstone")]
    let ordinary=ordinary+if s.enchants.extended().get(crate::extended_enchant::ExtendedKind::Mending)==1{25}else{0};
    ordinary
}
fn disenchant(s:ItemStack,items:&ItemRegistry)->ItemStack{
    let mut out=s;
    if out.item==ITEM_ENCHANTED_BOOK{
        out.item=ITEM_BOOK;out.durability=items.get(ITEM_BOOK).and_then(ItemDef::max_durability);
    }
    out.enchants=EnchantSet::new();out
}
pub fn preview(input:[Option<ItemStack>;2],items:&ItemRegistry)->Option<Preview>{
    let [a,b]=input;
    if [a,b].into_iter().flatten().any(|s|s.count!=1||!accepts(s,items)){return None;}
    match (a,b){
        (None,None)=>None,
        (Some(s),None)|(None,Some(s))=>{
            if s.enchants.is_empty(){return None;}
            Some(Preview{output:disenchant(s,items),removed_cost:enchant_cost(s)})
        },
        (Some(a),Some(b))=>{
            if a.item!=b.item{return None;}
            let max=standard_max(a.item)?;
            let (left,right)=(a.durability?,b.durability?);
            // Original copies first stack's identity, uses sum of remaining
            // + floor(max*5/100), clamped to max. Non-damageable books can't
            // combine because their original max_stack is 1.
            let remain=(u32::from(left)+u32::from(right)+u32::from(max)*5/100).min(u32::from(max))as u16;
            let out=ItemStack{durability:Some(remain),..a};
            Some(Preview{output:disenchant(out,items),removed_cost:enchant_cost(a)+enchant_cost(b)})
        }
    }
}

/// Vanilla orb denominations, local to this station; approved global
/// XP paths remain untouched. Native orb records can represent each value.
const XP_SIZES:[u32;11]=[2477,1237,617,307,149,73,37,17,7,3,1];
pub fn xp_values(total:u32)->Vec<u32>{
    let mut out=Vec::new();let mut left=total;
    for value in XP_SIZES{
        while left>=value{out.push(value);left-=value;}
    }
    out
}
pub fn max_orb_count(p:Preview)->usize{
    let (lo,hi)=p.xp_bounds();
    (lo..=hi).map(|mut n|{
        let mut count=0usize;for size in XP_SIZES{count+=(n/size)as usize;n%=size;}count
    }).max().unwrap_or(0)
}
#[derive(Default,Clone,Copy,Debug,PartialEq,Eq)]
pub struct Station{pub inputs:[Option<ItemStack>;2]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Receipt{pub output:ItemStack,pub xp:u32}
impl Station{
    pub fn preview(&self,items:&ItemRegistry)->Option<Preview>{preview(self.inputs,items)}
    pub fn take_inputs(&mut self)->[Option<ItemStack>;2]{std::mem::take(&mut self.inputs)}
    pub fn take_cursor(&mut self,cursor:&mut Option<ItemStack>,items:&ItemRegistry,mut draw:impl FnMut(u32)->u32)->Option<Receipt>{
        let p=self.preview(items)?;
        let next=match *cursor{
            None=>p.output,
            Some(s)if s.can_merge(&p.output,items)&&u16::from(s.count)+u16::from(p.output.count)<=u16::from(items.max_stack(s.item))=>
                ItemStack{count:s.count+p.output.count,..s},
            _=>return None,
        };
        let xp=p.xp(&mut draw)?;self.inputs=[None;2];*cursor=Some(next);Some(Receipt{output:p.output,xp})
    }
    pub fn take_inventory(&mut self,inventory:&mut Inventory,items:&ItemRegistry,mut draw:impl FnMut(u32)->u32)->Option<Receipt>{
        let p=self.preview(items)?;
        // Reserve the full result before RNG, input consumption or XP.
        let mut dest=inventory.clone();if dest.add(p.output,items).is_some(){return None;}
        let xp=p.xp(&mut draw)?;self.inputs=[None;2];*inventory=dest;Some(Receipt{output:p.output,xp})
    }
}

/// Independent bounded draw for the QA menu. No claim of Java random
/// sequence. Failed transactions and zero-XP repairs consume no draw.
#[derive(Clone,Copy,Debug)]
pub struct MenuRng(u64);
impl MenuRng{
    pub fn new(seed:u64)->Self{Self(seed)}
    pub fn draw(&mut self,bound:u32)->u32{
        assert!(bound>0);let n=u64::from(bound);let min=n.wrapping_neg()%n;
        loop{
            self.0=self.0.wrapping_add(0x9e3779b97f4a7c15);
            let mut z=self.0;z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^=z>>31;
            if z>=min{return (z%n)as u32;}
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn gear(items:&ItemRegistry,id:ItemId,left:u16,name:&str)->ItemStack{
        let mut s=ItemStack::new(items,id,1);s.durability=Some(left);s.name=ItemName::new(name);s
    }
    #[test]
    fn grindstone_exact_ordinary_matrix(){
        let items=ItemRegistry::new();let mut variants=0;
        for def in items.all(){
            let Some(max)=standard_max(def.id)else{continue;};variants+=1;assert_eq!(def.max_durability(),Some(max));
            for left in [1,max/2,max]{for right in [1,max/2,max]{
                let a=gear(&items,def.id,left,"Primeiro");let b=gear(&items,def.id,right,"Segundo");
                let p=preview([Some(a),Some(b)],&items).unwrap();
                assert_eq!(p.output,ItemStack{durability:Some((u32::from(left)+u32::from(right)+u32::from(max)*5/100).min(u32::from(max))as u16),..a});
                assert_eq!(p.xp_bounds(),(0,0));assert_eq!(preview([Some(a),None],&items),None);
            }}
        }
        assert_eq!(variants,52);
        let mut levels=0;let mut rolls=0;
        for (e,costs) in [(Enchantment::Efficiency,&[1,11,21,31,41][..]),(Enchantment::Unbreaking,&[5,13,21]),
            (Enchantment::Fortune,&[15,24,33]),(Enchantment::SilkTouch,&[15]),
            (Enchantment::Sharpness,&[1,12,23,34,45]),(Enchantment::Protection,&[1,12,23,34])]{
            for (idx,&cost) in costs.iter().enumerate(){
                let l=(idx+1)as u8;assert_eq!(min_cost(e,l),Some(cost));levels+=1;
                let mut book=ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1);
                book.name=ItemName::new("Livro nomeado");book.enchants.set(e,l);
                let p=preview([None,Some(book)],&items).unwrap();
                assert_eq!(p.output,ItemStack{name:book.name,..ItemStack::new(&items,ITEM_BOOK,1)});
                assert_eq!(p.removed_cost,cost);let base=cost.div_ceil(2);assert_eq!(p.xp_bounds(),(base,base*2-1));
                for roll in 0..base{
                    let mut s=Station{inputs:[None,Some(book)]};let mut cursor=None;
                    let got=s.take_cursor(&mut cursor,&items,|n|{assert_eq!(n,base);roll}).unwrap();
                    assert_eq!((got.output,got.xp),(p.output,base+roll));assert_eq!(cursor,Some(p.output));assert_eq!(s.inputs,[None;2]);rolls+=1;
                }
            }
        }
        assert_eq!(levels,21);
        let mut a=gear(&items,ITEM_IRON_PICKAXE,30,"Primeiro");a.enchants.set(Enchantment::Efficiency,3);a.enchants.set(Enchantment::Unbreaking,2);
        let mut b=gear(&items,ITEM_IRON_PICKAXE,40,"Segundo");b.enchants.set(Enchantment::Efficiency,2);
        let p=preview([Some(a),Some(b)],&items).unwrap();
        assert_eq!(p.output,ItemStack{durability:Some(82),enchants:EnchantSet::new(),..a});
        assert_eq!((p.removed_cost,p.xp_bounds()),(45,(23,45)));
        let single=preview([Some(a),None],&items).unwrap();assert_eq!(single.output,ItemStack{enchants:EnchantSet::new(),..a});assert_eq!(single.removed_cost,34);
        assert!(preview([Some(ItemStack{count:2,..a}),None],&items).is_none());
        assert!(preview([Some(ItemStack{durability:None,..a}),None],&items).is_none());
        assert!(preview([Some(ItemStack{durability:Some(0),..a}),None],&items).is_none());
        assert!(preview([Some(a),Some(gear(&items,ITEM_STONE_PICKAXE,20,"x"))],&items).is_none());
        let mut book=ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1);book.enchants.set(Enchantment::Efficiency,2);
        assert!(preview([Some(book),Some(book)],&items).is_none());
        #[cfg(feature="qa-camaras")]{
            let mut foreign=a;foreign.enchants.set(Enchantment::Densidade,1);assert!(!accepts(foreign,&items));
        }
        #[cfg(feature="qa-feather-runtime-room")]{
            let boot=ItemStack::new(&items,ITEM_IRON_BOOTS,1);
            let typed=ItemComponents::restore_feather(boot,[1,3,0,0],&items).unwrap();assert!(!accepts(typed,&items));
        }
        #[cfg(feature="qa-rod-runtime-room")]{
            let rod=ItemStack::new(&items,ITEM_FISHING_ROD,1);
            let typed=ItemComponents::restore_rod(rod,[2,1,3,0],&items).unwrap();assert!(!accepts(typed,&items));
        }
        println!("GRINDSTONE_MATRIX_OK variants={variants} repair_pairs={} levels={levels} xp_rolls={rolls} duplicate_cost=1 first_name=1 book_single=1 curse_unrepresented=1",variants*9);
    }
    #[test]
    fn grindstone_atomic_no_debit_on_refusal(){
        let items=ItemRegistry::new();let mut a=gear(&items,ITEM_IRON_PICKAXE,30,"A");
        a.enchants.set(Enchantment::Efficiency,3);let b=gear(&items,ITEM_IRON_PICKAXE,40,"B");
        let mut s=Station{inputs:[Some(a),Some(b)]};let frozen=s;
        let mut full=Inventory::new();full.slots.fill(Some(ItemStack::new(&items,ITEM_STONE,64)));let old=full.clone();
        assert!(s.take_inventory(&mut full,&items,|_|panic!("RNG on refused shift")).is_none());assert_eq!(s,frozen);assert_eq!(full,old);
        let mut cursor=Some(ItemStack::new(&items,ITEM_STONE,1));let old=cursor;
        assert!(s.take_cursor(&mut cursor,&items,|_|panic!("RNG on occupied cursor")).is_none());assert_eq!(s,frozen);assert_eq!(cursor,old);
        cursor=None;assert!(s.take_cursor(&mut cursor,&items,|n|n).is_none());assert_eq!(s,frozen);assert_eq!(cursor,None);
        full.slots[20]=None;let got=s.take_inventory(&mut full,&items,|n|n-1).unwrap();
        assert_eq!(got.xp,21);assert_eq!(full.slots[20],Some(got.output));assert_eq!(s.inputs,[None;2]);
        assert!(s.take_inventory(&mut full,&items,|_|panic!("RNG on duplicate")).is_none());
        let mut book=ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1);book.enchants.set(Enchantment::SilkTouch,1);
        let mut s=Station{inputs:[Some(book),None]};let mut cursor=Some(ItemStack::new(&items,ITEM_BOOK,63));
        let got=s.take_cursor(&mut cursor,&items,|_|0).unwrap();assert_eq!(got.xp,8);assert_eq!(cursor.unwrap().count,64);
        let mut s=Station{inputs:[Some(book),None]};let frozen=s;assert!(s.take_cursor(&mut cursor,&items,|_|panic!("full book cursor")).is_none());assert_eq!(s,frozen);
        let a=gear(&items,ITEM_FISHING_ROD,20,"A");let b=gear(&items,ITEM_FISHING_ROD,30,"B");
        let mut s=Station{inputs:[Some(a),Some(b)]};let mut cursor=None;
        let got=s.take_cursor(&mut cursor,&items,|_|panic!("plain repair RNG")).unwrap();
        assert_eq!(got.xp,0);assert_eq!(got.output.durability,Some(53));
        for n in 0..=1024{
            let values=xp_values(n);assert_eq!(values.iter().sum::<u32>(),n);assert!(values.iter().all(|v|XP_SIZES.contains(v)));
            assert!(values.windows(2).all(|w|w[0]>=w[1]));
        }
        assert_eq!(xp_values(52),vec![37,7,7,1]);assert_eq!(xp_values(8),vec![7,1]);assert_eq!(xp_values(6),vec![3,3]);
        println!("GRINDSTONE_ORB_VALUES_OK totals=1025 denominations=11 global_split_untouched=1");
        println!("GRINDSTONE_ATOMIC_OK full_inventory_refused=1 occupied_cursor_refused=1 invalid_draw_refused=1 duplicate_refused=1 merge_book=1 plain_xp0=1");
    }
}

#[cfg(all(test,feature="qa-mending-native-grindstone"))]
#[test]
fn mending_grindstone_exact_xp_wear_book_and_curse_refusal(){
    use crate::extended_enchant::{ExtendedEnchantments,ExtendedKind};
    let r=ItemRegistry::new();let mut ext=ExtendedEnchantments::EMPTY;ext.set(ExtendedKind::Mending,1);
    let mut book=ItemStack::new(&r,ITEM_ENCHANTED_BOOK,1);book.name=ItemName::new("Reparação");book.enchants.set_extended_fixture(ext);
    let p=preview([Some(book),None],&r).unwrap();assert_eq!(p.removed_cost,25);assert_eq!(p.xp_bounds(),(13,25));assert_eq!(p.output.item,ITEM_BOOK);assert!(p.output.enchants.is_empty());assert_eq!(p.output.name,book.name);
    for roll in 0..13{let mut s=Station{inputs:[Some(book),None]};let mut c=None;let got=s.take_cursor(&mut c,&r,|n|{assert_eq!(n,13);roll}).unwrap();assert_eq!(got.xp,13+roll);assert_eq!(c,Some(p.output));assert!(s.take_cursor(&mut c,&r,|_|panic!()).is_none());}
    let mut gear=ItemStack::new(&r,ITEM_DIAMOND_PICKAXE,1);gear.durability=Some(500);gear.enchants.set_extended_fixture(ext);gear.enchants.set(Enchantment::Efficiency,3);
    let p=preview([Some(gear),None],&r).unwrap();assert_eq!(p.removed_cost,46);assert_eq!(p.xp_bounds(),(23,45));assert_eq!(p.output.durability,gear.durability);assert!(p.output.enchants.is_empty());
    let mut other=gear;other.durability=Some(20);other.enchants=EnchantSet::new();let p=preview([Some(gear),Some(other)],&r).unwrap();assert_eq!(p.output.durability,Some(598));assert_eq!(p.removed_cost,46);
    let mut curse=ext;curse.set(ExtendedKind::VanishingCurse,1);let mut foreign=book;foreign.enchants.set_extended_fixture(curse);assert!(preview([Some(foreign),None],&r).is_none());
    println!("MENDING_GRINDSTONE_OK book_rolls=13 native_wear=1 repair=1 curse_refused=1 no_duplicate=1");
}
