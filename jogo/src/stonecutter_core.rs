//! Test-only, no station registry or runtime UI. Java recipes imported
//! from the player's local data; exact represented pairs only, no alias.
use crate::item::*;
use crate::vanilla_data::Json;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Recipe{input:ItemId,output:ItemId,count:u8}
impl Recipe{
    pub fn stack(self,registry:&ItemRegistry)->ItemStack{ItemStack::new(registry,self.output,self.count)}

    pub fn from_java_json(json:&Json)->Option<Self>{
        if json.get("type")?.as_str()? != "minecraft:stonecutting"{return None;}
        let ingredient=json.get("ingredient")?;
        // Exact singleton ID, Java compact string or object, no tags or alternatives.
        let source=match ingredient{Json::Str(v)=>v.as_str(),Json::Obj(v) if v.len()==1&&v[0].0=="item"=>v[0].1.as_str()?,_=>return None};
        let result=json.get("result")?;
        let fields=result.as_obj()?;
        // NeoForge Java 1.21.1 ItemStack JSON count defaults to one.
        // Only these fields are allowed; components are not represented.
        if fields.len()>2||fields.iter().any(|(key,_)|key!="id"&&key!="count")
            ||fields.iter().filter(|(key,_)|key=="id").count()!=1
            ||fields.iter().filter(|(key,_)|key=="count").count()>1{return None;}
        let target=result.get("id")?.as_str()?;
        let count=match result.get("count"){Some(n)=>n.as_f64()?,None=>1.};
        let (input,output,expected)=match (source,target){
            ("minecraft:stone","minecraft:stone_bricks")=>(ITEM_STONE,ITEM_STONE_BRICKS,1),
            ("minecraft:cobblestone","minecraft:cobblestone_wall")=>(ITEM_COBBLESTONE,ITEM_COBBLESTONE_WALL,1),
            ("minecraft:end_stone","minecraft:end_stone_bricks")=>(ITEM_VOID_STONE,ITEM_END_STONE_BRICKS,1),
            ("minecraft:purpur_block","minecraft:purpur_pillar")=>(ITEM_PURPUR_BLOCK,ITEM_PURPUR_PILLAR,1),
            ("minecraft:purpur_block","minecraft:purpur_slab")=>(ITEM_PURPUR_BLOCK,ITEM_PURPUR_SLAB,2),
            ("minecraft:purpur_block","minecraft:purpur_stairs")=>(ITEM_PURPUR_BLOCK,ITEM_PURPUR_STAIRS,1),
            _=>return None,
        };
        if count!=f64::from(expected){return None;}
        Some(Self{input,output,count:expected})
    }
}
#[derive(Clone,Debug,Default)]
pub struct Catalog(Vec<Recipe>);
impl Catalog{
    pub fn is_empty(&self)->bool{self.0.is_empty()}
    pub fn insert(&mut self,row:Recipe){if !self.0.contains(&row){self.0.push(row);}}
    pub fn for_input(&self,input:Option<ItemStack>)->impl Iterator<Item=Recipe>+'_{
        self.0.iter().copied().filter(move|row|input.is_some_and(|s|s.item==row.input&&s.count>0&&s.durability.is_none()&&s.enchants.is_empty()&&s.name.is_none()&&s.trim.is_none()&&s.shulker_box.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()))
    }
}
#[derive(Default,Debug,PartialEq,Eq)]
pub struct Station{pub input:Option<ItemStack>,selected:Option<Recipe>}
impl Station{
    pub fn selected(&self)->Option<Recipe>{self.selected}
    pub fn reset_selection(&mut self){self.selected=None;}

    pub fn choose(&mut self,catalog:&Catalog,recipe:Recipe)->bool{
        if catalog.for_input(self.input).any(|r|r==recipe){self.selected=Some(recipe);true}else{false}
    }
    pub fn preview(&self,catalog:&Catalog,registry:&ItemRegistry)->Option<ItemStack>{
        let choice=self.selected?;
        if !catalog.for_input(self.input).any(|r|r==choice){return None;}
        let input=self.input?;
        if input.count>registry.max_stack(input.item)||registry.get(choice.output).is_none()||choice.count>registry.max_stack(choice.output){return None;}
        Some(ItemStack::new(registry,choice.output,choice.count))
    }
    fn debit(&mut self){let mut stack=self.input.expect("validated input");stack.count-=1;self.input=(stack.count!=0).then_some(stack);}
    pub fn take_cursor(&mut self,catalog:&Catalog,registry:&ItemRegistry,cursor:&mut Option<ItemStack>)->bool{
        let Some(out)=self.preview(catalog,registry)else{return false;};
        if let Some(dst)=cursor{
            if !dst.can_merge(&out,registry)||u16::from(dst.count)+u16::from(out.count)>u16::from(registry.max_stack(out.item)){return false;}
            dst.count+=out.count;
        }else{*cursor=Some(out);}
        self.debit();true
    }
    /// Atomic whole-unit transactions. Never debit the input for a partial
    /// output; return number of units, not count of output stack.
    pub fn shift_to_inventory(&mut self,catalog:&Catalog,registry:&ItemRegistry,inventory:&mut Inventory)->u8{
        let mut units=0;
        while let Some(out)=self.preview(catalog,registry){
            if inventory.room_for(&out,registry)!=out.count{break;}
            let mut next=inventory.clone();
            if next.add(out,registry).is_some(){break;}
            *inventory=next;self.debit();units+=1;
        }
        units
    }
    /// Caller owns the exact remainder (e.g. world drop on close). Preview
    /// is never materialized when closing; only the actual input returns.
    pub fn close(&mut self,registry:&ItemRegistry,inventory:&mut Inventory)->Option<ItemStack>{
        self.selected=None;self.input.take().and_then(|stack|inventory.add(stack,registry))
    }
}
#[cfg(test)]
mod tests{
    use super::*;use crate::vanilla_data::parse_json;
    fn row(a:&str,b:&str,n:u8)->Option<Recipe>{Recipe::from_java_json(&parse_json(format!(r#"{{"type":"minecraft:stonecutting","ingredient":{{"item":"minecraft:{a}"}},"result":{{"id":"minecraft:{b}","count":{n}}}}}"#).as_bytes()).unwrap())}
    #[test]
    fn stonecutter_core_exact_recipes_transactions_and_close(){
        let mut cat=Catalog::default();let r=ItemRegistry::new();
        for (a,b,n) in [("stone","stone_bricks",1),("cobblestone","cobblestone_wall",1),("end_stone","end_stone_bricks",1),("purpur_block","purpur_pillar",1),("purpur_block","purpur_slab",2),("purpur_block","purpur_stairs",1)]{let x=row(a,b,n).unwrap();cat.insert(x);cat.insert(x);}
        assert_eq!(cat.0.len(),6);
        let parse=|raw:&[u8]|Recipe::from_java_json(&parse_json(raw).unwrap());
        assert_eq!(parse(br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:stone"},"result":{"id":"minecraft:stone_bricks"}}"#),row("stone","stone_bricks",1));
        for raw in [br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab"}}"#.as_slice(),
            br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:stone"},"result":{"id":"minecraft:stone_bricks","components":{}}}"#.as_slice(),
            br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:stone"},"result":{"id":"minecraft:stone_bricks","count":"1"}}"#.as_slice()]{
            assert!(parse(raw).is_none());
        }
        for (a,b,n) in [("stone","smooth_stone_slab",2),("stone","stone_slab",2),("sandstone","sandstone_slab",2),("quartz_block","quartz_slab",2),("purpur_block","purpur_slab",1),("purpur_block","purpur_stairs",4),("oak_planks","oak_slab",2)]{assert!(row(a,b,n).is_none());}
        let slab=row("purpur_block","purpur_slab",2).unwrap();let stairs=row("purpur_block","purpur_stairs",1).unwrap();
        let mut s=Station{input:Some(ItemStack::new(&r,ITEM_PURPUR_BLOCK,5)),selected:None};let mut cursor=None;
        assert_eq!(cat.for_input(s.input).count(),3);assert!(s.choose(&cat,slab));assert_eq!(s.preview(&cat,&r).unwrap().count,2);assert_eq!(s.input.unwrap().count,5);
        assert!(s.take_cursor(&cat,&r,&mut cursor));assert_eq!(cursor.unwrap().count,2);assert_eq!(s.input.unwrap().count,4);
        assert!(s.choose(&cat,stairs));assert!(!s.take_cursor(&cat,&r,&mut cursor));assert_eq!(s.input.unwrap().count,4);
        assert!(s.choose(&cat,slab));cursor=Some(ItemStack::new(&r,ITEM_PURPUR_SLAB,63));let old=cursor;assert!(!s.take_cursor(&cat,&r,&mut cursor));assert_eq!(old,cursor);
        let mut inv=Inventory::new();inv.slots.fill(Some(ItemStack::new(&r,ITEM_STONE,64)));inv.slots[0]=Some(ItemStack::new(&r,ITEM_PURPUR_SLAB,59));
        assert_eq!(s.shift_to_inventory(&cat,&r,&mut inv),2);assert_eq!(inv.slots[0].unwrap().count,63);assert_eq!(s.input.unwrap().count,2);
        let before=inv.clone();assert_eq!(s.shift_to_inventory(&cat,&r,&mut inv),0);assert_eq!(before,inv);
        let left=s.close(&r,&mut inv).unwrap();assert_eq!(left,ItemStack::new(&r,ITEM_PURPUR_BLOCK,2));assert!(s.input.is_none());assert!(s.preview(&cat,&r).is_none());assert_eq!(before,inv);
        s.input=Some(ItemStack::new(&r,ITEM_STONE,1));assert!(!s.choose(&cat,slab));assert!(s.choose(&cat,row("stone","stone_bricks",1).unwrap()));
        s.input=Some(ItemStack::new(&r,ITEM_PURPUR_BLOCK,1));assert!(s.preview(&cat,&r).is_none());
        println!("STONECUTTER_CORE_OK recipes=6 alias_refused=7 cursor_atomic=1 shift_units=2 partial_refused=1 close_exact=1 stale_refused=1 default_count=1 malformed_count_refused=3");
    }
}
