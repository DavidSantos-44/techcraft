//! Source-factual goat egg initialization contract (server Java 1.21.1
//! facts 52045473347 and 52045661124). Not an item registration or AI claim.
pub(crate) const LONG_MIN:u16=600;
pub(crate) const LONG_MAX:u16=1200;
pub(crate) const RAM_MIN:u16=600;
pub(crate) const RAM_MAX:u16=6000;
pub(crate) const SCREAM_RAM_MIN:u16=100;
pub(crate) const SCREAM_RAM_MAX:u16=300;
pub(crate) trait Draws{
    fn bounded(&mut self,n:u32)->Option<u32>;
    fn double(&mut self)->Option<f64>;
    fn float(&mut self)->Option<f32>;
    fn boolean(&mut self)->Option<bool>;
}
#[cfg(feature="qa-spawn-egg-goat-native")]
impl<T:crate::slime_spawn::NaturalDraws> Draws for T{
    fn bounded(&mut self,n:u32)->Option<u32>{crate::slime_spawn::NaturalDraws::bounded(self,n)}
    fn double(&mut self)->Option<f64>{self.source_double()}
    fn float(&mut self)->Option<f32>{self.unit()}
    fn boolean(&mut self)->Option<bool>{self.source_boolean()}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Side{Left,Right}
impl Side{pub(crate) const fn bit(self)->u8{match self{Self::Left=>1,Self::Right=>2}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Traits{pub horns:u8,pub screaming:bool,pub baby:bool,pub long_jump:u16,pub ram:u16}
fn bounded(d:&mut impl Draws,n:u32)->Option<u32>{d.bounded(n).filter(|&v|v<n)}
fn double(d:&mut impl Draws)->Option<f64>{d.double().filter(|v|(0.0..1.0).contains(v))}
fn float(d:&mut impl Draws)->Option<f32>{d.float().filter(|v|(0.0..1.0).contains(v))}
impl Traits{
    fn fresh_memory(d:&mut impl Draws)->Option<(u16,u16)>{
        // GoatAi.initMemories uses regular ranges even before selection of
        // screaming goat, then subsequent ram cooldown uses its variant.
        let long=LONG_MIN+bounded(d,u32::from(LONG_MAX-LONG_MIN)+1)? as u16;
        let ram=RAM_MIN+bounded(d,u32::from(RAM_MAX-RAM_MIN)+1)? as u16;Some((long,ram))
    }
    pub(crate) fn adult(d:&mut impl Draws)->Option<Self>{
        let(long_jump,ram)=Self::fresh_memory(d)?;
        let screaming=double(d)?<0.02;let mut horns=3;
        if f64::from(float(d)?)<f64::from(0.1f32){
            let remove=if d.boolean()?{Side::Left}else{Side::Right};horns&=!remove.bit();
        }
        Some(Self{horns,screaming,baby:false,long_jump,ram})
    }
    pub(crate) fn same_parent_child(parent:Self,d:&mut impl Draws)->Option<Self>{
        Self::child_from_parents(parent,parent,d)
    }
    pub(crate) fn child_from_parents(first:Self,second:Self,d:&mut impl Draws)->Option<Self>{
        if !first.valid()||!second.valid(){return None}
        let(long_jump,ram)=Self::fresh_memory(d)?;
        let chosen=if d.boolean()?{first}else{second};
        let screaming=chosen.screaming||double(d)?<0.02;
        Some(Self{horns:0,screaming,baby:true,long_jump,ram})
    }
    pub(crate) fn advance_memory(&mut self,ticks:u64){
        let n=ticks.min(u64::from(u16::MAX))as u16;
        self.long_jump=self.long_jump.saturating_sub(n);self.ram=self.ram.saturating_sub(n);
    }
    pub(crate) fn valid(self)->bool{
        self.horns<=3&&(!self.baby||self.horns==0)&&self.long_jump<=LONG_MAX&&self.ram<=RAM_MAX
    }
    pub(crate) fn attack_damage(self)->f32{if self.baby{1.}else{2.}}
    pub(crate) fn age_boundary(&mut self,baby:bool){
        if self.baby==baby{return}
        self.baby=baby;self.horns=if baby{0}else{3};
    }
    /// Actual successful source horn removal only; no RNG when one side
    /// remains. Caller must commit item drop before consuming horns.
    pub(crate) fn dropped_side(self,d:&mut impl Draws)->Option<Side>{
        match self.horns{1=>Some(Side::Left),2=>Some(Side::Right),3=>Some(if d.boolean()?{Side::Left}else{Side::Right}),_=>None}
    }
    pub(crate) fn commit_horn(&mut self,side:Side)->bool{if self.horns&side.bit()==0{return false}self.horns&=!side.bit();true}
    pub(crate) fn reset_ram(&mut self,d:&mut impl Draws)->bool{let(lo,hi)=if self.screaming{(SCREAM_RAM_MIN,SCREAM_RAM_MAX)}else{(RAM_MIN,RAM_MAX)};let Some(v)=bounded(d,u32::from(hi-lo)+1)else{return false};self.ram=lo+v as u16;true}
    pub(crate) fn bytes(self)->Option<[u8;11]>{
        if !self.valid(){return None}let mut b=[0;11];b[..4].copy_from_slice(b"GCT1");b[4]=self.horns;b[5]=u8::from(self.screaming);b[6]=u8::from(self.baby);
        b[7..9].copy_from_slice(&self.long_jump.to_le_bytes());b[9..11].copy_from_slice(&self.ram.to_le_bytes());Some(b)
    }
    pub(crate) fn decode(b:&[u8])->Option<Self>{
        if b.len()!=11||&b[..4]!=b"GCT1"||b[5]>1||b[6]>1{return None}
        let state=Self{horns:b[4],screaming:b[5]!=0,baby:b[6]!=0,long_jump:u16::from_le_bytes(b[7..9].try_into().unwrap()),ram:u16::from_le_bytes(b[9..11].try_into().unwrap())};state.valid().then_some(state)
    }
}
#[cfg(test)]
mod tests{
    use super::*;enum V{B(u32,u32),D(f64),F(f32),Z(bool)}struct S(std::collections::VecDeque<V>);
    impl S{fn new(v:Vec<V>)->Self{Self(v.into())}}
    impl Draws for S{
        fn bounded(&mut self,n:u32)->Option<u32>{if let V::B(a,b)=self.0.pop_front()?{assert_eq!(a,n);Some(b)}else{panic!("bounded order")}}
        fn double(&mut self)->Option<f64>{if let V::D(v)=self.0.pop_front()?{Some(v)}else{panic!("double order")}}
        fn float(&mut self)->Option<f32>{if let V::F(v)=self.0.pop_front()?{Some(v)}else{panic!("float order")}}
        fn boolean(&mut self)->Option<bool>{if let V::Z(v)=self.0.pop_front()?{Some(v)}else{panic!("boolean order")}}
    }
    #[test]fn spawn_egg_goat_source_traits_exact_order_side_and_cold(){
        let mut d=S::new(vec![V::B(601,600),V::B(5401,5400),V::D(0.01999999),V::F(0.099),V::Z(true)]);
        let screaming=Traits::adult(&mut d).unwrap();assert_eq!(screaming,Traits{horns:2,screaming:true,baby:false,long_jump:1200,ram:6000});assert!(d.0.is_empty());assert_eq!(screaming.attack_damage(),2.);
        let mut d=S::new(vec![V::B(601,0),V::B(5401,0),V::D(0.02),V::F(0.1)]);
        let normal=Traits::adult(&mut d).unwrap();assert_eq!(normal,Traits{horns:3,screaming:false,baby:false,long_jump:600,ram:600});assert!(d.0.is_empty());
        let mut d=S::new(vec![V::B(601,0),V::B(5401,1),V::Z(false)]);
        let mut baby=Traits::same_parent_child(screaming,&mut d).unwrap();assert!(baby.screaming&&baby.baby&&baby.horns==0&&baby.attack_damage()==1.);assert!(d.0.is_empty());
        let raw=baby.bytes().unwrap();assert_eq!(Traits::decode(&raw),Some(baby));baby.age_boundary(false);assert_eq!(baby.horns,3);assert_eq!(baby.attack_damage(),2.);
        let mut d=S::new(vec![V::Z(false)]);assert_eq!(baby.dropped_side(&mut d),Some(Side::Right));assert!(baby.commit_horn(Side::Right));assert_eq!(baby.horns,1);assert_eq!(baby.dropped_side(&mut d),Some(Side::Left));assert!(baby.commit_horn(Side::Left));assert_eq!(baby.dropped_side(&mut d),None);assert!(d.0.is_empty());
        let mut d=S::new(vec![V::B(201,200)]);assert!(baby.reset_ram(&mut d));assert_eq!(baby.ram,300);
        let mut d=S::new(vec![V::B(601,1),V::B(5401,1),V::Z(true),V::D(0.019)]);
        let child=Traits::same_parent_child(normal,&mut d).unwrap();assert!(child.screaming&&child.baby);assert!(d.0.is_empty());
        let mut bad=raw;bad[4]=3;assert!(Traits::decode(&bad).is_none());
        println!("SPAWN_EGG_GOAT_TRAITS_OK source_memory_ranges=1 initial_regular_even_scream=1 exact_adult_draw_order=1 side=1 offspring_short_circuit=1 age_boundary=1 cold_exact=1");
    }
}
