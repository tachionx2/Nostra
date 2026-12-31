//! Verifica a fondo: il codice (o i conti) di una risposta vengono messi alla prova davvero.
//! Il modello scrive le prove, il PC le esegue, e ciò che fallisce torna al modello finché tutto passa.

use super::*;
use super::opera::Penna;

/// Quante volte al massimo si corregge e si riprova.
pub(super) const GIRI: usize = 3;
/// Oltre questo tempo non si comincia un altro giro: si consegna la versione migliore.
pub(super) const TEMPO: u64 = 600;
/// Quante prove al massimo si tengono: poche e certe valgono più di molte dubbie.
const PROVE: usize = 14;

pub(super) enum Collaudo {
    /// Niente da provare, o impossibile provarlo qui: il motivo, da dire all'utente (vuoto = silenzio).
    Niente(String),
    Passa { prove: Vec<String> },
    Fallisce { passate: Vec<String>, fallite: Vec<String>, rapporto: String },
}

/// Le prove scritte dal modello, tenute tra un giro e l'altro.
#[derive(Default)]
pub(super) struct Prove { pub(super) testo: String, pub(super) lingua: &'static str, pub(super) ultime_fallite: Vec<String>, pub(super) riscritte: bool, pub(super) conti: bool }

const GUIDA_PY: &str = r#"
import sys, traceback, io, contextlib, math
def _vicino(a, b, tol=0.01):
    return abs(a - b) <= tol * max(1.0, abs(a), abs(b))
vicino = _vicino
def _corri():
    import builtins
    builtins.input = lambda *a, **k: (_ for _ in ()).throw(RuntimeError("input() non disponibile durante le prove"))
    prove = sorted((n, f) for n, f in globals().items() if n.startswith("test_") and callable(f))
    ok = 0
    for n, f in prove:
        buf = io.StringIO()
        try:
            with contextlib.redirect_stdout(buf): f()
            ok += 1; print("PASS " + n)
        except AssertionError as e:
            riga = traceback.extract_tb(e.__traceback__)[-1]
            print("FAIL " + n + ": " + (str(e) or "assert non vero: " + (riga.line or ""))[:300])
        except BaseException as e:
            print("FAIL " + n + ": " + type(e).__name__ + ": " + str(e)[:300])
    print("TOTALE %d/%d" % (ok, len(prove)))
    sys.exit(0 if prove and ok == len(prove) else 1)
_corri()
"#;

const GUIDA_JS_PRIMA: &str = r#"
const __vm = require("vm"), __fs = require("fs"), __prove = [];
function test(nome, f) { __prove.push([nome, f]); }
function assert(c, m) { if (!c) throw new Error(m || "assert non vero"); }
function assertEqual(a, b, m) { const x = JSON.stringify(a), y = JSON.stringify(b); if (x !== y) throw new Error((m ? m + ": " : "") + "atteso " + y + ", ottenuto " + x); }
function assertClose(a, b, tol, m) { tol = tol === undefined ? 0.01 : tol; if (!(Math.abs(a - b) <= tol * Math.max(1, Math.abs(a), Math.abs(b)))) throw new Error((m ? m + ": " : "") + "atteso circa " + b + ", ottenuto " + a); }
function assertThrows(f, m) { let lanciato = false; try { f(); } catch (e) { lanciato = true; } if (!lanciato) throw new Error(m || "doveva dare errore"); }
for (const f of __FILE__) __vm.runInThisContext(__fs.readFileSync(f, "utf8"), { filename: f });
"#;
const GUIDA_JS_DOPO: &str = r#"
(async () => {
  let ok = 0;
  for (const [n, f] of __prove) {
    try { await f(); ok++; console.log("PASS " + n); }
    catch (e) { console.log("FAIL " + n + ": " + String(e && e.message || e).slice(0, 300)); }
  }
  console.log("TOTALE " + ok + "/" + __prove.length);
  process.exit(__prove.length && ok === __prove.length ? 0 : 1);
})();
"#;

/// Il codice da provare in una risposta: (nome del file, contenuto) e la lingua ("py", "js", "" se nessuna).
pub(super) fn codice_da_provare(t: &str) -> (Vec<(String, String)>, &'static str) {
    let mut file: Vec<(String, String)> = codice::estrai(t).into_iter().filter(|(n, _)| n.ends_with(".py") || n.ends_with(".js") || n.ends_with(".mjs")).collect();
    if file.is_empty() {
        let re = regex::Regex::new(r"(?ms)^```(\w+)[^\n]*\n(.*?)^```").unwrap();
        // Dei blocchi sciolti si prova il più lungo per lingua: gli altri sono di solito esempi d'uso.
        let mut meglio: std::collections::HashMap<&str, String> = Default::default();
        for c in re.captures_iter(t) {
            let est = match c[1].to_lowercase().as_str() { "python" | "py" => "py", "javascript" | "js" => "js", _ => continue };
            if c[2].lines().count() >= 2 && meglio.get(est).is_none_or(|v| v.len() < c[2].len()) { meglio.insert(est, c[2].to_string()); }
        }
        if let Some(c) = meglio.remove("py") { file.push(("soluzione.py".into(), c)); }
        else if let Some(c) = meglio.remove("js") { file.push(("soluzione.js".into(), c)); }
    }
    let lingua = if file.iter().any(|(n, _)| n.ends_with(".py")) { "py" } else if !file.is_empty() { "js" } else { "" };
    file.retain(|(n, _)| if lingua == "py" { n.ends_with(".py") } else { !n.ends_with(".py") });
    (file, lingua)
}

/// Una risposta senza codice ma con dei conti: abbastanza numeri e un segno di calcolo.
pub(super) fn ha_conti(domanda: &str, risposta: &str) -> bool {
    let numeri = |t: &str| t.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).filter(|x| x.chars().any(|c| c.is_ascii_digit())).count();
    let d = domanda.to_lowercase();
    let chiede = ["quanto", "quanti", "quante", "calcol", "totale", "stima", "somma", "media", "percent", "costo", "costa", "how much", "how many", "calculate", "estimate", "total", "average", "%"].iter().any(|k| d.contains(k));
    numeri(risposta) >= 2 && (chiede && numeri(domanda) >= 1 || risposta.contains(" = ") || risposta.contains('×'))
}

fn nome_sicuro(n: &str) -> Option<String> {
    let n = n.replace('\\', "/");
    let p = std::path::Path::new(&n);
    if p.is_absolute() || p.components().any(|c| !matches!(c, std::path::Component::Normal(_))) || n.len() > 120 { return None }
    Some(n)
}

/// Dal testo del modello alle prove eseguibili: toglie i recinti (anche lasciati aperti da una risposta troncata)
/// e scarta le singole prove scritte male, tenendo le altre. Errore = perché non se ne salva nessuna.
pub(super) fn ripulisci_prove(t: &str, lingua: &str) -> std::result::Result<String, String> {
    let re = regex::Regex::new(r"(?ms)^[ \t]*```[\w+-]*[^\n]*\n(.*?)(?:^[ \t]*```|\z)").unwrap();
    let corpo = re.captures_iter(t).map(|c| c[1].to_string()).max_by_key(|c| c.len()).unwrap_or_else(|| t.to_string());
    let (inizio, controlla): (&str, fn(&str, &str) -> Option<String>) = if lingua == "py" { (r"(?m)^def test_", crate::verifica::python) } else { (r"(?m)^test\(", crate::verifica::javascript) };
    let tagli: Vec<usize> = regex::Regex::new(inizio).unwrap().find_iter(&corpo).map(|m| m.start()).collect();
    let Some(&primo) = tagli.first() else { return Err("nel testo non ci sono prove".into()) };
    let nome = if lingua == "py" { "prove.py" } else { "prove.js" };
    if tagli.len() <= PROVE && controlla(nome, &corpo).is_none() { return Ok(corpo) }
    // Troppe prove o qualcosa che non va: si tiene la testa (import, funzioni d'aiuto) e, una per una, le prove che stanno in piedi.
    let testa = &corpo[..primo];
    let mut buone = if controlla(nome, testa).is_none() { testa.to_string() } else { testa.lines().filter(|l| l.starts_with("import ") || l.starts_with("from ")).collect::<Vec<_>>().join("\n") + "\n" };
    let (mut tenute, mut errore) = (0, String::new());
    for (i, &da) in tagli.iter().enumerate() {
        if tenute == PROVE { break }
        let pezzo = &corpo[da..tagli.get(i + 1).copied().unwrap_or(corpo.len())];
        match controlla(nome, &format!("{buone}\n{pezzo}")) {
            None => { buone += pezzo; if !buone.ends_with('\n') { buone.push('\n'); } tenute += 1; }
            Some(e) => { if errore.is_empty() { errore = e; } }
        }
    }
    if tenute == 0 { Err(errore) } else { Ok(buone) }
}

/// Le righe PASS/FAIL scritte dalla guida delle prove.
pub(super) fn leggi_esito(uscita: &str) -> (Vec<String>, Vec<String>) {
    let (mut ok, mut no) = (vec![], vec![]);
    for l in uscita.lines() {
        if let Some(n) = l.strip_prefix("PASS ") { ok.push(n.trim().to_string()); }
        else if let Some(n) = l.strip_prefix("FAIL ") { no.push(n.trim().to_string()); }
    }
    (ok, no)
}

impl Cervello {
    /// Sulle macchine Linux le prove girano senza rete, se il sistema lo permette.
    fn senza_rete(&self) -> bool {
        static SI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *SI.get_or_init(|| cfg!(target_os = "linux") && std::process::Command::new("unshare").args(["-rn", "true"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()))
    }

    /// Un giro di verifica: scrive le prove (se mancano), le esegue e dice com'è andata.
    pub(super) async fn collauda(&self, p: &Penna<'_>, domanda: &str, risposta: &str, prove: &mut Prove) -> Result<Collaudo> {
        if self.op.telefono { return Ok(Collaudo::Niente("La verifica a fondo esegue il codice sul PC: sul telefono da solo non è disponibile.".into())) }
        let (file, mut lingua) = codice_da_provare(risposta);
        let conti = file.is_empty() && ha_conti(domanda, risposta);
        if file.is_empty() && !conti { return Ok(Collaudo::Niente(String::new())) }
        if conti { lingua = "py"; }
        if lingua == "js" && file.iter().any(|(_, c)| regex::Regex::new(r"(?m)^\s*(import\s|export\s)|\bdocument\.|\bwindow\.").unwrap().is_match(c)) {
            return Ok(Collaudo::Niente("Verifica a fondo: questo JavaScript lavora dentro una pagina o usa moduli, quindi qui ho controllato solo la sintassi; il resto si prova nell'anteprima.".into()))
        }
        let (id, nome) = if lingua == "py" { ("python", "Python") } else { ("node", "Node.js") };
        let Some(exe) = programmi::trova(id, self.db.impostazione(&format!("programma.{id}"))) else {
            return Ok(Collaudo::Niente(format!("Verifica a fondo: per eseguire le prove serve {nome} sul PC. Installalo dalla pagina Programmi; intanto ho controllato solo la sintassi.")))
        };
        let dir = self.op.dir.join("tmp").join(format!("collaudo-{}", casuale(8)));
        std::fs::create_dir_all(&dir)?;
        let esito = self.collauda_in(p, domanda, risposta, prove, &file, lingua, conti, &exe, &dir).await;
        let _ = std::fs::remove_dir_all(&dir);
        esito
    }

    #[allow(clippy::too_many_arguments)]
    async fn collauda_in(&self, p: &Penna<'_>, domanda: &str, risposta: &str, prove: &mut Prove, file: &[(String, String)], lingua: &'static str, conti: bool, exe: &std::path::Path, dir: &std::path::Path) -> Result<Collaudo> {
        let mut nomi = vec![];
        for (n, c) in file {
            let Some(n) = nome_sicuro(n) else { continue };
            let a = dir.join(&n);
            if let Some(d) = a.parent() { std::fs::create_dir_all(d)?; }
            std::fs::write(&a, c)?;
            nomi.push(n);
        }
        // Le prove si scrivono una volta e restano le stesse tra un giro e l'altro: altrimenti il bersaglio si sposta.
        // Fanno eccezione i conti: lì la prova contiene il valore dichiarato nella risposta, che a ogni correzione cambia.
        if conti || prove.testo.is_empty() || prove.lingua != lingua {
            p.v.di(json!({"stato": "verifica a fondo: scrivo le prove"}));
            let codice: String = file.iter().map(|(n, c)| format!("FILE {n}:\n{}\n\n", c.chars().take(6000).collect::<String>())).collect();
            let (sis, utente) = if conti {
                ("You are a meticulous checker of calculations. The assistant answered a question with numeric results. Write Python test functions that recompute, independently and step by step from the data given in the QUESTION, every numeric result stated in the ANSWER, and assert that the stated value is right. Rules: only the standard library; each check is a function named test_<what_it_checks>() with no arguments; write the answer's stated value as a literal and compare it with your own computation using `assert vicino(computed, stated), \"explanation with both numbers\"` (vicino allows 1% tolerance); read the units carefully (per day, per person, once per stay...); 2 to 10 functions; do not print, do not call the functions. Output only one ```python block.".to_string(),
                 format!("QUESTION:\n{}\n\nANSWER:\n{}", domanda.chars().take(3000).collect::<String>(), risposta.chars().take(5000).collect::<String>()))
            } else if lingua == "py" {
                (format!("You are a meticulous test engineer. Write Python test functions for the code below, which is saved in these files: {}. Import what you need from them (module name = file name without .py). Rules: only the standard library; each test is a function named test_<what_it_checks>() with no arguments, using plain `assert condition, \"message\"`; for floats use `assert vicino(a, b)`; cover the normal cases, edge cases (empty, zero, negative, very large, wrong type where relevant) and at least three realistic examples taken from the user's request; Expected values must be certain: use only trivial cases you can verify at a glance, values stated in the user's request, or values computed inside the test by an independent method (the standard library, such as datetime, math, statistics, decimal, or a slow brute-force loop). Never guess a number: a wrong expected value is worse than a missing test. Prefer property checks (identities, inverses, symmetry, monotonicity, bounds, zero and one cases) to hand-calculated numbers. Call every function exactly with the name and the parameters it has in the code; no network, no input(), no deleting or writing files outside the current folder; 6 to 12 small, fast tests, each a few lines long; do not call the functions and do not print. Output only one ```python block.", nomi.join(", ")),
                 format!("USER REQUEST:\n{}\n\nCODE:\n{codice}", domanda.chars().take(3000).collect::<String>()))
            } else {
                ("You are a meticulous test engineer. Write JavaScript tests for the code below. The code is already loaded in the global scope: call its functions and classes directly by name, do not use require or import for it. Use only these helpers, already defined: test(name, fn), assert(cond, msg), assertEqual(actual, expected, msg) (deep, via JSON), assertClose(actual, expected, tol), assertThrows(fn, msg). Cover the normal cases, edge cases (empty, zero, negative, very large, wrong type where relevant) and at least three realistic examples taken from the user's request; Expected values must be certain: use only trivial cases you can verify at a glance, values stated in the user's request, or values computed inside the test by an independent method (the standard library, such as datetime, math, statistics, decimal, or a slow brute-force loop). Never guess a number: a wrong expected value is worse than a missing test. Prefer property checks (identities, inverses, symmetry, monotonicity, bounds, zero and one cases) to hand-calculated numbers. Call every function exactly with the name and the parameters it has in the code; no network, no file access; 6 to 12 small, fast tests, each a few lines long, each starting at the beginning of a line with test(. Output only one ```javascript block with the test(...) calls.".to_string(),
                 format!("USER REQUEST:\n{}\n\nCODE:\n{codice}", domanda.chars().take(3000).collect::<String>()))
            };
            let t = self.penna(p, &sis, &utente, 3000, 0.2, false).await?.0;
            let corpo = match ripulisci_prove(&t, lingua) {
                Ok(c) => c,
                Err(e) => return Ok(Collaudo::Niente(format!("Verifica a fondo: il modello non è riuscito a scrivere prove eseguibili ({}), quindi ho controllato solo la sintassi.", e.chars().take(160).collect::<String>()))),
            };
            *prove = Prove { testo: corpo, lingua, ultime_fallite: std::mem::take(&mut prove.ultime_fallite), riscritte: prove.riscritte, conti };
        }
        let guida = if lingua == "py" {
            // Le funzioni del codice sono già a portata di mano: una prova che dimentica l'import non deve fallire per questo.
            let importa: String = nomi.iter().filter_map(|n| n.strip_suffix(".py")).filter(|m| !m.contains('/') && m.chars().all(|c| c.is_alphanumeric() || c == '_') && !m.starts_with(|c: char| c.is_ascii_digit())).map(|m| format!("from {m} import *\n")).collect();
            // Anche i moduli più comuni della libreria standard: una prova che usa `date` o `math` senza importarli non deve fallire per questo.
            let comuni = "import math, statistics, decimal, fractions, itertools, functools, collections, re, json, random, string, datetime as _dt\nfrom datetime import date, timedelta\nfrom decimal import Decimal\nfrom fractions import Fraction\n";
            std::fs::write(dir.join("prove_nostra.py"), format!("{comuni}{importa}{}\n{GUIDA_PY}", prove.testo))?;
            "prove_nostra.py"
        } else {
            std::fs::write(dir.join("prove_nostra.js"), format!("{}\n{}\n{GUIDA_JS_DOPO}", GUIDA_JS_PRIMA.replace("__FILE__", &json!(nomi).to_string()), prove.testo))?;
            "prove_nostra.js"
        };
        p.v.di(json!({"stato": "verifica a fondo: eseguo le prove"}));
        let mut c = if self.senza_rete() { let mut c = tokio::process::Command::new("unshare"); c.arg("-rn").arg(exe); c } else { tokio::process::Command::new(exe) };
        if lingua == "py" { c.args(["-B", "-X", "utf8"]); }
        c.arg(guida).current_dir(dir).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true)
            .env("PYTHONIOENCODING", "utf-8").env("PYTHONDONTWRITEBYTECODE", "1").env_remove("PYTHONSTARTUP").env_remove("PYTHONPATH").env_remove("NODE_OPTIONS");
        #[cfg(windows)]
        c.creation_flags(0x0800_0000);
        let secondi = std::env::var("NOSTRA_COLLAUDO_SECONDI").ok().and_then(|x| x.parse().ok()).unwrap_or(60u64);
        let o = match tokio::time::timeout(Duration::from_secs(secondi), c.output()).await {
            Err(_) => return Ok(Collaudo::Fallisce { passate: vec![], fallite: vec!["tempo scaduto".into()], rapporto: "Le prove non sono finite entro il tempo massimo: c'è probabilmente un ciclo infinito, un'attesa di input o un calcolo troppo lento.".into() }),
            Ok(o) => o.context("avvio delle prove")?,
        };
        let uscita = String::from_utf8_lossy(&o.stdout).to_string();
        let errori = String::from_utf8_lossy(&o.stderr).to_string();
        let (passate, mut fallite) = leggi_esito(&uscita);
        if passate.is_empty() && fallite.is_empty() {
            // Le prove non sono nemmeno partite: errore nel caricare il codice (o nelle prove stesse).
            let coda: String = errori.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
            fallite.push("il codice non si carica".into());
            return Ok(Collaudo::Fallisce { passate, fallite, rapporto: format!("Il codice non si carica o si ferma prima delle prove:\n{}", coda.chars().take(1500).collect::<String>()) })
        }
        if fallite.is_empty() { return Ok(Collaudo::Passa { prove: passate }) }
        let rapporto = format!("{} prove superate, {} fallite:\n{}", passate.len(), fallite.len(), fallite.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n").chars().take(2500).collect::<String>());
        Ok(Collaudo::Fallisce { passate, fallite, rapporto })
    }

    /// Quando le stesse prove falliscono due volte di fila può essere sbagliata la prova: il modello le riesamina, una volta sola.
    pub(super) async fn collaudo_riesamina(&self, p: &Penna<'_>, domanda: &str, prove: &mut Prove, fallite: &[String]) -> Result<bool> {
        let nomi = |v: &[String]| -> Vec<String> { v.iter().map(|f| f.split(':').next().unwrap_or("").trim().to_string()).collect() };
        let stesse = !prove.ultime_fallite.is_empty() && nomi(fallite) == nomi(&prove.ultime_fallite);
        prove.ultime_fallite = fallite.to_vec();
        if !stesse || prove.riscritte || prove.conti { return Ok(false) }
        p.v.di(json!({"stato": "verifica a fondo: riesamino le prove che continuano a fallire"}));
        let t = self.penna(p, "You are a meticulous test engineer reviewing your own tests. Some tests keep failing after the code was corrected twice. For each failing test decide, from the USER REQUEST alone, whether its expected value is really right. If a test expects something the request does not require, or its expected value is miscalculated, fix or remove that test. If the tests are right, return them unchanged. Output only one code block with the complete test file, in the same language and style.",
            &format!("USER REQUEST:\n{}\n\nFAILING TESTS:\n{}\n\nTEST FILE:\n{}", domanda.chars().take(3000).collect::<String>(), fallite.join("\n"), prove.testo), 2200, 0.1, false).await?.0;
        let Ok(corpo) = ripulisci_prove(&t, prove.lingua) else { prove.riscritte = true; return Ok(false) };
        let valide = true;
        prove.riscritte = true;
        if !valide || corpo.trim() == prove.testo.trim() { return Ok(false) }
        prove.testo = corpo;
        Ok(true)
    }
}

#[cfg(test)]
mod prove_del_collaudo {
    use super::*;
    #[test]
    fn riconosce_cosa_provare() {
        let (f, l) = codice_da_provare("Ecco:\n```python\ndef somma(a, b):\n    return a + b\n\nprint(somma(1, 2))\n```\nUso:\n```python\nsomma(1, 2)\n```");
        assert_eq!((f.len(), l, f[0].0.as_str()), (1, "py", "soluzione.py"));
        assert!(f[0].1.contains("def somma"));
        let (f, l) = codice_da_provare("### FILE: calcoli.js\n```js\nfunction iva(x) { return x * 1.22 }\n```\n### FILE: index.html\n```html\n<p>ciao</p>\n```");
        assert_eq!((f.len(), l), (1, "js"));
        assert_eq!(codice_da_provare("Nessun codice qui.").1, "");
        assert!(ha_conti("Quanto pago in totale per 3 notti a 8 euro?", "Paghi 24 euro: 8 × 3."));
        assert!(!ha_conti("Chi era Fermi?", "Un fisico nato nel 1901 e morto nel 1954."));
        assert_eq!(leggi_esito("PASS test_a\nrumore\nFAIL test_b: atteso 3\nTOTALE 1/2"), (vec!["test_a".to_string()], vec!["test_b: atteso 3".to_string()]));
        // risposta troncata a metà dell'ultima prova, senza chiudere il recinto: si salvano le prove intere
        let r = ripulisci_prove("Ecco:\n```python\nfrom soluzione import f\n\ndef test_a():\n    assert f(1) == 2\n\ndef test_b():\n    assert f(2) == 3\n\ndef test_c():\n    assert f(", "py").unwrap();
        assert!(r.contains("def test_a") && r.contains("def test_b") && !r.contains("test_c") && r.starts_with("from soluzione import f"), "{r}");
        assert_eq!(ripulisci_prove("  ```javascript\ntest('a', () => assertEqual(f(1), 2));\ntest('rotta', () => { assertEqual(f(1) 2) });\ntest('b', () => assert(true));\n  ```", "js").unwrap().matches("test(").count(), 2);
        assert!(ripulisci_prove("Non so scrivere prove.", "py").is_err());
        let tante: String = (0..30).map(|i| format!("def test_n{i}():\n    assert True\n\n")).collect();
        assert_eq!(ripulisci_prove(&tante, "py").unwrap().matches("def test_").count(), 14);
        assert!(nome_sicuro("../x.py").is_none() && nome_sicuro("/etc/x.py").is_none() && nome_sicuro("a/b.py").is_some());
    }
}
