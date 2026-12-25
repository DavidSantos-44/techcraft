//! Shaders WGSL do jogo (texto puro no núcleo, sem depender de GPU):
//! assim um teste com naga valida a sintaxe/tipos mesmo nesta VM sem
//! tela — erro de shader não espera o David abrir a janela para aparecer.
//!
//! ## Layout de uniforms (quem desenha precisa acompanhar)
//!
//! `world_shader()`, `SHADOW_SHADER` e `HUD_SHADER` compartilham o mesmo
//! `Uniforms` (um bind group só). **Mudança desta rodada:** entrou o
//! campo `anim_params: vec4<f32>` no fim — o buffer passa de 208 para
//! **240 bytes** com `water_sprite_layers` (still, flow, tick, reserva). O `struct Uniforms` do render precisa ganhar
//! `anim_params: [f32; 4]` como último campo e preencher
//! `[settings.wind_sway, 1.0, 0.0, 0.0]` (vento, exposição, reservado,
//! reservado). Exposição 0/negativa é tratada como 1.0 no shader, então
//! preenchimento esquecido não apaga a tela; vento 0 = desligado.
//! Os demais campos seguem como antes: `camera_pos.w` = início da
//! névoa, `fog_color.w` = fim da névoa (e `fog_color.rgb` deve ser
//! `day.horizon_color()`), `light_color.w` = saturação,
//! `sun_dir.w` = tempo em segundos, `shadow_params` = (ligada, texel,
//! força, bias — o bias base atual de 0.0008 continua bom).
//!
//! O `vs_shadow` agora também lê `@location(4) tile: u32` (mesmo buffer
//! de vértices, mesmo stride) para a sombra das folhas balançar junto;
//! o layout de vértices do pipeline de sombra precisa declarar esse
//! atributo além da posição.
//!
//! ## Céu (`SKY_SHADER`)
//!
//! Triângulo fullscreen sem buffer de vértices (desenhar 3 vértices,
//! entry points `vs_sky`/`fs_sky`), **depois** dos opacos e antes dos
//! translúcidos, com `depth_write = false` e `depth_compare =
//! LessEqual` (o clip sai com z = 1.0: só passa onde não há mundo).
//! Uniforms próprios, bind group 0 binding 0, 128 bytes:
//!
//! ```text
//! struct SkyUniforms {           // preencher com:
//!     cam_right:     [f32; 4],   // xyz = direita da câmera, w = aspecto
//!     cam_up:        [f32; 4],   // xyz = cima da câmera, w = tan(fov_y/2)
//!     cam_forward:   [f32; 4],   // xyz = frente da câmera, w = tempo (s)
//!     sun_dir:       [f32; 4],   // xyz = direção p/ o sol, w = cobertura
//!                                //       de nuvem 0..1 (preset + clima)
//!     horizon_color: [f32; 4],   // rgb = day.horizon_color(),
//!                                // w = visibilidade do sol 0..1
//!     zenith_color:  [f32; 4],   // rgb = day.zenith_color(),
//!                                // w = day.star_amount()
//!     sun_color:     [f32; 4],   // rgb = day.sun_color(), w = exposição
//!     cloud_color:   [f32; 4],   // rgb = day.cloud_color(),
//!                                // w = day.cloud_alpha(overcast)
//! }
//! ```
//!
//! Custo: o céu desenha DEPOIS dos opacos com `depth_compare =
//! LessEqual` e z = 1.0, então o fragmento (gradiente, disco/halo,
//! estrelas e nuvens com fbm de 3 oitavas e hash inteiro) só roda nos
//! pixels de céu visível — antes rodava na tela inteira atrás do
//! mundo e pesou na queda para ~100 FPS do Bonito (2026-12-12).

/// Shader do mundo (vértice com vento, fragmento com sombra PCF,
/// água/lava animadas, névoa do horizonte e tonemap suave).
/// A GPU recebe a mesma numeração do atlas construído no Rust.
pub fn world_shader() -> &'static str {
    use std::{fmt::Write, sync::OnceLock};
    static SOURCE: OnceLock<String> = OnceLock::new();
    SOURCE.get_or_init(|| {
        use crate::texture::{VARIANT_BASE, VARIANT_TILES};
        let mut cases = String::new();
        for (index, tile) in VARIANT_TILES.iter().enumerate() {
            writeln!(cases, "        case {tile}u: {{ return {index}; }}")
                .expect("escrita em String não falha");
        }
        WORLD_TEMPLATE
            .replace("/* VARIANT_CASES */", &cases)
            .replace("/* VARIANT_BASE */", &format!("{VARIANT_BASE}u"))
    })
}

/// Dedicated entity draw only. The existing world shader stays byte-for-byte
/// unchanged. Same gradients and sampler, exactly one texture sample.
#[cfg(feature="qa-wolf-entity-atlas")]
pub fn entity_atlas_shader()->&'static str{
    static SOURCE:std::sync::OnceLock<String>=std::sync::OnceLock::new();
    SOURCE.get_or_init(||world_shader()
        .replace("@group(0) @binding(4) var shadow_sampler: sampler_comparison;",
            "@group(0) @binding(4) var shadow_sampler: sampler_comparison;\n@group(0) @binding(5) var entity_atlas: texture_2d_array<f32>;")
        .replace("grad_y: vec2<f32>) -> vec4<f32> {\n    var gx", "grad_y: vec2<f32>, separate: bool) -> vec4<f32> {\n    var gx")
        .replace("return textureSampleGrad(atlas, atlas_sampler, uv, i32(layer), gx * 0.82, gy * 0.82);",
            "if (separate) { return textureSampleGrad(entity_atlas, atlas_sampler, uv, i32(layer), gx * 0.82, gy * 0.82); }\n    return textureSampleGrad(atlas, atlas_sampler, uv, i32(layer), gx * 0.82, gy * 0.82);")
        .replace("let tex = sample_atlas(sample_uv, layer, grad_x, grad_y);",
            "let separate = (in.tile & 8388608u) != 0u;\n    let sample_layer = select(layer, in.tile >> 24u, separate);\n    let tex = sample_atlas(sample_uv, sample_layer, grad_x, grad_y, separate);"))
}

const WORLD_TEMPLATE: &str = r#"
struct Uniforms {
    mvp: mat4x4<f32>,
    light_mvp: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
    light_color: vec4<f32>,
    sun_dir: vec4<f32>,
    shadow_params: vec4<f32>,
    // x = amplitude do vento (preset x campo), y = exposicao (1.0 =
    // neutro), z = forca da neblina de vale (v11), w = cota da
    // neblina (altura do fundo do vale).
    anim_params: vec4<f32>,
    water_sprite_layers: vec4<u32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

@group(0) @binding(1) var atlas: texture_2d_array<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;
@group(0) @binding(3) var shadow_map: texture_depth_2d;
@group(0) @binding(4) var shadow_sampler: sampler_comparison;

// Vento: amplitude por tile (0 = parado). Folhas balancam pouco e por
// inteiro; plantas/culturas balancam mais no topo (peso por
// fract(position.y) -- a caixa da planta tem 0.85-0.9 de altura, entao
// a base fica ancorada e o topo se move). Tiles: folhas
// 7/74/156/158/160, trigo 31-34, muda 35, fungo 75, arbusto seco 153,
// grama alta 170, flor 171, verruga 172-175, cenoura 176-179,
// caule de melancia 180-183.
fn wind_amplitude(tile: u32) -> f32 {
    switch tile {
        case 7u, 74u, 156u, 158u, 160u: { return 0.032; }
        case 31u, 32u, 33u, 34u, 35u, 65u, 75u, 153u, 170u, 171u,
             172u, 173u, 174u, 175u, 176u, 177u, 178u, 179u,
             180u, 181u, 182u, 183u: { return 0.085; }
        default: { return 0.0; }
    }
}

fn apply_wind(position: vec3<f32>, tile: u32, uv_y: f32) -> vec3<f32> {
    let base = wind_amplitude(tile);
    let amp = base * u.anim_params.x;
    if (amp <= 0.0) {
        return position;
    }
    // Planta: base ancorada, topo livre. Folha (cubo cheio, fract = 0
    // em todos os vertices): peso constante, a copa inteira respira.
    var weight = 0.65;
    if (base > 0.04) {
        var h = clamp(fract(position.y) / 0.9, 0.0, 1.0);
        // Planta do modelo real (cross) tem o topo exatamente em y
        // inteiro (fract = 0, igual a base): o UV diz que e o topo
        // (uv.y = 0), entao o peso e cheio em vez de zero.
        if (fract(position.y) < 0.001 && uv_y < 0.001) {
            h = 1.0;
        }
        weight = h * h;
    }
    let t = u.sun_dir.w;
    // Fase por posicao de mundo: vizinhos quase juntos, sem rasgar a
    // copa; rajada lenta modula a amplitude para nao virar metronomo.
    let phase = t * 1.7 + position.x * 0.35 + position.z * 0.55 + position.y * 0.20;
    let gust = 0.75 + 0.25 * sin(t * 0.23 + position.x * 0.021 + position.z * 0.033);
    let a = amp * weight * gust;
    return position + vec3<f32>(
        sin(phase) * a,
        sin(phase * 0.71) * a * 0.22,
        cos(phase * 0.83) * a * 0.70,
    );
}

// Exposicao + ombro suave: meios-tons quase intactos, brilho perto de
// 1.0 comprimido. Tira o neon sem lavar a imagem. Mundo e ceu usam a
// MESMA curva para a nevoa casar com o horizonte.
fn tonemap(color: vec3<f32>, exposure: f32) -> vec3<f32> {
    let c = max(color, vec3<f32>(0.0)) * exposure;
    return c / (vec3<f32>(1.0) + c * 0.22);
}

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) tile: u32,
    @location(4) light: vec2<f32>,
    @location(5) shadow_pos: vec4<f32>,
    @location(6) normal: vec3<f32>,
};

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) tile: u32,
    @location(5) light: vec2<f32>,
) -> VsOut {
    var out: VsOut;
    let pos = apply_wind(position, tile & 65535u, uv.y);
    out.clip = u.mvp * vec4<f32>(pos, 1.0);
    // Difuso simples do sol por cima do sombreamento + AO do meshing.
    let diffuse = 0.88 + 0.12 * max(dot(normal, u.sun_dir.xyz), 0.0);
    out.color = vec4<f32>(color.rgb * diffuse, color.a);
    out.world_pos = pos;
    out.uv = uv;
    out.tile = tile;
    out.light = light;
    // Normal bias pequeno: empurra a amostra da sombra para fora da
    // superficie (mata acne no topo dos blocos sem vazar a sombra
    // para debaixo da arvore -- 3.5 cm nao e peter-panning visivel).
    out.shadow_pos = u.light_mvp * vec4<f32>(pos + normal * 0.035, 1.0);
    out.normal = normal;
    return out;
}

// Sombra do sol: PCF 4 taps no shadow map. Fora do mapa (longe do jogador
// ou de noite, com a sombra desligada) devolve 1 = sem sombra, com
// fade na borda do mapa para a sombra nao cortar numa linha reta a
// 64 blocos do jogador.
fn sun_shadow(shadow_pos: vec4<f32>, normal: vec3<f32>) -> f32 {
    if (u.shadow_params.x < 0.5) {
        return 1.0;
    }
    let ndc = shadow_pos.xyz / shadow_pos.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || ndc.z < 0.0 || ndc.z > 1.0) {
        return 1.0;
    }
    // Bias maior em face de lado para o sol (evita acne); com o normal
    // bias do vertex shader o multiplicador pode ser menor que antes.
    let slope = 1.0 - max(dot(normal, u.sun_dir.xyz), 0.0);
    let bias = u.shadow_params.w * (0.7 + slope * 1.6);
    let texel = u.shadow_params.y;
    // PCF 4 taps em cruz diagonal a 0,8 texel (era 3x3 = 9 taps em todo
    // pixel do mundo). O sampler de comparacao Linear ja interpola
    // entre texels em cada tap, entao 4 taps espacados dao borda tao
    // suave quanto os 9 colados, com menos da metade das amostras.
    let o = texel * 0.8;
    var sum = textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(-o, -o), ndc.z - bias);
    sum += textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(o, -o), ndc.z - bias);
    sum += textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(-o, o), ndc.z - bias);
    sum += textureSampleCompare(shadow_map, shadow_sampler, uv + vec2<f32>(o, o), ndc.z - bias);
    let shadow = sum * 0.25;
    let edge_dist = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    let edge_fade = smoothstep(0.0, 0.06, edge_dist);
    return mix(1.0, shadow, edge_fade);
}


// Variante de textura por posição do bloco: 28 tiles naturais têm 3
// desenhos extras no atlas (ver texture.rs: VARIANT_TILES/VARIANT_BASE). A escolha é aqui, pela célula do bloco
// derivada da posição de mundo, para o greedy meshing continuar
// fundindo faces (no meshing os quads explodiam). Só vale em face de
// bloco de verdade: o plano da face fica em coordenada inteira no eixo
// da normal (entidade/drop/partícula/viewmodel quase nunca, e aí usa o
// tile-base sem cintilar). Vento nas folhas desloca ~2 cm: tolerância
// de 0,06 cobre.
fn variant_index(tile: u32) -> i32 {
    switch tile {
/* VARIANT_CASES */        default: { return -1; }
    }
}

fn variant_layer(tile: u32, world_pos: vec3<f32>, normal: vec3<f32>) -> u32 {
    let idx = variant_index(tile);
    // Saída cedo: tile sem variante não paga a hash de célula.
    if (idx < 0) {
        return tile;
    }
    let coord = dot(world_pos, normal);
    let frac = fract(coord);
    let plane_dist = min(frac, 1.0 - frac);
    let cell = floor(world_pos - normal * 0.5);
    var h = u32(i32(cell.x)) * 374761393u
        ^ u32(i32(cell.y)) * 668265263u
        ^ u32(i32(cell.z)) * 1274126177u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    let variant = (h ^ (h >> 16u)) & 3u;
    // VARIANT_BASE gerado da mesma tabela que constrói o atlas.
    let layer = /* VARIANT_BASE */ + u32(max(idx, 0)) * 3u + (variant - 1u);
    let use_variant = idx >= 0 && variant > 0u && plane_dist < 0.06;
    return select(tile, layer, use_variant);
}

// Amostragem do atlas com anisotropia manual barata. O sampler e
// Nearest (pixel nitido) e o wgpu proibe anisotropia != 1 com Nearest
// (foi o crash da janela branca), entao em face de raspao -- parede de
// areia/terraco recuando, foto real de 2026-12-12 -- o mip era
// escolhido pela derivada MAIOR e a textura borrava/esticava ao longo
// da parede. Aqui a derivada maior e limitada a 4x a menor (razao de
// anisotropia 4:1) e as duas levam bias de -0,29 nivel (x0,82): o mip
// fica ate ~2 niveis mais fino no rasante, detalhe de volta sem
// cintilacao nova perceptivel. UV do greedy ja e 1 repeticao/bloco;
// o problema nunca foi escala de UV, era selecao de mip.
fn sample_atlas(uv: vec2<f32>, layer: u32, grad_x: vec2<f32>, grad_y: vec2<f32>) -> vec4<f32> {
    var gx = grad_x;
    var gy = grad_y;
    let lx = length(gx);
    let ly = length(gy);
    let lo = max(min(lx, ly), 0.000001);
    let hi = max(lx, ly);
    let cap = lo * 4.0;
    if (hi > cap) {
        let scale = cap / hi;
        if (lx > ly) {
            gx = gx * scale;
        } else {
            gy = gy * scale;
        }
    }
    return textureSampleGrad(atlas, atlas_sampler, uv, i32(layer), gx * 0.82, gy * 0.82);
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    let tile = in.tile & 65535u;
    // Vidro/gelo/farol: so a face da frente. O passe translucido nao
    // tem cull (a agua precisa do verso), entao sem isto o fundo do
    // cubo de vidro desenhava por cima da frente, dobrando o alpha e
    // virando a "faixa cinza" das fotos. Tiles: vidro 9, gelo 150,
    // farol 232/233.
    if (!front_facing && (tile == 9u || tile == 150u || tile == 232u || tile == 233u)) {
        discard;
    }
    let time = u.sun_dir.w;
    // Derivadas no fluxo uniforme, antes de qualquer branch/discard:
    // translacao de UV (agua/portal) nao muda derivada.
    var grad_x = dpdx(in.uv);
    var grad_y = dpdy(in.uv);
    var sample_uv = in.uv;
    // Interior do portal (tiles 76/130): UV deslizando = redemoinho.
    if (tile == 76u || tile == 130u) {
        sample_uv = fract(in.uv + vec2<f32>(time * 0.03, -time * 0.055));
    }
    // Agua usa os quadros consecutivos dos sprites originais quando
    // o jogador os disponibiliza, sem distorcao artificial de UV.
    let flowing_water = (in.tile & 1048576u) != 0u;
    // Laterais greedy repetem meia largura/altura do sprite por voxel.
    if (tile == 11u && (in.tile & 2097152u) != 0u) {
        sample_uv = fract(in.uv) * 0.5;
        grad_x *= 0.5;
        grad_y *= 0.5;
        // A coordenada global do greedy cresce para +Z ou +X;
        // Oeste e Sul viram U para usar o mesmo recorte do tessellator.
        if (in.normal.x < -0.5 || in.normal.z > 0.5) {
            sample_uv.x = 0.5 - sample_uv.x;
            grad_x.x = -grad_x.x;
            grad_y.x = -grad_y.x;
        }
    }
    // Lava (tile 23): desliza bem devagar, como massa grossa.
    if (tile == 23u) {
        sample_uv = in.uv + vec2<f32>(time * 0.004, -time * 0.003);
    }
    var layer = variant_layer(tile, in.world_pos, in.normal);
    if (tile == 11u) {
        let tick = u.water_sprite_layers.z;
        let flowing = flowing_water;
        let base = select(u.water_sprite_layers.x, u.water_sprite_layers.y, flowing);
        let hold_ticks = select(2u, 1u, flowing);
        layer = base + ((tick / hold_ticks) & 31u);
    }
    let tex = sample_atlas(sample_uv, layer, grad_x, grad_y);
    // Estrela do ceu final (tile 148): sem luz nem nevoa, so o ponto.
    if (tile == 148u) {
        return vec4<f32>(tex.rgb * in.color.rgb, 1.0);
    }
    // Pixel transparente de textura recortada (planta cruzada, folhas,
    // fio, tocha) some. Cutout tem alpha de vertice exatamente 1; o
    // vidro tem 0.99 e o centro dele (alpha de textura ~0.05) NAO pode
    // cair aqui, senao a janela vira so a moldura flutuando.
    if (tex.a < 0.5 && in.color.a > 0.995) {
        discard;
    }
    // Luz por bloco: ceu tingido pela hora do dia (u.light_color ja traz
    // a forca do dia) contra luz de bloco quente, que nao apaga de noite.
    // O dominante por canal vence, igual ao modelo em light.rs. A sombra
    // do sol so morde a parcela do ceu: tocha continua acesa na sombra.
    // Piso 0.22 (era 0.35): com a forca 0.85 do Bonito a sombra sob a
    // arvore cai para ~0.34 da luz do ceu -- visivel, mas com o azul do
    // ambiente ainda presente, sem virar buraco preto.
    // Java tesselate usa cara de cima constante mesmo em topos inclinados.
    // Conserva a normal geometrica no mesh, nao nas sombras da lamina.
    let flowing_top = tile == 11u && flowing_water && in.normal.y > 0.5;
    let shadow_normal = select(in.normal, vec3<f32>(0.0, 1.0, 0.0), flowing_top);
    let shadow = sun_shadow(in.shadow_pos, shadow_normal);
    let sky_factor = mix(1.0, 0.22 + 0.78 * shadow, u.shadow_params.z);
    let sky = in.light.x * u.light_color.rgb * sky_factor;
    let block = in.light.y * vec3<f32>(1.0, 0.82, 0.58);
    var lit = tex.rgb * in.color.rgb * max(sky, block);
    // Emissivos: lava pulsa devagar (respira), lampada acesa e pedra
    // luminosa brilham constantes. O max() garante que nao apagam na
    // sombra nem de noite, sem custo para o resto dos tiles.
    if (tile == 23u) {
        let pulse = 0.88 + 0.20 * sin(time * 1.25 + in.world_pos.x * 0.6 + in.world_pos.z * 0.8);
        lit = max(lit, tex.rgb * pulse);
    } else if (tile == 53u || tile == 69u) {
        lit = max(lit, tex.rgb * 0.92);
    }
    // Brilho do sol na agua: especular barato so na face de cima, com
    // normal perturbada por duas ondas -- o caminho de luz na agua.
    // Apaga na sombra (sky_factor) e com o sol baixo.
    // Agua escoando segue o passe translucido do Java: difuso, sem
    // sobrepor reflexo/Fresnel. Mantem o tratamento do lago parado.
    if (tile == 11u && in.normal.y > 0.5 && !flowing_water) {
        let view_dir = normalize(u.camera_pos.xyz - in.world_pos);
        // Ondas largas e incomensuraveis: as frequencias antigas
        // (2.1/1.8 rad/bloco, periodo ~3) com pow 64 desenhavam uma
        // grade regular de pontos brilhantes no lago -- o "xadrez de
        // luz" da foto do David. Soma de ondas de escalas diferentes
        // quebra a grade e o especular vira caminho de luz continuo.
        let wave = vec3<f32>(
            sin(in.world_pos.x * 0.83 + in.world_pos.z * 0.37 + time * 1.1) * 0.055
                + sin(in.world_pos.x * 0.31 - in.world_pos.z * 0.71 - time * 0.7) * 0.045,
            1.0,
            cos(in.world_pos.z * 0.67 - in.world_pos.x * 0.43 - time * 0.9) * 0.055
                + cos(in.world_pos.z * 0.29 + in.world_pos.x * 0.59 + time * 0.6) * 0.045,
        );
        let half_vec = normalize(view_dir + u.sun_dir.xyz);
        let spec = pow(max(dot(normalize(wave), half_vec), 0.0), 48.0);
        let sun_up = clamp(u.sun_dir.y * 2.5, 0.0, 1.0);
        // Acesso ao ceu no voxel: a sombra projetada nao representa o
        // interior de cavernas. Remove o piso ambiente de light_curve
        // somente do reflexo; o termo difuso mantem a luz de bloco.
        let water_sun = sun_up * clamp((in.light.x - 0.06) / 0.94, 0.0, 1.0);
        lit += vec3<f32>(1.0, 0.95, 0.85) * spec * 0.38 * water_sun * sky_factor;
        // Fresnel simples: de raspao a agua reflete a cor do horizonte.
        let fresnel = pow(1.0 - max(view_dir.y, 0.0), 3.0);
        // Fresnel contido (0.18, era 0.35): com 0.35 a lagoa rasa da
        // foto real virava espelho palido da cor do horizonte.
        lit = mix(lit, u.fog_color.rgb * 0.85, fresnel * 0.18 * water_sun);
    }
    let dist = distance(in.world_pos, u.camera_pos.xyz);
    // Expoente 1.35 atrasa a lavagem no meio-termo (troncos a 70-80
    // blocos nao viram cinza) e ainda fecha 1.0 na borda do raio.
    // Espelho puro em perf::GraphicsSettings::fog_factor_at.
    var fog = pow(smoothstep(u.camera_pos.w, u.fog_color.w, dist), 1.35);
    // Negative valley strength is reserved for clear procedural End fog.
    // Horizontal reach does not shrink just because the player flies high.
    if (u.anim_params.z < 0.0) {
        let delta = in.world_pos - u.camera_pos.xyz;
        let reach = max(length(delta.xz), abs(delta.y));
        fog = smoothstep(u.camera_pos.w, u.fog_color.w, reach);
    }
    // Neblina de vale analitica (v11): densidade cai com a altura
    // acima da cota do vale; integra ao longo do raio pela media das
    // alturas da camera e do alvo. Vale enche, pico fica limpo e
    // perto mantem contraste (fator de distancia suave).
    if (u.anim_params.z > 0.001) {
        let base = u.anim_params.w;
        let h_cam = exp(-max(u.camera_pos.y - base, 0.0) * 0.055);
        let h_tgt = exp(-max(in.world_pos.y - base, 0.0) * 0.055);
        let density = u.anim_params.z * 0.5 * (h_cam + h_tgt);
        let valley = 1.0 - exp(-density * dist * 0.012);
        fog = max(fog, valley * smoothstep(6.0, 42.0, dist));
    }
    // Saturacao do preset (quase neutra agora: 1.0/1.04/1.08).
    let lum = dot(lit, vec3<f32>(0.299, 0.587, 0.114));
    let graded = mix(vec3<f32>(lum), lit, u.light_color.w);
    // Nevoa na cor do horizonte ANTES do tonemap, igual ao ceu.
    let fogged = mix(graded, u.fog_color.rgb, fog);
    let exposure = select(1.0, u.anim_params.y, u.anim_params.y > 0.01);
    // O tessellator do Java envia alpha de vertice 1 para o fluido.
    // O fallback procedural ja grava alpha 0.8 nas camadas de fluxo.
    var alpha_out = tex.a * select(in.color.a, 1.0, tile == 11u && flowing_water);
    // Vidro: de frente quase invisivel (so moldura e reflexo da
    // textura); de raspao, o fresnel acende um veu claro, como vidro
    // de verdade pegando o ceu. Sem isto a janela some de lado e o
    // jogador bate numa parede invisivel.
    if (tile == 9u) {
        let view_dir = normalize(u.camera_pos.xyz - in.world_pos);
        let fresnel = pow(1.0 - abs(dot(view_dir, in.normal)), 3.0);
        alpha_out = max(alpha_out, fresnel * 0.42);
    }
    return vec4<f32>(tonemap(fogged, exposure), alpha_out);
}
"#;

/// Passe de profundidade da sombra do sol (mesmo vento do mundo).
pub const SHADOW_SHADER: &str = r#"
struct Uniforms {
    mvp: mat4x4<f32>,
    light_mvp: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
    light_color: vec4<f32>,
    sun_dir: vec4<f32>,
    shadow_params: vec4<f32>,
    // x = amplitude do vento (preset x campo), y = exposicao (1.0 =
    // neutro), z = forca da neblina de vale (v11), w = cota da
    // neblina (altura do fundo do vale).
    anim_params: vec4<f32>,
    water_sprite_layers: vec4<u32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

// Vento: amplitude por tile (0 = parado). Folhas balancam pouco e por
// inteiro; plantas/culturas balancam mais no topo (peso por
// fract(position.y) -- a caixa da planta tem 0.85-0.9 de altura, entao
// a base fica ancorada e o topo se move). Tiles: folhas
// 7/74/156/158/160, trigo 31-34, muda 35, fungo 75, arbusto seco 153,
// grama alta 170, flor 171, verruga 172-175, cenoura 176-179,
// caule de melancia 180-183.
fn wind_amplitude(tile: u32) -> f32 {
    switch tile {
        case 7u, 74u, 156u, 158u, 160u: { return 0.032; }
        case 31u, 32u, 33u, 34u, 35u, 65u, 75u, 153u, 170u, 171u,
             172u, 173u, 174u, 175u, 176u, 177u, 178u, 179u,
             180u, 181u, 182u, 183u: { return 0.085; }
        default: { return 0.0; }
    }
}

fn apply_wind(position: vec3<f32>, tile: u32) -> vec3<f32> {
    let base = wind_amplitude(tile);
    let amp = base * u.anim_params.x;
    if (amp <= 0.0) {
        return position;
    }
    // Planta: base ancorada, topo livre. Folha (cubo cheio, fract = 0
    // em todos os vertices): peso constante, a copa inteira respira.
    var weight = 0.65;
    if (base > 0.04) {
        let h = clamp(fract(position.y) / 0.9, 0.0, 1.0);
        weight = h * h;
    }
    let t = u.sun_dir.w;
    // Fase por posicao de mundo: vizinhos quase juntos, sem rasgar a
    // copa; rajada lenta modula a amplitude para nao virar metronomo.
    let phase = t * 1.7 + position.x * 0.35 + position.z * 0.55 + position.y * 0.20;
    let gust = 0.75 + 0.25 * sin(t * 0.23 + position.x * 0.021 + position.z * 0.033);
    let a = amp * weight * gust;
    return position + vec3<f32>(
        sin(phase) * a,
        sin(phase * 0.71) * a * 0.22,
        cos(phase * 0.83) * a * 0.70,
    );
}

@vertex
fn vs_shadow(
    @location(0) position: vec3<f32>,
    @location(4) tile: u32,
) -> @builtin(position) vec4<f32> {
    // Planta cruzada nao projeta: o shadow map nao tem fragmento para
    // recortar o alpha do sprite, e o quad inteiro viraria uma faixa
    // escura em X no chao. Colapsar os vertices num ponto fora do
    // clip degenera os triangulos (custo zero). Tiles: trigo 31-34,
    // muda 35, cana 65, fungo 75, arbusto 153, grama alta 170, flor
    // 171, verruga 172-175, cenoura 176-179, caule 180-183.
    switch tile {
        case 31u, 32u, 33u, 34u, 35u, 65u, 75u, 153u, 170u, 171u,
             172u, 173u, 174u, 175u, 176u, 177u, 178u, 179u,
             180u, 181u, 182u, 183u: {
            return vec4<f32>(2.0, 2.0, 2.0, 1.0);
        }
        default: {}
    }
    // Mesmo vento do passe principal: a sombra da copa acompanha a copa.
    return u.light_mvp * vec4<f32>(apply_wind(position, tile), 1.0);
}
"#;

/// HUD 2D (cor de vértice, sem textura).
pub const HUD_SHADER: &str = r#"
struct Uniforms {
    mvp: mat4x4<f32>,
    light_mvp: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
    light_color: vec4<f32>,
    sun_dir: vec4<f32>,
    shadow_params: vec4<f32>,
    // x = amplitude do vento (preset x campo), y = exposicao (1.0 =
    // neutro), z = forca da neblina de vale (v11), w = cota da
    // neblina (altura do fundo do vale).
    anim_params: vec4<f32>,
    water_sprite_layers: vec4<u32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_hud(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> VsOut {
    var out: VsOut;
    // O termo com o uniform e zero; existe so para o layout ser o mesmo
    // do pipeline do mundo (um bind group so para os dois).
    out.clip = vec4<f32>(position, 0.0, 1.0 + u.camera_pos.w * 0.0);
    out.color = color;
    return out;
}

@fragment
fn fs_hud(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}
"#;

/// Pipeline só de menus com atlas. HUD normal e barra usam HUD_SHADER.
pub const MENU_ATLAS_SHADER: &str = r#"
@group(0) @binding(0) var icons: texture_2d<f32>;
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};
@vertex
fn vs_hud(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> VsOut {
    var out: VsOut;
    out.clip = vec4<f32>(position, 0.0, 1.0);
    out.color = color;
    return out;
}
@fragment
fn fs_hud(in: VsOut) -> @location(0) vec4<f32> {
    if (in.color.a < 0.0) {
        return textureLoad(icons, vec2<i32>(in.color.xy), 0);
    }
    return in.color;
}
"#;

/// Céu: gradiente, sol, lua, estrelas e nuvens (ver o módulo).
pub const SKY_SHADER: &str = r#"
struct SkyUniforms {
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_forward: vec4<f32>,
    sun_dir: vec4<f32>,
    horizon_color: vec4<f32>,
    zenith_color: vec4<f32>,
    sun_color: vec4<f32>,
    cloud_color: vec4<f32>,
    // x = fase da lua 0..1 (v11), y = neblina de vale 0..1,
    // zw = vento do campo (deriva das nuvens).
    ambience: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: SkyUniforms;

// Exposicao + ombro suave: meios-tons quase intactos, brilho perto de
// 1.0 comprimido. Tira o neon sem lavar a imagem. Mundo e ceu usam a
// MESMA curva para a nevoa casar com o horizonte.
fn tonemap(color: vec3<f32>, exposure: f32) -> vec3<f32> {
    let c = max(color, vec3<f32>(0.0)) * exposure;
    return c / (vec3<f32>(1.0) + c * 0.22);
}

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) dir: vec3<f32>,
};

// Triangulo fullscreen sem buffer de vertices: desenhar 3 vertices.
@vertex
fn vs_sky(@builtin(vertex_index) index: u32) -> VsOut {
    var out: VsOut;
    let x = f32(i32(index & 1u) * 4 - 1);
    let y = f32(i32(index >> 1u) * 4 - 1);
    out.clip = vec4<f32>(x, y, 1.0, 1.0);
    // Direcao do raio por pixel (interpolada, normalizada no fragmento):
    // cam_right.w = aspecto, cam_up.w = tan(fov_y / 2).
    out.dir = u.cam_forward.xyz
        + u.cam_right.xyz * (x * u.cam_right.w * u.cam_up.w)
        + u.cam_up.xyz * (y * u.cam_up.w);
    return out;
}

// Hash inteiro (era fract de seno de produto escalar): o fbm chama isto
// 12x por pixel de ceu e sin e caro na GTX 1650; inteiro e barato e
// nao tem os artefatos de precisao do hash com sin em coordenada alta.
fn hash2(p: vec2<f32>) -> f32 {
    var h = u32(i32(p.x)) * 374761393u ^ u32(i32(p.y)) * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 16777215u) / 16777216.0;
}

fn value_noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash2(cell);
    let b = hash2(cell + vec2<f32>(1.0, 0.0));
    let c = hash2(cell + vec2<f32>(0.0, 1.0));
    let d = hash2(cell + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// 3 oitavas bastam para nuvem estilizada; roda so nos pixels de ceu
// acima do horizonte (e some no preset Leve, cloud_amount = 0).
fn cloud_fbm(p: vec2<f32>) -> f32 {
    var value = 0.55 * value_noise(p);
    value += 0.30 * value_noise(p * 2.13 + vec2<f32>(17.3, 9.1));
    value += 0.15 * value_noise(p * 4.41 + vec2<f32>(41.7, 23.9));
    return value;
}

@fragment
fn fs_sky(in: VsOut) -> @location(0) vec4<f32> {
    let dir = normalize(in.dir);
    let time = u.cam_forward.w;
    let sun_dir = normalize(u.sun_dir.xyz);
    let star_amount = u.zenith_color.w;

    // Gradiente horizonte -> zenite; abaixo do horizonte escurece para
    // a cor do chao distante (a nevoa do mundo cobre quase tudo ali).
    let up = clamp(dir.y, 0.0, 1.0);
    var color = mix(u.horizon_color.rgb, u.zenith_color.rgb, pow(up, 0.55));
    color = mix(color, u.horizon_color.rgb * 0.55, 1.0 - smoothstep(-0.25, 0.0, dir.y));

    // Brilho do por/ nascer do sol colado no horizonte, na direcao do sol.
    let sun_cos = dot(dir, sun_dir);
    let horizon_glow = pow(max(sun_cos, 0.0), 6.0) * (1.0 - up) * (1.0 - up);
    color += u.sun_color.rgb * horizon_glow * 0.28 * u.horizon_color.w;

    // Estrelas: celulas 3D na esfera, so as raras acendem; cintilam
    // devagar e somem perto do horizonte e durante o dia.
    if (star_amount > 0.01 && dir.y > 0.0) {
        let cell = floor(dir * 160.0);
        let rnd = hash2(cell.xy + cell.z * 17.0);
        let star = smoothstep(0.997, 1.0, rnd);
        // Sem cintilar (v11): brilho fixo por estrela, noite legivel.
        let bright = 0.55 + 0.45 * fract(rnd * 7.31);
        color += vec3<f32>(0.85, 0.90, 1.0) * star * bright
            * star_amount * smoothstep(0.0, 0.25, dir.y) * 0.9;
        // Via Lactea discreta: faixa suave inclinada com ruido fino.
        let band = exp(-pow(dot(dir, normalize(vec3<f32>(0.45, 0.25, 0.86))), 2.0) * 14.0);
        let grain = cloud_fbm(dir.xz * 6.0 + dir.y * 3.0);
        color += vec3<f32>(0.55, 0.62, 0.78) * band * grain * 0.16
            * star_amount * smoothstep(0.02, 0.3, dir.y);
    }

    // Lua: disco oposto ao sol, branco-azulado palido com halo fraco,
    // modulado pela noite (star_amount).
    let moon_cos = dot(dir, -sun_dir);
    let moon_disc = smoothstep(0.99955, 0.99978, moon_cos);
    // Fase da lua (v11): terminador varre o disco conforme o dia do
    // ano ecologico; ambience.x = 0 nova .. 0.5 cheia .. 1 nova.
    let phase = u.ambience.x;
    let lit_frac = 0.5 - 0.5 * cos(phase * 6.2831853);
    let across = clamp(dot(dir, normalize(cross(vec3<f32>(0.0, 1.0, 0.0), -sun_dir))) * 55.0, -1.0, 1.0);
    let terminator = smoothstep(-0.25, 0.25, across * sign(0.5 - phase) + (lit_frac * 2.0 - 1.0));
    let moon_halo = pow(max(moon_cos, 0.0), 600.0) * 0.10 * (0.3 + 0.7 * lit_frac);
    color += vec3<f32>(0.62, 0.70, 0.85)
        * (moon_disc * terminator * 0.85 + moon_halo) * star_amount;

    // Sol: disco estilizado (maior que o real, estilo Bedrock) + halo.
    // horizon_color.w = visibilidade do sol (some abaixo do horizonte).
    let sun_disc = smoothstep(0.99915, 0.99955, sun_cos);
    let sun_halo = pow(max(sun_cos, 0.0), 280.0) * 0.45
        + pow(max(sun_cos, 0.0), 24.0) * 0.10;
    color += u.sun_color.rgb * (sun_disc * 1.6 + sun_halo) * u.horizon_color.w;

    // Nuvens: projecao no plano do ceu, derivando com o vento. A base
    // escurece e o topo pega a cor clara (volume barato sem segunda
    // amostragem). sun_dir.w = cobertura, cloud_color.w = opacidade.
    let coverage = u.sun_dir.w;
    if (coverage > 0.01 && dir.y > 0.015) {
        let plane = dir.xz / max(dir.y, 0.06);
        let drift = vec2<f32>(time * 0.006, time * 0.0025)
            + u.ambience.zw * time * 0.004;
        let fbm = cloud_fbm(plane * 0.55 + drift);
        let threshold = 1.02 - coverage * 0.72;
        let density = smoothstep(threshold, threshold + 0.22, fbm);
        let horizon_fade = smoothstep(0.015, 0.16, dir.y);
        let alpha = density * horizon_fade * u.cloud_color.w;
        let shade = mix(0.68, 1.05, smoothstep(threshold, threshold + 0.45, fbm));
        var cloud = u.cloud_color.rgb * shade;
        // Borda da nuvem perto do sol acende (silver lining barato).
        cloud += u.sun_color.rgb * pow(max(sun_cos, 0.0), 10.0) * 0.18 * u.horizon_color.w;
        color = mix(color, cloud, alpha);
    }

    // Neblina de vale no horizonte (v11): faixa clara colada no chao
    // distante, mesma forca do shader do mundo.
    let valley_band = u.ambience.y * exp(-max(dir.y, 0.0) * 9.0)
        * smoothstep(-0.05, 0.02, dir.y);
    color = mix(color, u.horizon_color.rgb * 1.04, clamp(valley_band, 0.0, 0.85));

    // Dither de 1/255 para o gradiente nao bandear em ceu liso.
    let dither = (hash2(in.clip.xy) - 0.5) / 255.0;
    let exposure = select(1.0, u.sun_color.w, u.sun_color.w > 0.01);
    return vec4<f32>(tonemap(color, exposure) + vec3<f32>(dither), 1.0);
}
"#;

