//! Pilota automatico: dalla richiesta scritta a mano ricava tipo di progetto, fonti e modelli, senza che l'utente scelga nulla.
use crate::motori::{Catalogo, Modello};
use regex::Regex;
use std::sync::LazyLock;

fn r(p: &str) -> Regex { Regex::new(p).unwrap() }
macro_rules! re { ($n:ident, $p:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| r($p)); }; }

re!(VERBO, r"(?i)\b(crea\w*|compon\w*|arrangia\w*|fai|fammi|facciamo|scriv\w*|svilupp\w*|programma(mi)?|costrui\w*|realizz\w*|progett\w*|model[le]\w*|genera\w*|prepara\w*|disegn\w*|simul\w*|calcol\w*|tracci\w*|vorrei|voglio|mi serve|ho bisogno|create|make|build|write|design|develop)\b");
re!(DOMANDA, r"^\s*(come (si|posso|funziona)|cos'?è|che cos|perch|spiega\w*|qual\w*|quando|chi|dove|quant\w*|differenz\w*|cosa (è|sono|significa)|what|why|how|who|when|traduc\w*|riassum\w*|corregg\w*|riscriv\w*)\b");
re!(MEDIA, r"\b(immagin[ei]|foto(grafi[ae])?|illustrazion[ei]|poster|ritratt[oi]|sfond[oi]|wallpaper|logo|icona|video|filmat[oi]|clip|picture|image|disegno)\b");
re!(TESTI, r"\b(email|e-mail|mail|lettera|libro|romanzo|racconto|poesia|articolo|tesi|trattato|saggio|riassunto|traduzione|capitolo|discorso|post|curriculum|relazione|frase|frasi|testo|messaggio)\b");

/// Strumento nominato in modo esplicito: vince su tutto.
static ESPLICITI: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| [
    (r"\bfreecad\b", "freecad"), (r"\bblender\b", "blender"), (r"\bunreal\b|\bue5\b", "unreal"), (r"\bunity\b", "unity"), (r"\bgodot\b|\bgdscript\b", "godot"),
    (r"\belectron\b", "electron"), (r"\bestension\w*\b.{0,30}\b(chrome|firefox|edge|browser|chromium)\b|\b(chrome|firefox|browser) extension\b", "estensione"),
    (r"\bc\+\+|\bcpp\b", "cpp"), (r"\bc#|\bwinforms\b|(^|\s)\.net\b", "csharp"), (r"\bpowershell\b|\bbash\b|\bshell\b", "script"), (r"\boslo\b|\bzemax\b|\bray ?trac\w*|\boptiland\b", "ottica"),
    (r"\bapk\b|\bandroid\b|\bkotlin\b", "android"), (r"\bphp\b|\brust\b|\bsql\b|\bjava\b|\bgolang\b|\bmatlab\b|\bfortran\b|\barduino\b", "codice"),
].into_iter().map(|(p, t)| (r(p), t)).collect());

/// Oggetto richiesto: vale quello nominato per primo.
static OGGETTI: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| [
    (r"\bmidi\b|\bmp3\b|\bmelodi[ae]\b|\bbrano\b|\bmusica\b|\bmusichetta\b|\bcanzon[ei]\b|\bcolonna sonora\b|\bjingle\b|\bbase musicale\b|\bsuoneria\b|\bninna nanna\b|\bsong\b", "musica"),
    (r"\b(video)?gioc(o|hi|hino)\b|\bgame\b|\bsito\b|\bpagina web\b|\bweb ?app\b|\bapp(licazione)? web\b|\blanding\b|\bhtml\b|\bjavascript\b|\bcalcolatrice\b|\bwebsite\b", "web"),
    (r"\bapp(licazione)?\b.{0,25}\b(telefon\w*|cellulare|smartphone|mobile)\b", "android"),
    (r"\bobiettiv[oi] (ottic\w*|fotografic\w*)\b|\bdoppiett\w*|\btripletto\b|\bsistema ottico\b|\b(lente|lenti)\b.{0,40}\b(progett\w*|ottimizz\w*|aberrazion\w*|spot|focale|asferic\w*)\b|\bprogett\w*\b.{0,20}\b(lente|lenti)\b", "ottica"),
    (r"\bstaff[ae]\b|\bflang[ei]a?\b|\bingranagg\w*|\bpezz[oi] mecc\w*|\bpezzo\b|\bsupporto\b|\bstep\b|\bstl\b|\bcad\b|\bstampa(re)?( in)? 3d\b|\bbracket\b|\bscatola\b.{0,30}\bmm\b", "cad"),
    (r"\bmesh\b|\bmodell[oi] 3d\b|\basset\b|\bglb\b|\bobj\b|\bpersonaggio 3d\b|\b3d model\b|\btridimensional\w*", "3d"),
    (r"\bprogramma (per )?windows\b|\bprogramma\b.{0,30}\b(finestr\w*|desktop|pc)\b|\binterfaccia grafica\b|\bgui\b|\btkinter\b|\bpyside\b|\bpyqt\b|\bexe\b|\beseguibile\b", "python"),
    (r"\bpython\b|\bscript\b|\bfunzione che\b|\balgoritmo\b|\bprogramma\b|\bsoftware\b", "codice"),
    (r"\b(metalen\w*|metasuperfic\w*|metasurface\w*|plasmon\w*|plasm[ai]\b|reticol\w*|diffratt\w*|diffrazion\w*|fresnel|guida d'onda|mie\b|multistrat\w*|orbita\w*|equazion\w* differenzial\w*|circuit\w*|filtro (rc|lc|rlc)|cinetic\w*|reazion\w*|trave\b|integrale|spettro|grafico|traiettori\w*|campo (elettric|magnetic)\w*|decadiment\w*|fusione nuclear\w*)", "scienza"),
    (r"\bapp\b|\bapplicazione\b|\bapplicativo\b|\bgestionale\b|\bpiattaforma\b|\bdashboard\b|\bcruscotto\b|\bsistema\b.{0,30}\b(gesti\w*|prenota\w*|magazzino|ordini|clienti|fatture)\b", "web"),
].into_iter().map(|(p, t)| (r(p), t)).collect());

/// Tipo di progetto da creare da soli, se la richiesta è di costruire qualcosa. "3d" vuol dire mesh da testo.
pub fn progetto(testo: &str) -> Option<&'static str> {
    let t: String = testo.to_lowercase().chars().take(500).collect();
    if DOMANDA.is_match(&t) { return None }
    let v = VERBO.find(&t)?;
    let media = MEDIA.find_at(&t, v.start()).map(|m| m.start()).unwrap_or(usize::MAX);
    let scritto = TESTI.find_at(&t, v.end()).map(|m| m.start()).unwrap_or(usize::MAX);
    let primo = OGGETTI.iter().filter_map(|(p, k)| p.find_at(&t, v.start()).map(|m| (m.start(), *k))).min_by_key(|x| x.0);
    let esplicito = ESPLICITI.iter().filter_map(|(p, k)| p.find(&t).map(|m| (m.start(), *k))).next();
    let inizio = primo.map(|x| x.0).into_iter().chain(esplicito.map(|x| x.0)).min()?;
    // "Crea un'immagine di un gioco" è un'immagine; "scrivi una email sull'app" è un testo.
    if media.min(scritto) < inizio { return None }
    esplicito.or(primo).map(|x| x.1)
}
/// Vero se sembra una richiesta di costruire qualcosa ma le regole non sanno cosa: decide il modello.
pub fn incerto(testo: &str) -> bool {
    let t: String = testo.to_lowercase().chars().take(500).collect();
    static COSTRUIRE: LazyLock<Regex> = LazyLock::new(|| r(r"\b(crea(mi)?|svilupp\w*|costrui\w*|realizz\w*|progett\w*|simul\w*|automatizz\w*|build|develop)\b"));
    t.split_whitespace().count() > 3 && !DOMANDA.is_match(&t) && COSTRUIRE.is_match(&t) && !MEDIA.is_match(&t) && !TESTI.is_match(&t)
}
pub const SCELTE: &[&str] = &["chat", "web", "codice", "scienza", "cad", "android", "python"];
pub const CHIEDI_TIPO: &str = "Classify the request. Examples: Crea un piano di allenamento = chat. Progetta una lezione di storia = chat. Costruisci un registro delle spese = web. Realizza un convertitore di file = codice. Simula il traffico in una città = scienza. chat = text, ideas, explanation. web = website, browser app or game. codice = script or source code. scienza = scientific or engineering calculation or simulation. cad = mechanical part. android = phone app. python = desktop program with windows. Reply with one word only.";

re!(ARTICOLI, r"\b(paper|articol[oi] scientific\w*|pubblicazion\w*|letteratura scientific\w*|arxiv|pubmed|stato dell'arte|studi (recenti|clinici|scientifici)|studio clinico|meta-?analisi|evidenz\w* scientific\w*|peer.?review\w*|doi)\b");
re!(ATTUALE, r"\b(notizi\w*|news|ultim'ora|ultime (novità|notizie)|aggiornament\w* (su|sul|sulla|sulle|dal)|oggi|ieri|stamattina|questa settimana|questo mese|attualmente|in questo momento|quotazion\w*|in borsa|mercat[oi]|geopolitic\w*|elezion\w*|guerra in|guerra tra|202[6-9]|crisi|inflazione|tassi)\b");
re!(ENCICLOPEDIA, r"^\s*(chi (è|era|sono|erano|ha)|cos'?è|che cos'?è|cosa (è|sono)|quando (è|fu|nacque|morì|ha)|dove (si trova|è)|qual (è|era)|quali sono|quant[oiae]|storia d|in che anno|who|when|where|what is)\b");
re!(PERSONALE, r"\b(io|mio|mia|miei|mie|mi chiamo|ti chiami|sei tu|tu sei|puoi)\b");

/// Dove cercare da soli: "paper", "notizie", "web" oppure "" (non serve).
pub fn ricerca(testo: &str) -> &'static str {
    let t = testo.to_lowercase();
    re!(ELABORA, r"^\s*(traduc|riassum|corregg|riscriv|translate|scriv|crea|fammi)");
    if ELABORA.is_match(&t) && !ARTICOLI.is_match(&t) { return "" }
    if ARTICOLI.is_match(&t) { return "paper" }
    // Un testo lungo è materiale da elaborare: non va mandato ai motori di ricerca.
    if t.chars().count() > 300 || t.lines().count() > 4 { return "" }
    if (DOMANDA.is_match(&t) || t.contains('?') || t.contains("notizi") || t.contains("news") || t.contains("aggiorna")) && ATTUALE.is_match(&t) && !PERSONALE.is_match(&t) { return "notizie" }
    if ENCICLOPEDIA.is_match(&t) && !PERSONALE.is_match(&t) { return "web" }
    ""
}
/// Problemi in cui pensare più a lungo cambia davvero il risultato.
pub fn ragiona(testo: &str) -> bool {
    re!(DIFFICILE, r"\b(dimostra\w*|ottimizza\w*|passo (dopo|per) passo|risolvi|analizza a fondo|ragiona\w*|confronta\w* .* e |teorema|deriva l'equazione|prove that)\b");
    DIFFICILE.is_match(&testo.to_lowercase())
}
/// Il DOI di un articolo citato nella richiesta.
/// "Traduci il documento in inglese": la richiesta riguarda un file intero, non il testo del messaggio.
pub fn traduci_documento(t: &str) -> bool {
    let t: String = t.to_lowercase().chars().take(300).collect();
    regex::Regex::new(r"\b(traduc\w*|tradur\w*|translat\w*)\b.{0,60}\b(documento|file|libro|pdf|testo allegato|allegato|manuale|articolo|capitoli|tutto|intero|document|book|paper|whole|entire)\b").unwrap().is_match(&t)
}

/// Un film di più inquadrature (storyboard, cortometraggio, video lungo): restituisce la durata in secondi.
pub fn film(t: &str) -> Option<u64> {
    let t: String = t.to_lowercase().chars().take(600).collect();
    let re = |p: &str| regex::Regex::new(p).unwrap();
    if !re(r"\b(crea|genera|fai|fammi|realizza|produci|gira|monta|voglio|vorrei|create|generate|make|prepara)\w*\b").is_match(&t) { return None }
    let durata = re(r"(\d{1,3})\s*(secondi|sec\b|s\b|seconds|minut[oi]|min\b|minutes?)").captures(&t).map(|c| c[1].parse::<u64>().unwrap_or(0) * if c[2].starts_with("min") { 60 } else { 1 }).filter(|_| re(r"\b(video|filmato|film|clip|corto\w*|trailer|spot|animazione|storyboard)\b").is_match(&t));
    let genere = re(r"\b(storyboard|cortometraggio|corto animato|short film|trailer|spot pubblicitario|più scene|piu scene|diverse scene|multiple scenes|\d+ (scene|inquadrature|shots|scenes))\b").is_match(&t);
    match durata { Some(d) if d > 6 => Some(d.min(48)), Some(_) if !genere => None, _ if genere => Some(durata.unwrap_or(20).max(8)), _ => None }
}

pub fn doi(testo: &str) -> Option<String> {
    re!(DOI, r#"\b10\.\d{4,9}/[^\s"<>\[\]]+"#);
    let d = DOI.find(testo)?.as_str().trim_end_matches(['.', ',', ';', ':', '?', '!', '\'', '»']);
    // Una parentesi finale fa parte del DOI solo se è stata aperta dentro il DOI.
    Some(if d.ends_with(')') && d.matches('(').count() < d.matches(')').count() { &d[..d.len() - 1] } else { d }.to_string())
}
/// Sul telefono si creano solo i progetti che il telefono sa provare da solo.
pub fn progetto_telefono(tipo: &str) -> &'static str {
    match tipo { "web" => "web", "musica" => "musica", "scienza" | "ottica" => "scienza", "cad" | "freecad" | "blender" | "3d" => "cad", _ => "codice" }
}
/// Modello migliore per il telefono: deve lasciare spazio ad Android, che ne usa più di metà.
pub fn adatto_al_telefono(m: &Modello, ram: u64) -> bool {
    // Un modello di immagini resta in memoria solo mentre disegna, ma tutto insieme: deve stare in poco più di metà della RAM.
    if m.tipo == "testo" { m.byte() / 1_000_000 <= ram * 300 } else { m.byte() / 1_000_000 <= ram * 600 }
}
/// Modelli tra cui scegliere su un telefono: (modello, giudizio). Il consigliato è il più capace che lascia un buon margine.
pub fn scelte_telefono(cat: &Catalogo, ram: u64) -> Vec<(Modello, &'static str)> {
    let mut v: Vec<&Modello> = cat.modelli.iter().filter(|m| m.tipo == "testo" && m.remoto.is_none() && !m.id.starts_with("mio-") && m.byte() / 1_000_000 <= ram * 400).collect();
    v.sort_by_key(|m| m.byte());
    let c = v.iter().filter(|m| adatto_al_telefono(m, ram) && m.adatto_a.iter().any(|a| a == "chat")).map(|m| m.byte()).max().unwrap_or(0);
    v.into_iter().map(|m| (m.clone(), if m.byte() == c { "consigliato" } else if !adatto_al_telefono(m, ram) { "pesante" } else if m.byte() < c { "leggero" } else { "codice" })).collect()
}

/// Tra i modelli offerti da un servizio in rete: (id, contesto, punteggio), dal più adatto.
pub fn ordina_remoti(v: &serde_json::Value) -> Vec<(String, u64, i64)> {
    re!(ALTRO, r"(?i)(embed|whisper|tts|imagen|veo|guard|rerank|aqa|image|audio|live|moderation|dall|speech|orpheus|lyria|robotics|computer-use|transcri|ocr)");
    re!(TAGLIA, r"(?i)(?:^|[^a-z0-9.])(\d{1,4})b(?:[^a-z0-9]|$)");
    re!(VERSIONE, r"gemini-(\d+(?:\.\d+)?)");
    let mut o: Vec<(String, u64, i64)> = v["data"].as_array().or(v["models"].as_array()).into_iter().flatten().filter_map(|x| {
        let id = x["id"].as_str().or(x["name"].as_str())?;
        if ALTRO.is_match(id) { return None }
        let ctx = x["context_length"].as_u64().or(x["context_window"].as_u64()).unwrap_or(32768);
        let mut p = (ctx / 50_000).min(20) as i64;
        if id.ends_with(":free") { p += 200 }
        if let Some(t) = TAGLIA.captures_iter(id).filter_map(|c| c[1].parse::<i64>().ok()).max() { p += (t / 4).min(100) }
        if let Some(n) = VERSIONE.captures(id).and_then(|c| c[1].parse::<f64>().ok()) { p += (n * 10.0) as i64 }
        if id.contains("flash") && !id.contains("lite") { p += 60 }
        if id.contains("preview") || id.contains("exp") { p -= 8 }
        Some((id.to_string(), ctx, p))
    }).collect();
    o.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    o
}
/// Parole da cercare nelle notizie; vuoto = prime pagine.
pub fn tema_notizie(testo: &str) -> String {
    const VIA: &str = " notizie notizia news ultime ultima ultimi oggi ieri adesso ora attualmente aggiornamenti aggiornate aggiornami dimmi dammi fammi trova cerca quali quale sono sulla sullo sugli sulle sull sul dalla dal della dello delle degli dell del dei nel nella nelle negli come vanno stanno cosa succede successo sta stanno accadendo principali più recenti questa questo settimana mese giorno per con una uno the latest today about che ci ";
    testo.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|p| p.chars().count() > 2 && !VIA.contains(&format!(" {p} "))).take(8).collect::<Vec<_>>().join(" ")
}
pub fn indirizzi(testo: &str) -> Vec<String> {
    re!(LINK, r#"https?://[^\s<>"')\]]+"#);
    LINK.find_iter(testo).take(2).map(|m| m.as_str().trim_end_matches(['.', ',', ';']).to_string()).collect()
}
pub fn nome_progetto(testo: &str) -> String {
    let t = VERBO.replace(testo.lines().next().unwrap_or(""), "").trim_start_matches(|c: char| !c.is_alphanumeric()).to_string();
    static ARTICOLO: LazyLock<Regex> = LazyLock::new(|| r(r"(?i)^(mi |per me )?(un[oa]?['’]? ?|il |lo |la |a |an |the )"));
    let t = ARTICOLO.replace(&t, "").to_string();
    let mut n = String::new();
    for p in t.split_whitespace() {
        if n.chars().count() + p.chars().count() > 42 { break }
        if !n.is_empty() { n.push(' ') }
        n += p;
    }
    let mut c = n.trim_matches(|c: char| !c.is_alphanumeric()).chars();
    match c.next() { Some(a) => a.to_uppercase().chain(c).collect(), None => "Nuovo progetto".into() }
}

/// Come gira un modello su questo PC: "veloce", "medio", "lento" o "troppo", con la spiegazione per l'utente.
/// RAM e memoria video in GB. È una stima prudente dalle dimensioni dei file: l'utente può installare comunque.
pub fn giudizio(m: &Modello, ram: u64, video: u64) -> (&'static str, String) {
    let (ram, video) = (ram as f64, video as f64);
    let tot = m.byte() as f64 / 1e9;
    if m.tipo == "testo" {
        // Oltre ai pesi serve memoria per il testo in lavorazione.
        let serve = tot * 1.15 + 1.2;
        if video >= serve { return ("veloce", "Entra tutto nella scheda video: veloce".into()) }
        if video >= 4.0 && video >= serve * 0.4 && serve <= video + ram - 4.0 { return ("medio", "In parte sulla scheda video e in parte in RAM: velocità media".into()) }
        if serve <= ram - 3.0 {
            return if tot <= 3.5 { ("medio", "Piccolo: risponde bene anche senza scheda video".into()) } else { ("lento", "Senza una scheda video adatta funziona, ma risponde lentamente".into()) }
        }
        return ("troppo", format!("Troppo grande per questo PC: servono circa {} GB tra scheda video e RAM", serve.ceil() + 3.0));
    }
    if m.tipo == "voce" { return if tot + 3.0 <= ram { ("veloce", "Funziona su questo PC anche senza scheda video".into()) } else { ("lento", "Su questo PC può essere lento: scegli un modello più piccolo".into()) } }
    // Immagini, video e 3D: i pezzi del modello passano uno alla volta dalla scheda video, il resto aspetta in RAM.
    let grande = m.file.iter().map(|f| f.byte).max().unwrap_or(0) as f64 / 1e9;
    let entra = tot <= ram + video - 3.0;
    if entra && video >= grande * 1.25 + 1.5 { return ("veloce", "Adatto a questa scheda video".into()) }
    if entra && video >= 6.0 { return ("medio", "Entra a fatica nella scheda video: funziona, ma più lento".into()) }
    if video < 6.0 && tot <= ram - 3.0 { return ("lento", "Senza scheda video è possibile ma molto lento: minuti per un'immagine, ore per un video".into()) }
    ("troppo", format!("Troppo grande per questo PC: servono una scheda video da almeno {} GB e {} GB di RAM", ((grande * 1.1 + 1.5).ceil() as u64).max(6), (tot + 3.0 - (grande * 1.1 + 1.5).max(6.0)).ceil().max(8.0)))
}

/// I modelli migliori per questo PC: RAM e memoria video in GB, spazio libero in byte.
/// Per ogni attività vince il più capace tra quelli che girano bene; uno che entra tutto nella scheda video vale più di uno più grande ma lento.
pub fn consigliati(cat: &Catalogo, ram: u64, video: u64, liberi: u64) -> Vec<Modello> {
    let mut v: Vec<Modello> = vec![];
    let voto = |m: &Modello, a: &str| -> f64 {
        let gb = m.byte() as f64 / 1e9;
        let peso = match giudizio(m, ram, video).0 {
            "veloce" => 1.0,
            // Un modello piccolo senza scheda video resta reattivo; uno grande diviso tra scheda e RAM molto meno.
            "medio" if m.tipo == "testo" && video < 4 => 0.6,
            "medio" => 0.3,
            "lento" if m.tipo == "testo" && gb <= ram as f64 / 3.0 => 0.25,
            "lento" if m.tipo == "testo" => 0.1,
            _ => 0.0,
        };
        // Per programmare, a parità, meglio un modello nato per il codice.
        // A parità di dimensioni vince il modello più versatile.
        gb * peso * (1.0 + 0.03 * m.adatto_a.len() as f64) * if a == "codice" && m.adatto_a.len() > 3 { 0.85 } else { 1.0 }
    };
    let migliore = |tipo: &str, a: &str| cat.modelli.iter().filter(|m| m.tipo == tipo && m.remoto.is_none() && !m.id.starts_with("mio-") && m.adatto_a.iter().any(|x| x == a) && voto(m, a) > 0.0)
        .max_by(|x, y| voto(x, a).total_cmp(&voto(y, a))).cloned();
    if let Some(m) = migliore("testo", "chat") { v.push(m) }
    if !v.iter().any(|m| m.adatto_a.iter().any(|a| a == "codice")) { if let Some(m) = migliore("testo", "codice") { v.push(m) } }
    for (t, a) in [("immagine", "modifica"), ("video", "video"), ("3d", "3d")] { if let Some(m) = migliore(t, a) { v.push(m) } }
    let mut usati = 8_000_000_000;
    v.retain(|m| { let b = m.byte(); if usati + b < liberi { usati += b; true } else { false } });
    v
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn riconosce_il_progetto() {
        for (t, a) in [
            ("Crea un gioco di macchine", Some("web")), ("fammi un sito per il mio bar", Some("web")), ("Crea un'app Android per la spesa", Some("android")), ("sviluppa un'applicazione per telefono che conta i passi", Some("android")),
            ("Crea un gioco in Godot", Some("godot")), ("voglio un gioco in Unity con le astronavi", Some("unity")), ("crea un livello in Unreal", Some("unreal")), ("Crea una staffa 60x40 con quattro fori", Some("cad")),
            ("disegna un ingranaggio in formato STEP", Some("cad")), ("con FreeCAD crea una flangia", Some("freecad")), ("crea un vaso in Blender", Some("blender")), ("crea un modello 3D di un drago", Some("3d")), ("genera un asset spada per il mio videogioco", Some("3d")),
            ("Scrivi un programma in C++ che ordina numeri", Some("cpp")), ("scrivi uno script PowerShell per rinominare file", Some("script")), ("crea un'estensione per Chrome che blocca siti", Some("estensione")), ("scrivi uno script python che legge un csv", Some("codice")),
            ("crea un programma Windows con interfaccia grafica per le note", Some("python")), ("scrivi una pagina PHP per i contatti", Some("codice")), ("Progetta un doppietto acromatico f=100 mm", Some("ottica")), ("simula una metalente a 1550 nm", Some("scienza")),
            ("calcola la riflettanza di un multistrato", Some("scienza")), ("calcola l'orbita di un satellite", Some("scienza")),
            ("Componi una melodia allegra per pianoforte", Some("musica")), ("crea una canzone rock con batteria", Some("musica")), ("fammi un jingle in MIDI", Some("musica")), ("scrivi il testo di una canzone d'amore", None), ("crea un gioco con la musica", Some("web")), ("Crea un'immagine di un gioco da tavolo", None), ("fammi un video di un gatto", None), ("scrivi una email per presentare la mia app", None), ("scrivi un libro sui giochi", None), ("come si crea un gioco?", None),
            ("Ciao, come stai?", None), ("Traduci in inglese: crea un sito", None), ("spiega cos'è un plasma", None), ("scrivi una poesia sul mare", None),
        ] { assert_eq!(progetto(t), a, "{t}"); }
        assert_eq!(progetto("Sviluppa un sistema che gestisce le prenotazioni di un ristorante"), Some("web"));
        assert!(incerto("realizza un registro delle spese di casa") && !incerto("Ciao come va oggi amico") && !incerto("crea un'immagine di un castello medievale"));
    }
    #[test]
    fn sceglie_le_fonti() {
        for (t, a) in [("Ci sono paper recenti sulle metalenti?", "paper"), ("studi clinici sull'aspirina", "paper"), ("Quali sono le notizie di oggi sull'economia?", "notizie"), ("Come vanno i mercati oggi?", "notizie"), ("ultime notizie geopolitica", "notizie"),
            ("Chi era Enrico Fermi?", "web"), ("Qual è la capitale della Francia?", "web"), ("Ciao, come ti chiami?", ""), ("Scrivi una poesia", ""), ("Qual è il mio nome?", ""), ("Traduci: oggi piove", "")] { assert_eq!(ricerca(t), a, "{t}"); }
        assert_eq!(ricerca(&format!("chi è costui? {}", "parola ".repeat(80))), "");
        assert_eq!(indirizzi("leggi https://arxiv.org/abs/1234.5, e poi (http://a.it/x)"), ["https://arxiv.org/abs/1234.5", "http://a.it/x"]);
    }
    #[test]
    fn doi_telefono_e_remoti() {
        for (t, a) in [("leggi https://doi.org/10.1126/science.aaf6644.", Some("10.1126/science.aaf6644")), ("riassumi (10.1016/S0140-6736(20)30183-5)", Some("10.1016/S0140-6736(20)30183-5")), ("doi:10.1038/s41565-017-0034-6?", Some("10.1038/s41565-017-0034-6")), ("versione 10.5/2", None)] { assert_eq!(doi(t).as_deref(), a, "{t}"); }
        let c: Catalogo = serde_json::from_str(include_str!("../catalogo.json")).unwrap();
        let meglio = |ram| c.modelli.iter().filter(|m| m.tipo == "testo" && adatto_al_telefono(m, ram)).max_by_key(|m| m.byte()).map(|m| m.id.as_str());
        assert_eq!((meglio(4), meglio(6), meglio(8)), (Some("qwen3.5-0.8b"), Some("qwen3.5-2b"), Some("qwen3.5-2b")));
        let sc = |ram| scelte_telefono(&c, ram).iter().map(|x| format!("{} {}", x.0.id, x.1)).collect::<Vec<_>>();
        assert_eq!(sc(6), ["qwen3.5-0.8b leggero", "qwen3.5-2b consigliato"]);
        assert_eq!(sc(8), ["qwen3.5-0.8b leggero", "qwen3.5-2b consigliato", "qwen3.5-4b pesante"]);
        assert_eq!(sc(12), ["qwen3.5-0.8b leggero", "qwen3.5-2b leggero", "qwen3.5-4b consigliato", "qwen2.5-coder-7b pesante"]);
        assert_eq!(sc(16), ["qwen3.5-0.8b leggero", "qwen3.5-2b leggero", "qwen3.5-4b consigliato", "qwen2.5-coder-7b codice", "qwen3.5-9b pesante"]);
        let o = ordina_remoti(&serde_json::json!({"data": [{"id": "a/x-8b:free"}, {"id": "a/x-70b:free", "context_length": 131072}, {"id": "a/y-400b"}, {"id": "text-embedding-1"}]}));
        assert_eq!(o.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["a/x-70b:free", "a/x-8b:free", "a/y-400b"]);
        let o = ordina_remoti(&serde_json::json!({"data": [{"id": "models/gemini-2.5-flash"}, {"id": "models/gemini-3.6-flash"}, {"id": "models/gemini-3.6-flash-lite"}, {"id": "models/gemini-3.6-flash-image"}]}));
        assert_eq!((o[0].0.as_str(), o.len()), ("models/gemini-3.6-flash", 3));
    }
    #[test]
    fn temi() {
        for (t, a) in [("Quali sono le notizie di oggi sull'economia?", "economia"), ("Ultime notizie", ""), ("Come vanno i mercati oggi?", "mercati"), ("notizie sulla guerra in Ucraina", "guerra ucraina")] { assert_eq!(tema_notizie(t), a); }
    }
    #[test]
    fn nomi() {
        for (t, a) in [("Crea un gioco di macchine", "Gioco di macchine"), ("fammi un'app per la spesa.", "App per la spesa"), ("crea", "Nuovo progetto")] { assert_eq!(nome_progetto(t), a); }
    }
    #[test]
    fn modelli_per_il_pc() {
        // Un catalogo di prova con dimensioni realistiche (GB): non cambia quando il catalogo vero si aggiorna.
        let voce = |id: &str, tipo: &str, a: &[&str], gb: &[f64]| serde_json::json!({"id": id, "tipo": tipo, "nome": id, "adatto_a": a, "file": gb.iter().map(|g| serde_json::json!({"nome": "f", "byte": (g * 1e9) as u64, "sha256": "", "url": ""})).collect::<Vec<_>>()});
        let tutti = ["chat", "traduzione", "ricerca", "codice"];
        let c: Catalogo = serde_json::from_value(serde_json::json!({"motori": {}, "modelli": [
            voce("t2", "testo", &["chat"], &[1.3]), voce("t4", "testo", &["chat", "traduzione"], &[2.5]), voce("t9", "testo", &["chat", "traduzione"], &[5.6]), voce("t20", "testo", &tutti, &[11.6]),
            voce("t27", "testo", &tutti, &[16.8]), voce("t120", "testo", &tutti, &[62.0]), voce("c7", "testo", &["codice"], &[4.7]), voce("c14", "testo", &["codice"], &[9.0]), voce("c32", "testo", &["codice"], &[19.9]),
            voce("i4", "immagine", &["immagine", "modifica"], &[4.3, 2.5, 0.3]), voce("i9", "immagine", &["immagine", "modifica"], &[9.9, 5.0, 0.3]), voce("i20", "immagine", &["immagine", "modifica"], &[13.0, 9.4, 0.3]),
            voce("v5", "video", &["video"], &[3.4, 3.9, 1.4]), voce("v14", "video", &["video"], &[9.6, 9.6, 3.9, 0.3]), voce("d4", "3d", &["3d"], &[2.5, 1.2, 2.5, 1.0])]})).unwrap();
        let n = |r, v, l: u64| consigliati(&c, r, v, l * 1_000_000_000).iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        assert_eq!(n(16, 0, 500), ["t4", "c7"], "senza scheda video: piccoli e reattivi, niente immagini");
        assert_eq!(n(16, 8, 500), ["t9", "c7", "i4", "v5", "d4"]);
        assert_eq!(n(32, 12, 500), ["t9", "c14", "i4", "v5", "d4"]);
        assert_eq!(n(32, 16, 500), ["t20", "i9", "v14", "d4"]);
        assert_eq!(n(64, 24, 500), ["t27", "i20", "v14", "d4"]);
        assert_eq!(n(128, 80, 500), ["t120", "i20", "v14", "d4"]);
        assert_eq!(n(32, 16, 30), ["t20", "d4"], "poco spazio: solo ciò che entra");
        assert!(n(16, 0, 9).is_empty());
        let g = |id: &str, r, v| giudizio(c.modelli.iter().find(|m| m.id == id).unwrap(), r, v).0;
        assert_eq!((g("t27", 16, 0), g("t27", 32, 0), g("t27", 32, 12), g("t27", 32, 24)), ("troppo", "lento", "medio", "veloce"));
        assert_eq!((g("v14", 16, 0), g("v14", 32, 0), g("v14", 32, 8), g("v14", 32, 16)), ("troppo", "lento", "medio", "veloce"));
        assert!(giudizio(c.modelli.iter().find(|m| m.id == "t120").unwrap(), 16, 8).1.contains("servono circa"));
    }
}
#[cfg(test)]
mod catalogo_vero {
    use super::*;
    /// Il catalogo vero deve dare consigli sensati su PC molto diversi (qui si controlla solo che ci siano e che entrino).
    #[test]
    fn consigli_con_il_catalogo_vero() {
        let c: Catalogo = serde_json::from_str(include_str!("../catalogo.json")).unwrap();
        for (ram, video) in [(8, 0), (16, 0), (16, 8), (32, 12), (32, 16), (64, 24), (128, 48)] {
            let v = consigliati(&c, ram, video, 2_000_000_000_000);
            println!("{ram} GB RAM, {video} GB video: {:?}", v.iter().map(|m| format!("{} ({})", m.id, giudizio(m, ram, video).0)).collect::<Vec<_>>());
            assert!(v.iter().any(|m| m.tipo == "testo"), "nessun modello di testo per {ram}/{video}");
            assert!(v.iter().all(|m| giudizio(m, ram, video).0 != "troppo"));
            assert_eq!(v.iter().any(|m| m.tipo == "video"), video >= 8, "video per {ram}/{video}");
        }
    }
}
#[cfg(test)]
mod prove_film {
    use super::film;
    #[test]
    fn riconosce_i_film() {
        for (t, s) in [("Crea uno storyboard di un gatto in un faro", Some(20)), ("Fai un video di 20 secondi di una gara di barche", Some(20)), ("crea un cortometraggio di 1 minuto", Some(48)), ("Genera un trailer per il mio gioco", Some(20)),
            ("Crea un video di un gatto che corre", None), ("crea un video di 5 secondi di un cane", None), ("che cos'è uno storyboard?", None), ("crea un'immagine di una scena di 20 secondi", None), ("fai un video con 4 scene di un robot", Some(20)), ("scrivi un saggio di 30 minuti di lettura", None)] {
            assert_eq!(film(t), s, "{t}");
        }
    }
}
