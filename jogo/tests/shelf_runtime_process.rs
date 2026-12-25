#![cfg(all(feature="qa-chiseled-bookshelf-runtime",feature="qa-camaras",feature="qa-cidade-ancestral"))]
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
    f.insert("data/minecraft/recipe/chiseled_bookshelf.json".into(),br##"{"type":"minecraft:crafting_shaped","pattern":["PPP","SSS","PPP"],"key":{"P":"#minecraft:planks","S":"#minecraft:wooden_slabs"},"result":{"id":"minecraft:chiseled_bookshelf","count":1}}"##.to_vec());
    let mut parts=vec![];
    for (facing,angle) in [("north",0),("east",90),("south",180),("west",270)]{for slot in 0..6{for occupied in [false,true]{
        let name=format!("qa_{slot}_{}",occupied as u8);parts.push(format!(r#"{{"when":{{"facing":"{facing}","slot_{slot}_occupied":"{occupied}"}},"apply":{{"model":"minecraft:block/{name}","y":{angle}}}}}"#));
        let x=slot%3*5;let y=slot/3*8;let tex=if occupied{"qa_full"}else{"qa_empty"};
        f.insert(format!("assets/minecraft/models/block/{name}.json"),format!(r##"{{"textures":{{"face":"minecraft:block/{tex}"}},"elements":[{{"from":[{x},{y},0],"to":[{}, {},1],"faces":{{"north":{{"texture":"#face"}}}}}}]}}"##,x+5,y+8).into_bytes());
    }}}
    f.insert("assets/minecraft/blockstates/chiseled_bookshelf.json".into(),format!(r#"{{"multipart":[{}]}}"#,parts.join(",")).into_bytes());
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
        .env("TECHCRAFT_UPDATE_URL","off").env("TECHCRAFT_JAVA_REF",jar)
        .env("TECHCRAFT_QA_END_NATIVO_ROOT",root).env("TECHCRAFT_QA_PHANTOM_ROOT",root)
        .env("TECHCRAFT_QA_PHANTOM_TIMING","1").env("TECHCRAFT_QA_PHANTOM_NATURAL","1").env("TECHCRAFT_QA_ICONES","1");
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
    let root=package.join("qa-end-nativo");std::fs::create_dir_all(root.join("mundos")).unwrap();
    std::fs::write(root.join("atualizador.txt"),b"off").unwrap();
    let manifest=package.join("previa-manifesto.json");
    let write_manifest=|enabled:bool|std::fs::write(&manifest,format!(r#"{{"tipo":"previa-geral-39","fonte":"{source}","sha256":"{hash}"{}}}"#,if enabled{",\"qa_shelf_room\":true"}else{""})).unwrap();
    write_manifest(true);
    std::fs::write(root.join("techcraft-geral-root.txt"),format!("TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-39\nsource={source}\nexe_sha256={hash}\nrelative=qa-end-nativo")).unwrap();
    for slug in ["qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural"]{
        let dir=root.join("mundos").join(slug);std::fs::create_dir_all(&dir).unwrap();std::fs::write(dir.join("meta.cfg"),b"fixture").unwrap();std::fs::write(dir.join("mundo.dvxl"),b"fixture").unwrap();
    }
    std::fs::write(root.join("qa-astra-root.txt"),b"TECHCRAFT QA ASTRA ROOT 1\n").unwrap();std::fs::write(root.join("qa-end-procedural.txt"),b"TECHCRAFT QA END PROCEDURAL 1\n").unwrap();
    let path=jogo_voxel::chiseled_bookshelf_runtime::stage_scene(&root).unwrap();
    std::fs::write(root.join("qa-shelf-process-proof.txt"),b"TECHCRAFT SHELF DISPOSABLE PROCESS PROOF 1\n").unwrap();
    let before=std::fs::read(&path).unwrap();
    let jar=package.join("SYNTHETIC-1.21.8-TEST-ONLY.jar");let rows=fixture("1.21.8");std::fs::write(&jar,archive(&rows)).unwrap();
    let bad=package.join("SYNTHETIC-INCOMPLETE.jar");let mut incomplete=rows;incomplete.remove("assets/minecraft/textures/block/qa_full.png");std::fs::write(&bad,archive(&incomplete)).unwrap();
    let arg="--techcraft-qa-shelf-probe";
    let jar1211=package.join("SYNTHETIC-1.21.1-TEST-ONLY.jar");
    let mut old_rows=fixture("1.21.1");
    old_rows.insert("data/minecraft/recipe/chiseled_bookshelf.json".into(),br#"{"type":"minecraft:crafting_shaped","pattern":["PPP","SSS","PPP"],"key":{"P":{"tag":"minecraft:planks"},"S":{"tag":"minecraft:wooden_slabs"}},"result":{"id":"minecraft:chiseled_bookshelf","count":1}}"#.to_vec());
    std::fs::write(&jar1211,archive(&old_rows)).unwrap();
    let checked=run(&exe,&root,&jar1211,true,"T","--techcraft-launch-root-check");
    assert!(checked.status.success(),"1.21.1 check failed: {:?}",checked);
    assert!(String::from_utf8_lossy(&checked.stdout).contains("SHELF_RUNTIME_ROOT_OK"));
    assert_eq!(std::fs::read(&path).unwrap(),before);
    let refusal=run(&exe,&root,&bad,true,"T",arg);assert!(!refusal.status.success());assert!(String::from_utf8_lossy(&refusal.stderr).contains("SHELF_RUNTIME_REFUSED"),"{:?}",refusal);
    assert_eq!(std::fs::read(&path).unwrap(),before);
    let refusal=run(&exe,&root,&jar,false,"T",arg);assert!(!refusal.status.success());assert!(String::from_utf8_lossy(&refusal.stderr).contains("SHELF_PROCESS_REFUSED"),"{:?}",refusal);
    write_manifest(false);let refusal=run(&exe,&root,&jar,true,"T",arg);assert!(!refusal.status.success());assert!(String::from_utf8_lossy(&refusal.stderr).contains("TECHCRAFT_LAUNCH_ROOT_REFUSED"),"{:?}",refusal);
    write_manifest(true);
    let refusal=run(&exe,&root,&jar,true,"N",arg);assert!(!refusal.status.success());
    assert_eq!(std::fs::read(&path).unwrap(),before);
    let ok=run(&exe,&root,&jar,true,"T",arg);
    let stdout=String::from_utf8_lossy(&ok.stdout);let stderr=String::from_utf8_lossy(&ok.stderr);
    assert!(ok.status.success(),"process failed: {stdout}\n{stderr}");assert!(stdout.contains("SHELF_RUNTIME_PROCESS_OK"),"{stdout}");
    assert_ne!(std::fs::read(&path).unwrap(),before);
    println!("{stdout}");
    println!("SHELF_SYNTHETIC_PROCESS_INTEGRATION_OK real_exe=1 local_file=1 synthetic_1_21_1_check=1 synthetic_1_21_8=1 refused_missing_asset=1 absent_flag=1 absent_manifest=1 normal_mode_refused=1 untouched_before=1 actual_java_assets=0");
}
