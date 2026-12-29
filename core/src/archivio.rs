//! Ordine tra chat e progetti: archivio, cestino con ripristino, spostamenti, esportazione completa
//! e sintesi per trasferire il lavoro in un'altra chat, in un altro progetto o in un'altra AI.
use super::*;
use super::opera::{blocchi, parole, Penna};

/// Dopo quanti giorni il cestino si svuota da solo.
const GIORNI_CESTINO: i64 = 30;

pub(super) fn data(t: i64) -> String {
    // Giorno civile da secondi Unix (algoritmo di Howard Hinnant), senza dipendenze.
    let z = t.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (g, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:02}/{:02}/{}", g, m, yoe + era * 400 + if m <= 2 { 1 } else { 0 })
}

impl Cervello {
    pub(super) fn stato_metti(&self, tipo: &str, id: &str, stato: &str) -> Result<()> {
        if stato.is_empty() { self.db.fai("DELETE FROM stati WHERE tipo=? AND id=?", &[&tipo, &id])?; }
        else { self.db.fai("INSERT OR REPLACE INTO stati(tipo,id,stato,quando) VALUES(?,?,?,?)", &[&tipo, &id, &stato, &adesso()])?; }
        Ok(())
    }

    pub(super) fn chat_distruggi(&self, id: &str) -> Result<()> {
        self.esperto_distruggi(id);
        self.ferma(id);
        self.db.fai("DELETE FROM conversazioni WHERE id=?", &[&id])?;
        self.db.fai("DELETE FROM stati WHERE tipo='chat' AND id=?", &[&id])?;
        self.db.fai("DELETE FROM legami WHERE di=?1 OR id=?1", &[&id])?;
        Ok(())
    }

    pub(super) fn progetto_distruggi(&self, id: &str) -> Result<()> {
        self.esperto_distruggi(id);
        for c in self.db.righe("SELECT id FROM conversazioni WHERE progetto=?", &[&id])? { self.db.fai("DELETE FROM stati WHERE tipo='chat' AND id=?", &[&s(&c, "id")])?; }
        self.db.fai("DELETE FROM brani WHERE progetto=?", &[&id])?;
        self.db.fai("DELETE FROM progetti WHERE id=?", &[&id])?;
        self.db.fai("DELETE FROM stati WHERE tipo='progetto' AND id=?", &[&id])?;
        self.db.fai("DELETE FROM legami WHERE di=?1 OR id=?1", &[&id])?;
        if id.len() == 16 && id.chars().all(|c| c.is_ascii_hexdigit()) {
            self.ferma(id);
            let _ = std::fs::remove_dir_all(self.op.dir.join("officina").join(id));
        }
        Ok(())
    }

    /// Ciò che sta nel cestino da più di trenta giorni si elimina davvero.
    pub(super) fn cestino_scaduti(&self) {
        let limite = adesso() - GIORNI_CESTINO * 86400;
        for x in self.db.righe("SELECT tipo, id FROM stati WHERE stato='cestino' AND quando<?", &[&limite]).unwrap_or_default() {
            let _ = if s(&x, "tipo") == "chat" { self.chat_distruggi(s(&x, "id")) } else { self.progetto_distruggi(s(&x, "id")) };
        }
    }

    /// Archivio e cestino dell'utente.
    pub(super) fn riposti(&self, chi: &Chi) -> Result<Value> {
        self.cestino_scaduti();
        let c = self.db.righe("SELECT c.id, c.titolo, c.progetto, c.aggiornato, t.stato, t.quando FROM stati t JOIN conversazioni c ON c.id=t.id WHERE t.tipo='chat' AND c.utente=? ORDER BY t.quando DESC", &[&chi.id])?;
        let p = self.db.righe("SELECT p.id, p.nome, p.tipo, t.stato, t.quando FROM stati t JOIN progetti p ON p.id=t.id WHERE t.tipo='progetto' AND p.utente=? ORDER BY t.quando DESC", &[&chi.id])?;
        Ok(json!({"chat": c, "progetti": p, "giorni": GIORNI_CESTINO}))
    }

    /// Una chat intera in Markdown: tutto il testo, in ordine, con le fonti.
    pub(super) fn chat_in_testo(&self, c: &Value, livello: &str) -> Result<String> {
        let mut t = format!("{livello} {}\n\n*Chat del {}*\n", s(c, "titolo"), data(c["aggiornato"].as_i64().unwrap_or(0)));
        for m in self.db.righe("SELECT ruolo, testo, fonti, file FROM messaggi WHERE conv=? ORDER BY id", &[&s(c, "id")])? {
            if s(&m, "testo").trim().is_empty() { continue }
            t += &format!("\n{livello}# {}\n\n{}\n", if s(&m, "ruolo") == "user" { "Richiesta" } else { "Risposta" }, s(&m, "testo").trim());
            let fonti: Vec<Value> = serde_json::from_str(s(&m, "fonti")).unwrap_or_default();
            let f: Vec<String> = fonti.iter().enumerate().filter(|(_, x)| !s(x, "url").is_empty()).map(|(i, x)| format!("[{}] {} — {}", i + 1, s(x, "titolo"), s(x, "url"))).collect();
            if !f.is_empty() { t += &format!("\nFonti:\n{}\n", f.join("\n")); }
            let file: Vec<String> = serde_json::from_str(s(&m, "file")).unwrap_or_default();
            let nomi: Vec<String> = file.iter().filter_map(|id| self.db.riga("SELECT nome FROM file WHERE id=?", &[id]).ok().flatten().map(|x| s(&x, "nome").to_string())).collect();
            if !nomi.is_empty() { t += &format!("\nFile allegati o creati: {}\n", nomi.join(", ")); }
        }
        Ok(t)
    }

    /// Un progetto intero in un solo file: istruzioni, documenti, file e tutte le chat.
    pub(super) fn progetto_in_testo(&self, chi: &Chi, p: &Value) -> Result<String> {
        let id = s(p, "id");
        let mut t = format!("# Progetto: {}\n\nTipo: {}\n", s(p, "nome"), s(p, "tipo"));
        if !s(p, "istruzioni").trim().is_empty() { t += &format!("\n## Istruzioni del progetto\n\n{}\n", s(p, "istruzioni").trim()); }
        let doc = self.db.righe("SELECT id, nome, tipo FROM documenti WHERE progetto=? ORDER BY creato", &[&id])?;
        if !doc.is_empty() {
            t += "\n## Documenti\n";
            for d in &doc {
                let mut corpo = String::new();
                let mut prima = String::new();
                for b in self.db.righe("SELECT testo FROM brani WHERE doc=? ORDER BY rowid", &[&s(d, "id")])? {
                    let b = s(&b, "testo");
                    let coda: String = prima.chars().rev().take(150).collect::<Vec<_>>().into_iter().rev().collect();
                    corpo += if !coda.is_empty() && b.starts_with(&coda) { b[coda.len()..].trim_start_matches('\n') } else { b };
                    prima = b.to_string();
                }
                t += &format!("\n### {}\n\n{}\n", s(d, "nome"), corpo.trim());
            }
        }
        let file = self.db.righe("SELECT percorso, testo FROM sorgenti WHERE progetto=? ORDER BY percorso", &[&id])?;
        if !file.is_empty() {
            t += "\n## File del progetto\n";
            for f in &file {
                let x = f["testo"].as_str().unwrap_or("");
                let est = s(f, "percorso").rsplit('.').next().unwrap_or("");
                let recinto = if x.contains("```") { "~~~~" } else { "```" };
                t += &format!("\n### FILE: {}\n\n{recinto}{est}\n{}\n{recinto}\n", s(f, "percorso"), x.trim_end());
            }
        }
        let chat = self.db.righe("SELECT * FROM conversazioni WHERE progetto=? AND utente=? AND id NOT IN (SELECT id FROM stati WHERE tipo='chat' AND stato='cestino') ORDER BY aggiornato", &[&id, &chi.id])?;
        if !chat.is_empty() {
            t += "\n## Chat del progetto\n";
            for c in &chat { t += &format!("\n{}", self.chat_in_testo(c, "###")?); }
        }
        Ok(t)
    }

    /// Chi può mettere riferimenti su `di`: il proprietario della chat o del progetto.
    pub(super) fn legame_permesso(&self, chi: &Chi, di: &str) -> Result<()> {
        if self.conversazione(chi, di).is_ok() { return Ok(()) }
        self.progetto(chi, di, true).map(|_| ())
    }

    pub(super) fn legame_metti(&self, chi: &Chi, di: &str, tipo: &str, id: &str) -> Result<()> {
        ensure!(di != id, "una chat o un progetto non può fare riferimento a se stesso");
        if tipo == "progetto" { self.progetto(chi, id, false)?; } else { self.conversazione(chi, id)?; }
        ensure!(self.db.righe("SELECT id FROM legami WHERE di=?", &[&di])?.len() < 8, "si possono collegare al massimo 8 riferimenti");
        self.db.fai("INSERT OR IGNORE INTO legami(di,tipo,id,creato) VALUES(?,?,?,?)", &[&di, &(if tipo == "progetto" { "progetto" } else { "chat" }), &id, &adesso()])?;
        Ok(())
    }

    /// I riferimenti di una chat o di un progetto, solo quelli che esistono ancora e che l'utente può leggere.
    pub(super) fn legami(&self, chi: &Chi, di: &str) -> Vec<Value> {
        self.db.righe("SELECT tipo, id FROM legami WHERE di=? ORDER BY creato", &[&di]).unwrap_or_default().into_iter().filter_map(|x| {
            if self.db.riga("SELECT 1 AS x FROM stati WHERE id=? AND stato='cestino'", &[&s(&x, "id")]).ok()?.is_some() { return None }
            let nome = if s(&x, "tipo") == "progetto" { s(&self.progetto(chi, s(&x, "id"), false).ok()?, "nome").to_string() } else { s(&self.conversazione(chi, s(&x, "id")).ok()?, "titolo").to_string() };
            Some(json!({"tipo": x["tipo"], "id": x["id"], "nome": nome}))
        }).collect()
    }

    /// Dai riferimenti di una chat (e del suo progetto) i brani più utili per la domanda, entro `spazio` caratteri in tutto.
    pub(super) fn brani_dei_legami(&self, chi: &Chi, conv: &str, prog: Option<&str>, domanda: &str, spazio: usize) -> Vec<Value> {
        let mut l = self.legami(chi, conv);
        if let Some(p) = prog { for x in self.legami(chi, p) { if !l.iter().any(|y| y["id"] == x["id"]) && s(&x, "id") != conv { l.push(x) } } }
        if l.is_empty() { return vec![] }
        let chiavi: Vec<String> = domanda.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|p| p.chars().count() > 3).map(String::from).collect();
        let quota = (spazio / l.len()).max(1200);
        l.iter().filter_map(|x| {
            let progetto = s(x, "tipo") == "progetto";
            let testo = if progetto { self.progetto_in_testo(chi, &self.progetto(chi, s(x, "id"), false).ok()?).ok()? } else { self.chat_in_testo(&self.conversazione(chi, s(x, "id")).ok()?, "#").ok()? };
            let pezzi = blocchi(&testo, 1100);
            // Si tengono i brani che parlano della domanda; se nessuno ne parla, l'inizio e la fine, che dicono di che lavoro si tratta e come è finito.
            let mut voti: Vec<(usize, usize)> = pezzi.iter().enumerate().map(|(i, b)| { let b = b.to_lowercase(); (chiavi.iter().filter(|k| b.contains(k.as_str())).count(), i) }).collect();
            let mut scelti: Vec<usize> = vec![];
            let mut usati = 0;
            if voti.iter().all(|v| v.0 == 0) { let n = pezzi.len(); voti = (0..n).map(|i| (n - i.min(n - 1 - i), i)).collect(); }
            voti.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            for (_, i) in voti { if usati + pezzi[i].len() > quota && !scelti.is_empty() { continue } usati += pezzi[i].len(); scelti.push(i); if usati >= quota { break } }
            scelti.sort();
            let corpo = scelti.iter().map(|i| pezzi[*i].as_str()).collect::<Vec<_>>().join("\n[...]\n");
            Some(json!({"titolo": format!("{} «{}»", if progetto { "Progetto" } else { "Chat" }, s(x, "nome")), "url": "", "origine": "Riferimento", "testo": corpo.chars().take(quota + 400).collect::<String>()}))
        }).collect()
    }

    /// La sintesi per trasferire il lavoro: il modello legge tutto a pezzi, prende appunti e li fonde in un documento.
    pub(super) async fn sintesi(self: &Arc<Self>, chi: &Chi, conv: &str, cosa: &Value, m: &Modello, mo: Motore, v: &Arc<Vivo>) -> Result<()> {
        let (titolo, materiale, fisso) = if s(cosa, "tipo") == "progetto" {
            let p = self.progetto(chi, s(cosa, "id"), false)?;
            // Le istruzioni e gli elenchi si copiano tali e quali: il modello potrebbe alterarli.
            let mut fisso = String::new();
            if !s(&p, "istruzioni").trim().is_empty() { fisso += &format!("## Istruzioni del progetto (testo originale)\n\n{}\n\n", s(&p, "istruzioni").trim()); }
            let d: Vec<String> = self.db.righe("SELECT nome FROM documenti WHERE progetto=? ORDER BY creato", &[&s(&p, "id")])?.iter().map(|x| format!("- {}", s(x, "nome"))).collect();
            if !d.is_empty() { fisso += &format!("## Documenti di riferimento\n\n{}\n\n", d.join("\n")); }
            let f: Vec<String> = self.db.righe("SELECT percorso, length(testo) AS n FROM sorgenti WHERE progetto=? ORDER BY percorso", &[&s(&p, "id")])?.iter().map(|x| format!("- {} ({} caratteri)", s(x, "percorso"), x["n"])).collect();
            if !f.is_empty() { fisso += &format!("## File del progetto\n\n{}\n\n", f.join("\n")); }
            (s(&p, "nome").to_string(), self.progetto_in_testo(chi, &p)?, fisso)
        } else {
            let c = self.conversazione(chi, s(cosa, "id"))?;
            (s(&c, "titolo").to_string(), self.chat_in_testo(&c, "#")?, String::new())
        };
        ensure!(parole(&materiale) > 30, "c'è troppo poco da riassumere");
        // La lingua è quella in cui scrive l'utente; nel dubbio l'italiano, che è la lingua dell'app.
        let richieste = self.db.righe("SELECT m.testo FROM messaggi m JOIN conversazioni c ON c.id=m.conv WHERE m.ruolo='user' AND (c.id=?1 OR c.progetto=?1) ORDER BY m.id DESC LIMIT 30", &[&s(cosa, "id")])?.iter().map(|x| s(x, "testo").to_string()).collect::<Vec<_>>().join(". ");
        let lingua = crate::lingua::rileva(&richieste).or_else(|| crate::lingua::rileva(&materiale)).unwrap_or("Italian");
        let sezioni = if lingua == "Italian" { "\"## Scopo\", \"## Contesto e vincoli\", \"## Decisioni prese\", \"## Stato attuale\", \"## Dati e riferimenti importanti\", \"## Problemi aperti\", \"## Prossimi passi\"".to_string() }
            else { format!("\"## Goal\", \"## Context and constraints\", \"## Decisions taken\", \"## Current state\", \"## Important data and references\", \"## Open problems\", \"## Next steps\"{}", if lingua == "English" { String::new() } else { format!(" (translate these headings into {lingua})") }) };
        let p = Penna { mo, m, v };
        let mut pezzi = blocchi(&materiale, 9000);
        // Di un lavoro lunghissimo contano soprattutto l'inizio (gli scopi) e la parte recente.
        let saltati = pezzi.len().saturating_sub(60);
        if saltati > 0 { let coda = pezzi.split_off(pezzi.len() - 50); pezzi.truncate(10); pezzi.extend(coda); }
        let mut appunti: Vec<String> = vec![];
        if pezzi.len() == 1 { appunti.push(pezzi[0].clone()); } else {
            for (i, b) in pezzi.iter().enumerate() {
                v.di(json!({"stato": format!("leggo la parte {} di {}", i + 1, pezzi.len())}));
                let a = self.penna(&p, &format!("You take handover notes from one part of a long piece of work, so that someone else can continue it without reading the original. Write in {lingua}. Output only bullet points, no comments."),
                    &format!("From this part extract everything needed to continue elsewhere: goals, requirements and preferences stated by the user, decisions taken and why, facts, data, exact names, numbers, file names and identifiers, what was done, what failed, what is still open. Skip greetings and repetitions.\n\nPART {} OF {}:\n{b}", i + 1, pezzi.len()), 800, 0.2, false).await?.0;
                if !a.trim().is_empty() { appunti.push(a); }
            }
        }
        // Se gli appunti sono troppi per una sola lettura, si condensano a gruppi.
        while appunti.iter().map(String::len).sum::<usize>() > 16000 && appunti.len() > 1 {
            let mut nuovi = vec![];
            for (i, g) in appunti.chunks(4).enumerate() {
                v.di(json!({"stato": format!("riordino gli appunti ({})", i + 1)}));
                nuovi.push(self.penna(&p, &format!("You merge handover notes. Write in {lingua}. Keep every distinct fact, decision, name and number; remove duplicates. Output only bullet points."), &g.join("\n\n"), 900, 0.2, false).await?.0);
            }
            if nuovi.iter().map(String::len).sum::<usize>() >= appunti.iter().map(String::len).sum::<usize>() { appunti = nuovi; break }
            appunti = nuovi;
        }
        let testa = format!("# Sintesi per il trasferimento: {titolo}\n\n*Da incollare o allegare in una nuova chat, in un altro progetto o in un'altra AI per continuare il lavoro. Preparata il {}.*\n\n{fisso}", data(adesso()));
        self.mostra(v, &testa);
        v.di(json!({"stato": "scrivo la sintesi"}));
        let mut corpo = String::new();
        for giro in 0..2 {
            let sis = format!("{}{}", format!("You write a handover document so that another person or another AI can continue this work with no access to the original. Write in {lingua}. Be compact but complete: keep exact names, numbers, file names and decisions; do not invent anything; if something is unknown, say so. Use exactly these Markdown sections, in this order: {sezioni}. Every sentence must be in {lingua}. Output only the document sections, with no title and no preface."), if giro == 0 { String::new() } else { format!(" IMPORTANT: the previous attempt was written in the wrong language. Write ONLY in {lingua}.") });
            if giro > 0 { v.di(json!({"stato": "riscrivo la sintesi nella lingua giusta"})); self.mostra(v, &testa); }
            let t = self.penna(&p, &sis, &format!("MATERIAL:\n{}", appunti.join("\n\n").chars().take(22000).collect::<String>()), 2200, 0.3, true).await?.0;
            // Se il modello ha scritto in un'altra lingua, si rifà una volta.
            let giusta = crate::lingua::rileva(&t).is_none_or(|x| x == lingua);
            if corpo.is_empty() || giusta { corpo = t; }
            if giusta { break }
        }
        ensure!(parole(&corpo) > 20, "il modello non è riuscito a scrivere la sintesi: riprova o scegli un modello più capace");
        let doc = format!("{testa}{}\n", corpo.trim());
        let nota = format!("Ecco la sintesi di **{titolo}**: {} parole al posto di {}.{}\n\nPer continuare altrove, apri il file qui sotto e scaricalo o copialo in una nuova chat, in un altro progetto o in un'altra AI. È un riassunto scritto dal modello: per avere ogni parola usa «Esporta tutto».",
            parole(&doc), parole(&materiale), if saltati > 0 { format!(" Il lavoro è molto lungo: ho letto l'inizio e la parte più recente, saltando {saltati} blocchi centrali.") } else { String::new() });
        self.opera_consegna(chi, conv, v, "", &json!({"titolo": titolo}), &format!("Sintesi - {titolo}"), &doc, &nota)
    }
}

#[cfg(test)]
mod prove {
    #[test]
    fn date() {
        assert_eq!(super::data(0), "01/01/1970");
        assert_eq!(super::data(1_798_156_800), "25/12/2026");
        assert_eq!(super::data(1_709_164_800), "29/02/2024");
    }
}
