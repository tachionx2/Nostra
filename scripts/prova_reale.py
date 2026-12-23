#!/usr/bin/env python3
"""Prova con motore e modello veri. Uso: prova_reale.py <programma> [--immagine]"""
import base64, json, os, subprocess, sys, tempfile, time, urllib.request
exe, D = os.path.abspath(sys.argv[1]), os.environ.get("NOSTRA_DIR") or tempfile.mkdtemp()
p = subprocess.Popen([exe], env={**os.environ, "NOSTRA_DIR": D, "NOSTRA_SENZA_BROWSER": "1"}, stdout=subprocess.DEVNULL)
B = "http://127.0.0.1:47801/"
def api(op, **k):
    r = urllib.request.Request(B + "api", json.dumps({"op": op, **k}).encode(), {"x-nostra": G})
    out = [json.loads(l) for l in urllib.request.urlopen(r, timeout=3000)]
    assert "errore" not in out[0], out[0]
    return out
def installa(m):
    api("modello_installa", id=m); t = time.time()
    while True:
        x = next(x for x in api("modelli")[0]["modelli"] if x["id"] == m); s = x["scarico"]
        if s and s["errore"]: sys.exit("installazione: " + s["errore"])
        if x["installato"] and not s: print(m, "installato in", int(time.time() - t), "s"); return
        time.sleep(3)
def testo(v):
    t = ""
    for x in v:
        if isinstance(x.get("testo"), str): t = x["testo"]
        t += x.get("d", "")
    assert v[-1].get("esito") == "ok", v[-1]
    return t
try:
    for _ in range(60):
        time.sleep(1)
        try: G = open(os.path.join(D, "gettone")).read(); urllib.request.urlopen(B, timeout=3); break
        except Exception:
            if p.poll() is not None: sys.exit("il programma si e' chiuso")
    installa("qwen3.5-0.8b"); t = time.time()
    r = testo(api("chat_invia", testo="Qual e' la capitale della Francia? Rispondi con una sola parola.")); print("risposta:", r, f"({time.time()-t:.1f} s)"); assert "arigi" in r
    pr = api("progetto_salva", nome="FAQ", istruzioni="", solo_documenti=True)[0]["id"]
    api("documento_aggiungi", progetto=pr, nome="Garanzia", testo="Domanda: Quanto dura la garanzia?\nRisposta: La garanzia dura 37 mesi.", tipo="risposta")
    r = testo(api("chat_invia", progetto=pr, testo="Quanto dura la garanzia?")); print("documenti:", r); assert "37" in r
    for q in ("paper", "web"):
        v = api("chat_invia", testo="metalens achromatic visible", cerca=q); f = next((x["fonti"] for x in v if "fonti" in x), [])
        print(q, [(x["origine"], x["titolo"][:60]) for x in f], [x["avviso"] for x in v if "avviso" in x]); assert f; testo(v)
    print("motore:", api("motore_aggiorna", id="llama")[0]); print("catalogo:", api("catalogo_aggiorna")[0])
    if "--immagine" in sys.argv:
        installa("z-image-turbo"); t = time.time()
        v = api("chat_invia", testo="Crea un'immagine di un faro al tramonto", larghezza=256, altezza=256); testo(v); i = next(x["file"] for x in v if "file" in x)
        b = b"".join(base64.b64decode(x["b"]) for x in api("file_leggi", id=i) if "b" in x); open("immagine.png", "wb").write(b)
        print("immagine:", len(b), "byte in", int(time.time() - t), "s"); assert b[:4] == b"\x89PNG"
    api("chiudi"); p.wait(20); print("TUTTO BENE")
finally: p.kill()
