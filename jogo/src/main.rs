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
    // A sessão de processo QA não é um modo de janela do jogo.
    if std::env::var_os("TECHCRAFT_NASCENTES_RUNTIME_SESSION").is_some_and(|v|!v.is_empty()){
        eprintln!("SPRING_RUNTIME_SESSION_GAME_REFUSED");std::process::exit(1);
    }
    // Log desde o primeiro instante, ao lado do executavel, com panic
    // hook: se fechar sozinho de novo, o jogo.log conta o que houve.
    diag::init();
    diag::set_stage("main: preparando pasta de trabalho");

    // Mundos/configuracoes ficam ao lado do .exe, nao onde o atalho ou
    // o terminal por acaso apontarem.
    if let Some(dir) = diag::exe_dir() {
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
