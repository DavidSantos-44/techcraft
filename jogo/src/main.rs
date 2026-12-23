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
        #[cfg(feature="qa-regular-stone-slab")]
        {
            use jogo_voxel::{regular_stone_slab as slab,block::{AIR,BlockId,BlockRegistry,REDSTONE_BLOCK},
                item::{ItemRegistry,ITEM_STONE,ITEM_STONE_SLAB,ITEM_SMOOTH_STONE,ITEM_REDSTONE_BLOCK},save::{game_from_bytes,game_to_bytes,save_version_of,SaveError}};
            let enabled=slab::enabled();let redstone=jogo_voxel::block::qa_redstone_block_enabled();
            let items=ItemRegistry::new();let reg=BlockRegistry::new();
            assert_eq!(items.get(slab::ITEM).is_some(),enabled);
            assert_eq!(reg.len(),if enabled{993}else if redstone{947}else{941});
            assert_eq!(reg.get(REDSTONE_BLOCK).drop==Some((ITEM_REDSTONE_BLOCK,1,1)),redstone);
            for raw in 975..=981{assert_eq!(reg.get(BlockId(raw)),reg.get(AIR));}
            for raw in 990..=992{assert_eq!(reg.get(BlockId(raw)).drop.is_some(),enabled);}
            let recipes=jogo_voxel::crafting::recipes();
            let ordinary=jogo_voxel::crafting::find_recipe(&recipes,&[Some(ITEM_STONE);3],3,1).unwrap();
            assert_eq!((ordinary.output,ordinary.output_count),(if enabled{slab::ITEM}else{ITEM_STONE_SLAB},6));
            assert_eq!(jogo_voxel::crafting::find_recipe(&recipes,&[Some(ITEM_SMOOTH_STONE);3],3,1).is_some_and(|r|r.output==ITEM_STONE_SLAB&&r.output_count==6),enabled);
            println!("REGULAR_SLAB_ROOT_SCOPE enabled={} redstone={} registry={} item={} lava_holes=7 recipe={}",u8::from(enabled),u8::from(redstone),reg.len(),u8::from(enabled),if enabled{"split"}else{"legacy"});
            for (name,mixed) in [("qa-lajes-probe.dvxl",false),("qa-lajes-redstone-probe.dvxl",true)]{
                let probe=binding.root().join(name);if !probe.exists(){continue;}
                let meta=std::fs::symlink_metadata(&probe).expect("real probe");assert!(meta.is_file()&&!meta.file_type().is_symlink()&&meta.len()<=256*1024*1024);
                #[cfg(windows)]{use std::os::windows::fs::MetadataExt;assert_eq!(meta.file_attributes()&0x400,0);}
                let bytes=std::fs::read(&probe).unwrap();assert_eq!(save_version_of(&bytes),Some(115));
                let accepted=enabled&&(!mixed||redstone);
                if accepted{
                    if !mixed{assert_eq!(std::fs::read(binding.root().join("mundos/qa-lajes-pedra/mundo.dvxl")).unwrap(),bytes);}
                    let got=game_from_bytes(&bytes).unwrap();
                    for (x,id) in [(8,slab::BOTTOM),(9,slab::TOP),(10,slab::DOUBLE)]{assert_eq!(got.world.get_block(jogo_voxel::math::IVec3::new(x,150,8)),id);}
                    assert_eq!(got.player.as_ref().unwrap().survival.inventory.count_item(slab::ITEM),2);
                    if mixed{assert_eq!(got.world.get_block(jogo_voxel::math::IVec3::new(13,150,8)),REDSTONE_BLOCK);assert_eq!(u32::from_le_bytes(bytes[bytes.len()-12..bytes.len()-8].try_into().unwrap()),111);}
                    // Both wrappers must yield the same native bytes.
                    assert_eq!(game_to_bytes(&got.world,got.player.as_ref(),&std::collections::HashMap::new()),bytes);
                }else if !enabled{assert!(matches!(game_from_bytes(&bytes),Err(SaveError::UnsupportedVersion(115))));}
                else{assert!(game_from_bytes(&bytes).is_err(),"V111 scope absent");}
                assert_eq!(std::fs::read(&probe).unwrap(),bytes);
                println!("REGULAR_SLAB_ROOT_DVXL mixed={} enabled={} redstone={} accepted={} same_fixture=1 unchanged=1",u8::from(mixed),u8::from(enabled),u8::from(redstone),u8::from(accepted));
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
