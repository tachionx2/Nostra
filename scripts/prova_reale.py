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
    if os.environ.get("PROVA_VOCE"):
        # riconoscimento vocale locale con Whisper vero, su una registrazione nota
        installa("whisper-base"); t = time.time(); assert api("voce_locale")[0]["pronta"]
        r = api("trascrivi", audio=base64.b64encode(open(os.environ["PROVA_VOCE"], "rb").read()).decode(), lingua="en-US")[0]["testo"]
        print("VOCE:", r, f"({time.time()-t:.1f} s)"); assert "country" in r.lower() and "ask" in r.lower(), "trascrizione sbagliata"
        if os.environ.get("PROVA_VOCE_SOLA"): print("VOCE: TUTTO BENE"); raise SystemExit(0)
    installa("qwen3.5-2b"); t = time.time()
    r = testo(api("chat_invia", testo="Qual è la capitale della Francia?")); print("risposta:", r, f"({time.time()-t:.1f} s)"); assert "Pari" in r
    if os.environ.get("PROVA_BREVE"):
        d = open(os.path.join(D, "motore.log"), errors="replace").read(); print("motore:", [l for l in d.splitlines() if "ulkan" in l or "offload" in l][:6]); print("BREVE: TUTTO BENE"); raise SystemExit(0)
    pr = api("progetto_salva", nome="FAQ", istruzioni="", solo_documenti=True)[0]["id"]
    api("documento_aggiungi", progetto=pr, nome="Garanzia", testo="Domanda: Quanto dura la garanzia?\nRisposta: La garanzia dura 37 mesi.", tipo="risposta")
    for q in ("Quanto dura la garanzia?", "Per quanti mesi vale la garanzia?", "garanzia"):
        r = testo(api("chat_invia", progetto=pr, testo=q)); print("documenti:", r); assert "37" in r or q == "garanzia", q
    # un link come documento del progetto: la pagina viene letta e conservata
    pl = api("progetto_salva", nome="Link", istruzioni="", solo_documenti=True)[0]["id"]
    v = api("documento_aggiungi", progetto=pl, link="https://arxiv.org/abs/1706.03762"); print("link:", str(v)[:200])
    r = testo(api("chat_invia", progetto=pl, testo="What is the title of the paper?")); print("dal link:", r[:200]); assert "ttention" in r, r
    # un'opera lunga scritta in autonomia da un modello vero: indice, sezioni, controlli, file unico
    t = time.time(); v = api("chat_invia", testo="Scrivi un manuale di 10 pagine sulla cura delle piante da appartamento", compito="auto", cerca="auto"); r = testo(v)
    idf = next(x["file"] for x in v if "file" in x); doc = b"".join(base64.b64decode(x["b"]) for x in api("file_leggi", id=idf) if "b" in x).decode()
    print("OPERA", r[:300].replace("\n", " "), "|", len(doc.split()), "parole,", doc.count("\n## "), "titoli,", f"{time.time()-t:.0f} s"); print(doc[:600])
    assert 1200 < len(doc.split()) < 7000 and doc.count("\n## ") >= 3, "opera troppo corta, troppo lunga o senza capitoli"
    it, es = sum(doc.count(x) for x in (" delle ", " che ", " è ", " sono ", " gli ")), sum(doc.count(x) for x in (" los ", " las ", " y ", " está ", " el "))
    print("lingua: parole italiane", it, "spagnole", es); assert it > es * 3, "il manuale non è in italiano"
    # sintesi per trasferire un progetto, scritta da un modello vero
    pr = api("progetti")[0]["progetti"]; v = api("sintesi", tipo="progetto", id=pr[-1]["id"]); idf = next(x["file"] for x in v if "file" in x)
    doc = b"".join(base64.b64decode(x["b"]) for x in api("file_leggi", id=idf) if "b" in x).decode(); print("SINTESI", len(doc.split()), "parole,", doc.count("\n## "), "sezioni |", doc[:500].replace("\n", " "))
    # Riferimenti incrociati con il modello vero: una chat nuova risponde usando un'altra chat collegata. Informativo: dipende dal modello.
    try:
        ca = api('chat_invia', testo='Prendi nota: il codice del cancello è 4729 e il custode si chiama Ottavio.', cerca='no')[0]['chat']
        vr = api('chat_invia', testo='Qual è il codice del cancello di cui parlo nella chat collegata?', cerca='no', legami=[{'tipo': 'chat', 'id': ca}]); tr = testo(vr)
        print('RIFERIMENTO', '4729' in tr, '|', tr[:200].replace('\n', ' '))
        if '4729' not in tr: print('::warning::Il modello piccolo non ha usato la chat collegata')
    except Exception as e: print('::warning::Prova dei riferimenti non riuscita:', str(e)[:200])
    assert doc.startswith("# Sintesi per il trasferimento") and doc.count("\n## ") >= 3 and len(doc.split()) > 60, "sintesi incompleta"
    assert "## Scopo" in doc and "## Goal" not in doc, "la sintesi non è in italiano"
    print("consigliati:", api("modelli_consigliati")[0])
    # tutto automatico: Nostra decide da sola dove cercare e che progetto creare
    for q in ("Chi era Enrico Fermi?", "Quali sono le notizie di oggi sull'economia?", "Riassumi in una frase https://arxiv.org/abs/1706.03762"):
        t = time.time(); v = api("chat_invia", testo=q, compito="auto", cerca="auto"); f = next((x["fonti"] for x in v if "fonti" in x), [])
        print("AUTO", q, "->", {x["origine"] for x in f}, testo(v)[:350].replace("\n", " "), [x["avviso"] for x in v if "avviso" in x], f"{time.time()-t:.0f} s"); assert f
    for d, serve in (("10.7717/peerj.4375", True), ("10.48550/arXiv.1706.03762", True), ("10.1126/science.aaf6644", False)):  # il terzo e' a pagamento
        v = api("chat_invia", testo="Di cosa parla l'articolo con DOI " + d + "?", compito="auto", cerca="auto"); f = next((x["fonti"] for x in v if "fonti" in x), [])
        print("DOI", d, "->", [(x["origine"], x["url"], x["titolo"][:60]) for x in f], [x["avviso"] for x in v if "avviso" in x], testo(v)[:300].replace("\n", " ")); assert f and (not serve or f[0]["origine"].startswith("Versione gratuita")); assert "non è presente" not in testo(v)[:200], "non riconosce l'articolo"
    def fino_al_progetto(q):
        r = urllib.request.urlopen(urllib.request.Request(B + "api", json.dumps({"op": "chat_invia", "testo": q, "compito": "auto", "cerca": "auto"}).encode(), {"x-nostra": G}), timeout=600); c = g = None
        for l in r:
            x = json.loads(l); c = x.get("chat") or c; g = x.get("progetto") or g
            if g or x.get("fine"): break
        api("chat_ferma", id=c); r.close(); return g
    for q, a in (("Crea un gioco di macchine", ["web"]), ("Realizza un registro delle spese di casa", ["web", "python", "codice", "android"])):
        g = fino_al_progetto(q); print("AUTO progetto:", q, "->", g); assert g and g["tipo"] in a
    for q in ("paper", "notizie", "web"):
        v = api("chat_invia", testo="metalens achromatic visible", cerca=q); f = next((x["fonti"] for x in v if "fonti" in x), [])
        print(q, [(x["origine"], x["titolo"][:60]) for x in f], [x["avviso"] for x in v if "avviso" in x]); assert f or q == "notizie", q; testo(v)  # le notizie su un tema raro possono mancare per qualche giorno
    print("motore:", api("motore_aggiorna", id="llama")[0]); print("catalogo:", api("catalogo_aggiorna")[0])
    if "--immagine" in sys.argv:
        installa("z-image-turbo"); t = time.time()
        v = api("chat_invia", testo="Crea un'immagine di un faro al tramonto", larghezza=256, altezza=256); testo(v); i = next(x["file"] for x in v if "file" in x)
        b = b"".join(base64.b64decode(x["b"]) for x in api("file_leggi", id=i) if "b" in x); open("immagine.png", "wb").write(b)
        print("immagine:", len(b), "byte in", int(time.time() - t), "s"); assert b[:4] == b"\x89PNG"
    api("chiudi"); p.wait(20); print("TUTTO BENE")
finally: p.kill()
