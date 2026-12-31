#!/usr/bin/env python3
"""Motore finto per le prove: stessa interfaccia di llama-server."""
import sys, json, os, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
a = sys.argv; porta = int(a[a.index("--port") + 1]); chiave = os.environ.get("LLAMA_API_KEY")
# come llama-server: senza chiave risponde a tutti, e con --path serve una cartella di pagine
pagine = a[a.index("--path") + 1] if "--path" in a else None
class H(BaseHTTPRequestHandler):
    def log_message(self, *x): pass
    def intestazioni(self, stato=200, tipo=None):
        self.send_response(stato); self.send_header("Access-Control-Allow-Origin", self.headers.get("Origin") or "*"); self.send_header("Access-Control-Allow-Headers", "content-type, authorization")
        if tipo: self.send_header("Content-Type", tipo)
        self.end_headers()
    def do_OPTIONS(self): self.intestazioni(204)
    def do_GET(self):
        if pagine and self.path.split("?")[0] in ("/", "/index.html"):
            self.intestazioni(200, "text/html; charset=utf-8"); self.wfile.write(open(os.path.join(pagine, "index.html"), "rb").read()); return
        self.intestazioni(); self.wfile.write(b"{}")
    def do_POST(self):
        r = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if chiave and self.headers.get("Authorization") != "Bearer " + chiave:
            self.send_response(401); self.end_headers(); return
        ult = r["messages"][-1]["content"]; sis = r["messages"][0]["content"]
        # come llama-server quando la richiesta non entra nel contesto
        if "CONTESTOSTRETTO" in sis and len(sis) > 2600:
            self.send_response(400); self.end_headers(); self.wfile.write(json.dumps({"error": {"code": 400, "message": "request (%d tokens) exceeds the available context size (2600 tokens), try increasing it" % len(sis)}}).encode()); return
        self.intestazioni()
        if not r.get("stream"):
            self.wfile.write(json.dumps({"choices": [{"message": {"content": "optical metasurface"}}]}).encode()); return
        if "You plan long written works" in sis and "piante" in ult: t = ("TITLE: Guía de plantas\nLANGUAGE: Spanish\nSTYLE: Guía práctica.\nFACTS:\n- Las plantas necesitan luz\nCHAPTERS:\n1. La luz :: Las plantas necesitan la luz del sol para crecer en el hogar.\n2. El agua :: Cómo regar las plantas de la casa y con qué frecuencia.\n3. La tierra :: El sustrato para las plantas y los abonos que se usan." if getattr(H, "piante", 0) == 0 and not setattr(H, "piante", 1) else "TITLE: Guida alle piante\nLANGUAGE: Spanish\nSTYLE: Guida pratica.\nFACTS:\n- Le piante hanno bisogno di luce\nCHAPTERS:\n1. La luce :: Le piante hanno bisogno della luce del sole per crescere in casa.\n2. L'acqua :: Come si annaffiano le piante di casa e con quale frequenza.\n3. La terra :: Il terriccio per le piante e i concimi che si usano.")
        # Verifica a fondo: prima una funzione sbagliata, poi (viste le prove fallite) quella giusta; le prove scritte dal "collaudatore"
        elif "meticulous test engineer reviewing" in sis: t = "```python\nfrom soluzione import sconto\ndef test_venti_per_cento():\n    assert vicino(sconto(100, 20), 80)\ndef test_zero():\n    assert sconto(50, 0) == 50\n```"
        elif "meticulous test engineer" in sis and "gira" in ult: t = "```python\nfrom soluzione import gira\ndef test_uno():\n    assert gira() == 1\n```"
        elif "meticulous test engineer" in sis and "doppio" in ult: t = "```python\ndef test_positivo():\n    assert doppio(2) == 4\ndef test_negativo():\n    assert doppio(-1) == -2\n```"
        elif "meticulous test engineer" in sis and "JavaScript" in sis: t = "```javascript\ntest('iva al 22', () => assertClose(conIva(100), 122));\ntest('zero', () => assertEqual(conIva(0), 0));\ntest('negativo rifiutato', () => assertThrows(() => conIva(-1)));\n```"
        elif "meticulous test engineer" in sis and "ostinata" in ult: t = "```python\nfrom soluzione import sconto\ndef test_venti_per_cento():\n    assert vicino(sconto(100, 20), 80)\ndef test_zero():\n    assert sconto(50, 0) == 50\ndef test_prova_sbagliata():\n    assert sconto(100, 50) == 60, 'atteso 60'\n```"
        elif "meticulous test engineer" in sis: t = "Ecco le prove.\n```python\nfrom soluzione import sconto\ndef test_venti_per_cento():\n    assert vicino(sconto(100, 20), 80), 'sconto(100, 20) deve dare 80'\ndef test_zero():\n    assert sconto(50, 0) == 50 and date(2024, 1, 1) + timedelta(days=1) == date(2024, 1, 2) and math.isclose(1.0, 1.0)\ndef test_cento():\n    assert sconto(80, 100) == 0\ndef test_negativo_rifiutato():\n    try:\n        sconto(10, -5)\n    except ValueError:\n        return\n    assert False, 'uno sconto negativo deve dare ValueError'\n```"
        elif "meticulous checker of calculations" in sis: t = "```python\ndef test_totale():\n    stated = float('54' if '54' in ANSWER else '34')\n    assert vicino(8 * 3 + 10, stated), 'parcheggio 8 x 3 = 24, cane 10 una volta: 34, non %s' % stated\n```".replace("ANSWER", repr(ult.split("ANSWER:")[1]))
        elif "prove automatiche" in ult and "gira" in str(r["messages"]): t = "```python\ndef gira():\n    return 1\nwhile True:\n    pass\n```"
        elif "prove automatiche" in ult and "doppio" in str(r["messages"]): t = "Peggioro.\n```python\ndef doppio(x):\n    return 0\n```"
        elif "prove automatiche" in ult and "34" in ult: t = "Parcheggio: 8 × 3 = 24 euro. Cane: 10 euro a soggiorno. Totale = 34 euro."
        elif "prove automatiche" in ult and "sconto" in str(r["messages"]): t = "Ho corretto.\n```python\ndef sconto(prezzo, percento):\n    if percento < 0 or percento > 100:\n        raise ValueError('percentuale non valida')\n    return prezzo * (100 - percento) / 100\n```\nGiri: %d messaggi" % len(r["messages"])
        elif "prove automatiche" in ult and "conIva" in str(r["messages"]): t = "```javascript\nfunction conIva(x) {\n  if (x < 0) throw new Error('negativo');\n  return x * 1.22;\n}\n```"
        elif "funzione sconto" in ult: t = "Ecco la funzione.\n```python\ndef sconto(prezzo, percento):\n    # sbagliata apposta\n    return prezzo - percento\n\nif __name__ == '__main__':\n    print(sconto(100, 20))\n```"
        elif "funzione conIva" in ult: t = "```javascript\nfunction conIva(x) {\n  return x * 1.2;\n}\nconsole.log(conIva(100));\n```"
        elif "tre notti con cane" in ult: t = "Parcheggio: 8 × 3 = 24 euro. Cane: 10 × 3 = 30 euro. Totale = 54 euro."
        elif "funzione doppio" in ult: t = "Prima versione.\n```python\ndef doppio(x):\n    return x * 2 if x >= 0 else 0\n```"
        elif "funzione ciclo" in ult: t = "```python\ndef gira():\n    return 1\nwhile True:\n    pass\n```"
        elif "overview that an expert assistant keeps in mind" in sis: t = "Questa raccolta descrive il regolamento e i servizi per gli ospiti: arrivo e partenza, parcheggio a pagamento, spiaggia vicina e garanzie, con orari e prezzi indicati nei documenti forniti."
        elif "an expert assistant that knows one subject" in sis:
            # il modello finto "ragiona" ripetendo la prima conoscenza ricevuta: basta a controllare che arrivi quella giusta
            k = sis.split("KNOWLEDGE", 1)[1]
            if "no entry matches" in k: t = "Mi occupo solo di questo argomento. Panoramica: " + ("sì" if "OVERVIEW:" in sis else "no")
            else:
                prima = k.split("[1]", 1)[1].split("[2]")[0].strip(); t = "Ragionando sulle mie conoscenze: " + (prima.split("A: ", 1)[1] if "A: " in prima else prima.split("\n", 1)[-1])[:200] + " (%d messaggi)" % len(r["messages"])
        elif "knowledge base of an offline help assistant" in sis:
            if "check-in" in ult: t = "Ecco le schede.\n\nQ: A che ora è il check-in?\nV: Quando posso arrivare | Orario di arrivo\nA: Il check-in è dalle 15:00 alle 20:00.\n\nQ: Quanto costa il parcheggio?\nV: Prezzo del posto auto | Si paga per parcheggiare\nA: Il parcheggio costa 8 euro al giorno.\n\nQ: Quanto costa la colazione?\nA: La colazione costa 99 euro.\nM: Si possono portare animali?"
            elif "24 mesi" in ult: t = "Q: Quanto dura la garanzia?\nV: Durata della garanzia | Per quanto tempo vale la garanzia\nA: La garanzia dura 24 mesi."
            else: t = "NONE"
        elif "handover notes from one part" in sis: t = "- appunto della parte " + ult.split("PART ")[1].split(" ")[0]
        elif "handover document" in sis and "appunto della parte" in ult and "wrong language" not in sis and "## Scopo" in sis: t = "## Goal\n\nThe goal of this work is to continue the conversation with the user and keep all the facts that were decided in the chat."
        elif "handover document" in sis: t = "## Scopo\n\nContinuare il lavoro sulla garanzia.\n\n## Decisioni prese\n\n- La garanzia dura 24 mesi.\n\n## Prossimi passi\n\n- Scrivere il modulo di reso. Appunti letti: %d." % ult.count("appunto della parte")
        elif "film director" in sis: t = "TITLE: Il gatto del faro\nCHARACTERS: an orange tabby cat with green eyes and a red collar\nSTYLE: warm sunset light, soft colours\nSHOTS:\n1. The cat sits at the lighthouse door :: the cat walks in, the camera follows\n2. The cat climbs the spiral stairs :: the camera rises with the cat\n3. The cat looks at the sea from the lantern room :: slow zoom out\n4. Extra shot :: not needed"
        elif "You plan long written works" in sis: t = "TITLE: Il faro di Marta\nLANGUAGE: Italian\nSTYLE: Romanzo breve, tono caldo, terza persona al passato.\nFACTS:\n- Marta, 34 anni, guardiana del faro\n- Il faro si trova a Punta Secca\n- Il gatto si chiama Sale\nCHAPTERS:\n1. L'arrivo :: Marta arriva al faro.\n2. La tempesta :: Una notte di burrasca.\n3. Il mattino :: Il mare si calma."
        elif "You plan the sections" in sis: t = "1. Prima parte :: Inizio del capitolo.\n2. Seconda parte :: Fine del capitolo."
        elif "strict editor" in sis: t = "NO: il gatto si chiama Sale, non Pepe" if "Pepe" in ult else "OK"
        elif "running summary" in sis: t = "Marta, guardiana del faro di Punta Secca, vive con il gatto Sale. " + "Finora ha affrontato gli eventi narrati nelle sezioni precedenti con calma e attenzione. " * 2
        elif "author of a long work" in sis:
            n = ult.count("rejected by the reviewer")
            corta = "La tempesta" in ult.split("CURRENT CHAPTER")[1][:40] and "-> 1" in ult and n == 0
            sbagliata = "Il mattino" in ult.split("CURRENT CHAPTER")[1][:40] and "-> 2" in ult and n == 0
            base = "Marta salì la scala del faro di Punta Secca con il gatto %s alle calcagna, e ogni gradino aveva un suono diverso sotto i suoi passi numero %d. "
            if "Guida alle piante" in ult and n == 0: base = "Las plantas de interior necesitan luz y agua para crecer bien en el hogar, y este es el párrafo número %s%d de la guía. "
            t = "Ecco la sezione:\n\n" + ("Troppo corta." if corta else "".join(base % ("Pepe" if sbagliata else "Sale", i) for i in range(34)))
        elif "one language name" in sis: t = "English"
        elif "glossaries for translators" in sis: t = "faro = lighthouse\nMarta = Marta"
        elif "professional translator" in sis:
            src = ult.split("TEXT:\n")[1]
            t = "short" if "blocco difettoso" in src and getattr(H, "visto", 0) == 0 and not setattr(H, "visto", 1) else " ".join("EN_" + w for w in src.split())
        elif "24 mesi" in sis: t = "Dura 24 mesi [1]."
        elif "Rispondi SOLO" in sis and "Rileggi con attenzione" in sis and "orario di apertura" in sis: t = "Apriamo alle 9 [1]."
        elif "Rispondi SOLO" in sis: t = "Non trovo questa informazione nei documenti."
        elif "gioco rotto" in ult and "compare questo errore" not in ult: t = "### FILE: index.html\n```html\n<h1>Rotto</h1><script>nonEsiste()</script>\n```\n"
        elif "compare questo errore" in ult and "brano.json" not in ult: t = "### FILE: index.html\n```html\n<h1>Riparato</h1>\n```\n"
        elif "brano" in ult and "stonato" in ult and "compare questo errore" not in ult: t = "### FILE: brano.json\n```json\n{\"tracce\": [{\"strumento\": \"pianoforte\", \"note\": [[\"H9\", 1]]}]}\n```\n"
        elif "brano" in ult: t = "### FILE: brano.json\n```json\n" + '{"titolo": "Prova allegra", "bpm": 120, "tempo": "4/4", "swing": 0.66, "tracce": [{"nome": "Conga", "strumento": "percussioni", "note": [["conga", 4], ["clave", 4]]}, {"nome": "Melodia", "strumento": "pianoforte", "note": [["C4", 0.5], ["D4", 0.5], ["E4", 1], ["G4", 1], ["C5", 1], ["E4 G4 C5", 2], ["-", 1], ["Sol4", 1]]}, {"nome": "Basso", "strumento": "basso", "note": [["C2", 2], ["G2", 2], ["C2", 4]]}, {"nome": "Ritmo", "strumento": "batteria", "note": [["cassa", 1], ["charleston", 1], ["rullante", 1], ["charleston", 1], ["cassa", 1], ["charleston", 1], ["rullante", 1], ["piatto", 1]]}], "parole": "La la la"}' + "\n```\n"
        elif "controllo automatico ha trovato" in ult.lower(): t = "### FILE: index.html\n```html\n<!doctype html><html><body><script>function f() { return 1 }</script></body></html>\n```\nVisti: " + ult.split("- ")[1][:40]
        elif "pagina sbagliata" in ult: t = "### FILE: index.html\n```html\n<!doctype html><html><body><script>function f( { return 1 }</script></body></html>\n```\n"
        elif "app web" in ult: t = "Ecco\n### FILE: index.html\n```html\n<h1>Ciao</h1>\n```\nFatto."
        elif "lento" in ult: t = "parola " * 200
        else: t = f"Eco: {ult} ({len(r['messages'])} messaggi) à €"
        for i in range(0, len(t), 5):
            self.wfile.write(("data: " + json.dumps({"choices": [{"delta": {"content": t[i:i+5]}}]}) + "\n\n").encode()); self.wfile.flush()
            if "lento" in ult: time.sleep(0.03)
        self.wfile.write(b"data: [DONE]\n\n")
ThreadingHTTPServer(("127.0.0.1", porta), H).serve_forever()
