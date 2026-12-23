"""Comanda la WebView dell'app attraverso gli strumenti di sviluppo (solo versione di prova)."""
import json, time, urllib.request, websocket
p = next(x for x in json.load(urllib.request.urlopen("http://127.0.0.1:9222/json")) if "nostra.locale" in x["url"])
w = websocket.create_connection(p["webSocketDebuggerUrl"], suppress_origin=True, timeout=300); n = 0
def js(e):
    global n; n += 1; w.send(json.dumps({"id": n, "method": "Runtime.evaluate", "params": {"expression": e, "awaitPromise": True, "returnByValue": True}}))
    while True:
        m = json.loads(w.recv())
        if m.get("id") == n: return m["result"]["result"].get("value")
