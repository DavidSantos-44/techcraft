//! Codec opcional de curral. Não grava animais selvagens nem o modo amor.
use crate::{
    chunk::WORLD_HEIGHT,
    math::Vec3,
    mobs::{mob_def, MobKind},
};
pub(crate) const CAP: usize = 4096;
const ROW_BYTES: usize = 33;
const MAGIC: &[u8; 4] = b"FAR1";
const MAGIC_FUR: &[u8; 4] = b"FAR2";
pub(crate) const MAGIC_COLOR: &[u8; 4] = b"FAR3";
pub(crate) const MAGIC_MOOSHROOM: &[u8;4]=b"FAR4";
/// FAR5: camelo/farejador no curral. Linha de 34 B com kind e
/// flags em bytes próprios (a tag de 3 bits do FAR3/FAR4 não
/// comporta espécies novas); só é usado se houver um deles.
pub(crate) const MAGIC_NEW_MOBS: &[u8;4]=b"FAR5";
#[cfg(feature="qa-mooshroom-stew-app")] const MAGIC_MOOSHROOM_STEW:&[u8;4]=b"FAR6";
pub(crate) fn legacy_payload(data:&[u8])->&[u8]{
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    if finalized_header(data){return finalized_parts(data).map_or(&[][..],|(_,payload,_)|payload)}
    #[cfg(feature="qa-normal-egg-owner-schema")]
    if normal_header(data){return normal_parts(data).map_or(&[][..],|(_,payload,_)|payload)}
    data
}
pub(crate) fn new_mobs_format(data:&[u8])->bool{
    let data=legacy_payload(data);
    #[cfg(feature="qa-mooshroom-stew-app")] if data.starts_with(MAGIC_MOOSHROOM_STEW){return true;}
    data.starts_with(MAGIC_NEW_MOBS)
}
const ROW_BYTES_NEW: usize = 34;

/// Consulta no payload já validado: FAR4 pode conter lã colorida junto
/// das duas espécies novas. Não muda o significado do envelope v58.
pub(crate) fn has_sheep_color(data:&[u8])->bool{
    let data=legacy_payload(data);
    if data.starts_with(MAGIC_COLOR){return true;}
    let Some(count)=data.get(4..6).map(|v|u16::from_le_bytes(v.try_into().unwrap())as usize)else{return false;};
    if new_mobs_format(data){
        return data.get(6..6+count*ROW_BYTES_NEW).is_some_and(|rows|
            rows.chunks_exact(ROW_BYTES_NEW).any(|row|row[0]==1&&row[1]&15!=0));
    }
    if !data.starts_with(MAGIC_MOOSHROOM){return false;}
    data.get(6..6+count*ROW_BYTES).is_some_and(|rows|
        rows.chunks_exact(ROW_BYTES).any(|row|row[0]&7==1&&row[0]&0x78!=0))
}
use crate::dye_palette::DyeColor;
const SHORN: u8 = 0x80;
const LAYING: &[u8; 4] = b"LAY1";
/// Sufixo dos mobs restantes (cabra/axolote/allay): estado que
/// não cabe na linha FAR5. Só existe se houver um deles.
const RESTANTES: &[u8; 4] = b"ALG1";
const LAYING_ROW_BYTES: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FarmRecord {
    pub id: u64,
    pub kind: MobKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub juvenile_ticks: u16,
    pub cooldown_ticks: u16,
    pub sheared: bool,
    pub wool_color: DyeColor,
    /// Segundos de mundo ativo até a próxima postura, ou o fallback legado.
    pub egg_seconds_left: Option<f64>,
    /// Estado dos mobs restantes (sufixo ALG1); None p/ os demais.
    /// Allay/raposa persistem só item+quantidade: apenas pilhas
    /// canônicas reconstruíveis são admitidas até carrier completo.
    pub extra: Option<FarmExtra>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FarmExtra {
    #[cfg(feature="qa-mooshroom-stew-app")]
    MooshroomStew{item:crate::item::ItemId,origin_conflict:bool},
    #[cfg(feature="qa-mooshroom-egg-stew")]
    MooshroomEggStew{item:crate::item::ItemId},
    /// Explicit native source geometry retained through cold saves, not inferred from kind.
    #[cfg(feature="qa-spawn-egg-farm")]
    SpawnEgg,
    #[cfg(feature="qa-spawn-egg-farm")]
    SpawnEggRabbit{variant:u8},
    #[cfg(feature="qa-normal-egg-owner-schema")]
    NormalEggCow{instance:u128,token:u64},
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    NormalEggCowFinalized{instance:u128,token:u64,traits:crate::mobs::CowFinalizedTraits},
    #[cfg(feature="qa-spawn-egg-goat-native")]
    GoatSource{traits:crate::goat_egg_traits::Traits},
    Goat { horns: u8, screaming: bool },
    Axolotl { variant: u8 },
    Allay {
        given: Option<crate::item::ItemStack>,
        carry: Option<crate::item::ItemStack>,
    },
    /// Tartaruga: praia natal e gravidez (sufixo ALG1, tag 4).
    Turtle {
        home: Option<crate::math::IVec3>,
        pregnant: bool,
    },
    /// Golfinho persistido (alimentado/amarrado): tesouro da
    /// guia e umidade restante em segundos (sufixo ALG1, tag 5).
    Dolphin {
        guide: Option<crate::math::IVec3>,
        moist_secs: u16,
    },
    /// Raposa persistida (confiante/amarrada/alimentada):
    /// variante, item da boca e confiança (sufixo ALG1, tag 6).
    /// Item persiste só item+quantidade; metadata não canônica recusada.
    Fox {
        variant: crate::raposa::Variante,
        held: Option<crate::item::ItemStack>,
        trusting: bool,
    },
    /// Panda persistido (alimentado/amarrado): genes principal
    /// e oculto (sufixo ALG1, tag 7).
    Panda {
        principal: crate::panda::Personalidade,
        oculto: crate::panda::Personalidade,
    },
}

fn encode_kind(kind: MobKind) -> Option<u8> {
    Some(match kind {
        MobKind::Sheep => 1,
        MobKind::Pig => 2,
        MobKind::Rabbit => 3,
        MobKind::Cow => 4,
        MobKind::Chicken => 5,
        MobKind::MooshroomRed=>6,
        MobKind::MooshroomBrown=>7,
        MobKind::Camel=>8,
        MobKind::Sniffer=>9,
        MobKind::Goat=>10,
        MobKind::Axolotl=>11,
        MobKind::Allay=>12,
        MobKind::Turtle=>13,
        MobKind::Dolphin=>14,
        MobKind::Fox=>15,
        MobKind::PolarBear=>16,
        MobKind::Panda=>17,
        MobKind::Hoglin=>18,
        MobKind::Strider=>19,
        _ => return None,
    })
}
fn decode_kind(tag: u8) -> Option<MobKind> {
    Some(match tag {
        1 => MobKind::Sheep,
        2 => MobKind::Pig,
        3 => MobKind::Rabbit,
        4 => MobKind::Cow,
        5 => MobKind::Chicken,
        6=>MobKind::MooshroomRed,
        7=>MobKind::MooshroomBrown,
        8=>MobKind::Camel,
        9=>MobKind::Sniffer,
        10=>MobKind::Goat,
        11=>MobKind::Axolotl,
        12=>MobKind::Allay,
        13=>MobKind::Turtle,
        14=>MobKind::Dolphin,
        15=>MobKind::Fox,
        16=>MobKind::PolarBear,
        17=>MobKind::Panda,
        18=>MobKind::Hoglin,
        19=>MobKind::Strider,
        _ => return None,
    })
}
/// ALG1 stores only ItemId/count. A one-time dense table of registry
/// prototypes makes exact roundtrip eligibility O(1) in ground-item AI.
/// Full default durability reconstructs exactly; custom wear, name,
/// enchants, trim, bundle/box/fish payloads and any future fields fail
/// the complete ItemStack comparison. Unknown/over-capacity are refused.
pub(crate) fn compact_carrier_capacity(stack:crate::item::ItemStack)->Option<u8>{
    // Quarantined Stonecutter QA item: animal compact carriers are not admitted.
    if stack.item.0==3700{return None;}
    use crate::item::{ItemRegistry,ItemStack};
    static PROTOTYPES:std::sync::OnceLock<Vec<Option<(ItemStack,u8)>>>=std::sync::OnceLock::new();
    let table=PROTOTYPES.get_or_init(||{
        let registry=ItemRegistry::new();
        let len=registry.ids().map(|id|usize::from(id.0)).max().map_or(0,|n|n+1);
        let mut table=vec![None;len];
        for id in registry.ids(){
            if let Some(def)=registry.get(id){
                table[usize::from(id.0)]=Some((ItemStack::new(&registry,id,1),def.max_stack));
            }
        }
        table
    });
    let (prototype,cap)=table.get(usize::from(stack.item.0)).copied().flatten()?;
    let normalized=ItemStack{count:1,..stack};
    ((1..=cap).contains(&stack.count)&&normalized==prototype).then_some(cap)
}

fn valid(r: FarmRecord) -> bool { valid_record(r,true) }
// The base row is parsed before ALG1. Required metadata may be
// temporarily absent at that point, never in a completed record.
fn valid_record(r: FarmRecord,require_extra:bool) -> bool {
    r.id != 0
        && encode_kind(r.kind).is_some()
        && r.pos.x.abs() < 30_000_000.0
        && r.pos.z.abs() < 30_000_000.0
        && (0.0..WORLD_HEIGHT as f32).contains(&r.pos.y)
        && r.yaw.is_finite()
        && (0.0..=mob_def(r.kind).max_health).contains(&r.health)
        && r.health > 0.0
        && (r.kind == MobKind::Sheep || r.wool_color == DyeColor::White)
        && (!r.sheared || (r.kind == MobKind::Sheep && r.juvenile_ticks == 0))
        && r.egg_seconds_left.is_none_or(|s| r.kind == MobKind::Chicken
            && s > 0.0 && s <= crate::mobs::CHICKEN_EGG_MAX_SECS)
        && match (r.kind, r.extra) {
            // Esses tipos somente foram introduzidos com o registro
            // extra: aceitar None perderia identidade/estado essencial.
            (MobKind::Fox | MobKind::Turtle, None) => !require_extra,
            (_, None) => true,
            #[cfg(feature="qa-normal-egg-owner-schema")]
            (MobKind::Cow,Some(FarmExtra::NormalEggCow{instance,token}))=>instance!=0&&token!=0&&r.id&1!=0&&r.id<=u64::MAX>>1&&r.juvenile_ticks==0,
            #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
            (MobKind::Cow,Some(FarmExtra::NormalEggCowFinalized{instance,token,traits}))=>instance!=0&&token!=0&&r.id&1!=0&&r.id<=u64::MAX>>1&&r.juvenile_ticks==0&&traits.valid(),
            #[cfg(feature="qa-mooshroom-stew-app")]
            (MobKind::MooshroomBrown,Some(FarmExtra::MooshroomStew{item,origin_conflict}))=>!origin_conflict&&r.juvenile_ticks==0&&crate::mooshroom_stew_native::valid_stew(item),
            #[cfg(feature="qa-mooshroom-egg-stew")]
            (MobKind::MooshroomBrown,Some(FarmExtra::MooshroomEggStew{item}))=>r.juvenile_ticks==0&&r.id&1!=0&&r.id<=u64::MAX>>1&&crate::mooshroom_stew_native::valid_stew(item),
            #[cfg(feature="qa-spawn-egg-farm")]
            (MobKind::Chicken|MobKind::Cow|MobKind::Pig|MobKind::Sheep,Some(FarmExtra::SpawnEgg)) => r.id&1!=0 && r.id<=u64::MAX>>1,
            #[cfg(feature="qa-spawn-egg-mooshroom")]
            (MobKind::MooshroomRed|MobKind::MooshroomBrown,Some(FarmExtra::SpawnEgg)) => r.id&1!=0 && r.id<=u64::MAX>>1,
            #[cfg(feature="qa-spawn-egg-polar-bear")]
            (MobKind::PolarBear,Some(FarmExtra::SpawnEgg)) => r.id&1!=0 && r.id<=u64::MAX>>1,
            #[cfg(feature="qa-spawn-egg-farm")]
            (MobKind::Rabbit,Some(FarmExtra::SpawnEggRabbit{variant})) => variant<6 && r.id&1!=0 && r.id<=u64::MAX>>1,
            #[cfg(feature="qa-spawn-egg-goat-native")]
            (MobKind::Goat,Some(FarmExtra::GoatSource{traits}))=>r.id&1!=0&&traits.valid()&&traits.baby==(r.juvenile_ticks>0),
            (MobKind::Goat, Some(FarmExtra::Goat { horns, .. })) => horns <= 2,
            (MobKind::Axolotl, Some(FarmExtra::Axolotl { variant })) => {
                variant < crate::mobs_restantes::AXOLOTL_VARIANTS
            }
            (MobKind::Allay, Some(FarmExtra::Allay { given, carry })) => {
                given.is_none_or(|s| s.count == 1 && compact_carrier_capacity(s).is_some())
                    && carry.is_none_or(|s| compact_carrier_capacity(s).is_some())
            }
            (MobKind::Turtle, Some(FarmExtra::Turtle { home, pregnant })) => {
                home.is_none_or(|h| {
                    h.x.abs() < 30_000_000 && h.z.abs() < 30_000_000
                        && (0..WORLD_HEIGHT).contains(&h.y)
                }) && !(pregnant && r.juvenile_ticks > 0)
            }
            (MobKind::Dolphin, Some(FarmExtra::Dolphin { guide, moist_secs })) => {
                guide.is_none_or(|h| {
                    h.x.abs() < 30_000_000 && h.z.abs() < 30_000_000
                        && (0..WORLD_HEIGHT).contains(&h.y)
                }) && f32::from(moist_secs) <= crate::golfinho::MOIST_SECS
            }
            (MobKind::Fox, Some(FarmExtra::Fox { held, .. })) => {
                held.is_none_or(|s| s.count == 1 && compact_carrier_capacity(s).is_some())
            }
            (MobKind::Panda, Some(FarmExtra::Panda { .. })) => true,
            _ => false,
        }
        && !(r.juvenile_ticks > 0 && r.cooldown_ticks > 0)
        && u64::from(r.juvenile_ticks) <= crate::breeding::GROW_TICKS
        && u64::from(r.cooldown_ticks) <= crate::breeding::COOLDOWN_TICKS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FarmCodecError {
    BadMagic,
    Truncated,
    InvalidRecord,
    TooMany,
    Duplicate,
}

pub fn encode(rows: &[FarmRecord]) -> Result<Vec<u8>, FarmCodecError> {encode_payload(rows,false)}
fn encode_payload(rows: &[FarmRecord], allow_normal:bool) -> Result<Vec<u8>, FarmCodecError> {encode_payload_mode(rows,allow_normal,false)}
fn encode_payload_mode(rows:&[FarmRecord],allow_normal:bool,allow_finalized:bool)->Result<Vec<u8>,FarmCodecError>{
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    if !allow_finalized&&rows.iter().any(finalized_row){return Err(FarmCodecError::InvalidRecord)}
    #[cfg(not(all(test,feature="qa-normal-egg-cow-traits-carrier")))] let _=allow_finalized;
    #[cfg(feature="qa-normal-egg-owner-schema")]
    if !allow_normal&&rows.iter().any(normal_row){return Err(FarmCodecError::InvalidRecord)}
    #[cfg(not(feature="qa-normal-egg-owner-schema"))] let _=allow_normal;
    if rows.len() > CAP {
        return Err(FarmCodecError::TooMany);
    }
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let mut ordered = rows.to_vec();
    ordered.sort_unstable_by_key(|r| r.id);
    if ordered.windows(2).any(|w| w[0].id == w[1].id) {
        return Err(FarmCodecError::Duplicate);
    }
    let new_mobs=ordered.iter().any(|r|r.kind.is_new_farm_mob());
    #[cfg(feature="qa-normal-egg-owner-schema")]
    let new_mobs=new_mobs||ordered.iter().any(normal_row);
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    let new_mobs=new_mobs||ordered.iter().any(finalized_row);
    #[cfg(feature="qa-spawn-egg-farm")]
    let new_mobs=new_mobs||ordered.iter().any(|r|matches!(r.extra,Some(FarmExtra::SpawnEgg|FarmExtra::SpawnEggRabbit{..})));
    #[cfg(feature="qa-mooshroom-stew-app")]
    let has_stew=ordered.iter().any(|r|matches!(r.extra,Some(FarmExtra::MooshroomStew{..})));
    #[cfg(feature="qa-mooshroom-egg-stew")] let has_stew=has_stew||ordered.iter().any(|r|matches!(r.extra,Some(FarmExtra::MooshroomEggStew{..})));
    #[cfg(feature="qa-mooshroom-stew-app")] let new_mobs=new_mobs||has_stew;
    let mut out = Vec::with_capacity(6 + ordered.len() * if new_mobs{ROW_BYTES_NEW}else{ROW_BYTES});
    let color_format = ordered.iter().any(|r| r.wool_color != DyeColor::White);
    let mooshroom=ordered.iter().any(|r|r.kind.is_mooshroom());
    let magic=if new_mobs{MAGIC_NEW_MOBS}else if mooshroom{MAGIC_MOOSHROOM}else if color_format { MAGIC_COLOR } else if ordered.iter().any(|r| r.sheared) { MAGIC_FUR } else { MAGIC };
    #[cfg(feature="qa-mooshroom-stew-app")] let magic=if has_stew{MAGIC_MOOSHROOM_STEW}else{magic};
    out.extend_from_slice(magic);
    out.extend_from_slice(&(ordered.len() as u16).to_le_bytes());
    for &r in &ordered {
        if !valid(r) {
            return Err(FarmCodecError::InvalidRecord);
        }
        if new_mobs {
            out.push(encode_kind(r.kind).unwrap());
            out.push((r.wool_color as u8) | if r.sheared { SHORN } else { 0 });
        } else {
            out.push(encode_kind(r.kind).unwrap() | (r.wool_color as u8) << 3 | if r.sheared { SHORN } else { 0 });
        }
        out.extend_from_slice(&r.id.to_le_bytes());
        for v in [r.pos.x, r.pos.y, r.pos.z, r.yaw, r.health] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&r.juvenile_ticks.to_le_bytes());
        out.extend_from_slice(&r.cooldown_ticks.to_le_bytes());
    }
    // Sufixo ALG1 vai depois do LAY1 (ordem fixa de leitura).
    // Sufixo opcional: 6 B de cabeçalho + 10 B só por galinha gravada.
    // Registros sem relógio mantêm os bytes antigos.
    let timers = ordered.iter().filter(|r| r.egg_seconds_left.is_some()).count();
    if timers > 0 {
        out.extend_from_slice(LAYING);
        out.extend_from_slice(&(timers as u16).to_le_bytes());
        for (index, r) in ordered.iter().enumerate() {
            if let Some(left) = r.egg_seconds_left {
                out.extend_from_slice(&(index as u16).to_le_bytes());
                out.extend_from_slice(&left.to_le_bytes());
            }
        }
    }
    let extras: Vec<(usize, FarmExtra)> = ordered
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.extra.map(|e| (i, e)))
        .collect();
    if !extras.is_empty() {
        out.extend_from_slice(RESTANTES);
        out.extend_from_slice(&(extras.len() as u16).to_le_bytes());
        for (index, extra) in extras {
            out.extend_from_slice(&(index as u16).to_le_bytes());
            match extra {
                #[cfg(feature="qa-mooshroom-stew-app")]
                FarmExtra::MooshroomStew{item,..}=>{out.push(11);out.extend(item.0.to_le_bytes());},
                #[cfg(feature="qa-mooshroom-egg-stew")]
                FarmExtra::MooshroomEggStew{item}=>{out.push(12);out.extend(item.0.to_le_bytes());},
                #[cfg(feature="qa-spawn-egg-farm")]
                FarmExtra::SpawnEgg=>out.push(8),
                #[cfg(feature="qa-spawn-egg-farm")]
                FarmExtra::SpawnEggRabbit{variant}=>{out.push(9);out.push(variant);},
                #[cfg(feature="qa-normal-egg-owner-schema")]
                FarmExtra::NormalEggCow{instance,token}=>{out.push(13);out.extend(instance.to_le_bytes());out.extend(token.to_le_bytes());},
                #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
                FarmExtra::NormalEggCowFinalized{instance,token,traits}=>{out.push(14);out.extend(instance.to_le_bytes());out.extend(token.to_le_bytes());out.extend(traits.modifier_bits().to_le_bytes());out.push(u8::from(traits.left_handed()));},
                #[cfg(feature="qa-spawn-egg-goat-native")]
                FarmExtra::GoatSource{traits}=>{out.push(10);out.extend_from_slice(&traits.bytes().ok_or(FarmCodecError::InvalidRecord)?);},
                FarmExtra::Goat { horns, screaming } => {
                    out.push(1);
                    out.push(horns);
                    out.push(u8::from(screaming));
                }
                FarmExtra::Axolotl { variant } => {
                    out.push(2);
                    out.push(variant);
                }
                FarmExtra::Turtle { home, pregnant } => {
                    out.push(4);
                    out.push(u8::from(pregnant));
                    match home {
                        Some(h) => {
                            out.push(1);
                            for n in [h.x, h.y, h.z] {
                                out.extend_from_slice(&n.to_le_bytes());
                            }
                        }
                        None => out.push(0),
                    }
                }
                FarmExtra::Dolphin { guide, moist_secs } => {
                    out.push(5);
                    out.extend_from_slice(&moist_secs.to_le_bytes());
                    match guide {
                        Some(h) => {
                            out.push(1);
                            for n in [h.x, h.y, h.z] {
                                out.extend_from_slice(&n.to_le_bytes());
                            }
                        }
                        None => out.push(0),
                    }
                }
                FarmExtra::Fox { variant, held, trusting } => {
                    out.push(6);
                    out.push(variant as u8);
                    out.push(u8::from(trusting));
                    match held {
                        Some(s) => {
                            out.push(1);
                            out.extend_from_slice(&s.item.0.to_le_bytes());
                            out.push(s.count);
                        }
                        None => {
                            out.push(0);
                            out.extend_from_slice(&0u16.to_le_bytes());
                            out.push(0);
                        }
                    }
                }
                FarmExtra::Panda { principal, oculto } => {
                    out.push(7);
                    out.push(principal.to_u8());
                    out.push(oculto.to_u8());
                }
                FarmExtra::Allay { given, carry } => {
                    out.push(3);
                    for stack in [given, carry] {
                        match stack {
                            Some(s) => {
                                out.push(1);
                                out.extend_from_slice(&s.item.0.to_le_bytes());
                                out.push(s.count);
                            }
                            None => {
                                out.push(0);
                                out.extend_from_slice(&0u16.to_le_bytes());
                                out.push(0);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

/// O payload FAR5 contém cabra/axolote/allay (kinds 10..=12)?
/// O save usa isto p/ marcar a versão 113.
pub(crate) fn has_restantes(data: &[u8]) -> bool {
    let data=legacy_payload(data);
    if !new_mobs_format(data) {
        return false;
    }
    let Some(count) = data
        .get(4..6)
        .map(|v| u16::from_le_bytes(v.try_into().unwrap()) as usize)
    else {
        return false;
    };
    data.get(6..6 + count * ROW_BYTES_NEW).is_some_and(|rows| {
        rows.chunks_exact(ROW_BYTES_NEW).any(|row| row[0] >= 10)
    })
}

/// O payload FAR5 contém tartaruga (kind 13)? O save usa isto
/// p/ marcar o envelope condicional v116.
pub(crate) fn has_tartaruga(data: &[u8]) -> bool {
    let data=legacy_payload(data);
    if !new_mobs_format(data) {
        return false;
    }
    let Some(count) = data
        .get(4..6)
        .map(|v| u16::from_le_bytes(v.try_into().unwrap()) as usize)
    else {
        return false;
    };
    data.get(6..6 + count * ROW_BYTES_NEW).is_some_and(|rows| {
        rows.chunks_exact(ROW_BYTES_NEW).any(|row| row[0] == 13)
    })
}

/// Devolve a quantidade consumida para o save continuar lendo seções
/// irmãs, como os metadados de correnteza RIV1.
pub fn decode(data: &[u8]) -> Result<(Vec<FarmRecord>, usize), FarmCodecError> {
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    if finalized_header(data){let (rows,_,used)=decode_finalized(data)?;return Ok((rows,used))}

    #[cfg(feature="qa-normal-egg-owner-schema")]
    if normal_header(data){let (rows,_,used)=decode_normal(data)?;return Ok((rows,used))}
    decode_payload(data,false)
}
fn decode_payload(data: &[u8],allow_normal:bool) -> Result<(Vec<FarmRecord>, usize), FarmCodecError> {decode_payload_mode(data,allow_normal,false)}
fn decode_payload_mode(data:&[u8],allow_normal:bool,allow_finalized:bool)->Result<(Vec<FarmRecord>,usize),FarmCodecError>{
    #[cfg(not(all(test,feature="qa-normal-egg-cow-traits-carrier")))] let _=allow_finalized;
    #[cfg(not(feature="qa-normal-egg-owner-schema"))] let _=allow_normal;
    let (fur_format,color_format,mooshroom_format) = match data.get(..4) {
        Some(magic) if magic == MAGIC => (false,false,false),
        Some(magic) if magic == MAGIC_FUR => (true,false,false),
        Some(magic) if magic == MAGIC_COLOR => (true,true,false),
        Some(magic) if magic == MAGIC_MOOSHROOM => (true,true,true),
        Some(magic) if magic == MAGIC_NEW_MOBS => (true,true,true),
        #[cfg(feature="qa-mooshroom-stew-app")]
        Some(magic) if magic == MAGIC_MOOSHROOM_STEW => (true,true,true),
        _ => return Err(FarmCodecError::BadMagic),
    };
    let new_mobs_format = new_mobs_format(data);
    #[cfg(feature="qa-mooshroom-stew-app")] let stew_format=data.starts_with(MAGIC_MOOSHROOM_STEW);
    let count = u16::from_le_bytes(
        data.get(4..6)
            .ok_or(FarmCodecError::Truncated)?
            .try_into()
            .unwrap(),
    ) as usize;
    if count > CAP {
        return Err(FarmCodecError::TooMany);
    }
    let row_bytes = if new_mobs_format { ROW_BYTES_NEW } else { ROW_BYTES };
    let len = 6 + count * row_bytes;
    let body = data.get(6..len).ok_or(FarmCodecError::Truncated)?;
    let mut out = Vec::with_capacity(count);
    let mut prev = 0;
    for row in body.chunks_exact(row_bytes) {
        // FAR5: kind e flags em bytes próprios; demais formatos
        // empacotam kind/cor/tosquia num byte só.
        let (tag, flags, at) = if new_mobs_format {
            (row[0], row[1], 2usize)
        } else if color_format {
            (row[0] & 7, row[0], 1usize)
        } else if fur_format {
            (row[0] & !SHORN, row[0], 1usize)
        } else {
            (row[0], row[0], 1usize)
        };
        let kind = decode_kind(tag).ok_or(FarmCodecError::InvalidRecord)?;
        if kind.is_mooshroom()&&!mooshroom_format{return Err(FarmCodecError::InvalidRecord);}
        if kind.is_new_farm_mob()&&!new_mobs_format{return Err(FarmCodecError::InvalidRecord);}
        let id = u64::from_le_bytes(row[at..at + 8].try_into().unwrap());
        let f32_at = |i: usize| f32::from_le_bytes(row[at + i..at + i + 4].try_into().unwrap());
        let u16_at = |i: usize| u16::from_le_bytes(row[at + i..at + i + 2].try_into().unwrap());
        let r = FarmRecord {
            id,
            kind,
            pos: Vec3::new(f32_at(8), f32_at(12), f32_at(16)),
            yaw: f32_at(20),
            health: f32_at(24),
            juvenile_ticks: u16_at(28),
            cooldown_ticks: u16_at(30),
            sheared: fur_format && flags & SHORN != 0,
            wool_color: if new_mobs_format {
                DyeColor::ALL[(flags & 15) as usize]
            } else if color_format {
                DyeColor::ALL[((flags >> 3) & 15) as usize]
            } else { DyeColor::White },
            egg_seconds_left: None,
            extra: None,
        };
        if !valid_record(r,false) {
            return Err(FarmCodecError::InvalidRecord);
        }
        if id <= prev {
            return Err(FarmCodecError::Duplicate);
        }
        prev = id;
        out.push(r);
    }
    if mooshroom_format && !new_mobs_format && !out.iter().any(|r|r.kind.is_mooshroom()){return Err(FarmCodecError::InvalidRecord);}
    if color_format && !mooshroom_format && !out.iter().any(|r|r.wool_color!=DyeColor::White) { return Err(FarmCodecError::InvalidRecord); }
    let mut at = len;
    let suffix = &data[at..];
    if suffix.starts_with(LAYING) {
        let timers = u16::from_le_bytes(
            suffix.get(4..6).ok_or(FarmCodecError::Truncated)?.try_into().unwrap()
        ) as usize;
        if timers == 0 || timers > out.len() {
            return Err(FarmCodecError::InvalidRecord);
        }
        let suffix_len = 6 + timers * LAYING_ROW_BYTES;
        let body = suffix.get(6..suffix_len).ok_or(FarmCodecError::Truncated)?;
        let mut previous = None;
        for row in body.chunks_exact(LAYING_ROW_BYTES) {
            let index = u16::from_le_bytes(row[..2].try_into().unwrap()) as usize;
            if previous.is_some_and(|p| p >= index) {
                return Err(FarmCodecError::Duplicate);
            }
            previous = Some(index);
            let record = out.get_mut(index).ok_or(FarmCodecError::InvalidRecord)?;
            record.egg_seconds_left = Some(f64::from_le_bytes(row[2..].try_into().unwrap()));
            if !valid(*record) {
                return Err(FarmCodecError::InvalidRecord);
            }
        }
        at += suffix_len;
    }
    // Sufixo ALG1 (cabra/axolote/allay), sempre depois do LAY1.
    let suffix = &data[at..];
    if suffix.starts_with(RESTANTES) {
        if !new_mobs_format {
            return Err(FarmCodecError::InvalidRecord);
        }
        let entries = u16::from_le_bytes(
            suffix.get(4..6).ok_or(FarmCodecError::Truncated)?.try_into().unwrap()
        ) as usize;
        if entries == 0 || entries > out.len() {
            return Err(FarmCodecError::InvalidRecord);
        }
        let mut pos = 6usize;
        let mut previous = None;
        for _ in 0..entries {
            let head = suffix.get(pos..pos + 3).ok_or(FarmCodecError::Truncated)?;
            let index = u16::from_le_bytes(head[..2].try_into().unwrap()) as usize;
            let tag = head[2];
            pos += 3;
            if previous.is_some_and(|p| p >= index) {
                return Err(FarmCodecError::Duplicate);
            }
            previous = Some(index);
            fn take<'a>(suffix: &'a [u8], pos: &mut usize, n: usize)
                -> Result<&'a [u8], FarmCodecError> {
                let bytes = suffix.get(*pos..*pos + n).ok_or(FarmCodecError::Truncated)?;
                *pos += n;
                Ok(bytes)
            }
            let extra = match tag {
                #[cfg(feature="qa-mooshroom-stew-app")]
                11 if stew_format=>FarmExtra::MooshroomStew{item:crate::item::ItemId(u16::from_le_bytes(take(suffix,&mut pos,2)?.try_into().unwrap())),origin_conflict:false},
                #[cfg(feature="qa-mooshroom-egg-stew")]
                12 if stew_format=>FarmExtra::MooshroomEggStew{item:crate::item::ItemId(u16::from_le_bytes(take(suffix,&mut pos,2)?.try_into().unwrap()))},
                #[cfg(feature="qa-spawn-egg-farm")]
                8=>FarmExtra::SpawnEgg,
                #[cfg(feature="qa-spawn-egg-farm")]
                9=>FarmExtra::SpawnEggRabbit{variant:take(suffix,&mut pos,1)?[0]},
                #[cfg(feature="qa-normal-egg-owner-schema")]
                13 if allow_normal=>{let raw=take(suffix,&mut pos,24)?;
                    FarmExtra::NormalEggCow{instance:u128::from_le_bytes(raw[..16].try_into().unwrap()),token:u64::from_le_bytes(raw[16..].try_into().unwrap())}},
                #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
                14 if allow_finalized=>{let raw=take(suffix,&mut pos,33)?;
                    let left=match raw[32]{0=>false,1=>true,_=>return Err(FarmCodecError::InvalidRecord)};
                    let traits=crate::mobs::CowFinalizedTraits::from_bits(u64::from_le_bytes(raw[24..32].try_into().unwrap()),left).ok_or(FarmCodecError::InvalidRecord)?;
                    FarmExtra::NormalEggCowFinalized{instance:u128::from_le_bytes(raw[..16].try_into().unwrap()),token:u64::from_le_bytes(raw[16..24].try_into().unwrap()),traits}},

                #[cfg(feature="qa-spawn-egg-goat-native")]
                10=>FarmExtra::GoatSource{traits:crate::goat_egg_traits::Traits::decode(take(suffix,&mut pos,11)?).ok_or(FarmCodecError::InvalidRecord)?},
                1 => {
                    let b = take(suffix, &mut pos, 2)?;
                    FarmExtra::Goat { horns: b[0], screaming: b[1] != 0 }
                }
                2 => {
                    let b = take(suffix, &mut pos, 1)?;
                    FarmExtra::Axolotl { variant: b[0] }
                }
                4 => {
                    let b = take(suffix, &mut pos, 2)?;
                    let pregnant = match b[0] {
                        0 => false,
                        1 => true,
                        _ => return Err(FarmCodecError::InvalidRecord),
                    };
                    let home = match b[1] {
                        0 => None,
                        1 => {
                            let raw = take(suffix, &mut pos, 12)?;
                            let n = |i: usize| {
                                i32::from_le_bytes(raw[i..i + 4].try_into().unwrap())
                            };
                            Some(crate::math::IVec3::new(n(0), n(4), n(8)))
                        }
                        _ => return Err(FarmCodecError::InvalidRecord),
                    };
                    FarmExtra::Turtle { home, pregnant }
                }
                5 => {
                    let b = take(suffix, &mut pos, 3)?;
                    let moist_secs = u16::from_le_bytes(b[..2].try_into().unwrap());
                    let guide = match b[2] {
                        0 => None,
                        1 => {
                            let raw = take(suffix, &mut pos, 12)?;
                            let n = |i: usize| {
                                i32::from_le_bytes(raw[i..i + 4].try_into().unwrap())
                            };
                            Some(crate::math::IVec3::new(n(0), n(4), n(8)))
                        }
                        _ => return Err(FarmCodecError::InvalidRecord),
                    };
                    FarmExtra::Dolphin { guide, moist_secs }
                }
                6 => {
                    let b = take(suffix, &mut pos, 6)?;
                    let variant = crate::raposa::Variante::from_u8(b[0])
                        .ok_or(FarmCodecError::InvalidRecord)?;
                    let trusting = match b[1] {
                        0 => false,
                        1 => true,
                        _ => return Err(FarmCodecError::InvalidRecord),
                    };
                    let held = if b[2] != 0 {
                        let registry = crate::item::ItemRegistry::new();
                        let item = crate::item::ItemId(
                            u16::from_le_bytes(b[3..5].try_into().unwrap()),
                        );
                        if registry.get(item).is_none() || b[5] != 1 {
                            return Err(FarmCodecError::InvalidRecord);
                        }
                        Some(crate::item::ItemStack::new(&registry, item, 1))
                    } else {
                        None
                    };
                    FarmExtra::Fox { variant, held, trusting }
                }
                7 => {
                    let b = take(suffix, &mut pos, 2)?;
                    let principal = crate::panda::Personalidade::from_u8(b[0])
                        .ok_or(FarmCodecError::InvalidRecord)?;
                    let oculto = crate::panda::Personalidade::from_u8(b[1])
                        .ok_or(FarmCodecError::InvalidRecord)?;
                    FarmExtra::Panda { principal, oculto }
                }
                3 => {
                    let mut stacks = [None, None];
                    for slot in &mut stacks {
                        let b = take(suffix, &mut pos, 4)?;
                        if b[0] != 0 {
                            let registry = crate::item::ItemRegistry::new();
                            let item = crate::item::ItemId(
                                u16::from_le_bytes(b[1..3].try_into().unwrap()),
                            );
                            if registry.get(item).is_none() || b[3] == 0 {
                                return Err(FarmCodecError::InvalidRecord);
                            }
                            *slot = Some(crate::item::ItemStack::new(&registry, item, b[3]));
                        }
                    }
                    FarmExtra::Allay { given: stacks[0], carry: stacks[1] }
                }
                _ => return Err(FarmCodecError::InvalidRecord),
            };
            let record = out.get_mut(index).ok_or(FarmCodecError::InvalidRecord)?;
            record.extra = Some(extra);
            if !valid(*record) {
                return Err(FarmCodecError::InvalidRecord);
            }
        }
        at += pos;
    }
    // FAR5 is canonical for native new kinds or a positive selected egg
    // record. A stripped egg-only suffix must not decode as a legacy mob.
    let has_native=out.iter().any(|r|r.kind.is_new_farm_mob());
    #[cfg(feature="qa-normal-egg-owner-schema")]
    let has_native=has_native||(allow_normal&&out.iter().any(normal_row));
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    let has_native=has_native||(allow_finalized&&out.iter().any(finalized_row));
    #[cfg(feature="qa-spawn-egg-farm")]
    let has_native=has_native||out.iter().any(|r|matches!(r.extra,Some(FarmExtra::SpawnEgg|FarmExtra::SpawnEggRabbit{..})));
    #[cfg(feature="qa-mooshroom-stew-app")]
    let has_stew=out.iter().any(|r|matches!(r.extra,Some(FarmExtra::MooshroomStew{..})));
    #[cfg(feature="qa-mooshroom-egg-stew")] let has_stew=has_stew||out.iter().any(|r|matches!(r.extra,Some(FarmExtra::MooshroomEggStew{..})));
    #[cfg(feature="qa-mooshroom-stew-app")] if stew_format!=has_stew{return Err(FarmCodecError::InvalidRecord);}
    #[cfg(feature="qa-mooshroom-stew-app")] let has_native=has_native||has_stew;
    if new_mobs_format&&!has_native{return Err(FarmCodecError::InvalidRecord);}
    if out.iter().any(|r|!valid(*r)){return Err(FarmCodecError::InvalidRecord);}
    Ok((out, at))
}


#[cfg(feature="qa-normal-egg-owner-schema")]
const NORMAL_MAGIC:&[u8;4]=b"FAR7";
#[cfg(feature="qa-normal-egg-owner-schema")]
pub(crate) fn normal_header(data:&[u8])->bool{data.starts_with(NORMAL_MAGIC)}
#[cfg(feature="qa-normal-egg-owner-schema")]
fn normal_row(row:&FarmRecord)->bool{matches!(row.extra,Some(FarmExtra::NormalEggCow{..}))}
#[cfg(feature="qa-normal-egg-owner-schema")]
fn normal_parts(data:&[u8])->Option<(Option<u128>,&[u8],usize)>{
    if !normal_header(data){return None}
    let instance=u128::from_le_bytes(data.get(4..20)?.try_into().ok()?);
    let len=u32::from_le_bytes(data.get(20..24)?.try_into().ok()?) as usize;
    let end=24usize.checked_add(len)?;
    Some(((instance!=0).then_some(instance),data.get(24..end)?,end))
}
#[cfg(feature="qa-normal-egg-owner-schema")]
pub(crate) fn encode_normal(rows:&[FarmRecord],anchor:Option<u128>)->Result<Vec<u8>,FarmCodecError>{
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    if crate::save::normal_egg_profile::finalized::scope_instance().is_some(){return Err(FarmCodecError::InvalidRecord)}
    if !crate::save::normal_egg_profile::fixture_access(){return Err(FarmCodecError::InvalidRecord)}
    encode_normal_canonical(rows,anchor)
}
#[cfg(feature="qa-normal-egg-owner-schema")]
fn encode_normal_canonical(rows:&[FarmRecord],anchor:Option<u128>)->Result<Vec<u8>,FarmCodecError>{
    if anchor==Some(0)||(anchor.is_none()&&!rows.iter().any(normal_row)){return Err(FarmCodecError::InvalidRecord)}
    let payload=encode_payload(rows,true)?;
    let length=u32::try_from(payload.len()).map_err(|_|FarmCodecError::TooMany)?;
    let mut out=Vec::with_capacity(24+payload.len());
    out.extend_from_slice(NORMAL_MAGIC);out.extend(anchor.unwrap_or(0).to_le_bytes());out.extend(length.to_le_bytes());out.extend(payload);
    Ok(out)
}
#[cfg(feature="qa-normal-egg-owner-schema")]
pub(crate) fn decode_normal(data:&[u8])->Result<(Vec<FarmRecord>,Option<u128>,usize),FarmCodecError>{
    let (anchor,payload,used)=normal_parts(data).ok_or(FarmCodecError::Truncated)?;
    let rows=if payload.is_empty(){Vec::new()}else{
        let (rows,size)=decode_payload(payload,true)?;
        if size!=payload.len(){return Err(FarmCodecError::InvalidRecord)}rows
    };
    if encode_normal_canonical(&rows,anchor)?.as_slice()!=&data[..used]{return Err(FarmCodecError::InvalidRecord)}
    Ok((rows,anchor,used))
}

#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
const FINALIZED_MAGIC:&[u8;4]=b"FAR8";
#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
pub(crate) fn finalized_header(data:&[u8])->bool{data.starts_with(FINALIZED_MAGIC)}
#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
fn finalized_row(row:&FarmRecord)->bool{matches!(row.extra,Some(FarmExtra::NormalEggCowFinalized{..}))}
#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
fn finalized_parts(data:&[u8])->Option<(u128,&[u8],usize)>{
    if !finalized_header(data){return None}
    let instance=u128::from_le_bytes(data.get(4..20)?.try_into().ok()?);
    if instance==0{return None}
    let n=u32::from_le_bytes(data.get(20..24)?.try_into().ok()?)as usize;
    let end=24usize.checked_add(n)?;
    Some((instance,data.get(24..end)?,end))
}
#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
pub(crate) fn encode_finalized(rows:&[FarmRecord],anchor:u128)->Result<Vec<u8>,FarmCodecError>{
    if crate::save::normal_egg_profile::finalized::scope_instance()!=Some(anchor){return Err(FarmCodecError::InvalidRecord)}
    encode_finalized_canonical(rows,anchor)
}
#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
fn encode_finalized_canonical(rows:&[FarmRecord],anchor:u128)->Result<Vec<u8>,FarmCodecError>{
    if anchor==0||rows.iter().any(|r|normal_row(r)||matches!(r.extra,Some(FarmExtra::NormalEggCowFinalized{instance,..}) if instance!=anchor)){
        return Err(FarmCodecError::InvalidRecord)
    }
    let payload=encode_payload_mode(rows,false,true)?;
    let n=u32::try_from(payload.len()).map_err(|_|FarmCodecError::TooMany)?;
    let mut out=Vec::with_capacity(24+payload.len());out.extend(FINALIZED_MAGIC);out.extend(anchor.to_le_bytes());out.extend(n.to_le_bytes());out.extend(payload);Ok(out)
}
#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
pub(crate) fn decode_finalized(data:&[u8])->Result<(Vec<FarmRecord>,u128,usize),FarmCodecError>{
    let(anchor,payload,used)=finalized_parts(data).ok_or(FarmCodecError::InvalidRecord)?;
    let rows=if payload.is_empty(){vec![]}else{
        let(rows,n)=decode_payload_mode(payload,false,true)?;if n!=payload.len(){return Err(FarmCodecError::InvalidRecord)}rows
    };
    if encode_finalized_canonical(&rows,anchor)?.as_slice()!=&data[..used]{return Err(FarmCodecError::InvalidRecord)}
    Ok((rows,anchor,used))
}

pub fn snapshot(mobs: &[crate::mobs::Mob], now: u64) -> Vec<FarmRecord> {
    use crate::breeding::{age, AnimalAge};
    mobs.iter()
        .filter_map(|mob| {
            if !mob.farm_kept || mob.health <= 0.0 || mob.eco_id.is_some() {
                return None;
            }
            encode_kind(mob.kind)?;
            let left = |until: u64| until.saturating_sub(now).min(u16::MAX as u64) as u16;
            let (juvenile_ticks, cooldown_ticks) = match age(mob, now) {
                AnimalAge::Juvenile { until } => (left(until), 0),
                AnimalAge::Cooldown { until } => (0, left(until)),
                _ => (0, 0), // amor não persiste
            };
            Some(FarmRecord {
                id: mob.id,
                kind: mob.kind,
                pos: mob.pos,
                yaw: mob.yaw,
                health: mob.health,
                juvenile_ticks,
                cooldown_ticks,
                sheared: mob.is_sheared(),
                wool_color: mob.wool_color(),
                egg_seconds_left: mob.egg_remaining_secs(),
                extra: match mob.kind {
                    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
                    MobKind::Cow if mob.normal_cow_finalized_traits().is_some()=>{
                        // Invalid missing marker deliberately produces an
                        // unencodable row, never a downgraded ordinary Cow.
                        let marker=mob.normal_cow_marker();
                        Some(FarmExtra::NormalEggCowFinalized{instance:marker.map_or(0,|m|m.instance.raw()),
                            token:marker.map_or(0,|m|m.token),traits:mob.normal_cow_finalized_traits().unwrap()})
                    },
                    #[cfg(feature="qa-normal-egg-cow-fixture")]
                    MobKind::Cow if mob.normal_cow_marker().is_some()=>{
                        let m=mob.normal_cow_marker().unwrap();
                        Some(FarmExtra::NormalEggCow{instance:m.instance.raw(),token:m.token})
                    },
                    #[cfg(feature="qa-mooshroom-egg-stew")]
                    MobKind::MooshroomBrown if mob.mooshroom_stew.is_some()&&mob.egg_spawned()=>Some(FarmExtra::MooshroomEggStew{item:mob.mooshroom_stew.unwrap()}),
                    #[cfg(feature="qa-mooshroom-stew-app")]
                    _ if mob.mooshroom_stew.is_some()=>{
                        #[cfg(feature="qa-spawn-egg-farm")] let origin_conflict=mob.egg_spawned();
                        #[cfg(not(feature="qa-spawn-egg-farm"))] let origin_conflict=false;
                        Some(FarmExtra::MooshroomStew{item:mob.mooshroom_stew.unwrap(),origin_conflict})
                    },
                    #[cfg(feature="qa-spawn-egg-farm")]
                    MobKind::Chicken|MobKind::Cow|MobKind::Pig|MobKind::Sheep if mob.egg_spawned()=>Some(FarmExtra::SpawnEgg),
                    #[cfg(feature="qa-spawn-egg-mooshroom")]
                    MobKind::MooshroomRed|MobKind::MooshroomBrown if mob.egg_spawned()=>Some(FarmExtra::SpawnEgg),
                    #[cfg(feature="qa-spawn-egg-polar-bear")]
                    MobKind::PolarBear if mob.egg_spawned()=>Some(FarmExtra::SpawnEgg),
                    #[cfg(feature="qa-spawn-egg-farm")]
                    MobKind::Rabbit=>mob.egg_rabbit_variant().map(|v|FarmExtra::SpawnEggRabbit{variant:v as u8}),
                    #[cfg(feature="qa-spawn-egg-goat-native")]
                    MobKind::Goat if mob.egg_spawned()=>mob.goat_source_traits_for_age(juvenile_ticks>0).map(|traits|FarmExtra::GoatSource{traits}),
                    MobKind::Goat => Some(FarmExtra::Goat {
                        horns: mob.goat_horns(),
                        screaming: mob.goat_screaming(),
                    }),
                    MobKind::Axolotl => Some(FarmExtra::Axolotl {
                        variant: mob.axolotl_variant(),
                    }),
                    MobKind::Allay => Some(FarmExtra::Allay {
                        given: mob.allay_given(),
                        carry: mob.allay_carry(),
                    }),
                    MobKind::Turtle => Some(FarmExtra::Turtle {
                        home: mob.turtle_home(),
                        pregnant: mob.turtle_pregnant(),
                    }),
                    MobKind::Dolphin => Some(FarmExtra::Dolphin {
                        guide: mob.dolphin_guide(),
                        moist_secs: mob.dolphin_moist_secs().ceil() as u16,
                    }),
                    MobKind::Fox => Some(FarmExtra::Fox {
                        variant: mob.fox_variant(),
                        held: mob.fox_held(),
                        trusting: mob.fox_trusting(),
                    }),
                    MobKind::Panda => Some(FarmExtra::Panda {
                        principal: mob.panda_genes().0,
                        oculto: mob.panda_genes().1,
                    }),
                    _ => None,
                },
            })
        })
        .collect()
}

pub fn restore(mobs: &mut Vec<crate::mobs::Mob>, records: &[FarmRecord], now: u64) {
    use crate::breeding::AnimalAge;
    let mut used = mobs
        .iter()
        .map(|m| m.id)
        .collect::<std::collections::HashSet<_>>();
    for &r in records {
        if !valid(r) || !used.insert(r.id) {
            continue;
        }
        let mut mob = crate::mobs::Mob::new(r.kind, r.pos, r.id);
        mob.id = r.id;
        mob.farm_kept = true;
        mob.restore_sheared(r.sheared);
        mob.restore_wool_color(r.wool_color);
        mob.yaw = r.yaw;
        mob.health = r.health;
        if let Some(left) = r.egg_seconds_left { mob.restore_egg_remaining(left); }
        match r.extra {
            #[cfg(feature="qa-mooshroom-stew-app")]
            Some(FarmExtra::MooshroomStew{item,..})=>mob.mooshroom_stew=Some(item),
            #[cfg(feature="qa-mooshroom-egg-stew")]
            Some(FarmExtra::MooshroomEggStew{item})=>mob.mooshroom_stew=Some(item),
            #[cfg(feature="qa-spawn-egg-farm")]
            Some(FarmExtra::SpawnEgg|FarmExtra::SpawnEggRabbit{..})=>{}, // applied after actual age restoration below
            // Schema phase only: no native runtime marker/binder exists.
            // Never turn an ordinary-egg claim into a legacy live cow.
            #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
            Some(FarmExtra::NormalEggCowFinalized{instance,..})=>{
                if crate::save::normal_egg_profile::finalized::scope_instance()!=Some(instance){continue}
            },
            #[cfg(feature="qa-normal-egg-owner-schema")]
            Some(FarmExtra::NormalEggCow{instance,..})=>{
                #[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
                if crate::save::normal_egg_profile::app_fixture_instance()==Some(instance){}else{continue}
                #[cfg(not(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture")))]
                {let _=instance;continue}
            },
            #[cfg(feature="qa-spawn-egg-goat-native")]
            Some(FarmExtra::GoatSource{..})=>{},
            Some(FarmExtra::Goat { horns, screaming }) => {
                mob.restore_goat(horns, screaming)
            }
            Some(FarmExtra::Axolotl { variant }) => mob.set_axolotl_variant(variant),
            Some(FarmExtra::Allay { given, carry }) => mob.restore_allay(given, carry),
            Some(FarmExtra::Turtle { home, pregnant }) => {
                mob.restore_turtle(home, pregnant)
            }
            Some(FarmExtra::Dolphin { guide, moist_secs }) => {
                mob.restore_dolphin(guide, f32::from(moist_secs))
            }
            Some(FarmExtra::Fox { variant, held, trusting }) => {
                mob.restore_fox(variant, held, trusting)
            }
            Some(FarmExtra::Panda { principal, oculto }) => {
                mob.restore_panda(principal, oculto)
            }
            None => {}
        }
        mob.breeding = if r.juvenile_ticks > 0 {
            AnimalAge::Juvenile {
                until: now.saturating_add(r.juvenile_ticks as u64),
            }
        } else if r.cooldown_ticks > 0 {
            AnimalAge::Cooldown {
                until: now.saturating_add(r.cooldown_ticks as u64),
            }
        } else {
            AnimalAge::Adult
        };
        #[cfg(feature="qa-spawn-egg-farm")]
        match r.extra{
            #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
            Some(FarmExtra::NormalEggCowFinalized{instance,token,traits})=>{
                let Some(instance)=crate::normal_egg_origin_core::Instance::from_observed(instance)else{continue};
                if !mob.mark_normal_cow_finalized(crate::normal_egg_origin_core::Marker{instance,token},false,traits){continue}
            },
            #[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
            Some(FarmExtra::NormalEggCow{instance,token})=>{
                let Some(instance)=crate::normal_egg_origin_core::Instance::from_observed(instance)else{continue};
                if !mob.mark_normal_cow(crate::normal_egg_origin_core::Marker{instance,token},false){continue}
            },
            Some(FarmExtra::SpawnEgg)=>assert!(mob.mark_egg_spawned()),
            #[cfg(feature="qa-mooshroom-egg-stew")]
            Some(FarmExtra::MooshroomEggStew{..})=>assert!(mob.mark_egg_spawned()),
            Some(FarmExtra::SpawnEggRabbit{variant})=>assert!(mob.mark_egg_rabbit(crate::spawn_egg_farm::RabbitVariant::from_byte(variant).unwrap())),
            #[cfg(feature="qa-spawn-egg-goat-native")]
            Some(FarmExtra::GoatSource{traits})=>assert!(mob.mark_goat_source(traits)),
            _=>{}
        }
        mobs.push(mob);
    }
}

#[cfg(test)]
#[test]
fn muse_farm_extra_required_for_new_identity(){
    let base=FarmRecord{id:1,kind:MobKind::Cow,pos:crate::math::Vec3::new(2.5,150.,2.5),
        yaw:0.,health:5.,juvenile_ticks:0,cooldown_ticks:0,sheared:false,
        wool_color:DyeColor::White,egg_seconds_left:None,extra:None};
    let cow=encode(&[base]).unwrap();
    assert_eq!(decode(&cow).unwrap().0,vec![base]);
    let fox=FarmRecord{kind:MobKind::Fox,..base};
    let turtle=FarmRecord{kind:MobKind::Turtle,..base};
    assert!(encode(&[fox]).is_err());
    assert!(encode(&[turtle]).is_err());
    let turtle=FarmRecord{extra:Some(FarmExtra::Turtle{home:Some(crate::math::IVec3::new(2,150,2)),pregnant:false}),..turtle};
    let bytes=encode(&[turtle]).unwrap();
    assert_eq!(decode(&bytes).unwrap().0,vec![turtle]);
    assert!(decode(&bytes[..6+ROW_BYTES_NEW]).is_err(),"turtle without ALG1 must not be synthesized");
    println!("MUSE_FARM_EXTRA_OK legacy_cow=1 invalid_fox_turtle=2 turtle_roundtrip=1 missing_suffix=1");
}


#[cfg(test)]
#[test]
fn compact_carrier_codec_rejects_lossy_components_exact_roundtrip(){
    use crate::{item::{ItemRegistry,ItemStack,ItemName,ITEM_DIRT,ITEM_IRON_SWORD,ITEM_IRON_BOOTS,ITEM_SHULKER_BOX,ITEM_BEE_NEST,ITEM_COD_BUCKET},enchant::Enchantment,mobs::Mob};
    let reg=ItemRegistry::new();let plain=ItemStack::new(&reg,ITEM_DIRT,3);
    let sword=ItemStack::new(&reg,ITEM_IRON_SWORD,1);assert!(compact_carrier_capacity(sword).is_some(),"default wear reconstructs exactly");
    let mut enchanted=sword;enchanted.enchants.set(Enchantment::Sharpness,2);
    let mut worn=sword;worn.durability=Some(sword.durability.unwrap()-1);
    let mut trimmed=ItemStack::new(&reg,ITEM_IRON_BOOTS,1);trimmed.trim=crate::ferraria::Trim::new(0,0);
    let mut packed=ItemStack::new(&reg,ITEM_SHULKER_BOX,1);packed.shulker_box=std::num::NonZeroU32::new(1);
    let mut hive=ItemStack::new(&reg,ITEM_BEE_NEST,1);hive.hive_payload=crate::hive_bundle::HiveBundleId::new(1);
    let mut fish=ItemStack::new(&reg,ITEM_COD_BUCKET,1);fish.fish_bucket_health=crate::cod::BucketFishHealth::new(2);
    let invalid=[ItemStack{name:ItemName::new("Nome"),count:1,..plain},enchanted,worn,trimmed,packed,hive,fish,ItemStack{count:0,..plain},ItemStack{count:65,..plain},ItemStack{item:crate::item::ItemId(u16::MAX),..plain}];
    assert!(invalid.iter().all(|&s|compact_carrier_capacity(s).is_none()));
    let mut allay=Mob::new(MobKind::Allay,Vec3::new(0.5,101.,0.5),81);assert!(allay.give_allay_item(plain,64));
    let mut fox=Mob::new(MobKind::Fox,Vec3::new(1.5,101.,0.5),82);fox.make_fox_trusting();fox.set_fox_held(Some(sword));
    let rows=snapshot(&[allay,fox],0);assert_eq!(rows.len(),2);let good=encode(&rows).unwrap();
    let (got,n)=decode(&good).unwrap();assert_eq!(n,good.len());assert_eq!(encode(&got).unwrap(),good);
    assert_eq!(got.iter().find(|r|r.kind==MobKind::Allay).unwrap().extra,rows.iter().find(|r|r.kind==MobKind::Allay).unwrap().extra);
    assert_eq!(got.iter().find(|r|r.kind==MobKind::Fox).unwrap().extra,rows.iter().find(|r|r.kind==MobKind::Fox).unwrap().extra);
    for bad in invalid{
        for carry in [false,true]{
            let mut badrows=rows.clone();
            let record=badrows.iter_mut().find(|r|r.kind==MobKind::Allay).unwrap();
            record.extra=Some(if carry{FarmExtra::Allay{given:None,carry:Some(bad)}}else{FarmExtra::Allay{given:Some(bad),carry:None}});
            assert!(encode(&badrows).is_err());
        }
        let mut badrows=rows.clone();let record=badrows.iter_mut().find(|r|r.kind==MobKind::Fox).unwrap();
        let Some(FarmExtra::Fox{variant,trusting,..})=record.extra else{unreachable!()};
        record.extra=Some(FarmExtra::Fox{variant,held:Some(bad),trusting});assert!(encode(&badrows).is_err());
    }
    println!("COMPACT_CARRIER_CODEC_OK invalid=10 allay_slots=20 fox_slots=10 canonical_roundtrip=1 bytes_exact=1 no_new_schema=1");
}

#[cfg(all(test,feature="qa-spawn-egg-farm"))]
#[test]fn spawn_egg_farm_record_native_cold_geometry_and_save(){
    use crate::{mobs::Mob,math::Vec3,world::World,breeding::AnimalAge};
    let mut adult=Mob::new(MobKind::Cow,Vec3::new(5.5,150.,5.5),31);assert!(adult.mark_egg_spawned());adult.farm_kept=true;
    let mut baby=Mob::new(MobKind::Sheep,Vec3::new(7.5,150.,5.5),33);baby.breeding=AnimalAge::Juvenile{until:24000};assert!(baby.mark_egg_spawned());baby.farm_kept=true;baby.restore_wool_color(DyeColor::Pink);
    let mut ordinary=Mob::new(MobKind::Pig,Vec3::new(9.5,150.,5.5),35);ordinary.farm_kept=true;
    let rows=snapshot(&[adult,baby,ordinary],0);assert_eq!(rows[0].extra,Some(FarmExtra::SpawnEgg));assert_eq!(rows[1].extra,Some(FarmExtra::SpawnEgg));assert_eq!(rows[2].extra,None);
    let encoded=encode(&rows).unwrap();assert_eq!(decode(&encoded).unwrap(),(rows.clone(),encoded.len()));assert!(decode(&encoded[..6+rows.len()*ROW_BYTES_NEW]).is_err());
    let mut w=World::new(98765);w.set_farm_records(&rows).unwrap();
    let raw=crate::save::game_to_bytes(&w,None,&std::collections::HashMap::new());assert!(!raw.is_empty());
    let cold=crate::save::game_from_bytes(&raw).unwrap();assert_eq!(cold.world.farm_records(),rows);
    let mut live=Vec::new();restore(&mut live,&cold.world.farm_records(),5000);assert_eq!(snapshot(&live,5000),rows);
    assert!(live[0].egg_spawned()&&live[1].egg_spawned()&&!live[2].egg_spawned());assert_eq!(live[0].aabb(),adult.aabb());assert_eq!(live[1].aabb(),baby.aabb());
    if let Some(p)=std::env::var_os("TECHCRAFT_EGG_RECORD_WITNESS"){std::fs::write(p,raw).unwrap();}
    println!("SPAWN_EGG_RECORD_OK actual_save=1 cold_geometry=2 legacy=1 baby_age=24000 wool=1");
}
#[cfg(all(test,not(feature="qa-spawn-egg-farm")))]
#[test]fn spawn_egg_farm_record_old_reader_refuses(){
    let Some(p)=std::env::var_os("TECHCRAFT_EGG_RECORD_WITNESS")else{return};let raw=std::fs::read(p).unwrap();assert!(crate::save::game_from_bytes(&raw).is_err());println!("SPAWN_EGG_RECORD_OLD_REFUSED");
}


// Existing G80 decoder consumes the actual G81 witness with the feature
// disabled; the operation changed age, not the FARM/GCT1 format.
#[cfg(all(test,feature="qa-general80-equine-combined"))]
#[test]fn g81_goat_juvenile_existing_reader_preserves_actual(){
    let Some(path)=std::env::var_os("TECHCRAFT_G81_GOAT_WITNESS")else{return};
    let raw=std::fs::read(path).unwrap();let game=crate::save::game_from_bytes(&raw).unwrap();
    let rows=game.world.farm_records();
    let kids:Vec<_>=rows.iter().filter(|r|r.kind==MobKind::Goat&&r.juvenile_ticks==21600).collect();
    assert_eq!(kids.len(),1);
    let Some(FarmExtra::GoatSource{traits})=kids[0].extra else{panic!("missing exact juvenile GCT1")};
    assert!(traits.baby);assert_eq!(traits.horns,0);assert_eq!(traits.attack_damage(),1.);
    let want=crate::farm_save::encode(&rows).unwrap();assert_eq!(crate::farm_save::decode(&want).unwrap().0,rows);
    let mut live=Vec::new();crate::farm_save::restore(&mut live,&rows,4000);
    assert_eq!(crate::farm_save::snapshot(&live,4000),rows);
    println!("G81_GCT1_EXISTING_READER_OK existing_feature_set=1 actual_native_cold=1 exact_FARM_GCT1=1");
}


#[cfg(all(test,feature="qa-general80-equine-combined"))]
#[test]fn g81_common_juveniles_existing_reader_actual(){
    let Some(path)=std::env::var_os("TECHCRAFT_G81_COMMON_WITNESS")else{return};
    let raw=std::fs::read(path).unwrap();let game=crate::save::game_from_bytes(&raw).unwrap();
    let rows=game.world.farm_records();
    for kind in [MobKind::Pig,MobKind::Sheep,MobKind::Chicken,MobKind::Cow]{
        let kids:Vec<_>=rows.iter().filter(|r|r.kind==kind&&r.juvenile_ticks==19440&&r.extra==Some(FarmExtra::SpawnEgg)).collect();
        assert_eq!(kids.len(),1);
    }
    let want=crate::farm_save::encode(&rows).unwrap();assert_eq!(crate::farm_save::decode(&want).unwrap().0,rows);
    let mut live=Vec::new();crate::farm_save::restore(&mut live,&rows,8000);assert_eq!(crate::farm_save::snapshot(&live,8000),rows);
    println!("G81_COMMON_EXISTING_READER_OK exact_FARM_origin=4 actual_cold=4 same_schema=1");
}
