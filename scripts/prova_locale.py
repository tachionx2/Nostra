"""Installa nel telefono il modello piccolo e fa una domanda, senza PC."""
import json, time
from webview import js
js("""window.__n=9e5;window.__q=req=>new Promise(ok=>{const id=++__n,v=[],f=e=>{const m=JSON.parse(e.data);if(m.id!==id)return;if(m.riga){v.push(JSON.parse(m.riga));window.__u=v}if(m.fine){NostraNativa.removeEventListener('message',f);ok(JSON.stringify(v))}};NostraNativa.addEventListener('message',f);NostraNativa.postMessage(JSON.stringify({id,tipo:'chiedi',dove:null,req}))});0""")
def op(o, **k): return json.loads(js("__q(%s)" % json.dumps({"op": o, **k})))
print(op("ciao")[0]["utente"]["ruolo"]); print(op("modello_installa", id="qwen3.5-0.8b"))
while True:
    m = next(x for x in op("modelli")[0]["modelli"] if x["id"] == "qwen3.5-0.8b"); s = m["scarico"]
    if s and s["errore"]: raise SystemExit(s["errore"])
    if m["installato"] and not s: break
    print('scarico', s and round(s['fatto'] / 1e6), 'MB'); time.sleep(5)
print("modello installato"); t = time.time()
js("window.__r='';__q({op:'chat_invia',testo:'Ciao, come ti chiami?'}).then(r=>{__r=r});0")
while not (r := js("__r")):
    time.sleep(5); print(int(time.time() - t), "s", str(js("JSON.stringify(window.__u||0)"))[-160:]); assert time.time() - t < 700, "troppo lento: " + str(js("JSON.stringify(__u||0).slice(-600)"))
r = json.loads(r); print("risposta dal telefono:", "".join(x.get("d", "") for x in r)[:300], r[-1], int(time.time() - t), "s"); assert r[-1].get("esito") == "ok"
