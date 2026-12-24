//! Importa moldes locais usados pelo gerador de cidades do End.
//! Nenhum molde é incluído no jogo. Leitura/bake é explícita, não por frame.

use std::collections::BTreeMap;
use std::path::Path;

const MAX_RAW: usize = 2 * 1024 * 1024;
const MAX_NODES: usize = 180_000;
const MAX_DEPTH: usize = 24;
const MAX_CELLS: usize = 32_768;
const MAX_DIM: i32 = 64;
const MAX_BANNERS: usize = 256;
pub(crate) const MAX_BANNER_LAYERS: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateState {
    pub name: String,
    pub properties: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateCell {
    pub pos: [i32; 3],
    pub state: usize,
    /// Marcadores de sala, baú, shulker e afins; não são blocos sólidos.
    pub marker: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateEntity {
    pub block_pos: [i32; 3],
    pub name: String,
    pub item: Option<String>,
    pub facing: Option<i32>,
}

/// Nomes vindos do molde local, não uma tabela de estampas embutida.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BannerLayer {
    Modern { pattern: String, color: String },
    Legacy { pattern_code: String, color_id: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BannerLayers {
    Layers(Box<[BannerLayer]>),
    /// O molde não informou camadas de forma explícita.
    Missing,
    /// Não tratar entrada desconhecida ou malformada como pano liso.
    Unsupported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pub size: [i32; 3],
    pub palette: Vec<TemplateState>,
    pub cells: Vec<TemplateCell>,
    pub entities: Vec<TemplateEntity>,
    pub banners: BTreeMap<[i32;3], BannerLayers>,
}

pub const END_CITY_PIECES: [&str; 20] = [
    "base_floor",
    "base_roof",
    "bridge_end",
    "bridge_gentle_stairs",
    "bridge_piece",
    "bridge_steep_stairs",
    "fat_tower_base",
    "fat_tower_middle",
    "fat_tower_top",
    "second_floor_1",
    "second_floor_2",
    "second_roof",
    "ship",
    "third_floor_1",
    "third_floor_2",
    "third_roof",
    "tower_base",
    "tower_floor",
    "tower_piece",
    "tower_top",
];

#[derive(Debug)]
enum Tag<'a> {
    Int(i32),
    Str(&'a str),
    List(Vec<Tag<'a>>),
    Compound(BTreeMap<&'a str, Tag<'a>>),
    Other,
}

type Fields<'a> = BTreeMap<&'a str, Tag<'a>>;

struct Reader<'a> {
    rest: &'a [u8],
    nodes: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, len: usize) -> Result<&'a [u8], &'static str> {
        let out = self.rest.get(..len).ok_or("NBT truncado")?;
        self.rest = &self.rest[len..];
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, &'static str> {
        Ok(self.bytes(1)?[0])
    }

    fn i32(&mut self) -> Result<i32, &'static str> {
        Ok(i32::from_be_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    fn string(&mut self) -> Result<&'a str, &'static str> {
        let len = u16::from_be_bytes(self.bytes(2)?.try_into().unwrap()) as usize;
        std::str::from_utf8(self.bytes(len)?).map_err(|_| "NBT: texto não suportado")
    }

    fn payload(&mut self, typ: u8, depth: usize) -> Result<Tag<'a>, &'static str> {
        if depth > MAX_DEPTH || self.nodes == MAX_NODES {
            return Err("NBT complexo demais");
        }
        self.nodes += 1;
        Ok(match typ {
            1 => Tag::Int(self.u8()? as i8 as i32),
            2 => Tag::Int(i16::from_be_bytes(self.bytes(2)?.try_into().unwrap()) as i32),
            3 => Tag::Int(self.i32()?),
            4 | 6 => {
                self.bytes(8)?;
                Tag::Other
            }
            5 => {
                self.bytes(4)?;
                Tag::Other
            }
            7 | 11 | 12 => {
                let count = usize::try_from(self.i32()?).map_err(|_| "NBT: array negativo")?;
                let width = match typ {
                    7 => 1,
                    11 => 4,
                    _ => 8,
                };
                self.bytes(count.checked_mul(width).ok_or("NBT: array inválido")?)?;
                Tag::Other
            }
            8 => Tag::Str(self.string()?),
            9 => {
                let child = self.u8()?;
                let count = usize::try_from(self.i32()?).map_err(|_| "NBT: lista negativa")?;
                if count > MAX_CELLS || (count != 0 && (child == 0 || child > 12)) {
                    return Err("NBT: lista inválida");
                }
                let mut items = Vec::new();
                for _ in 0..count {
                    items.push(self.payload(child, depth + 1)?);
                }
                Tag::List(items)
            }
            10 => {
                let mut fields = BTreeMap::new();
                loop {
                    let child = self.u8()?;
                    if child == 0 {
                        break;
                    }
                    let key = self.string()?;
                    if fields
                        .insert(key, self.payload(child, depth + 1)?)
                        .is_some()
                    {
                        return Err("NBT: campo duplicado");
                    }
                }
                Tag::Compound(fields)
            }
            _ => return Err("NBT: tipo inválido"),
        })
    }
}

fn compound<'a, 'b>(tag: &'b Tag<'a>) -> Result<&'b Fields<'a>, &'static str> {
    if let Tag::Compound(fields) = tag {
        Ok(fields)
    } else {
        Err("NBT: objeto esperado")
    }
}

fn list<'a, 'b>(fields: &'b Fields<'a>, key: &str) -> Result<&'b [Tag<'a>], &'static str> {
    if let Some(Tag::List(entries)) = fields.get(key) {
        Ok(entries)
    } else {
        Err("NBT: lista ausente")
    }
}

fn integer(tag: &Tag<'_>) -> Result<i32, &'static str> {
    if let Tag::Int(n) = tag {
        Ok(*n)
    } else {
        Err("NBT: inteiro esperado")
    }
}

fn triplet(fields: &Fields<'_>, key: &str) -> Result<[i32; 3], &'static str> {
    let [a, b, c] = list(fields, key)? else {
        return Err("NBT: posição inválida");
    };
    Ok([integer(a)?, integer(b)?, integer(c)?])
}

fn named<'a>(fields: &Fields<'a>, key: &str) -> Option<&'a str> {
    match fields.get(key) {
        Some(Tag::Str(s)) if !s.is_empty() => Some(s),
        _ => None,
    }
}

pub(crate) fn is_banner_state(name: &str) -> bool {
    name.strip_prefix("minecraft:").is_some_and(|n| n.ends_with("_banner"))
}

pub(crate) fn token(s: &str, limit: usize) -> bool {
    !s.is_empty() && s.len() <= limit
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b,b'_'|b'-'|b'.'))
}

pub(crate) fn valid_pattern_id(s: &str) -> bool {
    if s.len() > 128 { return false; }
    let (namespace,path)=s.split_once(':').unwrap_or(("minecraft",s));
    token(namespace,64) && !matches!(namespace,"."|"..") && path.split('/').all(|segment|
        token(segment,64) && !matches!(segment,"."|".."))
}

fn banner_layers(tag: Option<&Tag<'_>>) -> BannerLayers {
    let Some(tag)=tag else { return BannerLayers::Missing; };
    let Ok(meta)=compound(tag) else { return BannerLayers::Unsupported; };
    let (key,modern)=match (meta.contains_key("patterns"),meta.contains_key("Patterns")) {
        (true,false) => ("patterns",true),
        (false,true) => ("Patterns",false),
        (false,false) => return BannerLayers::Missing,
        _ => return BannerLayers::Unsupported,
    };
    let Ok(layers)=list(meta,key) else { return BannerLayers::Unsupported; };
    if layers.len()>MAX_BANNER_LAYERS { return BannerLayers::Unsupported; }
    let read_layer=|node: &Tag<'_>| -> Option<BannerLayer> {
        let fields=compound(node).ok()?;
        if modern {
            let pattern=named(fields,"pattern").filter(|s|valid_pattern_id(s))?.to_owned();
            let color=named(fields,"color").filter(|s|token(s,32))?.to_owned();
            Some(BannerLayer::Modern {pattern,color})
        } else {
            let pattern_code=named(fields,"Pattern").filter(|s|token(s,16))?.to_owned();
            let color_id=u8::try_from(integer(fields.get("Color")?).ok()?).ok()?;
            (color_id<16).then_some(BannerLayer::Legacy {pattern_code,color_id})
        }
    };
    layers.iter().map(read_layer).collect::<Option<Vec<_>>>()
        .map(|v|BannerLayers::Layers(v.into_boxed_slice())).unwrap_or(BannerLayers::Unsupported)
}

impl Template {
    /// Gira a peça em torno de Y mantendo a menor coordenada local em
    /// zero. Futuros encaixes usam as mesmas coordenadas para marcadores.
    /// É operação de bake, não para fazer durante a geração de cada chunk.
    pub fn rotated_clockwise(&self) -> Self {
        let [x_len, y_len, z_len] = self.size;
        let turn_pos = |[x, y, z]: [i32; 3]| [z_len - 1 - z, y, x];
        let mut out = self.clone();
        out.size = [z_len, y_len, x_len];
        for state in &mut out.palette {
            if let Some(value) = state.properties.get_mut("facing") {
                let turned = match value.as_str() {
                    "north" => Some("east"),
                    "east" => Some("south"),
                    "south" => Some("west"),
                    "west" => Some("north"),
                    _ => None, // vertical
                };
                if let Some(turned) = turned {
                    *value = turned.into();
                }
            }
            if is_banner_state(&state.name) && !state.name.ends_with("_wall_banner") {
                if let Some(value) = state.properties.get_mut("rotation") {
                    if let Ok(rotation @ 0..=15) = value.parse::<u8>() {
                        *value = ((rotation + 4) % 16).to_string();
                    }
                }
            }
            if let Some(value) = state.properties.get_mut("axis") {
                match value.as_str() {
                    "x" => *value = "z".into(),
                    "z" => *value = "x".into(),
                    _ => {}
                }
            }
        }
        for cell in &mut out.cells {
            cell.pos = turn_pos(cell.pos);
        }
        out.banners = std::mem::take(&mut out.banners).into_iter()
            .map(|(pos,layers)|(turn_pos(pos),layers)).collect();
        for entity in &mut out.entities {
            entity.block_pos = turn_pos(entity.block_pos);
            entity.facing = entity.facing.map(|old| match old {
                2 => 5, // norte -> leste
                5 => 3,
                3 => 4,
                4 => 2,
                other => other, // cima/baixo
            });
        }
        out
    }

    pub fn parse_nbt(data: &[u8]) -> Result<Self, String> {
        fn parse(data: &[u8]) -> Result<Template, &'static str> {
            if data.len() > MAX_RAW {
                return Err("molde do End grande demais");
            }
            let mut r = Reader {
                rest: data,
                nodes: 0,
            };
            if r.u8()? != 10 {
                return Err("NBT: raiz inválida");
            }
            r.string()?;
            let root = r.payload(10, 0)?;
            if !r.rest.is_empty() {
                return Err("NBT: dados depois da raiz");
            }
            let root = compound(&root)?;
            let size = triplet(root, "size")?;
            if size.iter().any(|d| !(1..=MAX_DIM).contains(d)) {
                return Err("molde sem tamanho válido");
            }
            let p = list(root, "palette")?;
            if p.is_empty() || p.len() > 1024 {
                return Err("paleta inválida");
            }
            let mut palette = Vec::with_capacity(p.len());
            for node in p {
                let node = compound(node)?;
                let name = named(node, "Name").ok_or("estado sem nome")?.to_owned();
                let mut properties = BTreeMap::new();
                if let Some(props) = node.get("Properties") {
                    for (&key, token) in compound(props)? {
                        let Tag::Str(value) = token else {
                            return Err("propriedade inválida");
                        };
                        properties.insert(key.to_owned(), (*value).to_owned());
                    }
                }
                palette.push(TemplateState { name, properties });
            }
            let dense = size.into_iter().product::<i32>() as usize;
            let blocks = list(root, "blocks")?;
            if blocks.len() > dense {
                return Err("blocos demais no molde");
            }
            let mut seen = vec![false; dense];
            let mut cells = Vec::with_capacity(blocks.len());
            let mut banners = BTreeMap::new();
            for node in blocks {
                let node = compound(node)?;
                let pos = triplet(node, "pos")?;
                if pos.into_iter().zip(size).any(|(p, dim)| p < 0 || p >= dim) {
                    return Err("bloco fora do molde");
                }
                let idx = ((pos[1] * size[2] + pos[2]) * size[0] + pos[0]) as usize;
                if std::mem::replace(&mut seen[idx], true) {
                    return Err("bloco duplicado no molde");
                }
                let state = usize::try_from(integer(node.get("state").ok_or("bloco sem estado")?)?)
                    .map_err(|_| "índice de estado inválido")?;
                if state >= palette.len() {
                    return Err("estado fora da paleta");
                }
                let marker = node
                    .get("nbt")
                    .and_then(|tag| compound(tag).ok())
                    .and_then(|meta| named(meta, "metadata"))
                    .map(str::to_owned);
                if is_banner_state(&palette[state].name) {
                    if banners.len() >= MAX_BANNERS { return Err("estandartes demais no molde"); }
                    banners.insert(pos,banner_layers(node.get("nbt")));
                }
                cells.push(TemplateCell { pos, state, marker });
            }
            let mut entities = Vec::new();
            for node in list(root, "entities")? {
                let node = compound(node)?;
                let block_pos = triplet(node, "blockPos")?;
                let fields = compound(node.get("nbt").ok_or("entidade sem NBT")?)?;
                let name = named(fields, "id").ok_or("entidade sem nome")?.to_owned();
                let item = fields
                    .get("Item")
                    .and_then(|tag| compound(tag).ok())
                    .and_then(|item| named(item, "id"))
                    .map(str::to_owned);
                let facing = fields.get("Facing").and_then(|tag| integer(tag).ok());
                entities.push(TemplateEntity {
                    block_pos,
                    name,
                    item,
                    facing,
                });
            }
            Ok(Template {
                size,
                palette,
                cells,
                entities,
                banners,
            })
        }
        parse(data).map_err(str::to_owned)
    }

    pub fn parse_gzip(data: &[u8]) -> Result<Self, String> {
        if data.len() < 18 || data.len() > MAX_RAW || data[..4] != [0x1f, 0x8b, 8, 0] {
            return Err("molde gzip inválido ou cabeçalho opcional não suportado".into());
        }
        let tail = data.len() - 8;
        let size = u32::from_le_bytes(data[tail + 4..].try_into().unwrap()) as usize;
        let crc = u32::from_le_bytes(data[tail..tail + 4].try_into().unwrap());
        if !(1..=MAX_RAW).contains(&size) {
            return Err("molde gzip: tamanho inválido".into());
        }
        let raw = crate::texpack::inflate_capped(&data[10..tail], size)?;
        if raw.len() != size || crate::texpack::crc32(&raw) != crc {
            return Err("molde gzip: checksum inválido".into());
        }
        Self::parse_nbt(&raw)
    }
}

/// O chamador fornece o caminho da instalação do jogador. Uma peça
/// inválida falha o lote inteiro: o gerador não recebe cidades parciais.
pub fn load_end_city_jar(path: &Path) -> Result<BTreeMap<String, Template>, String> {
    crate::vanilla_data::read_end_city_entries(path)?
        .into_iter()
        .map(|(name, bytes)| {
            let template = Template::parse_gzip(&bytes).map_err(|e| format!("{name}: {e}"))?;
            Ok((name, template))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn str_bytes(s: &str, out: &mut Vec<u8>) {
        out.extend_from_slice(&(s.len() as u16).to_be_bytes());
        out.extend_from_slice(s.as_bytes());
    }
    fn key(kind: u8, name: &str, out: &mut Vec<u8>) {
        out.push(kind);
        str_bytes(name, out);
    }
    fn str_field(name: &str, value: &str, out: &mut Vec<u8>) {
        key(8, name, out);
        str_bytes(value, out);
    }
    fn list_head(name: &str, child: u8, n: i32, out: &mut Vec<u8>) {
        key(9, name, out);
        out.push(child);
        out.extend_from_slice(&n.to_be_bytes());
    }
    fn tuple(name: &str, of: [i32; 3], out: &mut Vec<u8>) {
        list_head(name, 3, 3, out);
        for n in of {
            out.extend_from_slice(&n.to_be_bytes());
        }
    }

    fn fixture(pos: [i32; 3], state: i32) -> Vec<u8> {
        let mut b = vec![10, 0, 0];
        tuple("size", [4, 2, 8], &mut b);
        list_head("palette", 10, 1, &mut b);
        str_field("Name", "techcraft:teste", &mut b);
        key(10, "Properties", &mut b);
        str_field("facing", "north", &mut b);
        b.extend_from_slice(&[0, 0]);
        list_head("blocks", 10, 1, &mut b);
        tuple("pos", pos, &mut b);
        key(3, "state", &mut b);
        b.extend_from_slice(&state.to_be_bytes());
        key(10, "nbt", &mut b);
        str_field("metadata", "posicao", &mut b);
        b.extend_from_slice(&[0, 0]);
        list_head("entities", 10, 1, &mut b);
        tuple("blockPos", [0, 0, 0], &mut b);
        key(10, "nbt", &mut b);
        str_field("id", "techcraft:moldura", &mut b);
        key(1, "Facing", &mut b);
        b.push(2);
        key(10, "Item", &mut b);
        str_field("id", "techcraft:item", &mut b);
        b.extend_from_slice(&[0, 0, 0, 0]);
        b
    }

    fn banner_fixture(name: &str, data: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
        let mut b = vec![10,0,0];
        tuple("size",[4,2,8],&mut b);
        list_head("palette",10,1,&mut b);
        str_field("Name",name,&mut b);
        key(10,"Properties",&mut b);
        str_field("facing","north",&mut b);
        b.extend_from_slice(&[0,0]);
        list_head("blocks",10,1,&mut b);
        tuple("pos",[1,1,2],&mut b);
        key(3,"state",&mut b);
        b.extend_from_slice(&0i32.to_be_bytes());
        key(10,"nbt",&mut b);
        str_field("id","minecraft:banner",&mut b);
        data(&mut b);
        b.extend_from_slice(&[0,0]);
        list_head("entities",10,0,&mut b);
        b.push(0);
        b
    }

    fn pattern(out: &mut Vec<u8>, name: &str, color: &str) {
        str_field("pattern",name,out);
        str_field("color",color,out);
        out.push(0);
    }

    #[test]
    fn estandarte_do_end_preserva_camadas_e_posicao_ao_girar_sem_carimbar_cor_falsa() {
        let raw=banner_fixture("minecraft:magenta_wall_banner",|b| {
            list_head("patterns",10,2,b);
            pattern(b,"minecraft:stripe_top","black");
            pattern(b,"techcraft:synthetic/second","magenta");
        });
        let t=Template::parse_nbt(&raw).unwrap();
        let expected=BannerLayers::Layers(vec![
            BannerLayer::Modern{pattern:"minecraft:stripe_top".into(),color:"black".into()},
            BannerLayer::Modern{pattern:"techcraft:synthetic/second".into(),color:"magenta".into()},
        ].into_boxed_slice());
        assert_eq!(t.banners.get(&[1,1,2]),Some(&expected));
        assert!(t.cells[0].marker.is_none());
        let turned=t.rotated_clockwise();
        let pos=[5,1,1];
        assert_eq!(turned.banners.get(&pos),Some(&expected));
        assert_eq!(turned.palette[0].properties["facing"],"east");
        let p=crate::end_city::BakedPiece::compile(&turned).unwrap();
        assert_eq!(p.pending.len(),1);
        assert_eq!(p.banners.len(),1);
        assert_eq!(p.banners[0].0,crate::math::IVec3::new(5,1,1));
        assert_eq!(p.banners[0].1.layers,expected);
        assert_eq!(p.banners[0].1.orientation,crate::end_city::BannerOrientation::East);
        let mut c=crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0));
        assert_eq!(p.stamp_chunk(&mut c,crate::math::IVec3::new(0,180,0),true),0);
    }

    #[test]
    fn estandarte_distingue_legado_vazio_ausente_e_formato_nao_suportado() {
        let get=|raw: Vec<u8>| Template::parse_nbt(&raw).unwrap().banners.remove(&[1,1,2]).unwrap();
        let name="minecraft:magenta_banner";
        assert_eq!(get(banner_fixture(name,|_|{})),BannerLayers::Missing);
        assert_eq!(get(banner_fixture(name,|b|list_head("patterns",10,0,b))),BannerLayers::Layers(Box::new([])));
        assert_eq!(get(banner_fixture(name,|b|{
            list_head("Patterns",10,1,b);
            str_field("Pattern","bs",b);
            key(3,"Color",b);
            b.extend_from_slice(&15i32.to_be_bytes());
            b.push(0);
        })),BannerLayers::Layers(vec![BannerLayer::Legacy{pattern_code:"bs".into(),color_id:15}].into_boxed_slice()));
        for raw in [
            banner_fixture(name,|b| {list_head("patterns",10,1,b);pattern(b,"minecraft:../pattern","white");}),
            banner_fixture(name,|b| {list_head("patterns",10,0,b);list_head("Patterns",10,0,b);}),
            banner_fixture(name,|b| {str_field("patterns","formato futuro",b);}),
            banner_fixture(name,|b| {
                list_head("patterns",10,MAX_BANNER_LAYERS as i32+1,b);
                for _ in 0..=MAX_BANNER_LAYERS { pattern(b,"minecraft:stripe_top","white"); }
            }),
        ] {assert_eq!(get(raw),BannerLayers::Unsupported);}
        let not_banner=banner_fixture("minecraft:stone",|b|list_head("patterns",10,0,b));
        assert!(Template::parse_nbt(&not_banner).unwrap().banners.is_empty());
    }

    #[test]
    fn molde_mantem_celulas_direcao_e_marcadores() {
        let bytes = fixture([3, 1, 7], 0);
        let t = Template::parse_nbt(&bytes).unwrap();
        assert_eq!(t.size, [4, 2, 8]);
        assert_eq!(t.palette[0].properties["facing"], "north");
        assert_eq!(t.cells[0].pos, [3, 1, 7]);
        assert_eq!(t.cells[0].marker.as_deref(), Some("posicao"));
        assert_eq!(t.entities[0].item.as_deref(), Some("techcraft:item"));
        assert_eq!(t.entities[0].facing, Some(2));
    }

    #[test]
    fn molde_rejeita_estado_invalido_e_celula_fora() {
        assert!(Template::parse_nbt(&fixture([4, 1, 7], 0)).is_err());
        assert!(Template::parse_nbt(&fixture([3, 1, 7], 1)).is_err());
        let bytes = fixture([3, 1, 7], 0);
        for cut in 0..bytes.len() {
            assert!(Template::parse_nbt(&bytes[..cut]).is_err());
        }
    }

    #[test]
    fn gzip_confere_crc_e_tamanho() {
        let raw = fixture([3, 1, 7], 0);
        let mut gzip = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255, 1];
        let len = raw.len() as u16;
        gzip.extend_from_slice(&len.to_le_bytes());
        gzip.extend_from_slice(&(!len).to_le_bytes());
        gzip.extend_from_slice(&raw);
        gzip.extend_from_slice(&crate::texpack::crc32(&raw).to_le_bytes());
        gzip.extend_from_slice(&(u32::from(len)).to_le_bytes());
        assert!(Template::parse_gzip(&gzip).is_ok());
        let last = gzip.len() - 8;
        gzip[last] ^= 1;
        assert!(Template::parse_gzip(&gzip).is_err());
    }
}

#[cfg(test)]
mod tests_rotation {
    use super::*;
    #[test]
    fn giro_alinha_porta_marcador_e_pilar_em_caixa_nao_quadrada() {
        let piece = Template {
            size: [3, 2, 8],
            palette: vec![TemplateState {
                name: "techcraft:pilar".into(),
                properties: [
                    ("axis".into(), "x".into()),
                    ("facing".into(), "north".into()),
                ]
                .into(),
            }],
            cells: vec![TemplateCell {
                pos: [2, 1, 7],
                state: 0,
                marker: Some("teste".into()),
            }],
            banners: BTreeMap::new(),
            entities: vec![TemplateEntity {
                block_pos: [1, 1, 6],
                name: "techcraft:moldura".into(),
                item: None,
                facing: Some(5),
            }],
        };
        let rotated = piece.rotated_clockwise();
        assert_eq!(rotated.size, [8, 2, 3]);
        assert_eq!(rotated.cells[0].pos, [0, 1, 2]);
        assert_eq!(rotated.cells[0].marker.as_deref(), Some("teste"));
        assert_eq!(rotated.palette[0].properties["axis"], "z");
        assert_eq!(rotated.palette[0].properties["facing"], "east");
        assert_eq!(rotated.entities[0].block_pos, [1, 1, 1]);
        assert_eq!(rotated.entities[0].facing, Some(3));
        assert_eq!(
            rotated
                .rotated_clockwise()
                .rotated_clockwise()
                .rotated_clockwise(),
            piece
        );
    }
}
