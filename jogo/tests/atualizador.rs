//! Atualizador automático (`updater.rs`): manifesto, versão/downgrade,
//! hash/tamanho, troca de exe simulada, URLs e servidor HTTP local
//! servindo manifesto + exe fake (com redirect, como o GitHub).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use jogo_voxel::shell::{title_buttons_with_update, ButtonId};
use jogo_voxel::updater::{
    install_downloaded, parse_manifest, sha256_hex, validate_url, verify_file, CheckState,
    Manifest, Transport, UpdateInbox, UpdatePoll, Updater, UpdaterConfig, UreqTransport,
    BACKUP_NAME, DEFAULT_MANIFEST_URL,
};

fn temp_dir(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "techcraft-updater-test-{}-{tag}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn manifest_json(version: u64, url: &str, exe: &[u8]) -> String {
    format!(
        r#"{{"version":{version},"label":"v-teste","url":"{url}","sha256":"{}","size":{},"notes":"notas \"com\" escape\ne acento ç"}}"#,
        sha256_hex(exe),
        exe.len()
    )
}

/// Transporte fake que conta chamadas e serve bytes fixos por URL.
struct FakeTransport {
    calls: AtomicUsize,
    manifest: String,
    exe: Vec<u8>,
}

impl Transport for FakeTransport {
    fn get(
        &self,
        url: &str,
        sink: &mut dyn Write,
        progress: &mut dyn FnMut(u64),
    ) -> Result<u64, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        validate_url(url)?;
        let bytes: &[u8] = if url.ends_with("techcraft-manifest.json") {
            self.manifest.as_bytes()
        } else {
            &self.exe
        };
        sink.write_all(bytes).map_err(|e| e.to_string())?;
        progress(bytes.len() as u64);
        Ok(bytes.len() as u64)
    }
}

fn updater(current: u64, manifest: String, exe: Vec<u8>) -> Updater {
    Updater::new(
        UpdaterConfig::with_url(
            "https://github.com/DavidSantos-44/techcraft/releases/latest/download/techcraft-manifest.json",
        ),
        current,
        Box::new(FakeTransport {
            calls: AtomicUsize::new(0),
            manifest,
            exe,
        }),
    )
}

#[test]
fn sha256_vetores_conhecidos() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    // 1.000.000 de 'a' (vetor FIPS, exercita muitos blocos).
    assert_eq!(
        sha256_hex(&vec![b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    // Incremental em pedaços ímpares dá o mesmo resultado.
    let mut h = jogo_voxel::updater::Sha256::new();
    for chunk in b"abc".chunks(1) {
        h.update(chunk);
    }
    assert_eq!(
        h.finalize_hex(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn manifesto_valido_e_invalidos() {
    let exe = b"exe-fake";
    let m = parse_manifest(&manifest_json(7, "https://example.com/techcraft.exe", exe)).unwrap();
    assert_eq!(m.version, 7);
    assert_eq!(m.label, "v-teste");
    assert_eq!(m.size, exe.len() as u64);
    assert!(m.notes.contains("escape\ne acento ç"));

    for bad in [
        "não é json",
        "{}",
        r#"{"version":0,"label":"x","url":"https://e.com/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1}"#,
        r#"{"version":2.5,"label":"x","url":"https://e.com/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1}"#,
        r#"{"version":2,"label":"","url":"https://e.com/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1}"#,
        r#"{"version":2,"label":"x","url":"http://e.com/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1}"#,
        r#"{"version":2,"label":"x","url":"https://e.com/a.exe","sha256":"curto","size":1}"#,
        r#"{"version":2,"label":"x","url":"https://e.com/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":0}"#,
        r#"{"version":2,"label":"x","url":"https://e.com/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#,
        r#"[1,2,3]"#,
        r#"{"version":2,"label":"x","url":"https://e.com/a.exe","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","size":1} lixo"#,
    ] {
        assert!(parse_manifest(bad).is_err(), "deveria recusar: {bad}");
    }
}

#[test]
fn url_http_externa_recusada_localhost_ok() {
    assert!(validate_url(DEFAULT_MANIFEST_URL).is_ok());
    assert!(validate_url("https://objects.githubusercontent.com/x?y=1").is_ok());
    assert!(validate_url("http://127.0.0.1:8080/m.json").is_ok());
    assert!(validate_url("http://localhost:8080/m.json").is_ok());
    assert!(validate_url("http://[::1]:8080/m.json").is_ok());
    assert!(validate_url("http://github.com/x").is_err());
    assert!(validate_url("http://127.0.0.1.evil.com/x").is_err());
    assert!(validate_url("ftp://example.com/x").is_err());
    assert!(validate_url("sem-esquema").is_err());
}

#[test]
fn config_desligada_sem_rede() {
    // Transporte que explode se for chamado.
    struct PanicTransport;
    impl Transport for PanicTransport {
        fn get(&self, _: &str, _: &mut dyn Write, _: &mut dyn FnMut(u64)) -> Result<u64, String> {
            panic!("rede não deveria ser usada com atualizador desligado");
        }
    }
    let up = Updater::new(UpdaterConfig::disabled(), 1, Box::new(PanicTransport));
    assert_eq!(up.check(), CheckState::Disabled);

    // atualizador.txt com "off" desliga; com URL, usa a URL.
    let dir = temp_dir("config");
    std::fs::write(dir.join("atualizador.txt"), "# comentário\noff\n").unwrap();
    // (env pode estar setada no ambiente de teste: só valida o arquivo
    // se a env não estiver presente)
    if std::env::var_os(jogo_voxel::updater::ENV_VAR).is_none() {
        assert_eq!(UpdaterConfig::resolve(Some(&dir)).manifest_url, None);
        std::fs::write(
            dir.join("atualizador.txt"),
            "https://example.com/m.json\n",
        )
        .unwrap();
        assert_eq!(
            UpdaterConfig::resolve(Some(&dir)).manifest_url.as_deref(),
            Some("https://example.com/m.json")
        );
        std::fs::remove_file(dir.join("atualizador.txt")).unwrap();
        assert_eq!(
            UpdaterConfig::resolve(Some(&dir)).manifest_url.as_deref(),
            Some(DEFAULT_MANIFEST_URL)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versao_maior_disponivel_igual_e_menor_nao() {
    let exe = b"novo-exe".to_vec();
    let url = "https://example.com/techcraft.exe";
    let up = updater(3, manifest_json(4, url, &exe), exe.clone());
    match up.check() {
        CheckState::Available(m) => assert_eq!(m.version, 4),
        other => panic!("esperava Available, veio {other:?}"),
    }
    for remote in [3u64, 2, 1] {
        let up = updater(3, manifest_json(remote, url, &exe), exe.clone());
        assert_eq!(up.check(), CheckState::UpToDate, "remoto {remote}");
    }
}

#[test]
fn downgrade_recusado_na_instalacao() {
    let dir = temp_dir("downgrade");
    let exe_path = dir.join("techcraft.exe");
    std::fs::write(&exe_path, b"atual").unwrap();
    let novo = b"velho".to_vec();
    let up = updater(
        5,
        manifest_json(5, "https://example.com/techcraft.exe", &novo),
        novo.clone(),
    );
    let m = parse_manifest(&manifest_json(5, "https://example.com/techcraft.exe", &novo)).unwrap();
    let err = up
        .download_and_install(&m, &exe_path, &mut |_, _| {})
        .unwrap_err();
    assert!(err.contains("downgrade"), "{err}");
    assert_eq!(std::fs::read(&exe_path).unwrap(), b"atual");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hash_errado_e_tamanho_errado_recusados() {
    let dir = temp_dir("hash");
    let exe_path = dir.join("techcraft.exe");
    std::fs::write(&exe_path, b"atual").unwrap();
    let novo = b"exe-novo-de-verdade".to_vec();

    // Hash errado (manifesto de outro conteúdo, mesmo tamanho).
    let outro = vec![b'x'; novo.len()];
    let m = parse_manifest(&manifest_json(
        9,
        "https://example.com/techcraft.exe",
        &outro,
    ))
    .unwrap();
    let up = updater(1, String::new(), novo.clone());
    let err = up
        .download_and_install(&m, &exe_path, &mut |_, _| {})
        .unwrap_err();
    assert!(err.contains("SHA-256"), "{err}");
    assert_eq!(std::fs::read(&exe_path).unwrap(), b"atual");
    assert!(!dir.join("techcraft-novo.exe.tmp").exists());

    // Tamanho errado no manifesto.
    let mut m2 = m.clone();
    m2.sha256 = sha256_hex(&novo);
    m2.size = novo.len() as u64 + 10;
    let err = up
        .download_and_install(&m2, &exe_path, &mut |_, _| {})
        .unwrap_err();
    assert!(err.contains("tamanho"), "{err}");
    assert_eq!(std::fs::read(&exe_path).unwrap(), b"atual");

    // verify_file direto também recusa os dois casos.
    let f = dir.join("baixado.bin");
    std::fs::write(&f, &novo).unwrap();
    assert!(verify_file(&f, &m).is_err());
    assert!(verify_file(&f, &m2).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn troca_simulada_preserva_resto_e_gera_backup() {
    let dir = temp_dir("troca");
    let exe_path = dir.join("techcraft.exe");
    std::fs::write(&exe_path, b"versao-antiga").unwrap();
    // Vizinhos que NÃO podem ser tocados.
    std::fs::write(dir.join("textures.zip"), b"texturas-do-david").unwrap();
    std::fs::create_dir_all(dir.join("mundos")).unwrap();
    std::fs::write(dir.join("mundos/mundo1.dat"), b"mundo").unwrap();
    std::fs::write(dir.join("atualizador.txt"), b"# config").unwrap();

    let novo = b"versao-nova-maior".to_vec();
    let up = updater(1, String::new(), novo.clone());
    let m = parse_manifest(&manifest_json(
        2,
        "https://example.com/techcraft.exe",
        &novo,
    ))
    .unwrap();
    let mut progressos = Vec::new();
    let backup = up
        .download_and_install(&m, &exe_path, &mut |done, total| {
            progressos.push((done, total))
        })
        .unwrap();
    assert_eq!(backup, dir.join(BACKUP_NAME));
    assert_eq!(std::fs::read(&exe_path).unwrap(), novo);
    assert_eq!(std::fs::read(&backup).unwrap(), b"versao-antiga");
    assert_eq!(
        std::fs::read(dir.join("textures.zip")).unwrap(),
        b"texturas-do-david"
    );
    assert_eq!(
        std::fs::read(dir.join("mundos/mundo1.dat")).unwrap(),
        b"mundo"
    );
    assert_eq!(progressos.last(), Some(&(novo.len() as u64, novo.len() as u64)));

    // Segunda atualização sobrescreve o backup com a versão anterior.
    let novo2 = b"versao-3".to_vec();
    let up2 = updater(2, String::new(), novo2.clone());
    let m2 = parse_manifest(&manifest_json(
        3,
        "https://example.com/techcraft.exe",
        &novo2,
    ))
    .unwrap();
    up2.download_and_install(&m2, &exe_path, &mut |_, _| {})
        .unwrap();
    assert_eq!(std::fs::read(&exe_path).unwrap(), novo2);
    assert_eq!(std::fs::read(&backup).unwrap(), novo);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn troca_com_falha_restaura_backup() {
    let dir = temp_dir("falha-troca");
    let exe_path = dir.join("techcraft.exe");
    std::fs::write(&exe_path, b"atual").unwrap();
    // Novo inexistente: a 2ª renomeação falha e o backup volta.
    let err = install_downloaded(&dir.join("nao-existe.tmp"), &exe_path).unwrap_err();
    assert!(err.contains("restaurar backup: ok"), "{err}");
    assert_eq!(std::fs::read(&exe_path).unwrap(), b"atual");
    assert!(!dir.join(BACKUP_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Servidor HTTP local mínimo: /techcraft-manifest.json responde 302
/// para /cdn/techcraft-manifest.json (como o GitHub), que serve o
/// manifesto; /techcraft.exe serve o exe fake.
fn serve_local(manifest: String, exe: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (status, headers, body): (&str, String, Vec<u8>) = match path.as_str() {
                "/releases/latest/download/techcraft-manifest.json" => (
                    "302 Found",
                    "Location: /cdn/techcraft-manifest.json\r\n".into(),
                    Vec::new(),
                ),
                "/cdn/techcraft-manifest.json" => {
                    ("200 OK", String::new(), manifest.clone().into_bytes())
                }
                "/releases/latest/download/techcraft.exe" => (
                    "302 Found",
                    format!("Location: http://{addr}/cdn/techcraft.exe\r\n"),
                    Vec::new(),
                ),
                "/cdn/techcraft.exe" => ("200 OK", String::new(), exe.clone()),
                _ => ("404 Not Found", String::new(), b"nao".to_vec()),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n{headers}Connection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    format!("http://{addr}")
}

#[test]
fn fluxo_completo_servidor_local_com_redirect() {
    // Manifesto precisa da URL final do exe, que depende da porta:
    // sobe um servidor provisório só para descobrir a porta? Não:
    // usa porta fixa livre sondando antes.
    let probe = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    let exe = b"MZ-exe-fake-novo".to_vec();
    let manifest = manifest_json(
        2,
        &format!("http://127.0.0.1:{port}/releases/latest/download/techcraft.exe"),
        &exe,
    );
    // Re-sobe na mesma porta (janela de corrida mínima em teste local).
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let addr = listener.local_addr().unwrap();
    let (manifest_c, exe_c) = (manifest.clone(), exe.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (status, headers, body): (&str, String, Vec<u8>) = match path.as_str() {
                "/releases/latest/download/techcraft-manifest.json" => (
                    "302 Found",
                    "Location: /cdn/techcraft-manifest.json\r\n".into(),
                    Vec::new(),
                ),
                "/cdn/techcraft-manifest.json" => {
                    ("200 OK", String::new(), manifest_c.clone().into_bytes())
                }
                "/releases/latest/download/techcraft.exe" => (
                    "302 Found",
                    format!("Location: http://{addr}/cdn/techcraft.exe\r\n"),
                    Vec::new(),
                ),
                "/cdn/techcraft.exe" => ("200 OK", String::new(), exe_c.clone()),
                _ => ("404 Not Found", String::new(), b"nao".to_vec()),
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n{headers}Connection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });

    let dir = temp_dir("local");
    let exe_path = dir.join("techcraft.exe");
    std::fs::write(&exe_path, b"MZ-antigo").unwrap();
    let up = Updater::new(
        UpdaterConfig::with_url(format!(
            "http://127.0.0.1:{port}/releases/latest/download/techcraft-manifest.json"
        )),
        1,
        Box::new(UreqTransport),
    );
    let m = match up.check() {
        CheckState::Available(m) => *m,
        other => panic!("esperava Available, veio {other:?}"),
    };
    assert_eq!(m.version, 2);
    up.download_and_install(&m, &exe_path, &mut |_, _| {})
        .unwrap();
    assert_eq!(std::fs::read(&exe_path).unwrap(), exe);
    assert_eq!(
        std::fs::read(dir.join(BACKUP_NAME)).unwrap(),
        b"MZ-antigo"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifesto_404_vira_erro_sem_panico() {
    let base = serve_local(String::new(), Vec::new());
    let up = Updater::new(
        UpdaterConfig::with_url(format!("{base}/nao-existe.json")),
        1,
        Box::new(UreqTransport),
    );
    match up.check() {
        CheckState::Error(e) => assert!(e.contains("404"), "{e}"),
        other => panic!("esperava Error, veio {other:?}"),
    }
}

#[test]
fn manifesto_tipo_errado() {
    let _ = Path::new("x"); // mantém import usado em todas as plataformas
    let m = Manifest {
        version: 2,
        label: "v".into(),
        url: "http://example.com/a.exe".into(),
        sha256: "a".repeat(64),
        size: 1,
        notes: String::new(),
    };
    let up = updater(1, String::new(), vec![1]);
    let dir = temp_dir("http-externo");
    let exe_path = dir.join("techcraft.exe");
    std::fs::write(&exe_path, b"atual").unwrap();
    // URL http externa no manifesto é recusada antes de baixar.
    assert!(up.download_and_install(&m, &exe_path, &mut |_, _| {}).is_err());
    assert_eq!(std::fs::read(&exe_path).unwrap(), b"atual");
    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn regressao_botao_atualizar_nasce_na_tela_inicial() {
    // Bug real 2026-12-12: a thread de fundo baixava o manifesto e
    // logava "versao 7 disponivel", mas o poll só rodava dentro de
    // update() (só jogando) — na tela inicial o resultado nunca era
    // coletado e o botão nunca nascia. A caixa de entrada coletada
    // todo frame (qualquer tela) resolve: manifesto disponível ->
    // botão presente, no topo e clicável.
    let (tx, rx) = std::sync::mpsc::channel();
    let mut inbox = UpdateInbox::new(rx);
    assert!(inbox.button_label().is_none(), "sem manifesto, sem botão");
    assert_eq!(inbox.poll(), UpdatePoll::None);

    tx.send(CheckState::Available(Box::new(Manifest {
        version: 8,
        label: "v-geografia".to_string(),
        url: "https://github.com/DavidSantos-44/techcraft/releases/download/v8/techcraft.exe"
            .to_string(),
        sha256: "0".repeat(64),
        size: 1,
        notes: String::new(),
    })))
    .unwrap();
    // Um único poll (o do frame na tela inicial) já faz o botão nascer.
    assert_eq!(inbox.poll(), UpdatePoll::Available);
    let (label, enabled) = inbox.button_label().expect("botão de atualizar");
    assert_eq!(label, "ATUALIZAR PARA V-GEOGRAFIA");
    assert!(enabled);

    let buttons = title_buttons_with_update(16.0 / 9.0, true, Some((&label, enabled)));
    assert_eq!(buttons[0].id, ButtonId::Update);
    assert!(buttons[0].enabled);
    assert!(buttons[0].rect.contains(buttons[0].rect.center()));
}
