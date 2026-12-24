//! Java 1.20.5 official nine-variant catalogue; Java 1.21.1 keeps the keys.
//! Only the exact TechCraft biomes are mapped for natural spawning. No spawn
//! scheduler activation or approximate biome replacement is made here.
use crate::biome::Biome;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Hash)]
#[repr(u8)]
pub enum WolfVariant{#[default] Pale,Woods,Ashen,Black,Chestnut,Rusty,Spotted,Striped,Snowy}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum WolfSkin{Wild,Tame,Angry}
impl WolfVariant{
    pub const ALL:[Self;9]=[Self::Pale,Self::Woods,Self::Ashen,Self::Black,Self::Chestnut,Self::Rusty,Self::Spotted,Self::Striped,Self::Snowy];
    pub const fn key(self)->&'static str{match self{
        Self::Pale=>"pale",Self::Woods=>"woods",Self::Ashen=>"ashen",Self::Black=>"black",Self::Chestnut=>"chestnut",
        Self::Rusty=>"rusty",Self::Spotted=>"spotted",Self::Striped=>"striped",Self::Snowy=>"snowy"}}
    pub fn texture_path(self,skin:WolfSkin)->String{
        let stem=if self==Self::Pale{"wolf".into()}else{format!("wolf_{}",self.key())};
        let suffix=match skin{WolfSkin::Wild=>"",WolfSkin::Tame=>"_tame",WolfSkin::Angry=>"_angry"};
        format!("entity/wolf/{stem}{suffix}")
    }
    pub const fn pack(self)->(u8,u8){match self{
        Self::Black|Self::Chestnut|Self::Rusty=>(2,4),
        Self::Spotted|Self::Striped=>(4,8),Self::Snowy=>(1,1),_=>(4,4)}}
    pub const fn natural(biome:Biome)->Option<Self>{match biome{
        Biome::Forest=>Some(Self::Woods),Biome::SnowyTaiga=>Some(Self::Ashen),_=>None}}
    pub const fn summoned(biome:Biome)->Option<Self>{match biome{
        Biome::Jungle=>Some(Self::Rusty),Biome::Savanna=>Some(Self::Spotted),_=>Self::natural(biome)}}
    /// Layer mapping only for a future separate texture array; 18 per
    /// variant, 162 total. No indices in the static world atlas.
    pub const fn entity_layer(self,skin:WolfSkin,collar:crate::dye_palette::DyeColor)->u8{
        self as u8*18+match skin{WolfSkin::Wild=>0,WolfSkin::Angry=>1,WolfSkin::Tame=>2+collar as u8}
    }
}
impl WolfSkin{pub const ALL:[Self;3]=[Self::Wild,Self::Tame,Self::Angry];}
