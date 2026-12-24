//! Critérios de descoberta de receitas lidos de advancements locais.
//! Primeiro recorte: inventário, tags/IDs de item e receita já descoberta.
//! Critérios com predicados ainda não suportados nunca liberam por engano.
use crate::item::Inventory;
use crate::vanilla_data::{parse_json, Json, TagBake};
use crate::item::ItemId;
use std::collections::BTreeSet;

fn id(raw: &str) -> Option<String> {
    let key=raw.strip_prefix("minecraft:").unwrap_or(raw);
    (!key.is_empty() && key.len()<=128 && key.split('/').all(|part|!part.is_empty()
        && part.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'||b==b'-')))
        .then(|| format!("minecraft:{key}"))
}

pub(crate) fn recipe_key(raw: &str) -> Option<String> {
    let raw=raw.strip_prefix("recipe/").or_else(||raw.strip_prefix("recipes/")).unwrap_or(raw);
    id(raw.strip_suffix(".json").unwrap_or(raw))
}

pub(crate) fn rule_key(raw: &str) -> Option<String> {
    id(&format!("recipes/{raw}"))
}

fn valid_criterion_name(name:&str)->bool {
    !name.is_empty() && name.len()<=160 && !name.chars().any(char::is_control)
}

fn only(json:&Json, accepted:&[&str])->bool {
    json.as_obj().is_some_and(|fields|fields.iter().all(|(key,_)|accepted.contains(&key.as_str())))
}

#[derive(Clone, Debug)]
pub(crate) struct Predicate {
    items:BTreeSet<ItemId>,
    min:u8,
    max:u8,
}

impl Predicate {
    pub(crate) fn matches_stack(&self,s:&crate::item::ItemStack)->bool{
        self.items.contains(&s.item)&&(self.min..=self.max).contains(&s.count)
    }
}

fn range(json:Option<&Json>)->Option<(u8,u8)> {
    let integer=|v:&Json|match v {
        Json::Num(x) if (0. ..=255.).contains(x) && x.fract()==0.=>Some(*x as u8),
        _=>None,
    };
    let Some(json)=json else { return Some((1,255)); };
    if only(json,&["min","max"]) {
        let min=match json.get("min") { Some(v)=>integer(v)?,None=>1 };
        let max=match json.get("max") { Some(v)=>integer(v)?,None=>255 };
        (min<=max).then_some((min,max))
    } else {
        let exact=integer(json)?;
        Some((exact,exact))
    }
}

pub(crate) fn predicate(json:&Json,tags:&TagBake,resolve:&impl Fn(&str)->Option<ItemId>)->Option<Predicate> {
    if !only(json,&["items","count"]) { return None; }
    let values=json.get("items")?;
    let mut items=BTreeSet::new();
    let mut item=|value:&Json|->Option<()> {
        let text=value.as_str()?;
        if let Some(tag)=text.strip_prefix('#') {
            let tag=id(tag)?;
            let resolved=tags.get("item",&tag)?;
            items.extend(resolved.items.iter().copied());
        } else if let Some(item)=resolve(&id(text)?) {
            items.insert(item);
        }
        Some(())
    };
    if let Some(list)=values.as_arr() {
        if list.len()>128 { return None; }
        for value in list { item(value)?; }
    } else { item(values)?; }
    let (min,max)=range(json.get("count"))?;
    Some(Predicate { items,min,max })
}

#[derive(Clone, Debug)]
enum Criterion {
    Inventory(Vec<Predicate>),
    Recipe(String),
    Unsupported,
}

fn criterion(json:&Json,tags:&TagBake,resolve:&impl Fn(&str)->Option<ItemId>)->Option<Criterion> {
    let conditions=json.get("conditions")?;
    match json.get("trigger")?.as_str()? {
        "minecraft:inventory_changed" if only(conditions,&["items"])=>{
            let items=conditions.get("items")?.as_arr()?;
            if items.is_empty() || items.len()>16 { return None; }
            let predicates=items.iter().map(|p|predicate(p,tags,resolve)).collect::<Option<Vec<_>>>()?;
            Some(Criterion::Inventory(predicates))
        }
        "minecraft:recipe_unlocked" if only(conditions,&["recipe"])=>{
            Some(Criterion::Recipe(id(conditions.get("recipe")?.as_str()?)?))
        }
        _=>None,
    }
}

#[derive(Clone, Debug)]
pub struct RecipeDiscoveries {
    criteria:Vec<Criterion>,
    names:Vec<String>,
    /// Conjunção de alternativas: pelo menos um critério de cada linha.
    requirements:Vec<Vec<usize>>,
    complete:Vec<bool>,
    rewards:BTreeSet<String>,
    granted:bool,
    revision:u8,
}

impl RecipeDiscoveries {
    pub fn from_local(bytes:&[u8],tags:&TagBake,resolve:impl Fn(&str)->Option<ItemId>)->Option<Self> {
        if bytes.len()>128*1024 { return None; }
        let json=parse_json(bytes).ok()?;
        let raw=json.get("criteria")?.as_obj()?;
        let rows=json.get("requirements")?.as_arr()?;
        let rewards=json.get("rewards")?.get("recipes")?.as_arr()?;
        if raw.is_empty() || rows.is_empty() || rewards.is_empty()
            || raw.len()>64 || rows.len()>64 || rewards.len()>64
            || raw.iter().any(|(name,_)|!valid_criterion_name(name)) { return None; }
        let requirements=rows.iter().map(|row| {
            let row=row.as_arr()?;
            if row.is_empty() || row.len()>64 { return None; }
            row.iter().map(|value| {
                let name=value.as_str()?;
                raw.iter().position(|(id,_)|id==name)
            }).collect::<Option<Vec<_>>>()
        }).collect::<Option<Vec<_>>>()?;
        let rewards=rewards.iter().map(|r|id(r.as_str()?)).collect::<Option<BTreeSet<_>>>()?;
        Some(Self {
            criteria:raw.iter().map(|(_,c)|criterion(c,tags,&resolve).unwrap_or(Criterion::Unsupported)).collect(),
            names:raw.iter().map(|(name,_)|name.clone()).collect(),
            requirements, rewards, complete:vec![false;raw.len()], granted:false, revision:0,
        })
    }

    /// Chaves estáveis para integração posterior com o save.
    pub fn progress_keys(&self)->BTreeSet<String> {
        self.names.iter().zip(&self.complete).filter_map(|(name,flag)| flag.then(|| name.clone())).collect()
    }

    /// Arquivos podem mudar de ordem. Ignore critérios antigos que
    /// saíram do pacote ou passaram a depender de mecânica não suportada.
    pub fn restore_progress(&mut self,keys:&BTreeSet<String>) {
        for ((flag,name),criterion) in self.complete.iter_mut().zip(&self.names).zip(&self.criteria) {
            *flag=keys.contains(name) && !matches!(criterion,Criterion::Unsupported);
        }
        self.granted=false;
        self.revision=self.complete.iter().filter(|&&flag|flag).count() as u8;
    }

    /// Atualiza progresso e só devolve recompensas inéditas. A camada
    /// de save ainda precisa armazenar chaves estáveis, não índices.
    pub fn observe(&mut self,inventory:&Inventory,known:&BTreeSet<String>)->Vec<String> {
        if self.granted { return Vec::new(); }
        for (flag,criterion) in self.complete.iter_mut().zip(&self.criteria) {
            if *flag { continue; }
            *flag=match criterion {
                Criterion::Inventory(predicates)=>predicates.iter().all(|p|
                    inventory.slots.iter().flatten().any(|s|p.items.contains(&s.item)
                        && (p.min..=p.max).contains(&s.count))),
                Criterion::Recipe(recipe)=>known.contains(recipe),
                Criterion::Unsupported=>false,
            };
            self.revision+=u8::from(*flag);
        }
        if self.requirements.iter().all(|row|row.iter().any(|&i|self.complete[i])) {
            self.granted=true;
            self.rewards.difference(known).cloned().collect()
        } else { Vec::new() }
    }
}

/// Bloco do jogador, global entre dimensões. Chaves textuais evitam
/// depender da ordem dos arquivos locais. Não grava em disco sozinho.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscoverySave {
    pub known:BTreeSet<String>,
    pub criteria:std::collections::BTreeMap<String,BTreeSet<String>>,
}

const MAX_UNLOCKS: usize=4096;
const MAX_RULES: usize=4096;
const MAX_PER_RULE: usize=64;
const MAX_PROGRESS_BYTES: usize=1024*1024;

fn write_key(bytes:&mut Vec<u8>,key:&str)->Option<()> {
    if !valid_criterion_name(key) { return None; }
    bytes.push(key.len() as u8);
    bytes.extend_from_slice(key.as_bytes());
    Some(())
}

impl DiscoverySave {
    pub fn encode(&self)->Option<Vec<u8>> {
        if self.known.len()>MAX_UNLOCKS || self.criteria.len()>MAX_RULES { return None; }
        let mut bytes=vec![];
        bytes.extend_from_slice(&(self.known.len() as u16).to_le_bytes());
        for k in &self.known {
            if id(k).as_deref()!=Some(k) { return None; }
            write_key(&mut bytes,k)?;
        }
        bytes.extend_from_slice(&(self.criteria.len() as u16).to_le_bytes());
        for (rule,criteria) in &self.criteria {
            if !rule.starts_with("minecraft:recipes/") || id(rule).as_deref()!=Some(rule)
                || criteria.is_empty() || criteria.len()>MAX_PER_RULE { return None; }
            write_key(&mut bytes,rule)?;
            bytes.push(criteria.len() as u8);
            for key in criteria { write_key(&mut bytes,key)?; }
            if bytes.len()>MAX_PROGRESS_BYTES { return None; }
        }
        Some(bytes)
    }

    pub fn decode(mut bytes:&[u8])->Option<Self> {
        if bytes.len()>MAX_PROGRESS_BYTES { return None; }
        fn number(bytes:&mut &[u8])->Option<usize> {
            let (part,rest)=bytes.split_at_checked(2)?;
            *bytes=rest;
            Some(u16::from_le_bytes(part.try_into().ok()?) as usize)
        }
        fn key(bytes:&mut &[u8])->Option<String> {
            let (&len,rest)=bytes.split_first()?;
            let (raw,rest)=rest.split_at_checked(len as usize)?;
            let key=std::str::from_utf8(raw).ok()?;
            if !valid_criterion_name(key) { return None; }
            *bytes=rest;
            Some(key.into())
        }

        let mut progress=Self::default();
        let count=number(&mut bytes)?;
        if count>MAX_UNLOCKS { return None; }
        for _ in 0..count {
            let name=key(&mut bytes)?;
            if id(&name).as_deref()!=Some(name.as_str()) || !progress.known.insert(name) {
                return None;
            }
        }
        let count=number(&mut bytes)?;
        if count>MAX_RULES { return None; }
        for _ in 0..count {
            let rule=key(&mut bytes)?;
            if !rule.starts_with("minecraft:recipes/") || id(&rule).as_deref()!=Some(rule.as_str()) {
                return None;
            }
            let (&count,rest)=bytes.split_first()?;
            bytes=rest;
            if count==0 || usize::from(count)>MAX_PER_RULE { return None; }
            let mut criteria=BTreeSet::new();
            for _ in 0..count {
                if !criteria.insert(key(&mut bytes)?) { return None; }
            }
            if progress.criteria.insert(rule,criteria).is_some() { return None; }
        }
        bytes.is_empty().then_some(progress)
    }
}

/// Sessão por mundo. A lista de receitas elegíveis é calculada ao
/// carregar e atualizada somente quando uma descoberta nova acontece.
#[derive(Default)]
pub struct DiscoverySession {
    rules: Vec<(String,RecipeDiscoveries)>,
    keys: Vec<Vec<String>>,
    pub allowed: Option<Vec<bool>>,
    last_inventory: Option<[(ItemId,u8);crate::item::INVENTORY_SLOTS]>,
    saved: DiscoverySave,
    archived_bytes: usize,
}

impl DiscoverySession {
    pub fn new(data:Option<&crate::vanilla_data::VanillaData>,recipes:&[crate::crafting::Recipe],
        saved:DiscoverySave) -> Self
    {
        let archived_bytes=saved.encode().map_or(MAX_PROGRESS_BYTES,|bytes|bytes.len());
        let mut s=Self { saved,archived_bytes,..Default::default() };
        let Some(data)=data else { return s; };
        let mut tracked=BTreeSet::new();
        for (key,rule) in &data.recipe_discoveries {
            // Não esconda receitas permanentemente quando o pacote
            // só tem um gatilho que ainda não podemos observar.
            if !rule.requirements.iter().all(|row|row.iter().any(|&i|
                matches!(&rule.criteria[i],Criterion::Inventory(p) if p.iter().all(|p|!p.items.is_empty()))
            )) { continue; }
            let mut rule=rule.clone();
            if let Some(complete)=s.saved.criteria.get(key) { rule.restore_progress(complete); }
            tracked.extend(rule.rewards.iter().cloned());
            s.rules.push((key.clone(),rule));
        }
        if !tracked.is_empty() {
            s.keys=recipes.iter().map(|recipe|data.local_recipe_keys(recipe).iter()
                .filter(|key|tracked.contains(*key)).cloned().collect()).collect();
            s.update_allowed();
        }
        s
    }

    fn update_allowed(&mut self) {
        self.allowed=Some(self.keys.iter().map(|keys| keys.is_empty()
            || keys.iter().any(|key|self.saved.known.contains(key))).collect());
    }

    pub fn observe(&mut self,inventory:&Inventory)->bool {
        self.observe_with_grants(inventory,|_|{})
    }
    /// Evento entregue somente para uma receita inédita realmente
    /// armazenada; normal sem observador mantém a mesma semântica.
    pub fn observe_with_grants(&mut self,inventory:&Inventory,mut on_grant:impl FnMut(&str))->bool{
        if self.rules.is_empty() { return false; }
        let signature=|slot:&Option<crate::item::ItemStack>|slot.as_ref()
            .map_or((ItemId::NONE,0),|stack|(stack.item,stack.count));
        if self.last_inventory.as_ref().is_some_and(|old|inventory.slots.iter().zip(old)
            .all(|(slot,&key)|signature(slot)==key))
        { return false; }
        self.last_inventory=Some(std::array::from_fn(|index|signature(&inventory.slots[index])));
        let mut granted=false;
        for (key,rule) in &mut self.rules {
            if rule.granted { continue; }
            let previous_revision=rule.revision;
            let recipes=rule.observe(inventory,&self.saved.known);
            for id in recipes {
                let size=id.len()+1;
                if self.saved.known.len()<MAX_UNLOCKS && self.archived_bytes+size<=MAX_PROGRESS_BYTES
                    && self.saved.known.insert(id.clone())
                {
                    on_grant(&id);
                    self.archived_bytes+=size;
                    granted=true;
                }
            }
            if rule.revision!=previous_revision
                && (self.saved.criteria.len()<MAX_RULES || self.saved.criteria.contains_key(key))
            {
                let completed=rule.progress_keys();
                if !completed.is_empty() {
                    let impact=|criteria:&BTreeSet<String>|key.len()+2+
                        criteria.iter().map(|k|k.len()+1).sum::<usize>();
                    let previous=self.saved.criteria.get(key).map_or(0,impact);
                    let next=self.archived_bytes.saturating_sub(previous)+impact(&completed);
                    if next<=MAX_PROGRESS_BYTES {
                        self.saved.criteria.insert(key.clone(),completed);
                        self.archived_bytes=next;
                    }
                }
            }
        }
        if granted { self.update_allowed(); }
        granted
    }

    pub fn archived(&self)->&DiscoverySave { &self.saved }
}
