//! Primeiro núcleo de progressão Java 1.21.1 (não é a tela de avanços).
//! Dados vêm da instalação local, critérios são convertidos na abertura.
//! Referência: Yarn AdvancementRequirements, AdvancementProgress e
//! InventoryChangedCriterion.Conditions para 1.21.1. Predicados não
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
#[derive(Clone,Debug)]
enum Criterion{
    Tick,
    Inventory(crate::vanilla_data::recipe_discovery::Predicate),
    Dimension(Option<Dimension>,Option<Dimension>),
    Recipe(String),
    Unsupported,
}
#[derive(Clone,Debug)]
pub enum Event<'a>{ Tick, InventoryChanged(&'a ItemStack), ChangedDimension{from:Dimension,to:Dimension}, RecipeUnlocked(&'a str) }
impl Event<'_>{fn index(&self)->usize{match self{Self::Tick=>0,Self::InventoryChanged(_)=>1,Self::ChangedDimension{..}=>2,Self::RecipeUnlocked(_)=>3}}}
impl Criterion{
    fn index(&self)->Option<usize>{match self{Self::Tick=>Some(0),Self::Inventory(_)=>Some(1),Self::Dimension(..)=>Some(2),Self::Recipe(_)=>Some(3),Self::Unsupported=>None}}
    fn matches(&self,event:&Event<'_>)->bool{match (self,event){
        (Self::Tick,Event::Tick)=>true,
        (Self::Inventory(p),Event::InventoryChanged(s))=>p.matches_stack(s),
        (Self::Dimension(a,b),Event::ChangedDimension{from,to})=>from!=to&&a.is_none_or(|d|d==*from)&&b.is_none_or(|d|d==*to),
        (Self::Recipe(id),Event::RecipeUnlocked(r))=>id.as_str()==*r,
        _=>false
    }}
}
fn criterion(j:&Json,tags:&TagBake,resolve:&impl Fn(&str)->Option<ItemId>)->Option<Criterion>{
    if !fields(j,&["trigger","conditions"]){return None;}
    let empty=Json::Obj(Vec::new());
    let c=j.get("conditions").unwrap_or(&empty);
    match j.get("trigger")?.as_str()?{
        "minecraft:tick" if fields(c,&[])=>Some(Criterion::Tick),
        "minecraft:inventory_changed" if fields(c,&["items"])=>{
            // Só um predicado sem slots, componentes ou jogador. O App
            // terá de entregar a pilha que efetivamente mudou.
            let items=c.get("items")?.as_arr()?;
            if items.len()!=1{return None;}
            Some(Criterion::Inventory(crate::vanilla_data::recipe_discovery::predicate(&items[0],tags,resolve)?))
        }
        "minecraft:changed_dimension" if fields(c,&["from","to"])=>{
            let from=match c.get("from"){Some(d)=>Some(dim(d)?),None=>None};
            let to=match c.get("to"){Some(d)=>Some(dim(d)?),None=>None};
            Some(Criterion::Dimension(from,to))
        }
        "minecraft:recipe_unlocked" if fields(c,&["recipe"])=>Some(Criterion::Recipe(key(c.get("recipe")?.as_str()?)?)),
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
    pub toast:bool,
    pub frame:Frame,
    pub icon:Option<ItemId>,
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
        let text=|k:&str|display.and_then(|d|d.get(k)).and_then(|v|v.get("translate")).and_then(Json::as_str).filter(|s|name(s)).map(str::to_owned);
        let toast=display.is_some_and(|d|d.get("show_toast").and_then(Json::as_bool).unwrap_or(true));
        let frame=match display.and_then(|d|d.get("frame")).and_then(Json::as_str){
            Some("goal")=>Frame::Goal,Some("challenge")=>Frame::Challenge,
            Some("task")|None=>Frame::Task,Some(_)=>return None,
        };
        let icon=display.and_then(|d|d.get("icon")).filter(|i|fields(i,&["id","count"]))
            .and_then(|i|i.get("id")).and_then(Json::as_str).and_then(|id|key(id)).and_then(|id|resolve(&id));

        let exp=j.get("rewards").and_then(|r|r.get("experience"));
        let experience=exp.and_then(Json::as_f64).filter(|n|n.fract()==0.&&(0. ..=u32::MAX as f64).contains(n)).map(|n|n as u32);
        let unsupported_rewards=j.get("rewards").is_some_and(|r|!fields(r,&["experience"]))||(exp.is_some()&&experience.is_none());
        Some(Self{id,parent,title_key:text("title"),description_key:text("description"),toast,frame,icon,experience,unsupported_rewards,criteria,requirements})
    }
    fn done(&self,keys:Option<&BTreeSet<String>>)->bool{
        keys.is_some_and(|keys|self.requirements.iter().all(|row|row.iter().any(|&i|keys.contains(&self.criteria[i].0))))
    }
    pub fn supported_criteria(&self)->usize{self.criteria.iter().filter(|(_,c)|c.index().is_some()).count()}
}
#[derive(Debug,Default)]
pub struct Catalog{
    pub entries:Vec<Advancement>,
    indices:[Vec<(usize,usize)>;4],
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
        let mut indices:[Vec<(usize,usize)>;4]=Default::default();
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
        let unsupported=Advancement::from_local("story/unsupported",br#"{"criteria":{"blocked":{"trigger":"minecraft:inventory_changed","conditions":{"slots":{"full":32},"items":[{"items":"minecraft:diamond"}]}}}}"#,&tags,resolve).unwrap();
        let catalog=Catalog::new(vec![a,tick,unsupported]).unwrap();let mut p=Progress::default();
        assert_eq!(p.observe(&catalog,Event::Tick)[0].id,"minecraft:story/root");
        assert!(p.observe(&catalog,Event::Tick).is_empty());
        let one=ItemStack::new(&reg,ITEM_DIAMOND,1);let two=ItemStack::new(&reg,ITEM_DIAMOND,2);
        assert!(p.observe(&catalog,Event::InventoryChanged(&one)).is_empty());
        assert!(p.observe(&catalog,Event::ChangedDimension{from:Dimension::Infernal,to:Dimension::Overworld}).is_empty());
        assert!(p.observe(&catalog,Event::InventoryChanged(&two)).is_empty());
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
    if version>=QA_ADVANCEMENT_VERSION||game_from_bytes(&base)?.player.is_none(){return Err(SaveError::CorruptChunk);}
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
    if inner>=QA_ADVANCEMENT_VERSION{return Err(SaveError::CorruptChunk);}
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
    assert!(wrap_qa_save(crate::save::world_to_bytes(&w),&progress).is_err());
    println!("ADVANCEMENT_QA_SAVE_OK version=69 inner_exact=1 reopens=2 ordinary_refusal=1 corrupt=4 no_player=1");
}
