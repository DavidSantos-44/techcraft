//! Verified Java 1.21.1 dry, unobstructed-sky fishing clock and loot weights.
//! Independent deterministic TechCraft RNG; no Java RNG-sequence claim.
//! Unsupported loot variants return unresolved, never fabricated leather/book.
//! Only activated by the authenticated runtime room App; no normal fishing changes.
use super::*;
use crate::{item::{self,ItemComponents,ItemId,ItemRegistry,ItemStack,ITEM_FISHING_ROD},
    alchemy::{PotionKind,PotionSpec,PotionVariant}};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Stage{NeedLure,Lure(u16),Approach(u16),Bite(u16)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Clock{
    pub stage:Stage,pub ticks:u32,pub lure_draws:u32,
    pub last_lure:i16,pub approach_draw:u16,pub bite_draw:u16,
}
impl Default for Clock{fn default()->Self{Self{stage:Stage::NeedLure,ticks:0,lure_draws:0,last_lure:0,approach_draw:0,bite_draw:0}}}
impl Clock{
    pub(super) fn biting(&self)->bool{matches!(self.stage,Stage::Bite(_))}
    fn tick(&mut self,lure:u8,mut sample:impl FnMut(u16,u16)->u16)->Tick{
        self.ticks=self.ticks.saturating_add(1);
        match self.stage{
            Stage::NeedLure=>{
                let n=sample(100,600) as i16-100*i16::from(lure);
                self.last_lure=n;self.lure_draws+=1;
                if n>0{self.stage=Stage::Lure(n as u16);}
                // n<=0: Java retries on the next catchingFish tick, no clamp.
                Tick::None
            }
            Stage::Lure(1)=>{let n=sample(20,80);self.approach_draw=n;self.stage=Stage::Approach(n);Tick::None}
            Stage::Lure(n)=>{self.stage=Stage::Lure(n-1);Tick::None}
            Stage::Approach(1)=>{let n=sample(20,40);self.bite_draw=n;self.stage=Stage::Bite(n);Tick::Bite}
            Stage::Approach(n)=>{self.stage=Stage::Approach(n-1);Tick::None}
            Stage::Bite(1)=>{self.stage=Stage::NeedLure;Tick::MissedBite}
            Stage::Bite(n)=>{self.stage=Stage::Bite(n-1);Tick::None}
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Category{Junk,Treasure,Fish}
pub(crate) fn root_weights(luck:u8,open:bool)->Option<[u16;3]>{
    if luck>3{return None;}let n=u16::from(luck);
    Some([10-2*n,if open{5+2*n}else{0},85-n])
}
fn select(roll:u16,weights:&[u16])->Option<usize>{
    let mut remaining=roll;
    for (i,&weight) in weights.iter().enumerate(){if remaining<weight{return Some(i);}remaining-=weight;}
    None
}
pub(crate) fn root_category(luck:u8,open:bool,draw:u16)->Option<Category>{
    Some([Category::Junk,Category::Treasure,Category::Fish][select(draw,&root_weights(luck,open)?)?])
}
const FISH_WEIGHTS:[u16;4]=[60,25,2,13];
const JUNK_WEIGHTS:[u16;13]=[17,10,10,10,10,5,2,10,5,1,10,10,10];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Loot{Plain(ItemId,u8),Unsupported(&'static str),#[cfg(feature="qa-rod-junk-damage")] Damaged(ItemId),#[cfg(feature="qa-rod-treasure")] TreasureRod}
fn damaged_or_unsupported(id:ItemId,key:&'static str)->Loot{
    #[cfg(feature="qa-rod-junk-damage")]
    {let _=key;Loot::Damaged(id)}
    #[cfg(not(feature="qa-rod-junk-damage"))]
    {let _=id;Loot::Unsupported(key)}
}
#[cfg(feature="qa-rod-junk-damage")]
fn damaged_remaining(max:u16,unit24:u32)->Option<u16>{
    if !matches!(max,64|65)||unit24>=1<<24{return None;}
    // Official 1.21.1 junk set_damage: uniform [0,0.9), add=false,
    // primitive Java f32 operations in this order (no fused multiply).
    let unit=unit24 as f32/16777216.0;
    let fraction=unit*0.9f32;
    let damage=((1.0f32-fraction)*f32::from(max)).floor()as u16;
    Some(max-damage)
}
#[cfg(feature="qa-rod-junk-damage")]
fn damaged_reward(id:ItemId,sample:u32,items:&ItemRegistry)->Result<ItemStack,&'static str>{
    let expected=match id{item::ITEM_LEATHER_BOOTS=>65,ITEM_FISHING_ROD=>64,_=>return Err("unverified_damage_item")};
    let mut stack=ItemStack::new(items,id,1);
    if stack.durability!=Some(expected){return Err("unverified_damage_max");}
    let rem=damaged_remaining(expected,sample).ok_or("unverified_damage_sample")?;
    // Java permits damage=max; existing TechCraft DVXL cannot represent
    // remaining=0. Do not clamp to 1 or redraw that one exact sample.
    if rem==0{return Err("vanilla_max_damage_not_persistable");}
    stack.durability=Some(rem);Ok(stack)
}
fn treasure_rod_or_unsupported()->Loot{
    #[cfg(feature="qa-rod-treasure")]{Loot::TreasureRod}
    #[cfg(not(feature="qa-rod-treasure"))]{Loot::Unsupported("random_enchanted_rod")}
}
fn loot(category:Category,jungle:bool,draw:u16)->Option<Loot>{
    use item::*;
    Some(match category{
        Category::Fish=>Loot::Plain([ITEM_COD,ITEM_SALMON,ITEM_TROPICAL_FISH,ITEM_PUFFERFISH][select(draw,&FISH_WEIGHTS)?],1),
        Category::Junk=>{
            let mut weights=JUNK_WEIGHTS;if !jungle{weights[12]=0;}
            #[cfg(feature="qa-lily-pad")]
            let lily=Loot::Plain(ITEM_LILY_PAD,1);
            #[cfg(not(feature="qa-lily-pad"))]
            let lily=Loot::Unsupported("lily_pad");
            [lily,damaged_or_unsupported(ITEM_LEATHER_BOOTS,"random_damage_leather_boots"),
                Loot::Plain(ITEM_LEATHER,1),Loot::Plain(ITEM_BONE,1),
                Loot::Plain(PotionSpec{kind:PotionKind::Water,variant:PotionVariant::Base,splash:false}.item_id(),1),
                Loot::Plain(ITEM_STRING,1),damaged_or_unsupported(ITEM_FISHING_ROD,"random_damage_rod"),
                Loot::Plain(ITEM_BOWL,1),Loot::Plain(ITEM_STICK,1),Loot::Plain(ITEM_INK_SAC,10),
                Loot::Unsupported("tripwire_hook"),Loot::Plain(ITEM_ROTTEN_FLESH,1),
                Loot::Plain(crate::panda::ITEM_BAMBU,1)][select(draw,&weights)?]
        }
        Category::Treasure=>[Loot::Unsupported("name_tag"),Loot::Plain(ITEM_SADDLE,1),
            Loot::Unsupported("random_enchanted_bow"),treasure_rod_or_unsupported(),
            Loot::Unsupported("random_enchanted_book"),Loot::Plain(ITEM_NAUTILUS_SHELL,1)][select(draw,&[1;6])?],
    })
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum QaReel{
    Empty,Cancelled,
    Caught{category:Category,reward:ItemStack,xp:u8},
    Unresolved{category:Category,key:&'static str},
}
#[derive(Clone,Copy,Debug)]
pub(super) struct Rod{
    selected:usize,stack:ItemStack,luck:u8,lure:u8,pub(super) clock:Clock,open_history:bool,
}
fn levels(stack:ItemStack,items:&ItemRegistry)->Option<(u8,u8)>{
    let b=stack.components.bytes();
    if b[0]!=2||stack.item!=ITEM_FISHING_ROD{return None;}
    let plain=ItemStack{components:ItemComponents::EMPTY,..stack};
    if ItemComponents::restore_rod(plain,b,items)!=Some(stack){return None;}
    Some((b[1],b[2]))
}
impl Fishing{
    fn uniform_qa(&mut self,max:u16)->u16{
        debug_assert!(max>0);let n=u64::from(max);
        let threshold=n.wrapping_neg()%n; // unbiased for non-power-of-two bounds.
        loop{let d=self.draw();if d>=threshold{return (d%n)as u16;}}
    }
    pub(crate) fn cast_typed_qa(&mut self,ctx:Context,eye:Vec3,aim:Vec3,selected:usize,stack:ItemStack,items:&ItemRegistry)->Result<(),CastError>{
        let Some((luck,lure))=levels(stack,items)else{return Err(CastError::InvalidAim);};
        self.cast(ctx,eye,aim)?;
        self.qa_rod=Some(Rod{selected,stack,luck,lure,clock:Clock::default(),open_history:true});Ok(())
    }
    pub(crate) fn typed_qa_active(&self)->bool{self.qa_rod.is_some()}
    pub(crate) fn typed_qa_matches(&self,selected:usize,stack:Option<ItemStack>)->bool{
        self.qa_rod.as_ref().is_some_and(|r|r.selected==selected&&stack==Some(r.stack))
    }
    pub(crate) fn typed_qa_clock(&self)->Option<Clock>{self.qa_rod.as_ref().map(|r|r.clock)}
    pub(super) fn tick_qa_float(&mut self,pos:Vec3,cell:&impl Fn(IVec3)->WaterCell)->Tick{
        if !afloat(pos.block_pos(),cell){self.cancel();return Tick::Cancelled;}
        let Some(mut rod)=self.qa_rod.take()else{self.cancel();return Tick::Cancelled;};
        if matches!(rod.clock.stage,Stage::Approach(_)|Stage::Bite(_)){
            rod.open_history &= open_water(pos.block_pos(),cell);
        }else{rod.open_history=true;}
        let event=rod.clock.tick(rod.lure,|lo,hi|lo+self.uniform_qa(hi-lo+1));
        self.qa_rod=Some(rod);event
    }
    pub(crate) fn reel_typed_qa(&mut self,ctx:Context,cell:impl Fn(IVec3)->WaterCell,jungle:bool,items:&ItemRegistry)->QaReel{
        let Some(pos)=self.bobber()else{return QaReel::Empty;};
        let old=self.state;let Some(rod)=self.qa_rod.take()else{self.cancel();return QaReel::Cancelled;};
        let valid=self.valid(ctx,pos);self.cancel();
        if !valid{return QaReel::Cancelled;}
        if !matches!(old,State::QaFloat{..}){return QaReel::Empty;}
        if !afloat(pos.block_pos(),&cell){return QaReel::Cancelled;}
        if !rod.clock.biting(){return QaReel::Empty;}
        let open=rod.open_history&&open_water(pos.block_pos(),&cell);
        let weights=root_weights(rod.luck,open).expect("validated levels");
        let category=root_category(rod.luck,open,self.uniform_qa(weights.iter().sum())).expect("covered weighted draw");
        let n=match category{Category::Fish=>100,Category::Junk=>if jungle{110}else{100},Category::Treasure=>6};
        match loot(category,jungle,self.uniform_qa(n)).expect("covered ordered table"){
            Loot::Plain(id,count) if items.get(id).is_some()&&count<=items.max_stack(id)=>
                QaReel::Caught{category,reward:ItemStack::new(items,id,count),xp:(1+self.uniform_qa(6))as u8},
            Loot::Plain(_,_)=>QaReel::Unresolved{category,key:"item_not_registered"},
            Loot::Unsupported(key)=>QaReel::Unresolved{category,key},
            #[cfg(feature="qa-rod-treasure")]
            Loot::TreasureRod=>{
                let sample=(self.draw()>>40)as u32;
                let plan=treasure_rod::choose(|request|match request{
                    treasure_rod::Draw::Float24=>(self.draw()>>40)as u32,
                    treasure_rod::Draw::Bounded(n)=>u32::from(self.uniform_qa(n)),
                }).expect("bounded TechCraft draws");
                // Complete all candidate draws even when this result
                // cannot be represented. Never resample the selected row.
                match treasure_rod::reward(sample,plan,items){
                    Ok(reward)=>QaReel::Caught{category,reward,xp:(1+self.uniform_qa(6))as u8},
                    Err(key)=>QaReel::Unresolved{category,key},
                }
            },
            #[cfg(feature="qa-rod-junk-damage")]
            Loot::Damaged(id)=>{
                // A fresh uniform 24-bit draw from our deterministic RNG;
                // distribution exact, no claim of Java RNG sequence.
                let sample=(self.draw()>>40)as u32;
                match damaged_reward(id,sample,items){
                    Ok(reward)=>QaReel::Caught{category,reward,xp:(1+self.uniform_qa(6))as u8},
                    Err(key)=>QaReel::Unresolved{category,key},
                }
            },
        }
    }
}
pub(crate) fn award_typed_qa(reward:ItemStack,xp:u8,state:&mut crate::survival::SurvivalState,items:&ItemRegistry)->Option<CatchAward>{
    if !(1..=6).contains(&xp)||!state.inventory.slots.get(state.inventory.selected).copied().flatten().is_some_and(|s|levels(s,items).is_some()){return None;}
    award_reward(reward,u32::from(xp),state,items)
}
#[test]
fn rod_component_clock_weights_exact(){
    for lure in 0..=3u8{
        let mut clock=Clock::default();
        let mut draws=vec![600,80,40].into_iter();
        let mut next=|lo,hi|{let x=draws.next().unwrap();assert!((lo..=hi).contains(&x));x};
        assert_eq!(clock.tick(lure,&mut next),Tick::None);
        let n=600-100*u16::from(lure);assert_eq!(clock.stage,Stage::Lure(n));
        for _ in 0..n{assert_eq!(clock.tick(lure,&mut next),Tick::None);}
        assert_eq!(clock.stage,Stage::Approach(80));
        for _ in 0..79{assert_eq!(clock.tick(lure,&mut next),Tick::None);}
        assert_eq!(clock.tick(lure,&mut next),Tick::Bite);assert_eq!(clock.stage,Stage::Bite(40));
        for _ in 0..39{assert_eq!(clock.tick(lure,&mut next),Tick::None);}
        assert_eq!(clock.tick(lure,&mut next),Tick::MissedBite);
        assert_eq!(clock.ticks,u32::from(1+n+80+40));assert_eq!(clock.stage,Stage::NeedLure);
    }
    // Negative and zero samples retry the next tick, not zero-length bite.
    let mut clock=Clock::default();
    for sample in [100,300]{assert_eq!(clock.tick(3,|_,_|sample),Tick::None);assert_eq!(clock.stage,Stage::NeedLure);}
    assert_eq!(clock.tick(3,|_,_|301),Tick::None);assert_eq!(clock.stage,Stage::Lure(1));assert_eq!(clock.lure_draws,3);
    assert_eq!(clock.tick(3,|_,_|20),Tick::None);assert_eq!(clock.stage,Stage::Approach(20));
    for luck in 0..=3{
        for open in [false,true]{
            let weights=root_weights(luck,open).unwrap();let mut counts=[0u16;3];
            for draw in 0..weights.iter().sum(){
                counts[match root_category(luck,open,draw).unwrap(){Category::Junk=>0,Category::Treasure=>1,Category::Fish=>2}]+=1;
            }
            assert_eq!(counts,weights);
        }
    }
    assert_eq!(root_weights(3,true),Some([4,11,82]));assert_eq!(root_weights(3,false),Some([4,0,82]));
    let mut fish=[0;4];for draw in 0..100{
        let Loot::Plain(id,1)=loot(Category::Fish,false,draw).unwrap()else{panic!("fish")};
        fish[[item::ITEM_COD,item::ITEM_SALMON,item::ITEM_TROPICAL_FISH,item::ITEM_PUFFERFISH].iter().position(|&v|v==id).unwrap()]+=1;
    }assert_eq!(fish,FISH_WEIGHTS);
    let mut junk=[0;2];for draw in 0..100{junk[usize::from(matches!(loot(Category::Junk,false,draw),Some(Loot::Unsupported(_))))]+=1;}
    // Exact 4-way feature matrix: 17 lily-pad rows and 12 damaged
    // gear rows retain their original weights, not a reroll.
    let expected=match (cfg!(feature="qa-rod-junk-damage"),cfg!(feature="qa-lily-pad")){
        (false,false)=>[61,39],(true,false)=>[73,27],(false,true)=>[78,22],(true,true)=>[90,10],
    };
    assert_eq!(junk,expected);
    let mut treasure=[0;2];for draw in 0..6{treasure[usize::from(matches!(loot(Category::Treasure,false,draw),Some(Loot::Unsupported(_))))]+=1;}
    #[cfg(not(feature="qa-rod-treasure"))]assert_eq!(treasure,[2,4]);
    #[cfg(feature="qa-rod-treasure")]assert_eq!(treasure,[3,3]); // one conditional candidate, never all outcomes.

    assert_eq!(loot(Category::Junk,true,109),Some(Loot::Plain(crate::panda::ITEM_BAMBU,1)));
    assert_eq!(loot(Category::Junk,false,100),None);
    println!("ROD_COMPONENT_CLOCK_LOOT_OK lure=4 retries=2 approach=20..80 bite=20..40 luck=4 open_closed=8 fish=60,25,2,13 junk_resolved={}/100 treasure_resolved=2/6 jungle=110 rng_sequence_claim=0",junk[0]);
    #[cfg(feature="qa-rod-treasure")]println!("ROD_TREASURE_WEIGHT_SCOPE_OK unconditional=2/6 conditional_rod=1/6 unsupported_other=3/6");
}

#[cfg(all(test,feature="qa-rod-junk-damage"))]
#[test]
fn rod_junk_damage_exact_all_float_samples(){
    // Independent Java primitive-arithmetic exhaustive reference, computed
    // outside the project from the verified order of operations.
    for (max,digest,first,last,count) in [(64,0x75adbc23cb76da1cu64,291271,58,174761),(65,0x2cad3bc84c852340u64,286790,59,143395)]{
        let mut bins=vec![0u32;usize::from(max)+1];let mut hash=0xcbf29ce484222325u64;
        for n in 0..1<<24{
            let rem=damaged_remaining(max,n).unwrap();
            bins[usize::from(rem)]+=1;hash=(hash^u64::from(rem)).wrapping_mul(0x100000001b3);
        }
        assert_eq!(hash,digest);assert_eq!(bins[0],1);assert_eq!(bins[1],first);assert_eq!(bins[last],count);
        assert!(bins[last+1..].iter().all(|&n|n==0));assert_eq!(bins.iter().sum::<u32>(),1<<24);
        assert_eq!(damaged_remaining(max,1<<24),None);
    }
    let items=ItemRegistry::new();
    for (id,last) in [(item::ITEM_LEATHER_BOOTS,59),(ITEM_FISHING_ROD,58)]{
        assert_eq!(damaged_reward(id,0,&items),Err("vanilla_max_damage_not_persistable"));
        let s=damaged_reward(id,(1<<24)-1,&items).unwrap();
        assert_eq!(s.durability,Some(last));assert!(s.name.is_none()&&s.enchants.is_empty()&&s.components.is_empty());
        assert_eq!(s.count,1);assert_eq!(s.item,id);assert!(item::persistable_stack(s,&items));
    }
    assert_eq!(damaged_reward(item::ITEM_STONE,1,&items),Err("unverified_damage_item"));
    println!("ROD_JUNK_DAMAGE_FLOAT_OK samples=33554432 zero_refused=2 rod_max=58 boots_max=59 java_digest=2 weighted_junk=73/100 rng_sequence_claim=0");
}

#[cfg(feature="qa-rod-treasure")]
mod treasure_rod;


#[cfg(feature="qa-lily-pad")]
#[test]
fn lily_pad_fishing_junk_exact_original_weight(){
    for draw in 0..100u16{
        assert_eq!(loot(Category::Junk,false,draw)==Some(Loot::Plain(item::ITEM_LILY_PAD,1)),draw<17);
    }
    for draw in 0..110u16{
        assert_eq!(loot(Category::Junk,true,draw)==Some(Loot::Plain(item::ITEM_LILY_PAD,1)),draw<17);
    }
    println!("LILY_PAD_FISHING_JUNK_OK weight17=1 jungle_weight17=1 no_reroll=1");
}
