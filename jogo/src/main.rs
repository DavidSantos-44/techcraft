use jogo_voxel::diag;

/// Mostra o erro de um jeito que não some: grava no `jogo.log`, imprime
/// no terminal e espera Enter antes de fechar (dois cliques no .exe
/// abrem um terminal que fecharia junto com o processo). Quem roda por
/// script pode desligar a pausa com JOGO_SEM_PAUSA=1.
fn fatal(message: &str) -> ! {
    diag::error(message);
    eprintln!();
    eprintln!("==================================================");
    eprintln!("O jogo nao conseguiu abrir.");
    eprintln!("{message}");
    match diag::log_path() {
        Some(path) => eprintln!(
            "Envie este arquivo para diagnosticarmos: {}",
            path.display()
        ),
        None => eprintln!("Nao consegui gravar o jogo.log; copie o texto desta janela."),
    }
    eprintln!("==================================================");
    if std::env::var_os("JOGO_SEM_PAUSA").is_none() {
        eprintln!("Aperte Enter para fechar.");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
    }
    std::process::exit(1);
}

fn main() {
    use jogo_voxel::launch_root::{select_process,install_process_binding,CHECK_ARG};
    // Preflight estreito e somente leitura, inclusive antes de existir
    // uma raiz N. Usa o MESMO decoder das quatro rotações do worker.
    // Nunca cria mundo/cwd/log; perfil parcial ou QA não autorizado recusa.
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    #[cfg(feature="qa-cartography-table-native-zoom")]
    {
        use jogo_voxel::launch_root::cartography_table_native::zoom as mcz;
        if args.len()!=1||args[0]!=mcz::ARG{eprintln!("MCZ_REFUSED explicit mode required");std::process::exit(1);}
        let cap=match mcz::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MCZ_REFUSED {e}");std::process::exit(1);}};
        if let Err(e)=mcz::run_app(cap){eprintln!("MCZ_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-table-native-zoom"))]
    if args.iter().any(|a|a=="--techcraft-cartography-table-native-zoom")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MCZ"))||std::env::var_os("TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_ZOOM").is_some(){eprintln!("MCZ_REFUSED feature unavailable");std::process::exit(1);}
    #[cfg(feature="qa-cartography-table-native-durable")]
    {
        use jogo_voxel::launch_root::cartography_table_native as mcd;
        if args.len()!=1||args[0]!=mcd::MCD_ARG{eprintln!("MCD_REFUSED explicit mode required");std::process::exit(1);}
        let cap=match mcd::validate_durable_process(){Ok(v)=>v,Err(e)=>{eprintln!("MCD_REFUSED {e}");std::process::exit(1);}};
        if let Err(e)=mcd::run_app(cap){eprintln!("MCD_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-table-native-durable"))]
    if args.iter().any(|a|a=="--techcraft-cartography-table-native-durable")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MCD"))||std::env::var_os("TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE_DURABLE").is_some(){eprintln!("MCD_REFUSED feature unavailable");std::process::exit(1);}
    #[cfg(all(feature="qa-cartography-table-native-app",not(any(feature="qa-cartography-table-native-durable",feature="qa-cartography-table-native-zoom"))))]
    {
        use jogo_voxel::launch_root::cartography_table_native as mct;
        if args.len()!=1||args[0]!=mct::ARG{eprintln!("MCT_REFUSED explicit mode required");std::process::exit(1);}
        let cap=match mct::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MCT_REFUSED {e}");std::process::exit(1);}};
        if let Err(e)=mct::run_app(cap){eprintln!("MCT_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-table-native-app"))]
    if args.iter().any(|a|a=="--techcraft-cartography-table-native")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MCT"))||std::env::var_os("TECHCRAFT_QA_CARTOGRAPHY_TABLE_NATIVE").is_some(){eprintln!("MCT_REFUSED feature unavailable");std::process::exit(1);}
    #[cfg(feature="qa-cartography-app-live-craft")]
    {
        use jogo_voxel::launch_root::map_runtime::app_live_craft as mlc;
        if args.len()!=1||args[0]!=mlc::ARG{eprintln!("MLC_REFUSED explicit mode required");std::process::exit(1);}
        let capability=match mlc::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MLC_REFUSED {e:?}");std::process::exit(1);}};
        if let Err(e)=mlc::run_app(capability){eprintln!("MLC_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-app-live-craft"))]
    if args.iter().any(|a|a=="--techcraft-map-app-live-craft")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MLC"))||std::env::var_os("TECHCRAFT_QA_MAP_APP_LIVE_CRAFT").is_some(){eprintln!("MLC_REFUSED feature unavailable");std::process::exit(1);}
    #[cfg(feature="qa-cartography-app-live")]
    {
        use jogo_voxel::launch_root::map_runtime::app_live as mgl;
        if args.len()!=1||args[0]!=mgl::ARG{eprintln!("MGL_REFUSED explicit mode required");std::process::exit(1);}
        let capability=match mgl::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MGL_REFUSED {e:?}");std::process::exit(1);}};
        if let Err(e)=mgl::run_app(capability){eprintln!("MGL_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-app-live"))]
    if args.iter().any(|a|a=="--techcraft-map-app-live")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MGL"))||std::env::var_os("TECHCRAFT_QA_MAP_APP_LIVE").is_some(){eprintln!("MGL_REFUSED feature unavailable");std::process::exit(1);}

    #[cfg(feature="qa-cartography-app-exploration")]
    {
        use jogo_voxel::launch_root::map_runtime::app_exploration as mge;
        if args.len()!=1||args[0]!=mge::ARG{eprintln!("MGE_REFUSED explicit mode required");std::process::exit(1);}
        let capability=match mge::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MGE_REFUSED {e:?}");std::process::exit(1);}};
        if let Err(e)=mge::run_app(capability){eprintln!("MGE_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-app-exploration"))]
    if args.iter().any(|a|a=="--techcraft-map-app-exploration")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MGE"))||std::env::var_os("TECHCRAFT_QA_MAP_APP_EXPLORATION").is_some(){eprintln!("MGE_REFUSED feature unavailable");std::process::exit(1);}

    #[cfg(feature="qa-cartography-app-craft")]
    {
        use jogo_voxel::launch_root::map_runtime::app_craft as mgc;
        if args.len()!=1||args[0]!=mgc::ARG{eprintln!("MGC_REFUSED explicit mode required");std::process::exit(1);}
        let capability=match mgc::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MGC_REFUSED {e:?}");std::process::exit(1);}};
        if let Err(e)=mgc::run_app(capability){eprintln!("MGC_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-app-craft"))]
    if args.iter().any(|a|a=="--techcraft-map-app-craft")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MGC"))||std::env::var_os("TECHCRAFT_QA_MAP_APP_CRAFT").is_some(){eprintln!("MGC_REFUSED feature unavailable");std::process::exit(1);}

    #[cfg(feature="qa-cartography-app-transaction")]
    {
        use jogo_voxel::launch_root::map_runtime::app_transaction as mgt;
        if args.len()!=1||args[0]!=mgt::ARG{eprintln!("MGT_REFUSED explicit mode required");std::process::exit(1);}
        let capability=match mgt::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MGT_REFUSED {e:?}");std::process::exit(1);}};
        if let Err(e)=mgt::run_app(capability){eprintln!("MGT_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-app-transaction"))]
    if args.iter().any(|a|a=="--techcraft-map-app-transaction")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MGT"))||std::env::var_os("TECHCRAFT_QA_MAP_APP_TRANSACTION").is_some(){eprintln!("MGT_REFUSED feature unavailable");std::process::exit(1);}

    #[cfg(feature="qa-cartography-app-readonly")]
    {
        use jogo_voxel::launch_root::map_runtime::app_readonly as mga;
        if args.len()!=1||args[0]!=mga::ARG{eprintln!("MGA_REFUSED explicit mode required");std::process::exit(1);}
        let capability=match mga::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MGA_REFUSED {e:?}");std::process::exit(1);}};
        if let Err(e)=mga::run_app(capability){eprintln!("MGA_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-app-readonly"))]
    if args.iter().any(|a|a=="--techcraft-map-app-readonly")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MGA"))||std::env::var_os("TECHCRAFT_QA_MAP_APP_READONLY").is_some(){eprintln!("MGA_REFUSED feature unavailable");std::process::exit(1);}

    #[cfg(feature="qa-cartography-graphics-runtime")]
    {
        use jogo_voxel::launch_root::map_runtime as mgr;
        if args.len()!=1||args[0]!=mgr::ARG {eprintln!("MGR_REFUSED explicit mode required");std::process::exit(1);}
        let capability=match mgr::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MGR_REFUSED {e:?}");std::process::exit(1);}};
        if let Err(e)=mgr::run_window(capability){eprintln!("MGR_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-graphics-runtime"))]
    if args.iter().any(|a|a=="--techcraft-map-runtime")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MGR"))||std::env::var_os("TECHCRAFT_QA_MAP_RUNTIME").is_some(){
        eprintln!("MGR_REFUSED feature unavailable");std::process::exit(1);
    }
    #[cfg(feature="qa-cartography-graphics-capability")]
    {
        // Capability companion never enters ordinary launch, log, settings,
        // updater, or App; no command except explicit MG is accepted.
        use jogo_voxel::launch_root::map_graphics as mg;
        if args.len()!=1||args[0]!=mg::ARG {eprintln!("MAP_GRAPHICS_REFUSED explicit mode required");std::process::exit(1);}
        let capability=match mg::validate_process(){Ok(v)=>v,Err(e)=>{eprintln!("MAP_GRAPHICS_REFUSED {e:?}");std::process::exit(1);}};
        if let Err(e)=mg::run_window(capability){eprintln!("MAP_GRAPHICS_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(not(feature="qa-cartography-graphics-capability"))]
    if args.iter().any(|a|a=="--techcraft-map-graphics")||std::env::var_os("TECHCRAFT_GERAL_LAUNCH_MODE").as_deref()==Some(std::ffi::OsStr::new("MG"))||std::env::var_os("TECHCRAFT_QA_MAP_GRAPHICS").is_some(){
        eprintln!("MAP_GRAPHICS_REFUSED feature unavailable");std::process::exit(1);
    }
    if args.first().is_some_and(|a|a=="--techcraft-end-catalog-check") {
        if args.len()!=2 || !cfg!(feature="experimental-end-new-world") {
            eprintln!("END_LOCAL_CATALOG_REFUSED recurso/argumentos inválidos");std::process::exit(1);
        }
        let path=std::path::Path::new(&args[1]);
        if (cfg!(feature="qa-camaras")||cfg!(feature="qa-cidade-ancestral"))&&!jogo_voxel::launch_root::promoted_end_catalog_preflight_allowed(path){
            eprintln!("END_LOCAL_CATALOG_REFUSED identidade/escopo normal inválido");std::process::exit(1);
        }
        if !path.is_absolute()||!path.is_file(){eprintln!("END_LOCAL_CATALOG_REFUSED referência local inválida");std::process::exit(1);}
        match jogo_voxel::end_city::load_baked_catalog(path){
            Ok(catalog) if catalog.len()==jogo_voxel::vanilla_structure::END_CITY_PIECES.len()=>println!("END_LOCAL_CATALOG_OK pieces={} rotations=4",catalog.len()),
            Ok(_)=>{eprintln!("END_LOCAL_CATALOG_REFUSED catálogo incompleto");std::process::exit(1);}
            Err(e)=>{eprintln!("END_LOCAL_CATALOG_REFUSED {e}");std::process::exit(1);}
        }
        return;
    }
    #[cfg(feature="qa-stonecutter-runtime")]
    let stone_proof=std::env::args_os().skip(1).eq([std::ffi::OsString::from("--techcraft-stonecutter-process-proof")]);
    #[cfg(not(feature="qa-stonecutter-runtime"))]
    let stone_proof=false;
    let check=stone_proof||std::env::args_os().skip(1).eq([std::ffi::OsString::from(CHECK_ARG)]);
    // Validação antes de qualquer log/config/save. Um lançamento
    // geral inválido jamais cai na pasta do executável.
    let binding=match select_process(){
        Ok(binding)=>binding,
        Err(reason)=>{eprintln!("TECHCRAFT_LAUNCH_ROOT_REFUSED {reason:?}");std::process::exit(1);}
    };
    if binding.is_general()||check {
        if std::env::set_current_dir(binding.root()).is_err(){
            eprintln!("TECHCRAFT_LAUNCH_ROOT_REFUSED Cwd");std::process::exit(1);
        }
    }
    if install_process_binding(&binding).is_err(){
        eprintln!("TECHCRAFT_LAUNCH_ROOT_REFUSED Flags");std::process::exit(1);
    }
    #[cfg(all(feature="qa-end-normal-world",feature="render"))]
    if args.len()==1&&["--techcraft-end-normal-process-proof","--techcraft-end-normal-refusal-proof","--techcraft-end-normal-fallback-proof"].iter().any(|&arg|args[0]==arg){
        let refuse=args[0]=="--techcraft-end-normal-refusal-proof";let fallback=args[0]=="--techcraft-end-normal-fallback-proof";
        if let Err(e)=jogo_voxel::render::end_normal_runtime_process_proof(refuse,fallback){eprintln!("END_NORMAL_PROCESS_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(all(feature="qa-end-java-runtime",feature="render"))]
    if args.len()==1&&args[0]=="--techcraft-end-java-process-proof"{
        if let Err(reason)=jogo_voxel::render::java_end_runtime_process_proof(){eprintln!("END_JAVA_PROCESS_REFUSED {reason}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-end-java-runtime")]
    if args.len()==1&&args[0]=="--techcraft-end-java-prepare"{
        if let Err(reason)=jogo_voxel::end_city_scene::prepare_authenticated_java_end_room(){eprintln!("END_JAVA_PREPARE_REFUSED {reason}");std::process::exit(1);}
        return;
    }
    #[cfg(feature="qa-composter-runtime")]
    if let Err(reason)=jogo_voxel::composter_runtime::initialize_runtime(){eprintln!("COMPOSTER_RUNTIME_REFUSED {reason}");std::process::exit(1);}
    #[cfg(feature="qa-composter-dual-runtime")]
    if args.len()==1&&args[0]=="--techcraft-qa-composter-dual-probe"{
        if let Err(e)=jogo_voxel::render::composter_dual_runtime_process_probe(){eprintln!("COMPOSTER_DUAL_PROCESS_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(feature="qa-composter-dual-runtime")]
    if args.len()==1&&args[0]=="--techcraft-qa-composter-hopper-probe"{eprintln!("single CPS3 probe unavailable in dual P");std::process::exit(1);}
    #[cfg(all(feature="qa-composter-hopper-runtime",not(feature="qa-composter-dual-runtime")))]
    if args.len()==1&&args[0]=="--techcraft-qa-composter-hopper-probe"{
        if let Err(reason)=jogo_voxel::render::composter_hopper_runtime_process_probe(){eprintln!("COMPOSTER_CPS3_PROCESS_REFUSED {reason}");std::process::exit(1);}
        return;
    }
    #[cfg(feature="qa-composter-hopper-runtime")]
    if args.len()==1&&args[0]=="--techcraft-qa-composter-probe"{eprintln!("CPS2 probe unavailable in CPS3 executable");std::process::exit(1);}
    #[cfg(all(feature="qa-composter-runtime",not(feature="qa-composter-hopper-runtime")))]
    if args.len()==1&&args[0]=="--techcraft-qa-composter-probe"{
        if let Err(reason)=jogo_voxel::render::composter_runtime_process_probe(){eprintln!("COMPOSTER_PROCESS_REFUSED {reason}");std::process::exit(1);}
        return;
    }
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    if let Err(reason)=jogo_voxel::chiseled_bookshelf_runtime::initialize_runtime(){eprintln!("SHELF_RUNTIME_REFUSED {reason}");std::process::exit(1);}
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")]
    if args.len()==1&&args[0]=="--techcraft-qa-shelf-multi-app-probe"{
        if let Err(reason)=jogo_voxel::render::shelf_multi_app_process_probe(){eprintln!("SHELF_MULTI_APP_REFUSED {reason}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-chiseled-bookshelf-multi-lifecycle")]
    if args.len()==1&&args[0]=="--techcraft-qa-shelf-multi-lifecycle-probe"{
        if let Err(reason)=jogo_voxel::chiseled_bookshelf_runtime::multi_lifecycle_probe(){eprintln!("SHELF_MULTI_LIFECYCLE_REFUSED {reason}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-chiseled-bookshelf-runtime")]
    if args.len()==1&&args[0]=="--techcraft-qa-shelf-probe"{
        if let Err(reason)=jogo_voxel::render::shelf_runtime_process_probe(){eprintln!("SHELF_PROCESS_REFUSED {reason}");std::process::exit(1);}
        return;
    }
    #[cfg(feature="qa-stonecutter-runtime")]
    if let Err(reason)=jogo_voxel::stonecutter_station_qa::initialize_runtime(){eprintln!("STONECUTTER_RUNTIME_REFUSED {reason}");std::process::exit(1);}
    #[cfg(feature="qa-recovery-compass-runtime")]
    if let Err(reason)=jogo_voxel::recovery_qa::initialize_runtime(){eprintln!("RECOVERY_RUNTIME_REFUSED {reason}");std::process::exit(1);}
    #[cfg(feature="qa-recovery-compass-runtime")]
    if args.len()==1&&args[0]=="--techcraft-recovery-echo-process-proof"{
        if let Err(reason)=jogo_voxel::render::recovery_echo_process_proof(){eprintln!("RECOVERY_ECHO_PROCESS_REFUSED {reason}");std::process::exit(1);}
        return;
    }

    #[cfg(feature="qa-feather-runtime-room")]
    if args.len()==1 && args[0]=="--techcraft-qa-feather-probe"{
        let result=jogo_voxel::render::feather_room_process_probe();
        if let Err(e)=result{eprintln!("FEATHER_RUNTIME_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(all(feature="render",feature="qa-wolf-health-care"))]
    if args.len()==1 && args[0]=="--techcraft-qa-wolf-care-probe"{
        if let Err(e)=jogo_voxel::render::wolf_care_process_probe(){eprintln!("WOLF_CARE_PROCESS_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(feature="qa-rod-runtime-room")]
    if args.len()==1&&args[0]=="--techcraft-qa-rod-probe"{
        if let Err(e)=jogo_voxel::render::rod_room_process_probe(){eprintln!("ROD_RUNTIME_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(feature="qa-trial-vault-origin")]
    if args.len()==1&&args[0]=="--techcraft-qa-trial-visual-probe"{
        if let Err(e)=jogo_voxel::render::trial_visual_process_probe(){eprintln!("TRIAL_VISUAL_PROCESS_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-bat-native")]
    if args.len()==1&&args[0]=="--techcraft-qa-bat-native-probe"{
        if let Err(e)=jogo_voxel::render::bat_native_process_probe(){eprintln!("BAT_NATIVE_PROCESS_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general60-cohort")]
    if args.len()==1&&args[0]=="--techcraft-creeper-mixed-support-farm-proof"{
        if let Err(e)=jogo_voxel::render::creeper_mixed_support_farm_process_proof(){eprintln!("CREEPER_MIXED_SUPPORT_FARM_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-plant-app")]
    if args.len()==1&&args[0]=="--techcraft-creeper-plant-terminal-proof"{
        if let Err(e)=jogo_voxel::render::creeper_plant_process_proof(){eprintln!("CREEPER_PLANT_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-water-bank-app")]
    if args.len()==1&&args[0]=="--techcraft-creeper-water-bank-proof"{
        if let Err(e)=jogo_voxel::render::creeper_water_bank_process_proof(){eprintln!("CREEPER_WATER_BANK_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-falling-app")]
    if args.len()==1&&args[0]=="--techcraft-creeper-falling-terminal-proof"{
        if let Err(e)=jogo_voxel::render::creeper_falling_process_proof(){eprintln!("CREEPER_FALLING_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-torch-terminal-app")]
    if args.len()==1&&args[0]=="--techcraft-creeper-torch-terminal-proof"{
        if let Err(e)=jogo_voxel::render::creeper_torch_process_proof(){eprintln!("CREEPER_TORCH_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-farm-terminal")]
    if args.len()==1&&args[0]=="--techcraft-creeper-farm-terminal-proof"{
        if let Err(e)=jogo_voxel::render::creeper_farm_process_proof(){eprintln!("CREEPER_FARM_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general63-stage")]
    if args.len()==1&&args[0]=="--techcraft-general63-open-proof"{
        if let Err(e)=jogo_voxel::render::general63_open_proof(){eprintln!("GENERAL63_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general62-stage")]
    if args.len()==1&&args[0]=="--techcraft-general62-open-proof"{
        if let Err(e)=jogo_voxel::render::general62_open_proof(){eprintln!("GENERAL62_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-armadillo-natural-app")]
    if args.len()==1&&args[0]=="--techcraft-armadillo-natural-proof"{
        if let Err(e)=jogo_voxel::render::armadillo_natural_process_proof(){eprintln!("ARMADILLO_NATURAL_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-armadillo-brush-atomic")]
    if args.len()==1&&args[0]=="--techcraft-armadillo-brush-clock-proof"{
        if let Err(e)=jogo_voxel::render::armadillo_brush_clock_process_proof(){eprintln!("ARMADILLO_BRUSH_CLOCK_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-goat-repeat-app")]
    if args.len()==1&&args[0]=="--techcraft-goat-repeat-open-proof"{
        if let Err(e)=jogo_voxel::render::goat_repeat_stage_open_proof(){eprintln!("GOAT_REPEAT_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-goat-native-ram-stage")]
    if args.len()==1&&args[0]=="--techcraft-goat-ram-open-proof"{
        if let Err(e)=jogo_voxel::render::goat_ram_open_proof(){eprintln!("GOAT_RAM_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-parrot-natural-user-stage")]
    if args.len()==1&&args[0]=="--techcraft-parrot-natural-stage-proof"{
        if let Err(e)=jogo_voxel::render::parrot_natural_stage_open_proof(){eprintln!("PARROT_NATURAL_STAGE_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-parrot-natural-app")]
    if args.len()==1&&args[0]=="--techcraft-parrot-natural-proof"{
        if let Err(e)=jogo_voxel::render::parrot_natural_process_proof(){eprintln!("PARROT_NATURAL_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-ocelot-breed-app")]
    if args.len()==1&&args[0]=="--techcraft-ocelot-breed-proof"{
        if let Err(e)=jogo_voxel::render::ocelot_breed_open_proof(){eprintln!("OCELOT_BREED_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-ocelot-natural-app")]
    if args.len()==1&&args[0]=="--techcraft-ocelot-natural-proof"{
        if let Err(e)=jogo_voxel::render::ocelot_natural_open_proof(){eprintln!("OCELOT_NATURAL_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-equine-breed-app")]
    if args.len()==1&&args[0]=="--techcraft-equine-breed-proof"{
        if let Err(e)=jogo_voxel::render::equine_breed_open_proof(){eprintln!("EQUINE_BREED_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-donkey-natural-app")]
    if args.len()==1&&args[0]=="--techcraft-donkey-natural-proof"{
        if let Err(e)=jogo_voxel::render::donkey_natural_open_proof(){eprintln!("DONKEY_NATURAL_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general78-candidate")]
    if args.len()==1&&args[0]=="--techcraft-station-focus-proof"{
        if let Err(e)=jogo_voxel::render::station_focus_open_proof(){eprintln!("STATION_FOCUS_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general80-equine-combined")]
    if args.len()==1&&args[0]=="--techcraft-general80-combined-proof"{
        if let Err(e)=jogo_voxel::render::general80_combined_open_proof(){eprintln!("GENERAL80_COMBINED_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-skeleton-egg-app")]
    if args.len()==1&&args[0]=="--techcraft-equine-egg-proof"{
        if let Err(e)=jogo_voxel::render::equine_egg_open_proof(){eprintln!("EQUINE_EGG_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-spawn-egg-app")]
    if args.len()==1&&args[0]=="--techcraft-spawn-egg-proof"{
        if let Err(e)=jogo_voxel::render::spawn_egg_open_proof(){eprintln!("SPAWN_EGG_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-skeleton-trap-app")]
    if args.len()==1&&args[0]=="--techcraft-skeleton-trap-proof"{
        if let Err(e)=jogo_voxel::render::skeleton_trap_open_proof(){eprintln!("SKELETON_TRAP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-equine-ride-app")]
    if args.len()==1&&args[0]=="--techcraft-equine-ride-proof"{
        if let Err(e)=jogo_voxel::render::equine_ride_open_proof(){eprintln!("EQUINE_RIDE_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-equine-cargo-app")]
    if args.len()==1&&args[0]=="--techcraft-equine-cargo-proof"{
        if let Err(e)=jogo_voxel::render::equine_cargo_open_proof(){eprintln!("EQUINE_CARGO_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-ocelot-app")]
    if args.len()==1&&args[0]=="--techcraft-ocelot-open-proof"{
        if let Err(e)=jogo_voxel::render::ocelot_open_proof(){eprintln!("OCELOT_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-parrot-wander-app")]
    if args.len()==1&&args[0]=="--techcraft-parrot-wander-proof"{
        if let Err(e)=jogo_voxel::render::parrot_wander_open_proof(){eprintln!("PARROT_WANDER_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-parrot-native-app")]
    if args.len()==1&&args[0]=="--techcraft-parrot-open-proof"{
        if let Err(e)=jogo_voxel::render::parrot_open_proof(){eprintln!("PARROT_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-horse-ordinary-saddle-proof")]
    if args.len()==1&&args[0]=="--techcraft-horse-ordinary-saddle-proof"{
        if let Err(e)=jogo_voxel::render::horse_ordinary_saddle_process_proof(){eprintln!("HORSE_ORDINARY_SADDLE_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-horse-ordinary-shift-proof")]
    if args.len()==1&&args[0]=="--techcraft-horse-ordinary-shift-proof"{
        if let Err(e)=jogo_voxel::render::horse_ordinary_shift_process_proof(){eprintln!("HORSE_ORDINARY_SHIFT_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-goat-ordinary-horn-proof")]
    if args.len()==1&&args[0]=="--techcraft-goat-ordinary-horn-proof"{
        if let Err(e)=jogo_voxel::render::goat_ordinary_horn_process_proof(){eprintln!("GOAT_ORDINARY_HORN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-armadillo-ordinary-undead-proof")]
    if args.len()==1&&args[0]=="--techcraft-armadillo-ordinary-undead-proof"{
        if let Err(e)=jogo_voxel::render::armadillo_ordinary_undead_process_proof(){eprintln!("ARMADILLO_ORDINARY_UNDEAD_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-armadillo-ordinary-leash-proof")]
    if args.len()==1&&args[0]=="--techcraft-armadillo-ordinary-leash-proof"{
        if let Err(e)=jogo_voxel::render::armadillo_ordinary_leash_process_proof(){eprintln!("ARMADILLO_ORDINARY_LEASH_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-armadillo-ordinary-shell-melee-proof")]
    if args.len()==1&&args[0]=="--techcraft-armadillo-ordinary-shell-melee-proof"{
        if let Err(e)=jogo_voxel::render::armadillo_ordinary_shell_melee_process_proof(){eprintln!("ARMADILLO_ORDINARY_SHELL_MELEE_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-armadillo-ordinary-interaction-proof")]
    if args.len()==1&&args[0]=="--techcraft-armadillo-ordinary-interaction-proof"{
        if let Err(e)=jogo_voxel::render::armadillo_ordinary_interaction_process_proof(){eprintln!("ARMADILLO_ORDINARY_INTERACTION_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general66-stage")]
    if args.len()==1&&args[0]=="--techcraft-general66-open-proof"{
        if let Err(e)=jogo_voxel::render::general66_open_proof(){eprintln!("GENERAL66_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general65-stage")]
    if args.len()==1&&args[0]=="--techcraft-general65-open-proof"{
        if let Err(e)=jogo_voxel::render::general65_open_proof(){eprintln!("GENERAL65_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general64-stage")]
    if args.len()==1&&args[0]=="--techcraft-general64-open-proof"{
        if let Err(e)=jogo_voxel::render::general64_open_proof(){eprintln!("GENERAL64_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-armadillo-scute-app")]
    if args.len()==1&&args[0]=="--techcraft-armadillo-scute-proof"{
        if let Err(e)=jogo_voxel::render::armadillo_scute_process_proof(){eprintln!("ARMADILLO_SCUTE_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general61-stage")]
    if args.len()==1&&args[0]=="--techcraft-general61-open-proof"{
        if let Err(e)=jogo_voxel::render::general61_open_proof(){eprintln!("GENERAL61_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general60-stage")]
    if args.len()==1&&args[0]=="--techcraft-general60-open-proof"{
        if let Err(e)=jogo_voxel::render::general60_open_proof(){eprintln!("GENERAL60_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general59-stage")]
    if args.len()==1&&args[0]=="--techcraft-general59-open-proof"{
        if let Err(e)=jogo_voxel::render::general59_open_proof(){eprintln!("GENERAL59_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general58-stage")]
    if args.len()==1&&args[0]=="--techcraft-general58-open-proof"{
        if let Err(e)=jogo_voxel::render::general58_open_proof(){eprintln!("GENERAL58_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general57-stage")]
    if args.len()==1&&args[0]=="--techcraft-general57-open-proof"{
        if let Err(e)=jogo_voxel::render::general57_open_proof(){eprintln!("GENERAL57_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-general56-horse-stage")]
    if args.len()==1&&args[0]=="--techcraft-general56-open-proof"{
        if let Err(e)=jogo_voxel::render::general56_horse_open_proof(){eprintln!("GENERAL56_OPEN_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-ai-app")]
    if args.len()==1&&args[0]=="--techcraft-creeper-ai-proof"{
        if let Err(e)=jogo_voxel::render::creeper_ai_process_proof(){eprintln!("CREEPER_AI_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-player-contact-app")]
    if args.len()==1&&args[0]=="--techcraft-player-contact-proof"{
        if let Err(e)=jogo_voxel::render::player_contact_process_proof(){eprintln!("PLAYER_CONTACT_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-terminal-app")]
    if args.len()==1&&args[0]=="--techcraft-creeper-terminal-proof"{
        if let Err(e)=jogo_voxel::render::creeper_terminal_process_proof(){eprintln!("CREEPER_TERMINAL_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-tick-app")]
    if args.len()==1&&args[0]=="--techcraft-creeper-tick-proof"{
        if let Err(e)=jogo_voxel::render::creeper_tick_process_proof(){eprintln!("CREEPER_TICK_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-creeper-ignite-app")]
    if args.len()==1&&args[0]=="--techcraft-creeper-ignite-proof"{
        if let Err(e)=jogo_voxel::render::creeper_ignite_process_proof(){eprintln!("CREEPER_IGNITE_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-horse-life-native")]
    if args.len()==1&&args[0]=="--techcraft-horse-life-proof"{
        if let Err(e)=jogo_voxel::render::horse_life_process_proof(){eprintln!("HORSE_LIFE_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-slime-occupation-native")]
    if args.len()==1&&args[0]=="--techcraft-occupation-proof"{
        if let Err(e)=jogo_voxel::render::occupation_process_proof(){eprintln!("OCC1_APP_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-pearl-ordinary-runtime")]
    if args.len()==1&&args[0]=="--techcraft-pearl-ordinary-proof"{
        if let Err(e)=jogo_voxel::render::pearl_ordinary_process_proof(){eprintln!("PEARL_ORDINARY_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-endermite-ordinary")]
    if args.len()==1&&args[0]=="--techcraft-endermite-ordinary-proof"{
        if let Err(e)=jogo_voxel::render::endermite_ordinary_process_proof(){eprintln!("ENDERMITE_ORDINARY_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-endermite-native")]
    if args.len()==1&&args[0]=="--techcraft-qa-endermite-native-probe"{
        if let Err(e)=jogo_voxel::render::endermite_native_process_probe(){eprintln!("ENDERMITE_NATIVE_PROCESS_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-golem-created-repair")]
    if args.len()==1&&args[0]=="--techcraft-qa-golem-creation-probe"{
        if let Err(e)=jogo_voxel::render::golem_creation_process_probe(){eprintln!("GOLEM_CREATION_PROCESS_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-player-snowball-runtime")]
    if args.len()==1&&args[0]=="--techcraft-qa-snowball-probe"{
        if let Err(e)=jogo_voxel::render::snowball_process_probe(){eprintln!("SNOWBALL_PROCESS_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-pearl-runtime")]
    if std::env::args_os().skip(1).eq([std::ffi::OsString::from("--techcraft-qa-pearl-probe")]){
        if let Err(e)=jogo_voxel::render::pearl_process_probe(){
            eprintln!("PEARL_RUNTIME_PROCESS_REFUSED {e}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(feature="qa-recovery-native-items")]
    if args.len()==1&&args[0]=="--techcraft-native-city-echo-proof"{
        if let Err(e)=jogo_voxel::render::recovery_native_city_loot_process_proof(){eprintln!("RECOVERY_NATIVE_CITY_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-recovery-native-items")]
    if args.len()==1&&args[0]=="--techcraft-native-recovery-items-proof"{
        if let Err(e)=jogo_voxel::render::recovery_native_items_process_proof(){eprintln!("RECOVERY_NATIVE_ITEMS_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-recovery-death-native")]
    if args.len()==1&&args[0]=="--techcraft-native-death-proof"{
        if let Err(e)=jogo_voxel::render::recovery_native_death_process_proof(){eprintln!("RECOVERY_NATIVE_DEATH_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-stonecutter-native")]
    if args.len()==1&&args[0]=="--techcraft-stonecutter-native-proof"{
        if let Err(e)=jogo_voxel::render::native_stonecutter_process_proof(){eprintln!("STONECUTTER_NATIVE_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-grindstone-native")]
    if args.len()==1&&args[0]=="--techcraft-grindstone-native-proof"{
        if let Err(e)=jogo_voxel::render::grindstone_native_process_probe(){eprintln!("GRINDSTONE_NATIVE_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-grindstone-runtime")]
    if args.len()==1&&args[0]=="--techcraft-qa-grindstone-probe"{
        if let Err(e)=jogo_voxel::render::grindstone_process_probe(){eprintln!("GRINDSTONE_RUNTIME_REFUSED {e}");std::process::exit(1);}return;
    }
    #[cfg(feature="qa-recovery-compass-runtime")]
    if args.len()==1&&args[0]=="--techcraft-recovery-process-proof"{
        if let Err(e)=jogo_voxel::render::recovery_process_proof(){eprintln!("RECOVERY_PROCESS_REFUSED {e}");std::process::exit(1);}return;
    }
    if check{
        #[cfg(feature="qa-recovery-compass-runtime")]
        {
            let active=jogo_voxel::recovery_qa::runtime_active();
            let reg=jogo_voxel::item::ItemRegistry::new();
            assert_eq!(reg.get(jogo_voxel::recovery_qa::COMPASS).is_some(),active);
            assert_eq!(reg.get(jogo_voxel::recovery_qa::ECHO).is_some(),active);
            println!("RECOVERY_RUNTIME_ROOT_OK active={} item={} echo={} base={} layers={}",u8::from(active),u8::from(active),u8::from(active),jogo_voxel::texture::ATLAS_LAYERS,jogo_voxel::texture::atlas_layers());
        }
        #[cfg(feature="qa-composter-runtime")]
        if jogo_voxel::composter_runtime::active(){
            if let Err(e)=jogo_voxel::composter_runtime::check_runtime(){eprintln!("COMPOSTER_RUNTIME_REFUSED {e}");std::process::exit(1);}
            println!("TECHCRAFT_LAUNCH_ROOT_OK mode={} root={}",binding.mode(),binding.root().display());
            return;
        }
        #[cfg(feature="qa-chiseled-bookshelf-runtime")]
        if jogo_voxel::chiseled_bookshelf_runtime::active(){
            let cwd=std::env::current_dir().expect("cwd verificado");
            if cwd.canonicalize().ok()!=binding.root().canonicalize().ok(){eprintln!("TECHCRAFT_LAUNCH_ROOT_REFUSED Cwd");std::process::exit(1);}
            println!("TECHCRAFT_LAUNCH_ROOT_OK mode={} root={}",binding.mode(),cwd.display());
            if let Err(e)=jogo_voxel::chiseled_bookshelf_runtime::check_runtime(){eprintln!("SHELF_RUNTIME_REFUSED {e}");std::process::exit(1);}
            return;
        }
        let cwd=std::env::current_dir().expect("cwd verificado");
        if cwd.canonicalize().ok()!=binding.root().canonicalize().ok(){
            eprintln!("TECHCRAFT_LAUNCH_ROOT_REFUSED Cwd");std::process::exit(1);
        }
        println!("TECHCRAFT_LAUNCH_ROOT_OK mode={} root={}",binding.mode(),cwd.display());
        #[cfg(feature="qa-light-hybrid-runtime")]
        println!("LIGHT_HYBRID_SCOPE_OK enabled={} mesh_bitset={} connectivity_map={}",u8::from(jogo_voxel::light::hybrid_runtime_enabled()),u8::from(binding.mesh_bitset()),u8::from(binding.connectivity_map()));
        #[cfg(feature="qa-mesh-ordered-bitset")]
        println!("MESH_BITSET_SCOPE_OK enabled={}",u8::from(binding.mesh_bitset()));
        #[cfg(feature="qa-connectivity-map-retention")]
        println!("CONNECTIVITY_MAP_SCOPE_OK enabled={}",u8::from(binding.connectivity_map()));
        #[cfg(feature="qa-g38-perf-companion")]
        println!("G38_PERF_COMPANION_SCOPE_OK mode={}",binding.mode());
        #[cfg(feature="qa-golem-repair")]
        {
            let signed=jogo_voxel::launch_root::authenticated_general_root("T").is_some();
            assert_eq!(signed,binding.mode()=="T");
            println!("GOLEM_PROCESS_SCOPE_OK mode={} signed_t={}",binding.mode(),usize::from(signed));
        }
        #[cfg(feature="qa-stonecutter-runtime")]
        {
            use jogo_voxel::stonecutter_station_qa as qa;
            let active=qa::runtime_active();
            if active{assert!(jogo_voxel::launch_root::authenticated_general_root("T").is_none(),"dedicated C root must not inherit main T capability");}
            let item=jogo_voxel::item::ItemRegistry::new().get(qa::ITEM).is_some();
            let block=jogo_voxel::block::BlockRegistry::new().get(jogo_voxel::block::BlockId(3700)).drop==Some((qa::ITEM,1,1));
            let recipe=qa::craft_recipe().is_some();assert_eq!((item,block,recipe),(active,active,active));
            println!("STONECUTTER_RUNTIME_ROOT_OK active={} item={} block={} recipe={} layers={} base={} caps={}",u8::from(active),u8::from(item),u8::from(block),u8::from(recipe),jogo_voxel::texture::atlas_layers(),jogo_voxel::texture::ATLAS_LAYERS,jogo_voxel::texture::SPECIES_LOG_END_LAYERS);
            if stone_proof{
                #[cfg(feature="render")]
                if let Err(e)=jogo_voxel::render::stonecutter_process_proof(){eprintln!("STONECUTTER_PROCESS_REFUSED {e}");std::process::exit(1);}
                #[cfg(not(feature="render"))]
                {eprintln!("STONECUTTER_PROCESS_REFUSED render disabled");std::process::exit(1);}
            }
        }
        #[cfg(feature="qa-player-snowball-runtime")]
        {let active=jogo_voxel::launch_root::authenticated_snowball_root().is_some();if active{assert!(jogo_voxel::launch_root::authenticated_general_root("T").is_some());}println!("SNOWBALL_RUNTIME_ROOT_OK active={}",u8::from(active));}
        #[cfg(feature="qa-trial-vault-origin")]
        println!("TRIAL_VISUAL_RUNTIME_ROOT_OK active={}",u8::from(jogo_voxel::launch_root::authenticated_trial_visual_root().is_some()));
        #[cfg(feature="qa-golem-created-repair")]
        println!("GOLEM_CREATION_RUNTIME_ROOT_OK active={}",u8::from(jogo_voxel::launch_root::authenticated_golem_creation_root().is_some()));
        #[cfg(feature="qa-grindstone-runtime")]
        println!("GRINDSTONE_RUNTIME_ROOT_OK active={}",u8::from(binding.grindstone_room()));
        let (cam,cts,books,recipe)=jogo_voxel::launch_root::astra_profile_probe();
        println!("ASTRA_PROFILE_PROBE cam={cam} cts={cts} books={books} recipe={recipe}");
        #[cfg(feature="qa-redstone-block")]
        {
            use jogo_voxel::{block::{qa_redstone_block_enabled,REDSTONE_BLOCK,BlockRegistry},item::{ItemRegistry,ITEM_REDSTONE_BLOCK},texture};
            let enabled=qa_redstone_block_enabled();
            let blocks=BlockRegistry::new();
            let items=ItemRegistry::new();
            let registered=items.get(ITEM_REDSTONE_BLOCK).is_some();
            let block=blocks.get(REDSTONE_BLOCK).drop==Some((ITEM_REDSTONE_BLOCK,1,1));
            let recipe=jogo_voxel::crafting::recipes().iter().any(|r|r.output==ITEM_REDSTONE_BLOCK);
            assert_eq!((registered,block,recipe),(enabled,enabled,enabled),"REDSTONE_CHECK registry/block/recipe");
            use jogo_voxel::{world::World,save::{game_to_bytes,game_from_bytes,save_version_of,SaveError}};
            let mut v111=World::new(28312);
            let at=jogo_voxel::math::IVec3::new(7,150,7);
            if enabled{
                v111.set_block(at,REDSTONE_BLOCK);
                let bytes=game_to_bytes(&v111,None,&std::collections::HashMap::new());
                assert_eq!(save_version_of(&bytes),Some(111),"REDSTONE_CHECK mini V111 write");
                let got=game_from_bytes(&bytes).expect("REDSTONE_CHECK mini V111 read");
                assert_eq!(got.world.get_block(at),REDSTONE_BLOCK,"REDSTONE_CHECK mini loaded block");
                let rewritten=game_to_bytes(&got.world,None,&std::collections::HashMap::new());
                assert!(rewritten==bytes,"REDSTONE_CHECK mini exact roundtrip original_len={} rewritten_len={} original_sha={} rewritten_sha={}",bytes.len(),rewritten.len(),jogo_voxel::updater::sha256_hex(&bytes),jogo_voxel::updater::sha256_hex(&rewritten));
                // V125 outer -> authenticated V111 -> legacy body. This is
                // the actual reader path, including rejection of malformed
                // self/forward/unknown nesting with a recomputed checksum.
                let bell=at+jogo_voxel::math::IVec3::new(1,0,0);
                v111.set_block(bell,jogo_voxel::cerco::BLOCO_SINO);
                let outer=game_to_bytes(&v111,None,&std::collections::HashMap::new());
                assert_eq!(save_version_of(&outer),Some(125),"REDSTONE_CHECK V125 outer");
                let n=outer.len();
                assert_eq!(u32::from_le_bytes(outer[n-12..n-8].try_into().unwrap()),111);
                let loaded=game_from_bytes(&outer).expect("REDSTONE_CHECK V125 nested V111 read");
                assert_eq!(loaded.world.get_block(at),REDSTONE_BLOCK);
                assert_eq!(loaded.world.get_block(bell),jogo_voxel::cerco::BLOCO_SINO);
                assert_eq!(game_to_bytes(&loaded.world,None,&std::collections::HashMap::new()),outer);
                for inner in [125u32,126,124,u32::MAX]{
                    let mut malformed=outer.clone();
                    malformed[n-12..n-8].copy_from_slice(&inner.to_le_bytes());
                    let crc=jogo_voxel::texpack::crc32(&malformed[..n-4]);
                    malformed[n-4..].copy_from_slice(&crc.to_le_bytes());
                    assert!(game_from_bytes(&malformed).is_err(),"REDSTONE_CHECK malformed inner {inner}");
                }
                let mut broken=outer.clone();broken[n-1]^=1;
                assert!(game_from_bytes(&broken).is_err());
                let mut reversed=bytes.clone();let prior_n=reversed.len();
                reversed[prior_n-12..prior_n-8].copy_from_slice(&125u32.to_le_bytes());
                let crc=jogo_voxel::texpack::crc32(&reversed[..prior_n-4]);
                reversed[prior_n-4..].copy_from_slice(&crc.to_le_bytes());
                assert!(game_from_bytes(&reversed).is_err(),"REDSTONE_CHECK reversed V111->V125");
                println!("REDSTONE_OUTER_V125_OK inner=111 legacy=1 exact=1 malformed=5 bad_crc=1");
            }else{
                let mut bytes=game_to_bytes(&v111,None,&std::collections::HashMap::new());
                bytes[4..8].copy_from_slice(&111u32.to_le_bytes());
                assert!(matches!(game_from_bytes(&bytes),Err(SaveError::UnsupportedVersion(111))));
            }
            // Check-only: verify immutable layer positions and procedural reserve.
            // No local resource read, no GPU allocation, no gameplay cost.
            let atlas=texture::generate_atlas();
            let stride=(texture::TILE_SIZE*texture::TILE_SIZE*4) as usize;
            let reserved=texture::TILE_REDSTONE_BLOCK as usize;
            let offset=texture::ATLAS_PROFILE_OFFSET;
            #[cfg(feature="qa-stonecutter-runtime")]
            let stc_layers=if jogo_voxel::stonecutter_station_qa::runtime_active(){4}else{0};
            #[cfg(not(feature="qa-stonecutter-runtime"))]
            let stc_layers=0;
            // G37: fixed trailing reservations, independent of the Golem adapter.
            // Masmorra occupies +4..+7; Tridente occupies +8.
            let reserved_extra=if cfg!(feature="qa-tridente"){9}else if cfg!(feature="qa-masmorra"){8}else{0};
            assert_eq!((texture::atlas_layers(),reserved,texture::TILE_COBWEB),((1300+offset) as u32+texture::SPECIES_LOG_END_LAYERS as u32+texture::END_CHORUS_EXTRA+texture::COMMON_COMPOSTER_EXTRA+texture::LILY_PAD_EXTRA+texture::VINE_EXTRA+stc_layers.max(reserved_extra),(836+offset) as usize,(837+offset) as u16));
            assert_eq!(atlas.len(),texture::atlas_layers() as usize*stride);
            let (prefix,rest)=atlas.split_at(reserved*stride);
            let (tile,suffix)=rest.split_at(stride);
            assert!(if enabled{tile.chunks_exact(4).all(|p|p==[171,22,26,255])}else{tile.iter().all(|&v|v==0)});
            println!("REDSTONE_ATLAS_SCOPE enabled={} layers={} reserved={} cobweb={} transparent={} prefix={} suffix={}",u8::from(enabled),texture::atlas_layers(),reserved,texture::TILE_COBWEB,u8::from(!enabled),jogo_voxel::updater::sha256_hex(prefix),jogo_voxel::updater::sha256_hex(suffix));
            println!("REDSTONE_ROOT_SCOPE enabled={} layers={} item={} block={} recipe={} save={}",u8::from(enabled),texture::atlas_layers(),u8::from(registered),u8::from(block),u8::from(recipe),if enabled{"v111"}else{"refused"});
            // Optional check-only control copied by the CI harness, not
            // an authorization source and never loaded during gameplay.
            let probe=binding.root().join("qa-redstone-probe.dvxl");
            if probe.exists(){
                let meta=std::fs::symlink_metadata(&probe).expect("real probe");
                assert!(meta.is_file()&&!meta.file_type().is_symlink()&&meta.len()<=256*1024*1024);
                #[cfg(windows)]
                {use std::os::windows::fs::MetadataExt;assert_eq!(meta.file_attributes()&0x400,0);}
                let bytes=std::fs::read(&probe).expect("read-only probe");
                assert_eq!(save_version_of(&bytes),Some(111));
                if enabled{
                    let scene=binding.root().join("mundos/qa-bloco-redstone/mundo.dvxl");
                    assert_eq!(std::fs::read(scene).unwrap(),bytes,"same prepared DVXL");
                    let game=game_from_bytes(&bytes).unwrap();
                    assert_eq!(game.world.get_block(jogo_voxel::math::IVec3::new(8,150,8)),REDSTONE_BLOCK);
                    assert_eq!(game.player.as_ref().unwrap().survival.inventory.count_item(jogo_voxel::item::ITEM_REDSTONE),9);
                }else{
                    assert!(matches!(game_from_bytes(&bytes),Err(SaveError::UnsupportedVersion(111))));
                }
                println!("REDSTONE_ROOT_DVXL enabled={} same_fixture=1 version=111 {}",u8::from(enabled),if enabled{"opened"}else{"refused"});
            }
        }
        #[cfg(feature="qa-light-boundary-closure")]
        {
            let (closure,sky)=jogo_voxel::launch_root::light_qa_modes();
            println!("LIGHT_QA_PROCESS_OK closure={} direct_sky={}",u8::from(closure),u8::from(sky));
        }
        return;
    }
    diag::init_for_launch(binding.is_general().then(||binding.root()));
    diag::set_stage("main: preparando pasta de trabalho");
    if binding.is_general(){
        diag::info(&format!("raiz geral autenticada: {}",binding.root().display()));
    }else if let Some(dir) = diag::exe_dir() {
        // Caminho legado: conserva o fallback de cwd somente no modo comum.
        match std::env::set_current_dir(&dir) {
            Ok(()) => diag::info(&format!("pasta de trabalho: {}", dir.display())),
            Err(e) => diag::warn(&format!(
                "nao consegui mudar para a pasta do executavel ({}): {e}; seguindo na pasta atual",
                dir.display()
            )),
        }
    }

    let result = std::panic::catch_unwind(|| -> Result<(), String> {
        #[cfg(feature = "render")]
        {
            jogo_voxel::render::run()
        }

        #[cfg(not(feature = "render"))]
        {
            // Sem a feature de janela, roda um teste rápido do núcleo no terminal.
            use jogo_voxel::chunk::ChunkPos;
            use jogo_voxel::meshing::mesh_chunk;
            use jogo_voxel::world::World;

            diag::set_stage("main: teste rapido do nucleo (sem janela)");
            let mut world = World::new(20261212);
            world.generate_area(ChunkPos::new(0, 0), 2);
            let mut quads = 0usize;
            for chunk in world.chunks() {
                quads += mesh_chunk(chunk, &world.registry, |p| world.get_block(p), |p| {
                    world.get_light(p)
                })
                .quad_count();
            }
            diag::info(&format!(
                "Nucleo OK: {} chunks gerados, {} quads apos meshing greedy.",
                world.chunk_count(),
                quads
            ));
            println!("Para abrir a janela do jogo: cargo run --release --features render");
            Ok(())
        }
    });

    match result {
        Ok(Ok(())) => {
            diag::info("encerramento normal");
        }
        Ok(Err(message)) => fatal(&message),
        Err(payload) => {
            let message = if let Some(s) = payload.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else {
                "panic sem mensagem de texto (detalhes no jogo.log)".to_string()
            };
            fatal(&format!(
                "erro interno na etapa '{}': {message}",
                diag::stage()
            ));
        }
    }
}
