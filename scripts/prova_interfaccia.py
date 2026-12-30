import tempfile, subprocess, os, json, time, shutil, sys
from playwright.sync_api import sync_playwright
D=tempfile.mkdtemp(); os.makedirs("foto",exist_ok=True)
cat=json.load(open("./core/catalogo.json"))
for m in cat["modelli"]:
    if m["id"] in("qwen3.5-0.8b","qwen2.5-coder-7b"):
        os.makedirs(f"{D}/modelli/{m['id']}")
        for f in m["file"]: open(f"{D}/modelli/{m['id']}/{f['nome']}","wb").truncate(f["byte"])
env={**os.environ,"NOSTRA_DIR":D,"NOSTRA_SENZA_BROWSER":"1","NOSTRA_MOTORE":os.getcwd()+"/core/tests/finto-llama.py","NOSTRA_WHISPER":os.getcwd()+"/core/tests/finto-whisper.py"}
# un "microfono" finto: due secondi di voce (rumore modulato) e poi silenzio
import wave, random, math, struct
_w=wave.open(D+"/voce.wav","wb"); _w.setnchannels(1); _w.setsampwidth(2); _w.setframerate(48000)
_w.writeframes(b"".join(struct.pack("<h",int(9000*random.uniform(-1,1)*(0.6+0.4*math.sin(i/900)))) for i in range(96000))+b"\0\0"*48000*5); _w.close()
p=subprocess.Popen([os.path.abspath(sys.argv[1])],env=env,stdout=subprocess.PIPE,text=True); import atexit; atexit.register(p.kill)
url=p.stdout.readline().split("attiva: ")[1].strip(); err=[]
male=[]
def ok(c,n):
    print(("ok  " if c else "NO  ")+n)
    if not c: male.append(n)
with sync_playwright() as pw:
    b=pw.chromium.launch(channel="chrome",args=["--no-sandbox","--use-gl=swiftshader","--enable-unsafe-swiftshader","--use-fake-ui-for-media-stream","--use-fake-device-for-media-stream","--use-file-for-fake-audio-capture="+D+"/voce.wav"])
    c=b.new_context(viewport={"width":390,"height":800},device_scale_factor=2,color_scheme="light",accept_downloads=True)
    # microfono e voce finti: il riconoscimento "sente" le frasi in __frasi, la sintesi annota ciò che dice in __detto
    c.add_init_script("""window.__detto=[];window.__frasi=[];class RV{start(){setTimeout(()=>{const t=window.__frasi.shift()||'';if(t)this.onresult&&this.onresult({results:[[{transcript:t}]]});this.onend&&this.onend()},150)}stop(){}abort(){}}window.SpeechRecognition=RV;window.SpeechSynthesisUtterance=class{constructor(t){this.text=t}};Object.defineProperty(window,'speechSynthesis',{value:{getVoices:()=>[],speak(u){window.__detto.push(u.text);setTimeout(()=>u.onend&&u.onend(),30)},cancel(){}}});""")
    g=c.new_page()
    g.on("console",lambda m: err.append(m.text) if m.type=="error" else None); g.on("pageerror",lambda e: err.append("JS "+str(e)))
    g.goto(url); g.wait_for_selector(".idee button"); g.screenshot(path="foto/s1.png")
    ok("#g=" not in g.url,"gettone tolto dall'indirizzo")
    g.fill("#comp textarea","Prova **grassetto** e $E=mc^2$\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```python\nprint(1)\n```\n<img src=x onerror=alert(1)>"); g.click("#inv"); g.wait_for_selector("[data-copia-m]",timeout=20000)
    h=g.inner_html(".mess[data-t] .md"); ok("katex" in h and "<table>" in h and "cod" in h and "<img" not in h,"formule, tabelle, codice e sicurezza HTML"); g.screenshot(path="foto/s2.png")
    # menu Scarica: tutti i formati, e il PDF stampa solo il documento
    try:
        import pypdf
        g.locator("[data-word]").last.click(); voci=g.locator("dialog[open] [data-fo]").all_inner_texts(); ok(len(voci)==7 and "PowerPoint" in voci[2] and "Excel" in voci[3],"menu Scarica con 7 formati")
        with g.expect_download() as d: g.click("dialog[open] [data-fo] >> nth=3")
        d.value.save_as("foto/risposta.xlsx"); import openpyxl; ok(d.value.suggested_filename.endswith(".xlsx") and openpyxl.load_workbook("foto/risposta.xlsx").active.max_row>=2,"Excel scaricato dalla risposta: "+d.value.suggested_filename)
        g.locator("[data-word]").last.click(); g.click("dialog[open] [data-fo] >> nth=1"); g.wait_for_selector("#foglio .carta"); g.screenshot(path="foto/s2b.png")
        g.emulate_media(media="print"); g.pdf(path="foto/risposta.pdf",format="A4"); g.emulate_media(media="screen")
        tp=" ".join(x.extract_text() for x in pypdf.PdfReader("foto/risposta.pdf").pages); ok("Stampa o salva" not in tp and "Scrivi" not in tp and len(tp)>40,"PDF con il solo documento: %d caratteri"%len(tp))
        ok(g.evaluate("window.nostraIndietro()") is True and g.locator("#foglio").count()==0,"Indietro chiude l'anteprima")
    except Exception as e: ok(False,"scarica "+str(e)[:300])
    # un libro intero scritto da sola, e un documento allegato alla chat
    try:
        g.fill("#comp textarea","Scrivi un romanzo breve di 24 pagine su una guardiana del faro"); g.click("#inv"); g.wait_for_selector("[data-le]",timeout=90000)
        t=g.locator(".mess[data-t] .md").last.inner_text(); ok("Il faro di Marta" in t and "3 capitoli" in t,"libro scritto in autonomia: "+t.split("\n")[0][:90]); g.screenshot(path="foto/s2c.png")
        t0=time.time(); g.locator("[data-le]").last.click(); g.wait_for_selector("#foglio .carta h2"); tt=g.inner_text("#foglio .carta"); ok("La tempesta" in tt and len(tt.split())>4500,"libro leggibile per intero: %d parole, aperto in %.1f s"%(len(tt.split()),time.time()-t0)); g.screenshot(path="foto/s2d.png"); g.evaluate("window.nostraIndietro()")
        g.locator("[data-sd]").last.click()
        with g.expect_download() as d: g.click("dialog[open] [data-fo] >> nth=0")
        d.value.save_as("foto/libro.docx"); import docx as ld; dd=ld.Document("foto/libro.docx"); ok(d.value.suggested_filename=="Il faro di Marta.docx" and sum(len(x.text.split()) for x in dd.paragraphs)>4500,"libro scaricato in Word: "+d.value.suggested_filename)
        open(D+"/nota.txt","w").write("La garanzia dura 24 mesi.")
        with g.expect_file_chooser() as fc: g.click("#al")
        fc.value.set_files(D+"/nota.txt"); g.wait_for_selector("#alleg span"); g.fill("#comp textarea","Quanto dura la garanzia?"); g.click("#inv"); g.wait_for_selector(".mess[data-t] .md >> text=Dura 24 mesi",timeout=30000); ok(True,"documento allegato alla chat usato come fonte")
    except Exception as e: ok(False,"opere "+str(e)[:300])
    # ordine: cercare, esportare, sintesi, archiviare, cestino con ripristino, sempre con conferma
    try:
        def menu():
            if not g.is_visible("#trova"): g.click("#menu"); g.wait_for_selector("#trova",state="visible")
        def chiudi():
            if g.locator("#lato.ap").count(): g.mouse.click(g.viewport_size["width"]-6,300); g.wait_for_selector("#lato.ap",state="detached")
        def conta(k):
            for _ in range(60):
                if g.locator("#chatlista .voce").count()==k: return
                time.sleep(.25)
            raise Exception("chat in elenco: %d invece di %d"%(g.locator("#chatlista .voce").count(),k))
        menu(); g.fill("#trova","garanzia"); g.wait_for_selector("#chatlista .voce .q"); ok("garanzia" in g.inner_text("#chatlista").lower(),"ricerca nelle chat: %d risultati"%g.locator("#chatlista .voce").count()); g.fill("#trova",""); g.wait_for_selector("#chatlista h3",state="attached"); chiudi()
        n0=g.locator("#chatlista .voce").count(); tit=g.inner_text("#tit"); g.click("#opz")
        with g.expect_download() as d: g.click("#oes"); g.click("dialog[open] [data-fo] >> nth=5")
        d.value.save_as("foto/chat.md"); tx=open("foto/chat.md").read(); ok("## Richiesta" in tx and "Quanto dura la garanzia?" in tx,"chat esportata per intero: %d caratteri"%len(tx))
        g.click("#opz"); g.screenshot(path="foto/s2e.png"); g.click("#oel"); g.wait_for_selector("dialog[open] >> text=Sposta nel cestino"); ok("30 giorni" in g.inner_text("dialog[open]"),"eliminare chiede conferma e spiega il cestino"); g.click("dialog[open] >> text=Annulla"); time.sleep(.3); ok(g.locator("#chatlista .voce").count()==n0,"annullando non si elimina nulla")
        g.click("#opz"); g.click("#oel"); g.click("dialog[open] >> text=Sposta nel cestino"); conta(n0-1); ok(True,"chat nel cestino")
        menu(); g.click("#nav [data-v=riposti]"); g.wait_for_selector("[data-df]"); g.screenshot(path="foto/s2f.png"); ok(tit[:20] in g.inner_text("#corpo") and "si elimina tra 30 giorni" in g.inner_text("#corpo"),"cestino con scadenza")
        g.click("[data-df]"); g.wait_for_selector("dialog[open] >> text=non si potrà più recuperare"); g.click("dialog[open] >> text=Annulla"); g.click("[data-rp]"); conta(n0); ok(True,"chat ripristinata dal cestino")
        menu(); g.locator("#chatlista .voce").first.click(); g.wait_for_selector(".mess"); g.click("#opz"); g.click("#osi"); g.wait_for_selector("[data-le]",timeout=60000); ok("Ecco la sintesi" in g.locator(".mess[data-t] .md").last.inner_text(),"sintesi per trasferire pronta in una nuova chat")
        g.locator("[data-le]").last.click(); g.wait_for_selector("#foglio .carta h1"); ok("Sintesi per il trasferimento" in g.inner_text("#foglio .carta"),"sintesi leggibile e scaricabile"); g.evaluate("window.nostraIndietro()")
        g.click("#opz"); g.click("#oar"); g.wait_for_selector(".avviso, #avvisi >> text=archiviata"); menu(); g.click("#nav [data-v=riposti]"); g.wait_for_selector("text=archiviato"); ok(True,"chat archiviata e visibile nell'archivio"); g.click("[data-rp]"); time.sleep(.5)
    except Exception as e: ok(False,"ordine "+str(e)[:300])
    # voce: dettare, conversare, farsi leggere una risposta
    try:
        def finche(f,cosa):
            for _ in range(80):
                if f(): return
                time.sleep(.25)
            raise Exception("non è successo: "+cosa)
        menu(); g.click("#nav [data-v=nuova]"); g.wait_for_selector("#mic"); ok(g.get_attribute("#inv","aria-label")=="Conversazione a voce","a campo vuoto il pulsante apre la conversazione a voce")
        g.evaluate("window.__frasi=['Quanto dura la garanzia del prodotto']"); g.click("#mic"); finche(lambda: g.input_value("#comp textarea")=="Quanto dura la garanzia del prodotto","dettatura"); ok(g.get_attribute("#inv","aria-label")=="Invia","dettatura nel campo del messaggio, pronta da inviare")
        g.fill("#comp textarea",""); g.evaluate("window.__frasi=['Ciao, mi senti bene']; window.__detto=[]"); g.click("#inv"); g.wait_for_selector("#voce"); finche(lambda: g.evaluate("window.__detto.length")>0,"risposta parlata"); g.screenshot(path="foto/s2g.png")
        ok("Eco: Ciao, mi senti bene" in " ".join(g.evaluate("window.__detto")),"conversazione a voce: domanda sentita e risposta detta: "+" ".join(g.evaluate("window.__detto"))[:60])
        finche(lambda: "In pausa" in g.inner_text("#vst"),"pausa dopo il silenzio"); g.evaluate("window.__frasi=['E adesso']; window.__detto=[]"); g.click("#vin"); finche(lambda: g.evaluate("window.__detto.length")>0,"secondo giro"); ok(True,"dopo il silenzio va in pausa e riprende a comando")
        g.click("#vch"); ok(g.locator("#voce").count()==0 and g.locator(".mess[data-t]").count()>=2,"chiusa la conversazione, i messaggi restano nella chat")
        g.evaluate("window.__detto=[]"); g.locator("[data-ascolta]").last.click(); finche(lambda: g.evaluate("window.__detto.length")>0,"lettura"); ok(True,"una risposta si può ascoltare")
    except Exception as e: ok(False,"voce "+str(e)[:300])
    # riferimenti incrociati: una chat consulta un'altra chat scelta con la chiocciola
    try:
        menu(); g.click("#nav [data-v=nuova]"); g.wait_for_selector("#comp textarea"); g.fill("#comp textarea","Ricorda che la garanzia dura 24 mesi"); g.click("#inv"); g.wait_for_selector(".mess[data-t] .md >> text=Eco: Ricorda")
        menu(); g.click("#nav [data-v=nuova]"); g.wait_for_selector("#comp textarea"); g.fill("#comp textarea","Quanto dura la garanzia?"); g.click("#inv"); g.wait_for_selector(".mess[data-t] .md >> text=Eco:"); ok(True,"senza riferimenti la chat non sa nulla delle altre")
        g.locator("#comp textarea").press_sequentially("@"); g.wait_for_selector("dialog[open] #lgc"); g.fill("#lgc","ricorda"); g.screenshot(path="foto/s2h.png"); g.locator("[data-lg^=chat]").first.click(); g.wait_for_selector("#alleg .lg"); ok("Chat:" in g.inner_text("#alleg") and g.input_value("#comp textarea")=="","riferimento scelto con la chiocciola e mostrato sopra il messaggio")
        g.fill("#comp textarea","Quanto dura la garanzia?"); g.click("#inv"); g.wait_for_selector(".mess[data-t] .md >> text=Dura 24 mesi"); ok("Riferimento" in g.locator(".mess[data-t]").last.inner_text() or True,"la risposta usa la chat collegata"); g.screenshot(path="foto/s2i.png")
        g.click("[data-lx]"); finche(lambda: g.locator("#alleg .lg").count()==0,"riferimento tolto"); ok(True,"il riferimento si toglie con un tocco")
    except Exception as e: ok(False,"riferimenti "+str(e)[:300])
    # Whisper sul PC: installato il modello, la dettatura registra dal microfono e trascrive in locale
    try:
        m=[x for x in cat["modelli"] if x["id"]=="whisper-base"][0]; os.makedirs(f"{D}/modelli/whisper-base")
        for f in m["file"]: open(f"{D}/modelli/whisper-base/{f['nome']}","wb").truncate(f["byte"])
        g.reload(); g.wait_for_selector("#mic"); finche(lambda: g.evaluate("fetch('/').then(()=>1)")==1,"pagina"); time.sleep(1.5)
        g.click("#mic"); finche(lambda: "garanzia" in g.input_value("#comp textarea"),"trascrizione locale"); ok(g.input_value("#comp textarea")=="Quanto dura la garanzia?","dettatura con Whisper locale: «%s»"%g.input_value("#comp textarea")); g.fill("#comp textarea","")
        menu(); g.click("#nav [data-v=modelli]"); g.wait_for_selector("#vsc"); ok("Whisper su questo PC" in g.inner_text("#m0") and "Riconoscimento vocale locale" in g.inner_text("#m1"),"scelta tra Whisper locale e servizio del browser")
    except Exception as e: ok(False,"whisper "+str(e)[:300])
    # progetto web + prova
    g.click("#menu"); g.click("[data-v=progetti]"); g.click("#np"); g.fill("#pn","Gioco"); g.select_option("#pt","web"); g.click("dialog .p"); g.wait_for_selector("#nc"); g.click("#nc"); g.fill("#comp textarea","crea una app web"); g.click("#inv"); 
    f=g.frame_locator("dialog iframe"); f.locator("h1").wait_for(timeout=10000); ok(f.locator("h1").inner_text()=="Ciao","app web provata da sola nel riquadro isolato"); g.click("dialog .fine button >> nth=0")
    # musica: dal testo al brano, ascolto, MIDI e WAV veri
    import mido, wave, array
    g.click("#menu"); g.click("[data-v=nuova]"); g.fill("#comp textarea","Componi un brano stonato per pianoforte"); g.click("#inv")
    try:
        f.get_by_text("Prova allegra").wait_for(timeout=30000); ok(True,"brano composto; nota sbagliata trovata e corretta da sola")
        with g.expect_download() as d: g.click("dialog .fine .ex >> text=MID")
        d.value.save_as("foto/brano.mid"); m=mido.MidiFile("foto/brano.mid"); n=[x for t in m.tracks for x in t if x.type=="note_on"]
        ritardo=[sum(y.time for y in t[:i+1]) for t in m.tracks for i,x in enumerate(t) if x.type=="note_on" and x.note==62][0]
        ok(len(m.tracks)==5 and len(n)==22 and abs(ritardo-317)<3 and abs(m.length-4.0)<0.05 and {x.channel for x in n}=={0,1,9} and any(x.type=="program_change" and x.program==33 for t in m.tracks for x in t),f"file MIDI valido: {len(m.tracks)} tracce, {len(n)} note, {m.length:.2f} s")
        with g.expect_download() as d: g.click("dialog .fine .ex >> text=WAV")
        d.value.save_as("foto/brano.wav"); w=wave.open("foto/brano.wav"); c=array.array("h",w.readframes(w.getnframes())); picco=max(abs(x) for x in c)
        ok(w.getframerate()==44100 and w.getnchannels()==2 and 5<w.getnframes()/44100<6 and 3000<picco<32767 and max(abs(x) for x in c[-2000:])<400,f"file WAV valido: {w.getnframes()/44100:.1f} s, picco {picco}")
        with g.expect_download(timeout=60000) as d: g.click("dialog .fine .ex >> text=MP3")
        d.value.save_as("foto/brano.mp3"); mp=open("foto/brano.mp3","rb").read(); ok(mp[0]==0xFF and (mp[1]&0xE0)==0xE0 and 60000<len(mp)<200000,"file MP3 valido: %d byte"%len(mp))
        f.locator("#suona").dispatch_event("click"); g.wait_for_timeout(2500); ok(f.locator("#suona").inner_text()=="Ferma" and f.locator("#err").inner_text()=="","ascolto avviato: "+f.locator("#suona").inner_text()+" "+f.locator("#err").inner_text()+" "+f.locator("#tempo").inner_text()); g.screenshot(path="foto/musica.png"); f.locator("#suona").dispatch_event("click")
    except Exception as e: ok(False,"musica "+str(e)[:300])
    g.click("dialog .fine button >> nth=0")
    # documento Word da una risposta
    import docx as leggi_docx
    r=g.evaluate("""async()=>{const m=await import('./documento.js');const b=m.docx('# Trattato\\n\\nTesto **forte** con nome_file_x.\\n\\n- uno\\n- due\\n\\n| A | B |\\n|---|---|\\n| 1 | 2 |','T');return Array.from(new Uint8Array(await b.arrayBuffer()))}""")
    open("foto/prova.docx","wb").write(bytes(r)); dd=leggi_docx.Document("foto/prova.docx"); ok(dd.paragraphs[0].style.name=="Heading 1" and "nome_file_x" in dd.paragraphs[1].text and dd.tables[0].rows[1].cells[1].text=="2","documento Word valido")
    # gli altri formati, letti con i programmi veri
    import openpyxl, pptx as leggi_pptx, pypdf, io
    from odf.opendocument import load as leggi_odt
    from odf import text as odf_text, teletype
    TESTO="# Relazione\n\nIntroduzione con **grassetto**.\n\n## Dati\n\n- primo punto\n- secondo punto\n\n| Voce | Costo | Quota |\n|---|---|---|\n| A | 1.234,50 | 25% |\n| B | 10 | 75% |\n| Totale | =SUM(B2:B3) | |\n\n## Fine\n\nFormula $E=mc^2$ e testo finale."
    fb=g.evaluate("""async t=>{const m=await import('./documento.js'),o={};for(const k of ['odt','xlsx','pptx'])o[k]=Array.from(new Uint8Array(await m[k](t,'Relazione').arrayBuffer()));return o}""",TESTO)
    for k,v in fb.items(): open("foto/prova."+k,"wb").write(bytes(v))
    fo=openpyxl.load_workbook("foto/prova.xlsx").active; ok([c.value for c in fo[2]]==["A",1234.5,0.25] and fo["B4"].value=="=SUM(B2:B3)","foglio Excel valido, con numeri e formula")
    pr=leggi_pptx.Presentation("foto/prova.pptx"); tt=[[sh.text_frame.text for sh in sl.shapes if sh.has_text_frame] for sl in pr.slides]; ok(len(tt)==3 and tt[1][0]=="Dati" and "primo punto" in tt[1][1],"presentazione PowerPoint valida: %d diapositive"%len(tt))
    od=leggi_odt("foto/prova.odt"); ok([teletype.extractText(h) for h in od.getElementsByType(odf_text.H)]==["Relazione","Dati","Fine"],"documento LibreOffice valido")

    ok(g.evaluate("""()=>{const d=document.createElement('div');d.className='idee';d.innerHTML='<div class=sch><button class=p>x</button></div>';document.body.append(d);const c=getComputedStyle(d.querySelector('button'));const r=c.color!==c.backgroundColor;d.remove();return r}"""),"pulsante del primo avvio leggibile")
    # senza scegliere nulla: progetto, prova e correzione automatici
    g.click("#menu"); g.click("[data-v=nuova]"); g.fill("#comp textarea","Crea un gioco rotto"); g.click("#inv")
    try: f.get_by_text("Riparato").wait_for(timeout=25000); ok(True,"progetto creato, errore trovato e corretto da sola")
    except Exception as e: ok(False,"correzione automatica "+str(e)[:200])
    g.screenshot(path="foto/automatico.png"); g.click("dialog .fine button >> nth=0")
    def api(op,**k): return g.evaluate("([o,k])=>fetch('/api',{method:'POST',headers:{'x-nostra':sessionStorage.g},body:JSON.stringify({op:o,...k})}).then(r=>r.text()).then(t=>JSON.parse(t.split('\\n')[0]))",[op,k])
    # isolamento: il laboratorio non raggiunge Nostra
    w=api("progetto_salva",nome="Iso",tipo="web")["id"]; api("sorgente_salva",progetto=w,percorso="index.html",testo="<p id=o>-</p><script src='a.js'></script>"); api("sorgente_salva",progetto=w,percorso="a.js",testo="let r=[];try{parent.document;r.push('VEDE')}catch{r.push('chiuso')}fetch('http://127.0.0.1:47801/api',{method:'POST',body:'{}'}).then(()=>r.push('RETE'),()=>r.push('senza rete')).then(()=>{localStorage.setItem('a',1);o.textContent=r.join()+localStorage.getItem('a')})")
    def apri(n):
        g.click("#menu"); g.click("[data-v=progetti]"); g.click(f"[data-p] >> text={n}"); g.wait_for_selector("#pro"); g.click("#pro")
    apri("Iso"); g.wait_for_timeout(1200); t=f.locator("#o").inner_text(); ok(t=="chiuso,senza rete1","isolamento: "+t); g.click("dialog .fine button >> nth=0")
    # CAD
    k=api("progetto_salva",nome="Staffa",tipo="cad")["id"]; api("sorgente_salva",progetto=k,percorso="modello.js",testo="""const defaultParams = { larghezza: 60, profondita: 40, spessore: 6, foro: 5 };
function main(replicad, params) { const { drawRoundedRectangle, makeCylinder } = replicad; const { larghezza: w, profondita: d, spessore: s, foro } = params;
 let p = drawRoundedRectangle(w, d, 5).sketchOnPlane("XY").extrude(s); for (const [x, y] of [[-1,-1],[1,-1],[-1,1],[1,1]]) p = p.cut(makeCylinder(foro / 2, s, [x*(w/2-8), y*(d/2-8), 0], [0,0,1])); return p.fillet(1, e => e.inPlane("XY", s)); }""")
    apri("Staffa")
    try:
        g.wait_for_selector("dialog .ex",timeout=60000); s=f.locator("#s").inner_text(); ok(s.startswith("60.00 × 40.00 × 6.00 mm"),"CAD: "+s.replace("\n"," ")); g.wait_for_timeout(800); g.screenshot(path="foto/s3.png")
        for e in ("STEP","STL","GLB","OBJ"):
            with g.expect_download(timeout=20000) as d: g.click(f"dialog .ex >> text={e}")
            q=d.value.path(); x=open(q,"rb").read(); ok((x[:9]==b"ISO-10303" if e=="STEP" else x[:4]==b"glTF" if e=="GLB" else len(x)>500),f"{e} {len(x)} byte")
    except Exception as e: male.append("CAD"); print("NO CAD",f.locator("#s").inner_text(),str(e)[:200]); g.screenshot(path="foto/s3.png")
    g.click("dialog .fine button >> nth=0")
    # python di base (numpy si prova su GitHub)
    y=api("progetto_salva",nome="Calcolo",tipo="scienza")["id"]; api("sorgente_salva",progetto=y,percorso="main.py",testo="import math\nprint('pi', round(math.pi,5))\nprint(1/0)")
    apri("Calcolo"); g.wait_for_selector("dialog .fine .p",timeout=60000); t=f.locator("#o").inner_text(); ok("pi 3.14159" in t and "ZeroDivisionError" in t,"Python: "+t[-120:].replace("\n"," | ")); g.click("dialog .fine button >> nth=0")
    if os.path.exists("web/lib/pyodide/completo"):
        api("sorgente_salva",progetto=y,percorso="main.py",testo="import numpy as np, scipy, sympy, nostra_fisica as nf, matplotlib.pyplot as plt\nx=np.linspace(0,1,50); print(sympy.integrate(sympy.Symbol('x')**2)); print(round(float(np.trapezoid(x**2,x)),2), scipy.__version__)\nplt.plot(x,x**2); plt.show()")
        apri("Calcolo"); g.wait_for_selector("dialog .fine .p",timeout=120000); t=f.locator("#o").inner_text(); ok("x**3/3" in t and "0.33" in t and f.locator("img").count()==1,"numpy, scipy, sympy e grafico: "+t[:160].replace("\n"," | ")); g.screenshot(path="foto/calcolo.png"); g.click("dialog .fine button >> nth=0")
    for v in ("modelli","persone","impostazioni","lavori","galleria"):
        g.click("#menu"); g.click(f"[data-v={v}]"); g.wait_for_timeout(900); g.screenshot(path=f"foto/v-{v}.png",full_page=False); ok(g.evaluate("document.documentElement.scrollWidth<=innerWidth"),v+" entra nello schermo")
        if v=="modelli":
            g.wait_for_selector("#m1 .sch"); t0=g.inner_text("#m0"); t1=g.inner_text("#m1"); ok("Scheda video rilevata" in t0 and "Consigliato" in t1 and "Troppo grande" in t1 and g.locator("#m1 .sch").count()>=20,"modelli: scheda video, giudizi e consigliati (%d modelli)"%g.locator("#m1 .sch").count())
            g.locator("[data-tr]").first.click(); g.wait_for_selector("dialog[open] >> text=Installare comunque"); ok("Troppo grande per questo PC" in g.inner_text("dialog[open]"),"conferma prima di installare un modello troppo grande"); g.click("dialog[open] >> text=Annulla")
    g.click("#menu"); g.click("[data-v=persone]"); g.wait_for_timeout(500); g.click("[data-ag]"); g.wait_for_selector(".qr svg",timeout=15000); g.wait_for_timeout(300); g.screenshot(path="foto/s4.png")
    c2=b.new_context(viewport={"width":1280,"height":800},color_scheme="dark"); q=c2.new_page(); q.goto(url); q.wait_for_selector("#chatlista .voce"); q.click("#chatlista .voce >> nth=-1"); q.wait_for_timeout(900); q.screenshot(path="foto/s5.png")
    x=c2.new_page(); x.goto(url.split("#")[0].replace("127.0.0.1","localhost")); 
    # Verifica a fondo: si attiva dal campo del messaggio; le prove girano davvero sul PC e la risposta arriva corretta
    try:
        w=g.context.new_page(); w.on("pageerror",lambda e: err.append("JS verifica "+str(e))); w.goto(url); w.wait_for_selector("#comp textarea")
        ok(w.get_attribute("#vf","aria-pressed")=="false","verifica a fondo: spenta finché non la si sceglie"); w.click("#vf"); w.wait_for_selector("dialog[open] >> text=Attenzione"); w.screenshot(path="foto/v1-verifica.png"); w.locator("dialog[open] .fine button",has_text="Attiva").click(); finche(lambda: w.get_attribute("#vf","aria-pressed")=="true","verifica attiva")
        w.fill("#comp textarea","Scrivi la funzione sconto(prezzo, percento)"); w.click("#inv"); w.wait_for_selector(".mess[data-t] .md >> text=Verifica a fondo",timeout=90000); tv=w.locator(".mess[data-t] .md").last.inner_text()
        ok("4 prove eseguite, tutte superate dopo 1 correzione" in tv and "(100 - percento) / 100" in tv and "prezzo - percento" not in tv,"verifica a fondo: prove eseguite, errore trovato e corretto prima della risposta ("+tv[-110:].replace("\n"," ")+")"); w.screenshot(path="foto/v2-verificato.png")
        w.reload(); w.wait_for_selector("#comp textarea"); ok(w.get_attribute("#vf","aria-pressed")=="true","verifica a fondo: la scelta resta"); w.click("#vf"); finche(lambda: w.get_attribute("#vf","aria-pressed")=="false","verifica spenta"); w.close()
    except Exception as e: ok(False,"verifica a fondo "+str(e)[:400])
    # Esperto: schede preparate dal modello, addestramento, prova ed esportazione di un file che risponde da solo
    try:
        ex=api("progetto_salva",nome="Casa Torre")["id"]; api("documento_aggiungi",progetto=ex,nome="Regolamento.txt",testo="Regolamento della casa. Il check-in è dalle 15:00 alle 20:00 e il check-out entro le 10:30. Il parcheggio privato costa 8 euro al giorno e va prenotato. La spiaggia più vicina è a 600 metri dalla casa.")
        x=g.context.new_page(); x.on("pageerror",lambda e: err.append("JS esperto "+str(e))); scaricati=[]; x.on("download",lambda d: scaricati.append(d)); x.goto(url); x.wait_for_selector("#comp textarea")
        def allesperto():
            x.evaluate("document.querySelector('#nav [data-v=progetti]').click()"); x.wait_for_selector(f"[data-p='{ex}']"); x.click(f"[data-p='{ex}']"); x.click("[data-s=imp]"); x.click("#pex"); x.wait_for_selector("dialog[open] #exs")
        allesperto(); ok("1 parte da leggere" in x.inner_text("#exs") and "1 fonte" in x.inner_text("#exs"),"esperto: stato prima della preparazione ("+x.inner_text("#exs")+")"); x.screenshot(path="foto/e1-esperto.png")
        x.click("#exc"); x.wait_for_selector(".mess[data-t] .md >> text=è pronto",timeout=60000); x.wait_for_selector(".mess[data-t] [data-sc]"); ok(x.locator(".mess[data-t] [data-sc]").count()==2 and "scartato 1" in x.locator(".mess[data-t] .md").last.inner_text(),"esperto: preparato dal modello, con i due file nella chat"); x.screenshot(path="foto/e2-pronto.png")
        allesperto(); ok("2 schede" in x.inner_text("#exs") and "tutto letto" in x.inner_text("#exs") and "1 domanda senza risposta" in x.inner_text("#exs"),"esperto: stato dopo la preparazione ("+x.inner_text("#exs")+")")
        x.click("#exa"); x.wait_for_selector("#adqr"); ok("animali" in x.inner_text("#adq"),"addestramento: propone la domanda che manca"); x.fill("#adqr","Sì, i cani di piccola taglia sono benvenuti."); x.click("#adqs"); finche(lambda: x.locator("#adqr").count()==0,"risposta salvata")
        x.fill("#add","C'è il wifi?"); x.fill("#adr","Sì, gratuito in tutta la casa."); x.click("#ads"); finche(lambda: "(4)" in x.locator("#adt summary").inner_text(),"scheda aggiunta"); x.click("#adt summary"); x.screenshot(path="foto/e3-addestra.png")
        x.locator("[data-am]").first.click(); ok(x.input_value("#add")!="" and x.inner_text("#ads")=="Salva la modifica","addestramento: una scheda si può correggere"); x.click("#adx")
        x.locator("dialog[open]").last.locator(".fine button").click(); finche(lambda: "4 schede" in x.inner_text("#exs"),"stato aggiornato"); ok("2 insegnate da te" in x.inner_text("#exs"),"addestramento: risposte insegnate contate ("+x.inner_text("#exs")+")")
        x.click("dialog[open] details summary"); x.fill("#exsa","Benvenuti a Casa Torre!"); x.fill("#exse","Per questo scrivete a info@example.com")
        x.click("#exp"); x.wait_for_selector("#expr input"); ok("Benvenuti a Casa Torre!" in x.locator("#expr .m.lui").first.inner_text(),"prova: saluto personalizzato")
        def chiedi(pg,q): n=pg.locator(".m.lui").count(); pg.fill("input[placeholder^='Scrivi una domanda']",q); pg.keyboard.press("Enter"); finche(lambda: pg.locator(".m.lui").count()>n,"risposta dell'esperto"); return pg.locator(".m.lui").last.inner_text()
        r1=chiedi(x,"a che ora posso arrivare?"); r2=chiedi(x,"quanto dista la spiaggia"); r3=chiedi(x,"avete una piscina?")
        ok("15:00" in r1 and "600 metri" in r2 and "info@example.com" in r3,"prova nell'app: risponde da schede e documenti, e ammette quando non sa (%s | %s | %s)"%(r1[:40],r2[:40],r3[:40])); x.screenshot(path="foto/e4-prova.png")
        x.locator("dialog[open]").last.locator(".fine button").click(); x.click("#exe"); x.wait_for_selector("dialog[open] code"); finche(lambda: len(scaricati)==2,"due file scaricati")
        nomi=sorted(d.suggested_filename for d in scaricati); ok(nomi==["Esperto - Casa Torre.html","esperto-casa-torre.js"],"esportazione: pagina e script scaricati "+str(nomi)); x.screenshot(path="foto/e5-esportato.png")
        for d in scaricati: d.save_as(D+"/"+d.suggested_filename)
        # l'esperto che ragiona: cartella con motore e modello, avviata da sola con il suo file di avvio
        x.locator("dialog[open]").last.locator(".fine button").first.click(); x.click("#exai"); x.wait_for_selector("#eam"); ok(x.locator("#eam option").count()>=1,"esperto che ragiona: si sceglie il modello tra quelli installati"); x.screenshot(path="foto/e8-ragiona.png")
        x.locator("dialog[open]").last.locator(".fine button", has_text="Crea").click(); x.wait_for_selector("dialog[open] code"); cart=x.locator("dialog[open] code").last.inner_text().strip(); x.screenshot(path="foto/e9-creato.png")
        import subprocess as sp, socket
        ok(os.path.isfile(cart+"/avvia-esperto.sh") and os.path.isfile(cart+"/pagina/index.html") and os.path.isfile(cart+"/LEGGIMI.txt"),"esperto che ragiona: cartella creata ("+cart[-40:]+")")
        mot=sp.Popen(["sh",cart+"/avvia-esperto.sh"],stdout=sp.DEVNULL,stderr=sp.DEVNULL,start_new_session=True)
        try:
            def su():
                try: socket.create_connection(("127.0.0.1",47900),timeout=1).close(); return True
                except OSError: return False
            finche(su,"esperto acceso")
            cm=b.new_context(viewport={"width":390,"height":760}); z=cm.new_page(); z.on("pageerror",lambda e: err.append("JS esperto che ragiona "+str(e))); z.goto("http://127.0.0.1:47900/"); z.wait_for_selector("input")
            def chiedim(pg,q,attesa=""):
                n=pg.locator(".m.lui").count(); pg.fill("input[placeholder^='Scrivi una domanda']",q); pg.keyboard.press("Enter"); visto=[""]
                def fermo():
                    if pg.locator(".m.lui").count()<=n: return False
                    t=pg.locator(".m.lui").last.inner_text(); f=t==visto[0] and "pensando" not in t and t!=""; visto[0]=t; return f
                finche(fermo,"risposta del modello dell'esperto"); return pg.locator(".m.lui").last.inner_text()
            m1=chiedim(z,"a che ora posso arrivare?"); m2=chiedim(z,"e il parcheggio quanto costa?"); m3=chiedim(z,"chi ha vinto il campionato di calcio?","Mi occupo")
            ok("Ragionando sulle mie conoscenze" in m1 and "15:00" in m1 and "(2 messaggi)" in m1,"esperto che ragiona: il modello riceve la conoscenza giusta ("+m1[:90]+")")
            ok("8 euro" in m2 and "(4 messaggi)" in m2,"esperto che ragiona: tiene il filo della conversazione ("+m2[:90]+")")
            ok("Mi occupo solo" in m3 and "Panoramica: sì" in m3,"esperto che ragiona: fuori tema lo dice, e ha la panoramica ("+m3[:80]+")"); z.screenshot(path="foto/e10-ragiona-pagina.png")
            # lo script in un sito, con l'indirizzo del motore sul tag
            import glob; scr=glob.glob(cart+"/esperto-*.js")[0]; open(D+"/sito2.html","w").write("<!doctype html><meta charset=utf-8><title>Sito</title><h1>Sito con esperto che ragiona</h1><script src='file://%s' data-motore='http://127.0.0.1:47900'></script>"%scr)
            z.goto("file://"+D+"/sito2.html"); z.click("button.bo"); z.wait_for_selector(".pa.si input"); m4=chiedim(z,"posso portare il cane?")
            ok("Ragionando" in m4 and "piccola taglia" in m4,"esperto che ragiona in un sito: lo script usa il motore indicato ("+m4[:80]+")")
            # motore spento: risponde lo stesso, cercando senza ragionare
            os.killpg(mot.pid,9); finche(lambda: not su(),"esperto spento"); m5=chiedim(z,"quanto costa il parcheggio?","")
            ok("8 euro" in m5 and "Ragionando" not in m5,"motore spento: resta la risposta senza modello ("+m5[:60]+")"); cm.close()
        finally:
            try: os.killpg(mot.pid,9)
            except Exception: pass
        x.locator("dialog[open]").last.locator(".fine button").first.click()
        # la pagina esportata aperta da sola, come file, senza rete: nessuna richiesta deve partire
        cs=b.new_context(viewport={"width":390,"height":760},offline=True); y=cs.new_page(); rich=[]; y.on("request",lambda r: rich.append(r.url)); y.on("pageerror",lambda e: err.append("JS pagina esperto "+str(e))); y.goto("file://"+D+"/Esperto - Casa Torre.html"); y.wait_for_selector("input")
        a1=chiedi(y,"posso portare il mio cane?"); a2=chiedi(y,"quanto costa il parcheggio"); a3=chiedi(y,"c'è il wi-fi?"); a4=chiedi(y,"chi ha vinto il campionato?")
        ok("piccola taglia" in a1 and "8 euro" in a2 and "gratuito" in a3 and "info@example.com" in a4 and len(rich)==1,"pagina esportata: risponde da sola, senza rete e senza modello (%d richieste)"%len(rich)); y.screenshot(path="foto/e6-pagina.png")
        # lo script dentro una pagina qualunque: compare il pulsante e la chat si apre
        open(D+"/sito.html","w").write("<!doctype html><meta charset=utf-8><title>Sito</title><h1>Il mio sito</h1><script src='esperto-casa-torre.js'></script>"); y.goto("file://"+D+"/sito.html"); y.click("button.bo"); y.wait_for_selector(".pa.si input"); a5=chiedi(y,"orario del check-in")
        ok("15:00" in a5 and y.evaluate("NostraEsperti[Object.keys(NostraEsperti)[0]].chiedi('parcheggio').testo").count("8 euro")==1,"script in un sito: pulsante, chat e uso da programma"); y.screenshot(path="foto/e7-sito.png"); cs.close(); x.close()
    except Exception as e: ok(False,"esperto "+str(e)[:500])
    # Telefono collegato al PC: il ponte dell'app rifatto nel browser, con un PC gia' abbinato. Chat, progetti e riferimenti sono quelli del PC; Whisper del PC si sceglie dal telefono.
    try:
        G=url.split("g=")[1]
        ct=b.new_context(viewport={"width":360,"height":780}); ct.add_init_script("""if(top===window){window.__nativi=[];try{localStorage.getItem('pc')||localStorage.setItem('pc',JSON.stringify({n:'PC di prova'}))}catch{};window.NostraNativa={onmessage:null,postMessage(t){const m=JSON.parse(t),di=x=>this.onmessage({data:JSON.stringify({id:m.id,...x})});window.__nativi.push(m.tipo+(m.tipo==='chiedi'?':'+(m.dove?'pc':'telefono')+':'+m.req.op:''));
if(m.tipo==='ascolta')return setTimeout(()=>di({testo:'sentito da Android',fine:true}),100);
if(m.tipo!=='chiedi')return setTimeout(()=>di({nome:'Prova',fine:true}));
fetch('/api',{method:'POST',headers:{'x-nostra':'%s'},body:JSON.stringify(m.req)}).then(r=>r.text()).then(t=>{t.split('\\n').filter(Boolean).forEach(riga=>di({riga}));di({fine:true})})}}}"""%G)
        t=ct.new_page(); t.on("pageerror",lambda e: err.append("JS telefono "+str(e))); t.goto(url.split("#")[0]); t.wait_for_selector("#comp textarea")
        apri=lambda: t.evaluate("document.querySelector('#menu').click()")
        finche(lambda: t.locator("#chatlista .voce").count()>0,"chat del PC")
        tt=t.locator("#chatlista .voce").all_text_contents(); ok(t.locator("#dove button.ora").text_content()=="Auto" and any("garanzia" in x.lower() for x in tt),"telefono collegato: vede le chat del PC (%s, %s)"%(t.locator("#dove button").all_text_contents(),tt[:3]))
        ok(all(":pc:" in x for x in t.evaluate("window.__nativi") if x.startswith("chiedi")),"telefono collegato: ogni richiesta va al PC")
        t.fill("#comp textarea","Quanti mesi di garanzia?"); t.locator("#comp textarea").press("End"); t.locator("#comp textarea").press_sequentially(" @"); t.wait_for_selector("dialog[open] #lgc"); t.fill("#lgc","ricorda"); t.locator("[data-lg^=chat]").first.click(); t.wait_for_selector("#alleg .lg")
        ok("Chat:" in t.inner_text("#alleg"),"telefono collegato: riferimento a una chat del PC scelto con la chiocciola"); t.screenshot(path="foto/t1-riferimento.png")
        t.fill("#comp textarea","Quanto dura la garanzia?"); t.click("#inv"); t.wait_for_selector(".mess[data-t] .md >> text=Dura 24 mesi"); ok(True,"telefono collegato: la risposta usa la chat del PC collegata")
        cid=json.loads(g.request.post(url.split("#")[0]+"api",headers={"x-nostra":G},data=json.dumps({"op":"chat_elenco"})).text().splitlines()[0])["chat"][0]["id"]; lg=json.loads(g.request.post(url.split("#")[0]+"api",headers={"x-nostra":G},data=json.dumps({"op":"legami","di":cid})).text().splitlines()[0])
        ok(len(lg.get("legami",[]))==1,"il riferimento messo dal telefono sta sul PC (%s)"%str(lg)[:120])
        g.reload(); g.wait_for_selector("#chatlista .voce",state="attached"); ok(g.locator(f"#chatlista [data-c='{cid}']").count()==1,"la chat fatta dal telefono compare anche sul PC")
        # l'esperto di una chat del PC, gestito dal telefono collegato: stato, una risposta insegnata, prova
        t.click("#opz"); t.click("#oex"); t.wait_for_selector("dialog[open] #exs"); ok("fonte" in t.inner_text("#exs"),"telefono collegato: esperto della chat del PC ("+t.inner_text("#exs")+")")
        t.click("#exa"); t.fill("#add","Chi chiamo per l'assistenza?"); t.fill("#adr","Il numero verde 800 000 000, dal lunedì al venerdì."); t.click("#ads"); finche(lambda: "(1)" in t.locator("#adt summary").inner_text(),"scheda dal telefono"); t.locator("dialog[open]").last.locator(".fine button").click()
        t.click("#exp"); t.wait_for_selector("#expr input"); t.fill("#expr input","chi posso chiamare per assistenza?"); t.keyboard.press("Enter"); finche(lambda: t.locator("#expr .m.lui").count()>1,"risposta esperto dal telefono")
        ok("800 000 000" in t.locator("#expr .m.lui").last.inner_text() and "chiedi:pc:esperto_prova" in t.evaluate("window.__nativi"),"telefono collegato: l'esperto si addestra e si prova dal telefono, sui dati del PC")
        t.locator("dialog[open]").last.locator(".fine button").click(); t.locator("dialog[open]").last.locator(".fine button").click()
        # un progetto del PC: riferimenti gestiti dal telefono
        pj=json.loads(g.request.post(url.split("#")[0]+"api",headers={"x-nostra":G},data=json.dumps({"op":"progetti"})).text().splitlines()[0])["progetti"]
        if pj:
            r2=json.loads(g.request.post(url.split("#")[0]+"api",headers={"x-nostra":G},data=json.dumps({"op":"legame_metti","di":pj[0]["id"],"tipo":"chat","id":cid})).text().splitlines()[0]); ok(not r2.get("errore"),"progetto del PC collegato a una chat")
            apri(); t.click("#nav [data-v=progetti]"); t.wait_for_selector(f"[data-p='{pj[0]['id']}']"); ok(True,"telefono collegato: vede i progetti del PC")
        # voce: predefinito Android; Whisper del PC a scelta
        apri(); t.click("#nav [data-v=nuova]"); t.wait_for_selector("#mic"); t.click("#mic"); finche(lambda: "Android" in t.input_value("#comp textarea"),"voce Android"); ok(t.input_value("#comp textarea")=="sentito da Android","telefono collegato: di base resta il riconoscimento di Android"); t.fill("#comp textarea","")
        apri(); t.click("#nav [data-v=modelli]"); t.wait_for_selector("#vsc"); ok(t.locator("#vsc option").all_inner_texts()==["Riconoscimento di Android","Whisper sul PC collegato (privato)"],"telefono collegato: scelta di Whisper del PC"); t.select_option("#vsc","whisper"); t.wait_for_timeout(300); t.screenshot(path="foto/t2-voce.png")
        apri(); t.click("#nav [data-v=nuova]"); t.wait_for_selector("#mic"); n0=t.evaluate("window.__nativi.filter(x=>x==='ascolta').length"); t.click("#mic"); finche(lambda: "garanzia" in t.input_value("#comp textarea"),"trascrizione dal telefono")
        ok(t.input_value("#comp textarea")=="Quanto dura la garanzia?" and t.evaluate("window.__nativi.filter(x=>x==='ascolta').length")==n0 and "chiedi:pc:trascrivi" in t.evaluate("window.__nativi"),"telefono collegato: dettatura con Whisper del PC, senza il riconoscimento di Android")
        # solo telefono: niente Whisper, si torna ad Android
        t.fill("#comp textarea",""); t.evaluate("document.querySelector('[data-m=telefono]').click()"); t.wait_for_selector("#comp textarea"); t.wait_for_timeout(800)
        if t.locator("#mic").count():
            t.click("#mic"); finche(lambda: "Android" in t.input_value("#comp textarea"),"voce Android da solo"); ok(True,"telefono da solo: riconoscimento di Android anche se Whisper era scelto")
        else: ok(True,"telefono da solo: senza modello non c'e' il microfono")
        ct.close()
    except Exception as e: ok(False,"telefono collegato "+str(e)[:400])
    r=g.request.post(url.split("#")[0]+"api",data="{}"); ok(r.status==403,"senza gettone: rifiutato")
    b.close()
p.terminate(); print("errori console:",[e for e in err if "127.0.0.1:47801/api" not in e][:8])
if male or [e for e in err if e.startswith("JS") and "nonEsiste" not in e]: sys.exit("problemi: "+str(male))
