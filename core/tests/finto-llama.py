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
        elif "compare questo errore" in ult: t = "### FILE: index.html\n```html\n<h1>Riparato</h1>\n```\n"
        elif "app web" in ult: t = "Ecco\n### FILE: index.html\n```html\n<h1>Ciao</h1>\n```\nFatto."
        elif "lento" in ult: t = "parola " * 200
        else: t = f"Eco: {ult} ({len(r['messages'])} messaggi) à €"
        for i in range(0, len(t), 5):
            self.wfile.write(("data: " + json.dumps({"choices": [{"delta": {"content": t[i:i+5]}}]}) + "\n\n").encode()); self.wfile.flush()
            if "lento" in ult: time.sleep(0.03)
        self.wfile.write(b"data: [DONE]\n\n")
ThreadingHTTPServer(("127.0.0.1", porta), H).serve_forever()
