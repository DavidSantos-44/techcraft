//! Renders inventory previews once from the player's own Java model assets.
//! Missing/unsupported models fall back to the previous icon; world and HUD
//! keep their existing paths. Nothing from the local pack is embedded.
use std::collections::{HashMap, HashSet};
use super::{texture_rel, HudSpriteMesh, Image, ItemIconSpec, Source, ITEM_ICON_SPECS};
use crate::math::Vec3;
use crate::vanilla_data::{parse_json, Json};
use crate::vanilla_model::{inventory_geometry, rotate_axis};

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

fn read_model_chain(
    source: &Source, reference: &str, cache: &mut HashMap<String, Json>,
    missing: &mut HashSet<String>,
) -> Option<()> {
    let mut current = reference.to_owned();
    let mut visited = HashSet::new();
    for _ in 0..16 {
        let key = minecraft_reference(&current)?;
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

fn render(
    source: &Source, cache: &HashMap<String, Json>, reference: &str, tint: Option<[u8;3]>,
    images: &mut HashMap<String, Image>,
) -> Option<HudSpriteMesh> {
    let mut material_names = Vec::<String>::new();
    let (quads, [rotation, translation, scale]) = inventory_geometry(cache, reference, |raw| {
        let path = minecraft_reference(raw)?;
        if !images.contains_key(path) {
            let img = source.read_image(&texture_rel(path)).ok()?.first_frame();
            if img.rgba.chunks_exact(4).any(|p| p[3] != 0 && p[3] != 255) { return None; }
            images.insert(path.into(), img);
        }
        Some(match material_names.iter().position(|n| n == path) {
            Some(i) => i as u16,
            None => { material_names.push(path.into()); (material_names.len()-1) as u16 }
        })
    })?;
    let rotated = |p: [f32;3]| {
        // Apply local Z, then Y, then X, about the slot's center.
        let p = rotate_axis(p,[0.;3],2,rotation[2]);
        let p = rotate_axis(p,[0.;3],1,rotation[1]);
        rotate_axis(p,[0.;3],0,rotation[0])
    };
    const SIZE: usize = 32;
    let project = |p: [f32;3]| {
        let p = rotated(std::array::from_fn(|i| (p[i]-0.5)*scale[i]));
        [
            (p[0]+translation[0]+0.5)*SIZE as f32,
            (0.5-p[1]-translation[1])*SIZE as f32,
            p[2]+translation[2],
        ]
    };
    let mut rgba = vec![0;SIZE*SIZE*4];
    let mut depth = [f32::NEG_INFINITY; SIZE*SIZE];
    let light_a = Vec3::new(0.2,1.,-0.7).normalized();
    let light_b = Vec3::new(-0.2,1.,0.7).normalized();
    for quad in quads {
        let n = rotated(std::array::from_fn(|i|
            if scale[i].abs() > 0.000001 { quad.normal[i]/scale[i] } else { 0. }));
        if n[2] <= 0.00001 { continue; }
        let normal = Vec3::new(n[0],n[1],n[2]).normalized();
        let light = if quad.unshaded { 1. } else {
            (0.4+0.6*(normal.dot(light_a).max(0.)+normal.dot(light_b).max(0.))).min(1.)
        };
        let material = images.get(&material_names[quad.tile as usize])?;
        let p = quad.corners.map(project);
        let (a,b,c) = (p[0],p[1],p[3]);
        let (ax,ay,bx,by) = (b[0]-a[0],b[1]-a[1],c[0]-a[0],c[1]-a[1]);
        let det = ax*by-ay*bx;
        if det.abs()<0.000001 { continue; }
        let min = |i| p.iter().map(|v: &[f32;3]| v[i]).fold(f32::INFINITY,f32::min).floor().max(0.) as usize;
        let max = |i| p.iter().map(|v: &[f32;3]| v[i]).fold(f32::NEG_INFINITY,f32::max).ceil().clamp(0.,SIZE as f32) as usize;
        for y in min(1)..max(1) {
            for x in min(0)..max(0) {
                let (px,py) = (x as f32+0.5-a[0],y as f32+0.5-a[1]);
                let (u,v) = ((px*by-py*bx)/det,(py*ax-px*ay)/det);
                if !(-0.00001..=1.00001).contains(&u) || !(-0.00001..=1.00001).contains(&v) { continue; }
                let z = a[2]+u*(b[2]-a[2])+v*(c[2]-a[2]);
                let index = y*SIZE+x;
                if z < depth[index]-0.000001 { continue; }
                let uv: [f32;2] = std::array::from_fn(|i| {
                    let uv = quad.uv;
                    (uv[0][i]+u*(uv[1][i]-uv[0][i])+v*(uv[3][i]-uv[0][i])).clamp(0.,0.999_999)
                });
                let color = material.pixel((uv[0]*material.width as f32) as u32,(uv[1]*material.height as f32) as u32);
                if color[3] == 0 { continue; }
                let t = if quad.tinted { tint.unwrap_or([255;3]) } else { [255;3] };
                depth[index] = z;
                for c in 0..3 {
                    rgba[index*4+c] = (color[c] as f32*light*(t[c] as f32/255.)).round() as u8;
                }
                rgba[index*4+3] = color[3];
            }
        }
    }
    let image = Image { width:SIZE as u32,height:SIZE as u32,rgba };
    let baked = HudSpriteMesh::bake(&image);
    if baked.rects.is_empty() { return None; }
    // Bound worst-case HUD geometry even with all slots occupied.
    Some(if baked.rects.len() <= 700 { baked } else {
        HudSpriteMesh::bake(&image.scaled_nearest(24,24))
    })
}

pub(super) fn bake(source: &Source) -> HashMap<&'static str, HudSpriteMesh> {
    let mut models = HashMap::new();
    let mut missing = HashSet::new();
    let mut images = HashMap::new();
    let mut result = HashMap::new();
    for spec in ITEM_ICON_SPECS {
        let Some(id) = item_id(spec) else { continue; };
        let reference = format!("item/{id}");
        if read_model_chain(source,&reference,&mut models,&mut missing).is_none() { continue; }
        if let Some(icon) = render(source,&models,&reference,spec.tint,&mut images) {
            result.insert(spec.name,icon);
        }
    }
    result
}
