#!/usr/bin/env python3
"""Genera server/catalogo.json con dimensioni e impronte SHA-256 ufficiali.

Le impronte arrivano da Hugging Face (modelli) e GitHub (motore llama.cpp).
Si esegue da GitHub Actions; se manca un dato il programma si ferma.
"""
import json, os, re, sys, urllib.request

MODELLI = [
    # id, nome, repo, regex del file, descrizione, RAM minima GB, contesto, licenza
    ("qwen3.5-0.8b", "Qwen3.5 0.8B", "unsloth/Qwen3.5-0.8B-GGUF", r"Qwen3\.5-0\.8B-Q4_K_M\.gguf",
     "Piccolissimo: serve a provare che tutto funzioni", 4, 16384, "Apache 2.0"),
    ("qwen3.5-2b", "Qwen3.5 2B", "unsloth/Qwen3.5-2B-GGUF", r"Qwen3\.5-2B-Q4_K_M\.gguf",
     "Veloce anche senza scheda grafica", 8, 16384, "Apache 2.0"),
    ("qwen3.5-4b", "Qwen3.5 4B", "unsloth/Qwen3.5-4B-GGUF", r"Qwen3\.5-4B-Q4_K_M\.gguf",
     "Buon equilibrio per PC con 16 GB di RAM", 12, 16384, "Apache 2.0"),
    ("qwen3.5-9b", "Qwen3.5 9B", "unsloth/Qwen3.5-9B-GGUF", r"Qwen3\.5-9B-Q4_K_M\.gguf",
     "Migliore qualita'; consigliata una scheda grafica da 8 GB", 16, 16384, "Apache 2.0"),
    ("qwen4-35b-a3b", "Qwen4 35B A3B", "unsloth/Qwen4-35B-A3B-GGUF", r".*UD-IQ4_XS.*\.gguf",
     "Il piu' capace: 32 GB di RAM e scheda grafica da 16 GB", 32, 32768, "Apache 2.0"),
]
MOTORE = {
    "windows-x64": r"llama-b\d+-bin-win-vulkan-x64\.zip",
    "linux-x64": r"llama-b\d+-bin-ubuntu-x64\.tar\.gz",
}

def leggi(url):
    r = urllib.request.Request(url, headers={"User-Agent": "nostra-catalogo"})
    if "api.github.com" in url and os.environ.get("GH_TOKEN"):
        r.add_header("Authorization", "Bearer " + os.environ["GH_TOKEN"])
    with urllib.request.urlopen(r, timeout=60) as f:
        return json.load(f)

def main():
    modelli, avvisi = [], []
    for id_, nome, repo, rx, descr, ram, ctx, lic in MODELLI:
        try:
            info = leggi(f"https://huggingface.co/api/models/{repo}")
            rev = info["sha"]
            albero = leggi(f"https://huggingface.co/api/models/{repo}/tree/{rev}?recursive=true")
        except Exception as e:
            avvisi.append(f"{repo}: {e}"); continue
        file = sorted((f for f in albero if f.get("lfs") and re.fullmatch(rx, f["path"])), key=lambda f: f["path"])
        if not file:
            avvisi.append(f"{repo}: nessun file per {rx}; ci sono {[f['path'] for f in albero if f['path'].endswith('.gguf')]}")
            continue
        modelli.append({"id": id_, "nome": nome, "descrizione": descr, "ram_gb": ram, "contesto": ctx, "licenza": lic,
            "file": [{"nome": f["path"].split("/")[-1], "byte": f["size"], "sha256": f["lfs"]["oid"],
                      "url": f"https://huggingface.co/{repo}/resolve/{rev}/{f['path']}"} for f in file]})
    motore = None
    for rel in leggi("https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=30"):
        trovati = {}
        for so, rx in MOTORE.items():
            for a in rel["assets"]:
                if re.fullmatch(rx, a["name"]) and (a.get("digest") or "").startswith("sha256:"):
                    trovati[so] = {"nome": a["name"], "byte": a["size"], "sha256": a["digest"][7:], "url": a["browser_download_url"]}
        if len(trovati) == len(MOTORE):
            motore = {"versione": rel["tag_name"], "file": trovati}; break
    json.dump({"motore": motore, "modelli": modelli}, open("server/catalogo.json", "w"), indent=2, ensure_ascii=False)
    open("server/catalogo.avvisi.txt", "w").write("\n".join(avvisi))
    print("\n".join(avvisi) or "ok")
    if not motore: sys.exit("motore non trovato")

main()
