use jogo_voxel::{
    item::{ItemRegistry,ItemStack,ITEM_GOLDEN_APPLE,ITEM_PUFFERFISH,ITEM_STICK},
    item_frame::ItemFrame, block::STONE,
    save::{game_to_bytes,game_from_bytes,save_version_of,PlayerSave,SAVE_VERSION_EFFECT_PHASE},
    survival::SurvivalState, math::{Vec3,IVec3},world::World,
};
#[test]
fn moldura_e_quatro_rodapes_persistem_no_mesmo_mundo() {
    let items=ItemRegistry::new();
    let mut w=World::new(8);
    let support=IVec3::new(8,160,8);
    w.set_block_quiet(support,STONE);
    let f=ItemFrame::placed(support+IVec3::new(0,1,0),IVec3::new(0,1,0)).unwrap();
    assert!(w.place_item_frame(f));
    assert!(w.insert_frame_item(f,ItemStack::new(&items,ITEM_STICK,1),&items));
    let f=w.item_frames()[0];
    assert!(w.rotate_frame_item(f));
    let f=w.item_frames()[0];
    assert!(w.rotate_frame_item(f));
    let frame=w.item_frames()[0];
    let mut p=SurvivalState::new();
    p.hunger=10.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_GOLDEN_APPLE,1));
    assert!(p.eat_selected(&items));
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUFFERFISH,1));
    assert!(p.eat_selected(&items));
    p.damage(1.5);
    p.add_exhaustion(1.25);
    p.tick(0.05);
    let pos=Vec3::new(8.5,162.,8.5);
    let bytes=game_to_bytes(&w,Some(&PlayerSave::new(pos,0.,0.,pos,p.clone())),&Default::default());
    let n=bytes.len();
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_EFFECT_PHASE));
    assert_eq!(&bytes[n-8..n-4],b"EPH1");
    assert_eq!(&bytes[n-20..n-16],b"IFM2");
    assert_eq!(&bytes[n-28..n-24],b"ABS1");
    assert_eq!(&bytes[n-40..n-36],b"FEX1");
    let reopened=game_from_bytes(&bytes).unwrap();
    assert_eq!(reopened.world.item_frames(),&[frame]);
    let mut pp=reopened.player.unwrap().survival;
    assert_eq!(pp.effects,p.effects);
    assert_eq!(pp.absorption(),p.absorption());
    assert_eq!(pp.exhaustion,p.exhaustion);
    for _ in 0..50 { pp.tick(0.05);p.tick(0.05);assert_eq!(pp.effects,p.effects);assert_eq!(pp.health,p.health);assert_eq!(pp.absorption(),p.absorption());}
    println!("GENERAL_FOUR_FOOTERS_OK phase=52 frame=51 absorption=50 food=49 reopens=1");
}

#[test]
fn lulas_moldura_luminosa_e_seis_rodapes_juntos() {
    use jogo_voxel::{item::{ITEM_GLOW_INK_SAC,ITEM_GLOW_ITEM_FRAME},mobs::{Mob,MobKind},squid::snapshot,
        save::SAVE_VERSION_GLOW_FRAME};
    let items=ItemRegistry::new();let mut w=World::new(10);
    let normal_support=IVec3::new(8,160,8);let glow_support=IVec3::new(10,160,8);
    for support in [normal_support,glow_support]{w.set_block_quiet(support,STONE);}
    let normal=ItemFrame::placed(normal_support+IVec3::new(0,1,0),IVec3::new(0,1,0)).unwrap();
    let glow=ItemFrame::placed_variant(glow_support+IVec3::new(0,1,0),IVec3::new(0,1,0),true).unwrap();
    assert!(w.place_item_frame(normal));assert!(w.place_item_frame(glow));
    assert!(w.insert_frame_item(normal,ItemStack::new(&items,ITEM_STICK,1),&items));
    assert!(w.insert_frame_item(glow,ItemStack::new(&items,ITEM_GLOW_INK_SAC,1),&items));
    let rows=snapshot(&[Mob::new(MobKind::Squid,Vec3::new(8.5,141.,8.5),100),
        Mob::new(MobKind::GlowSquid,Vec3::new(10.5,141.,8.5),103)]);
    assert_eq!(rows.len(),2);assert!(w.set_squid_records(&rows));
    let expected=w.item_frames().to_vec();
    let mut p=SurvivalState::new();p.hunger=10.;
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_GOLDEN_APPLE,1));assert!(p.eat_selected(&items));
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_PUFFERFISH,1));assert!(p.eat_selected(&items));
    p.damage(1.5);p.add_exhaustion(1.25);p.tick(0.05);
    p.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_GLOW_ITEM_FRAME,1));
    let pos=Vec3::new(8.5,162.,8.5);
    let bytes=game_to_bytes(&w,Some(&PlayerSave::new(pos,0.,0.,pos,p.clone())),&Default::default());
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_GLOW_FRAME));
    let mut tail=bytes.len()-4;
    for (magic,inner,variable) in [(b"GFI1",53,true),(b"SQI1",52,true),(b"EPH1",51,false),
        (b"IFM2",50,false),(b"ABS1",49,false)] {
        assert_eq!(&bytes[tail-4..tail],magic);
        assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
        let n=if variable {u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap()) as usize+12}
            else if magic==b"IFM2" {8}else{12};
        tail-=n;
    }
    assert_eq!(&bytes[tail-4..tail],b"FEX1");
    let loaded=game_from_bytes(&bytes).unwrap();
    assert_eq!(loaded.world.item_frames(),&expected);
    assert_eq!(loaded.world.squid_records(),&rows);
    assert_eq!(loaded.player.as_ref().unwrap().survival.effects,p.effects);
    assert_eq!(loaded.player.as_ref().unwrap().survival.absorption(),p.absorption());
    assert_eq!(loaded.player.as_ref().unwrap().survival.exhaustion,p.exhaustion);
    let second=game_to_bytes(&loaded.world,loaded.player.as_ref(),&Default::default());
    let reopened=game_from_bytes(&second).unwrap();
    assert_eq!(reopened.world.item_frames(),&expected);
    assert_eq!(reopened.world.squid_records(),&rows);
    println!("GENERAL_SIX_FOOTERS_OK glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 reopens=2");
    // Placas usam um wrapper externo próprio sem modificar os seis
    // footers anteriores; as duas faces sobrevivem à mesma reabertura.
    let mut w=reopened.world;
    let p=reopened.player.unwrap();
    let sign_support=IVec3::new(12,160,8);w.set_block_quiet(sign_support,STONE);
    let sign_at=sign_support+IVec3::new(0,1,0);
    let pose=jogo_voxel::sign::SignPose::Standing(6);
    assert!(w.place_sign(sign_at,pose));
    let front=["Vale".into(),"Água".into(),"".into(),"".into()];
    let back=["Floresta".into(),"Açude".into(),"".into(),"".into()];
    assert!(w.set_sign_text(sign_at,pose.id(),0,front.clone()));
    assert!(w.set_sign_text(sign_at,pose.id(),1,back.clone()));
    let bytes=game_to_bytes(&w,Some(&p),&Default::default());
    assert_eq!(save_version_of(&bytes),Some(jogo_voxel::save::SAVE_VERSION_SIGNS));
    let n=bytes.len();
    assert_eq!(&bytes[n-8..n-4],b"SGN1");
    assert_eq!(u32::from_le_bytes(bytes[n-12..n-8].try_into().unwrap()),54);
    let got=game_from_bytes(&bytes).unwrap();
    assert_eq!(got.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
    assert_eq!(got.world.item_frames(),&expected);
    assert_eq!(got.world.squid_records(),&rows);
    assert_eq!(got.player.as_ref().unwrap().survival,p.survival);
    println!("GENERAL_SEVEN_FOOTERS_OK signs=55 glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 reopens=3");
    // A colônia de abelhas e as idades são envelopes 56 e 57, sem
    // renumerar nenhum bloco, item nem footer dos sistemas existentes.
    let mut w=got.world;let player=got.player.unwrap();
    let hive=IVec3::new(6,161,8);
    w.set_block_quiet(hive,jogo_voxel::bee::HivePose{nest:true,facing:1,full:true}.id());
    assert!(w.bees.add_inside_qa(hive));
    let id=w.bees.bees[0].id;
    w.bees.bees[0].phase=jogo_voxel::bee::Phase::Seek;
    w.bees.bees[0].pos=Vec3::new(6.5,161.5,10.5);
    assert!(w.bees.feed_qa(id,jogo_voxel::dye_palette::DANDELION_ITEM));
    let colony=w.bees.clone();
    for _ in 0..2{
        let bytes=game_to_bytes(&w,Some(&player),&Default::default());
        assert_eq!(save_version_of(&bytes),Some(jogo_voxel::save::SAVE_VERSION_BEE_AGES));
        let mut tail=bytes.len()-4;
        for (magic,inner) in [(b"BGR2",56),(b"BEE2",55),(b"SGN1",54),(b"GFI1",53),(b"SQI1",52)] {
            assert_eq!(&bytes[tail-4..tail],magic);
            assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
            tail-=12+u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap()) as usize;
        }
        assert_eq!(&bytes[tail-4..tail],b"EPH1");
        let reopened=game_from_bytes(&bytes).unwrap();
        assert_eq!(reopened.world.bees,colony);
        assert_eq!(reopened.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
        assert_eq!(reopened.world.item_frames(),&expected);
        assert_eq!(reopened.world.squid_records(),&rows);
        assert_eq!(reopened.player.unwrap().survival,player.survival);
        w=reopened.world;
    }
    println!("GENERAL_NINE_FOOTERS_OK ages=57 bees=56 signs=55 glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 reopens=5");

    // Ovelhas coloridas envolvem o save inteiro com SCF3: os nove
    // rodapés anteriores conservam seus comprimentos e versões.
    use jogo_voxel::{dye_palette::DyeColor as C,farm_save::FarmRecord};
    let original=game_to_bytes(&w,Some(&player),&Default::default());
    let colored=[
        FarmRecord{id:2001,kind:MobKind::Sheep,pos:Vec3::new(9.5,162.,11.5),yaw:0.,health:8.,
            juvenile_ticks:0,cooldown_ticks:0,sheared:true,wool_color:C::Blue,egg_seconds_left:None, extra:None,},
        FarmRecord{id:2003,kind:MobKind::Sheep,pos:Vec3::new(10.5,162.,11.5),yaw:0.,health:8.,
            juvenile_ticks:100,cooldown_ticks:0,sheared:false,wool_color:C::Orange,egg_seconds_left:None, extra:None,},
    ];
    w.set_farm_records(&colored).unwrap();
    let mut first=None;
    for _ in 0..2 {
        let bytes=game_to_bytes(&w,Some(&player),&Default::default());
        assert_eq!(save_version_of(&bytes),Some(jogo_voxel::save::SAVE_VERSION_SHEEP_COLORS));
        let mut tail=bytes.len()-4;
        for (magic,inner,variable) in [(b"SCF3",57,false),(b"BGR2",56,true),(b"BEE2",55,true),
            (b"SGN1",54,true),(b"GFI1",53,true),(b"SQI1",52,true),(b"EPH1",51,false),
            (b"IFM2",50,false),(b"ABS1",49,false)] {
            assert_eq!(&bytes[tail-4..tail],magic);
            assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
            tail-=if variable{12+u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize}
                else if matches!(magic,b"SCF3"|b"IFM2"){8}else{12};
        }
        assert_eq!(&bytes[tail-4..tail],b"FEX1");
        let reopened=game_from_bytes(&bytes).unwrap();
        assert_eq!(reopened.versao,58);
        assert_eq!(reopened.world.farm_records(),colored);
        assert_eq!(reopened.world.bees,colony);
        assert_eq!(reopened.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
        assert_eq!(reopened.world.item_frames(),&expected);
        assert_eq!(reopened.world.squid_records(),&rows);
        assert_eq!(reopened.player.unwrap().survival,player.survival);
        if let Some(ref previous)=first {assert_eq!(previous,&bytes);}else{first=Some(bytes);}
        w=reopened.world;
    }
    let valid=first.unwrap();
    let crc_fix=|b:&mut Vec<u8>|{let n=b.len()-4;let crc=jogo_voxel::texpack::crc32(&b[..n]).to_le_bytes();b[n..].copy_from_slice(&crc);};
    let mut wrong=valid.clone();
    let at=wrong.len()-12;wrong[at..at+4].copy_from_slice(&58u32.to_le_bytes());crc_fix(&mut wrong);
    assert!(game_from_bytes(&wrong).is_err());
    let mut missing=valid.clone();let at=missing.len()-12;
    missing.drain(at..at+8);missing[4..8].copy_from_slice(&57u32.to_le_bytes());crc_fix(&mut missing);
    assert!(game_from_bytes(&missing).is_err()); // FAR3 cannot hide in v57.
    // Quadros externos v63 não reserializam os dez rodapés internos.
    let painting=jogo_voxel::painting::Painting::new(
        normal_support+IVec3::new(0,0,1),IVec3::new(0,0,1),
        &jogo_voxel::painting::Variant{id:"test_own".into(),width:1,height:1}).unwrap();
    assert!(w.place_painting(painting.clone()));
    let mut combined=None;
    for _ in 0..2 {
        let bytes=game_to_bytes(&w,Some(&player),&Default::default());
        assert_eq!(save_version_of(&bytes),Some(jogo_voxel::save::SAVE_VERSION_PAINTINGS));
        let tail=bytes.len()-4;
        assert_eq!(&bytes[tail-4..tail],b"PNF1");
        assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),58);
        let start=tail-12-u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize;
        let mut unwrapped=bytes[..start].to_vec();
        unwrapped[4..8].copy_from_slice(&58u32.to_le_bytes());
        let crc=jogo_voxel::texpack::crc32(&unwrapped).to_le_bytes();unwrapped.extend_from_slice(&crc);
        assert_eq!(unwrapped,valid);
        let reopened=game_from_bytes(&bytes).unwrap();
        assert_eq!(reopened.world.paintings(),&[painting.clone()]);
        assert_eq!(reopened.world.farm_records(),colored);
        assert_eq!(reopened.world.bees,colony);
        assert_eq!(reopened.world.item_frames(),&expected);
        assert_eq!(reopened.world.squid_records(),&rows);
        assert_eq!(reopened.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
        assert_eq!(reopened.player.unwrap().survival,player.survival);
        if let Some(ref previous)=combined{assert_eq!(previous,&bytes);}else{combined=Some(bytes);}
        w=reopened.world;
    }
    let mut malformed=combined.unwrap();let n=malformed.len();
    malformed[n-12..n-8].copy_from_slice(&63u32.to_le_bytes());crc_fix(&mut malformed);
    assert!(game_from_bytes(&malformed).is_err());
    assert_eq!(w.remove_painting(&painting),Some(painting));
    assert_eq!(game_to_bytes(&w,Some(&player),&Default::default()),valid);
    println!("GENERAL_PAINTING_ELEVEN_FOOTERS_OK painting=63 sheep=58 inner_bytes=1 reopens=2 corrupt=1 removal=1");
    let white=[FarmRecord{wool_color:C::White,..colored[0]},FarmRecord{wool_color:C::White,..colored[1]}];
    w.set_farm_records(&white).unwrap();
    assert_eq!(save_version_of(&game_to_bytes(&w,Some(&player),&Default::default())),Some(57));
    w.set_farm_records(&[]).unwrap();
    assert_eq!(game_to_bytes(&w,Some(&player),&Default::default()),original);
    println!("GENERAL_TEN_FOOTERS_OK sheep=58 ages=57 bees=56 signs=55 glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 reopens=7 corrupt=2 legacy=1");

    // A mesma combinação com um observador esperando ligar, ligado e
    // por fim desligado. O rodapé OBS1 envolve SCF3, sem mover os dez.
    use jogo_voxel::{observer as o,redstone::Redstone,block::{AIR,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON}};
    w.set_farm_records(&colored).unwrap();
    let baseline=game_to_bytes(&w,Some(&player),&Default::default());
    let obs=IVec3::new(13,161,10);
    let back_at=obs+o::offset(0);
    let front_at=obs+o::offset(1);
    for p in [obs,back_at,front_at]{assert_eq!(w.get_block(p),AIR);}
    w.set_block_quiet(back_at,REDSTONE_LAMP_OFF);
    w.set_block_quiet(obs,o::block(1,false));
    w.set_block_quiet(front_at,STONE);
    Redstone::new().tick(&mut w,0.05);
    let mut wait_bytes=None;
    for phase in 0..3 {
        let bytes=game_to_bytes(&w,Some(&player),&Default::default());
        assert_eq!(save_version_of(&bytes),Some(jogo_voxel::save::SAVE_VERSION_OBSERVER));
        let mut tail=bytes.len()-4;
        for (magic,inner,variable) in [(b"OBS1",58,true),(b"SCF3",57,false),(b"BGR2",56,true),(b"BEE2",55,true),
            (b"SGN1",54,true),(b"GFI1",53,true),(b"SQI1",52,true),(b"EPH1",51,false),
            (b"IFM2",50,false),(b"ABS1",49,false)] {
            assert_eq!(&bytes[tail-4..tail],magic);
            assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
            tail-=if variable{12+u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize}
                else if matches!(magic,b"SCF3"|b"IFM2"){8}else{12};
        }
        assert_eq!(&bytes[tail-4..tail],b"FEX1");
        let reopened=game_from_bytes(&bytes).unwrap();assert_eq!(reopened.versao,59);
        assert_eq!(reopened.world.farm_records(),colored);
        assert_eq!(reopened.world.bees,colony);
        assert_eq!(reopened.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
        assert_eq!(reopened.world.item_frames(),&expected);
        assert_eq!(reopened.world.squid_records(),&rows);
        assert_eq!(&reopened.player.as_ref().unwrap().survival,&player.survival);
        assert_eq!(game_to_bytes(&reopened.world,reopened.player.as_ref(),&Default::default()),bytes);
        if phase==0{wait_bytes=Some(bytes);}
        w=reopened.world;
        let mut r=Redstone::new();
        assert_eq!(w.get_block(obs),o::block(1,phase==1));
        match phase {
            0=>{r.tick(&mut w,0.05);assert_eq!(w.get_block(obs),o::block(1,true));
                assert_eq!(w.get_block(back_at),REDSTONE_LAMP_ON);r.tick(&mut w,0.05);}
            1=>{r.tick(&mut w,0.05);assert_eq!(w.get_block(obs),o::block(1,false));
                assert_eq!(w.get_block(back_at),REDSTONE_LAMP_OFF);}
            _=>{for _ in 0..6{r.tick(&mut w,0.05);}assert_eq!(w.get_block(obs),o::block(1,false));}
        }
    }
    let wait_bytes=wait_bytes.unwrap();
    let foot=wait_bytes.len()-4-12;
    let len=u32::from_le_bytes(wait_bytes[foot..foot+4].try_into().unwrap())as usize;
    let mut wrong=wait_bytes.clone();wrong[foot+4..foot+8].copy_from_slice(&59u32.to_le_bytes());crc_fix(&mut wrong);
    assert!(game_from_bytes(&wrong).is_err());
    let mut missing=wait_bytes.clone();missing.drain(foot-len..foot+12);missing[4..8].copy_from_slice(&58u32.to_le_bytes());crc_fix(&mut missing);
    assert!(game_from_bytes(&missing).is_err());
    for p in [obs,back_at,front_at]{w.set_block_quiet(p,AIR);}
    assert_eq!(game_to_bytes(&w,Some(&player),&Default::default()),baseline);
    println!("GENERAL_ELEVEN_FOOTERS_OK observer=59 sheep=58 ages=57 bees=56 signs=55 glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 reopens=10 corrupt=2 legacy=1");
    {
    use jogo_voxel::{village::{VillageState,VillagerData,Profession,execute_trade},
        village_restock::{DayStamp,DailyRestock,tick_daily},save::{SaveExtras,VillageSave,game_to_bytes_extras},
        item::{Inventory,ITEM_WHEAT},block::{AIR,COMPOSTER}};
    w.set_farm_records(&colored).unwrap();
    let work=IVec3::new(4,160,4);let vpos=Vec3::new(4.5,160.,6.5);
    for x in 3..=5{for z in 3..=7{for y in 159..=162{
        w.set_block_quiet(IVec3::new(x,y,z),if y==159{STONE}else{AIR});
    }}}
    w.set_block_quiet(work,COMPOSTER);
    let mut d=VillagerData::new(Some(Profession::Farmer),work,work,work,work);
    let mut mob=Mob::new(MobKind::Villager,vpos,701);
    let trade=|d:&mut VillagerData|{
        let mut inv=Inventory::new();inv.add(ItemStack::new(&items,ITEM_WHEAT,64),&items);
        execute_trade(d,0,&mut inv,&items).unwrap();
    };
    let day=DayStamp::new(7,0.31).unwrap();w.restock_clock=Some(day);
    trade(&mut d);assert!(tick_daily(&w,&mut d,vpos,161.,true,day));
    trade(&mut d);assert!(tick_daily(&w,&mut d,vpos,161.,true,day));
    trade(&mut d);assert!(!tick_daily(&w,&mut d,vpos,1000.,true,day));
    let serialize=|w:&World,mob:Mob|{
        let mobs=[mob];let state=VillageState::default();
        game_to_bytes_extras(w,Some(&player),&SaveExtras{
            furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
            enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,
            village:Some(VillageSave{state:&state,mobs:&mobs}),endgame:None,structures:None,wither:None,beacons:None})
    };
    for (day,count) in [(7,2),(8,1)]{
        mob.villager=Some(d);
        let bytes=serialize(&w,mob.clone());assert_eq!(save_version_of(&bytes),Some(62));
        let mut tail=bytes.len()-4;
        for (magic,inner,variable) in [(b"VRC2",58,true),(b"SCF3",57,false),(b"BGR2",56,true),(b"BEE2",55,true),
            (b"SGN1",54,true),(b"GFI1",53,true),(b"SQI1",52,true),(b"EPH1",51,false),(b"IFM2",50,false),(b"ABS1",49,false)]{
            assert_eq!(&bytes[tail-4..tail],magic);
            assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
            tail-=if variable{12+u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize}
                else if matches!(magic,b"SCF3"|b"IFM2"){8}else{12};
        }
        assert_eq!(&bytes[tail-4..tail],b"FEX1");
        let loaded=game_from_bytes(&bytes).unwrap();assert_eq!(loaded.versao,62);
        assert_eq!(loaded.world.farm_records(),colored);assert_eq!(loaded.world.bees,colony);
        assert_eq!(loaded.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
        assert_eq!(loaded.world.item_frames(),&expected);assert_eq!(loaded.world.squid_records(),&rows);
        assert_eq!(loaded.player.unwrap().survival,player.survival);
        w=loaded.world;d=loaded.village_mobs[0].villager.unwrap();
        assert_eq!(d.daily_restock,Some(DailyRestock{day,count}));
        assert_eq!(d.xp,6);
        if day==7{
            assert!(!tick_daily(&w,&mut d,vpos,1000.,true,w.restock_clock.unwrap()));
            let morning=DayStamp::new(8,0.1).unwrap();w.restock_clock=Some(morning);
            assert!(tick_daily(&w,&mut d,vpos,1.,true,morning));
        }
    }
    println!("GENERAL_ELEVEN_FOOTERS_OK restock=62 sheep=58 ages=57 bees=56 signs=55 glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 days=2 reopens=2 cap=2");
    // Agora o mesmo arquivo contém os dois candidatos juntos. O relógio
    // externo não pode engolir o pulso pendente nem o contador de estoque.
    w.set_block_quiet(back_at,REDSTONE_LAMP_OFF);
    w.set_block_quiet(obs,o::block(1,false));
    w.set_block_quiet(front_at,STONE);
    Redstone::new().tick(&mut w,0.05);
    let day8=w.restock_clock.unwrap();assert_eq!(day8.day,8);
    trade(&mut d);assert!(tick_daily(&w,&mut d,vpos,161.,true,day8));
    trade(&mut d);assert!(!tick_daily(&w,&mut d,vpos,1000.,true,day8));
    let mut first=None;
    for (day,count,powered) in [(8,2,false),(9,1,true)]{
        mob.villager=Some(d);
        let bytes=serialize(&w,mob);assert_eq!(save_version_of(&bytes),Some(62));
        let mut tail=bytes.len()-4;
        for (magic,inner,variable) in [(b"VRC2",59,true),(b"OBS1",58,true),(b"SCF3",57,false),
            (b"BGR2",56,true),(b"BEE2",55,true),(b"SGN1",54,true),(b"GFI1",53,true),(b"SQI1",52,true),
            (b"EPH1",51,false),(b"IFM2",50,false),(b"ABS1",49,false)]{
            assert_eq!(&bytes[tail-4..tail],magic);
            assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
            tail-=if variable{12+u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize}
                else if matches!(magic,b"SCF3"|b"IFM2"){8}else{12};
        }
        assert_eq!(&bytes[tail-4..tail],b"FEX1");
        let loaded=game_from_bytes(&bytes).unwrap();assert_eq!(loaded.versao,62);
        assert_eq!(loaded.world.farm_records(),colored);assert_eq!(loaded.world.bees,colony);
        assert_eq!(loaded.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
        assert_eq!(loaded.world.item_frames(),&expected);assert_eq!(loaded.world.squid_records(),&rows);
        assert_eq!(loaded.player.unwrap().survival,player.survival);
        w=loaded.world;d=loaded.village_mobs[0].villager.unwrap();
        assert_eq!(d.daily_restock,Some(DailyRestock{day,count}));
        assert_eq!(w.get_block(obs),o::block(1,powered));
        assert_eq!(w.get_block(back_at),if powered{REDSTONE_LAMP_ON}else{REDSTONE_LAMP_OFF});
        if day==8{
            first=Some(bytes);
            assert!(!tick_daily(&w,&mut d,vpos,1000.,true,w.restock_clock.unwrap()));
            let morning=DayStamp::new(9,0.1).unwrap();w.restock_clock=Some(morning);
            assert!(tick_daily(&w,&mut d,vpos,1.,true,morning));
            let mut r=Redstone::new();r.tick(&mut w,0.05);
            assert_eq!(w.get_block(obs),o::block(1,true));assert_eq!(w.get_block(back_at),REDSTONE_LAMP_ON);
            r.tick(&mut w,0.05);
        }else{
            Redstone::new().tick(&mut w,0.05);
            assert_eq!(w.get_block(obs),o::block(1,false));assert_eq!(w.get_block(back_at),REDSTONE_LAMP_OFF);
        }
    }
    let mixed=first.unwrap();let vrc=mixed.len()-4-12;
    let vrc_len=u32::from_le_bytes(mixed[vrc..vrc+4].try_into().unwrap())as usize;
    let obs_footer=vrc-vrc_len-12;
    for at in [vrc+4,obs_footer+4]{
        let mut corrupt=mixed.clone();corrupt[at..at+4].copy_from_slice(&62u32.to_le_bytes());crc_fix(&mut corrupt);
        assert!(game_from_bytes(&corrupt).is_err());
    }
    println!("GENERAL_TWELVE_FOOTERS_OK restock=62 observer=59 sheep=58 ages=57 bees=56 signs=55 glow=54 squid=53 phase=52 frame=51 absorption=50 food=49 days=2 reopens=2 cap=2 pulse=1 corrupt=2");
    // Inclui quadro no save com os 12 rodapés, inclusive estoque
    // diário e relógio pendente do observador. Remove só o quadro
    // e prova que todos os bytes de baixo continuam iguais.
    let loaded=game_from_bytes(&mixed).unwrap();
    let mut world=loaded.world;let villager=loaded.village_mobs[0].clone();
    let baseline=serialize(&world,villager.clone());assert_eq!(save_version_of(&baseline),Some(62));
    // Preserve the original V80+12 footer proof on the same real villager.
    let mut farm=jogo_voxel::villager_farm::FarmState::default();
    let mut inv=jogo_voxel::villager_farm::PrivateInventory::default();
    inv.slots[0]=Some(ItemStack::new(&items,jogo_voxel::item::ITEM_SEEDS,4));
    farm.inventories.insert(villager.id,inv.clone());world.villager_farm=Some(farm);
    for _ in 0..2{
        let bytes=serialize(&world,villager.clone());assert_eq!(save_version_of(&bytes),Some(80));
        let f=bytes.len()-4-12;assert_eq!(&bytes[f+8..f+12],b"VIN8");
        assert_eq!(u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap()),62);
        let size=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
        let mut inner=bytes[..f-size].to_vec();inner[4..8].copy_from_slice(&62u32.to_le_bytes());
        let crc=jogo_voxel::texpack::crc32(&inner);inner.extend_from_slice(&crc.to_le_bytes());assert_eq!(inner,baseline);
        let got=game_from_bytes(&bytes).unwrap();assert_eq!(got.world.villager_farm.as_ref().unwrap().inventories[&villager.id],inv);
        assert_eq!(got.versao,80);world=got.world;
    }
    world.villager_farm=None;assert_eq!(serialize(&world,villager.clone()),baseline);
    println!("VILLAGER_FARM_MIXED_FOOTERS_OK inventory=80 restock=62 observer=59 inner_bytes=1 reopens=2");
    let painting=jogo_voxel::painting::Painting::new(normal_support+IVec3::new(0,0,1),IVec3::new(0,0,1),
        &jogo_voxel::painting::Variant{id:"test_own".into(),width:1,height:1}).unwrap();
    assert!(world.place_painting(painting.clone()));
    use jogo_voxel::advancement::{Advancement,Catalog,Event,Progress,wrap_qa_save,split_qa_save};
    let achievement=Advancement::from_local("story/qa_mixed",br#"{"criteria":{"tick":{"trigger":"minecraft:tick"}}}"#,
        &jogo_voxel::vanilla_data::TagBake::default(),|_|None).unwrap();
    let catalog=Catalog::new(vec![achievement]).unwrap();
    let mut advancement=Progress::default();
    assert_eq!(advancement.observe(&catalog,Event::Tick).len(),1);
    for _ in 0..2{
        let bytes=serialize(&world,villager.clone());assert_eq!(save_version_of(&bytes),Some(63));
        let wrapped=wrap_qa_save(bytes.clone(),&advancement).unwrap();
        assert_eq!(save_version_of(&wrapped),Some(69));
        assert!(game_from_bytes(&wrapped).is_err());
        let (inner,progress)=split_qa_save(&wrapped).unwrap();
        assert_eq!(inner,bytes);assert_eq!(progress,advancement);
        assert_eq!(wrap_qa_save(inner,&progress).unwrap(),wrapped);
        let tail=bytes.len()-4;assert_eq!(&bytes[tail-4..tail],b"PNF1");
        assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),62);
        let start=tail-12-u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize;
        let mut stripped=bytes[..start].to_vec();stripped[4..8].copy_from_slice(&62u32.to_le_bytes());
        let crc=jogo_voxel::texpack::crc32(&stripped).to_le_bytes();stripped.extend_from_slice(&crc);
        assert_eq!(stripped,baseline);
        let reopened=game_from_bytes(&bytes).unwrap();assert_eq!(reopened.versao,63);
        assert_eq!(reopened.world.paintings(),&[painting.clone()]);
        assert_eq!(reopened.world.farm_records(),colored);
        assert_eq!(reopened.world.bees,colony);
        assert_eq!(reopened.world.get_block(obs),o::block(1,false));
        assert_eq!(reopened.village_mobs[0].villager.unwrap().daily_restock,Some(DailyRestock{day:8,count:2}));
        world=reopened.world;
    }
    // Animal envelopes in the very same world with 13 previous footers.
    // Only adding the pig saddle footer may change the v66 byte stream.
    let base63=serialize(&world,villager.clone());
    let cow=FarmRecord{id:3001,kind:MobKind::MooshroomRed,pos:Vec3::new(11.5,162.,11.5),yaw:0.,health:10.,
        juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:C::White,egg_seconds_left:None, extra:None,};
    let brown=FarmRecord{id:3003,kind:MobKind::MooshroomBrown,..cow};
    let pig=FarmRecord{id:3005,kind:MobKind::Pig,..cow};
    let mut animals=colored.to_vec();animals.extend([cow,brown,pig]);
    world.set_farm_records(&animals).unwrap();
    let v66=serialize(&world,villager.clone());assert_eq!(save_version_of(&v66),Some(66));
    assert!(world.set_pig_saddle_ids(&[3005]));
    let mut first=None;
    for _ in 0..2{
        let v73=serialize(&world,villager.clone());assert_eq!(save_version_of(&v73),Some(73));
        let mut tail=v73.len()-4;
        for (magic,inner,variable) in [(b"PGS1",66,true),(b"MCF4",63,false),(b"PNF1",62,true),
            (b"VRC2",59,true),(b"OBS1",58,true),(b"SCF3",57,false),(b"BGR2",56,true),(b"BEE2",55,true),
            (b"SGN1",54,true),(b"GFI1",53,true),(b"SQI1",52,true),(b"EPH1",51,false),(b"IFM2",50,false),(b"ABS1",49,false)]{
            assert_eq!(&v73[tail-4..tail],magic);
            assert_eq!(u32::from_le_bytes(v73[tail-8..tail-4].try_into().unwrap()),inner);
            tail-=if variable{12+u32::from_le_bytes(v73[tail-12..tail-8].try_into().unwrap())as usize}
                else if matches!(magic,b"MCF4"|b"SCF3"|b"IFM2"){8}else{12};
        }
        assert_eq!(&v73[tail-4..tail],b"FEX1");
        let outer=v73.len()-4-12;let start=outer-u32::from_le_bytes(v73[outer..outer+4].try_into().unwrap())as usize;
        let mut stripped=v73[..start].to_vec();stripped[4..8].copy_from_slice(&66u32.to_le_bytes());
        let crc=jogo_voxel::texpack::crc32(&stripped).to_le_bytes();stripped.extend_from_slice(&crc);
        assert_eq!(stripped,v66,"PGS1 must not reserialize inner v66");
        let loaded=game_from_bytes(&v73).unwrap();assert_eq!(loaded.versao,73);
        assert_eq!(loaded.world.farm_records(),animals);assert_eq!(loaded.world.pig_saddle_ids(),&[3005]);
        assert_eq!(loaded.world.paintings(),&[painting.clone()]);assert_eq!(loaded.world.bees,colony);
        assert_eq!(loaded.world.get_block(obs),o::block(1,false));assert_eq!(loaded.world.squid_records(),&rows);
        assert_eq!(loaded.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
        assert_eq!(loaded.world.item_frames(),&expected);assert_eq!(loaded.player.unwrap().survival,player.survival);
        assert_eq!(loaded.village_mobs[0].villager.unwrap().daily_restock,Some(DailyRestock{day:8,count:2}));
        if let Some(ref prior)=first{assert_eq!(prior,&v73);}else{first=Some(v73);}
        world=loaded.world;
    }
    // WLF1 is a genuinely independent envelope; exact inner v73
    // can be restored and validated, all fifteen lower footers intact.
    let inner73=first.as_ref().unwrap().clone();
    let pet=jogo_voxel::wolf::WolfRecord{id:3011,rng:9,pos:Vec3::new(8.5,163.,8.5),yaw:0.,health:40.,anger:0.,tamed:true,sitting:true,collar:jogo_voxel::dye_palette::DyeColor::Red,variant:jogo_voxel::wolf_variant::WolfVariant::Pale,armor:None};
    let wild=jogo_voxel::wolf::WolfRecord{id:3013,rng:11,health:7.,anger:12.,tamed:false,sitting:false,..pet};
    let wolves=[pet,wild];assert!(world.set_wolf_records(&wolves));
    for _ in 0..2{
        let bytes=serialize(&world,villager.clone());assert_eq!(save_version_of(&bytes),Some(76));
        let tail=bytes.len()-4;assert_eq!(&bytes[tail-4..tail],b"WLF1");
        assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),73);
        let start=tail-12-u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize;
        let mut stripped=bytes[..start].to_vec();stripped[4..8].copy_from_slice(&73u32.to_le_bytes());
        let crc=jogo_voxel::texpack::crc32(&stripped).to_le_bytes();stripped.extend_from_slice(&crc);
        assert_eq!(stripped,inner73);
        let reopened=game_from_bytes(&bytes).unwrap();assert_eq!(reopened.versao,76);
        assert_eq!(reopened.world.wolf_records(),&wolves);assert_eq!(reopened.world.farm_records(),animals);
        assert_eq!(reopened.world.pig_saddle_ids(),&[3005]);
        world=reopened.world;
    }
    assert!(world.set_wolf_records(&[]));assert_eq!(serialize(&world,villager.clone()),inner73);
    println!("GENERAL_ANIMALS_SIXTEEN_FOOTERS_OK wolves=76 pig=73 mooshroom=66 prior_footers=13 animals=7 reopens=2 inner_bytes=1 legacy_restored=1");
    let mut wrong=first.unwrap();let n=wrong.len();
    wrong[n-12..n-8].copy_from_slice(&73u32.to_le_bytes());crc_fix(&mut wrong);
    assert!(game_from_bytes(&wrong).is_err());
    assert!(world.set_pig_saddle_ids(&[]));assert_eq!(serialize(&world,villager.clone()),v66);
    world.set_farm_records(&colored).unwrap();assert_eq!(serialize(&world,villager.clone()),base63);
    println!("GENERAL_ANIMALS_FIFTEEN_FOOTERS_OK pig=73 mooshroom=66 prior_footers=13 animals=5 reopens=2 inner_bytes=1 corrupt=1 legacy_restored=1");

    #[cfg(feature="experimental-jukebox")]
    {
        use jogo_voxel::{dimension::Dimension,item::ItemName,jukebox::{JUKEBOX_BLOCK,SongCatalog,disc_id},
            save::game_to_bytes_with_discoveries,weather::Weather};
        let serialize_jukebox=|w:&World,mob:Mob|{
            let mobs=[mob];let state=VillageState::default();
            let empty_extras=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
                enchanting:&Default::default(),anvils:&Default::default(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let other_worlds:Vec<_>=Dimension::ALL.into_iter().filter(|d|*d!=w.dimension).map(|d|World::new_dimension(w.seed,d)).collect();
            let others:Vec<_>=other_worlds.iter().map(|w|(w,&empty_extras)).collect();
            game_to_bytes_with_discoveries(w.seed,w,&player,&SaveExtras{
                furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
                enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,
                village:Some(VillageSave{state:&state,mobs:&mobs}),endgame:None,structures:None,wither:None,beacons:None},
                &others,&Weather::new(w.seed),None,&Default::default()).unwrap()
        };
        let painted=serialize(&world,villager.clone());
        assert_eq!(serialize_jukebox(&world,villager.clone()),painted);
        assert_eq!(save_version_of(&painted),Some(63));
        let at=IVec3::new(1,170,1);assert!(world.is_resident(at));
        let old=world.get_block(at);world.set_block_quiet(at,JUKEBOX_BLOCK);
        let catalog=SongCatalog::from_local(&[("cat".into(),br#"{"sound_event":"qa:synthetic","description":"fixture","length_in_seconds":4,"comparator_output":9}"#.to_vec())]);
        world.set_jukebox_catalog(&catalog);
        let mut disc=ItemStack::new(&items,disc_id("cat").unwrap(),1);disc.name=ItemName::new("Açude misto");
        assert!(world.jukebox_automation_insert(at,&mut Some(disc)).is_some());
        for _ in 0..17{world.tick_jukeboxes(|_|true);}
        let mut previous=None;
        for _ in 0..2{
            let bytes=serialize_jukebox(&world,villager.clone());
            assert_eq!(save_version_of(&bytes),Some(67));
            let split=jogo_voxel::jukebox_archive::split_game(&bytes).unwrap();
            assert_eq!(save_version_of(split.base.as_ref()),Some(63));
            assert_eq!(split.base.as_ref(),serialize(&world,villager.clone()).as_slice());
            assert!(game_from_bytes(split.base.as_ref()).is_err(),"não aceitar conteúdo do disco sem envelope");
            if let Some(ref prior)=previous{assert_eq!(prior,&bytes);}else{previous=Some(bytes.clone());}
            let reopened=game_from_bytes(&bytes).unwrap();assert_eq!(reopened.versao,67);
            assert_eq!(reopened.world.jukebox_record(at).unwrap().stack,disc);
            assert_eq!(reopened.world.jukebox_record(at).unwrap().ticks,17);
            assert_eq!(reopened.world.paintings(),&[painting.clone()]);
            assert_eq!(reopened.world.farm_records(),colored);assert_eq!(reopened.world.bees,colony);
            assert_eq!(reopened.world.get_block(obs),o::block(1,false));
            assert_eq!(reopened.world.sign_texts()[&sign_at].sides,[front.clone(),back.clone()]);
            assert_eq!(reopened.world.item_frames(),&expected);assert_eq!(reopened.world.squid_records(),&rows);
            assert_eq!(reopened.village_mobs[0].villager.unwrap().daily_restock,Some(DailyRestock{day:8,count:2}));
            assert_eq!(reopened.player.unwrap().survival,player.survival);
            world=reopened.world;
        }
        // Combine exact v67 digest and all 13 older envelopes with
        // a pending machine without advancing the jukebox or observer.
        use jogo_voxel::dispenser::{self as machine,Kind,State};
        let baseline67=serialize_jukebox(&world,villager.clone());
        let machine_at=IVec3::new(12,161,13);let control=machine_at+IVec3::new(1,0,0);
        for q in [machine_at,control]{assert_eq!(world.get_block(q),AIR);}
        world.set_block_quiet(machine_at,machine::block(State{kind:Kind::Dropper,facing:1,triggered:false}));
        world.set_block_quiet(control,jogo_voxel::block::LEVER_OFF);
        let mut r=Redstone::new();assert_eq!(r.toggle_lever(&mut world,control),Some(true));r.tick(&mut world,0.);
        let triggered=machine::block(State{kind:Kind::Dropper,facing:1,triggered:true});
        let mut prior70=None;
        for _ in 0..2 {
            let bytes=serialize_jukebox(&world,villager.clone());assert_eq!(save_version_of(&bytes),Some(70));
            let f=bytes.len()-4-12;assert_eq!(&bytes[f+8..f+12],b"DPT1");
            assert_eq!(u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap()),67);
            let start=f-u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
            assert_eq!(&bytes[start..start+4],b"DPR1");assert_eq!(u32::from_le_bytes(bytes[start+23..start+27].try_into().unwrap()),200000);
            let mut inner67=bytes[..start].to_vec();inner67[4..8].copy_from_slice(&67u32.to_le_bytes());
            let crc=jogo_voxel::texpack::crc32(&inner67);inner67.extend_from_slice(&crc.to_le_bytes());
            let split=jogo_voxel::jukebox_archive::split_game(&inner67).unwrap();
            assert_eq!(save_version_of(split.base.as_ref()),Some(63));
            let body=split.base.as_ref();let mut tail=body.len()-4;
            for (magic,inner,variable) in [(b"PNF1",62,true),(b"VRC2",59,true),(b"OBS1",58,true),
                (b"SCF3",57,false),(b"BGR2",56,true),(b"BEE2",55,true),(b"SGN1",54,true),(b"GFI1",53,true),
                (b"SQI1",52,true),(b"EPH1",51,false),(b"IFM2",50,false),(b"ABS1",49,false)]{
                assert_eq!(&body[tail-4..tail],magic);assert_eq!(u32::from_le_bytes(body[tail-8..tail-4].try_into().unwrap()),inner);
                tail-=if variable{12+u32::from_le_bytes(body[tail-12..tail-8].try_into().unwrap())as usize}
                    else if matches!(magic,b"SCF3"|b"IFM2"){8}else{12};
            }
            assert_eq!(&body[tail-4..tail],b"FEX1");
            // Missing the outer machine payload cannot be accepted, even
            // with an intact JBX digest/CRC, due to machine block identity.
            assert!(game_from_bytes(&inner67).is_err());
            // Strip JBX but preserve the machine bytes and valid checksum.
            let mut no_jbx=split.base.as_ref().to_vec();no_jbx.truncate(no_jbx.len()-4);
            no_jbx.extend_from_slice(&bytes[start..f+4]);no_jbx.extend_from_slice(&63u32.to_le_bytes());no_jbx.extend_from_slice(b"DPT1");
            no_jbx[4..8].copy_from_slice(&70u32.to_le_bytes());let crc=jogo_voxel::texpack::crc32(&no_jbx);
            no_jbx.extend_from_slice(&crc.to_le_bytes());assert!(game_from_bytes(&no_jbx).is_err());
            let mut bad=bytes.clone();bad[f+4..f+8].copy_from_slice(&70u32.to_le_bytes());crc_fix(&mut bad);assert!(game_from_bytes(&bad).is_err());
            if let Some(ref prior)=prior70{assert_eq!(prior,&bytes);}else{prior70=Some(bytes.clone());}
            let got=game_from_bytes(&bytes).unwrap();assert_eq!(got.versao,70);
            assert_eq!(got.world.get_block(machine_at),triggered);
            assert_eq!(got.world.jukebox_record(at).unwrap().ticks,17);assert_eq!(got.world.jukebox_record(at).unwrap().stack,disc);
            assert_eq!(got.world.paintings(),&[painting.clone()]);assert_eq!(got.world.farm_records(),colored);assert_eq!(got.world.bees,colony);
            assert_eq!(got.world.get_block(obs),o::block(1,false));assert_eq!(got.village_mobs[0].villager.unwrap().daily_restock,Some(DailyRestock{day:8,count:2}));
            world=got.world;
        }
        world.set_block_quiet(machine_at,AIR);world.set_block_quiet(control,AIR);
        assert_eq!(serialize_jukebox(&world,villager.clone()),baseline67);
        println!("GENERAL_FIFTEEN_FOOTERS_OK machines=70 jukebox=67 prior=13 pending=200000 elapsed=17 reopens=2 corrupt=3 removal=1");
        assert_eq!(world.jukebox_eject(at).unwrap().stack,disc);
        world.set_block_quiet(at,old);
        assert_eq!(serialize_jukebox(&world,villager.clone()),painted);
        println!("GENERAL_FOURTEEN_FOOTERS_OK jukebox=67 painting=63 prior=13 inner_bytes=1 reopens=2 elapsed=17 removal=1");
    }
    // v70 is outermost; all thirteen prior wrappers and their clocks
    // remain untouched. Schedule without advancing the existing observer.
    use jogo_voxel::dispenser::{self as machine,Kind,State};
    let baseline63=serialize(&world,villager.clone());assert_eq!(save_version_of(&baseline63),Some(63));
    let at=IVec3::new(12,161,13);let control=at+IVec3::new(1,0,0);
    for q in [at,control]{assert_eq!(world.get_block(q),AIR);}
    let id=machine::block(State{kind:Kind::Dropper,facing:1,triggered:false});
    world.set_block_quiet(at,id);world.set_block_quiet(control,jogo_voxel::block::LEVER_OFF);
    let mut redstone=Redstone::new();assert_eq!(redstone.toggle_lever(&mut world,control),Some(true));redstone.tick(&mut world,0.);
    let triggered=machine::block(State{kind:Kind::Dropper,facing:1,triggered:true});
    assert_eq!(world.get_block(at),triggered);
    let mut first70=None;
    for _ in 0..2{
        let bytes=serialize(&world,villager.clone());assert_eq!(save_version_of(&bytes),Some(70));
        let mut tail=bytes.len()-4;
        for (magic,inner,variable) in [(b"DPT1",63,true),(b"PNF1",62,true),(b"VRC2",59,true),(b"OBS1",58,true),
            (b"SCF3",57,false),(b"BGR2",56,true),(b"BEE2",55,true),(b"SGN1",54,true),(b"GFI1",53,true),
            (b"SQI1",52,true),(b"EPH1",51,false),(b"IFM2",50,false),(b"ABS1",49,false)]{
            assert_eq!(&bytes[tail-4..tail],magic);assert_eq!(u32::from_le_bytes(bytes[tail-8..tail-4].try_into().unwrap()),inner);
            tail-=if variable{12+u32::from_le_bytes(bytes[tail-12..tail-8].try_into().unwrap())as usize}
                else if matches!(magic,b"SCF3"|b"IFM2"){8}else{12};
        }
        assert_eq!(&bytes[tail-4..tail],b"FEX1");
        let f=bytes.len()-4-12;let start=f-u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
        assert_eq!(&bytes[start..start+4],b"DPR1");
        assert_eq!(u32::from_le_bytes(bytes[start+4..start+8].try_into().unwrap()),1);
        assert_eq!(u32::from_le_bytes(bytes[start+23..start+27].try_into().unwrap()),200000);
        if let Some(ref first)=first70{assert_eq!(first,&bytes);}else{first70=Some(bytes.clone());}
        let got=game_from_bytes(&bytes).unwrap();assert_eq!(got.versao,70);
        assert_eq!(got.world.get_block(at),triggered);
        assert_eq!(got.world.paintings(),&[painting.clone()]);
        assert_eq!(got.world.farm_records(),colored);assert_eq!(got.world.bees,colony);
        assert_eq!(got.world.get_block(obs),o::block(1,false));
        assert_eq!(got.village_mobs[0].villager.unwrap().daily_restock,Some(DailyRestock{day:8,count:2}));
        world=got.world;
    }
    let bytes=first70.unwrap();let f=bytes.len()-4-12;
    let mut bad=bytes.clone();bad[f+4..f+8].copy_from_slice(&70u32.to_le_bytes());crc_fix(&mut bad);assert!(game_from_bytes(&bad).is_err());
    let start=f-u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let mut bad=bytes.clone();bad.drain(start..f+12);bad[4..8].copy_from_slice(&63u32.to_le_bytes());crc_fix(&mut bad);assert!(game_from_bytes(&bad).is_err());
    world.set_block_quiet(at,AIR);world.set_block_quiet(control,AIR);
    assert_eq!(serialize(&world,villager.clone()),baseline63);
    println!("GENERAL_FOURTEEN_FOOTERS_OK dispenser=70 painting=63 restock=62 observer=59 pending=200000 reopens=2 corrupt=2 removal=1");
    assert_eq!(world.remove_painting(&painting),Some(painting));
    assert_eq!(serialize(&world,villager),baseline);
    println!("GENERAL_THIRTEEN_FOOTERS_OK painting=63 restock=62 observer=59 inner_bytes=1 reopens=2 removal=1");
    println!("GENERAL_ADVANCEMENT_FOURTEEN_FOOTERS_OK progress=69 painting=63 inner_exact=1 reopens=2 ordinary_refusal=1");

    }
}
