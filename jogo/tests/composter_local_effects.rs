//! Original technical decoder fixture, no protected audio or music.
#![cfg(feature="qa-composter-feedback")]
use jogo_voxel::{audio::{AudioEngine,Sound},soundpack::{load_from_path,candidate_stems}};
use std::path::{Path,PathBuf};
const RATE:u32=44_100;
fn fixture()->Vec<u8>{
    let raw=include_str!("sons_externos.rs").split_once("const FIXTURE_OGG: &[u8] = &[").unwrap().1.split_once("];").unwrap().0;
    let bytes:Vec<_>=raw.split(',').filter_map(|p|{let p=p.trim();if p.is_empty(){None}else{Some(p.parse::<u8>().unwrap())}}).collect();
    assert_eq!(bytes.len(),2858);assert_eq!(jogo_voxel::texpack::crc32(&bytes),0x015afe38);bytes
}
fn write(root:&Path,rel:&str,bytes:&[u8]){let p=root.join(rel);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,bytes).unwrap();}
#[test]
fn composter_exact_local_event_decoder_silence(){
    let root=std::env::temp_dir().join(format!("tc-composter-sfx-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let pack=root.join("pack");let tone=fixture();
    let pairs=[(Sound::ComposterFill,"fill"),(Sound::ComposterFillSuccess,"fill_success"),(Sound::ComposterReady,"ready"),(Sound::ComposterEmpty,"empty")];
    let mut events=Vec::new();
    for (s,name) in pairs{assert!(candidate_stems(s).is_empty());assert!(jogo_voxel::audio::synth(s,RATE,1).is_empty());write(&pack,&format!("assets/minecraft/sounds/qa/composter/{name}.ogg"),&tone);events.push(format!(r#""block.composter.{name}":{{"sounds":["qa/composter/{name}"]}}"#));}
    write(&pack,"assets/minecraft/sounds.json",format!("{{{}}}",events.join(",")).as_bytes());
    let mut p=load_from_path(&pack,RATE).unwrap();for (s,n) in pairs{assert_eq!(p.chosen_file(s,0),Some(format!("sounds/qa/composter/{n}.ogg")));assert!(!p.samples_for(s,0).unwrap().0.is_empty());}
    let mut mixer=AudioEngine::without_output_for_qa(root.join("volume.txt"));for (s,_) in pairs{mixer.play(s,1.);}assert_eq!(mixer.active_voices(),0);
    mixer.attach_sound_pack(p);for (s,_) in pairs{mixer.play(s,1.);}assert_eq!(mixer.active_voices(),4);
    let missing=root.join("missing");write(&missing,"assets/minecraft/sounds/qa/bad.ogg",b"bad resource");write(&missing,"assets/minecraft/sounds/qa/unrelated.ogg",&tone);write(&missing,"assets/minecraft/sounds.json",br#"{"block.composter.ready":{"sounds":["qa/bad"]}}"#);
    let mut p=load_from_path(&missing,RATE).unwrap();for (s,_) in pairs{assert!(p.samples_for(s,0).is_none());}
    let mut mixer=AudioEngine::without_output_for_qa(root.join("missing-volume.txt"));mixer.attach_sound_pack(p);for (s,_) in pairs{mixer.play(s,1.);}assert_eq!(mixer.active_voices(),0);
    println!("COMPOSTER_LOCAL_AUDIO_OK events=4 decoded=4 mixer_voices=4 no_pack_silent=4 missing_corrupt_refused=4 synthetic_only=1");
}
