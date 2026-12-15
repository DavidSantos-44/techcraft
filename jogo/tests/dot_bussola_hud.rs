use jogo_voxel::hud::{build_item_icon, IconKind};

#[test]
fn ponteiro_visivel_no_menu_gira_quarto_de_volta() {
    let make = |frame| build_item_icon(
        (-1.0, -1.0, 1.0, 1.0), IconKind::Compass,
        Some([0.8, 0.8, 0.8, 1.0]), None, frame,
    );
    let north = make(0);
    let east = make(8);
    assert_eq!(north.len(), east.len());
    assert!(north.len() < 80);
    let tip = |vertices: &[jogo_voxel::hud::HudVertex]| {
        vertices.iter().filter(|v| v.color == [1.0, 0.26, 0.22, 1.0])
            .max_by(|a, b| {
                let len = |v: &jogo_voxel::hud::HudVertex| v.position[0].hypot(v.position[1]);
                len(a).total_cmp(&len(b))
            }).unwrap().position
    };
    let up = tip(&north);
    let right = tip(&east);
    assert!(up[0].abs() < 0.01 && up[1] > 0.60);
    assert!(right[0] > 0.60 && right[1].abs() < 0.01);
}
