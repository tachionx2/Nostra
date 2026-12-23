#!/usr/bin/env python3
"""Mette nell'app Android il motore llama.cpp ufficiale (impronta verificata)."""
import hashlib, io, json, os, sys, tarfile, urllib.request
d = sys.argv[1]; f = json.load(open("core/catalogo.json"))["motori"]["llama"]["file"]["android-arm64"]
b = urllib.request.urlopen(f["url"]).read()
if hashlib.sha256(b).hexdigest() != f["sha256"]: sys.exit("impronta diversa: archivio rifiutato")
os.makedirs(d, exist_ok=True); t = tarfile.open(fileobj=io.BytesIO(b))
for m in t.getmembers():
    n = os.path.basename(m.name)
    if n == "llama-server": n = "libllama-server.so"
    elif not (n.startswith("lib") and n.endswith(".so")): continue
    elif n.endswith("-impl.so") and "server" not in n: continue  # altri programmi di llama.cpp, qui inutili
    x = t.extractfile(m)
    if x: open(os.path.join(d, n), "wb").write(x.read()); print(n)
if not os.path.exists(os.path.join(d, "libllama-server.so")): sys.exit("manca llama-server")
