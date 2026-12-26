//! Núcleo de progressão Java 1.21.1 (não é a tela de avanços).
//! Dados vêm da instalação local, critérios são convertidos na abertura.
//! Referência: Yarn AdvancementRequirements, AdvancementProgress e
//! InventoryChangedCriterion.Conditions para 1.21.1, inclusive leitura
//! temporária do comportamento do client oficial (SHA-1 30c73b1c5da787909b2f73340419fdf13b9def88).
//! Predicados não
//! implementados não podem conceder avanços. Nenhuma recompensa é aplicada
//! ao jogo antes da integração do App/save.
use crate::{dimension::Dimension,item::{ItemId,ItemStack},vanilla_data::{Json,TagBake,parse_json}};
use std::collections::{BTreeMap,BTreeSet};
const MAX_RULES:usize=1024;
const MAX_CRITERIA:usize=64;
const MAX_ARCHIVE:usize=512*1024;

fn key(raw:&str)->Option<String>{
    let s=raw.strip_prefix("minecraft:").unwrap_or(raw);
    (!s.is_empty()&&s.len()<=128&&s.split('/').all(|p|!p.is_empty()&&p.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'||b==b'-'))).then(||format!("minecraft:{s}"))
}
fn name(s:&str)->bool{!s.is_empty()&&s.len()<=160&&!s.chars().any(char::is_control)}
fn fields(j:&Json,allowed:&[&str])->bool{
    j.as_obj().is_some_and(|rows|rows.iter().all(|(k,_)|allowed.contains(&k.as_str()))&&rows.iter().map(|(k,_)|k).collect::<BTreeSet<_>>().len()==rows.len())
}
fn dim(j:&Json)->Option<Dimension>{match j.as_str()?{"minecraft:overworld"=>Some(Dimension::Overworld),"minecraft:the_nether"=>Some(Dimension::Infernal),"minecraft:the_end"=>Some(Dimension::Final),_=>None}}
/// 36 slots principais, quatro peças e mão secundária; não inclui cursor,
/// grade de fabricação ou recipientes. O máximo usa o registro do item.
pub const PLAYER_INVENTORY_SLOTS:usize=crate::item::INVENTORY_SLOTS+5;
#[derive(Clone,Debug)]
pub struct InventorySnapshot {
    pub slots:[Option<ItemStack>;PLAYER_INVENTORY_SLOTS],
    full:usize, occupied:usize,
}
impl InventorySnapshot {
    pub fn new(slots:[Option<ItemStack>;PLAYER_INVENTORY_SLOTS],reg:&crate::item::ItemRegistry)->Self{
        let occupied=slots.iter().flatten().filter(|s|s.count>0).count();
        let full=slots.iter().flatten().filter(|s|s.count>0&&s.count>=reg.max_stack(s.item)).count();
        Self{slots,full,occupied}
    }
    pub fn player_slots(player:&crate::survival::SurvivalState)->[Option<ItemStack>;PLAYER_INVENTORY_SLOTS]{
        let mut slots=[None;PLAYER_INVENTORY_SLOTS];
        slots[..crate::item::INVENTORY_SLOTS].copy_from_slice(&player.inventory.slots);
        slots[crate::item::INVENTORY_SLOTS..PLAYER_INVENTORY_SLOTS-1].copy_from_slice(&player.armor);
        slots[PLAYER_INVENTORY_SLOTS-1]=player.offhand();slots
    }
}
#[derive(Clone,Copy,Debug)]
struct CountRange{i:i32,j:i32}
impl CountRange{
    fn any()->Self{Self{i:i32::MIN,j:i32::MAX}}
    fn parse(raw:Option<&Json>)->Option<Self>{
        let integer=|v:&Json|v.as_f64().filter(|n|n.fract()==0.&&(*n>=i32::MIN as f64)&&(*n<=i32::MAX as f64)).map(|n|n as i32);
        let Some(raw)=raw else{return Some(Self::any());};
        if fields(raw,&["min","max"]){
            let i=match raw.get("min"){Some(x)=>integer(x)?,None=>i32::MIN};
            let j=match raw.get("max"){Some(x)=>integer(x)?,None=>i32::MAX};
            (i<=j).then_some(Self{i,j})
        }else{let n=integer(raw)?;Some(Self{i:n,j:n})}
    }
    fn matches(self,n:usize)->bool{(self.i..=self.j).contains(&(n as i32))}
}
#[derive(Clone,Debug)]
struct InventoryRule{
    items:Vec<crate::vanilla_data::recipe_discovery::Predicate>,
    full:CountRange,empty:CountRange,occupied:CountRange,
}
impl InventoryRule{
    fn parse(c:&Json,tags:&TagBake,resolve:&impl Fn(&str)->Option<ItemId>)->Option<Self>{
        let items=match c.get("items"){
            None=>Vec::new(),
            Some(v)=>{let arr=v.as_arr()?;if arr.len()>64{return None;}
                arr.iter().map(|p|crate::vanilla_data::recipe_discovery::predicate(p,tags,resolve)).collect::<Option<Vec<_>>>()?}
        };
        let slots=c.get("slots");
        if slots.is_some_and(|s|!fields(s,&["full","empty","occupied"])){return None;}
        Some(Self{items,full:CountRange::parse(slots.and_then(|s|s.get("full")))?,
            occupied:CountRange::parse(slots.and_then(|s|s.get("occupied")))?,
            empty:CountRange::parse(slots.and_then(|s|s.get("empty")))?})
    }
    fn matches(&self,changed:Option<&ItemStack>,inventory:&InventorySnapshot)->bool{
        if !self.full.matches(inventory.full)||!self.occupied.matches(inventory.occupied)
            ||!self.empty.matches(PLAYER_INVENTORY_SLOTS-inventory.occupied){return false;}
        // Java usa a pilha alterada quando há um predicado; quando há
        // vários, cada slot pode satisfazer mais de um predicado. Não é
        // uma atribuição de pilhas distintas.
        match self.items.as_slice(){
            []=>true,
            [one]=>changed.is_some_and(|s|s.count>0&&one.matches_stack(s)),
            many=>many.iter().all(|p|inventory.slots.iter().flatten().any(|s|s.count>0&&p.matches_stack(s))),
        }
    }
}
#[derive(Clone,Debug)]
enum Criterion{
    Tick,
    Inventory(InventoryRule),
    Dimension(Option<Dimension>,Option<Dimension>),
    Recipe(String),
    Consume(Option<crate::vanilla_data::recipe_discovery::Predicate>),
    Slept,
    Crafted(String),
    Enchanted(Option<crate::vanilla_data::recipe_discovery::Predicate>,CountRange),
    Fishing(crate::vanilla_data::recipe_discovery::Predicate),
    StrongholdLocation,
    KilledEntity{entity:Option<String>,dimension:Option<Dimension>},
    BredAnimal(Option<String>),
    TamedAnimal,
    BrewedPotion,
    FilledBucket(crate::item::ItemId),
    ShieldProjectileBlocked,
    Unsupported,
}
#[derive(Clone,Debug)]
pub enum Event<'a>{ Tick, InventoryChanged{changed:Option<&'a ItemStack>,inventory:&'a InventorySnapshot}, ChangedDimension{from:Dimension,to:Dimension}, RecipeUnlocked(&'a str), Consumed(&'a ItemStack), Slept, RecipeCrafted(&'a str), Enchanted{item:&'a ItemStack,levels:u32}, FishingCaught(&'a ItemStack), EnteredStronghold, PlayerKilledEntity{entity:&'a str,dimension:Dimension}, BredAnimal{child:&'a str}, TamedAnimal, BrewedPotion, FilledBucket(crate::item::ItemId), ShieldProjectileBlocked }
impl Event<'_>{fn index(&self)->usize{match self{Self::Tick=>0,Self::InventoryChanged{..}=>1,Self::ChangedDimension{..}=>2,Self::RecipeUnlocked(_)=>3,Self::Consumed(_)=>4,Self::Slept=>5,Self::RecipeCrafted(_)=>6,Self::Enchanted{..}=>7,Self::FishingCaught(_)=>8,Self::EnteredStronghold=>9,Self::PlayerKilledEntity{..}=>10,Self::BredAnimal{..}=>11,Self::TamedAnimal=>12,Self::BrewedPotion=>13,Self::FilledBucket(_)=>14,Self::ShieldProjectileBlocked=>15}}}
impl Criterion{
    fn index(&self)->Option<usize>{match self{Self::Tick=>Some(0),Self::Inventory(_)=>Some(1),Self::Dimension(..)=>Some(2),Self::Recipe(_)=>Some(3),Self::Consume(_)=>Some(4),Self::Slept=>Some(5),Self::Crafted(_)=>Some(6),Self::Enchanted(..)=>Some(7),Self::Fishing(_)=>Some(8),Self::StrongholdLocation=>Some(9),Self::KilledEntity{..}=>Some(10),Self::BredAnimal(_)=>Some(11),Self::TamedAnimal=>Some(12),Self::BrewedPotion=>Some(13),Self::FilledBucket(_)=>Some(14),Self::ShieldProjectileBlocked=>Some(15),Self::Unsupported=>None}}
    fn matches(&self,event:&Event<'_>)->bool{match (self,event){
        (Self::Tick,Event::Tick)=>true,
        (Self::Inventory(p),Event::InventoryChanged{changed,inventory})=>p.matches(*changed,inventory),
        (Self::Dimension(a,b),Event::ChangedDimension{from,to})=>from!=to&&a.is_none_or(|d|d==*from)&&b.is_none_or(|d|d==*to),
        (Self::Recipe(id),Event::RecipeUnlocked(r))=>id.as_str()==*r,
        (Self::Consume(p),Event::Consumed(s))=>s.count>0&&p.as_ref().is_none_or(|p|p.matches_stack(s)),
        (Self::Slept,Event::Slept)=>true,
        (Self::Crafted(id),Event::RecipeCrafted(r))=>id.as_str()==*r,
        (Self::Enchanted(p,levels),Event::Enchanted{item,levels:spent})=>
            (1..=3).contains(spent)&&item.count==1&&!item.enchants.is_empty()
            &&levels.matches(*spent as usize)&&p.as_ref().is_none_or(|p|p.matches_stack(item)),
        (Self::Fishing(p),Event::FishingCaught(s))=>s.count>0&&p.matches_stack(s),
        (Self::StrongholdLocation,Event::EnteredStronghold)=>true,
        (Self::KilledEntity{entity,dimension},Event::PlayerKilledEntity{entity:actual,dimension:at})=>
            entity.as_deref().is_none_or(|e|e==*actual)&&dimension.is_none_or(|d|d==*at),
        (Self::BredAnimal(rule),Event::BredAnimal{child})=>rule.as_deref().is_none_or(|e|e==*child),
        (Self::TamedAnimal,Event::TamedAnimal)=>true,
        (Self::BrewedPotion,Event::BrewedPotion)=>true,
        (Self::FilledBucket(wanted),Event::FilledBucket(actual))=>wanted==actual,
        (Self::ShieldProjectileBlocked,Event::ShieldProjectileBlocked)=>true,
        _=>false
    }}
}
/// 1.21.1 story/follow_ender_eye usa player/entity_properties → location
/// → structures. Este recorte só aceita stronghold, não predicados de
/// jogador, clima, bioma ou estruturas ainda não representadas.
fn stronghold_location(c:&Json)->Option<Criterion>{
    if !fields(c,&["player"]){return None;}
    let [p]=c.get("player")?.as_arr()? else{return None;};
    if !fields(p,&["condition","entity","predicate"])
        ||p.get("condition")?.as_str()? != "minecraft:entity_properties"
        ||p.get("entity")?.as_str()? != "this"{return None;}
    let predicate=p.get("predicate")?;
    if !fields(predicate,&["location"]){return None;}
    let location=predicate.get("location")?;
    if !fields(location,&["structures"]){return None;}
    (location.get("structures")?.as_str()?=="minecraft:stronghold").then_some(Criterion::StrongholdLocation)
}
/// Mapeamento somente das entidades realmente representadas nesta versão.
pub fn mob_entity_key(kind:crate::mobs::MobKind)->&'static str{
    use crate::mobs::MobKind::*;
    match kind{
        #[cfg(feature="qa-parrot-body")] Parrot=>"minecraft:parrot",
        #[cfg(feature="qa-ocelot-body")] Ocelot=>"minecraft:ocelot",
        #[cfg(feature="qa-bat-native")] Bat=>"minecraft:bat",
        #[cfg(feature="qa-endermite-native")] Endermite=>"minecraft:endermite",
        Pig=>"minecraft:pig",Sheep=>"minecraft:sheep",Zombie=>"minecraft:zombie",
        PigZombie=>"minecraft:zombified_piglin",Villager=>"minecraft:villager",Golem=>"minecraft:iron_golem",
        Enderman=>"minecraft:enderman",Blaze=>"minecraft:blaze",Spider=>"minecraft:spider",
        Rabbit=>"minecraft:rabbit",Ghast=>"minecraft:ghast",WitherSkeleton=>"minecraft:wither_skeleton",
        Skeleton=>"minecraft:skeleton",Creeper=>"minecraft:creeper",Cow=>"minecraft:cow",
        Chicken=>"minecraft:chicken",Squid=>"minecraft:squid",GlowSquid=>"minecraft:glow_squid",
        MooshroomRed|MooshroomBrown=>"minecraft:mooshroom",Wolf=>"minecraft:wolf",Armadillo=>"minecraft:armadillo",Witch=>"minecraft:witch",Slime=>"minecraft:slime",MagmaCube=>"minecraft:magma_cube",Husk=>"minecraft:husk",CaveSpider=>"minecraft:cave_spider",Stray=>"minecraft:stray",Piglin=>"minecraft:piglin",PiglinBrute=>"minecraft:piglin_brute",Guardian=>"minecraft:guardian",ElderGuardian=>"minecraft:elder_guardian",Pillager=>"minecraft:pillager",Cat=>"minecraft:cat",Evoker=>"minecraft:evoker",Vindicator=>"minecraft:vindicator",Vex=>"minecraft:vex",Drowned=>"minecraft:drowned",ZombieVillager=>"minecraft:zombie_villager",Camel=>"minecraft:camel",Sniffer=>"minecraft:sniffer",Bogged=>"minecraft:bogged",Creaking=>"minecraft:creaking",Allay=>"minecraft:allay",Axolotl=>"minecraft:axolotl",Goat=>"minecraft:goat",Turtle=>"minecraft:turtle",Dolphin=>"minecraft:dolphin",Fox=>"minecraft:fox",PolarBear=>"minecraft:polar_bear",Panda=>"minecraft:panda",Hoglin=>"minecraft:hoglin",Zoglin=>"minecraft:zoglin",Strider=>"minecraft:strider",Ravager=>"minecraft:ravager",
    }
}
fn known_entity(entity:&str)->bool{
    use crate::mobs::MobKind::*;
    [Pig,Sheep,Zombie,PigZombie,Villager,Golem,Enderman,Blaze,Spider,Rabbit,Ghast,
        WitherSkeleton,Skeleton,Creeper,Cow,Chicken,Squid,GlowSquid,MooshroomRed,MooshroomBrown,Wolf,Witch,Slime,MagmaCube,Husk,CaveSpider,Stray,Piglin,PiglinBrute,Guardian,ElderGuardian,Pillager,Cat,Evoker,Vindicator,Vex,Drowned,ZombieVillager,Camel,Sniffer,Bogged,Creaking,Allay,Axolotl,Goat,Turtle,Dolphin,Fox,PolarBear,Panda,Hoglin,Zoglin,Strider,Ravager].into_iter().any(|k|mob_entity_key(k)==entity)
        ||matches!(entity,"minecraft:ender_dragon"|"minecraft:wither"|"minecraft:shulker")
}
/// OnKilledCriterion 1.21.1: somente identidade e dimensão da vítima
/// sem condições adicionais. Distância, equipamento, tags, killing_blow,
/// predicados do jogador e entidades não representadas ficam pendentes.
fn killed_entity(c:&Json)->Option<Criterion>{
    if !fields(c,&["entity"]){return None;}
    let Some(raw)=c.get("entity")else{return Some(Criterion::KilledEntity{entity:None,dimension:None});};
    let [p]=raw.as_arr()? else{return None;};
    if !fields(p,&["condition","entity","predicate"])||p.get("condition")?.as_str()? != "minecraft:entity_properties"
        ||p.get("entity")?.as_str()? != "this"{return None;}
    let predicate=p.get("predicate")?;
    if !fields(predicate,&["type","location"]){return None;}
    let entity=key(predicate.get("type")?.as_str()?)?;
    if !known_entity(&entity){return None;}
    let dimension=match predicate.get("location"){
        None=>None,Some(loc)=>{if !fields(loc,&["dimension"]){return None;}Some(dim(loc.get("dimension")?)?)}
    };
    Some(Criterion::KilledEntity{entity:Some(entity),dimension})
}
/// Java 1.21.1: only the simple player-fed birth and represented child species.
fn bred_animal(c:&Json)->Option<Criterion>{
    if !fields(c,&["child"]){return None;}
    let Some(raw)=c.get("child")else{return Some(Criterion::BredAnimal(None));};
    let [p]=raw.as_arr()? else{return None;};
    if !fields(p,&["condition","entity","predicate"])||p.get("condition")?.as_str()? != "minecraft:entity_properties"
        ||p.get("entity")?.as_str()? != "this"{return None;}
    let predicate=p.get("predicate")?;
    if !fields(predicate,&["type"]){return None;}
    let species=key(predicate.get("type")?.as_str()?)?;
    matches!(species.as_str(),"minecraft:pig"|"minecraft:sheep"|"minecraft:rabbit"|"minecraft:cow"|"minecraft:chicken"|"minecraft:mooshroom"|"minecraft:bee")
        .then_some(Criterion::BredAnimal(Some(species)))
}
/// Exact Java 1.21.1 story/deflect_arrow damage predicate. Reject
/// unrelated damage conditions, tags, and missing/false blocked status.
fn shield_projectile_rule(c:&Json)->Option<Criterion>{
    if !fields(c,&["damage"]){return None;}
    let d=c.get("damage")?;
    if !fields(d,&["type","blocked"])||d.get("blocked")?.as_bool()!=Some(true){return None;}
    let t=d.get("type")?;
    if !fields(t,&["tags"]){return None;}
    let [tag]=t.get("tags")?.as_arr()? else{return None;};
    if !fields(tag,&["id","expected"])||tag.get("expected")?.as_bool()!=Some(true){return None;}
    (tag.get("id")?.as_str()?=="minecraft:is_projectile").then_some(Criterion::ShieldProjectileBlocked)
}
fn criterion(j:&Json,tags:&TagBake,resolve:&impl Fn(&str)->Option<ItemId>)->Option<Criterion>{
    if !fields(j,&["trigger","conditions"]){return None;}
    let empty=Json::Obj(Vec::new());
    let c=j.get("conditions").unwrap_or(&empty);
    match j.get("trigger")?.as_str()?{
        "minecraft:tick" if fields(c,&[])=>Some(Criterion::Tick),
        "minecraft:inventory_changed" if fields(c,&["items","slots"])=>{
            Some(Criterion::Inventory(InventoryRule::parse(c,tags,resolve)?))
        }
        "minecraft:changed_dimension" if fields(c,&["from","to"])=>{
            let from=match c.get("from"){Some(d)=>Some(dim(d)?),None=>None};
            let to=match c.get("to"){Some(d)=>Some(dim(d)?),None=>None};
            Some(Criterion::Dimension(from,to))
        }
        "minecraft:recipe_unlocked" if fields(c,&["recipe"])=>Some(Criterion::Recipe(key(c.get("recipe")?.as_str()?)?)),
        "minecraft:consume_item" if fields(c,&["item"])=>{
            let item=match c.get("item"){Some(v)=>Some(crate::vanilla_data::recipe_discovery::predicate(v,tags,resolve)?),None=>None};
            Some(Criterion::Consume(item))
        }
        "minecraft:slept_in_bed" if fields(c,&[])=>Some(Criterion::Slept),
        // Ingredientes/componentes exigem a pilha transacional de cada
        // célula; neste recorte só a chave local única está comprovada.
        "minecraft:recipe_crafted" if fields(c,&["recipe_id"])=>Some(Criterion::Crafted(key(c.get("recipe_id")?.as_str()?)?)),
        // O servidor Java 1.21.1 emite a pilha já encantada (livro
        // convertido) e o custo do botão 1/2/3, não o nível exibido.
        "minecraft:enchanted_item" if fields(c,&["item","levels"])=>{
            let item=match c.get("item"){Some(v)=>Some(crate::vanilla_data::recipe_discovery::predicate(v,tags,resolve)?),None=>None};
            Some(Criterion::Enchanted(item,CountRange::parse(c.get("levels"))?))
        }
        // Os quatro critérios de pesca 1.21.1 usam só a pilha de loot.
        // Entidade fisgada/vara requer evento distinto ainda não integrado.
        "minecraft:fishing_rod_hooked" if fields(c,&["item"])=>Some(Criterion::Fishing(
            crate::vanilla_data::recipe_discovery::predicate(c.get("item")?,tags,resolve)?)),
        "minecraft:location"=>stronghold_location(c),
        "minecraft:player_killed_entity"=>killed_entity(c),
        "minecraft:bred_animals"=>bred_animal(c),
        "minecraft:tame_animal" if fields(c,&[])=>Some(Criterion::TamedAnimal),
        "minecraft:brewed_potion" if fields(c,&[])=>Some(Criterion::BrewedPotion),
        "minecraft:entity_hurt_player"=>shield_projectile_rule(c),
        // Java 1.21.1 tactical_fishing has four individual criteria.
        // Match the actual captured bucket; other species remain unsupported.
        "minecraft:filled_bucket" if fields(c,&["item"])=>{
            let item=c.get("item")?;
            if !fields(item,&["items"]){return None;}
            let bucket=match item.get("items")?.as_str()?{
                "minecraft:cod_bucket"=>crate::item::ITEM_COD_BUCKET,
                "minecraft:salmon_bucket"=>crate::item::ITEM_SALMON_BUCKET,
                "minecraft:pufferfish_bucket"=>crate::item::ITEM_PUFFERFISH_BUCKET,
                "minecraft:tropical_fish_bucket"=>crate::item::ITEM_TROPICAL_FISH_BUCKET,
                _=>return None,
            };
            Some(Criterion::FilledBucket(bucket))
        },
        _=>None
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Frame {Task,Goal,Challenge}

#[derive(Clone,Debug)]
pub struct Advancement{
    pub id:String,
    pub parent:Option<String>,
    pub title_key:Option<String>,
    pub description_key:Option<String>,
    pub has_display:bool,
    pub hidden:bool,
    /// Chave válida do recurso original, nunca bytes incorporados.
    pub background:Option<String>,
    pub toast:bool,
    pub frame:Frame,
    pub icon:Option<ItemId>,
    /// Identidade visual local mesmo de item ainda não implementado no jogo.
    pub icon_key:Option<String>,
    // Somente XP simples é convertida; o App não aplica nesta etapa.
    pub experience:Option<u32>,
    pub unsupported_rewards:bool,
    criteria:Vec<(String,Criterion)>,
    requirements:Vec<Vec<usize>>,
}
impl Advancement{
    pub fn from_local(id:&str,bytes:&[u8],tags:&TagBake,resolve:impl Fn(&str)->Option<ItemId>)->Option<Self>{
        if bytes.len()>256*1024{return None;}
        let id=key(id)?;
        if id.starts_with("minecraft:recipes/"){return None;}
        let j=parse_json(bytes).ok()?;
        let raw=j.get("criteria")?.as_obj()?;
        if raw.is_empty()||raw.len()>MAX_CRITERIA||raw.iter().any(|(n,_)|!name(n))
            ||raw.iter().map(|(n,_)|n).collect::<BTreeSet<_>>().len()!=raw.len(){return None;}
        let criteria:Vec<_>=raw.iter().map(|(n,c)|(n.clone(),criterion(c,tags,&resolve).unwrap_or(Criterion::Unsupported))).collect();
        let requirements=if let Some(rows)=j.get("requirements"){
            let rows=rows.as_arr()?;
            if rows.is_empty()||rows.len()>MAX_CRITERIA{return None;}
            rows.iter().map(|r|{
                let row=r.as_arr()?;if row.is_empty()||row.len()>MAX_CRITERIA{return None;}
                let ids=row.iter().map(|s|criteria.iter().position(|(n,_)|s.as_str()==Some(n))).collect::<Option<Vec<_>>>()?;
                if ids.iter().collect::<BTreeSet<_>>().len()!=ids.len(){return None;}
                Some(ids)
            }).collect::<Option<Vec<_>>>()?
        }else{(0..criteria.len()).map(|i|vec![i]).collect()};
        if requirements.iter().flatten().copied().collect::<BTreeSet<_>>().len()!=criteria.len(){return None;}
        let parent=match j.get("parent"){Some(p)=>Some(key(p.as_str()?)?),None=>None};
        if parent.as_ref()==Some(&id){return None;}
        let display=j.get("display");
        if display.is_some_and(|d|d.as_obj().is_none()){return None;}
        let has_display=display.is_some();
        let hidden=match display.and_then(|d|d.get("hidden")){
            Some(v)=>v.as_bool()?,None=>false,
        };
        let background=display.and_then(|d|d.get("background")).and_then(Json::as_str)
            .and_then(|raw|{
                let path=raw.strip_prefix("minecraft:").unwrap_or(raw);
                (path.len()<=200&&path.starts_with("textures/")&&path.ends_with(".png")
                    &&path.split('/').all(|p|!p.is_empty()&&p!="."&&p!=".."
                        &&p.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||matches!(c,b'_'|b'-'|b'.'))))
                    .then(||format!("minecraft:{path}"))
            });
        let text=|k:&str|display.and_then(|d|d.get(k)).and_then(|v|v.get("translate")).and_then(Json::as_str).filter(|s|name(s)).map(str::to_owned);
        let toast=display.is_some_and(|d|d.get("show_toast").and_then(Json::as_bool).unwrap_or(true));
        let frame=match display.and_then(|d|d.get("frame")).and_then(Json::as_str){
            Some("goal")=>Frame::Goal,Some("challenge")=>Frame::Challenge,
            Some("task")|None=>Frame::Task,Some(_)=>return None,
        };
        let icon_key=display.and_then(|d|d.get("icon")).filter(|i|fields(i,&["id","count"]))
            .and_then(|i|i.get("id")).and_then(Json::as_str).and_then(key);
        let icon=icon_key.as_deref().and_then(&resolve);

        let exp=j.get("rewards").and_then(|r|r.get("experience"));
        let experience=exp.and_then(Json::as_f64).filter(|n|n.fract()==0.&&(0. ..=u32::MAX as f64).contains(n)).map(|n|n as u32);
        let unsupported_rewards=j.get("rewards").is_some_and(|r|!fields(r,&["experience"]))||(exp.is_some()&&experience.is_none());
        Some(Self{id,parent,title_key:text("title"),description_key:text("description"),has_display,hidden,background,toast,frame,icon,icon_key,experience,unsupported_rewards,criteria,requirements})
    }
    fn done(&self,keys:Option<&BTreeSet<String>>)->bool{
        keys.is_some_and(|keys|self.requirements.iter().all(|row|row.iter().any(|&i|keys.contains(&self.criteria[i].0))))
    }
    pub fn supported_criteria(&self)->usize{self.criteria.iter().filter(|(_,c)|c.index().is_some()).count()}
}
#[derive(Debug,Default)]
pub struct Catalog{
    pub entries:Vec<Advancement>,
    indices:[Vec<(usize,usize)>;16],
}
impl Catalog{
    pub fn new(mut entries:Vec<Advancement>)->Option<Self>{
        if entries.len()>MAX_RULES{return None;}
        entries.sort_by(|a,b|a.id.cmp(&b.id));
        if entries.windows(2).any(|w|w[0].id==w[1].id){return None;}
        // Parent é apresentação, não condição de obtenção. Rejeitar ciclos
        // antes que a futura tela possa seguir uma cadeia infinita.
        let index:BTreeMap<_,_>=entries.iter().map(|a|(&a.id,a)).collect();
        for a in &entries{
            let mut seen=BTreeSet::new();let mut next=a.parent.as_ref();
            while let Some(p)=next{if !seen.insert(p)||p==&a.id{return None;}next=index.get(p).and_then(|a|a.parent.as_ref());}
        }
        let mut indices:[Vec<(usize,usize)>;16]=Default::default();
        for (i,a) in entries.iter().enumerate(){for (j,(_,c)) in a.criteria.iter().enumerate(){if let Some(kind)=c.index(){indices[kind].push((i,j));}}}
        Some(Self{entries,indices})
    }
}
#[derive(Debug,Default,Clone,PartialEq,Eq)]
pub struct Progress{
    pub obtained:BTreeMap<String,BTreeSet<String>>,
}
impl Progress{
    /// Evento explícito; não varre todas as regras por frame. Retorna cada
    /// avanço que acabou de completar requisitos uma única vez. O chamador
    /// futuro deve aplicar recompensa como parte da mesma transação de save.
    pub fn observe<'a>(&mut self,catalog:&'a Catalog,event:Event<'_>)->Vec<&'a Advancement>{
        self.observe_inner(catalog,event,false)
    }
    /// Primeira integração: XP simples apenas, aplicado na mesma
    /// mutação do jogador (outros tipos de recompensa não são simulados).
    pub fn observe_xp<'a>(&mut self,catalog:&'a Catalog,event:Event<'_>,xp:&mut crate::experience::Experience)->Vec<&'a Advancement>{
        let completed=self.observe_inner(catalog,event,true);
        for a in &completed{if let Some(amount)=a.experience{xp.add(amount);}}
        completed
    }
    fn observe_inner<'a>(&mut self,catalog:&'a Catalog,event:Event<'_>,xp_only:bool)->Vec<&'a Advancement>{
        let mut completed=Vec::new();
        let mut archive_size=None;
        for &(i,j) in &catalog.indices[event.index()]{
            let a=&catalog.entries[i];let (n,c)=&a.criteria[j];
            if xp_only&&a.unsupported_rewards{continue;}
            if a.done(self.obtained.get(&a.id))||!c.matches(&event){continue;}
            if !self.obtained.contains_key(&a.id)&&self.obtained.len()>=MAX_RULES{continue;}
            if self.obtained.get(&a.id).is_some_and(|keys|keys.len()>=MAX_CRITERIA||keys.contains(n)){continue;}
            // Custo do arquivo só quando realmente concede um critério;
            // o caso comum sem mudança não percorre o progresso.
            let bytes=archive_size.get_or_insert_with(||self.encode().map_or(MAX_ARCHIVE,|b|b.len()));
            let impact=n.len()+1+if self.obtained.contains_key(&a.id){0}else{a.id.len()+2};
            if *bytes+impact>MAX_ARCHIVE{continue;}
            let keys=self.obtained.entry(a.id.clone()).or_default();
            keys.insert(n.clone());*bytes+=impact;
            if a.done(Some(keys)){completed.push(a);}
        }
        completed
    }
    pub fn completed(&self,a:&Advancement)->bool{a.done(self.obtained.get(&a.id))}
    /// Requisitos OR dentro da linha, AND entre linhas: a barra não
    /// conta critérios alternativos duas vezes.
    pub fn requirement_progress(&self,a:&Advancement)->(usize,usize){
        let done=self.obtained.get(&a.id).map_or(0,|keys|
            a.requirements.iter().filter(|row|row.iter().any(|&i|keys.contains(&a.criteria[i].0))).count());
        (done,a.requirements.len())
    }
    // Archive de chaves independente do índice/ordem do catálogo. Ainda não
    // anexado ao DVXL: nenhuma versão global foi alterada.
    pub fn encode(&self)->Option<Vec<u8>>{
        if self.obtained.len()>MAX_RULES{return None;}
        let mut out=(self.obtained.len()as u16).to_le_bytes().to_vec();
        fn write(out:&mut Vec<u8>,s:&str){out.push(s.len()as u8);out.extend(s.as_bytes());}
        for(id,keys)in &self.obtained{
            if key(id).as_deref()!=Some(id)||keys.is_empty()||keys.len()>MAX_CRITERIA||keys.iter().any(|s|!name(s)){return None;}
            write(&mut out,id);out.push(keys.len()as u8);
            for k in keys{write(&mut out,k);}
            if out.len()>MAX_ARCHIVE{return None;}
        }
        Some(out)
    }
    pub fn decode(mut data:&[u8])->Option<Self>{
        if data.len()>MAX_ARCHIVE{return None;}
        fn take<'a>(d:&mut &'a[u8],n:usize)->Option<&'a[u8]>{let(a,b)=d.split_at_checked(n)?;*d=b;Some(a)}
        fn read(d:&mut &[u8])->Option<String>{let n=take(d,1)?[0]as usize;let s=std::str::from_utf8(take(d,n)?).ok()?;name(s).then(||s.to_owned())}
        let n=u16::from_le_bytes(take(&mut data,2)?.try_into().ok()?)as usize;
        if n>MAX_RULES{return None;}
        let mut obtained=BTreeMap::new();
        for _ in 0..n{
            let id=read(&mut data)?;
            if key(&id).as_deref()!=Some(&id){return None;}
            let count=take(&mut data,1)?[0]as usize;if count==0||count>MAX_CRITERIA{return None;}
            let mut keys=BTreeSet::new();
            for _ in 0..count{if !keys.insert(read(&mut data)?){return None;}}
            if obtained.insert(id,keys).is_some(){return None;}
        }
        data.is_empty().then_some(Self{obtained})
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::item::{ItemRegistry,ITEM_DIAMOND,ITEM_STICK};
    const MIXED:&[u8]=br#"{
      "parent":"minecraft:story/root",
      "display":{"title":{"translate":"advancements.qa.mixed.title"},"description":{"translate":"advancements.qa.mixed.description"},"show_toast":true,"frame":"challenge","icon":{"id":"minecraft:diamond"}},
      "criteria":{
        "found":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:diamond","count":{"min":2}}]}},
        "entered":{"trigger":"minecraft:changed_dimension","conditions":{"from":"minecraft:overworld","to":"minecraft:the_nether"}},
        "recipe":{"trigger":"minecraft:recipe_unlocked","conditions":{"recipe":"minecraft:stick"}},
        "unsupported":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:stick","components":{"minecraft:custom_name":"QA"}}]}}
      },
      "requirements":[["found"],["entered","recipe"],["unsupported","recipe"]],
      "rewards":{"experience":7}
    }"#;
    fn resolve(id:&str)->Option<ItemId>{match id{"minecraft:diamond"=>Some(ITEM_DIAMOND),"minecraft:stick"=>Some(ITEM_STICK),_=>None}}
    #[test]
    fn criteria_and_or_changed_event_archive_no_duplicate(){
        let tags=TagBake::default();let reg=ItemRegistry::new();
        let a=Advancement::from_local("story/qa",MIXED,&tags,resolve).unwrap();
        assert_eq!(a.supported_criteria(),3);
        assert_eq!(a.experience,Some(7));assert!(!a.unsupported_rewards);assert!(a.toast);assert_eq!(a.frame,Frame::Challenge);assert_eq!(a.icon,Some(ITEM_DIAMOND));
        assert_eq!(a.title_key.as_deref(),Some("advancements.qa.mixed.title"));
        let tick=Advancement::from_local("story/root",br#"{"criteria":{"start":{"trigger":"minecraft:tick"}}}"#,&tags,resolve).unwrap();
        let unsupported=Advancement::from_local("story/unsupported",br#"{"criteria":{"blocked":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:diamond","components":{"minecraft:custom_name":"x"}}]}}}}"#,&tags,resolve).unwrap();
        let catalog=Catalog::new(vec![a,tick,unsupported]).unwrap();let mut p=Progress::default();
        assert_eq!(p.observe(&catalog,Event::Tick)[0].id,"minecraft:story/root");
        assert!(p.observe(&catalog,Event::Tick).is_empty());
        let one=ItemStack::new(&reg,ITEM_DIAMOND,1);let two=ItemStack::new(&reg,ITEM_DIAMOND,2);
        let mut slots=[None;PLAYER_INVENTORY_SLOTS];slots[0]=Some(one);let snap=InventorySnapshot::new(slots,&reg);
        assert!(p.observe(&catalog,Event::InventoryChanged{changed:Some(&one),inventory:&snap}).is_empty());
        assert!(p.observe(&catalog,Event::ChangedDimension{from:Dimension::Infernal,to:Dimension::Overworld}).is_empty());
        assert!(p.observe(&catalog,Event::InventoryChanged{changed:Some(&two),inventory:&snap}).is_empty());
        assert!(p.observe(&catalog,Event::ChangedDimension{from:Dimension::Overworld,to:Dimension::Infernal}).is_empty());
        let saved=p.encode().unwrap();
        let mut reopened=Progress::decode(&saved).unwrap();assert_eq!(reopened,p);
        assert_eq!(reopened.observe(&catalog,Event::RecipeUnlocked("minecraft:stick"))[0].id,"minecraft:story/qa");
        assert!(reopened.observe(&catalog,Event::RecipeUnlocked("minecraft:stick")).is_empty());
        let again=Progress::decode(&reopened.encode().unwrap()).unwrap();
        assert_eq!(again,reopened);
        assert!(!again.completed(catalog.entries.iter().find(|a|a.id.ends_with("/unsupported")).unwrap()));
        let mut invalid=saved;invalid.push(0);assert!(Progress::decode(&invalid).is_none());
        println!("ADVANCEMENT_EVENT_OK rules=3 supported=4 complete=2 restored=2 duplicate=0 unsupported=1");
    }
    #[test]
    fn inventory_changed_slots_multiple_and_single_changed_stack(){
        let tags=TagBake::default();let reg=ItemRegistry::new();
        let bake=|id,d:&[u8]|Advancement::from_local(id,d,&tags,resolve).unwrap();
        let single=bake("story/single",br#"{"criteria":{"a":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"minecraft:diamond"}]}}}}"#);
        let multiple=bake("story/multi",br#"{"criteria":{"a":{"trigger":"minecraft:inventory_changed","conditions":{"slots":{"occupied":2,"empty":39,"full":1},"items":[{"items":"minecraft:diamond"},{"items":["minecraft:diamond","minecraft:stick"],"count":{"min":2}},{"items":"minecraft:stick"}]}}}}"#);
        let emptied=bake("story/empty",br#"{"criteria":{"a":{"trigger":"minecraft:inventory_changed","conditions":{"slots":{"empty":41,"occupied":{"max":0},"full":0}}}}}"#);
        let unsupported=bake("story/bad",br#"{"criteria":{"a":{"trigger":"minecraft:inventory_changed","conditions":{"slots":{"full":{"min":2,"max":1}}}}}}"#);
        assert_eq!(unsupported.supported_criteria(),0);
        let catalog=Catalog::new(vec![single,multiple,emptied,unsupported]).unwrap();
        let mut p=Progress::default();let mut slots=[None;PLAYER_INVENTORY_SLOTS];
        slots[0]=Some(ItemStack::new(&reg,ITEM_DIAMOND,64));
        slots[PLAYER_INVENTORY_SLOTS-1]=Some(ItemStack::new(&reg,ITEM_STICK,1));
        let mut player=crate::survival::SurvivalState::new();
        player.inventory.slots[0]=slots[0];
        player.set_offhand(slots[PLAYER_INVENTORY_SLOTS-1],&reg).unwrap();
        assert_eq!(InventorySnapshot::player_slots(&player),slots);
        player.armor[0]=Some(ItemStack::new(&reg,crate::item::ITEM_IRON_HELMET,1));
        let equipment=InventorySnapshot::new(InventorySnapshot::player_slots(&player),&reg);
        assert_eq!((equipment.occupied,equipment.full),(3,2));
        let snapshot=InventorySnapshot::new(slots,&reg);
        // Mudança só na mão secundária. O diamante preexistente não
        // libera a regra de um item, mas satisfaz duas regras simultâneas.
        let completed=p.observe(&catalog,Event::InventoryChanged{changed:slots[PLAYER_INVENTORY_SLOTS-1].as_ref(),inventory:&snapshot});
        assert_eq!(completed.len(),1);assert!(completed[0].id.ends_with("/multi"));
        let completed=p.observe(&catalog,Event::InventoryChanged{changed:slots[0].as_ref(),inventory:&snapshot});
        assert_eq!(completed.len(),1);assert!(completed[0].id.ends_with("/single"));
        let empty=InventorySnapshot::new([None;PLAYER_INVENTORY_SLOTS],&reg);
        assert_eq!(p.observe(&catalog,Event::InventoryChanged{changed:None,inventory:&empty})[0].id,"minecraft:story/empty");
        assert!(p.observe(&catalog,Event::InventoryChanged{changed:None,inventory:&empty}).is_empty());
        assert_eq!(p.obtained.len(),3);
        println!("ADVANCEMENT_INVENTORY_RULES_OK slots=41 full=1 multi=3 shared_stack=1 single_changed=1 removal=1 refused=1");
    }
    #[test]
    fn catalog_rejects_unknown_requirements_duplicate_cycle(){
        let tags=TagBake::default();let bake=|id,d:&[u8]|Advancement::from_local(id,d,&tags,resolve);
        assert!(bake("story/bad",br#"{"criteria":{"a":{"trigger":"minecraft:tick"}},"requirements":[["no"]]}"#).is_none());
        assert!(bake("story/bad",br#"{"criteria":{"a":{"trigger":"minecraft:tick"},"a":{"trigger":"minecraft:tick"}}}"#).is_none());
        let a=bake("story/a",br#"{"parent":"minecraft:story/b","criteria":{"a":{"trigger":"minecraft:tick"}}}"#).unwrap();
        let b=bake("story/b",br#"{"parent":"minecraft:story/a","criteria":{"a":{"trigger":"minecraft:tick"}}}"#).unwrap();
        assert!(Catalog::new(vec![a,b]).is_none());
        println!("ADVANCEMENT_INVALID_OK requirements=1 duplicate=1 cycle=1");
    }
}

/// Envelope experimental por save (global entre dimensões). O leitor
/// comum ainda recusa v69: a futura bancada do App precisa reconhecer
/// explicitamente o envelope antes de abrir e de gravar, para nunca
/// descartar progresso ao salvar através de uma UI que não o mantém.
pub const QA_ADVANCEMENT_VERSION:u32=69;
const PROGRESS_FOOTER:&[u8;4]=b"AVN1";
pub fn wrap_qa_save(mut base:Vec<u8>,progress:&Progress)->Result<Vec<u8>,crate::save::SaveError>{
    use crate::save::{SaveError,save_version_of,game_from_bytes};
    if progress.obtained.is_empty(){game_from_bytes(&base)?;return Ok(base);}
    let version=save_version_of(&base).ok_or(SaveError::CorruptChunk)?;
    // AVN1 é um envelope exclusivo da sala assinada, não um rodapé
    // nativo ordenado por número. Pode proteger futuras versões que
    // o leitor nativo conhece, mas não outro AVN1 ou formato desconhecido.
    if version==QA_ADVANCEMENT_VERSION||game_from_bytes(&base)?.player.is_none(){return Err(SaveError::CorruptChunk);}
    let data=progress.encode().ok_or(SaveError::CorruptChunk)?;
    base.truncate(base.len()-4);
    base.extend_from_slice(&data);
    base.extend_from_slice(&(data.len()as u32).to_le_bytes());
    base.extend_from_slice(&version.to_le_bytes());
    base.extend_from_slice(PROGRESS_FOOTER);
    base[4..8].copy_from_slice(&QA_ADVANCEMENT_VERSION.to_le_bytes());
    let crc=crate::texpack::crc32(&base).to_le_bytes();base.extend_from_slice(&crc);
    Ok(base)
}
pub fn split_qa_save(bytes:&[u8])->Result<(Vec<u8>,Progress),crate::save::SaveError>{
    use crate::save::{SaveError,save_version_of,game_from_bytes};
    if save_version_of(bytes)!=Some(QA_ADVANCEMENT_VERSION){
        game_from_bytes(bytes)?;
        return Ok((bytes.to_vec(),Progress::default()));
    }
    if bytes.len()<24{return Err(SaveError::Truncated);}
    let tail=bytes.len()-4;
    if crate::texpack::crc32(&bytes[..tail])!=u32::from_le_bytes(bytes[tail..].try_into().unwrap()){
        return Err(SaveError::ChecksumMismatch);
    }
    if &bytes[tail-4..tail]!=PROGRESS_FOOTER{return Err(SaveError::CorruptChunk);}
    let inner=u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap());
    if inner==QA_ADVANCEMENT_VERSION{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize;
    let start=(tail-12).checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let progress=Progress::decode(&bytes[start..tail-12]).ok_or(SaveError::CorruptChunk)?;
    if progress.obtained.is_empty(){return Err(SaveError::CorruptChunk);}
    let mut base=bytes[..start].to_vec();
    base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crate::texpack::crc32(&base).to_le_bytes();base.extend_from_slice(&crc);
    if game_from_bytes(&base)?.player.is_none(){return Err(SaveError::CorruptChunk);}
    Ok((base,progress))
}

#[cfg(test)]
#[test]
fn advancement_qa_envelope_preserva_save_real_e_recusa_leitor_comum(){
    use crate::{world::World,math::{Vec3,IVec3},block::STONE,save::{game_to_bytes,game_from_bytes,save_version_of,PlayerSave},survival::SurvivalState};
    let mut w=World::new(693);w.set_block_quiet(IVec3::new(4,160,4),STONE);
    let p=Vec3::new(4.5,162.,4.5);let player=PlayerSave::new(p,0.,0.,p,SurvivalState::new());
    let base=game_to_bytes(&w,Some(&player),&Default::default());
    assert_eq!(wrap_qa_save(base.clone(),&Progress::default()).unwrap(),base);
    let tags=TagBake::default();
    let a=Advancement::from_local("story/root",br#"{"criteria":{"start":{"trigger":"minecraft:tick"}}}"#,&tags,|_|None).unwrap();
    let cat=Catalog::new(vec![a]).unwrap();
    let mut progress=Progress::default();assert_eq!(progress.observe(&cat,Event::Tick).len(),1);
    let bytes=wrap_qa_save(base.clone(),&progress).unwrap();
    assert_eq!(save_version_of(&bytes),Some(QA_ADVANCEMENT_VERSION));assert!(game_from_bytes(&bytes).is_err());
    for _ in 0..2{
        let (inner,mut got)=split_qa_save(&bytes).unwrap();assert_eq!(inner,base);assert_eq!(got,progress);
        assert_eq!(game_from_bytes(&inner).unwrap().world.get_block(IVec3::new(4,160,4)),STONE);
        assert!(got.observe(&cat,Event::Tick).is_empty());
        assert_eq!(wrap_qa_save(inner,&got).unwrap(),bytes);
    }
    let fix=|bytes:&mut Vec<u8>|{let n=bytes.len()-4;let crc=crate::texpack::crc32(&bytes[..n]).to_le_bytes();bytes[n..].copy_from_slice(&crc);};
    let mut corrupt=bytes.clone();let n=corrupt.len();corrupt[n-12..n-8].copy_from_slice(&69u32.to_le_bytes());fix(&mut corrupt);assert!(split_qa_save(&corrupt).is_err());
    let mut corrupt=bytes.clone();corrupt[n-16..n-12].copy_from_slice(&u32::MAX.to_le_bytes());fix(&mut corrupt);assert!(split_qa_save(&corrupt).is_err());
    let mut corrupt=bytes.clone();corrupt[n-8]^=1;fix(&mut corrupt);assert!(split_qa_save(&corrupt).is_err());
    let mut corrupt=bytes.clone();corrupt[n-1]^=1;assert!(split_qa_save(&corrupt).is_err());
    let mut unknown=bytes.clone();let n=unknown.len();unknown[n-12..n-8].copy_from_slice(&u32::MAX.to_le_bytes());fix(&mut unknown);
    assert!(split_qa_save(&unknown).is_err());
    assert!(wrap_qa_save(bytes.clone(),&progress).is_err());
    println!("ADVANCEMENT_ENVELOPE_TYPE_GUARD_OK unknown=1 nested=1");
    assert!(wrap_qa_save(crate::save::world_to_bytes(&w),&progress).is_err());
    println!("ADVANCEMENT_QA_SAVE_OK version=69 inner_exact=1 reopens=2 ordinary_refusal=1 corrupt=4 no_player=1");
}

#[cfg(test)]
#[test]
fn enchanted_item_rules_post_transaction_no_level_requirement_confusion(){
    use crate::{item::{ItemRegistry,ITEM_BOOK,ITEM_ENCHANTED_BOOK},enchant::Enchantment};
    let items=ItemRegistry::new();let tags=TagBake::default();
    let resolve=|id:&str|match id{"minecraft:book"=>Some(ITEM_BOOK),"minecraft:enchanted_book"=>Some(ITEM_ENCHANTED_BOOK),_=>None};
    let mut rules=Vec::new();
    for (name,conditions) in [("any","{}"),("exact",r#"{"levels":3,"item":{"items":"minecraft:enchanted_book"}}"#),
        ("range",r#"{"levels":{"min":2,"max":3}}"#),("required",r#"{"levels":6}"#),("before",r#"{"item":{"items":"minecraft:book"}}"#),
        ("unsupported",r#"{"item":{"components":{"minecraft:custom_name":"não"}}}"#),("bad",r#"{"levels":{"min":4,"max":3}}"#)]{
        let data=format!(r#"{{"criteria":{{"done":{{"trigger":"minecraft:enchanted_item","conditions":{conditions}}}}},"rewards":{{"experience":1}}}}"#);
        rules.push(Advancement::from_local(&format!("story/{name}"),data.as_bytes(),&tags,resolve).unwrap());
    }
    assert_eq!(rules.iter().map(|a|a.supported_criteria()).sum::<usize>(),5);
    let catalog=Catalog::new(rules).unwrap();let mut progress=Progress::default();let mut xp=crate::experience::Experience::new();
    let book=ItemStack::new(&items,ITEM_BOOK,1);
    assert!(progress.observe_xp(&catalog,Event::Enchanted{item:&book,levels:3},&mut xp).is_empty());
    let mut result=ItemStack::new(&items,ITEM_ENCHANTED_BOOK,1);result.enchants.set(Enchantment::Sharpness,1);
    for level in [0,6,u32::MAX]{assert!(progress.observe_xp(&catalog,Event::Enchanted{item:&result,levels:level},&mut xp).is_empty());}
    let ids=progress.observe_xp(&catalog,Event::Enchanted{item:&result,levels:3},&mut xp).into_iter().map(|a|a.id.as_str()).collect::<Vec<_>>();
    assert_eq!(ids,["minecraft:story/any","minecraft:story/exact","minecraft:story/range"]);assert_eq!(xp.total,3);
    assert!(progress.observe_xp(&catalog,Event::Enchanted{item:&result,levels:3},&mut xp).is_empty());
    assert_eq!(xp.total,3);assert_eq!(Progress::decode(&progress.encode().unwrap()),Some(progress));
    println!("ADVANCEMENT_ENCHANT_RULE_OK post_item=1 cost=3 rejected=4 unsupported=2 xp=3 repeat=0");
}

#[cfg(test)]
#[test]
fn fishing_item_or_rows_no_other_cause(){
    use crate::item::{ItemRegistry,ITEM_COD,ITEM_SALMON,ITEM_PUFFERFISH,ITEM_TROPICAL_FISH,ITEM_LEATHER,ITEM_ENCHANTED_BOOK};
    let items=ItemRegistry::new();let tags=TagBake::default();
    let resolve=|s:&str|match s{"minecraft:cod"=>Some(ITEM_COD),"minecraft:salmon"=>Some(ITEM_SALMON),"minecraft:pufferfish"=>Some(ITEM_PUFFERFISH),"minecraft:tropical_fish"=>Some(ITEM_TROPICAL_FISH),_=>None};
    // Fixture própria, uma linha OR com 4 espécies e critérios recusados.
    let rule=br#"{"criteria":{"a":{"trigger":"minecraft:fishing_rod_hooked","conditions":{"item":{"items":"minecraft:cod"}}},"b":{"trigger":"minecraft:fishing_rod_hooked","conditions":{"item":{"items":"minecraft:salmon"}}},"c":{"trigger":"minecraft:fishing_rod_hooked","conditions":{"item":{"items":"minecraft:pufferfish"}}},"d":{"trigger":"minecraft:fishing_rod_hooked","conditions":{"item":{"items":"minecraft:tropical_fish"}}}},"requirements":[["a","b","c","d"]],"rewards":{"experience":2}}"#;
    let good=Advancement::from_local("husbandry/qa_fish",rule,&tags,resolve).unwrap();
    let bad=Advancement::from_local("husbandry/qa_other",br#"{"criteria":{"a":{"trigger":"minecraft:fishing_rod_hooked","conditions":{"entity":[],"item":{"items":"minecraft:cod"}}}}}"#,&tags,resolve).unwrap();
    assert_eq!((good.supported_criteria(),bad.supported_criteria()),(4,0));let catalog=Catalog::new(vec![good,bad]).unwrap();
    for id in [ITEM_COD,ITEM_SALMON,ITEM_PUFFERFISH,ITEM_TROPICAL_FISH]{
        let mut p=Progress::default();let mut xp=crate::experience::Experience::new();let fish=ItemStack::new(&items,id,1);
        for wrong in [ITEM_LEATHER,ITEM_ENCHANTED_BOOK]{let wrong=ItemStack::new(&items,wrong,1);assert!(p.observe_xp(&catalog,Event::FishingCaught(&wrong),&mut xp).is_empty());}
        assert!(p.observe_xp(&catalog,Event::Consumed(&fish),&mut xp).is_empty());
        assert_eq!(p.observe_xp(&catalog,Event::FishingCaught(&fish),&mut xp).len(),1);
        assert!(p.observe_xp(&catalog,Event::FishingCaught(&fish),&mut xp).is_empty());assert_eq!(xp.total,2);
    }
    println!("ADVANCEMENT_FISH_RULE_OK fish=4 alternatives=1 other_items=2 consume_refused=1 entity_unsupported=1 repeat=0");
}

#[cfg(test)]
#[test]
fn location_stronghold_exact_predicate_rejects_other_conditions(){
    let tags=TagBake::default();let rule=|location:&str|format!(r#"{{"criteria":{{"here":{{"trigger":"minecraft:location","conditions":{{"player":[{{"condition":"minecraft:entity_properties","entity":"this","predicate":{{"location":{location}}}}}]}}}}}},"rewards":{{"experience":2}}}}"#);
    let rows=[("exact",r#"{"structures":"minecraft:stronghold"}"#),("other",r#"{"structures":"minecraft:village_plains"}"#),
        ("extra",r#"{"structures":"minecraft:stronghold","dimension":"minecraft:the_nether"}"#),("list",r#"{"structures":["minecraft:stronghold"]}"#)];
    let catalog=Catalog::new(rows.into_iter().map(|(n,p)|Advancement::from_local(&format!("story/{n}"),rule(p).as_bytes(),&tags,|_|None).unwrap()).collect()).unwrap();
    assert_eq!(catalog.entries.iter().map(|a|a.supported_criteria()).sum::<usize>(),1);
    let mut progress=Progress::default();let mut xp=crate::experience::Experience::new();
    assert!(progress.observe_xp(&catalog,Event::Tick,&mut xp).is_empty());
    let complete=progress.observe_xp(&catalog,Event::EnteredStronghold,&mut xp);assert_eq!(complete.len(),1);
    assert_eq!(complete[0].id,"minecraft:story/exact");assert_eq!(xp.total,2);
    assert!(progress.observe_xp(&catalog,Event::EnteredStronghold,&mut xp).is_empty());assert_eq!(xp.total,2);
    println!("ADVANCEMENT_STRONGHOLD_RULE_OK supported=1 refused=3 tick_refused=1 xp=2 repeat=0");
}

#[cfg(test)]
#[test]
fn player_kill_criterion_local_type_dimension_and_refuse_damage_conditions(){
    let tags=TagBake::default();
    let make=|id:&str,conditions:&str|{
        let json=format!(r#"{{"criteria":{{"event":{{"trigger":"minecraft:player_killed_entity","conditions":{conditions}}}}},"rewards":{{"experience":2}}}}"#);
        Advancement::from_local(id,json.as_bytes(),&tags,|_|None).unwrap()
    };
    let any=make("adventure/qa_any","{}");
    let zombie=make("adventure/qa_zombie",r#"{"entity":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type":"minecraft:zombie"}}]}"#);
    let ghast=make("adventure/qa_ghast",r#"{"entity":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type":"minecraft:ghast","location":{"dimension":"minecraft:overworld"}}}]}"#);
    let bad=[
        r#"{"entity":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type":"minecraft:zombie","distance":{"horizontal":{"min":50}}}}]}"#,
        r#"{"entity":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type":"minecraft:ghast"}}],"killing_blow":{}}"#,
        r##"{"entity":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type":"#minecraft:raiders"}}]}"##,
        r#"{"entity":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type":"minecraft:breeze"}}]}"#,
        r#"{"player":{} }"#,
    ];
    for (i,c) in bad.iter().enumerate(){assert_eq!(make(&format!("adventure/qa_bad_{i}"),c).supported_criteria(),0);}
    let catalog=Catalog::new(vec![any,zombie,ghast]).unwrap();
    let mut p=Progress::default();let mut xp=crate::experience::Experience::default();
    assert!(p.observe_xp(&catalog,Event::Tick,&mut xp).is_empty());
    let event=|entity,dimension|Event::PlayerKilledEntity{entity,dimension};
    assert_eq!(p.observe_xp(&catalog,event("minecraft:ghast",Dimension::Infernal),&mut xp).len(),1);
    assert_eq!(p.observe_xp(&catalog,event("minecraft:zombie",Dimension::Overworld),&mut xp).len(),1);
    assert_eq!(p.observe_xp(&catalog,event("minecraft:ghast",Dimension::Overworld),&mut xp).len(),1);
    assert!(p.observe_xp(&catalog,event("minecraft:ghast",Dimension::Overworld),&mut xp).is_empty());
    assert_eq!(xp.total,6);
    assert_eq!(Progress::decode(&p.encode().unwrap()).unwrap(),p);
    println!("ADVANCEMENT_KILL_RULE_OK supported=3 refused=5 dimension=1 repeat=0 xp=6");
}

#[cfg(test)]
#[test]
fn player_animal_criteria_breed_child_and_tame_refuse_unknown(){
    let tags=TagBake::default();
    let make=|id:&str,trigger:&str,conditions:&str|{
        let json=format!(r#"{{"criteria":{{"a":{{"trigger":"minecraft:{trigger}","conditions":{conditions}}}}},"rewards":{{"experience":2}}}}"#);
        Advancement::from_local(id,json.as_bytes(),&tags,|_|None).unwrap()
    };
    let rules=vec![
        make("husbandry/qa_breed","bred_animals","{}"),
        make("husbandry/qa_cow","bred_animals",r#"{"child":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type":"minecraft:cow"}}]}"#),
        make("husbandry/qa_tame","tame_animal","{}"),
        make("husbandry/qa_unmodeled","bred_animals",r#"{"child":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type":"minecraft:axolotl"}}]}"#),
        make("husbandry/qa_parent","bred_animals",r#"{"parent":[]}"#),
        make("husbandry/qa_tame_extra","tame_animal",r#"{"entity":[]}"#),
    ];
    assert_eq!(rules.iter().map(|a|a.supported_criteria()).sum::<usize>(),3);
    let catalog=Catalog::new(rules).unwrap();let mut p=Progress::default();let mut xp=crate::experience::Experience::new();
    assert_eq!(p.observe_xp(&catalog,Event::BredAnimal{child:"minecraft:bee"},&mut xp).len(),1);assert_eq!(xp.total,2);
    assert_eq!(p.observe_xp(&catalog,Event::BredAnimal{child:"minecraft:cow"},&mut xp).len(),1);assert_eq!(xp.total,4);
    assert_eq!(p.observe_xp(&catalog,Event::TamedAnimal,&mut xp).len(),1);assert_eq!(xp.total,6);
    assert!(p.observe_xp(&catalog,Event::BredAnimal{child:"minecraft:cow"},&mut xp).is_empty());
    assert!(p.observe_xp(&catalog,Event::TamedAnimal,&mut xp).is_empty());assert_eq!(xp.total,6);
    println!("ADVANCEMENT_ANIMAL_RULE_OK supported=3 refused=3 species=2 tame=1 repeat=0");
}

#[cfg(test)]
#[test]
fn container_advancement_exact_cod_and_potion_rules(){
    let tags=TagBake::default();
    let make=|id:&str,trigger:&str,conditions:&str|{
        let json=format!(r#"{{"criteria":{{"a":{{"trigger":"minecraft:{trigger}","conditions":{conditions}}}}},"rewards":{{"experience":1}}}}"#);
        Advancement::from_local(id,json.as_bytes(),&tags,|_|None).unwrap()
    };
    let rows=vec![
        make("nether/qa_potion","brewed_potion","{}"),
        make("husbandry/qa_cod","filled_bucket",r#"{"item":{"items":"minecraft:cod_bucket"}}"#),
        make("husbandry/qa_tadpole_unimplemented","filled_bucket",r#"{"item":{"items":"minecraft:tadpole_bucket"}}"#),
        make("nether/qa_potion_filter","brewed_potion",r#"{"potion":"minecraft:strength"}"#),
        make("husbandry/qa_cod_extra","filled_bucket",r#"{"item":{"items":"minecraft:cod_bucket","count":2}}"#),
    ];
    assert_eq!(rows.iter().map(|a|a.supported_criteria()).sum::<usize>(),2);
    let cat=Catalog::new(rows).unwrap();let mut progress=Progress::default();let mut xp=crate::experience::Experience::new();
    assert!(progress.observe_xp(&cat,Event::Tick,&mut xp).is_empty());
    assert_eq!(progress.observe_xp(&cat,Event::BrewedPotion,&mut xp).len(),1);
    assert_eq!(progress.observe_xp(&cat,Event::FilledBucket(crate::item::ITEM_COD_BUCKET),&mut xp).len(),1);
    assert!(progress.observe_xp(&cat,Event::FilledBucket(crate::item::ITEM_COD_BUCKET),&mut xp).is_empty());
    assert!(progress.observe_xp(&cat,Event::BrewedPotion,&mut xp).is_empty());assert_eq!(xp.total,2);
    println!("ADVANCEMENT_CONTAINER_RULE_OK supported=2 refused=3 repeat=0");
}

#[cfg(test)]
#[test]
fn shield_advancement_exact_projectile_blocked_rule(){
    let tags=TagBake::default();
    let cases=[
        ("exact",r#"{"damage":{"type":{"tags":[{"expected":true,"id":"minecraft:is_projectile"}]},"blocked":true}}"#),
        ("not_blocked",r#"{"damage":{"type":{"tags":[{"expected":true,"id":"minecraft:is_projectile"}]},"blocked":false}}"#),
        ("other_tag",r#"{"damage":{"type":{"tags":[{"expected":true,"id":"minecraft:is_fire"}]},"blocked":true}}"#),
        ("other_condition",r#"{"damage":{"type":{"tags":[{"expected":true,"id":"minecraft:is_projectile"}]},"blocked":true,"taken":{"min":2}}}"#),
        ("inverted",r#"{"damage":{"type":{"tags":[{"expected":false,"id":"minecraft:is_projectile"}]},"blocked":true}}"#),
    ];
    let entries=cases.into_iter().map(|(id,c)|{
        let json=format!(r#"{{"criteria":{{"a":{{"trigger":"minecraft:entity_hurt_player","conditions":{c}}}}},"rewards":{{"experience":2}}}}"#);
        Advancement::from_local(&format!("story/{id}"),json.as_bytes(),&tags,|_|None).unwrap()
    }).collect::<Vec<_>>();
    assert_eq!(entries.iter().map(|a|a.supported_criteria()).sum::<usize>(),1);
    let cat=Catalog::new(entries).unwrap();let mut p=Progress::default();let mut xp=crate::experience::Experience::new();
    assert!(p.observe_xp(&cat,Event::Tick,&mut xp).is_empty());
    assert_eq!(p.observe_xp(&cat,Event::ShieldProjectileBlocked,&mut xp).len(),1);
    assert!(p.observe_xp(&cat,Event::ShieldProjectileBlocked,&mut xp).is_empty());assert_eq!(xp.total,2);
    println!("ADVANCEMENT_SHIELD_RULE_OK supported=1 refused=4 repeat=0");
}

#[cfg(test)]
#[test]
fn salmon_bucket_advancement_species_not_cod(){
    let tags=TagBake::default();
    let make=|id:&str,item:&str|{
        let conditions=format!(r#"{{"item":{{"items":"minecraft:{item}"}}}}"#);
        let json=format!(r#"{{"criteria":{{"a":{{"trigger":"minecraft:filled_bucket","conditions":{conditions}}}}},"rewards":{{"experience":2}}}}"#);
        Advancement::from_local(id,json.as_bytes(),&tags,|_|None).unwrap()
    };
    let cat=Catalog::new(vec![make("husbandry/qa_cod","cod_bucket"),make("husbandry/qa_salmon","salmon_bucket")]).unwrap();
    let mut p=Progress::default();let mut xp=crate::experience::Experience::new();
    assert_eq!(p.observe_xp(&cat,Event::FilledBucket(crate::item::ITEM_SALMON_BUCKET),&mut xp).len(),1);
    assert!(p.observe_xp(&cat,Event::FilledBucket(crate::item::ITEM_SALMON_BUCKET),&mut xp).is_empty());
    assert_eq!(p.observe_xp(&cat,Event::FilledBucket(crate::item::ITEM_COD_BUCKET),&mut xp).len(),1);
    assert_eq!(xp.total,4);
    println!("FISH_ADVANCEMENT_SPECIES_OK distinct=2 repeat=0 xp=4");
}
