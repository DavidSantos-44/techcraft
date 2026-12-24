//! Biblioteca de materiais + ícones próprios (v9 v-icones).
//!
//! Direção de arte (revisão GPT + desenhos do dot, issue #2/PR #5):
//! objeto físico, não logotipo — silhueta reconhecível preenchida de
//! preto, grade 16×16 com margem de 1 px, contorno cromático de 1 px
//! (tom 1 da rampa do material, nunca preto puro universal; lado
//! inferior/direito mais escuro), luz implícita superior esquerda,
//! rampa de 5 níveis por material compartilhada por toda a família,
//! alpha binário e nearest (sem antialiasing). Máquina colocável não
//! é desenho solto: o inventário mostra miniatura isométrica do cubo
//! real, com carcaça comum da família e mecanismo frontal próprio
//! (ver `hud::push_machine_icon`); a frente do bloco no mundo usa o
//! mesmo glifo (`machine_front_pixels`), então ícone e bloco não
//! divergem.
//!
//! Fonte dos 13 desenhos-base: `dot-icones/icones.json` +
//! `materiais.json` (grade + legenda + paleta), convertidos para
//! código Rust próprio. Ajustes sobre a prévia do dot: correia com
//! realce interno (lia escura demais no slot) e placa com rebites.
//! Itens próprios sem desenho do dot (circuito, cabo, pó, tiers e os
//! mecanismos das demais máquinas) foram desenhados aqui seguindo a
//! mesma biblioteca. Nenhum asset de terceiros: tudo é dado próprio.

/// Material da biblioteca compartilhada. Cada um tem rampa de 5
/// níveis (1 = contorno/sombra profunda … 5 = brilho), em sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    Aco,
    Ferro,
    Cobre,
    Latao,
    Madeira,
    Borracha,
    Energia,
    /// Placa de circuito (verde) — extensão da biblioteca do dot,
    /// só para o circuito básico não virar neon genérico.
    Circuito,
}

impl Material {
    pub const ALL: [Material; 8] = [
        Material::Aco,
        Material::Ferro,
        Material::Cobre,
        Material::Latao,
        Material::Madeira,
        Material::Borracha,
        Material::Energia,
        Material::Circuito,
    ];

    /// Rampa de 5 níveis do material (RGB sRGB, do contorno ao brilho).
    pub fn ramp(self) -> [[u8; 3]; 5] {
        match self {
            Material::Aco => [[0x24, 0x31, 0x43], [0x43, 0x56, 0x6D], [0x63, 0x7C, 0x91], [0x90, 0xAB, 0xB9], [0xC5, 0xD6, 0xD8]],
            Material::Ferro => [[0x2E, 0x29, 0x35], [0x4B, 0x46, 0x51], [0x6D, 0x65, 0x70], [0x99, 0x92, 0x9A], [0xCE, 0xC3, 0xBE]],
            Material::Cobre => [[0x4A, 0x25, 0x2B], [0x79, 0x3C, 0x3A], [0xB1, 0x64, 0x47], [0xE2, 0x9B, 0x62], [0xFF, 0xD3, 0x9A]],
            Material::Latao => [[0x48, 0x36, 0x21], [0x75, 0x60, 0x33], [0xA9, 0x8C, 0x46], [0xD8, 0xB8, 0x69], [0xF7, 0xE5, 0xA6]],
            Material::Madeira => [[0x3E, 0x29, 0x28], [0x66, 0x43, 0x34], [0x92, 0x5E, 0x40], [0xBD, 0x89, 0x54], [0xEC, 0xC7, 0x8F]],
            Material::Borracha => [[0x29, 0x25, 0x37], [0x42, 0x36, 0x4C], [0x5B, 0x4D, 0x65], [0x7E, 0x6B, 0x83], [0xAA, 0x92, 0xA6]],
            Material::Energia => [[0x12, 0x39, 0x43], [0x17, 0x61, 0x6B], [0x28, 0x9B, 0x9D], [0x54, 0xD5, 0xC6], [0xB9, 0xFF, 0xF0]],
            Material::Circuito => [
                [0x14, 0x26, 0x1C],
                [0x1E, 0x46, 0x30],
                [0x2E, 0x7D, 0x46],
                [0x4C, 0xAF, 0x6D],
                [0x9B, 0xE8, 0xB0],
            ],
        }
    }

    /// Tom `level` (1..=5) da rampa como RGBA opaco.
    pub fn tone(self, level: u8) -> [u8; 4] {
        let rgb = self.ramp()[(level.clamp(1, 5) - 1) as usize];
        [rgb[0], rgb[1], rgb[2], 255]
    }
}

/// Ícone próprio 16×16: grade de símbolos + materiais.
/// Símbolos: `.` transparente; `1`–`5` = tons do material 0,
/// `a`–`e` = material 1, `f`–`j` = material 2, `k`–`o` = material 3
/// (mesma legenda dos JSON do dot).
#[derive(Clone, Copy, Debug)]
pub struct IconeProprio {
    pub id: &'static str,
    pub grade: [&'static str; 16],
    pub materiais: [Material; 4],
}

fn symbol_pixel(ch: char, materiais: &[Material; 4]) -> Option<[u8; 4]> {
    let (slot, level) = match ch {
        '.' | ' ' => return None,
        '1'..='5' => (0, ch as u8 - b'0'),
        'a'..='e' => (1, ch as u8 - b'a' + 1),
        'f'..='j' => (2, ch as u8 - b'f' + 1),
        'k'..='o' => (3, ch as u8 - b'k' + 1),
        _ => return None,
    };
    Some(materiais[slot].tone(level))
}

impl IconeProprio {
    /// Pixels RGBA 16×16 (linha 0 = topo), alpha binário.
    pub fn pixels(&self) -> [[u8; 4]; 256] {
        let mut out = [[0u8; 4]; 256];
        for (y, row) in self.grade.iter().enumerate() {
            for (x, ch) in row.chars().take(16).enumerate() {
                if let Some(px) = symbol_pixel(ch, &self.materiais) {
                    out[y * 16 + x] = px;
                }
            }
        }
        out
    }

    /// Máscara de silhueta (true = opaco).
    pub fn silhouette(&self) -> [bool; 256] {
        let mut out = [false; 256];
        for (y, row) in self.grade.iter().enumerate() {
            for (x, ch) in row.chars().take(16).enumerate() {
                out[y * 16 + x] = !matches!(ch, '.' | ' ');
            }
        }
        out
    }
}

pub const ICONE_ENGRENAGEM: IconeProprio = IconeProprio {
    id: "engrenagem",
    grade: [
        "................",
        "......2211......",
        "...22.2551.11...",
        "..245244441431..",
        "..255444433421..",
        "...2444433331...",
        ".224444bd333311.",
        ".25444b..d33221.",
        ".15443d..d32221.",
        ".114333dd322211.",
        "...1333332221...",
        "..144333222221..",
        "..132132221221..",
        "...11.1221.11...",
        "......1111......",
        "................",
    ],
    materiais: [Material::Aco, Material::Ferro, Material::Ferro, Material::Ferro],
};

pub const ICONE_EIXO: IconeProprio = IconeProprio {
    id: "eixo",
    grade: [
        "................",
        "...........111..",
        "..........11521.",
        "........11d4321.",
        ".......11dca321.",
        ".......1dccb121.",
        "......1dccb121..",
        ".....1dcbb121...",
        "....1dcb1121....",
        "...1dcb1221.....",
        "..11c1221.......",
        ".11b3221........",
        ".1c3211.........",
        ".1211...........",
        ".11.............",
        "................",
    ],
    materiais: [Material::Ferro, Material::Aco, Material::Aco, Material::Aco],
};

pub const ICONE_CORREIA: IconeProprio = IconeProprio {
    id: "correia",
    grade: [
        "................",
        ".......111111...",
        ".....11544411...",
        "....14444443321.",
        "...14415...321..",
        "..14415....321..",
        "..1435.....221..",
        ".1441.....221...",
        ".144.....3221...",
        ".132....3221....",
        ".132...3221.....",
        ".132122221......",
        "..12222111......",
        "...11111........",
        "................",
        "................",
    ],
    materiais: [Material::Borracha, Material::Borracha, Material::Borracha, Material::Borracha],
};

pub const ICONE_RODA_DAGUA: IconeProprio = IconeProprio {
    id: "roda_dagua",
    grade: [
        "................",
        ".......22.......",
        "....22255211....",
        "...23..44..11...",
        "..2344.44.3311..",
        "..2.44444333.1..",
        "..2..44dd33..1..",
        ".25444dddb32221.",
        ".25444ddbb22221.",
        "..2..33bb22..1..",
        "..1.33332222.1..",
        "..1133.22.2211..",
        "...11..22..11...",
        "....11122111....",
        ".......11.......",
        "................",
    ],
    materiais: [Material::Madeira, Material::Ferro, Material::Ferro, Material::Ferro],
};

pub const ICONE_MANIVELA: IconeProprio = IconeProprio {
    id: "manivela",
    grade: [
        "................",
        "..11111.........",
        ".1144321........",
        ".1544321........",
        ".1443221........",
        "..113211........",
        "...1431.........",
        "...1431.........",
        "...1431.........",
        "...143211111....",
        "...1433333221...",
        "...1222222231...",
        "....1111112cda..",
        "..........addca.",
        "..........abbba.",
        "................",
    ],
    materiais: [Material::Ferro, Material::Madeira, Material::Madeira, Material::Madeira],
};

pub const ICONE_PLACA: IconeProprio = IconeProprio {
    id: "placa",
    grade: [
        "................",
        "........1111111.",
        ".....1155555541.",
        "...115544444431.",
        ".11544444444331.",
        ".15444434443331.",
        ".14444334433331.",
        ".14133344333321.",
        ".14433343333221.",
        ".14333333332221.",
        ".13333333322211.",
        ".122222222111...",
        ".1111111111.....",
        "................",
        "................",
        "................",
    ],
    materiais: [Material::Aco, Material::Aco, Material::Aco, Material::Aco],
};

pub const ICONE_BOBINA: IconeProprio = IconeProprio {
    id: "bobina",
    grade: [
        "................",
        "...aaa..........",
        "..adcba.........",
        ".adccbaaaaa.....",
        ".adbe4e4e4bdca..",
        ".adbe5e4e4bdcba.",
        ".acbe5e4e4bdcba.",
        ".acbe4e3e3bccba.",
        ".acbe3e3e3bccba.",
        ".abbe3e3e3bbcba.",
        ".abbe2e2e2bbba..",
        "..abbbaaaaa..31.",
        "...aaa.....131..",
        "...........131..",
        "..........141...",
        "................",
    ],
    materiais: [Material::Cobre, Material::Ferro, Material::Ferro, Material::Ferro],
};

pub const ICONE_CONDUITE: IconeProprio = IconeProprio {
    id: "conduite",
    grade: [
        "................",
        "..........fffff.",
        ".........fihhgf.",
        ".........fiijhg.",
        ".........fhfhff.",
        ".........14e21..",
        "........14e21...",
        ".......14e21....",
        "......14d21.....",
        ".....14d21......",
        "....14c21.......",
        "...14c21........",
        "..fhfhff........",
        "..figghf........",
        "..ffffff........",
        "................",
    ],
    materiais: [Material::Ferro, Material::Energia, Material::Latao, Material::Latao],
};

pub const ICONE_TERMINAL: IconeProprio = IconeProprio {
    id: "terminal",
    grade: [
        "................",
        "...1111111111...",
        "..155444444441..",
        "..154111111341..",
        "..144acbcba341..",
        "..144abdda1341..",
        "..143abceb1341..",
        "..143abca11341..",
        "..143111111341..",
        "..143334433321..",
        "...1132222211...",
        "..144444333321..",
        ".154h3h33333221.",
        ".12222222222211.",
        "..111111111111..",
        "................",
    ],
    materiais: [Material::Ferro, Material::Energia, Material::Aco, Material::Aco],
};

pub const ICONE_MOTOR: IconeProprio = IconeProprio {
    id: "motor",
    grade: [
        "................",
        "...1111111111...",
        "..155444444441..",
        "..154433333321..",
        "..144111111321..",
        "..144111c11321..",
        "..14411cdc1321..",
        "..1441cdedc321..",
        "..14311cdc1321..",
        "..143111c11321..",
        "..143111111221..",
        "..143333322221..",
        "..123333222221..",
        ".11222111222111.",
        ".111111.1111111.",
        "................",
    ],
    materiais: [Material::Aco, Material::Cobre, Material::Cobre, Material::Cobre],
};

pub const ICONE_GERADOR: IconeProprio = IconeProprio {
    id: "gerador",
    grade: [
        "................",
        "...1111111111...",
        "..155444444441..",
        "..154433333321..",
        "..144111111321..",
        "..1441c111c321..",
        "..1441d1g1c321..",
        "..1441dc1hc321..",
        "..14311cdc1321..",
        "..143111f11321..",
        "..143111111221..",
        "..143333322221..",
        "..123333222221..",
        ".11222111222111.",
        ".111111.1111111.",
        "................",
    ],
    materiais: [Material::Aco, Material::Latao, Material::Energia, Material::Energia],
};

pub const ICONE_CONTROLADOR: IconeProprio = IconeProprio {
    id: "controlador",
    grade: [
        "................",
        "...1111111111...",
        "..155444444441..",
        "..154433333321..",
        "..144111111321..",
        "..1441h1111321..",
        "..1441d1111321..",
        "..1441dee11321..",
        "..143111d11321..",
        "..143111cdh321..",
        "..143111111221..",
        "..143333322221..",
        "..123333222221..",
        ".11222111222111.",
        ".111111.1111111.",
        "................",
    ],
    materiais: [Material::Aco, Material::Energia, Material::Latao, Material::Latao],
};

pub const ICONE_CELULA_DADOS: IconeProprio = IconeProprio {
    id: "celula_dados",
    grade: [
        "................",
        "...1111111111...",
        "..155444444441..",
        "..154433333321..",
        "..144111111321..",
        "..1441ebbbc321..",
        "..144111111321..",
        "..1441edcdc321..",
        "..14311111h321..",
        "..1431ecccd321..",
        "..143111111221..",
        "..143333322221..",
        "..123333222221..",
        ".11222111222111.",
        ".111111.1111111.",
        "................",
    ],
    materiais: [Material::Aco, Material::Latao, Material::Energia, Material::Energia],
};

// ---- itens próprios sem desenho do dot (mesma biblioteca) ----

/// Circuito básico: placa verde, chip de ferro, trilhas de latão.
pub const ICONE_CIRCUITO: IconeProprio = IconeProprio {
    id: "circuito",
    grade: [
        "................",
        "..111111111111..",
        ".15544443444421.",
        ".1543d443d43421.",
        ".1543dffffd3421.",
        ".154ddfjijfdd421",
        ".1543dfiijf3421.",
        ".1543dffffd3421.",
        ".1543d443d43421.",
        ".1543dd43dd3421.",
        ".15443444443421.",
        ".14333333333321.",
        "..111111111111..",
        "................",
        "................",
        "................",
    ],
    materiais: [Material::Circuito, Material::Latao, Material::Ferro, Material::Ferro],
};

/// Cabo de energia: tubo de borracha, núcleo condutor, conectores
/// de ferro nas pontas (tiers trocam o material do núcleo).
pub const ICONE_CABO: IconeProprio = IconeProprio {
    id: "cabo",
    grade: [
        "................",
        "..........fffff.",
        ".........fjjihf.",
        ".........fihhhf.",
        ".........ffhhff.",
        "........14521...",
        ".......14c21....",
        "......14c21.....",
        ".....14c21......",
        "....14c21.......",
        "...14c21........",
        "..ffhhff........",
        "..fihhhf........",
        "..fffff.........",
        "................",
        "................",
    ],
    materiais: [Material::Borracha, Material::Cobre, Material::Ferro, Material::Ferro],
};

/// Montinho de pó de minério (ferro/cobre/ouro trocam o material).
pub const ICONE_PO: IconeProprio = IconeProprio {
    id: "po",
    grade: [
        "................",
        "................",
        "................",
        ".......11.......",
        "...4..15441.....",
        ".....15443351...",
        "....1544333321..",
        "...15443333321..",
        "..1544333333221.",
        "..1433333333221.",
        ".14433333332221.",
        ".14333333332221.",
        ".11111111111111.",
        "................",
        "................",
        "................",
    ],
    materiais: [Material::Ferro, Material::Ferro, Material::Ferro, Material::Ferro],
};

/// Variante de tier/material do mesmo desenho (silhueta da família,
/// material muda — como placa de ferro/cobre/ouro no vanilla).
const fn variante(base: IconeProprio, id: &'static str, materiais: [Material; 4]) -> IconeProprio {
    IconeProprio { id, grade: base.grade, materiais }
}

pub const ICONE_PLACA_COBRE: IconeProprio = variante(
    ICONE_PLACA,
    "placa_cobre",
    [Material::Cobre, Material::Cobre, Material::Cobre, Material::Cobre],
);
pub const ICONE_PLACA_OURO: IconeProprio = variante(
    ICONE_PLACA,
    "placa_ouro",
    [Material::Latao, Material::Latao, Material::Latao, Material::Latao],
);
pub const ICONE_ENGRENAGEM_GRANDE: IconeProprio = variante(
    ICONE_ENGRENAGEM,
    "engrenagem_grande",
    [Material::Latao, Material::Madeira, Material::Madeira, Material::Madeira],
);
pub const ICONE_CELULA_4K: IconeProprio = variante(
    ICONE_CELULA_DADOS,
    "celula_4k",
    [Material::Aco, Material::Energia, Material::Latao, Material::Latao],
);
pub const ICONE_CELULA_16K: IconeProprio = variante(
    ICONE_CELULA_DADOS,
    "celula_16k",
    [Material::Aco, Material::Cobre, Material::Energia, Material::Energia],
);
pub const ICONE_CONDUITE_AVANCADO: IconeProprio = variante(
    ICONE_CONDUITE,
    "conduite_avancado",
    [Material::Ferro, Material::Latao, Material::Energia, Material::Energia],
);
pub const ICONE_CONDUITE_ELITE: IconeProprio = variante(
    ICONE_CONDUITE,
    "conduite_elite",
    [Material::Ferro, Material::Cobre, Material::Energia, Material::Energia],
);
pub const ICONE_CABO_MV: IconeProprio = variante(
    ICONE_CABO,
    "cabo_mv",
    [Material::Borracha, Material::Latao, Material::Ferro, Material::Ferro],
);
pub const ICONE_CABO_HV: IconeProprio = variante(
    ICONE_CABO,
    "cabo_hv",
    [Material::Borracha, Material::Energia, Material::Ferro, Material::Ferro],
);
pub const ICONE_PO_COBRE: IconeProprio = variante(
    ICONE_PO,
    "po_cobre",
    [Material::Cobre, Material::Cobre, Material::Cobre, Material::Cobre],
);
pub const ICONE_PO_OURO: IconeProprio = variante(
    ICONE_PO,
    "po_ouro",
    [Material::Latao, Material::Latao, Material::Latao, Material::Latao],
);

/// Todos os ícones planos próprios (folha de contato/testes).
pub const ICONES_PLANOS: &[IconeProprio] = &[
    ICONE_ENGRENAGEM,
    ICONE_ENGRENAGEM_GRANDE,
    ICONE_EIXO,
    ICONE_CORREIA,
    ICONE_RODA_DAGUA,
    ICONE_MANIVELA,
    ICONE_PLACA,
    ICONE_PLACA_COBRE,
    ICONE_PLACA_OURO,
    ICONE_BOBINA,
    ICONE_CONDUITE,
    ICONE_CONDUITE_AVANCADO,
    ICONE_CONDUITE_ELITE,
    ICONE_CABO,
    ICONE_CABO_MV,
    ICONE_CABO_HV,
    ICONE_CIRCUITO,
    ICONE_CELULA_DADOS,
    ICONE_CELULA_4K,
    ICONE_CELULA_16K,
    ICONE_PO,
    ICONE_PO_COBRE,
    ICONE_PO_OURO,
];

const ICONE_VARA_PESCA: IconeProprio = IconeProprio {
    id: "vara_de_pesca",
    grade: [
        "................",
        ".............ad.",
        "............35c.",
        "...........35.c.",
        "..........35..c.",
        ".........35...c.",
        "........35....c.",
        ".......35.....c.",
        "......35.....fif",
        ".....35.......g.",
        "....35..........",
        "...35...........",
        "..1b............",
        ".1da............",
        "15a.............",
        "................",
    ],
    materiais: [Material::Madeira, Material::Ferro, Material::Cobre, Material::Aco],
};
const ICONE_BACALHAU_CRU: IconeProprio = IconeProprio {
    id: "bacalhau_cru",
    grade: [
        "................",
        "................",
        "........g.......",
        ".......gh.......",
        "......gghhg.....",
        ".a..gghiiihg....",
        ".abgghiiiiihg...",
        "..bggiiiidiiga..",
        "..bggiiiiiihga..",
        ".abgghiiiihga...",
        "..a..gghhg......",
        ".......hg.......",
        "........g.......",
        "................",
        "................",
        "................",
    ],
    materiais: [Material::Madeira, Material::Ferro, Material::Aco, Material::Latao],
};
const ICONE_BACALHAU_ASSADO: IconeProprio = IconeProprio {
    id: "bacalhau_assado",
    grade: [
        "................",
        "................",
        "........2.......",
        ".......23.......",
        "......22332.....",
        ".a..22344432....",
        ".ab2234444432...",
        "..b224444d442a..",
        "..b2244444432a..",
        ".ab223444432a...",
        "..a..22332......",
        ".......32.......",
        "........2.......",
        "................",
        "................",
        "................",
    ],
    materiais: [Material::Latao, Material::Ferro, Material::Cobre, Material::Aco],
};

/// Ícone plano próprio pelo nome interno do item (`ItemDef::name`,
/// minúsculo sem acento). `None` = item vanilla ou máquina colocável
/// (máquina vai de miniatura 3D, ver [`maquina_do_nome`]).
const ICONE_TESOURA: IconeProprio = IconeProprio {
    id: "tesoura",
    grade: [
        "................",
        "............c...",
        "...........cd...",
        "..........cdd...",
        ".........cdd....",
        "........cdd.....",
        "...c....ddd.....",
        "..cdc..edd......",
        "..d.dcebc.......",
        "..cdcddca.......",
        "...cddcce.......",
        "....c..cdc......",
        "......cd.dc.....",
        "......cddc......",
        ".......cc.......",
        "................",
    ],
    materiais: [Material::Madeira, Material::Ferro, Material::Cobre, Material::Aco],
};


pub fn icone_plano_do_nome(name: &str) -> Option<IconeProprio> {
    Some(match name {
        "tesoura" => ICONE_TESOURA,
        "vara de pesca" => ICONE_VARA_PESCA,
        "bacalhau cru" => ICONE_BACALHAU_CRU,
        "bacalhau assado" => ICONE_BACALHAU_ASSADO,
        "engrenagem" => ICONE_ENGRENAGEM,
        "engrenagem grande" => ICONE_ENGRENAGEM_GRANDE,
        "eixo" => ICONE_EIXO,
        "correia transportadora" => ICONE_CORREIA,
        "roda dagua" => ICONE_RODA_DAGUA,
        "manivela" => ICONE_MANIVELA,
        "placa de ferro" => ICONE_PLACA,
        "placa de cobre" => ICONE_PLACA_COBRE,
        "placa de ouro" => ICONE_PLACA_OURO,
        "fio de cobre" => ICONE_BOBINA,
        "conduite basico" => ICONE_CONDUITE,
        "conduite avancado" => ICONE_CONDUITE_AVANCADO,
        "conduite elite" => ICONE_CONDUITE_ELITE,
        "cabo de baixa voltagem" => ICONE_CABO,
        "cabo de media voltagem" => ICONE_CABO_MV,
        "cabo de alta voltagem" => ICONE_CABO_HV,
        "circuito basico" => ICONE_CIRCUITO,
        "celula de armazenamento 1k" => ICONE_CELULA_DADOS,
        "celula de armazenamento 4k" => ICONE_CELULA_4K,
        "celula de armazenamento 16k" => ICONE_CELULA_16K,
        "po de ferro" => ICONE_PO,
        "po de cobre" => ICONE_PO_COBRE,
        "po de ouro" => ICONE_PO_OURO,
        _ => return None,
    })
}

// ---- máquinas colocáveis: carcaça comum + mecanismo frontal ----

/// Máquina da família: glifo frontal 8×8 (mesma legenda de símbolos;
/// `.` = painel escuro da carcaça). Motor/gerador/controlador/
/// terminal usam o mecanismo dos desenhos do dot; as demais foram
/// desenhadas aqui — a geometria do glifo muda, não só a cor.
#[derive(Clone, Copy, Debug)]
pub struct Maquina {
    pub id: &'static str,
    pub glifo: [&'static str; 8],
    pub materiais: [Material; 4],
    /// Cor de acento da família (faixa no topo/lateral do ícone e
    /// luz de status da frente): diferencia máquinas de relance no
    /// slot, onde o glifo sozinho lia igual (captura pós-v12).
    pub acento: Material,
}

pub const MAQUINAS: &[Maquina] = &[
    Maquina {
        id: "motor",
        glifo: [
            "..dddd..", ".deeeed.", "de....ed", "de.cc.ed", "de.cc.ed", "de....ed", ".deeeed.", "..dddd..",
        ],
        materiais: [Material::Aco, Material::Cobre, Material::Cobre, Material::Cobre],
        acento: Material::Cobre,
    },
    Maquina {
        id: "gerador",
        glifo: [
            "...cc...", "..cddc..", "..cddc..", ".cddddc.", ".cdeedc.", "cddeeddc", ".cccccc.", "..cccc..",
        ],
        materiais: [Material::Aco, Material::Latao, Material::Energia, Material::Energia],
        acento: Material::Energia,
    },
    Maquina {
        id: "controlador",
        glifo: [
            "h..hh..h", ".h....h.", "..hhhh..", "h.hiih.h", "h.hiih.h", "..hhhh..", ".h....h.", "h..hh..h",
        ],
        materiais: [Material::Aco, Material::Latao, Material::Energia, Material::Energia],
        acento: Material::Circuito,
    },
    Maquina {
        id: "terminal",
        glifo: [
            "cccccccc", "cddddddc", "cd....dc", "cd.cc.dc", "cd....dc", "cddddddc", "cccccccc", "...cc...",
        ],
        materiais: [Material::Ferro, Material::Energia, Material::Aco, Material::Aco],
        acento: Material::Energia,
    },
    Maquina {
        id: "bateria",
        glifo: [
            "..cccc..", ".cddddc.", "cd.ee.dc", "cd.e..dc", "cd.ee.dc", "cd..e.dc", ".cddddc.", "..cccc..",
        ],
        materiais: [Material::Ferro, Material::Energia, Material::Energia, Material::Energia],
        acento: Material::Circuito,
    },
    Maquina {
        id: "triturador",
        glifo: [
            "d.d..d.d", "dd.dd.dd", ".eeeeee.", "..e..e..", ".e....e.", "e......e", "ee....ee", ".eeeeee.",
        ],
        materiais: [Material::Ferro, Material::Aco, Material::Aco, Material::Aco],
        acento: Material::Aco,
    },
    Maquina {
        id: "fornalha_eletrica",
        glifo: [
            "cccccccc", "c......c", "c.hhhh.c", "c.hiih.c", "c.hiih.c", "c.hhhh.c", "c......c", "cccccccc",
        ],
        materiais: [Material::Ferro, Material::Cobre, Material::Energia, Material::Energia],
        acento: Material::Cobre,
    },
    Maquina {
        id: "compressor",
        glifo: [
            "...dd...", "...dd...", "..dddd..", ".dddddd.", ".d....d.", ".d.ee.d.", ".deeeed.", ".dddddd.",
        ],
        materiais: [Material::Aco, Material::Ferro, Material::Ferro, Material::Ferro],
        acento: Material::Ferro,
    },
    Maquina {
        id: "drive",
        glifo: [
            "hhhhhhhh", "h......h", "hhhhhhhh", "h..ii..h", "hhhhhhhh", "h......h", "hhhhhhhh", "........",
        ],
        materiais: [Material::Ferro, Material::Aco, Material::Latao, Material::Latao],
        acento: Material::Latao,
    },
    Maquina {
        id: "interface",
        glifo: [
            "c.c..c.c", "........", ".cccccc.", "c.c..c.c", ".cccccc.", "........", "c.c..c.c", "........",
        ],
        materiais: [Material::Ferro, Material::Energia, Material::Energia, Material::Energia],
        acento: Material::Energia,
    },
    Maquina {
        id: "cpu",
        glifo: [
            ".c.c.c..", ".cccccc.", "cc....cc", "c.c..c.c", "c.c..c.c", "cc....cc", ".cccccc.", ".c.c.c..",
        ],
        materiais: [Material::Ferro, Material::Energia, Material::Energia, Material::Energia],
        acento: Material::Circuito,
    },
    Maquina {
        id: "caixa_transmissao",
        glifo: [
            "cc....hh", "c.cc.hhh", "cc..ch.h", ".cc.hh..", "..hh.cc.", ".h.ccccc", "hhh.c.cc", "hh....cc",
        ],
        materiais: [Material::Ferro, Material::Latao, Material::Madeira, Material::Madeira],
        acento: Material::Madeira,
    },
    Maquina {
        id: "moedor",
        glifo: [
            "..cccc..", ".cddddc.", "cddddddc", "cdd..ddc", "cdd..ddc", "cddddddc", ".cddddc.", "..cccc..",
        ],
        materiais: [Material::Ferro, Material::Madeira, Material::Aco, Material::Aco],
        acento: Material::Madeira,
    },
    Maquina {
        id: "prensa",
        glifo: [
            "...dd...", "...dd...", ".dddddd.", ".deeeed.", "........", "..hhhh..", ".hhhhhh.", "........",
        ],
        materiais: [Material::Ferro, Material::Ferro, Material::Cobre, Material::Cobre],
        acento: Material::Cobre,
    },
    Maquina {
        id: "misturador",
        glifo: [
            "c......c", "c..cc..c", "c..cc..c", "c.cccc.c", "c..cc..c", "c..cc..c", "c......c", "cccccccc",
        ],
        materiais: [Material::Ferro, Material::Energia, Material::Energia, Material::Energia],
        acento: Material::Circuito,
    },
    Maquina {
        id: "serraria",
        glifo: [
            ".c.cc.c.", "ccddddcc", "cd....dc", "c.d..d.c", "c.d..d.c", "cd....dc", "ccddddcc", ".hhhhhh.",
        ],
        materiais: [Material::Ferro, Material::Aco, Material::Madeira, Material::Madeira],
        acento: Material::Ferro,
    },
];

/// Máquina pelo nome interno do item (tiers MV compartilham a
/// carcaça/glifo — a diferença de tier é elétrica, não visual).
pub fn maquina_do_nome(name: &str) -> Option<&'static Maquina> {
    let id = if name.starts_with("gerador") {
        "gerador"
    } else if name.starts_with("bateria") {
        "bateria"
    } else if name.starts_with("triturador") {
        "triturador"
    } else if name.starts_with("fornalha eletrica") {
        "fornalha_eletrica"
    } else if name.starts_with("compressor") {
        "compressor"
    } else if name.starts_with("controlador") {
        "controlador"
    } else if name.starts_with("drive") {
        "drive"
    } else if name.starts_with("terminal") {
        "terminal"
    } else if name.starts_with("interface") {
        "interface"
    } else if name.starts_with("cpu") {
        "cpu"
    } else if name.starts_with("motor") {
        "motor"
    } else if name.starts_with("caixa de transmissao") {
        "caixa_transmissao"
    } else if name.starts_with("moedor") {
        "moedor"
    } else if name.starts_with("prensa") {
        "prensa"
    } else if name.starts_with("misturador") {
        "misturador"
    } else if name.starts_with("serraria") {
        "serraria"
    } else {
        return None;
    };
    MAQUINAS.iter().find(|m| m.id == id)
}

/// Frente 16×16 da máquina: carcaça comum da família (aço, bevel
/// superior-esquerdo, painel escuro, parafusos, luz de status) com o
/// glifo do mecanismo no centro. É a mesma imagem da face frontal do
/// bloco no mundo (`texture.rs`) e da miniatura no inventário.
pub fn machine_front_pixels(maquina: &Maquina) -> [[u8; 4]; 256] {
    let aco = Material::Aco;
    let ferro = Material::Ferro;
    let mut out = [[0u8; 4]; 256];
    for y in 0..16i32 {
        for x in 0..16i32 {
            let px = if x == 0 || y == 0 || x == 15 || y == 15 {
                aco.tone(1) // contorno cromático
            } else if y == 1 || x == 1 {
                aco.tone(5) // luz superior-esquerda
            } else if y == 14 || x == 14 {
                aco.tone(2) // sombra inferior-direita
            } else if (2..=13).contains(&x) && (2..=13).contains(&y) {
                ferro.tone(1) // painel embutido
            } else {
                aco.tone(3)
            };
            out[(y * 16 + x) as usize] = px;
        }
    }
    // Glifo 8×8 ampliado para 12×12 no painel (x/y 2..=13): em
    // slot de inventário o mecanismo precisa ler, não virar mancha.
    // Amostragem nearest determinística (8 -> 12).
    for gy in 0..12usize {
        let row = maquina.glifo[gy * 8 / 12];
        for gx in 0..12usize {
            let ch = row.chars().nth(gx * 8 / 12).unwrap_or('.');
            if let Some(px) = symbol_pixel(ch, &maquina.materiais) {
                out[(gy + 2) * 16 + gx + 2] = px;
            }
        }
    }
    // Faixa de acento da família na borda superior + luz de status
    // na mesma cor: a máquina se reconhece pela cor antes do glifo.
    for x in 3..7 {
        out[16 + x] = maquina.acento.tone(3);
    }
    out[14 * 16 + 7] = maquina.acento.tone(4);
    out[14 * 16 + 8] = maquina.acento.tone(3);
    out
}

/// Textura diagnóstica UV_DEBUG 16×16, assimétrica de propósito:
/// cantos de cores distintas (TL vermelho, TR verde, BL azul,
/// BR amarelo), seta apontando para cima-direita, diagonal e um
/// furo transparente interno — qualquer espelhamento, rotação,
/// esticamento ou furo sumindo aparece na hora no viewmodel.
pub fn uv_debug_pixels() -> [[u8; 4]; 256] {
    let mut out = [[0u8; 4]; 256];
    for y in 0..16usize {
        for x in 0..16usize {
            let mut px = match (x < 8, y < 8) {
                (true, true) => [200, 60, 60, 255],
                (false, true) => [60, 200, 90, 255],
                (true, false) => [60, 90, 220, 255],
                (false, false) => [230, 200, 60, 255],
            };
            // Grade fina a cada 4 px (mede esticamento).
            if x % 4 == 0 || y % 4 == 0 {
                px = [px[0] / 2, px[1] / 2, px[2] / 2, 255];
            }
            // Diagonal principal branca.
            if x == y {
                px = [255, 255, 255, 255];
            }
            out[y * 16 + x] = px;
        }
    }
    // Cantos sólidos 3×3 nas cores puras (orientação inequívoca).
    for (cx, cy, color) in [
        (0usize, 0usize, [255, 0, 0, 255]),
        (13, 0, [0, 255, 0, 255]),
        (0, 13, [0, 0, 255, 255]),
        (13, 13, [255, 255, 0, 255]),
    ] {
        for dy in 0..3 {
            for dx in 0..3 {
                out[(cy + dy) * 16 + cx + dx] = color;
            }
        }
    }
    // Furo interno 2×2 (extrusão tem que gerar parede interna).
    for dy in 0..2 {
        for dx in 0..2 {
            out[(4 + dy) * 16 + 11 + dx] = [0, 0, 0, 0];
        }
    }
    out
}

/// Métricas de silhueta para a rubrica/testes: pixels opacos,
/// caixa envolvente (largura, altura) e furos internos (regiões
/// transparentes cercadas), por flood fill a partir da borda.
pub fn silhouette_metrics(mask: &[bool; 256]) -> (usize, usize, usize, usize) {
    let opaque = mask.iter().filter(|&&m| m).count();
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (16usize, 16usize, 0usize, 0usize);
    for y in 0..16 {
        for x in 0..16 {
            if mask[y * 16 + x] {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    let (w, h) = if opaque == 0 {
        (0, 0)
    } else {
        (max_x - min_x + 1, max_y - min_y + 1)
    };
    // Fundo alcançável a partir da borda; o resto transparente é furo.
    let mut seen = [false; 256];
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for i in 0..16 {
        for (x, y) in [(i, 0), (i, 15), (0, i), (15, i)] {
            if !mask[y * 16 + x] && !seen[y * 16 + x] {
                seen[y * 16 + x] = true;
                stack.push((x, y));
            }
        }
    }
    while let Some((x, y)) = stack.pop() {
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx < 16 && ny < 16 && !mask[ny * 16 + nx] && !seen[ny * 16 + nx] {
                seen[ny * 16 + nx] = true;
                stack.push((nx, ny));
            }
        }
    }
    let mut holes = 0usize;
    let mut counted = [false; 256];
    for y in 0..16 {
        for x in 0..16 {
            if mask[y * 16 + x] || seen[y * 16 + x] || counted[y * 16 + x] {
                continue;
            }
            holes += 1;
            let mut s = vec![(x, y)];
            counted[y * 16 + x] = true;
            while let Some((cx, cy)) = s.pop() {
                for (nx, ny) in [
                    (cx.wrapping_sub(1), cy),
                    (cx + 1, cy),
                    (cx, cy.wrapping_sub(1)),
                    (cx, cy + 1),
                ] {
                    if nx < 16 && ny < 16 && !mask[ny * 16 + nx] && !counted[ny * 16 + nx] {
                        counted[ny * 16 + nx] = true;
                        s.push((nx, ny));
                    }
                }
            }
        }
    }
    (opaque, w, h, holes)
}
