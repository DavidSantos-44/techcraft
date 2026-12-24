//! Actual equipped Feather Falling value, private authenticated T scope.
//! Formula and source admission from verified arena effect proof; no Probe
//! identity shadow, no armor wear, no normal activation.
use super::*;
use crate::{damage_window::{DamageWindow,Admission},enchant::Enchantment,
    item::{ArmorSlot, ItemComponents},save::item_component_codec_qa::{self as codec,Session}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Source{Landing,Pearl}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Outcome{pub source:Source,pub raw:f32,pub admitted:f32,pub reduced:f32,pub absorbed:f32,pub health:f32}
#[derive(Default)]
pub(super) struct Runtime{
    window:DamageWindow,
    tick_fraction:f64,
    pub outcomes:Vec<Outcome>,
    pub refused:usize,
}
impl Runtime{
    fn damage(&mut self,s:&mut SurvivalState,source:Source,raw:f32,level:u8)->bool{
        if s.mode.is_creative()||s.is_dead()||!raw.is_finite()||raw<=0.{self.refused+=1;return true;}
        let Some(admission)=self.window.admit(raw,false)else{self.refused+=1;return true;};
        let admitted=match admission{Admission::Full(v)|Admission::Difference(v)=>v};
        let resistance=s.effects.amplifier(EffectKind::Resistance).map_or(25i32,|a|(25-5*(i32::from(a)+1)).max(0));
        let resist=admitted*(resistance as f32)/25.;
        let epf=s.armor.iter().flatten().map(|st|u32::from(st.enchants.level(Enchantment::Protection))).sum::<u32>()+3*u32::from(level);
        let reduced=resist*(1.-(epf.min(20) as f32)/25.);
        let hp=s.health;let absorbed=s.absorption();
        s.damage(reduced);
        self.outcomes.push(Outcome{source,raw,admitted,reduced,absorbed:absorbed-s.absorption(),health:hp-s.health});
        true
    }
    pub(super) fn tick(&mut self,dt:f32){
        if !dt.is_finite()||dt<=0.||self.window.remaining()==0{return;}
        self.tick_fraction+=f64::from(dt.min(0.1))*20.;
        let ticks=self.tick_fraction.floor()as u8;self.tick_fraction-=f64::from(ticks);
        for _ in 0..ticks{self.window.tick();}
        if self.window.remaining()==0{self.tick_fraction=0.;}
    }
}
impl App{
    pub(super) fn typed_feather_damage(&mut self,source:Source,raw:f32)->bool{
        if self.base_seed!=codec::SEED||self.world.seed!=codec::SEED||self.world.dimension!=Dimension::Overworld
            ||self.current_world.as_ref().is_none_or(|e|!Session::scope_authorized(&e.save_path)){return false;}
        let Some(boot)=self.survival.armor[ArmorSlot::Boots as usize]else{return false;};
        let bytes=boot.components.qa_bytes();
        if bytes[0]!=1||!(1..=4).contains(&bytes[1])
            ||ItemComponents::qa_restore(ItemStack{components:ItemComponents::EMPTY,..boot},bytes,&self.items)!=Some(boot){return false;}
        self.feather_component_runtime.damage(&mut self.survival,source,raw,bytes[1])
    }
}
