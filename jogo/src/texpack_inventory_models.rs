//! Renders inventory previews once from the player's own Java model assets.
//! Missing/unsupported models fall back to the previous icon; world and HUD
//! keep their existing paths. Nothing from the local pack is embedded.
use std::collections::{HashMap, HashSet};
use super::{texture_rel, HudSpriteMesh, Image, ItemIconSpec, Source, ITEM_ICON_SPECS};
use crate::math::Vec3;
use crate::vanilla_data::{parse_json, Json, NAME_MAP};
use crate::vanilla_model::{inventory_block_geometry, inventory_block_references,
    inventory_geometry, rotate_axis, BakedQuad};
use crate::mob_model::{self, EntitySheet, Feature, MobPart, PartTex};

fn minecraft_reference(raw: &str) -> Option<&str> {
    let name = raw.strip_prefix("minecraft:").unwrap_or(raw);
    // Model references come from a local pack. Never let them traverse folders.
    (!name.is_empty() && name.len() < 128 && name.split('/').all(|part| {
        !part.is_empty() && part.bytes().all(|b|
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    })).then_some(name)
}

fn item_id(spec: &ItemIconSpec) -> Option<&str> {
    Some(match spec.name {
        "bloco de grama" => "grass_block",
        "bancada de trabalho" => "crafting_table",
        "fornalha" => "furnace",
        "laje de madeira" => "oak_slab",
        "laje de pedra" => "smooth_stone_slab",
        "escada de madeira" => "oak_stairs",
        "escada de pedra" => "cobblestone_stairs",
        "bloco de quartzo" => "quartz_block",
        "mesa de encantamento" => "enchanting_table",
        "moldura do portal final" => "end_portal_frame",
        "bloco de neve" => "snow_block",
        "cacto" => "cactus",
        "arenito" => "sandstone",
        "tnt" => "tnt",
        "placa de pressao de pedra" => "stone_pressure_plate",
        "caldeirao" => "cauldron",
        "cerca de carvalho" => "oak_fence",
        "portao de carvalho" => "oak_fence_gate",
        "muro de pedregulho" => "cobblestone_wall",
        "alcapao de carvalho" => "oak_trapdoor",
        _ if spec.iso_top.is_some() => spec.paths.first()?.strip_prefix("block/")?,
        _ => return None, // flat items already use their original bitmap
    })
}

// Newer Java clients choose an item model through an item definition.
// Resolve the idle GUI branch only; don't simulate an animation or substitute
// a held/broken model when there is no supported static branch.
fn gui_model(model: &Json, depth: u8) -> Option<&Json> {
    if depth == 0 { return None; }
    let kind = model.get("type")?.as_str()?;
    let prop = || model.get("property")?.as_str().map(|p| p.strip_prefix("minecraft:").unwrap_or(p));
    let recurse = |next| gui_model(next, depth - 1);
    match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "model" => Some(model),
        "select" if prop()? == "trim_material" => recurse(model.get("fallback")?),
        "condition" if matches!(prop()?, "using_item" | "broken" | "damaged" | "selected" | "carried") =>
            recurse(model.get("on_false")?),
        "range_dispatch" if matches!(prop()?, "pull" | "use_duration" | "use_cycle") =>
            recurse(model.get("fallback")?),
        "select" if prop()? == "display_context" => {
            let gui = |v: &Json| v.as_str() == Some("gui")
                || v.as_arr().is_some_and(|xs| xs.iter().any(|x| x.as_str() == Some("gui")));
            let branch = model.get("cases").and_then(Json::as_arr).unwrap_or_default()
                .iter().find(|case| case.get("when").is_some_and(gui));
            recurse(branch.and_then(|case| case.get("model")).or_else(|| model.get("fallback"))?)
        }
        _ => None,
    }
}

type ItemTints = [Option<[u8;3]>;5];

fn item_reference(source: &Source, id: &str, tint: Option<[u8;3]>,
    images: &mut HashMap<String,Image>) -> Option<(String,ItemTints)> {
    let id = minecraft_reference(id)?;
    let mut tints = [tint,None,None,None,None];
    if let Some(data) = source.read(&format!("assets/minecraft/items/{id}.json")) {
        if data.len() > 128*1024 { return None; }
        let json = parse_json(&data).ok()?;
        let model = gui_model(json.get("model")?,8)?;
        if let Some(values) = model.get("tints").and_then(Json::as_arr) {
            for (i, value) in values.iter().take(tints.len()).enumerate() {
                tints[i] = static_item_tint(source,images,value).or(tints[i]);
            }
        }
        return Some((minecraft_reference(model.get("model")?.as_str()?)?.to_owned(),tints));
    }
    Some((format!("item/{id}"),tints))
}

fn static_item_tint(source: &Source, images: &mut HashMap<String,Image>, value: &Json) -> Option<[u8;3]> {
    let kind = value.get("type")?.as_str()?;
    let kind = kind.strip_prefix("minecraft:").unwrap_or(kind);
    if kind == "grass" {
        let temp = value.get("temperature")?.as_f64()?.clamp(0.,1.);
        let rain = value.get("downfall")?.as_f64()?.clamp(0.,1.) * temp;
        let img = image_for(source, images, "colormap/grass", false)?;
        let x = ((1.-temp)*f64::from(img.width-1)) as u32;
        let y = ((1.-rain)*f64::from(img.height-1)) as u32;
        let [r,g,b,_] = img.pixel(x,y);
        return Some([r,g,b]);
    }
    let field = match kind {
        "constant" => "value",
        "dye" | "firework" => "default",
        _ => return None,
    };
    let raw = value.get(field)?;
    if let Some(rgb) = raw.as_f64() {
        if rgb.fract() != 0. || rgb < i32::MIN as f64 || rgb > u32::MAX as f64 { return None; }
        let n = rgb as i64 as u32;
        return Some([(n>>16) as u8,(n>>8) as u8,n as u8]);
    }
    let rgb = raw.as_arr()?;
    if rgb.len() != 3 { return None; }
    let channel = |i: usize| Some((rgb.get(i)?.as_f64()?.clamp(0.,1.)*255.).round() as u8);
    Some([channel(0)?,channel(1)?,channel(2)?])
}

pub(super) struct InventoryModelSprite {
    pub(super) inventory: HudSpriteMesh,
    pub(super) dense_grid: Option<HudSpriteMesh>,
    pub(super) atlas_image: Option<Image>,
    pub(super) atlas_uv: Option<[f32;4]>,
}

fn read_model_chain(
    source: &Source, reference: &str, cache: &mut HashMap<String, Json>,
    missing: &mut HashSet<String>,
) -> Option<()> {
    let mut current = reference.to_owned();
    let mut visited = HashSet::new();
    for _ in 0..16 {
        let key = minecraft_reference(&current)?;
        if matches!(key, "builtin/generated" | "builtin/entity") {
            cache.entry(key.into()).or_insert_with(|| Json::Obj(Vec::new()));
            return Some(());
        }
        if missing.contains(key) || !visited.insert(key.to_owned()) { return None; }
        if !cache.contains_key(key) {
            let parsed = source.read(&format!("assets/minecraft/models/{key}.json"))
                .filter(|v| v.len() <= 128*1024)
                .and_then(|data| parse_json(&data).ok());
            let Some(json) = parsed else { missing.insert(key.to_owned()); return None; };
            cache.insert(key.to_owned(), json);
        }
        match cache.get(key)?.get("parent").and_then(Json::as_str) {
            Some(parent) => current = parent.to_owned(),
            None => return Some(()),
        }
    }
    None
}

/// The Java generated-item parent is a renderer, not an on-disk model.
fn generated_item(source: &Source, cache: &HashMap<String, Json>, reference: &str,
    tints: ItemTints, images: &mut HashMap<String, Image>) -> Option<InventoryModelSprite>
{
    let mut layers = [None; 5];
    let mut current = reference;
    for _ in 0..16 {
        let json = cache.get(minecraft_reference(current)?)?;
        if let Some(textures) = json.get("textures") {
            for (i, layer) in layers.iter_mut().enumerate() {
                if layer.is_none() {
                    *layer = textures.get(&format!("layer{i}")).and_then(Json::as_str);
                }
            }
        }
        if matches!(minecraft_reference(current)?, "item/generated" | "builtin/generated") {
            let mut result = None::<Image>;
            for (i, path) in layers.into_iter().enumerate() {
                let Some(path) = path else { break; };
                let image = image_for(source, images, path, true)?.scaled_nearest(16,16);
                let image = if let Some(tint) = tints[i] { image.tinted(tint) } else { image };
                result = Some(match result {
                    None => image,
                    Some(base) => alpha_over(&base, &image),
                });
            }
            return finish(result?);
        }
        current = json.get("parent")?.as_str()?;
    }
    None
}

fn alpha_over(base: &Image, front: &Image) -> Image {
    let mut image = base.clone();
    for (dst, src) in image.rgba.chunks_exact_mut(4).zip(front.rgba.chunks_exact(4)) {
        let a = u32::from(src[3]);
        let b = u32::from(dst[3]) * (255-a);
        let total = 255*a+b;
        if total == 0 { continue; }
        for c in 0..3 {
            dst[c] = ((u32::from(src[c])*255*a + u32::from(dst[c])*b + total/2)/total) as u8;
        }
        dst[3] = ((total+127)/255) as u8;
    }
    image
}

fn image_for<'a>(source: &Source, images: &'a mut HashMap<String, Image>,
    raw: &str, animation_frame: bool) -> Option<&'a Image>
{
    let key = minecraft_reference(raw)?;
    if !images.contains_key(key) {
        let image = source.read_image(&texture_rel(key)).ok()?;
        images.insert(key.into(), if animation_frame { image.first_frame() } else { image });
    }
    images.get(key)
}

/// These items use built-in entity renderers in Java, not JSON block faces.
fn special_item(source: &Source, id: &str, images: &mut HashMap<String, Image>)
    -> Option<InventoryModelSprite>
{
    let (sheet, parts, rotation, scale, center_y) = match id {
        "ender_chest" => ("entity/chest/ender", mob_model::ender_chest_parts(), [30.,225.,0.], 0.68, 0.47),
        "dragon_head" => ("entity/enderdragon/dragon", mob_model::dragon_trophy_parts(false),
            [24.,140.,0.], 0.96, 0.22),
        "chest" => ("entity/chest/normal", mob_model::chest_parts(), [30.,225.,0.], 0.68, 0.47),
        "red_bed" => {
            let mut parts = Vec::new();
            for head in [true, false] {
                let z = if head { -0.5 } else { 0.5 };
                for (i, mut part) in mob_model::bed_parts(head).into_iter().enumerate() {
                    // Only the outer corners of the joined bed have legs.
                    if i != 0 && ((part.min.z + part.max.z < 0.) != head) { continue; }
                    for pos in [&mut part.min, &mut part.max, &mut part.pivot] { pos.z += z; }
                    parts.push(part);
                }
            }
            ("entity/bed/red", parts, [30.,225.,0.], 0.51, 0.28)
        }
        "wither_skeleton_skull" => {
            let head = MobPart {
                min:Vec3::new(-0.25,-0.25,-0.25), max:Vec3::new(0.25,0.25,0.25),
                tile:0, front_tile:0,
                tex:PartTex::Sheet { sheet:EntitySheet::WitherSkeleton, uv:[0.,0.],
                    size:[8.,8.,8.], mirror:false },
                paint:[255;3], feature:Feature::None, pivot:Vec3::ZERO,
                pitch:0.,yaw:0.,roll:0.,
            };
            ("entity/skeleton/wither_skeleton", vec![head], [30.,45.,0.], 1., -3./16.)
        }
        "shulker_box" => ("entity/shulker/shulker",
            mob_model::closed_shulker_box_parts().to_vec(), [30.,45.,0.], 0.625, 0.),
        "shield" => {
            // This sheet has the same 64 x 64 UV space as the chest.
            let bx = |min, max, uv, size| MobPart {
                min, max, tile:0, front_tile:0,
                tex:PartTex::Sheet { sheet:EntitySheet::Chest, uv, size, mirror:false },
                paint:[255;3], feature:Feature::None, pivot:Vec3::new(0.,0.,0.),
                pitch:0.,yaw:0.,roll:0.,
            };
            let plate = bx(Vec3::new(-6.,-11.,-1.)*(1./16.),Vec3::new(6.,11.,0.)*(1./16.),
                [0.,0.], [12.,22.,1.]);
            let handle = bx(Vec3::new(-1.,-3.,0.)*(1./16.),Vec3::new(1.,3.,6.)*(1./16.),
                [26.,0.], [2.,6.,6.]);
            ("entity/shield_base_nopattern", vec![plate,handle], [10.,205.,0.], 0.72, 0.)
        }
        _ => return None,
    };
    let material = image_for(source, images, sheet, false)?;
    let minimum = if id == "dragon_head" { 256 } else { 64 };
    let correct_ratio = if id == "wither_skeleton_skull" {
        material.height.checked_mul(2) == Some(material.width)
    } else { material.width == material.height };
    if !correct_ratio || material.width < minimum { return None; }
    let quads = parts.iter().flat_map(mob_model::part_faces).map(|face| BakedQuad {
        corners:face.corners.map(|p| [0.5+p.x,0.5+p.y-center_y,0.5+p.z]),
        uv:face.uvs,tile:0,normal:[face.normal.x,face.normal.y,face.normal.z],
        shade:face.shade,cull:None,tinted:false,unshaded:false,
    }).collect();
    rasterize(quads, [rotation,[0.;3],[scale;3]], &[material], None)
}

fn render(
    source: &Source, cache: &HashMap<String, Json>, reference: &str, tint: Option<[u8;3]>,
    images: &mut HashMap<String, Image>,
) -> Option<InventoryModelSprite> {
    let mut material_names = Vec::<String>::new();
    let (quads, [rotation, translation, scale]) = inventory_geometry(cache, reference, |raw| {
        let path = minecraft_reference(raw)?;
        if !images.contains_key(path) {
            let img = source.read_image(&texture_rel(path)).ok()?.first_frame();
            images.insert(path.into(), img);
        }
        Some(match material_names.iter().position(|n| n == path) {
            Some(i) => i as u16,
            None => { material_names.push(path.into()); (material_names.len()-1) as u16 }
        })
    })?;
    let materials = material_names.iter().map(|path| images.get(path)).collect::<Option<Vec<_>>>()?;
    rasterize(quads, [rotation, translation, scale], &materials, tint)
}

fn rasterize(quads: Vec<BakedQuad>, [rotation, translation, scale]: [[f32; 3]; 3],
    materials: &[&Image], tint: Option<[u8; 3]>) -> Option<InventoryModelSprite>
{
    finish_geometry(&quads, [rotation,translation,scale], materials, tint, None)
}

pub(super) fn raster_image(quads: Vec<BakedQuad>, transform: [[f32; 3]; 3],
    materials: &[&Image], tint: Option<[u8;3]>, width: usize, height: usize,
) -> Option<Image> {
    raster_image_modulated(&quads,transform,materials,tint,[width,height],None)
}

fn raster_image_modulated(quads: &[BakedQuad], [rotation, translation, scale]: [[f32; 3]; 3],
    materials: &[&Image], tint: Option<[u8; 3]>, [width,height]: [usize;2],
    modulation: Option<&[[f32;4]]>,
) -> Option<Image> {
    let rotated = |p: [f32;3]| {
        // Apply local Z, then Y, then X, about the slot's center.
        let p = rotate_axis(p,[0.;3],2,rotation[2]);
        let p = rotate_axis(p,[0.;3],1,rotation[1]);
        rotate_axis(p,[0.;3],0,rotation[0])
    };
    let project = |p: [f32;3]| {
        let p = rotated(std::array::from_fn(|i| (p[i]-0.5)*scale[i]));
        [
            (p[0]+translation[0])*height as f32+0.5*width as f32,
            (0.5-p[1]-translation[1])*height as f32,
            p[2]+translation[2],
        ]
    };
    let mut rgba = vec![0;width*height*4];
    let mut depth = vec![f32::NEG_INFINITY; width*height];
    let material_translucency: Vec<_> = materials.iter().map(|img|
        img.rgba.chunks_exact(4).any(|p| p[3]>0 && p[3]<255)
    ).collect();
    let translucent = modulation.is_some_and(|colors| colors.iter().any(|c| c[3] < 1.0))
        || material_translucency.iter().any(|&alpha| alpha);
    let mut fragments = translucent.then(|| vec![Vec::<(f32,[u8;4])>::new();width*height]);
    let light_a = Vec3::new(0.2,1.,-0.7).normalized();
    let light_b = Vec3::new(-0.2,1.,0.7).normalized();
    for (index,quad) in quads.iter().enumerate() {
        let tint_world = modulation.and_then(|colors| colors.get(index)).copied().unwrap_or([1.;4]);
        let n = rotated(std::array::from_fn(|i|
            if scale[i].abs() > 0.000001 { quad.normal[i]/scale[i] } else { 0. }));
        let material_index = quad.tile as usize;
        // Vidro translúcido precisa das faces do fundo; não faça isso
        // para recortes binários (folhas, bastões etc.) nem faces opacas.
        let two_sided = *material_translucency.get(material_index)? || tint_world[3] < 1.;
        if n[2].abs() <= 0.00001 || (n[2] < 0. && !two_sided) { continue; }
        let normal = Vec3::new(n[0],n[1],n[2]).normalized();
        let light = if quad.unshaded { 1. } else {
            (0.4+0.6*(normal.dot(light_a).max(0.)+normal.dot(light_b).max(0.))).min(1.)
        };
        let material = materials.get(quad.tile as usize)?;
        let p = quad.corners.map(project);
        let (a,b,c) = (p[0],p[1],p[3]);
        let (ax,ay,bx,by) = (b[0]-a[0],b[1]-a[1],c[0]-a[0],c[1]-a[1]);
        let det = ax*by-ay*bx;
        if det.abs()<0.000001 { continue; }
        let min = |i| p.iter().map(|v: &[f32;3]| v[i]).fold(f32::INFINITY,f32::min).floor().max(0.) as usize;
        let max = |i| p.iter().map(|v: &[f32;3]| v[i]).fold(f32::NEG_INFINITY,f32::max).ceil().clamp(0.,[width,height][i] as f32) as usize;
        for y in min(1)..max(1) {
            for x in min(0)..max(0) {
                let (px,py) = (x as f32+0.5-a[0],y as f32+0.5-a[1]);
                let (u,v) = ((px*by-py*bx)/det,(py*ax-px*ay)/det);
                if !(-0.00001..=1.00001).contains(&u) || !(-0.00001..=1.00001).contains(&v) { continue; }
                let z = a[2]+u*(b[2]-a[2])+v*(c[2]-a[2]);
                let index = y*width+x;
                if !translucent && z < depth[index]-0.000001 { continue; }
                let uv: [f32;2] = std::array::from_fn(|i| {
                    let uv = quad.uv;
                    let value = uv[0][i]+u*(uv[1][i]-uv[0][i])+v*(uv[3][i]-uv[0][i]);
                    // O mesher indexa UV no mundo e usa repeat (V
                    // negativo nas laterais). Modelos GUI usam recorte.
                    if modulation.is_some() { value.rem_euclid(1.) }
                    else { value.clamp(0.,0.999_999) }
                });
                let color = material.pixel((uv[0]*material.width as f32) as u32,(uv[1]*material.height as f32) as u32);
                if color[3] == 0 { continue; }
                let t = if quad.tinted { tint.unwrap_or([255;3]) } else { [255;3] };
                let mut shaded = color;
                for c in 0..3 {
                    shaded[c] = (color[c] as f32*light*tint_world[c]*(t[c] as f32/255.)).round() as u8;
                }
                shaded[3] = (f32::from(color[3])*tint_world[3]).round() as u8;
                if shaded[3] == 0 { continue; }
                if let Some(lists) = &mut fragments {
                    let list = &mut lists[index];
                    if let Some(last) = list.iter_mut().find(|(d,_)| (*d-z).abs()<0.000001) {
                        *last = (z,shaded);
                    } else if list.len() < 16 {
                        list.push((z,shaded));
                    } else {
                        return None; // unlikely unsupported complex translucent model
                    }
                } else {
                    depth[index] = z;
                    rgba[index*4..index*4+4].copy_from_slice(&shaded);
                }
            }
        }
    }
    if let Some(lists) = &mut fragments {
        for (i,list) in lists.iter_mut().enumerate() {
            list.sort_by(|a,b| a.0.total_cmp(&b.0));
            let mut acc = [0f32;4];
            for &(_,color) in list.iter() {
                let a = f32::from(color[3])/255.;
                for c in 0..3 { acc[c] = f32::from(color[c])*a+acc[c]*(1.-a); }
                acc[3] = a+acc[3]*(1.-a);
            }
            if acc[3] > 0. {
                for c in 0..3 { rgba[i*4+c] = (acc[c]/acc[3]).round() as u8; }
                rgba[i*4+3] = (255.*acc[3]).round() as u8;
            }
        }
    }
    Some(Image { width:width as u32,height:height as u32,rgba })
}

pub(super) fn finish(image: Image) -> Option<InventoryModelSprite> {
    let inventory = HudSpriteMesh::bake(&image);
    (!inventory.rects.is_empty()).then_some(InventoryModelSprite { inventory, dense_grid: None,atlas_image:None,atlas_uv:None })
}

fn finish_geometry(quads: &[BakedQuad], transform: [[f32;3];3],
    materials: &[&Image], tint: Option<[u8;3]>, modulation: Option<&[[f32;4]]>,
) -> Option<InventoryModelSprite> {
    let bake = |size| raster_image_modulated(quads,transform,materials,tint,[size,size],modulation)
        .map(|image| HudSpriteMesh::bake(&image)).filter(|mesh| !mesh.rects.is_empty());
    let mut inventory = bake(32)?;
    // Rasterize diretamente na resolução-alvo em vez de subamostrar
    // a imagem 32x32 (arestas finas e transparências perdem pixels).
    let dense_grid = if inventory.rects.len() > 400 { bake(20) } else { None };
    if inventory.rects.len() > 700 {
        if let Some(compact) = bake(24) { inventory = compact; }
    }
    let atlas_image=raster_image_modulated(quads,transform,materials,tint,[48,48],modulation);
    Some(InventoryModelSprite { inventory,dense_grid,atlas_image,atlas_uv:None })
}

fn block_transform(block: crate::block::BlockId) -> [[f32;3];3] {
    // As duas formas têm o mesmo centro/eixos do slot Java. A
    // escada canônica sobe para norte; vê-se o degrau por sul.
    let y = if crate::block::stairs_info(block).is_some()
        || block == crate::block::PURPUR_STAIRS { 45. } else { 225. };
    [[30.,y,0.],[0.;3],[0.625;3]]
}

fn block_state_fallback(
    source: &Source, block: crate::block::BlockId, name: &str, state: &[(&str,&str)],
    model_files: &mut HashMap<String, Json>, missing: &mut HashSet<String>,
    images: &mut HashMap<String, Image>, tint: Option<[u8;3]>,
) -> Option<InventoryModelSprite> {
    let name = minecraft_reference(name)?;
    let bytes = source.read(&format!("assets/minecraft/blockstates/{name}.json"))?;
    if bytes.len()>128*1024 { return None; }
    let blockstate = parse_json(&bytes).ok()?;
    for reference in inventory_block_references(&blockstate,state)? {
        read_model_chain(source,&reference,model_files,missing)?;
    }
    let mut material_names = Vec::new();
    let quads = inventory_block_geometry(&blockstate,state,model_files,|raw| {
        let path = minecraft_reference(raw)?;
        image_for(source,images,path,true)?;
        let i = material_names.iter().position(|p| *p == path).unwrap_or_else(|| {
            material_names.push(path.to_owned()); material_names.len()-1
        });
        u16::try_from(i).ok()
    })?;
    let materials = material_names.iter().map(|p| images.get(p)).collect::<Option<Vec<_>>>()?;
    let mut sprite=finish(raster_image_modulated(&quads,block_transform(block),&materials,tint,[16,16],None)?)?;
    sprite.atlas_image=raster_image_modulated(&quads,block_transform(block),&materials,tint,[48,48],None);
    Some(sprite)
}

fn placement_fallback(
    block: crate::block::BlockId, registry: &crate::block::BlockRegistry,
    tiles: &HashMap<u16,Image>, generated: &mut HashMap<u16,Image>,
) -> Option<InventoryModelSprite> {
    let mesh = crate::meshing::mesh_inventory_block(block,registry);
    let vertices = mesh.vertices.chunks_exact(4).chain(mesh.transparent_vertices.chunks_exact(4));
    if mesh.vertices.len()%4 != 0 || mesh.transparent_vertices.len()%4 != 0 {
        return None;
    }
    // Sem nenhum material do pacote neste bloco, preserve a arte
    // procedural anterior e nem materialize os tiles próprios.
    if !vertices.clone().any(|q| u16::try_from(q[0].tile).is_ok_and(|id| tiles.contains_key(&id))) {
        return None;
    }
    let mut used_tiles = Vec::new();
    let mut colors = Vec::new();
    let mut quads = Vec::new();
    for q in vertices {
        let id = u16::try_from(q[0].tile).ok()?;
        // Amostra a mesma camada base que o atlas já usa no mundo.
        if !tiles.contains_key(&id) {
            if let std::collections::hash_map::Entry::Vacant(e) = generated.entry(id) {
                e.insert(crate::texture::inventory_procedural_tile(id)?);
            }
        }
        let i = used_tiles.iter().position(|&v| v == id).unwrap_or_else(|| {
            used_tiles.push(id); used_tiles.len()-1
        });
        // Um bloco solto não tem AO de vizinho; a cor é constante
        // por face. O quádruplo é a configuração real do mesher.
        colors.push(q[0].color);
        quads.push(BakedQuad {
            corners: std::array::from_fn(|i| q[i].position),
            uv: std::array::from_fn(|i| q[i].uv),
            tile: u16::try_from(i).ok()?,
            normal:q[0].normal, shade:1., cull:None, tinted:false, unshaded:true,
        });
    }
    let materials = used_tiles.iter().map(|id| tiles.get(id).or_else(|| generated.get(id)))
        .collect::<Option<Vec<_>>>()?;
    // PNG parcial: conserve o mesmo orçamento do fallback anterior.
    let mut sprite=finish(raster_image_modulated(&quads,block_transform(block),&materials,None,[16,16],Some(&colors))?)?;
    sprite.atlas_image=raster_image_modulated(&quads,block_transform(block),&materials,None,[48,48],Some(&colors));
    Some(sprite)
}

pub(super) struct InventoryBake {
    pub(super) icons: HashMap<&'static str, InventoryModelSprite>,
    pub(super) missing: Vec<&'static str>,
    pub(super) placement: HashSet<&'static str>,
}

fn special_name(id: crate::item::ItemId, name: &str) -> &'static str {
    match id {
        crate::item::ITEM_ENDER_CHEST => "ender_chest",
        crate::item::ITEM_DRAGON_HEAD => "dragon_head",
        crate::item::ITEM_SHULKER_BOX => "shulker_box",
        crate::item::ITEM_WITHER_SKULL => "wither_skeleton_skull",
        _ => match name {
            "bau" => "chest", "cama" => "red_bed", "escudo" => "shield", _ => "",
        },
    }
}

/// Art-only local render; no ItemRegistry allocation, no block placement
/// fallback, no substitute for missing resources. The same GUI geometry
/// and generated layers as registered item icons are used.
#[cfg(feature="qa-chiseled-bookshelf-runtime")]
pub(super) fn bake_shelf_item(source:&Source)->Option<InventoryModelSprite>{
    let(mut models,mut missing,mut images)=(HashMap::new(),HashSet::new(),HashMap::new());
    let (reference,tints)=item_reference(source,"chiseled_bookshelf",None,&mut images)?;
    if tints.iter().any(Option::is_some){return None;}
    read_model_chain(source,&reference,&mut models,&mut missing)?;
    render(source,&models,&reference,None,&mut images)
}
pub(super) fn bake_advancement_icons(source:&Source,keys:&[String])->HashMap<String,HudSpriteMesh>{
    let mut models=HashMap::new();let mut missing=HashSet::new();let mut images=HashMap::new();let mut out=HashMap::new();
    for key in keys.iter().take(128){
        let Some(id)=key.strip_prefix("minecraft:").and_then(minecraft_reference) else{continue;};
        if out.contains_key(key){continue;}
        let sprite=item_reference(source,id,None,&mut images).and_then(|(reference,tints)|{
            read_model_chain(source,&reference,&mut models,&mut missing)?;
            render(source,&models,&reference,tints[0],&mut images)
                .or_else(||generated_item(source,&models,&reference,tints,&mut images))
        });
        if let Some(sprite)=sprite{out.insert(key.clone(),sprite.inventory);}
    }
    out
}

pub(super) fn bake(source: &Source, tiles: &HashMap<u16,Image>) -> InventoryBake {
    let mut models = HashMap::new();
    let mut missing = HashSet::new();
    let mut images = HashMap::new();
    let mut result = InventoryBake { icons:HashMap::new(),missing:Vec::new(),placement:HashSet::new() };
    let mut generated = HashMap::new();
    let blocks = crate::block::BlockRegistry::new();
    let block_mappings: HashMap<_,_> = crate::vanilla_model::block_mappings()
        .into_iter().map(|mapping| (mapping.block,mapping)).collect();
    let registry = crate::item::ItemRegistry::new();
    let specs: HashMap<_,_> = ITEM_ICON_SPECS.iter().map(|spec|(spec.name,spec)).collect();
    for id in registry.ids() {
        let Some(def) = registry.get(id) else { continue; };
        // Live directional compass frames are baked separately with the atlas.
        if id == crate::item::ITEM_COMPASS || crate::alchemy::is_potion(id) {
            continue; // compass and potions are prepared from local textures separately
        }
        let spec = specs.get(def.name).copied();
        let from_spec = spec.and_then(item_id);
        let from_map = NAME_MAP.iter().filter(|(n,_)| *n == def.name)
            .flat_map(|(_,keys)| keys.iter().filter_map(|key| key.strip_prefix("item.minecraft.")
                .or_else(|| key.strip_prefix("block.minecraft."))));
        let direct = spec.and_then(|s| {
            (s.overlay.is_none() && s.crop.is_none() && s.iso_top.is_none())
                .then(|| s.paths.first()?.strip_prefix("item/")).flatten()
        });
        // O registro tem um nome pt-BR; a identidade do frasco independe
        // de acento, tradução e do sprite reservado à barra rápida.
        let from_end = (id == crate::item::ITEM_DRAGON_BREATH).then_some("dragon_breath");
        let from_block = def.places.and_then(crate::vanilla_loot::block_vanilla_id);
        let ids = from_end.into_iter().chain(from_spec).chain(from_map).chain(direct).chain(from_block);
        let special = special_name(id, def.name);
        let mut tried = !special.is_empty();
        let mut seen = HashSet::new();
        if let Some(icon) = special_item(source, special, &mut images) {
            result.icons.insert(def.name,icon);
            continue;
        }
        let tint = spec.and_then(|s| s.tint);
        // Keep existing data-driven potion color for conditional items.
        if spec.is_some_and(|s| s.overlay.is_some() && s.iso_top.is_none()) { continue; }
        for name in ids.filter(|name| seen.insert(*name)) {
            let Some(name) = minecraft_reference(name) else { continue; };
            tried = true;
            let model = item_reference(source,name,tint,&mut images).and_then(|(reference,tints)| {
                read_model_chain(source,&reference,&mut models,&mut missing)?;
                render(source,&models,&reference,tints[0],&mut images)
                    .or_else(|| generated_item(source,&models,&reference,tints,&mut images))
            });
            let icon = model.or_else(|| {
                let path = format!("item/{name}");
                let image = image_for(source,&mut images,&path,true)?;
                let image = image.scaled_nearest(16,16);
                finish(tint.map_or_else(|| image.clone(), |t| image.tinted(t)))
            });
            if let Some(icon) = icon {
                result.icons.insert(def.name,icon);
                break;
            }
        }
        if !result.icons.contains_key(def.name) {
            if let Some(block) = def.places.filter(|_| crate::icones::icone_plano_do_nome(def.name).is_none()
                && crate::icones::maquina_do_nome(def.name).is_none())
            {
                let from_state = block_mappings.get(&block).map(|m| (m.blockstate,m.state.as_slice()))
                    .or_else(|| from_block.or(from_spec).map(|name| (name,&[][..])));
                let icon = from_state.and_then(|(name,state)| block_state_fallback(
                    source,block,name,state,&mut models,&mut missing,&mut images,tint))
                    .or_else(|| placement_fallback(block,&blocks,tiles,&mut generated));
                if let Some(icon) = icon {
                    result.icons.insert(def.name,icon);
                    result.placement.insert(def.name);
                }
            }
            if tried && !result.icons.contains_key(def.name) { result.missing.push(def.name); }
        }
    }
    result
}

#[cfg(test)]
mod raster_tests {
    use super::*;

    fn face(z: f32, normal_z: f32, tile: u16) -> BakedQuad {
        BakedQuad {
            corners: [[0.1,0.1,z],[0.9,0.1,z],[0.9,0.9,z],[0.1,0.9,z]],
            uv: [[0.,0.],[1.,0.],[1.,1.],[0.,1.]],
            tile, normal:[0.,0.,normal_z], shade:1., cull:None, tinted:false, unshaded:true,
        }
    }

    #[test]
    fn vidro_da_grade_compoe_face_de_tras_sem_reexibir_recorte_opaco() {
        let rgba = |color: [u8;4]| Image { width:1,height:1,rgba:color.into() };
        let blue = rgba([0,0,240,128]);
        let red = rgba([240,0,0,128]);
        let opaque = rgba([0,220,0,255]);
        let quads = vec![face(0.7,1.,0),face(0.3,-1.,1)];
        let transform = [[0.;3],[0.;3],[1.;3]];
        let glass = raster_image(quads.clone(),transform,&[&blue,&red],None,20,20).unwrap();
        assert_eq!(glass.pixel(10,10), [80,0,160,192]);
        let solid = raster_image(quads,transform,&[&blue,&opaque],None,20,20).unwrap();
        assert_eq!(solid.pixel(10,10), [0,0,240,128]);
    }

    #[test]
    fn grade_densa_e_reamostrada_da_geometria_sem_copiar_grade_grande() {
        let material = Image { width:32,height:32,rgba: (0..32u8).flat_map(|y|
            (0..32u8).flat_map(move |x| [x*7, y*7, 180, 255])).collect() };
        let quad = face(0.7,1.,0);
        let transform = [[0.;3],[0.;3],[1.;3]];
        let sprite = finish_geometry(&[quad.clone()],transform,&[&material],None,None).unwrap();
        let dense = sprite.dense_grid.unwrap();
        assert_eq!((dense.width,dense.height),(20,20));
        assert!(dense.rects.len() <= 400);
        let old = HudSpriteMesh::bake(&raster_image(vec![quad],transform,&[&material],None,32,32)
            .unwrap().scaled_nearest(20,20));
        assert_ne!(dense.rects,old.rects);
    }
}
