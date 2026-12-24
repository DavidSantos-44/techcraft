//! Diagnóstico de inicialização: log em arquivo (`jogo.log`) ao lado do
//! executável, desde o primeiro instante do processo.
//!
//! Motivo: em 2026-12-12 o jogo fechou sozinho no Windows do David
//! (terminal + janela branca por ~2 s) e o texto do terminal se perdeu.
//! Com este módulo, cada etapa da abertura fica gravada com timestamp,
//! inclusive backend/adapter de GPU escolhido, tentativas que falharam
//! e qualquer panic (mensagem, local, thread e backtrace quando o
//! runtime consegue capturar). Se fechar de novo, basta ele enviar o
//! `jogo.log` que fica na mesma pasta do `.exe`.
//!
//! Sem dependências externas, como o resto do núcleo. O log é
//! append com rotação simples: se passar de ~2 MB, o antigo vira
//! `jogo.log.old` e um novo começa.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static LOGGER: OnceLock<Mutex<Option<File>>> = OnceLock::new();
static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();
static STAGE: Mutex<String> = Mutex::new(String::new());

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

/// Pasta do executável atual; `None` se o SO não souber dizer.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// Caminho do log desta sessão, se já inicializado.
pub fn log_path() -> Option<PathBuf> {
    LOG_PATH.get().cloned()
}

/// Etapa atual da inicialização (aparece no log de panic).
pub fn stage() -> String {
    STAGE.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Marca a etapa atual e registra no log.
pub fn set_stage(stage: &str) {
    if let Ok(mut s) = STAGE.lock() {
        *s = stage.to_string();
    }
    info(&format!("etapa: {stage}"));
}

fn timestamp() -> String {
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let elapsed = START.get().map(|s| s.elapsed().as_secs_f64()).unwrap_or(0.0);
    format!("unix={unix} +{elapsed:.3}s")
}

/// Abre (ou cria) o `jogo.log` ao lado do executável e instala o panic
/// hook. Se a pasta do executável não for gravável, tenta a pasta atual
/// e depois a temporária do sistema — diagnóstico nunca derruba o jogo.
/// Devolve o caminho usado, se algum funcionou.
pub fn init() -> Option<PathBuf> {init_for_launch(None)}

/// Root geral já autenticado: não escreve log em outro modo como fallback.
pub fn init_for_launch(root:Option<&std::path::Path>)->Option<PathBuf>{
    let _ = START.set(Instant::now());
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(root)=root {candidates.push(root.join("jogo.log"));}
    else {
        if let Some(dir) = exe_dir() {candidates.push(dir.join("jogo.log"));}
        if let Ok(cwd) = std::env::current_dir() {candidates.push(cwd.join("jogo.log"));}
        candidates.push(std::env::temp_dir().join("jogo-voxel-david.log"));
    }

    let mut opened: Option<(PathBuf, File)> = None;
    for path in candidates {
        // Rotação simples para o log não crescer para sempre.
        if let Ok(meta) = std::fs::metadata(&path) {
            if meta.len() > MAX_LOG_BYTES {
                let _ = std::fs::rename(&path, path.with_extension("log.old"));
            }
        }
        if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
            opened = Some((path, file));
            break;
        }
    }

    let path = opened.as_ref().map(|(p, _)| p.clone());
    if let Some(p) = &path {
        let _ = LOG_PATH.set(p.clone());
    }
    let _ = LOGGER.set(Mutex::new(opened.map(|(_, f)| f)));

    install_panic_hook();

    info("==================================================");
    info(&format!(
        "inicio do processo: exe={:?} cwd={:?} args={:?}",
        std::env::current_exe().ok(),
        std::env::current_dir().ok(),
        std::env::args().collect::<Vec<_>>()
    ));
    info(&format!(
        "sistema: os={} arch={} familia={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::env::consts::FAMILY
    ));
    match &path {
        Some(p) => info(&format!("log gravando em {}", p.display())),
        None => eprintln!("AVISO: nao consegui abrir jogo.log em nenhum lugar; seguindo sem log."),
    }
    path
}

fn write_line(level: &str, msg: &str) {
    let line = format!("[{}] [{}] {}\n", timestamp(), level, msg);
    if let Some(logger) = LOGGER.get() {
        if let Ok(mut guard) = logger.lock() {
            if let Some(file) = guard.as_mut() {
                let _ = file.write_all(line.as_bytes());
                let _ = file.flush();
            }
        }
    }
    // Espelha no terminal: quem roda pelo .bat continua vendo ao vivo.
    eprint!("{line}");
}

pub fn info(msg: &str) {
    write_line("INFO", msg);
}

pub fn warn(msg: &str) {
    write_line("AVISO", msg);
}

pub fn error(msg: &str) {
    write_line("ERRO", msg);
}

/// Panic hook: grava mensagem, local, thread, etapa e backtrace no log
/// antes de o processo sair. Sem isto, panic em janela de dois cliques
/// some junto com o terminal.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            s.to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "panic sem mensagem de texto".to_string()
        };
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "local desconhecido".to_string());
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("<sem nome>").to_string();
        error(&format!(
            "PANIC na thread '{thread_name}' em {location}: {payload}"
        ));
        error(&format!("etapa no momento do panic: {}", stage()));
        let backtrace = std::backtrace::Backtrace::force_capture();
        error(&format!("backtrace:\n{backtrace}"));
        error("fim do panic; se a janela fechou, envie este jogo.log");
        previous(info);
    }));
}
