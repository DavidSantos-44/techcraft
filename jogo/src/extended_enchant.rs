//! Compact, append-only carrier for the 27 additional enchantments required
//! by the Java 1.21.1 on_random_loot tag beyond the old six + mace/trident
//! native IDs. This is a representation contract, not gameplay registration,
//! and ordinary saves refuse a nonempty extension until a sidecar is supplied.
//! Technical reference: pinned official server SHA1
//! 59353fb40c36d304f2035d51e7d6e6baa98dc05c, enchantment metadata and tag.
//! No original data files are included.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
#[repr(u8)]
pub enum ExtendedKind {
    FireProtection, FeatherFalling, BlastProtection, ProjectileProtection,
    Respiration, AquaAffinity, Thorns, DepthStrider, Smite, BaneOfArthropods,
    Knockback, FireAspect, Looting, SweepingEdge, Power, Punch, Flame,
    Infinity, LuckOfTheSea, Lure, Multishot, QuickCharge, Piercing,
    BindingCurse, VanishingCurse, FrostWalker, Mending,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct KindDef {
    pub kind:ExtendedKind,
    pub key:&'static str,
    pub max:u8,
    pub bits:u8,
    pub shift:u8,
    pub weight:u8,
    pub anvil_cost:u8,
    pub supported_tag:&'static str,
}
use ExtendedKind::*;
pub const DEFS:[KindDef;27]=[
    KindDef{kind:FireProtection,key:"fire_protection",max:4,bits:3,shift:0,weight:5,anvil_cost:2,supported_tag:"armor"},
    KindDef{kind:FeatherFalling,key:"feather_falling",max:4,bits:3,shift:3,weight:5,anvil_cost:2,supported_tag:"foot_armor"},
    KindDef{kind:BlastProtection,key:"blast_protection",max:4,bits:3,shift:6,weight:2,anvil_cost:4,supported_tag:"armor"},
    KindDef{kind:ProjectileProtection,key:"projectile_protection",max:4,bits:3,shift:9,weight:5,anvil_cost:2,supported_tag:"armor"},
    KindDef{kind:Respiration,key:"respiration",max:3,bits:2,shift:12,weight:2,anvil_cost:4,supported_tag:"head_armor"},
    KindDef{kind:AquaAffinity,key:"aqua_affinity",max:1,bits:1,shift:14,weight:2,anvil_cost:4,supported_tag:"head_armor"},
    KindDef{kind:Thorns,key:"thorns",max:3,bits:2,shift:15,weight:1,anvil_cost:8,supported_tag:"armor"},
    KindDef{kind:DepthStrider,key:"depth_strider",max:3,bits:2,shift:17,weight:2,anvil_cost:4,supported_tag:"foot_armor"},
    KindDef{kind:Smite,key:"smite",max:5,bits:3,shift:19,weight:5,anvil_cost:2,supported_tag:"weapon"},
    KindDef{kind:BaneOfArthropods,key:"bane_of_arthropods",max:5,bits:3,shift:22,weight:5,anvil_cost:2,supported_tag:"weapon"},
    KindDef{kind:Knockback,key:"knockback",max:2,bits:2,shift:25,weight:5,anvil_cost:2,supported_tag:"sword"},
    KindDef{kind:FireAspect,key:"fire_aspect",max:2,bits:2,shift:27,weight:2,anvil_cost:4,supported_tag:"fire_aspect"},
    KindDef{kind:Looting,key:"looting",max:3,bits:2,shift:29,weight:2,anvil_cost:4,supported_tag:"sword"},
    KindDef{kind:SweepingEdge,key:"sweeping_edge",max:3,bits:2,shift:31,weight:2,anvil_cost:4,supported_tag:"sword"},
    KindDef{kind:Power,key:"power",max:5,bits:3,shift:33,weight:10,anvil_cost:1,supported_tag:"bow"},
    KindDef{kind:Punch,key:"punch",max:2,bits:2,shift:36,weight:2,anvil_cost:4,supported_tag:"bow"},
    KindDef{kind:Flame,key:"flame",max:1,bits:1,shift:38,weight:2,anvil_cost:4,supported_tag:"bow"},
    KindDef{kind:Infinity,key:"infinity",max:1,bits:1,shift:39,weight:1,anvil_cost:8,supported_tag:"bow"},
    KindDef{kind:LuckOfTheSea,key:"luck_of_the_sea",max:3,bits:2,shift:40,weight:2,anvil_cost:4,supported_tag:"fishing"},
    KindDef{kind:Lure,key:"lure",max:3,bits:2,shift:42,weight:2,anvil_cost:4,supported_tag:"fishing"},
    KindDef{kind:Multishot,key:"multishot",max:1,bits:1,shift:44,weight:2,anvil_cost:4,supported_tag:"crossbow"},
    KindDef{kind:QuickCharge,key:"quick_charge",max:3,bits:2,shift:45,weight:5,anvil_cost:2,supported_tag:"crossbow"},
    KindDef{kind:Piercing,key:"piercing",max:4,bits:3,shift:47,weight:10,anvil_cost:1,supported_tag:"crossbow"},
    KindDef{kind:BindingCurse,key:"binding_curse",max:1,bits:1,shift:50,weight:1,anvil_cost:8,supported_tag:"equippable"},
    KindDef{kind:VanishingCurse,key:"vanishing_curse",max:1,bits:1,shift:51,weight:1,anvil_cost:8,supported_tag:"vanishing"},
    KindDef{kind:FrostWalker,key:"frost_walker",max:2,bits:2,shift:52,weight:2,anvil_cost:4,supported_tag:"foot_armor"},
    KindDef{kind:Mending,key:"mending",max:1,bits:1,shift:54,weight:2,anvil_cost:4,supported_tag:"durability"},
];
pub const USED_BITS:u8=55;
impl ExtendedKind {
    pub fn def(self)->&'static KindDef{&DEFS[self as usize]}
    pub fn from_minecraft_id(id:&str)->Option<Self>{
        let raw=id.strip_prefix("minecraft:")?;
        DEFS.iter().find(|d|d.key==raw).map(|d|d.kind)
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Hash)]
#[repr(transparent)]
pub struct ExtendedEnchantments([u8;7]);
impl ExtendedEnchantments {
    pub const EMPTY:Self=Self([0;7]);
    fn raw(self)->u64{u64::from_le_bytes(self.encode())}
    pub fn is_empty(self)->bool{self.0==[0;7]}
    pub fn get(self,k:ExtendedKind)->u8{let d=k.def();((self.raw()>>d.shift)&((1u64<<d.bits)-1))as u8}
    pub fn set(&mut self,k:ExtendedKind,level:u8)->bool{
        let d=k.def();if level>d.max{return false;}
        let mask=((1u64<<d.bits)-1)<<d.shift;
        let bytes=((self.raw()&!mask)|(u64::from(level)<<d.shift)).to_le_bytes();self.0.copy_from_slice(&bytes[..7]);true
    }
    pub fn levels(self)->impl Iterator<Item=(ExtendedKind,u8)>{DEFS.iter().map(move |d|(d.kind,self.get(d.kind))).filter(|&(_,v)|v!=0)}
    pub fn encode(self)->[u8;8]{let mut b=[0;8];b[..7].copy_from_slice(&self.0);b}
    pub fn decode(b:[u8;8])->Option<Self>{
        if u64::from_le_bytes(b)>>USED_BITS!=0{return None;}let s=Self(b[..7].try_into().unwrap());if s.raw()>>USED_BITS!=0||DEFS.iter().any(|d|s.get(d.kind)>d.max){None}else{Some(s)}
    }
}

#[cfg(test)]
#[test]
fn extended_enchant_carrier_exact_bits_metadata_and_refusals(){
    let full=DEFS.iter().fold(ExtendedEnchantments::EMPTY,|mut s,d|{assert!(s.set(d.kind,d.max));s});
    assert_eq!(std::mem::size_of::<ExtendedEnchantments>(),7);
    assert_eq!(full.levels().count(),27);
    assert_eq!(ExtendedEnchantments::decode(full.encode()),Some(full));
    let mut end=0;
    for d in DEFS {
        assert_eq!(d.shift,end);end+=d.bits;assert!(d.max<(1<<d.bits));
        assert_eq!(ExtendedKind::from_minecraft_id(&format!("minecraft:{}",d.key)),Some(d.kind));
        assert!(ExtendedKind::from_minecraft_id(d.key).is_none());
        for v in 0..=d.max{
            let mut s=full;assert!(s.set(d.kind,v));assert_eq!(s.get(d.kind),v);assert_eq!(ExtendedEnchantments::decode(s.encode()),Some(s));
            for d2 in DEFS{if d.kind!=d2.kind{assert_eq!(s.get(d2.kind),d2.max);}}
        }
        let mut s=full;assert!(!s.set(d.kind,d.max+1));assert_eq!(s,full);
        if d.max+1<(1<<d.bits){let bad=(u64::from(d.max+1)<<d.shift).to_le_bytes();assert!(ExtendedEnchantments::decode(bad).is_none());}
    }
    assert_eq!(end,USED_BITS);
    for bit in USED_BITS..64{assert!(ExtendedEnchantments::decode((1u64<<bit).to_le_bytes()).is_none());}
    assert!(ExtendedKind::from_minecraft_id("other:mending").is_none());
    println!("EXTENDED_ENCHANT_CARRIER_OK entries=27 bits=55 memory_bytes=7 wire_bytes=8 strict_reserved=9 legacy_overlap=0");
}
