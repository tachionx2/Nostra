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
    # Esperto con il modello vero: le schede scritte dal modello piccolo e le risposte del file esportato. Informativo: dipende dal modello.
    try:
        pe = api('progetto_salva', nome='Casa Torre')[0]['id']
        api('documento_aggiungi', progetto=pe, nome='Regolamento.txt', testo='Regolamento della casa vacanze Casa Torre. Il check-in si fa dalle 15:00 alle 20:00; chi arriva più tardi deve avvisare al numero 0171 555 010. Il check-out è entro le 10:30. La colazione è inclusa nel prezzo e si serve dalle 7:30 alle 10:00 nella sala al piano terra. Il parcheggio privato costa 8 euro al giorno e va prenotato. I cani di piccola taglia sono ammessi con un supplemento di 10 euro a soggiorno. La spiaggia più vicina è a 600 metri. Nelle camere è vietato fumare. Il wifi è gratuito: la password è scritta sul cartoncino in camera.')
        import time as _t; t0 = _t.time(); ve = api('esperto_cuoci', tipo='progetto', id=pe); se = api('esperto', tipo='progetto', id=pe)[0]
        sc = api('esperto_schede', tipo='progetto', id=pe)[0]['schede']
        print('ESPERTO', se['schede'], 'schede,', se['aperte'], 'aperte, in', round(_t.time() - t0), 's |', ' || '.join(x['domanda'] + ' -> ' + x['risposta'][:70] for x in sc[:8]).replace('\n', ' '))
        fe = api('esperto_esporta', tipo='progetto', id=pe)[0]['file']
        js = b''.join(base64.b64decode(x['b']) for x in api('file_leggi', id=fe[1]['id']) if 'b' in x)
        import tempfile, subprocess as _sp; de = tempfile.mkdtemp(); open(os.path.join(de, 'e.js'), 'wb').write(js)
        open(os.path.join(de, 'p.js'), 'w').write("const e=require('./e.js');for(const q of ['a che ora posso arrivare?','la colazione è compresa?','posso portare il cane?','quanto costa il parcheggio?','si può fumare in camera?','avete una piscina?']){const r=e.chiedi(q);console.log(q+' => '+r.tipo+': '+r.testo.replace(/\\n/g,' ').slice(0,90))}")
        print('ESPERTO ESPORTATO', len(js), 'byte\n' + _sp.run(['node', os.path.join(de, 'p.js')], capture_output=True, text=True, encoding='utf-8').stdout)
        if se['schede'] < 3: print('::warning::Il modello piccolo ha scritto poche schede per l esperto:', se['schede'])
    except Exception as e: print('::warning::Prova dell esperto non riuscita:', str(e)[:300])
    # L'esperto che ragiona, con motore e modello veri: la cartella avviata da sola, senza Nostra, e le risposte del modello vincolato alle conoscenze.
    try:
        import urllib.request as _u, subprocess as _sp, tempfile, time as _t
        ea = api('esperto_ai', tipo='progetto', id=pe)[0]; ca = ea['cartella']; print('ESPERTO CHE RAGIONA', ea['modello'], ea['byte'] >> 20, 'MB, panoramica', ea['panoramica'], '|', sorted(os.listdir(ca)), len(os.listdir(os.path.join(ca, 'motore'))), 'file del motore')
        riga = [l for l in open(os.path.join(ca, ea['avvio']), encoding='utf-8').read().splitlines() if 'llama-server' in l and '--path' in l][0]
        dia = open(os.path.join(ca, 'avvio.log'), 'w'); pm = _sp.Popen(riga, cwd=ca, shell=True, stdout=dia, stderr=dia)
        try:
            for _ in range(150):
                try:
                    if _u.urlopen('http://127.0.0.1:47900/health', timeout=3).status == 200: break
                except Exception: _t.sleep(2)
            else: print('::warning::Il motore dell esperto non si avvia:', open(os.path.join(ca, 'avvio.log'), errors='replace').read()[-600:])
            pag = _u.urlopen('http://127.0.0.1:47900/', timeout=20).read().decode('utf-8', 'replace'); print('PAGINA SERVITA DAL MOTORE', len(pag), 'NostraEsperto.avvia(' in pag)
            rq = _u.Request('http://127.0.0.1:47900/v1/chat/completions', data=b'{"messages":[{"role":"user","content":"ciao"}],"max_tokens":4}', headers={'Content-Type': 'application/json', 'Origin': 'https://www.example.com'}); print('DA UN ALTRO SITO', _u.urlopen(rq, timeout=120).headers.get('Access-Control-Allow-Origin'))
            sj = [f for f in os.listdir(ca) if f.endswith('.js')][0]; de = tempfile.mkdtemp()
            open(os.path.join(de, 'p.js'), 'w', encoding='utf-8').write("const e=require(" + json.dumps(os.path.join(ca, sj)) + ");(async()=>{for(const q of ['Arrivo alle 21:30: è un problema? Cosa devo fare?','Resto 3 notti con la macchina e un cane piccolo: quanto pago in più in totale?','Riassumi le regole principali in tre punti','E la colazione?','Avete una piscina?','Qual è la capitale della Francia?']){const t=Date.now();const r=await e.ragiona(q);console.log('> '+q+'\\n  ['+r.tipo+', '+Math.round((Date.now()-t)/1000)+' s'+(r.senzaModello?', '+r.senzaModello:'')+'] '+r.testo.replace(/\\n+/g,' / ').slice(0,420))}})()")
            print(_sp.run(['node', os.path.join(de, 'p.js')], capture_output=True, text=True, encoding='utf-8', timeout=1500).stdout)
        finally:
            if os.name == 'nt': _sp.run(['taskkill', '/F', '/T', '/PID', str(pm.pid)], capture_output=True); _sp.run(['taskkill', '/F', '/IM', 'llama-server.exe'], capture_output=True) if False else None
            else: pm.kill()
    except Exception as e: print('::warning::Prova dell esperto che ragiona non riuscita:', str(e)[:300])
    # Verifica a fondo con il modello vero: prove scritte dal modello, eseguite davvero, correzioni. Informativo: dipende dal modello.
    try:
        import time as _t
        for dq in ['Scrivi in Python una funzione rata_mutuo(capitale, tasso_annuo_percento, anni) che calcola la rata mensile con ammortamento alla francese; con tasso zero la rata è capitale diviso il numero di mesi.', 'Scrivi in Python una funzione giorni_tra(data1, data2) che dà i giorni tra due date scritte come GG/MM/AAAA, e una funzione bisestile(anno).', 'Un artigiano lavora 6 ore e mezza a 38 euro all ora, usa materiali per 142,50 euro e applica l IVA al 22% su tutto. Quanto paga il cliente in totale?']:
            t0 = _t.time(); vf = api('chat_invia', testo=dq, cerca='no', verifica=True); tf = testo(vf)
            print('VERIFICA A FONDO', round(_t.time() - t0), 's |', [x['stato'] for x in vf if 'stato' in x and 'verifica' in x['stato']], '|', tf.split('---')[-1].strip().replace('\n', ' ')[:500] if 'Verifica a fondo' in tf else 'NESSUNA NOTA: ' + tf[-200:].replace('\n', ' '))
    except Exception as e: print('::warning::Prova della verifica a fondo non riuscita:', str(e)[:300])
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
