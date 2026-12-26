//! Java 1.21.1 horse feeding and parent/phenotype contracts, independent
//! of legacy HorseId-derived visuals and mount physics. No actual App,
//! save, child body or attribute registration in this layer.
pub const BABY_AGE:i32=-24_000;
pub const PARENT_COOLDOWN:i32=6_000;
pub const LOVE_TICKS:u16=600;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Food{Wheat,Sugar,Hay,Apple,GoldenCarrot,GoldenApple,EnchantedGoldenApple}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Nutrition{pub heal:u8,pub growth_seconds:u16,pub temper:u8,pub golden:bool}
impl Food{
    pub const fn nutrition(self)->Nutrition{
        let (heal,growth_seconds,temper,golden)=match self{
            Self::Wheat=>(2,20,3,false),Self::Sugar=>(1,30,3,false),Self::Hay=>(20,180,0,false),
            Self::Apple=>(3,60,3,false),Self::GoldenCarrot=>(4,60,5,true),
            Self::GoldenApple|Self::EnchantedGoldenApple=>(10,240,10,true),
        };
        Nutrition{heal,growth_seconds,temper,golden}
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Body{
    pub health:f32,pub max_health:f32,pub temper:u8,pub max_temper:u8,
    pub tamed:bool,pub passenger:bool,pub vehicle:bool,
}
impl Body{
    fn valid(self)->bool{
        self.health.is_finite()&&self.max_health.is_finite()&&self.max_health>0.&&self.health>0.
            &&self.health<=self.max_health&&self.temper<=self.max_temper
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Life{pub age:i32,pub love:u16}
impl Life{
    pub const fn baby()->Self{Self{age:BABY_AGE,love:0}}
    pub fn valid(self)->bool{(BABY_AGE..=PARENT_COOLDOWN).contains(&self.age)&&self.love<=LOVE_TICKS&&(self.age==0||self.love==0)}
    /// A completed resident game tick only. Not wall-time/frame growth.
    pub fn tick(&mut self){
        if self.age<0{self.age+=1;}else if self.age>0{self.age-=1;}
        if self.age!=0{self.love=0;}else{self.love=self.love.saturating_sub(1);}
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Fed{pub body:Body,pub life:Life,pub love_started:bool,pub healed:f32,pub grown_ticks:u16,pub temper_gain:u8}
/// Pure admission; caller debits only when Some, and commits exactly
/// once. Golden love starts before heal/growth, so a baby maturing on
/// this feeding does not simultaneously become a parent.
pub fn feed(mut body:Body,mut life:Life,food:Food)->Option<Fed>{
    if !body.valid()||!life.valid(){return None;}
    let n=food.nutrition();
    let love_started=n.golden&&body.tamed&&life.age==0&&life.love==0;
    if love_started{life.love=LOVE_TICKS;}
    let old_health=body.health;body.health=(body.health+f32::from(n.heal)).min(body.max_health);
    let healed=body.health-old_health;
    let age_before=life.age;
    if life.age<0{life.age=(life.age+20*i32::from(n.growth_seconds)).min(0);}
    let grown_ticks=(life.age-age_before)as u16;
    let mut changed=love_started||healed>0.||grown_ticks>0;
    let old_temper=body.temper;
    if n.temper>0&&(changed||!body.tamed)&&body.temper<body.max_temper{
        body.temper=body.temper.saturating_add(n.temper).min(body.max_temper);changed=true;
    }
    changed.then_some(Fed{body,life,love_started,healed,grown_ticks,temper_gain:body.temper-old_temper})
}
pub fn can_parent(b:Body,life:Life)->bool{
    b.valid()&&life.valid()&&!b.passenger&&!b.vehicle&&b.tamed&&life.age==0&&life.love>0&&b.health>=b.max_health
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Phenotype{pub color:u8,pub markings:u8}
impl Phenotype{pub fn valid(self)->bool{self.color<7&&self.markings<5}}
/// 4/9 each parent's coat, 1/9 random one of seven; 2/5 each parent's
/// markings, 1/5 random one of five. Stable physical phenotype is not ID.
pub fn inherit(a:Phenotype,b:Phenotype,mut uniform:impl FnMut(u32)->u32)->Option<Phenotype>{
    if !a.valid()||!b.valid(){return None;}
    let coat=match uniform(9){0..=3=>a.color,4..=7=>b.color,8=>{let n=uniform(7);if n>=7{return None;}n as u8},_=>return None};
    let marks=match uniform(5){0..=1=>a.markings,2..=3=>b.markings,4=>{let n=uniform(5);if n>=5{return None;}n as u8},_=>return None};
    Some(Phenotype{color:coat,markings:marks})
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ChildReceipt{pub parent_a:Life,pub parent_b:Life,pub child:Life,pub phenotype:Phenotype,pub xp:u8}
/// No cooldown or XP before the world has admitted the actual child.
pub fn commit_child(a_id:u32,b_id:u32,a:Body,al:Life,b:Body,bl:Life,phenotype:Phenotype,
                    child_committed:bool,do_mob_loot:bool,mut xp_draw:impl FnMut(u32)->u32)->Option<ChildReceipt>{
    if a_id==0||b_id==0||a_id==b_id||!can_parent(a,al)||!can_parent(b,bl)||!phenotype.valid()||!child_committed{return None;}
    let xp=if do_mob_loot{let v=xp_draw(7);if v>=7{return None;}v as u8+1}else{0};
    let parent=Life{age:PARENT_COOLDOWN,love:0};
    Some(ChildReceipt{parent_a:parent,parent_b:parent,child:Life::baby(),phenotype,xp})
}
#[test]
fn horse_breeding_feed_age_admission_exact(){
    let full=Body{health:24.,max_health:24.,temper:98,max_temper:100,tamed:true,passenger:false,vehicle:false};
    let adult=Life::default();
    assert!(feed(full,adult,Food::Wheat).is_none()); // no action, no debit
    let wild=Body{tamed:false,..full};let r=feed(wild,adult,Food::Wheat).unwrap();assert_eq!(r.body.temper,100);
    let wounded=Body{health:20.,..full};let r=feed(wounded,adult,Food::GoldenCarrot).unwrap();
    assert_eq!(r.healed,4.);assert_eq!(r.temper_gain,2);assert!(r.love_started);assert_eq!(r.life.love,600);assert!(can_parent(r.body,r.life));
    assert!(feed(r.body,r.life,Food::GoldenApple).is_none()); // can't reset love
    let r=feed(wounded,Life{age:-15,love:0},Food::GoldenApple).unwrap();
    assert_eq!(r.life,adult);assert_eq!(r.grown_ticks,15);assert!(!r.love_started);
    let r=feed(full,Life::baby(),Food::Hay).unwrap();assert_eq!(r.grown_ticks,3600);assert_eq!(r.life.age,-20400);
    let r=feed(full,Life{age:5,love:0},Food::GoldenCarrot);assert!(r.is_none());
    let mut life=Life::baby();for _ in 0..24_000{life.tick();}assert_eq!(life,adult);
    let mut love=Life{age:0,love:600};for _ in 0..600{love.tick();}assert_eq!(love,adult);
    assert!(!can_parent(Body{passenger:true,..full},Life{age:0,love:600}));assert!(!can_parent(Body{health:23.9,..full},Life{age:0,love:600}));
    let table=[(Food::Wheat,2,20,3),(Food::Sugar,1,30,3),(Food::Hay,20,180,0),(Food::Apple,3,60,3),(Food::GoldenCarrot,4,60,5),(Food::GoldenApple,10,240,10),(Food::EnchantedGoldenApple,10,240,10)];
    for (f,h,g,t)in table{let n=f.nutrition();assert_eq!((n.heal,n.growth_seconds,n.temper),(h,g,t));}
    println!("HORSE_FEED_AGE_OK foods=7 rejected_full=1 golden_before_growth=1 love600=1 age24000=1 parent_requirements=1");
}
#[test]
fn horse_breeding_inheritance_draw_order_and_commit(){
    let a=Phenotype{color:1,markings:2};let b=Phenotype{color:3,markings:4};
    let mut colors=[0;7];let mut marks=[0;5];
    for c in 0..9{for cr in 0..7{for m in 0..5{for mr in 0..5{
        let mut seq=vec![(9,c)];if c==8{seq.push((7,cr));}seq.push((5,m));if m==4{seq.push((5,mr));}
        let mut seq=seq.into_iter();let r=inherit(a,b,|bound|{let (b,v)=seq.next().unwrap();assert_eq!(bound,b);v}).unwrap();
        assert!(seq.next().is_none());colors[r.color as usize]+=1;marks[r.markings as usize]+=1;
    }}}}
    // Exhaustive 9*7*5*5 independent primitive draws, including
    // deliberately unused draws in the branches that inherit a parent.
    assert_eq!(colors,[25,725,25,725,25,25,25]);assert_eq!(marks,[63,63,693,63,693]);
    let body=Body{health:24.,max_health:24.,temper:0,max_temper:100,tamed:true,passenger:false,vehicle:false};let love=Life{age:0,love:600};
    assert!(commit_child(1,2,body,love,body,love,a,false,true,|_|panic!("no child=no draw")).is_none());
    assert!(commit_child(1,1,body,love,body,love,a,true,true,|_|panic!("same owner")).is_none());
    let c=commit_child(1,2,body,love,body,love,a,true,true,|n|{assert_eq!(n,7);6}).unwrap();
    assert_eq!(c.child,Life::baby());assert_eq!((c.parent_a.age,c.parent_b.age,c.xp),(6000,6000,7));
    assert_eq!(commit_child(1,2,body,love,body,love,a,true,false,|_|panic!("gamerule no draw")).unwrap().xp,0);
    println!("HORSE_INHERITANCE_OK exact_draw_order=1 rows=1575 persistent_phenotype=1 parent_cooldown6000=1 child24000=1 xp1to7=1 no_child_no_draw=1");
}
