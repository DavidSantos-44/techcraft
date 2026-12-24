//! Testes da rodada visual céu/luz: shaders WGSL (incluindo o céu novo)
//! validam no naga sem GPU, presets em faixa natural (sem neon, sombra
//! visível, vento por preset) e cores do ciclo dia/noite saudáveis.

use jogo_voxel::perf::GraphicsPreset;
use jogo_voxel::shaders::{HUD_SHADER, world_shader, SHADOW_SHADER, SKY_SHADER};
use jogo_voxel::sky::DayCycle;

fn valida_wgsl(nome: &str, source: &str) {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("shader {nome} não parseou: {e}"));
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .unwrap_or_else(|e| panic!("shader {nome} inválido: {e:?}"));
}

#[test]
fn todos_os_shaders_validam_no_naga() {
    valida_wgsl("mundo", world_shader());
    valida_wgsl("sombra", SHADOW_SHADER);
    valida_wgsl("hud", HUD_SHADER);
    valida_wgsl("menu atlas", jogo_voxel::shaders::MENU_ATLAS_SHADER);
    valida_wgsl("ceu", SKY_SHADER);
}

#[test]
fn uniforms_consistentes_e_anim_params_presente() {
    // Os três shaders do mundo compartilham o Uniforms (com o campo
    // novo anim_params no fim); o céu tem o SkyUniforms próprio.
    for (nome, source) in [("mundo", world_shader()), ("sombra", SHADOW_SHADER), ("hud", HUD_SHADER)] {
        assert!(source.contains("anim_params: vec4<f32>"), "{nome} sem anim_params");
        assert!(source.contains("shadow_params: vec4<f32>"), "{nome} sem shadow_params");
    }
    assert!(SKY_SHADER.contains("struct SkyUniforms"));
    assert!(SKY_SHADER.contains("fn vs_sky"));
    assert!(SKY_SHADER.contains("fn fs_sky"));
    // Vento no mundo E na sombra (a sombra da copa acompanha a copa).
    assert!(world_shader().contains("apply_wind"));
    assert!(SHADOW_SHADER.contains("apply_wind"));
}

#[test]
fn presets_saturacao_natural_e_sombra_visivel() {
    let leve = GraphicsPreset::Leve.settings();
    let bonito = GraphicsPreset::Bonito.settings();
    let ultra = GraphicsPreset::Ultra.settings();
    // Faixa natural: nada de 1.18/1.25 que deixava a grama neon.
    for (nome, s) in [("leve", leve), ("bonito", bonito), ("ultra", ultra)] {
        assert!(
            (1.0..=1.10).contains(&s.saturation),
            "{nome} saturação fora da faixa natural: {}",
            s.saturation
        );
    }
    assert_eq!(leve.saturation, 1.0);
    assert!(bonito.saturation > leve.saturation && ultra.saturation > bonito.saturation);
    // Sombra do Bonito forte o bastante para aparecer sob árvore.
    assert!(bonito.shadow_strength >= 0.8, "bonito {}", bonito.shadow_strength);
    assert!(ultra.shadow_strength >= bonito.shadow_strength);
    assert_eq!(leve.shadow_strength, 0.0);
}

#[test]
fn presets_vento_particulas_e_nuvens() {
    let leve = GraphicsPreset::Leve.settings();
    let bonito = GraphicsPreset::Bonito.settings();
    let ultra = GraphicsPreset::Ultra.settings();
    // Vento desligado no Leve, ligado no Bonito/Ultra.
    assert_eq!(leve.wind_sway, 0.0);
    assert!(bonito.wind_sway > 0.5, "bonito vento {}", bonito.wind_sway);
    assert!(ultra.wind_sway >= bonito.wind_sway);
    // Tetos de partículas crescentes e sãos para a GTX 1650.
    assert!(leve.particle_cap < bonito.particle_cap);
    assert!(bonito.particle_cap < ultra.particle_cap);
    assert!(ultra.particle_cap <= 2000);
    // Nuvens: Leve sem custo de fbm, Bonito/Ultra com cobertura parcial.
    assert_eq!(leve.cloud_amount, 0.0);
    assert!((0.3..0.9).contains(&bonito.cloud_amount));
    assert!(ultra.cloud_amount >= bonito.cloud_amount && ultra.cloud_amount <= 1.0);
}

/// Aproxima a cor como aparece na tela (linear -> sRGB) para medir
/// "neon" do jeito que o olho vê, não no espaço linear do shader.
fn para_tela(c: [f32; 3]) -> [f32; 3] {
    c.map(|v| v.max(0.0).powf(1.0 / 2.2))
}

fn espalhamento(c: [f32; 3]) -> f32 {
    let max = c.iter().cloned().fold(f32::MIN, f32::max);
    let min = c.iter().cloned().fold(f32::MAX, f32::min);
    if max > 0.0 { (max - min) / max } else { 0.0 }
}

#[test]
fn ceu_do_meio_dia_natural_sem_neon() {
    let meio_dia = DayCycle { time_of_day: 0.25, ..DayCycle::default() };
    let horizonte = para_tela(meio_dia.horizon_color());
    let zenite = para_tela(meio_dia.zenith_color());
    // Horizonte claro e pouco saturado (é a cor da névoa).
    assert!(horizonte.iter().all(|&v| (0.55..0.98).contains(&v)), "horizonte {horizonte:?}");
    assert!(espalhamento(horizonte) < 0.35, "horizonte saturado {horizonte:?}");
    // Zênite azul de verdade, mas sem canal estourado/neon.
    assert!(zenite[2] > zenite[1] && zenite[1] > zenite[0], "zênite não é azul {zenite:?}");
    assert!(zenite.iter().all(|&v| v < 0.95), "zênite estourado {zenite:?}");
    assert!(espalhamento(zenite) < 0.60, "zênite neon {zenite:?}");
    // Gradiente de verdade: horizonte mais claro que o zênite.
    assert!(horizonte[0] > zenite[0] + 0.15);
    // sky_color antigo continua sendo a cor da névoa/horizonte.
    assert_eq!(meio_dia.sky_color(), meio_dia.horizon_color());
    assert_eq!(meio_dia.fog_color(), meio_dia.horizon_color());
    // Luz do meio-dia quase neutra (a textura manda na cor).
    let luz = meio_dia.light_color();
    assert!(luz.iter().all(|&v| (0.9..=1.08).contains(&v)), "luz {luz:?}");
}

#[test]
fn ciclo_dia_noite_coerente() {
    let amanhecer = DayCycle { time_of_day: 0.0, ..DayCycle::default() };
    let meio_dia = DayCycle { time_of_day: 0.25, ..DayCycle::default() };
    let noite = DayCycle { time_of_day: 0.75, ..DayCycle::default() };

    // Noite bem mais escura que o dia, no horizonte e no zênite.
    assert!(noite.horizon_color()[2] < meio_dia.horizon_color()[2] * 0.3);
    assert!(noite.zenith_color()[2] < meio_dia.zenith_color()[2] * 0.3);
    // Estrelas/lua só à noite.
    assert_eq!(meio_dia.star_amount(), 0.0);
    assert!(noite.star_amount() > 0.9, "estrelas {}", noite.star_amount());
    assert!(meio_dia.day_factor() > 0.9 && noite.day_factor() < 0.1);
    // Sol quente no horizonte, quase branco ao meio-dia.
    let sol_cedo = amanhecer.sun_color();
    let sol_meio = meio_dia.sun_color();
    assert!(sol_cedo[0] - sol_cedo[2] > sol_meio[0] - sol_meio[2] + 0.3);
    // Nuvem: clara de dia, escura à noite; opacidade sobe com o clima.
    assert!(meio_dia.cloud_color()[0] > 0.6);
    assert!(noite.cloud_color()[0] < 0.15);
    assert!(meio_dia.cloud_alpha(1.0) > meio_dia.cloud_alpha(0.0));
    assert!((0.0..=1.0).contains(&meio_dia.cloud_alpha(0.5)));
    // Nenhuma cor do ciclo sai da faixa sã em hora nenhuma.
    for i in 0..48 {
        let ciclo = DayCycle { time_of_day: i as f32 / 48.0, ..DayCycle::default() };
        for cor in [ciclo.horizon_color(), ciclo.zenith_color(), ciclo.cloud_color()] {
            assert!(cor.iter().all(|&v| (0.0..=1.0).contains(&v)), "hora {i} cor {cor:?}");
        }
    }
}
