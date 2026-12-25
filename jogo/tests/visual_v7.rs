//! Build v-visual (v7, 2026-12-12): polimento de mobs (aldeão
//! "completamente estranho", golem lavado de mãos flutuando),
//! cama/baú/crânio/cristal como entidade, ícones em paridade
//! vanilla (bloco isométrico, tech redesenhado) e nomes no hover.

use jogo_voxel::block::{bed_block, BlockRegistry, CHEST, END_CRYSTAL, WITHER_SKULL};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::hud::{classify_icon, IconHints, IconKind};
use jogo_voxel::meshing::mesh_chunk;
use jogo_voxel::mob_model::{
    bed_parts, chest_parts, crystal_parts, mob_parts, model_bounds, part_faces,
    procedural_sheet, skull_parts, EntitySheet, MobModelParams, PartTex,
};
use jogo_voxel::mobs::{mob_def, MobKind};
use jogo_voxel::village::Profession;

fn parts(kind: MobKind) -> Vec<jogo_voxel::mob_model::MobPart> {
    mob_parts(kind, &MobModelParams::idle())
}

#[test]
fn aldeao_e_golem_nas_proporcoes_vanilla() {
    // Aldeão fazendeiro (com chapéu de palha): ~1,95, não 2,16.
    let mut p = MobModelParams::idle();
    p.profession = Some(Profession::Farmer);
    let (_, max) = model_bounds(&mob_parts(MobKind::Villager, &p));
    assert!(max.y <= 2.02, "aldeão alto demais: {:.2}", max.y);
    assert!(max.y >= 1.85, "aldeão baixo demais: {:.2}", max.y);
    // Ferreiro sem camada de chapéu (folha transparente na cabeça):
    // menos partes que o fazendeiro.
    let mut smith = MobModelParams::idle();
    smith.profession = Some(Profession::Smith);
    assert!(
        mob_parts(MobKind::Villager, &smith).len()
            < mob_parts(MobKind::Villager, &p).len(),
        "ferreiro com caixa de chapéu invisível deformando"
    );
    // Golem: altura perto da hitbox e braços encostados no torso
    // (sem vão: borda interna do braço <= meia-largura do torso).
    let golem = parts(MobKind::Golem);
    let (min, max) = model_bounds(&golem);
    assert!((max.y - 2.7).abs() <= 0.15, "golem altura {:.2}", max.y);
    assert!(min.y >= -0.02, "golem afunda: {:.2}", min.y);
    let torso_half = golem
        .iter()
        .map(|part| part.width() / 2.0)
        .fold(0.0f32, f32::max);
    for arm in golem.iter().filter(|part| part.height() > 1.5) {
        let inner = arm.min.x.abs().min(arm.max.x.abs());
        assert!(
            inner <= torso_half + 0.01,
            "braço do golem destacado: vão de {:.3}",
            inner - torso_half
        );
    }
}

#[test]
fn todos_os_mobs_dentro_da_hitbox_apos_polimento() {
    for kind in jogo_voxel::mob_model::ALL_MOBS {
        let mut params = MobModelParams::idle();
        params.age = 0.4;
        if kind == MobKind::Villager {
            params.profession = Some(Profession::Farmer);
        }
        let model=mob_parts(kind, &params);
        let (min,max)=model_bounds(&model);
        let def = mob_def(kind);
        if kind==MobKind::Witch {
            // Java 1.21.1: WitchModel has ten body boxes and four hat
            // boxes; WitchRenderer scales the geometry by 15/16. The
            // tall hat is cosmetic and must not enlarge the collision box.
            let (hat,body):(Vec<_>,Vec<_>)=model.iter().copied().partition(|p|
                matches!(p.tex,PartTex::Sheet{sheet:EntitySheet::WitchHat,..}));
            assert_eq!((hat.len(),body.len()),(4,10));
            let (body_min,body_max)=model_bounds(&body);
            let (_,hat_max)=model_bounds(&hat);
            assert!((def.height-1.95).abs()<1e-6);
            assert!((body_max.y-34.0/16.0*0.9375).abs()<0.005);
            assert!(body_min.y.abs()<0.02 && body_max.y<=def.height+0.45);
            assert!((hat_max.y-2.56).abs()<0.025,"witch hat height {}",hat_max.y);
            assert_eq!(max.y,hat_max.y);
        }else if matches!(kind,MobKind::Camel|MobKind::Fox){
            let (ear_base,ear_height,ear_width,overall)=if kind==MobKind::Camel{(43./16.,3./16.,2./16.,46./16.)}
                else{(14./16.,4.5/16.,2.2/16.,18.5/16.)};
            let (ears,body):(Vec<_>,Vec<_>)=model.iter().copied().partition(|p|p.min.y>=ear_base);
            assert_eq!(ears.len(),2);
            assert!(ears.iter().all(|p|(p.height()-ear_height).abs()<0.02&&(p.width()-ear_width).abs()<0.02));
            assert!(model_bounds(&body).1.y<=def.height+0.45);
            assert!((max.y-overall).abs()<0.02);
        }else{
            assert!(
                max.y <= def.height + 0.45, // orelhas do coelho/chapéu passam da hitbox
                "{kind:?} alto demais: {:.2} vs hitbox {:.2}",
                max.y,
                def.height
            );
        }
        assert!(min.y >= -0.30, "{kind:?} afunda: {:.2}", min.y);
        // Largura contida (aranha/ghast eram os piores).
        assert!(
            max.x - min.x <= def.half_width * 2.0 + 1.1,
            "{kind:?} largo demais: {:.2}",
            max.x - min.x
        );
    }
}

#[test]
fn cama_bau_cranio_cristal_sao_modelo_de_entidade() {
    for (label, parts) in [
        ("cama cabeceira", bed_parts(true)),
        ("cama pés", bed_parts(false)),
        ("baú", chest_parts()),
        ("crânio", skull_parts()),
        ("cristal", crystal_parts()),
    ] {
        assert!(!parts.is_empty(), "{label} sem partes");
        let (min, max) = model_bounds(&parts);
        assert!(min.y >= -0.01, "{label} afunda: {:.2}", min.y);
        assert!(max.y <= 1.01, "{label} passa do bloco: {:.2}", max.y);
        assert!(min.x >= -0.51 && max.x <= 0.51, "{label} fora do bloco em x");
        assert!(min.z >= -0.56 && max.z <= 0.51, "{label} fora do bloco em z");
        for part in &parts {
            assert!(
                matches!(part.tex, PartTex::Sheet { .. }),
                "{label} parte sem folha de entidade"
            );
            // Winding para fora (culling da GPU não apaga face).
            for face in part_faces(part) {
                let c = face.corners;
                let geo = (c[1] - c[0]).cross(c[2] - c[0]);
                assert!(
                    geo.normalized().dot(face.normal.normalized()) > 0.999,
                    "{label} face com winding invertido"
                );
            }
        }
    }
    // Folhas procedurais novas pintadas (sem pacote também lê bem).
    for sheet in [EntitySheet::Bed, EntitySheet::Chest, EntitySheet::EndCrystal] {
        let img = procedural_sheet(sheet);
        let opaque = img.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert!(opaque > 300, "{sheet:?} procedural vazia: {opaque}");
    }
    // Travesseiro branco na folha procedural da cama.
    let bed = procedural_sheet(EntitySheet::Bed);
    assert!(
        bed.chunks_exact(4)
            .any(|px| px[0] > 220 && px[1] > 220 && px[2] > 210),
        "sem travesseiro procedural"
    );
}

#[test]
fn meshing_desenha_cama_e_bau_com_folha_de_entidade() {
    let registry = BlockRegistry::new();
    let blocks = [
        (2, 4, 2, bed_block(false, 1)),
        (2, 4, 3, bed_block(true, 1)),
        (5, 4, 5, CHEST),
        (8, 4, 8, WITHER_SKULL),
        (11, 4, 11, END_CRYSTAL),
    ];
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    for (x, y, z, id) in blocks {
        chunk.set(x, y, z, id);
    }
    let mesh = mesh_chunk(
        &chunk,
        &registry,
        |_| jogo_voxel::block::AIR,
        |_| (15, 0),
    );
    let layers: Vec<u32> = mesh.vertices.iter().map(|v| v.tile).collect();
    for sheet in [
        EntitySheet::Bed,
        EntitySheet::Chest,
        EntitySheet::WitherSkeleton,
        EntitySheet::EndCrystal,
    ] {
        assert!(
            layers.contains(&(sheet.layer() as u32)),
            "meshing sem camada da folha {sheet:?}"
        );
    }
}

#[test]
fn icones_tech_cinetica_digital_tem_desenho_proprio() {
    let classify = |name: &'static str| {
        classify_icon(IconHints {
            name,
            places_block: true,
            tool: None,
            armor: None,
            is_food: false,
            tile: 0,
        })
    };
    assert_eq!(classify("placa de cobre"), IconKind::Plate);
    assert_eq!(classify("fio de cobre"), IconKind::Wire);
    assert_eq!(classify("gerador a carvao"), IconKind::Machine);
    assert_eq!(classify("bateria (media voltagem)"), IconKind::Machine);
    assert_eq!(classify("conduite elite"), IconKind::Conduit);
    assert_eq!(classify("cabo de alta voltagem"), IconKind::Conduit);
    assert_eq!(classify("terminal de armazenamento"), IconKind::Storage);
    assert_eq!(classify("cpu de crafting"), IconKind::Storage);
    assert_eq!(classify("engrenagem grande"), IconKind::Gear);
    assert_eq!(classify("eixo"), IconKind::Shaft);
    assert_eq!(classify("correia transportadora"), IconKind::Belt);
    assert_eq!(classify("roda dagua"), IconKind::Wheel);
    assert_eq!(classify("manivela"), IconKind::Crank);
    assert_eq!(classify("celula de armazenamento 4k"), IconKind::Cell);
    assert_eq!(classify("circuito basico"), IconKind::Cell);
}

#[test]
fn nomes_proprios_com_acento_e_maiuscula() {
    use jogo_voxel::vanilla_data::{display_name_or, own_display_name};
    assert_eq!(own_display_name("placa de cobre"), Some("Placa de cobre"));
    assert_eq!(own_display_name("conduite basico"), Some("Conduíte básico"));
    assert_eq!(own_display_name("roda dagua"), Some("Roda d'água"));
    assert_eq!(own_display_name("celula de armazenamento 16k"), Some("Célula de armazenamento 16K"));
    assert_eq!(own_display_name("bau"), Some("Baú"));
    // display_name_or nunca devolve o interno quando há tabelado
    // (o oficial do lang, se carregado, também é aceitável).
    let shown = display_name_or("placa de cobre");
    assert!(shown != "placa de cobre", "hover minúsculo: {shown}");
}
