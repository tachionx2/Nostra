#!/usr/bin/env python3
"""Interfaccia del telefono con i quattro modi e un servizio in rete finto. Uso: prova_rete.py <Nostra>"""
import atexit, http.server, json, os, subprocess, sys, tempfile, threading
from playwright.sync_api import sync_playwright
visti = []
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def manda(self, tipo, b): self.send_response(200); self.send_header("content-type", tipo); self.send_header("content-length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self): self.manda("application/json", json.dumps({"data": [{"id": "prova/piccolo-8b"}, {"id": "prova/grande-70b:free"}]}).encode())
    def do_POST(self):
        q = json.loads(self.rfile.read(int(self.headers["content-length"]))); visti.append((self.headers["authorization"], q)); u = q["messages"][-1]["content"]
        t = "### FILE: index.html\n```html\n<h1>Gioco dalla rete</h1>\n```\n" if "gioco" in u else "Risposta dal servizio"
        self.manda("text/event-stream", b"".join(b"data: " + json.dumps({"choices": [{"delta": {"content": t[i:i+9]}}]}).encode() + b"\n\n" for i in range(0, len(t), 9)) + b"data: [DONE]\n\n")
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
D = tempfile.mkdtemp(); os.makedirs("foto", exist_ok=True); male = []
p = subprocess.Popen([os.path.abspath(sys.argv[1])], env={**os.environ, "NOSTRA_DIR": D, "NOSTRA_SENZA_BROWSER": "1"}, stdout=subprocess.PIPE, text=True); atexit.register(p.kill)
url = p.stdout.readline().split("attiva: ")[1].strip(); G = url.split("g=")[1]
def ok(c, n):
    print("ok " if c else "NO ", n)
    if not c: male.append(n)
# Il ponte dell'app, rifatto nel browser: stesse richieste, stesso cuore.
PONTE = """window.NostraNativa={onmessage:null,postMessage(t){const m=JSON.parse(t),di=x=>this.onmessage({data:JSON.stringify({id:m.id,...x})});
if(m.tipo!=='chiedi')return setTimeout(()=>di({nome:'Prova',fine:true}));
fetch('/api',{method:'POST',headers:{'x-nostra':'%s'},body:JSON.stringify(m.req)}).then(r=>r.text()).then(t=>{t.split('\\n').filter(Boolean).forEach(riga=>di({riga}));di({fine:true})})}}""" % G
with sync_playwright() as pw:
    b = pw.chromium.launch(channel="chrome", args=["--no-sandbox"]); err = []
    def apri(ponte):
        c = b.new_context(viewport={"width": 360, "height": 780})
        if ponte: c.add_init_script("if(top===window){" + PONTE + "}")
        g = c.new_page(); g.on("pageerror", lambda e: err.append(str(e))); g.goto(url); g.wait_for_selector(".idee"); return g
    g = apri(True); ok(g.locator("#dove button").all_inner_texts() == ["Telefono", "PC", "Rete"], "senza PC: Telefono, PC, Rete"); g.wait_for_timeout(400); g.screenshot(path="foto/r1-modi.png")
    g.click("[data-m=rete]"); g.wait_for_selector("text=Collega un servizio in rete"); g.wait_for_timeout(400); g.screenshot(path="foto/r2-primo.png")
    g.evaluate("document.querySelector('#primo').click()"); g.select_option("#r1", "3"); g.fill("#r2", f"http://127.0.0.1:{srv.server_port}/v1"); g.fill("#r3", "chiave-di-prova"); g.click("#r4"); g.wait_for_selector("#r6")
    ok(g.locator("#r6").input_value() == "prova/grande-70b:free", "modello consigliato gia' scelto"); g.screenshot(path="foto/r3-servizio.png"); g.click("dialog .fine .p"); g.wait_for_selector("text=Uso un modello in rete"); g.wait_for_timeout(500)
    g.fill("#comp textarea", "Ciao, come stai?"); g.click("#inv"); g.wait_for_selector("text=Risposta dal servizio"); ok(visti[-1][0] == "Bearer chiave-di-prova" and visti[-1][1]["model"] == "prova/grande-70b:free", "risposta dal servizio con la chiave"); g.screenshot(path="foto/r4-chat.png")
    g.evaluate("document.querySelector('#menu').click()"); g.click("[data-v=nuova]"); g.fill("#comp textarea", "Crea un gioco"); g.click("#inv")
    try: g.frame_locator("dialog iframe").get_by_text("Gioco dalla rete").wait_for(timeout=20000); ok(True, "gioco creato e provato dal telefono, senza PC")
    except Exception as e: ok(False, "gioco dal telefono " + str(e)[:150])
    g.screenshot(path="foto/r5-gioco.png"); g.click("dialog .fine button >> nth=0"); n = len(visti); g.click("[data-m=telefono]"); g.wait_for_selector("text=Sono sul tuo telefono"); ok(len(visti) == n, "in Telefono nulla va al servizio")
    g.wait_for_selector("text=Prima di iniziare serve un modello"); ok(True, "in Telefono il modello in rete non viene usato di nascosto"); ok(g.evaluate("document.documentElement.scrollWidth") <= 360, "entra nello schermo")
    g.evaluate("document.querySelector('#menu').click()"); g.click("[data-v=modelli]"); g.wait_for_selector("text=grande-70b:free"); g.locator("text=Aggiungi un servizio").scroll_into_view_if_needed(); g.wait_for_timeout(300); g.screenshot(path="foto/r6-modelli.png")
    g = apri(False); g.wait_for_timeout(600); ok(g.locator("#dove button").all_inner_texts() == ["PC", "Rete"], "sul PC: PC e Rete")
    # le scelte per memoria, come le mostra il telefono
    g.evaluate("""()=>{const f=window.fetch;window.fetch=async(u,o)=>{const r=await f(u,o);if(!o||!o.body||!o.body.includes('modelli_consigliati'))return r;return new Response(JSON.stringify({ram_gb:16,video_gb:0,modelli:[],scelte:[{id:'a',nome:'Qwen3.5 2B',byte:1.3e9,giudizio:'leggero'},{id:'b',nome:'Qwen3.5 4B',byte:2.7e9,giudizio:'consigliato'},{id:'c',nome:'Qwen3.5 9B',byte:5.7e9,giudizio:'pesante'}]})+'\\n')}}"""); g.click("#primo"); g.wait_for_selector("text=Scegli il modello"); ok(g.locator("[name=sm]:checked").input_value() == "b", "scelte per memoria, consigliato gia' scelto"); g.screenshot(path="foto/r7-scelte.png"); b.close()
ok(not err, "nessun errore della pagina " + str(err)[:300])
if male: sys.exit("problemi: " + str(male))
