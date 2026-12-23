//! Conoscenza: documenti dei progetti (ricerca locale), web, enciclopedia e articoli scientifici.
use crate::{adesso, casuale, db::Db};
use anyhow::{bail, ensure, Result};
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
                        // Ogni riga porta le intestazioni: cosi' resta comprensibile da sola.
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
    ensure!(!t.is_empty(), "nel documento non c'e' testo leggibile (forse e' una scansione)");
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

/// Ricerca in rete. `quale`: "web" oppure "paper". Una fonte che non risponde non ferma le altre.
pub async fn in_rete(h: &reqwest::Client, quale: &str, originale: &str, inglese: &str, searx: Option<String>) -> (Vec<Value>, Vec<String>) {
    let mut out = vec![];
    let mut mute = vec![];
    let mut metti = |n: &str, r: Result<Vec<Value>>| match r {
        Ok(v) => out.push(v),
        Err(_) => mute.push(n.to_string()),
    };
    if quale == "paper" {
        let (a, b, c) = tokio::join!(europepmc(h, inglese), arxiv(h, inglese), crossref(h, inglese));
        metti("Europe PMC", a);
        metti("arXiv", b);
        metti("Crossref", c);
    } else {
        let (a, b, c) = tokio::join!(wikipedia(h, "it", originale), wikipedia(h, "en", inglese), github(h, inglese));
        if let Some(s) = searx.filter(|s| !s.is_empty()) {
            metti("SearXNG", searxng(h, &s, originale).await);
        }
        metti("Wikipedia", a);
        metti("Wikipedia (inglese)", b);
        metti("GitHub", c);
    }
    // Alterna le fonti, cosi' nessuna copre le altre; toglie i doppioni.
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
    fn documenti_e_ricerca() {
        let d = std::env::temp_dir().join(format!("nostra-{}", casuale(4)));
        std::fs::create_dir_all(&d).unwrap();
        let db = Db::apri(&d.join("x.db")).unwrap();
        db.fai("INSERT INTO utenti(id,nome,ruolo,creato) VALUES('u','U','proprietario',0)", &[]).unwrap();
        for p in ["p", "altro"] {
            db.fai("INSERT INTO progetti(id,utente,nome,creato) VALUES(?,'u','P',0)", &[&p]).unwrap();
        }
        aggiungi(&db, "p", "garanzia.txt", "documento", "La garanzia dei prodotti dura 24 mesi dalla consegna.\n\nLe spedizioni partono il lunedi'.").unwrap();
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
        assert!(testo_da("a.pdf", b"non e' un pdf").is_err());
        let e = leggi_arxiv("<feed><entry><id>http://arxiv.org/abs/1</id><published>2024-01-01</published><title>T\n uno</title><summary>S &lt;x</summary></entry></feed>");
        assert_eq!(e[0]["titolo"], "T uno");
    }
}
