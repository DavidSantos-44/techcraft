//! Biomas determinísticos por temperatura/umidade (lógica pura).
//!
//! Temperatura, umidade e continentalidade são campos de ruído de
//! valor de escala grande (centenas de blocos) derivados só da seed e
//! da posição de mundo: mesmo ponto = mesmo clima, em qualquer chunk,
//! sem costura. A transição de cor usa os valores contínuos de
//! temperatura/umidade (interpolados), não o rótulo discreto do bioma,
//! então a grama muda de tom aos poucos na fronteira em vez de trocar
//! de cor de um bloco para o outro.
//!
//! Nomes e cores próprios; mecânica no modelo clássico do gênero.

/// Biomas da dimensão principal. O rótulo é discreto (para geração,
/// F3 e clima); a cor usa o clima contínuo (ver `tint_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Biome {
    Plains,
    Forest,
    Desert,
    SnowyTaiga,
    Jungle,
    Savanna,
    Ocean,
    DeepOcean,
    Beach,
    River,
    Lake,
    Mountains,
    DarkForest,
    #[cfg(feature="qa-swamp-native")]
    Swamp,
    /// Jardim pálido: núcleo mais úmido e frio da floresta escura,
    /// carvalho pálido, musgo pálido e creaking à noite.
    PaleGarden,
}

impl Biome {
    /// Nome para o F3 (maiúsculas, fonte bitmap sem acento).
    pub fn name(self) -> &'static str {
        match self {
            Biome::Plains => "PLANICIE",
            Biome::Forest => "FLORESTA",
            Biome::DarkForest => "FLORESTA NEGRA",
            Biome::PaleGarden => "JARDIM PALIDO",
            #[cfg(feature="qa-swamp-native")]
            Biome::Swamp=>"PANTANO",
            Biome::Desert => "DESERTO",
            Biome::SnowyTaiga => "TAIGA NEVADA",
            Biome::Jungle => "SELVA",
            Biome::Savanna => "SAVANA",
            Biome::Ocean => "OCEANO",
            Biome::DeepOcean => "OCEANO PROFUNDO",
            Biome::Beach => "PRAIA",
            Biome::River => "RIO",
            Biome::Lake => "LAGO",
            Biome::Mountains => "MONTANHAS",
        }
    }

    /// Neva em vez de chover neste bioma?
    pub fn snows(self) -> bool {
        matches!(self, Biome::SnowyTaiga | Biome::Mountains)
    }

    /// Chuva/neve não cai (deserto continua seco na tempestade).
    pub fn dry(self) -> bool {
        self == Biome::Desert
    }

    /// Cor da névoa/água de referência do bioma (a renderização mistura
    /// com a cor do céu pela hora do dia e pelo clima).
    pub fn fog_tint(self) -> [f32; 3] {
        match self {
            Biome::Desert => [0.92, 0.80, 0.58],
            Biome::Savanna => [0.78, 0.76, 0.52],
            Biome::SnowyTaiga => [0.82, 0.88, 0.96],
            Biome::Jungle => [0.55, 0.78, 0.62],
            Biome::Forest | Biome::DarkForest => [0.62, 0.78, 0.66],
            Biome::PaleGarden => [0.62, 0.66, 0.60],
            #[cfg(feature="qa-swamp-native")]
            Biome::Swamp=>[0.38,0.48,0.39],
            Biome::Ocean => [0.42, 0.62, 0.88],
            Biome::DeepOcean => [0.30, 0.48, 0.82],
            Biome::Beach => [0.78, 0.84, 0.86],
            Biome::River => [0.50, 0.72, 0.86],
            Biome::Lake => [0.52, 0.74, 0.88],
            Biome::Mountains => [0.72, 0.80, 0.90],
            Biome::Plains => [0.66, 0.80, 0.92],
        }
    }
}

/// Clima contínuo num ponto: temperatura e umidade em 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climate {
    pub temperature: f32,
    pub humidity: f32,
    /// 0 = oceano aberto, 1 = interior do continente.
    pub continentalness: f32,
    /// 0 = relevo jovem/íngreme, 1 = relevo velho/erodido e suave.
    pub erosion: f32,
    /// 0 = planície comum, 1 = eixo de cadeia montanhosa (cristas
    /// contínuas de ruído em crista, não picos isolados).
    pub weirdness: f32,
}

fn hash2(seed: u64, x: i32, z: i32) -> u64 {
    let mut h = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(seed: u64, x: f32, z: f32) -> f32 {
    let (xi, zi) = (x.floor() as i32, z.floor() as i32);
    let (u, v) = (smooth(x - xi as f32), smooth(z - zi as f32));
    let corner = |dx: i32, dz: i32| (hash2(seed, xi + dx, zi + dz) % 10_000) as f32 / 10_000.0;
    let (a, b, c, d) = (corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}

fn fbm(seed: u64, x: f32, z: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    for octave in 0..4 {
        sum += amp * value_noise(seed + octave * 101, x * freq, z * freq);
        amp *= 0.5;
        freq *= 2.03;
    }
    sum
}

/// fBm concentra perto de 0,5; espalha para usar a faixa inteira e
/// desloca a média (temperatura um pouco mais quente que o centro).
fn spread(v: f32, offset: f32) -> f32 {
    ((v - 0.5) * 1.9 + 0.5 + offset).clamp(0.0, 1.0)
}

/// Só a continentalidade (1 fBm em vez de 3): a altura do terreno é
/// chamada por coluna e não precisa de temperatura/umidade.
///
/// Escala continental de ~900 blocos: continente e oceano são regiões
/// de verdade, com plataforma continental e planície costeira entre
/// eles, em vez de manchas de poucos chunks.
pub fn continentalness_at(seed: u64, x: i32, z: i32) -> f32 {
    spread(fbm(seed ^ 0xC047, x as f32 / 900.0, z as f32 / 900.0), 0.0)
}

/// Erosão regional: perto de 1 o relevo é velho e suave (planaltos
/// baixos, vales largos); perto de 0 é jovem e íngreme (falésias,
/// cânions, montanhas recortadas).
pub fn erosion_at(seed: u64, x: i32, z: i32) -> f32 {
    spread(fbm(seed ^ 0xE205, x as f32 / 620.0, z as f32 / 620.0), 0.0)
}

/// Eixo de cadeia montanhosa: ruído em crista (1 - |2f-1|) de escala
/// grande. O máximo do campo forma linhas contínuas e sinuosas —
/// cordilheiras com vales entre elas — em vez de picos aleatórios.
pub fn weirdness_at(seed: u64, x: i32, z: i32) -> f32 {
    let ridge = 1.0 - (2.0 * fbm(seed ^ 0x111D, x as f32 / 760.0, z as f32 / 760.0) - 1.0).abs();
    // Só a parte alta da crista vira montanha; o resto é zero para a
    // maior parte do continente continuar planície/colina.
    ((ridge - 0.62) / 0.38).clamp(0.0, 1.0).powf(1.35)
}

/// Temperatura de base (antes do lapso de altitude): zonas climáticas
/// por latitude (eixo Z, período de ~6.144 blocos: equador quente,
/// polos frios, com transição gradual) moduladas por ruído regional.
/// É geografia, não mancha: viajar para o norte/sul muda o clima de
/// forma previsível, como na Terra.
fn base_temperature(seed: u64, x: i32, z: i32) -> f32 {
    let phase = (seed % 6283) as f32 / 1000.0;
    let latitude = ((z as f32 / 6144.0) * std::f32::consts::TAU + phase).cos();
    // latitude 1 = equador, -1 = polo.
    let zonal = 0.52 + 0.40 * latitude;
    let regional = spread(fbm(seed ^ 0x7E57, x as f32 / 520.0, z as f32 / 520.0), 0.0) - 0.5;
    (zonal + regional * 0.34).clamp(0.0, 1.0)
}

/// Umidade de base: ruído regional + bônus costeiro (perto do mar o
/// ar é úmido) - sombra de chuva a sotavento de cordilheira (vento
/// dominante de oeste: quem está a leste de uma cadeia alta recebe
/// menos chuva, como nos Andes/Serra do Mar).
fn base_humidity(seed: u64, x: i32, z: i32, continentalness: f32) -> f32 {
    let regional = spread(fbm(seed ^ 0x401D, x as f32 / 460.0, z as f32 / 460.0), 0.03);
    let coastal = (0.62 - continentalness).clamp(0.0, 0.62) * 0.28;
    let rain_shadow = weirdness_at(seed, x - 160, z) * 0.20;
    (regional + coastal - rain_shadow).clamp(0.0, 1.0)
}

/// Clima determinístico na coluna (x, z), já com lapso térmico de
/// altitude: a temperatura cai ~0,55 a cada 100 blocos acima do mar
/// (é o que põe neve em pico alto mesmo em zona quente) e a umidade
/// sobe um pouco com a altitude (nuvem encostando na montanha).
/// `surface_height` é o Y interno da superfície.
pub fn climate_at_height(seed: u64, x: i32, z: i32, surface_height: i32) -> Climate {
    let continentalness = continentalness_at(seed, x, z);
    let sea = crate::generation::SEA_LEVEL;
    let altitude = (surface_height - sea).max(0) as f32;
    let temperature =
        (base_temperature(seed, x, z) - altitude * 0.0055).clamp(0.0, 1.0);
    let humidity = (base_humidity(seed, x, z, continentalness)
        + altitude * 0.0012)
        .clamp(0.0, 1.0);
    Climate {
        temperature,
        humidity,
        continentalness,
        erosion: erosion_at(seed, x, z),
        weirdness: weirdness_at(seed, x, z),
    }
}

/// Clima na coluna com a altura real do terreno gerado.
pub fn climate_at(seed: u64, x: i32, z: i32) -> Climate {
    climate_at_height(seed, x, z, crate::generation::terrain_height(seed, x, z))
}

/// Bioma a partir do clima e da altura da superfície. Água manda
/// primeiro (oceano/praia coerentes com o nível do mar), depois
/// temperatura/umidade decidem a terra.
///
/// Faixa quente (temperatura > 0,68) é gradiente de umidade:
/// deserto (< 0,45) → savana (0,45..0,52) → floresta quente
/// (≥ 0,52) → selva só no núcleo quente E úmido (temperatura
/// > 0,75 e umidade ≥ 0,60). Antes qualquer ponto quente com
/// umidade ≥ 0,45 era selva: medido em 5 seeds (grade ±3200),
/// selva ocupava 14,5% da terra firme — quase tanto quanto a
/// floresta temperada (19,8%) — e encostava direto em
/// deserto/planície, então tronco de selva nascia em área com
/// cara de floresta comum (feedback 2026-12-12). Com os limiares
/// novos a selva cai para ~5,6% da terra, cercada pela floresta
/// de transição; deserto, taiga, praia e oceano não mudam de
/// limiar (chuva/neve e templo do deserto intactos).
///
/// Impacto em save existente: chunk já gerado não regenera, então
/// blocos e árvores já colocados ficam como estão; só geração
/// nova usa os limiares novos. O rótulo do F3 é derivado do clima
/// em tempo de execução, então uma área antiga de "selva" pode
/// passar a se chamar FLORESTA/SAVANA mesmo com os troncos de
/// selva antigos ainda de pé — clima de chuva não muda (selva,
/// floresta e savana chovem igual; seco/neve são deserto/taiga,
/// inalterados).
pub fn biome_from(climate: Climate, surface_height: i32) -> Biome {
    let sea = crate::generation::SEA_LEVEL;
    if surface_height <= sea - 18 {
        return Biome::DeepOcean;
    }
    if surface_height < sea {
        return Biome::Ocean;
    }
    #[cfg(feature="qa-swamp-native")]
    if crate::swamp_native::eligible(climate,surface_height,sea){return Biome::Swamp;}
    if surface_height <= sea + 1 {
        // Praia só na beira; deserto/neve encostam na água com a cara
        // deles (areia/neve até a margem), como no modelo clássico.
        if climate.temperature > 0.68 && climate.humidity < 0.45 {
            return Biome::Desert;
        }
        if climate.temperature < 0.28 {
            return Biome::SnowyTaiga;
        }
        return Biome::Beach;
    }
    if surface_height >= sea + 44 && climate.weirdness > 0.35 {
        // Cordilheira alta: bioma próprio (neve/rocha), mesmo em zona
        // quente — o lapso térmico já derrubou a temperatura aqui.
        Biome::Mountains
    } else if climate.temperature < 0.28 {
        Biome::SnowyTaiga
    } else if climate.temperature > 0.68 {
        if climate.humidity < 0.45 {
            Biome::Desert
        } else if climate.temperature > 0.75 && climate.humidity >= 0.60 {
            Biome::Jungle
        } else if climate.humidity >= 0.52 {
            // Floresta quente de transição: úmida o bastante para
            // mata fechada, sem o calor/umidade extremos da selva.
            Biome::Forest
        } else {
            // Quente e meio-seco: savana, não selva rala.
            Biome::Savanna
        }
    } else if climate.temperature > 0.58 && climate.humidity < 0.48 {
        Biome::Savanna
    } else if climate.humidity >= 0.82 && climate.temperature < 0.50 && climate.weirdness < 0.10 {
        // Jardim pálido: o núcleo mais úmido/frio/plano do que
        // seria floresta escura — raro, como no clássico.
        Biome::PaleGarden
    } else if climate.humidity >= 0.73 && climate.temperature < 0.57 && climate.weirdness < 0.16 {
        // Subconjunto úmido da floresta temperada. Não muda
        // clima, hidrografia nem a espécie em toda floresta comum.
        Biome::DarkForest
    } else if climate.humidity > 0.58 {
        Biome::Forest
    } else {
        Biome::Plains
    }
}

/// Bioma da coluna, com a altura real do terreno gerado. Rio e lago
/// da hidrografia mandam no rótulo quando a coluna está no canal
/// (água doce acima do nível do mar não é oceano nem praia).
pub fn biome_at(seed: u64, x: i32, z: i32) -> Biome {
    let height = crate::generation::terrain_height(seed, x, z);
    if let Some(water) = crate::generation::water_body_at(seed, x, z) {
        return water;
    }
    biome_from(climate_at_height(seed, x, z, height), height)
}

/// Amostra determinística da coluna do jogador. A altura usada aqui é a
/// gerada, não a altura editável do World. Cache pequeno e exato (seed e
/// coordenadas inteiras), sem aproximar fronteiras de rio/bioma nem alterar
/// mundo, relight, clima ou a frequência de atualização.
#[derive(Clone, Copy)]
struct PlayerColumn {
    key: (u64, i32, i32),
    height: i32,
    water: Option<Biome>,
    climate: Option<Climate>,
}

#[derive(Default)]
pub struct PlayerColumnCache(std::cell::Cell<Option<PlayerColumn>>);

impl PlayerColumnCache {
    fn column(&self, seed: u64, x: i32, z: i32) -> PlayerColumn {
        let key = (seed, x, z);
        if let Some(column) = self.0.get().filter(|c| c.key == key) {
            return column;
        }
        let column = PlayerColumn {
            key,
            height: crate::generation::terrain_height(seed, x, z),
            water: crate::generation::water_body_at(seed, x, z),
            climate: None,
        };
        self.0.set(Some(column));
        column
    }

    fn fill_climate(&self, mut column: PlayerColumn) -> Climate {
        if let Some(climate) = column.climate {
            return climate;
        }
        let (seed, x, z) = column.key;
        let climate = climate_at_height(seed, x, z, column.height);
        column.climate = Some(climate);
        self.0.set(Some(column));
        climate
    }

    pub fn biome(&self, seed: u64, x: i32, z: i32) -> Biome {
        let column = self.column(seed, x, z);
        column.water.unwrap_or_else(|| biome_from(self.fill_climate(column), column.height))
    }

    pub fn climate(&self, seed: u64, x: i32, z: i32) -> Climate {
        self.fill_climate(self.column(seed, x, z))
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

/// Multiplicador de cor (RGB ao redor de 1,0) para grama/folhas a
/// partir do clima contínuo: frio puxa para verde-azulado pálido,
/// quente e seco para amarelo-oliva, quente e úmido para verde vivo.
/// Como é função contínua da posição, a fronteira de bioma é um
/// degradê, sem degrau de cor entre chunks.
pub fn vegetation_tint(climate: Climate) -> [f32; 3] {
    // Tint contido de propósito (foto real 2026-12-12): o antigo
    // hot_wet [0.72, 1.14, 0.66] multiplicava o verde em linear e
    // cortava vermelho/azul, transformando a grama em lima neon e as
    // folhas em esmeralda saturada. Agora o tint só desloca o tom; a
    // cor principal vem da paleta da textura.
    let cold = [0.86, 0.96, 0.92];
    let temperate_dry = [1.06, 1.00, 0.82];
    let temperate_wet = [0.90, 1.03, 0.86];
    let hot_dry = [1.12, 1.01, 0.72];
    let hot_wet = [0.82, 1.05, 0.78];
    // Linha do temperado e do quente, misturadas pela umidade.
    let temperate = lerp3(temperate_dry, temperate_wet, climate.humidity);
    let hot = lerp3(hot_dry, hot_wet, climate.humidity);
    if climate.temperature < 0.45 {
        lerp3(cold, temperate, climate.temperature / 0.45)
    } else {
        lerp3(temperate, hot, (climate.temperature - 0.45) / 0.55)
    }
}

/// Multiplicador de cor da água: oceano profundo mais escuro/azul,
/// selva esverdeada, deserto turquesa claro, frio pálido.
pub fn water_tint(climate: Climate, surface_height: i32) -> [f32; 3] {
    let sea = crate::generation::SEA_LEVEL;
    // Água mais funda: tint abaixo de 1 escurece a textura (que já é
    // azul profundo) em vez de clarear; a foto real mostrava lagoa
    // pálida cinza-azulada sobre areia clara.
    if surface_height <= sea - 18 {
        return [0.45, 0.60, 1.02];
    }
    let cold = [0.74, 0.86, 1.00];
    let temperate = [0.82, 0.92, 1.02];
    let hot_dry = [0.70, 0.98, 0.98];
    let hot_wet = [0.64, 1.00, 0.80];
    let hot = lerp3(hot_dry, hot_wet, climate.humidity);
    if climate.temperature < 0.45 {
        lerp3(cold, temperate, climate.temperature / 0.45)
    } else {
        lerp3(temperate, hot, (climate.temperature - 0.45) / 0.55)
    }
}

#[cfg(test)]
mod player_column_cache_tests {
    use super::*;
    use std::{hint::black_box, time::Instant};

    // A mesma sequência de consultas do App: sobrevivência, neblina, F3
    // (clima, bioma e precipitação), partículas de chuva e ambiente.
    fn legacy(seed:u64, x:i32, z:i32, debug:bool) -> (Vec<Biome>, Option<Climate>) {
        let mut biomes = vec![biome_at(seed,x,z), biome_at(seed,x,z)];
        let climate = if debug {
            let c = climate_at(seed,x,z);
            biomes.push(biome_at(seed,x,z));
            biomes.push(biome_at(seed,x,z));
            Some(c)
        } else {None};
        biomes.push(biome_at(seed,x,z));
        biomes.push(biome_at(seed,x,z));
        (biomes,climate)
    }

    fn cached(cache:&PlayerColumnCache, seed:u64, x:i32, z:i32, debug:bool)
        -> (Vec<Biome>, Option<Climate>) {
        let mut biomes = vec![cache.biome(seed,x,z),cache.biome(seed,x,z)];
        let climate = if debug {
            let c = cache.climate(seed,x,z);
            biomes.push(cache.biome(seed,x,z));
            biomes.push(cache.biome(seed,x,z));
            Some(c)
        } else {None};
        biomes.push(cache.biome(seed,x,z));
        biomes.push(cache.biome(seed,x,z));
        (biomes,climate)
    }

    #[test]
    fn player_column_cache_exact_across_seeds_boundaries_and_repeated_frames() {
        let cache=PlayerColumnCache::default();
        // Cruza bordas negativas, muda de seed e retorna a uma coluna antiga.
        let paths=[
            (7,(-1,-1)),(7,(0,0)),(7,(15,15)),(7,(16,16)),
            (10972397103727567392,(336,-247)),(10972397103727567392,(379,-231)),
            (10972397103727567392,(380,-232)),(7,(-1,-1)),
        ];
        let mut frames=0;
        let mut queries=0;
        let mut old=Vec::new();
        let mut new=Vec::new();
        for (seed,(x,z)) in paths {
            // Aquecer o gerador compartilhado, sem aquecer o cache do App.
            black_box(biome_at(seed,x,z));
            for frame in 0..32 {
                let debug=frame%3==0;
                let start=Instant::now();
                let a=black_box(legacy(seed,x,z,debug));
                old.push(start.elapsed().as_nanos());
                let start=Instant::now();
                let b=black_box(cached(&cache,seed,x,z,debug));
                new.push(start.elapsed().as_nanos());
                assert_eq!(a,b,"{seed} {x} {z} frame {frame}");
                if let (Some(a),Some(b))=(a.1,b.1) {
                    let bits=|c:Climate| [c.temperature.to_bits(),c.humidity.to_bits(),
                        c.continentalness.to_bits(),c.erosion.to_bits(),c.weirdness.to_bits()];
                    assert_eq!(bits(a),bits(b));
                }
                frames+=1;
                queries+=a.0.len();
                assert_eq!(cache.0.get().unwrap().key,(seed,x,z));
            }
        }
        old.sort_unstable();new.sort_unstable();
        println!("PLAYER_COLUMN_CACHE_OK columns=8 frames={frames} biome_queries={queries} exact=1 old_p50_ns={} new_p50_ns={} old_p95_ns={} new_p95_ns={}",
            old[frames/2],new[frames/2],old[frames*95/100],new[frames*95/100]);
        // Coluna seca e aquática: clima é preguiçoso mas resultado jamais
        // usa uma amostra vizinha (inclusive no rio).
        let seed=10972397103727567392;
        let found=(-250..=-220).flat_map(|z|(365..=390).map(move |x|(x,z)))
            .find(|&(x,z)|crate::generation::water_body_at(seed,x,z).is_some())
            .expect("cachoeira de referência");
        let (x,z)=found;
        let wet=PlayerColumnCache::default();
        assert_eq!(wet.biome(seed,x,z),biome_at(seed,x,z));
        assert!(wet.0.get().unwrap().climate.is_none());
        assert_eq!(wet.climate(seed,x,z),climate_at(seed,x,z));
        assert!(wet.0.get().unwrap().climate.is_some());
    }
}
