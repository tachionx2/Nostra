//! Motori e modelli: scaricamento verificato, aggiornamento, ritorno indietro, avvio.
use crate::{casuale, sha256};
use anyhow::{anyhow, bail, ensure, Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct FileCat {
    pub nome: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub opzione: String,
    pub byte: u64,
    pub sha256: String,
    pub url: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Modello {
    pub id: String,
    #[serde(default = "testo")]
    pub tipo: String,
    pub nome: String,
    #[serde(default)]
    pub descrizione: String,
    #[serde(default)]
    pub ram_gb: u64,
    #[serde(default = "ctx")]
    pub contesto: u64,
    #[serde(default)]
    pub licenza: String,
    #[serde(default)]
    pub argomenti: Vec<String>,
    #[serde(default)]
    pub riferimenti: bool,
    #[serde(default)]
    pub adatto_a: Vec<String>,
    /// Capacità particolari: "fine" (video con ultimo fotogramma), "da-immagine" (il video parte sempre da un'immagine).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<String>,
    #[serde(default)]
    pub file: Vec<FileCat>,
    /// Presente se il modello gira su un servizio in rete e non su questo dispositivo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remoto: Option<Remoto>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Remoto {
    /// Indirizzo compatibile OpenAI, senza la parte /chat/completions.
    pub base: String,
    pub modello: String,
}
fn testo() -> String {
    "testo".into()
}
fn ctx() -> u64 {
    16384
}
impl Modello {
    pub fn byte(&self) -> u64 {
        self.file.iter().map(|f| f.byte).sum()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MotoreCat {
    pub versione: String,
    pub file: HashMap<String, FileCat>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Catalogo {
    pub motori: HashMap<String, MotoreCat>,
    pub modelli: Vec<Modello>,
}

/// Su Linux, se il sistema ha Vulkan, si preferisce il motore che usa la scheda video.
fn vulkan() -> bool {
    cfg!(all(target_os = "linux", not(target_os = "android"))) && std::env::var_os("NOSTRA_SENZA_VULKAN").is_none()
        && ["/usr/lib/x86_64-linux-gnu", "/usr/lib64", "/usr/lib", "/lib/x86_64-linux-gnu", "/lib64"].iter().any(|d| Path::new(d).join("libvulkan.so.1").exists())
}
/// Il file del motore adatto a questo sistema: prima la variante con la scheda video, poi quella di base.
pub fn file_sistema(c: &MotoreCat) -> Option<&FileCat> {
    if vulkan() { if let Some(f) = c.file.get("linux-x64-vulkan") { return Some(f) } }
    c.file.get(SISTEMA)
}

pub const SISTEMA: &str = if cfg!(windows) {
    "windows-x64"
} else if cfg!(target_os = "android") {
    "android-arm64"
} else {
    "linux-x64"
};

/// Avanzamento di uno scaricamento, visibile da ogni telefono.
#[derive(Default)]
pub struct Scarico {
    pub fatto: AtomicU64,
    pub totale: AtomicU64,
    pub annulla: AtomicBool,
    pub errore: Mutex<Option<String>>,
}

pub fn repo_motore(m: &str) -> Option<&'static str> {
    Some(match m {
        "llama" => "ggml-org/llama.cpp",
        "sd" => "leejet/stable-diffusion.cpp",
        "trellis" => "pwilkin/trellis.cpp",
        "whisper" => "ggml-org/whisper.cpp",
        _ => return None,
    })
}
fn programma(m: &str) -> &'static str {
    match m {
        "llama" => "llama-server",
        "sd" => "sd-cli",
        "whisper" => "whisper-cli",
        _ => "trellis-cli",
    }
}

struct Acceso {
    child: Child,
    modello: String,
    porta: u16,
    chiave: String,
}
pub struct Motori {
    pub dir: PathBuf,
    pub http: reqwest::Client,
    /// Motore fornito con l'app (Android): non si scarica.
    pub fisso: Option<PathBuf>,
    acceso: tokio::sync::Mutex<Option<Acceso>>,
    in_uso: Mutex<String>,
}

pub fn nome_sicuro(n: &str) -> bool {
    !n.is_empty() && n.len() < 200 && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c))
}

impl Motori {
    pub fn nuovo(dir: PathBuf, http: reqwest::Client, fisso: Option<PathBuf>) -> Self {
        Self { dir, http, fisso, acceso: Default::default(), in_uso: Default::default() }
    }

    // ---------- file ----------
    pub fn dir_modello(&self, id: &str) -> PathBuf {
        self.dir.join("modelli").join(id)
    }
    pub fn installato(&self, m: &Modello) -> bool {
        if m.remoto.is_some() { return true }
        let d = self.dir_modello(&m.id);
        m.file.iter().all(|f| std::fs::metadata(d.join(&f.nome)).map(|x| x.len() == f.byte).unwrap_or(false))
    }

    pub async fn scarica(&self, f: &FileCat, dest: &Path, s: &Scarico) -> Result<()> {
        if std::fs::metadata(dest).map(|m| m.len() == f.byte).unwrap_or(false) {
            s.fatto.fetch_add(f.byte, Ordering::Relaxed);
            return Ok(());
        }
        ensure!(f.sha256.len() == 64, "manca l'impronta di {}", f.nome);
        ensure!(f.url.starts_with("https://") || cfg!(debug_assertions), "indirizzo non sicuro");
        std::fs::create_dir_all(dest.parent().unwrap())?;
        let parte = PathBuf::from(format!("{}.parte", dest.display()));
        let base = s.fatto.load(Ordering::Relaxed);
        let mut tentativi = 0;
        loop {
            match self.scarica_parte(f, &parte, s, base).await {
                Ok(()) => break,
                Err(e) if s.annulla.load(Ordering::Relaxed) => return Err(e),
                Err(e) => {
                    tentativi += 1;
                    if tentativi >= 6 {
                        return Err(e.context(format!("scaricamento di {}", f.nome)));
                    }
                    tokio::time::sleep(Duration::from_secs(2 * tentativi)).await;
                }
            }
        }
        // La verifica legge il file intero: è la garanzia che sia quello ufficiale.
        let p = parte.clone();
        let h = tokio::task::spawn_blocking(move || -> Result<String> {
            use sha2::Digest;
            let mut h = sha2::Sha256::new();
            std::io::copy(&mut std::fs::File::open(p)?, &mut h)?;
            Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect())
        })
        .await??;
        if h != f.sha256 {
            let _ = std::fs::remove_file(&parte);
            bail!("{}: il file scaricato non corrisponde all'originale; riprova", f.nome);
        }
        std::fs::rename(&parte, dest)?;
        s.fatto.store(base + f.byte, Ordering::Relaxed);
        Ok(())
    }

    async fn scarica_parte(&self, f: &FileCat, parte: &Path, s: &Scarico, base: u64) -> Result<()> {
        let mut ho = std::fs::metadata(parte).map(|m| m.len()).unwrap_or(0);
        if ho > f.byte {
            std::fs::remove_file(parte)?;
            ho = 0;
        }
        if ho == f.byte {
            return Ok(());
        }
        let mut r = self.http.get(&f.url);
        if ho > 0 {
            r = r.header("Range", format!("bytes={ho}-"));
        }
        let r = r.send().await?.error_for_status()?;
        if r.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            ho = 0;
        }
        let mut out = tokio::fs::OpenOptions::new().create(true).write(true).append(ho > 0).truncate(ho == 0).open(parte).await?;
        let mut st = r.bytes_stream();
        loop {
            ensure!(!s.annulla.load(Ordering::Relaxed), "scaricamento annullato");
            let Some(b) = tokio::time::timeout(Duration::from_secs(60), st.next()).await.context("connessione ferma")? else { break };
            let b = b?;
            ho += b.len() as u64;
            ensure!(ho <= f.byte, "file più grande del previsto");
            out.write_all(&b).await?;
            s.fatto.store(base + ho, Ordering::Relaxed);
        }
        out.flush().await?;
        ensure!(ho == f.byte, "scaricamento interrotto");
        Ok(())
    }

    // ---------- motori ----------
    fn dir_motore(&self, m: &str) -> PathBuf {
        self.dir.join("motori").join(m)
    }
    /// Versioni installate: la prima è quella in uso, la seconda quella precedente.
    pub fn versioni(&self, m: &str) -> Vec<String> {
        std::fs::read_to_string(self.dir_motore(m).join("versioni.txt")).unwrap_or_default().lines().map(String::from).collect()
    }
    fn scrivi_versioni(&self, m: &str, v: &[String]) -> Result<()> {
        std::fs::write(self.dir_motore(m).join("versioni.txt"), v.join("\n"))?;
        Ok(())
    }

    pub fn eseguibile(&self, m: &str) -> Option<PathBuf> {
        if m == "llama" {
            if let Some(f) = &self.fisso {
                return Some(f.clone());
            }
        }
        // Sul telefono il motore di immagini, se l'app lo contiene, sta accanto a quello di testo.
        if m == "sd" { if let Some(f) = self.fisso.as_ref().map(|f| f.with_file_name("libsd-cli.so")).filter(|f| f.exists()) { return Some(f) } }
        // Il riconoscimento vocale locale: su Linux il programma è nel pacchetto, accanto a Nostra; nelle prove è sostitutivo.
        if m == "whisper" {
            if let Some(f) = std::env::var_os("NOSTRA_WHISPER") { return Some(f.into()) }
            if let Some(f) = std::env::current_exe().ok().and_then(|e| std::fs::canonicalize(e).ok()).map(|e| e.with_file_name(format!("whisper-cli{}", std::env::consts::EXE_SUFFIX))).filter(|f| f.exists()) { return Some(f) }
        }
        // Per le prove: un motore di immagini e video sostitutivo.
        if m == "sd" { if let Some(f) = std::env::var_os("NOSTRA_SD") { return Some(f.into()) } }
        let v = self.versioni(m);
        let nome = format!("{}{}", programma(m), std::env::consts::EXE_SUFFIX);
        trova(&self.dir_motore(m).join(v.first()?), &nome)
    }

    pub async fn installa_motore(&self, m: &str, cat: &MotoreCat, s: &Scarico) -> Result<()> {
        let f = file_sistema(cat).ok_or_else(|| anyhow!("il motore {m} non è disponibile per questo sistema"))?;
        ensure!(nome_sicuro(&f.nome) && nome_sicuro(&cat.versione), "nome non valido");
        let base = self.dir_motore(m);
        let arch = base.join(&f.nome);
        s.totale.store(f.byte, Ordering::Relaxed);
        self.scarica(f, &arch, s).await?;
        let dest = base.join(&cat.versione);
        let tmp = base.join(format!("{}.nuovo", cat.versione));
        let (a, t) = (arch.clone(), tmp.clone());
        tokio::task::spawn_blocking(move || {
            let _ = std::fs::remove_dir_all(&t);
            estrai(&a, &t)
        })
        .await??;
        // Prova: il programma deve almeno partire prima di sostituire quello in uso.
        let exe = trova(&tmp, &format!("{}{}", programma(m), std::env::consts::EXE_SUFFIX)).ok_or_else(|| anyhow!("archivio del motore incompleto"))?;
        let aiuto = if m == "llama" { "--version" } else { "--help" };
        let prova = tokio::time::timeout(Duration::from_secs(60), comando(&exe).arg(aiuto).output()).await.context("il motore non risponde")??;
        ensure!(!prova.stdout.is_empty() || !prova.stderr.is_empty(), "il nuovo motore non si avvia: resta attivo il precedente");
        if m == "llama" {
            self.spegni().await;
        }
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&tmp, &dest)?;
        let _ = std::fs::remove_file(&arch);
        let mut v = self.versioni(m);
        v.retain(|x| *x != cat.versione);
        v.insert(0, cat.versione.clone());
        for vecchia in v.drain(2.min(v.len())..) {
            let _ = std::fs::remove_dir_all(base.join(vecchia));
        }
        self.scrivi_versioni(m, &v)
    }

    pub async fn torna_indietro(&self, m: &str) -> Result<String> {
        let mut v = self.versioni(m);
        ensure!(v.len() > 1, "non c'è una versione precedente");
        self.spegni().await;
        v.swap(0, 1);
        self.scrivi_versioni(m, &v)?;
        Ok(v[0].clone())
    }

    /// Cerca su GitHub la versione più recente adatta a questo sistema.
    pub async fn ultima(&self, m: &str, cat: &Catalogo) -> Result<MotoreCat> {
        let repo = repo_motore(m).ok_or_else(|| anyhow!("motore sconosciuto"))?;
        let noto = cat.motori.get(m).and_then(file_sistema).ok_or_else(|| anyhow!("motore non disponibile per questo sistema"))?;
        let r: Value = self.http.get(format!("https://api.github.com/repos/{repo}/releases?per_page=20")).send().await?.error_for_status()?.json().await?;
        for rel in r.as_array().into_iter().flatten() {
            for a in rel["assets"].as_array().into_iter().flatten() {
                let n = a["name"].as_str().unwrap_or("");
                if !stesso_genere(&noto.nome, n) {
                    continue;
                }
                if let Some(h) = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")) {
                    let f = FileCat { nome: n.into(), byte: a["size"].as_u64().unwrap_or(0), sha256: h.into(), url: a["browser_download_url"].as_str().unwrap_or("").into(), ..Default::default() };
                    return Ok(MotoreCat { versione: rel["tag_name"].as_str().unwrap_or("").into(), file: HashMap::from([(SISTEMA.to_string(), f)]) });
                }
            }
        }
        bail!("nessuna versione adatta trovata")
    }

    // ---------- modello di testo ----------
    pub fn modello_acceso(&self) -> String {
        self.in_uso.lock().unwrap().clone()
    }
    pub async fn spegni(&self) {
        if let Some(mut a) = self.acceso.lock().await.take() {
            let _ = a.child.kill().await;
        }
        self.in_uso.lock().unwrap().clear();
    }

    /// Accende il modello (se non lo è già) e restituisce indirizzo e chiave.
    pub async fn accendi(&self, m: &Modello) -> Result<(String, String)> {
        let mut g = self.acceso.lock().await;
        if let Some(a) = g.as_mut() {
            if a.modello == m.id && a.child.try_wait()?.is_none() {
                return Ok((format!("http://127.0.0.1:{}", a.porta), a.chiave.clone()));
            }
            let _ = a.child.kill().await;
            *g = None;
        }
        self.in_uso.lock().unwrap().clear();
        let exe = self.eseguibile("llama").ok_or_else(|| anyhow!("motore non installato"))?;
        let porta = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let chiave = casuale(16);
        let diario = self.dir.join("motore.log");
        let log = std::fs::File::create(&diario)?;
        let mut c = comando(&exe);
        c.arg("-m").arg(self.dir_modello(&m.id).join(&m.file[0].nome));
        c.args(["--host", "127.0.0.1", "--port", &porta.to_string(), "-c", &m.contesto.to_string(), "-np", "2", "--jinja"]);
        c.args(&m.argomenti).env("LLAMA_API_KEY", &chiave).stdout(Stdio::from(log.try_clone()?)).stderr(Stdio::from(log));
        let child = c.spawn().context("avvio del motore")?;
        if let Some(p) = child.id() {
            let _ = std::fs::write(self.dir.join("motore.pid"), p.to_string());
        }
        // Tenuto subito in `g`: se chi aspetta rinuncia, il processo non resta orfano.
        let a = g.insert(Acceso { child, modello: m.id.clone(), porta, chiave: chiave.clone() });
        let base = format!("http://127.0.0.1:{porta}");
        for _ in 0..1200 {
            if let Some(st) = a.child.try_wait()? {
                *g = None;
                let l = std::fs::read(&diario).unwrap_or_default();
                let l = String::from_utf8_lossy(&l);
                let coda: Vec<&str> = l.lines().filter(|x| !x.trim().is_empty()).rev().take(3).collect();
                bail!("il modello non si è acceso ({st}). {}", coda.into_iter().rev().collect::<Vec<_>>().join(" | "));
            }
            if let Ok(r) = self.http.get(format!("{base}/health")).timeout(Duration::from_secs(2)).send().await {
                if r.status().is_success() {
                    *self.in_uso.lock().unwrap() = m.id.clone();
                    return Ok((base, chiave));
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        let _ = a.child.kill().await;
        *g = None;
        bail!("il modello impiega troppo ad accendersi")
    }

    /// Chiude un motore rimasto acceso dopo un arresto improvviso.
    pub fn pulisci(&self) {
        let p = self.dir.join("motore.pid");
        if let Some(pid) = std::fs::read_to_string(&p).ok().and_then(|t| t.trim().parse::<u32>().ok()) {
            let mut s = sysinfo::System::new();
            let pid = sysinfo::Pid::from_u32(pid);
            s.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
            if let Some(x) = s.process(pid) {
                if x.name().to_string_lossy().contains("llama-server") {
                    x.kill();
                }
            }
        }
        let _ = std::fs::remove_file(p);
    }

    /// Esegue un motore a comando singolo (immagini, video, 3D).
    pub async fn esegui(&self, m: &str, args: Vec<std::ffi::OsString>, ferma: Arc<tokio::sync::Notify>, passo: impl Fn(u64, u64)) -> Result<()> {
        let exe = self.eseguibile(m).ok_or_else(|| anyhow!("motore non installato"))?;
        let mut child = comando(&exe).args(args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("avvio del motore")?;
        let righe = Arc::new(Mutex::new(Vec::<String>::new()));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let out = child.stdout.take().unwrap();
        let err = child.stderr.take().unwrap();
        tokio::spawn(leggi(out, tx.clone()));
        tokio::spawn(leggi(err, tx));
        let re = regex::Regex::new(r"\|\s*(\d+)/(\d+)\s").unwrap();
        loop {
            tokio::select! {
                r = rx.recv() => match r {
                    Some(l) => {
                        if let Some(c) = re.captures(&format!("{l} ")) {
                            passo(c[1].parse().unwrap_or(0), c[2].parse().unwrap_or(0));
                        } else if !l.trim().is_empty() {
                            let mut v = righe.lock().unwrap();
                            v.push(l);
                            if v.len() > 40 { v.remove(0); }
                        }
                    }
                    None => break,
                },
                _ = ferma.notified() => { let _ = child.kill().await; bail!("interrotto"); }
            }
        }
        let st = child.wait().await?;
        let v = righe.lock().unwrap();
        ensure!(st.success(), "il motore si è fermato ({st}). {}", v.iter().rev().take(4).rev().cloned().collect::<Vec<_>>().join(" | "));
        Ok(())
    }
}

/// Le barre di avanzamento usano `\r`: vanno lette come righe.
async fn leggi(r: impl tokio::io::AsyncRead + Unpin, tx: tokio::sync::mpsc::UnboundedSender<String>) {
    let mut r = tokio::io::BufReader::new(r);
    let mut riga = vec![];
    loop {
        let (n, fine) = {
            let Ok(b) = r.fill_buf().await else { break };
            if b.is_empty() {
                break;
            }
            match b.iter().position(|c| *c == b'\n' || *c == b'\r') {
                Some(i) => {
                    riga.extend_from_slice(&b[..i]);
                    (i + 1, true)
                }
                None => {
                    riga.extend_from_slice(b);
                    (b.len(), riga.len() > 4000)
                }
            }
        };
        r.consume(n);
        if fine {
            let _ = tx.send(String::from_utf8_lossy(&riga).into_owned());
            riga.clear();
        }
    }
    if !riga.is_empty() {
        let _ = tx.send(String::from_utf8_lossy(&riga).into_owned());
    }
}

pub fn comando(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    let d = exe.parent().unwrap();
    c.current_dir(d).kill_on_drop(true).stdin(Stdio::null());
    #[cfg(unix)]
    c.env("LD_LIBRARY_PATH", d);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // niente finestra nera
    c
}

/// Stesso tipo di archivio, versione diversa.
fn stesso_genere(noto: &str, n: &str) -> bool {
    match noto.find("-bin-") {
        Some(i) => n.ends_with(&noto[i..]) && n.split('-').next() == noto.split('-').next() && n.matches("-bin-").count() == 1,
        None => n == noto,
    }
}

fn trova(d: &Path, nome: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(d).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(x) = trova(&p, nome) {
                return Some(x);
            }
        } else if e.file_name() == nome {
            return Some(p);
        }
    }
    None
}

fn estrai(a: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    if a.extension().is_some_and(|e| e == "zip") {
        zip::ZipArchive::new(std::fs::File::open(a)?)?.extract(dest)?;
    } else {
        tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(a)?)).unpack(dest)?;
    }
    Ok(())
}

/// Cerca su Hugging Face dimensione e impronta di un file scelto dall'amministratore.
pub async fn da_huggingface(http: &reqwest::Client, repo: &str, file: &str) -> Result<FileCat> {
    let ok = |s: &str| !s.contains("..") && !s.starts_with('/') && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-+/".contains(c));
    ensure!(ok(repo) && repo.matches('/').count() == 1 && ok(file) && !file.is_empty(), "nome del modello non valido");
    let info: Value = http.get(format!("https://huggingface.co/api/models/{repo}")).send().await?.error_for_status().context("modello non trovato")?.json().await?;
    let rev = info["sha"].as_str().unwrap_or("main").to_string();
    let dir = file.rsplit_once('/').map(|x| format!("/{}", x.0)).unwrap_or_default();
    let v: Value = http.get(format!("https://huggingface.co/api/models/{repo}/tree/{rev}{dir}")).send().await?.error_for_status()?.json().await?;
    let f = v.as_array().into_iter().flatten().find(|x| x["path"] == file).ok_or_else(|| anyhow!("file {file} non trovato in {repo}"))?;
    Ok(FileCat {
        nome: file.rsplit('/').next().unwrap().into(),
        opzione: String::new(),
        byte: f["size"].as_u64().unwrap_or(0),
        sha256: f["lfs"]["oid"].as_str().ok_or_else(|| anyhow!("il file non ha un'impronta verificabile"))?.into(),
        url: format!("https://huggingface.co/{repo}/resolve/{rev}/{file}"),
    })
}

/// Elenco dei file utilizzabili di un repository Hugging Face.
pub async fn elenco_huggingface(http: &reqwest::Client, repo: &str) -> Result<Value> {
    ensure!(repo.matches('/').count() == 1 && repo.chars().all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c)) && !repo.contains(".."), "scrivi il nome come autore/modello");
    let v: Value = http.get(format!("https://huggingface.co/api/models/{repo}/tree/main?recursive=true")).send().await?.error_for_status().context("modello non trovato")?.json().await?;
    Ok(json!(v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["path"].as_str().is_some_and(|p| p.ends_with(".gguf") || p.ends_with(".safetensors")) && x["lfs"].is_object())
        .map(|x| json!({"file": x["path"], "byte": x["size"]}))
        .collect::<Vec<_>>()))
}

pub fn impronta_file(b: &[u8]) -> String {
    sha256(b)
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn catalogo_valido() {
        let c: Catalogo = serde_json::from_str(include_str!("../catalogo.json")).unwrap();
        assert!(c.modelli.len() >= 10);
        for m in &c.modelli {
            assert!(nome_sicuro(&m.id));
            for f in &m.file {
                assert!(nome_sicuro(&f.nome) && f.sha256.len() == 64 && f.byte > 1000 && f.url.starts_with("https://"), "{f:?}");
            }
        }
        assert!(c.motori["llama"].file.contains_key("windows-x64"));
    }
    #[test]
    fn genere_archivi() {
        assert!(stesso_genere("llama-b1-bin-win-vulkan-x64.zip", "llama-b999-bin-win-vulkan-x64.zip"));
        assert!(!stesso_genere("llama-b1-bin-win-vulkan-x64.zip", "llama-b999-bin-win-cuda-13.5-x64.zip"));
        assert!(!stesso_genere("llama-b1-bin-ubuntu-x64.tar.gz", "llama-b9-bin-ubuntu-vulkan-x64.tar.gz"));
        assert!(stesso_genere("sd-master-abc-bin-win-vulkan-x64.zip", "sd-master-def-bin-win-vulkan-x64.zip"));
        assert!(!stesso_genere("llama-b1-bin-win-cpu-x64.zip", "cudart-llama-bin-win-cpu-x64.zip"));
    }
}
