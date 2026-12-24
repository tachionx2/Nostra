//! Progetti di codice: file, GitHub (con build APK) e Netlify.
use crate::{adesso, db::Db};
use anyhow::{bail, ensure, Context, Result};
use base64::Engine;
use serde_json::{json, Value};
use std::io::Write;

pub const GUIDA: &str = "\nQuesto è un progetto di programmazione. Quando crei o modifichi un file scrivi SEMPRE una riga `### FILE: percorso/nome.ext` seguita subito da un blocco di codice con il contenuto COMPLETO del file, senza parti omesse. Non riscrivere i file che non cambiano. Dopo i file spiega in poche righe cosa hai fatto e come provarlo. Non inserire mai password, chiavi o token nel codice.";
pub const GUIDA_WEB: &str = "\nL'app gira in una pagina web isolata: metti tutto in index.html (più eventuali file .js e .css accanto), senza librerie da internet. Per i giochi usa canvas o WebGL, comandi a tocco E da tastiera, e adatta la grafica allo schermo del telefono.";
pub const GUIDA_MUSICA: &str = "\nQuesto è un progetto musicale. Scrivi un solo file `brano.json` (sempre completo) con questa forma: {\"titolo\": \"…\", \"bpm\": 110, \"tempo\": \"4/4\", \"tracce\": [{\"nome\": \"Melodia\", \"strumento\": \"pianoforte\", \"volume\": 0.8, \"note\": [[\"C4\", 1], [\"E4 G4\", 0.5], [\"-\", 1]]}], \"parole\": \"testo facoltativo della canzone\"}. Ogni nota è [altezza, durata in battiti]: 1 è un quarto, 0.5 un ottavo, 2 una minima; \"-\" è una pausa; più altezze separate da spazio formano un accordo; un terzo numero facoltativo da 1 a 127 è l'intensità. Altezze in notazione C4, F#3, Bb2 (C4 è il do centrale). In ogni traccia le note si susseguono una dopo l'altra: per farle suonare insieme usa tracce diverse o accordi. Strumenti: pianoforte, piano elettrico, organo, chitarra, chitarra elettrica, basso, contrabbasso, violino, violoncello, archi, arpa, coro, tromba, trombone, sax, clarinetto, flauto, vibrafono, marimba, campane, synth, lead, pad, batteria. Altri strumenti: timpani, pizzicato, sezione fiati, organo hammond, chitarra jazz, sax tenore, flauto di pan, banjo, mandolino, sitar, steel drum, kalimba. Per la batteria le altezze sono cassa, rullante, charleston, aperto, tom, piatto, ride, clap, rim shot, spazzole, e per le percussioni conga, bongo, timbales, clave, guiro, maracas, cowbell, agogo, triangolo, tamburello. Per jazz, blues e swing aggiungi al brano \"swing\": 0.66, che ritarda gli ottavi in levare. Rispetta i tratti del genere richiesto: tempo, metro, ritmo della batteria e del basso, armonia e strumenti tipici (per esempio bossa nova: 4/4 lento, chitarra classica sincopata, rim shot; salsa: clave 2-3, conga, piano a montuno, basso anticipato; valzer: 3/4; barocco: contrappunto, clavicembalo, basso continuo; blues: 12 battute su I, IV e V con settime; colonna sonora epica: ottoni, archi, timpani). Puoi scrivere nello stile di un genere, di un'epoca o di un compositore, ma con melodie nuove: non riprodurre melodie di brani esistenti protetti da diritto d'autore. Tutte le tracce devono durare lo stesso numero di battiti, multiplo della battuta: conta i battiti di ogni traccia prima di rispondere. Componi con criterio: tonalità e progressione di accordi dichiarate, melodia cantabile con frasi e ripetizioni, basso sulle fondamentali, forma chiara (per esempio intro, strofa, ritornello). Il brano si ascolta e si scarica come MIDI e WAV: non descrivere suoni che il file non contiene.";
pub const GUIDA_CAD: &str = "\nQuesto è un progetto CAD parametrico. Scrivi un solo file `modello.js` che definisce `const defaultParams = {...}` (misure in millimetri, nomi chiari) e `function main(replicad, params)` che restituisce una forma solida. Usa solo l'API di replicad ricevuta come argomento: `const { draw, drawRoundedRectangle, drawCircle, makeCylinder, makeBaseBox } = replicad;` poi `.sketchOnPlane(\"XY\", quota)`, `.extrude(h)`, `.revolve()`, `.cut(altro)`, `.fuse(altro)`, `.fillet(r, e => e.inDirection(\"Z\"))`, `.chamfer(d)`, `.translate(x,y,z)`. `makeCylinder(raggio, altezza, [x,y,z], [0,0,1])`. Non usare import né export. Indica sempre le misure principali e le tolleranze da verificare.";
pub const GUIDA_ANDROID: &str = "\nE' un'app Android in Kotlin già configurata (Gradle Kotlin DSL, un modulo `app`, build automatica su GitHub). Modifica soprattutto app/src/main/java/ e app/src/main/res/. Non cambiare i file di Gradle o il flusso di build se non è indispensabile.";

pub fn percorso_valido(p: &str) -> bool {
    !p.is_empty() && p.len() < 200 && !p.starts_with(['/', '\\', '~']) && !p.contains(['\\', ':', '\0', '\n'])
        && p.split('/').all(|x| !x.is_empty() && x != "." && x != ".." && x != ".git")
}

/// Estrae i file dalla risposta del modello.
pub fn estrai(t: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut righe = t.lines();
    while let Some(r) = righe.next() {
        let Some(p) = r.trim().trim_start_matches(['#', '*', ' ']).strip_prefix("FILE:") else { continue };
        let p = p.trim().trim_matches(['`', '*', ' ']).to_string();
        // il blocco deve cominciare entro due righe
        let mut recinto = None;
        for r in righe.by_ref().take(3) {
            let s = r.trim_start();
            if s.starts_with("```") {
                recinto = Some(s.chars().take_while(|c| *c == '`').count());
                break;
            }
        }
        let Some(n) = recinto else { continue };
        let mut corpo = String::new();
        let mut chiuso = false;
        for r in righe.by_ref() {
            let s = r.trim();
            if s.len() >= n && s.chars().all(|c| c == '`') {
                chiuso = true;
                break;
            }
            corpo += r;
            corpo.push('\n');
        }
        // un file tagliato a metà non deve sostituire quello buono
        if chiuso && percorso_valido(&p) {
            out.retain(|x| x.0 != p);
            out.push((p, corpo));
        }
    }
    out
}

pub fn salva(db: &Db, prog: &str, file: &[(String, String)]) -> Result<()> {
    db.insieme(|c| {
        for (p, t) in file {
            ensure!(percorso_valido(p), "percorso non valido: {p}");
            c.execute("INSERT INTO sorgenti VALUES(?,?,?,?) ON CONFLICT(progetto,percorso) DO UPDATE SET testo=excluded.testo, aggiornato=excluded.aggiornato", rusqlite::params![prog, p, t, adesso()])?;
        }
        Ok(())
    })
}

pub fn contesto(db: &Db, prog: &str, max: usize) -> Result<String> {
    let v = db.righe("SELECT percorso, testo FROM sorgenti WHERE progetto=? ORDER BY aggiornato DESC", &[&prog])?;
    if v.is_empty() {
        return Ok(String::new());
    }
    let mut t = String::from("\n\nFile del progetto:\n");
    let mut altri = vec![];
    for x in &v {
        let (p, c) = (x["percorso"].as_str().unwrap(), x["testo"].as_str().unwrap());
        if t.len() + c.len() < max {
            t += &format!("### FILE: {p}\n````\n{c}\n````\n");
        } else {
            altri.push(p);
        }
    }
    if !altri.is_empty() {
        t += &format!("Altri file (contenuto non mostrato): {}\n", altri.join(", "));
    }
    Ok(t)
}

pub fn zip_di(db: &Db, prog: &str) -> Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let v = db.righe("SELECT percorso, testo FROM sorgenti WHERE progetto=? ORDER BY percorso", &[&prog])?;
    ensure!(!v.is_empty(), "il progetto non ha ancora file");
    for x in v {
        z.start_file(x["percorso"].as_str().unwrap(), zip::write::SimpleFileOptions::default())?;
        z.write_all(x["testo"].as_str().unwrap().as_bytes())?;
    }
    Ok(z.finish()?.into_inner())
}

pub fn scheletro_android(nome: &str, id: &str) -> Vec<(String, String)> {
    let pulito: String = nome.chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).collect();
    let pulito = if pulito.trim().is_empty() { "App" } else { pulito.trim() };
    let pac = format!("nostra.app.p{id}");
    let f = |s: &str| s.replace("@NOME@", pulito).replace("@PAC@", &pac);
    vec![
        ("settings.gradle.kts".into(), f(include_str!("../modelli/android/settings.gradle.kts"))),
        ("build.gradle.kts".into(), f(include_str!("../modelli/android/build.gradle.kts"))),
        ("gradle.properties".into(), f(include_str!("../modelli/android/gradle.properties"))),
        ("app/build.gradle.kts".into(), f(include_str!("../modelli/android/app.gradle.kts"))),
        ("app/src/main/AndroidManifest.xml".into(), f(include_str!("../modelli/android/AndroidManifest.xml"))),
        ("app/src/main/res/values/strings.xml".into(), f(include_str!("../modelli/android/strings.xml"))),
        (format!("app/src/main/java/{}/MainActivity.kt", pac.replace('.', "/")), f(include_str!("../modelli/android/MainActivity.kt"))),
        (".github/workflows/apk.yml".into(), f(include_str!("../modelli/android/apk.yml"))),
        (".gitignore".into(), "build/\n.gradle/\nlocal.properties\n*.keystore\n*.jks\n".into()),
    ]
}

pub struct GitHub<'a> {
    pub http: &'a reqwest::Client,
    pub token: String,
}
impl GitHub<'_> {
    async fn api(&self, m: reqwest::Method, p: &str, corpo: Option<Value>) -> Result<(u16, Value)> {
        let mut r = self.http.request(m, format!("https://api.github.com{p}")).bearer_auth(&self.token).header("Accept", "application/vnd.github+json");
        if let Some(c) = corpo {
            r = r.json(&c);
        }
        let r = r.send().await?;
        let s = r.status().as_u16();
        let t = r.text().await?;
        Ok((s, serde_json::from_str(&t).unwrap_or(Value::Null)))
    }
    async fn ok(&self, m: reqwest::Method, p: &str, corpo: Option<Value>) -> Result<Value> {
        let (s, v) = self.api(m, p, corpo).await?;
        ensure!(s < 300, "GitHub ha risposto {s}: {}", v["message"].as_str().unwrap_or("errore"));
        Ok(v)
    }

    /// Pubblica i file in un solo commit. Crea il repository se manca.
    pub async fn pubblica(&self, repo: &str, privato: bool, messaggio: &str, file: &[(String, String)]) -> Result<Value> {
        use reqwest::Method as M;
        let nome_ok = |s: &str| !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        ensure!(nome_ok(repo), "nome del repository non valido: usa lettere, numeri e trattini");
        let io = self.ok(M::GET, "/user", None).await.context("token GitHub non valido")?;
        let base = format!("/repos/{}/{repo}", io["login"].as_str().unwrap_or(""));
        let (s, mut r) = self.api(M::GET, &base, None).await?;
        if s == 404 {
            r = self.ok(M::POST, "/user/repos", Some(json!({"name": repo, "private": privato, "auto_init": true, "description": "Creato con Nostra"}))).await?;
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        } else {
            ensure!(s < 300, "GitHub ha risposto {s}");
        }
        let ramo = r["default_branch"].as_str().unwrap_or("main").to_string();
        let (s, rif) = self.api(M::GET, &format!("{base}/git/ref/heads/{ramo}"), None).await?;
        ensure!(s == 200, "il repository è vuoto: aggiungi un README su GitHub e riprova");
        let padre = rif["object"]["sha"].as_str().unwrap_or("").to_string();
        let c = self.ok(M::GET, &format!("{base}/git/commits/{padre}"), None).await?;
        let albero: Vec<Value> = file.iter().map(|(p, t)| json!({"path": p, "mode": "100644", "type": "blob", "content": t})).collect();
        let t = self.ok(M::POST, &format!("{base}/git/trees"), Some(json!({"base_tree": c["tree"]["sha"], "tree": albero}))).await?;
        if t["sha"] == c["tree"]["sha"] {
            return Ok(json!({"url": r["html_url"], "commit": padre, "invariato": true, "repo": r["full_name"]}));
        }
        let n = self.ok(M::POST, &format!("{base}/git/commits"), Some(json!({"message": messaggio, "tree": t["sha"], "parents": [padre]}))).await?;
        self.ok(M::PATCH, &format!("{base}/git/refs/heads/{ramo}"), Some(json!({"sha": n["sha"], "force": false}))).await?;
        Ok(json!({"url": r["html_url"], "commit": n["sha"], "repo": r["full_name"]}))
    }

    /// Stato dell'ultima build; se è fallita riporta la parte utile del registro.
    pub async fn stato(&self, repo: &str) -> Result<Value> {
        use reqwest::Method as M;
        let r = self.ok(M::GET, &format!("/repos/{repo}/actions/runs?per_page=1"), None).await?;
        let x = &r["workflow_runs"][0];
        if x.is_null() {
            return Ok(json!({"stato": "nessuna"}));
        }
        let mut out = json!({"stato": x["status"], "esito": x["conclusion"], "url": x["html_url"], "commit": x["head_sha"]});
        if x["conclusion"] == "failure" {
            let j = self.ok(M::GET, &format!("/repos/{repo}/actions/runs/{}/jobs", x["id"]), None).await?;
            if let Some(f) = j["jobs"].as_array().into_iter().flatten().find(|j| j["conclusion"] == "failure") {
                let l = self.http.get(format!("https://api.github.com/repos/{repo}/actions/jobs/{}/logs", f["id"])).bearer_auth(&self.token).send().await?.text().await.unwrap_or_default();
                out["errori"] = errori_utili(&l).into();
            }
        }
        let (s, rel) = self.api(M::GET, &format!("/repos/{repo}/releases/tags/ultima"), None).await?;
        if s == 200 {
            out["file"] = rel["assets"].as_array().into_iter().flatten().map(|a| json!({"nome": a["name"], "url": a["browser_download_url"], "byte": a["size"], "data": a["updated_at"]})).collect::<Vec<_>>().into();
            if let Some(a) = rel["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(".apk"))) {
                out["apk"] = a["browser_download_url"].clone();
                out["apk_data"] = a["updated_at"].clone();
            }
        }
        Ok(out)
    }
}

pub fn errori_utili(l: &str) -> String {
    let r: Vec<&str> = l.lines().map(|x| x.split_once("Z ").map(|y| y.1).unwrap_or(x)).collect();
    let mut v: Vec<&str> = r.iter().copied().filter(|x| { let x = x.trim_start(); x.starts_with("e: ") || x.contains("error:") || x.contains(": error ") || x.contains("Error: ") || x.contains("ERROR: ") || x.contains("What went wrong") || x.starts_with("> ") && !x.starts_with("> Task") || x.contains("##[error]") }).take(40).collect();
    if v.is_empty() {
        v = r[r.len().saturating_sub(40)..].to_vec();
    }
    v.join("\n").chars().take(6000).collect()
}

pub async fn netlify(http: &reqwest::Client, token: &str, sito: Option<String>, dati: Vec<u8>) -> Result<Value> {
    let id = match sito {
        Some(s) => s,
        None => {
            let r = http.post("https://api.netlify.com/api/v1/sites").bearer_auth(token).json(&json!({})).send().await?;
            ensure!(r.status().is_success(), "Netlify ha risposto {}: controlla il token", r.status());
            r.json::<Value>().await?["id"].as_str().context("sito non creato")?.to_string()
        }
    };
    let r = http.post(format!("https://api.netlify.com/api/v1/sites/{id}/deploys")).bearer_auth(token).header("Content-Type", "application/zip").body(dati).send().await?;
    if !r.status().is_success() {
        bail!("Netlify ha risposto {}", r.status());
    }
    let v: Value = r.json().await?;
    Ok(json!({"sito": id, "url": v["ssl_url"], "stato": v["state"]}))
}

pub fn b64(d: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(d)
}
pub fn da_b64(s: &str) -> Result<Vec<u8>> {
    Ok(base64::engine::general_purpose::STANDARD.decode(s.trim()).context("dati non validi")?)
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn estrazione() {
        let t = "Ecco:\n### FILE: src/a.js\n```js\nlet x = 1;\n```\ntesto\n**FILE: `index.html`**\n\n```html\n<p>\n```\n### FILE: ../../etc/x\n```\nno\n```\n### FILE: tagliato.js\n```js\nlet y";
        let f = estrai(t);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0], ("src/a.js".into(), "let x = 1;\n".into()));
        assert_eq!(f[1].0, "index.html");
        let m = estrai("### FILE: README.md\n````md\n```sh\nls\n```\n````\n");
        assert_eq!(m[0].1, "```sh\nls\n```\n");
    }
    #[test]
    fn percorsi() {
        for p in ["/a", "a/../b", "C:/x", "a\\b", ".git/config", "a//b", ""] {
            assert!(!percorso_valido(p), "{p}");
        }
        assert!(percorso_valido(".github/workflows/apk.yml"));
        for (p, t) in scheletro_android("La mia <App>", "ab12") {
            assert!(percorso_valido(&p) && !t.contains("@PAC@") && !t.contains("@NOME@"));
        }
    }
}
