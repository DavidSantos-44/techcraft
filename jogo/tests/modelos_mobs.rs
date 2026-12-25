//! Proporções dos modelos de mob (feedback do David, 2026-12-12:
//! "os animais estão feios e deformados, mas com a textura").
//! Estes testes travam as medidas clássicas para a deformação não
//! voltar: ovelha sem cubo de lã engolindo a cabeça, coelho pequeno
//! de orelhas proporcionais, humanoides com torso de 8px etc.

use jogo_voxel::mob_model::{
    box_uv_rect, mob_parts, model_bounds, part_faces, procedural_sheet, EntitySheet,
    MobModelParams, PartTex, ALL_MOBS,
};
use jogo_voxel::mob_model::MobPart;
use jogo_voxel::mobs::{mob_def, MobKind, MobState};
use jogo_voxel::texture as tex;
use jogo_voxel::village::Profession;

/// Winding: a normal geométrica dos cantos (cross dos dois
/// triângulos que a GPU desenha, [0,1,2] e [0,2,3]) tem que
/// apontar para o mesmo lado de `face.normal`. O pipeline do mundo
/// é CCW com cull de costas: face com winding invertido some na
/// GPU mesmo com textura certa (feedback do David, 2026-12-12:
/// faces invisíveis nos animais; a prévia headless não fazia
/// culling e não pegou). Laterais degeneradas de membrana plana
/// (área zero de propósito) são a única exceção.
pub fn assert_winding(parts: &[MobPart], label: &str) {
    for (pi, part) in parts.iter().enumerate() {
        for (fi, face) in part_faces(part).iter().enumerate() {
            let c = face.corners;
            for tri in [[0usize, 1, 2], [0, 2, 3]] {
                let geo = (c[tri[1]] - c[tri[0]]).cross(c[tri[2]] - c[tri[0]]);
                if (matches!(part.tex, PartTex::Flat { .. }) && fi > 1) || (matches!(part.tex,PartTex::CrossPlant{..}) && fi>3) {
                    assert!(
                        geo.length() < 1e-9,
                        "{label} parte {pi} face {fi}: lateral de membrana deveria ser degenerada"
                    );
                    continue;
                }
                assert!(
                    geo.length() > 1e-9,
                    "{label} parte {pi} face {fi}: face degenerada sem ser membrana"
                );
                let align = geo.normalized().dot(face.normal.normalized());
                assert!(
                    align > 0.999,
                    "{label} parte {pi} face {fi} tri {tri:?}: winding invertido \
                     (normal geométrica {:?} vs face.normal {:?}, alinhamento {align:.3})",
                    geo.normalized(),
                    face.normal
                );
            }
        }
    }
}

fn parts(kind: MobKind) -> Vec<jogo_voxel::mob_model::MobPart> {
    mob_parts(kind, &MobModelParams::idle())
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.02
}

#[test]
fn todos_os_mobs_tem_modelo_sao_e_tiles_validos() {
    // The original 323-layer base predates the monument and later mobs.
    // Validate the actual static atlas, not the obsolete prefix length:
    // every fallback part must address a resident, nontransparent sprite.
    let atlas=tex::generate_atlas();
    let layer=(tex::TILE_SIZE*tex::TILE_SIZE*4)as usize;
    assert_eq!(atlas.len(),tex::atlas_layers()as usize*layer);
    let mut invalid_bounds=Vec::new();
    for kind in ALL_MOBS {
        let parts = parts(kind);
        assert!(!parts.is_empty(), "{kind:?} sem partes");
        assert!(parts.len() <= 40, "{kind:?} com partes demais: {}", parts.len());
        for part in &parts {
            assert!(part.width() > 0.0 && part.height() > 0.0 && part.depth() > 0.0);
            if matches!(part.tex,PartTex::Sheet{..}|PartTex::Flat{..}){
                assert!((part.tile as u32)<tex::ATLAS_LAYERS,"{kind:?} local sheet tile");
                assert!((part.front_tile as u32)<tex::ATLAS_LAYERS,"{kind:?} local sheet front");
            }else{
                for tile in [part.tile,part.front_tile]{
                    assert!((tile as u32)<tex::ATLAS_LAYERS,"{kind:?} fallback tile {tile} outside static atlas");
                    let start=tile as usize*layer;
                    assert!(atlas[start..start+layer].chunks_exact(4).any(|px|px[3]!=0),
                        "{kind:?} fallback tile {tile} has no visible pixels");
                }
            }
            for face in part_faces(part) {
                for c in face.corners {
                    assert!(c.x.is_finite() && c.y.is_finite() && c.z.is_finite());
                }
            }
        }
        let (min, max) = model_bounds(&parts);
        let def = mob_def(kind);
        // Altura visual acompanha a hitbox (orelhas/chapéu/bob podem
        // passar um pouco; nada pode ser o dobro dela).
        // O chapéu angular ORIGINAL da bruxa cruza a hitbox (modelo
        // auditado V95, quatro caixas). Verifica o corpo separadamente.
        if kind==MobKind::Witch {
            let body:Vec<_>=parts.iter().copied().filter(|part|!matches!(part.tex,PartTex::Sheet{sheet:EntitySheet::WitchHat,..})).collect();
            assert_eq!(parts.len()-body.len(),4);
            // WitchRenderer 1.21.1 applies 15/16 on all axes; UV and
            // collision height remain independent of that render scale.
            assert!((model_bounds(&body).1.y-34.0/16.0*0.9375).abs()<0.005);
            assert!((max.y-2.56).abs()<0.025,"witch hat height {}",max.y);
        }else if kind==MobKind::Camel {
            // Existing procedural camel has two small ears above the
            // body/neck bound. Preserve the prior test for all other
            // geometry and verify the precise ear overhang separately.
            let ears=parts.iter().copied().filter(|p|p.min.y>=43./16.).collect::<Vec<_>>();
            assert_eq!(ears.len(),2);
            assert!(ears.iter().all(|p|approx(p.height(),3./16.)&&approx(p.width(),2./16.)));
            let body=parts.iter().copied().filter(|p|p.min.y<43./16.).collect::<Vec<_>>();
            assert!(model_bounds(&body).1.y<=def.height+0.45);
            assert!(approx(max.y,46./16.));
        }else if kind==MobKind::Fox{
            let ears=parts.iter().copied().filter(|p|p.min.y>=14./16.).collect::<Vec<_>>();
            assert_eq!(ears.len(),2);
            assert!(ears.iter().all(|p|approx(p.width(),2.2/16.)&&approx(p.height(),4.5/16.)));
            let body=parts.iter().copied().filter(|p|p.min.y<14./16.).collect::<Vec<_>>();
            assert!(model_bounds(&body).1.y<=def.height+0.45);
            assert!(approx(max.y,18.5/16.));
        }else if max.y>def.height+0.45{
            invalid_bounds.push(format!("{kind:?} alto demais: {:.2} vs hitbox {:.2}",max.y,def.height));
        }
        if min.y< -0.45{invalid_bounds.push(format!("{kind:?} afunda demais: {:.2}",min.y));}
    }
    assert!(invalid_bounds.is_empty(),"{invalid_bounds:?}");
}

#[test]
fn ovelha_la_e_camada_e_cabeca_projeta_para_frente() {
    let parts = parts(MobKind::Sheep);
    let (min, max) = model_bounds(&parts);
    assert!(max.y <= 1.32, "altura da ovelha: {:.2}", max.y);
    assert!(max.x - min.x <= 0.75, "largura da lã: {:.2}", max.x - min.x);
    // Cabeça estreita de pele, rosto na frente, projetada além da lã.
    let head = parts
        .iter()
        .find(|p| p.front_tile == tex::TILE_SHEEP_FACE)
        .expect("cabeça da ovelha");
    assert!(approx(head.width(), 0.375), "cabeça larga demais: {:.2}", head.width());
    assert_eq!(head.tile, tex::TILE_SHEEP_SKIN, "lateral da cabeça não pode ser lã");
    let wool = parts
        .iter()
        .filter(|p| p.tile == tex::TILE_SHEEP_BODY)
        .max_by(|a, b| a.width().partial_cmp(&b.width()).unwrap())
        .expect("lã do corpo");
    assert!(
        head.min.z < wool.min.z - 0.3,
        "cabeça não projeta: cabeça {:.2}, lã {:.2}",
        head.min.z,
        wool.min.z
    );
    // Pernas finas, não pilares.
    let legs: Vec<_> = parts.iter().filter(|p| p.tile == tex::TILE_SHEEP_LEG && p.height() > 0.5).collect();
    assert_eq!(legs.len(), 4);
    assert!(legs.iter().all(|p| p.width() <= 0.26), "perna grossa demais");
}

#[test]
fn coelho_pequeno_de_orelhas_proporcionais() {
    let parts = parts(MobKind::Rabbit);
    let (min, max) = model_bounds(&parts);
    // Antes: 1,08 de altura e orelhas de 0,42. Agora o corpo fica
    // na hitbox (0,5) e as orelhas levam o total a ~0,88.
    assert!(max.y <= 0.92, "coelho alto demais: {:.2}", max.y);
    assert!(max.x - min.x <= 0.45, "coelho largo demais: {:.2}", max.x - min.x);
    let ears: Vec<_> = parts.iter().filter(|p| p.min.y >= 0.45).collect();
    assert_eq!(ears.len(), 2, "duas orelhas");
    for ear in ears {
        assert!(ear.height() <= 0.40, "orelha comprida demais: {:.2}", ear.height());
        assert!(ear.width() <= 0.12, "orelha larga demais: {:.2}", ear.width());
        assert!(ear.depth() <= 0.08, "orelha grossa demais: {:.2}", ear.depth());
    }
    let head = parts
        .iter()
        .find(|p| p.front_tile == tex::TILE_RABBIT_FACE && p.width() > 0.2)
        .expect("cabeça do coelho");
    assert!(head.min.z < -0.4, "cabeça não projeta: {:.2}", head.min.z);
}

#[test]
fn porco_nas_proporcoes_classicas() {
    let parts = parts(MobKind::Pig);
    let (_, max) = model_bounds(&parts);
    assert!(max.y <= 0.92, "porco alto demais: {:.2}", max.y);
    // Corpo 10px de largura (caixa alta deitada), cabeça 8px
    // separada e focinho saliente na frente dela.
    let body = parts
        .iter()
        .max_by(|a, b| a.width().partial_cmp(&b.width()).unwrap())
        .expect("corpo do porco");
    assert!(approx(body.width(), 0.625), "corpo largo demais: {:.2}", body.width());
    let head = parts
        .iter()
        .find(|p| p.front_tile == tex::TILE_PIG_FACE && p.width() > 0.4)
        .expect("cabeça do porco");
    assert!(approx(head.width(), 0.5));
    let snout = parts
        .iter()
        .find(|p| p.front_tile == tex::TILE_PIG_FACE && p.width() < 0.4)
        .expect("focinho do porco");
    assert!(snout.min.z < head.min.z - 0.04, "focinho não salienta");
    assert!(head.min.z < body.min.z, "cabeça fundida no corpo");
}

#[test]
fn humanoides_com_torso_de_oito_px() {
    for kind in [MobKind::Zombie, MobKind::PigZombie] {
        let parts = parts(kind);
        let (_, max) = model_bounds(&parts);
        assert!(max.y <= 2.2, "{kind:?} alto demais: {:.2}", max.y);
        // Torso é a caixa mais larga do tronco (0,5 = 8px), não 0,68.
        let torso = parts
            .iter()
            .filter(|p| p.min.y >= 0.7 && p.max.y <= 1.55)
            .max_by(|a, b| a.width().partial_cmp(&b.width()).unwrap())
            .expect("torso");
        assert!(approx(torso.width(), 0.48), "{kind:?} torso {:.2}", torso.width()); // 8px × escala 0,96
        // Cabeça 8px.
        let head = parts.iter().max_by(|a, b| a.max.y.partial_cmp(&b.max.y).unwrap()).unwrap();
        let head_max = if kind == MobKind::Zombie { 0.52 } else { 0.65 };
        assert!(head.width() <= head_max, "{kind:?} cabeça {:.2}", head.width());
    }
}

#[test]
fn alturas_dos_grandes_acompanham_a_hitbox() {
    let cases = [
        (MobKind::Golem, 2.7),
        (MobKind::Enderman, 2.9),
        (MobKind::WitherSkeleton, 2.4),
        (MobKind::Spider, 0.9),
        (MobKind::Blaze, 1.8),
    ];
    for (kind, hitbox) in cases {
        let (_, max) = model_bounds(&parts(kind));
        assert!(
            (max.y - hitbox).abs() <= 0.16,
            "{kind:?}: visual {:.2} vs hitbox {:.2}",
            max.y,
            hitbox
        );
    }
    // Aranha: envergadura contida e 8 pernas (2 segmentos cada).
    let spider = parts(MobKind::Spider);
    let (min, max) = model_bounds(&spider);
    assert!(max.x - min.x <= 2.15, "aranha larga demais: {:.2}", max.x - min.x);
    assert_eq!(spider.len(), 3 + 8, "corpo/cabeça + 8 pernas");
    // Ghast: cubo + 9 tentáculos. Blaze: cabeça + 12 hastes.
    assert_eq!(parts(MobKind::Ghast).len(), 10);
    assert_eq!(parts(MobKind::Blaze).len(), 13);
}

#[test]
fn pastar_abaixa_a_cabeca_e_perna_balanca_no_pivo() {
    for kind in [MobKind::Pig, MobKind::Sheep] {
        let idle = parts(kind);
        let mut params = MobModelParams::idle();
        params.state = MobState::Graze;
        let grazing = mob_parts(kind, &params);
        let face_y = |ps: &[jogo_voxel::mob_model::MobPart]| {
            ps.iter()
                .filter(|p| p.front_tile == tex::TILE_PIG_FACE || p.front_tile == tex::TILE_SHEEP_FACE)
                .flat_map(|p| p.corners())
                .map(|c| c.y)
                .fold(f32::INFINITY, f32::min)
        };
        assert!(
            face_y(&grazing) < face_y(&idle) - 0.15,
            "{kind:?} pastando não abaixa a cabeça"
        );
    }
    // Perna com swing gira em torno do quadril: o pé sai do lugar
    // sem a caixa mudar de tamanho.
    let mut params = MobModelParams::idle();
    params.pose.leg_l = 0.6;
    let swung = mob_parts(MobKind::Sheep, &params);
    let leg = swung
        .iter()
        .find(|p| p.tile == tex::TILE_SHEEP_LEG && p.height() > 0.5 && p.pitch != 0.0)
        .expect("perna balançando");
    // Swing positivo joga o pé para a FRENTE (-Z), igual ao braço
    // levantado do zumbi.
    let foot_z = leg.corners().iter().map(|c| c.z).fold(f32::INFINITY, f32::min);
    assert!(foot_z < leg.min.z - 0.2, "pé não foi para a frente: {foot_z:.2}");
}

#[test]
fn uv_de_caixa_segue_o_desdobramento_classico() {
    // Cabeça 8×8×8 em (0,0): frente é o retângulo (8,8,8,8),
    // topo (8,0,8,8), oeste (0,8,8,8), leste (16,8,8,8).
    assert_eq!(box_uv_rect([0.0, 0.0], [8.0, 8.0, 8.0], false, 2), (8.0, 8.0, 8.0, 8.0, false));
    assert_eq!(box_uv_rect([0.0, 0.0], [8.0, 8.0, 8.0], false, 0), (8.0, 0.0, 8.0, 8.0, false));
    assert_eq!(box_uv_rect([0.0, 0.0], [8.0, 8.0, 8.0], false, 4), (0.0, 8.0, 8.0, 8.0, false));
    assert_eq!(box_uv_rect([0.0, 0.0], [8.0, 8.0, 8.0], false, 5), (16.0, 8.0, 8.0, 8.0, false));
    // Espelhado: oeste/leste trocam e o U inverte.
    let (x, _, _, _, flip) = box_uv_rect([40.0, 16.0], [4.0, 12.0, 4.0], true, 4);
    assert_eq!(x, 48.0);
    assert!(flip);
    // Toda face de folha amostra dentro da folha e numa camada
    // de entidade do atlas.
    for kind in ALL_MOBS {
        for part in parts(kind) {
            if let PartTex::Sheet { sheet, .. } = part.tex {
                assert!(sheet.layer() as u32 >= tex::TILE_COUNT);
                assert!((sheet.layer() as u32) < tex::ATLAS_LAYERS);
            }
            for face in part_faces(&part) {
                for uv in face.uvs {
                    assert!((0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]),
                        "{kind:?} uv fora da folha: {uv:?}");
                }
            }
        }
    }
}

#[test]
fn zumbi_de_bracos_para_a_frente() {
    // Foto do David: braços abertos para os lados. Com arm_raise o
    // braço tem que apontar para -Z, na altura do ombro.
    let mut params = MobModelParams::idle();
    params.pose.arm_l = 1.45;
    params.pose.arm_r = 1.45;
    let parts = mob_parts(MobKind::Zombie, &params);
    let arms: Vec<_> = parts
        .iter()
        .filter(|p| p.tile == tex::TILE_ZOMBIE_SKIN && p.height() > 0.5)
        .collect();
    assert_eq!(arms.len(), 2);
    for arm in arms {
        let min_z = arm.corners().iter().map(|c| c.z).fold(f32::INFINITY, f32::min);
        let max_y = arm.corners().iter().map(|c| c.y).fold(f32::NEG_INFINITY, f32::max);
        assert!(min_z < -0.55, "braço não aponta para a frente: z {min_z:.2}");
        assert!(max_y < 1.65, "braço acima do ombro: y {max_y:.2}");
    }
}

#[test]
fn winding_de_todas_as_faces_aponta_para_fora() {
    // Idle, pose animada (membros/cabeça/orelhas girados), pastando
    // e dormindo: rotação e espelho de UV não podem inverter face.
    for kind in ALL_MOBS {
        assert_winding(&parts(kind), &format!("{kind:?} idle"));
        let mut posed = MobModelParams::idle();
        posed.pose.leg_l = 0.6;
        posed.pose.leg_r = -0.5;
        posed.pose.arm_l = 1.45;
        posed.pose.arm_r = 0.9;
        posed.pose.head_pitch = 0.4;
        posed.pose.head_yaw = -0.7;
        posed.pose.ear_l = 0.8;
        posed.pose.ear_r = -0.6;
        posed.swing = 0.14;
        posed.age = 0.7;
        posed.aggro = true;
        assert_winding(&mob_parts(kind, &posed), &format!("{kind:?} pose"));
        let mut graze = MobModelParams::idle();
        graze.state = MobState::Graze;
        assert_winding(&mob_parts(kind, &graze), &format!("{kind:?} pastando"));
    }
    // Aldeão em todas as profissões (camada de chapéu) e dormindo.
    for profession in Profession::ALL {
        let mut p = MobModelParams::idle();
        p.profession = Some(profession);
        assert_winding(&mob_parts(MobKind::Villager, &p), "aldeão profissão");
    }
    let mut sleep = MobModelParams::idle();
    sleep.state = MobState::Sleep;
    sleep.profession = Some(Profession::Farmer);
    assert_winding(&mob_parts(MobKind::Villager, &sleep), "aldeão dormindo");
}

#[test]
fn uv_auditados_contra_o_pacote_nao_regridem() {
    // Auditoria de alfa com o textures.zip real (2026-12-12): estes
    // offsets caíam em área 100% transparente da folha.
    let rabbit = parts(MobKind::Rabbit);
    let nose = rabbit
        .iter()
        .find(|p| p.front_tile == tex::TILE_RABBIT_FACE && p.width() < 0.2)
        .expect("nariz do coelho");
    assert!(
        matches!(nose.tex, PartTex::Sheet { uv, .. } if uv == [32.0, 9.0]),
        "nariz fora dos px rosados (32,9): {:?}",
        nose.tex
    );
    // Abdômen da aranha é caixa direta 10×8×12 em (0,12), não
    // caixa alta deitada (topo/flanco transparentes).
    let spider = parts(MobKind::Spider);
    let abdomen = &spider[0];
    assert!(
        matches!(abdomen.tex, PartTex::Sheet { uv, size, .. } if uv == [0.0, 12.0] && size == [10.0, 8.0, 12.0]),
        "abdômen da aranha regrediu: {:?}",
        abdomen.tex
    );
    // Todo retângulo UV de folha dentro da folha clássica.
    for kind in ALL_MOBS {
        for part in parts(kind) {
            if let PartTex::Sheet { sheet, uv, size, mirror } = part.tex {
                let (sw, sh) = sheet.size();
                for face in 0..6 {
                    let (x, y, w, h, _) = box_uv_rect(uv, size, mirror, face);
                    assert!(
                        x >= 0.0 && y >= 0.0 && x + w <= sw && y + h <= sh,
                        "{kind:?} face {face} fora da folha {sheet:?}: ({x},{y},{w},{h})"
                    );
                }
            }
        }
    }
}

#[test]
fn folha_procedural_pinta_os_retangulos_das_partes() {
    for sheet in EntitySheet::ALL {
        let img = procedural_sheet(sheet);
        assert_eq!(img.len(), 64 * 64 * 4);
        let opaque = img.chunks_exact(4).filter(|px| px[3] > 0).count();
        if matches!(sheet,EntitySheet::WitchBody|EntitySheet::WitchHat|EntitySheet::Slime|EntitySheet::MagmaCube|EntitySheet::Husk|EntitySheet::CaveSpider|EntitySheet::StrayBody|EntitySheet::StrayClothing){assert_eq!(opaque,0,"local-only sheet");continue;}
        assert!(opaque > 400, "{sheet:?} folha procedural quase vazia: {opaque}");
    }
}

#[test]
fn abelhas_asas_uv_e_ferrao_qa(){
    for sheet in [EntitySheet::Bee,EntitySheet::BeeNectar,EntitySheet::BeeAngry,EntitySheet::BeeAngryNectar]{
        let adult=jogo_voxel::mob_model::bee_parts(sheet,0.02,false);
        let after=jogo_voxel::mob_model::bee_parts(sheet,0.02,true);
        assert_eq!(adult.len(),after.len()+1);
        assert_eq!(adult.iter().filter(|p|matches!(p.tex,PartTex::Flat{..})).count(),2);
        assert_winding(&adult,"abelha QA");assert_winding(&after,"abelha sem ferrão QA");
        for p in &adult{for f in part_faces(p){assert_eq!(f.tile,sheet.layer());assert!(f.uvs.iter().flatten().all(|x|(0.0..=1.0).contains(x)));}}
    }
    println!("BEES_QA_MODEL_OK variants=4 wings=2 stinger=1 winding=1");
}
