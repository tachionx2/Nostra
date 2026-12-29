"""Comanda la WebView dell'app attraverso gli strumenti di sviluppo (solo versione di prova)."""
import json, time, urllib.request, websocket
w = None; n = 0
def collega():
    global w
    for tentativo in range(20):  # il collegamento con la WebView puo' tardare
        try: p = next(x for x in json.load(urllib.request.urlopen("http://127.0.0.1:9222/json", timeout=10)) if "nostra.locale" in x["url"]); break
        except Exception:
            if tentativo == 19: raise
            time.sleep(3)
    w = websocket.create_connection(p["webSocketDebuggerUrl"], suppress_origin=True, timeout=300)
collega()
def js(e):
    global n
    # Il simulatore a volte lascia cadere il collegamento con gli strumenti: se la pagina c'e' ancora ci si ricollega, altrimenti l'errore resta.
    for giro in range(3):
        try:
            n += 1; w.send(json.dumps({"id": n, "method": "Runtime.evaluate", "params": {"expression": e, "awaitPromise": True, "returnByValue": True}}))
            while True:
                m = json.loads(w.recv())
                if m.get("id") == n: return m["result"]["result"].get("value")
        except (websocket.WebSocketConnectionClosedException, ConnectionError, BrokenPipeError) as x:
            if giro == 2: raise
            print("collegamento con la WebView caduto, mi ricollego:", x); time.sleep(3); collega()
