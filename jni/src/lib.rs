//! Ponte tra l'app Android e il cuore di Nostra.
use anyhow::{anyhow, Context, Result};
use jni::{
    objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue},
    sys::jstring,
    JNIEnv, JavaVM,
};
use nostra_core::{rete, Cervello, Esito, Opzioni};
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex, OnceLock}};

struct Stato { rt: tokio::runtime::Runtime, vm: JavaVM, chiave: [u8; 32], locale: Arc<Cervello>, clienti: tokio::sync::Mutex<HashMap<String, Arc<rete::Cliente>>>, corse: Mutex<HashMap<i64, tokio::task::AbortHandle>>, _ctx: GlobalRef }
static S: OnceLock<Stato> = OnceLock::new();

fn testo(e: &mut JNIEnv, s: &JString) -> String { e.get_string(s).map(|x| x.into()).unwrap_or_default() }

fn avvia(e: &mut JNIEnv, ctx: &JObject, dir: String, lib: String, chiave: &JByteArray) -> Result<()> {
    if S.get().is_some() { return Ok(()) }
    let g = e.new_global_ref(ctx)?;
    let vm = e.get_java_vm()?;
    #[cfg(target_os = "android")]
    unsafe { iroh::dns::install_android_jni_context(vm.get_java_vm_pointer() as *mut _, g.as_obj().as_raw() as *mut _); }
    let k: [u8; 32] = e.convert_byte_array(chiave)?.try_into().map_err(|_| anyhow!("chiave non valida"))?;
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
    let motore = PathBuf::from(lib).join("libllama-server.so");
    let locale = { let _g = rt.enter(); Cervello::avvia(Opzioni { dir: dir.into(), nome: "Questo telefono".into(), telefono: true, motore_fisso: motore.exists().then_some(motore) })? };
    let _ = S.set(Stato { rt, vm, chiave: k, locale, clienti: Default::default(), corse: Default::default(), _ctx: g });
    Ok(())
}

#[no_mangle]
pub extern "system" fn Java_io_github_tachionx2_nostra_Ponte_avvia<'l>(mut e: JNIEnv<'l>, _c: JClass<'l>, ctx: JObject<'l>, dir: JString<'l>, lib: JString<'l>, chiave: JByteArray<'l>) -> jstring {
    let (dir, lib) = (testo(&mut e, &dir), testo(&mut e, &lib));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| avvia(&mut e, &ctx, dir, lib, &chiave)));
    let t = match r { Ok(Ok(())) => String::new(), Ok(Err(x)) => format!("{x:#}"), Err(_) => "errore interno".into() };
    e.new_string(t).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

async fn cliente(s: &'static Stato, b: &Value) -> Result<Arc<rete::Cliente>> {
    let (m, r) = (b["m"].as_str().unwrap_or("pubblica"), b["r"].as_str());
    let k = format!("{m}|{}", r.unwrap_or(""));
    let mut g = s.clienti.lock().await;
    if let Some(c) = g.get(&k) { return Ok(c.clone()) }
    let c = Arc::new(rete::Cliente::nuovo(rete::apri(&s.chiave, m, r, None).await?));
    g.insert(k, c.clone());
    Ok(c)
}

async fn corri(s: &'static Stato, dove: &Value, req: &str, di: &(dyn Fn(Option<&str>) + Send + Sync)) -> Result<()> {
    let r: Value = serde_json::from_str(req).context("richiesta non valida")?;
    if r["op"] == "risveglia" {
        for m in r["mac"].as_array().into_iter().flatten().filter_map(|m| m.as_str()) { rete::risveglia(m)?; }
        di(Some("{\"ok\":true}"));
        return Ok(());
    }
    if dove.is_null() {
        match s.locale.esegui(&s.locale.proprietario()?, r).await? {
            Esito::Uno(v) => di(Some(&v.to_string())),
            Esito::Flusso(mut f) => while let Some(v) = f.recv().await { di(Some(&v.to_string())) },
        }
        return Ok(());
    }
    let a = serde_json::from_value(dove["a"].clone()).context("indirizzo del PC non valido")?;
    let c = cliente(s, dove).await?;
    if r["op"] == "percorso" { di(Some(&json!({"percorso": c.percorso(&a).await}).to_string())); return Ok(()) }
    let mut x = c.chiedi(&a, req).await?;
    while let Some(l) = x.prossima().await.context("collegamento interrotto")? { di(Some(&l)) }
    Ok(())
}

/// `dove`: "null" per il telefono, altrimenti il recapito del PC. Ogni riga arriva a `Ascolto.riga`, poi null.
#[no_mangle]
pub extern "system" fn Java_io_github_tachionx2_nostra_Ponte_chiedi<'l>(mut e: JNIEnv<'l>, _c: JClass<'l>, id: jni::sys::jlong, dove: JString<'l>, req: JString<'l>, asc: JObject<'l>) {
    let Some(s) = S.get() else { return };
    let (dove, req) = (testo(&mut e, &dove), testo(&mut e, &req));
    let Ok(asc) = e.new_global_ref(asc) else { return };
    let mut g = s.corse.lock().unwrap();
    let h = s.rt.spawn(async move {
        let di = |l: Option<&str>| {
            let Ok(mut e) = s.vm.attach_current_thread() else { return };
            let _ = e.with_local_frame(8, |e| -> jni::errors::Result<()> {
                let o = match l { Some(l) => JObject::from(e.new_string(l)?), None => JObject::null() };
                e.call_method(&asc, "riga", "(Ljava/lang/String;)V", &[JValue::Object(&o)])?;
                Ok(())
            });
            if e.exception_check().unwrap_or(false) { let _ = e.exception_clear(); }
        };
        let dove: Value = serde_json::from_str(&dove).unwrap_or(Value::Null);
        if let Err(x) = corri(s, &dove, &req, &di).await { di(Some(&json!({"errore": format!("{x:#}")}).to_string())); }
        di(None);
        s.corse.lock().unwrap().remove(&id);
    });
    g.insert(id, h.abort_handle());
}

#[no_mangle]
pub extern "system" fn Java_io_github_tachionx2_nostra_Ponte_annulla<'l>(_e: JNIEnv<'l>, _c: JClass<'l>, id: jni::sys::jlong) {
    if let Some(h) = S.get().and_then(|s| s.corse.lock().unwrap().remove(&id)) { h.abort(); }
}

/// Decodifica il QR per mostrare il nome del PC prima di collegarsi.
#[no_mangle]
pub extern "system" fn Java_io_github_tachionx2_nostra_Ponte_leggiBiglietto<'l>(mut e: JNIEnv<'l>, _c: JClass<'l>, l: JString<'l>) -> jstring {
    let t = testo(&mut e, &l);
    let v = rete::leggi_biglietto(&t).unwrap_or_else(|x| json!({"errore": format!("{x:#}")}));
    e.new_string(v.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
