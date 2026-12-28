import time
from webview import js
js("document.querySelector('#comp textarea').value='Qual è la capitale della Francia?'; document.querySelector('#comp').requestSubmit()")
for _ in range(60):
    time.sleep(2); t = js("document.querySelector('.mess[data-t] .md')?.innerText")
    if t and "Pari" in t: break
print("risposta nell'app:", t); assert t and "Pari" in t
v = js("""new Promise(ok=>{const f=document.createElement('iframe');f.sandbox='allow-scripts';f.src='lab/web.html';addEventListener('message',e=>{if(e.data.pronto)f.contentWindow.postMessage({html:"<script>parent.postMessage({v:typeof NostraNativa},'*')</scr"+"ipt>"},'*');if(e.data.v){f.remove();ok(e.data.v)}});document.body.append(f)})""")
print("ponte visto dal laboratorio:", v); assert v == "undefined"
# Riferimenti dal telefono vero collegato al PC: una nuova chat consulta quella di prima, che sta sul PC. Solo informativo.
try:
    js("document.querySelector('#nav [data-v=nuova]').click()"); time.sleep(2)
    js("(()=>{const t=document.querySelector('#comp textarea');t.value='@';t.setSelectionRange(1,1);t.dispatchEvent(new InputEvent('input',{data:'@',bubbles:true}))})()")
    for _ in range(20):
        time.sleep(1)
        if js("document.querySelectorAll('dialog[open] [data-lg^=chat]').length"): break
    js("document.querySelector('dialog[open] [data-lg^=chat]').click()"); time.sleep(1); c = js("document.querySelector('#alleg .lg')?.innerText"); assert c and "Chat" in c, c
    js("document.querySelector('#comp textarea').value='Di quale capitale si parla nella chat collegata?'; document.querySelector('#comp').requestSubmit()")
    for _ in range(60):
        time.sleep(2); t = js("[...document.querySelectorAll('.mess[data-t] .md')].pop()?.innerText")
        if t and "Pari" in t: break
    print("RIFERIMENTO DAL TELEFONO:", c.strip()[:60], "|", (t or "")[:120]); assert t and "Pari" in t
except Exception as e: print("::warning::Riferimento dal telefono simulato non confermato:", str(e)[:200])
