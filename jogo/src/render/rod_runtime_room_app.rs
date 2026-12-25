//! Actual App typed rod consumer; authenticated T runtime room.
//! Dry open sky and supported loot variants only. No normal activation.
use super::*;
use crate::{fishing::{self,rod_component_qa::{self,QaReel}},
    save::feather_runtime_room::{Session,Room}};

fn sky_clear(world:&World,pos:Vec3)->bool{
    let p=pos.block_pos();
    p.y>=0&&p.y<crate::chunk::WORLD_HEIGHT&&world.is_resident(p)
        &&(p.y+1..crate::chunk::WORLD_HEIGHT).all(|y|world.get_block(IVec3::new(p.x,y,p.z)).is_air())
}
impl App{
    fn typed_rod_scene(&self)->bool {
        self.feather_room_active&&self.base_seed==Room::Rod.seed()&&Room::Rod.world(&self.world)
            &&self.current_world.as_ref().is_some_and(|e|Session::room(&e.save_path)==Some(Room::Rod))
    }
    fn typed_rod_dry_sky(&self,pos:Vec3)->bool{
        self.weather.kind==crate::weather::WeatherKind::Clear&&sky_clear(&self.world,pos)
    }
    pub(super) fn typed_rod_tick_allowed(&self)->bool{
        if self.fishing.typed_qa_active(){
            self.feather_room_active&&self.base_seed==Room::Rod.seed()&&Room::Rod.world(&self.world)
                &&self.fishing.typed_qa_matches(self.survival.inventory.selected,self.held_stack())
                &&self.fishing.bobber().is_some_and(|p|self.typed_rod_dry_sky(p))
        }else{
            #[cfg(feature="qa-mending-native-rod-acquisition")]
            if self.held_stack().is_some_and(|s|save::native_mending_rod_valid(s,&self.items)){return false;}
            self.held_stack().is_none_or(|s|s.components.is_empty())
        }
    }
    pub(super) fn use_typed_rod_qa(&mut self,eye:Vec3,dir:Vec3){
        let Some(stack)=self.held_stack()else{self.fishing.cancel();return;};
        if !self.typed_rod_scene(){
            self.fishing.cancel();self.rod_component_result=Some(QaReel::Cancelled);return;
        }
        let ctx=self.fishing_context();let selected=self.survival.inventory.selected;
        if self.fishing.bobber().is_none(){
            self.rod_component_result=None;
            if self.typed_rod_dry_sky(eye)&&self.fishing.cast_typed_qa(ctx,eye,dir,selected,stack,&self.items).is_ok(){
                self.fish_acc=0.;self.fishing_use_elapsed=Some(0.);
            }else{self.rod_component_result=Some(QaReel::Cancelled);}
            return;
        }
        if !self.fishing.typed_qa_matches(selected,Some(stack))||!self.typed_rod_tick_allowed(){
            self.fishing.cancel();self.rod_component_result=Some(QaReel::Cancelled);return;
        }
        let pos=self.fishing.bobber().unwrap().block_pos();
        let jungle=crate::biome::biome_at(self.world.seed,pos.x,pos.z)==crate::biome::Biome::Jungle;
        let result=self.fishing.reel_typed_qa(ctx,|p|fishing::world_cell(&self.world,p),jungle,&self.items);
        self.rod_component_result=Some(result);
        if matches!(result,QaReel::Empty|QaReel::Caught{..}|QaReel::Unresolved{..}){self.fishing_use_elapsed=Some(0.);}
        match result{
            QaReel::Caught{reward,xp,category:_category}=>{
                #[cfg(feature="qa-mending-native-rod-acquisition")]
                let orb=save::native_mending_rod_valid(stack,&self.items)&&!self.survival.mode.is_creative();
                #[cfg(feature="qa-mending-native-rod-acquisition")]
                if orb&&self.orbs.len()>=crate::drops::XP_ORB_ARCHIVE_LIMIT{
                    self.rod_component_result=Some(QaReel::Unresolved{category:_category,key:"native_rod_xp_archive_full"});return;
                }
                if let Some(award)=rod_component_qa::award_typed_qa(reward,xp,&mut self.survival,&self.items){
                    #[cfg(feature="qa-mending-native-rod-acquisition")]
                    if orb{self.orbs.push(XpOrb::new(u32::from(xp),self.player.pos+Vec3::new(0.,0.9,0.)));}
                    if let Some(left)=award.leftover{self.drops.push(DroppedItem::new(left,self.player.pos+Vec3::new(0.,0.6,0.),Vec3::ZERO));}
                    self.observe_qa_advancement(crate::advancement::Event::FishingCaught(&award.reward));
                }
            }
            QaReel::Unresolved{category,key}=>println!("QA pesca: loot sem suporte ({category:?}/{key}); sem prêmio artificial."),
            _=>{}
        }
    }
}


use crate::{fishing::Phase,item::ItemComponents,save::feather_runtime_room as codec};
use std::fs;
fn menu_open(app:&mut App)->Result<(),String>{
    app.refresh_worlds();
    let entry=app.worlds.iter().find(|e|e.slug==Room::Rod.slug()).ok_or("Missing Rod room")?.clone();
    app.start_loading("Abrir Pesca encantada",PendingAction::Open(entry));for _ in 0..5{app.shell_after_draw();}
    if app.screen!=ShellScreen::Playing||!app.typed_rod_scene(){return Err(app.error_message.clone());}
    Ok(())
}
fn reopen(app:&mut App)->Result<(),String>{
    app.save_and_title();if app.screen!=ShellScreen::Title{return Err(app.error_message.clone());}
    menu_open(app)
}
fn aim(app:&mut App){
    app.player=Player::new(Vec3::new(2.5,161.,8.5));app.player.yaw=-std::f32::consts::FRAC_PI_2;app.player.pitch=-0.35;
    assert!(app.typed_rod_dry_sky(app.player.eye()));
}
fn cast(app:&mut App){
    assert_eq!(app.fishing.phase(),Phase::Idle);
    app.use_right(true);assert_eq!(app.fishing.phase(),Phase::Cast);
    for _ in 0..40{app.tick_fishing(0.05);if app.fishing.phase()==Phase::Waiting{break;}}
    assert_eq!(app.fishing.phase(),Phase::Waiting,"actual click must land on prepared water");
    let pos=app.fishing.bobber().unwrap().block_pos();
    assert!(fishing::open_water(pos,&|p|fishing::world_cell(&app.world,p)),"pool must provide exact 5x4 open-water neighborhood: {pos:?}");
}
fn wait_bite(app:&mut App){
    for _ in 0..2000{app.tick_fishing(0.05);if app.fishing.phase()==Phase::Biting{break;}}
    assert_eq!(app.fishing.phase(),Phase::Biting);
}
pub fn rod_room_process_probe()->Result<(),String>{
    let root=crate::launch_root::authenticated_rod_root().ok_or("Rod capability requires exact T")?;
    let path=root.join("mundos").join(Room::Rod.slug()).join(crate::shell::WORLD_SAVE_FILE);
    let mut app=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("rod-probe-audio.cfg"))));
    menu_open(&mut app)?;
    let original=fs::read(&path).map_err(|e|e.to_string())?;
    assert!(save::game_from_bytes(&original).is_err()&&codec::decode(&original,&app.items).is_err());
    let feather=fs::read(root.join("mundos/qa-feather-falling/mundo.dvxl")).map_err(|e|e.to_string())?;
    assert!(codec::decode(&feather,&app.items).is_ok()&&codec::decode_room(&feather,&app.items,Room::Rod).is_err());
    let (native,_)=codec::decode_room(&original,&app.items,Room::Rod).map_err(|e|e.to_string())?;
    assert_eq!(save::game_from_bytes(&native).unwrap().base_seed,Room::Rod.seed());
    let before=app.survival.inventory.clone();
    assert_eq!(app.survival.experience.total,0);
    let reserve=before.slots[9].ok_or("Missing named legacy enchant control")?;
    assert_eq!(reserve.components.bytes(),[2,1,3,0]);assert_eq!(reserve.durability,Some(31));
    assert_eq!(reserve.enchants.level(crate::enchant::Enchantment::Unbreaking),2);
    assert!(reserve.name.is_some());
    let mut caught=0;let mut unresolved=0;let mut xp_total=0;
    for (i,(luck,lure)) in [(0,1),(0,2),(0,3),(1,0),(2,0),(3,0)].into_iter().enumerate(){
        let rod=app.survival.inventory.slots[i].ok_or("Missing prepared rod")?;
        if rod.components.bytes()!=[2,luck,lure,0]||rod.durability!=Some(45){return Err("Factory rod mismatch".into());}
        app.survival.inventory.selected=i;aim(&mut app);cast(&mut app);wait_bite(&mut app);
        let clock=app.fishing.typed_qa_clock().unwrap();
        assert!((20..=80).contains(&clock.approach_draw)&&(20..=40).contains(&clock.bite_draw));
        assert_eq!(clock.ticks,clock.lure_draws+clock.last_lure as u32+u32::from(clock.approach_draw));
        let inv=app.survival.inventory.clone();let xp=app.survival.experience.total;let drops=app.drops.len();
        app.use_right(true);assert_eq!(app.fishing.phase(),Phase::Idle);
        let expected=match app.rod_component_result.ok_or("Missing typed catch")?{
            QaReel::Caught{category,reward,xp:gain}=>{
                assert!((1..=6).contains(&gain));assert_eq!(app.survival.experience.total,xp+u32::from(gain));
                assert_eq!(app.survival.inventory.count_item(reward.item)-inv.count_item(reward.item),u32::from(reward.count));
                assert_eq!(app.drops.len(),drops);caught+=1;xp_total+=u32::from(gain);
                println!("ROD_RUNTIME_CATCH slot={i} luck={luck} lure={lure} wait={} approach={} category={category:?} item={} count={} xp={gain}",clock.last_lure,clock.approach_draw,reward.item.0,reward.count);
                ItemStack{durability:Some(44),..rod}
            },
            QaReel::Unresolved{category,key}=>{
                assert_eq!(app.survival.inventory,inv);assert_eq!(app.survival.experience.total,xp);assert_eq!(app.drops.len(),drops);unresolved+=1;
                println!("ROD_RUNTIME_UNRESOLVED slot={i} category={category:?} key={key}");rod
            },
            other=>panic!("Unexpected typed reel {other:?}"),
        };
        assert_eq!(app.survival.inventory.slots[i],Some(expected));
        reopen(&mut app)?;assert_eq!(app.survival.inventory.slots[i],Some(expected));assert_eq!(app.survival.experience.total,xp_total);
        for j in i+1..6{assert_eq!(app.survival.inventory.slots[j],before.slots[j]);}
        assert_eq!(app.survival.inventory.slots[9],Some(reserve));
    }
    assert_eq!(caught+unresolved,6);assert!(caught>0);
    // Keep casting with the actual live RNG stream, no injected draw
    // and no reroll of an unresolved result. The bounded probe witnesses a
    // real unresolved variant and verifies no artificial reward or debit.
    let mut extra=0;let mut refused=false;
    app.survival.inventory.selected=5;
    for _ in 0..24{
        aim(&mut app);cast(&mut app);wait_bite(&mut app);extra+=1;
        let inv=app.survival.inventory.clone();let xp=app.survival.experience.total;let drops=app.drops.clone();
        app.use_right(true);
        match app.rod_component_result.unwrap(){
            QaReel::Unresolved{category,key}=>{
                assert_eq!(app.survival.inventory,inv);assert_eq!(app.survival.experience.total,xp);assert_eq!(app.drops,drops);
                println!("ROD_RUNTIME_UNRESOLVED_EXTRA attempts={extra} category={category:?} key={key}");
                refused=true;break;
            }
            QaReel::Caught{reward,xp:gain,..}=>{
                let old=inv.slots[5].unwrap();assert_eq!(app.survival.inventory.slots[5],Some(ItemStack{durability:Some(old.durability.unwrap()-1),..old}));
                assert_eq!(app.survival.experience.total,xp+u32::from(gain));
                assert_eq!(app.survival.inventory.count_item(reward.item)-inv.count_item(reward.item),u32::from(reward.count));
                xp_total+=u32::from(gain);
            }
            _=>panic!("Unexpected actual extra reel"),
        }
    }
    assert!(refused,"bounded real RNG stream must witness one unresolved variant");
    assert_eq!(app.survival.inventory.slots[9],Some(reserve));
    println!("ROD_RUNTIME_LOOT_SCOPE_OK attempts={extra} unresolved=1 no_debit=1 reserve_named_unbreaking=1");
    // Ordinary rod uses exact pre-existing path, with same App and pool.
    app.survival.inventory.selected=6;aim(&mut app);app.rod_component_result=None;cast(&mut app);
    assert!(!app.fishing.typed_qa_active());wait_bite(&mut app);app.use_right(true);
    assert!(app.rod_component_result.is_none());assert_eq!(app.survival.inventory.slots[6].unwrap().durability,Some(44));
    assert_eq!(app.survival.experience.total,xp_total+1);
    // Save/title while a typed hook is active: transient hook clears without
    // reward, wear or XP. Actual persisted ItemStack remains unchanged.
    app.survival.inventory.selected=0;aim(&mut app);cast(&mut app);
    let inv=app.survival.inventory.clone();let xp=app.survival.experience.total;
    reopen(&mut app)?;assert_eq!(app.survival.inventory,inv);assert_eq!(app.survival.experience.total,xp);
    assert_eq!(app.fishing.phase(),Phase::Idle);
    let saved=fs::read(&path).map_err(|e|e.to_string())?;
    assert!(save::game_from_bytes(&saved).is_err()&&codec::decode(&saved,&app.items).is_err());
    let (inner,_)=codec::decode_room(&saved,&app.items,Room::Rod).map_err(|e|e.to_string())?;
    let plain=save::game_from_bytes(&inner).unwrap().player.unwrap().survival;
    for i in [0,1,2,3,4,5,9]{let r=inv.slots[i].unwrap();assert_eq!(plain.inventory.slots[i],Some(ItemStack{components:ItemComponents::EMPTY,..r}));}
    assert_eq!(plain.experience.total,xp);
    println!("ROD_RUNTIME_PROCESS_OK T=1 casts=6 caught={caught} unresolved={unresolved} typed_xp={xp_total} normal=1 menu_reopen=7 active_hook_cancel=1 name_wear_exact=1 cross_room_refused=2 legacy_reader_refused=2 rng_sequence_claim=0");
    #[cfg(feature="qa-rod-junk-damage")]
    damaged_loot_probe(&mut app)?;
    #[cfg(feature="qa-rod-treasure")]
    treasure_rod_probe(&mut app)?;
    #[cfg(feature="qa-mending-native-rod-acquisition")]
    native_mending_rod_probe(&mut app)?;
    Ok(())
}

/// Probe only: search deterministic independent TechCraft seeds, then feed
/// each seed into the actual signed App click/tick/reel path. No gameplay
/// RNG selection, no invented catch or mutation of live user saves.
#[cfg(feature="qa-rod-junk-damage")]
fn damaged_loot_probe(app:&mut App)->Result<(),String>{
    for id in [crate::item::ITEM_LEATHER_BOOTS,crate::item::ITEM_FISHING_ROD]{
        app.survival.inventory.selected=0;aim(app);
        let slot=app.survival.inventory.selected;let rod=app.held_stack().ok_or("Missing typed rod")?;
        let ctx=app.fishing_context();let eye=app.player.eye();let aim=app.player.look_dir();
        let jungle=crate::biome::biome_at(app.world.seed,8,8)==crate::biome::Biome::Jungle;
        let mut selected=None;
        for seed in 0..4096{
            let mut f=fishing::Fishing::new(seed);
            f.cast_typed_qa(ctx,eye,aim,slot,rod,&app.items).map_err(|_|"Invalid probe cast")?;
            for _ in 0..2000{f.tick(ctx,|p|fishing::world_cell(&app.world,p));if f.phase()==Phase::Biting{break;}}
            if f.phase()!=Phase::Biting{continue;}
            if let QaReel::Caught{category:rod_component_qa::Category::Junk,reward,xp}=
                f.reel_typed_qa(ctx,|p|fishing::world_cell(&app.world,p),jungle,&app.items){
                if reward.item==id{selected=Some((seed,reward,xp));break;}
            }
        }
        let (seed,reward,gain)=selected.ok_or("No deterministic damaged loot witness")?;
        let count=|a:&App|a.survival.inventory.slots.iter().filter(|s|**s==Some(reward)).count();
        let n=count(app);let xp=app.survival.experience.total;
        app.fishing=fishing::Fishing::new(seed);cast(app);wait_bite(app);app.use_right(true);
        assert_eq!(app.rod_component_result,Some(QaReel::Caught{category:rod_component_qa::Category::Junk,reward,xp:gain}));
        assert_eq!(count(app),n+1);assert_eq!(app.survival.experience.total,xp+u32::from(gain));
        assert_eq!(app.survival.inventory.slots[0],Some(ItemStack{durability:Some(rod.durability.unwrap()-1),..rod}));
        assert!(reward.components.is_empty()&&reward.enchants.is_empty()&&reward.name.is_none());
        assert_eq!(reward.count,1);assert!(reward.durability.unwrap()>0);
        reopen(app)?;assert_eq!(count(app),n+1);assert_eq!(app.survival.experience.total,xp+u32::from(gain));
        println!("ROD_JUNK_DAMAGE_REAL_ITEM id={} seed={seed} remaining={} xp={gain} source_wear=1 reopen=1",id.0,reward.durability.unwrap());
    }
    println!("ROD_JUNK_DAMAGE_APP_OK entries=2 actual_casts=2 reopens=2 plain_metadata=1 source_wear=2 exact_seed_probe=1 natural_rng_claim=0");
    Ok(())
}

#[cfg(feature="qa-rod-treasure")]
fn find_reel(app:&App,mut accepts:impl FnMut(QaReel)->bool)->Result<(u64,QaReel),String>{
    let slot=app.survival.inventory.selected;let rod=app.held_stack().ok_or("Missing typed probe rod")?;
    let ctx=app.fishing_context();let eye=app.player.eye();let aim=app.player.look_dir();
    for seed in 0..8192{
        let mut f=fishing::Fishing::new(seed);
        f.cast_typed_qa(ctx,eye,aim,slot,rod,&app.items).map_err(|_|"Invalid treasure probe cast")?;
        for _ in 0..2000{f.tick(ctx,|p|fishing::world_cell(&app.world,p));if f.phase()==Phase::Biting{break;}}
        if f.phase()!=Phase::Biting{continue;}
        let pos=f.bobber().unwrap().block_pos();
        let jungle=crate::biome::biome_at(app.world.seed,pos.x,pos.z)==crate::biome::Biome::Jungle;
        let result=f.reel_typed_qa(ctx,|p|fishing::world_cell(&app.world,p),jungle,&app.items);
        if accepts(result){return Ok((seed,result));}
    }
    Err("No independent deterministic treasure witness in bound".into())
}
#[cfg(feature="qa-rod-treasure")]
fn run_reel(app:&mut App,seed:u64,expected:QaReel){
    app.fishing=fishing::Fishing::new(seed);cast(app);wait_bite(app);app.use_right(true);
    assert_eq!(app.rod_component_result,Some(expected));
}
#[cfg(feature="qa-rod-treasure")]
fn treasure_rod_probe(app:&mut App)->Result<(),String>{
    use crate::fishing::rod_component_qa::Category;
    use crate::enchant::Enchantment;
    app.survival.inventory.selected=5;aim(app);
    // From the complete original pool, require one unsupported real
    // selected set and witness zero inventory/XP mutation.
    let (seed,expected)=find_reel(app,|r|matches!(r,QaReel::Unresolved{category:Category::Treasure,key:"random_rod_mending_not_supported"|"random_rod_vanishing_not_supported"}))?;
    let inv=app.survival.inventory.clone();let xp=app.survival.experience.total;let drops=app.drops.clone();
    run_reel(app,seed,expected);assert_eq!(app.survival.inventory,inv);assert_eq!(app.survival.experience.total,xp);assert_eq!(app.drops,drops);
    println!("ROD_TREASURE_UNRESOLVED seed={seed} result={expected:?} no_debit=1");
    // A complete representable selected set, including mixed existing
    // Unbreaking + typed fishing enchantment. No reroll during gameplay.
    let (seed,expected)=find_reel(app,|r|matches!(r,QaReel::Caught{category:Category::Treasure,reward,..}
        if reward.item==crate::item::ITEM_FISHING_ROD&&!reward.components.is_empty()
            &&reward.enchants.level(Enchantment::Unbreaking)>0&&reward.durability.is_some_and(|v|v>=2)))?;
    let QaReel::Caught{reward,xp:gain,..}=expected else{unreachable!()};
    let source=app.held_stack().unwrap();let xp=app.survival.experience.total;
    assert!(!app.survival.inventory.slots.contains(&Some(reward)));
    run_reel(app,seed,expected);
    assert_eq!(app.survival.inventory.slots[5],Some(ItemStack{durability:Some(source.durability.unwrap()-1),..source}));
    assert_eq!(app.survival.experience.total,xp+u32::from(gain));assert!(app.survival.inventory.slots.contains(&Some(reward)));
    assert!(reward.name.is_none());assert_eq!(reward.count,1);assert!(reward.durability.unwrap()<=16);
    reopen(app)?;assert!(app.survival.inventory.slots.contains(&Some(reward)));
    assert_eq!(app.survival.experience.total,xp+u32::from(gain));
    // Equip the caught item through the actual personal inventory grid,
    // not by minting or replacing the ItemStack.
    let slot=app.survival.inventory.slots.iter().position(|&s|s==Some(reward)).unwrap();
    if slot!=8{
        let old=app.survival.inventory.slots[8];app.open_ui(2,2);
        let layout=crate::hud::java_inventory_layout(1280,720);
        let center=|(l,b,r,t):crate::hud::Rect|((l+r)*0.5,(b+t)*0.5);
        app.mouse_ndc=center(layout.inventory[slot]);app.personal_inventory_click(&layout,false);
        assert_eq!(app.cursor_stack,Some(reward));
        app.mouse_ndc=center(layout.inventory[8]);app.personal_inventory_click(&layout,false);
        assert_eq!(app.cursor_stack,old);
        if old.is_some(){app.mouse_ndc=center(layout.inventory[slot]);app.personal_inventory_click(&layout,false);}
        assert!(app.cursor_stack.is_none());app.close_ui();
    }
    app.survival.inventory.selected=8;assert_eq!(app.held_stack(),Some(reward));aim(app);
    let (consume_seed,consume)=find_reel(app,|r|matches!(r,QaReel::Caught{category:Category::Fish,..}))?;
    let QaReel::Caught{reward:fish,xp:gain2,..}=consume else{unreachable!()};
    let xp=app.survival.experience.total;let prior=app.survival.inventory.count_item(fish.item);
    let counter=app.survival.use_counter;let n=reward.enchants.level(Enchantment::Unbreaking);
    let spare=crate::survival::unbreaking_spares(n,counter);
    let worn=ItemStack{durability:Some(reward.durability.unwrap()-u16::from(!spare)),..reward};
    run_reel(app,consume_seed,consume);
    assert_eq!(app.held_stack(),Some(worn));assert_eq!(app.survival.use_counter,counter.wrapping_add(1));
    assert_eq!(app.survival.inventory.count_item(fish.item),prior+u32::from(fish.count));
    assert_eq!(app.survival.experience.total,xp+u32::from(gain2));
    reopen(app)?;assert_eq!(app.survival.inventory.slots[8],Some(worn));
    assert_eq!(app.survival.experience.total,xp+u32::from(gain2));
    println!("ROD_TREASURE_REAL_ITEM seed={seed} consume_seed={consume_seed} durability={} components={:?} unbreaking={n} spared={} catch_xp={gain} consume_xp={gain2}",reward.durability.unwrap(),reward.components.bytes(),u8::from(spare));
    println!("ROD_TREASURE_APP_OK complete_pool=5 unsupported_no_debit=1 caught_rod=1 equip_ui=1 actual_consume=1 reopens=2 metadata_exact=1 rng_sequence_claim=0");
    Ok(())
}

#[cfg(feature="qa-mending-native-rod-acquisition")]
fn native_mending_rod_probe(app:&mut App)->Result<(),String>{
    use crate::{fishing::rod_component_qa::Category,extended_enchant::ExtendedKind,enchant::Enchantment,item::ITEM_FISHING_ROD};
    let controls=[0,1,2,3,4,9].map(|i|(i,app.survival.inventory.slots[i]));
    app.survival.inventory.selected=5;aim(app);
    let (seed,expected)=find_reel(app,|result|matches!(result,QaReel::Caught{category:Category::Treasure,reward,..}
        if reward.item==ITEM_FISHING_ROD&&reward.enchants.extended().get(ExtendedKind::Mending)==1
        &&reward.enchants.extended().get(ExtendedKind::LuckOfTheSea)>0&&reward.enchants.extended().get(ExtendedKind::Lure)>0
        &&reward.durability.is_some_and(|v|v>=2)))?;
    let QaReel::Caught{reward,xp:gain,..}=expected else{unreachable!()};
    assert!(save::native_mending_rod_valid(reward,&app.items)&&reward.components.is_empty());
    assert!(!app.survival.inventory.slots.contains(&Some(reward)));
    let before=app.survival.experience.total;run_reel(app,seed,expected);
    assert!(app.survival.inventory.slots.contains(&Some(reward)));assert_eq!(app.survival.experience.total,before+u32::from(gain));
    reopen(app)?;assert!(app.survival.inventory.slots.contains(&Some(reward)));
    // Equip the item actually earned, via personal inventory clicks.
    let slot=app.survival.inventory.slots.iter().position(|s|*s==Some(reward)).unwrap();
    if slot!=8{
        let old=app.survival.inventory.slots[8];app.open_ui(2,2);
        let layout=crate::hud::java_inventory_layout(1280,720);let center=|(l,b,r,t):crate::hud::Rect|((l+r)*0.5,(b+t)*0.5);
        app.mouse_ndc=center(layout.inventory[slot]);app.personal_inventory_click(&layout,false);assert_eq!(app.cursor_stack,Some(reward));
        app.mouse_ndc=center(layout.inventory[8]);app.personal_inventory_click(&layout,false);assert_eq!(app.cursor_stack,old);
        if old.is_some(){app.mouse_ndc=center(layout.inventory[slot]);app.personal_inventory_click(&layout,false);}
        assert!(app.cursor_stack.is_none());app.close_ui();
    }
    app.survival.inventory.selected=8;aim(app);assert_eq!(app.held_stack(),Some(reward));
    let (seed2,fish_result)=find_reel(app,|r|matches!(r,QaReel::Caught{category:Category::Fish,..}))?;
    let QaReel::Caught{reward:fish,xp:gain2,..}=fish_result else{unreachable!()};
    let n=reward.enchants.level(Enchantment::Unbreaking);let counter=app.survival.use_counter;let spared=n>0&&crate::survival::unbreaking_spares(n,counter);
    let worn=reward.durability.unwrap()-u16::from(!spared);let xp=app.survival.experience.total;let count=app.survival.inventory.count_item(fish.item);assert!(app.orbs.is_empty());
    run_reel(app,seed2,fish_result);
    assert_eq!(app.survival.inventory.count_item(fish.item),count+u32::from(fish.count));assert_eq!(app.survival.experience.total,xp);
    assert_eq!(app.held_stack().unwrap().durability,Some(worn));assert_eq!(app.survival.use_counter,counter.wrapping_add(u64::from(n>0)));
    assert_eq!(app.orbs.len(),1);assert_eq!(app.orbs[0].amount,u32::from(gain2));
    // Persist the emitted, still-uncollected XP through the actual menu
    // before the native pickup and repair. No extra reward on reopen.
    let orb=app.orbs.clone();reopen(app)?;
    app.survival.inventory.selected=8;assert_eq!(app.orbs,orb);
    assert_eq!(app.held_stack().unwrap().durability,Some(worn));assert_eq!(app.survival.experience.total,xp);
    // Actual native App pickup, not an arbitrary direct grant or repair.
    let repair=(64-worn).min(2*u16::from(gain2));let remaining=u32::from(gain2)-u32::from(repair/2);
    app.update(0.05);assert!(app.orbs.is_empty());let repaired=app.held_stack().unwrap();
    assert_eq!(repaired.durability,Some(worn+repair));assert_eq!(repaired.enchants,reward.enchants);assert_eq!(app.survival.experience.total,xp+remaining);
    reopen(app)?;assert_eq!(app.survival.inventory.slots[8],Some(repaired));assert_eq!(app.survival.experience.total,xp+remaining);assert!(app.orbs.is_empty());
    for (i,old) in controls{assert_eq!(app.survival.inventory.slots[i],old);}
    println!("MENDING_NATIVE_ROD_ACQUISITION_APP_OK seed={seed} seed2={seed2} obtained=1 equipped_ui=1 orb=1 repair={repair} native_reopens=3 metadata_exact=1 legacy_rows_preserved=1 uncollected_orb_reopen=1");
    Ok(())
}
