use super::*;
use crate::item::{
    ItemRegistry, ITEM_BEETROOT, ITEM_BEETROOT_SEEDS, ITEM_BEETROOT_SOUP, ITEM_COMPARATOR,
    ITEM_MINECART, ITEM_OAK_BOAT, ITEM_REPEATER, ITEM_SADDLE,
};
use std::{
    fs, io,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct TemporaryPack(PathBuf);

impl TemporaryPack {
    fn new() -> io::Result<Self> {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("techcraft-menu-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for TemporaryPack {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn menus_pegam_sprites_locais_sem_mudar_o_icone_da_barra() {
    // 1x1 solid, generated for testing. No Minecraft art in the fixture.
    const PNG: [u8; 70] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 16, 141, 40, 253, 15,
        0, 3, 74, 1, 226, 84, 156, 61, 133, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let specs = [
        (ITEM_OAK_BOAT, "oak_boat"),
        (ITEM_MINECART, "minecart"),
        (ITEM_SADDLE, "saddle"),
        (ITEM_BEETROOT, "beetroot"),
        (ITEM_BEETROOT_SEEDS, "beetroot_seeds"),
        (ITEM_BEETROOT_SOUP, "beetroot_soup"),
        (ITEM_REPEATER, "repeater"),
        (ITEM_COMPARATOR, "comparator"),
    ];
    let root = TemporaryPack::new().unwrap();
    let empty_pack = crate::texpack::load_from_path(&root.0).unwrap();
    let path = root.0.join("assets/minecraft/textures/item");
    fs::create_dir_all(&path).unwrap();
    for (_, key) in specs {
        fs::write(path.join(format!("{key}.png")), PNG).unwrap();
    }
    let pack = crate::texpack::load_from_path(&root.0).unwrap();
    let items = ItemRegistry::new();
    for (id, key) in specs {
        let name = items.get(id).unwrap().name;
        let menu = pack
            .inventory_model_sprite(name)
            .unwrap_or_else(|| panic!("{key}"));
        let dense = pack.creative_model_sprite(name).unwrap();
        assert_eq!((menu.width, menu.height), (16, 16));
        assert_eq!(menu.rects.len(), 1);
        assert_eq!(menu.rects, dense.rects);
        assert_eq!(menu.rects[0].color, [21, 88, 117, 255]);
        assert!(empty_pack.inventory_model_sprite(name).is_none());
        assert!(pack.item_icon(name).is_none(), "hotbar: {name}");

        let mut view = SlotView::new(IconKind::Generic, [1., 0., 0., 1.], 1);
        view.name = Some(name);
        let rect = (-0.1, -0.1, 0.1, 0.1);
        let mut inventory = Vec::new();
        let mut creative = Vec::new();
        push_menu_item_visual(&mut inventory, rect, view, Some(&pack));
        push_catalog_item(&mut creative, rect, view, Some(&pack));
        assert_eq!(inventory.len(), 6, "{name}");
        assert_eq!(creative.len(), 6, "{name}");
        assert!(inventory
            .iter()
            .zip(&creative)
            .all(|(a, b)| a.position == b.position && a.color == b.color));
        assert!(creative
            .iter()
            .all(|v| v.color[0] != 1. && v.color[3] == 1.));
        // Sem PNG do painel, caminho nativo recusa o fundo; modelo
        // ainda deve ser usado no slot (esquerda) e no cursor (direita).
        let aspect = 16./9.;
        let original = java_inventory_layout(1280,720);
        let mut slots = [SlotView::default();36];
        slots[9] = view;
        assert!(build_java_inventory_ui_with_pack(aspect,&original,&slots,&[], SlotView::default(),
            &[SlotView::default();5],Some(view),(0.8,0.8),&pack).is_none());
        let layout = inventory_layout(aspect,2,2);
        let rendered = build_inventory_ui_timed_with_pack(aspect,&layout,&slots,&[],
            SlotView::default(),Some(view),(0.8,0.8),0.,Some(&pack));
        let expected = [21.,88.,117.,255.].map(|v| v/255.);
        let sampled: Vec<_> = rendered.iter().filter(|v| v.color==expected).collect();
        assert_eq!(sampled.len(),12,"{name}");
        assert_eq!(sampled.iter().filter(|v| v.position[0] > 0.7).count(),6,"cursor: {name}");
    }
}
