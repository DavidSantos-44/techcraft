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
    let check=std::env::args_os().skip(1).eq([std::ffi::OsString::from(CHECK_ARG)]);
    #[cfg(feature="qa-nether-lava-save")]
    let lava_probe=std::env::args_os().skip(1).eq([std::ffi::OsString::from("--techcraft-lava-v113-probe")]);
    #[cfg(all(feature="qa-nether-lava-save",feature="render"))]
    let lava_app_probe=std::env::args_os().skip(1).eq([std::ffi::OsString::from("--techcraft-lava-v113-app-probe")]);
    #[cfg(feature="qa-nether-lava-save")]
    let lava_prepare=std::env::args_os().skip(1).eq([std::ffi::OsString::from("--techcraft-lava-v113-prepare")]);
    #[cfg(feature="qa-nether-lava-save")]
    let lava_probe_early=std::env::args_os().skip(1).eq([std::ffi::OsString::from("--techcraft-lava-v113-probe-early")]);
    // QA diagnostic deliberately tests bad initialization order. It
    // touches only the in-memory table, never paths, logs or saves.
    #[cfg(feature="qa-nether-lava-save")]
    if lava_probe_early{
        let _=jogo_voxel::block::BlockRegistry::new();
        let _=jogo_voxel::chunk::Chunk::new(jogo_voxel::chunk::ChunkPos::new(0,0));
    }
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
    #[cfg(all(feature="qa-nether-lava-save",feature="render"))]
    if lava_app_probe{
        if let Err(e)=jogo_voxel::render::qa_lava_v113_app_probe(){eprintln!("LAVA_APP_REFUSED {e}");std::process::exit(1);}
        return;
    }
    #[cfg(feature="qa-nether-lava-save")]
    if lava_probe||lava_prepare||lava_probe_early{
        let result=if lava_prepare{jogo_voxel::lava_runtime::prepare_scene()}else{jogo_voxel::lava_runtime::process_probe()};
        if let Err(e)=result{eprintln!("LAVA_RUNTIME_REFUSED {e}");std::process::exit(1);}
        return;
    }
    if check{
        let cwd=std::env::current_dir().expect("cwd verificado");
        if cwd.canonicalize().ok()!=binding.root().canonicalize().ok(){
            eprintln!("TECHCRAFT_LAUNCH_ROOT_REFUSED Cwd");std::process::exit(1);
        }
        println!("TECHCRAFT_LAUNCH_ROOT_OK mode={} root={}",binding.mode(),cwd.display());return;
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
