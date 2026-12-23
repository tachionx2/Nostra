"""Comanda la WebView dell'app attraverso gli strumenti di sviluppo (solo versione di prova)."""
import json, time, urllib.request, websocket
for tentativo in range(20):  # il collegamento con la WebView puo' tardare
    try: p = next(x for x in json.load(urllib.request.urlopen("http://127.0.0.1:9222/json", timeout=10)) if "nostra.locale" in x["url"]); break
    except Exception as e:
        if tentativo == 19: raise
        time.sleep(3)
w = websocket.create_connection(p["webSocketDebuggerUrl"], suppress_origin=True, timeout=300); n = 0
def js(e):
    global n; n += 1; w.send(json.dumps({"id": n, "method": "Runtime.evaluate", "params": {"expression": e, "awaitPromise": True, "returnByValue": True}}))
    while True:
        m = json.loads(w.recv())
        if m.get("id") == n: return m["result"]["result"].get("value")
