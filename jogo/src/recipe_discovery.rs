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

fn only(json:&Json, accepted:&[&str])->bool {
    json.as_obj().is_some_and(|fields|fields.iter().all(|(key,_)|accepted.contains(&key.as_str())))
}

#[derive(Clone, Debug)]
struct Predicate {
    items:BTreeSet<ItemId>,
    min:u8,
    max:u8,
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

fn predicate(json:&Json,tags:&TagBake,resolve:&impl Fn(&str)->Option<ItemId>)->Option<Predicate> {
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
}

impl RecipeDiscoveries {
    pub fn from_local(bytes:&[u8],tags:&TagBake,resolve:impl Fn(&str)->Option<ItemId>)->Option<Self> {
        if bytes.len()>128*1024 { return None; }
        let json=parse_json(bytes).ok()?;
        let raw=json.get("criteria")?.as_obj()?;
        let rows=json.get("requirements")?.as_arr()?;
        let rewards=json.get("rewards")?.get("recipes")?.as_arr()?;
        if raw.is_empty() || rows.is_empty() || rewards.is_empty()
            || raw.len()>64 || rows.len()>64 || rewards.len()>64 { return None; }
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
            requirements, rewards, complete:vec![false;raw.len()], granted:false,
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
        }
        if self.requirements.iter().all(|row|row.iter().any(|&i|self.complete[i])) {
            self.granted=true;
            self.rewards.difference(known).cloned().collect()
        } else { Vec::new() }
    }
}
