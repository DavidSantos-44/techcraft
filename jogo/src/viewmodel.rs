//! Item na mão (viewmodel) refeito — v9 v-icones.
//!
//! Auditoria do anterior (v7/v8, "texturas todas bugadas" na foto do
//! David): item não-cúbico virava uma caixa 0,32×0,60 com o tile do
//! bloco esticado nas 6 faces — proporção deformada, sprite errado
//! (tile de bloco, não o desenho do item), transparente virando
//! parede opaca e nenhuma espessura seguindo a silhueta.
//!
//! Agora são três categorias com geometria e pose próprias:
//! - [`Categoria::Plano`]: item plano (material, comida, tocha,
//!   placa, engrenagem…) extrudado pela máscara alfa do sprite;
//! - [`Categoria::Ferramenta`]: ferramenta extrudada em pose
//!   handheld (diagonal, cabo na mão);
//! - [`Categoria::Bloco`]: bloco colocável cúbico/objeto-entidade
//!   como modelo 3D/miniatura (cubo com tiles por face, cama/baú…).
//!
//! Extrusão: frente/verso + paredes laterais seguindo a silhueta,
//! inclusive furos internos (engrenagem, correia, roda d'água),
//! espessura ~1/16 de bloco, runs fundidos. A malha é gerada uma vez
//! no carregamento e fica em cache ([`SpriteAtlas`]) — por frame só
//! transforma vértices, nunca regenera geometria. A escala física é
//! fixa por categoria: sprite 16×16 ou 32×32 ocupa o mesmo tamanho
//! na mão (resolução não dobra o item). O passe continua próprio no
//! render (projeção fixa da mão, depth limpo, alpha cutout, nearest;
//! mundo → mão → interface) e a luz é leve, modulada pela luz local
//! sem sombreamento duplo (o sprite já tem sombra desenhada).
//!
//! Diagnóstico: `TECHCRAFT_UV_DEBUG=1` troca o sprite do item na mão
//! pela textura assimétrica [`crate::icones::uv_debug_pixels`].

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::item::{ItemDef, ItemId, ItemRegistry};

/// Categoria do item na mão (geometria + pose próprias).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Categoria {
    /// Item plano extrudado pela máscara alfa.
    Plano,
    /// Ferramenta extrudada em pose handheld.
    Ferramenta,
    /// Bloco/modelo 3D (miniatura).
    Bloco,
}

/// Classificação pura: ferramenta pelo tipo; bloco cúbico ou
/// objeto-entidade (cama/baú/crânio/cristal) como modelo; o resto
/// (material, comida, bloco fino tipo tocha/laje/planta) é plano
/// extrudado — é o desenho do item, não um cubo esticado.
pub fn categoria(def: &ItemDef) -> Categoria {
    #[cfg(feature="qa-stonecutter-native")]
    if def.id==crate::stonecutter_native::ITEM{return Categoria::Bloco;}
    if def.tool.is_some() {
        return Categoria::Ferramenta;
    }
    if let Some(block) = def.places {
        let boxes = crate::block::shape_boxes(block);
        let cubo = boxes.len() == 1 && boxes[0].0 == [0.0, 0.0, 0.0] && boxes[0].1 == [1.0, 1.0, 1.0];
        let entidade = crate::block::is_bed(block)
            || block == crate::block::CHEST
            || block == crate::block::WITHER_SKULL
            || block == crate::block::END_CRYSTAL;
        if cubo || entidade {
            return Categoria::Bloco;
        }
    }
    Categoria::Plano
}

/// Pose de repouso por categoria no espaço da câmera (origem no
/// olho, -Z para a frente): posição, rotação (pitch, yaw, roll) e
/// tamanho físico do sprite/modelo. Item no canto inferior direito,
/// sem invadir a mira (testado por projeção).
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub pos: [f32; 3],
    pub rot: [f32; 3],
    /// Largura física do sprite extrudado (altura = largura).
    pub tamanho: f32,
}

pub fn pose(categoria: Categoria) -> Pose {
    // Correção pós-v12 (capturas do David, 2026-12-13): a pose antiga
    // tinha roll NEGATIVO na ferramenta (-0,42 rad ≈ -24°), que deita
    // a diagonal de 45° do sprite (cabo embaixo-esquerda, ponta
    // em cima-direita) para ~21° — a espada apontava para o lado,
    // quase horizontal. E os tamanhos ocupavam ~50% (ferramenta/
    // plano) e ~27% (bloco) da altura da tela a FOV 70: metade da
    // tela era item. Referência vanilla (handheld/generated): item
    // no canto inferior direito, diagonal íngreme (~50°), ponta sem
    // passar do meio da tela e sem encostar na borda direita.
    // Tamanhos novos projetam ~36% (ferramenta), ~31% (plano) e
    // ~22% (bloco) da altura — travado por teste de projeção.
    match categoria {
        // Sprite quase de frente, leve ângulo para a espessura ler.
        Categoria::Plano => Pose { pos: [0.44, -0.40, -0.92], rot: [-0.04, -0.28, 0.05], tamanho: 0.40 },
        // Handheld: roll POSITIVO pequeno levanta a diagonal do
        // sprite de 45° para ~52° (ponta para cima, cabo na mão).
        Categoria::Ferramenta => Pose { pos: [0.46, -0.42, -0.92], rot: [-0.05, -0.22, 0.12], tamanho: 0.46 },
        // Miniatura do bloco (aresta = tamanho; meia-aresta no render).
        Categoria::Bloco => Pose { pos: [0.42, -0.38, -0.95], rot: [-0.22, 0.42, 0.0], tamanho: 0.24 },
    }
}

/// Espessura da extrusão: ~1/16 de bloco, como o item vanilla.
pub const ESPESSURA: f32 = 1.0 / 16.0;

/// Quad da malha extrudada em espaço local do sprite: x/y em
/// -0,5..0,5 (y para cima), z em -espessura/2..+espessura/2.
/// `uv` por canto (0..1, v para baixo como na imagem), `shade` é o
/// sombreamento fixo da face (frente 1, verso/parede mais escuros).
#[derive(Clone, Copy, Debug)]
pub struct QuadExtrudido {
    pub corners: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub normal: [f32; 3],
    pub shade: f32,
}

/// Máscara alfa binária do sprite (true = opaco).
#[derive(Clone, Debug)]
pub struct Mascara {
    pub largura: usize,
    pub altura: usize,
    pub opaco: Vec<bool>,
}

impl Mascara {
    pub fn de_pixels(pixels: &[[u8; 4]], largura: usize) -> Self {
        let altura = if largura == 0 { 0 } else { pixels.len() / largura };
        Self {
            largura,
            altura,
            opaco: pixels.iter().map(|p| p[3] >= 128).collect(),
        }
    }

    fn get(&self, x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && (x as usize) < self.largura
            && (y as usize) < self.altura
            && self.opaco[y as usize * self.largura + x as usize]
    }

    pub fn opacos(&self) -> usize {
        self.opaco.iter().filter(|&&o| o).count()
    }
}

/// Extruda a máscara: frente (+Z, para a câmera), verso (-Z,
/// espelhado como o verso real do item) e paredes em toda borda
/// opaco→transparente, inclusive contorno de furos internos.
/// Runs horizontais/verticais da mesma face são fundidos num quad.
/// O tamanho físico é `tamanho` independente da resolução da
/// máscara (16 ou 32 px ocupam o mesmo espaço).
pub fn extrudar(mascara: &Mascara, tamanho: f32, espessura: f32) -> Vec<QuadExtrudido> {
    let (w, h) = (mascara.largura.max(1), mascara.altura.max(1));
    let px = tamanho / w as f32;
    let py = tamanho / h as f32;
    let x0 = |x: usize| -tamanho / 2.0 + x as f32 * px;
    // Linha 0 da imagem é o topo: y cresce para cima no espaço local.
    let y1 = |y: usize| tamanho / 2.0 - y as f32 * py;
    let zf = espessura / 2.0;
    let mut out = Vec::new();
    // Frente e verso: runs horizontais de pixels opacos.
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !mascara.get(x as i32, y as i32) {
                x += 1;
                continue;
            }
            let start = x;
            while x < w && mascara.get(x as i32, y as i32) {
                x += 1;
            }
            let (xa, xb) = (x0(start), x0(x));
            let (yt, yb) = (y1(y), y1(y + 1));
            let (ua, ub) = (start as f32 / w as f32, x as f32 / w as f32);
            let (va, vb) = (y as f32 / h as f32, (y + 1) as f32 / h as f32);
            out.push(QuadExtrudido {
                corners: [[xa, yb, zf], [xb, yb, zf], [xb, yt, zf], [xa, yt, zf]],
                uv: [[ua, vb], [ub, vb], [ub, va], [ua, va]],
                normal: [0.0, 0.0, 1.0],
                shade: 1.0,
            });
            out.push(QuadExtrudido {
                corners: [[xb, yb, -zf], [xa, yb, -zf], [xa, yt, -zf], [xb, yt, -zf]],
                uv: [[ub, vb], [ua, vb], [ua, va], [ub, va]],
                normal: [0.0, 0.0, -1.0],
                shade: 0.72,
            });
        }
    }
    // Paredes verticais (bordas esquerda/direita de cada pixel
    // opaco), fundidas em runs verticais contíguos da mesma coluna.
    for x in 0..w {
        for (lado, dx, normal, shade) in
            [(-1i32, 0usize, [-1.0, 0.0, 0.0], 0.62f32), (1, 1, [1.0, 0.0, 0.0], 0.55)]
        {
            let mut y = 0;
            while y < h {
                let borda = |yy: usize| {
                    mascara.get(x as i32, yy as i32)
                        && !mascara.get(x as i32 + lado, yy as i32)
                };
                if !borda(y) {
                    y += 1;
                    continue;
                }
                let start = y;
                while y < h && borda(y) {
                    y += 1;
                }
                let xe = x0(x + dx);
                let (yt, yb) = (y1(start), y1(y));
                // UV da parede: texel da borda do sprite (cor da
                // borda, sem esticar o desenho inteiro).
                let u = (x as f32 + 0.5) / w as f32;
                let (va, vb) = (start as f32 / h as f32, y as f32 / h as f32);
                let corners = if lado < 0 {
                    [[xe, yb, -zf], [xe, yb, zf], [xe, yt, zf], [xe, yt, -zf]]
                } else {
                    [[xe, yb, zf], [xe, yb, -zf], [xe, yt, -zf], [xe, yt, zf]]
                };
                out.push(QuadExtrudido {
                    corners,
                    uv: [[u, vb], [u, vb], [u, va], [u, va]],
                    normal,
                    shade,
                });
            }
        }
    }
    // Paredes horizontais (bordas de cima/baixo), runs horizontais.
    for y in 0..h {
        for (lado, dy, normal, shade) in
            [(-1i32, 0usize, [0.0, 1.0, 0.0], 0.85f32), (1, 1, [0.0, -1.0, 0.0], 0.48)]
        {
            let mut x = 0;
            while x < w {
                let borda = |xx: usize| {
                    mascara.get(xx as i32, y as i32)
                        && !mascara.get(xx as i32, y as i32 + lado)
                };
                if !borda(x) {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < w && borda(x) {
                    x += 1;
                }
                let ye = y1(y + dy);
                let (xa, xb) = (x0(start), x0(x));
                let v = (y as f32 + 0.5) / h as f32;
                let (ua, ub) = (start as f32 / w as f32, x as f32 / w as f32);
                let corners = if lado < 0 {
                    [[xa, ye, zf], [xb, ye, zf], [xb, ye, -zf], [xa, ye, -zf]]
                } else {
                    [[xb, ye, zf], [xa, ye, zf], [xa, ye, -zf], [xb, ye, -zf]]
                };
                out.push(QuadExtrudido {
                    corners,
                    uv: [[ua, v], [ub, v], [ub, v], [ua, v]],
                    normal,
                    shade,
                });
            }
        }
    }
    out
}

/// Luz leve da mão: modulada pela luz local, com piso para o item
/// não sumir no escuro e sem sombreamento duplo (o sprite já tem
/// sombra desenhada). `sky`/`block` normalizados 0..1.
pub fn luz_da_mao(sky: f32, block: f32) -> [f32; 2] {
    [sky.clamp(0.30, 1.0), block.clamp(0.0, 1.0)]
}

/// UV_DEBUG ligado por ambiente (`TECHCRAFT_UV_DEBUG=1`)?
pub fn uv_debug_ligado() -> bool {
    static LIGADO: OnceLock<bool> = OnceLock::new();
    *LIGADO.get_or_init(|| {
        std::env::var("TECHCRAFT_UV_DEBUG").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
    })
}

/// Sprite de um item pronto para a mão: camada extra do atlas,
/// categoria e malha extrudada em cache (plano/ferramenta).
pub struct SpriteItem {
    pub camada: u32,
    pub categoria: Categoria,
    pub malha: Vec<QuadExtrudido>,
    pub ponto_cabo: Option<crate::math::Vec3>,
    pub ponto_ponta_vara: Option<crate::math::Vec3>,
}

/// Atlas de sprites dos itens: camadas extras 64×64 (nearest a
/// partir do sprite 16×16) anexadas depois das camadas normais do
/// atlas, mais a malha extrudada de cada item plano/ferramenta.
/// Construído uma vez no carregamento; por frame é só consulta.
pub struct SpriteAtlas {
    /// Bytes RGBA das camadas extras (64×64 cada), na ordem.
    pub camadas: Vec<u8>,
    pub primeira_camada: u32,
    pub itens: HashMap<ItemId, SpriteItem>,
    /// Texturas exclusivas de itens no chão, depois de todas as camadas da mão.
    pub drop_layers: HashMap<ItemId, u16>,
    /// Camada + malha da textura diagnóstica UV_DEBUG.
    pub uv_debug_camada: u32,
    pub uv_debug_malha: Vec<QuadExtrudido>,
    /// Quantas malhas foram geradas na construção (prova do cache:
    /// consultar não gera malha nova).
    pub malhas_geradas: usize,
}

fn camada_64(pixels16: &[[u8; 4]; 256]) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64usize {
        for x in 0..64usize {
            out.extend_from_slice(&pixels16[(y / 4) * 16 + x / 4]);
        }
    }
    out
}

/// Sprite 16×16 de um item: pacote externo do David se houver
/// (lido em runtime, nunca embutido), senão desenho próprio
/// (ícone do dot/máquina/padrão procedural do HUD), senão o tile do
/// item recortado do atlas já montado.
fn sprite_do_item(def: &ItemDef, atlas: &[u8], pack: Option<&crate::texpack::TexturePack>) -> [[u8; 4]; 256] {
    #[cfg(feature="qa-recovery-native-items")]
    if pack.and_then(|p|p.item_icon(def.name)).is_none()&&(def.id==crate::recovery_native::COMPASS||def.id==crate::recovery_native::ECHO){
        let im=if def.id==crate::recovery_native::COMPASS{crate::recovery_native::compass_image(0)}else{crate::recovery_native::echo_image()};
        return std::array::from_fn(|i|im.pixel((i%16)as u32,(i/16)as u32));
    }
    // A carcaça da bússola usa a máscara do mesmo atlas dos frames
    // animados; a geometria não muda com a direção.
    if def.id != crate::item::ITEM_COMPASS {
        if let Some(image) = pack.and_then(|pack| pack.item_icon(def.name)) {
            // Ícone de bloco isométrico do pacote não serve de sprite
            // plano; ele só existe para bloco cúbico (categoria Bloco,
            // que nem pede sprite). Para o resto é o desenho do item.
            let img = image.first_frame();
            let mut out = [[0u8; 4]; 256];
            for y in 0..16u32 {
                for x in 0..16u32 {
                    let sx = x * img.width.max(1) / 16;
                    let sy = y * img.height.max(1) / 16;
                    out[(y * 16 + x) as usize] = img.pixel(sx.min(img.width - 1), sy.min(img.height - 1));
                }
            }
            return out;
        }
        if let Some(pixels) = crate::hud::icon_sprite_pixels(def.name, def.color) {
            return pixels;
        }
    }
    // Fallback: tile do item no atlas (64×64 → 16×16 nearest).
    let tile_bytes = 64 * 64 * 4;
    let start = def.tile as usize * tile_bytes;
    let mut out = [[0u8; 4]; 256];
    if start + tile_bytes <= atlas.len() {
        for y in 0..16usize {
            for x in 0..16usize {
                let i = start + ((y * 4 + 2) * 64 + x * 4 + 2) * 4;
                out[y * 16 + x] = [atlas[i], atlas[i + 1], atlas[i + 2], atlas[i + 3]];
            }
        }
    }
    out
}

/// Mínimo de camadas que o atlas *de fato* precisa: tiles do mundo,
/// todos os sprites da mão e UV de diagnóstico. Não inclui extras de
/// drops/phantom/banner/gato, que já têm orçamento próprio. Conta o
/// mesmo registry/categoria usado no bake, sem pedir margem fixa.
pub(crate) fn required_atlas_layers()->u32{
    let registry=ItemRegistry::new();
    required_atlas_layers_for(crate::texture::atlas_layers(),&registry)
}
fn required_atlas_layers_for(base:u32,registry:&ItemRegistry)->u32{
    base + u32::try_from(registry.all().iter().filter(|def|categoria(def)!=Categoria::Bloco).count())
        .expect("registro de itens") + 1
}

impl SpriteAtlas {
    /// Constrói a partir do atlas já montado (procedural + pacote).
    pub fn construir(atlas: &[u8]) -> Self {
        Self::com_pacote(atlas, crate::texpack::global())
    }

    pub(crate) fn com_pacote(atlas: &[u8], pack: Option<&crate::texpack::TexturePack>) -> Self {
        let registry = ItemRegistry::new();
        Self::com_registry(atlas,pack,&registry)
    }
    fn com_registry(atlas:&[u8],pack:Option<&crate::texpack::TexturePack>,registry:&ItemRegistry)->Self{
        Self::com_registry_with_base(atlas,pack,registry,crate::texture::atlas_layers())
    }
    fn com_registry_with_base(atlas:&[u8],pack:Option<&crate::texpack::TexturePack>,registry:&ItemRegistry,primeira_camada:u32)->Self{
        let mut camadas = Vec::new();
        let mut itens = HashMap::new();
        let mut malhas_geradas = 0usize;
        for def in registry.all() {
            let cat = categoria(def);
            if cat == Categoria::Bloco {
                continue; // modelo 3D usa os tiles do bloco
            }
            let pixels = sprite_do_item(def, atlas, pack);
            let camada = primeira_camada + (camadas.len() / (64 * 64 * 4)) as u32;
            camadas.extend_from_slice(&camada_64(&pixels));
            let mascara = Mascara::de_pixels(&pixels, 16);
            let malha = extrudar(&mascara, pose(cat).tamanho, ESPESSURA);
            malhas_geradas += 1;
            let ponto_cabo = if def.tool.is_some_and(|t| t.kind == crate::block::ToolKind::Sword) {
                ponto_cabo_espada(&mascara, pose(cat).tamanho)
            } else { None };
            let ponto_ponta_vara = if def.id == crate::item::ITEM_FISHING_ROD {
                ponta_sprite_vara(&mascara, pose(cat).tamanho)
            } else { None };
            itens.insert(def.id, SpriteItem { camada, categoria: cat, malha, ponto_cabo, ponto_ponta_vara });
        }
        let uv_pixels = crate::icones::uv_debug_pixels();
        let uv_debug_camada = primeira_camada + (camadas.len() / (64 * 64 * 4)) as u32;
        debug_assert_eq!(uv_debug_camada+1,required_atlas_layers_for(primeira_camada,registry));
        camadas.extend_from_slice(&camada_64(&uv_pixels));
        let uv_debug_malha = extrudar(
            &Mascara::de_pixels(&uv_pixels, 16),
            pose(Categoria::Plano).tamanho,
            ESPESSURA,
        );
        malhas_geradas += 1;
        let mut drop_layers = HashMap::new();
        if let Some(pack) = pack {
            let mut unique=HashMap::new();
            for (id,img) in &pack.drop_icons{
                let pixels=img.scaled_nearest(64,64).rgba;
                let held=itens.get(id).map(|sprite|sprite.camada);
                let Some(layer)=append_exact_drop_layer(&mut camadas,primeira_camada,held,&pixels,&mut unique)else{break};
                drop_layers.insert(*id,layer);
            }
        }
        Self { camadas, primeira_camada, itens, drop_layers, uv_debug_camada, uv_debug_malha, malhas_geradas }
    }

    pub fn total_camadas(&self) -> u32 {
        self.primeira_camada + (self.camadas.len() / (64 * 64 * 4)) as u32
    }
}

static SPRITE_ATLAS: OnceLock<SpriteAtlas> = OnceLock::new();

#[cfg(feature="qa-cartography-table-native-app")]
pub(crate) fn mct_required_atlas_layers(registry:&ItemRegistry,_permit:&crate::launch_root::cartography_table_native::Permit)->u32{
    required_atlas_layers_for(crate::cartography_table_native::PRIVATE_ATLAS,registry)
}
#[cfg(feature="qa-cartography-table-native-app")]
pub(crate) fn mct_sprite_atlas(atlas:&[u8],registry:&ItemRegistry,permit:&crate::launch_root::cartography_table_native::Permit)->Result<&'static SpriteAtlas,String>{
    let base=crate::cartography_table_native::PRIVATE_ATLAS;
    let stride=(crate::texture::TILE_SIZE*crate::texture::TILE_SIZE*4)as usize;
    if atlas.len()!=base as usize*stride||registry.get(crate::cartography_table_native::ITEM).is_none(){return Err("MCT sprite input".into());}
    let a=SPRITE_ATLAS.get_or_init(||SpriteAtlas::com_registry_with_base(atlas,None,registry,base));
    if a.primeira_camada!=base||a.uv_debug_camada+1!=mct_required_atlas_layers(registry,permit){return Err("MCT foreign preinitialized sprite atlas".into());}
    Ok(a)
}

/// Inicializa o atlas de sprites com o atlas montado do render
/// (chamado uma vez na criação da GPU, antes da textura do atlas).
pub fn inicializar_sprite_atlas(atlas: &[u8]) -> &'static SpriteAtlas {
    SPRITE_ATLAS.get_or_init(|| SpriteAtlas::construir(atlas))
}

/// Atlas de sprites (inicializa com atlas procedural+pacote se o
/// render ainda não inicializou — ex.: prévia headless/teste).
pub fn sprite_atlas() -> &'static SpriteAtlas {
    SPRITE_ATLAS.get_or_init(|| {
        let mut atlas = crate::texture::generate_atlas();
        crate::texpack::apply_to_atlas(&mut atlas);
        SpriteAtlas::construir(&atlas)
    })
}


/// Ponta do sprite da vara no quadrante oposto ao cabo. Extrai uma vez
/// da máscara carregada, sem depender de uma coordenada do PNG oficial.
fn ponta_sprite_vara(mascara: &Mascara, tamanho: f32) -> Option<crate::math::Vec3> {
    let (w,h) = (mascara.largura,mascara.altura);
    (0..h).flat_map(|y| (0..w).map(move |x| (x,y)))
        .filter(|&(x,y)| mascara.get(x as i32,y as i32))
        .min_by_key(|&(x,y)| {
            let dx = w - 1 - x;
            dx * dx + y * y
        })
        .map(|(x,y)| crate::math::Vec3::new(
            ((x as f32 + 0.5) / w as f32 - 0.5) * tamanho,
            (0.5 - (y as f32 + 0.5) / h as f32) * tamanho,
            0.0,
        ))
}

/// Seleciona um texel opaco dentro da região da empunhadura; não usa a
/// posição da lâmina nem exige uma cor específica do pacote de texturas.
pub fn ponto_cabo_espada(mascara: &Mascara, tamanho: f32) -> Option<crate::math::Vec3> {
    let x0 = mascara.largura / 2;
    let y0 = mascara.altura / 2;
    (y0..mascara.altura)
        .flat_map(|y| (0..x0).map(move |x| (x,y)))
        .filter(|&(x,y)| mascara.get(x as i32,y as i32))
        .min_by_key(|&(x,y)| {
            let dx = x.abs_diff(mascara.largura * 3 / 16);
            let dy = y.abs_diff(mascara.altura * 13 / 16);
            dx * dx + dy * dy
        })
        .map(|(x,y)| crate::math::Vec3::new(
            ((x as f32 + 0.5) / mascara.largura as f32 - 0.5)*tamanho,
            (0.5 - (y as f32 + 0.5) / mascara.altura as f32)*tamanho,
            0.0,
        ))
}

/// Orientação do antebraço para a borda inferior direita. O cabo entra
/// 0,025 no volume da palma: a mão acompanha a espada sem mudar sua pose.
pub const BRACO_ESPADA_YAW: f32 = 0.67;
pub const BRACO_ESPADA_PITCH: f32 = 0.66;
pub fn centro_braco_espada(cabo: crate::math::Vec3) -> crate::math::Vec3 {
    cabo + crate::mob_model::rotate(crate::math::Vec3::new(0.,0.,0.235),
        BRACO_ESPADA_PITCH, BRACO_ESPADA_YAW, 0.)
}

/// Transformação da espada na mão direita em primeira pessoa, no espaço
/// da câmera. Referência: cliente Java 1.21.1 (iron_sword -> handheld).
/// O modelo já está centrado e a malha cacheada continua sendo a nossa.
#[derive(Clone, Copy)]
pub struct EspadaNaMao {
    pub centro: crate::math::Vec3,
    pub eixos: [crate::math::Vec3; 3],
}

impl EspadaNaMao {
    pub fn vetor(self, p: crate::math::Vec3) -> crate::math::Vec3 {
        self.eixos[0] * p.x + self.eixos[1] * p.y + self.eixos[2] * p.z
    }
}

pub fn espada_na_mao(
    progresso: f32,
    offset: [f32; 3],
    [pitch, yaw, roll]: [f32; 3],
) -> EspadaNaMao {
    use crate::math::Vec3;
    use crate::mob_model::rotate;
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
    let t = progresso.clamp(0.0, 1.0);
    let r = t.sqrt();
    let swing = if t > 0.0 && t < 1.0 { (PI * r).sin() } else { 0.0 };
    let arco = Vec3::new(-0.4 * swing, 0.2 * (TAU * r).sin(), -0.2 * (PI * t).sin());
    let [y0,x,z] = [
        FRAC_PI_4 + (-20.0_f32).to_radians() * (PI * t * t).sin(),
        (-80.0_f32).to_radians() * swing,
        (-20.0_f32).to_radians() * swing,
    ];
    let ai = |v| {
        let v = rotate(v, 0.0, -FRAC_PI_4, 0.0);
        rotate(rotate(v, x, 0.0, 0.0), 0.0, y0, z)
    };
    let pose_camera = |v| rotate(ai(v), pitch, yaw, roll);
    let centro = Vec3::new(0.56 + offset[0], -0.52 + offset[1], -0.72 + offset[2])
        + arco + pose_camera(Vec3::new(1.13 / 16.0, 3.2 / 16.0, 1.13 / 16.0));
    let base = |v| {
        if t == 0.0 || t == 1.0 {
            rotate(rotate(v, 0.0, -FRAC_PI_2, 25_f32.to_radians()), pitch, yaw, roll)
        } else {
            pose_camera(rotate(v, 0.0, -FRAC_PI_2, 25_f32.to_radians()))
        }
    };
    EspadaNaMao {
        centro,
        eixos: [base(Vec3::new(1.,0.,0.)), base(Vec3::new(0.,1.,0.)), base(Vec3::new(0.,0.,1.))],
    }
}


#[cfg(test)]
mod adapter_atlas_limit_tests{
    use super::*;
    #[test]
    fn required_layers_match_exact_bake_and_future_base(){
        let registry=ItemRegistry::new();
        let base=crate::texture::atlas_layers();
        let data=crate::texture::generate_atlas();
        let sprite=SpriteAtlas::com_pacote(&data,None);
        let need=required_atlas_layers();
        assert_eq!(need,sprite.uv_debug_camada+1);
        assert_eq!(need,sprite.total_camadas()); // sem extras de drops
        assert_eq!(need-base,sprite.itens.len() as u32+1);
        let overhead=need-base;
        let max=1024u32;
        let simulated_base=max-overhead;
        assert_eq!(required_atlas_layers_for(simulated_base,&registry),max);
        assert_eq!(required_atlas_layers_for(simulated_base+1,&registry),max+1);
        assert!(sprite.itens.values().all(|item|item.camada>=base&&item.camada<need));
        // A diferença em relação à reserva fixa é resultado, não
        // premissa: futuras categorias podem exigir mais camadas.
        println!("ATLAS_REQUIRED_EXACT_OK base={base} sprites={} debug=1 required={need} legacy={} max1024_base_exact={simulated_base} identical_bake=1",
            sprite.itens.len(),base+256);
    }
}

/// Reuse a held or earlier drop page ONLY when all RGBA bytes match.
/// All mip levels then remain exactly identical; no image is resampled
/// differently and no lossy deduplication or extra per-frame work.
fn append_exact_drop_layer(bytes:&mut Vec<u8>,base:u32,held:Option<u32>,pixels:&[u8],index:&mut HashMap<u64,Vec<u16>>)->Option<u16>{
    use std::hash::{Hash,Hasher};
    const STRIDE:usize=64*64*4;
    if pixels.len()!=STRIDE||bytes.len()%STRIDE!=0{return None}
    let same=|layer:u32,bytes:&[u8]|layer.checked_sub(base).and_then(|n|(n as usize).checked_mul(STRIDE)).and_then(|off|bytes.get(off..off+STRIDE)).is_some_and(|v|v==pixels);
    if let Some(layer)=held.filter(|&n|same(n,bytes)){return u16::try_from(layer).ok();}
    let mut h=std::collections::hash_map::DefaultHasher::new();pixels.hash(&mut h);let hash=h.finish();
    if let Some(layer)=index.get(&hash).and_then(|ls|ls.iter().copied().find(|&n|same(u32::from(n),bytes))){return Some(layer);}
    let layer=u16::try_from(base.checked_add((bytes.len()/STRIDE)as u32)?).ok()?;
    bytes.extend_from_slice(pixels);index.entry(hash).or_default().push(layer);Some(layer)
}
#[cfg(test)]
#[test]
fn feedback_drop_exact_pixels_alias_held_and_prior_without_quality_change(){
    const STRIDE:usize=64*64*4;let base=1317;
    let held=camada_64(&[[10,20,30,255];256]);let mut pages=held.clone();let mut index=HashMap::new();
    assert_eq!(append_exact_drop_layer(&mut pages,base,Some(base),&held,&mut index),Some(base as u16));assert_eq!(pages.len(),STRIDE);
    let mut different=held.clone();different[33]=122;
    let first=append_exact_drop_layer(&mut pages,base,Some(base),&different,&mut index).unwrap();assert_eq!(first,base as u16+1);assert_eq!(pages.len(),2*STRIDE);
    // A single differing byte is never aliased to the held art.
    assert_eq!(append_exact_drop_layer(&mut pages,base,None,&different,&mut index),Some(first));
    assert_eq!(&pages[STRIDE..],different.as_slice());assert_eq!(&pages[..STRIDE],held.as_slice());
    let mut other=different.clone();other[STRIDE-1]=0;
    assert_eq!(append_exact_drop_layer(&mut pages,base,None,&other,&mut index),Some(base as u16+2));assert_eq!(&pages[2*STRIDE..],other.as_slice());
    println!("FEEDBACK_DROP_EXACT_ALIAS_OK held_alias=1 duplicate_alias=1 one_pixel_preserved=1 alpha_preserved=1 bytes_exact=1");
}

#[cfg(all(test,feature="qa-general80-equine-combined"))]
pub(crate) fn equine_egg_old_held_prefix_qa(atlas:&[u8],pack:Option<&crate::texpack::TexturePack>){
    let full=ItemRegistry::new();let old_registry=full.without_typed_equine_egg_qa();
    assert_eq!(&full.all()[..old_registry.len()],old_registry.all());assert_eq!(full.all().last().unwrap().id,crate::spawn_egg::SKELETON_HORSE);
    let old=SpriteAtlas::com_registry(atlas,pack,&old_registry);let new=SpriteAtlas::com_registry(atlas,pack,&full);
    assert_eq!(old.primeira_camada,new.primeira_camada);
    let bytes=((old.uv_debug_camada-old.primeira_camada) as usize)*64*64*4;
    assert_eq!(&old.camadas[..bytes],&new.camadas[..bytes]);
    for(id,sprite)in &old.itens{assert_eq!(new.itens.get(id).unwrap().camada,sprite.camada);}
    assert_eq!(new.itens.len(),old.itens.len()+1);assert_eq!(new.itens[&crate::spawn_egg::SKELETON_HORSE].camada,old.uv_debug_camada);
    assert_eq!(new.uv_debug_camada,old.uv_debug_camada+1);
    println!("G80_EQUINE_HELD_PREFIX_OK held_ids={} bytes={} old_held_min={} new_held_min={} authored_pack={}",old.itens.len(),bytes,old.uv_debug_camada+1,new.uv_debug_camada+1,usize::from(pack.is_some()));
}
