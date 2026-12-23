//! Collegamento proprio di Nostra: diretto e cifrato tra dispositivi, senza account.
use crate::{Cervello, Esito};
use anyhow::{anyhow, bail, ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use iroh::{
    endpoint::{presets, Connection, RecvStream, SendStream},
    Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey, TransportAddr,
};
use serde_json::{json, Value};
use std::{collections::HashMap, net::SocketAddr, sync::Arc, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

pub const ALPN: &[u8] = b"nostra/1";
pub const PORTA: u16 = 47800;
const MAX_RICHIESTA: u64 = 12_000_000;

/// `modo`: "pubblica" (ripetitori iroh come aiuto), "propria" (solo il tuo ripetitore), "diretta" (nessuno).
pub async fn apri(chiave: &[u8; 32], modo: &str, relay: Option<&str>, porta: Option<u16>) -> Result<Endpoint> {
    let mut b = match modo {
        "propria" => {
            let u: RelayUrl = relay.unwrap_or("").parse().context("indirizzo del ripetitore non valido")?;
            Endpoint::builder(presets::Minimal).relay_mode(RelayMode::custom([u]))
        }
        "diretta" => Endpoint::builder(presets::Minimal).relay_mode(RelayMode::Disabled),
        _ => Endpoint::builder(presets::N0),
    }
    .secret_key(SecretKey::from_bytes(chiave));
    if let Some(p) = porta {
        b = b.alpns(vec![ALPN.to_vec()]);
        // Porta fissa: permette di aprirla sul router e di ritrovarsi in casa senza internet.
        if std::net::UdpSocket::bind(("0.0.0.0", p)).is_ok() {
            b = b.bind_addr(SocketAddr::from(([0, 0, 0, 0], p))).map_err(|e| anyhow!("{e}"))?;
        }
    }
    b.bind().await.map_err(|e| anyhow!("rete non disponibile: {e}"))
}

/// Indirizzo da mostrare agli altri dispositivi.
pub fn recapito(ep: &Endpoint, modo: &str, relay: Option<&str>) -> Value {
    let a = ep.addr();
    let mut ip: Vec<TransportAddr> = a.ip_addrs().filter(|x| !x.ip().is_loopback() && !x.ip().is_unspecified()).map(|x| TransportAddr::Ip(*x)).collect();
    ip.sort_by_key(|x| matches!(x, TransportAddr::Ip(i) if i.is_ipv6()));
    ip.truncate(6);
    let mut b = EndpointAddr::from_parts(a.id, ip);
    for u in a.relay_urls() { b = b.with_relay_url(u.clone()); }
    json!({"a": b, "m": modo, "r": relay})
}

/// Il contenuto del codice QR.
pub fn biglietto(rete: &Value, codice: &str, nome: &str) -> Result<String> {
    ensure!(rete.get("a").is_some(), "la rete non e' ancora pronta: riprova tra qualche secondo");
    let v = json!({"a": rete["a"], "m": rete["m"], "r": rete["r"], "c": codice, "n": nome});
    Ok(format!("nostra://abbina?d={}", URL_SAFE_NO_PAD.encode(v.to_string())))
}
pub fn leggi_biglietto(l: &str) -> Result<Value> {
    let d = l.trim().split_once("abbina?d=").ok_or_else(|| anyhow!("questo non e' un codice di Nostra"))?.1;
    let v: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(d.trim()).context("codice incompleto")?).context("codice non valido")?;
    let _: EndpointAddr = serde_json::from_value(v["a"].clone()).context("codice non valido")?;
    Ok(v)
}

// ---------- lato server ----------
pub async fn servi(ep: Endpoint, c: Arc<Cervello>) {
    // Al massimo 200 collegamenti insieme: protegge il PC da un'inondazione di richieste.
    let posti = Arc::new(tokio::sync::Semaphore::new(200));
    while let Some(i) = ep.accept().await {
        let Ok(p) = posti.clone().try_acquire_owned() else { i.refuse(); continue };
        let c = c.clone();
        tokio::spawn(async move {
            let _p = p;
            if let Ok(Ok(con)) = tokio::time::timeout(Duration::from_secs(20), i).await { connessione(con, c).await; }
        });
    }
}
async fn connessione(con: Connection, c: Arc<Cervello>) {
    let id = con.remote_id().to_string();
    let mut esp = c.espulsi.subscribe();
    loop {
        tokio::select! {
            x = con.accept_bi() => {
                let Ok((tx, rx)) = x else { break };
                let (c, id) = (c.clone(), id.clone());
                tokio::spawn(async move { let _ = richiesta(tx, rx, c, id).await; });
            }
            e = esp.recv() => if e.is_ok_and(|e| e == id) { con.close(1u32.into(), b"revocato"); break },
        }
    }
}
async fn richiesta(mut tx: SendStream, rx: RecvStream, c: Arc<Cervello>, id: String) -> Result<()> {
    let chi = c.riconosci(&id)?;
    // Chi non e' abbinato puo' mandare solo il codice: bastano pochi byte.
    let max = if chi.is_some() { MAX_RICHIESTA } else { 4096 };
    let mut b = vec![];
    tokio::time::timeout(Duration::from_secs(120), rx.take(max + 1).read_to_end(&mut b)).await??;
    let esito = async {
        ensure!(b.len() as u64 <= max, "richiesta troppo grande");
        let r: Value = serde_json::from_slice(&b).context("richiesta non valida")?;
        match (&chi, r["op"].as_str()) {
            (_, Some("abbina")) => c.abbina(&id, &r).map(Esito::Uno),
            (Some(chi), _) => c.esegui(chi, r).await,
            _ => bail!("dispositivo non autorizzato"),
        }
    }.await;
    match esito {
        Ok(Esito::Uno(v)) => tx.write_all(format!("{v}\n").as_bytes()).await?,
        Ok(Esito::Flusso(mut f)) => while let Some(v) = f.recv().await { tx.write_all(format!("{v}\n").as_bytes()).await?; },
        Err(e) => tx.write_all(format!("{}\n", json!({"errore": format!("{e:#}")})).as_bytes()).await?,
    }
    tx.finish()?;
    let _ = tx.stopped().await;
    Ok(())
}

// ---------- lato telefono ----------
pub struct Cliente { ep: Endpoint, con: tokio::sync::Mutex<HashMap<EndpointId, Connection>> }
impl Cliente {
    pub fn nuovo(ep: Endpoint) -> Self { Self { ep, con: Default::default() } }
    async fn collega(&self, a: &EndpointAddr) -> Result<Connection> {
        let mut g = self.con.lock().await;
        if let Some(c) = g.get(&a.id).filter(|c| c.close_reason().is_none()) { return Ok(c.clone()) }
        let c = tokio::time::timeout(Duration::from_secs(25), self.ep.connect(a.clone(), ALPN)).await.map_err(|_| anyhow!("il PC non risponde: controlla che sia acceso e che Nostra sia aperta"))?.map_err(|e| anyhow!("non riesco a raggiungere il PC ({e})"))?;
        g.insert(a.id, c.clone());
        Ok(c)
    }
    async fn dimentica(&self, id: &EndpointId) { if let Some(c) = self.con.lock().await.remove(id) { c.close(0u32.into(), b""); } }

    /// Manda una richiesta; le risposte arrivano una per riga.
    pub async fn chiedi(&self, a: &EndpointAddr, r: &str) -> Result<Risposte> {
        for prova in 0..2 {
            let c = self.collega(a).await?;
            let e: Result<Risposte> = async {
                let (mut tx, rx) = tokio::time::timeout(Duration::from_secs(10), c.open_bi()).await??;
                tx.write_all(r.as_bytes()).await?;
                tx.finish()?;
                Ok(Risposte(BufReader::new(rx).lines()))
            }.await;
            match e {
                Ok(x) => return Ok(x),
                // Il collegamento salvato era caduto (cambio di rete): se ne apre uno nuovo.
                Err(_) if prova == 0 => self.dimentica(&a.id).await,
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
    /// "diretto" se i dati non passano da un ripetitore.
    pub async fn percorso(&self, a: &EndpointAddr) -> String {
        let g = self.con.lock().await;
        match g.get(&a.id) {
            Some(c) if c.close_reason().is_none() => if c.paths().iter().any(|p| p.is_selected() && p.is_ip()) { "diretto" } else { "ripetitore" },
            _ => "scollegato",
        }.into()
    }
}
pub struct Risposte(tokio::io::Lines<BufReader<RecvStream>>);
impl Risposte {
    pub async fn prossima(&mut self) -> Result<Option<String>> { Ok(self.0.next_line().await?) }
}

/// Pacchetto di risveglio per un PC sospeso nella stessa rete.
pub fn risveglia(mac: &str) -> Result<()> {
    let b: Vec<u8> = mac.split([':', '-']).map(|x| u8::from_str_radix(x, 16)).collect::<Result<_, _>>().context("indirizzo MAC non valido")?;
    ensure!(b.len() == 6, "indirizzo MAC non valido");
    let mut p = vec![0xff; 6];
    for _ in 0..16 { p.extend_from_slice(&b); }
    let s = std::net::UdpSocket::bind("0.0.0.0:0")?;
    s.set_broadcast(true)?;
    for porta in [9, 7] { s.send_to(&p, ("255.255.255.255", porta))?; }
    Ok(())
}
