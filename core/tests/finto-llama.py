#!/usr/bin/env python3
"""Motore finto per le prove: stessa interfaccia di llama-server."""
import sys, json, os, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
a = sys.argv; porta = int(a[a.index("--port") + 1]); chiave = os.environ["LLAMA_API_KEY"]
class H(BaseHTTPRequestHandler):
    def log_message(self, *x): pass
    def do_GET(self):
        self.send_response(200); self.end_headers(); self.wfile.write(b"{}")
    def do_POST(self):
        r = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.headers.get("Authorization") != "Bearer " + chiave:
            self.send_response(401); self.end_headers(); return
        ult = r["messages"][-1]["content"]; sis = r["messages"][0]["content"]
        self.send_response(200); self.end_headers()
        if not r.get("stream"):
            self.wfile.write(json.dumps({"choices": [{"message": {"content": "optical metasurface"}}]}).encode()); return
        if "24 mesi" in sis: t = "Dura 24 mesi [1]."
        elif "Rispondi SOLO" in sis: t = "Non trovo questa informazione nei documenti."
        elif "gioco rotto" in ult and "compare questo errore" not in ult: t = "### FILE: index.html\n```html\n<h1>Rotto</h1><script>nonEsiste()</script>\n```\n"
        elif "compare questo errore" in ult and "brano.json" not in ult: t = "### FILE: index.html\n```html\n<h1>Riparato</h1>\n```\n"
        elif "brano" in ult and "stonato" in ult and "compare questo errore" not in ult: t = "### FILE: brano.json\n```json\n{\"tracce\": [{\"strumento\": \"pianoforte\", \"note\": [[\"H9\", 1]]}]}\n```\n"
        elif "brano" in ult: t = "### FILE: brano.json\n```json\n" + '{"titolo": "Prova allegra", "bpm": 120, "tempo": "4/4", "swing": 0.66, "tracce": [{"nome": "Conga", "strumento": "percussioni", "note": [["conga", 4], ["clave", 4]]}, {"nome": "Melodia", "strumento": "pianoforte", "note": [["C4", 0.5], ["D4", 0.5], ["E4", 1], ["G4", 1], ["C5", 1], ["E4 G4 C5", 2], ["-", 1], ["Sol4", 1]]}, {"nome": "Basso", "strumento": "basso", "note": [["C2", 2], ["G2", 2], ["C2", 4]]}, {"nome": "Ritmo", "strumento": "batteria", "note": [["cassa", 1], ["charleston", 1], ["rullante", 1], ["charleston", 1], ["cassa", 1], ["charleston", 1], ["rullante", 1], ["piatto", 1]]}], "parole": "La la la"}' + "\n```\n"
        elif "app web" in ult: t = "Ecco\n### FILE: index.html\n```html\n<h1>Ciao</h1>\n```\nFatto."
        elif "lento" in ult: t = "parola " * 200
        else: t = f"Eco: {ult} ({len(r['messages'])} messaggi) à €"
        for i in range(0, len(t), 5):
            self.wfile.write(("data: " + json.dumps({"choices": [{"delta": {"content": t[i:i+5]}}]}) + "\n\n").encode()); self.wfile.flush()
            if "lento" in ult: time.sleep(0.03)
        self.wfile.write(b"data: [DONE]\n\n")
ThreadingHTTPServer(("127.0.0.1", porta), H).serve_forever()
