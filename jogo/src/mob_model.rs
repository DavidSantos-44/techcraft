//! Modelos de mob por caixas com UV de folha, estilo vanilla.
//!
//! Princípio do David (2026-12-12): "pega oq dá e adapta oq não dá".
//! Modelo de entidade do Java NÃO é arquivo no .jar (bloco/item são
//! JSON; entidade é código: caixas com dimensões, pivôs e offsets UV
//! numa folha `entity/...`). Então o caminho é este: sistema nosso de
//! caixas estilo vanilla — cada parte é uma caixa (dimensões em px,
//! 16px = 1 bloco) com pivô/rotação e offset UV na folha do pacote
//! dele, desdobramento UV padrão de caixa — e cada mob definido com
//! as dimensões/pivôs/offsets clássicos. Resultado igual ao modelo
//! "pronto do Java", código nosso, textura lida em runtime do arquivo
//! dele (nada embutido; sem pacote, folha procedural nossa no mesmo
//! layout, gerada em `procedural_sheet`).
//!
//! Por que a rodada anterior ainda saiu bugada nas fotos dele: cada
//! face amostava um TILE inteiro recortado da folha (rosto esticado
//! na caixa inteira, olhos baixos, corpo e cabeça fundidos). Agora
//! cada face amostra o retângulo exato dela na folha.
//!
//! Convenções: frente = -Z local, origem no chão sob o centro.
//! Folha de entidade mora numa camada extra do atlas (64×64; folha
//! 64×32/128×128 é esticada/reduzida para a camada e o UV normaliza
//! pelo tamanho da folha, então o retângulo continua exato).

use crate::anim::MobPose;
use crate::math::Vec3;
use crate::mobs::{MobKind, MobState};
use crate::texture as tex;
use crate::village::Profession;

/// Folhas de entidade (uma camada do atlas cada, depois das
/// variantes de tile). A ordem é o índice da camada.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntitySheet {
    Pig,
    Sheep,
    SheepFur,
    Rabbit,
    Zombie,
    PigZombie,
    VillagerNone,
    VillagerFarmer,
    VillagerSmith,
    VillagerLibrarian,
    VillagerCleric,
    Golem,
    Enderman,
    Spider,
    Blaze,
    Ghast,
    WitherSkeleton,
    /// Dragão do vazio (folha 256×256 do pacote dele, com a folha
    /// de olhos composta por cima; sem pacote, procedural).
    Dragon,
    /// Chefe wither (64×64) e variantes clássicas: armadura
    /// (abaixo de meia vida) e invulnerável (carregando ao nascer).
    WitherBoss,
    WitherArmor,
    WitherInvulnerable,
    /// Cama (entity/bed/red, 64×64): colchão com travesseiro/
    /// cobertor e pés, modelo de caixa estilo vanilla.
    Bed,
    /// Baú (entity/chest/normal, 64×64): tampa, corpo e fecho.
    Chest,
    /// Cristal do fim (entity/end_crystal/end_crystal, 128×64):
    /// vidro externo, núcleo interno e base.
    EndCrystal,
    /// Vaca (folha clássica 64×32).
    Cow,
    /// Galinha, folha 64×32.
    Chicken,
    Skeleton,
    Creeper,
    EnderChest,
    Squid,GlowSquid,SignOak,Bee,BeeNectar,BeeAngry,BeeAngryNectar,HangingSignOak,ArmorStand,MooshroomRed,MooshroomBrown,WolfWild,WolfTame,WolfAngry,Armadillo,Salmon,WitchBody,WitchHat,Pufferfish,TropicalA,TropicalB,Slime,MagmaCube,Husk,CaveSpider,StrayBody,StrayClothing,
}

pub const ENTITY_SHEET_COUNT: u32 = 56;

impl EntitySheet {
    pub const ALL: [EntitySheet; ENTITY_SHEET_COUNT as usize] = [
        EntitySheet::Pig,
        EntitySheet::Sheep,
        EntitySheet::SheepFur,
        EntitySheet::Rabbit,
        EntitySheet::Zombie,
        EntitySheet::PigZombie,
        EntitySheet::VillagerNone,
        EntitySheet::VillagerFarmer,
        EntitySheet::VillagerSmith,
        EntitySheet::VillagerLibrarian,
        EntitySheet::VillagerCleric,
        EntitySheet::Golem,
        EntitySheet::Enderman,
        EntitySheet::Spider,
        EntitySheet::Blaze,
        EntitySheet::Ghast,
        EntitySheet::WitherSkeleton,
        EntitySheet::Dragon,
        EntitySheet::WitherBoss,
        EntitySheet::WitherArmor,
        EntitySheet::WitherInvulnerable,
        EntitySheet::Bed,
        EntitySheet::Chest,
        EntitySheet::EndCrystal,
        EntitySheet::Cow,
        EntitySheet::Chicken,
        EntitySheet::Skeleton,
        EntitySheet::Creeper,
        EntitySheet::EnderChest,EntitySheet::Squid,EntitySheet::GlowSquid,EntitySheet::SignOak,EntitySheet::Bee,EntitySheet::BeeNectar,EntitySheet::BeeAngry,EntitySheet::BeeAngryNectar,EntitySheet::HangingSignOak,EntitySheet::ArmorStand,EntitySheet::MooshroomRed,EntitySheet::MooshroomBrown,EntitySheet::WolfWild,EntitySheet::WolfTame,EntitySheet::WolfAngry,EntitySheet::Armadillo,EntitySheet::Salmon,EntitySheet::WitchBody,EntitySheet::WitchHat,EntitySheet::Pufferfish,EntitySheet::TropicalA,EntitySheet::TropicalB,EntitySheet::Slime,EntitySheet::MagmaCube,EntitySheet::Husk,EntitySheet::CaveSpider,EntitySheet::StrayBody,EntitySheet::StrayClothing,
    ];

    /// Tamanho clássico da folha em px (UV normaliza por ele; pacote
    /// em resolução maior mantém o mesmo layout proporcional).
    pub fn size(self) -> (f32, f32) {
        use EntitySheet::*;
        match self {
            Chicken | Cow | Pig | Sheep | SheepFur | Rabbit | Enderman | Spider | Blaze | Ghast
            | WitherSkeleton | Skeleton | Creeper | Squid | GlowSquid | SignOak | HangingSignOak | MooshroomRed | MooshroomBrown | WolfWild | WolfTame | WolfAngry | Slime | MagmaCube | CaveSpider | StrayBody | StrayClothing => (64.0, 32.0),
            // Golem: folha clássica 128x128 REEMPACOTADA em 64x64
            // (ver GOLEM_REPACK) — UV normaliza pelo destino.
            Golem => (64.0, 64.0),
            Bee|BeeNectar|BeeAngry|BeeAngryNectar=>(64.,64.),
            Salmon|Pufferfish|TropicalA|TropicalB=>(32.,32.),
            EndCrystal => (128.0, 64.0),
            Dragon => (256.0, 256.0),
            _ => (64.0, 64.0),
        }
    }

    /// Camada do atlas onde a folha mora.
    pub fn layer(self) -> u16 {
        if self==Self::Slime {tex::TILE_SLIME_SHEET}
        else if self==Self::MagmaCube{tex::TILE_MAGMA_CUBE_SHEET}
        else if self==Self::Husk{tex::TILE_HUSK_SHEET}
        else if self==Self::CaveSpider{tex::TILE_CAVE_SPIDER_SHEET}
        else if self==Self::StrayBody{tex::TILE_STRAY_BODY}
        else if self==Self::StrayClothing{tex::TILE_STRAY_CLOTHING}
        else if self==Self::WitchBody {tex::TILE_WITCH_BODY}
        else if self==Self::WitchHat {tex::TILE_WITCH_HAT}
        else if let Some(i)=[Self::WolfWild,Self::WolfTame,Self::WolfAngry].iter().position(|&x|x==self){tex::TILE_WOLF_SHEET+i as u16}
        else if self==Self::Armadillo{tex::TILE_ARMADILLO_SHEET}
        else if self==Self::Salmon{tex::TILE_SALMON_SHEET}
        else if self==Self::Pufferfish{tex::TILE_PUFFERFISH_SHEET}
        else if self==Self::TropicalA{tex::TILE_TROPICAL_A}
        else if self==Self::TropicalB{tex::TILE_TROPICAL_B}
        else if self==Self::Squid{tex::TILE_SQUID_SHEET}
        else if self==Self::GlowSquid{tex::TILE_GLOW_SQUID_SHEET}
        else if self==Self::SignOak{tex::TILE_OAK_SIGN_SHEET}
        else if self==Self::HangingSignOak{tex::TILE_HANGING_OAK_SHEET}
        else if self==Self::ArmorStand{tex::TILE_ARMOR_STAND_SHEET}
        else if self==Self::MooshroomRed{tex::TILE_MOOSHROOM_RED_SHEET}
        else if self==Self::MooshroomBrown{tex::TILE_MOOSHROOM_BROWN_SHEET}
        else if let Some(i)=[Self::Bee,Self::BeeNectar,Self::BeeAngry,Self::BeeAngryNectar].iter().position(|&x|x==self){
            tex::TILE_BEE_SHEET+i as u16
        }else if self == Self::EnderChest {

            tex::TILE_ENDER_CHEST_SHEET
        } else if self == Self::Creeper {
            tex::TILE_BONE_MEAL + 1
        } else {
            (tex::TILE_COUNT + self as u32) as u16 + u16::from(self == Self::Skeleton)
        }
    }
}

/// Reempacotamento da folha do golem (correção pós-v12).
///
/// Causa raiz do golem deformado na captura do David: a folha
/// clássica é 128×128, mas cada folha de entidade mora numa camada
/// de atlas de 64×64 — a folha era reduzida por vizinho mais próximo
/// (amostrando só os pixels ímpares) e ainda recortada pela margem
/// de meio texel de cada face. A frente da cabeça (8×10 px) virava
/// 4×5 texels esticados (olhos em blocos), a trepadeira fina de 1 px
/// virava mancha verde/amarela sólida nas pernas/torso e o braço
/// (4 px de largura) perdia metade da face.
///
/// Os retângulos realmente usados somam menos que 64×64, então em
/// vez de reduzir a folha, copiamos cada retângulo 1:1 para uma
/// posição empacotada na camada: nenhum texel se perde e o UV das
/// partes aponta para o destino. `(origem na folha 128, destino na
/// camada 64, largura, altura)` — largura = 2·profundidade +
/// 2·largura da caixa, altura = profundidade + altura da caixa.
pub const GOLEM_REPACK: [([usize; 2], [usize; 2], usize, usize); 5] = [
    ([60, 0], [0, 0], 20, 36),   // braço 4×30×6
    ([0, 0], [32, 0], 32, 18),   // cabeça 8×10×8
    ([37, 0], [20, 18], 22, 21), // perna 6×16×5
    ([24, 0], [44, 18], 8, 6),   // nariz 2×4×2
    ([0, 40], [0, 41], 58, 23),  // torso 18×12×11
];

/// Copia os retângulos de [`GOLEM_REPACK`] de uma folha 128×128
/// RGBA (arquivo do David, lido em runtime) para a camada 64×64 do
/// atlas, pixel a pixel. Folha de outro tamanho devolve camada
/// transparente (quem chama escala para 128 antes).
pub fn repack_golem_sheet(folha128: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; 64 * 64 * 4];
    if folha128.len() < 128 * 128 * 4 {
        return out;
    }
    for ([sx, sy], [dx, dy], w, h) in GOLEM_REPACK {
        for y in 0..h {
            let src = ((sy + y) * 128 + sx) * 4;
            let dst = ((dy + y) * 64 + dx) * 4;
            out[dst..dst + w * 4].copy_from_slice(&folha128[src..src + w * 4]);
        }
    }
    out
}

/// Como uma parte é texturizada: tile inteiro (espada, chapéu de
/// palha) ou caixa UV numa folha de entidade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PartTex {
    Tile { side: u16, front: u16 },
    /// Planta cruzada de bloco sobre entidade, duas diagonais com verso.
    CrossPlant { tile:u16 },
    Sheet {
        sheet: EntitySheet,
        /// Offset UV em px da folha.
        uv: [f32; 2],
        /// Dimensões da caixa em px para o desdobramento (podem
        /// diferir da geometria quando há inflate, ex. lã).
        size: [f32; 3],
        /// Espelha o UV (membro esquerdo reusando o direito).
        mirror: bool,
    },
    /// Plano fino (membrana da asa do dragão): topo e fundo amostram
    /// o mesmo retângulo da folha (a forma vem do alfa do retângulo),
    /// para a membrana ler dos dois lados sem caixa grossa.
    Flat {
        sheet: EntitySheet,
        /// Retângulo [x, y, largura, altura] em px da folha.
        rect: [f32; 4],
        /// Espelha o U (asa esquerda reusando o retângulo da direita).
        mirror: bool,
    },
}

/// Detalhe desenhado na folha procedural (sem pacote).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    None,
    /// Olhos na face da frente.
    Eyes,
    /// Olhos + boca/focinho simples.
    Face,
    /// Narinas de focinho.
    Snout,
    /// Ruído forte (lã).
    Wool,
    /// Malhas de manchas na pelagem procedural bovina.
    CowHide,
    /// Camada (chapéu): na folha procedural só pinta o topo e uma
    /// faixa superior, para não tapar o rosto.
    Layer,
    /// Olhos + boca brilhantes na cor dada (chefes na folha
    /// procedural: roxo do dragão, branco do wither).
    GlowFace([u8; 3]),
}

/// Uma caixa do modelo, em coordenadas locais do mob (frente = -Z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MobPart {
    pub min: Vec3,
    pub max: Vec3,
    /// Tile legado (identificação/fallback de partes Tile).
    pub tile: u16,
    pub front_tile: u16,
    pub tex: PartTex,
    /// Cor base da folha procedural.
    pub paint: [u8; 3],
    pub feature: Feature,
    pub pivot: Vec3,
    /// Rotação X: positivo joga o que está abaixo do pivô para a
    /// frente (-Z) e levanta a frente da caixa.
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
}

/// Esqueleto da caixa fechada, compartilhado pelo ícone e pelo drop.
pub(crate) fn closed_shulker_box_parts() -> [MobPart; 2] {
    let part = |y0, y1, uv, height| MobPart {
        min: Vec3::new(-0.5, y0, -0.5), max: Vec3::new(0.5, y1, 0.5),
        tile: 0, front_tile: 0,
        // A folha tem 64×64, como a do baú; o chamador escolhe o atlas.
        tex: PartTex::Sheet { sheet: EntitySheet::Chest, uv, size: [16., height, 16.], mirror: false },
        paint: [255; 3], feature: Feature::None, pivot: Vec3::ZERO,
        pitch: 0., yaw: 0., roll: 0.,
    };
    [part(-0.5, 0., [0., 28.], 8.), part(-0.25, 0.5, [0., 0.], 12.)]
}

/// Sólido externo da caixa. Remove as faces internas e recorta o
/// trecho da base coberto pela tampa, sem esticar a textura lateral.
pub(crate) fn closed_shulker_box_outer_faces() -> impl Iterator<Item = MobFace> {
    let [base, lid] = closed_shulker_box_parts();
    let mut faces = part_faces(&base);
    for face in &mut faces[2..] {
        for i in 0..4 {
            let pos = face.corners[i];
            if pos.y != base.max.y { continue; }
            let j = face.corners.iter().position(|q| q.x == pos.x && q.z == pos.z && q.y == base.min.y)
                .expect("cada canto superior tem um inferior");
            let t = (lid.min.y - base.min.y) / (base.max.y - base.min.y);
            face.corners[i].y = lid.min.y;
            face.uvs[i] = std::array::from_fn(|uv| {
                face.uvs[j][uv] + t * (face.uvs[i][uv] - face.uvs[j][uv])
            });
        }
    }
    faces.into_iter().skip(1).chain(part_faces(&lid).into_iter().enumerate()
        .filter_map(|(i, f)| (i != 1).then_some(f)))
}

const PX: f32 = 1.0 / 16.0;

impl MobPart {
    fn new(min: Vec3, max: Vec3, tile: u16, front_tile: u16) -> Self {
        MobPart {
            min,
            max,
            tile,
            front_tile,
            tex: PartTex::Tile { side: tile, front: front_tile },
            paint: [160, 160, 160],
            feature: Feature::None,
            pivot: (min + max) * 0.5,
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
        }
    }

    /// Caixa por centro em X/Z, base em Y e dimensões, tudo em px.
    fn bx(cx: f32, y0: f32, cz: f32, w: f32, h: f32, d: f32, tile: u16, front: u16) -> Self {
        MobPart::new(
            Vec3::new((cx - w / 2.0) * PX, y0 * PX, (cz - d / 2.0) * PX),
            Vec3::new((cx + w / 2.0) * PX, (y0 + h) * PX, (cz + d / 2.0) * PX),
            tile,
            front,
        )
    }

    /// Textura de folha: offset UV + dimensões da caixa em px
    /// (iguais às da geometria, salvo inflate declarado à parte).
    fn sheet(
        mut self,
        sheet: EntitySheet,
        uv: [f32; 2],
        size: [f32; 3],
        mirror: bool,
        paint: [u8; 3],
        feature: Feature,
    ) -> Self {
        self.tex = PartTex::Sheet { sheet, uv, size, mirror };
        self.paint = paint;
        self.feature = feature;
        self
    }

    /// Membrana plana: retângulo da folha nos dois lados.
    fn flat(
        mut self,
        sheet: EntitySheet,
        rect: [f32; 4],
        mirror: bool,
        paint: [u8; 3],
    ) -> Self {
        self.tex = PartTex::Flat { sheet, rect, mirror };
        self.paint = paint;
        self.feature = Feature::None;
        self
    }

    /// Membro: pivô no topo-centro; swing positivo = para a frente.
    /// (A convenção anterior jogava o braço levantado para TRÁS — era
    /// o zumbi de braços abertos da foto do David.)
    fn limb(mut self, swing: f32) -> Self {
        self.pivot = Vec3::new(
            (self.min.x + self.max.x) / 2.0,
            self.max.y,
            (self.min.z + self.max.z) / 2.0,
        );
        self.pitch = swing;
        self
    }

    fn rotated(mut self, pivot: Vec3, pitch: f32, yaw: f32, roll: f32) -> Self {
        self.pivot = pivot;
        self.pitch = pitch;
        self.yaw = yaw;
        self.roll = roll;
        self
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }
    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }
    pub fn depth(&self) -> f32 {
        self.max.z - self.min.z
    }

    pub fn corners(&self) -> [Vec3; 8] {
        let mut out = [Vec3::ZERO; 8];
        for i in 0..8 {
            let p = Vec3::new(
                if i & 1 == 0 { self.min.x } else { self.max.x },
                if i & 2 == 0 { self.min.y } else { self.max.y },
                if i & 4 == 0 { self.min.z } else { self.max.z },
            );
            out[i] = self.pivot + rotate(p - self.pivot, self.pitch, self.yaw, self.roll);
        }
        out
    }
}

/// Rotação roll (Z) -> pitch (X) -> yaw (Y), frente = -Z.
pub fn rotate(v: Vec3, pitch: f32, yaw: f32, roll: f32) -> Vec3 {
    let (sr, cr) = roll.sin_cos();
    let v = Vec3::new(v.x * cr - v.y * sr, v.x * sr + v.y * cr, v.z);
    let (sp, cp) = pitch.sin_cos();
    let v = Vec3::new(v.x, v.y * cp - v.z * sp, v.y * sp + v.z * cp);
    let (sy, cy) = yaw.sin_cos();
    Vec3::new(v.x * cy + v.z * sy, v.y, -v.x * sy + v.z * cy)
}

/// Fallback de uso da vaca: a AABB física é curta e o modelo mostra
/// cabeça/focinho para fora dela. Usa as caixas animadas do desenhador,
/// sem ampliar colisão, dano ou alcance. Só roda no clique de uso.
#[cfg(feature = "render")]
pub(crate) fn ray_hit_cow_visible(
    mob: &crate::mobs::Mob,
    eye: Vec3,
    dir: Vec3,
    reach: f32,
    time: f32,
) -> Option<f32> {
    let distance = mob.pos - eye;
    if distance.dot(distance) > (reach + 2.0) * (reach + 2.0) {
        return None;
    }
    let speed = (mob.vel.x * mob.vel.x + mob.vel.z * mob.vel.z).sqrt();
    let mut params = MobModelParams::idle();
    params.pose = crate::anim::mob_pose_phase(time, mob.walk_phase, speed, mob.id, 0.0, None);
    params.state = mob.state;
    let scale = mob.visual_scale();
    let base = mob.pos + Vec3::new(0.0, params.pose.body_y * scale, 0.0);
    let (sin, cos) = mob.yaw.sin_cos();
    let unyaw = |v: Vec3| Vec3::new(v.x * cos - v.z * sin, v.y, v.x * sin + v.z * cos);
    let local_eye = unyaw(eye - base) * scale.recip();
    let local_dir = unyaw(dir) * scale.recip();
    let mut nearest = None;
    for part in mob_parts(MobKind::Cow, &params) {
        if !matches!(part.feature, Feature::CowHide | Feature::Face) { continue; }
        // Projeção nos eixos girados da caixa = rotação inversa.
        let axes = [
            rotate(Vec3::new(1.0, 0.0, 0.0), part.pitch, part.yaw, part.roll),
            rotate(Vec3::new(0.0, 1.0, 0.0), part.pitch, part.yaw, part.roll),
            rotate(Vec3::new(0.0, 0.0, 1.0), part.pitch, part.yaw, part.roll),
        ];
        let project = |v: Vec3| Vec3::new(v.dot(axes[0]), v.dot(axes[1]), v.dot(axes[2]));
        let box_origin = part.pivot + project(local_eye - part.pivot);
        if let Some(dist) = crate::mobs::ray_hit_box(
            crate::math::Aabb { min: part.min, max: part.max },
            box_origin, project(local_dir), nearest.unwrap_or(reach),
        ) {
            nearest = Some(dist);
        }
    }
    nearest
}

/// Retângulo UV de uma face no desdobramento padrão de caixa:
/// ```text
///         [topo][fundo]
///  [oeste][norte][leste][sul]
/// ```
/// `face`: 0 topo, 1 fundo, 2 norte/frente, 3 sul/trás, 4 oeste, 5 leste.
/// Devolve (x, y, largura, altura, espelhar_u) em px da folha.
pub fn box_uv_rect(
    uv: [f32; 2],
    size: [f32; 3],
    mirror: bool,
    face: usize,
) -> (f32, f32, f32, f32, bool) {
    let (u, v) = (uv[0], uv[1]);
    let (w, h, d) = (size[0], size[1], size[2]);
    let (x, y, rw, rh) = match face {
        0 => (u + d, v, w, d),
        1 => (u + d + w, v, w, d),
        4 => (u, v + d, d, h),
        2 => (u + d, v + d, w, h),
        5 => (u + d + w, v + d, d, h),
        _ => (u + d + w + d, v + d, w, h),
    };
    if mirror {
        // Oeste/leste trocam de retângulo e toda face espelha o U.
        let x = match face {
            4 => u + d + w,
            5 => u,
            _ => x,
        };
        (x, y, rw, rh, true)
    } else {
        (x, y, rw, rh, false)
    }
}

/// Uma face da caixa já girada: normal, cantos, camada do atlas,
/// UVs por canto e sombreamento clássico por face.
pub struct MobFace {
    pub normal: Vec3,
    pub corners: [Vec3; 4],
    /// Camada do atlas (tile ou folha de entidade).
    pub tile: u16,
    pub uvs: [[f32; 2]; 4],
    pub shade: f32,
}

// Candidato separado: só remove a Vec transitória das seis faces.
// O cálculo de cada face (incluindo UV de membrana degenerada) é
// compartilhado e a ordem continua a mesma.
#[cfg(all(test, feature="qa-entity-face-array"))]
thread_local!{
    static PART_FACES_DIRECT_ARRAY:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}
#[cfg(all(test, feature="qa-entity-face-array"))]
pub(crate) fn qa_face_array_replace(on:bool)->bool{
    PART_FACES_DIRECT_ARRAY.with(|v|v.replace(on))
}
#[inline]
pub(crate) fn part_faces_direct_array()->bool{
    #[cfg(all(test,feature="qa-entity-face-array"))]
    {PART_FACES_DIRECT_ARRAY.with(|v|v.get())}
    #[cfg(all(not(test),feature="qa-entity-face-array"))]
    {
        static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
        *ENABLED.get_or_init(||std::env::var_os("TECHCRAFT_ENTITY_FACE_ARRAY").as_deref()==Some(std::ffi::OsStr::new("1")))
    }
    #[cfg(not(feature="qa-entity-face-array"))]
    {false}
}
#[doc(hidden)]
pub fn qa_face_array_enabled()->bool{part_faces_direct_array()}
pub fn part_faces(part: &MobPart) -> [MobFace; 6] {
    let c = part.corners();
    if let PartTex::CrossPlant{tile}=part.tex{
        // Mesma textura e dois planos cruzados do meshing de plantas,
        // aqui acompanhando pose/rotação da entidade.
        let faces=[[0,2,7,5],[5,7,2,0],[4,6,3,1],[1,3,6,4],[0;4],[0;4]];
        let uvs=[[0.,1.],[0.,0.],[1.,0.],[1.,1.]];
        return std::array::from_fn(|i|{
            let corners=faces[i].map(|idx|c[idx]);
            let normal=if i<4{(corners[1]-corners[0]).cross(corners[2]-corners[0]).normalized()}else{Vec3::new(0.,1.,0.)};
            MobFace{normal,corners,tile,uvs,shade:if i<2{1.}else{0.86}}
        });
    }
    // Ordem: topo, fundo, frente (-Z), trás (+Z), oeste (-X), leste (+X).
    // Winding CCW visto de fora em TODAS as faces (pipeline do mundo
    // é FrontFace::Ccw + cull de costas): a normal geométrica dos
    // cantos tem que alinhar com a normal declarada. O fundo era
    // [4, 5, 1, 0] (cross +Y, invertido) e sumia na GPU — no corpo
    // deitado do quadrúpede (pitch 90°) ele vira a frente do corpo,
    // por isso porco/ovelha/coelho tinham face invisível na foto do
    // David (2026-12-12). Travado por teste de winding em
    // tests/modelos_mobs.rs e tests/telas_chefes.rs.
    let defs: [(Vec3, [usize; 4], f32); 6] = [
        // Contraste direcional estilo vanilla (topo cheio, laterais
        // ~0,62-0,68): o sombreamento anterior (0,74-0,88) lavava
        // as faces e achatava o volume — golem pálido na foto do
        // David (2026-12-12). Frente/trás 0,80, oeste 0,68, leste
        // 0,62, fundo 0,50.
        (Vec3::new(0.0, 1.0, 0.0), [2, 6, 7, 3], 1.0),
        (Vec3::new(0.0, -1.0, 0.0), [0, 1, 5, 4], 0.50),
        (Vec3::new(0.0, 0.0, -1.0), [0, 2, 3, 1], 0.80),
        (Vec3::new(0.0, 0.0, 1.0), [5, 7, 6, 4], 0.80),
        (Vec3::new(-1.0, 0.0, 0.0), [4, 6, 2, 0], 0.68),
        (Vec3::new(1.0, 0.0, 0.0), [1, 3, 7, 5], 0.62),
    ];
    let make_face = |face_idx:usize, (normal,idx,shade):(Vec3,[usize;4],f32)| {
        // UV base por canto; o fundo tem eixo trocado no desdobramento.
        // Cantos do fundo [4, 5, 1, 0] com o mesmo UV por canto de
        // antes da correção de winding (só a ordem mudou).
        let base: [[f32; 2]; 4] = if face_idx == 1 {
            [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]
        } else {
            [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]
        };
        let (tile, uvs) = match part.tex {
            PartTex::CrossPlant{..}=>unreachable!("plantas são despachadas antes"),
            PartTex::Tile { side, front } => {
                (if face_idx == 2 { front } else { side }, base)
            }
            PartTex::Flat { sheet, rect, mirror } => {
                let (sw, sh) = sheet.size();
                if face_idx > 1 {
                    // Laterais da membrana: degeneradas (área zero),
                    // só topo/fundo desenham.
                    let uv = [rect[0] / sw, rect[1] / sh];
                    (sheet.layer(), [uv; 4])
                } else {
                    let inset_u = 0.5 / 64.0 * sw / rect[2].max(1.0);
                    let inset_v = 0.5 / 64.0 * sh / rect[3].max(1.0);
                    let uvs = base.map(|[bu, bv]| {
                        let bu = if mirror { 1.0 - bu } else { bu };
                        let bu = bu.clamp(inset_u, 1.0 - inset_u);
                        let bv = bv.clamp(inset_v, 1.0 - inset_v);
                        [
                            (rect[0] + bu * rect[2]) / sw,
                            (rect[1] + bv * rect[3]) / sh,
                        ]
                    });
                    (sheet.layer(), uvs)
                }
            }
            PartTex::Sheet { sheet, uv, size, mirror } => {
                let (x, y, rw, rh, flip) = if sheet==EntitySheet::Pufferfish&&size[2]==0. {
                    // Só as duas faces verticais existem: amostrar a área
                    // útil da primeira, sem deixar UV degenera cruzar a folha.
                    if matches!(face_idx,2|3){(uv[0],uv[1],size[0],size[1],face_idx==3)}
                    else{(uv[0],uv[1],0.,0.,false)}
                }else if matches!(sheet,EntitySheet::TropicalA|EntitySheet::TropicalB)&&(size[0]==0.||size[2]==0.){
                    let (u,v)=(uv[0],uv[1]);
                    let (w,h,d)=(size[0],size[1],size[2]);
                    if w==0.{
                        if matches!(face_idx,4|5){(u,v+d,d,h,face_idx==5)}
                        else{(u,v+d,0.,0.,false)}
                    }else if face_idx==2{(u,v,w,h,false)}else if face_idx==3{(u+w,v,w,h,false)}
                    else{(u,v,0.,0.,false)}
                }else{box_uv_rect(uv,size,mirror,face_idx)};
                let (sw, sh) = sheet.size();
                // Margem de meio texel da camada: mip não vaza do
                // retângulo vizinho da folha.
                let inset_u = 0.5 / 64.0 * sw / rw.max(1.0);
                let inset_v = 0.5 / 64.0 * sh / rh.max(1.0);
                let uvs = base.map(|[bu, bv]| {
                    let bu = if flip { 1.0 - bu } else { bu };
                    let bu = bu.clamp(inset_u, 1.0 - inset_u);
                    let bv = bv.clamp(inset_v, 1.0 - inset_v);
                    [(x + bu * rw) / sw, (y + bv * rh) / sh]
                });
                (sheet.layer(), uvs)
            }
        };
        let corners = if matches!(part.tex, PartTex::Flat { .. }) && face_idx > 1 {
            [c[0]; 4]
        } else {
            [c[idx[0]], c[idx[1]], c[idx[2]], c[idx[3]]]
        };
        MobFace {
            normal: rotate(normal, part.pitch, part.yaw, part.roll),
            corners,
            tile,
            uvs,
            shade,
        }
    };
    if part_faces_direct_array() {
        std::array::from_fn(|i|make_face(i,defs[i]))
    } else {
        let mut faces=Vec::with_capacity(6);
        for (i,def) in defs.into_iter().enumerate(){faces.push(make_face(i,def));}
        faces.try_into().unwrap_or_else(|_|unreachable!())
    }
}

pub fn model_bounds(parts: &[MobPart]) -> (Vec3, Vec3) {
    let mut min = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut max = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for part in parts {
        for c in part.corners() {
            min = Vec3::new(min.x.min(c.x), min.y.min(c.y), min.z.min(c.z));
            max = Vec3::new(max.x.max(c.x), max.y.max(c.y), max.z.max(c.z));
        }
    }
    (min, max)
}

#[derive(Clone, Copy)]
pub struct MobModelParams {
    pub pose: MobPose,
    pub swing: f32,
    pub state: MobState,
    pub profession: Option<Profession>,
    pub age: f32,
    pub aggro: bool,
}

impl MobModelParams {
    pub fn idle() -> Self {
        MobModelParams {
            pose: MobPose {
                leg_l: 0.0,
                leg_r: 0.0,
                arm_l: 0.0,
                arm_r: 0.0,
                head_pitch: 0.0,
                head_yaw: 0.0,
                body_y: 0.0,
                body_pitch: 0.0,
                ear_l: 0.0,
                ear_r: 0.0,
            },
            swing: 0.0,
            state: MobState::Idle,
            profession: None,
            age: 0.0,
            aggro: false,
        }
    }
}

/// Cabeça e apêndices girando no pescoço (px): pastar abaixa.
fn head_parts(
    parts: Vec<MobPart>,
    neck_px: [f32; 3],
    params: &MobModelParams,
    graze_pitch: f32,
) -> Vec<MobPart> {
    let grazing = params.state == MobState::Graze;
    let pitch = if grazing { graze_pitch } else { -params.pose.head_pitch };
    let yaw = if grazing { 0.0 } else { params.pose.head_yaw };
    let neck = Vec3::new(neck_px[0] * PX, neck_px[1] * PX, neck_px[2] * PX);
    parts
        .into_iter()
        .map(|p| {
            let roll = p.roll;
            p.rotated(neck, pitch, yaw, roll)
        })
        .collect()
}

// ---- cores da folha procedural (desenho nosso, sem pacote) ----
const C_PIG: [u8; 3] = [238, 160, 160];
const C_SHEEP_SKIN: [u8; 3] = [155, 128, 108];
const C_WOOL: [u8; 3] = [236, 236, 236];
const C_RABBIT: [u8; 3] = [145, 112, 82];
const C_ZOMBIE: [u8; 3] = [78, 128, 72];
const C_SHIRT: [u8; 3] = [0, 148, 148];
const C_PANTS: [u8; 3] = [62, 62, 172];
const C_PIGLIN: [u8; 3] = [222, 142, 142];
const C_VILLAGER: [u8; 3] = [192, 142, 106];
const C_ROBE: [u8; 3] = [112, 82, 56];
const C_GOLEM: [u8; 3] = [196, 190, 178];
const C_DARK: [u8; 3] = [28, 28, 30];
const C_SPIDER: [u8; 3] = [62, 52, 46];
const C_BLAZE: [u8; 3] = [242, 182, 62];
const C_GHAST: [u8; 3] = [242, 242, 242];
const C_WITHER: [u8; 3] = [48, 48, 50];

/// Pernas de quadrúpede com UV de folha, diagonal sincronizada.
#[allow(clippy::too_many_arguments)]
fn quad_legs(
    sheet: EntitySheet,
    uv: [f32; 2],
    size: [f32; 3],
    x: f32,
    z_front: f32,
    z_back: f32,
    paint: [u8; 3],
    tile: u16,
    params: &MobModelParams,
) -> Vec<MobPart> {
    let (w, h, d) = (size[0], size[1], size[2]);
    [
        (-x, z_front, params.pose.leg_l, false),
        (x, z_front, params.pose.leg_r, true),
        (-x, z_back, params.pose.leg_r, false),
        (x, z_back, params.pose.leg_l, true),
    ]
    .into_iter()
    .map(|(cx, cz, swing, mirror)| {
        MobPart::bx(cx, 0.0, cz, w, h, d, tile, tile)
            .sheet(sheet, uv, size, mirror, paint, Feature::None)
            .limb(swing)
    })
    .collect()
}

/// Corpo de quadrúpede: caixa alta deitada (pitch 90°), como no
/// modelo clássico — a face norte da folha vira o topo das costas,
/// as laterais viram os flancos compridos.
#[allow(clippy::too_many_arguments)]
fn quad_body(
    sheet: EntitySheet,
    uv: [f32; 2],
    uv_size: [f32; 3],
    geo: [f32; 3], // largura, comprimento, espessura (px)
    center_y: f32,
    cz: f32,
    paint: [u8; 3],
    feature: Feature,
    tile: u16,
) -> MobPart {
    let (w, len, thick) = (geo[0], geo[1], geo[2]);
    MobPart::bx(0.0, center_y - len / 2.0, cz, w, len, thick, tile, tile)
        .sheet(sheet, uv, uv_size, false, paint, feature)
        .rotated(
            Vec3::new(0.0, center_y * PX, cz * PX),
            std::f32::consts::FRAC_PI_2,
            0.0,
            0.0,
        )
}

/// Humanoide de folha 64×64 (zumbi): cabeça 8, torso 8×12×4,
/// braços/pernas 4×12×4, membro esquerdo espelhado.
fn humanoid(
    sheet: EntitySheet,
    skin: [u8; 3],
    torso_paint: [u8; 3],
    leg_paint: [u8; 3],
    tiles: (u16, u16, u16, u16),
    params: &MobModelParams,
) -> Vec<MobPart> {
    let (leg_tile, torso_tile, arm_tile, face_tile) = tiles;
    let mut parts = Vec::new();
    for (cx, swing, mirror) in [
        (-2.0, params.pose.leg_l, false),
        (2.0, params.pose.leg_r, true),
    ] {
        parts.push(
            MobPart::bx(cx, 0.0, 0.0, 4.0, 12.0, 4.0, leg_tile, leg_tile)
                .sheet(sheet, [4.0, 16.0], [4.0, 12.0, 4.0], mirror, leg_paint, Feature::None)
                .limb(swing),
        );
    }
    parts.push(
        MobPart::bx(0.0, 12.0, 0.0, 8.0, 12.0, 4.0, torso_tile, torso_tile)
            .sheet(sheet, [16.0, 16.0], [8.0, 12.0, 4.0], false, torso_paint, Feature::None),
    );
    for (cx, swing, mirror) in [
        (-6.0, params.pose.arm_l, false),
        (6.0, params.pose.arm_r, true),
    ] {
        let mut arm = MobPart::bx(cx, 12.0, 0.0, 4.0, 12.0, 4.0, arm_tile, arm_tile)
            .sheet(sheet, [40.0, 16.0], [4.0, 12.0, 4.0], mirror, skin, Feature::None)
            .limb(swing);
        arm.pivot.y = 22.0 * PX; // ombro 2px abaixo do topo
        parts.push(arm);
    }
    parts.extend(head_parts(
        vec![MobPart::bx(0.0, 24.0, 0.0, 8.0, 8.0, 8.0, arm_tile, face_tile)
            .sheet(sheet, [0.0, 0.0], [8.0, 8.0, 8.0], false, skin, Feature::Face)],
        [0.0, 24.0, 0.0],
        params,
        0.0,
    ));
    parts
}

/// Malha do indivíduo: a pele permanece ao retirar a camada de lã.
pub fn live_mob_parts(mob: &crate::mobs::Mob, params: &MobModelParams) -> Vec<MobPart> {
    if mob.kind==MobKind::Armadillo{return armadillo_parts(mob.armadillo_rolled(),params.swing);}
    if mob.kind.is_slime(){return slime_parts(mob.kind==MobKind::MagmaCube,mob.slime.squash,mob.slime.size);}
    if mob.kind==MobKind::Witch{return witch_parts(params,mob.id,mob.witch.drink.active.is_some());}
    if mob.kind==MobKind::Wolf{
        let sheet=if mob.wolf_tamed(){EntitySheet::WolfTame}else if mob.wolf_angered(){EntitySheet::WolfAngry}else{EntitySheet::WolfWild};
        return wolf_parts(sheet,mob.wolf_sitting(),params.swing);
    }
    let mut parts = mob_parts(mob.kind, params);
    if mob.is_sheared() {
        parts.retain(|part| !matches!(part.tex, PartTex::Sheet { sheet: EntitySheet::SheepFur, .. }));
    }
    if mob.kind.is_mooshroom() && mob.is_juvenile(){
        parts.retain(|part|!matches!(part.tex,PartTex::CrossPlant{..}));
    }
    parts
}

/// Only the existing wool overlay is tinted, leaving skin, pose and UVs unchanged.
pub fn wool_part_tint(mob: &crate::mobs::Mob, part: &MobPart) -> [f32;3] {
    if matches!(part.tex, PartTex::Sheet { sheet: EntitySheet::SheepFur, .. })
        && mob.wool_color() != crate::dye_palette::DyeColor::White
    { mob.wool_color().rgb() } else { [1.;3] }
}


/// Java model coordinates are pixel units with Y pointing down; named child
/// transforms are applied in local hierarchy. Only Witch uses this helper.
/// Euler angles are converted once per visible Witch part to the existing
/// MobPart renderer rotation order (Z, X, Y), without changing other mobs.
#[derive(Clone,Copy)]
struct WitchModelPose{offset:Vec3,angles:Vec3}
impl WitchModelPose{
    fn new(offset:Vec3,angles:Vec3)->Self{Self{offset,angles}}
    fn rotate(self,v:Vec3)->Vec3{
        let v=rotate(v,self.angles.x,0.,0.);
        let v=rotate(v,0.,self.angles.y,0.);
        rotate(v,0.,0.,self.angles.z)
    }
    fn point(self,v:Vec3)->Vec3{self.rotate(v)+self.offset}
}
fn witch_box(sheet:EntitySheet,uv:[f32;2],min:Vec3,size:Vec3,inflate:f32,mirror:bool,chain:&[WitchModelPose])->MobPart{
    let center=chain.iter().fold(min+size*0.5,|v,p|p.point(v));
    // Java 1.21.1 WitchRenderer.scale: 0.9375 on all three axes.
    // Keep texture-space UV dimensions and collision box unchanged.
    let rendered_px=PX*0.9375;
    let center=Vec3::new(center.x,24.-center.y,center.z)*rendered_px;
    let half=(size*0.5+Vec3::new(inflate,inflate,inflate))*rendered_px;
    let axis=|axis:Vec3|{let j=Vec3::new(axis.x,-axis.y,axis.z);let j=chain.iter().fold(j,|v,p|p.rotate(v));Vec3::new(j.x,-j.y,j.z)};
    let x=axis(Vec3::new(1.,0.,0.));let y=axis(Vec3::new(0.,1.,0.));let z=axis(Vec3::new(0.,0.,1.));
    let pitch=(-z.y).clamp(-1.,1.).asin();
    let (yaw,roll)=if pitch.cos().abs()>1e-5 {(z.x.atan2(z.z),x.y.atan2(y.y))}
        else{((-x.z).atan2(x.x),0.)};
    MobPart::new(center-half,center+half,tex::TILE_VILLAGER_ROBE,tex::TILE_VILLAGER_ROBE)
        .sheet(sheet,uv,[size.x,size.y,size.z],mirror,[255;3],Feature::None)
        .rotated(center,pitch,yaw,roll)
}
fn witch_parts(params:&MobModelParams,id:u64,drinking:bool)->Vec<MobPart>{
    let v=Vec3::new;let zero=Vec3::ZERO;let body=EntitySheet::WitchBody;let hat=EntitySheet::WitchHat;
    let mut parts=Vec::with_capacity(14);
    let head=WitchModelPose::new(zero,v(params.pose.head_pitch,params.pose.head_yaw,0.));
    parts.push(witch_box(body,[0.,0.],v(-4.,-10.,-4.),v(8.,10.,8.),0.,false,&[head]));
    // Java setupAnim computes frequency from entity id mod 10. The
    // TechCraft stable entity id replaces Java's runtime sequence only.
    let phase=params.age*20.*0.01*(id%10)as f32;
    let nose=if drinking{WitchModelPose::new(v(0.,1.,-1.5),v(-0.9,0.,0.))}
        else{WitchModelPose::new(v(0.,-2.,0.),v(phase.sin()*4.5f32.to_radians(),0.,phase.cos()*2.5f32.to_radians()))};
    parts.push(witch_box(body,[24.,0.],v(-1.,-1.,-6.),v(2.,4.,2.),0.,false,&[nose,head]));
    let mole=WitchModelPose::new(v(0.,-2.,0.),zero);
    parts.push(witch_box(body,[0.,0.],v(0.,3.,-6.75),v(1.,1.,1.),-0.25,false,&[mole,nose,head]));
    let h1=WitchModelPose::new(v(-5.,-10.03125,-5.),zero);
    let h2=WitchModelPose::new(v(1.75,-4.,2.),v(-0.05235988,0.,0.02617994));
    let h3=WitchModelPose::new(v(1.75,-4.,2.),v(-0.10471976,0.,0.05235988));
    let h4=WitchModelPose::new(v(1.75,-2.,2.),v(-0.20943952,0.,0.10471976));
    parts.push(witch_box(hat,[0.,0.],zero,v(10.,2.,10.),0.,false,&[h1,head]));
    parts.push(witch_box(hat,[0.,12.],zero,v(7.,4.,7.),0.,false,&[h2,h1,head]));
    parts.push(witch_box(hat,[0.,23.],zero,v(4.,4.,4.),0.,false,&[h3,h2,h1,head]));
    parts.push(witch_box(hat,[0.,31.],zero,v(1.,2.,1.),0.25,false,&[h4,h3,h2,h1,head]));
    parts.push(witch_box(body,[16.,20.],v(-4.,0.,-3.),v(8.,12.,6.),0.,false,&[]));
    parts.push(witch_box(body,[0.,38.],v(-4.,0.,-3.),v(8.,20.,6.),0.5,false,&[]));
    let arms=WitchModelPose::new(v(0.,3.,-1.),v(-0.75,0.,0.));
    parts.push(witch_box(body,[44.,22.],v(-8.,-2.,-2.),v(4.,8.,4.),0.,false,&[arms]));
    parts.push(witch_box(body,[44.,22.],v(4.,-2.,-2.),v(4.,8.,4.),0.,true,&[arms]));
    parts.push(witch_box(body,[40.,38.],v(-4.,2.,-2.),v(8.,4.,4.),0.,false,&[arms]));
    for (x,angle,mirror) in [(-2.,params.pose.leg_l,false),(2.,params.pose.leg_r,true)]{
        let leg=WitchModelPose::new(v(x,12.,0.),v(-angle,0.,0.));
        parts.push(witch_box(body,[0.,22.],v(-2.,0.,-2.),v(4.,12.,4.),0.,mirror,&[leg]));
    }
    parts
}

/// Local Java 64x32 sheet with the measured box layout. The gel layer
/// uses the current shared entity material (no separate translucent pass yet).
fn slime_parts(magma:bool,squash:f32,size:u8)->Vec<MobPart>{
    let sheet=if magma{EntitySheet::MagmaCube}else{EntitySheet::Slime};
    let part=|x,y,z,w,h,d,uv|MobPart::bx(x,y,z,w,h,d,tex::TILE_SLIME_BALL,tex::TILE_SLIME_BALL)
        .sheet(sheet,uv,[w,h,d],false,[255;3],Feature::None);
    let mut out=if magma{
        let mut parts=vec![part(0.,2.,0.,4.,4.,4.,[0.,16.])];
        for i in 0..8 {
            let uv=match i{2=>[24.,10.],3=>[24.,19.],_=>[0.,i as f32]};
            let shift=(4.-i as f32)*squash.max(0.)*1.7;
            parts.push(part(0.,7.-i as f32+shift,0.,8.,1.,8.,uv));
        }
        parts
    }else{
        vec![part(0.,1.,0.,6.,6.,6.,[0.,16.]),
            part(-2.25,4.,-2.5,2.,2.,2.,[32.,0.]),
            part(2.25,4.,-2.5,2.,2.,2.,[32.,4.]),
            part(0.5,2.,-3.,1.,1.,1.,[32.,8.]),
            part(0.,0.,0.,8.,8.,8.,[0.,0.])]
    };
    let k=1./(1.+squash/(size as f32*0.5+1.)).max(0.1);
    for p in &mut out{
        let scale=|v:Vec3|Vec3::new(v.x*k,v.y/k,v.z*k);
        p.min=scale(p.min);p.max=scale(p.max);p.pivot=scale(p.pivot);
    }
    out
}
/// O modelo completo de um mob, em coordenadas locais.
pub fn mob_parts(kind: MobKind, params: &MobModelParams) -> Vec<MobPart> {
    use MobKind::*;
    match kind {
        Armadillo=>armadillo_parts(false,params.swing),
        Wolf=>wolf_parts(EntitySheet::WolfWild,false,params.swing),
        Witch=>witch_parts(params,1,false),
        Slime=>slime_parts(false,0.,1),MagmaCube=>slime_parts(true,0.,1),

        Squid|GlowSquid=>{
            let sheet=if kind==Squid{EntitySheet::Squid}else{EntitySheet::GlowSquid};
            let color=if kind==Squid{[55,69,93]}else{[55,199,169]};
            let mut parts=vec![MobPart::bx(0.,8.,0.,8.,10.,8.,tex::TILE_WOOL,tex::TILE_WOOL)
                .sheet(sheet,[0.,0.],[12.,16.,12.],false,color,Feature::Eyes)];
            // Oito tentáculos distribuídos em círculo, rotação no
            // pivô sob o manto. Folha 64x32 lida local em runtime.
            for i in 0..8{
                let theta=i as f32*std::f32::consts::TAU/8.;
                let (sin,cos)=theta.sin_cos();
                let x=sin*3.15;let z=cos*3.15;
                let pulse=(params.age*5.).sin().abs();
                let spread=0.12+0.85*pulse;
                parts.push(MobPart::bx(x,-2.,z,1.4,10.,1.4,tex::TILE_WOOL,tex::TILE_WOOL)
                    .sheet(sheet,[48.,0.],[2.,18.,2.],false,color,Feature::None)
                    .rotated(Vec3::new(x*PX,8.*PX,z*PX),cos*spread,0.,-sin*spread));
            }
            parts
        }
        Pig => {
            // Corpo 10×8×16 (caixa alta 10×16×8 deitada), cabeça
            // 8×8×8 separada, focinho 4×3×1 saliente, pernas 4×6×4.
            let mut parts = vec![quad_body(
                EntitySheet::Pig,
                [28.0, 8.0],
                [10.0, 16.0, 8.0],
                [10.0, 16.0, 8.0],
                10.0,
                0.0,
                C_PIG,
                Feature::None,
                tex::TILE_PIG,
            )];
            parts.extend(head_parts(
                vec![
                    MobPart::bx(0.0, 6.0, -10.0, 8.0, 8.0, 8.0, tex::TILE_PIG, tex::TILE_PIG_FACE)
                        .sheet(EntitySheet::Pig, [0.0, 0.0], [8.0, 8.0, 8.0], false, C_PIG, Feature::Eyes),
                    MobPart::bx(0.0, 8.0, -14.5, 4.0, 3.0, 1.0, tex::TILE_PIG_FACE, tex::TILE_PIG_FACE)
                        .sheet(EntitySheet::Pig, [16.0, 16.0], [4.0, 3.0, 1.0], false, [244, 170, 170], Feature::Snout),
                ],
                [0.0, 10.0, -6.0],
                params,
                -0.85,
            ));
            parts.extend(quad_legs(
                EntitySheet::Pig,
                [0.0, 16.0],
                [4.0, 6.0, 4.0],
                3.0,
                -5.0,
                5.0,
                C_PIG,
                tex::TILE_PIG,
                params,
            ));
            parts
        }
        Chicken => {
            let s = EntitySheet::Chicken;
            let t = tex::TILE_WOOL;
            let white = [241, 236, 222];
            let leg = [212, 158, 59];
            let mut parts = Vec::with_capacity(8);
            parts.push(quad_body(
                s, [0.0, 9.0], [6.0, 8.0, 6.0], [6.0, 8.0, 6.0], 6.0, 0.5,
                white, Feature::None, t,
            ));
            let head = vec![
                MobPart::bx(0.0, 5.2, -4.5, 4.0, 6.0, 3.0, t, t)
                    .sheet(s, [0.0, 0.0], [4.0, 6.0, 3.0], false, white, Feature::Eyes),
                MobPart::bx(0.0, 6.0, -6.5, 4.0, 2.0, 2.0, t, t)
                    .sheet(s, [14.0, 0.0], [4.0, 2.0, 2.0], false, [235, 185, 61], Feature::None),
                MobPart::bx(0.0, 4.0, -6.0, 2.0, 2.0, 2.0, t, t)
                    .sheet(s, [14.0, 4.0], [2.0, 2.0, 2.0], false, [176, 50, 44], Feature::None),
            ];
            parts.extend(head_parts(head, [0.0, 6.0, -3.0], params, -0.65));
            for (side, step, mirror) in [(-1.0, params.pose.leg_l, false), (1.0, params.pose.leg_r, true)] {
                parts.push(MobPart::bx(side * 1.35, 0.0, 0.8, 2.0, 3.7, 3.0, t, t)
                    .sheet(s, [26.0, 0.0], [3.0, 5.0, 3.0], mirror, leg, Feature::None)
                    .limb(step));
                parts.push(MobPart::bx(side * 3.25, 4.0, 0.4, 1.0, 4.0, 6.0, t, t)
                    .sheet(s, [24.0, 13.0], [1.0, 4.0, 6.0], mirror, [230, 224, 209], Feature::None));
            }
            parts
        }
        Cow | MooshroomRed | MooshroomBrown => {
            let (sheet,coat) = match kind{
                MooshroomRed=>(EntitySheet::MooshroomRed,[184,40,34]),
                MooshroomBrown=>(EntitySheet::MooshroomBrown,[124,83,54]),
                _=>(EntitySheet::Cow,[87,61,50]),
            };
            let tile = tex::TILE_DIRT;
            let mushroom=match kind {MooshroomRed=>Some(tex::TILE_RED_MUSHROOM),MooshroomBrown=>Some(tex::TILE_BROWN_MUSHROOM),_=>None};
            // Volume horizontal e quatro pernas em fase diagonal. As caixas
            // e a paleta procedural são próprias; UV segue a folha 64×32.
            let mut parts = vec![quad_body(
                sheet, [18.0, 4.0], [12.0, 18.0, 10.0], [12.0, 18.0, 10.0],
                14.0, 0.0, coat, Feature::CowHide, tile,
            )];
            parts.extend(quad_legs(
                sheet, [0.0, 16.0], [4.0, 11.0, 4.0], 4.0, -6.0, 6.0,
                coat, tile, params,
            ));
            parts.extend(head_parts(
                vec![
                    MobPart::bx(0.0, 12.0, -10.0, 8.0, 8.0, 6.0, tile, tile)
                        .sheet(sheet, [0.0, 0.0], [8.0, 8.0, 6.0], false, coat, Feature::Face),
                    MobPart::bx(-3.5, 19.0, -8.5, 1.0, 3.0, 1.0, tile, tile)
                        .sheet(sheet, [22.0, 0.0], [1.0, 3.0, 1.0], false, [216, 206, 182], Feature::None),
                    MobPart::bx(3.5, 19.0, -8.5, 1.0, 3.0, 1.0, tile, tile)
                        .sheet(sheet, [22.0, 0.0], [1.0, 3.0, 1.0], true, [216, 206, 182], Feature::None),
                ],
                [0.0, 16.0, -7.0], params, -0.45,
            ));
            let udder = MobPart::bx(0.0, 8.0, 4.0, 4.0, 2.0, 5.0, tile, tile)
                .sheet(sheet, [52.0, 0.0], [4.0, 6.0, 1.0], false, [191, 139, 133], Feature::None);
            parts.push(udder);
            if let Some(mushroom)=mushroom{
                let plant=|x,y,z|{
                    let mut p=MobPart::bx(x,y,z,7.,7.,7.,tile,tile);
                    p.tex=PartTex::CrossPlant{tile:mushroom};p
                };
                // Duas plantas sobre o corpo e uma acompanhando a cabeça.
                parts.push(plant(-2.,19.,1.));
                parts.push(plant(2.,19.,6.));
                parts.extend(head_parts(vec![plant(0.,20.,-10.)],
                    [0.,16.,-7.],params,-0.45));
            }
            parts
        }
        Sheep => {
            // Pele 8×6×16 sob a lã (camada inflada), cabeça estreita
            // 6×6×8 projetada, capuz de lã 6×6×6, pernas 4×12×4 com
            // lã só na metade de cima. Altura ~1,22 (hitbox 1,3).
            let mut parts = vec![
                quad_body(
                    EntitySheet::Sheep,
                    [28.0, 8.0],
                    [8.0, 16.0, 6.0],
                    [8.0, 16.0, 6.0],
                    15.0,
                    0.0,
                    C_SHEEP_SKIN,
                    Feature::None,
                    tex::TILE_SHEEP_SKIN,
                ),
                quad_body(
                    EntitySheet::SheepFur,
                    [28.0, 8.0],
                    [8.0, 16.0, 6.0],
                    [11.0, 17.0, 9.0],
                    15.0,
                    0.0,
                    C_WOOL,
                    Feature::Wool,
                    tex::TILE_SHEEP_BODY,
                ),
            ];
            let mut head = vec![
                MobPart::bx(0.0, 12.0, -11.0, 6.0, 6.0, 8.0, tex::TILE_SHEEP_SKIN, tex::TILE_SHEEP_FACE)
                    .sheet(EntitySheet::Sheep, [0.0, 0.0], [6.0, 6.0, 8.0], false, C_SHEEP_SKIN, Feature::Eyes),
                MobPart::bx(0.0, 13.5, -10.0, 7.0, 7.0, 7.0, tex::TILE_SHEEP_BODY, tex::TILE_SHEEP_BODY)
                    .sheet(EntitySheet::SheepFur, [0.0, 0.0], [6.0, 6.0, 6.0], false, C_WOOL, Feature::Wool),
            ];
            for side in [-1.0f32, 1.0] {
                let twitch = if side < 0.0 { params.pose.ear_l } else { params.pose.ear_r };
                // Orelha fora do capuz de lã (meia-largura 3,5px):
                // em ±4 a caixa entrava no capuz e clipava na foto.
                let mut ear = MobPart::bx(
                    side * 4.6, 14.0, -10.0, 2.0, 2.0, 1.0,
                    tex::TILE_SHEEP_LEG, tex::TILE_SHEEP_LEG,
                );
                ear.roll = -side * (0.25 + twitch * 0.5);
                head.push(ear);
            }
            parts.extend(head_parts(head, [0.0, 15.0, -7.0], params, -0.95));
            // Pernas de pele + lã na metade superior, mesmo balanço.
            for (cx, cz, swing, mirror) in [
                (-2.5, -5.0, params.pose.leg_l, false),
                (2.5, -5.0, params.pose.leg_r, true),
                (-2.5, 5.0, params.pose.leg_r, false),
                (2.5, 5.0, params.pose.leg_l, true),
            ] {
                parts.push(
                    MobPart::bx(cx, 0.0, cz, 4.0, 12.0, 4.0, tex::TILE_SHEEP_LEG, tex::TILE_SHEEP_LEG)
                        .sheet(EntitySheet::Sheep, [0.0, 16.0], [4.0, 12.0, 4.0], mirror, C_SHEEP_SKIN, Feature::None)
                        .limb(swing),
                );
                let mut fur = MobPart::bx(cx, 6.0, cz, 5.0, 6.5, 5.0, tex::TILE_SHEEP_BODY, tex::TILE_SHEEP_BODY)
                    .sheet(EntitySheet::SheepFur, [0.0, 16.0], [4.0, 6.0, 4.0], mirror, C_WOOL, Feature::Wool)
                    .limb(swing);
                fur.pivot.y = 12.0 * PX;
                parts.push(fur);
            }
            parts
        }
        Rabbit => {
            // Corpo 6×5×7, cabeça 5×4×5, nariz 1px, orelhas 2×7×1,
            // patas dianteiras curtas, pés traseiros compridos.
            let mut parts = vec![MobPart::bx(0.0, 2.0, 1.0, 6.0, 5.0, 7.0, tex::TILE_RABBIT, tex::TILE_RABBIT)
                .sheet(EntitySheet::Rabbit, [0.0, 10.0], [6.0, 5.0, 7.0], false, C_RABBIT, Feature::None)];
            let mut head = vec![
                MobPart::bx(0.0, 5.0, -5.0, 5.0, 4.0, 5.0, tex::TILE_RABBIT, tex::TILE_RABBIT_FACE)
                    .sheet(EntitySheet::Rabbit, [32.0, 0.0], [5.0, 4.0, 5.0], false, C_RABBIT, Feature::Eyes),
                MobPart::bx(0.0, 5.5, -8.0, 1.0, 1.0, 1.0, tex::TILE_RABBIT, tex::TILE_RABBIT_FACE)
                    // Nariz: os 6 px rosados pintados em (32..35, 9..10)
                    // da folha; em (43,9) era 100% transparente.
                    .sheet(EntitySheet::Rabbit, [32.0, 9.0], [1.0, 1.0, 1.0], false, [240, 170, 180], Feature::Snout),
            ];
            for (side, uv) in [(-1.0f32, [52.0, 0.0]), (1.0, [58.0, 0.0])] {
                let twitch = if side < 0.0 { params.pose.ear_l } else { params.pose.ear_r };
                let mut ear = MobPart::bx(side * 1.5, 9.0, -5.0, 2.0, 6.0, 1.0, tex::TILE_RABBIT, tex::TILE_RABBIT)
                    .sheet(EntitySheet::Rabbit, uv, [2.0, 7.0, 1.0], false, C_RABBIT, Feature::None);
                ear.roll = -side * (0.10 + twitch * 0.6);
                head.push(ear);
            }
            parts.extend(head_parts(head, [0.0, 7.0, -3.0], params, -0.5));
            for side in [-1.0f32, 1.0] {
                parts.push(
                    MobPart::bx(side * 1.5, 0.0, -2.5, 2.0, 4.0, 2.0, tex::TILE_RABBIT, tex::TILE_RABBIT)
                        .sheet(EntitySheet::Rabbit, [8.0, 15.0], [2.0, 4.0, 2.0], side > 0.0, C_RABBIT, Feature::None),
                );
                parts.push(
                    MobPart::bx(side * 2.0, 0.0, 2.5, 2.0, 3.0, 6.0, tex::TILE_RABBIT, tex::TILE_RABBIT)
                        .sheet(EntitySheet::Rabbit, [28.0, 15.0], [2.0, 3.0, 6.0], side > 0.0, C_RABBIT, Feature::None),
                );
            }
            parts.push(
                MobPart::bx(0.0, 4.0, 5.5, 2.0, 2.0, 2.0, tex::TILE_SNOW, tex::TILE_SNOW)
                    // Rabo: a folha não pinta retângulo de rabo em
                    // (52,14) (100% transparente); amostra o pelo do
                    // topo do corpo, opaco, no mesmo tom.
                    .sheet(EntitySheet::Rabbit, [0.0, 10.0], [2.0, 2.0, 2.0], false, C_WOOL, Feature::Wool),
            );
            // Escala do coelho: modelo clássico em px, corpo pequeno.
            for part in &mut parts {
                part.min = part.min * 0.88;
                part.max = part.max * 0.88;
                part.pivot = part.pivot * 0.88;
            }
            parts
        }
        Zombie|Husk => {
            let mut parts = humanoid(
                if kind==Husk{EntitySheet::Husk}else{EntitySheet::Zombie},
                C_ZOMBIE,
                C_SHIRT,
                C_PANTS,
                (tex::TILE_ZOMBIE_PANTS, tex::TILE_ZOMBIE_SHIRT, tex::TILE_ZOMBIE_SKIN, tex::TILE_ZOMBIE_FACE),
                params,
            );
            // 32px = 2,00 blocos passava da hitbox (1,95) e lia
            // grande demais ao lado do jogador; 0,96 -> 1,92.
            scale_parts(&mut parts, if kind==Husk{0.96*1.0625}else{0.96});
            parts
        }
        PigZombie => {
            // Piglin zumbificado: cabeça larga 10×8×8, focinho
            // 4×4×1, orelhas planas, corpo humanoide.
            let mut parts = humanoid(
                EntitySheet::PigZombie,
                C_PIGLIN,
                C_PIGLIN,
                [120, 90, 70],
                (tex::TILE_PIG_ZOMBIE_LEGS, tex::TILE_PIG_ZOMBIE_TORSO, tex::TILE_PIG_ZOMBIE, tex::TILE_PIG_ZOMBIE_FACE),
                params,
            );
            // Troca a cabeça 8px do humanoide pela de piglin.
            parts.retain(|p| p.front_tile != tex::TILE_PIG_ZOMBIE_FACE);
            let mut head = vec![
                MobPart::bx(0.0, 24.0, 0.0, 10.0, 8.0, 8.0, tex::TILE_PIG_ZOMBIE, tex::TILE_PIG_ZOMBIE_FACE)
                    .sheet(EntitySheet::PigZombie, [0.0, 0.0], [10.0, 8.0, 8.0], false, C_PIGLIN, Feature::Eyes),
                MobPart::bx(0.0, 25.0, -4.5, 4.0, 4.0, 1.0, tex::TILE_PIG_ZOMBIE_FACE, tex::TILE_PIG_ZOMBIE_FACE)
                    .sheet(EntitySheet::PigZombie, [31.0, 1.0], [4.0, 4.0, 1.0], false, [232, 160, 160], Feature::Snout),
            ];
            for side in [-1.0f32, 1.0] {
                let mut ear = MobPart::bx(side * 5.5, 27.0, 0.0, 1.0, 5.0, 3.0, tex::TILE_PIG_ZOMBIE, tex::TILE_PIG_ZOMBIE)
                    .sheet(EntitySheet::PigZombie, [51.0, 6.0], [1.0, 5.0, 3.0], side > 0.0, C_PIGLIN, Feature::None);
                ear.roll = -side * 0.15;
                head.push(ear);
            }
            parts.extend(head_parts(head, [0.0, 24.0, 0.0], params, 0.0));
            scale_parts(&mut parts, 0.96);
            parts
        }
        Villager => {
            // Cabeça 8×10×8 + nariz 2×4×2, túnica 8×12×6 com
            // avental/saia como camada, braços cruzados, pernas
            // 4×12×4, chapéu da profissão como camada da cabeça.
            let (sheet, robe, clothes_tile) = match params.profession {
                Some(Profession::Farmer) => (EntitySheet::VillagerFarmer, [150, 118, 66], tex::TILE_VILLAGER_FARMER),
                Some(Profession::Smith) => (EntitySheet::VillagerSmith, [70, 66, 70], tex::TILE_VILLAGER_SMITH),
                Some(Profession::Librarian) => (EntitySheet::VillagerLibrarian, [96, 84, 110], tex::TILE_VILLAGER_LIBRARIAN),
                Some(Profession::Cleric) => (EntitySheet::VillagerCleric, [104, 62, 96], tex::TILE_VILLAGER_CLERIC),
                None => (EntitySheet::VillagerNone, C_ROBE, tex::TILE_VILLAGER_ROBE),
            };
            let drop: f32 = if params.state == MobState::Sleep { -9.0 } else { 0.0 };
            let mut parts = Vec::new();
            for (cx, swing, mirror) in [
                (-2.0, params.pose.leg_l, false),
                (2.0, params.pose.leg_r, true),
            ] {
                let leg = MobPart::bx(cx, drop.max(-3.0), 0.0, 4.0, 12.0, 4.0, tex::TILE_VILLAGER_LEGS, tex::TILE_VILLAGER_LEGS)
                    .sheet(sheet, [0.0, 22.0], [4.0, 12.0, 4.0], mirror, [96, 74, 54], Feature::None);
                parts.push(if params.state == MobState::Sleep { leg } else { leg.limb(swing) });
            }
            parts.push(
                MobPart::bx(0.0, 12.0 + drop, 0.0, 8.0, 12.0, 6.0, clothes_tile, clothes_tile)
                    .sheet(sheet, [16.0, 20.0], [8.0, 12.0, 6.0], false, robe, Feature::None),
            );
            // Avental/saia: camada inflada da túnica até perto do chão.
            parts.push(
                MobPart::bx(0.0, 4.0 + drop, 0.0, 9.0, 18.0, 7.0, clothes_tile, clothes_tile)
                    .sheet(sheet, [0.0, 38.0], [8.0, 18.0, 6.0], false, robe, Feature::None),
            );
            // Braços cruzados na frente do peito.
            parts.push(
                MobPart::bx(0.0, 16.0 + drop, -3.6, 8.0, 4.0, 4.0, clothes_tile, clothes_tile)
                    .sheet(sheet, [40.0, 24.0], [8.0, 4.0, 4.0], false, robe, Feature::None),
            );
            let mut head = vec![
                MobPart::bx(0.0, 24.0 + drop, 0.0, 8.0, 10.0, 8.0, tex::TILE_VILLAGER_SKIN, tex::TILE_VILLAGER_FACE)
                    .sheet(sheet, [0.0, 0.0], [8.0, 10.0, 8.0], false, C_VILLAGER, Feature::Face),
                MobPart::bx(0.0, 25.0 + drop, -5.0, 2.0, 4.0, 2.0, tex::TILE_VILLAGER_SKIN, tex::TILE_VILLAGER_SKIN)
                    .sheet(sheet, [24.0, 0.0], [2.0, 4.0, 2.0], false, C_VILLAGER, Feature::None),
            ];
            // Camada de chapéu só onde a folha da profissão pinta
            // (fazendeiro/bibliotecário/clérigo): a do ferreiro é
            // transparente na cabeça e a caixa inflada só deformava
            // a silhueta (aldeão "completamente estranho", David
            // 2026-12-12). Sem pacote, a camada procedural idem.
            if matches!(
                params.profession,
                Some(Profession::Farmer | Profession::Librarian | Profession::Cleric)
            ) {
                head.push(
                    MobPart::bx(0.0, 23.5 + drop, 0.0, 9.0, 11.0, 9.0, clothes_tile, clothes_tile)
                        .sheet(sheet, [32.0, 0.0], [8.0, 10.0, 8.0], false, robe, Feature::Layer),
                );
            }
            if params.profession == Some(Profession::Farmer) {
                head.push(MobPart::bx(0.0, 33.0 + drop, 0.0, 15.0, 1.0, 15.0, tex::TILE_STRAW, tex::TILE_STRAW));
            }
            parts.extend(head_parts(head, [0.0, 24.0 + drop, 0.0], params, 0.0));
            // 34px = 2,13 blocos (hitbox 1,95): cabeça/túnica liam
            // grandes demais. 0,92 -> ~1,96 com chapéu de palha.
            // Dormindo (drop) escala junto, sem quebrar a pose.
            scale_parts(&mut parts, 0.92);
            parts
        }
        Golem => {
            // Pernas 6×16×5, torso 18×12×11, braços longos 4×30×6
            // ENCOSTADOS no torso (antes cx ±11,5 com torso de
            // meia-largura 9 deixava 0,5px de vão: mãos flutuando
            // destacadas na foto do David), cabeça 8×10×8 com
            // nariz. Folha 128×128. Escala 1,10 no fim: altura
            // 38px -> ~2,61 blocos (hitbox 2,70), braços até o chão.
            let mut parts = Vec::new();
            for (cx, swing, mirror) in [
                (-4.0, params.pose.leg_l * 0.8, false),
                (4.0, params.pose.leg_r * 0.8, true),
            ] {
                parts.push(
                    MobPart::bx(cx, 0.0, 0.0, 6.0, 16.0, 5.0, tex::TILE_GOLEM, tex::TILE_GOLEM)
                        .sheet(EntitySheet::Golem, [20.0, 18.0], [6.0, 16.0, 5.0], mirror, C_GOLEM, Feature::None)
                        .limb(swing),
                );
            }
            parts.push(
                MobPart::bx(0.0, 16.0, 0.0, 18.0, 12.0, 11.0, tex::TILE_GOLEM, tex::TILE_GOLEM)
                    .sheet(EntitySheet::Golem, [0.0, 41.0], [18.0, 12.0, 11.0], false, C_GOLEM, Feature::None),
            );
            for (cx, swing, mirror) in [
                (-11.0, params.pose.arm_l, false),
                (11.0, params.pose.arm_r, true),
            ] {
                let mut arm = MobPart::bx(cx, 0.0, 0.0, 4.0, 30.0, 6.0, tex::TILE_GOLEM, tex::TILE_GOLEM)
                    .sheet(EntitySheet::Golem, [0.0, 0.0], [4.0, 30.0, 6.0], mirror, C_GOLEM, Feature::None)
                    .limb(swing);
                arm.pivot.y = 28.0 * PX;
                parts.push(arm);
            }
            parts.extend(head_parts(
                vec![
                    MobPart::bx(0.0, 28.0, 0.0, 8.0, 10.0, 8.0, tex::TILE_GOLEM, tex::TILE_GOLEM_FACE)
                        .sheet(EntitySheet::Golem, [32.0, 0.0], [8.0, 10.0, 8.0], false, C_GOLEM, Feature::Eyes),
                    MobPart::bx(0.0, 29.0, -5.0, 2.0, 4.0, 2.0, tex::TILE_GOLEM, tex::TILE_GOLEM)
                        .sheet(EntitySheet::Golem, [44.0, 18.0], [2.0, 4.0, 2.0], false, C_GOLEM, Feature::None),
                ],
                [0.0, 28.0, 0.0],
                params,
                0.0,
            ));
            scale_parts(&mut parts, 1.10);
            parts
        }
        Enderman => {
            // Alto e fino: pernas/braços 2×28×2, torso 8×11×4,
            // cabeça 8×8×8 com olhos da folha emissiva composta.
            let shake = if params.aggro { (params.age * 22.0).sin() * 0.8 } else { 0.0 };
            let mut parts = Vec::new();
            for (cx, swing, mirror) in [
                (-2.0, params.pose.leg_l, false),
                (2.0, params.pose.leg_r, true),
            ] {
                parts.push(
                    MobPart::bx(cx, 0.0, 0.0, 2.0, 28.0, 2.0, tex::TILE_ENDERMAN, tex::TILE_ENDERMAN)
                        .sheet(EntitySheet::Enderman, [56.0, 0.0], [2.0, 30.0, 2.0], mirror, C_DARK, Feature::None)
                        .limb(swing),
                );
            }
            parts.push(
                MobPart::bx(0.0, 28.0, 0.0, 8.0, 11.0, 4.0, tex::TILE_ENDERMAN, tex::TILE_ENDERMAN)
                    .sheet(EntitySheet::Enderman, [32.0, 16.0], [8.0, 12.0, 4.0], false, C_DARK, Feature::None),
            );
            for (cx, swing, mirror) in [
                (-5.0 + shake, params.pose.arm_l, false),
                (5.0 + shake, params.pose.arm_r, true),
            ] {
                let mut arm = MobPart::bx(cx, 11.0, 0.0, 2.0, 28.0, 2.0, tex::TILE_ENDERMAN, tex::TILE_ENDERMAN)
                    .sheet(EntitySheet::Enderman, [56.0, 0.0], [2.0, 30.0, 2.0], mirror, C_DARK, Feature::None)
                    .limb(swing);
                arm.pivot.y = 37.0 * PX;
                parts.push(arm);
            }
            parts.extend(head_parts(
                vec![MobPart::bx(0.0, 39.0, 0.0, 8.0, 8.0, 8.0, tex::TILE_ENDERMAN, tex::TILE_ENDERMAN_FACE)
                    .sheet(EntitySheet::Enderman, [0.0, 0.0], [8.0, 8.0, 8.0], false, C_DARK, Feature::Eyes)],
                [0.0, 39.0, 0.0],
                params,
                0.0,
            ));
            scale_parts(&mut parts, 0.98);
            parts
        }
        Spider|CaveSpider => {
            // Abdômen e cefalotórax em caixa direta (na folha o
            // abdômen é 10×8×12 em (0,12), não caixa alta deitada:
            // deitado, topo/flanco caíam em área transparente e
            // abriam buraco atrás e do lado). Mesmos limites de
            // antes; cabeça 8×8×8 com olhos, 8 pernas inclinadas.
            let sheet=if kind==CaveSpider{EntitySheet::CaveSpider}else{EntitySheet::Spider};
            let mut parts = vec![
                MobPart::bx(0.0, 6.0, 6.0, 10.0, 8.0, 12.0, tex::TILE_SPIDER, tex::TILE_SPIDER)
                    .sheet(sheet, [0.0, 12.0], [10.0, 8.0, 12.0], false, C_SPIDER, Feature::None),
                MobPart::bx(0.0, 6.0, -3.0, 10.0, 8.0, 8.0, tex::TILE_SPIDER, tex::TILE_SPIDER)
                    .sheet(sheet, [0.0, 0.0], [10.0, 8.0, 8.0], false, C_SPIDER, Feature::None),
            ];
            parts.extend(head_parts(
                vec![MobPart::bx(0.0, 6.0, -10.0, 8.0, 8.0, 8.0, tex::TILE_SPIDER, tex::TILE_SPIDER_FACE)
                    .sheet(sheet, [32.0, 4.0], [8.0, 8.0, 8.0], false, C_SPIDER, Feature::Eyes)],
                [0.0, 10.0, -6.0],
                params,
                0.0,
            ));
            for side in [-1.0f32, 1.0] {
                for i in 0..4 {
                    let z = -6.0 + i as f32 * 4.0;
                    let phase = if i % 2 == 0 { params.swing } else { -params.swing } * 2.0;
                    let yaw = side * (0.55 - i as f32 * 0.36);
                    // Perna 12px (antes 16: envergadura 2,12 blocos
                    // para hitbox 1,40, lia como caranguejo gigante).
                    let leg = MobPart::bx(
                        side * 8.5, 7.0, z + phase, 12.0, 2.0, 2.0,
                        tex::TILE_SPIDER, tex::TILE_SPIDER,
                    )
                    .sheet(sheet, [18.0, 0.0], [16.0, 2.0, 2.0], side > 0.0, C_SPIDER, Feature::None)
                    .rotated(
                        Vec3::new(side * 4.0 * PX, 8.0 * PX, (z + phase) * PX),
                        0.0,
                        yaw,
                        -side * 0.65,
                    );
                    parts.push(leg);
                }
            }
            if kind==CaveSpider{scale_parts(&mut parts,0.7);}
            parts
        }
        Blaze => {
            // Cabeça 8×8×8 flutuando + 12 hastes 2×8×2 em anéis.
            let bob = (params.age * 3.0).sin() * 1.6;
            let mut parts = vec![MobPart::bx(0.0, 20.0 + bob, 0.0, 8.0, 8.0, 8.0, tex::TILE_BLAZE, tex::TILE_BLAZE_FACE)
                .sheet(EntitySheet::Blaze, [0.0, 0.0], [8.0, 8.0, 8.0], false, C_BLAZE, Feature::Eyes)];
            for ring in 0..3 {
                let (radius, y) = match ring {
                    0 => (5.0, 15.0),
                    1 => (6.0, 10.0),
                    _ => (5.0, 5.0),
                };
                for i in 0..4 {
                    let angle = params.age * 2.6 + ring as f32 * 0.7
                        + i as f32 * std::f32::consts::TAU / 4.0;
                    parts.push(
                        MobPart::bx(angle.cos() * radius, y + bob, angle.sin() * radius, 2.0, 8.0, 2.0, tex::TILE_BLAZE, tex::TILE_BLAZE)
                            .sheet(EntitySheet::Blaze, [0.0, 16.0], [2.0, 8.0, 2.0], false, C_BLAZE, Feature::None),
                    );
                }
            }
            parts
        }
        Ghast => {
            // Cubo 16×16×16 (geometria ampliada) + 9 tentáculos.
            let bob = (params.age * 1.6).sin() * 1.9;
            let mut parts = vec![MobPart::bx(0.0, 12.0 + bob, 0.0, 40.0, 40.0, 40.0, tex::TILE_GHAST, tex::TILE_GHAST_FACE)
                .sheet(EntitySheet::Ghast, [0.0, 0.0], [16.0, 16.0, 16.0], false, C_GHAST, Feature::Face)];
            for ix in 0..3 {
                for iz in 0..3 {
                    let x = -13.0 + ix as f32 * 13.0;
                    let z = -13.0 + iz as f32 * 13.0;
                    let sway = (params.age * 2.0 + (ix * 3 + iz) as f32).sin() * 1.3;
                    let len = 10.0 + ((ix + iz) % 2) as f32 * 4.0;
                    parts.push(
                        MobPart::bx(x + sway, 12.0 + bob - len, z, 4.0, len, 4.0, tex::TILE_GHAST, tex::TILE_GHAST)
                            .sheet(EntitySheet::Ghast, [0.0, 0.0], [2.0, 12.0, 2.0], false, C_GHAST, Feature::None),
                    );
                }
            }
            parts
        }
        Creeper => {
            let sheet = EntitySheet::Creeper;
            let green = [89, 158, 57];
            let tile = tex::TILE_GRASS_SIDE;
            let mut parts = Vec::with_capacity(6);
            for (x, z, swing) in [
                (-2.0, -3.5, params.pose.leg_l), (2.0, -3.5, params.pose.leg_r),
                (-2.0, 3.5, params.pose.leg_r), (2.0, 3.5, params.pose.leg_l),
            ] {
                let mut foot = MobPart::bx(x, 0.0, z, 4.0, 6.0, 4.0, tile, tile)
                    .sheet(sheet, [0.0, 16.0], [4.0, 6.0, 4.0], x > 0.0, green, Feature::None)
                    .limb(swing);
                foot.pivot.y = 6.0 * PX;
                parts.push(foot);
            }
            parts.push(MobPart::bx(0.0, 6.0, 0.0, 8.0, 12.0, 4.0, tile, tile)
                .sheet(sheet, [16.0, 16.0], [8.0, 12.0, 4.0], false, green, Feature::None));
            parts.extend(head_parts(
                vec![MobPart::bx(0.0, 18.0, 0.0, 8.0, 8.0, 8.0, tile, tile)
                    .sheet(sheet, [0.0, 0.0], [8.0, 8.0, 8.0], false, green, Feature::Face)],
                [0.0, 18.0, 0.0], params, 0.0,
            ));
            parts
        }
        Skeleton|Stray => {
            let sheet = if kind==Stray{EntitySheet::StrayBody}else{EntitySheet::Skeleton};
            let bone = [202, 200, 181];
            let tile = tex::TILE_BONE;
            let mut parts = Vec::with_capacity(6);
            for (x, swing, mirror) in [(-2.0, params.pose.leg_l, false), (2.0, params.pose.leg_r, true)] {
                parts.push(MobPart::bx(x, 0.0, 0.0, 2.0, 12.0, 2.0, tile, tile)
                    .sheet(sheet, [0.0, 16.0], [2.0, 12.0, 2.0], mirror, bone, Feature::None)
                    .limb(swing));
            }
            parts.push(MobPart::bx(0.0, 12.0, 0.0, 8.0, 12.0, 4.0, tile, tile)
                .sheet(sheet, [16.0, 16.0], [8.0, 12.0, 4.0], false, bone, Feature::None));
            for (x, swing, mirror) in [(-5.0, params.pose.arm_l, false), (5.0, params.pose.arm_r, true)] {
                let mut arm = MobPart::bx(x, 12.0, 0.0, 2.0, 12.0, 2.0, tile, tile)
                    .sheet(sheet, [40.0, 16.0], [2.0, 12.0, 2.0], mirror, bone, Feature::None)
                    .limb(swing);
                arm.pivot.y = 24.0 * PX;
                parts.push(arm);
            }
            parts.extend(head_parts(
                vec![MobPart::bx(0.0, 24.0, 0.0, 8.0, 8.0, 8.0, tile, tile)
                    .sheet(sheet, [0.0, 0.0], [8.0, 8.0, 8.0], false, bone, Feature::Face)],
                [0.0, 24.0, 0.0], params, 0.0,
            ));
            if kind==Stray{
                // Java LayerDefinitions: Stray outer layer is the humanoid
                // mesh at dilation 0.25 px, 64x32. Hat adds 0.5 px.
                // Copy the existing skeleton's pivots/rotations as the
                // SkeletonClothingLayer does; do not create a second AI pose.
                let inflate=|mut p:MobPart,n:f32|{
                    let v=Vec3::new(n*PX,n*PX,n*PX);p.min=p.min-v;p.max=p.max+v;p
                };
                let mut hat=parts[5];hat.tex=PartTex::Sheet{sheet:EntitySheet::StrayBody,uv:[32.,0.],size:[8.,8.,8.],mirror:false};
                parts.push(inflate(hat,0.5));
                let cloth=EntitySheet::StrayClothing;
                let mut overlays=Vec::with_capacity(7);
                for (i,(x,mirror)) in [(-2.,false),(2.,true)].into_iter().enumerate(){
                    overlays.push(MobPart::bx(x,0.,0.,4.,12.,4.,tile,tile)
                        .sheet(cloth,[0.,16.],[4.,12.,4.],mirror,bone,Feature::None));
                    // rotations copied below
                    let _=i;
                }
                overlays.push(MobPart::bx(0.,12.,0.,8.,12.,4.,tile,tile).sheet(cloth,[16.,16.],[8.,12.,4.],false,bone,Feature::None));
                for (x,mirror) in [(-6.,false),(6.,true)]{
                    overlays.push(MobPart::bx(x,12.,0.,4.,12.,4.,tile,tile).sheet(cloth,[40.,16.],[4.,12.,4.],mirror,bone,Feature::None));
                }
                overlays.push(MobPart::bx(0.,24.,0.,8.,8.,8.,tile,tile).sheet(cloth,[0.,0.],[8.,8.,8.],false,bone,Feature::None));
                overlays.push(MobPart::bx(0.,24.,0.,8.,8.,8.,tile,tile).sheet(cloth,[32.,0.],[8.,8.,8.],false,bone,Feature::None));
                for (i,mut p) in overlays.into_iter().enumerate(){
                    let base=parts[i];p.pivot=base.pivot;p.pitch=base.pitch;p.yaw=base.yaw;p.roll=base.roll;
                    parts.push(inflate(p,if i==6{0.75}else{0.25}));
                }
            }
            parts
        }
        WitherSkeleton => {
            // Alto e fino: membros 2px, torso de costelas, crânio
            // grande, espada de pedra girando com o braço.
            let mut parts = Vec::new();
            for (cx, swing, mirror) in [
                (-2.0, params.pose.leg_l, false),
                (2.0, params.pose.leg_r, true),
            ] {
                parts.push(
                    MobPart::bx(cx, 0.0, 0.0, 2.0, 15.0, 2.0, tex::TILE_WITHER_SKELETON, tex::TILE_WITHER_SKELETON)
                        .sheet(EntitySheet::WitherSkeleton, [0.0, 16.0], [2.0, 14.0, 2.0], mirror, C_WITHER, Feature::None)
                        .limb(swing),
                );
            }
            parts.push(
                MobPart::bx(0.0, 15.0, 0.0, 8.0, 12.0, 4.0, tex::TILE_WITHER_SKELETON, tex::TILE_WITHER_SKELETON)
                    .sheet(EntitySheet::WitherSkeleton, [16.0, 16.0], [8.0, 12.0, 4.0], false, C_WITHER, Feature::None),
            );
            for (cx, swing, mirror) in [
                (-5.0, params.pose.arm_l, false),
                (5.0, params.pose.arm_r, true),
            ] {
                let mut arm = MobPart::bx(cx, 15.0, 0.0, 2.0, 14.0, 2.0, tex::TILE_WITHER_SKELETON, tex::TILE_WITHER_SKELETON)
                    .sheet(EntitySheet::WitherSkeleton, [40.0, 16.0], [2.0, 14.0, 2.0], mirror, C_WITHER, Feature::None)
                    .limb(swing);
                arm.pivot.y = 27.0 * PX;
                parts.push(arm);
            }
            parts.extend(head_parts(
                vec![MobPart::bx(0.0, 27.0, 0.0, 9.0, 9.0, 9.0, tex::TILE_WITHER_SKELETON, tex::TILE_WITHER_SKELETON_FACE)
                    .sheet(EntitySheet::WitherSkeleton, [0.0, 0.0], [8.0, 8.0, 8.0], false, C_WITHER, Feature::Face)],
                [0.0, 27.0, 0.0],
                params,
                0.0,
            ));
            let shoulder = Vec3::new(5.0 * PX, 27.0 * PX, 0.0);
            let pitch = params.pose.arm_r;
            parts.push(
                MobPart::bx(5.0, 5.0, 0.0, 2.0, 9.0, 1.0, tex::TILE_STONE, tex::TILE_STONE)
                    .rotated(shoulder, pitch, 0.0, 0.0),
            );
            parts.push(
                MobPart::bx(5.0, 14.0, 0.0, 4.0, 1.0, 2.0, tex::TILE_STONE, tex::TILE_STONE)
                    .rotated(shoulder, pitch, 0.0, 0.0),
            );
            parts
        }
    }
}


// ---- objetos-entidade: cama, baú, crânio, cristal (v7) ----
//
// No vanilla cama/baú/crânio/cristal NÃO são modelo de bloco: são
// entidade com folha própria (entity/bed, entity/chest...). Antes
// o TechCraft desenhava caixa de bloco com tile plano — lateral da
// cama de terra, travesseiro de terra, baú liso com fecho deslocado
// (fotos do David, 2026-12-12). Agora são caixas estilo vanilla
// amostrando a folha do pacote dele; sem pacote, folha procedural
// no mesmo layout. Origem no centro do bloco, chão em y=0, frente
// = -Z (cabeceira da cama / frente do baú / rosto do crânio).
// Quem desenha (meshing) gira pelo facing do bloco.

const C_BED: [u8; 3] = [176, 46, 38];
const C_BED_WOOD: [u8; 3] = [140, 108, 66];
const C_CHEST: [u8; 3] = [150, 108, 54];
const C_CHEST_DARK: [u8; 3] = [110, 78, 38];
const C_CRYSTAL: [u8; 3] = [196, 120, 220];
const C_CRYSTAL_BASE: [u8; 3] = [70, 66, 78];

/// Metade da cama (`head` = cabeceira com travesseiro). Colchão
/// 16×6×16 deitado: a caixa da folha é 16×16×6 em pé (UV em
/// (0,0) cabeceira, (0,22) pés) e gira 90°, igual ao corpo de
/// quadrúpede — a face norte da folha (travesseiro + cobertor)
/// vira o topo. Pés 3×3×3 nos cantos (UV em (50,0)).
pub fn bed_parts(head: bool) -> Vec<MobPart> {
    let uv = if head { [0.0, 0.0] } else { [0.0, 22.0] };
    let mut parts = vec![MobPart::bx(0.0, -2.0, 0.0, 16.0, 16.0, 6.0, tex::TILE_BED_TOP, tex::TILE_BED_TOP)
        .sheet(EntitySheet::Bed, uv, [16.0, 16.0, 6.0], false, C_BED, Feature::None)
        .rotated(
            Vec3::new(0.0, 6.0 * PX, 0.0),
            std::f32::consts::FRAC_PI_2,
            0.0,
            0.0,
        )];
    for (cx, cz) in [(-6.5, -6.5), (6.5, -6.5), (-6.5, 6.5), (6.5, 6.5)] {
        parts.push(
            MobPart::bx(cx, 0.0, cz, 3.0, 3.0, 3.0, tex::TILE_PLANKS, tex::TILE_PLANKS)
                .sheet(EntitySheet::Bed, [50.0, 0.0], [3.0, 3.0, 3.0], false, C_BED_WOOD, Feature::None),
        );
    }
    parts
}

/// Baú: corpo 14×10×14 (UV (0,19)), tampa 14×5×14 (UV (0,0)) e
/// fecho 2×4×1 na frente (UV (0,0), o cantinho cinza da folha),
/// pendurado sobre a junção tampa/corpo.
pub fn chest_parts() -> Vec<MobPart> {
    vec![
        MobPart::bx(0.0, 0.0, 0.0, 14.0, 10.0, 14.0, tex::TILE_CHEST_SIDE, tex::TILE_CHEST_SIDE)
            .sheet(EntitySheet::Chest, [0.0, 19.0], [14.0, 10.0, 14.0], false, C_CHEST, Feature::None),
        MobPart::bx(0.0, 10.0, 0.0, 14.0, 5.0, 14.0, tex::TILE_CHEST_TOP, tex::TILE_CHEST_SIDE)
            .sheet(EntitySheet::Chest, [0.0, 0.0], [14.0, 5.0, 14.0], false, C_CHEST, Feature::None),
        MobPart::bx(0.0, 7.0, -7.5, 2.0, 4.0, 1.0, tex::TILE_CHEST_SIDE, tex::TILE_CHEST_SIDE)
            .sheet(EntitySheet::Chest, [0.0, 0.0], [2.0, 4.0, 1.0], false, [168, 168, 172], Feature::None),
    ]
}

/// Mesma estrutura de tampa, corpo e fecho, com folha própria.
pub fn ender_chest_parts() -> Vec<MobPart> {
    let mut parts = chest_parts();
    for (i, p) in parts.iter_mut().enumerate() {
        if let PartTex::Sheet { sheet, .. } = &mut p.tex {
            *sheet = EntitySheet::EnderChest;
        }
        p.paint = if i == 2 { [172, 140, 77] } else { [38, 65, 65] };
    }
    parts
}

/// Modelo do mesmo baú com tampa e corpo estendidos até a costura.
pub fn chest_parts_for_pose(half:crate::storage::ChestHalf)->Vec<MobPart> {
    use crate::storage::ChestHalf;
    let mut parts=chest_parts();
    if half!=ChestHalf::Single {
        let positive=half==ChestHalf::Left;
        for p in &mut parts[..2] {
            if positive {p.max.x=0.5;} else {p.min.x=-0.5;}
        }
        // Fecho único no meio, renderizado em duas partes no mesmo plano.
        let clasp=&mut parts[2];
        if positive {clasp.min.x=7.*PX;clasp.max.x=8.*PX;}
        else {clasp.min.x=-8.*PX;clasp.max.x=-7.*PX;}
    }
    parts
}

/// Crânio de wither: caixa 8³ amostrando a cabeça da folha do
/// esqueleto wither (rosto na frente), em vez de tile plano.
pub fn skull_parts() -> Vec<MobPart> {
    vec![MobPart::bx(0.0, 0.0, 0.0, 8.0, 8.0, 8.0, tex::TILE_WITHER_SKELETON, tex::TILE_WITHER_SKELETON_FACE)
        .sheet(EntitySheet::WitherSkeleton, [0.0, 0.0], [8.0, 8.0, 8.0], false, C_WITHER, Feature::Face)]
}

/// Cristal do fim: base 14×3×14 (UV (0,32) tamanho 24×8×24),
/// vidro externo 12³ (UV (0,0) tamanho 16³, forma vem do alfa),
/// núcleo 8³ girado 45° e miolo 4³ (UV (64,0) tamanho 16³).
pub fn crystal_parts() -> Vec<MobPart> {
    vec![
        MobPart::bx(0.0, 0.0, 0.0, 14.0, 3.0, 14.0, tex::TILE_OBSIDIAN, tex::TILE_OBSIDIAN)
            .sheet(EntitySheet::EndCrystal, [0.0, 32.0], [24.0, 8.0, 24.0], false, C_CRYSTAL_BASE, Feature::None),
        MobPart::bx(0.0, 3.0, 0.0, 12.0, 12.0, 12.0, tex::TILE_CRYSTAL, tex::TILE_CRYSTAL)
            .sheet(EntitySheet::EndCrystal, [0.0, 0.0], [16.0, 16.0, 16.0], false, [220, 200, 235], Feature::None),
        MobPart::bx(0.0, 5.0, 0.0, 8.0, 8.0, 8.0, tex::TILE_CRYSTAL, tex::TILE_CRYSTAL)
            .sheet(EntitySheet::EndCrystal, [64.0, 0.0], [16.0, 16.0, 16.0], false, C_CRYSTAL, Feature::None)
            .rotated(Vec3::new(0.0, 9.0 * PX, 0.0), 0.0, std::f32::consts::FRAC_PI_4, 0.0),
        MobPart::bx(0.0, 7.0, 0.0, 4.0, 4.0, 4.0, tex::TILE_CRYSTAL, tex::TILE_CRYSTAL)
            .sheet(EntitySheet::EndCrystal, [64.0, 0.0], [16.0, 16.0, 16.0], false, [232, 170, 245], Feature::None),
    ]
}

pub const ALL_MOBS: [MobKind; 28] = [
    MobKind::Pig,
    MobKind::Sheep,
    MobKind::Rabbit,
    MobKind::Zombie,
    MobKind::PigZombie,
    MobKind::Villager,
    MobKind::Golem,
    MobKind::Enderman,
    MobKind::Spider,
    MobKind::Blaze,
    MobKind::Ghast,
    MobKind::WitherSkeleton,
    MobKind::Cow,
    MobKind::Chicken,
    MobKind::Skeleton,
    MobKind::Creeper,MobKind::Squid,MobKind::GlowSquid,MobKind::MooshroomRed,MobKind::MooshroomBrown,MobKind::Wolf,MobKind::Armadillo,MobKind::Witch,MobKind::Slime,MobKind::MagmaCube,MobKind::Husk,MobKind::CaveSpider,MobKind::Stray,
];


// ---- chefes: dragão do vazio e wither (caixas estilo vanilla) ----
//
// Mesma convenção dos mobs, com origem no CENTRO do corpo (é onde
// `DragonBoss::pos`/`WitherBoss::pos` apontam) e frente = -Z.
// Dimensões/offsets clássicos das folhas `entity/enderdragon/dragon`
// (256×256) e `entity/wither/wither` (64×64) do pacote do David,
// lidas em runtime; sem pacote, folha procedural no mesmo layout.
// Hitboxes não mudam (AABB existentes em endgame.rs/wither.rs).

const C_DRAGON: [u8; 3] = [56, 50, 68];
const C_DRAGON_WING: [u8; 3] = [44, 40, 56];
const C_WITHER_BOSS: [u8; 3] = [52, 52, 56];

fn scale_parts(parts: &mut [MobPart], scale: f32) {
    for part in parts.iter_mut() {
        part.min = part.min * scale;
        part.max = part.max * scale;
        part.pivot = part.pivot * scale;
    }
}

/// Segmento de pescoço/cauda do dragão (caixa clássica da folha).
/// UV (196,0): em (180,0) topo e oeste caíam em área transparente
/// da folha (auditoria de alfa com o pacote, 2026-12-12).
fn dragon_segment(cx: f32, cy: f32, cz: f32, size: f32, yaw: f32, pitch: f32) -> MobPart {
    MobPart::bx(cx, cy - size / 2.0, cz, size, size, size, tex::TILE_DRAGON, tex::TILE_DRAGON)
        .sheet(
            EntitySheet::Dragon,
            [196.0, 0.0],
            [12.0, 12.0, 12.0],
            false,
            C_DRAGON,
            Feature::None,
        )
        .rotated(Vec3::new(cx * PX, cy * PX, cz * PX), pitch, yaw, 0.0)
}

fn dragon_head_parts(time: Option<f32>) -> Vec<MobPart> {
    // Cabeça 12×5×16 + mandíbula 12×4×16 abrindo no pivô traseiro,
    // chifres e narinas. Grupo gira junto no fim do pescoço.
    let head_pitch = time.map_or(0.0, |t| (t * 2.6).sin() * 0.08);
    let head_pivot = Vec3::new(0.0, 13.0 * PX, -78.0 * PX);
    let jaw_open = time.map_or(0.0, |t| -(0.10 + 0.10 * (t * 1.7).sin().max(0.0)));
    let mut head = vec![
        MobPart::bx(0.0, 11.0, -86.0, 12.0, 5.0, 16.0, tex::TILE_DRAGON, tex::TILE_DRAGON_FACE)
            .sheet(
                EntitySheet::Dragon,
                [176.0, 44.0],
                [12.0, 5.0, 16.0],
                false,
                C_DRAGON,
                Feature::GlowFace([216, 84, 255]),
            ),
        MobPart::bx(0.0, 7.0, -86.0, 12.0, 4.0, 16.0, tex::TILE_DRAGON, tex::TILE_DRAGON_FACE)
            .sheet(
                EntitySheet::Dragon,
                [176.0, 65.0],
                [12.0, 4.0, 16.0],
                false,
                C_DRAGON,
                Feature::None,
            )
            .rotated(head_pivot, jaw_open, 0.0, 0.0),
    ];
    for side in [-1.0f32, 1.0] {
        // Chifre inclinado para trás e narina saliente.
        head.push(
            MobPart::bx(side * 4.0, 15.0, -80.0, 2.0, 7.0, 2.0, tex::TILE_DRAGON, tex::TILE_DRAGON)
                .sheet(EntitySheet::Dragon, [196.0, 0.0], [12.0, 12.0, 12.0], false, C_DRAGON, Feature::None)
                .rotated(Vec3::new(side * 4.0 * PX, 15.0 * PX, -80.0 * PX), 0.45, 0.0, -side * 0.18),
        );
        head.push(
            MobPart::bx(side * 3.0, 14.0, -93.0, 2.0, 2.0, 4.0, tex::TILE_DRAGON, tex::TILE_DRAGON)
                .sheet(EntitySheet::Dragon, [196.0, 0.0], [12.0, 12.0, 12.0], false, C_DRAGON, Feature::None),
        );
    }
    for part in &mut head {
        let (pitch, yaw, roll) = (part.pitch, part.yaw, part.roll);
        // Mandíbula/chifres já têm rotação própria: soma o balanço
        // da cabeça só nas peças sem rotação (crânio/narinas).
        if pitch == 0.0 && yaw == 0.0 && roll == 0.0 {
            *part = part.rotated(head_pivot, head_pitch, 0.0, 0.0);
        }
    }
    head
}

/// As seis caixas da cabeça, no tamanho de troféu, com a mandíbula em repouso.
pub fn dragon_trophy_parts(wall: bool) -> Vec<MobPart> {
    let mut head=dragon_head_parts(None);
    let origin=Vec3::new(0.0,7.0*PX,-86.0*PX);
    let offset=if wall { Vec3::new(0.0,0.12,0.17) } else { Vec3::ZERO };
    let local=|p:Vec3| (p-origin)*0.65+offset;
    for p in &mut head {
        p.min=local(p.min);
        p.max=local(p.max);
        p.pivot=local(p.pivot);
    }
    head
}

/// Modelo do dragão do vazio: corpo segmentado (pescoço de 5
/// segmentos, cauda de 8 afinando e ondulando), cabeça com
/// mandíbula que abre, asas membranosas de dois segmentos batendo
/// no pivô do ombro e pernas recolhidas. `time` em segundos (o
/// mesmo relógio do bater de asas anterior, 5,2 rad/s).
/// Escala 0,75 das medidas clássicas: envergadura ~11 blocos e
/// comprimento ~10, como o modelo anterior (a hitbox ±3/±1,6
/// continua cobrindo corpo e base do pescoço).
pub fn dragon_parts(time: f32) -> Vec<MobPart> {
    let t = if time.is_finite() { time } else { 0.0 };
    let mut parts = Vec::with_capacity(40);
    // Corpo 24×24×64.
    parts.push(
        MobPart::bx(0.0, -12.0, 0.0, 24.0, 24.0, 64.0, tex::TILE_DRAGON, tex::TILE_DRAGON)
            .sheet(EntitySheet::Dragon, [0.0, 0.0], [24.0, 24.0, 64.0], false, C_DRAGON, Feature::None),
    );
    // Pescoço: 5 segmentos subindo até a cabeça, balanço suave.
    let neck_bob = (t * 2.6).sin() * 0.05;
    for i in 0..5 {
        let f = i as f32;
        let cz = -37.0 - f * 9.5;
        let cy = 3.0 + f * 2.6 + (t * 2.6 - f * 0.5).sin() * 0.8;
        parts.push(dragon_segment(0.0, cy, cz, 12.0 - f * 0.4, 0.0, neck_bob));
    }
    parts.extend(dragon_head_parts(Some(t)));
    // Cauda: 8 segmentos afinando, onda lateral crescente.
    for i in 0..8 {
        let f = i as f32;
        let size = 12.0 - f * 0.85;
        let cz = 36.0 + f * 7.5;
        let cy = -1.0 - f * 0.7 + (t * 2.2 - f * 0.65).sin() * (0.5 + f * 0.22);
        let cx = (t * 2.2 - f * 0.65).cos() * f * 0.55;
        let yaw = (t * 2.2 - f * 0.65).cos() * 0.05 * (1.0 + f * 0.35);
        parts.push(dragon_segment(cx, cy, cz, size, yaw, 0.0));
    }
    // Asas: osso + membrana por segmento (interno/externo), batendo
    // no ombro; o segmento externo dobra um pouco mais (ponta atrás).
    let flap = (t * 5.2).sin() * 0.40 + 0.08;
    for side in [-1.0f32, 1.0] {
        let root = Vec3::new(side * 11.0 * PX, 9.0 * PX, -10.0 * PX);
        for (seg, rect_y) in [(0usize, 88.0f32), (1, 144.0)] {
            let cx = side * (40.0 + seg as f32 * 56.0);
            let roll = side * (flap + seg as f32 * 0.10);
            // Osso da borda de ataque: caixa 56×8×8 em (112,88) da
            // folha (antes reusava o segmento e o topo sumia).
            parts.push(
                MobPart::bx(cx, 7.0, -10.0, 56.0, 7.0, 8.0, tex::TILE_DRAGON, tex::TILE_DRAGON)
                    .sheet(
                        EntitySheet::Dragon,
                        [112.0, 88.0],
                        [56.0, 8.0, 8.0],
                        side < 0.0,
                        C_DRAGON,
                        Feature::None,
                    )
                    .rotated(root, 0.0, 0.0, roll),
            );
            // Membrana plana atrás do osso (forma vem do alfa).
            parts.push(
                MobPart::bx(cx, 7.0, 11.0, 56.0, 1.0, 42.0, tex::TILE_DRAGON, tex::TILE_DRAGON)
                    .flat(
                        EntitySheet::Dragon,
                        [0.0, rect_y, 56.0, 56.0],
                        side < 0.0,
                        C_DRAGON_WING,
                    )
                    .rotated(root, 0.0, 0.0, roll),
            );
        }
    }
    // Pernas recolhidas: coxa, canela e pé com garras.
    for side in [-1.0f32, 1.0] {
        for (cz, front) in [(-20.0f32, true), (20.0, false)] {
            let swing = (t * 5.2 + if front { 0.0 } else { 1.4 }).sin() * 0.06;
            let hip = Vec3::new(side * 10.0 * PX, -10.0 * PX, cz * PX);
            parts.push(
                MobPart::bx(side * 10.0, -25.0, cz, 10.0, 16.0, 11.0, tex::TILE_DRAGON, tex::TILE_DRAGON)
                    .sheet(EntitySheet::Dragon, [112.0, 104.0], [8.0, 24.0, 8.0], side < 0.0, C_DRAGON, Feature::None)
                    .rotated(hip, swing, 0.0, 0.0),
            );
            // Canela: a folha só pinta metade do retângulo em
            // (160,104) (trás/leste 17% opacos); reusa o da coxa,
            // todo opaco e no mesmo tom, para não abrir buraco.
            parts.push(
                MobPart::bx(side * 10.0, -38.0, cz + 2.0, 8.0, 14.0, 9.0, tex::TILE_DRAGON, tex::TILE_DRAGON)
                    .sheet(EntitySheet::Dragon, [112.0, 104.0], [8.0, 24.0, 8.0], side < 0.0, C_DRAGON, Feature::None)
                    .rotated(hip, swing, 0.0, 0.0),
            );
            // Pé: caixa 10×6×10 pintada em (192,104) da folha.
            parts.push(
                MobPart::bx(side * 10.0, -40.0, cz - 2.0, 10.0, 5.0, 17.0, tex::TILE_DRAGON, tex::TILE_DRAGON)
                    .sheet(EntitySheet::Dragon, [192.0, 104.0], [10.0, 6.0, 10.0], side < 0.0, C_DRAGON, Feature::None)
                    .rotated(hip, swing, 0.0, 0.0),
            );
        }
    }
    scale_parts(&mut parts, 0.75);
    parts
}

/// Modelo do chefe wither: cabeça central 8³, laterais 6³ nos
/// ombros (olhando para lados alternados), caixa torácica de
/// costelas 20×10×6, coluna/cauda segmentada afinando e balançando.
/// `sheet` escolhe normal/armadura/invulnerável (mesmo layout).
/// Origem no centro do corpo; altura total ~3,4 blocos (hitbox
/// ±1,7 existente).
pub fn wither_parts(time: f32, sheet: EntitySheet) -> Vec<MobPart> {
    let t = if time.is_finite() { time } else { 0.0 };
    let sheet = match sheet {
        EntitySheet::WitherArmor | EntitySheet::WitherInvulnerable => sheet,
        _ => EntitySheet::WitherBoss,
    };
    let mut parts = Vec::with_capacity(16);
    // Caixa torácica (costelas).
    parts.push(
        MobPart::bx(0.0, 4.0, 0.0, 18.0, 10.0, 6.0, tex::TILE_WITHER_BOSS, tex::TILE_WITHER_BOSS)
            .sheet(sheet, [0.0, 16.0], [20.0, 10.0, 6.0], false, C_WITHER_BOSS, Feature::None)
            .rotated(Vec3::new(0.0, 9.0 * PX, 0.0), (t * 1.8).sin() * 0.04, 0.0, 0.0),
    );
    // Coluna/cauda: segmentos afinando para baixo e para trás,
    // balanço lateral crescente (flutuar). UV da caixa sólida em
    // (0,36) da folha; reusar o retângulo das costelas deixava os
    // lados 60% transparentes (segmentos flutuando de lado).
    for i in 0..4 {
        let f = i as f32;
        let (w, h, d) = (10.0 - f * 1.8, 8.0 - f * 0.7, 5.0 - f * 0.5);
        let cy = 0.0 - f * 6.2;
        let cz = 0.5 + f * 1.0;
        let cx = (t * 1.8 - f * 0.7).sin() * f * 0.8;
        parts.push(
            MobPart::bx(cx, cy - h / 2.0, cz, w, h, d, tex::TILE_WITHER_BOSS, tex::TILE_WITHER_BOSS)
                .sheet(sheet, [0.0, 36.0], [8.0, 8.0, 8.0], false, C_WITHER_BOSS, Feature::None)
                .rotated(
                    Vec3::new(cx * PX, cy * PX, cz * PX),
                    0.04 + f * 0.02,
                    (t * 1.8 - f * 0.7).cos() * 0.06 * f,
                    0.0,
                ),
        );
    }
    // Cabeça central 8³, olhando ao redor devagar.
    parts.push(
        MobPart::bx(0.0, 14.0, 0.0, 8.0, 8.0, 8.0, tex::TILE_WITHER_BOSS, tex::TILE_WITHER_BOSS_FACE)
            .sheet(
                sheet,
                [0.0, 0.0],
                [8.0, 8.0, 8.0],
                false,
                C_WITHER_BOSS,
                Feature::GlowFace([240, 244, 248]),
            )
            .rotated(
                Vec3::new(0.0, 14.0 * PX, 0.0),
                (t * 1.3).sin() * 0.07,
                (t * 0.7).sin() * 0.28,
                0.0,
            ),
    );
    // Cabeças laterais 6³ nos ombros, fases opostas, com pescoço.
    for side in [-1.0f32, 1.0] {
        parts.push(
            MobPart::bx(side * 9.5, 10.5, 0.0, 5.0, 4.0, 4.0, tex::TILE_WITHER_BOSS, tex::TILE_WITHER_BOSS)
                .sheet(sheet, [0.0, 16.0], [20.0, 10.0, 6.0], side < 0.0, C_WITHER_BOSS, Feature::None),
        );
        let phase = if side < 0.0 { 0.0 } else { std::f32::consts::PI };
        parts.push(
            MobPart::bx(side * 12.5, 11.5, 0.0, 6.0, 6.0, 6.0, tex::TILE_WITHER_BOSS, tex::TILE_WITHER_BOSS_FACE)
                .sheet(
                    sheet,
                    [32.0, 0.0],
                    [6.0, 6.0, 6.0],
                    side < 0.0,
                    C_WITHER_BOSS,
                    Feature::GlowFace([240, 244, 248]),
                )
                .rotated(
                    Vec3::new(side * 12.5 * PX, 11.5 * PX, 0.0),
                    (t * 1.9 + phase).sin() * 0.10,
                    side * 0.22 + (t * 1.1 + phase).sin() * 0.30,
                    0.0,
                ),
        );
    }
    parts
}

/// Folha procedural (sem pacote): pinta os retângulos UV de cada
/// parte com a cor dela + detalhe simples, no mesmo layout da folha
/// clássica. Devolve RGBA 64×64 (camada do atlas).
/// Modelo próprio com UV da folha de entidade local 64x32.
pub fn sign_parts(wall:bool)->Vec<MobPart>{
    let sheet=EntitySheet::SignOak;
    let mut parts=vec![MobPart::bx(0.,if wall{4.}else{8.},if wall{7.}else{0.},16.,8.,4./3.,tex::TILE_PLANKS,tex::TILE_PLANKS)
        .sheet(sheet,[0.,0.],[24.,12.,2.],false,[174,130,79],Feature::None)];
    if !wall{
        parts.push(MobPart::bx(0.,0.,0.,4./3.,8.,4./3.,tex::TILE_PLANKS,tex::TILE_PLANKS)
            .sheet(sheet,[0.,14.],[2.,14.,2.],false,[162,113,65],Feature::None));
    }
    parts
}
/// Dry hanging sign candidate with distinct board/chain/bracket. Exact
/// Java renderer geometry and UV offsets require original visual comparison.
pub fn hanging_sign_parts(pose:crate::hanging_sign::HangingPose)->Vec<MobPart>{
    use crate::hanging_sign::HangingPose;
    let sheet=EntitySheet::HangingSignOak;let wood=tex::TILE_STRIPPED_OAK_SIDE;
    let mut parts=vec![MobPart::bx(0.,0.,0.,14.,8.,2.,wood,wood).sheet(sheet,[0.,12.],[14.,8.,2.],false,[174,130,79],Feature::None)];
    if matches!(pose,HangingPose::Wall{..}){
        parts.push(MobPart::bx(0.,14.,0.,16.,2.,3.,wood,wood).sheet(sheet,[0.,0.],[16.,2.,3.],false,[174,130,79],Feature::None));
    }
    let attached=matches!(pose,HangingPose::Ceiling{attached:true,..});
    for side in [-1.,1.]{
        let chain=MobPart::bx(side*4.5,8.,0.,1.,8.,1.,tex::TILE_CHAIN_BLOCK,tex::TILE_CHAIN_BLOCK);
        parts.push(if attached{chain.rotated(Vec3::new(side*4.5*PX,8.*PX,0.),0.,0.,side*0.4)}else{chain});
    }
    parts
}
/// Own default armless shape, using locally-installed stand sheet.
pub fn armor_stand_parts_qa()->Vec<MobPart>{
    let tex=tex::TILE_PLANKS;let sheet=EntitySheet::ArmorStand;
    let mut v=vec![
        MobPart::bx(0.,0.,0.,12.,1.,12.,tex::TILE_SMOOTH_STONE,tex::TILE_SMOOTH_STONE),
        MobPart::bx(0.,13.,0.,3.,10.,3.,tex,tex).sheet(sheet,[0.,0.],[3.,10.,3.],false,[148,106,60],Feature::None),
        MobPart::bx(0.,23.,0.,10.,3.,3.,tex,tex).sheet(sheet,[0.,16.],[10.,3.,3.],false,[148,106,60],Feature::None),
        MobPart::bx(0.,26.,0.,2.,6.,2.,tex,tex).sheet(sheet,[28.,0.],[2.,6.,2.],false,[148,106,60],Feature::None),
    ];
    for sx in [-2.,2.]{v.push(MobPart::bx(sx,1.,0.,2.,12.,2.,tex,tex).sheet(sheet,[0.,30.],[2.,12.,2.],false,[148,106,60],Feature::None));}
    v
}
/// Geometria independente em UV da folha Java local. Sem assets embutidos.
pub fn bee_parts(sheet:EntitySheet,time:f32,stung:bool)->Vec<MobPart>{
    let tex=tex::TILE_HONEYCOMB;
    let angry=matches!(sheet,EntitySheet::BeeAngry|EntitySheet::BeeAngryNectar);
    let mut out=vec![MobPart::bx(0.,0.,0.,7.,7.,10.,tex,tex)
        .sheet(sheet,[0.,0.],[7.,7.,10.],false,if angry{[226,143,25]}else{[235,181,37]},Feature::None)];
    if !stung{out.push(MobPart::bx(0.,2.5,5.5,0.8,1.,2.,tex,tex).sheet(sheet,[26.,7.],[0.,1.,2.],false,[45,32,17],Feature::None));}
    for side in [-1.,1.]{
        out.push(MobPart::bx(side*2.,7.,-3.8,1.,2.,1.,tex,tex).sheet(sheet,[2.,0.],[1.,2.,1.],side<0.,[53,38,23],Feature::None));
        let flap=(time*46.).sin()*0.8;
        out.push(MobPart::bx(side*5.5,6.7,0.,9.,0.01,6.,tex,tex).flat(sheet,[0.,18.,9.,6.],side<0.,[238,232,205])
            .rotated(Vec3::new(side*2.5*PX,6.7*PX,0.),0.,0.,side*flap));
        for z in [-2.5,0.,2.5]{out.push(MobPart::bx(side*1.8,-1.8,z,0.7,2.,0.7,tex,tex).sheet(sheet,[26.,1.],[1.,2.,1.],side<0.,[53,38,23],Feature::None));}
    }
    out
}
/// Classic pale wolf UV layout, rendered from the installed Java sheet.
pub fn wolf_parts(sheet:EntitySheet,sitting:bool,swing:f32)->Vec<MobPart>{
    let base=[155,152,148];let t=tex::TILE_WOOL;
    let body_y=if sitting{3.}else{7.};
    let head_y=if sitting{8.}else{10.};
    let mut parts=vec![
        MobPart::bx(0.,body_y,1.8,6.,6.,9.,t,t).sheet(sheet,[18.,14.],[6.,9.,6.],false,base,Feature::None),
        MobPart::bx(0.,body_y,-3.,8.,7.,6.,t,t).sheet(sheet,[21.,0.],[8.,6.,7.],false,base,Feature::None),
        MobPart::bx(0.,head_y,-6.,6.,6.,4.,t,t).sheet(sheet,[0.,0.],[6.,6.,4.],false,[180,177,171],Feature::Eyes),
        MobPart::bx(0.,head_y+0.2,-9.5,3.,3.,4.,t,t).sheet(sheet,[0.,14.],[3.,3.,4.],false,[172,169,162],Feature::Snout),
    ];
    for x in [-2.,2.]{
        parts.push(MobPart::bx(x,head_y+5.,-6.,2.,2.,1.,t,t).sheet(sheet,[16.,14.],[2.,2.,1.],x>0.,base,Feature::None));
    }
    for (i,(x,z)) in [(-2.1,-3.5),(2.1,-3.5),(-2.1,4.),(2.1,4.)].into_iter().enumerate(){
        let h=if sitting{4.}else{7.};
        let part=MobPart::bx(x,0.,z,2.,h,2.,t,t).sheet(sheet,[0.,18.],[2.,8.,2.],x>0.,base,Feature::None);
        parts.push(if sitting{part}else{part.limb(if i==0||i==3{swing}else{-swing})});
    }
    let tail=MobPart::bx(0.,body_y+1.,6.4,2.,6.,2.,t,t).sheet(sheet,[9.,18.],[2.,8.,2.],false,base,Feature::None)
        .rotated(Vec3::new(0.,(body_y+1.)*PX,6.4*PX),if sitting{0.55}else{-0.65},0.,0.);
    parts.push(tail);
    parts
}

/// Candidate model; shell hides head and feet when curled. UV calibration
/// against the player's Java installation is still pending.
fn armadillo_parts(rolled:bool,swing:f32)->Vec<MobPart>{
    let t=tex::TILE_WOOL;let sheet=EntitySheet::Armadillo;let brown=[157,113,88];
    let mut parts=vec![MobPart::bx(0.,if rolled{0.}else{3.},0.,9.,8.,11.,t,t)
        .sheet(sheet,[0.,0.],[9.,8.,11.],false,brown,Feature::None)];
    if !rolled{
        parts.push(MobPart::bx(0.,3.,-6.8,5.,5.,5.,t,t).sheet(sheet,[0.,24.],[5.,5.,5.],false,[171,125,99],Feature::Eyes));
        for (i,(x,z)) in [(-2.6,-3.),(2.6,-3.),(-2.6,3.),(2.6,3.)].into_iter().enumerate(){
            parts.push(MobPart::bx(x,0.,z,2.,3.,2.,t,t).sheet(sheet,[24.,25.],[2.,3.,2.],x>0.,brown,Feature::None)
                .limb(if i==0||i==3{swing}else{-swing}));
        }
        parts.push(MobPart::bx(0.,4.,6.5,2.,2.,5.,t,t).sheet(sheet,[34.,25.],[2.,2.,5.],false,brown,Feature::None));
    }
    parts
}

/// Articulação e proporções verificadas na referência Java 1.21.1.
/// Geometria local do TechCraft, tabela fixa de 8 partes; faces no gerador compartilhado.
/// A folha já foi convertida uma vez na inicialização.
pub fn salmon_parts(ticks:f32,wet:bool)->[MobPart;8]{
    let sheet=EntitySheet::Salmon;let t=tex::TILE_WOOL;
    let paint=[153,98,98];
    let box_part=|cx,y,z,w,h,d,uv,size,color|MobPart::bx(cx,y,z,w,h,d,t,t)
        .sheet(sheet,uv,size,false,color,Feature::None);
    // Inverte Y do desenho, centraliza o comprimento no espaço do motor.
    let pivot=Vec3::new(0.,2.5*PX,-1.5*PX);
    let bend=-(if wet{1.}else{1.3})*0.25*((if wet{1.}else{1.7})*0.6*ticks).sin();
    [
        box_part(0.,0.,-5.5,3.,5.,8.,[0.,0.],[3.,5.,8.],paint),
        box_part(0.,0.,2.5,3.,5.,8.,[0.,13.],[3.,5.,8.],paint).rotated(pivot,0.,bend,0.),
        box_part(0.,0.5,-11.,2.,4.,3.,[22.,0.],[2.,4.,3.],[115,106,93]),
        box_part(0.,0.,9.5,0.,5.,6.,[20.,10.],[0.,5.,6.],[105,90,84]).rotated(pivot,0.,bend,0.),
        box_part(0.,5.,-3.,0.,2.,3.,[2.,1.],[0.,2.,3.],[107,88,76]),
        box_part(0.,5.,-0.5,0.,2.,4.,[0.,2.],[0.,2.,4.],[107,88,76]).rotated(pivot,0.,bend,0.),
        // Membrana lateral: a área útil da folha é 2×2; evita amostrar
        // coordenadas negativas de uma face degenerada do modelo Java.
        MobPart::bx(-2.5,1.,-8.5,2.,0.,2.,t,t).flat(sheet,[0.,0.,2.,2.],true,[101,83,73])
            .rotated(Vec3::new(-1.5*PX,1.*PX,-9.5*PX),0.,0.,0.785398),
        MobPart::bx(2.5,1.,-8.5,2.,0.,2.,t,t).flat(sheet,[2.,0.,2.,2.],false,[101,83,73])
            .rotated(Vec3::new(1.5*PX,1.*PX,-9.5*PX),0.,0.,-0.785398),
    ]
}
/// Dimensões, pivôs e folhas de cada estágio auditados em Java 1.21.1.
/// Tabela de formas, conversão para o sistema local Y-up. Sem assets embutidos.
#[derive(Clone,Copy)]
struct PuffShape{uv:[f32;2],origin:[f32;3],size:[f32;3],pivot:[f32;3],rotation:[f32;3],fin:i8}
const fn puff_shape(uv:[f32;2],origin:[f32;3],size:[f32;3],pivot:[f32;3],rotation:[f32;3],fin:i8)->PuffShape{
    PuffShape{uv,origin,size,pivot,rotation,fin}
}
const P0:[f32;3]=[0.;3];
const Q:f32=std::f32::consts::FRAC_PI_4;
const PUFF_SMALL:[PuffShape;6]=[
 puff_shape([0.,27.],[-1.5,-2.,-1.5],[3.,2.,3.],[0.,23.,0.],P0,0),
 puff_shape([24.,6.],[-1.5,0.,-1.5],[1.,1.,1.],[0.,20.,0.],P0,0),
 puff_shape([28.,6.],[0.5,0.,-1.5],[1.,1.,1.],[0.,20.,0.],P0,0),
 puff_shape([-3.,0.],[-1.5,0.,0.],[3.,0.,3.],[0.,22.,1.5],P0,0),
 puff_shape([25.,0.],[-1.,0.,0.],[1.,0.,2.],[-1.5,22.,-1.5],P0,-1),
 puff_shape([25.,0.],[0.,0.,0.],[1.,0.,2.],[1.5,22.,-1.5],P0,1),
];
const PUFF_MID:[PuffShape;11]=[
 puff_shape([12.,22.],[-2.5,-5.,-2.5],[5.,5.,5.],[0.,22.,0.],P0,0),
 puff_shape([24.,0.],[-2.,0.,0.],[2.,0.,2.],[-2.5,17.,-1.5],P0,-1),
 puff_shape([24.,3.],[0.,0.,0.],[2.,0.,2.],[2.5,17.,-1.5],P0,1),
 puff_shape([15.,16.],[-2.5,-1.,0.],[5.,1.,1.],[0.,17.,-2.5],[Q,0.,0.],0),
 puff_shape([10.,16.],[-2.5,-1.,-1.],[5.,1.,1.],[0.,17.,2.5],[-Q,0.,0.],0),
 puff_shape([8.,16.],[-1.,-5.,0.],[1.,5.,1.],[-2.5,22.,-2.5],[0.,-Q,0.],0),
 puff_shape([8.,16.],[-1.,-5.,0.],[1.,5.,1.],[-2.5,22.,2.5],[0.,Q,0.],0),
 puff_shape([4.,16.],[0.,-5.,0.],[1.,5.,1.],[2.5,22.,2.5],[0.,-Q,0.],0),
 puff_shape([0.,16.],[0.,-5.,0.],[1.,5.,1.],[2.5,22.,-2.5],[0.,Q,0.],0),
 puff_shape([8.,22.],[0.,0.,0.],[1.,1.,1.],[0.5,22.,2.5],[Q,0.,0.],0),
 puff_shape([17.,21.],[-2.5,0.,0.],[5.,1.,1.],[0.,22.,-2.5],[-Q,0.,0.],0),
];
const PUFF_FULL:[PuffShape;13]=[
 puff_shape([0.,0.],[-4.,-8.,-4.],[8.,8.,8.],[0.,22.,0.],P0,0),
 puff_shape([24.,0.],[-2.,0.,-1.],[2.,1.,2.],[-4.,15.,-2.],P0,-1),
 puff_shape([24.,3.],[0.,0.,-1.],[2.,1.,2.],[4.,15.,-2.],P0,1),
 puff_shape([15.,17.],[-4.,-1.,0.],[8.,1.,0.],[0.,14.,-4.],[Q,0.,0.],0),
 puff_shape([14.,16.],[-4.,-1.,0.],[8.,1.,1.],[0.,14.,0.],P0,0),
 puff_shape([23.,18.],[-4.,-1.,0.],[8.,1.,0.],[0.,14.,4.],[-Q,0.,0.],0),
 puff_shape([5.,17.],[-1.,-8.,0.],[1.,8.,0.],[-4.,22.,-4.],[0.,-Q,0.],0),
 puff_shape([1.,17.],[0.,-8.,0.],[1.,8.,0.],[4.,22.,-4.],[0.,Q,0.],0),
 puff_shape([15.,20.],[-4.,0.,0.],[8.,1.,0.],[0.,22.,-4.],[-Q,0.,0.],0),
 puff_shape([15.,20.],[-4.,0.,0.],[8.,1.,0.],[0.,22.,0.],P0,0),
 puff_shape([15.,20.],[-4.,0.,0.],[8.,1.,0.],[0.,22.,4.],[Q,0.,0.],0),
 puff_shape([9.,17.],[-1.,-8.,0.],[1.,8.,0.],[-4.,22.,4.],[0.,Q,0.],0),
 puff_shape([9.,17.],[0.,-8.,0.],[1.,8.,0.],[4.,22.,4.],[0.,-Q,0.],0),
];
pub fn puffer_parts(state:crate::pufferfish::PuffState,ticks:f32)->([MobPart;13],usize){
    use crate::pufferfish::PuffState;
    let defs:&[PuffShape]=match state{PuffState::Small=>&PUFF_SMALL,PuffState::Medium=>&PUFF_MID,PuffState::Full=>&PUFF_FULL};
    let model=|d:PuffShape|{
        let [x,y,z]=d.origin;let [w,h,l]=d.size;let [px,py,pz]=d.pivot;
        let sheet=EntitySheet::Pufferfish;let tile=tex::TILE_WOOL;
        let paint=if d.fin!=0{[88,143,172]}else{[216,169,66]};
        let mut part=MobPart::bx(px+x+w*0.5,24.-(py+y+h),pz+z+l*0.5,w,h,l,tile,tile);
        if h==0.{
            // O rect útil de membrana é o topo; zero-height não amostra
            // o deslocamento negativo de uma face degenerada.
            part=part.flat(sheet,[d.uv[0]+l,d.uv[1],w,l],false,paint);
        }else{part=part.sheet(sheet,d.uv,d.size,false,paint,Feature::None);}
        let roll=if d.fin!=0{-(d.fin as f32)*(0.2-0.4*(0.2*ticks).sin())}else{-d.rotation[2]};
        part.rotated(Vec3::new(px*PX,(24.-py)*PX,pz*PX),-d.rotation[0],d.rotation[1],roll)
    };
    (std::array::from_fn(|i|model(defs.get(i).copied().unwrap_or(defs[0]))),defs.len())
}
/// Two geometries from the 1.21.1 reference. Same fixed-width staging
/// array and UVs for the base and pattern pass; no allocation per fish.
pub fn tropical_parts(large:bool,ticks:f32,wet:bool)->([MobPart;6],usize){
    let sheet=if large{EntitySheet::TropicalB}else{EntitySheet::TropicalA};
    let y=if large{19.}else{22.};
    let h=if large{6.}else{3.};
    let fin_y=if large{20.}else{22.5};
    let top_y=if large{16.}else{20.5};
    let tile=tex::TILE_WOOL;
    let mk=|uv:[f32;2],o:[f32;3],size:[f32;3],pivot:[f32;3],yaw:f32|{
        let [x,dy,z]=o;let [w,h,d]=size;let [px,py,pz]=pivot;
        MobPart::bx(px+x+w*0.5,24.-(py+dy+h),pz+z+d*0.5,w,h,d,tile,tile)
            .sheet(sheet,uv,size,false,[212,212,212],Feature::None)
            .rotated(Vec3::new(px*PX,(24.-py)*PX,pz*PX),0.,yaw,0.)
    };
    let wag=-0.45*(0.6*ticks).sin()*if wet{1.}else{1.5};
    let body=mk([0.,if large{20.}else{0.}],[-1.,-h/2.,-3.],[2.,h,6.],[0.,y,0.],0.);
    let tail=mk(if large{[21.,16.]}else{[22.,-6.]},[0.,-h/2.,0.],[0.,h,if large{5.}else{6.}],[0.,y,3.],wag);
    let right=mk([2.,16.],[-2.,if large{0.}else{-1.},0.],[2.,2.,0.],[-1.,fin_y,0.],std::f32::consts::FRAC_PI_4);
    let left=mk([2.,12.],[0.,if large{0.}else{-1.},0.],[2.,2.,0.],[1.,fin_y,0.],-std::f32::consts::FRAC_PI_4);
    let top=mk(if large{[20.,11.]}else{[10.,-5.]},[0.,if large{-4.}else{-3.},0.],[0.,if large{4.}else{3.},6.],[0.,top_y,-3.],0.);
    let bottom=mk([20.,21.],[0.,0.,0.],[0.,4.,6.],[0.,22.,-3.],0.);
    ([body,tail,right,left,top,bottom],if large{6}else{5})
}
pub fn procedural_sheet(sheet: EntitySheet) -> Vec<u8> {
    if matches!(sheet,EntitySheet::WitchBody|EntitySheet::WitchHat|EntitySheet::Slime|EntitySheet::MagmaCube|EntitySheet::Husk|EntitySheet::CaveSpider|EntitySheet::StrayBody|EntitySheet::StrayClothing){return vec![0;64*64*4];}
    // Peças que usam esta folha (mobs e chefes): a folha procedural
    // pinta exatamente os retângulos que o modelo amostra.
    let parts: Vec<MobPart> = match sheet {
        EntitySheet::Salmon=>salmon_parts(0.,true).to_vec(),
        EntitySheet::TropicalA|EntitySheet::TropicalB=>{let (parts,n)=tropical_parts(sheet==EntitySheet::TropicalB,0.,true);parts[..n].to_vec()},
        EntitySheet::Pufferfish=>{
            use crate::pufferfish::PuffState;
            [PuffState::Small,PuffState::Medium,PuffState::Full].into_iter().flat_map(|state|{
                let (parts,n)=puffer_parts(state,0.);parts.into_iter().take(n)
            }).collect()
        },
        EntitySheet::Bed => {
            let mut v = bed_parts(true);
            v.extend(bed_parts(false));
            v
        }
        EntitySheet::Chest => chest_parts(),
        EntitySheet::EnderChest => ender_chest_parts(),
        EntitySheet::SignOak=>sign_parts(false),
        EntitySheet::HangingSignOak=>hanging_sign_parts(crate::hanging_sign::HangingPose::Wall{facing:0}),
        EntitySheet::ArmorStand=>armor_stand_parts_qa(),
        EntitySheet::Armadillo=>armadillo_parts(false,0.),
        EntitySheet::WolfWild|EntitySheet::WolfTame|EntitySheet::WolfAngry=>wolf_parts(sheet,false,0.),
        EntitySheet::Bee|EntitySheet::BeeNectar|EntitySheet::BeeAngry|EntitySheet::BeeAngryNectar=>bee_parts(sheet,0.,false),
        EntitySheet::EndCrystal => crystal_parts(),
        EntitySheet::Dragon => dragon_parts(0.4),
        EntitySheet::WitherBoss | EntitySheet::WitherArmor | EntitySheet::WitherInvulnerable => {
            wither_parts(0.4, sheet)
        }
        _ => {
            let (kind, profession) = match sheet {
                EntitySheet::Pig => (MobKind::Pig, None),
                EntitySheet::Cow => (MobKind::Cow, None),
                EntitySheet::MooshroomRed=>(MobKind::MooshroomRed,None),
                EntitySheet::MooshroomBrown=>(MobKind::MooshroomBrown,None),
                EntitySheet::Chicken => (MobKind::Chicken, None),
                EntitySheet::Skeleton => (MobKind::Skeleton, None),
                EntitySheet::Creeper => (MobKind::Creeper, None),
                EntitySheet::Squid => (MobKind::Squid,None),
                EntitySheet::GlowSquid => (MobKind::GlowSquid,None),
                EntitySheet::Sheep | EntitySheet::SheepFur => (MobKind::Sheep, None),
                EntitySheet::Rabbit => (MobKind::Rabbit, None),
                EntitySheet::Zombie => (MobKind::Zombie, None),
                EntitySheet::PigZombie => (MobKind::PigZombie, None),
                EntitySheet::VillagerNone => (MobKind::Villager, None),
                EntitySheet::VillagerFarmer => (MobKind::Villager, Some(Profession::Farmer)),
                EntitySheet::VillagerSmith => (MobKind::Villager, Some(Profession::Smith)),
                EntitySheet::VillagerLibrarian => {
                    (MobKind::Villager, Some(Profession::Librarian))
                }
                EntitySheet::VillagerCleric => (MobKind::Villager, Some(Profession::Cleric)),
                EntitySheet::Golem => (MobKind::Golem, None),
                EntitySheet::Enderman => (MobKind::Enderman, None),
                EntitySheet::Spider => (MobKind::Spider, None),
                EntitySheet::Blaze => (MobKind::Blaze, None),
                EntitySheet::Ghast => (MobKind::Ghast, None),
                _ => (MobKind::WitherSkeleton, None),
            };
            let mut params = MobModelParams::idle();
            params.profession = profession;
            params.age = 0.4;
            mob_parts(kind, &params)
        }
    };
    let (sw, sh) = sheet.size();
    let mut canvas = vec![0u8; 64 * 64 * 4];
    let mut put = |canvas: &mut Vec<u8>, x: i32, y: i32, color: [u8; 4]| {
        if (0..64).contains(&x) && (0..64).contains(&y) {
            let i = ((y * 64 + x) * 4) as usize;
            canvas[i..i + 4].copy_from_slice(&color);
        }
    };
    for part in &parts {
        if let PartTex::Flat { sheet: part_sheet, rect, .. } = part.tex {
            if part_sheet != sheet {
                continue;
            }
            // Membrana procedural: triângulo com a diagonal da folha
            // clássica (borda de ataque cheia, recorte atrás) e uma
            // nervura clara na diagonal. Alfa 0 fora da forma.
            let x0 = (rect[0] * 64.0 / sw).round() as i32;
            let x1 = ((rect[0] + rect[2]) * 64.0 / sw).round() as i32;
            let y0 = (rect[1] * 64.0 / sh).round() as i32;
            let y1 = ((rect[1] + rect[3]) * 64.0 / sh).round() as i32;
            let outer = rect[1] > 100.0;
            for y in y0..y1 {
                for x in x0..x1 {
                    let u = (x - x0) as f32 / (x1 - x0).max(1) as f32;
                    let v = (y - y0) as f32 / (y1 - y0).max(1) as f32;
                    // v=0 é a borda de trás do retângulo na folha;
                    // a forma clássica abre em direção à frente.
                    let limit = if outer {
                        0.25 + 0.75 * v
                    } else {
                        v
                    };
                    if u > limit {
                        continue;
                    }
                    let rib = (u - limit).abs() < 0.07;
                    let base = if rib {
                        [120, 116, 130]
                    } else {
                        part.paint
                    };
                    put(&mut canvas, x, y, [base[0], base[1], base[2], 255]);
                }
            }
            continue;
        }
        let PartTex::Sheet { sheet: part_sheet, uv, size, mirror } = part.tex else {
            continue;
        };
        if part_sheet != sheet {
            continue;
        }
        for face in 0..6 {
            let (rx, ry, rw, rh, flip) = box_uv_rect(uv, size, mirror, face);
            // Retângulo em px da folha -> px da camada 64×64.
            let x0 = (rx * 64.0 / sw).round() as i32;
            let x1 = ((rx + rw) * 64.0 / sw).round() as i32;
            let y0 = (ry * 64.0 / sh).round() as i32;
            let y1 = ((ry + rh) * 64.0 / sh).round() as i32;
            let shade = match face {
                0 => 1.06,
                1 => 0.72,
                2 => 1.0,
                3 => 0.88,
                4 => 0.94,
                _ => 0.82,
            };
            let y_limit = if part.feature == Feature::Layer && face != 0 {
                if face == 1 { y0 } else { y0 + ((y1 - y0) / 4).max(1) }
            } else {
                y1
            };
            for y in y0..y_limit {
                for x in x0..x1 {
                    // Ruído determinístico leve (lã, mais forte).
                    let mut h = (x as u32).wrapping_mul(0x9E37_79B9)
                        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
                        ^ (sheet as u32).wrapping_mul(0x27D4_EB2F);
                    h ^= h >> 13;
                    h = h.wrapping_mul(0x5BD1_E995);
                    h ^= h >> 15;
                    let amp = if part.feature == Feature::Wool { 0.16 } else { 0.06 };
                    let n = 1.0 - amp / 2.0 + (h % 1000) as f32 / 1000.0 * amp;
                    let f = shade * n;
                    let spot = ((x - x0) / 3 + face as i32 * 2 + ((y - y0) / 3) * 5) % 13;
                    let paint = if part.feature == Feature::CowHide && matches!(spot, 2..=5 | 10) {
                        [225, 213, 196]
                    } else {
                        part.paint
                    };
                    put(
                        &mut canvas,
                        x,
                        y,
                        [
                            (paint[0] as f32 * f).clamp(0.0, 255.0) as u8,
                            (paint[1] as f32 * f).clamp(0.0, 255.0) as u8,
                            (paint[2] as f32 * f).clamp(0.0, 255.0) as u8,
                            255,
                        ],
                    );
                }
            }
            // Detalhe só na face da frente.
            if face == 2 && part.feature != Feature::None && part.feature != Feature::Wool {
                let w = (x1 - x0).max(1);
                let hgt = (y1 - y0).max(1);
                let dark = [30u8, 26, 26, 255];
                let eye_y = y0 + hgt * 2 / 5;
                let eye = |canvas: &mut Vec<u8>, put: &mut dyn FnMut(&mut Vec<u8>, i32, i32, [u8; 4]), ex: i32| {
                    let ex = if flip { x1 - 1 - (ex - x0) } else { ex };
                    // Olho 2px de altura + branco ao lado + sobrancelha
                    // acima: rosto legível de longe, estilo vanilla
                    // (antes 1px solto, sumia na foto).
                    put(canvas, ex, eye_y, dark);
                    put(canvas, ex, eye_y + 1, dark);
                    if w >= 8 {
                        let wx = ex + if flip { -1 } else { 1 };
                        put(canvas, wx, eye_y, [245, 245, 245, 255]);
                        put(canvas, wx, eye_y + 1, [245, 245, 245, 255]);
                        let brow = [52u8, 38, 28, 255];
                        put(canvas, ex, eye_y - 1, brow);
                        put(canvas, wx, eye_y - 1, brow);
                    }
                };
                match part.feature {
                    Feature::GlowFace(glow) => {
                        // Olhos grandes brilhantes + boca na mesma cor.
                        let gy = y0 + hgt / 3;
                        for ex in [x0 + w / 5, x0 + w * 3 / 5] {
                            for dy in 0..(hgt / 4).max(1) {
                                for dx in 0..(w / 5).max(1) {
                                    let px = if flip { x1 - 1 - (ex + dx - x0) } else { ex + dx };
                                    put(&mut canvas, px, gy + dy, [glow[0], glow[1], glow[2], 255]);
                                }
                            }
                        }
                        let my = y0 + hgt * 3 / 4;
                        for x in (x0 + w / 3)..(x0 + w * 2 / 3) {
                            put(&mut canvas, x, my, [glow[0], glow[1], glow[2], 255]);
                        }
                    }
                    Feature::Face if sheet == EntitySheet::Creeper => {
                        let mask = [0u8, 0, 0b01100110, 0b01100110,
                            0b00011000, 0b00111100, 0b00100100, 0];
                        for (py, row) in mask.into_iter().enumerate() {
                            for px in 0..8 {
                                if row & (1 << px) == 0 { continue; }
                                for yy in py as i32 * hgt / 8..(py as i32 + 1) * hgt / 8 {
                                    for xx in px * w / 8..(px + 1) * w / 8 {
                                        put(&mut canvas, x0 + xx, y0 + yy, dark);
                                    }
                                }
                            }
                        }
                    }
                    Feature::Eyes | Feature::Face => {
                        if w <= 5 {
                            eye(&mut canvas, &mut put, x0);
                            eye(&mut canvas, &mut put, x1 - 1);
                        } else {
                            eye(&mut canvas, &mut put, x0 + w / 4);
                            eye(&mut canvas, &mut put, x0 + w * 3 / 4 - 1);
                        }
                        if part.feature == Feature::Face {
                            let my = y0 + hgt * 3 / 4;
                            for x in (x0 + w / 3)..(x0 + w * 2 / 3) {
                                put(&mut canvas, x, my, dark);
                            }
                        }
                    }
                    Feature::Snout => {
                        put(&mut canvas, x0 + w / 4, y0 + hgt / 2, dark);
                        put(&mut canvas, x0 + w * 3 / 4 - 1, y0 + hgt / 2, dark);
                    }
                    _ => {}
                }
            }
        }
    }
    // Objetos-entidade sem pacote, no mesmo layout da folha:
    // cama ganha travesseiro branco na cabeceira (retângulo norte
    // da caixa (0,0): x 6..22, faixa superior) e moldura de madeira
    // nas laterais; baú ganha faixa escura na junção tampa/corpo;
    // cristal: vidro externo vazado (só moldura), núcleo cheio.
    match sheet {
        EntitySheet::Bed => {
            for y in 6..13 {
                for x in 7..21 {
                    put(&mut canvas, x, y, [238, 236, 230, 255]);
                }
            }
            for y in 13..15 {
                for x in 6..22 {
                    put(&mut canvas, x, y, [120, 32, 26, 255]);
                }
            }
        }
        EntitySheet::Chest | EntitySheet::EnderChest => {
            // Junção da tampa. A folha pessoal não herda a madeira do baú comum.
            let color = if sheet == EntitySheet::EnderChest { [23, 44, 48] } else { C_CHEST_DARK };
            for x in 0..56 {
                put(&mut canvas, x, 14, [color[0], color[1], color[2], 255]);
                put(&mut canvas, x, 33, [color[0], color[1], color[2], 255]);
            }
        }
        EntitySheet::EndCrystal => {
            // Vidro (metade esquerda da folha 128×64 -> x 0..32 na
            // camada): apaga o miolo, deixa moldura clara.
            for y in 0..32 {
                for x in 0..32 {
                    let border = x < 2 || x >= 30 || y < 2 || y >= 30;
                    if !border {
                        let i = ((y * 64 + x) * 4) as usize;
                        canvas[i + 3] = 0;
                    }
                }
            }
        }
        EntitySheet::Skeleton => {
            // Costelas do fallback próprio: vazios horizontais no
            // torso (frente e costas), sem tocar cabeça e membros.
            for y in [41, 45, 49, 53, 57] {
                for x in [21, 22, 23, 26, 27, 28, 33, 34, 35, 38, 39] {
                    put(&mut canvas, x, y, [72, 66, 57, 255]);
                }
            }
        }
        _ => {}
    }
    // Variantes do wither sem pacote: armadura ganha faíscas
    // douradas sobre o desenho; invulnerável clareia (carregando).
    match sheet {
        EntitySheet::WitherArmor => {
            for y in 0..64usize {
                for x in 0..64usize {
                    let i = (y * 64 + x) * 4;
                    let mut h = (x as u32).wrapping_mul(0x9E37_79B9)
                        ^ (y as u32).wrapping_mul(0x85EB_CA6B);
                    h ^= h >> 13;
                    if canvas[i + 3] > 0 && h % 23 == 0 {
                        canvas[i..i + 4].copy_from_slice(&[232, 204, 110, 255]);
                    }
                }
            }
        }
        EntitySheet::WitherInvulnerable => {
            for px in canvas.chunks_exact_mut(4) {
                if px[3] > 0 {
                    for c in px.iter_mut().take(3) {
                        *c = ((*c as u16 * 3 + 255) / 4) as u8;
                    }
                }
            }
        }
        _ => {}
    }

    canvas
}

#[cfg(test)]
#[test]
fn witch_model_local_halves_hierarchy_and_drinking_pose(){
    let mut params=MobModelParams::idle();params.age=2.;
    let normal=witch_parts(&params,7117,false);let drink=witch_parts(&params,7117,true);
    assert_eq!(normal.len(),14);assert_eq!(drink.len(),14);
    let layers=normal.iter().filter_map(|p|match p.tex{PartTex::Sheet{sheet,..}=>Some(sheet),_=>None}).collect::<Vec<_>>();
    assert_eq!(layers.iter().filter(|&&s|s==EntitySheet::WitchHat).count(),4);
    assert_eq!(layers.iter().filter(|&&s|s==EntitySheet::WitchBody).count(),10);
    for (i,(a,b)) in normal.iter().zip(&drink).enumerate(){
        assert_eq!(a.width(),b.width());
        let fa=part_faces(a);let fb=part_faces(b);
        assert!(fa.iter().chain(&fb).all(|f|f.uvs.iter().all(|uv|uv.iter().all(|x|x.is_finite()&&(0.0..=1.0).contains(x)))));
        if i==1||i==2{assert_ne!(fa[2].corners,fb[2].corners);}
        else{assert_eq!(fa[2].corners,fb[2].corners);}
    }
    println!("WITCH_MODEL_OK boxes=14 hat=4 body=10 changed_nose_mole=2 local_layers=2");
}
#[cfg(test)]
#[test]
fn slime_model_local_measured_boxes_and_layers(){
    let s=slime_parts(false,0.,1);let m=slime_parts(true,0.,1);
    assert_eq!(s.len(),5);assert_eq!(m.len(),9);
    for (parts,sheet) in [(&s,EntitySheet::Slime),(&m,EntitySheet::MagmaCube)]{
        assert!(parts.iter().flat_map(part_faces).all(|f|f.tile==sheet.layer()&&f.uvs.iter().flatten().all(|v|v.is_finite()&&(0.0..=1.0).contains(v))));
    }
    let normal=model_bounds(&s);let stretched=model_bounds(&slime_parts(false,1.,1));
    assert!(stretched.1.y-stretched.0.y>normal.1.y-normal.0.y);
    println!("SLIME_MODEL_OK slime_boxes=5 magma_boxes=9 local_uv=1 squish=1");
}
#[cfg(test)]
#[test]
fn cave_spider_model_reuses_same_boxes_at_original_scale(){
    let params=MobModelParams::idle();
    let s=mob_parts(MobKind::Spider,&params);let c=mob_parts(MobKind::CaveSpider,&params);
    assert_eq!(s.len(),11);assert_eq!(c.len(),s.len());
    for (a,b) in s.iter().zip(c.iter()){
        assert!((a.min*0.7-b.min).length()<1e-6);assert!((a.max*0.7-b.max).length()<1e-6);
        assert!(matches!(b.tex,PartTex::Sheet{sheet:EntitySheet::CaveSpider,..}));
        assert!(part_faces(b).iter().all(|face|face.tile==tex::TILE_CAVE_SPIDER_SHEET));
    }
    println!("CAVE_SPIDER_MODEL_OK boxes=11 scale=0.7 local_uv=1");
}
#[cfg(test)]
#[test]
fn stray_original_clothing_dilation_and_layers(){
    let parts=mob_parts(MobKind::Stray,&MobModelParams::idle());
    assert_eq!(parts.len(),14);
    assert!(parts[..7].iter().all(|p|matches!(p.tex,PartTex::Sheet{sheet:EntitySheet::StrayBody,..})));
    assert!(parts[7..].iter().all(|p|matches!(p.tex,PartTex::Sheet{sheet:EntitySheet::StrayClothing,..})));
    assert!((parts[7].width()-4.5*PX).abs()<1e-5);
    assert!((parts[13].width()-9.5*PX).abs()<1e-5);
    assert_eq!(parts[13].pivot,parts[6].pivot);
    println!("STRAY_MODEL_OK body=7 clothing=7 dilation=0.25 hat=0.75");
}

#[cfg(feature="qa-mansao")]
pub(crate) fn equipe_mansao(g:&crate::mansao::Guarda,t:f32)->Vec<MobPart>{
    use crate::{mansao::Tipo::*,texture::*};
    let mut pose=MobModelParams::idle();
    pose.pose.leg_l=(t*6.).sin()*0.24;
    pose.pose.leg_r= -pose.pose.leg_l;
    let mut partes=mob_parts(if g.tipo==Devastador{MobKind::Cow}else{MobKind::Villager},&pose);
    let mut bx=|x,y,z,w,h,d,i|partes.push(MobPart::bx(x,y,z,w,h,d,i,i));
    if g.capitao{
        bx(0.,18.,6.,1.,29.,1.,TILE_SPRUCE_PLANKS);
        bx(0.,34.,6.,13.,14.,1.,TILE_OBSIDIAN);
        bx(0.,37.,6.,4.,7.,2.,TILE_GOLD_BLOCK);
    }
    match g.tipo{
        Besteiro=>{
            bx(0.,17.,-8.,3.,3.,12.,TILE_SPRUCE_PLANKS);
            bx(0.,17.,-12.,17.,2.,2.,TILE_IRON_BLOCK);
        }
        Vingador=>{
            bx(7.,12.,-6.,1.,14.,1.,TILE_SPRUCE_PLANKS);
            bx(7.,21.,-7.,3.,6.,6.,TILE_IRON_BLOCK);
        }
        Invocador=>{
            bx(0.,31.,0.,13.,3.,12.,TILE_GOLD_BLOCK);
            bx(7.,8.,-6.,2.,18.,2.,TILE_OBSIDIAN);
            bx(7.,25.,-6.,4.,4.,4.,TILE_EMERALD_BLOCK);
        }
        Espirito=>{
            bx(7.,10.,-8.,2.,22.,3.,TILE_IRON_BLOCK);
            for s in [-1.,1.]{bx(11.*s,19.+(t*13.).sin()*3.,5.,13.,8.,1.,TILE_WOOL);}
        }
        Devastador=>{
            for s in [-1.,1.]{bx(6.*s,14.,-15.,3.,8.,4.,TILE_IRON_BLOCK);}
            bx(0.,21.,0.,12.,3.,11.,TILE_SPRUCE_PLANKS);
            if g.onda{
                bx(0.,24.,0.,8.,10.,5.,TILE_OBSIDIAN);
                bx(0.,34.,0.,7.,7.,7.,TILE_WOOL);
                bx(0.,28.,-6.,13.,2.,2.,TILE_SPRUCE_PLANKS);
            }
        }
    }
    let escala=match g.tipo{Espirito=>0.42,Devastador=>1.24,_=>1.};
    for a in &mut partes{a.min=a.min*escala;a.max=a.max*escala;a.pivot=a.pivot*escala;}
    partes
}

#[cfg(feature="qa-mansao")]
pub(crate) fn presas_mansao(h:f32)->[MobPart;2]{
    let tile=crate::texture::TILE_IRON_BLOCK;
    [-1.,1.].map(|s|MobPart::bx(4.*s,0.,0.,3.,h*16.,4.,tile,tile)
        .rotated(Vec3::new(s*0.25,0.,0.),0.,0.,s*0.32))
}
