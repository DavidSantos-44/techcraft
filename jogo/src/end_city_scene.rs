//! Montagem explícita para QA. Não é chamada pelo gerador do jogo e não
//! escreve em mundos existentes. Os moldes continuam vindo do JAR local.

use std::collections::BTreeMap;

use crate::block::{BlockId, VOID_STONE};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::end_city::BakedPiece;
use crate::endgame::{outer_islands, EndGatewayPair};
use crate::generation::{final_island_column, generate_final_chunk};
use crate::math::IVec3;

type Catalog = BTreeMap<String, [BakedPiece; 4]>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foundation {
    pub origin: IVec3,
    /// Uma coluna só é adicionada quando precisa chegar ao piso da peça.
    fills: Vec<(IVec3, i32)>,
}

/// Procura solo real para a base sem ocupar o baú provisório nem a
/// chegada/retorno do gateway. Não força apoio através do vazio.
pub fn find_foundation(seed: u64, island: usize, dims: [i32; 2]) -> Option<Foundation> {
    let [sx, sz] = dims;
    if !(1..=16).contains(&sx) || !(1..=16).contains(&sz) { return None; }
    let (cx,cz,top,radius)=*outer_islands(seed).get(island)?;
    let gateway=EndGatewayPair::for_seed(seed);
    let margin=radius+3;
    let (x0,z0)=(cx-margin,cz-margin);
    let span=2*margin+1;
    if sx>span || sz>span { return None; }
    // Todas as origens candidatas sobrepõem as mesmas colunas. Calcula
    // terreno uma vez e só aloca os preenchimentos da origem vencedora.
    let mut heights=Vec::with_capacity((span*span) as usize);
    for z in z0..z0+span {
        for x in x0..x0+span {
            heights.push(final_island_column(seed,x,z,cx,cz,top,radius).map(|(y,_)|y));
        }
    }
    let height=|x,z| heights[((z-z0)*span+x-x0) as usize];
    let mut best=None;
    for z in z0..=z0+span-sz {
        'candidate: for x in x0..=x0+span-sx {
            let near=|nx,nz,pad| (x-pad..x+sx+pad).contains(&nx) && (z-pad..z+sz+pad).contains(&nz);
            if near(cx,cz,2) || near(gateway.outer.x,gateway.outer.z,3)
                || near(gateway.outer_landing.x,gateway.outer_landing.z,4)
            {
                continue;
            }
            let mut min=i32::MAX;
            let mut max=i32::MIN;
            let mut sum=0i64;
            for dz in 0..sz {
                for dx in 0..sx {
                    let Some(y)=height(x+dx,z+dz) else { continue 'candidate; };
                    min=min.min(y);
                    max=max.max(y);
                    if max-min>2 { continue 'candidate; }
                    sum+=i64::from(y);
                }
            }
            let score=(i64::from(sx*sz)*i64::from(max)-sum,
                (x+sx/2-cx).pow(2)+(z+sz/2-cz).pow(2),z,x);
            if best.as_ref().is_none_or(|(old,_)|score<*old) {
                best=Some((score,IVec3::new(x,max+1,z)));
            }
        }
    }
    let (_,origin)=best?;
    let mut fills=Vec::new();
    for dz in 0..sz {
        for dx in 0..sx {
            let (x,z)=(origin.x+dx,origin.z+dz);
            let Some(y)=height(x,z) else { return None; };
            if y+1<origin.y {
                fills.push((IVec3::new(x,y+1,z),origin.y));
            }
        }
    }
    Some(Foundation { origin,fills })
}

#[cfg(test)]
mod foundation_regression {
    use super::*;

    #[test]
    fn fundacao_em_grade_preserva_origem_e_preenchimentos_inteiros() {
        for seed in [0,1,42,20261218,u64::MAX] {
            for island in 0..8 {
                for dims in [[1,1],[4,7],[10,10],[11,5],[16,16]] {
                    assert_eq!(find_foundation(seed,island,dims),find_foundation_reference(seed,island,dims),
                        "seed {seed}, ilha {island}, dimensões {dims:?}");
                }
            }
        }
        assert!(find_foundation(0,8,[10,10]).is_none());
        assert!(find_foundation(0,0,[0,10]).is_none());
    }

    #[test]
    #[ignore = "medição de CPU, não depende do renderizador"]
    fn mede_fundacao_em_grade_sem_alterar_pegada() {
        let sample=|fast| {
            let start=std::time::Instant::now();
            for seed in 17..=48 {
                for island in 0..8 {
                    let r=if fast { find_foundation(seed,island,[10,10]) }
                        else { find_foundation_reference(seed,island,[10,10]) };
                    std::hint::black_box(r);
                }
            }
            start.elapsed().as_secs_f64()*1000.
        };
        let mut old=Vec::new();
        let mut new=Vec::new();
        for i in 0..7 {
            if i%2==0 { old.push(sample(false)); new.push(sample(true)); }
            else { new.push(sample(true)); old.push(sample(false)); }
        }
        old.sort_by(f64::total_cmp);
        new.sort_by(f64::total_cmp);
        eprintln!("256 fundações, mediana de 7 amostras sem GPU: origem {:.3} ms, grade {:.3} ms",old[3],new[3]);
    }
}

#[cfg(test)]
fn find_foundation_reference(seed: u64, island: usize, dims: [i32; 2]) -> Option<Foundation> {
    let [sx, sz] = dims;
    if !(1..=16).contains(&sx) || !(1..=16).contains(&sz) {
        return None;
    }
    let (cx, cz, top, radius) = *outer_islands(seed).get(island)?;
    let gateway = EndGatewayPair::for_seed(seed);
    let margin = radius + 3;
    let mut best = None;
    for z in cz - margin..=cz + margin - sz + 1 {
        for x in cx - margin..=cx + margin - sx + 1 {
            let near = |nx: i32, nz: i32, pad: i32| {
                (x - pad..x + sx + pad).contains(&nx) && (z - pad..z + sz + pad).contains(&nz)
            };
            if near(cx, cz, 2)
                || near(gateway.outer.x, gateway.outer.z, 3)
                || near(gateway.outer_landing.x, gateway.outer_landing.z, 4)
            {
                continue;
            }
            let Some(foot) = probe(seed, (cx, cz, top, radius), x, z, dims) else {
                continue;
            };
            let score = (
                foot.fills
                    .iter()
                    .map(|(p, h)| i64::from(*h) - i64::from(p.y))
                    .sum::<i64>(),
                (x + sx / 2 - cx).pow(2) + (z + sz / 2 - cz).pow(2),
                z,
                x,
            );
            if best.as_ref().is_none_or(|(old, _)| score < *old) {
                best = Some((score, foot));
            }
        }
    }
    best.map(|(_, f)| f)
}

#[cfg(test)]
fn probe(
    seed: u64,
    island: (i32, i32, i32, i32),
    x: i32,
    z: i32,
    [sx, sz]: [i32; 2],
) -> Option<Foundation> {
    let (cx, cz, top, radius) = island;
    let mut heights = Vec::with_capacity((sx * sz) as usize);
    let mut min = i32::MAX;
    let mut max = i32::MIN;
    for dz in 0..sz {
        for dx in 0..sx {
            let wx = x + dx;
            let wz = z + dz;
            let (y, _) = final_island_column(seed, wx, wz, cx, cz, top, radius)?;
            min = min.min(y);
            max = max.max(y);
            if max - min > 2 {
                return None;
            }
            heights.push(IVec3::new(wx, y + 1, wz));
        }
    }
    let origin = IVec3::new(x, max + 1, z);
    Some(Foundation {
        origin,
        fills: heights
            .into_iter()
            .filter(|p| p.y < origin.y)
            .map(|p| (p, origin.y))
            .collect(),
    })
}

#[derive(Clone, Copy)]
struct Instance<'a> {
    piece: &'a BakedPiece,
    turn: usize,
    ship: bool,
    origin: IVec3,
    /// Sobreposição só apaga células vazias se essa peça encerra um piso.
    carve: bool,
}

pub struct QaCity<'a> {
    seed: u64,
    foundation: Foundation,
    pieces: Vec<Instance<'a>>,
    /// Edições pequenas e explícitas da bancada (ex.: escada de acesso).
    qa_blocks: Vec<(IVec3, BlockId)>,
    pub entrance: Option<IVec3>,
}

impl<'a> QaCity<'a> {
    pub fn new(seed: u64, foundation: Foundation) -> Self {
        Self {
            seed,
            foundation,
            pieces: Vec::new(),
            qa_blocks: Vec::new(),
            entrance: None,
        }
    }

    /// Usa peças pré-compiladas. Conjunto e ordem fixos para cada QA.
    pub fn add(
        &mut self,
        catalog: &'a Catalog,
        name: &str,
        turn: usize,
        origin: IVec3,
        carve: bool,
    ) -> bool {
        let Some(piece) = catalog.get(name).and_then(|p| p.get(turn)) else {
            return false;
        };
        if origin.y < 0
            || origin
                .y
                .checked_add(piece.dimensions()[1])
                .is_none_or(|y| y > WORLD_HEIGHT)
        {
            return false;
        }
        self.pieces.push(Instance {
            piece,
            turn,
            ship: name == "ship",
            origin,
            carve,
        });
        true
    }

    /// Só para caminhos de QA. O navio original pode ficar separado pela borda.
    pub fn add_fixture_block(&mut self, pos: IVec3, block: BlockId) {
        if (0..WORLD_HEIGHT).contains(&pos.y) {
            self.qa_blocks.push((pos, block));
        }
    }

    /// Depois de inserir os chunks de QA, instancia a entidade de parede
    /// do navio. Não refaz moldura cujo estado já está no mundo.
    pub fn install_ship_frames(&self, world: &mut crate::world::World) -> usize {
        let mut n = 0;
        for i in &self.pieces {
            for (pos, name) in &i.piece.markers {
                if name == "Elytra"
                    && world.register_ship_frame(crate::item_frame::ItemFrame::from_ship_marker(
                        i.origin + *pos,
                        i.turn,
                    ))
                {
                    n += 1;
                }
            }
        }
        n
    }

    pub fn install_ship_treasures(&self, world: &mut crate::world::World) -> usize {
        let mut n = 0;
        for i in self.pieces.iter().filter(|i| i.ship) {
            for (pos, name) in &i.piece.markers {
                if name == "Chest" && world.register_ship_treasure(i.origin + *pos) {
                    n += 1;
                }
            }
        }
        n
    }

    pub fn install_shulker_sentries(
        &self,
        world: &crate::world::World,
    ) -> crate::shulker::Sentries {
        let mut sentries = crate::shulker::Sentries::default();
        self.register_shulker_sentries(world, &mut sentries);
        sentries
    }

    /// Recarregar um cenário não revive marcas resolvidas.
    pub fn register_shulker_sentries(
        &self,
        world: &crate::world::World,
        sentries: &mut crate::shulker::Sentries,
    ) {
        for (at, name) in self.markers() {
            if name == "Sentry" {
                sentries.register(world, at);
            }
        }
    }

    pub fn markers(&self) -> Vec<(IVec3, &str)> {
        self.pieces
            .iter()
            .flat_map(|instance| {
                instance
                    .piece
                    .markers
                    .iter()
                    .map(|(pos, name)| (instance.origin + *pos, name.as_str()))
            })
            .collect()
    }

    /// Novos chunks de QA; nenhuma leitura de ZIP aqui. Reilumine depois
    /// de juntar os chunks usando `World::insert_chunks_batch`.
    pub fn chunk(&self, at: ChunkPos) -> Chunk {
        let mut chunk = generate_final_chunk(self.seed, at);
        let (ox, oz) = at.origin();
        let local = |wx, wz| {
            let (x, z) = (i64::from(wx) - i64::from(ox), i64::from(wz) - i64::from(oz));
            (0..i64::from(CHUNK_SIZE))
                .contains(&x)
                .then_some(())
                .filter(|_| (0..i64::from(CHUNK_SIZE)).contains(&z))
                .map(|_| (x as i32, z as i32))
        };
        let legacy = outer_islands(self.seed)
            .into_iter()
            .filter_map(|(cx, cz, top, _)| {
                let (x, z) = local(cx, cz)?;
                (chunk.get(x, top + 3, z) == crate::block::CHEST).then(|| {
                    let column = (top - 2..=top + 5)
                        .map(|y| (y, chunk.get(x, y, z)))
                        .collect::<Vec<_>>();
                    (x, z, column)
                })
            })
            .collect::<Vec<_>>();
        for &(p, top) in &self.foundation.fills {
            if let Some((x, z)) = local(p.x, p.z) {
                for y in p.y..top {
                    chunk.set(x, y, z, VOID_STONE);
                }
            }
        }
        for instance in &self.pieces {
            instance
                .piece
                .stamp_chunk(&mut chunk, instance.origin, instance.carve);
            if instance.carve {
                // O marcador não vira bloco; limpa somente a célula da
                // bancada que será reservada para a entidade/decorador.
                for (offset, _) in &instance.piece.markers {
                    let at = instance.origin + *offset;
                    if let Some((x, z)) = local(at.x, at.z) {
                        chunk.set(x, at.y, z, crate::block::AIR);
                    }
                }
            }
        }
        for &(p, id) in &self.qa_blocks {
            if let Some((x, z)) = local(p.x, p.z) {
                chunk.set(x, p.y, z, id);
            }
        }
        for (x, z, column) in legacy {
            for (y, id) in column {
                chunk.set(x, y, z, id);
            }
        }
        chunk
    }
}

/// Monta um recorte fixo com as peças reais da instalação. A ponte
/// alcança a popa neste cenário de ensaio; não é geração vanilla em série.
pub fn qa_layout(seed: u64, catalog: &Catalog) -> Result<QaCity<'_>, String> {
    let (foundation, turn) = outer_islands(seed)
        .into_iter()
        .enumerate()
        .find_map(|(i, (cx, cz, _, _))| {
            let foot = find_foundation(seed, i, [10, 10])?;
            let dx = foot.origin.x + 5 - cx;
            let dz = foot.origin.z + 5 - cz;
            // Direciona o cais para longe do centro do terreno.
            let turn = if dx.abs() > dz.abs() {
                if dx > 0 {
                    3
                } else {
                    1
                }
            } else if dz >= 0 {
                0
            } else {
                2
            };
            Some((foot, turn))
        })
        .ok_or("nenhuma ilha tem base inteiramente sustentada")?;
    let root = foundation.origin;
    let rot = |mut x: i32, mut z: i32| {
        for _ in 0..turn {
            (x, z) = (9 - z, x);
        }
        (x, z)
    };
    let mut scene = QaCity::new(seed, foundation);
    let (x, z) = rot(4, 6);
    scene.entrance = Some(root + IVec3::new(x, 1, z));
    // Origem global do canto mínimo depois de girar toda a montagem.
    for (piece, local, initial_turn, carve) in [
        ("base_floor", [0, 0, 0], 0, true),
        ("base_roof", [-1, 4, -1], 0, true),
        ("tower_base", [1, 1, 0], 0, true),
        ("tower_top", [0, 8, -1], 0, true),
        ("bridge_piece", [2, -1, 10], 0, true),
        ("bridge_piece", [2, -1, 14], 0, true),
        ("bridge_piece", [2, -1, 18], 0, true),
        ("bridge_piece", [2, -1, 22], 0, true),
        ("bridge_piece", [2, -1, 26], 0, true),
        ("bridge_piece", [2, -1, 30], 0, true),
        ("ship", [-2, -9, 34], 2, true),
    ] {
        let size = catalog
            .get(piece)
            .and_then(|variants| variants.get(initial_turn))
            .ok_or_else(|| format!("peça {piece} ausente"))?
            .dimensions();
        let [x, y, z] = local;
        let (a, b) = rot(x, z);
        let (c, d) = rot(x + size[0] - 1, z + size[2] - 1);
        let origin = root + IVec3::new(a.min(c), y, b.min(d));
        if !scene.add(catalog, piece, (initial_turn + turn) % 4, origin, carve) {
            return Err(format!("peça {piece} fora do mundo QA"));
        }
    }
    for x in [4, 5] {
        let (x, z) = rot(x, 9);
        scene.add_fixture_block(root + IVec3::new(x, 0, z), crate::block::PURPUR_BLOCK);
    }
    Ok(scene)
}

impl QaCity<'_> {
    pub fn foundation(&self) -> &Foundation {
        &self.foundation
    }

    /// Enumera a caixa mínima em chunks, inclui a margem de navegação
    /// para a borda do porto. Nunca gera o resto do End inteiro.
    pub fn chunks(&self) -> Vec<Chunk> {
        let origin = self.foundation.origin;
        let mut x0 = origin.x;
        let mut z0 = origin.z;
        let mut x1 = origin.x + 9;
        let mut z1 = origin.z + 9;
        for instance in &self.pieces {
            let [sx, _, sz] = instance.piece.dimensions();
            x0 = x0.min(instance.origin.x);
            z0 = z0.min(instance.origin.z);
            x1 = x1.max(instance.origin.x + sx - 1);
            z1 = z1.max(instance.origin.z + sz - 1);
        }
        let min = ChunkPos::from_world(x0 - 2, z0 - 2);
        let max = ChunkPos::from_world(x1 + 2, z1 + 2);
        let mut rows = Vec::new();
        for cz in min.z..=max.z {
            for cx in min.x..=max.x {
                rows.push(self.chunk(ChunkPos::new(cx, cz)));
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rua_do_end_escolhe_solo_em_varias_seeds_sem_usar_portal_e_bau() {
        for seed in 0..32 {
            let p = EndGatewayPair::for_seed(seed);
            let mut accepted = 0;
            for (i, (x, z, top, radius)) in outer_islands(seed).into_iter().enumerate() {
                let Some(f) = find_foundation(seed, i, [10, 10]) else {
                    continue;
                };
                assert_eq!(f, find_foundation(seed, i, [10, 10]).unwrap());
                accepted += 1;
                for dz in 0..10 {
                    for dx in 0..10 {
                        let wx = f.origin.x + dx;
                        let wz = f.origin.z + dz;
                        assert!((wx, wz) != (x, z) && (wx, wz) != (p.outer.x, p.outer.z));
                        let y = final_island_column(seed, wx, wz, x, z, top, radius)
                            .unwrap()
                            .0;
                        assert!((1..=3).contains(&(f.origin.y - y)));
                    }
                }
            }
            assert!(accepted > 0, "seed {seed}: sem local");
        }
    }

    #[test]
    fn mundo_qa_remonta_partes_sem_sujar_outros_chunks() {
        use crate::vanilla_structure::{Template, TemplateCell, TemplateState};
        let dummy = |name: &str, size: [i32; 3]| {
            let mut t = Template {
                size,
                palette: vec![TemplateState {
                    name: if name == "ship" {
                        "minecraft:structure_block"
                    } else {
                        "minecraft:purpur_block"
                    }
                    .into(),
                    properties: if name == "ship" {
                        [("mode".into(), "data".into())].into()
                    } else {
                        Default::default()
                    },
                }],
                cells: vec![TemplateCell {
                    pos: [1, 1, 1],
                    state: 0,
                    marker: (name == "ship").then(|| "Elytra".into()),
                }],
                entities: vec![],
            };
            std::array::from_fn(|_| {
                let out = BakedPiece::compile(&t).unwrap();
                t = t.rotated_clockwise();
                out
            })
        };
        let catalog = [
            ("base_floor", [10, 4, 10]),
            ("base_roof", [12, 2, 12]),
            ("tower_base", [7, 7, 7]),
            ("tower_top", [9, 5, 9]),
            ("bridge_piece", [5, 6, 4]),
            ("ship", [13, 24, 29]),
        ]
        .into_iter()
        .map(|(n, s)| (n.to_owned(), dummy(n, s)))
        .collect();
        for seed in [5, 91] {
            let qa = qa_layout(seed, &catalog).unwrap();
            let chunks = qa.chunks();
            assert!(chunks.len() < 40);
            for c in chunks.iter().rev() {
                assert_eq!(c.blocks(), qa.chunk(c.pos).blocks());
            }
            let empty = ChunkPos::new(-10_000, 10_000);
            assert_eq!(
                qa.chunk(empty).blocks(),
                generate_final_chunk(seed, empty).blocks()
            );
            let [(pos, name)] = qa.markers().try_into().unwrap();
            assert_eq!(name, "Elytra");
            let held = qa.chunk(ChunkPos::from_world(pos.x, pos.z));
            assert_eq!(
                held.get(
                    pos.x.rem_euclid(CHUNK_SIZE),
                    pos.y,
                    pos.z.rem_euclid(CHUNK_SIZE)
                ),
                crate::block::AIR
            );
        }
    }
}
