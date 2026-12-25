//! RCI1 conditional ordinary recovery-item authorization. No private
//! room marker or seed. Native slots unchanged; record counts check
//! every admitted carrier's retained stacks on reopen. Unsupported
//! opaque owners fail closed rather than silently losing items.
use super::*;
use crate::recovery_common as native;
pub(super) const VERSION:u32=u32::from_le_bytes(*b"RCI1");
const FOOT:&[u8;4]=b"RCIF";
fn accept(s:ItemStack)->bool{native::reserved(s.item)}
fn totals(slots:&[ItemStack],r:&ItemRegistry)->Option<[u32;2]>{
    let mut count=[0u32;2];
    for &s in slots{
        if !crate::item::persistable_stack(s,r)||s.durability.is_some()||s.shulker_box.is_some()||s.hive_payload.is_some()||s.fish_bucket_health.is_some()||s.trim.is_some()||!s.enchants.is_empty(){return None;}
        let i=usize::from(s.item==native::ECHO);
        count[i]=count[i].checked_add(u32::from(s.count))?;
    }
    Some(count)
}
fn permitted(world:&World,tech:Option<&TechState>)->bool{
    private_station_no_extra_claims(world)&&tech.is_none_or(|t|[native::COMPASS,native::ECHO].into_iter().all(|id|!tech_references_item(t,id)))
}
fn collect_live(world:&World,extras:&SaveExtras,claims:&mut Vec<ItemStack>)->bool{
    if !permitted(world,extras.tech){return false;}
    dimension_component_claims(world,&VanillaSavedSlots::from(extras),extras.tech,None,claims,accept,false);
    true
}
pub(super) fn wrap(mut out:Vec<u8>,world:&World,player:Option<&PlayerSave>,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<u8>{
    if !native::ordinary()||out.is_empty(){return out;}
    let mut claims=Vec::new();if let Some(p)=player{collect_survival_component_claims(&p.survival,&mut claims,accept);}
    if !collect_live(world,extras,&mut claims)||others.iter().any(|(w,e)|!collect_live(w,e,&mut claims)){return Vec::new();}
    if claims.is_empty(){return out;}
    let Some(n)=totals(&claims,&ItemRegistry::new())else{return Vec::new();};
    let Some(inner)=save_version_of(&out)else{return Vec::new();};
    if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    out.truncate(out.len()-4);for v in n{out.extend(v.to_le_bytes());}out.extend(inner.to_le_bytes());out.extend(FOOT);
    out[4..8].copy_from_slice(&VERSION.to_le_bytes());out.extend(crc32(&out).to_le_bytes());out
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    let err=||SaveError::CorruptChunk;
    if bytes.len()<28||save_version_of(bytes)!=Some(VERSION)||!native::ordinary(){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-16;if &bytes[f+12..end]!=FOOT{return Err(err());}
    let want=[u32::from_le_bytes(bytes[f..f+4].try_into().unwrap()),u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap())];
    let inner=u32::from_le_bytes(bytes[f+8..f+12].try_into().unwrap());
    if want==[0,0]||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    let mut base=bytes[..f].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    let mut game=native::with_read(||game_from_bytes(&base)).ok_or_else(err)??;
    let mut claims=Vec::new();if let Some(p)=&game.player{collect_survival_component_claims(&p.survival,&mut claims,accept);}
    if !permitted(&game.world,Some(&game.tech)){return Err(err());}
    let slots=VanillaSavedSlots{furnaces:&game.furnaces,chests:&game.chests,enchanting:&game.enchanting,anvils:&game.anvils,brewing:Some(&game.brewing)};
    dimension_component_claims(&game.world,&slots,Some(&game.tech),None,&mut claims,accept,false);
    for d in &game.others{
        if !permitted(&d.world,Some(&d.tech)){return Err(err());}
        let slots=VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)};
        dimension_component_claims(&d.world,&slots,Some(&d.tech),None,&mut claims,accept,false);
    }
    if totals(&claims,&ItemRegistry::new())!=Some(want){return Err(err());}
    game.versao=VERSION;Ok(game)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn recovery_common_items_native_recipe_and_ordinary_carriers(){
        use crate::{item::ITEM_COMPASS,block::CHEST,drops::DroppedItem};
        let items=ItemRegistry::new();
        let ids:Vec<_>=items.ids().collect();for id in [native::COMPASS,native::ECHO]{assert_eq!(ids.iter().filter(|&&v|v==id).count(),1);}
        let recipes=crate::crafting::recipes();let recipe=recipes.iter().find(|r|r.output==native::COMPASS).unwrap();
        assert_eq!((recipe.width,recipe.height,recipe.output_count),(3,3,1));assert_eq!(recipe.pattern[4],Some(ITEM_COMPASS));
        assert_eq!(recipe.pattern.iter().filter(|&&v|v==Some(native::ECHO)).count(),8);
        let mut w=World::new(73);let pos=IVec3::new(5,160,5);w.set_block_quiet(pos,CHEST);
        let mut c=ChestState::new();c.slots[4]=Some(ItemStack::new(&items,native::ECHO,19));
        let ch=HashMap::from([(pos,c)]);let mut state=SurvivalState::new();
        state.inventory.slots[3]=Some(ItemStack::new(&items,native::COMPASS,2));state.inventory.slots[4]=Some(ItemStack::new(&items,native::ECHO,3));
        let p=PlayerSave::new(Vec3::new(5.,161.,5.),0.,0.,Vec3::new(0.5,150.,0.5),state);
        let drops=vec![DroppedItem::from_block(ItemStack::new(&items,native::ECHO,2),pos+IVec3::new(1,0,0))];
        w.set_drop_records(&drops,&items).unwrap();
        let(f,t,e,a)=(Default::default(),Default::default(),Default::default(),Default::default());
        let ex=SaveExtras{furnaces:&f,chests:&ch,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let bytes=game_to_bytes_dimensions(73,&w,Some(&p),&ex,&[]);assert_eq!(save_version_of(&bytes),Some(VERSION));
        let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.player.unwrap().survival.inventory.count_item(native::COMPASS),2);
        assert_eq!(g.chests[&pos].slots[4].unwrap().count,19);assert_eq!(g.world.drop_records()[0].stack.item,native::ECHO);
        let f=bytes.len()-20;let inner=u32::from_le_bytes(bytes[f+8..f+12].try_into().unwrap());
        let mut bare=bytes[..f].to_vec();bare[4..8].copy_from_slice(&inner.to_le_bytes());bare.extend(crc32(&bare).to_le_bytes());assert!(game_from_bytes(&bare).is_err());
        let mut corrupt=bytes.clone();corrupt[f]^=1;let end=corrupt.len()-4;let crc=crc32(&corrupt[..end]);corrupt[end..].copy_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&corrupt).is_err());
        if let Some(path)=std::env::var_os("TECHCRAFT_COMMON_RECOVERY_ITEMS_OUT"){std::fs::write(path,&bytes).unwrap();}
        println!("RECOVERY_COMMON_ITEMS_OK ids_disjoint=1 recipe_8_echo=1 inventory=2 chest=1 drop=1 bare_refused=1 wrong_quantity_refused=1");
    }
}
