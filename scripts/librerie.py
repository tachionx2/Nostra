#!/usr/bin/env python3
"""Scarica in web/lib le librerie dell'interfaccia (equazioni, 3D, CAD, Python scientifico).

Con --senza-python-scientifico salta numpy, scipy, sympy e matplotlib (utile senza accesso alla CDN).
"""
import hashlib, io, json, os, sys, tarfile, urllib.request
V = {"katex": "0.19.1", "three": "0.188.0", "replicad": "1.2.2", "replicad-opencascadejs": "1.2.1", "pyodide": "314.0.8", "@breezystack/lamejs": "1.2.7"}
FILE = {
    "katex": {"dist/katex.min.js": "katex/katex.min.js", "dist/katex.min.css": "katex/katex.min.css", "LICENSE": "katex/LICENSE"},
    "three": {"build/three.module.js": "three/three.module.js", "build/three.core.js": "three/three.core.js", "LICENSE": "three/LICENSE",
              **{f"examples/jsm/{x}": f"three/jsm/{x}" for x in ("controls/OrbitControls.js", "loaders/GLTFLoader.js", "loaders/STLLoader.js", "loaders/OBJLoader.js",
                 "exporters/GLTFExporter.js", "exporters/OBJExporter.js", "exporters/STLExporter.js", "utils/BufferGeometryUtils.js", "utils/SkeletonUtils.js", "environments/RoomEnvironment.js", "utils/WebGLTextureUtils.js")}},
    "replicad": {"dist/": "replicad/", "LICENSE": "replicad/LICENSE"},
    "replicad-opencascadejs": {"dist/replicad_single.js": "occ/replicad_single.js", "dist/replicad_single.wasm": "occ/replicad_single.wasm", "LICENSE": "occ/LICENSE"},
    "@breezystack/lamejs": {"dist/lamejs.js": "lamejs/lamejs.js", "LICENSE": "lamejs/LICENSE"},
    "pyodide": {x: f"pyodide/{x}" for x in ("pyodide.mjs", "pyodide.asm.mjs", "pyodide.asm.wasm", "python_stdlib.zip", "pyodide-lock.json")},
}
QUI = os.path.join(os.path.dirname(__file__), "..", "web", "lib")

def leggi(u):
    with urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "nostra"}), timeout=180) as r:
        return r.read()
def scrivi(p, b):
    p = os.path.join(QUI, p); os.makedirs(os.path.dirname(p), exist_ok=True); open(p, "wb").write(b)

for nome, ver in V.items():
    t = tarfile.open(fileobj=io.BytesIO(leggi(f"https://registry.npmjs.org/{nome}/-/{nome.split('/')[-1]}-{ver}.tgz")))
    presi = set()
    for m in t.getmembers():
        n = m.name.split("/", 1)[-1]
        if not m.isfile(): continue
        for da, a in FILE[nome].items():
            if n == da or (da.endswith("/") and n.startswith(da) and n.endswith(".js")):
                scrivi(a if n == da else a + n[len(da):], t.extractfile(m).read()); presi.add(da)
        if nome == "katex" and n.startswith("dist/fonts/") and n.endswith(".woff2"):
            scrivi("katex/" + n[5:], t.extractfile(m).read())
    manca = [x for x in FILE[nome] if x not in presi and "LICENSE" not in x and "WebGLTextureUtils" not in x]
    if manca: sys.exit(f"{nome}: mancano {manca}")
    print(nome, ver)

if "--senza-python-scientifico" not in sys.argv:
    lock = json.load(open(os.path.join(QUI, "pyodide/pyodide-lock.json")))
    da_fare, fatti = ["numpy", "scipy", "sympy", "matplotlib"], {}
    while da_fare:
        n = da_fare.pop()
        if n in fatti: continue
        p = lock["packages"][n]; fatti[n] = p; da_fare += p["depends"]
    for n, p in fatti.items():
        u = p["file_name"] if p["file_name"].startswith("https://") else f"https://cdn.jsdelivr.net/pyodide/v{V['pyodide']}/full/{p['file_name']}"
        b = leggi(u)
        if hashlib.sha256(b).hexdigest() != p["sha256"]: sys.exit(f"{n}: impronta diversa")
        p["file_name"] = p["file_name"].split("/")[-1]
        scrivi("pyodide/" + p["file_name"], b)
        print("python", n, len(b))
    lock["packages"] = fatti
    scrivi("pyodide/pyodide-lock.json", json.dumps(lock).encode())
