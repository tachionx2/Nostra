//! Prova completa: PC e telefoni veri (due nodi di rete distinti), motore finto.
use iroh::EndpointAddr;
use nostra_core::{rete, Cervello, Esito, Opzioni};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc, time::Duration};

struct Banco { c: Arc<Cervello>, dir: PathBuf }
fn banco() -> Banco {
    let dir = std::env::temp_dir().join(format!("nostra-prova-{}", nostra_core::casuale(6)));
    let c = Cervello::avvia(Opzioni { dir: dir.clone(), nome: "PC di prova".into(), telefono: false, motore_fisso: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/finto-llama.py")) }).unwrap();
    // "installa" due modelli creando file vuoti della dimensione giusta
    for id in ["qwen3.5-0.8b", "qwen2.5-coder-7b"] {
        let m = c.catalogo().modelli.into_iter().find(|m| m.id == id).unwrap();
        let d = c.motori.dir_modello(id);
        std::fs::create_dir_all(&d).unwrap();
        for f in m.file { std::fs::File::create(d.join(f.nome)).unwrap().set_len(f.byte).unwrap(); }
    }
    Banco { c, dir }
}
async fn tutto(e: Esito) -> Vec<Value> {
    match e { Esito::Uno(v) => vec![v], Esito::Flusso(mut f) => { let mut v = vec![]; while let Some(x) = f.recv().await { v.push(x) } v } }
}
async fn uno(c: &Arc<Cervello>, chi: &nostra_core::Chi, r: Value) -> Value { tutto(c.esegui(chi, r).await.unwrap()).await.remove(0) }
fn testo(v: &[Value]) -> String {
    let mut t = String::new();
    for x in v { if let Some(y) = x["testo"].as_str() { t = y.into() } if let Some(y) = x["d"].as_str() { t += y } }
    t
}
struct Tel { c: rete::Cliente, a: EndpointAddr }
impl Tel {
    async fn nuovo(link: &str) -> Self {
        let b = rete::leggi_biglietto(link).unwrap();
        let mut k = [0u8; 32]; rand::RngCore::fill_bytes(&mut rand::rng(), &mut k);
        Tel { c: rete::Cliente::nuovo(rete::apri(&k, "diretta", None, None).await.unwrap()), a: serde_json::from_value(b["a"].clone()).unwrap() }
    }
    async fn di(&self, r: Value) -> Vec<Value> {
        let mut x = self.c.chiedi(&self.a, &r.to_string()).await.unwrap();
        let mut v = vec![];
        while let Ok(Some(l)) = x.prossima().await { v.push(serde_json::from_str(&l).unwrap()) }
        v
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn telefono_e_pc() {
    let b = banco();
    let ep = rete::apri(&[7; 32], "diretta", None, Some(0)).await.unwrap();
    // in prova si usa l'indirizzo locale
    let porta = ep.bound_sockets().iter().find(|s| s.is_ipv4()).unwrap().port();
    let a = EndpointAddr::new(ep.id()).with_ip_addr(([127, 0, 0, 1], porta).into());
    *b.c.rete.write().unwrap() = json!({"a": a, "m": "diretta", "r": null});
    tokio::spawn(rete::servi(ep, b.c.clone()));
    let capo = b.c.proprietario().unwrap();

    let link = uno(&b.c, &capo, json!({"op": "invito_crea", "utente": capo.id})).await["link"].as_str().unwrap().to_string();
    let codice = rete::leggi_biglietto(&link).unwrap()["c"].as_str().unwrap().to_string();
    let t = Tel::nuovo(&link).await;
    // prima dell'abbinamento non si passa
    assert!(t.di(json!({"op": "ciao"})).await[0]["errore"].as_str().unwrap().contains("non autorizzato"));
    assert!(t.di(json!({"op": "abbina", "codice": "sbagliato", "nome": "X"})).await[0]["errore"].is_string());
    assert_eq!(t.di(json!({"op": "abbina", "codice": codice, "nome": "Galaxy A33"})).await[0]["ok"], true);
    assert_eq!(t.di(json!({"op": "ciao"})).await[0]["utente"]["ruolo"], "proprietario");
    // il codice vale una volta sola
    let ladro = Tel::nuovo(&link).await;
    assert!(ladro.di(json!({"op": "abbina", "codice": codice, "nome": "Ladro"})).await[0]["errore"].is_string());

    // chat, con memoria dei messaggi precedenti
    let v = t.di(json!({"op": "chat_invia", "testo": "Ciao è bello?"})).await;
    assert_eq!(testo(&v), "Eco: Ciao è bello? (2 messaggi) à €");
    assert_eq!(v.last().unwrap()["esito"], "ok");
    let chat = v[0]["chat"].as_str().unwrap().to_string();
    let v = t.di(json!({"op": "chat_invia", "chat": chat, "testo": "E poi?"})).await;
    assert!(testo(&v).contains("(4 messaggi)"), "{}", testo(&v));
    assert_eq!(t.c.percorso(&t.a).await, "diretto");

    // il lavoro continua se il telefono si scollega
    let mut r = t.c.chiedi(&t.a, &json!({"op": "chat_invia", "testo": "lento"}).to_string()).await.unwrap();
    let k: Value = serde_json::from_str(&r.prossima().await.unwrap().unwrap()).unwrap();
    let k = k["chat"].as_str().unwrap().to_string();
    drop(r);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let v = t.di(json!({"op": "chat_segui", "id": k})).await;
    assert_eq!(testo(&v), "parola ".repeat(200), "ripresa senza perdite ne' ripetizioni");
    // e si puo' fermare
    let t2 = t.c.chiedi(&t.a, &json!({"op": "chat_invia", "testo": "lento ancora"}).to_string()).await;
    let mut t2 = t2.unwrap();
    let k: Value = serde_json::from_str(&t2.prossima().await.unwrap().unwrap()).unwrap();
    tokio::time::sleep(Duration::from_millis(1200)).await;
    t.di(json!({"op": "chat_ferma", "id": k["chat"]})).await;
    let mut ult = Value::Null;
    while let Some(l) = t2.prossima().await.unwrap() { ult = serde_json::from_str(&l).unwrap() }
    assert_eq!(ult["esito"], "interrotto");

    // un secondo utente: non vede i dati altrui e non amministra
    let inv = t.di(json!({"op": "invito_crea", "nome": "Anna"})).await.remove(0);
    let l2 = inv["link"].as_str().unwrap();
    let anna = Tel::nuovo(l2).await;
    anna.di(json!({"op": "abbina", "codice": rete::leggi_biglietto(l2).unwrap()["c"], "nome": "Telefono di Anna"})).await;
    assert_eq!(anna.di(json!({"op": "chat_elenco"})).await[0]["chat"].as_array().unwrap().len(), 0);
    assert!(anna.di(json!({"op": "chat_leggi", "id": chat})).await[0]["errore"].is_string());
    for op in ["utenti", "modello_installa", "motori", "impostazioni", "invito_crea", "github_pubblica", "pc", "segreto_salva"] {
        assert!(anna.di(json!({"op": op, "azione": "spegni"})).await[0]["errore"].is_string(), "{op}");
    }
    t.di(json!({"op": "utente_modifica", "id": inv["utente"], "limite": 1})).await;
    assert_eq!(anna.di(json!({"op": "chat_invia", "testo": "uno"})).await.last().unwrap()["esito"], "ok");
    assert!(anna.di(json!({"op": "chat_invia", "testo": "due"})).await[0]["errore"].as_str().unwrap().contains("limite"));
    // modello disattivato dall'amministratore
    t.di(json!({"op": "utente_modifica", "id": inv["utente"], "limite": null})).await;
    for m in ["qwen3.5-0.8b", "qwen2.5-coder-7b"] { t.di(json!({"op": "modello_abilita", "id": m, "abilitato": false})).await; }
    assert!(anna.di(json!({"op": "chat_invia", "testo": "tre"})).await[0]["errore"].is_string());
    // revoca immediata
    let id = t.di(json!({"op": "utenti"})).await[0]["dispositivi"].as_array().unwrap().iter().find(|d| d["nome"] == "Telefono di Anna").unwrap()["id"].clone();
    t.di(json!({"op": "dispositivo_revoca", "id": id})).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(anna.di(json!({"op": "ciao"})).await[0]["errore"].is_string());
    b.c.motori.spegni().await;
    let _ = std::fs::remove_dir_all(b.dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn progetti_documenti_codice() {
    let b = banco();
    let chi = b.c.proprietario().unwrap();
    let c = &b.c;
    let p = uno(c, &chi, json!({"op": "progetto_salva", "nome": "Assistenza", "istruzioni": "Sii gentile", "solo_documenti": true})).await["id"].clone();
    let f = uno(c, &chi, json!({"op": "file_carica", "nome": "g.txt", "mime": "text/plain", "dati": nostra_core::codice::b64("La garanzia dura 24 mesi.".as_bytes())})).await["id"].clone();
    uno(c, &chi, json!({"op": "documento_aggiungi", "progetto": p, "nome": "g.txt", "file": f})).await;
    let v = tutto(c.esegui(&chi, json!({"op": "chat_invia", "progetto": p, "testo": "Quanto dura la garanzia?"})).await.unwrap()).await;
    assert_eq!(testo(&v), "Dura 24 mesi [1].");
    assert_eq!(v.iter().find(|x| x["fonti"].is_array()).unwrap()["fonti"][0]["titolo"], "g.txt");
    // domanda senza risposta: finisce nell'elenco da completare
    tutto(c.esegui(&chi, json!({"op": "chat_invia", "progetto": p, "testo": "Avete negozi a Torino?"})).await.unwrap()).await;
    assert_eq!(uno(c, &chi, json!({"op": "documenti", "progetto": p})).await["domande"].as_array().unwrap().len(), 1);
    // il modello dice "non trovo" ma la fonte parla proprio di quello: rilegge una volta e risponde
    let o = uno(c, &chi, json!({"op": "progetto_salva", "nome": "Orari", "istruzioni": "", "solo_documenti": true})).await["id"].clone();
    uno(c, &chi, json!({"op": "documento_aggiungi", "progetto": o, "nome": "Orari", "testo": "Il nostro orario di apertura va dalle 9 alle 18.", "tipo": "risposta"})).await;
    let v = tutto(c.esegui(&chi, json!({"op": "chat_invia", "progetto": o, "testo": "Qual è l'orario di apertura?"})).await.unwrap()).await;
    assert_eq!(testo(&v), "Apriamo alle 9 [1].");
    let v = tutto(c.esegui(&chi, json!({"op": "chat_invia", "progetto": o, "testo": "Vendete biciclette elettriche?"})).await.unwrap()).await;
    assert_eq!(testo(&v), "Non trovo questa informazione nei documenti.");
    // codice
    let w = uno(c, &chi, json!({"op": "progetto_salva", "nome": "Gioco", "tipo": "web"})).await["id"].clone();
    let v = tutto(c.esegui(&chi, json!({"op": "chat_invia", "progetto": w, "testo": "crea una app web"})).await.unwrap()).await;
    assert_eq!(v[0]["modello"], "Qwen2.5 Coder 7B", "sceglie da solo il modello per programmare");
    assert_eq!(uno(c, &chi, json!({"op": "sorgenti", "progetto": w})).await["file"][0]["testo"], "<h1>Ciao</h1>\n");
    assert!(uno(c, &chi, json!({"op": "sorgenti_zip", "progetto": w})).await["dati"].as_str().unwrap().len() > 50);
    let a = uno(c, &chi, json!({"op": "progetto_salva", "nome": "App", "tipo": "android"})).await["id"].clone();
    assert_eq!(uno(c, &chi, json!({"op": "sorgenti", "progetto": a})).await["file"].as_array().unwrap().len(), 9);
    // tutto automatico: basta chiedere, il progetto giusto nasce da solo
    let v = tutto(c.esegui(&chi, json!({"op": "chat_invia", "testo": "Ciao, come stai?", "compito": "auto", "cerca": "auto"})).await.unwrap()).await;
    assert!(v.iter().all(|x| x["progetto"].is_null()));
    let conv = v[0]["chat"].clone();
    let v = tutto(c.esegui(&chi, json!({"op": "chat_invia", "chat": conv, "testo": "Crea un gioco come app web", "compito": "auto", "cerca": "auto"})).await.unwrap()).await;
    let g = v.iter().find(|x| x["progetto"].is_object()).expect("progetto automatico")["progetto"].clone();
    assert_eq!((g["tipo"].as_str(), g["nome"].as_str()), (Some("web"), Some("Gioco come app web")));
    assert!(v.iter().any(|x| x["salvati"][0] == "index.html") && v[0]["compito"] == "giochi");
    let e = uno(c, &chi, json!({"op": "chat_elenco"})).await;
    assert!(e["chat"].as_array().unwrap().iter().any(|x| x["id"] == conv && x["progetto"] == g["id"]));
    let v = tutto(c.esegui(&chi, json!({"op": "chat_invia", "testo": "Scrivi un programma in C++ che saluta", "compito": "auto"})).await.unwrap()).await;
    let g = v.iter().find(|x| x["progetto"].is_object()).unwrap()["progetto"].clone();
    assert_eq!(g["tipo"], "cpp");
    assert!(uno(c, &chi, json!({"op": "sorgenti", "progetto": g["id"]})).await["file"].as_array().unwrap().iter().any(|x| x["percorso"] == "CMakeLists.txt"));
    uno(c, &chi, json!({"op": "modelli_consigliati"})).await;
    // immagini: messaggio chiaro se manca il modello
    let e = c.esegui(&chi, json!({"op": "chat_invia", "testo": "crea un'immagine di un gatto"})).await.err().unwrap().to_string();
    assert!(e.contains("installa un modello di immagini"), "{e}");
    // file: andata e ritorno
    let v = tutto(c.esegui(&chi, json!({"op": "file_leggi", "id": f})).await.unwrap()).await;
    assert_eq!(nostra_core::codice::da_b64(v[1]["b"].as_str().unwrap()).unwrap(), b"La garanzia dura 24 mesi.");
    assert!(c.esegui(&chi, json!({"op": "file_leggi", "id": "../../nostra.db"})).await.is_err());
    for op in ["modelli", "motori", "stato", "registro", "impostazioni", "copia", "galleria", "progetti", "chat_elenco"] { uno(c, &chi, json!({"op": op})).await; }
    b.c.motori.spegni().await;
    let _ = std::fs::remove_dir_all(b.dir);
}

/// Servizio in rete finto: /ok risponde, /pieno ha finito le richieste gratuite.
async fn servizio(visti: Arc<std::sync::Mutex<Vec<String>>>) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let porta = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            let visti = visti.clone();
            tokio::spawn(async move {
                let (mut b, mut x) = (vec![], [0u8; 4096]);
                loop {
                    let n = s.read(&mut x).await.unwrap_or(0);
                    b.extend_from_slice(&x[..n]);
                    let t = String::from_utf8_lossy(&b).to_string();
                    if let Some((h, c)) = t.split_once("\r\n\r\n") {
                        let lung = h.to_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|n| n.trim().parse::<usize>().ok())).unwrap_or(0);
                        if c.len() >= lung { break }
                    }
                    if n == 0 { break }
                }
                let t = String::from_utf8_lossy(&b).to_string();
                visti.lock().unwrap().push(t.clone());
                let (stato, tipo, c) = if t.starts_with("GET") { ("200 OK", "application/json", r#"{"data":[{"id":"x/piccolo-8b"},{"id":"x/grande-70b:free","context_length":100000}]}"#.to_string()) }
                    else if t.starts_with("POST /pieno") { ("429 Too Many Requests", "application/json", r#"{"error":{"message":"rate limit"}}"#.into()) }
                    else { ("200 OK", "text/event-stream", "data: {\"choices\":[{\"delta\":{\"content\":\"Risposta \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"in rete\"}}]}\n\ndata: [DONE]\n\n".into()) };
                let _ = s.write_all(format!("HTTP/1.1 {stato}\r\ncontent-type: {tipo}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{c}", c.len()).as_bytes()).await;
            });
        }
    });
    porta
}
#[tokio::test(flavor = "multi_thread")]
async fn modelli_in_rete() {
    let b = banco();
    let (c, visti) = (&b.c, Arc::new(std::sync::Mutex::new(vec![])));
    let p = servizio(visti.clone()).await;
    let chi = c.proprietario().unwrap();
    let e = |r: Value| { let (c, chi) = (c.clone(), chi.clone()); async move { match c.esegui(&chi, r).await { Ok(x) => tutto(x).await, Err(e) => vec![json!({"errore": e.to_string()})] } } };
    // senza servizi il messaggio è chiaro; un indirizzo non cifrato fuori casa è rifiutato
    assert!(e(json!({"op": "chat_invia", "testo": "Ciao", "modello": "@rete"})).await[0]["errore"].as_str().unwrap().contains("modello in rete"));
    assert!(e(json!({"op": "modello_rete_elenco", "indirizzo": "http://example.com/v1"})).await[0]["errore"].as_str().unwrap().contains("https"));
    let ok = format!("http://127.0.0.1:{p}/ok");
    assert_eq!(e(json!({"op": "modello_rete_elenco", "indirizzo": ok, "chiave": "segreta-1"})).await[0]["modelli"][0]["id"], "x/grande-70b:free");
    let id = e(json!({"op": "modello_rete_salva", "indirizzo": ok, "chiave": "segreta-1", "modello": "x/grande-70b:free"})).await[0]["id"].as_str().unwrap().to_string();
    // mai scelto da solo
    let v = e(json!({"op": "chat_invia", "testo": "Ciao, come stai?", "compito": "auto", "cerca": "auto"})).await;
    assert_ne!(v[0]["modello"], "grande-70b:free");
    let prima = visti.lock().unwrap().len();
    let v = e(json!({"op": "chat_invia", "testo": "Ciao, come stai?", "compito": "auto", "cerca": "auto", "modello": "@rete"})).await;
    assert_eq!((testo(&v).as_str(), v.last().unwrap()["esito"].as_str()), ("Risposta in rete", Some("ok")));
    let r = visti.lock().unwrap()[prima].clone();
    assert!(r.to_lowercase().contains("authorization: bearer segreta-1") && r.contains("x/grande-70b:free"));
    assert!(!r.contains("chat_template_kwargs") && !r.contains("cache_prompt"), "opzioni locali inviate al servizio");
    // limite raggiunto: passa da solo al servizio successivo
    e(json!({"op": "modello_rete_salva", "indirizzo": format!("http://127.0.0.1:{p}/pieno"), "chiave": "segreta-2", "modello": "pieno"})).await;
    let v = e(json!({"op": "chat_invia", "testo": "Ciao, come stai?", "modello": "@rete", "compito": "auto"})).await;
    assert!(testo(&v) == "Risposta in rete" && v.iter().any(|x| x["avviso"].as_str().is_some_and(|a| a.contains("limite"))));
    // la chiave non esce mai dalle operazioni e gli altri utenti non la usano senza permesso
    assert!(!json!(e(json!({"op": "modelli"})).await).to_string().contains("segreta-"));
    let altro = nostra_core::Chi { ruolo: "utente".into(), ..chi.clone() };
    assert!(c.esegui(&altro, json!({"op": "chat_invia", "testo": "Ciao", "modello": id})).await.is_err());
    assert!(c.esegui(&altro, json!({"op": "chat_invia", "testo": "Ciao", "modello": "@rete"})).await.is_err());
    assert!(c.esegui(&altro, json!({"op": "modello_rete_salva"})).await.is_err());
    e(json!({"op": "modello_rimuovi", "id": id})).await;
    assert!(!b.dir.join(format!("{id}.segreto")).exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn opere_lunghe() {
    let b = banco();
    let c = &b.c;
    let chi = c.proprietario().unwrap();
    let e = |r: Value| { let (c, chi) = (c.clone(), chi.clone()); async move { match c.esegui(&chi, r).await { Ok(x) => tutto(x).await, Err(e) => vec![json!({"errore": e.to_string()})] } } };
    let leggi = |id: String| { let e = &e; async move { let v = e(json!({"op": "file_leggi", "id": id})).await; let mut d = vec![]; for x in &v { if let Some(b) = x["b"].as_str() { d.extend(nostra_core::codice::da_b64(b).unwrap()) } } String::from_utf8(d).unwrap() } };
    unsafe { std::env::set_var("NOSTRA_REVISORE_SEMPRE", "1") };
    // un libro: indice, sezioni, controllo incrociato, riscrittura, file unico
    let v = e(json!({"op": "chat_invia", "testo": "Scrivi un romanzo breve di 24 pagine su una guardiana del faro", "compito": "auto", "cerca": "auto"})).await;
    let fine = v.last().unwrap();
    assert_eq!(fine["esito"], "ok", "{fine}");
    let t = testo(&v);
    assert!(t.contains("Il faro di Marta") && t.contains("3 capitoli") && t.contains("1. L'arrivo"), "{t}");
    let f = v.iter().find_map(|x| x["file"].as_str()).unwrap().to_string();
    let doc = leggi(f).await;
    assert!(doc.starts_with("# Il faro di Marta\n\n## Indice") && doc.contains("## 2. La tempesta") && doc.contains("## 3. Il mattino"), "{}", &doc[..300]);
    assert!(!doc.contains("Ecco la sezione") && !doc.contains("Troppo corta") && !doc.contains("Pepe"), "pezzi difettosi finiti nel libro");
    let libro1 = doc.split_whitespace().count();
    assert!(doc.split_whitespace().count() > 4500, "{} parole", doc.split_whitespace().count());
    // la sezione corta e quella incoerente sono state riscritte
    assert!(t.contains("sezioni riscritte dopo un controllo: 2"), "{t}");
    assert!(v.iter().any(|x| x["stato"].as_str().is_some_and(|s| s.contains("controllo la coerenza"))));
    let chat = v[0]["chat"].as_str().unwrap().to_string();
    // una richiesta normale nella stessa chat non riparte con il libro
    let v = e(json!({"op": "chat_invia", "chat": chat, "testo": "continua"})).await;
    assert!(testo(&v).starts_with("Eco:"), "{}", testo(&v));

    // una traduzione lunga da un documento allegato alla chat, con un blocco da rifare
    let orig = (0..40).map(|i| format!("Paragrafo numero {i} del manuale del faro, con {} gradini e {} finestre{}.", 100 + i, 2000 + i, if i == 7 { " blocco difettoso" } else { "" })).collect::<Vec<_>>().join("\n\n") + &"\n\nUltimo paragrafo di chiusura del manuale con molte parole in fila.".repeat(60);
    let id = e(json!({"op": "file_carica", "nome": "Manuale.txt", "mime": "text/plain", "dati": nostra_core::codice::b64(orig.as_bytes())})).await[0]["id"].as_str().unwrap().to_string();
    let v = e(json!({"op": "chat_invia", "testo": "Traduci il documento in inglese", "file": [id], "compito": "auto", "cerca": "auto"})).await;
    assert_eq!(v.last().unwrap()["esito"], "ok", "{}", v.last().unwrap());
    let t = testo(&v);
    assert!(t.contains("Manuale (English)") && t.contains("blocchi rifatti dopo un controllo: 1") && !t.contains("Da ricontrollare"), "{t}");
    let doc = leggi(v.iter().find_map(|x| x["file"].as_str()).unwrap().to_string()).await;
    assert!(doc.starts_with("EN_Paragrafo EN_numero EN_0") && doc.contains("EN_139") && doc.contains("EN_2039") && doc.trim_end().ends_with("EN_fila."), "{}", &doc[..200]);
    assert_eq!(doc.split_whitespace().count(), orig.split_whitespace().count());

    // un libro fermato a metà riprende da dove era arrivato, senza riscrivere né perdere nulla
    let mut f = match c.esegui(&chi, json!({"op": "chat_invia", "testo": "Scrivi un romanzo breve di 24 pagine su una guardiana del faro", "compito": "auto", "cerca": "auto"})).await.unwrap() { Esito::Flusso(f) => f, _ => panic!() };
    let mut chat2 = String::new();
    while let Some(x) = f.recv().await {
        if let Some(k) = x["chat"].as_str() { chat2 = k.into() }
        if x["stato"].as_str().is_some_and(|s| s.starts_with("capitolo 2 di 3, sezione 2")) { e(json!({"op": "lavoro_ferma", "chat": chat2})).await; }
        if x["fine"] == true { assert_eq!(x["esito"], "interrotto"); }
    }
    let v = e(json!({"op": "chat_invia", "chat": chat2, "testo": "Continua"})).await;
    assert_eq!(v.last().unwrap()["esito"], "ok", "{}", v.last().unwrap());
    assert!(!v.iter().any(|x| x["stato"].as_str().is_some_and(|s| s.starts_with("capitolo 1 di 3, sezione"))), "ha riscritto il primo capitolo");
    let doc2 = leggi(v.iter().find_map(|x| x["file"].as_str()).unwrap().to_string()).await;
    assert_eq!(doc2.split_whitespace().count(), libro1, "il libro ripreso non è completo");
    assert!(doc2.contains("## 1. L'arrivo") && doc2.contains("## 3. Il mattino"));

    // la lingua è quella della richiesta, anche se il modello parte in spagnolo: indice rifatto e sezioni riscritte
    let v = e(json!({"op": "chat_invia", "testo": "Scrivi un manuale di 10 pagine sulla cura delle piante da appartamento", "compito": "auto", "cerca": "auto"})).await;
    assert_eq!(v.last().unwrap()["esito"], "ok", "{}", v.last().unwrap());
    let t = testo(&v);
    let d = leggi(v.iter().find_map(|x| x["file"].as_str()).unwrap().to_string()).await;
    assert!(t.contains("Guida alle piante") && d.contains("## 1. La luce") && !d.contains("plantas") && !d.contains("Guía"), "{t}\n{}", &d[..400]);
    assert!(t.contains("sezioni riscritte dopo un controllo: 3"), "{t}");

    // codice con un errore di sintassi: trovato e corretto prima della consegna
    let w = e(json!({"op": "progetto_salva", "nome": "Sito", "tipo": "web"})).await[0]["id"].clone();
    let v = e(json!({"op": "chat_invia", "progetto": w, "testo": "Fai una pagina sbagliata"})).await;
    assert!(testo(&v).contains("function f() { return 1 }") && testo(&v).contains("Visti: index.html, riga 1"), "{}", testo(&v));
    assert!(v.iter().any(|x| x["avviso"].as_str().is_some_and(|a| a.contains("trovato e corretto"))));
    assert!(e(json!({"op": "sorgenti", "progetto": w})).await[0].to_string().contains("index.html"));

    // un documento allegato a una domanda normale diventa una fonte
    let id = e(json!({"op": "file_carica", "nome": "Nota.txt", "mime": "text/plain", "dati": nostra_core::codice::b64("La garanzia dura 24 mesi.".as_bytes())})).await[0]["id"].as_str().unwrap().to_string();
    let v = e(json!({"op": "chat_invia", "testo": "Quanto dura la garanzia?", "file": [id], "cerca": "no"})).await;
    assert_eq!(testo(&v), "Dura 24 mesi [1].");
    assert_eq!(v.iter().find_map(|x| x["fonti"].as_array()).unwrap()[0]["origine"], "Allegato");
}

#[tokio::test(flavor = "multi_thread")]
async fn film_e_montaggio() {
    if std::process::Command::new("ffmpeg").arg("-version").output().is_err() { eprintln!("senza FFmpeg la prova del montaggio si salta"); return }
    let b = banco();
    let c = &b.c;
    let diario = b.dir.join("sd.log");
    unsafe { std::env::set_var("NOSTRA_SD", PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/finto-sd.py")); std::env::set_var("NOSTRA_SD_LOG", &diario); }
    for id in ["flux2-klein-4b", "wan2.2-5b"] {
        let m = c.catalogo().modelli.into_iter().find(|m| m.id == id).unwrap();
        let d = c.motori.dir_modello(id);
        std::fs::create_dir_all(&d).unwrap();
        for f in m.file { std::fs::File::create(d.join(f.nome)).unwrap().set_len(f.byte).unwrap(); }
    }
    let chi = c.proprietario().unwrap();
    let e = |r: Value| { let (c, chi) = (c.clone(), chi.clone()); async move { match c.esegui(&chi, r).await { Ok(x) => tutto(x).await, Err(e) => vec![json!({"errore": e.to_string()})] } } };
    let salva = |id: String, nome: &'static str| { let (e, dir) = (&e, b.dir.clone()); async move { let v = e(json!({"op": "file_leggi", "id": id})).await; let mut d = vec![]; for x in &v { if let Some(b) = x["b"].as_str() { d.extend(nostra_core::codice::da_b64(b).unwrap()) } } let p = dir.join(nome); std::fs::write(&p, d).unwrap(); p } };
    let durata = |p: &std::path::Path| { let o = std::process::Command::new("ffprobe").args(["-v", "error", "-show_entries", "format=duration:stream=codec_name,width,height", "-of", "csv=p=0"]).arg(p).output().unwrap(); String::from_utf8_lossy(&o.stdout).replace('\n', " ") };
    // uno storyboard: tre inquadrature, fotogrammi chiave coerenti, clip, film montato
    let v = e(json!({"op": "chat_invia", "testo": "Crea uno storyboard di 12 secondi: un gatto arancione esplora un faro", "compito": "auto", "cerca": "auto"})).await;
    assert_eq!(v.last().unwrap()["esito"], "ok", "{}", v.last().unwrap());
    let t = testo(&v);
    assert!(t.contains("## Il gatto del faro") && t.contains("| 3 | The cat looks at the sea") && !t.contains("Extra shot") && t.contains("film montato (12 secondi)"), "{t}");
    let file: Vec<String> = v.iter().find_map(|x| x["file_tutti"].as_array()).unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    assert_eq!(file.len(), 4, "un film e tre fotogrammi");
    let d = durata(&salva(file[0].clone(), "film.mp4").await);
    assert!(d.contains("h264,832,480") && d.split_whitespace().last().unwrap().parse::<f64>().unwrap() > 11.5, "{d}");
    let righe: Vec<Value> = std::fs::read_to_string(&diario).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(righe.len(), 6);
    // il primo fotogramma nasce dal testo; gli altri lo usano come riferimento; ogni clip parte dal suo fotogramma
    assert_eq!(righe.iter().map(|x| (x["video"] == true, x["r"].as_u64().unwrap(), x["i"] == true)).collect::<Vec<_>>(), [(false, 0, false), (true, 0, true), (false, 1, false), (true, 0, true), (false, 1, false), (true, 0, true)]);
    assert!(righe[0]["p"].as_str().unwrap().contains("orange tabby cat") && righe[2]["p"].as_str().unwrap().contains("orange tabby cat") && righe[1]["p"].as_str().unwrap().starts_with("the cat walks in"));
    // un video normale resta un video normale
    let mut clip = vec![];
    for q in ["Crea un video di un gatto che corre", "Crea un video di un cane che salta"] {
        let v = e(json!({"op": "chat_invia", "testo": q, "compito": "auto", "cerca": "auto", "secondi": 2})).await;
        assert_eq!(testo(&v), "Ecco il video.");
        clip.push(v.iter().find_map(|x| x["file"].as_str()).unwrap().to_string());
    }
    // due video allegati: montaggio
    let v = e(json!({"op": "chat_invia", "testo": "Unisci questi due video", "file": clip})).await;
    assert!(testo(&v).contains("2 video uniti"), "{}", testo(&v));
    let d = durata(&salva(v.iter().find_map(|x| x["file"].as_str()).unwrap().to_string(), "unito.mp4").await);
    assert!(d.contains("h264,1280,720") && d.split_whitespace().last().unwrap().parse::<f64>().unwrap() > 3.9, "{d}");
}

#[tokio::test(flavor = "multi_thread")]
async fn ordine_e_trasferimento() {
    let b = banco();
    let c = &b.c;
    let chi = c.proprietario().unwrap();
    let e = |r: Value| { let (c, chi) = (c.clone(), chi.clone()); async move { match c.esegui(&chi, r).await { Ok(x) => tutto(x).await, Err(e) => vec![json!({"errore": e.to_string()})] } } };
    let leggi = |id: String| { let e = &e; async move { let v = e(json!({"op": "file_leggi", "id": id})).await; let mut d = vec![]; for x in &v { if let Some(b) = x["b"].as_str() { d.extend(nostra_core::codice::da_b64(b).unwrap()) } } String::from_utf8(d).unwrap() } };
    let elenco = |q: &'static str, campo: &'static str| { let e = &e; async move { e(json!({"op": q})).await[0][campo].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect::<Vec<_>>() } };
    let p = e(json!({"op": "progetto_salva", "nome": "Garanzie", "istruzioni": "Rispondi sempre con il numero di mesi."})).await[0]["id"].as_str().unwrap().to_string();
    e(json!({"op": "documento_aggiungi", "progetto": p, "nome": "Regole", "testo": "La garanzia dura 24 mesi dalla consegna."})).await;
    let c1 = e(json!({"op": "chat_invia", "progetto": p, "testo": "Quanto dura la garanzia?", "cerca": "no"})).await[0]["chat"].as_str().unwrap().to_string();
    let c2 = e(json!({"op": "chat_invia", "testo": "Ciao, come stai?", "cerca": "no"})).await[0]["chat"].as_str().unwrap().to_string();

    // esportazione completa: ogni parola, senza modello
    let x = &e(json!({"op": "chat_esporta", "id": c1})).await[0];
    assert!(x["testo"].as_str().unwrap().contains("## Richiesta\n\nQuanto dura la garanzia?") && x["testo"].as_str().unwrap().contains("## Risposta"), "{x}");
    let x = e(json!({"op": "progetto_esporta", "id": p})).await[0]["testo"].as_str().unwrap().to_string();
    assert!(x.starts_with("# Progetto: Garanzie") && x.contains("Rispondi sempre con il numero di mesi.") && x.contains("### Regole\n\nLa garanzia dura 24 mesi dalla consegna.") && x.contains("#### Richiesta\n\nQuanto dura la garanzia?"), "{x}");

    // sintesi per il trasferimento: una nuova chat con il documento pronto
    let v = e(json!({"op": "sintesi", "tipo": "progetto", "id": p})).await;
    assert_eq!(v.last().unwrap()["esito"], "ok", "{}", v.last().unwrap());
    assert!(testo(&v).contains("Ecco la sintesi di **Garanzie**"), "{}", testo(&v));
    let d = leggi(v.iter().find_map(|x| x["file"].as_str()).unwrap().to_string()).await;
    assert!(d.starts_with("# Sintesi per il trasferimento: Garanzie") && d.contains("## Istruzioni del progetto (testo originale)\n\nRispondi sempre con il numero di mesi.") && d.contains("- Regole") && d.contains("## Prossimi passi"), "{d}");
    e(json!({"op": "chat_elimina", "id": v[0]["chat"], "definitivo": true})).await;
    // una chat lunga viene letta a pezzi
    for i in 0..6 { e(json!({"op": "chat_invia", "chat": c2, "testo": format!("Messaggio numero {i}. {}", "Parole di riempimento per allungare la chat. ".repeat(60)), "cerca": "no"})).await; }
    let v = e(json!({"op": "sintesi", "tipo": "chat", "id": c2})).await;
    let d = leggi(v.iter().find_map(|x| x["file"].as_str()).unwrap().to_string()).await;
    // il modello parte in inglese: la sintesi viene rifatta in italiano
    assert!(v.iter().any(|x| x["stato"] == "riscrivo la sintesi nella lingua giusta") && d.contains("## Scopo") && !d.contains("## Goal"), "{d}");
    assert!(v.iter().any(|x| x["stato"].as_str().is_some_and(|s| s.starts_with("leggo la parte 2 di"))) && (2..=9).any(|n| d.contains(&format!("Appunti letti: {n}."))), "{d}");
    e(json!({"op": "chat_elimina", "id": v[0]["chat"], "definitivo": true})).await;

    // spostare, archiviare, cestinare, ripristinare
    assert!(e(json!({"op": "chat_sposta", "id": c2, "progetto": p})).await[0].get("errore").is_none());
    assert_eq!(e(json!({"op": "chat_leggi", "id": c2})).await[0]["chat"]["progetto"], p.as_str());
    assert!(e(json!({"op": "chat_sposta", "id": c2, "progetto": "inesistente"})).await[0]["errore"].is_string());
    e(json!({"op": "chat_sposta", "id": c2, "progetto": ""})).await;
    e(json!({"op": "chat_archivia", "id": c2})).await;
    assert!(!elenco("chat_elenco", "chat").await.contains(&c2));
    let r = &e(json!({"op": "riposti"})).await[0];
    assert_eq!((r["chat"][0]["id"].as_str(), r["chat"][0]["stato"].as_str()), (Some(c2.as_str()), Some("archivio")));
    e(json!({"op": "chat_archivia", "id": c2, "attivo": false})).await;
    assert!(elenco("chat_elenco", "chat").await.contains(&c2));
    // il cestino: la chat sparisce dagli elenchi e dalla ricerca, ma si può riprendere
    e(json!({"op": "chat_elimina", "id": c2})).await;
    assert!(!elenco("chat_elenco", "chat").await.contains(&c2));
    assert!(e(json!({"op": "cerca", "testo": "come stai"})).await[0]["risultati"].as_array().unwrap().is_empty());
    assert_eq!(e(json!({"op": "riposti"})).await[0]["chat"][0]["stato"], "cestino");
    e(json!({"op": "ripristina", "tipo": "chat", "id": c2})).await;
    assert!(elenco("chat_elenco", "chat").await.contains(&c2) && e(json!({"op": "chat_leggi", "id": c2})).await[0]["messaggi"].as_array().unwrap().len() >= 14);
    // un progetto nel cestino porta con sé le sue chat; ripristinato, torna tutto
    e(json!({"op": "progetto_elimina", "id": p})).await;
    assert!(elenco("progetti", "progetti").await.is_empty() && !elenco("chat_elenco", "chat").await.contains(&c1));
    e(json!({"op": "ripristina", "tipo": "progetto", "id": p})).await;
    assert_eq!(elenco("progetti", "progetti").await, [p.clone()]);
    assert!(elenco("chat_elenco", "chat").await.contains(&c1) && e(json!({"op": "documenti", "progetto": p})).await[0]["documenti"].as_array().unwrap().len() == 1);
    // archiviare un progetto lo toglie di mezzo senza perdere nulla
    e(json!({"op": "progetto_archivia", "id": p})).await;
    assert!(elenco("progetti", "progetti").await.is_empty());
    assert_eq!(e(json!({"op": "riposti"})).await[0]["progetti"][0]["stato"], "archivio");
    e(json!({"op": "progetto_archivia", "id": p, "attivo": false})).await;
    // svuotare il cestino elimina davvero, e solo ciò che è nel cestino
    e(json!({"op": "chat_elimina", "id": c2})).await;
    e(json!({"op": "cestino_svuota"})).await;
    assert!(e(json!({"op": "chat_leggi", "id": c2})).await[0]["errore"].is_string());
    assert!(e(json!({"op": "chat_leggi", "id": c1})).await[0]["errore"].is_null() && elenco("progetti", "progetti").await == [p.clone()]);
    e(json!({"op": "progetto_elimina", "id": p, "definitivo": true})).await;
    assert!(e(json!({"op": "chat_leggi", "id": c1})).await[0]["errore"].is_string() && e(json!({"op": "riposti"})).await[0]["progetti"].as_array().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn riferimenti_e_voce_locale() {
    let b = banco();
    let c = &b.c;
    let chi = c.proprietario().unwrap();
    let e = |r: Value| { let (c, chi) = (c.clone(), chi.clone()); async move { match c.esegui(&chi, r).await { Ok(x) => tutto(x).await, Err(e) => vec![json!({"errore": e.to_string()})] } } };
    // una chat con un fatto, e un progetto con un documento
    let a = e(json!({"op": "chat_invia", "testo": "Ricorda: la garanzia dura 24 mesi dalla consegna.", "cerca": "no"})).await[0]["chat"].as_str().unwrap().to_string();
    let p = e(json!({"op": "progetto_salva", "nome": "Listino", "istruzioni": ""})).await[0]["id"].as_str().unwrap().to_string();
    e(json!({"op": "documento_aggiungi", "progetto": p, "nome": "Prezzi", "testo": "Il modello base costa 300 euro. La garanzia dura 24 mesi."})).await;
    // senza riferimenti un'altra chat non ne sa nulla
    let v = e(json!({"op": "chat_invia", "testo": "Quanto dura la garanzia?", "cerca": "no"})).await;
    assert!(testo(&v).starts_with("Eco:"), "{}", testo(&v));
    let bb = v[0]["chat"].as_str().unwrap().to_string();
    // collegata la prima chat, la risposta la usa e la cita
    let l = &e(json!({"op": "legame_metti", "di": bb, "tipo": "chat", "id": a})).await[0];
    assert_eq!(l["legami"][0]["nome"].as_str().unwrap().chars().take(7).collect::<String>(), "Ricorda", "{l}");
    let v = e(json!({"op": "chat_invia", "chat": bb, "testo": "Quanto dura la garanzia?", "cerca": "no"})).await;
    assert_eq!(testo(&v), "Dura 24 mesi [1].");
    let f = v.iter().find_map(|x| x["fonti"].as_array()).unwrap();
    assert!(f[0]["origine"] == "Riferimento" && f[0]["titolo"].as_str().unwrap().starts_with("Chat «Ricorda"), "{f:?}");
    assert!(v.iter().any(|x| x["stato"].as_str().is_some_and(|s| s.starts_with("consulto Chat «"))));
    // una chat nuova nasce già con il riferimento a un progetto
    let v = e(json!({"op": "chat_invia", "testo": "Quanto dura la garanzia?", "cerca": "no", "legami": [{"tipo": "progetto", "id": p}]})).await;
    assert_eq!(testo(&v), "Dura 24 mesi [1].");
    assert!(v.iter().find_map(|x| x["fonti"].as_array()).unwrap()[0]["titolo"] == "Progetto «Listino»");
    let cc = v[0]["chat"].as_str().unwrap().to_string();
    assert_eq!(e(json!({"op": "legami", "di": cc})).await[0]["legami"][0]["id"], p.as_str());
    // un progetto può riferirsi a una chat: vale per tutte le sue chat
    let q = e(json!({"op": "progetto_salva", "nome": "Assistenza", "istruzioni": ""})).await[0]["id"].as_str().unwrap().to_string();
    e(json!({"op": "legame_metti", "di": q, "tipo": "chat", "id": a})).await;
    let v = e(json!({"op": "chat_invia", "progetto": q, "testo": "Quanto dura la garanzia?", "cerca": "no"})).await;
    assert_eq!(testo(&v), "Dura 24 mesi [1].");
    // niente riferimenti a se stessi, a cose inesistenti o altrui; tolto il riferimento, non si consulta più
    assert!(e(json!({"op": "legame_metti", "di": bb, "tipo": "chat", "id": bb})).await[0]["errore"].is_string());
    assert!(e(json!({"op": "legame_metti", "di": bb, "tipo": "chat", "id": "nonesiste"})).await[0]["errore"].is_string());
    assert!(e(json!({"op": "legame_togli", "di": bb, "id": a})).await[0]["legami"].as_array().unwrap().is_empty());
    assert!(testo(&e(json!({"op": "chat_invia", "chat": bb, "testo": "Quanto dura la garanzia?", "cerca": "no"})).await).starts_with("Eco:"));
    // un riferimento finito nel cestino non si consulta, ed eliminato davvero sparisce
    e(json!({"op": "progetto_elimina", "id": p})).await;
    assert!(e(json!({"op": "legami", "di": cc})).await[0]["legami"].as_array().unwrap().is_empty());
    assert!(testo(&e(json!({"op": "chat_invia", "chat": cc, "testo": "Quanto dura la garanzia?", "cerca": "no"})).await).starts_with("Eco:"));

    // riconoscimento vocale locale: serve un modello, poi l'audio viene trascritto sul PC
    unsafe { std::env::set_var("NOSTRA_WHISPER", PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/finto-whisper.py")) };
    assert_eq!(e(json!({"op": "voce_locale"})).await[0]["pronta"], false);
    let mut wav = b"RIFF".to_vec();
    wav.extend((36u32 + 32000).to_le_bytes()); wav.extend(b"WAVEfmt "); wav.extend(16u32.to_le_bytes()); wav.extend(1u16.to_le_bytes()); wav.extend(1u16.to_le_bytes());
    wav.extend(16000u32.to_le_bytes()); wav.extend(32000u32.to_le_bytes()); wav.extend(2u16.to_le_bytes()); wav.extend(16u16.to_le_bytes()); wav.extend(b"data"); wav.extend(32000u32.to_le_bytes()); wav.extend(vec![0u8; 32000]);
    let audio = nostra_core::codice::b64(&wav);
    assert!(e(json!({"op": "trascrivi", "audio": audio})).await[0]["errore"].as_str().unwrap().contains("installa un modello Whisper"));
    let m = c.catalogo().modelli.into_iter().find(|m| m.id == "whisper-base").unwrap();
    let d = c.motori.dir_modello("whisper-base");
    std::fs::create_dir_all(&d).unwrap();
    for f in m.file { std::fs::File::create(d.join(f.nome)).unwrap().set_len(f.byte).unwrap(); }
    assert_eq!(e(json!({"op": "voce_locale"})).await[0]["pronta"], true);
    let t = &e(json!({"op": "trascrivi", "audio": audio, "lingua": "it-IT"})).await[0];
    assert_eq!(t["testo"], "Quanto dura la garanzia?", "{t}");
    assert!(e(json!({"op": "trascrivi", "audio": "bm9u"})).await[0]["errore"].is_string());

    // fonti più lunghe del contesto del modello: si accorciano e la risposta arriva lo stesso
    let lungo = e(json!({"op": "chat_invia", "testo": format!("CONTESTOSTRETTO {}", "La garanzia del modello base dura 24 mesi dalla consegna. ".repeat(60)), "cerca": "no"})).await[0]["chat"].as_str().unwrap().to_string();
    let v = e(json!({"op": "chat_invia", "testo": "Quanto dura la garanzia del modello base?", "cerca": "no", "legami": [{"tipo": "chat", "id": lungo}]})).await;
    assert_eq!(v.last().unwrap()["esito"], "ok", "{:?}", v.last());
    assert!(v.iter().any(|x| x["avviso"].as_str().is_some_and(|a| a.contains("ne leggo una parte"))), "{v:?}");

    // telefono collegato al PC: riferimenti e Whisper passano dal collegamento vero, sulle chat del PC
    let ep = rete::apri(&[9; 32], "diretta", None, Some(0)).await.unwrap();
    let porta = ep.bound_sockets().iter().find(|s| s.is_ipv4()).unwrap().port();
    let ind = EndpointAddr::new(ep.id()).with_ip_addr(([127, 0, 0, 1], porta).into());
    *c.rete.write().unwrap() = json!({"a": ind, "m": "diretta", "r": null});
    tokio::spawn(rete::servi(ep, c.clone()));
    let link = e(json!({"op": "invito_crea", "utente": chi.id})).await[0]["link"].as_str().unwrap().to_string();
    let codice = rete::leggi_biglietto(&link).unwrap()["c"].as_str().unwrap().to_string();
    let tel = Tel::nuovo(&link).await;
    let ab = tel.di(json!({"op": "abbina", "codice": codice, "nome": "Telefono di prova"})).await;
    assert!(ab[0]["errore"].is_null(), "{ab:?}");
    let v = tel.di(json!({"op": "chat_invia", "testo": "Quanto dura la garanzia?", "cerca": "no", "legami": [{"tipo": "chat", "id": a}]})).await;
    assert!(testo(&v).contains("24 mesi"), "dal telefono, con riferimento a una chat del PC: {}", testo(&v));
    let dal_tel = v[0]["chat"].as_str().unwrap().to_string();
    assert_eq!(e(json!({"op": "legami", "di": dal_tel})).await[0]["legami"][0]["id"], a, "il riferimento messo dal telefono si vede dal PC");
    assert!(tel.di(json!({"op": "legame_togli", "di": dal_tel, "id": a})).await[0]["legami"].as_array().unwrap().is_empty());
    assert_eq!(tel.di(json!({"op": "legame_metti", "di": bb, "tipo": "chat", "id": dal_tel})).await[0]["legami"].as_array().unwrap().len(), e(json!({"op": "legami", "di": bb})).await[0]["legami"].as_array().unwrap().len());
    assert_eq!(tel.di(json!({"op": "voce_locale"})).await[0]["pronta"], true);
    assert_eq!(tel.di(json!({"op": "trascrivi", "audio": audio, "lingua": "it-IT"})).await[0]["testo"], "Quanto dura la garanzia?");
}

#[tokio::test(flavor = "multi_thread")]
async fn esperto_cotto_ed_esportato() {
    let b = banco();
    let c = &b.c;
    let chi = c.proprietario().unwrap();
    let e = |r: Value| { let (c, chi) = (c.clone(), chi.clone()); async move { match c.esegui(&chi, r).await { Ok(x) => tutto(x).await, Err(e) => vec![json!({"errore": e.to_string()})] } } };
    let p = e(json!({"op": "progetto_salva", "nome": "B&B La Torre", "istruzioni": ""})).await[0]["id"].as_str().unwrap().to_string();
    // senza conoscenze non c'è niente da esportare
    assert!(e(json!({"op": "esperto_esporta", "tipo": "progetto", "id": p})).await[0]["errore"].as_str().unwrap().contains("non sa ancora niente"));
    e(json!({"op": "documento_aggiungi", "progetto": p, "nome": "Regolamento.txt", "testo": "Regolamento della casa. Il check-in è dalle 15:00 alle 20:00 e il check-out entro le 10:30. Il parcheggio privato costa 8 euro al giorno e va prenotato. La spiaggia più vicina è a 600 metri dalla casa."})).await;
    let st = &e(json!({"op": "esperto", "tipo": "progetto", "id": p})).await[0];
    assert_eq!((st["fonti"].as_i64(), st["blocchi"].as_i64(), st["letti"].as_i64(), st["schede"].as_i64()), (Some(1), Some(1), Some(0), Some(0)), "{st}");
    // la cottura: schede dal documento, senza quella con il numero inventato, più una domanda aperta
    let v = e(json!({"op": "esperto_cuoci", "tipo": "progetto", "id": p})).await;
    assert_eq!(v.last().unwrap()["esito"], "ok", "{:?}", v.last());
    assert!(testo(&v).contains("è pronto") && testo(&v).contains("scartato 1"), "{}", testo(&v));
    assert!(v.iter().any(|x| x["file_tutti"].as_array().is_some_and(|a| a.len() == 2)), "{v:?}");
    let st = &e(json!({"op": "esperto", "tipo": "progetto", "id": p})).await[0];
    assert_eq!((st["schede"].as_i64(), st["aperte"].as_i64(), st["letti"].as_i64()), (Some(2), Some(1), Some(1)), "{st}");
    // la chat di servizio non diventa conoscenza, e una seconda cottura non rilegge nulla
    let v = e(json!({"op": "esperto_cuoci", "tipo": "progetto", "id": p})).await;
    assert!(testo(&v).contains("(0 nuove)"), "{}", testo(&v));
    assert_eq!(e(json!({"op": "esperto", "tipo": "progetto", "id": p})).await[0]["fonti"], 1);
    // addestramento: si risponde alla domanda aperta e si aggiunge una scheda a mano
    let sc = e(json!({"op": "esperto_schede", "tipo": "progetto", "id": p})).await[0]["schede"].as_array().unwrap().clone();
    assert_eq!(sc[0]["origine"], "d", "{sc:?}");
    e(json!({"op": "esperto_scheda", "tipo": "progetto", "id": p, "scheda": sc[0]["id"], "domanda": sc[0]["domanda"], "risposta": "Sì, i cani di piccola taglia sono benvenuti."})).await;
    let st = &e(json!({"op": "esperto_scheda", "tipo": "progetto", "id": p, "domanda": "C'è il wifi?", "risposta": "Sì, gratuito in tutta la casa. La password è sul tavolo."})).await[0];
    assert_eq!((st["insegnate"].as_i64(), st["aperte"].as_i64()), (Some(2), Some(0)), "{st}");
    // una «risposta approvata» del progetto vale come scheda insegnata e non viene riletta dal modello
    e(json!({"op": "documento_aggiungi", "progetto": p, "nome": "Si può fumare?", "testo": "Domanda: Si può fumare?\nRisposta: Solo in giardino.", "tipo": "risposta"})).await;
    let st = &e(json!({"op": "esperto", "tipo": "progetto", "id": p})).await[0];
    assert_eq!((st["insegnate"].as_i64(), st["fonti"].as_i64(), st["blocchi"].as_i64()), (Some(3), Some(1), Some(1)), "{st}");
    e(json!({"op": "esperto_imposta", "tipo": "progetto", "id": p, "saluto": "Benvenuti alla Torre!", "senza": "Per questo scrivete a info@example.com", "colore": "#0a7"})).await;
    // un altro utente non lo vede
    let altro = nostra_core::Chi { id: "nessuno".into(), ..chi.clone() };
    assert!(c.esegui(&altro, json!({"op": "esperto", "tipo": "progetto", "id": p})).await.is_err());
    // esportazione: pagina e script, che rispondono da soli
    let x = &e(json!({"op": "esperto_esporta", "tipo": "progetto", "id": p})).await[0];
    assert_eq!((x["schede"].as_i64(), x["file"].as_array().unwrap().len()), (Some(5), 2), "{x}");
    assert!(e(json!({"op": "esperto_prova", "tipo": "progetto", "id": p})).await[0]["schede"].as_array().unwrap().iter().any(|c| c["q"] == "Si può fumare?" && c["a"] == "Solo in giardino." && c["o"] == "a"));
    assert!(x["brani"].as_i64().unwrap() >= 1);
    let leggi = |id: String| { let (c, chi) = (c.clone(), chi.clone()); async move { let mut d = vec![]; for r in tutto(c.esegui(&chi, json!({"op": "file_leggi", "id": id})).await.unwrap()).await { if let Some(b) = r["b"].as_str() { d.extend(nostra_core::codice::da_b64(b).unwrap()); } } String::from_utf8(d).unwrap() } };
    let html = leggi(x["file"][0]["id"].as_str().unwrap().to_string()).await;
    let js = leggi(x["file"][1]["id"].as_str().unwrap().to_string()).await;
    assert!(x["file"][0]["nome"] == "Esperto - BB La Torre.html" && html.starts_with("<!doctype html>") && html.contains("NostraEsperto.avvia({") && html.contains("Benvenuti alla Torre!") && html.contains("600 metri"), "{}", x["file"][0]);
    assert!(!html.contains("99 euro") && !html.contains("http://") && !html.contains("https://") && !html.contains("src="), "la pagina deve bastare a se stessa");
    assert!(x["file"][1]["nome"] == "esperto-bb-la-torre.js" && js.contains("module.exports = e"));
    // senza i brani escono solo le schede
    let y = &e(json!({"op": "esperto_esporta", "tipo": "progetto", "id": p, "brani": false})).await[0];
    assert_eq!(y["brani"], 0);
    assert!(!leggi(y["file"][0]["id"].as_str().unwrap().to_string()).await.contains("600 metri"));
    // lo script esportato, eseguito davvero: risponde senza modello
    let dir = std::env::temp_dir().join(format!("nostra-esperto-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("e.js"), &js).unwrap();
    std::fs::write(dir.join("p.js"), "const e=require('./e.js');const q=['a che ora posso arrivare?','quanto si paga per parcheggiare','avete il wi-fi?','posso portare il cane?','quanto dista la spiaggia?','avete una piscina?','ciao'];console.log(JSON.stringify(q.map(x=>{const r=e.chiedi(x);return [r.tipo,r.testo]})))").unwrap();
    if let Ok(o) = std::process::Command::new("node").arg(dir.join("p.js")).output() {
        let r: Vec<(String, String)> = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&o.stderr)));
        assert!(r[0].0 == "scheda" && r[0].1.contains("15:00"), "{r:?}");
        assert!(r[1].0 == "scheda" && r[1].1.contains("8 euro"), "{r:?}");
        assert!(r[2].0 == "scheda" && r[2].1.contains("password"), "{r:?}");
        assert!(r[3].0 == "scheda" && r[3].1.contains("piccola taglia"), "{r:?}");
        assert!(r[4].0 == "brano" && r[4].1.contains("600 metri"), "{r:?}");
        assert!(r[5].0 == "nessuna" && r[5].1.contains("info@example.com"), "{r:?}");
        assert!(r[6].0 == "saluto" && r[6].1 == "Benvenuti alla Torre!", "{r:?}");
    } else { eprintln!("node non c'è: lo script esportato non è stato eseguito"); }
    let _ = std::fs::remove_dir_all(&dir);
    // un audio tra i documenti: il PC lo trascrive con Whisper e il parlato diventa conoscenza
    unsafe { std::env::set_var("NOSTRA_WHISPER", PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/finto-whisper.py")) };
    let mut wav = b"RIFF".to_vec();
    wav.extend((36u32 + 32000).to_le_bytes()); wav.extend(b"WAVEfmt "); wav.extend(16u32.to_le_bytes()); wav.extend(1u16.to_le_bytes()); wav.extend(1u16.to_le_bytes());
    wav.extend(16000u32.to_le_bytes()); wav.extend(32000u32.to_le_bytes()); wav.extend(2u16.to_le_bytes()); wav.extend(16u16.to_le_bytes()); wav.extend(b"data"); wav.extend(32000u32.to_le_bytes()); wav.extend(vec![0u8; 32000]);
    let fa = e(json!({"op": "file_carica", "nome": "intervista.wav", "mime": "audio/wav", "dati": nostra_core::codice::b64(&wav)})).await[0]["id"].clone();
    assert!(e(json!({"op": "documento_aggiungi", "progetto": p, "nome": "intervista.wav", "file": fa})).await[0]["errore"].as_str().unwrap().contains("installa un modello Whisper"));
    let mw = c.catalogo().modelli.into_iter().find(|m| m.id == "whisper-base").unwrap();
    let dw = c.motori.dir_modello("whisper-base");
    std::fs::create_dir_all(&dw).unwrap();
    for f in mw.file { std::fs::File::create(dw.join(f.nome)).unwrap().set_len(f.byte).unwrap(); }
    let da = &e(json!({"op": "documento_aggiungi", "progetto": p, "nome": "intervista.wav", "file": fa})).await[0];
    assert!(da["caratteri"].as_i64().unwrap() > 40, "{da}");
    assert_eq!(e(json!({"op": "esperto", "tipo": "progetto", "id": p})).await[0]["fonti"], 2);
    assert!(e(json!({"op": "esperto_prova", "tipo": "progetto", "id": p})).await[0]["brani"].as_array().unwrap().iter().any(|b| b["t"].as_str().unwrap().contains("Quanto dura la garanzia?")));

    // l'esperto che ragiona: una cartella con motore, modello, pagina, script e avvio
    assert!(e(json!({"op": "esperto", "tipo": "progetto", "id": p})).await[0]["impostazioni"]["sommario"].as_str().unwrap().contains("regolamento"));
    let ai = &e(json!({"op": "esperto_ai", "tipo": "progetto", "id": p})).await[0];
    let cart = PathBuf::from(ai["cartella"].as_str().unwrap_or_else(|| panic!("{ai}")));
    assert!(cart.ends_with("esperti/Esperto - BB La Torre") && ai["panoramica"] == true && ai["byte"].as_i64().unwrap() > 0, "{ai}");
    let avvio = std::fs::read_to_string(cart.join(ai["avvio"].as_str().unwrap())).unwrap();
    assert!(avvio.contains("--path pagina") && avvio.contains("--port 47900") && avvio.contains("--host 127.0.0.1") && avvio.contains("modello"), "{avvio}");
    assert!(std::fs::read_dir(cart.join("modello")).unwrap().count() >= 1 && std::fs::read_dir(cart.join("motore")).unwrap().count() >= 1);
    let pag = std::fs::read_to_string(cart.join("pagina/index.html")).unwrap();
    assert!(pag.contains("\"motore\":\"\"") && pag.contains("\"sommario\":") && pag.contains("600 metri"), "la pagina usa il motore da cui è servita");
    let scr = std::fs::read_to_string(cart.join(ai["script"].as_str().unwrap())).unwrap();
    assert!(scr.contains("\"motore\":\"http://127.0.0.1:47900\"") && scr.contains("data-motore"));
    assert!(std::fs::read_to_string(cart.join("LEGGIMI.txt")).unwrap().contains("COME SI USA"));
    assert!(e(json!({"op": "esperto_apri", "tipo": "progetto", "id": p, "cartella": cart})).await[0]["fatto"] == true);
    assert!(e(json!({"op": "esperto_apri", "tipo": "progetto", "id": p, "cartella": cart.join("../..")})).await[0]["errore"].is_string());
    // la pagina leggera resta senza motore
    assert!(!html.contains("\"motore\":"));

    // l'esperto di una chat: quello che si è detto nella chat
    let ch = e(json!({"op": "chat_invia", "testo": "Ricorda: la garanzia del sensore dura 24 mesi dalla consegna e copre i difetti di fabbrica.", "cerca": "no"})).await[0]["chat"].as_str().unwrap().to_string();
    let v = e(json!({"op": "esperto_cuoci", "tipo": "chat", "id": ch})).await;
    assert!(testo(&v).contains("è pronto"), "{}", testo(&v));
    assert_eq!(e(json!({"op": "esperto", "tipo": "chat", "id": ch})).await[0]["schede"], 1);
    let pk = &e(json!({"op": "esperto_prova", "tipo": "chat", "id": ch})).await[0];
    assert!(pk["schede"][0]["a"].as_str().unwrap().contains("24 mesi") && pk["brani"].as_array().unwrap().is_empty(), "{pk}");
    // eliminata davvero la chat, spariscono anche le sue schede
    e(json!({"op": "chat_elimina", "id": ch, "definitivo": true})).await;
    assert!(e(json!({"op": "esperto", "tipo": "chat", "id": ch})).await[0]["errore"].is_string());
}

#[tokio::test(flavor = "multi_thread")]
async fn verifica_a_fondo() {
    let b = banco();
    let c = &b.c;
    let chi = c.proprietario().unwrap();
    let e = |r: Value| { let (c, chi) = (c.clone(), chi.clone()); async move { match c.esegui(&chi, r).await { Ok(x) => tutto(x).await, Err(e) => vec![json!({"errore": e.to_string()})] } } };
    if std::process::Command::new("python3").arg("--version").output().is_err() { eprintln!("python3 non c'è: prova saltata"); return }
    // senza la verifica a fondo la funzione sbagliata passa così com'è (la sintassi è giusta)
    let v = e(json!({"op": "chat_invia", "testo": "Scrivi la funzione sconto(prezzo, percento)", "cerca": "no"})).await;
    assert!(testo(&v).contains("prezzo - percento") && !testo(&v).contains("Verifica a fondo"), "{}", testo(&v));
    // con la verifica: le prove girano davvero, falliscono, il modello corregge e alla fine passano tutte
    let v = e(json!({"op": "chat_invia", "testo": "Scrivi la funzione sconto(prezzo, percento)", "cerca": "no", "verifica": true})).await;
    let t = testo(&v);
    assert_eq!(v.last().unwrap()["esito"], "ok", "{:?}", v.last());
    assert!(t.contains("(100 - percento) / 100") && !t.contains("prezzo - percento"), "{t}");
    assert!(t.contains("**Verifica a fondo:** 4 prove eseguite, tutte superate dopo 1 correzione") && t.contains("venti per cento") && t.contains("negativo rifiutato"), "{t}");
    assert!(v.iter().any(|x| x["stato"].as_str().is_some_and(|s| s.contains("prove fallite, correggo"))), "{v:?}");
    // JavaScript, se c'è Node
    if std::process::Command::new("node").arg("--version").output().is_ok() {
        let t = testo(&e(json!({"op": "chat_invia", "testo": "Scrivi la funzione conIva(x)", "cerca": "no", "verifica": true})).await);
        assert!(t.contains("x * 1.22") && t.contains("3 prove eseguite, tutte superate dopo 1 correzione"), "{t}");
    }
    // i conti: il totale sbagliato viene ricalcolato e corretto
    let t = testo(&e(json!({"op": "chat_invia", "testo": "Quanto pago in più per tre notti con cane e parcheggio a 8 euro?", "cerca": "no", "verifica": true})).await);
    assert!(t.contains("Totale = 34 euro") && t.contains("1 prove eseguite, tutte superate dopo 1 correzione"), "{t}");
    // una prova sbagliata che continua a fallire viene riesaminata, non si rovina il codice giusto
    let t = testo(&e(json!({"op": "chat_invia", "testo": "Scrivi la funzione sconto(prezzo, percento), prova ostinata", "cerca": "no", "verifica": true})).await);
    assert!(t.contains("(100 - percento) / 100") && t.contains("2 prove eseguite, tutte superate"), "{t}");
    // un programma che non finisce mai non blocca Nostra: dopo i tentativi la risposta dichiara cosa fallisce ancora
    unsafe { std::env::set_var("NOSTRA_COLLAUDO_SECONDI", "2") };
    let v = e(json!({"op": "chat_invia", "testo": "Scrivi la funzione ciclo", "cerca": "no", "verifica": true})).await;
    let t = testo(&v);
    assert!(v.last().unwrap()["esito"] == "ok" && t.contains("falliscono ancora") && t.contains("tempo scaduto") && t.contains("0 prove su 1 superate dopo 2 correzioni"), "{t}");
    // una "correzione" che peggiora non viene consegnata: resta la versione che ha superato più prove
    let t = testo(&e(json!({"op": "chat_invia", "testo": "Scrivi la funzione doppio", "cerca": "no", "verifica": true})).await);
    assert!(t.contains("Prima versione.") && t.contains("x * 2 if x >= 0") && !t.contains("Peggioro") && t.contains("1 prove su 2 superate") && t.contains("test_negativo") && t.contains("Ti consegno la versione che ha superato più prove"), "{t}");
    unsafe { std::env::remove_var("NOSTRA_COLLAUDO_SECONDI") };
    assert!(!std::fs::read_dir(b.dir.join("tmp")).map(|d| d.flatten().any(|f| f.file_name().to_string_lossy().starts_with("collaudo-"))).unwrap_or(false), "le cartelle di prova vanno tolte");
    // una risposta senza codice né conti resta com'è
    let t = testo(&e(json!({"op": "chat_invia", "testo": "Ciao, come stai?", "cerca": "no", "verifica": true})).await);
    assert!(!t.contains("Verifica a fondo"), "{t}");
}
