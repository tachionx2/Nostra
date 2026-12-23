import json, time, urllib.request, websocket
p = next(x for x in json.load(urllib.request.urlopen("http://127.0.0.1:9222/json")) if "nostra.locale" in x["url"])
w = websocket.create_connection(p["webSocketDebuggerUrl"], suppress_origin=True, timeout=300); n = 0
def js(e):
    global n; n += 1; w.send(json.dumps({"id": n, "method": "Runtime.evaluate", "params": {"expression": e, "awaitPromise": True, "returnByValue": True}}))
    while True:
        m = json.loads(w.recv())
        if m.get("id") == n: return m["result"]["result"].get("value")
js("document.querySelector('#comp textarea').value='Qual è la capitale della Francia? Rispondi con una parola.'; document.querySelector('#comp').requestSubmit()")
for _ in range(60):
    time.sleep(2); t = js("document.querySelector('.mess[data-t] .md')?.innerText")
    if t and "arigi" in t: break
print("risposta nell'app:", t); assert t and "arigi" in t
v = js("""new Promise(ok=>{const f=document.createElement('iframe');f.sandbox='allow-scripts';f.src='lab/web.html';addEventListener('message',e=>{if(e.data.pronto)f.contentWindow.postMessage({html:"<script>parent.postMessage({v:typeof NostraNativa},'*')</scr"+"ipt>"},'*');if(e.data.v){f.remove();ok(e.data.v)}});document.body.append(f)})""")
print("ponte visto dal laboratorio:", v); assert v == "undefined"
