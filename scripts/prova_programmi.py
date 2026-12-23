#!/usr/bin/env python3
"""Esegue davvero i progetti di partenza con i programmi trovati sul PC.
Uso: prova_programmi.py <Nostra> tipo:azione ...   (per esempio blender:esegui cpp:costruisci)"""
import base64, functools, json, os, subprocess, sys, tempfile, threading, time, urllib.request
print = functools.partial(print, flush=True)
exe, D = os.path.abspath(sys.argv[1]), tempfile.mkdtemp()
p = subprocess.Popen([exe], env={**os.environ, "NOSTRA_DIR": D, "NOSTRA_SENZA_BROWSER": "1"}, stdout=subprocess.DEVNULL)
def api(op, **k):
    r = urllib.request.Request("http://127.0.0.1:47801/api", json.dumps({"op": op, **k}).encode(), {"x-nostra": G})
    return [json.loads(l) for l in urllib.request.urlopen(r, timeout=3000)]
ATTESI = {"blender": [".glb", ".blend", ".png"], "freecad": [".step", ".stl", ".FCStd"], "ottica": [".len", ".zmx", ".png"]}
MAGIA = {".glb": b"glTF", ".png": b"\x89PNG", ".step": b"ISO-10303", ".exe": b"MZ", ".len": b"// OSLO"}
male = []
try:
    for _ in range(40):
        time.sleep(1)
        try: G = open(os.path.join(D, "gettone")).read(); api("ciao"); break
        except OSError: assert p.poll() is None, "chiuso"
    pr = api("progetto_salva", nome="Spento", tipo="script")[0]["id"]
    assert "spento" in api("officina_esegui", progetto=pr, azione="esegui")[0].get("errore", ""), "l'officina deve nascere spenta"
    api("officina_attiva", attiva=True)
    print("trovati:", {x["id"]: x["percorso"] for x in api("programmi")[0]["programmi"] if x["percorso"]})
    for v in sys.argv[2:]:
        tipo, az = v.split(":"); t = time.time()
        pr = api("progetto_salva", nome="Prova " + tipo, tipo=tipo)[0]["id"]
        if tipo in ("python", "electron") and az == "esegui":  # finestre: si aprono e si chiudono da sole
            f = {x["percorso"]: x["testo"] for x in api("sorgenti", progetto=pr)[0]["file"]}
            n, a, b = ("main.py", '"--prova" in sys.argv', "True") if tipo == "python" else ("main.js", 'process.argv.includes("--prova")', "true")
            assert a in f[n]; api("sorgente_salva", progetto=pr, percorso=n, testo=f[n].replace(a, b))
        limite = threading.Timer(420, lambda: api("lavoro_ferma", chat=pr)); limite.start()  # niente attese infinite
        r = api("officina_esegui", progetto=pr, azione=az); fine = r[-1]; limite.cancel()
        testo = "".join(x.get("d", "") for x in r)
        creati = {c["nome"]: c for c in fine.get("creati", [])}; ok = fine.get("esito") == "ok"
        attesi = ATTESI.get(tipo, []) if az == "esegui" else [".exe"] if os.name == "nt" and az == "costruisci" else []
        for e in attesi:
            c = next((c for n, c in creati.items() if n.endswith(e)), None)
            if not c: ok = False; print("   manca", e); continue
            inizio = base64.b64decode(next(x["b"] for x in api("file_leggi", id=c["id"]) if "b" in x))[:12]
            if e in MAGIA and not inizio.startswith(MAGIA[e]): ok = False; print("   contenuto sbagliato", e, inizio)
        print("ok " if ok else "NO ", v, f"{time.time()-t:.0f} s", {n: c["byte"] for n, c in creati.items()})
        if not ok: male.append(v); print(fine.get("errore"), "\n", testo[-3000:])
finally: p.kill()
if male: sys.exit("problemi: " + str(male))
