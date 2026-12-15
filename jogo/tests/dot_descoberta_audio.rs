//! Exercita a descoberta em subprocesso: nunca lê nem altera o
//! APPDATA real, nem disputa variáveis de ambiente com outros testes.
use std::{env, fs, path::Path, process::Command};

use jogo_voxel::soundpack::discover_candidates;

const SCENARIO: &str = "TECHCRAFT_TESTE_DESC_AUDIO_FILHO";

#[test]
fn descoberta_do_processo() {
    let Some(scenario) = env::var_os(SCENARIO) else {
        return;
    };
    let appdata = env::var_os("APPDATA").unwrap();
    let expected = Path::new(&appdata).join(".minecraft").join("assets");
    let candidates = discover_candidates();
    match scenario.to_str().unwrap() {
        "bloqueado" => assert!(candidates.is_empty()),
        "incompleto" => assert!(!candidates.contains(&expected)),
        "padrao" => assert_eq!(candidates.contains(&expected), cfg!(windows)),
        other => panic!("cenário não reconhecido: {other}"),
    }
}

#[test]
fn appdata_sintetico_com_opt_out_e_arvore_incompleta() {
    let root = env::temp_dir().join(format!(
        "techcraft-teste-appdata-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ));
    let assets = root.join(".minecraft").join("assets");
    fs::create_dir_all(assets.join("indexes")).unwrap();
    let exe = env::current_exe().unwrap();
    let run = |scenario: &str| {
        let mut command = Command::new(&exe);
        command
            .args(["--exact", "descoberta_do_processo", "--nocapture"])
            .env(SCENARIO, scenario)
            .env("APPDATA", &root)
            .env_remove("SONS_MINECRAFT")
            .current_dir(&root);
        if scenario == "bloqueado" {
            command.env("SONS_MINECRAFT", "off");
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "cenário {scenario}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
    };
    run("incompleto");
    fs::create_dir(assets.join("objects")).unwrap();
    run("padrao");
    run("bloqueado");
    fs::remove_dir_all(root).unwrap();
}
