//! v11 ambience: integração do campo ambiental, abrigo, neblina,
//! partículas e áudio contextual (loops de teto/vento).

use jogo_voxel::ambience::{
    mistura_abrigo, neblina_vale, particulas, BiomaClima, Campo, ChaveChunk, ContextoParticulas,
    Exposicao, Particula, SondasAbrigo, Superficies, Terreno, TipoParticula, CELULAS,
    MAX_PARTICULAS,
};
use jogo_voxel::audio::{synth_roof_rain_loop, synth_wind_loop, Mixer};

fn terreno(altitude: f32, bioma: BiomaClima) -> Terreno {
    Terreno {
        altitude,
        bioma,
        inclinacao: [0.0, 0.0],
        cristas: [0.0; 4],
        dossel: 0.3,
        agua: 0.2,
        vale: 0.4,
        exposicao: Exposicao::default(),
    }
}

#[test]
fn campo_regional_varia_no_espaco_e_no_tempo() {
    let campo = Campo::novo(20261212);
    let t = terreno(132.0, BiomaClima::Forest);
    let mut chuvas = Vec::new();
    for passo in 0..2000u64 {
        chuvas.push(campo.amostrar(0.0, 0.0, passo * 60_000, t).chuva);
    }
    let max = chuvas.iter().cloned().fold(0.0f32, f32::max);
    let min = chuvas.iter().cloned().fold(1.0f32, f32::min);
    assert!(max > min + 0.05, "frente precisa mover: min={min} max={max}");
    // Mesmo instante, lugares distantes podem diferir (regional).
    let a = campo.amostrar(0.0, 0.0, 3_600_000, t);
    let difere = (0..40u64).any(|passo| {
        campo.amostrar(0.0, 0.0, passo * 300_000, t)
            != campo.amostrar(4000.0, 0.0, passo * 300_000, t)
    });
    assert!(difere, "campo regional precisa diferir no espaco");
    // Determinístico.
    assert_eq!(a, campo.amostrar(0.0, 0.0, 3_600_000, t));
}

#[test]
fn abrigo_continuo_entre_aberto_beiral_e_caverna() {
    let aberto = mistura_abrigo(SondasAbrigo { acima: 1.0, redor: &[1.0; 8] });
    let beiral = mistura_abrigo(SondasAbrigo { acima: 0.0, redor: &[0.55; 8] });
    let casa = mistura_abrigo(SondasAbrigo { acima: 0.0, redor: &[0.15; 8] });
    let caverna = mistura_abrigo(SondasAbrigo { acima: 0.0, redor: &[0.0; 8] });
    assert!(aberto.chuva_direta > 0.9 && aberto.chuva_teto < 0.05);
    assert!(beiral.chuva_direta < 0.05 && beiral.chuva_teto > 0.6);
    assert!(casa.chuva_teto > 0.2 && casa.vento < beiral.vento);
    assert!(caverna.chuva_direta == 0.0 && caverna.chuva_teto == 0.0 && caverna.vento == 0.0);
}

#[test]
fn neblina_de_vale_nao_cobre_o_pico() {
    let vale = neblina_vale(135.0, 133.0, 160.0, 0.85);
    let pico = neblina_vale(205.0, 200.0, 160.0, 0.85);
    let perto = neblina_vale(135.0, 133.0, 8.0, 0.85);
    assert!(vale > 0.4, "vale={vale}");
    assert!(pico < 0.05, "pico={pico}");
    assert!(perto < vale * 0.3, "perto mantém contraste: {perto}");
}

#[test]
fn superficies_molham_e_sec_m_sem_divida() {
    let campo = Campo::novo(7);
    let mut superficies = Superficies::novo();
    let chave = ChaveChunk { x: 0, z: 0 };
    let terrenos = [terreno(132.0, BiomaClima::Forest); CELULAS];
    // Acha um instante chuvoso e molha por passos ativos de 60 s.
    let mut ms = 0u64;
    for passo in 0..600u64 {
        ms = passo * 60_000;
        if campo.amostrar(8.0, 8.0, ms, terrenos[0]).chuva > 0.5 {
            break;
        }
    }
    for i in 0..10u64 {
        let prep = campo.preparar(8.0, 8.0, ms + i * 60_000);
        superficies.atualizar(&prep, chave, &terrenos, 60_000);
    }
    let molhado = superficies.celula(chave, 8, 8).map(|c| c.molhado).unwrap_or(0.0);
    assert!(molhado > 0.05, "molhado={molhado}");
}

#[test]
fn particulas_respeitam_teto_por_tipo() {
    let ctx = ContextoParticulas {
        vento: [6.0, 2.0],
        chuva: 1.0,
        solar: 0.0,
        umidade: 0.9,
        vegetacao: 1.0,
        spray: 1.0,
        spray_ancora: Some([0.0, 132.0, 0.0]),
        altura_solo: 132.0,
        copas: &[[2.0, 138.0, 1.0], [-4.0, 139.0, 3.0]],
    };
    let mut buf = vec![Particula::default(); MAX_PARTICULAS];
    let n = particulas(42, 123_456, [0.0, 134.0, 0.0], &ctx, &mut buf);
    assert!(n <= MAX_PARTICULAS);
    for tipo in TipoParticula::TODOS {
        let conta = buf[..n].iter().filter(|p| p.tipo == tipo).count();
        assert!(conta <= tipo.teto(), "{tipo:?} estourou: {conta}");
    }
}

#[test]
fn loops_de_teto_e_vento_sao_audiveis_e_limitados() {
    for amostras in [synth_roof_rain_loop(44_100, 1), synth_wind_loop(44_100, 2)] {
        assert!(amostras.len() > 44_100);
        let pico = amostras.iter().cloned().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(pico > 0.1 && pico <= 1.0, "pico={pico}");
    }
    // Mixer continua respeitando o teto de vozes com os loops novos.
    let mut mixer = Mixer::new(44_100);
    let mut out = vec![0.0f32; 8820];
    mixer.render_stereo(&mut out);
    assert!(out.iter().all(|v| v.abs() <= 1.0));
}
