#![cfg(feature="qa-chiseled-bookshelf-runtime")]
use std::{collections::HashMap,path::{Path,PathBuf},process::{Command,Output}};
use jogo_voxel::{texpack::crc32,updater::sha256_hex};
fn png(r:u8)->Vec<u8>{
    let mut raw=Vec::new();for _ in 0..16{raw.push(0);for _ in 0..16{raw.extend_from_slice(&[r,19,53,255]);}}
    let len=raw.len() as u16;let mut z=vec![0x78,0x01,0x01];z.extend_from_slice(&len.to_le_bytes());z.extend_from_slice(&(!len).to_le_bytes());z.extend_from_slice(&raw);
    let(mut a,mut b)=(1u32,0u32);for v in raw{a=(a+v as u32)%65521;b=(b+a)%65521;}z.extend_from_slice(&((b<<16)|a).to_be_bytes());
    let mut out=b"\x89PNG\r\n\x1a\n".to_vec();let mut chunk=|k:&[u8;4],p:&[u8]|{out.extend_from_slice(&(p.len() as u32).to_be_bytes());let n=out.len();out.extend_from_slice(k);out.extend_from_slice(p);let c=crc32(&out[n..]).to_be_bytes();out.extend_from_slice(&c);};
    let mut h=vec![];h.extend_from_slice(&16u32.to_be_bytes());h.extend_from_slice(&16u32.to_be_bytes());h.extend_from_slice(&[8,6,0,0,0]);chunk(b"IHDR",&h);chunk(b"IDAT",&z);chunk(b"IEND",&[]);out
}
fn fixture(version:&str)->HashMap<String,Vec<u8>>{
    let mut f=HashMap::new();f.insert("version.json".into(),format!(r#"{{"id":"{version}"}}"#).into_bytes());
    f.insert("assets/minecraft/lang/pt_br.json".into(),br#"{"block.minecraft.stone":"Pedra"}"#.to_vec());
    f.insert("data/minecraft/tags/item/planks.json".into(),br#"{"values":["minecraft:oak_planks","minecraft:spruce_planks"]}"#.to_vec());
    f.insert("data/minecraft/tags/item/wooden_slabs.json".into(),br#"{"values":["minecraft:oak_slab"]}"#.to_vec());
    f.insert("data/minecraft/advancement/recipes/redstone/chiseled_bookshelf.json".into(),br##"{"criteria":{"has_planks":{"trigger":"minecraft:inventory_changed","conditions":{"items":[{"items":"#minecraft:planks"}]}},"has_the_recipe":{"trigger":"minecraft:recipe_unlocked","conditions":{"recipe":"minecraft:chiseled_bookshelf"}}},"requirements":[["has_planks","has_the_recipe"]],"rewards":{"recipes":["minecraft:chiseled_bookshelf"]}}"##.to_vec());
    f.insert("data/minecraft/recipe/chiseled_bookshelf.json".into(),br##"{"type":"minecraft:crafting_shaped","category":"redstone","pattern":["PPP","SSS","PPP"],"key":{"P":"#minecraft:planks","S":"#minecraft:wooden_slabs"},"result":{"id":"minecraft:chiseled_bookshelf","count":1}}"##.to_vec());
    let mut parts=vec![];
    for (facing,angle) in [("north",0),("east",90),("south",180),("west",270)]{for slot in 0..6{for occupied in [false,true]{
        let name=format!("qa_{slot}_{}",occupied as u8);parts.push(format!(r#"{{"when":{{"facing":"{facing}","slot_{slot}_occupied":"{occupied}"}},"apply":{{"model":"minecraft:block/{name}","y":{angle}}}}}"#));
        let x=slot%3*5;let y=slot/3*8;let tex=if occupied{"qa_full"}else{"qa_empty"};
        f.insert(format!("assets/minecraft/models/block/{name}.json"),format!(r##"{{"textures":{{"face":"minecraft:block/{tex}"}},"elements":[{{"from":[{x},{y},0],"to":[{}, {},1],"faces":{{"north":{{"texture":"#face"}}}}}}]}}"##,x+5,y+8).into_bytes());
    }}}
    f.insert("assets/minecraft/blockstates/chiseled_bookshelf.json".into(),format!(r#"{{"multipart":[{}]}}"#,parts.join(",")).into_bytes());
    // Synthetic item model deliberately has eleven quads (> generic drop limit six).
    // Uses the already-proved local shelf tile, no extra atlas or artwork.
    f.insert("assets/minecraft/items/chiseled_bookshelf.json".into(),br#"{"model":{"type":"minecraft:model","model":"minecraft:item/chiseled_bookshelf"}}"#.to_vec());
    let mut elements=vec![r##"{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"#face"},"down":{"texture":"#face"},"west":{"texture":"#face"},"east":{"texture":"#face"},"south":{"texture":"#face"}}}"##.to_owned()];
    for slot in 0..6{let(x,y)=(slot%3*5,slot/3*8);elements.push(format!(r##"{{"from":[{x},{y},0],"to":[{},{},1],"faces":{{"north":{{"texture":"#face"}}}}}}"##,x+5,y+8));}
    f.insert("assets/minecraft/models/item/chiseled_bookshelf.json".into(),format!(r#"{{"textures":{{"face":"minecraft:block/qa_empty"}},"display":{{"gui":{{"rotation":[30,225,0],"scale":[0.625,0.625,0.625]}}}},"elements":[{}]}}"#,elements.join(",")).into_bytes());
    for (i,name) in ["qa_full","qa_empty","stone","dirt","grass_block_top","grass_block_side","grass_block_side_overlay","sand","gravel","oak_log","oak_leaves","water_still"].iter().enumerate(){f.insert(format!("assets/minecraft/textures/block/{name}.png"),png(11+i as u8));}
    f
}
fn archive(rows:&HashMap<String,Vec<u8>>)->Vec<u8>{
    fn u16le(o:&mut Vec<u8>,v:u16){o.extend_from_slice(&v.to_le_bytes());}
    fn u32le(o:&mut Vec<u8>,v:u32){o.extend_from_slice(&v.to_le_bytes());}
    let mut out=Vec::new();let mut cd=Vec::new();
    for (name,b) in rows{let at=out.len() as u32;let crc=crc32(b);let n=b.len() as u32;let l=name.len() as u16;
        u32le(&mut out,0x04034b50);u16le(&mut out,20);for _ in 0..4{u16le(&mut out,0);}u32le(&mut out,crc);u32le(&mut out,n);u32le(&mut out,n);u16le(&mut out,l);u16le(&mut out,0);out.extend_from_slice(name.as_bytes());out.extend_from_slice(b);
        u32le(&mut cd,0x02014b50);u16le(&mut cd,20);u16le(&mut cd,20);for _ in 0..4{u16le(&mut cd,0);}u32le(&mut cd,crc);u32le(&mut cd,n);u32le(&mut cd,n);u16le(&mut cd,l);for _ in 0..4{u16le(&mut cd,0);}u32le(&mut cd,0);u32le(&mut cd,at);cd.extend_from_slice(name.as_bytes());}
    let offset=out.len() as u32;let size=cd.len() as u32;out.extend(cd);u32le(&mut out,0x06054b50);u16le(&mut out,0);u16le(&mut out,0);u16le(&mut out,rows.len() as u16);u16le(&mut out,rows.len() as u16);u32le(&mut out,size);u32le(&mut out,offset);u16le(&mut out,0);out
}
fn run(exe:&Path,root:&Path,jar:&Path,flag:bool,mode:&str,arg:&str)->Output{
    let mut c=Command::new(exe);c.current_dir(root).arg(arg);
    for (key,_) in std::env::vars_os(){if key.to_string_lossy().starts_with("TECHCRAFT_"){c.env_remove(key);}}
    c.env("TECHCRAFT_GERAL_LAUNCH_MODE",mode).env("TECHCRAFT_GERAL_LAUNCH_ROOT",root)
        .env("TECHCRAFT_UPDATE_URL","off").env("TECHCRAFT_JAVA_REF",jar);
    if flag{c.env("TECHCRAFT_QA_SHELF","1").env("TECHCRAFT_QA_SHELF_ROOT",root);}
    c.output().expect("execute disposable local process")
}
#[test]
fn chiseled_bookshelf_process_synthetic_startup_native_reopens_and_refusals(){
    let tmp=std::env::temp_dir().join(format!("tc-shelf-process-{}",std::process::id()));
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir_all(&tmp).unwrap();let package=tmp.canonicalize().unwrap();let _c=Clean(package.clone());
    let exe=package.join("TechCraft-shelf.exe");std::fs::copy(env!("CARGO_BIN_EXE_jogo-voxel-david"),&exe).unwrap();
    let hash=sha256_hex(&std::fs::read(&exe).unwrap());let source="0".repeat(40);
    let root=package.join("qa-estante-entalhada");std::fs::create_dir_all(root.join("mundos")).unwrap();
    std::fs::write(root.join("atualizador.txt"),b"off").unwrap();
    let manifest=package.join("previa-manifesto.json");
    let normal=sha256_hex(b"normal promoted");let perf=sha256_hex(b"companion");let cutter=sha256_hex(b"stonecutter");let recovery=sha256_hex(b"recovery");
    let write_manifest=|enabled:bool|std::fs::write(&manifest,format!(r#"{{"tipo":"previa-geral-40","fonte":"{source}","sha256":"{normal}","sha256_perf":"{perf}","sha256_stonecutter":"{cutter}","sha256_recovery":"{recovery}"{}}}"#,if enabled{format!(r#","sha256_shelf":"{hash}""#)}else{String::new()})).unwrap();
    write_manifest(true);
    std::fs::write(root.join("techcraft-geral-root.txt"),format!("TECHCRAFT GERAL ROOT 1\nmode=L\ntipo=previa-geral-40\nsource={source}\nexe_sha256={hash}\nrelative=qa-estante-entalhada")).unwrap();
    let path=jogo_voxel::chiseled_bookshelf_runtime::stage_scene(&root).unwrap();
    std::fs::write(root.join("qa-shelf-process-proof.txt"),b"TECHCRAFT SHELF DISPOSABLE PROCESS PROOF 1\n").unwrap();
    let before=std::fs::read(&path).unwrap();
    let jar=package.join("SYNTHETIC-1.21.8-TEST-ONLY.jar");let rows=fixture("1.21.8");std::fs::write(&jar,archive(&rows)).unwrap();
    let no_item=package.join("SYNTHETIC-NO-ITEM-MODEL.jar");let mut missing_item=rows.clone();
    missing_item.remove("assets/minecraft/models/item/chiseled_bookshelf.json");std::fs::write(&no_item,archive(&missing_item)).unwrap();
    let checked=run(&exe,&root,&no_item,true,"L","--techcraft-launch-root-check");assert!(checked.status.success(),"base shelf must still start: {:?}",checked);
    assert!(String::from_utf8_lossy(&checked.stdout).contains("SHELF_CRAFT_LOCAL_POLICY enabled=0"));
    let foreign=package.join("SYNTHETIC-ITEM-OUTSIDE-SHELF-ATLAS.jar");let mut foreign_rows=rows.clone();
    let item_key="assets/minecraft/models/item/chiseled_bookshelf.json";
    let art=String::from_utf8(foreign_rows[item_key].clone()).unwrap().replace("minecraft:block/qa_empty","minecraft:block/stone");foreign_rows.insert(item_key.into(),art.into_bytes());std::fs::write(&foreign,archive(&foreign_rows)).unwrap();
    let checked=run(&exe,&root,&foreign,true,"L","--techcraft-launch-root-check");assert!(checked.status.success(),"base shelf must still start: {:?}",checked);
    assert!(String::from_utf8_lossy(&checked.stdout).contains("SHELF_CRAFT_LOCAL_POLICY enabled=0"));
    let no_tags=package.join("SYNTHETIC-NO-TAGS.jar");let mut missing_tags=rows.clone();
    missing_tags.remove("data/minecraft/tags/item/wooden_slabs.json");std::fs::write(&no_tags,archive(&missing_tags)).unwrap();
    let checked=run(&exe,&root,&no_tags,true,"L","--techcraft-launch-root-check");assert!(checked.status.success(),"base shelf must still start: {:?}",checked);
    assert!(String::from_utf8_lossy(&checked.stdout).contains("SHELF_CRAFT_LOCAL_POLICY enabled=0"));
    let bad=package.join("SYNTHETIC-INCOMPLETE.jar");let mut incomplete=rows;incomplete.remove("assets/minecraft/textures/block/qa_full.png");std::fs::write(&bad,archive(&incomplete)).unwrap();
    let arg="--techcraft-qa-shelf-probe";
    let jar1211=package.join("SYNTHETIC-1.21.1-TEST-ONLY.jar");
    let mut old_rows=fixture("1.21.1");
    old_rows.remove("assets/minecraft/items/chiseled_bookshelf.json");
    old_rows.insert("data/minecraft/recipe/chiseled_bookshelf.json".into(),br#"{"type":"minecraft:crafting_shaped","category":"redstone","pattern":["PPP","SSS","PPP"],"key":{"P":{"tag":"minecraft:planks"},"S":{"tag":"minecraft:wooden_slabs"}},"result":{"id":"minecraft:chiseled_bookshelf","count":1}}"#.to_vec());
    std::fs::write(&jar1211,archive(&old_rows)).unwrap();
    let checked=run(&exe,&root,&jar1211,true,"L","--techcraft-launch-root-check");
    assert!(checked.status.success(),"1.21.1 check failed: {:?}",checked);
    assert!(String::from_utf8_lossy(&checked.stdout).contains("SHELF_RUNTIME_ROOT_OK"));
    assert!(String::from_utf8_lossy(&checked.stdout).contains("SHELF_CRAFT_LOCAL_POLICY enabled=1"));
    assert!(String::from_utf8_lossy(&checked.stdout).contains("TECHCRAFT_LAUNCH_ROOT_OK mode=L"));
    assert_eq!(std::fs::read(&path).unwrap(),before);
    let refusal=run(&exe,&root,&bad,true,"L",arg);assert!(!refusal.status.success());assert!(String::from_utf8_lossy(&refusal.stderr).contains("SHELF_RUNTIME_REFUSED"),"{:?}",refusal);
    assert_eq!(std::fs::read(&path).unwrap(),before);
    let refusal=run(&exe,&root,&jar,false,"L",arg);assert!(!refusal.status.success());assert!(String::from_utf8_lossy(&refusal.stderr).contains("TECHCRAFT_LAUNCH_ROOT_REFUSED"),"{:?}",refusal);
    write_manifest(false);let refusal=run(&exe,&root,&jar,true,"L",arg);assert!(!refusal.status.success());assert!(String::from_utf8_lossy(&refusal.stderr).contains("TECHCRAFT_LAUNCH_ROOT_REFUSED"),"{:?}",refusal);
    write_manifest(true);
    let mut standalone=Command::new(&exe);standalone.current_dir(&package).arg("--techcraft-launch-root-check");
    for (k,_) in std::env::vars_os(){if k.to_string_lossy().starts_with("TECHCRAFT_"){standalone.env_remove(k);}}
    assert!(!standalone.output().unwrap().status.success());
    for mode in ["N","T","C","M-B","K","R"]{let refusal=run(&exe,&root,&jar,true,mode,arg);assert!(!refusal.status.success());}
    assert_eq!(std::fs::read(&path).unwrap(),before);
    let ok=run(&exe,&root,&jar,true,"L",arg);
    let stdout=String::from_utf8_lossy(&ok.stdout);let stderr=String::from_utf8_lossy(&ok.stderr);
    assert!(ok.status.success(),"process failed: {stdout}\n{stderr}");assert!(stdout.contains("SHELF_RUNTIME_PROCESS_OK"),"{stdout}");assert!(stdout.contains("SHELF_CRAFT_NATIVE_APP_OK"),"{stdout}");assert!(stdout.contains("SHELF_EXACT_LOCAL_ITEM_RENDER_OK"),"{stdout}");assert!(stdout.contains("SHELF_LOOSE_ITEM_NATIVE_OK"),"{stdout}");assert!(stdout.contains("SHELF_LOCAL_RECIPE_DISCOVERY_OK"),"{stdout}");
    assert_ne!(std::fs::read(&path).unwrap(),before);
    #[cfg(feature="qa-chiseled-bookshelf-multi-lifecycle")]
    {
        let legacy=std::fs::read(&path).unwrap();let arg="--techcraft-qa-shelf-multi-lifecycle-probe";
        let refused=run(&exe,&root,&jar,true,"L",arg);assert!(!refused.status.success());assert!(String::from_utf8_lossy(&refused.stderr).contains("SHELF_MULTI_LIFECYCLE_REFUSED"));
        assert!(!root.join("qa-shelf-multi-life.csq2").exists());assert_eq!(std::fs::read(&path).unwrap(),legacy);
        std::fs::write(root.join("qa-shelf-multi-life-proof.txt"),b"TECHCRAFT SHELF MULTI LIFECYCLE DISPOSABLE 1\n").unwrap();
        let refused=run(&exe,&root,&no_item,true,"L",arg);assert!(!refused.status.success());assert!(String::from_utf8_lossy(&refused.stderr).contains("SHELF_MULTI_LIFECYCLE_REFUSED"));
        assert!(!root.join("qa-shelf-multi-life.csq2").exists());assert_eq!(std::fs::read(&path).unwrap(),legacy);
        let result=run(&exe,&root,&jar,true,"L",arg);let out=String::from_utf8_lossy(&result.stdout);let err=String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(),"multi lifecycle process failed: {out}\n{err}");assert!(out.contains("SHELF_MULTI_LIFECYCLE_NATIVE_OK"));
        assert!(root.join("qa-shelf-multi-life.csq2").is_file());assert_eq!(std::fs::read(&path).unwrap(),legacy);
        let multi_before=std::fs::read(root.join("qa-shelf-multi-life.csq2")).unwrap();
        let replay=run(&exe,&root,&jar,true,"L",arg);assert!(!replay.status.success());assert_eq!(std::fs::read(&path).unwrap(),legacy);assert_eq!(std::fs::read(root.join("qa-shelf-multi-life.csq2")).unwrap(),multi_before);
        println!("{out}SHELF_MULTI_LIFECYCLE_PROCESS_SCOPE_OK missing_marker_refused=1 missing_item_art_refused=1 replay_refused=1 csq1_unchanged=1");
    }
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")]
    {
        let legacy=std::fs::read(&path).unwrap();let package2=package.join("separate-multi-app-package");std::fs::create_dir(&package2).unwrap();
        let exe2=package2.join("TechCraft-shelf.exe");std::fs::copy(&exe,&exe2).unwrap();std::fs::copy(&manifest,package2.join("previa-manifesto.json")).unwrap();
        let room=package2.join("qa-estante-entalhada");std::fs::create_dir_all(room.join("mundos")).unwrap();std::fs::write(room.join("atualizador.txt"),b"off").unwrap();
        std::fs::copy(root.join("techcraft-geral-root.txt"),room.join("techcraft-geral-root.txt")).unwrap();
        let multi_path=jogo_voxel::chiseled_bookshelf_runtime::stage_multi_scene(&room).unwrap();let initial=std::fs::read(&multi_path).unwrap();
        let arg="--techcraft-qa-shelf-multi-app-probe";let refusal=run(&exe2,&room,&jar,true,"L",arg);assert!(!refusal.status.success());assert_eq!(std::fs::read(&multi_path).unwrap(),initial);
        let partial=room.join("mundos/qa-estante/qa-shelf-multi-app-world.txt");std::fs::remove_file(&partial).unwrap();
        let refusal=run(&exe2,&room,&jar,true,"L","--techcraft-launch-root-check");assert!(!refusal.status.success());assert!(String::from_utf8_lossy(&refusal.stderr).contains("SHELF_RUNTIME_REFUSED"));
        std::fs::write(&partial,b"TECHCRAFT SHELF MULTI APP ROOM 1\n").unwrap();
        std::fs::write(room.join("qa-shelf-multi-app-proof.txt"),b"TECHCRAFT SHELF MULTI APP DISPOSABLE PROOF 1\n").unwrap();
        let result=run(&exe2,&room,&jar,true,"L",arg);let out=String::from_utf8_lossy(&result.stdout);let err=String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(),"multi App proof failed: {out}\n{err}");assert!(out.contains("SHELF_MULTI_ACTUAL_APP_OK"));assert!(out.contains("SHELF_MULTI_ACTUAL_PLACEMENT_OK"));
        #[cfg(feature="qa-chiseled-bookshelf-multi-mining")]
        assert!(out.contains("SHELF_MULTI_ACTUAL_MINING_OK"));assert_ne!(std::fs::read(&multi_path).unwrap(),initial);assert_eq!(std::fs::read(&path).unwrap(),legacy);
        let after=std::fs::read(&multi_path).unwrap();let refused=run(&exe2,&room,&jar,true,"L",arg);assert!(!refused.status.success());assert!(String::from_utf8_lossy(&refused.stderr).contains("SHELF_MULTI_APP_REFUSED fresh multi shelf fixture required"),"{:?}",refused);assert_eq!(std::fs::read(&multi_path).unwrap(),after);
        println!("{out}SHELF_MULTI_APP_SCOPE_OK separate_package=1 missing_proof_refused=1 partial_marker_refused=1 source_csq1_exact=1 replay_refused=1");
    }
    println!("{stdout}");
    println!("SHELF_SYNTHETIC_PROCESS_INTEGRATION_OK real_exe=1 local_file=1 synthetic_1_21_1_check=1 synthetic_1_21_8=1 refused_missing_asset=1 absent_flag=1 absent_manifest=1 other_modes_refused=6 standalone_refused=1 untouched_before=1 actual_java_assets=0");
}
