//! Targeted local effects QA. Independent of the existing music test suite,
//! whose separate binary fixture is absent from this base.
#![cfg(feature="qa-aldeia")]
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use jogo_voxel::audio::{AudioEngine, Sound};
use jogo_voxel::soundpack::load_from_path;
const RATE: u32 = 44_100;

// Parse only the existing, independently generated 0.2s test-tone literal.
// No new audio asset, music fixture, or Mojang content is needed.
fn existing_technical_tone()->Vec<u8>{
    let raw=include_str!("sons_externos.rs")
        .split_once("const FIXTURE_OGG: &[u8] = &[").unwrap().1
        .split_once("];").unwrap().0;
    let bytes:Vec<u8>=raw.split(',').filter_map(|part|{
        let part=part.trim(); if part.is_empty(){None}else{Some(part.parse().unwrap())}
    }).collect();
    assert_eq!(bytes.len(),2858);
    assert_eq!(jogo_voxel::texpack::crc32(&bytes),0x015afe38);
    bytes
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir()
            .join(format!("techcraft-sons-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(feature="qa-aldeia")]
#[test]
fn g42_trader_llama_exact_local_event_only(){
    use jogo_voxel::soundpack::candidate_stems;
    let fixture=existing_technical_tone();
    let dir=TempDir::new("trader-llama-local-effects");
    let pairs=[(Sound::WanderingTraderYes,"yes"),(Sound::LlamaSpit,"spit")];
    for (sound,name) in pairs{
        // Reuse the existing independently-generated test-tone OGG,
        // solely as a decoder fixture. No Mojang audio or music.
        dir.write(&format!("pack/assets/minecraft/sounds/custom/trader-llama/{name}.ogg"),&fixture);
        assert!(candidate_stems(sound).is_empty());
        assert!(jogo_voxel::audio::synth(sound,RATE,1).is_empty());
    }
    dir.write("pack/assets/minecraft/sounds.json",br#"{"entity.wandering_trader.yes":{"sounds":["custom/trader-llama/yes"]},"entity.llama.spit":{"sounds":["custom/trader-llama/spit"]}}"#);
    let mut p=load_from_path(&dir.path().join("pack"),RATE).unwrap();
    for (sound,name) in pairs{
        assert_eq!(p.chosen_file(sound,0),Some(format!("sounds/custom/trader-llama/{name}.ogg")));
        assert!(!p.samples_for(sound,0).unwrap().0.is_empty());
    }
    let mut a=AudioEngine::without_output_for_qa(dir.path().join("volume.txt"));
    for (sound,_) in pairs{a.play(sound,1.);}
    assert_eq!(a.active_voices(),0); // no local pack, no fallback
    a.attach_sound_pack(p);
    for (sound,_) in pairs{a.play(sound,1.);}
    assert_eq!(a.active_voices(),2); // actual decoder and mixer path

    // Unrelated files are not substitutions for either event, and a
    // corrupt referenced resource must fail silently, not synthesize.
    let missing=TempDir::new("trader-llama-missing");
    missing.write("pack/assets/minecraft/sounds/mob/villager/yes1.ogg",&fixture);
    missing.write("pack/assets/minecraft/sounds/custom/bad.ogg",b"invalid ogg");
    missing.write("pack/assets/minecraft/sounds.json",br#"{"entity.llama.spit":{"sounds":["custom/bad"]}}"#);
    let mut p=load_from_path(&missing.path().join("pack"),RATE).unwrap();
    assert!(p.chosen_file(Sound::WanderingTraderYes,0).is_none());
    assert!(p.samples_for(Sound::WanderingTraderYes,0).is_none());
    assert!(p.samples_for(Sound::LlamaSpit,0).is_none());
    let mut b=AudioEngine::without_output_for_qa(missing.path().join("volume.txt"));
    b.attach_sound_pack(p);b.play(Sound::WanderingTraderYes,1.);b.play(Sound::LlamaSpit,1.);
    assert_eq!(b.active_voices(),0);
    println!("G42_TRADER_LLAMA_LOCAL_AUDIO_OK exact_events=2 decoded=2 mixer_voices=2 no_pack_silent=2 missing_refused=1 corrupt_refused=1 generated_fixture_only=1");
}
