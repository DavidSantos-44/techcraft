//! Áudio procedural: síntese pura, mixer e configuração, sem
//! dispositivo de áudio (a VM não tem caixa de som).

use jogo_voxel::audio::{
    material_for_block, spatialize, synth, synth_music_loop, synth_rain_loop,
    AudioConfig, Material, Mixer, Sound, MAX_VOICES,
};
use jogo_voxel::block::{CHEST, GLASS, GRASS, PLANKS, STONE, WOOL};
use jogo_voxel::math::Vec3;

const RATE: u32 = 44_100;

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

#[test]
fn sintese_duracao_amplitude_e_envelope() {
    let sounds = [
        Sound::BlockBreak(Material::Stone),
        Sound::BlockBreak(Material::Glass),
        Sound::BlockPlace(Material::Wood),
        Sound::BlockHit(Material::Earth),
        Sound::Step(Material::Sand),
        Sound::Eat,
        Sound::Hurt,
        Sound::Xp,
        Sound::LevelUp,
        Sound::UiClick,
        Sound::Door,
        Sound::Chest,
        Sound::MachineHum,
        Sound::Thunder,
        Sound::AmbientDay,
        Sound::AmbientNight,
        Sound::MobPassive,
        Sound::MobHostile,
        Sound::Portal,
        Sound::Boss,
        Sound::Explosion,
    ];
    for sound in sounds {
        let samples = synth(sound, RATE, 42);
        assert!(!samples.is_empty(), "{sound:?} vazio");
        assert!(
            samples.len() <= RATE as usize * 3,
            "{sound:?} longo demais: {} amostras",
            samples.len()
        );
        // Sem clipping na síntese e com energia de verdade (não é silêncio).
        assert!(peak(&samples) <= 0.92 + f32::EPSILON, "{sound:?} clipou");
        assert!(rms(&samples) > 0.01, "{sound:?} quase mudo");
        assert!(samples.iter().all(|s| s.is_finite()), "{sound:?} NaN/inf");
    }
    // Envelope: o clique de UI morre rápido (fim bem mais baixo que o pico).
    let click = synth(Sound::UiClick, RATE, 7);
    let tail = &click[click.len() * 3 / 4..];
    assert!(peak(tail) < peak(&click) * 0.35);
    // Trovão é o som longo da lista.
    assert!(synth(Sound::Thunder, RATE, 1).len() > RATE as usize * 2);
}

#[test]
fn variacao_nao_repete_identico_mas_seed_repete() {
    let a = synth(Sound::BlockBreak(Material::Wood), RATE, 100);
    let b = synth(Sound::BlockBreak(Material::Wood), RATE, 101);
    let a2 = synth(Sound::BlockBreak(Material::Wood), RATE, 100);
    assert!(a == a2, "mesmo seed tem que repetir igual (teste)");
    let diff = a.iter().zip(&b).filter(|(x, y)| x != y).count();
    assert!(diff > a.len() / 2, "seeds diferentes soaram identicos");
}

#[test]
fn material_por_bloco() {
    assert_eq!(material_for_block(GRASS), Material::Earth);
    assert_eq!(material_for_block(PLANKS), Material::Wood);
    assert_eq!(material_for_block(CHEST), Material::Wood);
    assert_eq!(material_for_block(STONE), Material::Stone);
    assert_eq!(material_for_block(GLASS), Material::Glass);
    assert_eq!(material_for_block(WOOL), Material::Fabric);
}

#[test]
fn chuva_e_musica_em_loop_sem_clique_nas_pontas() {
    let rain = synth_rain_loop(RATE, 5);
    assert_eq!(rain.len(), RATE as usize * 2);
    assert!(peak(&rain) <= 0.80 + f32::EPSILON);
    assert!(rms(&rain) > 0.05, "chuva quase muda");
    // Ponta com ponta: salto pequeno comparado ao pico (sem clique).
    let jump = (rain[0] - rain[rain.len() - 1]).abs();
    assert!(jump < 0.25, "clique no loop da chuva: salto {jump}");

    let music = synth_music_loop(RATE, 9);
    assert_eq!(music.len(), RATE as usize * 16);
    assert!(peak(&music) <= 0.62 + f32::EPSILON);
    assert!(rms(&music) > 0.01, "musica quase muda");
    // Fade nas pontas: começo e fim perto do silêncio.
    assert!(peak(&music[..RATE as usize / 10]) < 0.2);
    assert!(peak(&music[music.len() - RATE as usize / 10..]) < 0.2);
}

#[test]
fn mixer_limite_de_vozes_pan_e_soft_clip() {
    let mut mixer = Mixer::new(RATE);
    let tone = vec![0.9f32; RATE as usize / 10];
    for _ in 0..MAX_VOICES + 10 {
        mixer.play(tone.clone(), 0.9, 0.0);
    }
    assert_eq!(mixer.active_voices(), MAX_VOICES, "teto de vozes");
    let mut out = vec![0.0f32; 2048];
    mixer.render_stereo(&mut out);
    assert!(
        out.iter().all(|s| s.abs() <= 1.0),
        "soft-clip deixou passar de 1.0"
    );

    // Pan: voz toda à direita quase não aparece na esquerda.
    let mut mixer = Mixer::new(RATE);
    mixer.play(vec![0.8f32; 4096], 1.0, 1.0);
    let mut out = vec![0.0f32; 2048];
    mixer.render_stereo(&mut out);
    let left = peak(&out.iter().step_by(2).copied().collect::<Vec<_>>());
    let right = peak(&out.iter().skip(1).step_by(2).copied().collect::<Vec<_>>());
    assert!(right > 0.3 && left < right * 0.05, "pan errado L={left} R={right}");

    // Voz curta expira sozinha ao renderizar além do fim.
    let mut mixer = Mixer::new(RATE);
    mixer.play(vec![0.5f32; 100], 1.0, 0.0);
    let mut out = vec![0.0f32; 4096];
    mixer.render_stereo(&mut out);
    assert_eq!(mixer.active_voices(), 0);
}

#[test]
fn mixer_loop_continuo_suaviza_e_some() {
    let mut mixer = Mixer::new(RATE);
    mixer.set_loop(true, vec![0.5f32; RATE as usize], 0.4);
    assert_eq!(mixer.active_voices(), 1);
    // Renderiza 1 s: a voz de chuva continua viva (loop).
    let mut out = vec![0.0f32; RATE as usize * 2];
    mixer.render_stereo(&mut out);
    assert_eq!(mixer.active_voices(), 1);
    assert!(rms(&out) > 0.01, "chuva em loop nao soou no mixer");
    // Ganho zero: depois de suavizar, a voz é removida.
    mixer.set_loop(true, Vec::new(), 0.0);
    for _ in 0..8 {
        mixer.advance_silent(0.25);
    }
    assert_eq!(mixer.active_voices(), 0);
}

#[test]
fn espacializacao_atenuacao_pan_e_corte() {
    let listener = Vec3::new(0.0, 0.0, 0.0);
    let right = Vec3::new(1.0, 0.0, 0.0);
    let (gain_near, _) = spatialize(listener, right, Vec3::new(0.0, 0.0, -2.0)).unwrap();
    let (gain_far, _) = spatialize(listener, right, Vec3::new(0.0, 0.0, -24.0)).unwrap();
    assert!(gain_near > gain_far && gain_far > 0.0);
    let (_, pan_right) = spatialize(listener, right, Vec3::new(10.0, 0.0, 0.0)).unwrap();
    let (_, pan_left) = spatialize(listener, right, Vec3::new(-10.0, 0.0, 0.0)).unwrap();
    assert!(pan_right > 0.5 && pan_left < -0.5);
    assert!(spatialize(listener, right, Vec3::new(0.0, 0.0, -100.0)).is_none());
}

#[test]
fn configuracao_round_trip_e_lixo_tolerado() {
    let cfg = AudioConfig {
        master_volume: 0.55,
        muted: true,
        sfx_volume: 0.9,
        music_enabled: true,
        music_volume: 0.2,
    };
    let back = AudioConfig::from_text(&cfg.to_text());
    assert!((back.master_volume - 0.55).abs() < 0.001);
    assert!(back.muted && back.music_enabled);
    assert_eq!(back.sfx_gain(), 0.0, "mudo zera efeito");
    assert_eq!(back.music_gain(), 0.0, "mudo zera musica");

    // Lixo, fora de faixa e chave desconhecida não quebram nada.
    let cfg = AudioConfig::from_text(
        "master_volume=7\nmuted=talvez\nfoo=bar\nlinha sem igual\nmusic_volume=-2\n",
    );
    assert_eq!(cfg.master_volume, 1.0);
    assert_eq!(cfg.music_volume, 0.0);
    assert!(!cfg.muted);
    assert!(!cfg.music_enabled, "musica nasce desligada");
    assert_eq!(AudioConfig::from_text(""), AudioConfig::default());
}

#[test]
fn voz_procedural_por_especie() {
    use jogo_voxel::audio::MobVoice;
    for voice in MobVoice::ALL {
        let samples = synth(Sound::MobAmbient(voice), RATE, 42);
        if matches!(voice,MobVoice::Witch|MobVoice::Husk|MobVoice::Stray){assert!(samples.is_empty(),"local-only voice");continue;}
        assert!(!samples.is_empty(), "{voice:?} vazio");
        assert!(rms(&samples) > 0.01, "{voice:?} quase mudo");
        assert!(samples.iter().all(|s| s.is_finite()), "{voice:?} NaN/inf");
    }
    // Espécies diferentes não são o mesmo timbre genérico.
    let sheep = synth(Sound::MobAmbient(MobVoice::Sheep), RATE, 42);
    let zombie = synth(Sound::MobAmbient(MobVoice::Zombie), RATE, 42);
    assert_ne!(sheep.len(), zombie.len());
}
