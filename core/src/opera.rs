//! Opere lunghe: libri, trattati e traduzioni intere, scritti in autonomia un pezzo alla volta.
//! Ogni pezzo viene controllato (lunghezza, ripetizioni, coerenza con il resto) e, se serve, riscritto.
//! Il lavoro è salvato a ogni passo: dopo un'interruzione basta scrivere "continua".
use super::*;

/// Parole di una sezione: abbastanza corta da restare nel contesto di un modello piccolo.
const SEZIONE: usize = 650;
const PAROLE_PAGINA: usize = 300;

pub(super) fn parole(t: &str) -> usize { t.split_whitespace().count() }

/// Il testo richiesto, in pagine (0 se la richiesta non è un'opera lunga).
pub fn pagine_chieste(t: &str) -> usize {
    let t: String = t.to_lowercase().chars().take(800).collect();
    let re = |p: &str| regex::Regex::new(p).unwrap();
    let num = |p: &str| re(p).captures(&t).and_then(|c| c[1].replace(['.', ' '], "").parse::<usize>().ok()).unwrap_or(0);
    let pagine = num(r"(\d[\d.]{0,5})\s*(?:pagine|pagina|pages|cartelle|páginas|seiten)").max(num(r"(\d[\d. ]{0,7})\s*(?:parole|words|palabras)") / PAROLE_PAGINA).max(num(r"(\d{1,3})\s*(?:capitoli|chapters|capítulos)") * 8);
    let scrivi = re(r"\b(scriv\w*|redig\w*|compon\w*|crea\w*|genera\w*|prepara\w*|fammi|voglio|vorrei|write|draft|produci)\b").is_match(&t);
    let genere = re(r"\b(libro|romanzo|trattato|manuale|saggio|tesi|e-?book|novel|book|treatise|handbook|monografia|dispensa|raccolta di racconti|biografia|guida completa|textbook|corso completo)\b").is_match(&t);
    if !scrivi { return 0 }
    if pagine >= 10 { return pagine.min(1500) }
    // "un racconto di due pagine" resta una risposta normale.
    if genere && pagine == 0 { return if re(r"\b(romanzo|novel|trattato|treatise|tesi|textbook)\b").is_match(&t) { 80 } else { 40 } }
    0
}

fn narrativa(t: &str) -> bool {
    regex::Regex::new(r"(?i)\b(romanzo|racconto|racconti|novel|fiaba|favola|storia|thriller|fantasy|giallo|fantascienza|fiction|narrativa|avventura)\b").unwrap().is_match(t)
}

/// Toglie le frasi di cortesia che i modelli mettono prima del testo, e un titolo ripetuto.
pub(super) fn pulisci(t: &str, titolo: &str) -> String {
    let mut r: Vec<&str> = t.trim().lines().collect();
    let meta = regex::Regex::new(r"(?i)^(ecco|certo|certamente|va bene|ok|sure|here is|here's|of course|voici|aquí)\b.{0,160}[:.!]$").unwrap();
    while let Some(l) = r.first().copied() {
        let p = l.trim().trim_start_matches('#').trim().trim_matches('*').trim();
        if l.trim().is_empty() || meta.is_match(l.trim()) || (!titolo.is_empty() && (p.eq_ignore_ascii_case(titolo.trim()) || (l.trim_start().starts_with('#') && r.len() > 1))) { r.remove(0); } else { break }
    }
    r.join("\n").trim().to_string()
}

/// Taglia all'ultima frase completa: serve quando il modello è arrivato al limite a metà frase.
pub(super) fn frase_intera(t: &str) -> String {
    let t = t.trim_end();
    if t.ends_with(['.', '!', '?', '»', '"', '”', ':', '…', '。', '`', '|', ')']) { return t.to_string() }
    match t.rfind(['.', '!', '?', '。', '\n']) { Some(i) if i > t.len() / 2 => t[..i + t[i..].chars().next().map_or(1, char::len_utf8)].trim_end().to_string(), _ => t.to_string() }
}

/// Un modello che si incanta ripete le stesse righe: lo si riconosce dalle frasi uguali.
pub(super) fn ripetitivo(t: &str) -> bool {
    let fr: Vec<String> = t.split(['.', '\n', '!', '?']).map(|x| x.trim().to_lowercase()).filter(|x| x.chars().count() > 25).collect();
    if fr.len() < 6 { return false }
    let unici: std::collections::HashSet<&String> = fr.iter().collect();
    unici.len() * 100 / fr.len() < 70
}

/// I numeri di un testo, senza separatori: una traduzione fedele li conserva.
fn numeri(t: &str) -> std::collections::HashSet<String> {
    regex::Regex::new(r"\d[\d.,]*\d|\d").unwrap().find_iter(t).map(|m| m.as_str().replace(['.', ','], "")).filter(|x| x.len() > 1).collect()
}

/// Controlli di una traduzione che non richiedono il modello. Restituisce il difetto trovato.
pub(super) fn difetto_traduzione(orig: &str, trad: &str) -> Option<&'static str> {
    let (a, b) = (orig.trim(), trad.trim());
    if b.is_empty() { return Some("vuota") }
    // Tra scritture diverse (per esempio italiano e cinese) la lunghezza non è confrontabile.
    let altra = |t: &str| t.chars().filter(|c| c.is_alphabetic() && (*c as u32) >= 0x250).take(10).count() == 10;
    if !altra(a) && !altra(b) {
        let (x, y) = (a.chars().count() as f32, b.chars().count() as f32);
        if x > 200.0 && (y < x * 0.45 || y > x * 2.4) { return Some("lunghezza molto diversa dall'originale") }
    }
    if a.chars().count() > 120 && a == b { return Some("identica all'originale") }
    let (na, nb) = (numeri(a), numeri(b));
    if na.len() >= 3 && na.iter().filter(|x| !nb.contains(*x)).count() * 4 > na.len() { return Some("mancano dei numeri") }
    if ripetitivo(b) && !ripetitivo(a) { return Some("frasi ripetute") }
    None
}

/// Divide un testo in blocchi di circa `max` caratteri, senza spezzare i paragrafi (se possibile).
pub(super) fn blocchi(t: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut ora = String::new();
    let spingi = |ora: &mut String, out: &mut Vec<String>| { if !ora.trim().is_empty() { out.push(std::mem::take(ora).trim().to_string()) } else { ora.clear() } };
    for p in t.replace("\r\n", "\n").split("\n\n") {
        let p = p.trim_matches('\n');
        if p.trim().is_empty() { continue }
        if ora.len() + p.len() > max && !ora.is_empty() { spingi(&mut ora, &mut out); }
        if p.len() > max {
            // Un paragrafo enorme: si divide alle frasi.
            for f in p.split_inclusive(['.', '!', '?', '\n', '。']) {
                if ora.len() + f.len() > max && !ora.is_empty() { spingi(&mut ora, &mut out); }
                if f.len() > max * 2 { for c in f.chars().collect::<Vec<_>>().chunks(max / 2) { out.push(c.iter().collect()) } } else { ora.push_str(f); }
            }
        } else {
            if !ora.is_empty() { ora.push_str("\n\n"); }
            ora.push_str(p);
        }
    }
    spingi(&mut ora, &mut out);
    out
}

pub(super) fn campo<'a>(t: &'a str, nome: &str) -> &'a str {
    t.lines().find_map(|l| { let l = l.trim().trim_start_matches(['*', '#', ' ']); let (k, v) = l.split_once(':')?; k.trim().trim_matches('*').eq_ignore_ascii_case(nome).then(|| v.trim().trim_matches('*').trim()) }).unwrap_or("")
}

/// Le righe "1. Titolo :: contenuto" di un piano.
pub(super) fn voci(t: &str) -> Vec<(String, String)> {
    let re = regex::Regex::new(r"(?i)^\s*(?:[-*]\s*)?(?:\*\*)?(?:capitolo|chapter|sezione|section|parte|part)?\s*\d{1,3}\s*[.):\-]\s*(.+)$").unwrap();
    t.lines().filter_map(|l| {
        let c = re.captures(l)?;
        let x = c[1].replace("**", "");
        let (a, b) = x.split_once("::").or_else(|| x.split_once(" — ")).or_else(|| x.split_once(" - ")).or_else(|| x.split_once(": ")).unwrap_or((&x, ""));
        let a = a.trim().trim_matches(['"', '«', '»', ':']).trim();
        (!a.is_empty()).then(|| (a.chars().take(140).collect(), b.trim().chars().take(600).collect()))
    }).collect()
}

pub(super) struct Penna<'a> { pub(super) mo: Motore, pub(super) m: &'a Modello, pub(super) v: &'a Arc<Vivo> }

impl Cervello {
    /// Una risposta del modello. Con `mostra` il testo scorre sullo schermo mentre viene scritto.
    /// Restituisce il testo e se è stato troncato dal limite di lunghezza.
    pub(super) async fn penna(&self, p: &Penna<'_>, sis: &str, utente: &str, max: u32, temp: f32, mostra: bool) -> Result<(String, bool)> {
        let mut attese = [20u64, 60, 180, 600].into_iter();
        loop {
            let mut c = json!({"messages": [{"role": "system", "content": sis}, {"role": "user", "content": utente}], "stream": true, "temperature": temp, "max_tokens": max});
            match &p.mo.remoto {
                Some(x) => { c["model"] = x.as_str().into(); c.as_object_mut().unwrap().remove("max_tokens"); }
                None => { c["chat_template_kwargs"] = json!({"enable_thinking": false}); }
            }
            let ris = tokio::select! { x = p.mo.chiedi(&self.http).json(&c).send() => x, _ = p.v.ferma.notified() => bail!("interrotto") };
            let ris = match ris {
                Ok(x) if x.status().is_success() => x,
                // I servizi gratuiti in rete limitano le richieste al minuto: si aspetta e si riprova.
                Ok(x) if p.mo.remoto.is_some() && [429, 500, 502, 503, 529].contains(&x.status().as_u16()) => {
                    let Some(s) = attese.next() else { bail!("{}", errore_rete(x.status().as_u16(), "")) };
                    p.v.di(json!({"stato": format!("il servizio in rete chiede una pausa: riprendo tra {s} secondi")}));
                    tokio::select! { _ = tokio::time::sleep(Duration::from_secs(s)) => continue, _ = p.v.ferma.notified() => bail!("interrotto") }
                }
                Ok(x) => { let st = x.status().as_u16(); let t = x.text().await.unwrap_or_default(); bail!("il modello ha risposto con un errore ({st}): {}", t.chars().take(200).collect::<String>()) }
                Err(e) => {
                    let Some(s) = attese.next().filter(|_| p.mo.remoto.is_some()) else { return Err(e.into()) };
                    tokio::select! { _ = tokio::time::sleep(Duration::from_secs(s)) => continue, _ = p.v.ferma.notified() => bail!("interrotto") }
                }
            };
            let mut st = ris.bytes_stream();
            let (mut buf, mut t, mut troncato): (Vec<u8>, String, bool) = (vec![], String::new(), false);
            'fuori: loop {
                let b = tokio::select! {
                    x = st.next() => match x { Some(b) => b.context("il motore si è interrotto")?, None => break },
                    _ = p.v.ferma.notified() => bail!("interrotto"),
                    _ = tokio::time::sleep(Duration::from_secs(300)), if p.m.remoto.is_some() => bail!("il servizio in rete non risponde più"),
                };
                buf.extend_from_slice(&b);
                while let Some(i) = buf.iter().position(|c| *c == b'\n') {
                    let l: Vec<u8> = buf.drain(..=i).collect();
                    let l = String::from_utf8_lossy(&l);
                    let Some(d) = l.trim().strip_prefix("data:") else { continue };
                    if d.trim() == "[DONE]" { break 'fuori }
                    let j: Value = serde_json::from_str(d).unwrap_or(Value::Null);
                    ensure!(j.get("error").is_none(), "errore del modello: {}", j["error"]["message"].as_str().unwrap_or(""));
                    let c = &j["choices"][0];
                    if let Some(x) = c["delta"]["content"].as_str().filter(|x| !x.is_empty()) {
                        t.push_str(x);
                        if mostra { p.v.testo.lock().unwrap().push_str(x); p.v.di(json!({"d": x})); }
                    }
                    if c["finish_reason"] == "length" { troncato = true; }
                }
            }
            // Senza limite imposto, un servizio in rete può dilungarsi: si considera troncato solo se lo dice lui.
            return Ok((t.trim().to_string(), troncato));
        }
    }

    pub(super) fn mostra(&self, v: &Arc<Vivo>, testa: &str) {
        *v.testo.lock().unwrap() = testa.to_string();
        v.di(json!({"testo": testa}));
    }

    /// Salva lo stato dell'opera: il piano con i riassunti e, a parte, i pezzi già scritti.
    fn opera_salva(&self, id: &str, piano: &Value, stato: &str) -> Result<()> {
        self.db.fai("UPDATE opere SET piano=?, stato=?, titolo=? WHERE id=?", &[&piano.to_string(), &stato, &s(piano, "titolo"), &id]).map(|_| ())
    }

    /// L'opera lasciata a metà in questa chat, se la richiesta è di continuare.
    pub(super) fn opera_sospesa(&self, conv: &str, testo: &str) -> Option<Value> {
        let t = testo.trim().to_lowercase();
        if t.chars().count() > 60 || !regex::Regex::new(r"^(continua|riprendi|prosegui|vai avanti|avanti|continue|resume|go on|finisci)\b").unwrap().is_match(&t) { return None }
        self.db.riga("SELECT * FROM opere WHERE conv=? AND stato='in_corso' ORDER BY creato DESC LIMIT 1", &[&conv]).ok().flatten()
    }

    /// Scrive un libro intero. `ripresa` è l'opera da continuare.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn opera_libro(self: &Arc<Self>, chi: &Chi, conv: &str, testo: &str, m: &Modello, mo: Motore, v: &Arc<Vivo>, istruzioni: &str, materiale: &str, ripresa: Option<Value>) -> Result<()> {
        let p = Penna { mo, m, v };
        let (id, mut piano) = match ripresa {
            Some(o) => (s(&o, "id").to_string(), serde_json::from_str::<Value>(s(&o, "piano")).context("opera rovinata")?),
            None => {
                let pagine = pagine_chieste(testo).max(10);
                // La lingua si decide dalla richiesta, senza chiederla al modello: i modelli piccoli la sbagliano.
                let voluta = crate::lingua::chiesta(testo).or_else(|| crate::lingua::rileva(testo));
                let tot = pagine * PAROLE_PAGINA;
                let n_cap = (tot / 3000).clamp(3, 60);
                let per_cap = (tot / n_cap).max(SEZIONE);
                v.di(json!({"stato": "preparo l'indice dell'opera"}));
                let sis = "You plan long written works. Reply ONLY in the requested format, with no comments. Write titles and descriptions in the language the work must be written in (the language of the request, unless it asks for another one).".to_string();
                let chiedi = format!("Request:\n{}\n{}{}\nPlan a work of about {pagine} pages in exactly {n_cap} chapters.{} Format:\nTITLE: <title of the work>\nLANGUAGE: <language of the work>\nSTYLE: <genre, tone, voice and tense or technical level, audience; 2-3 sentences>\nFACTS:\n- <what must stay consistent everywhere: characters with name, age and traits; places; terminology; notation; thesis. 6 to 12 lines>\nCHAPTERS:\n1. <chapter title> :: <what happens or what it explains, 1-2 sentences>\n2. ...",
                    testo.chars().take(3000).collect::<String>(),
                    if istruzioni.is_empty() { String::new() } else { format!("\nProject instructions:\n{}\n", istruzioni.chars().take(1500).collect::<String>()) },
                    if materiale.is_empty() { String::new() } else { format!("\nSource material to use:\n{}\n", materiale.chars().take(6000).collect::<String>()) },
                    voluta.map(|l| format!(" The work must be written in {l}: write the title, the style, the facts and every chapter line in {l}.")).unwrap_or_default());
                let mut cap = vec![];
                let mut t = String::new();
                for giro in 0..3 {
                    t = self.penna(&p, &sis, &chiedi, 2600, if giro == 0 { 0.5 } else { 0.8 }, false).await?.0;
                    cap = voci(t.split_once("CHAPTERS").map(|x| x.1).unwrap_or(&t));
                    // Un indice nella lingua sbagliata si rifà subito.
                    let scritta = crate::lingua::rileva(&cap.iter().map(|c| format!("{}. {}.", c.0, c.1)).collect::<Vec<_>>().join(" "));
                    if cap.len() >= 3.min(n_cap) && (giro == 2 || voluta.is_none() || scritta.is_none() || scritta == voluta) { break }
                }
                ensure!(cap.len() >= 2, "il modello non è riuscito a preparare l'indice: riprova o scegli un modello più capace");
                // Il modello a volte propone più capitoli del richiesto: l'opera verrebbe molto più lunga di quanto chiesto.
                cap.truncate(n_cap);
                let fatti: Vec<&str> = t.split_once("FACTS").map(|x| x.1).unwrap_or("").split("CHAPTERS").next().unwrap_or("").lines().map(|l| l.trim().trim_start_matches(':').trim()).filter(|l| l.starts_with(['-', '*', '•']) && l.len() > 3).take(14).collect();
                let titolo = Some(campo(&t, "TITLE")).filter(|x| !x.is_empty()).map(|x| x.trim_matches(['"', '«', '»']).to_string()).unwrap_or_else(|| automatico::nome_progetto(testo));
                let piano = json!({"tipo": "libro", "richiesta": testo.chars().take(3000).collect::<String>(), "titolo": titolo, "lingua": voluta.unwrap_or(campo(&t, "LANGUAGE")), "stile": campo(&t, "STYLE"), "fatti": fatti.join("\n"),
                    "narrativa": narrativa(testo), "per_capitolo": per_cap, "istruzioni": istruzioni.chars().take(1500).collect::<String>(), "materiale": materiale.chars().take(4000).collect::<String>(),
                    "capitoli": cap.iter().map(|(a, b)| json!({"titolo": a, "cosa": b})).collect::<Vec<_>>(), "riassunto": "", "coda": "", "fatti_n": 0, "riscritti": 0, "controlli": 0});
                let id = casuale(8);
                self.db.fai("INSERT INTO opere(id,conv,utente,titolo,tipo,piano,stato,creato) VALUES(?,?,?,?,?,?,'in_corso',?)", &[&id, &conv, &chi.id, &titolo, &"libro", &piano.to_string(), &adesso()])?;
                (id, piano)
            }
        };
        let cap: Vec<(String, String)> = piano["capitoli"].as_array().unwrap().iter().map(|c| (s(c, "titolo").to_string(), s(c, "cosa").to_string())).collect();
        let (titolo, lingua, narr, per_cap) = (s(&piano, "titolo").to_string(), s(&piano, "lingua").to_string(), piano["narrativa"] == true, piano["per_capitolo"].as_u64().unwrap_or(3000) as usize);
        let indice = cap.iter().enumerate().map(|(i, c)| format!("{}. {}", i + 1, c.0)).collect::<Vec<_>>().join("\n");
        let base = format!("TITLE: {titolo}\nSTYLE: {}\nFACTS THAT MUST STAY CONSISTENT:\n{}\n{}", s(&piano, "stile"), s(&piano, "fatti"), if s(&piano, "materiale").is_empty() { String::new() } else { format!("SOURCE MATERIAL:\n{}\n", s(&piano, "materiale")) });
        let sis = format!("You are the author of a long work, written one section at a time. Write in {}. Output ONLY the text of the requested section: no title, no preface, no summary, no notes to the reader, no \"in the next section\". Do not end the work unless told it is the last section. Stay consistent with the facts and with what was already written.{}{}",
            if lingua.is_empty() { "the language of the request" } else { &lingua },
            if narr { " Show scenes with action and dialogue; do not summarise." } else { " Be precise and complete: definitions, explanations, examples; use LaTeX between $ for formulas and Markdown tables or lists where useful." },
            if s(&piano, "istruzioni").is_empty() { String::new() } else { format!("\nProject instructions: {}", s(&piano, "istruzioni")) });

        let fatte: Vec<Value> = self.db.righe("SELECT capitolo, n FROM opera_parti WHERE opera=?", &[&id])?;
        let fatta = |c: usize, n: usize| fatte.iter().any(|x| x["capitolo"] == c as i64 && x["n"] == n as i64);
        let mut scritte: usize = self.db.riga("SELECT coalesce(sum(parole),0) AS p FROM opera_parti WHERE opera=?", &[&id])?.unwrap()["p"].as_u64().unwrap_or(0) as usize;
        for (ic, (ct, cc)) in cap.iter().enumerate() {
            // Le sezioni del capitolo si decidono quando ci si arriva, sapendo cosa è già successo.
            let chiave = format!("sezioni_{ic}");
            if piano.get(&chiave).is_none() {
                let n = (per_cap / SEZIONE).clamp(1, 8);
                v.di(json!({"stato": format!("capitolo {} di {}: preparo le sezioni", ic + 1, cap.len())}));
                let mut sz = vec![];
                if n > 1 {
                    let q = format!("{base}\nCHAPTERS:\n{indice}\n\nSUMMARY SO FAR:\n{}\n\nDivide chapter {} \"{ct}\" ({cc}) into exactly {n} consecutive sections that do not overlap. Reply only with lines in this format, in the language of the work:\n1. <section title> :: <precisely what this section contains, 1-2 sentences>",
                        if s(&piano, "riassunto").is_empty() { "(nothing yet: this is the beginning)" } else { s(&piano, "riassunto") }, ic + 1);
                    sz = voci(&self.penna(&p, "You plan the sections of a chapter. Reply only in the requested format.", &q, 900, 0.4, false).await?.0);
                    sz.truncate(n + 2);
                }
                if sz.is_empty() { sz = (0..n).map(|i| (if n == 1 { ct.clone() } else { format!("{ct} ({}/{n})", i + 1) }, cc.clone())).collect(); }
                piano[&chiave] = json!(sz.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>());
                self.opera_salva(&id, &piano, "in_corso")?;
            }
            let sz: Vec<(String, String)> = piano[&chiave].as_array().unwrap().iter().map(|x| (x[0].as_str().unwrap_or("").to_string(), x[1].as_str().unwrap_or("").to_string())).collect();
            for (is, (st, sc)) in sz.iter().enumerate() {
                if fatta(ic, is) { continue }
                let ultima = ic + 1 == cap.len() && is + 1 == sz.len();
                let obiettivo = (per_cap / sz.len()).clamp(350, 900);
                let testa = format!("# {titolo}\n\n*Scrivo da sola l'opera intera: puoi chiudere l'app, il lavoro continua. Capitolo {} di {} · {} parole scritte (circa {} pagine).*\n\n## {}. {ct}\n\n", ic + 1, cap.len(), scritte, scritte / PAROLE_PAGINA, ic + 1);
                let chiedi = format!("{base}\nCHAPTERS:\n{indice}\n\nSUMMARY OF WHAT HAS BEEN WRITTEN SO FAR:\n{}\n\nLAST LINES WRITTEN (continue from here, do not repeat them):\n{}\n\nCURRENT CHAPTER {}: \"{ct}\" ({cc})\nSECTIONS OF THIS CHAPTER:\n{}\n\nWrite now section {} \"{st}\": {sc}\nLength: about {obiettivo} words.{}",
                    if s(&piano, "riassunto").is_empty() { "(nothing yet: this is the beginning of the work)" } else { s(&piano, "riassunto") },
                    if s(&piano, "coda").is_empty() { "(none)" } else { s(&piano, "coda") }, ic + 1,
                    sz.iter().enumerate().map(|(i, x)| format!("{}{}. {}", if i == is { "-> " } else { "   " }, i + 1, x.0)).collect::<Vec<_>>().join("\n"), is + 1,
                    if ultima { " This is the LAST section of the whole work: bring it to its conclusion." } else { "" });
                let mut nota = String::new();
                let mut scelto = String::new();
                for giro in 0..3 {
                    self.mostra(v, &testa);
                    v.di(json!({"stato": format!("capitolo {} di {}, sezione {} di {}{}", ic + 1, cap.len(), is + 1, sz.len(), if giro > 0 { ": riscrivo dopo il controllo" } else { "" })}));
                    let q = if nota.is_empty() { chiedi.clone() } else { format!("{chiedi}\n\nA previous attempt was rejected by the reviewer for this reason: {nota}. Avoid it.") };
                    let (t, troncato) = self.penna(&p, &sis, &q, (obiettivo as u32 * 3).max(1400), if giro == 0 { 0.75 } else { 0.9 }, true).await?;
                    let mut t = pulisci(&t, st);
                    if troncato { t = frase_intera(&t); }
                    // Controlli senza modello: lunghezza e ripetizioni.
                    let scritta = crate::lingua::rileva(&t).filter(|x| *x != lingua && ["Italian", "English", "Spanish", "French", "German", "Portuguese", "Dutch", "Russian", "Chinese", "Japanese", "Arabic", "Korean", "Greek"].contains(&lingua.as_str()));
                    let difetto = if let Some(x) = scritta { Some(format!("it was written in {x} instead of {lingua}: write every sentence in {lingua}")) } else if parole(&t) < obiettivo * 2 / 5 { Some(format!("too short ({} words instead of about {obiettivo})", parole(&t))) } else if ripetitivo(&t) { Some("it repeated the same sentences".to_string()) } else { None };
                    if scelto.is_empty() || difetto.is_none() { scelto = t.clone(); }
                    if let Some(d) = difetto { if giro < 2 { nota = d; piano["riscritti"] = json!(piano["riscritti"].as_u64().unwrap_or(0) + 1); continue } break }
                    // Un modello molto piccolo non è un revisore affidabile: boccerebbe tutto. Per lui valgono i controlli senza modello.
                    if giro == 2 || (p.m.remoto.is_none() && p.m.byte() < 3_500_000_000 && std::env::var_os("NOSTRA_REVISORE_SEMPRE").is_none()) { break }
                    // Controllo incrociato: un secondo passaggio rilegge il pezzo contro i fatti e il riassunto.
                    v.di(json!({"stato": format!("capitolo {} di {}, sezione {} di {}: controllo la coerenza", ic + 1, cap.len(), is + 1, sz.len())}));
                    piano["controlli"] = json!(piano["controlli"].as_u64().unwrap_or(0) + 1);
                    let giudizio = self.penna(&p, "You are a strict editor checking one section of a long work. Reply with exactly \"OK\" if the section is consistent, or \"NO: <the problem in one sentence>\" only if it clearly contradicts the facts or the summary (wrong names, events that already happened differently, changed terminology or notation), is written in the wrong language, or ignores what the section had to contain. Do not judge style.",
                        &format!("{base}\nSUMMARY SO FAR:\n{}\n\nTHE SECTION HAD TO CONTAIN: \"{st}\": {sc}\nLANGUAGE REQUIRED: {lingua}\n\nSECTION TEXT:\n{}", s(&piano, "riassunto"), t.chars().take(9000).collect::<String>()), 80, 0.0, false).await.map(|x| x.0).unwrap_or_default();
                    let g = giudizio.trim();
                    if g.to_uppercase().starts_with("NO") && g.len() > 6 { nota = g[2..].trim_start_matches([':', ' ']).chars().take(300).collect(); piano["riscritti"] = json!(piano["riscritti"].as_u64().unwrap_or(0) + 1); continue }
                    break
                }
                ensure!(!scelto.trim().is_empty(), "il modello non ha scritto nulla");
                let pa = parole(&scelto);
                self.db.fai("INSERT OR REPLACE INTO opera_parti(opera,capitolo,n,titolo,testo,parole) VALUES(?,?,?,?,?,?)", &[&id, &(ic as i64), &(is as i64), st, &scelto, &(pa as i64)])?;
                scritte += pa;
                // Il riassunto è la memoria dell'opera: senza, un modello con poco contesto dimenticherebbe l'inizio.
                if !ultima {
                    v.di(json!({"stato": format!("capitolo {} di {}: aggiorno la memoria dell'opera", ic + 1, cap.len())}));
                    let r = self.penna(&p, "You keep the running summary of a long work so that the author never forgets what was written. Reply only with the updated summary, in the language of the work, at most 300 words: keep names, facts established, decisions, definitions and notation introduced, open threads; drop details that no longer matter.",
                        &format!("SUMMARY SO FAR:\n{}\n\nNEW SECTION (chapter {} \"{ct}\", section \"{st}\"):\n{}", s(&piano, "riassunto"), ic + 1, scelto.chars().take(9000).collect::<String>()), 700, 0.2, false).await.map(|x| x.0).unwrap_or_default();
                    if parole(&r) > 20 { piano["riassunto"] = r.chars().take(3000).collect::<String>().into(); }
                    else { piano["riassunto"] = format!("{}\n- {}: {}", s(&piano, "riassunto"), st, sc).chars().rev().take(3000).collect::<String>().chars().rev().collect::<String>().into(); }
                }
                let coda: Vec<char> = scelto.chars().collect();
                piano["coda"] = coda[coda.len().saturating_sub(700)..].iter().collect::<String>().into();
                self.opera_salva(&id, &piano, "in_corso")?;
            }
        }
        // Tutto in un unico documento, con l'indice.
        let parti = self.db.righe("SELECT capitolo, n, titolo, testo FROM opera_parti WHERE opera=? ORDER BY capitolo, n", &[&id])?;
        let mut doc = format!("# {titolo}\n\n## Indice\n\n{indice}\n");
        for (ic, (ct, _)) in cap.iter().enumerate() {
            doc += &format!("\n\n## {}. {ct}\n", ic + 1);
            let mie: Vec<&Value> = parti.iter().filter(|x| x["capitolo"] == ic as i64).collect();
            for x in &mie {
                if !narr && mie.len() > 1 { doc += &format!("\n### {}\n", s(x, "titolo")); }
                doc += &format!("\n{}\n", s(x, "testo"));
            }
        }
        let tot = parole(&doc);
        self.opera_consegna(chi, conv, v, &id, &piano, &titolo, &doc, &format!("**{titolo}** è finito: {} capitoli, {tot} parole, circa {} pagine.\n\nL'ho scritto una sezione alla volta, tenendo un riassunto di tutto il resto per restare coerente. Controlli di coerenza eseguiti: {}; sezioni riscritte dopo un controllo: {}.\n\nIl testo completo è nel file qui sotto: aprilo per leggerlo o scaricalo in Word, PDF, LibreOffice o altri formati.\n\n## Indice\n\n{indice}",
            cap.len(), (tot / PAROLE_PAGINA).max(1), piano["controlli"].as_u64().unwrap_or(0), piano["riscritti"].as_u64().unwrap_or(0)))
    }

    pub(super) fn opera_consegna(&self, chi: &Chi, conv: &str, v: &Arc<Vivo>, id: &str, piano: &Value, titolo: &str, doc: &str, messaggio: &str) -> Result<()> {
        let nome: String = titolo.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(60).collect();
        let (fid, p, registra) = self.nuovo_file(chi, &format!("{}.md", if nome.trim().is_empty() { "Opera" } else { nome.trim() }), "text/markdown");
        std::fs::write(p, doc)?;
        registra(self)?;
        self.db.fai("UPDATE messaggi SET file=? WHERE conv=? AND stato='in_corso'", &[&json!([fid]).to_string(), &conv])?;
        self.opera_salva(id, piano, "finita")?;
        *v.testo.lock().unwrap() = messaggio.to_string();
        v.di(json!({"file": fid, "mime": "text/markdown", "testo": messaggio}));
        Ok(())
    }

    /// Traduce un testo intero, di qualsiasi lunghezza, un blocco alla volta con glossario e controlli.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn opera_traduzione(self: &Arc<Self>, chi: &Chi, conv: &str, richiesta: &str, nome: &str, sorgente: &str, m: &Modello, mo: Motore, v: &Arc<Vivo>, ripresa: Option<Value>) -> Result<()> {
        let p = Penna { mo, m, v };
        let (id, mut piano) = match ripresa {
            Some(o) => (s(&o, "id").to_string(), serde_json::from_str::<Value>(s(&o, "piano")).context("opera rovinata")?),
            None => {
                v.di(json!({"stato": "leggo il testo da tradurre"}));
                let lingua = self.penna(&p, "Reply with one language name in English and nothing else.", &format!("Into which language must the text be translated according to this request? If it does not say, reply English when the request is in another language, otherwise Italian.\n\nRequest: {}", richiesta.chars().take(400).collect::<String>()), 12, 0.0, false).await?.0;
                let lingua: String = crate::lingua::chiesta(richiesta).map(String::from).unwrap_or_else(|| lingua.lines().next().unwrap_or("").chars().filter(|c| c.is_alphabetic() || *c == ' ').take(30).collect());
                ensure!(!lingua.trim().is_empty(), "non ho capito in che lingua tradurre: scrivilo nella richiesta");
                let glossario = self.penna(&p, "You prepare glossaries for translators. Reply only with lines \"source term = translation\", at most 30 lines, no comments.", &format!("List the proper names and the recurring technical terms of this text with the translation into {lingua} that must be used everywhere (names of people and places usually stay unchanged).\n\nTEXT:\n{}", sorgente.chars().take(7000).collect::<String>()), 700, 0.0, false).await.map(|x| x.0).unwrap_or_default();
                let glossario: String = glossario.lines().filter(|l| l.contains('=') && l.len() < 160).take(30).collect::<Vec<_>>().join("\n");
                let titolo = format!("{} ({})", nome.trim_end_matches(|c: char| c != '.').trim_end_matches('.').chars().take(60).collect::<String>(), lingua.trim());
                let piano = json!({"tipo": "traduzione", "titolo": titolo, "lingua": lingua.trim(), "glossario": glossario, "blocchi": blocchi(sorgente, 2200), "dubbi": [], "riscritti": 0});
                let id = casuale(8);
                self.db.fai("INSERT INTO opere(id,conv,utente,titolo,tipo,piano,stato,creato) VALUES(?,?,?,?,?,?,'in_corso',?)", &[&id, &conv, &chi.id, &titolo, &"traduzione", &piano.to_string(), &adesso()])?;
                (id, piano)
            }
        };
        let bl: Vec<String> = piano["blocchi"].as_array().unwrap().iter().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        ensure!(!bl.is_empty(), "non c'è testo da tradurre");
        let (titolo, lingua) = (s(&piano, "titolo").to_string(), s(&piano, "lingua").to_string());
        let sis = format!("You are a professional translator. Translate the TEXT into {lingua}, faithfully and naturally. Keep every number, name, formula, code and all Markdown formatting (headings, lists, tables). Translate everything, omit nothing, add nothing. Output ONLY the translation.{}",
            if s(&piano, "glossario").is_empty() { String::new() } else { format!("\nUse this glossary everywhere:\n{}", s(&piano, "glossario")) });
        let mut coda = String::new();
        let mut scritte = 0;
        for (i, b) in bl.iter().enumerate() {
            if let Some(x) = self.db.riga("SELECT testo, parole FROM opera_parti WHERE opera=? AND capitolo=0 AND n=?", &[&id, &(i as i64)])? {
                coda = s(&x, "testo").chars().rev().take(400).collect::<String>().chars().rev().collect();
                scritte += x["parole"].as_u64().unwrap_or(0) as usize;
                continue
            }
            let testa = format!("# {titolo}\n\n*Traduco da sola tutto il testo: puoi chiudere l'app, il lavoro continua. Blocco {} di {} · {scritte} parole tradotte.*\n\n", i + 1, bl.len());
            let q = format!("{}TEXT:\n{b}", if coda.is_empty() { String::new() } else { format!("End of the previous translated block (context only, do not repeat it):\n{coda}\n\n") });
            let (mut scelto, mut difetto) = (String::new(), None);
            for giro in 0..3 {
                self.mostra(v, &testa);
                v.di(json!({"stato": format!("traduco il blocco {} di {}{}", i + 1, bl.len(), if giro > 0 { ": lo rifaccio dopo il controllo" } else { "" })}));
                let (t, _) = self.penna(&p, &sis, &q, (b.len() as u32).max(600), if giro == 0 { 0.2 } else { 0.5 }, true).await?;
                let t = pulisci(&t, "");
                difetto = difetto_traduzione(b, &t).or_else(|| crate::lingua::rileva(&t).filter(|x| *x != lingua && crate::lingua::rileva(b) == Some(*x)).map(|_| "rimasta nella lingua di partenza"));
                if scelto.is_empty() || difetto.is_none() { scelto = t; }
                if difetto.is_none() { break }
                piano["riscritti"] = json!(piano["riscritti"].as_u64().unwrap_or(0) + 1);
            }
            if let Some(d) = difetto { piano["dubbi"].as_array_mut().unwrap().push(json!(format!("blocco {}: {d}", i + 1))); self.opera_salva(&id, &piano, "in_corso")?; }
            let pa = parole(&scelto);
            self.db.fai("INSERT OR REPLACE INTO opera_parti(opera,capitolo,n,titolo,testo,parole) VALUES(?,0,?,'',?,?)", &[&id, &(i as i64), &scelto, &(pa as i64)])?;
            scritte += pa;
            coda = scelto.chars().rev().take(400).collect::<String>().chars().rev().collect();
        }
        let doc = self.db.righe("SELECT testo FROM opera_parti WHERE opera=? ORDER BY n", &[&id])?.iter().map(|x| s(x, "testo").to_string()).collect::<Vec<_>>().join("\n\n");
        let dubbi: Vec<String> = piano["dubbi"].as_array().unwrap().iter().filter_map(|x| x.as_str().map(String::from)).collect();
        let m = format!("Traduzione finita: **{titolo}**, {} parole in {} blocchi.\n\nHo usato lo stesso glossario per tutto il testo e ho controllato ogni blocco (lunghezza, numeri, ripetizioni); blocchi rifatti dopo un controllo: {}.{}\n\nIl testo completo è nel file qui sotto: aprilo per leggerlo o scaricalo in Word, PDF, LibreOffice o altri formati.",
            parole(&doc), bl.len(), piano["riscritti"].as_u64().unwrap_or(0),
            if dubbi.is_empty() { String::new() } else { format!("\n\nDa ricontrollare a mano, perché il controllo non è passato nemmeno al terzo tentativo: {}.", dubbi.join("; ")) });
        self.opera_consegna(chi, conv, v, &id, &piano, &titolo, &doc, &m)
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn riconosce_le_opere_lunghe() {
        assert_eq!(pagine_chieste("Scrivi un romanzo giallo ambientato a Torino"), 80);
        assert_eq!(pagine_chieste("scrivimi un manuale di 300 pagine sulla litografia"), 300);
        assert_eq!(pagine_chieste("Write a book of 60,000 words about optics".replace(',', ".").as_str()), 200);
        assert_eq!(pagine_chieste("scrivi un racconto di due pagine"), 0);
        assert_eq!(pagine_chieste("riassumi questo libro"), 0);
        assert_eq!(pagine_chieste("che libro mi consigli?"), 0);
        assert_eq!(pagine_chieste("scrivi una funzione python"), 0);
        assert_eq!(pagine_chieste("scrivi un trattato in 12 capitoli sui plasmi"), 96);
    }
    #[test]
    fn pulizia_e_controlli() {
        assert_eq!(pulisci("Ecco la sezione richiesta:\n\n## Il porto\n\nLa nave entrò.", "Il porto"), "La nave entrò.");
        assert_eq!(frase_intera("Prima frase. Seconda frase. Terza a met"), "Prima frase. Seconda frase.");
        assert!(ripetitivo(&"La stessa identica frase ripetuta molte volte. ".repeat(8)));
        assert!(!ripetitivo("Una frase abbastanza lunga da contare. Un'altra frase abbastanza lunga e diversa. Terza frase lunga e ancora diversa dalle altre. Quarta frase che non somiglia alle precedenti. Quinta frase con altro contenuto ancora. Sesta frase che chiude il paragrafo di prova."));
        assert_eq!(difetto_traduzione("Il laser a 1550 nm emette 25 mW in 2026 con 300 impulsi.", "The 1550 nm laser emits 25 mW in 2026 with 300 pulses."), None);
        assert_eq!(difetto_traduzione("Il laser a 1550 nm emette 25 mW in 2026 con 300 impulsi.", "The laser emits light."), Some("mancano dei numeri"));
        assert_eq!(difetto_traduzione(&"parola ".repeat(100), "word"), Some("lunghezza molto diversa dall'originale"));
        let b = blocchi(&format!("{}\n\n{}\n\n{}", "a".repeat(900), "b".repeat(900), "c. ".repeat(900)), 1000);
        assert!(b.len() >= 4 && b.iter().all(|x| x.len() <= 1100), "{:?}", b.iter().map(|x| x.len()).collect::<Vec<_>>());
        let v = voci("CHAPTERS:\n1. L'arrivo :: Marta arriva in città.\n**2. Il porto** - Scopre il carico.\nCapitolo 3: La fuga");
        assert_eq!(v.len(), 3); assert_eq!(v[0].0, "L'arrivo"); assert_eq!(v[1].0, "Il porto"); assert_eq!(v[2].0, "La fuga");
    }
}
