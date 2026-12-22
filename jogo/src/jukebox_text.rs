//! Bakes only the disc descriptions from local song components and the local
//! language table. No translation or fallback song title is embedded.
use crate::{item::ItemId,jukebox::{SongCatalog,DISC_FIRST,DISC_LABELS},vanilla_data::Json};
use std::collections::HashMap;
const MAX:usize=1024;
fn append(out:&mut String,s:&str)->Option<()>{
    if out.len().checked_add(s.len())?>MAX{return None;}
    out.push_str(s);Some(())
}
fn format_local(template:&str,args:&[String])->Option<String>{
    let mut result=String::new();let mut chars=template.chars().peekable();let mut seq=0;
    while let Some(c)=chars.next(){
        if c!='%' {append(&mut result,c.encode_utf8(&mut [0;4]))?;continue;}
        if chars.peek()==Some(&'%'){chars.next();append(&mut result,"%")?;continue;}
        let mut n=0usize;let mut explicit=false;
        while let Some(d)=chars.peek().and_then(|c|c.to_digit(10)){
            chars.next();n=n.checked_mul(10)?.checked_add(d as usize)?;explicit=true;
        }
        let i=if explicit{if chars.next()!=Some('$'){return None;}n.checked_sub(1)?}else{let i=seq;seq+=1;i};
        if chars.next()!=Some('s'){return None;}
        append(&mut result,args.get(i)?)?;
    }
    Some(result)
}
fn clean(s:&str)->Option<String>{
    let mut chars=s.chars();let mut out=String::new();
    while let Some(c)=chars.next(){if c=='§'{chars.next();}else if !c.is_control(){append(&mut out,c.encode_utf8(&mut [0;4]))?;}}
    let out=out.trim();(!out.is_empty()).then(||out.to_owned())
}
fn decode(j:&Json,lang:&HashMap<&str,&str>,depth:u8,budget:&mut usize)->Option<String>{
    if depth>8||*budget==0{return None;}*budget-=1;
    let mut out=String::new();
    match j{
        Json::Str(s)=>append(&mut out,s)?,
        Json::Arr(a)=>{if a.is_empty(){return None;}for c in a {append(&mut out,&decode(c,lang,depth+1,budget)?)?;}},
        Json::Obj(obj)=>{
            let mut keys=std::collections::HashSet::new();
            if !obj.iter().all(|(k,_)|keys.insert(k)){return None;}
            for unsupported in ["score","selector","nbt","keybind"]{if j.get(unsupported).is_some(){return None;}}
            match (j.get("text"),j.get("translate")){
                (Some(text),None)=>{if j.get("with").is_some(){return None;}append(&mut out,text.as_str()?)?;},
                (None,Some(key))=>{
                    let key=key.as_str()?;
                    let template=lang.get(key).copied().or_else(||j.get("fallback").and_then(Json::as_str))?;
                    let mut args=Vec::new();
                    if let Some(a)=j.get("with"){for c in a.as_arr()?{args.push(decode(c,lang,depth+1,budget)?);}}
                    append(&mut out,&format_local(template,&args)?)?;
                }
                _=>return None
            }
            if let Some(extra)=j.get("extra"){for c in extra.as_arr()?{append(&mut out,&decode(c,lang,depth+1,budget)?)?;}}
        }
        _=>return None
    }
    Some(out)
}
#[derive(Debug,Default)]
pub struct JukeboxTextCatalog{
    descriptions:[Option<String>;19],
    overlay:[Option<String>;19],
}
impl JukeboxTextCatalog{
    pub fn bake(songs:&SongCatalog,lang:&HashMap<&str,&str>)->Self{
        let mut result=Self::default();
        for i in 0..DISC_LABELS.len(){
            let Some(song)=songs.get(ItemId(DISC_FIRST+i as u16))else{continue;};
            let Some(desc)=decode(&song.description,lang,0,&mut 64).and_then(|s|clean(&s))else{continue;};
            if let Some(template)=lang.get("record.nowPlaying"){
                result.overlay[i]=format_local(template,std::slice::from_ref(&desc)).and_then(|s|clean(&s)).filter(|s|s.contains(&desc));
            }
            result.descriptions[i]=Some(desc);
        }
        result
    }
    fn index(item:ItemId)->Option<usize>{let i=item.0.checked_sub(DISC_FIRST)? as usize;(i<19).then_some(i)}
    pub fn description(&self,item:ItemId)->Option<&str>{self.descriptions[Self::index(item)?].as_deref()}
    pub fn description_for_label(&self,label:&str)->Option<&str>{self.descriptions[DISC_LABELS.iter().position(|n|*n==label)?].as_deref()}
    pub fn now_playing(&self,item:ItemId)->Option<&str>{self.overlay[Self::index(item)?].as_deref()}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn local_description_and_format_only(){
        let files=[("cat".into(),br#"{"sound_event":"test:one","length_in_seconds":1,"comparator_output":1,"description":{"translate":"fixture.title","with":[{"text":"Bass"}],"extra":[" / ",{"text":"Drum"}]}}"#.to_vec())];
        let songs=SongCatalog::from_local(&files);let id=crate::jukebox::disc_id("cat").unwrap();
        let lang=HashMap::from([("fixture.title","%1$s %%"),("record.nowPlaying","Fixture [%s]")]);
        let catalog=JukeboxTextCatalog::bake(&songs,&lang);
        assert_eq!(catalog.description(id),Some("Bass % / Drum"));
        assert_eq!(catalog.description_for_label("disco cat"),catalog.description(id));
        assert_eq!(catalog.now_playing(id),Some("Fixture [Bass % / Drum]"));
        assert_eq!(JukeboxTextCatalog::bake(&songs,&HashMap::new()).description(id),None);
        assert!(format_local("%2$s",&["x".into()]).is_none());
        assert!(format_local("%d",&["x".into()]).is_none());
        assert!(format_local(&"x".repeat(MAX+1),&[]).is_none());
        println!("JUKEBOX_LOCAL_TEXT_OK translated=1 positional=1 escaped=1 missing=1 malformed=3 fixture_only=1");
    }
}
