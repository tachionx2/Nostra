import json, os, subprocess, time, urllib.request
G = open(os.environ["NOSTRA_DIR"] + "/gettone").read()
def api(op, **k): return json.loads(urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:47801/api", json.dumps({"op": op, **k}).encode(), {"x-nostra": G}), timeout=300).readline())
l = api("invito_crea", utente=api("ciao")["utente"]["id"])["link"]
# il codice vale una volta sola e non va scritto nel diario pubblico della prova
subprocess.run(["adb", "shell", f"am start -W -a android.intent.action.VIEW -d '{l}'"], check=True, stdout=subprocess.DEVNULL)
for _ in range(30):
    time.sleep(3)
    if api("utenti")["dispositivi"]: print("telefono abbinato"); break
else: raise SystemExit("il telefono non si e' abbinato")
