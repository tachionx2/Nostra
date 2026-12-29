//! Esperto: le conoscenze di una chat o di un progetto "cotte" in un file che risponde da solo,
//! senza modelli e senza rete. Il modello serve solo prima, per preparare le schede di domanda e risposta.

use super::*;
use super::opera::{blocchi, Penna};
use sha2::{Digest, Sha256};

const MOTORE: &str = include_str!("../../web/esperto.js");
/// Oltre questo numero di blocchi nuovi per volta la cottura si ferma e si riprende quando si vuole.
const BLOCCHI_PER_VOLTA: usize = 400;

fn impronta(fonte: &str, b: &str) -> String { let mut h = Sha256::new(); h.update(fonte.as_bytes()); h.update([0]); h.update(b.as_bytes()); h.finalize()[..10].iter().map(|x| format!("{x:02x}")).collect() }
fn chiave(t: &str) -> String { t.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }

/// Le schede scritte dal modello: `Q:` domanda, `V:` altri modi di chiederla, `A:` risposta; `M:` una domanda a cui il testo non risponde.
pub(super) fn leggi_schede(t: &str) -> (Vec<(String, String, String)>, Vec<String>) {
    let (mut schede, mut mancanti) = (vec![], vec![]);
    let (mut q, mut v, mut a, mut dove) = (String::new(), String::new(), String::new(), ' ');
    let mut chiudi = |q: &mut String, v: &mut String, a: &mut String| {
        let (qq, aa) = (q.trim().to_string(), a.trim().to_string());
        if (5..=300).contains(&qq.chars().count()) && (2..=1800).contains(&aa.chars().count()) { schede.push((qq, v.split('|').map(str::trim).filter(|x| x.chars().count() > 4).take(3).collect::<Vec<_>>().join(" | "), aa)); }
        q.clear(); v.clear(); a.clear();
    };
    for riga in t.lines() {
        let r = riga.trim().trim_start_matches(['*', '#', '-', ' ']).trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ')').trim_start();
        let r = r.replace("**", "");
        let etichetta = |nomi: &[&str]| nomi.iter().find_map(|n| r.get(..n.len()).filter(|x| x.eq_ignore_ascii_case(n)).map(|_| r[n.len()..].trim().to_string()));
        if let Some(x) = etichetta(&["Q:", "D:", "Domanda:", "Question:"]) { chiudi(&mut q, &mut v, &mut a); q = x; dove = 'q'; }
        else if let Some(x) = etichetta(&["V:", "Varianti:", "Variants:"]) { v = x; dove = 'v'; }
        else if let Some(x) = etichetta(&["A:", "R:", "Risposta:", "Answer:"]) { a = x; dove = 'a'; }
        else if let Some(x) = etichetta(&["M:"]) { chiudi(&mut q, &mut v, &mut a); dove = ' '; if (8..=200).contains(&x.chars().count()) && x.contains('?') { mancanti.push(x); } }
        else if dove == 'a' && !riga.trim().is_empty() { a.push('\n'); a += riga.trim(); }
    }
    chiudi(&mut q, &mut v, &mut a);
    (schede, mancanti)
}

/// Ogni numero di una risposta deve esserci nel testo di partenza: un numero inventato è l'errore più grave per un esperto.
pub(super) fn numeri_fedeli(risposta: &str, testo: &str) -> bool {
    let cifre = |t: &str| -> Vec<String> { t.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).map(String::from).collect() };
    let nel_testo: std::collections::HashSet<String> = cifre(testo).into_iter().collect();
    cifre(risposta).iter().all(|n| nel_testo.contains(n))
}

impl Cervello {
    /// Controlla l'accesso e dà il nome: (nome, progetto di appartenenza).
    fn esperto_di(&self, chi: &Chi, tipo: &str, id: &str) -> Result<(String, Option<String>)> {
        if tipo == "progetto" { let p = self.progetto(chi, id, false)?; Ok((s(&p, "nome").to_string(), Some(id.to_string()))) }
        else { let c = self.conversazione(chi, id)?; Ok((s(&c, "titolo").to_string(), c["progetto"].as_str().map(String::from))) }
    }
    fn esperto_dati(&self, id: &str) -> Value { self.db.riga("SELECT dati FROM esperti WHERE di=?", &[&id]).ok().flatten().and_then(|x| serde_json::from_str(s(&x, "dati")).ok()).unwrap_or_else(|| json!({})) }
    pub(super) fn esperto_distruggi(&self, id: &str) {
        for t in ["esperto_schede", "esperto_letti", "esperti"] { let _ = self.db.fai(&format!("DELETE FROM {t} WHERE di=?"), &[&id]); }
    }

    /// Tutto ciò che l'esperto può sapere: documenti del progetto e chat, come (fonte, testo).
    fn esperto_materiale(&self, chi: &Chi, tipo: &str, id: &str) -> Result<Vec<(String, String)>> {
        let (_, prog) = self.esperto_di(chi, tipo, id)?;
        let mut out = vec![];
        if let Some(p) = &prog {
            // Un documento condiviso da un altro utente si legge solo se il progetto è accessibile.
            if self.progetto(chi, p, false).is_ok() {
                for d in self.db.righe("SELECT id, nome FROM documenti WHERE progetto=? AND tipo!='risposta' ORDER BY creato", &[p])? {
                    let (mut corpo, mut prima) = (String::new(), String::new());
                    for b in self.db.righe("SELECT testo FROM brani WHERE doc=? ORDER BY rowid", &[&s(&d, "id")])? {
                        let b = s(&b, "testo");
                        let coda: String = prima.chars().rev().take(150).collect::<Vec<_>>().into_iter().rev().collect();
                        corpo += if !coda.is_empty() && b.starts_with(&coda) { b[coda.len()..].trim_start_matches('\n') } else { b };
                        corpo.push('\n');
                        prima = b.to_string();
                    }
                    if !corpo.trim().is_empty() { out.push((s(&d, "nome").to_string(), corpo)); }
                }
            }
        }
        let chat = if tipo == "progetto" { self.db.righe("SELECT id, titolo FROM conversazioni WHERE progetto=? AND utente=? AND id NOT IN (SELECT id FROM stati WHERE tipo='chat' AND stato='cestino') ORDER BY creato", &[&id, &chi.id])? }
            else { self.db.righe("SELECT id, titolo FROM conversazioni WHERE id=?", &[&id])? };
        for c in chat {
            let m = self.db.righe("SELECT ruolo, testo FROM messaggi WHERE conv=? AND stato='ok' ORDER BY id", &[&s(&c, "id")])?;
            // Le chat di servizio (sintesi, cottura dell'esperto) non sono conoscenza.
            if m.first().is_some_and(|x| s(x, "testo").starts_with("Prepara l'esperto") || s(x, "testo").starts_with("Prepara la sintesi")) { continue }
            let t: String = m.iter().filter(|x| !s(x, "testo").trim().is_empty()).map(|x| format!("{}: {}\n\n", if s(x, "ruolo") == "user" { "Domanda" } else { "Risposta" }, s(x, "testo").trim())).collect();
            if t.split_whitespace().count() > 8 { out.push((format!("Chat: {}", s(&c, "titolo")), t)); }
        }
        Ok(out)
    }

    /// Le «risposte approvate» del progetto sono già domande e risposte scritte dall'utente: entrano così come sono.
    fn esperto_approvate(&self, chi: &Chi, tipo: &str, id: &str) -> Vec<(String, String)> {
        let Ok((_, Some(p))) = self.esperto_di(chi, tipo, id) else { return vec![] };
        if self.progetto(chi, &p, false).is_err() { return vec![] }
        self.db.righe("SELECT b.testo FROM documenti d JOIN brani b ON b.doc=d.id WHERE d.progetto=? AND d.tipo='risposta' GROUP BY d.id ORDER BY d.creato", &[&p]).unwrap_or_default().iter().filter_map(|x| {
            let t = s(x, "testo");
            let (q, a) = t.strip_prefix("Domanda: ")?.split_once("\nRisposta: ")?;
            (!q.trim().is_empty() && !a.trim().is_empty()).then(|| (q.trim().to_string(), a.trim().to_string()))
        }).collect()
    }

    pub(super) fn esperto_stato(&self, chi: &Chi, tipo: &str, id: &str) -> Result<Value> {
        let (nome, _) = self.esperto_di(chi, tipo, id)?;
        let mat = self.esperto_materiale(chi, tipo, id)?;
        let letti: std::collections::HashSet<String> = self.db.righe("SELECT impronta FROM esperto_letti WHERE di=?", &[&id])?.iter().map(|x| s(x, "impronta").to_string()).collect();
        let (mut tot, mut fatti) = (0, 0);
        for (f, t) in &mat { for b in blocchi(t, 3000) { tot += 1; if letti.contains(&impronta(f, &b)) { fatti += 1; } } }
        let conta = |o: &str| self.db.riga("SELECT count(*) AS n FROM esperto_schede WHERE di=? AND origine=?", &[&id, &o]).ok().flatten().and_then(|x| x["n"].as_i64()).unwrap_or(0);
        Ok(json!({"nome": nome, "fonti": mat.len(), "caratteri": mat.iter().map(|x| x.1.chars().count()).sum::<usize>(), "blocchi": tot, "letti": fatti,
            "schede": conta("m"), "insegnate": conta("a") + self.esperto_approvate(chi, tipo, id).len() as i64, "aperte": conta("d"), "impostazioni": self.esperto_dati(id)}))
    }

    /// La cottura: il modello legge ogni blocco e ne ricava le schede. Riprende da dove era arrivata.
    pub(super) async fn esperto_cuoci(self: &Arc<Self>, chi: &Chi, conv: &str, cosa: &Value, m: &Modello, mo: Motore, v: &Arc<Vivo>) -> Result<()> {
        let (tipo, id) = (s(cosa, "tipo"), s(cosa, "id"));
        let (nome, _) = self.esperto_di(chi, tipo, id)?;
        let mat = self.esperto_materiale(chi, tipo, id)?;
        ensure!(!mat.is_empty() || !self.esperto_approvate(chi, tipo, id).is_empty(), "non c'è ancora niente da imparare: aggiungi documenti al progetto o scrivi nella chat, oppure insegna tu le risposte");
        let letti: std::collections::HashSet<String> = self.db.righe("SELECT impronta FROM esperto_letti WHERE di=?", &[&id])?.iter().map(|x| s(x, "impronta").to_string()).collect();
        let mut da_fare: Vec<(&str, String, String)> = vec![];
        for (f, t) in &mat { for b in blocchi(t, 3000) { let i = impronta(f, &b); if !letti.contains(&i) { da_fare.push((f, b, i)); } } }
        let rimandati = da_fare.len().saturating_sub(BLOCCHI_PER_VOLTA);
        da_fare.truncate(BLOCCHI_PER_VOLTA);
        let mut viste: std::collections::HashSet<String> = self.db.righe("SELECT domanda FROM esperto_schede WHERE di=?", &[&id])?.iter().map(|x| chiave(s(x, "domanda"))).collect();
        let p = Penna { mo, m, v };
        let (mut nuove, mut scartate, mut aperte) = (0, 0, self.db.riga("SELECT count(*) AS n FROM esperto_schede WHERE di=? AND origine='d'", &[&id])?.and_then(|x| x["n"].as_i64()).unwrap_or(0));
        let testa = format!("Preparo l'esperto di **{nome}**: {} fonti, {} parti da leggere.\n\n", mat.len(), da_fare.len());
        self.mostra(v, &testa);
        for (i, (fonte, b, imp)) in da_fare.iter().enumerate() {
            v.di(json!({"stato": format!("leggo la parte {} di {} ({fonte}) · {nuove} schede", i + 1, da_fare.len())}));
            if b.split_whitespace().count() >= 12 {
                let lingua = crate::lingua::rileva(b).unwrap_or("Italian");
                let t = self.penna(&p, &format!("You build the knowledge base of an offline help assistant. Write in {lingua}. From the text you are given, write question-and-answer cards that cover every fact a customer, guest or reader could ask about: what, who, when, where, how much, how to, rules, exceptions, contacts, numbers. Each answer must be complete on its own, keep the exact names, numbers, times and prices of the text, and use ONLY what the text says: never add, never guess. Use exactly this format:\nQ: the question, as a person would naturally ask it\nV: the same question in two other common wordings, separated by |\nA: the answer\n\nWrite 3 to 8 cards, fewer if the text has few facts. If the text has no useful facts, write only NONE. After the cards you may add one line starting with M: with one important question people would likely ask on this topic that the text does NOT answer."),
                    &format!("SOURCE: {fonte}\n\nTEXT:\n{b}"), 1100, 0.2, false).await?.0;
                let (schede, mancanti) = leggi_schede(&t);
                for (q, var, a) in schede {
                    if !numeri_fedeli(&a, b) { scartate += 1; continue }
                    if !viste.insert(chiave(&q)) { continue }
                    self.db.fai("INSERT INTO esperto_schede(di, domanda, varianti, risposta, fonte, origine, creato) VALUES(?,?,?,?,?,'m',?)", &[&id, &q, &var, &a, fonte, &adesso()])?;
                    nuove += 1;
                }
                for q in mancanti.into_iter().take(1) {
                    if aperte < 40 && viste.insert(chiave(&q)) { self.db.fai("INSERT INTO esperto_schede(di, domanda, risposta, fonte, origine, creato) VALUES(?,?,'',?,'d',?)", &[&id, &q, fonte, &adesso()])?; aperte += 1; }
                }
            }
            self.db.fai("INSERT OR IGNORE INTO esperto_letti VALUES(?,?)", &[&id, imp])?;
        }
        let st = self.esperto_stato(chi, tipo, id)?;
        let file = self.esperto_esporta(chi, tipo, id, true)?;
        let ids: Vec<&str> = file["file"].as_array().unwrap().iter().map(|x| s(x, "id")).collect();
        self.db.fai("UPDATE messaggi SET file=? WHERE conv=? AND stato='in_corso'", &[&json!(ids).to_string(), &conv])?;
        let nota = format!("L'esperto di **{nome}** è pronto: {} schede di domanda e risposta ({nuove} nuove) da {} fonti, più {} risposte insegnate da te.{}{}{}\n\nQui sotto trovi i due file: **la pagina** si apre da sola su telefono e computer, anche senza rete; **lo script** si aggiunge a un sito o a un altro programma. Rispondono cercando tra le schede e i documenti, senza modelli: a una domanda che non trovano dicono di non saperla. Per migliorarlo apri «Esperto» nelle opzioni: puoi provarlo, correggere le schede e insegnargli altre risposte.",
            st["schede"], mat.len(), st["insegnate"],
            if scartate > 0 { format!(" Ho scartato {scartate} schede perché contenevano numeri che nei documenti non ci sono.") } else { String::new() },
            if aperte > 0 { format!(" Ci sono {aperte} domande a cui i documenti non rispondono: puoi rispondere tu in «Addestra».") } else { String::new() },
            if rimandati > 0 { format!(" Restano {rimandati} parti da leggere: avvia di nuovo la preparazione per continuare.") } else { String::new() });
        *v.testo.lock().unwrap() = nota.clone();
        v.di(json!({"file": ids[0], "file_tutti": ids, "testo": nota}));
        Ok(())
    }

    /// I dati dell'esperto come li legge il motore: schede, brani e fonti.
    pub(super) fn esperto_pacchetto(&self, chi: &Chi, tipo: &str, id: &str, con_brani: bool) -> Result<Value> {
        let (nome, _) = self.esperto_di(chi, tipo, id)?;
        let imp = self.esperto_dati(id);
        let mut fonti: Vec<String> = vec![];
        let indice = |f: &str, fonti: &mut Vec<String>| -> usize { fonti.iter().position(|x| x == f).unwrap_or_else(|| { fonti.push(f.to_string()); fonti.len() - 1 }) };
        let mut schede = vec![];
        let mut testo_lingua = String::new();
        for x in self.db.righe("SELECT domanda, varianti, risposta, fonte, origine FROM esperto_schede WHERE di=? AND origine!='d' ORDER BY origine, id", &[&id])? {
            let mut c = json!({"q": x["domanda"], "a": x["risposta"]});
            let var: Vec<&str> = s(&x, "varianti").split('|').map(str::trim).filter(|v| !v.is_empty()).collect();
            if !var.is_empty() { c["v"] = json!(var); }
            if s(&x, "origine") == "a" { c["o"] = "a".into(); } else if con_brani && !s(&x, "fonte").is_empty() { c["f"] = indice(s(&x, "fonte"), &mut fonti).into(); }
            if testo_lingua.len() < 4000 { testo_lingua += s(&x, "risposta"); testo_lingua.push(' '); }
            schede.push(c);
        }
        for (q, a) in self.esperto_approvate(chi, tipo, id) { schede.push(json!({"q": q, "a": a, "o": "a"})); }
        let mut brani = vec![];
        if con_brani {
            for (f, t) in self.esperto_materiale(chi, tipo, id)? {
                // Le chat entrano nell'esperto attraverso le schede, non parola per parola.
                if f.starts_with("Chat: ") { continue }
                let n = indice(&f, &mut fonti);
                if testo_lingua.len() < 4000 { testo_lingua += &t.chars().take(1500).collect::<String>(); }
                for b in blocchi(&t, 700) { brani.push(json!({"t": b, "f": n})); }
            }
        }
        ensure!(!schede.is_empty() || !brani.is_empty(), "l'esperto non sa ancora niente: prepara le schede, aggiungi documenti o insegnagli qualche risposta");
        let lingua = if crate::lingua::rileva(&testo_lingua).is_none_or(|l| l == "Italian") { "it" } else { "en" };
        let mut d = json!({"id": id, "nome": if s(&imp, "nome").trim().is_empty() { nome.as_str() } else { s(&imp, "nome").trim() }, "lingua": lingua, "creato": adesso(), "fonti": fonti, "schede": schede, "brani": brani});
        for k in ["saluto", "senza", "colore"] { if !s(&imp, k).trim().is_empty() { d[k] = s(&imp, k).trim().into(); } }
        Ok(d)
    }

    /// I due file dell'esperto: la pagina che si apre da sola e lo script da aggiungere a siti e programmi.
    pub(super) fn esperto_esporta(&self, chi: &Chi, tipo: &str, id: &str, con_brani: bool) -> Result<Value> {
        let d = self.esperto_pacchetto(chi, tipo, id, con_brani)?;
        // Dentro una pagina i dati non devono poter chiudere il blocco di script.
        let dati = d.to_string().replace("</", "<\\/").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
        let titolo = s(&d, "nome").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let nome_file: String = s(&d, "nome").chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).take(50).collect::<String>().trim().to_string();
        let nome_file = if nome_file.is_empty() { "Esperto".to_string() } else { nome_file };
        let uso = format!("/* Esperto «{}», creato con Nostra il {}.\n   Risponde da solo: non usa la rete né modelli di intelligenza artificiale.\n   In un sito: <script src=\"questo-file.js\"></script> aggiunge il pulsante della chat in basso a destra.\n   In un punto preciso della pagina: <div data-esperto=\"{}\" style=\"height:520px\"></div> prima dello script.\n   Da un programma: NostraEsperti[\"{}\"].chiedi(\"domanda\") restituisce {{tipo, testo, fonte, simili}}; in Node: require(\"./questo-file.js\").chiedi(\"domanda\"). */\n",
            s(&d, "nome").replace("*/", ""), super::archivio::data(adesso()), id, id);
        let js = format!("{uso}{MOTORE}\n(function () {{ var e = (typeof globalThis !== \"undefined\" ? globalThis : this).NostraEsperto.avvia({dati}); if (typeof module !== \"undefined\" && module.exports) module.exports = e; }})();\n");
        let html = format!("<!doctype html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{titolo}</title>\n<style>html,body{{height:100%;margin:0;background:#fff}}@media(prefers-color-scheme:dark){{html,body{{background:#111318}}}}#nostra-esperto{{height:100%;max-width:760px;margin:0 auto}}</style></head>\n<body><div id=\"nostra-esperto\"></div>\n<script>\n{MOTORE}\nNostraEsperto.avvia({dati});\n</script></body></html>\n", s(&d, "lingua"));
        let mut file = vec![];
        for (nome, mime, corpo) in [(format!("Esperto - {nome_file}.html"), "text/html", &html), (format!("esperto-{}.js", nome_file.to_lowercase().replace(' ', "-")), "text/javascript", &js)] {
            let (fid, p, registra) = self.nuovo_file(chi, &nome, mime);
            std::fs::write(p, corpo)?;
            registra(self)?;
            file.push(json!({"id": fid, "nome": nome, "mime": mime, "byte": corpo.len()}));
        }
        Ok(json!({"file": file, "schede": d["schede"].as_array().unwrap().len(), "brani": d["brani"].as_array().unwrap().len()}))
    }

    /// Le operazioni dell'esperto che non hanno bisogno del modello.
    pub(super) fn esperto_op(&self, chi: &Chi, r: &Value) -> Result<Value> {
        let (tipo, id) = (s(r, "tipo"), s(r, "id"));
        self.esperto_di(chi, tipo, id)?;
        match s(r, "op") {
            "esperto" => self.esperto_stato(chi, tipo, id),
            "esperto_schede" => {
                let v = self.db.righe("SELECT id, domanda, varianti, risposta, fonte, origine FROM esperto_schede WHERE di=? ORDER BY CASE origine WHEN 'd' THEN 0 WHEN 'a' THEN 1 ELSE 2 END, id DESC LIMIT 2000", &[&id])?;
                Ok(json!({"schede": v}))
            }
            "esperto_scheda" => {
                let (q, a) = (s(r, "domanda").trim().to_string(), s(r, "risposta").trim().to_string());
                ensure!((3..=300).contains(&q.chars().count()), "scrivi la domanda (al massimo 300 caratteri)");
                ensure!((1..=4000).contains(&a.chars().count()), "scrivi la risposta (al massimo 4000 caratteri)");
                if let Some(n) = r["scheda"].as_i64() {
                    // Una domanda aperta a cui si risponde, o una scheda corretta a mano, diventa insegnata dall'utente.
                    ensure!(self.db.fai("UPDATE esperto_schede SET domanda=?, risposta=?, origine='a' WHERE id=? AND di=?", &[&q, &a, &n, &id])? > 0, "scheda non trovata");
                } else {
                    self.db.fai("INSERT INTO esperto_schede(di, domanda, varianti, risposta, fonte, origine, creato) VALUES(?,?,?,?,'','a',?)", &[&id, &q, &s(r, "varianti").chars().take(600).collect::<String>(), &a, &adesso()])?;
                }
                self.esperto_stato(chi, tipo, id)
            }
            "esperto_scheda_togli" => {
                self.db.fai("DELETE FROM esperto_schede WHERE id=? AND di=?", &[&r["scheda"].as_i64().unwrap_or(-1), &id])?;
                self.esperto_stato(chi, tipo, id)
            }
            "esperto_imposta" => {
                let mut d = self.esperto_dati(id);
                for (k, max) in [("nome", 80), ("saluto", 400), ("senza", 400), ("colore", 9)] { if let Some(x) = r[k].as_str() { d[k] = x.chars().take(max).collect::<String>().into(); } }
                self.db.fai("INSERT INTO esperti VALUES(?,?) ON CONFLICT(di) DO UPDATE SET dati=excluded.dati", &[&id, &d.to_string()])?;
                self.esperto_stato(chi, tipo, id)
            }
            "esperto_prova" => self.esperto_pacchetto(chi, tipo, id, r["brani"] != false),
            "esperto_esporta" => self.esperto_esporta(chi, tipo, id, r["brani"] != false),
            _ => bail!("operazione sconosciuta"),
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn schede_dal_modello() {
        let (s, m) = leggi_schede("Ecco le schede:\n\n**Q:** A che ora è il check-in?\nV: Quando posso arrivare | Orario di arrivo\nA: Dalle 15:00 alle 20:00.\nDopo le 20 serve avvisare.\n\n2. Domanda: Si paga il parcheggio?\nRisposta: Sì, 8 euro al giorno.\nQ: vuota\nA:\nM: Si può fare il check-in di notte?\n");
        assert_eq!(s.len(), 2, "{s:?}");
        assert_eq!(s[0].0, "A che ora è il check-in?"); assert_eq!(s[0].1, "Quando posso arrivare | Orario di arrivo"); assert!(s[0].2.ends_with("serve avvisare."));
        assert_eq!(s[1], ("Si paga il parcheggio?".into(), String::new(), "Sì, 8 euro al giorno.".into()));
        assert_eq!(m, vec!["Si può fare il check-in di notte?"]);
        assert!(leggi_schede("NONE").0.is_empty());
    }
    #[test]
    fn numeri_inventati() {
        assert!(numeri_fedeli("Costa 8 euro, dalle 15:00.", "Parcheggio: 8 euro. Arrivo dalle 15:00 alle 20:00"));
        assert!(!numeri_fedeli("Costa 12 euro.", "Parcheggio: 8 euro."));
        assert!(numeri_fedeli("Sì, è incluso.", "x"));
        assert_eq!(super::archivio::data(1798502400), "29/12/2026");
    }
}
