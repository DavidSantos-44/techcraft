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
        // The food front now intentionally loads all three beetroot
        // icons from Java for hotbar/hand/menu/drop. Other entries keep
        // their pre-existing menu-only behavior and the empty pack
        // must never manufacture a purported local sprite.
        assert!(empty_pack.item_icon(name).is_none());
        if matches!(id,ITEM_BEETROOT|ITEM_BEETROOT_SEEDS|ITEM_BEETROOT_SOUP){
            assert_eq!(pack.item_icon(name).unwrap().pixel(0,0),[21,88,117,255],"hotbar: {name}");
        }else{assert!(pack.item_icon(name).is_none(),"hotbar: {name}");}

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


#[test]
fn menu_atlas_renderiza_grade_cursor_e_contagem_em_ordem() {
    const PNG: [u8; 70] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 16, 141, 40, 253, 15,
        0, 3, 74, 1, 226, 84, 156, 61, 133, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let root=TemporaryPack::new().unwrap();
    let write=|path:&str,bytes:&[u8]| {
        let path=root.0.join(format!("assets/minecraft/{path}"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path,bytes).unwrap();
    };
    write("textures/block/pedra_teste.png",&PNG);
    let model=br##"{"display":{"gui":{"rotation":[30,225,0],"scale":[0.625,0.625,0.625]}},
        "elements":[{"from":[0,0,0],"to":[16,16,16],"shade":false,"faces":{
        "north":{"texture":"block/pedra_teste"},"south":{"texture":"block/pedra_teste"},
        "west":{"texture":"block/pedra_teste"},"east":{"texture":"block/pedra_teste"},"up":{"texture":"block/pedra_teste"}}}]}"##;
    write("models/item/stone.json", model);
    write("models/item/purpur_block.json",model);
    let pack=Box::leak(Box::new(crate::texpack::load_from_path(&root.0).unwrap()));
    let atlas=pack.menu_icon_atlas().unwrap();
    assert_eq!((atlas.width,atlas.height),(100,50));
    let uv=pack.menu_icon_atlas_uv("pedra").unwrap();
    let other=pack.menu_icon_atlas_uv("bloco de purpur").unwrap();
    assert_eq!(uv[2]-uv[0],48.);
    assert_ne!(uv,other);
    assert_eq!(atlas.pixel((uv[0]+24.) as u32,(uv[1]+24.) as u32),[21,88,117,255]);
    assert_eq!(atlas.pixel((uv[0]-1.) as u32,(uv[1]+24.) as u32),[0;4]);
    let mut view=SlotView::new(IconKind::Generic,[1.;4],23);
    view.name=Some("pedra");
    let a=16./9.;
    let layout=creative_layout(a);
    let slots=[view;36];
    let grid=[view;45];
    let run=||build_creative_ui_with_pack(a,&layout,&grid,&slots,Some(view),(0.8,0.8),"",false,0,1,None,Some(pack));
    let old=run();
    GPU_MENU_PACK.set(pack).ok().unwrap();
    let new=run();
    let encoded=new.iter().filter(|v|v.color[3]<0.).count();
    assert_eq!(encoded,82*6);
    assert!(new.len()<old.len());
    assert!(new.last().unwrap().color[3]>=0.,"contagem depois do ícone do cursor");
    let mut personal=Vec::new();
    push_menu_item_visual(&mut personal,(-0.1,-0.1,0.1,0.1),view,Some(pack));
    assert_eq!(personal.len(),6);
    assert_eq!(personal[0].color,[uv[0],uv[3],0.,-1.]);
    assert_eq!(personal[2].color,[uv[2],uv[1],0.,-1.]);
}

#[test]
#[ignore = "benchmark local; requer TECHCRAFT_QA_JAVA_JAR"]
fn mede_atlas_menu_com_pacote_local() {
    use std::{hint::black_box, time::Instant};
    let path=std::env::var_os("TECHCRAFT_QA_JAVA_JAR").expect("JAR local");
    let pack=Box::leak(Box::new(crate::texpack::load_from_path(std::path::Path::new(&path)).unwrap()));
    let audit=&pack.report.creative_icons;
    let count=audit.iter().filter(|e|pack.menu_icon_atlas_uv(e.name).is_some()).count();
    let atlas=pack.menu_icon_atlas().unwrap();
    println!("atlas {}x{}, {} bytes, {} modelos 3D em {} itens",
        atlas.width,atlas.height,atlas.rgba.len(),count,audit.len());
    let slot=|i:usize| {
        let mut item=SlotView::new(IconKind::Generic,[1.;4],64);
        item.name=Some(audit[i].name);
        item
    };
    let a=16./9.;
    let layout=creative_layout(a);
    let slots:[_;36]=std::array::from_fn(slot);
    let grid:[_;45]=std::array::from_fn(slot);
    let run=||build_creative_ui_with_pack(a,&layout,&grid,&slots,Some(slot(0)),(0.8,0.8),"",false,0,1,None,Some(pack));
    let measure=||{
        let full=run();
        let quads = full.iter().filter(|v|v.color[3]<0.).count()/6;
        let mut samples = [0.;250];
        for sample in &mut samples {
            let now=Instant::now();
            black_box(run());
            *sample=now.elapsed().as_secs_f64()*1000.;
        }
        samples.sort_unstable_by(f64::total_cmp);
        println!("{} vértices, {} B enviados, {} quads atlas; CPU P50/P95 {:.3}/{:.3} ms",
            full.len(),full.len()*std::mem::size_of::<HudVertex>(),quads,samples[125],samples[237]);
    };
    measure();
    GPU_MENU_PACK.set(pack).ok().unwrap();
    measure();
}
