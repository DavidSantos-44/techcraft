//! Java 1.21.1 fishing treasure rod only. Complete original candidate
//! pool remains in every draw, including unrepresentable enchantments.
use crate::item::{ItemRegistry,ItemStack,ItemComponents,ITEM_FISHING_ROD, persistable_stack};
use crate::enchant::Enchantment;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Draw{Float24,Bounded(u16)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Plan{power:u16,levels:[u8;5],order:[u8;5],len:u8}
const WEIGHTS:[u16;5]=[5,2,2,1,2]; // unbreaking, luck, lure, vanishing, mending in tag order.
const UNIT_MAX:u32=1<<24;
fn unit(n:u32)->Option<f32>{(n<UNIT_MAX).then_some(n as f32/16777216.0)}
fn power(a:u32,b:u32)->Option<u16>{
    let spread=(unit(a)?+unit(b)?-1.0f32)*0.15f32;
    Some((31.0f32+31.0f32*spread).round()as u16)
}
fn candidates(p:u16)->Option<[u8;5]>{
    // All five original candidates are eligible throughout the actual
    // transformed 30-level roll (26..36). Descending level choice inclusive.
    if !(26..=36).contains(&p){return None;}
    let luck=if p>=33{3}else{2};Some([3,luck,luck,1,1])
}
fn pick(available:[u8;5],roll:u16)->Option<usize>{
    let mut left=roll;
    for i in 0..5{
        if available[i]==0{continue;}
        if left<WEIGHTS[i]{return Some(i);}left-=WEIGHTS[i];
    }
    None
}
fn bounded(draw:&mut impl FnMut(Draw)->u32,n:u16)->Option<u16>{
    let v=draw(Draw::Bounded(n));(v<u32::from(n)).then_some(v as u16)
}
pub(super) fn choose(mut draw:impl FnMut(Draw)->u32)->Option<Plan>{
    // Enchantability1: both bounded1 draws exist (result0).
    bounded(&mut draw,1)?;bounded(&mut draw,1)?;
    let initial=power(draw(Draw::Float24),draw(Draw::Float24))?;
    let mut available=candidates(initial)?;
    let mut p=initial;
    let mut result=Plan{power:initial,levels:[0;5],order:[0;5],len:0};
    loop{
        let total=(0..5).filter(|&i|available[i]!=0).map(|i|WEIGHTS[i]).sum::<u16>();
        if total==0{return None;}
        let i=pick(available,bounded(&mut draw,total)?)?;
        result.levels[i]=available[i];available[i]=0;result.order[result.len as usize]=i as u8;result.len+=1;
        // The five rod options have no exclusivity; only the previous
        // enchantment is removed (levels frozen from initial p).
        if result.len>1{p/=2;}
        if bounded(&mut draw,50)?>p||available.iter().all(|&v|v==0){break;}
    }
    Some(result)
}
fn remaining(sample:u32)->Option<u16>{
    let fraction=unit(sample)?*0.25f32;
    Some(64-((1.0f32-fraction)*64.0f32).floor()as u16)
}
pub(super) fn reward(sample:u32,plan:Plan,items:&ItemRegistry)->Result<ItemStack,&'static str>{
    if plan.levels[3]!=0{return Err("random_rod_vanishing_not_supported");}
    #[cfg(not(feature="qa-mending-native-rod-acquisition"))]
    if plan.levels[4]!=0{return Err("random_rod_mending_not_supported");}
    let mut rod=ItemStack::new(items,ITEM_FISHING_ROD,1);
    if rod.durability!=Some(64){return Err("unverified_treasure_rod_max");}
    let left=remaining(sample).ok_or("unverified_treasure_damage_sample")?;
    if left==0{return Err("vanilla_treasure_max_damage_not_persistable");}
    rod.durability=Some(left);
    rod.enchants.set(Enchantment::Unbreaking,plan.levels[0]);
    #[cfg(feature="qa-mending-native-rod-acquisition")]
    if plan.levels[4]!=0{
        use crate::extended_enchant::{ExtendedEnchantments,ExtendedKind};
        let mut ext=ExtendedEnchantments::EMPTY;
        if !ext.set(ExtendedKind::Mending,plan.levels[4])||!ext.set(ExtendedKind::LuckOfTheSea,plan.levels[1])||!ext.set(ExtendedKind::Lure,plan.levels[2]){return Err("invalid_native_rod_levels");}
        rod.enchants=rod.enchants.restore_extended(ext).ok_or("invalid_native_rod_levels")?;
        return crate::save::native_mending_rod_valid(rod,items).then_some(rod).ok_or("invalid_native_rod");
    }
    if plan.levels[1]!=0||plan.levels[2]!=0{
        ItemComponents::restore_rod(rod,[2,plan.levels[1],plan.levels[2],0],items).ok_or("unverified_treasure_rod_component")
    }else if persistable_stack(rod,items)&&!rod.enchants.is_empty(){Ok(rod)}else{Err("unverified_treasure_rod_metadata")}
}

#[cfg(test)]
mod tests{
    use super::*;
    fn script(values:&[(Draw,u32)])->Option<Plan>{
        let mut at=0;
        let plan=choose(|kind|{let (expected,value)=values[at];at+=1;assert_eq!(kind,expected);value});
        assert_eq!(at,values.len());plan
    }
    fn base()->Vec<(Draw,u32)>{vec![(Draw::Bounded(1),0),(Draw::Bounded(1),0),(Draw::Float24,1<<23),(Draw::Float24,1<<23)]}
    #[test]
    fn treasure_rod_exact_pool_and_damage(){
        assert_eq!(power(0,0),Some(26));assert_eq!(power(UNIT_MAX-1,UNIT_MAX-1),Some(36));assert_eq!(power(1<<23,1<<23),Some(31));
        // Independent Java Math.round/f32 traces at lower, middle and
        // upper second-sample boundaries: all 24-bit first samples.
        for (b,expected) in [(0,0x5628de992e5b53bau64),(1<<23,0xda5522b06d869171u64),(UNIT_MAX-1,0xb4a1832a15f7abc8u64)]{
            let mut h=0xcbf29ce484222325u64;
            for a in 0..UNIT_MAX{
                let p=power(a,b).unwrap();assert!((26..=36).contains(&p));
                h=(h^u64::from(p)).wrapping_mul(0x100000001b3);
            }
            assert_eq!(h,expected);
        }

        for p in 26..=36{
            let levels=candidates(p).unwrap();let mut seen=[0u16;5];
            for roll in 0..12{seen[pick(levels,roll).unwrap()]+=1;}
            assert_eq!(seen,WEIGHTS);assert_eq!(levels,[3,if p<33{2}else{3},if p<33{2}else{3},1,1]);
        }
        // Exhaust every weighted first-draw boundary; stop is >power.
        for roll in 0..12{
            let mut q=base();q.extend([(Draw::Bounded(12),roll),(Draw::Bounded(50),32)]);
            let p=script(&q).unwrap();assert_eq!(p.len,1);assert_eq!(p.order[0]as usize,pick([3,2,2,1,1],roll as u16).unwrap());
        }
        // Equality enters the continuation, with frozen levels; power
        // halves only after a later selection. Full selection uses all rows.
        let mut q=base();q.extend([(Draw::Bounded(12),0),(Draw::Bounded(50),31),(Draw::Bounded(7),0),(Draw::Bounded(50),15),
            (Draw::Bounded(5),0),(Draw::Bounded(50),7),(Draw::Bounded(3),0),(Draw::Bounded(50),3),(Draw::Bounded(2),0),(Draw::Bounded(50),1)]);
        let p=script(&q).unwrap();assert_eq!((p.levels,p.order,p.len),([3,2,2,1,1],[0,1,2,3,4],5));
        let items=ItemRegistry::new();assert_eq!(reward(UNIT_MAX-1,p,&items),Err("random_rod_vanishing_not_supported"));
        let mut q=base();q.extend([(Draw::Bounded(12),10),(Draw::Bounded(50),49)]);
        #[cfg(not(feature="qa-mending-native-rod-acquisition"))]
        assert_eq!(reward(UNIT_MAX-1,script(&q).unwrap(),&items),Err("random_rod_mending_not_supported"));
        #[cfg(feature="qa-mending-native-rod-acquisition")]
        {
            use crate::extended_enchant::ExtendedKind;
            let m=reward(UNIT_MAX-1,script(&q).unwrap(),&items).unwrap();
            assert_eq!(m.enchants.extended().get(ExtendedKind::Mending),1);assert!(m.components.is_empty());assert_eq!(m.durability,Some(16));
            assert_eq!(reward(0,script(&q).unwrap(),&items),Err("vanilla_treasure_max_damage_not_persistable"));
            // Exhaust the actual selected levels, including the combined
            // native carrier; the original eligibility/weights above stay.
            for u in [0,3]{for luck in 0..=3{for lure in 0..=3{
                let p=Plan{power:36,levels:[u,luck,lure,0,1],order:[0;5],len:1};
                let m=reward(UNIT_MAX-1,p,&items).unwrap();let e=m.enchants.extended();
                assert_eq!(e.get(ExtendedKind::Mending),1);assert_eq!(e.get(ExtendedKind::LuckOfTheSea),luck);assert_eq!(e.get(ExtendedKind::Lure),lure);assert_eq!(m.enchants.level(Enchantment::Unbreaking),u);
                assert!(m.components.is_empty()&&crate::save::native_mending_rod_valid(m,&items));
            }}}
            println!("ROD_TREASURE_MENDING_NATIVE_OK combined=32 zero_damage_refused=1 original_pool=1");
        }
        // A wholly representable mixed exact roll: Luck II + Unbreaking III.
        let mut q=base();q.extend([(Draw::Bounded(12),5),(Draw::Bounded(50),31),(Draw::Bounded(10),0),(Draw::Bounded(50),16)]);
        let p=script(&q).unwrap();let rod=reward(UNIT_MAX-1,p,&items).unwrap();
        assert_eq!(rod.components.bytes(),[2,2,0,0]);assert_eq!(rod.durability,Some(16));assert_eq!(rod.enchants.level(Enchantment::Unbreaking),3);
        assert_eq!(reward(0,p,&items),Err("vanilla_treasure_max_damage_not_persistable"));
        let mut bins=[0u32;65];let mut hash=0xcbf29ce484222325u64;
        for n in 0..UNIT_MAX{
            let rem=remaining(n).unwrap();bins[rem as usize]+=1;hash=(hash^u64::from(rem)).wrapping_mul(0x100000001b3);
        }
        assert_eq!(hash,0x1204059f55d20c75);assert_eq!((bins[0],bins[1],bins[16]),(3,1048576,1048573));
        assert!(bins[17..].iter().all(|&n|n==0));assert_eq!(bins.iter().sum::<u32>(),UNIT_MAX);
        let unsupported=if cfg!(feature="qa-mending-native-rod-acquisition"){1}else{2};
        println!("ROD_TREASURE_EXACT_OK power=26..36 full_pool=5 weights=5,2,2,1,2 samples=16777216 zero_refused=3 frozen_levels=1 unsupported={unsupported} power_samples=50331648 power_digest=3 rng_sequence_claim=0");
    }
}
