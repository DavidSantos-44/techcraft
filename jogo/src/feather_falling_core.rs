//! Test-only evidence reader for Java 1.21.1 data-driven Feather Falling.
//! No item registry, EnchantSet, live damage or save format is changed.
use std::{collections::BTreeSet,path::{Path,PathBuf}};
use crate::{vanilla_data::{Json,parse_json},enchant::EnchantSet,item::{ItemStack,ItemRegistry,ArmorSlot,ITEM_IRON_BOOTS,ITEM_ENCHANTED_BOOK,ITEM_BOOK,ItemName}};
const MAX_FILE:u64=32*1024;
const MAX_TAGS:usize=64;
const FALLING_ID:&str="minecraft:is_fall";
const BYPASS_ID:&str="minecraft:bypasses_enchantments";
const FOOT_ID:&str="minecraft:enchantable/foot_armor";
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Level(u8);
impl Level{
    pub fn new(value:u8)->Option<Self>{(1..=4).contains(&value).then_some(Self(value))}
    pub fn get(self)->u8{self.0}
    pub fn merge(self,other:Self)->Self{Self(if self==other{(self.0+1).min(4)}else{self.0.max(other.0)})}
}
#[derive(Clone,Debug)]
pub struct Profile{
    weight:u16, min:Cost,max:Cost,anvil_cost:u16,
    foot:BTreeSet<String>,
    fall:BTreeSet<String>,
    bypass:BTreeSet<String>,
}
fn fields(obj:&Json,expected:&[&str])->bool{
    let Some(rows)=obj.as_obj()else{return false;};
    rows.len()==expected.len()&&expected.iter().all(|k|rows.iter().filter(|(n,_)|n.as_str()==*k).count()==1)
}
fn one_string(obj:&Json,expected:&str)->bool{
    obj.as_arr().is_some_and(|a|a.len()==1&&a[0].as_str()==Some(expected))
}
#[derive(Clone,Copy,Debug)]
struct Cost{base:u16,step:u16}
fn exact_u16(n:&Json,min:u16,max:u16)->Option<u16>{
    let n=n.as_f64()?;
    (n.is_finite()&&n.fract()==0.&&(f64::from(min)..=f64::from(max)).contains(&n)).then_some(n as u16)
}
impl Cost{
    fn parse(j:&Json)->Option<Self>{
        if !fields(j,&["base","per_level_above_first"]){return None;}
        Some(Self{base:exact_u16(j.get("base")?,1,1024)?,step:exact_u16(j.get("per_level_above_first")?,0,1024)?})
    }
    fn at(self,l:Level)->u32{u32::from(self.base)+u32::from(self.step)*u32::from(l.get()-1)}
}
fn id_path(id:&str)->Option<&str>{
    let value=id.strip_prefix("minecraft:")?;
    if value.split('/').any(|s|s.is_empty()||s.bytes().any(|b|!(b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_'||b==b'-'))){return None;}
    Some(value)
}
fn linked(m:&std::fs::Metadata)->bool{
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;m.file_type().is_symlink()||m.file_attributes()&0x400!=0}
    #[cfg(not(windows))]{m.file_type().is_symlink()}
}
fn json_file(root:&Path,relative:&Path)->Option<Json>{
    // Only explicit disposable/local directories. Reject symlinks along
    // every relative component and cap input before reading.
    let mut cursor=root.to_path_buf();let root_meta=cursor.symlink_metadata().ok()?;
    if !root_meta.is_dir()||linked(&root_meta){return None;}
    for component in relative.components(){
        let std::path::Component::Normal(name)=component else{return None;};cursor.push(name);
        let m=cursor.symlink_metadata().ok()?;if linked(&m){return None;}
    }
    let m=cursor.symlink_metadata().ok()?;if !m.is_file()||m.len()>MAX_FILE{return None;}
    let bytes=std::fs::read(cursor).ok()?;if bytes.len()as u64>MAX_FILE{return None;}
    parse_json(&bytes).ok()
}
fn tag(read:&mut impl FnMut(&str)->Option<Json>,kind:&str,id:&str)->Option<BTreeSet<String>>{
    fn visit(read:&mut impl FnMut(&str)->Option<Json>,kind:&str,id:&str,stack:&mut Vec<String>,budget:&mut usize,out:&mut BTreeSet<String>)->Option<()>{
        let name=id_path(id)?;if stack.len()>=8||stack.iter().any(|x|x==id)||*budget>=MAX_TAGS{return None;}
        *budget+=1;stack.push(id.to_owned());
        let path=format!("data/minecraft/tags/{kind}/{name}.json");
        let json=read(&path)?;
        let rows=json.as_obj()?;
        if rows.iter().any(|(n,_)|n!="values"&&n!="replace")||rows.iter().filter(|(n,_)|n=="values").count()!=1
            ||rows.iter().filter(|(n,_)|n=="replace").count()>1{return None;}
        if let Some(replace)=json.get("replace"){if !matches!(replace,Json::Bool(_)){return None;}}
        for value in json.get("values")?.as_arr()?{
            let v=value.as_str()?;
            if let Some(child)=v.strip_prefix('#'){visit(read,kind,child,stack,budget,out)?;}
            else{id_path(v)?;out.insert(v.to_owned());if out.len()>256{return None;}}
        }
        stack.pop();Some(())
    }
    let mut out=BTreeSet::new();visit(read,kind,id,&mut vec![],&mut 0,&mut out)?;Some(out)
}
impl Profile{
    /// Reads only the relevant data files, plus the version id, from a
    /// caller-provided local data directory. No network or JAR extraction.
    /// A synthetic fixture can represent the schema but is not provenance.
    pub fn from_local(root:&Path)->Option<Self>{Self::from_reader(|relative|json_file(root,Path::new(relative)))}
    /// Reader supplied by the existing local-data loader, not a network path.
    pub(crate) fn from_reader(mut read:impl FnMut(&str)->Option<Json>)->Option<Self>{
        let version=read("version.json")?;
        if version.as_obj()?.iter().filter(|(key,_)|key=="id").count()!=1||version.get("id")?.as_str()? != "1.21.1"{return None;}
        let json=read("data/minecraft/enchantment/feather_falling.json")?;
        let rows=json.as_obj()?;let allowed=["description","max_level","supported_items","primary_items","slots","effects","weight","min_cost","max_cost","anvil_cost","exclusive_set"];
        if rows.iter().any(|(key,_)|!allowed.contains(&key.as_str())||rows.iter().filter(|(k,_)|k==key).count()!=1){return None;}
        if !fields(json.get("description")?,&["translate"])||json.get("description")?.get("translate")?.as_str()? != "enchantment.minecraft.feather_falling"
            ||json.get("max_level")?.as_f64()?!=4.
            ||json.get("supported_items")?.as_str()?!=format!("#{FOOT_ID}")
            ||!one_string(json.get("slots")?,"feet"){return None;}
        if let Some(primary)=json.get("primary_items"){if primary.as_str()?!=format!("#{FOOT_ID}"){return None;}}
        if let Some(exclusive)=json.get("exclusive_set"){if !exclusive.as_arr().is_some_and(|a|a.is_empty()){return None;}} // no unproved conflicts
        let effects=json.get("effects")?;if !fields(effects,&["minecraft:damage_protection"]){return None;}
        let rows=effects.get("minecraft:damage_protection")?.as_arr()?;if rows.len()!=1{return None;}
        let row=&rows[0];if !fields(row,&["effect","requirements"]){return None;}
        let effect=row.get("effect")?;
        if !fields(effect,&["type","value"])||effect.get("type")?.as_str()? != "minecraft:add"{return None;}
        let value=effect.get("value")?;
        if !fields(value,&["type","base","per_level_above_first"])||value.get("type")?.as_str()? != "minecraft:linear"{return None;}
        // Root's fall solver owns EPF and damage ordering. Refuse a data
        // definition which does not match its already-audited 3/level.
        if value.get("base")?.as_f64()?!=3.||value.get("per_level_above_first")?.as_f64()?!=3.{return None;}
        let weight=exact_u16(json.get("weight")?,1,1024)?;
        let min=Cost::parse(json.get("min_cost")?)?;let max=Cost::parse(json.get("max_cost")?)?;
        let anvil_cost=exact_u16(json.get("anvil_cost")?,1,1024)?;
        if (1..=4).map(|i|Level::new(i).unwrap()).any(|l|min.at(l)>max.at(l)){return None;}
        let req=row.get("requirements")?;
        if !fields(req,&["condition","predicate"])||req.get("condition")?.as_str()? != "minecraft:damage_source_properties"{return None;}
        let pred=req.get("predicate")?;if !fields(pred,&["tags"]){return None;}
        let tags=pred.get("tags")?.as_arr()?;if tags.len()!=1||!fields(&tags[0],&["id","expected"]){return None;}
        if tags[0].get("id")?.as_str()? != FALLING_ID||!matches!(tags[0].get("expected")?,Json::Bool(true)){return None;}
        let foot=tag(&mut read,"item",FOOT_ID)?;let fall=tag(&mut read,"damage_type",FALLING_ID)?;let bypass=tag(&mut read,"damage_type",BYPASS_ID)?;
        if !foot.contains("minecraft:iron_boots")||!fall.contains("minecraft:fall"){return None;}
        let table=tag(&mut read,"enchantment","minecraft:in_enchanting_table")?;
        if !table.contains("minecraft:feather_falling"){return None;}
        Some(Self{weight,min,max,anvil_cost,foot,fall,bypass})
    }
    /// Only the currently represented vanilla iron boots may equip.
    /// Name, existing enchantments and wear remain untouched in the stack.
    pub fn eligible_boots(&self,stack:ItemStack,slot:ArmorSlot,items:&ItemRegistry)->bool{
        slot==ArmorSlot::Boots&&stack.item==ITEM_IRON_BOOTS&&self.foot.contains("minecraft:iron_boots")
            &&items.get(stack.item).and_then(|d|d.armor).is_some_and(|a|a.slot==ArmorSlot::Boots)
            &&crate::item::persistable_stack(stack,items)
    }
    pub fn eligible_book(&self,stack:ItemStack,items:&ItemRegistry)->bool{
        stack.item==ITEM_ENCHANTED_BOOK&&stack.count==1&&stack.durability.is_none()
            &&crate::item::persistable_stack(stack,items)
    }
    pub fn fall_source_eligible(&self,source:&str)->bool{self.fall.contains(source)&&!self.bypass.contains(source)}
    /// Candidate selection after caller supplies Java modified enchanting
    /// power. Highest fitting level, with local weight. Not a RNG roll.
    pub fn candidate(&self,input:Identity,power:u32,items:&ItemRegistry)->Option<Candidate>{
        if !input.table_eligible(self,items){return None;}
        let level=(1..=4).rev().filter_map(Level::new).find(|&l|(self.min.at(l)..=self.max.at(l)).contains(&power))?;
        Some(Candidate{level,weight:self.weight})
    }
    pub fn apply_table_candidate(&self,input:Identity,power:u32,chosen:Candidate,items:&ItemRegistry)->Option<Identity>{
        if self.candidate(input,power,items)?!=chosen{return None;}
        let stack=if input.stack.item==ITEM_BOOK {ItemStack::new(items,ITEM_ENCHANTED_BOOK,1)}else{input.stack};
        Some(Identity{stack,feather:Some(chosen.level)})
    }
    /// Narrow book-only anvil preview. Caller handles previous work,
    /// XP, renaming, actual debit; no hidden mutation or duplicate cost.
    pub fn anvil_book_preview(&self,left:Identity,right:Identity,items:&ItemRegistry)->Option<AnvilResult>{
        if !(self.eligible_boots(left.stack,ArmorSlot::Boots,items)||self.eligible_book(left.stack,items))
            ||!self.eligible_book(right.stack,items)||!right.stack.enchants.is_empty()||right.stack.name.is_some(){return None;}
        let donor=right.feather?;let level=left.feather.map_or(donor,|l|l.merge(donor));
        if left.feather==Some(level){return None;}
        Some(AnvilResult{output:Identity{stack:left.stack,feather:Some(level)}, enchantment_levels:u32::from((self.anvil_cost/2).max(1))*u32::from(level.get()),right_consumed:1})
    }

}
/// Candidate sidecar row only (not a DVXL envelope or live ItemStack).
/// Existing packed six-nibble word remains canonical; seventh level is
/// separate, explicit and rejects invalid input. V120 would need full
/// all-carrier claims before integration; no save version registered now.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SeparateLevelWord{pub legacy:EnchantSet,pub feather:Level}
impl SeparateLevelWord{
    pub fn encode(self)->[u8;5]{
        let [a,b,c,d]=self.legacy.pack().to_le_bytes();[a,b,c,d,self.feather.0]
    }
    pub fn decode(bytes:&[u8])->Option<Self>{
        if bytes.len()!=5{return None;}
        let raw=u32::from_le_bytes(bytes[..4].try_into().ok()?);let legacy=EnchantSet::unpack(raw);
        if legacy.pack()!=raw{return None;}
        Some(Self{legacy,feather:Level::new(bytes[4])?})
    }
}


#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Candidate{pub level:Level,pub weight:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Identity{pub stack:ItemStack,pub feather:Option<Level>}
impl Identity{
    fn table_eligible(self,p:&Profile,items:&ItemRegistry)->bool{
        self.feather.is_none()&&self.stack.enchants.is_empty()&&self.stack.count==1&&
            (p.eligible_boots(self.stack,ArmorSlot::Boots,items)
             ||self.stack.item==ITEM_BOOK&&self.stack.name.is_none()&&crate::item::persistable_stack(self.stack,items))
    }
    /// Explicit standalone row, NOT native DVXL/V120. Canonical item,
    /// wear, existing six-bit-nibble word, feather level, and name.
    pub fn encode_candidate_record(self,p:&Profile,items:&ItemRegistry)->Option<Vec<u8>>{
        let level=self.feather?;
        if !(p.eligible_boots(self.stack,ArmorSlot::Boots,items)||p.eligible_book(self.stack,items)){return None;}
        let name=self.stack.name.as_ref().map_or("",|n|n.as_str()).as_bytes();
        let mut out=b"FFL1".to_vec();out.extend_from_slice(&self.stack.item.0.to_le_bytes());
        out.extend_from_slice(&self.stack.durability.unwrap_or(u16::MAX).to_le_bytes());
        out.extend_from_slice(&SeparateLevelWord{legacy:self.stack.enchants,feather:level}.encode());
        out.push(u8::try_from(name.len()).ok()?);out.extend_from_slice(name);Some(out)
    }
    pub fn decode_candidate_record(bytes:&[u8],p:&Profile,items:&ItemRegistry)->Option<Self>{
        if bytes.len()<14||&bytes[..4]!=b"FFL1"||bytes.len()!=14+usize::from(bytes[13]){return None;}
        let item=crate::item::ItemId(u16::from_le_bytes(bytes[4..6].try_into().ok()?));
        let wear=u16::from_le_bytes(bytes[6..8].try_into().ok()?);
        let word=SeparateLevelWord::decode(&bytes[8..13])?;
        let name_text=std::str::from_utf8(&bytes[14..]).ok()?;
        let name=if name_text.is_empty(){None}else{let n=ItemName::new(name_text)?;if n.as_str()!=name_text{return None;}Some(n)};
        let stack=ItemStack{durability:(wear!=u16::MAX).then_some(wear),name,enchants:word.legacy,..ItemStack::new(items,item,1)};
        let id=Self{stack,feather:Some(word.feather)};
        (id.encode_candidate_record(p,items)?.as_slice()==bytes).then_some(id)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct AnvilResult{pub output:Identity,pub enchantment_levels:u32,pub right_consumed:u8}

#[cfg(test)]
const ENCHANT:&str=r##"{
      "description":{"translate":"enchantment.minecraft.feather_falling"},
      "max_level":4,"supported_items":"#minecraft:enchantable/foot_armor","slots":["feet"],
      "weight":5,"anvil_cost":2,"min_cost":{"base":5,"per_level_above_first":6},"max_cost":{"base":11,"per_level_above_first":6},
      "effects":{"minecraft:damage_protection":[
        {"effect":{"type":"minecraft:add","value":{"type":"minecraft:linear","base":3,"per_level_above_first":3}},
         "requirements":{"condition":"minecraft:damage_source_properties","predicate":{"tags":[{"id":"minecraft:is_fall","expected":true}]}}}
      ]}
    }"##;

/// Synthetic fixture only: shared by source, identity and App assertions.
#[cfg(test)]
pub(crate) fn synthetic_files()->[(&'static str,&'static str);8]{
    [
            ("version.json",r#"{"id":"1.21.1"}"#),("data/minecraft/enchantment/feather_falling.json",ENCHANT),
            ("data/minecraft/tags/item/enchantable/foot_armor.json",r##"{"values":["#minecraft:enchantable/boots_fixture"]}"##),
            ("data/minecraft/tags/item/enchantable/boots_fixture.json",r#"{"values":["minecraft:iron_boots","minecraft:diamond_boots"]}"#),
            ("data/minecraft/tags/damage_type/is_fall.json",r##"{"values":["#minecraft:fall_fixture","minecraft:fixture_bypass_fall"]}"##),
            ("data/minecraft/tags/damage_type/fall_fixture.json",r#"{"values":["minecraft:fall"]}"#),
            ("data/minecraft/tags/damage_type/bypasses_enchantments.json",r#"{"values":["minecraft:fixture_bypass_fall"]}"#),
            ("data/minecraft/tags/enchantment/in_enchanting_table.json",r#"{"values":["minecraft:feather_falling"]}"#)
    ]
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::{enchant::Enchantment,item::{ITEM_IRON_HELMET,ITEM_STONE}};
    // Minimal stored ZIP only for synthetic fixture. Standard local
    // header, central directory and CRC; never a Minecraft resource.
    fn stored_zip(files:&[(&str,&str)])->Vec<u8>{
        fn u16(out:&mut Vec<u8>,n:u16){out.extend_from_slice(&n.to_le_bytes());}
        fn u32(out:&mut Vec<u8>,n:u32){out.extend_from_slice(&n.to_le_bytes());}
        let(mut out,mut cd)=(vec![],vec![]);
        for (name,body) in files{
            let at=out.len()as u32;let len=body.len()as u32;let crc=crate::texpack::crc32(body.as_bytes());let n=name.len()as u16;
            u32(&mut out,0x04034b50);for x in [20,0,0,0,0]{u16(&mut out,x);}
            for x in [crc,len,len]{u32(&mut out,x);}u16(&mut out,n);u16(&mut out,0);
            out.extend_from_slice(name.as_bytes());out.extend_from_slice(body.as_bytes());
            u32(&mut cd,0x02014b50);for x in [20,20,0,0,0,0]{u16(&mut cd,x);}
            for x in [crc,len,len]{u32(&mut cd,x);}for x in [n,0,0,0,0]{u16(&mut cd,x);}
            u32(&mut cd,0);u32(&mut cd,at);cd.extend_from_slice(name.as_bytes());
        }
        let start=out.len()as u32;let size=cd.len()as u32;out.extend_from_slice(&cd);
        u32(&mut out,0x06054b50);for x in [0,0,files.len()as u16,files.len()as u16]{u16(&mut out,x);}
        u32(&mut out,size);u32(&mut out,start);u16(&mut out,0);out
    }
    #[test]
    fn feather_identity_local_selection_book_anvil_and_record(){
        let root=std::env::temp_dir().join(format!("tc-feather-id-{}",std::process::id()));
        std::fs::create_dir(&root).unwrap();
        struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
        let files=synthetic_files();
        for (name,text) in files{let path=root.join(name);std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(path,text).unwrap();}
        let p=Profile::from_local(&root).unwrap();let items=ItemRegistry::new();
        let archive=root.join("fixture.zip");let original=stored_zip(&files);std::fs::write(&archive,&original).unwrap();
        let zip=crate::vanilla_data::qa_feather_profile_from_local(&archive).unwrap();
        let folder=crate::vanilla_data::qa_feather_profile_from_local(&root).unwrap();
        let iron=Identity{stack:ItemStack::new(&items,ITEM_IRON_BOOTS,1),feather:None};
        for power in 0..=40{
            assert_eq!(zip.candidate(iron,power,&items),p.candidate(iron,power,&items));
            assert_eq!(folder.candidate(iron,power,&items),p.candidate(iron,power,&items));
        }
        assert_eq!(std::fs::read(&archive).unwrap(),original);
        let bad=root.join("bad.zip");
        let mut duplicate=files.to_vec();duplicate.push(files[1]);std::fs::write(&bad,stored_zip(&duplicate)).unwrap();
        assert!(crate::vanilla_data::qa_feather_profile_from_local(&bad).is_none());
        std::fs::write(&bad,stored_zip(&files[..7])).unwrap();assert!(crate::vanilla_data::qa_feather_profile_from_local(&bad).is_none());
        let mut corrupt=original.clone();let offset=30+files[0].0.len();corrupt[offset]^=1;
        std::fs::write(&bad,corrupt).unwrap();assert!(crate::vanilla_data::qa_feather_profile_from_local(&bad).is_none());
        println!("FEATHER_LOCAL_ZIP_OK synthetic=1 exact_candidates=41 directories=1 zip=1 duplicate_refused=1 missing_refused=1 crc_refused=1 source_unchanged=1");
        let plain=|id|Identity{stack:ItemStack::new(&items,id,1),feather:None};
        let boots=plain(ITEM_IRON_BOOTS);let book=plain(ITEM_BOOK);
        assert!(p.fall_source_eligible("minecraft:fall"));
        for source in ["minecraft:fixture_bypass_fall","minecraft:fire","minecraft:ender_pearl"]{assert!(!p.fall_source_eligible(source));}
        for (power,level) in [(5,1),(11,2),(17,3),(23,4),(29,4)]{
            let expected=Candidate{level:Level::new(level).unwrap(),weight:5};
            assert_eq!(p.candidate(boots,power,&items),Some(expected));
            assert_eq!(p.candidate(book,power,&items),Some(expected));
            let made=p.apply_table_candidate(book,power,expected,&items).unwrap();
            assert_eq!(made.stack.item,ITEM_ENCHANTED_BOOK);assert_eq!(made.feather,Some(expected.level));
            let made_boot=p.apply_table_candidate(boots,power,expected,&items).unwrap();assert_eq!(made_boot.stack,boots.stack);
            assert!(p.candidate(made_boot,power,&items).is_none());
        }
        for power in [0,4,30,100]{assert!(p.candidate(boots,power,&items).is_none());}
        for id in [ITEM_IRON_HELMET,ITEM_STONE,ITEM_ENCHANTED_BOOK]{assert!(p.candidate(plain(id),23,&items).is_none());}
        let candidate=p.candidate(book,23,&items).unwrap();assert!(p.apply_table_candidate(book,23,Candidate{weight:1,..candidate},&items).is_none());
        let mut named=boots;named.stack.name=ItemName::new("Passos QA");named.stack.durability=Some(70);
        named.stack.enchants.set(Enchantment::Protection,4);named.stack.enchants.set(Enchantment::Unbreaking,3);
        named.feather=Some(Level::new(2).unwrap());
        let donor=p.apply_table_candidate(book,11,p.candidate(book,11,&items).unwrap(),&items).unwrap();
        let res=p.anvil_book_preview(named,donor,&items).unwrap();
        assert_eq!(res.output.stack,named.stack);assert_eq!(res.output.feather.unwrap().get(),3);assert_eq!((res.enchantment_levels,res.right_consumed),(3,1));
        assert!(p.anvil_book_preview(plain(ITEM_IRON_HELMET),donor,&items).is_none());
        let highest=p.anvil_book_preview(res.output,p.apply_table_candidate(book,23,candidate,&items).unwrap(),&items).unwrap().output;
        assert_eq!(highest.feather.unwrap().get(),4);
        assert!(p.anvil_book_preview(highest,donor,&items).is_none());
        let mut multi=donor;multi.stack.enchants.set(Enchantment::Protection,1);assert!(p.anvil_book_preview(named,multi,&items).is_none());
        let book_merge=p.anvil_book_preview(donor,donor,&items).unwrap();assert_eq!(book_merge.output.feather.unwrap().get(),3);
        for (left,right) in (1..=4).flat_map(|l|(1..=4).map(move|r|(l,r))){
            assert_eq!(Level::new(left).unwrap().merge(Level::new(right).unwrap()).get(),if left==right{(left+1).min(4)}else{left.max(right)});
        }
        let legacy=named.stack.enchants.pack();
        assert_eq!(crate::enchant::ENCHANT_COUNT,6);
        assert_eq!(EnchantSet::unpack(legacy|0x0100_0000).pack(),legacy);
        for stack in [named,res.output,highest,donor,book_merge.output]{
            let row=stack.encode_candidate_record(&p,&items).unwrap();assert_eq!(Identity::decode_candidate_record(&row,&p,&items),Some(stack));
            assert_eq!(&row[8..12],&stack.stack.enchants.pack().to_le_bytes());
            let mut bad=row.clone();bad[11]|=1;assert!(Identity::decode_candidate_record(&bad,&p,&items).is_none());
            let mut bad=row.clone();bad[12]=5;assert!(Identity::decode_candidate_record(&bad,&p,&items).is_none());
            let mut bad=row.clone();bad.push(0);assert!(Identity::decode_candidate_record(&bad,&p,&items).is_none());
            assert!(Identity::decode_candidate_record(&row[..13],&p,&items).is_none());
        }
        assert!(Identity{stack:plain(ITEM_IRON_HELMET).stack,feather:Some(Level::new(1).unwrap())}.encode_candidate_record(&p,&items).is_none());
        let path=root.join(files[1].0);
        let changed=ENCHANT.replace("\"base\":5","\"base\":6");
        std::fs::write(&path,changed).unwrap();assert!(Profile::from_local(&root).unwrap().candidate(boots,5,&items).is_none());
        for changed in [ENCHANT.replace("\"feet\"","\"head\""),ENCHANT.replace("\"base\":3","\"base\":2"),ENCHANT.replace("\"max_level\":4","\"max_level\":5"),ENCHANT.replace("\"weight\":5","\"weight\":0")]{
            std::fs::write(&path,changed).unwrap();assert!(Profile::from_local(&root).is_none());
        }
        std::fs::write(path,ENCHANT).unwrap();
        std::fs::remove_file(root.join(files[7].0)).unwrap();assert!(Profile::from_local(&root).is_none());std::fs::write(root.join(files[7].0),files[7].1).unwrap();
        for (name,text) in files{assert_eq!(std::fs::read_to_string(root.join(name)).unwrap(),text);}
        println!("FEATHER_IDENTITY_OK local_files=8 synthetic=1 candidates=5 book=1 boots=1 anvil=1 merged16=1 left_exact=1 record=5 corrupt=20 legacy6=1 malformed=5 no_native_schema=1");
    }
}
