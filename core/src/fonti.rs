//! Conoscenza: documenti dei progetti (ricerca locale), web, enciclopedia e articoli scientifici.
use crate::{adesso, casuale, db::Db};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{json, Value};
use std::io::{Cursor, Read};

pub const MAX_CARATTERI: usize = 4_000_000;

fn senza_tag(x: &str) -> String {
    let x = regex::Regex::new(r"(?is)<(script|style|head)\b.*?</(script|style|head)>").unwrap().replace_all(x, " ");
    let x = regex::Regex::new(r"(?i)</(p|div|tr|li|h\d|w:p|a:p)>|<br\s*/?>|<w:tab/>").unwrap().replace_all(&x, "\n");
    let x = regex::Regex::new(r"<[^>]*>").unwrap().replace_all(&x, "");
    entita(&x)
}
fn entita(x: &str) -> String {
    x.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&nbsp;", " ").replace("&amp;", "&")
}

/// Estrae il testo da un documento.
pub fn testo_da(nome: &str, dati: &[u8]) -> Result<String> {
    let est = nome.rsplit('.').next().unwrap_or("").to_lowercase();
    let da_zip = |filtro: &dyn Fn(&str) -> bool| -> Result<String> {
        let mut z = zip::ZipArchive::new(Cursor::new(dati))?;
        let mut nomi: Vec<String> = z.file_names().filter(|n| filtro(n)).map(String::from).collect();
        nomi.sort();
        let mut t = String::new();
        for n in nomi {
            let mut s = String::new();
            z.by_name(&n)?.take(60_000_000).read_to_string(&mut s)?;
            t += &senza_tag(&s);
            t += "\n\n";
        }
        Ok(t)
    };
    let t = match est.as_str() {
        "pdf" => {
            let d = dati.to_vec();
            // Un PDF malformato non deve fermare Nostra.
            match std::panic::catch_unwind(move || pdf_extract::extract_text_from_mem(&d)) {
                Ok(Ok(t)) => t,
                _ => bail!("non riesco a leggere questo PDF"),
            }
        }
        "docx" => da_zip(&|n| n == "word/document.xml" || n.starts_with("word/footnotes"))?,
        "pptx" => da_zip(&|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))?,
        "odt" | "odp" => da_zip(&|n| n == "content.xml")?,
        "epub" => da_zip(&|n| n.ends_with(".xhtml") || n.ends_with(".html") || n.ends_with(".htm"))?,
        "xlsx" | "xlsm" | "xls" | "ods" => {
            use calamine::Reader;
            let mut w = calamine::open_workbook_auto_from_rs(Cursor::new(dati.to_vec()))?;
            let mut t = String::new();
            for s in w.sheet_names() {
                t += &format!("Foglio: {s}\n");
                if let Ok(r) = w.worksheet_range(&s) {
                    let mut righe = r.rows();
                    let testa: Vec<String> = righe.next().map(|x| x.iter().map(|c| c.to_string()).collect()).unwrap_or_default();
                    t += &(testa.join(" | ") + "\n");
                    for x in righe {
                        // Ogni riga porta le intestazioni: così resta comprensibile da sola.
                        let c: Vec<String> = x.iter().enumerate().filter(|(_, c)| !c.to_string().is_empty()).map(|(i, c)| match testa.get(i).filter(|h| !h.is_empty()) {
                            Some(h) => format!("{h}: {c}"),
                            None => c.to_string(),
                        }).collect();
                        t += &(c.join("; ") + "\n");
                    }
                }
            }
            t
        }
        "html" | "htm" | "xml" => senza_tag(&String::from_utf8_lossy(dati)),
        _ => {
            ensure!(!dati.iter().take(4000).any(|b| *b == 0), "formato .{est} non supportato");
            String::from_utf8_lossy(dati).into_owned()
        }
    };
    let t = regex::Regex::new(r"[ \t\u{a0}]+").unwrap().replace_all(&t, " ");
    let t = regex::Regex::new(r"\n\s*\n\s*(\n\s*)+").unwrap().replace_all(&t, "\n\n").trim().to_string();
    ensure!(!t.is_empty(), "nel documento non c'è testo leggibile (forse è una scansione)");
    ensure!(t.len() <= MAX_CARATTERI, "documento troppo lungo");
    Ok(t)
}

/// Divide il testo in brani di circa 1200 caratteri, rispettando i paragrafi.
pub fn brani(t: &str) -> Vec<String> {
    let mut out = vec![];
    let mut b = String::new();
    for par in t.split('\n') {
        let par = par.trim();
        if par.is_empty() {
            continue;
        }
        let parole: Vec<char> = par.chars().collect();
        for pezzo in parole.chunks(1200) {
            let p: String = pezzo.iter().collect();
            if b.chars().count() + p.chars().count() > 1200 && !b.is_empty() {
                let coda: String = b.chars().rev().take(150).collect::<Vec<_>>().into_iter().rev().collect();
                out.push(std::mem::take(&mut b));
                b = coda + "\n";
            }
            b += &p;
            b.push('\n');
        }
    }
    if !b.trim().is_empty() {
        out.push(b);
    }
    out
}

pub fn aggiungi(db: &Db, prog: &str, nome: &str, tipo: &str, testo: &str) -> Result<String> {
    let id = casuale(8);
    let bb = brani(testo);
    db.insieme(|c| {
        let vecchi: Vec<String> = c.prepare("SELECT id FROM documenti WHERE progetto=? AND nome=?")?.query_map([prog, nome], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for v in vecchi {
            c.execute("DELETE FROM brani WHERE doc=?", [&v])?;
            c.execute("DELETE FROM documenti WHERE id=?", [&v])?;
        }
        c.execute("INSERT INTO documenti VALUES(?,?,?,?,?,?)", rusqlite::params![id, prog, nome, tipo, testo.chars().count() as i64, adesso()])?;
        let mut s = c.prepare("INSERT INTO brani(testo,doc,progetto) VALUES(?,?,?)")?;
        for b in &bb {
            s.execute([b.as_str(), &id, prog])?;
        }
        Ok(())
    })?;
    Ok(id)
}

const COMUNI: &str = " che con per una uno del della delle dei degli dal dalla nel nella sul sulla come cosa cose quale quali quanto quanta quando dove perche sono essere questo questa quello quella anche alla allo agli alle the and for with what which how are is does this that from can you mi si il lo la gli le un di da in su ho hai ha puoi posso dimmi vorrei ";

/// Ricerca locale: parole significative, tolleranti sulle desinenze.
pub fn cerca(db: &Db, prog: &str, domanda: &str, n: i64) -> Result<Vec<Value>> {
    let mut t: Vec<String> = vec![];
    for p in domanda.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        let k = p.chars().count();
        if k < 3 && !p.chars().any(|c| c.is_numeric()) || p.is_empty() || COMUNI.contains(&format!(" {p} ")) {
            continue;
        }
        let r: String = if k >= 6 { p.chars().take(k - 2).collect::<String>() } else if k >= 4 { p.chars().take(k - 1).collect() } else { p.into() };
        t.push(format!("\"{r}\"*"));
        if t.len() >= 24 {
            break;
        }
    }
    if t.is_empty() {
        return Ok(vec![]);
    }
    let q = t.join(" OR ");
    // Le risposte approvate passano davanti ai documenti.
    db.righe(
        "SELECT brani.testo AS testo, d.nome AS titolo, d.tipo AS tipo FROM brani JOIN documenti d ON d.id=brani.doc
         WHERE brani MATCH ? AND brani.progetto=? ORDER BY bm25(brani) * (CASE d.tipo WHEN 'risposta' THEN 2.0 ELSE 1.0 END) LIMIT ?",
        &[&q, &prog, &n],
    )
}

fn corto(s: &str, n: usize) -> String {
    let s = senza_tag(s).split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > n { s.chars().take(n).collect::<String>() + "…" } else { s }
}

type Url = reqwest::Url;
fn url(base: &str, q: &[(&str, &str)]) -> Result<Url> {
    Ok(Url::parse_with_params(base, q)?)
}
async fn json_da(h: &reqwest::Client, u: Url) -> Result<Value> {
    Ok(h.get(u).timeout(std::time::Duration::from_secs(20)).send().await?.error_for_status()?.json().await?)
}

async fn europepmc(h: &reqwest::Client, q: &str) -> Result<Vec<Value>> {
    let v = json_da(h, url("https://www.ebi.ac.uk/europepmc/webservices/rest/search", &[("query", q), ("format", "json"), ("resultType", "core"), ("pageSize", "5")])?).await?;
    Ok(v["resultList"]["result"].as_array().into_iter().flatten().map(|x| {
        let link = match x["doi"].as_str() {
            Some(d) => format!("https://doi.org/{d}"),
            None => format!("https://europepmc.org/article/{}/{}", x["source"].as_str().unwrap_or("MED"), x["id"].as_str().unwrap_or("")),
        };
        json!({"titolo": corto(x["title"].as_str().unwrap_or(""), 250), "url": link, "origine": "Europe PMC / PubMed",
               "testo": format!("{} ({}). {}", x["authorString"].as_str().unwrap_or(""), x["pubYear"].as_str().unwrap_or(""), corto(x["abstractText"].as_str().unwrap_or(""), 1100))})
    }).collect())
}
async fn crossref(h: &reqwest::Client, q: &str) -> Result<Vec<Value>> {
    let v = json_da(h, url("https://api.crossref.org/works", &[("query", q), ("rows", "4"), ("filter", "has-abstract:true"), ("select", "title,DOI,abstract,issued,container-title")])?).await?;
    Ok(v["message"]["items"].as_array().into_iter().flatten().map(|x| {
        json!({"titolo": corto(x["title"][0].as_str().unwrap_or(""), 250), "url": format!("https://doi.org/{}", x["DOI"].as_str().unwrap_or("")), "origine": "Crossref",
               "testo": format!("{} ({}). {}", x["container-title"][0].as_str().unwrap_or(""), x["issued"]["date-parts"][0][0], corto(x["abstract"].as_str().unwrap_or(""), 1100))})
    }).collect())
}
pub fn leggi_arxiv(x: &str) -> Vec<Value> {
    let campo = |e: &str, t: &str| e.split_once(&format!("<{t}>")).and_then(|r| r.1.split_once(&format!("</{t}>"))).map(|r| corto(r.0, 1200)).unwrap_or_default();
    x.split("<entry>").skip(1).map(|e| {
        json!({"titolo": campo(e, "title"), "url": campo(e, "id").replace("http://", "https://"), "origine": "arXiv",
               "testo": format!("({}) {}", campo(e, "published").chars().take(4).collect::<String>(), campo(e, "summary"))})
    }).collect()
}
async fn arxiv(h: &reqwest::Client, q: &str) -> Result<Vec<Value>> {
    let q = q.split_whitespace().map(|w| format!("all:{w}")).collect::<Vec<_>>().join(" AND ");
    let t = h.get(url("https://export.arxiv.org/api/query", &[("search_query", &q), ("max_results", "5"), ("sortBy", "relevance")])?).timeout(std::time::Duration::from_secs(20)).send().await?.error_for_status()?.text().await?;
    Ok(leggi_arxiv(&t))
}
async fn wikipedia(h: &reqwest::Client, lingua: &str, q: &str) -> Result<Vec<Value>> {
    let v = json_da(h, url(&format!("https://{lingua}.wikipedia.org/w/api.php"), &[("action", "query"), ("format", "json"), ("generator", "search"), ("gsrsearch", q), ("gsrlimit", "3"), ("prop", "extracts|info"), ("exintro", "1"), ("explaintext", "1"), ("inprop", "url"), ("exlimit", "3")])?).await?;
    Ok(v["query"]["pages"].as_object().into_iter().flatten().map(|(_, x)| json!({"titolo": x["title"], "url": x["fullurl"], "origine": "Wikipedia", "testo": corto(x["extract"].as_str().unwrap_or(""), 1200)})).collect())
}
async fn github(h: &reqwest::Client, q: &str) -> Result<Vec<Value>> {
    let v = json_da(h, url("https://api.github.com/search/repositories", &[("q", q), ("per_page", "4")])?).await?;
    Ok(v["items"].as_array().into_iter().flatten().map(|x| json!({"titolo": x["full_name"], "url": x["html_url"], "origine": "GitHub",
        "testo": format!("{} Linguaggio: {}. Stelle: {}. Licenza: {}.", x["description"].as_str().unwrap_or(""), x["language"].as_str().unwrap_or("-"), x["stargazers_count"], x["license"]["spdx_id"].as_str().unwrap_or("non indicata"))})).collect())
}
async fn searxng(h: &reqwest::Client, base: &str, q: &str) -> Result<Vec<Value>> {
    let v = json_da(h, url(&format!("{}/search", base.trim_end_matches('/')), &[("q", q), ("format", "json")])?).await?;
    Ok(v["results"].as_array().into_iter().flatten().take(6).map(|x| json!({"titolo": corto(x["title"].as_str().unwrap_or(""), 200), "url": x["url"], "origine": "Web", "testo": corto(x["content"].as_str().unwrap_or(""), 700)})).collect())
}

/// Titoli e riassunti da un flusso RSS.
pub fn leggi_rss(x: &str, origine: &str) -> Vec<Value> {
    let campo = |e: &str, t: &str| e.split_once(&format!("<{t}>")).or_else(|| e.split_once(&format!("<{t} ")).and_then(|r| r.1.split_once('>'))).and_then(|r| r.1.split_once(&format!("</{t}>"))).map(|r| r.0.replace("<![CDATA[", "").replace("]]>", "").trim().to_string()).unwrap_or_default();
    x.split("<item>").skip(1).take(6).map(|e| {
        let titolo = corto(&campo(e, "title"), 250);
        // Le descrizioni sono HTML codificato: si decodifica prima e si puliscono i tag dopo.
        let d = campo(e, "description").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").replace("&nbsp;", " ");
        json!({"titolo": titolo, "url": campo(e, "link").replace("&amp;", "&"), "origine": origine, "testo": format!("({}) {}. {}", campo(e, "pubDate"), titolo, corto(&d, 600))})
    }).collect()
}
async fn rss(h: &reqwest::Client, u: Url, origine: &str) -> Result<Vec<Value>> {
    Ok(leggi_rss(&h.get(u).timeout(std::time::Duration::from_secs(20)).send().await?.error_for_status()?.text().await?, origine))
}
async fn openalex(h: &reqwest::Client, q: &str) -> Result<Vec<Value>> {
    let v = json_da(h, url("https://api.openalex.org/works", &[("search", q), ("per-page", "5"), ("filter", "has_abstract:true")])?).await?;
    Ok(v["results"].as_array().into_iter().flatten().map(|x| {
        // Il riassunto arriva come elenco parola → posizioni.
        let mut p: Vec<(u64, &str)> = x["abstract_inverted_index"].as_object().into_iter().flatten().flat_map(|(w, k)| k.as_array().into_iter().flatten().filter_map(move |i| i.as_u64().map(|i| (i, w.as_str())))).collect();
        p.sort();
        let testo = p.iter().map(|y| y.1).collect::<Vec<_>>().join(" ");
        let libero = x["best_oa_location"]["pdf_url"].as_str().or(x["open_access"]["oa_url"].as_str());
        json!({"titolo": corto(x["display_name"].as_str().unwrap_or(""), 250), "url": libero.or(x["doi"].as_str()).or(x["id"].as_str()), "origine": if libero.is_some() { "OpenAlex, testo libero" } else { "OpenAlex" },
               "testo": format!("({}, {} citazioni) {}", x["publication_year"], x["cited_by_count"], corto(&testo, 1100))})
    }).collect())
}
async fn semantic_scholar(h: &reqwest::Client, q: &str) -> Result<Vec<Value>> {
    let v = json_da(h, url("https://api.semanticscholar.org/graph/v1/paper/search", &[("query", q), ("limit", "5"), ("fields", "title,abstract,year,url,openAccessPdf,citationCount")])?).await?;
    Ok(v["data"].as_array().into_iter().flatten().map(|x| {
        let pdf = x["openAccessPdf"]["url"].as_str().filter(|u| u.starts_with("http"));
        json!({"titolo": corto(x["title"].as_str().unwrap_or(""), 250), "url": pdf.or(x["url"].as_str()), "origine": "Semantic Scholar",
               "testo": x["abstract"].as_str().map(|a| format!("({}, {} citazioni) {}", x["year"], x["citationCount"], corto(a, 1100))).unwrap_or_default()})
    }).collect())
}
async fn doaj(h: &reqwest::Client, q: &str) -> Result<Vec<Value>> {
    let mut u = Url::parse("https://doaj.org/api/search/articles/")?;
    u.path_segments_mut().map_err(|_| anyhow::anyhow!("indirizzo"))?.pop_if_empty().push(q);
    u.query_pairs_mut().append_pair("pageSize", "4");
    let v = json_da(h, u).await?;
    Ok(v["results"].as_array().into_iter().flatten().map(|x| { let b = &x["bibjson"]; json!({"titolo": corto(b["title"].as_str().unwrap_or(""), 250), "url": b["link"][0]["url"], "origine": "DOAJ, accesso libero", "testo": format!("({}) {}", b["year"].as_str().unwrap_or(""), corto(b["abstract"].as_str().unwrap_or(""), 1100))}) }).collect())
}

/// Un indirizzo della rete di casa non va mai aperto per conto di un utente.
fn pubblico(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(a) => { let o = a.octets(); !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_multicast() || a.is_broadcast() || o[0] == 0 || o[0] >= 240 || (o[0] == 100 && (64..128).contains(&o[1])) || (o[0] == 198 && (o[1] == 18 || o[1] == 19))) }
        std::net::IpAddr::V6(a) => match a.to_ipv4() { Some(v) => pubblico(v.into()), None => { let s = a.segments()[0]; (0x2000..0x4000).contains(&s) && s != 0x2002 } },
    }
}
/// Legge una pagina o un PDF indicato dall'utente. Ogni passaggio controlla l'indirizzo e si collega proprio a quello controllato.
pub async fn pagina(indirizzo: &str) -> Result<Value> {
    use futures_util::StreamExt;
    let mut u = Url::parse(indirizzo)?;
    for _ in 0..5 {
        ensure!(["http", "https"].contains(&u.scheme()) && [None, Some(80), Some(443)].contains(&u.port()), "indirizzo non ammesso");
        let host = u.host_str().context("indirizzo non valido")?.trim_matches(['[', ']']).to_string();
        let ip: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), u.port_or_known_default().unwrap_or(443))).await?.collect();
        ensure!(!ip.is_empty() && ip.iter().all(|x| pubblico(x.ip())), "indirizzo non pubblico");
        let h = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).no_proxy().resolve_to_addrs(&host, &ip).user_agent("Nostra/0.1 (https://github.com/tachionx2/Nostra)").timeout(std::time::Duration::from_secs(30)).build()?;
        let r = h.get(u.clone()).send().await?;
        if r.status().is_redirection() {
            u = u.join(r.headers().get("location").and_then(|l| l.to_str().ok()).context("rinvio senza destinazione")?)?;
            continue;
        }
        let r = r.error_for_status()?;
        let tipo = r.headers().get("content-type").and_then(|x| x.to_str().ok()).unwrap_or("").to_lowercase();
        let nome = if tipo.contains("pdf") { "x.pdf" } else if tipo.contains("html") || tipo.contains("xml") { "x.html" } else if tipo.starts_with("text/") || tipo.contains("json") { "x.txt" } else { bail!("tipo di file non leggibile") };
        let (mut b, mut s) = (vec![], r.bytes_stream());
        while let Some(x) = s.next().await { b.extend_from_slice(&x?); ensure!(b.len() < 20_000_000, "pagina troppo grande"); }
        let titolo = String::from_utf8_lossy(&b[..b.len().min(200_000)]).split_once("<title").and_then(|x| x.1.split_once('>')).and_then(|x| x.1.split_once("</title>")).map(|x| corto(x.0, 200)).filter(|x| !x.is_empty()).unwrap_or(u.to_string());
        let t = tokio::task::spawn_blocking(move || testo_da(nome, &b)).await??;
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        ensure!(t.chars().count() > 40, "la pagina non contiene testo leggibile");
        return Ok(json!({"titolo": titolo, "url": u.to_string(), "origine": "Pagina indicata", "testo": t.chars().take(12000).collect::<String>(), "testo_intero": t.chars().take(400_000).collect::<String>()}));
    }
    bail!("troppi rinvii")
}

/// Cerca le copie gratuite e legali di un articolo (preprint, archivi aperti, copie depositate dagli autori) e legge la prima disponibile.
pub async fn da_doi(h: &reqwest::Client, doi: &str) -> Result<Value> {
    let d: String = doi.chars().map(|c| match c { '%' => "%25".into(), '#' => "%23".into(), '?' => "%3F".into(), c => c.to_string() }).collect();
    let (oa, s2, pm) = tokio::join!(
        async { json_da(h, Url::parse(&format!("https://api.openalex.org/works/doi:{d}"))?).await },
        async { json_da(h, Url::parse(&format!("https://api.semanticscholar.org/graph/v1/paper/DOI:{d}?fields=title,abstract,year,openAccessPdf,externalIds"))?).await },
        async { json_da(h, url("https://www.ebi.ac.uk/europepmc/webservices/rest/search", &[("query", &format!("DOI:\"{doi}\"")), ("format", "json"), ("resultType", "core"), ("pageSize", "1")])?).await }
    );
    ensure!(oa.is_ok() || s2.is_ok() || pm.is_ok(), "gli archivi non rispondono o il DOI non esiste");
    let (oa, s2, pm) = (oa.unwrap_or_default(), s2.unwrap_or_default(), pm.map(|v| v["resultList"]["result"][0].clone()).unwrap_or_default());
    let (titolo, riassunto, copie) = copie_libere(doi, &oa, &s2, &pm);
    ensure!(!titolo.is_empty() || !copie.is_empty(), "nessun articolo trovato con questo DOI");
    for u in copie.iter().take(5) {
        // Le pagine di presentazione sono corte: vale solo un testo vero.
        if let Ok(p) = pagina(u).await {
            let t = p["testo"].as_str().unwrap_or("");
            if t.chars().count() > 6000 { return Ok(json!({"titolo": titolo, "url": u, "origine": "Versione gratuita", "testo": t})) }
        }
    }
    Ok(match copie.first() {
        Some(u) => json!({"titolo": titolo, "url": u, "origine": "Versione gratuita, da aprire a mano", "testo": format!("Esiste una copia gratuita a questo indirizzo, ma non è stato possibile leggerla in automatico. Riassunto: {riassunto}")}),
        None => json!({"titolo": titolo, "url": format!("https://doi.org/{doi}"), "origine": "Solo riassunto", "testo": format!("Nessuna versione gratuita trovata: si può chiedere una copia agli autori o caricare il PDF ottenuto da una biblioteca. Riassunto: {riassunto}")}),
    })
}
pub fn copie_libere(doi: &str, oa: &Value, s2: &Value, pm: &Value) -> (String, String, Vec<String>) {
    let mut v: Vec<String> = vec![];
    let mut metti = |u: Option<String>| if let Some(u) = u { if u.starts_with("http") && !v.contains(&u) { v.push(u) } };
    let arxiv = s2["externalIds"]["ArXiv"].as_str().map(String::from).or_else(|| { let d = doi.to_lowercase(); d.strip_prefix("10.48550/arxiv.").map(String::from) });
    metti(arxiv.map(|a| format!("https://arxiv.org/pdf/{a}")));
    if pm["isOpenAccess"] == "Y" { metti(pm["pmcid"].as_str().map(|p| format!("https://www.ebi.ac.uk/europepmc/webservices/rest/{p}/fullTextXML"))); }
    let luoghi: Vec<&Value> = std::iter::once(&oa["best_oa_location"]).chain(oa["locations"].as_array().into_iter().flatten()).filter(|l| l["is_oa"] == true).collect();
    for l in &luoghi { metti(l["pdf_url"].as_str().map(String::from)); }
    metti(s2["openAccessPdf"]["url"].as_str().map(String::from));
    for l in &luoghi { metti(l["landing_page_url"].as_str().map(String::from)); }
    let titolo = [&oa["display_name"], &s2["title"], &pm["title"]].iter().find_map(|x| x.as_str()).unwrap_or("").to_string();
    let riassunto = [&s2["abstract"], &pm["abstractText"]].iter().find_map(|x| x.as_str()).unwrap_or("non disponibile");
    (corto(&titolo, 250), corto(riassunto, 2500), v)
}

/// Ricerca in rete. `quale`: "web" oppure "paper". Una fonte che non risponde non ferma le altre.
pub async fn in_rete(h: &reqwest::Client, quale: &str, originale: &str, inglese: &str, searx: Option<String>) -> (Vec<Value>, Vec<String>) {
    let mut out = vec![];
    let mut mute = vec![];
    let mut metti = |n: &str, r: Result<Vec<Value>>| match r {
        Ok(v) => out.push(v),
        Err(_) => mute.push(n.to_string()),
    };
    if quale == "paper" {
        let (a, b, c, d, e, f) = tokio::join!(europepmc(h, inglese), arxiv(h, inglese), crossref(h, inglese), openalex(h, inglese), semantic_scholar(h, inglese), doaj(h, inglese));
        metti("OpenAlex", d);
        metti("Europe PMC", a);
        metti("arXiv", b);
        metti("Crossref", c);
        metti("Semantic Scholar", e);
        metti("DOAJ", f);
    } else if quale == "notizie" {
        let t = crate::automatico::tema_notizie(originale);
        let recenti = format!("{t} when:3d");
        let zona = [("hl", "it"), ("gl", "IT"), ("ceid", "IT:it")];
        let g = if t.is_empty() { url("https://news.google.com/rss", &zona) } else { url("https://news.google.com/rss/search", &[&[("q", recenti.as_str())], &zona[..]].concat()) };
        let b = url("https://www.bing.com/news/search", &[("q", if t.is_empty() { "ultime notizie" } else { &t }), ("format", "rss"), ("setlang", "it"), ("cc", "it"), ("qft", "sortbydate=\"1\"")]);
        let (g, b) = tokio::join!(async { rss(h, g?, "Google News").await }, async { rss(h, b?, "Bing News").await });
        if let Some(s) = searx.filter(|s| !s.is_empty()) { metti("SearXNG", searxng(h, &s, originale).await); }
        metti("Bing News", b);
        metti("Google News", g);
    } else {
        let (a, b, c) = tokio::join!(wikipedia(h, "it", originale), wikipedia(h, "en", inglese), github(h, inglese));
        if let Some(s) = searx.filter(|s| !s.is_empty()) {
            metti("SearXNG", searxng(h, &s, originale).await);
        }
        metti("Wikipedia", a);
        metti("Wikipedia (inglese)", b);
        metti("GitHub", c);
    }
    // Alterna le fonti, così nessuna copre le altre; toglie i doppioni.
    let mut visti = std::collections::HashSet::new();
    let mut r = vec![];
    for i in 0..6 {
        for v in &out {
            if let Some(x) = v.get(i) {
                let u = x["url"].as_str().unwrap_or("").to_lowercase();
                if u.starts_with("http") && !x["testo"].as_str().unwrap_or("").trim().is_empty() && visti.insert(u) && r.len() < 9 {
                    r.push(x.clone());
                }
            }
        }
    }
    (r, mute)
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn versioni_gratuite() {
        let oa = json!({"display_name": "T", "best_oa_location": {"is_oa": true, "pdf_url": "https://a.it/x.pdf", "landing_page_url": "https://a.it/x"}, "locations": [{"is_oa": false, "pdf_url": "https://editore.it/chiuso.pdf"}, {"is_oa": true, "pdf_url": "https://a.it/x.pdf"}]});
        let (t, _, v) = copie_libere("10.1/x", &oa, &json!({"externalIds": {"ArXiv": "1234.5"}}), &json!({"isOpenAccess": "Y", "pmcid": "PMC1"}));
        assert_eq!(t, "T");
        assert_eq!(v, ["https://arxiv.org/pdf/1234.5", "https://www.ebi.ac.uk/europepmc/webservices/rest/PMC1/fullTextXML", "https://a.it/x.pdf", "https://a.it/x"]);
        assert!(copie_libere("10.1/x", &json!({}), &json!({}), &json!({})).2.is_empty());
        assert_eq!(copie_libere("10.48550/arXiv.1706.03762", &json!({}), &json!({}), &json!({})).2, ["https://arxiv.org/pdf/1706.03762"]);
    }
    #[test]
    fn rss_e_indirizzi() {
        let v = leggi_rss("<rss><item><title><![CDATA[Uno & due]]></title><link>https://a.it/x?a=1&amp;b=2</link><pubDate>Wed, 23 Dec</pubDate><description>&lt;a href=\"z\"&gt;Testo&lt;/a&gt;</description></item></rss>", "N");
        assert_eq!(v[0]["url"], "https://a.it/x?a=1&b=2");
        assert!(v[0]["testo"].as_str().unwrap().contains("Testo") && !v[0]["testo"].as_str().unwrap().contains("href"), "{v:?}");
        for x in ["127.0.0.1", "192.168.1.1", "10.0.0.1", "169.254.1.1", "100.64.0.1", "::1", "fe80::1", "fd00::1", "::ffff:192.168.1.1", "0.0.0.0"] { assert!(!pubblico(x.parse().unwrap()), "{x}"); }
        assert!(pubblico("1.1.1.1".parse().unwrap()) && pubblico("2606:4700::1111".parse().unwrap()));
    }
    #[tokio::test]
    async fn pagine_private_rifiutate() {
        for u in ["http://127.0.0.1/", "http://localhost/", "http://192.168.1.1/", "https://[::1]/", "file:///etc/passwd", "http://127.0.0.1:47801/"] { assert!(pagina(u).await.is_err(), "{u}"); }
    }
    #[test]
    fn documenti_e_ricerca() {
        let d = std::env::temp_dir().join(format!("nostra-{}", casuale(4)));
        std::fs::create_dir_all(&d).unwrap();
        let db = Db::apri(&d.join("x.db")).unwrap();
        db.fai("INSERT INTO utenti(id,nome,ruolo,creato) VALUES('u','U','proprietario',0)", &[]).unwrap();
        for p in ["p", "altro"] {
            db.fai("INSERT INTO progetti(id,utente,nome,creato) VALUES(?,'u','P',0)", &[&p]).unwrap();
        }
        aggiungi(&db, "p", "garanzia.txt", "documento", "La garanzia dei prodotti dura 24 mesi dalla consegna.\n\nLe spedizioni partono il lunedì.").unwrap();
        aggiungi(&db, "altro", "segreto.txt", "documento", "La garanzia segreta dura 99 mesi.").unwrap();
        let r = cerca(&db, "p", "Quanto durano le garanzie?", 5).unwrap();
        assert_eq!(r.len(), 1);
        assert!(r[0]["testo"].as_str().unwrap().contains("24 mesi"));
        assert!(cerca(&db, "p", "ricetta tiramisu", 5).unwrap().is_empty());
        assert!(cerca(&db, "p", "\" OR * NEAR(", 5).unwrap().is_empty());
        // ricaricare un documento sostituisce il precedente
        aggiungi(&db, "p", "garanzia.txt", "documento", "La garanzia dura 36 mesi.").unwrap();
        let r = cerca(&db, "p", "garanzia", 5).unwrap();
        assert!(r.len() == 1 && r[0]["testo"].as_str().unwrap().contains("36"));
    }
    #[test]
    fn brani_e_formati() {
        let b = brani(&"parola ".repeat(2000));
        assert!(b.len() > 8 && b.iter().all(|x| x.chars().count() < 1500));
        assert_eq!(testo_da("a.html", b"<head><title>x</title></head><p>Ciao&nbsp;<b>mondo</b></p>").unwrap(), "Ciao mondo");
        assert!(testo_da("a.bin", &[0, 1, 2]).is_err());
        assert!(testo_da("a.pdf", b"non un pdf").is_err());
        let e = leggi_arxiv("<feed><entry><id>http://arxiv.org/abs/1</id><published>2024-01-01</published><title>T\n uno</title><summary>S &lt;x</summary></entry></feed>");
        assert_eq!(e[0]["titolo"], "T uno");
    }
}
