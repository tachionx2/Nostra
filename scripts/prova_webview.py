import time
from webview import js
js("document.querySelector('#comp textarea').value='Qual è la capitale della Francia?'; document.querySelector('#comp').requestSubmit()")
for _ in range(60):
    time.sleep(2); t = js("document.querySelector('.mess[data-t] .md')?.innerText")
    if t and "Pari" in t: break
print("risposta nell'app:", t); assert t and "Pari" in t
v = js("""new Promise(ok=>{const f=document.createElement('iframe');f.sandbox='allow-scripts';f.src='lab/web.html';addEventListener('message',e=>{if(e.data.pronto)f.contentWindow.postMessage({html:"<script>parent.postMessage({v:typeof NostraNativa},'*')</scr"+"ipt>"},'*');if(e.data.v){f.remove();ok(e.data.v)}});document.body.append(f)})""")
print("ponte visto dal laboratorio:", v); assert v == "undefined"
