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
