//! Actual App typed rod consumer; test-only authenticated T room.
//! Dry open sky and supported loot variants only. No normal activation.
use super::*;
use crate::{fishing::{self,rod_component_qa::{self,QaReel}},
    save::item_component_codec_qa::{self as codec,Session}};

fn sky_clear(world:&World,pos:Vec3)->bool{
    let p=pos.block_pos();
    p.y>=0&&p.y<crate::chunk::WORLD_HEIGHT&&world.is_resident(p)
        &&(p.y+1..crate::chunk::WORLD_HEIGHT).all(|y|world.get_block(IVec3::new(p.x,y,p.z)).is_air())
}
impl App{
    fn typed_rod_scene(&self)->bool {
        self.base_seed==codec::SEED&&self.world.seed==codec::SEED&&self.world.dimension==Dimension::Overworld
            &&self.current_world.as_ref().is_some_and(|e|Session::scope_authorized(&e.save_path))
    }
    fn typed_rod_dry_sky(&self,pos:Vec3)->bool{
        self.weather.kind==crate::weather::WeatherKind::Clear&&sky_clear(&self.world,pos)
    }
    pub(super) fn typed_rod_tick_allowed(&self)->bool{
        if self.fishing.typed_qa_active(){
            self.base_seed==codec::SEED&&self.world.seed==codec::SEED&&self.world.dimension==Dimension::Overworld
                &&self.fishing.typed_qa_matches(self.survival.inventory.selected,self.held_stack())
                &&self.fishing.bobber().is_some_and(|p|self.typed_rod_dry_sky(p))
        }else{self.held_stack().is_none_or(|s|s.components.is_empty())}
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
            QaReel::Caught{reward,xp,..}=>{
                if let Some(award)=rod_component_qa::award_typed_qa(reward,xp,&mut self.survival,&self.items){
                    if let Some(left)=award.leftover{self.drops.push(DroppedItem::new(left,self.player.pos+Vec3::new(0.,0.6,0.),Vec3::ZERO));}
                    self.observe_qa_advancement(crate::advancement::Event::FishingCaught(&award.reward));
                }
            }
            QaReel::Unresolved{category,key}=>println!("QA pesca: loot sem suporte ({category:?}/{key}); sem prêmio artificial."),
            _=>{}
        }
    }
}

use crate::{item::{ItemComponents,ITEM_FISHING_ROD,ITEM_COD,ITEM_SALMON,ITEM_PUFFERFISH,ITEM_STONE},
    fishing::{Phase,rod_component_qa::{Category,Clock,Stage}}};
use std::{fs,path::Path};
fn entry(root:&Path)->WorldEntry{
    let dir=root.join("mundos").join(codec::SLUG);
    WorldEntry{name:"Component QA".into(),slug:codec::SLUG.into(),save_path:dir.join(crate::shell::WORLD_SAVE_FILE),
        dir,seed:Some(codec::SEED),mode:None,size_bytes:0,modified_unix:None}
}
const ACTOR:Vec3=Vec3::new(3.5,41.5,8.5);
const EYE:Vec3=Vec3::new(3.5,43.,8.5);
const AIM:Vec3=Vec3::new(1.,-0.36,0.);
fn fixture(root:&Path,luck:u8,lure:u8,rng:u64,open:bool)->(Box<App>,ItemStack){
    let mut app=Box::new(App::build(AudioEngine::silent_for_test));
    app.world=World::new(codec::SEED);app.base_seed=codec::SEED;app.inactive.clear();
    app.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for z in 1..15{for x in 1..15{
        app.world.set_block_quiet(IVec3::new(x,40,z),crate::block::WATER);
        if open{app.world.set_block_quiet(IVec3::new(x,39,z),crate::block::WATER);}
    }}
    app.player=Player::new(ACTOR);app.spawn=ACTOR;app.survival=SurvivalState::new();
    app.survival.mode=GameMode::Survival;app.horses=crate::horse::HorseFleet::new(codec::SEED);
    app.cod=Default::default();app.mobs.clear();app.eco=None;app.eco_texto=None;
    app.current_world=Some(entry(root));app.screen=ShellScreen::Playing;app.weather=crate::weather::Weather::new(codec::SEED);
    app.fishing=fishing::Fishing::new(rng);
    let mut rod=ItemStack::new(&app.items,ITEM_FISHING_ROD,1);
    rod.name=crate::item::ItemName::new("QA vara");rod.durability=Some(45);
    if luck!=0||lure!=0{rod=ItemComponents::attach(rod,2,luck,lure,&app.items).unwrap();}
    app.survival.inventory.slots[0]=Some(rod);(app,rod)
}
fn land(app:&mut App,open:bool){
    app.use_fishing_rod(EYE,AIM);
    assert_eq!(app.fishing.phase(),Phase::Cast);
    for _ in 0..40{app.tick_fishing(0.05);if app.fishing.phase()==Phase::Waiting{break;}}
    assert_eq!(app.fishing.phase(),Phase::Waiting);
    let pos=app.fishing.bobber().unwrap().block_pos();
    assert_eq!(fishing::open_water(pos,&|p|fishing::world_cell(&app.world,p)),open);
}
fn bite(app:&mut App,expected:(u32,i16,u16,u16))->Clock{
    assert_eq!(app.fishing.typed_qa_clock().unwrap().stage,Stage::NeedLure);
    for _ in 0..2000{app.tick_fishing(0.05);if app.fishing.phase()==Phase::Biting{break;}}
    assert_eq!(app.fishing.phase(),Phase::Biting);
    let c=app.fishing.typed_qa_clock().unwrap();
    assert_eq!((c.lure_draws,c.last_lure,c.approach_draw,c.bite_draw),expected);
    assert_eq!(c.ticks,c.lure_draws+c.last_lure as u32+u32::from(c.approach_draw));
    assert_eq!(c.stage,Stage::Bite(c.bite_draw));c
}
fn reel(app:&mut App,rod:ItemStack,expected:Category,item:Option<(crate::item::ItemId,u8)>,xp:u8)->QaReel{
    let before=app.survival.inventory.clone();let xp_before=app.survival.experience.total;
    app.use_fishing_rod(EYE,AIM);assert_eq!(app.fishing.phase(),Phase::Idle);
    let result=app.rod_component_result.unwrap();
    match (result,item){
        (QaReel::Caught{category,reward,xp:actual},Some((id,count)))=>{
            assert_eq!((category,reward.item,reward.count,actual),(expected,id,count,xp));
            assert_eq!(app.survival.experience.total,xp_before+u32::from(xp));
            let worn=ItemStack{durability:Some(rod.durability.unwrap()-1),..rod};
            assert_eq!(app.survival.inventory.slots[0],Some(worn));
            let inventory_delta=app.survival.inventory.count_item(id)-before.count_item(id);
            let ground: u32=app.drops.iter().filter(|d|d.stack==reward).map(|d|u32::from(d.stack.count)).sum();
            assert_eq!(inventory_delta+ground,u32::from(count));
        }
        (QaReel::Unresolved{category,..},None)=>{
            assert_eq!(category,expected);assert_eq!(app.survival.inventory,before);
            assert_eq!(app.survival.experience.total,xp_before);assert!(app.drops.is_empty());
        }
        _=>panic!("unexpected QA reel {result:?}/{item:?}"),
    }
    let inv=app.survival.inventory.clone();let xp=app.survival.experience.total;let drops=app.drops.clone();
    // Repeating reel helper can't pay again: old hook ended; next click
    // performs new cast only. Cancel that new cast for saved-state checks.
    app.use_fishing_rod(EYE,AIM);app.fishing.cancel();
    assert_eq!(app.survival.inventory,inv);assert_eq!(app.survival.experience.total,xp);assert_eq!(app.drops,drops);
    result
}
fn roundtrip(mut app:Box<App>,rod:ItemStack,expected_reward:ItemStack,xp:u32){
    let path=app.current_world.as_ref().unwrap().save_path.clone();
    app.save_and_title();assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);
    let bytes=fs::read(&path).unwrap();assert!(save::game_from_bytes(&bytes).is_err());
    let (native,_)=codec::decode(&bytes,&app.items).unwrap();
    assert_eq!(save::game_from_bytes(&native).unwrap().player.unwrap().survival.inventory.slots[0],
        Some(ItemStack{components:ItemComponents::EMPTY,..rod}));
    drop(app);
    let mut reopened=Box::new(App::build(AudioEngine::silent_for_test));reopened.refresh_worlds();
    let shown=reopened.worlds.iter().find(|e|e.slug==codec::SLUG).unwrap().clone();
    reopened.start_loading("Abrir Pesca QA",PendingAction::Open(shown));
    for _ in 0..5{reopened.shell_after_draw();}
    assert_eq!(reopened.screen,ShellScreen::Playing,"{}",reopened.error_message);
    assert_eq!(reopened.survival.inventory.slots[0],Some(rod));assert_eq!(reopened.survival.experience.total,xp);
    assert!(reopened.drops.iter().any(|d|d.stack==expected_reward));
    reopened.player=Player::new(ACTOR);
    land(&mut reopened,true);
    // Fresh hook, same typed rod. Early reel consumes neither reward nor durability.
    reopened.use_fishing_rod(EYE,AIM);assert_eq!(reopened.rod_component_result,Some(QaReel::Empty));
    assert_eq!(reopened.survival.inventory.slots[0],Some(rod));assert_eq!(reopened.survival.experience.total,xp);
}
#[test]
#[ignore="isolated authenticated T consumer"]
fn rod_component_child(){
    if std::env::var("TC_COMPONENT_CODEC_CHILD").as_deref()!=Ok("T-rod"){return;}
    let binding=crate::launch_root::select_process().unwrap();crate::launch_root::install_process_binding(&binding).unwrap();
    assert_eq!(binding.mode(),"T");let root=std::env::current_dir().unwrap().canonicalize().unwrap();
    // Three Lure levels, exact deterministic TechCraft draws; retries mean
    // a higher level need not finish earlier for a particular seed.
    for (lure,clock,id,xp) in [(1,(1,82,64,36),ITEM_COD,1),(2,(2,353,63,24),ITEM_PUFFERFISH,6),(3,(2,253,63,24),ITEM_PUFFERFISH,6)]{
        let (mut app,rod)=fixture(&root,0,lure,0,true);
        if lure==1{app.survival.inventory.slots[1..].fill(Some(ItemStack::new(&app.items,ITEM_STONE,64)));}
        land(&mut app,true);bite(&mut app,clock);reel(&mut app,rod,Category::Fish,Some((id,1)),xp);
        if lure==1{roundtrip(app,ItemStack{durability:Some(44),..rod},ItemStack::new(&ItemRegistry::new(),id,1),u32::from(xp));}
    }
    // Luck alone at all three levels, and same-seed category changes with
    // one Lure level: exact root distribution affects actual App reel.
    for luck in 1..=3{let(mut app,rod)=fixture(&root,luck,0,0,true);land(&mut app,true);
        bite(&mut app,(1,182,64,36));reel(&mut app,rod,Category::Fish,Some((ITEM_COD,1)),1);}
    let(mut app,rod)=fixture(&root,0,1,5,true);land(&mut app,true);bite(&mut app,(1,164,26,22));
    let p=app.fishing.bobber().unwrap().block_pos();
    let jungle=crate::biome::biome_at(app.world.seed,p.x,p.z)==crate::biome::Biome::Jungle;
    reel(&mut app,rod,Category::Junk,(!jungle).then_some((crate::item::ITEM_STRING,1)),5);
    for (luck,category,id) in [(1,Category::Treasure,crate::item::ITEM_SADDLE),(2,Category::Fish,ITEM_SALMON)]{
        let(mut app,rod)=fixture(&root,luck,1,5,true);land(&mut app,true);bite(&mut app,(1,164,26,22));
        reel(&mut app,rod,category,Some((id,1)),5);}
    let(mut app,rod)=fixture(&root,3,1,3,true);land(&mut app,true);bite(&mut app,(1,183,33,26));
    reel(&mut app,rod,Category::Junk,Some((crate::item::ITEM_BOWL,1)),2);
    let(mut app,rod)=fixture(&root,3,3,17,true);land(&mut app,true);bite(&mut app,(4,250,44,23));
    reel(&mut app,rod,Category::Treasure,Some((crate::item::ITEM_NAUTILUS_SHELL,1)),1);
    let(mut app,rod)=fixture(&root,3,3,10,true);land(&mut app,true);bite(&mut app,(3,268,37,39));
    assert!(matches!(reel(&mut app,rod,Category::Treasure,None,0),QaReel::Unresolved{key:"random_enchanted_rod",..}));
    let(mut app,rod)=fixture(&root,3,3,10,false);land(&mut app,false);bite(&mut app,(3,268,37,39));
    reel(&mut app,rod,Category::Fish,Some((ITEM_COD,1)),6);
    // Missed bite window exact and early reel no debit.
    let(mut app,rod)=fixture(&root,0,1,0,true);land(&mut app,true);let c=bite(&mut app,(1,82,64,36));
    for _ in 0..c.bite_draw{app.tick_fishing(0.05);}
    assert_eq!(app.fishing.phase(),Phase::Waiting);assert_eq!(app.fishing.typed_qa_clock().unwrap().stage,Stage::NeedLure);
    app.use_fishing_rod(EYE,AIM);assert_eq!(app.rod_component_result,Some(QaReel::Empty));
    assert_eq!(app.survival.inventory.slots[0],Some(rod));assert_eq!(app.survival.experience.total,0);
    // Exact old control, even inside T: one legacy wait, legacy junk/xp.
    let(mut app,rod)=fixture(&root,0,0,0,true);land(&mut app,true);
    for _ in 0..181{app.tick_fishing(0.05);}assert_eq!(app.fishing.phase(),Phase::Waiting);
    app.tick_fishing(0.05);assert_eq!(app.fishing.phase(),Phase::Biting);assert!(app.fishing.typed_qa_clock().is_none());
    app.use_fishing_rod(EYE,AIM);assert_eq!(app.survival.inventory.count_item(crate::item::ITEM_LEATHER),1);
    assert_eq!(app.survival.experience.total,1);assert_eq!(app.survival.inventory.slots[0],Some(ItemStack{durability:Some(44),..rod}));
    // Marker/weather/roof and changed held stack are explicit vetoes.
    let(mut app,rod)=fixture(&root,3,3,0,true);let marker=entry(&root).dir.join("qa-item-components.txt");
    fs::write(&marker,b"wrong marker").unwrap();app.use_fishing_rod(EYE,AIM);
    assert!(app.fishing.bobber().is_none());assert_eq!(app.rod_component_result,Some(QaReel::Cancelled));
    fs::write(marker,codec::SCENE_MARKER).unwrap();app.weather.kind=crate::weather::WeatherKind::Rain;
    app.use_fishing_rod(EYE,AIM);assert!(app.fishing.bobber().is_none());assert_eq!(app.survival.inventory.slots[0],Some(rod));
    app.weather=crate::weather::Weather::new(codec::SEED);
    let roof=EYE.block_pos()+IVec3::new(0,1,0);app.world.set_block_quiet(roof,crate::block::STONE);
    app.use_fishing_rod(EYE,AIM);assert!(app.fishing.bobber().is_none());app.world.set_block_quiet(roof,crate::block::AIR);
    land(&mut app,true);
    app.survival.inventory.slots[1]=Some(ItemStack::new(&app.items,ITEM_FISHING_ROD,1));app.survival.inventory.selected=1;
    app.tick_fishing(0.05);assert!(app.fishing.bobber().is_none());assert_eq!(app.survival.inventory.slots[0],Some(rod));
    assert_eq!(app.survival.experience.total,0);
    println!("ROD_COMPONENT_APP_QA_OK lure=3 luck=3 casts=13 same_draw_class_change=2 open_closed=1 resolved_min=11 unresolved_treasure=1 missed_bite=1 full_inventory=1 menu_reopen=1 legacy_control=1 marker_rain_roof_swap_refused=4 rng_sequence_claim=0");
}
