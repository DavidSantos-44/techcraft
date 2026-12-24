//! Read-only audit: run against the player's existing local Java client JAR.
use jogo_voxel::{
    hud::creative_catalog,
    icones::{icone_plano_do_nome, maquina_do_nome},
    item::{ItemRegistry, ITEM_COMPASS},
    texpack::{load_from_path, TexturePack},
};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Compass,
    Model,
    Own,
    Image,
    Fallback,
}

impl Origin {
    fn label(self) -> &'static str {
        match self {
            Self::Compass => "bussola-java",
            Self::Model => "sprite-cache-java",
            Self::Own => "arte-techcraft",
            Self::Image => "imagem-java",
            Self::Fallback => "fallback",
        }
    }
}

fn catalog_origins(pack: &TexturePack) -> Vec<(u16, &'static str, Origin, Option<usize>)> {
    let items = ItemRegistry::new();
    creative_catalog(&items)
        .into_iter()
        .filter_map(|id| {
            let item = items.get(id)?;
            // Same precedence as push_catalog_item with the pack active.
            let native = (id == ITEM_COMPASS)
                .then(|| pack.inventory_compass_sprite(0))
                .flatten();
            let (origin, rects) = if let Some(sprite) = native {
                (Origin::Compass, Some(sprite.rects.len()))
            } else if let Some(sprite) = pack.creative_model_sprite(item.name) {
                (Origin::Model, Some(sprite.rects.len()))
            } else if icone_plano_do_nome(item.name).is_some()
                || maquina_do_nome(item.name).is_some()
            {
                (Origin::Own, None)
            } else if pack.inventory_icon(item.name).is_some() {
                (Origin::Image, None)
            } else {
                (Origin::Fallback, None)
            };
            Some((id.0, item.name, origin, rects))
        })
        .collect()
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = args
        .next()
        .map(PathBuf::from)
        .ok_or("informe o arquivo .jar local do Minecraft Java; nada será baixado")?;
    if args.next().is_some() {
        return Err("informe apenas o arquivo .jar local".into());
    }
    if !path.is_file() || path.extension().and_then(|x| x.to_str()) != Some("jar") {
        return Err("a entrada precisa ser um .jar local existente".into());
    }
    let pack = load_from_path(&path).map_err(|_| "não foi possível abrir o .jar local")?;
    let rows = catalog_origins(&pack);
    if !rows
        .iter()
        .any(|row| matches!(row.2, Origin::Compass | Origin::Model | Origin::Image))
    {
        return Err("o .jar informado não forneceu nenhuma imagem local reconhecível".into());
    }
    println!("id\torigem\tretangulos\titem");
    for (id, name, origin, rects) in &rows {
        println!(
            "{id}\t{}\t{}\t{name}",
            origin.label(),
            rects.map(|n| n.to_string()).unwrap_or_default()
        );
    }
    for origin in [
        Origin::Compass,
        Origin::Model,
        Origin::Own,
        Origin::Image,
        Origin::Fallback,
    ] {
        eprintln!(
            "{}: {}",
            origin.label(),
            rows.iter().filter(|x| x.2 == origin).count()
        );
    }
    Ok(())
}
