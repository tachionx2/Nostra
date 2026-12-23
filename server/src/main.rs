//! Nostra Server: il cervello sul PC. Si controlla dal browser del PC o dal telefono.
#![cfg_attr(windows, windows_subsystem = "windows")]
use anyhow::{Context, Result};
use axum::{
    body::{Body, Bytes},
    extract::State,
    http::{header, HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use nostra_core::{casuale, rete, segreti, Cervello, Esito, Opzioni};
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::Arc, time::Duration};
use tokio_stream::StreamExt;

#[derive(rust_embed::RustEmbed)]
#[folder = "../web"]
#[exclude = "py/prova*"]
struct Pagine;

struct App { c: Arc<Cervello>, gettone: String, porta: u16, fine: tokio::sync::Notify }

fn cartella() -> PathBuf {
    if let Some(d) = std::env::var_os("NOSTRA_DIR") { return d.into() }
    #[cfg(windows)]
    if let Some(d) = std::env::var_os("LOCALAPPDATA") { return Path::new(&d).join("Nostra") }
    Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(".nostra")
}

fn main() {
    let dir = cartella();
    let _ = std::fs::create_dir_all(&dir);
    let r = tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(Into::into).and_then(|rt| rt.block_on(corri(&dir)));
    if let Err(e) = r {
        let _ = std::fs::write(dir.join("errore.txt"), format!("{e:#}"));
        eprintln!("Nostra: {e:#}");
        #[cfg(windows)]
        let _ = std::process::Command::new("notepad").arg(dir.join("errore.txt")).spawn();
        std::process::exit(1);
    }
}

async fn corri(dir: &Path) -> Result<()> {
    let porta: u16 = std::env::var("NOSTRA_PORTA").ok().and_then(|p| p.parse().ok()).unwrap_or(47801);
    let in_silenzio = std::env::args().any(|a| a == "--in-silenzio");
    let fg = dir.join("gettone");
    let gettone = match std::fs::read_to_string(&fg) { Ok(t) if t.len() == 48 => t, _ => { let t = casuale(24); std::fs::write(&fg, &t)?; t } };
    let pagina = format!("http://127.0.0.1:{porta}/#g={gettone}");
    let Ok(ascolto) = tokio::net::TcpListener::bind(("127.0.0.1", porta)).await else {
        // Gia' aperta: si mostra la finestra di quella in funzione.
        if !in_silenzio { apri_browser(&pagina); }
        return Ok(());
    };
    let nome = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "Il mio PC".into());
    let c = Cervello::avvia(Opzioni { dir: dir.into(), nome, telefono: false, motore_fisso: std::env::var_os("NOSTRA_MOTORE").map(Into::into) }).context("apertura dei dati")?;
    let fk = dir.join("identita.chiave");
    let chiave: [u8; 32] = if fk.exists() {
        // Se la chiave non si legge ci si ferma: crearne una nuova scollegherebbe tutti i telefoni.
        segreti::leggi(&fk).ok().and_then(|k| k.try_into().ok()).context("non riesco a leggere identita.chiave (e' stata copiata da un altro PC?)")?
    } else {
        let mut k = [0u8; 32];
        for (i, b) in k.iter_mut().enumerate() { *b = u8::from_str_radix(&casuale(32)[i * 2..i * 2 + 2], 16)?; }
        segreti::salva(&fk, &k)?;
        k
    };
    tokio::spawn(collegamento(c.clone(), chiave));
    let app = Arc::new(App { c, gettone, porta, fine: Default::default() });
    let r = Router::new().route("/api", post(api)).fallback(get(statico)).layer(axum::extract::DefaultBodyLimit::max(16_000_000)).with_state(app.clone());
    if !in_silenzio { apri_browser(&pagina); }
    println!("Nostra e' attiva: {pagina}");
    tokio::select! {
        x = axum::serve(ascolto, r) => x?,
        _ = app.fine.notified() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    app.c.motori.spegni().await;
    Ok(())
}

/// Tiene aperto il collegamento con i telefoni; si riapre se cambiano le impostazioni o cade la rete.
async fn collegamento(c: Arc<Cervello>, chiave: [u8; 32]) {
    let leggi = |c: &Cervello| (c.db.impostazione("rete").unwrap_or("pubblica".into()), c.db.impostazione("relay").filter(|r| !r.is_empty()));
    loop {
        let (modo, relay) = leggi(&c);
        match rete::apri(&chiave, &modo, relay.as_deref(), Some(rete::PORTA)).await {
            Ok(ep) => {
                let s = tokio::spawn(rete::servi(ep.clone(), c.clone()));
                while !s.is_finished() && leggi(&c) == (modo.clone(), relay.clone()) {
                    *c.rete.write().unwrap() = rete::recapito(&ep, &modo, relay.as_deref());
                    tokio::time::sleep(Duration::from_secs(3)).await;
                }
                ep.close().await;
            }
            Err(e) => {
                *c.rete.write().unwrap() = json!({"errore": format!("{e:#}")});
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        }
    }
}

fn apri_browser(u: &str) {
    if std::env::var_os("NOSTRA_SENZA_BROWSER").is_some() { return }
    #[cfg(windows)]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", u]).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(u).stderr(std::process::Stdio::null()).spawn();
}

async fn statico(uri: Uri) -> Response {
    let p = uri.path().trim_start_matches('/');
    let p = if p.is_empty() { "index.html" } else { p };
    let Some(f) = Pagine::get(p) else { return StatusCode::NOT_FOUND.into_response() };
    let tipo = match p.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8", "js" | "mjs" => "text/javascript; charset=utf-8", "css" => "text/css; charset=utf-8", "json" => "application/json",
        "wasm" => "application/wasm", "svg" => "image/svg+xml", "png" => "image/png", "woff2" => "font/woff2", "py" => "text/plain; charset=utf-8", _ => "application/octet-stream",
    };
    // Le librerie sono pubbliche: i laboratori isolati (senza origine) devono poterle leggere.
    ([(header::CONTENT_TYPE, tipo), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"), (header::CACHE_CONTROL, "no-cache"), (header::X_CONTENT_TYPE_OPTIONS, "nosniff"), (header::REFERRER_POLICY, "no-referrer")], f.data.into_owned()).into_response()
}

async fn api(State(a): State<Arc<App>>, h: HeaderMap, corpo: Bytes) -> Response {
    // Solo la finestra di Nostra conosce il gettone; il controllo su Host ferma i siti che fingono di essere locali.
    let host = h.get(header::HOST).and_then(|x| x.to_str().ok()).unwrap_or("");
    let g = h.get("x-nostra").and_then(|x| x.to_str().ok()).unwrap_or("");
    if (host != format!("127.0.0.1:{}", a.porta) && host != format!("localhost:{}", a.porta)) || !uguali(g, &a.gettone) { return StatusCode::FORBIDDEN.into_response() }
    let e = async {
        let r: Value = serde_json::from_slice(&corpo).context("richiesta non valida")?;
        match r["op"].as_str() {
            Some("chiudi") => { let a = a.clone(); tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(300)).await; a.fine.notify_one() }); Ok(Esito::Uno(json!({"ok": true}))) }
            Some("avvio_automatico") => Ok(Esito::Uno(json!({"attivo": automatico(r["attivo"].as_bool())?}))),
            _ => a.c.esegui(&a.c.proprietario()?, r).await,
        }
    }.await;
    let tipo = [(header::CONTENT_TYPE, "application/x-ndjson")];
    match e {
        Ok(Esito::Uno(v)) => (tipo, format!("{v}\n")).into_response(),
        Ok(Esito::Flusso(f)) => (tipo, Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(f).map(|v| Ok::<_, std::convert::Infallible>(format!("{v}\n"))))).into_response(),
        Err(e) => (tipo, format!("{}\n", json!({"errore": format!("{e:#}")}))).into_response(),
    }
}
fn uguali(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (p, q)| x | (p ^ q)) == 0 }

/// Avvio insieme a Windows (solo per l'utente corrente).
#[cfg(windows)]
fn automatico(v: Option<bool>) -> Result<bool> {
    use std::os::windows::process::CommandExt;
    const K: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let reg = |a: &[&str]| -> Result<bool> { Ok(std::process::Command::new("reg").args(a).creation_flags(0x0800_0000).output()?.status.success()) };
    match v {
        Some(true) => { let exe = format!("\"{}\" --in-silenzio", std::env::current_exe()?.display()); reg(&["add", K, "/v", "Nostra", "/t", "REG_SZ", "/d", &exe, "/f"])?; }
        Some(false) => { reg(&["delete", K, "/v", "Nostra", "/f"])?; }
        None => {}
    }
    reg(&["query", K, "/v", "Nostra"])
}
#[cfg(not(windows))]
fn automatico(_: Option<bool>) -> Result<bool> { Ok(false) }
