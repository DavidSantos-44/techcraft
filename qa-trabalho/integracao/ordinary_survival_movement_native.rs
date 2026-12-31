//! Independent read-only native sprint/swim archive witness. No App or save writer.
use jogo_voxel::{block::{AIR,STONE,WATER},dimension::Dimension,
    math::{IVec3,Vec3},native_world_clock,save,shell::{self,Difficulty,Settings},survival::GameMode};
use std::{fs,path::{Path,PathBuf}};
const SLUGS:[&str;6]=["01-fome","02-pacifico","03-nado","04-toque-suave","05-prata-tijolos","06-prata-musgo"];
const NAMES:[&str;6]=["01 Fome","02 Pacifico","03 Nado","04 Toque suave","05 Prata tijolos","06 Prata musgo"];
const ROOT_MARKER:&str="qa-survival-infestation-root.txt";
const ROOT_SIGN:&[u8]=b"TECHCRAFT SURVIVAL INFESTATION AUTHOR 1\n";
fn plain(p:&Path,dir:bool){
    let m=fs::symlink_metadata(p).unwrap();
    assert!(!m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}, "{p:?}");
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;assert_eq!(m.file_attributes()&0x400,0);}
}
fn rooted(p:&str)->PathBuf{
    let root=PathBuf::from(p);assert!(root.is_absolute());plain(&root,true);let root=root.canonicalize().unwrap();
    plain(&root.join(ROOT_MARKER),false);assert_eq!(fs::read(root.join(ROOT_MARKER)).unwrap(),ROOT_SIGN);
    plain(&root.join("mundos"),true);root
}
fn worlds(root:&Path)->Vec<shell::WorldEntry>{
    let rows=shell::list_worlds(&root.join("mundos"));assert_eq!(rows.len(),6);
    for slug in SLUGS{
        let e=rows.iter().find(|e|e.slug==slug).unwrap();let i=SLUGS.iter().position(|s|*s==slug).unwrap();
        assert_eq!((e.name.as_str(),e.seed,e.mode.as_deref()),(NAMES[i],Some(197),Some("survival")));
        assert_eq!(e.dir,root.join("mundos").join(slug));plain(&e.dir,true);
        for f in ["meta.cfg","mundo.dvxl","qa-survival-infestation-room.txt"]{plain(&e.dir.join(f),false);}
        assert_eq!(fs::read(e.dir.join("qa-survival-infestation-room.txt")).unwrap(),format!("TECHCRAFT SURVIVAL INFESTATION INITIAL 1 {slug}\n").as_bytes());
    }
    rows
}

fn read_case(pristine:&Path,root:&Path,slug:&str,phase:&str,checkpoint:&Path){
    assert!(slug=="02-pacifico"||slug=="03-nado");
    let pac=slug=="02-pacifico";let cold=phase=="cold";
    assert!(cold||phase=="movement");
    let start=if pac{Vec3::new(8.5,241.,8.5)}else{Vec3::new(4.5,244.5,8.5)};
    let init=worlds(pristine).into_iter().find(|e|e.slug==slug).unwrap();
    let e=worlds(root).into_iter().find(|e|e.slug==slug).unwrap();
    assert!(checkpoint.is_absolute());plain(checkpoint,false);
    assert_ne!(checkpoint.canonicalize().unwrap(),e.save_path.canonicalize().unwrap());
    assert_ne!(checkpoint.canonicalize().unwrap(),init.save_path.canonicalize().unwrap());
    let cfg=root.join("configuracoes.cfg");plain(&cfg,false);
    let settings=Settings::load(&cfg);
    assert_eq!(settings.difficulty,if pac{Difficulty::Peaceful}else{Difficulty::Normal});
    let audio=root.join("audio.cfg");plain(&audio,false);
    assert_eq!(fs::read_to_string(audio).unwrap(),settings.audio_config().to_text());
    let initial=fs::read(&init.save_path).unwrap();
    let cp=fs::read(checkpoint).unwrap();
    let raw=fs::read(&e.save_path).unwrap();
    assert_ne!(initial,cp);assert_ne!(initial,raw);assert_ne!(cp,raw);
    let b=save::game_from_bytes(&initial).unwrap();let c=save::game_from_bytes(&cp).unwrap();let g=save::game_from_bytes(&raw).unwrap();
    let initial_player=b.player.as_ref().unwrap();
    assert_eq!(initial_player.pos,start);assert_eq!(initial_player.spawn,start);
    assert_eq!((initial_player.yaw,initial_player.pitch),(-std::f32::consts::FRAC_PI_2,0.));
    let s0=&initial_player.survival;
    assert_eq!((s0.mode,s0.health,s0.hunger,s0.saturation,s0.exhaustion,s0.air_timer),
        (GameMode::Survival,if pac{9.}else{20.},if pac{9.}else{10.},0.,3.8,15.));
    assert!(s0.inventory.slots.iter().all(Option::is_none)&&s0.offhand().is_none());
    assert!(b.others.is_empty());
    let mut ticks=Vec::new();
    for cohort in [&c,&g]{
        assert_eq!((cohort.base_seed,cohort.world.seed,cohort.dimension),(197,197,Dimension::Overworld));
        assert_eq!(cohort.others.len(),2);
        for(d,dim)in cohort.others.iter().zip([Dimension::Infernal,Dimension::Final]){
            assert_eq!((d.dimension,d.world.dimension,d.world.seed),(dim,dim,dim.seed_for(197)));
            assert!(d.world.masmorra.peixes.is_empty()&&d.world.farm_records().is_empty()&&d.world.drop_records().is_empty()&&d.world.orb_records().is_empty());
        }
        let p=cohort.player.as_ref().unwrap();let s=&p.survival;
        assert_eq!((p.spawn,p.yaw,p.pitch),(initial_player.spawn,initial_player.yaw,initial_player.pitch));
        assert!((p.pos.z-start.z).abs()<0.025);
        let dist=p.pos.x-start.x;
        let lo=if pac{2.5}else{4.0};let hi=if pac{3.5}else{6.0};
        assert!((lo..=hi).contains(&dist),"{slug} {phase} actual x={} dist={dist}",p.pos.x);
        assert_eq!(s.mode,GameMode::Survival);assert!(s.effects.is_empty()&&s.armor.iter().all(Option::is_none));
        assert_eq!(s.inventory,s0.inventory);assert_eq!(s.offhand(),s0.offhand());
        assert_eq!(s.use_counter,0);assert_eq!(s.fire_timer,0.);
        assert!(cohort.world.masmorra.peixes.is_empty()&&cohort.world.farm_records().is_empty()&&cohort.world.drop_records().is_empty()&&cohort.world.orb_records().is_empty());
        let clock=native_world_clock::archived(&cohort.world).unwrap();
        assert!(clock.daylight()&&clock.simulated_ticks()>0&&clock.day_ticks()==6000+clock.simulated_ticks());
        ticks.push(clock.simulated_ticks());
        if pac{
            assert!((p.pos.y-start.y).abs()<0.03&&p.pos.x<12.01);
            assert!((10.0..=20.0).contains(&s.health));
            assert_eq!((s.hunger,s.saturation,s.exhaustion,s.air_timer),(9.,0.,3.8,15.));
            for x in 2..=13{for z in 2..=13{
                assert_eq!(cohort.world.get_block(IVec3::new(x,240,z)),STONE);
                assert_eq!(cohort.world.get_block(IVec3::new(x,241,z)),AIR);
            }}
        }else{
            assert!(p.pos.y>221.&&p.pos.y<start.y&&s.air_timer>0.&&s.air_timer<15.);
            assert_eq!((s.health,s.hunger,s.saturation),(20.,10.,0.));
            // Source-only no-horizontal-drift room: native corrected swim
            // accumulates .01 per metre even with Shift. Exact archive
            // displacement plus small f32 summation tolerance, no pixel
            // inferred float or wall-clock projection.
            assert!(s.exhaustion<4.&&(s.exhaustion-(3.8+dist*0.01)).abs()<0.003,
                "actual effort={} displacement={dist}",s.exhaustion);
            for x in 2..=29{for z in 2..=13{for y in 220..=248{
                let at=IVec3::new(x,y,z);
                let expected=if y==220||((x==2||x==29||z==2||z==13)&&y<248){STONE}
                    else if y==248{AIR}else{WATER};
                assert!(cohort.world.is_resident(at));assert_eq!(cohort.world.get_block(at),expected);
            }}}
            for x in 4..=11{for y in p.pos.y.floor() as i32..=247{
                assert_eq!(jogo_voxel::fluid::water_flow_direction(&cohort.world,IVec3::new(x,y,8)),Vec3::ZERO);
            }}
        }
    }
    let pc=c.player.as_ref().unwrap();let p=g.player.as_ref().unwrap();let sc=&pc.survival;let s=&p.survival;
    assert!(ticks[1]>ticks[0]);
    // No more horizontal key after the real F5 checkpoint (or the cold
    // reload of that previous actual SaveTitle result).
    assert_eq!((pc.pos.x,pc.pos.z),(p.pos.x,p.pos.z));
    assert_eq!((sc.hunger,sc.saturation,sc.exhaustion),(s.hunger,s.saturation,s.exhaustion));
    if pac{assert!(s.health>=sc.health);assert_eq!(pc.pos.y,p.pos.y);}
    else{
        assert!(p.pos.y<=pc.pos.y&&s.air_timer<sc.air_timer);
        if !cold{assert!(s.air_timer>=5.,"unsafe next cold air reserve");}
    }
    assert_eq!(fs::read(&init.save_path).unwrap(),initial);assert_eq!(fs::read(checkpoint).unwrap(),cp);assert_eq!(fs::read(&e.save_path).unwrap(),raw);
    println!("MOVEMENT_PHYSICAL_ARCHIVE_OK slug={slug} phase={phase} health={} hunger={} sat={} effort={} air={} x={} y={} z={} ticks={} checkpoint_x={} checkpoint_health={} checkpoint_air={} checkpoint_ticks={} distance={} exact_stock=1 source_geometry=1 actual_native_read_only=1",
        s.health,s.hunger,s.saturation,s.exhaustion,s.air_timer,p.pos.x,p.pos.y,p.pos.z,ticks[1],pc.pos.x,sc.health,sc.air_timer,ticks[0],p.pos.x-start.x);
}
fn main(){
    let a:Vec<_>=std::env::args().collect();
    assert_eq!(a.len(),7);assert_eq!(a[1],"case");
    read_case(&rooted(&a[2]),&rooted(&a[3]),&a[4],&a[5],Path::new(&a[6]));
}
