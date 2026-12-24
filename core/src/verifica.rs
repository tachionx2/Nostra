//! Controlli automatici sul codice scritto dal modello, prima di consegnarlo:
//! sintassi di JavaScript, Python, JSON e delle pagine HTML. Non servono programmi installati.
use crate::codice;

fn riga_di(t: &str, byte: usize) -> usize { t[..byte.min(t.len())].matches('\n').count() + 1 }

/// Errori di sintassi JavaScript (anche moduli e JSX/TypeScript, secondo l'estensione).
pub fn javascript(nome: &str, t: &str) -> Option<String> {
    use oxc_span::SourceType;
    let a = oxc_allocator::Allocator::default();
    let est = nome.rsplit('.').next().unwrap_or("").to_lowercase();
    let tipi: Vec<SourceType> = match est.as_str() { "ts" => vec![SourceType::ts()], "tsx" => vec![SourceType::tsx()], "jsx" => vec![SourceType::jsx()], "mjs" => vec![SourceType::mjs()], "cjs" => vec![SourceType::cjs()],
        // Un file .js può essere uno script o un modulo: è sbagliato solo se non è nessuno dei due.
        _ => vec![SourceType::mjs(), SourceType::cjs()] };
    let mut primo = None;
    for tp in tipi {
        let r = oxc_parser::Parser::new(&a, t, tp).parse();
        if !r.diagnostics.has_errors() { return None }
        if primo.is_none() {
            primo = r.diagnostics.iter().find(|e| e.severity == oxc_diagnostics::Severity::Error).map(|e| {
                let dove = e.labels.first().map(|l| riga_di(t, l.offset() as usize)).unwrap_or(0);
                if dove > 0 { format!("{nome}, riga {dove}: {}", e.message) } else { format!("{nome}: {}", e.message) }
            });
        }
    }
    primo.or(Some(format!("{nome}: errore di sintassi")))
}

pub fn python(nome: &str, t: &str) -> Option<String> {
    let e = rustpython_parser::parse(t, rustpython_parser::Mode::Module, nome).err()?;
    let riga = riga_di(t, usize::from(e.offset));
    let testo = t.lines().nth(riga - 1).unwrap_or("");
    // Le f-string annidate di Python 3.12 sono valide ma questo controllo non le conosce: nel dubbio, nessun errore.
    if testo.contains("f\"") || testo.contains("f'") || t.lines().nth(riga.saturating_sub(2)).is_some_and(|l| l.contains("f\"") || l.contains("f'")) { return None }
    Some(format!("{nome}, riga {riga}: {} — `{}`", e.error, testo.trim().chars().take(100).collect::<String>()))
}

pub fn json(nome: &str, t: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(t).err().map(|e| format!("{nome}, riga {}: JSON non valido ({})", e.line(), e.to_string().split(" at line").next().unwrap_or("")))
}

/// Una pagina HTML: gli script interni devono essere JavaScript valido e i tag principali chiusi.
pub fn html(nome: &str, t: &str) -> Vec<String> {
    let mut out = vec![];
    let re = regex::Regex::new(r"(?is)<script\b([^>]*)>(.*?)</script\s*>").unwrap();
    for c in re.captures_iter(t) {
        let (attr, corpo) = (c[1].to_lowercase(), &c[2]);
        if corpo.trim().is_empty() || attr.contains("src=") { continue }
        let tipo = regex::Regex::new(r#"type\s*=\s*["']?([\w/+.-]+)"#).unwrap().captures(&attr).map(|x| x[1].to_string()).unwrap_or_default();
        if !(tipo.is_empty() || tipo == "module" || tipo.contains("javascript")) { continue }
        let prima = riga_di(t, c.get(2).unwrap().start()) - 1;
        if let Some(e) = javascript(if tipo == "module" { "x.mjs" } else { "x.js" }, corpo) {
            // Il numero di riga va riferito alla pagina, non al solo script.
            let e = regex::Regex::new(r"^x\.m?js(?:, riga (\d+))?: ").unwrap().replace(&e, |k: &regex::Captures| match k.get(1) { Some(n) => format!("{nome}, riga {}: ", n.as_str().parse::<usize>().unwrap_or(0) + prima), None => format!("{nome}: ") }).to_string();
            out.push(e);
        }
    }
    let conta = |p: &str| regex::Regex::new(p).unwrap().find_iter(t).count();
    if conta(r"(?i)<script\b") != conta(r"(?i)</script\s*>") { out.push(format!("{nome}: un tag <script> non è chiuso (il file è probabilmente troncato)")); }
    else if conta(r"(?i)<style\b") != conta(r"(?i)</style\s*>") { out.push(format!("{nome}: un tag <style> non è chiuso")); }
    else if conta(r"(?i)<html\b") > 0 && conta(r"(?i)</html\s*>") == 0 { out.push(format!("{nome}: manca </html> (il file è probabilmente troncato)")); }
    out
}

pub fn file(nome: &str, t: &str) -> Vec<String> {
    let est = nome.rsplit('.').next().unwrap_or("").to_lowercase();
    con_tipo(nome, &est, t)
}

fn con_tipo(nome: &str, est: &str, t: &str) -> Vec<String> {
    match est {
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" => javascript(nome, t).into_iter().collect(),
        "py" => python(nome, t).into_iter().collect(),
        "json" | "webmanifest" => json(nome, t).into_iter().collect(),
        "html" | "htm" => html(nome, t),
        _ => vec![],
    }
}

/// Tutti i difetti trovati in una risposta: nei file dichiarati e nei blocchi di codice sciolti.
pub fn risposta(t: &str) -> Vec<String> {
    let mut out = vec![];
    let f = codice::estrai(t);
    for (n, c) in &f { out.extend(file(n, c)); }
    if f.is_empty() {
        let re = regex::Regex::new(r"(?ms)^```(\w+)[^\n]*\n(.*?)^```").unwrap();
        for (i, c) in re.captures_iter(t).enumerate() {
            let est = match c[1].to_lowercase().as_str() { "python" | "py" => "py", "javascript" | "js" => "js", "typescript" | "ts" => "ts", "json" => "json", "html" => "html", _ => continue };
            // I frammenti brevi sono spesso esempi parziali, non programmi.
            if c[2].lines().count() < 4 && est != "json" { continue }
            out.extend(con_tipo(&format!("blocco {} ({})", i + 1, &c[1]), est, &c[2]));
        }
        // I blocchi che non si chiudono indicano una risposta troncata.
        if t.lines().filter(|l| l.trim_start().starts_with("```")).count() % 2 == 1 && t.len() > 400 { out.push("la risposta si interrompe a metà di un blocco di codice".into()); }
    }
    out.truncate(8);
    out
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn trova_gli_errori_veri() {
        assert!(javascript("a.js", "const x = {a: 1; b: 2}").unwrap().contains("a.js, riga 1"));
        assert_eq!(javascript("a.js", "import x from './y.js'; export const z = async () => { await x?.(); for await (const q of z()) console.log(`${q ?? 1}`) }"), None);
        assert_eq!(javascript("a.js", "var module = {}; with (Math) { var y = cos(1) } function f() { return 08 }"), None, "script classico");
        assert_eq!(javascript("a.ts", "interface A { x: number } const f = (a: A): number => a.x as number;"), None);
        assert_eq!(javascript("a.jsx", "export default () => <div className='x'>{1}</div>"), None);
        assert!(python("a.py", "def f(x):\n    return x +\n").unwrap().contains("riga 2"));
        assert_eq!(python("a.py", "import numpy as np\nclass A:\n    def f(self, x: int = 3) -> int:\n        match x:\n            case 1: return 1\n        return [y for y in range(x) if (z := y) > 1][0]\n\nasync def g():\n    async with a as b:\n        print(f'{b!r:>10}', end='')\n"), None);
        assert_eq!(python("a.py", "d = {'k': 1}\nprint(f\"{d[\"k\"]}\")\n"), None, "f-string di Python 3.12");
        assert!(json("a.json", "{\"a\": 1,}").unwrap().contains("riga 1"));
        let h = html("index.html", "<html><body>\n<script>\nlet a = 1;\nfunction f( {\n</script>\n<script type=\"application/ld+json\">{nope</script><script src=\"x.js\"></script></body></html>");
        assert_eq!(h.len(), 1); assert!(h[0].starts_with("index.html, riga 4") || h[0].starts_with("index.html, riga 5"), "{h:?}");
        assert!(html("i.html", "<html><body><script>let a = 1;</body>")[0].contains("non è chiuso"));
        assert!(html("i.html", "<!doctype html><html><body><h1>Ok</h1><script type=module>import {a} from './a.js'; a()</script></body></html>").is_empty());
    }
    #[test]
    fn nelle_risposte() {
        assert!(risposta("Ecco:\n### FILE: gioco.js\n```js\nfunction ( {\n```\n")[0].starts_with("gioco.js"));
        assert!(risposta("Ecco:\n### FILE: gioco.js\n```js\nconst a = 1;\n```\n### FILE: stile.css\n```css\na{b:c\n```\n").is_empty());
        assert!(risposta("Uso:\n```python\nprint(\n```\n").is_empty(), "frammento breve");
        assert!(risposta("Programma:\n```python\nimport sys\ndef f(:\n    pass\nf()\nprint(1)\n```\n")[0].contains("blocco 1 (python), riga 2"));
        assert!(risposta("Solo testo, con `codice` in linea e **grassetto**.").is_empty());
        assert!(risposta("```bash\nfor f in *; do echo $f; done\nls\ncd\npwd\n```").is_empty());
    }
}
