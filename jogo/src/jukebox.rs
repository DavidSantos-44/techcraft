//! Núcleo experimental da jukebox Java 1.21.1. Não toca áudio, não
//! cria assets, nem habilita bloco no gerador. Os dados de duração e
//! comparador vêm unicamente do datapack local lido na inicialização.
use crate::{
    block::BlockId,
    dimension::Dimension,
    item::{ItemId, ItemStack, ITEM_DIAMOND},
    math::IVec3,
    survival::GameMode,
    vanilla_data::{parse_json, Json},
};
use std::collections::{HashMap, HashSet};

pub const JUKEBOX_BLOCK: BlockId = BlockId(649);
pub const JUKEBOX_ITEM: ItemId = ItemId(743);
/// Somente as músicas da versão referência. 763–764 não são discos
/// registráveis em 1.21.1; não reaproveitar IDs de versões futuras.
pub const DISC_NAMES: [&str;19] = [
    "13","cat","blocks","chirp","far","mall","mellohi","stal","strad",
    "ward","11","wait","pigstep","otherside","5","relic","creator",
    "creator_music_box","precipice",
];
pub const DISC_LABELS:[&str;19]=[
    "disco 13","disco cat","disco blocks","disco chirp","disco far",
    "disco mall","disco mellohi","disco stal","disco strad","disco ward",
    "disco 11","disco wait","disco pigstep","disco otherside","disco 5",
    "disco relic","disco creator","disco creator music box","disco precipice",
];
pub const DISC_FIRST:u16=744;
pub const DISC_LAST:u16=DISC_FIRST+DISC_NAMES.len() as u16-1;
pub fn disc_id(name:&str)->Option<ItemId> {
    DISC_NAMES.iter().position(|&n|n==name).map(|i|ItemId(DISC_FIRST+i as u16))
}
pub fn disc_name(id:ItemId)->Option<&'static str> {
    DISC_NAMES.get(id.0.checked_sub(DISC_FIRST)? as usize).copied()
}

/// Verificação do formato oficial: uma gema central e 8 tábuas
/// (mistura de espécies permitida). O chamador fornece o tag local.
pub fn recipe_matches(grid:&[Option<ItemId>;9],is_plank:impl Fn(ItemId)->bool)->bool {
    grid.iter().enumerate().all(|(i,&item)| {
        if i==4 {item==Some(ITEM_DIAMOND)}
        else {item.is_some_and(&is_plank)}
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub sound_event:String,
    pub length_in_seconds:f32,
    pub comparator_output:u8,
    pub description:Json,
}
impl Song {
    /// Tempo de amostra em ticks inteiros. A borda exata de
    /// shouldStopPlaying (arredondamento/folga Java) necessita ainda
    /// comparação contra a instalação real, não está homologada aqui.
    pub fn duration_ticks(&self)->u32 {
        (self.length_in_seconds * 20.).ceil() as u32
    }
}
#[derive(Clone,Debug,Default)]
pub struct SongCatalog {
    songs:HashMap<ItemId,Song>,
    pub rejected:usize,
}
fn resource_id(s:&str)->bool {
    let Some((ns,path))=s.split_once(':') else{return false;};
    !ns.is_empty()&&!path.is_empty()&&s.len()<=128
        && ns.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'-'|b'.'))
        && path.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'-'|b'.'|b'/'))
        && path.split('/').all(|p|!p.is_empty()&&p!="."&&p!="..")
}
fn parse_song(data:&[u8])->Option<Song> {
    if data.len()>64*1024{return None;}
    let j=parse_json(data).ok()?;
    // Rejeita duplicatas de campo em um registro em vez de resolver
    // uma duração ambígua ao acaso.
    let mut keys=HashSet::new();
    if !j.as_obj()?.iter().all(|(key,_)|keys.insert(key.as_str())){return None;}
    // O jar vanilla traz sound_event como objeto
    // {"range":64.0,"sound_id":"minecraft:music_disc.cat"}; a forma
    // string ("minecraft:music_disc.cat") é a de datapack que
    // referencia um evento já registrado. Aceitar só a string
    // rejeitava as 19 músicas da instalação real e o disco nunca
    // entrava no toca-discos.
    let event=match j.get("sound_event")?{
        Json::Str(id)=>id.clone(),
        Json::Obj(entries)=>{
            let mut keys=HashSet::new();
            if !entries.iter().all(|(key,_)|keys.insert(key.as_str())){return None;}
            if let Some(range)=entries.iter().find(|(key,_)|key=="range").map(|(_,v)|v){
                let range=range.as_f64()?;
                if !range.is_finite()||range<=0.{return None;}
            }
            entries.iter().find(|(key,_)|key=="sound_id")?.1.as_str()?.to_owned()
        }
        _=>return None,
    };
    // ID sem namespace é minecraft: no vanilla.
    let event=if event.contains(':'){event}else{format!("minecraft:{event}")};
    if !resource_id(&event){return None;}
    let seconds=j.get("length_in_seconds")?.as_f64()? as f32;
    let ticks=seconds*20.;
    if !seconds.is_finite()||seconds<=0.||!ticks.is_finite()||ticks.ceil()>=u32::MAX as f32{return None;}
    let comparator=j.get("comparator_output")?.as_f64()?;
    if !(0. ..=15.).contains(&comparator)||comparator.fract()!=0.{return None;}
    let description=j.get("description")?.clone();
    if !matches!(description,Json::Str(_)|Json::Obj(_)|Json::Arr(_)){return None;}
    Some(Song{sound_event:event.to_owned(),length_in_seconds:seconds,comparator_output:comparator as u8,description})
}
impl SongCatalog {
    pub fn from_local(files:&[(String,Vec<u8>)])->Self {
        let mut result=Self::default();let mut seen=HashSet::new();
        for (name,data) in files {
            let Some(id)=disc_id(name)else{continue;}; // versão posterior não entra
            if !seen.insert(id){result.songs.remove(&id);result.rejected+=1;continue;}
            if let Some(song)=parse_song(data){result.songs.insert(id,song);}
            else{result.rejected+=1;}
        }
        result
    }
    pub fn get(&self,item:ItemId)->Option<&Song>{self.songs.get(&item)}
    pub fn len(&self)->usize{self.songs.len()}
    pub fn is_empty(&self)->bool{self.songs.is_empty()}
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct Anchor {pub dimension:Dimension,pub pos:IVec3}
impl Anchor {
    pub(crate) fn valid(self)->bool{(0..crate::chunk::WORLD_HEIGHT).contains(&self.pos.y)}
    pub(crate) fn key(self)->(u8,i32,i32,i32){(self.dimension.id(),self.pos.x,self.pos.y,self.pos.z)}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Record {pub stack:ItemStack,pub ticks:u32,pub playing:bool}
impl Record {
    pub(crate) fn valid(self)->bool {
        #[cfg(feature="qa-item-components-live")]
        if !self.stack.components.is_empty(){return false;}
        disc_name(self.stack.item).is_some()&&self.stack.count==1
            && self.stack.durability.is_none()&&self.stack.shulker_box.is_none()&&self.stack.hive_payload.is_none()&&self.stack.fish_bucket_health.is_none()
            && self.stack.name.is_none_or(|n|!n.is_empty())
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Playback {
    Started{anchor:Anchor,disc:ItemId},
    /// Entrou novamente no escopo de um registro já em andamento.
    /// O transporte decide política de áudio; NÃO é uma nova inserção.
    Resumed{anchor:Anchor,disc:ItemId,elapsed_ticks:u32},
    Stopped{anchor:Anchor,disc:ItemId},
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Ejected {pub stack:ItemStack,pub playback:Option<Playback>}

/// Um registro apenas por jukebox ocupada. Discos armazenados são
/// ejetáveis mesmo quando a fonte de dados local sumir; não começar
/// um som falso e não avançar um relógio sem duração verificável.
#[derive(Clone,Debug,Default)]
pub struct Jukeboxes {pub(crate) occupied:HashMap<Anchor,Record>}
impl Jukeboxes {
    pub fn record(&self,a:Anchor)->Option<Record>{self.occupied.get(&a).copied()}
    pub fn len(&self)->usize{self.occupied.len()}
    pub fn is_empty(&self)->bool{self.occupied.is_empty()}
    fn insert(&mut self,a:Anchor,slot:&mut Option<ItemStack>,catalog:&SongCatalog,consume:bool)->Option<Playback>{
        let stack=(*slot)?;
        let record=Record{stack,ticks:0,playing:true};
        if !a.valid()||!record.valid()||catalog.get(stack.item).is_none()||self.occupied.contains_key(&a){return None;}
        self.occupied.insert(a,record);
        if consume {*slot=None;}
        Some(Playback::Started{anchor:a,disc:stack.item})
    }
    pub fn insert_player(&mut self,a:Anchor,slot:&mut Option<ItemStack>,catalog:&SongCatalog,mode:GameMode)->Option<Playback>{
        self.insert(a,slot,catalog,!mode.is_creative())
    }
    /// Mesma transação atômica de destino para funil ou ejetor: só uma
    /// pilha de disco unitária, sem perda no retorno de destino ocupado.
    pub fn insert_automation(&mut self,a:Anchor,slot:&mut Option<ItemStack>,catalog:&SongCatalog)->Option<Playback>{
        self.insert(a,slot,catalog,true)
    }
    pub fn eject(&mut self,a:Anchor)->Option<Ejected>{
        let record=self.occupied.remove(&a)?;
        Some(Ejected{stack:record.stack,playback:record.playing.then_some(Playback::Stopped{anchor:a,disc:record.stack.item})})
    }
    /// Sem retirar enquanto toca, e sem destruir disco se o funil
    /// estiver cheio. O disco tem máximo 1, então só slot vazio serve.
    pub fn extract_automation(&mut self,a:Anchor,slots:&mut [Option<ItemStack>],catalog:&SongCatalog)->bool{
        let Some(record)=self.record(a)else{return false;};
        if record.playing||catalog.get(record.stack.item).is_none(){return false;}
        let Some(dest)=slots.iter_mut().find(|s|s.is_none())else{return false;};
        *dest=Some(record.stack);self.occupied.remove(&a);true
    }
    pub fn comparator(&self,a:Anchor,catalog:&SongCatalog)->u8{
        self.record(a).and_then(|r|catalog.get(r.stack.item)).map_or(0,|s|s.comparator_output)
    }
    pub fn redstone(&self,a:Anchor,catalog:&SongCatalog)->u8{
        self.record(a).filter(|r|r.playing&&catalog.get(r.stack.item).is_some()).map_or(0,|_|15)
    }
    /// Um game tick explícito. O chamador seleciona apenas a dimensão
    /// e chunks realmente ativos, não varrer o mundo nem o sistema de som.
    pub fn tick(&mut self,dimension:Dimension,catalog:&SongCatalog,active:impl Fn(IVec3)->bool)->Vec<Playback>{
        let mut stopped=Vec::new();
        for (&a,record) in &mut self.occupied {
            if a.dimension!=dimension||!active(a.pos)||!record.playing{continue;}
            let Some(song)=catalog.get(record.stack.item)else{continue;};
            record.ticks=record.ticks.saturating_add(1);
            if record.ticks>=song.duration_ticks(){
                record.playing=false;
                stopped.push(Playback::Stopped{anchor:a,disc:record.stack.item});
            }
        }
        stopped.sort_by_key(|event|match event {Playback::Started{anchor,..}|Playback::Resumed{anchor,..}|Playback::Stopped{anchor,..}=>anchor.key()});
        stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{ItemRegistry,ITEM_PLANKS,ITEM_SPRUCE_PLANKS};
    fn fixture()->SongCatalog{
        SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:synthetic_a","description":{"text":"fixture"},"length_in_seconds":2.5,"comparator_output":7}"#.to_vec()),
            ("13".into(),br#"{"sound_event":"qa:synthetic_b","description":"fixture","length_in_seconds":3,"comparator_output":2}"#.to_vec())])
    }
    fn stack(id:ItemId)->ItemStack{ItemStack::new(&ItemRegistry::default(),id,1)}
    fn anchor(dim:Dimension,x:i32)->Anchor{Anchor{dimension:dim,pos:IVec3::new(x,64,0)}}
    #[test]
    fn catalogo_local_ids_sem_fallback(){
        assert_eq!(disc_id("13"),Some(ItemId(744)));assert_eq!(disc_id("precipice"),Some(ItemId(762)));
        assert!(disc_name(ItemId(763)).is_none());assert!(disc_id("tears").is_none());
        let c=fixture();let cat=c.get(disc_id("cat").unwrap()).unwrap();
        assert_eq!((cat.duration_ticks(),cat.comparator_output),(50,7));assert_eq!(cat.sound_event,"qa:synthetic_a");
        assert!(c.get(disc_id("wait").unwrap()).is_none());
        let malformed=[
            ("cat".to_string(),br#"{"sound_event":"qa:x","length_in_seconds":12,"comparator_output":3}"#.to_vec()),
            ("13".to_string(),br#"{"sound_event":"qa:x","description":"x","length_in_seconds":0,"comparator_output":3}"#.to_vec()),
            ("wait".to_string(),br#"{"sound_event":"qa:x","description":"x","length_in_seconds":12,"comparator_output":16}"#.to_vec()),
            ("ward".to_string(),br#"{"sound_event":"../x","description":"x","length_in_seconds":12,"comparator_output":3}"#.to_vec()),
        ];
        let m=SongCatalog::from_local(&malformed);assert!(m.is_empty());assert_eq!(m.rejected,4);
    }
    #[test]
    fn catalogo_forma_real_do_jar_vanilla_insere_e_toca(){
        // Forma que o jar Java 1.21.1 realmente traz em
        // data/minecraft/jukebox_song/*.json: sound_event é OBJETO
        // {sound_id, range}, não string. Com o parser só aceitando
        // string, o catálogo vinha vazio da instalação real e o
        // clique com o disco não inseria nada (defeito Geral 24).
        let files:Vec<(String,Vec<u8>)>=DISC_NAMES.iter().enumerate().map(|(i,name)|{
            (name.to_string(),format!(
                r#"{{"comparator_output":{},"description":{{"translate":"jukebox_song.minecraft.{name}"}},"length_in_seconds":{}.0,"sound_event":{{"range":64.0,"sound_id":"minecraft:music_disc.{name}"}}}}"#,
                i%16,i+2).into_bytes())
        }).collect();
        let c=SongCatalog::from_local(&files);
        assert_eq!((c.len(),c.rejected),(19,0));
        let cat=c.get(disc_id("cat").unwrap()).unwrap();
        assert_eq!(cat.sound_event,"minecraft:music_disc.cat");
        assert_eq!((cat.duration_ticks(),cat.comparator_output),(60,1));
        // O fluxo do clique: inserir consome o disco e começa a tocar.
        let a=anchor(Dimension::Overworld,0);
        let mut boxes=Jukeboxes::default();
        let mut slot=Some(stack(disc_id("cat").unwrap()));
        assert_eq!(boxes.insert_player(a,&mut slot,&c,GameMode::Survival),
            Some(Playback::Started{anchor:a,disc:disc_id("cat").unwrap()}));
        assert!(slot.is_none());
        assert!(boxes.record(a).unwrap().playing);
        // Objeto sem sound_id, range inválido ou chave duplicada
        // continua rejeitado; forma string (datapack) continua válida.
        let malformed=[
            ("cat".to_string(),br#"{"sound_event":{"range":64.0},"description":"x","length_in_seconds":12,"comparator_output":3}"#.to_vec()),
            ("13".to_string(),br#"{"sound_event":{"range":0,"sound_id":"minecraft:music_disc.13"},"description":"x","length_in_seconds":12,"comparator_output":3}"#.to_vec()),
            ("wait".to_string(),br#"{"sound_event":{"sound_id":"minecraft:music_disc.wait","sound_id":"minecraft:music_disc.cat"},"description":"x","length_in_seconds":12,"comparator_output":3}"#.to_vec()),
        ];
        let m=SongCatalog::from_local(&malformed);assert!(m.is_empty());assert_eq!(m.rejected,3);
        println!("JUKEBOX_VANILLA_JAR_FORM_OK discs=19 rejected=0 insert=1 playing=1 malformed=3");
    }
    #[test]
    fn receita_planks_misturadas(){
        let mut grid=[Some(ITEM_PLANKS);9];grid[4]=Some(ITEM_DIAMOND);grid[0]=Some(ITEM_SPRUCE_PLANKS);
        let plank=|i|matches!(i,ITEM_PLANKS|ITEM_SPRUCE_PLANKS);
        assert!(recipe_matches(&grid,plank));grid[7]=None;assert!(!recipe_matches(&grid,plank));
    }
    #[test]
    fn insercao_relogio_comparador_hopper_dropper_sem_duplicar(){
        let c=fixture();let a=anchor(Dimension::Overworld,0);let b=anchor(Dimension::Final,0);
        let mut boxes=Jukeboxes::default();let cat=disc_id("cat").unwrap();let other=disc_id("13").unwrap();
        let mut slot=Some(stack(cat));let mut dropper=Some(stack(other));let mut target=[None;5];
        assert_eq!(boxes.insert_player(a,&mut slot,&c,GameMode::Survival),Some(Playback::Started{anchor:a,disc:cat}));
        assert!(slot.is_none());assert_eq!(boxes.comparator(a,&c),7);assert_eq!(boxes.redstone(a,&c),15);
        assert!(boxes.insert_automation(a,&mut dropper,&c).is_none());assert_eq!(dropper,Some(stack(other)));
        assert!(!boxes.extract_automation(a,&mut target,&c));
        assert!(boxes.insert_automation(b,&mut dropper,&c).is_some());assert!(dropper.is_none());
        for _ in 0..49 {assert!(boxes.tick(Dimension::Overworld,&c,|_|true).is_empty());}
        assert_eq!(boxes.record(a).unwrap().ticks,49);assert_eq!(boxes.record(b).unwrap().ticks,0);
        assert!(boxes.tick(Dimension::Overworld,&c,|_|false).is_empty());
        assert_eq!(boxes.tick(Dimension::Overworld,&c,|_|true),vec![Playback::Stopped{anchor:a,disc:cat}]);
        assert_eq!(boxes.redstone(a,&c),0);assert_eq!(boxes.comparator(a,&c),7);
        let mut full=[Some(stack(other));5];assert!(!boxes.extract_automation(a,&mut full,&c));assert!(boxes.record(a).is_some());
        assert!(boxes.extract_automation(a,&mut target,&c));assert!(!boxes.extract_automation(a,&mut target,&c));assert_eq!(target[0],Some(stack(cat)));assert_eq!(boxes.comparator(a,&c),0);
        assert!(boxes.eject(b).unwrap().playback.is_some());assert!(boxes.eject(b).is_none());
        println!("JUKEBOX_CORE_OK ticks=50 inventory=1 occupied=0 duplicate=0");
    }
    #[test]
    fn dados_ausentes_preservam_disco_e_relogio(){
        let c=fixture();let absent=SongCatalog::default();let a=anchor(Dimension::Overworld,1);
        let mut boxes=Jukeboxes::default();let mut slot=Some(stack(disc_id("cat").unwrap()));
        assert!(boxes.insert_automation(a,&mut slot,&absent).is_none());
        assert!(boxes.insert_automation(a,&mut slot,&c).is_some());
        boxes.tick(Dimension::Overworld,&absent,|_|true);assert_eq!(boxes.record(a).unwrap().ticks,0);
        assert_eq!((boxes.redstone(a,&absent),boxes.comparator(a,&absent)),(0,0));
        assert!(boxes.eject(a).is_some());
    }
}

#[cfg(all(test,feature="experimental-jukebox"))]
#[test]
fn registro_opt_in_receita_real_e_ids_reservados(){
    use crate::{block::{BlockId,BlockRegistry,AIR},item::{ItemRegistry,ITEM_PLANKS,ITEM_SPRUCE_PLANKS},
        crafting::{recipes,find_recipe},vanilla_loot::block_vanilla_id};
    let items=ItemRegistry::new();let blocks=BlockRegistry::new();
    assert_eq!(items.get(JUKEBOX_ITEM).unwrap().places,Some(JUKEBOX_BLOCK));
    assert!(blocks.get(JUKEBOX_BLOCK).solid&&blocks.get(JUKEBOX_BLOCK).opaque);
    assert_eq!(block_vanilla_id(JUKEBOX_BLOCK),Some("jukebox"));
    for id in 632..634 {assert_eq!(blocks.get(BlockId(id)),blocks.get(AIR));}
    for id in 646..649 {assert_eq!(crate::block::chain_axis(BlockId(id)),Some((id-646) as u8));}
    for id in crate::observer::FIRST.0..=crate::observer::LAST.0{
        assert_eq!(blocks.get(BlockId(id)).drop,Some((crate::item::ITEM_OBSERVER,1,1)));
    }
    assert_eq!(blocks.get(crate::block::HONEYCOMB_BLOCK).drop,Some((crate::item::ITEM_HONEYCOMB_BLOCK,1,1)));
    for id in 728..740 {assert!(items.get(ItemId(id)).is_none());}
    assert!(items.get(crate::item::ITEM_HONEY_BLOCK).is_some());assert!(items.get(crate::item::ITEM_CHAIN).is_some());
    assert!(items.get(crate::item::ITEM_OBSERVER).is_some());assert!(items.get(crate::item::ITEM_PAINTING).is_some());
    assert_eq!(crate::texture::TILE_JUKEBOX_SIDE,crate::texture::TILE_WOLF_SHEET+3);
    for id in DISC_FIRST..=DISC_LAST{
        let d=items.get(ItemId(id)).unwrap();assert_eq!(d.max_stack,1);assert!(d.places.is_none());
    }
    assert!(items.get(ItemId(763)).is_none());
    let recipes=recipes();let mut grid=[Some(ITEM_PLANKS);9];grid[0]=Some(ITEM_SPRUCE_PLANKS);grid[8]=Some(ITEM_SPRUCE_PLANKS);grid[4]=Some(ITEM_DIAMOND);
    assert_eq!(find_recipe(&recipes,&grid,3,3).unwrap().output,JUKEBOX_ITEM);
    grid[8]=None;assert!(find_recipe(&recipes,&grid,3,3).is_none());
    println!("JUKEBOX_REGISTRY_OK block=649 item=743 discs=19 reserved_blocks=2 reserved_items=12 observer=12 prior_atlas=1 mixed_planks=1");
}

#[cfg(all(test,feature="experimental-jukebox"))]
#[test]
fn world_jukebox_automacao_comparador_e_sinal_real(){
    use crate::{world::World,block::{STONE,comparator_block,comparator_state},redstone::{Redstone,power_at},item::ItemRegistry};
    use std::collections::HashMap;
    let mut w=World::new(0);let mut redstone=Redstone::new();let items=ItemRegistry::new();
    let at=IVec3::new(8,180,8);let comp=at+IVec3::new(1,0,0);let down=IVec3::new(0,-1,0);
    for y in 0..=1 {for z in -1..=1 {for x in -1..=3{
        w.set_block_quiet(at+IVec3::new(x,y,z),crate::block::AIR);
    }}}
    w.set_block_quiet(at+down,STONE);w.set_block_quiet(comp+down,STONE);
    w.set_block_quiet(at,JUKEBOX_BLOCK);w.set_block_quiet(comp,comparator_block(2,false,0));
    w.set_jukebox_catalog(&SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:a","description":"fixture","length_in_seconds":1,"comparator_output":6}"#.to_vec())]));
    let disc=ItemStack::new(&items,disc_id("cat").unwrap(),1);
    let mut source=Some(disc);let mut target=[None;5];
    assert!(w.jukebox_automation_insert(at+down,&mut source).is_none());assert_eq!(source,Some(disc));
    assert!(w.jukebox_automation_insert(at,&mut source).is_some());assert!(source.is_none());
    assert!(!w.jukebox_automation_extract(at,&mut target));
    redstone.notify(at);redstone.notify(comp);
    let mut step=|w:&mut World,n|{for _ in 0..n{redstone.tick_for_containers(w,0.05,&HashMap::new(),&HashMap::new(),&items);} };
    step(&mut w,5);
    assert_eq!(comparator_state(w.get_block(comp)).unwrap().output,6);
    assert_eq!(power_at(&w,at+IVec3::new(-1,0,0)),15);
    for _ in 0..20 {w.tick_jukeboxes(|_|true);}
    assert_eq!(w.jukebox_redstone(at),0);
    assert!(w.jukebox_automation_extract(at,&mut target));assert_eq!(target[0],Some(disc));
    assert!(!w.jukebox_automation_extract(at,&mut target));
    // A operação de extração notifica vizinhos pelo consumidor real.
    drop(step);redstone.notify(at);for _ in 0..5{redstone.tick_for_containers(&mut w,0.05,&HashMap::new(),&HashMap::new(),&items);}
    assert_eq!(comparator_state(w.get_block(comp)).unwrap().output,0);
    println!("JUKEBOX_WORLD_OK source=1 dest=1 comparator=6 final=0 redstone=15");
}
