// Windows' default executable stack is too small for nested DVXL profiles in
// debug builds (STATUS_STACK_OVERFLOW 0xC00000FD on real V111 root check).
// Reserve the same 8 MiB as the ordinary Linux main stack. This is a virtual
// reservation, not an eager allocation, and applies only to the game bin and disposable QA examples.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Every other Cargo feature is excluded, including future QA flags.
    // This companion is not linked into any ordinary or composite profile.
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_GRAPHICS_CAPABILITY").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_GRAPHICS_CAPABILITY"|"CARGO_FEATURE_RENDER")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"Map graphics capability is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_GRAPHICS_RUNTIME").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_GRAPHICS_RUNTIME"|"CARGO_FEATURE_RENDER"|"CARGO_FEATURE_QA_ITEM_COMPONENTS_LIVE")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MGR read-only runtime is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_APP_READONLY").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_APP_READONLY"|"CARGO_FEATURE_RENDER"|"CARGO_FEATURE_QA_ITEM_COMPONENTS_LIVE")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MGA read-only App is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_APP_TRANSACTION").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_APP_TRANSACTION"|"CARGO_FEATURE_RENDER"|"CARGO_FEATURE_QA_ITEM_COMPONENTS_LIVE")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MGT single-zoom App is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_APP_CRAFT").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_APP_CRAFT"|"CARGO_FEATURE_RENDER"|"CARGO_FEATURE_QA_ITEM_COMPONENTS_LIVE")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MGC craft/use App is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_TABLE_NATIVE_ZOOM").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_TABLE_NATIVE_ZOOM"|"CARGO_FEATURE_QA_CARTOGRAPHY_TABLE_NATIVE_APP"|"CARGO_FEATURE_QA_ITEM_COMPONENTS_LIVE"|"CARGO_FEATURE_RENDER")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MCZ native zoom is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_TABLE_NATIVE_APP").is_some()&&std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_TABLE_NATIVE_ZOOM").is_none(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_TABLE_NATIVE_APP"|"CARGO_FEATURE_QA_CARTOGRAPHY_TABLE_NATIVE_DURABLE"|"CARGO_FEATURE_RENDER")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MCT transient table App is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_APP_LIVE_CRAFT").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_APP_LIVE_CRAFT"|"CARGO_FEATURE_RENDER"|"CARGO_FEATURE_QA_ITEM_COMPONENTS_LIVE"|"CARGO_FEATURE_QA_NATIVE_WORLD_CLOCK")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MLC live craft App is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_APP_LIVE").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_APP_LIVE"|"CARGO_FEATURE_RENDER"|"CARGO_FEATURE_QA_ITEM_COMPONENTS_LIVE"|"CARGO_FEATURE_QA_NATIVE_WORLD_CLOCK")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MGL live resident map App is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var_os("CARGO_FEATURE_QA_CARTOGRAPHY_APP_EXPLORATION").is_some(){
        let mut extras=std::env::vars_os().filter_map(|(k,_)|k.into_string().ok()).filter(|k|k.starts_with("CARGO_FEATURE_")&&!matches!(k.as_str(),"CARGO_FEATURE_QA_CARTOGRAPHY_APP_EXPLORATION"|"CARGO_FEATURE_RENDER"|"CARGO_FEATURE_QA_ITEM_COMPONENTS_LIVE")).collect::<Vec<_>>();
        extras.sort();assert!(extras.is_empty(),"MGE resident raster App is an exclusive no-default profile; conflicting {:?}",extras);
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return;}
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref(){
        Ok("msvc")=>{
            println!("cargo:rustc-link-arg-bin=jogo-voxel-david=/STACK:8388608");
            println!("cargo:rustc-link-arg-examples=/STACK:8388608");
        },
        Ok("gnu")=>{
            println!("cargo:rustc-link-arg-bin=jogo-voxel-david=-Wl,--stack,8388608");
            println!("cargo:rustc-link-arg-examples=-Wl,--stack,8388608");
        },
        _=>{}
    }
}
