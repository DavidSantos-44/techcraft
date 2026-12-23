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
    if check{
        let cwd=std::env::current_dir().expect("cwd verificado");
        if cwd.canonicalize().ok()!=binding.root().canonicalize().ok(){
            eprintln!("TECHCRAFT_LAUNCH_ROOT_REFUSED Cwd");std::process::exit(1);
        }
        println!("TECHCRAFT_LAUNCH_ROOT_OK mode={} root={}",binding.mode(),cwd.display());
        #[cfg(feature="qa-redstone-block")]
        {
            use jogo_voxel::{block::{qa_redstone_block_enabled,REDSTONE_BLOCK,BlockRegistry},item::{ItemRegistry,ITEM_REDSTONE_BLOCK},texture};
            let enabled=qa_redstone_block_enabled();
            let blocks=BlockRegistry::new();
            let items=ItemRegistry::new();
            let registered=items.get(ITEM_REDSTONE_BLOCK).is_some();
            let block=blocks.get(REDSTONE_BLOCK).drop==Some((ITEM_REDSTONE_BLOCK,1,1));
            let recipe=jogo_voxel::crafting::recipes().iter().any(|r|r.output==ITEM_REDSTONE_BLOCK);
            assert_eq!((registered,block,recipe),(enabled,enabled,enabled));
            use jogo_voxel::{world::World,save::{game_to_bytes,game_from_bytes,save_version_of,SaveError}};
            let mut v111=World::new(28312);
            let at=jogo_voxel::math::IVec3::new(7,150,7);
            if enabled{
                v111.set_block(at,REDSTONE_BLOCK);
                let bytes=game_to_bytes(&v111,None,&std::collections::HashMap::new());
                assert_eq!(save_version_of(&bytes),Some(111));
                let got=game_from_bytes(&bytes).unwrap();
                assert_eq!(got.world.get_block(at),REDSTONE_BLOCK);
                assert_eq!(game_to_bytes(&got.world,None,&std::collections::HashMap::new()),bytes);
            }else{
                let mut bytes=game_to_bytes(&v111,None,&std::collections::HashMap::new());
                bytes[4..8].copy_from_slice(&111u32.to_le_bytes());
                assert!(matches!(game_from_bytes(&bytes),Err(SaveError::UnsupportedVersion(111))));
            }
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
        #[cfg(feature="qa-snapshot-halo")]
        {
            use jogo_voxel::{meshing::{self,ChunkSnapshot},chunk::{Chunk,ChunkPos},world::World};
            let enabled=meshing::snapshot_direct_halo_enabled();
            let measured=meshing::snapshot_halo_measurement_enabled();
            println!("SNAPSHOT_HALO_SCOPE enabled={} measurement={}",u8::from(enabled),u8::from(measured));
            if measured {
                // Processo real e binding instalado: duas capturas
                // em memória, uma 8/8 e outra ausente. Não abre saves.
                let mut world=World::new(7);
                let center=ChunkPos::new(0,0);
                let chunks=(-1..=1).flat_map(|z|(-1..=1).map(move|x|{
                    let mut c=Chunk::new(center.offset(x,z));
                    c.set(0,128,0,jogo_voxel::block::STONE);
                    c.set(15,127,15,jogo_voxel::block::WATER);
                    c
                })).collect();
                world.insert_chunks_batch(chunks);
                for missing in [false,true]{
                    if missing{world.remove_chunk(center.offset(1,0));}
                    let c=world.chunk(center).unwrap();
                    let reference=ChunkSnapshot::capture_world_halo_qa(c,&world,Some(7),false);
                    let actual=ChunkSnapshot::capture_world(c,&world,Some(7));
                    assert!(actual==reference);
                }
                let report=meshing::snapshot_halo_report();
                assert!(report.contains(&format!("total=2 resident=1 direct={} missing=1 legacy={} resident_samples=1",u8::from(enabled),2-u8::from(enabled))));
                println!("{report}");
                println!("SNAPSHOT_HALO_PROCESS_DISPATCH_OK resident=1 missing=1 exact=2");
            }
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
