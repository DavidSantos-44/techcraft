//! Atualizador automático via GitHub Releases (decisão do David,
//! 2026-12-12: "Sim, coloca o atualizador automático"; hospedagem:
//! GitHub releases, repo público `DavidSantos-44/techcraft`).
//!
//! Como funciona:
//! 1. Na abertura (em thread de fundo, ver [`check_in_background`]) o
//!    jogo baixa o manifesto JSON da release mais recente:
//!    `https://github.com/DavidSantos-44/techcraft/releases/latest/download/techcraft-manifest.json`
//!    (o GitHub redireciona 302 para o CDN; seguimos os redirects
//!    manualmente validando cada salto — só HTTPS, ou HTTP em
//!    localhost/127.0.0.1 para teste).
//! 2. Se `version` do manifesto for maior que [`CURRENT_VERSION`],
//!    fica disponível para o menu mostrar "atualização disponível".
//!    Versão igual ou menor é recusada (nunca downgrade).
//! 3. Ao aceitar, baixa o `.exe` novo para um temporário AO LADO do
//!    exe atual, confere tamanho + SHA-256 (implementação própria
//!    neste módulo) ANTES de qualquer troca, e só então troca:
//!    exe atual -> `techcraft-backup.exe`, novo -> nome do atual.
//!    Se algo falhar no meio, o backup é restaurado. Mundos, config,
//!    `textures.zip` e sons não são tocados: só o exe troca.
//! 4. [`relaunch`] abre o exe novo; o menu encerra o processo atual
//!    em seguida (só se o relançamento der certo). Qualquer falha de rede/hash/tamanho: continua na versão
//!    atual e registra no `jogo.log` via `crate::diag`.
//!
//! Configuração (sobrescreve o padrão embutido, nesta ordem):
//! - variável de ambiente `TECHCRAFT_UPDATE_URL`;
//! - arquivo `atualizador.txt` ao lado do exe (primeira linha não
//!   vazia e sem `#`: a URL do manifesto, ou `off`/`desligado` para
//!   desligar o atualizador);
//! - padrão embutido [`DEFAULT_MANIFEST_URL`].
//!
//! Transporte: `ureq` + `rustls` (raízes webpki embutidas), sem
//! OpenSSL e sem dep pesada; cross-compila para
//! `x86_64-pc-windows-gnu` (verificado em 2026-12-12, ring compila
//! com o mingw do ambiente). O transporte é injetável via trait
//! [`Transport`] para os testes usarem servidor local/fake.
//!
//! Integração (menu/startup, feita fora deste módulo):
//! ```ignore
//! let rx = jogo_voxel::updater::check_in_background();
//! // a cada frame no menu: if let Ok(state) = rx.try_recv() { ... }
//! // CheckState::Available(m) -> mostrar botão "Atualizar para {m.label}"
//! // ao clicar:
//! let rx = jogo_voxel::updater::download_in_background((*m).clone());
//! // UpdateEvent::Progress(baixado, total) -> barra de progresso
//! // UpdateEvent::Done(exe) -> if updater::relaunch(&exe).is_ok() { sair do jogo }
//! // UpdateEvent::Error(msg) -> mostrar msg, seguir na versão atual
//! ```

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

/// Versão numérica crescente desta build (v-telas-chefes = 3; cada
/// release publicada incrementa). O manifesto da release N deve
/// trazer `version: N`; o jogo só atualiza para
/// `version > CURRENT_VERSION`.
pub const CURRENT_VERSION: u64 = 15;

/// Rótulo desta build. FONTE ÚNICA da versão: o shell lê daqui e o
/// workflow de release (GitHub Actions) extrai versão+rótulo deste
/// arquivo para gerar o manifesto — exe e manifesto nunca divergem.
pub const CURRENT_LABEL: &str = "v-performance";

/// Manifesto da release mais recente no GitHub do David.
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/DavidSantos-44/techcraft/releases/latest/download/techcraft-manifest.json";

/// Arquivo de config opcional ao lado do exe.
pub const CONFIG_FILE: &str = "atualizador.txt";

/// Variável de ambiente que sobrescreve a URL do manifesto.
pub const ENV_VAR: &str = "TECHCRAFT_UPDATE_URL";

/// Nome do backup do exe anterior, ao lado do exe.
pub const BACKUP_NAME: &str = "techcraft-backup.exe";

/// Tamanho máximo aceito para o exe baixado (sanidade: hoje ~dezenas
/// de MB; 2 GiB é teto folgado contra manifesto/servidor errado).
const MAX_EXE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Manifesto é um JSON pequeno; teto contra resposta absurda.
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_REDIRECTS: usize = 6;

/// Manifesto de uma release, como publicado no GitHub:
/// `{version, label, url, sha256, size, notes}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Número inteiro crescente da release (nunca reusar).
    pub version: u64,
    /// Rótulo legível, ex. `"v-sons"`.
    pub label: String,
    /// URL (HTTPS) do asset `.exe` da mesma release.
    pub url: String,
    /// SHA-256 hex (minúsculo) do exe.
    pub sha256: String,
    /// Tamanho exato do exe em bytes.
    pub size: u64,
    /// Notas da release (pode ser vazio).
    pub notes: String,
}

/// Resultado da consulta de atualização.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckState {
    /// Atualizador desligado por config/env (nenhuma rede foi usada).
    Disabled,
    /// Já está na versão mais recente (ou o manifesto é mais velho).
    UpToDate,
    /// Há versão mais nova disponível.
    Available(Box<Manifest>),
    /// Rede/manifesto falhou; seguir na versão atual.
    Error(String),
}

/// Eventos do download+instalação em segundo plano.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateEvent {
    /// Bytes baixados até agora e total esperado.
    Progress(u64, u64),
    /// Instalado; caminho do exe (já com o binário novo) para relançar.
    Done(PathBuf),
    /// Falhou; versão atual intacta.
    Error(String),
}

/// Resultado de um `poll` da caixa de entrada do atualizador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdatePoll {
    /// Nada novo neste frame.
    None,
    /// Manifesto novo coletado: o botão ATUALIZAR acabou de nascer.
    Available,
    /// Download instalado; relançar este exe e sair.
    Done(PathBuf),
    /// Download falhou; versão atual intacta.
    Error(String),
}

/// Caixa de entrada do atualizador para a casca: canais da consulta e
/// do download + manifesto/status atuais. Lógica pura (sem janela)
/// para o teste de regressão do botão invisível (2026-12-12): a
/// consulta terminava na thread de fundo, mas ninguém coletava o
/// resultado na tela inicial porque o poll só rodava jogando. Agora a
/// casca chama `poll` TODO frame, em qualquer tela.
#[derive(Default)]
pub struct UpdateInbox {
    check_rx: Option<Receiver<CheckState>>,
    download_rx: Option<Receiver<UpdateEvent>>,
    pub manifest: Option<Manifest>,
    pub status: Option<String>,
}

impl UpdateInbox {
    pub fn new(check_rx: Receiver<CheckState>) -> Self {
        Self {
            check_rx: Some(check_rx),
            ..Self::default()
        }
    }

    /// Coleta o que as threads de fundo já entregaram (não bloqueia).
    pub fn poll(&mut self) -> UpdatePoll {
        if let Some(rx) = &self.check_rx {
            match rx.try_recv() {
                Ok(CheckState::Available(manifest)) => {
                    self.manifest = Some(*manifest);
                    self.check_rx = None;
                    return UpdatePoll::Available;
                }
                Ok(_) => self.check_rx = None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.check_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.download_rx {
            loop {
                match rx.try_recv() {
                    Ok(UpdateEvent::Progress(done, total)) => {
                        let pct = if total > 0 { done * 100 / total } else { 0 };
                        self.status = Some(format!("BAIXANDO ATUALIZAÇÃO {pct}%"));
                    }
                    Ok(UpdateEvent::Done(exe)) => {
                        self.download_rx = None;
                        self.status = Some("ATUALIZADO - REABRINDO...".to_string());
                        return UpdatePoll::Done(exe);
                    }
                    Ok(UpdateEvent::Error(message)) => {
                        self.download_rx = None;
                        self.status = None;
                        return UpdatePoll::Error(message);
                    }
                    Err(_) => break,
                }
            }
        }
        UpdatePoll::None
    }

    /// Rótulo do botão da tela inicial, se houver o que mostrar:
    /// status do download (desabilitado) ou ATUALIZAR (habilitado).
    pub fn button_label(&self) -> Option<(String, bool)> {
        if let Some(status) = &self.status {
            return Some((status.clone(), false));
        }
        self.manifest
            .as_ref()
            .map(|m| (format!("ATUALIZAR PARA {}", m.label.to_uppercase()), true))
    }

    /// Começa o download se há manifesto e nenhum download em curso.
    pub fn start_download(&mut self) -> bool {
        if self.download_rx.is_some() {
            return false;
        }
        let Some(manifest) = self.manifest.clone() else {
            return false;
        };
        self.status = Some("BAIXANDO ATUALIZAÇÃO...".to_string());
        self.download_rx = Some(download_in_background(manifest));
        true
    }
}

/// Configuração resolvida do atualizador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdaterConfig {
    /// `None` = desligado.
    pub manifest_url: Option<String>,
}

impl UpdaterConfig {
    pub fn disabled() -> Self {
        Self { manifest_url: None }
    }

    pub fn with_url(url: impl Into<String>) -> Self {
        Self {
            manifest_url: Some(url.into()),
        }
    }

    /// Resolve env > `atualizador.txt` ao lado do exe > padrão embutido.
    /// `off`/`desligado`/vazio (env ou arquivo presente) desliga.
    pub fn resolve(exe_dir: Option<&Path>) -> Self {
        if let Ok(v) = std::env::var(ENV_VAR) {
            return Self::from_config_value(&v);
        }
        if let Some(dir) = exe_dir {
            if let Ok(text) = std::fs::read_to_string(dir.join(CONFIG_FILE)) {
                for line in text.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    return Self::from_config_value(line);
                }
                // Arquivo existe mas sem URL: desligado de propósito.
                return Self::disabled();
            }
        }
        Self::with_url(DEFAULT_MANIFEST_URL)
    }

    fn from_config_value(value: &str) -> Self {
        let v = value.trim();
        if v.is_empty()
            || v.eq_ignore_ascii_case("off")
            || v.eq_ignore_ascii_case("desligado")
            || v.eq_ignore_ascii_case("none")
        {
            Self::disabled()
        } else {
            Self::with_url(v)
        }
    }
}

/// Transporte HTTP(S) injetável: baixa `url` escrevendo em `sink`,
/// chamando `progress(bytes_baixados)` a cada bloco, e devolve o
/// total de bytes. Implementações devem seguir redirects validando
/// cada salto com [`validate_url`].
pub trait Transport: Send + Sync {
    fn get(
        &self,
        url: &str,
        sink: &mut dyn Write,
        progress: &mut dyn FnMut(u64),
    ) -> Result<u64, String>;
}

/// Transporte real: ureq + rustls, redirects manuais validados.
pub struct UreqTransport;

impl Transport for UreqTransport {
    fn get(
        &self,
        url: &str,
        sink: &mut dyn Write,
        progress: &mut dyn FnMut(u64),
    ) -> Result<u64, String> {
        let agent = ureq::AgentBuilder::new()
            .redirects(0) // seguimos manualmente, validando cada salto
            .timeout_connect(Duration::from_secs(15))
            .timeout_read(Duration::from_secs(60))
            .timeout_write(Duration::from_secs(15))
            .user_agent(concat!("TechCraft/", env!("CARGO_PKG_VERSION"), " updater"))
            .build();
        let mut current = url.to_string();
        for _ in 0..=MAX_REDIRECTS {
            validate_url(&current)?;
            let resp = match agent.get(&current).call() {
                Ok(r) => r,
                Err(ureq::Error::Status(code, _)) => {
                    return Err(format!("HTTP {code} ao baixar {current}"));
                }
                Err(e) => return Err(format!("rede: {e}")),
            };
            let status = resp.status();
            if (300..400).contains(&status) {
                let location = resp
                    .header("Location")
                    .ok_or_else(|| format!("HTTP {status} sem Location em {current}"))?
                    .to_string();
                current = resolve_redirect(&current, &location);
                continue;
            }
            if !(200..300).contains(&status) {
                return Err(format!("HTTP {status} ao baixar {current}"));
            }
            let mut reader = resp.into_reader();
            let mut buf = [0u8; 64 * 1024];
            let mut total: u64 = 0;
            loop {
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| format!("leitura da rede: {e}"))?;
                if n == 0 {
                    break;
                }
                sink.write_all(&buf[..n])
                    .map_err(|e| format!("gravando download: {e}"))?;
                total += n as u64;
                progress(total);
            }
            return Ok(total);
        }
        Err(format!("redirects demais (>{MAX_REDIRECTS}) a partir de {url}"))
    }
}

/// Só HTTPS; HTTP apenas para localhost/127.0.0.1/[::1] (teste local).
pub fn validate_url(url: &str) -> Result<(), String> {
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| format!("URL sem esquema: {url}"))?;
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .rsplit('@')
        .next()
        .unwrap_or("");
    // host pode vir com :porta ou [ipv6]:porta
    let host_only = if let Some(end) = host.find(']') {
        &host[..=end]
    } else {
        host.split(':').next().unwrap_or("")
    };
    if host_only.is_empty() {
        return Err(format!("URL sem host: {url}"));
    }
    match scheme.to_ascii_lowercase().as_str() {
        "https" => Ok(()),
        "http"
            if host_only.eq_ignore_ascii_case("localhost")
                || host_only == "127.0.0.1"
                || host_only == "[::1]" =>
        {
            Ok(())
        }
        "http" => Err(format!(
            "URL http externa recusada (só HTTPS): {url}"
        )),
        other => Err(format!("esquema recusado ({other}): {url}")),
    }
}

/// Resolve um `Location` (absoluto, `/caminho` ou relativo) contra a
/// URL atual. Suficiente para os redirects do GitHub/CDN.
fn resolve_redirect(current: &str, location: &str) -> String {
    let location = location.trim();
    if location.contains("://") {
        return location.to_string();
    }
    let Some((scheme, rest)) = current.split_once("://") else {
        return location.to_string();
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if let Some(path) = location.strip_prefix("//") {
        return format!("{scheme}://{path}");
    }
    if location.starts_with('/') {
        return format!("{scheme}://{authority}{location}");
    }
    // Relativo ao diretório do caminho atual.
    let path = &rest[authority_end..];
    let dir_end = path.rfind('/').map(|i| i + 1).unwrap_or(1);
    format!("{scheme}://{authority}{}{location}", &path[..dir_end.min(path.len())])
}

/// O atualizador em si: config + transporte + versão atual.
pub struct Updater {
    pub config: UpdaterConfig,
    pub current_version: u64,
    transport: Box<dyn Transport>,
}

impl Updater {
    pub fn new(
        config: UpdaterConfig,
        current_version: u64,
        transport: Box<dyn Transport>,
    ) -> Self {
        Self {
            config,
            current_version,
            transport,
        }
    }

    /// Config resolvida do ambiente/arquivo + transporte real.
    pub fn from_environment() -> Self {
        Self::new(
            UpdaterConfig::resolve(crate::diag::exe_dir().as_deref()),
            CURRENT_VERSION,
            Box::new(UreqTransport),
        )
    }

    /// Consulta o manifesto. Nunca panica; falha vira `Error` e o
    /// jogo segue na versão atual. Bloqueante: chamar em thread.
    pub fn check(&self) -> CheckState {
        let Some(url) = &self.config.manifest_url else {
            crate::diag::info("atualizador: desligado por config");
            return CheckState::Disabled;
        };
        match self.fetch_manifest(url) {
            Ok(m) if m.version > self.current_version => {
                crate::diag::info(&format!(
                    "atualizador: versao {} ({}) disponivel, atual {} ({})",
                    m.version, m.label, self.current_version, CURRENT_LABEL
                ));
                CheckState::Available(Box::new(m))
            }
            Ok(m) => {
                crate::diag::info(&format!(
                    "atualizador: sem atualizacao (manifesto {} {}, atual {})",
                    m.version, m.label, self.current_version
                ));
                CheckState::UpToDate
            }
            Err(e) => {
                crate::diag::warn(&format!(
                    "atualizador: consulta falhou, seguindo na versao atual: {e}"
                ));
                CheckState::Error(e)
            }
        }
    }

    fn fetch_manifest(&self, url: &str) -> Result<Manifest, String> {
        validate_url(url)?;
        let mut bytes: Vec<u8> = Vec::new();
        let mut sink = LimitedWriter {
            inner: &mut bytes,
            limit: MAX_MANIFEST_BYTES,
        };
        self.transport.get(url, &mut sink, &mut |_| {})?;
        let text = String::from_utf8(bytes)
            .map_err(|_| "manifesto não é UTF-8".to_string())?;
        parse_manifest(&text)
    }

    /// Baixa, verifica (tamanho + SHA-256) e instala o exe do
    /// manifesto no lugar de `exe_path`, com progresso
    /// `(baixado, total)`. Devolve o caminho do backup. Em qualquer
    /// falha, o exe atual fica intacto.
    pub fn download_and_install(
        &self,
        manifest: &Manifest,
        exe_path: &Path,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<PathBuf, String> {
        if manifest.version <= self.current_version {
            return Err(format!(
                "downgrade recusado: manifesto {} <= atual {}",
                manifest.version, self.current_version
            ));
        }
        validate_manifest(manifest)?;
        let dir = exe_path
            .parent()
            .ok_or_else(|| format!("exe sem pasta: {}", exe_path.display()))?;
        let tmp = dir.join("techcraft-novo.exe.tmp");
        let result = self.download_to(manifest, &tmp, progress)
            .and_then(|()| verify_file(&tmp, manifest))
            .and_then(|()| install_downloaded(&tmp, exe_path));
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        match &result {
            Ok(backup) => crate::diag::info(&format!(
                "atualizador: {} ({}) instalado; backup em {}",
                manifest.version,
                manifest.label,
                backup.display()
            )),
            Err(e) => crate::diag::error(&format!(
                "atualizador: instalacao falhou, versao atual intacta: {e}"
            )),
        }
        result
    }

    fn download_to(
        &self,
        manifest: &Manifest,
        tmp: &Path,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), String> {
        let mut file = File::create(tmp)
            .map_err(|e| format!("criando {}: {e}", tmp.display()))?;
        let total_expected = manifest.size;
        let mut sink = LimitedWriter {
            inner: &mut file,
            limit: MAX_EXE_BYTES,
        };
        let got = self.transport.get(&manifest.url, &mut sink, &mut |n| {
            progress(n, total_expected)
        })?;
        drop(sink);
        file.flush()
            .and_then(|()| file.sync_all())
            .map_err(|e| format!("fechando download: {e}"))?;
        if got != manifest.size {
            return Err(format!(
                "tamanho errado: baixou {got} bytes, manifesto diz {}",
                manifest.size
            ));
        }
        Ok(())
    }
}

struct LimitedWriter<'a, W: Write> {
    inner: &'a mut W,
    limit: u64,
}

impl<W: Write> Write for LimitedWriter<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if buf.len() as u64 > self.limit {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "download maior que o teto de seguranca",
            ));
        }
        self.limit -= buf.len() as u64;
        self.inner.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Confere tamanho e SHA-256 de um arquivo contra o manifesto.
pub fn verify_file(path: &Path, manifest: &Manifest) -> Result<(), String> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("lendo {}: {e}", path.display()))?;
    if meta.len() != manifest.size {
        return Err(format!(
            "tamanho errado: arquivo tem {} bytes, manifesto diz {}",
            meta.len(),
            manifest.size
        ));
    }
    let mut file = File::open(path)
        .map_err(|e| format!("abrindo {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("lendo {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let got = hasher.finalize_hex();
    if got != manifest.sha256.to_ascii_lowercase() {
        return Err(format!(
            "SHA-256 errado: arquivo {got}, manifesto {}",
            manifest.sha256
        ));
    }
    Ok(())
}

/// Troca segura do exe: atual -> `techcraft-backup.exe`, novo ->
/// nome do atual; se a segunda renomeação falhar, restaura o backup.
/// No Windows renomear o exe em uso é permitido (só não dá para
/// apagá-lo/sobrescrevê-lo), por isso este padrão funciona com o
/// jogo aberto. Só o exe troca: mundos/config/texturas/sons ficam.
pub fn install_downloaded(new_file: &Path, exe_path: &Path) -> Result<PathBuf, String> {
    let dir = exe_path
        .parent()
        .ok_or_else(|| format!("exe sem pasta: {}", exe_path.display()))?;
    let backup = dir.join(BACKUP_NAME);
    if backup == exe_path {
        return Err("o exe atual já é o backup; recusando trocar".into());
    }
    // Backup antigo sai antes de tocar no exe atual. Se não der para
    // remover (ex.: backup aberto), aborta com tudo intacto.
    if backup.exists() {
        std::fs::remove_file(&backup)
            .map_err(|e| format!("removendo backup antigo {}: {e}", backup.display()))?;
    }
    make_executable(new_file);
    std::fs::rename(exe_path, &backup).map_err(|e| {
        format!(
            "renomeando exe atual {} -> {}: {e}",
            exe_path.display(),
            backup.display()
        )
    })?;
    if let Err(e) = std::fs::rename(new_file, exe_path) {
        // Restaura o exe original antes de reportar.
        let restore = std::fs::rename(&backup, exe_path);
        return Err(format!(
            "movendo exe novo para {}: {e} (restaurar backup: {})",
            exe_path.display(),
            match restore {
                Ok(()) => "ok".to_string(),
                Err(re) => format!("FALHOU: {re}; backup em {}", backup.display()),
            }
        ));
    }
    Ok(backup)
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) {}

/// Abre o exe (já atualizado). O chamador encerra o processo atual
/// logo depois, só se isto der `Ok` — se falhar, o jogo segue nesta
/// sessão e o exe novo (já instalado no disco) abre na próxima vez.
pub fn relaunch(exe_path: &Path) -> Result<(), String> {
    crate::diag::info(&format!(
        "atualizador: relancando {}",
        exe_path.display()
    ));
    std::process::Command::new(exe_path)
        .current_dir(exe_path.parent().unwrap_or(Path::new(".")))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("relançando {}: {e}", exe_path.display()))
}

/// Consulta em thread de fundo (não trava a abertura do jogo).
pub fn check_in_background() -> Receiver<CheckState> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("atualizador-check".into())
        .spawn(move || {
            let state = Updater::from_environment().check();
            let _ = tx.send(state);
        })
        .expect("thread do atualizador");
    rx
}

/// Download+instalação em thread de fundo, com progresso por canal.
/// Ao receber `Done(exe)`, o menu chama [`relaunch`] e sai.
pub fn download_in_background(manifest: Manifest) -> Receiver<UpdateEvent> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("atualizador-download".into())
        .spawn(move || {
            let exe = match std::env::current_exe() {
                Ok(p) => p,
                Err(e) => {
                    let _ = tx.send(UpdateEvent::Error(format!(
                        "não sei onde está o exe atual: {e}"
                    )));
                    return;
                }
            };
            let updater = Updater::from_environment();
            let tx_progress = tx.clone();
            let result = updater.download_and_install(&manifest, &exe, &mut |done, total| {
                let _ = tx_progress.send(UpdateEvent::Progress(done, total));
            });
            let _ = tx.send(match result {
                Ok(_) => UpdateEvent::Done(exe),
                Err(e) => UpdateEvent::Error(e),
            });
        })
        .expect("thread do atualizador");
    rx
}

fn validate_manifest(m: &Manifest) -> Result<(), String> {
    if m.version == 0 {
        return Err("manifesto com version 0".into());
    }
    if m.label.trim().is_empty() {
        return Err("manifesto sem label".into());
    }
    validate_url(&m.url)?;
    if m.sha256.len() != 64 || !m.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("sha256 inválido no manifesto: {:?}", m.sha256));
    }
    if m.size == 0 || m.size > MAX_EXE_BYTES {
        return Err(format!("size inválido no manifesto: {}", m.size));
    }
    Ok(())
}

/// Parse + validação do manifesto JSON da release.
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let value = json::parse(text).map_err(|e| format!("manifesto JSON inválido: {e}"))?;
    let obj = match &value {
        json::Value::Object(fields) => fields,
        _ => return Err("manifesto não é um objeto JSON".into()),
    };
    let get = |key: &str| obj.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    let version = match get("version") {
        Some(json::Value::Number(n)) if *n >= 1.0 && n.fract() == 0.0 && *n <= u64::MAX as f64 => {
            *n as u64
        }
        _ => return Err("manifesto sem \"version\" inteiro >= 1".into()),
    };
    let label = match get("label") {
        Some(json::Value::String(s)) if !s.trim().is_empty() => s.clone(),
        _ => return Err("manifesto sem \"label\"".into()),
    };
    let url = match get("url") {
        Some(json::Value::String(s)) if !s.trim().is_empty() => s.clone(),
        _ => return Err("manifesto sem \"url\"".into()),
    };
    let sha256 = match get("sha256") {
        Some(json::Value::String(s)) => s.trim().to_ascii_lowercase(),
        _ => return Err("manifesto sem \"sha256\"".into()),
    };
    let size = match get("size") {
        Some(json::Value::Number(n)) if *n >= 1.0 && n.fract() == 0.0 && *n <= u64::MAX as f64 => {
            *n as u64
        }
        _ => return Err("manifesto sem \"size\" inteiro >= 1".into()),
    };
    let notes = match get("notes") {
        Some(json::Value::String(s)) => s.clone(),
        Some(_) => return Err("\"notes\" do manifesto não é texto".into()),
        None => String::new(),
    };
    let manifest = Manifest {
        version,
        label,
        url,
        sha256,
        size,
        notes,
    };
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Parser JSON mínimo próprio (o manifesto é simples; sem dep pesada
/// só para isto). Suporta objeto/array/texto/número/bool/null com
/// escapes, inclusive `\uXXXX` com pares surrogate.
mod json {
    #[derive(Debug, Clone, PartialEq)]
    pub enum Value {
        Null,
        Bool(bool),
        Number(f64),
        String(String),
        Array(Vec<Value>),
        Object(Vec<(String, Value)>),
    }

    pub fn parse(text: &str) -> Result<Value, String> {
        let mut p = Parser {
            chars: text.chars().collect(),
            pos: 0,
        };
        p.skip_ws();
        let v = p.value()?;
        p.skip_ws();
        if p.pos != p.chars.len() {
            return Err(format!("lixo após o JSON na posição {}", p.pos));
        }
        Ok(v)
    }

    struct Parser {
        chars: Vec<char>,
        pos: usize,
    }

    impl Parser {
        fn peek(&self) -> Option<char> {
            self.chars.get(self.pos).copied()
        }
        fn bump(&mut self) -> Option<char> {
            let c = self.peek();
            if c.is_some() {
                self.pos += 1;
            }
            c
        }
        fn skip_ws(&mut self) {
            while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
                self.pos += 1;
            }
        }
        fn expect(&mut self, c: char) -> Result<(), String> {
            self.skip_ws();
            if self.bump() == Some(c) {
                Ok(())
            } else {
                Err(format!("esperava '{c}' na posição {}", self.pos))
            }
        }
        fn value(&mut self) -> Result<Value, String> {
            self.skip_ws();
            match self.peek() {
                Some('{') => self.object(),
                Some('[') => self.array(),
                Some('"') => Ok(Value::String(self.string()?)),
                Some('t') => self.literal("true", Value::Bool(true)),
                Some('f') => self.literal("false", Value::Bool(false)),
                Some('n') => self.literal("null", Value::Null),
                Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
                other => Err(format!("valor JSON inesperado: {other:?}")),
            }
        }
        fn literal(&mut self, word: &str, value: Value) -> Result<Value, String> {
            for c in word.chars() {
                if self.bump() != Some(c) {
                    return Err(format!("literal inválido, esperava {word}"));
                }
            }
            Ok(value)
        }
        fn object(&mut self) -> Result<Value, String> {
            self.expect('{')?;
            let mut fields = Vec::new();
            self.skip_ws();
            if self.peek() == Some('}') {
                self.pos += 1;
                return Ok(Value::Object(fields));
            }
            loop {
                self.skip_ws();
                let key = self.string()?;
                self.expect(':')?;
                let value = self.value()?;
                fields.push((key, value));
                self.skip_ws();
                match self.bump() {
                    Some(',') => continue,
                    Some('}') => break,
                    other => return Err(format!("esperava ',' ou '}}', veio {other:?}")),
                }
            }
            Ok(Value::Object(fields))
        }
        fn array(&mut self) -> Result<Value, String> {
            self.expect('[')?;
            let mut items = Vec::new();
            self.skip_ws();
            if self.peek() == Some(']') {
                self.pos += 1;
                return Ok(Value::Array(items));
            }
            loop {
                items.push(self.value()?);
                self.skip_ws();
                match self.bump() {
                    Some(',') => continue,
                    Some(']') => break,
                    other => return Err(format!("esperava ',' ou ']', veio {other:?}")),
                }
            }
            Ok(Value::Array(items))
        }
        fn string(&mut self) -> Result<String, String> {
            self.expect('"')?;
            let mut out = String::new();
            loop {
                match self.bump() {
                    None => return Err("texto JSON sem fechar".into()),
                    Some('"') => break,
                    Some('\\') => match self.bump() {
                        Some('"') => out.push('"'),
                        Some('\\') => out.push('\\'),
                        Some('/') => out.push('/'),
                        Some('b') => out.push('\u{0008}'),
                        Some('f') => out.push('\u{000C}'),
                        Some('n') => out.push('\n'),
                        Some('r') => out.push('\r'),
                        Some('t') => out.push('\t'),
                        Some('u') => {
                            let hi = self.hex4()?;
                            if (0xD800..0xDC00).contains(&hi) {
                                // Par surrogate: espera \uDC00-\uDFFF.
                                if self.bump() == Some('\\') && self.bump() == Some('u') {
                                    let lo = self.hex4()?;
                                    let c = 0x10000
                                        + (((hi - 0xD800) as u32) << 10)
                                        + (lo as u32).saturating_sub(0xDC00);
                                    out.push(char::from_u32(c).unwrap_or('\u{FFFD}'));
                                } else {
                                    out.push('\u{FFFD}');
                                }
                            } else {
                                out.push(char::from_u32(hi as u32).unwrap_or('\u{FFFD}'));
                            }
                        }
                        other => return Err(format!("escape JSON inválido: {other:?}")),
                    },
                    Some(c) => out.push(c),
                }
            }
            Ok(out)
        }
        fn hex4(&mut self) -> Result<u16, String> {
            let mut v: u16 = 0;
            for _ in 0..4 {
                let c = self.bump().ok_or("escape \\u incompleto")?;
                let d = c.to_digit(16).ok_or("escape \\u não-hex")?;
                v = (v << 4) | d as u16;
            }
            Ok(v)
        }
        fn number(&mut self) -> Result<Value, String> {
            let start = self.pos;
            if self.peek() == Some('-') {
                self.pos += 1;
            }
            while matches!(self.peek(), Some(c) if c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
            {
                self.pos += 1;
            }
            let text: String = self.chars[start..self.pos].iter().collect();
            text.parse::<f64>()
                .map(Value::Number)
                .map_err(|_| format!("número JSON inválido: {text}"))
        }
    }
}

/// SHA-256 (FIPS 180-4) próprio, incremental, sem dependência.
pub struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
    0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
    0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
    0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
    0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
    0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
    0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
    0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
                0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let (block, rest) = data.split_at(64);
            let mut b = [0u8; 64];
            b.copy_from_slice(block);
            self.compress(&b);
            data = rest;
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (s, v) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }

    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.buf_len != 56 {
            self.update(&[0]);
        }
        // Comprimento sem contar no total: escreve direto no bloco.
        self.buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buf;
        self.compress(&block);
        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    pub fn finalize_hex(self) -> String {
        self.finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// SHA-256 hex de um bloco em memória (conveniência p/ testes/script).
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize_hex()
}
