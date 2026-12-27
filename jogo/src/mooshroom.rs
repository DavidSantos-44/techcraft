//! Coguvacas: interações do adulto reaproveitam os recipientes e a tesoura.
//! Referência: https://www.minecraft.net/en-us/article/mooshroom
use crate::{breeding::AnimalAge,item::{ItemRegistry,ItemStack,ITEM_BOWL,ITEM_MUSHROOM_STEW,ITEM_RED_MUSHROOM,
    ITEM_BROWN_MUSHROOM,ITEM_SHEARS},milk::{collect_container,BucketUse},mobs::{Mob,MobKind},
    survival::{damage_held_tool,SurvivalState}};

fn living_adult(mob:&Mob)->bool{
    mob.kind.is_mooshroom() && mob.eco_id.is_none() && !mob.is_juvenile()
        && mob.health.is_finite() && mob.health>0.
}

/// Tigela comum; alimentação floral e ensopado suspeito não existem nesta QA.
pub fn stew(mob:&Mob,player:&mut SurvivalState,registry:&ItemRegistry)->BucketUse{
    if !living_adult(mob){return BucketUse::Rejected;}
    collect_container(player,registry,ITEM_BOWL,ITEM_MUSHROOM_STEW)
}

/// Colhe cinco cogumelos e converte o adulto em vaca comum uma vez.
pub fn shear(mob:&mut Mob,player:&mut SurvivalState,registry:&ItemRegistry)->Option<ItemStack>{
    if !living_adult(mob){return None;}
    let held=player.inventory.held()?;
    if held.item!=ITEM_SHEARS||held.count!=1||held.durability.unwrap_or(0)==0{return None;}
    let mushroom=if mob.kind==MobKind::MooshroomRed{ITEM_RED_MUSHROOM}else{ITEM_BROWN_MUSHROOM};
    // Conserva posição, yaw, saúde, identidade e presença no curral.
    mob.kind=MobKind::Cow;
    mob.farm_kept=true;
    mob.breeding=AnimalAge::Adult;
    mob.courtship_target=None;
    damage_held_tool(player,registry);
    Some(ItemStack::new(registry,mushroom,5))
}

/// Java 1.21.1 Yarn constant-values.html#net.minecraft.entity.passive.MooshroomEntity.MUTATION_CHANCE
/// confirms 1024. This does not certify RNG order or inheritance calls.
pub(crate) const MUTATION_CHANCE:u32=1024;
/// Candidato de herança em QA: duas variantes podem procriar entre si,
/// jamais com vaca normal. A sequência de RNG não é certificada.
pub(crate) fn child_kind(a:MobKind,b:MobKind,seed:u64)->MobKind{
    debug_assert!(a.is_mooshroom()&&b.is_mooshroom());
    // SplitMix64 evita que bits constantes/paridade dos IDs prejudiquem o sorteio.
    let mut n=seed.wrapping_add(0x9e3779b97f4a7c15);
    n=(n^(n>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n=(n^(n>>27)).wrapping_mul(0x94d049bb133111eb);
    n^=n>>31;
    if a==b && n&(u64::from(MUTATION_CHANCE)-1)==0 {if a==MobKind::MooshroomRed{MobKind::MooshroomBrown}else{MobKind::MooshroomRed}}
    else if n>>10&1==0 {a}else{b}
}
