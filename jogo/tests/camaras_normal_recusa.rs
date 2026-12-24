#![cfg(not(feature = "qa-camaras"))]

#[test]
fn mundo_qa_camaras_recusado_no_executavel_comum() {
    let Some(path) = std::env::var_os("TECHCRAFT_CAMARA_QA_TEST_FIXTURE") else {
        // Without a cross-binary fixture, still prove the normal reader refuses CAM1.
        let bytes = b"DVXLCAM1";
        assert!(jogo_voxel::save::game_from_bytes(bytes).is_err());
        return;
    };
    let plain = std::fs::read(std::path::Path::new(&path).with_extension("plain.dvxl")).unwrap();
    // Cross-binary byte identity is checked by reopening the ordinary save;
    // generation identity is asserted separately by the QA test.
    let w = jogo_voxel::save::world_from_bytes(&plain).unwrap();
    assert_eq!(jogo_voxel::save::world_to_bytes(&w), plain);
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(&bytes[4..8], b"CAM1");
    assert!(matches!(
        jogo_voxel::save::game_from_bytes(&bytes),
        Err(jogo_voxel::save::SaveError::UnsupportedVersion(v)) if v == u32::from_le_bytes(*b"CAM1")
    ));
    println!("CAMARA_QA_NORMAL_REFUSED_OK fixture_bytes={}", bytes.len());
}
