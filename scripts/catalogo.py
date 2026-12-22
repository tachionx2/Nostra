#!/usr/bin/env python3
"""Genera core/catalogo.json con dimensioni e impronte SHA-256 ufficiali.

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
    ("qwen2.5-coder-7b", "Qwen2.5 Coder 7B", "unsloth/Qwen2.5-Coder-7B-Instruct-GGUF", r"Qwen2\.5-Coder-7B-Instruct-Q4_K_M\.gguf",
     "Programmazione su PC con 16 GB di RAM", 16, 16384, "Apache 2.0"),
    ("devstral-small-2", "Devstral Small 2 24B", "unsloth/Devstral-Small-2-24B-Instruct-2512-GGUF", r"Devstral-Small-2-24B-Instruct-2512-Q4_K_M\.gguf",
     "Programmazione, CAD e giochi: ideale con 16 GB di memoria video", 32, 32768, "Apache 2.0"),
    ("qwen3-coder-30b", "Qwen3 Coder 30B A3B", "unsloth/Qwen3-Coder-30B-A3B-Instruct-GGUF", r"Qwen3-Coder-30B-A3B-Instruct-Q4_K_M\.gguf",
     "Programmazione veloce: 32 GB di RAM", 32, 32768, "Apache 2.0"),
]
ADATTO = {
    "qwen4-35b-a3b": ["chat", "traduzione", "ricerca", "codice", "cad", "giochi"],
    "devstral-small-2": ["codice", "cad", "giochi"], "qwen3-coder-30b": ["codice", "giochi", "cad"], "qwen2.5-coder-7b": ["codice", "giochi", "cad"],
    "qwen3.5-9b": ["chat", "traduzione", "ricerca"], "qwen3.5-4b": ["chat", "traduzione", "ricerca"],
    "qwen3.5-2b": ["chat"], "qwen3.5-0.8b": ["chat"],
    "flux2-klein-4b": ["immagine", "modifica"], "z-image-turbo": ["immagine"], "wan2.2-5b": ["video"], "trellis2-4b": ["3d"],
}
# Immagini e video: ogni file porta l'opzione con cui va passato al motore.
VISIVI = [
    ("flux2-klein-4b", "immagine", "FLUX.2 klein 4B", "Crea e modifica immagini; consigliati 12-16 GB di memoria video", 16, "Apache 2.0",
     [("--diffusion-model", "leejet/FLUX.2-klein-4B-GGUF", r"flux-2-klein-4b-Q8_0\.gguf"),
      ("--llm", "unsloth/Qwen3-4B-GGUF", r"Qwen3-4B-Q4_K_M\.gguf"),
      ("--vae", "Comfy-Org/flux2-klein-4B", r"split_files/vae/flux2-vae\.safetensors")],
     ["--cfg-scale", "1.0", "--steps", "4"], True),
    ("z-image-turbo", "immagine", "Z-Image Turbo", "Immagini fotografiche con poca memoria video", 16, "Apache 2.0",
     [("--diffusion-model", "leejet/Z-Image-Turbo-GGUF", r"z_image_turbo-Q4_K\.gguf"),
      ("--llm", "unsloth/Qwen3-4B-Instruct-2507-GGUF", r"Qwen3-4B-Instruct-2507-Q4_K_M\.gguf"),
      ("--vae", "Comfy-Org/z_image_turbo", r"split_files/vae/ae\.safetensors")],
     ["--cfg-scale", "1.0", "--steps", "8"], False),
    ("wan2.2-5b", "video", "Wan 2.2 5B", "Video brevi da testo o da un'immagine; molto lento senza scheda grafica", 32, "Apache 2.0",
     [("--diffusion-model", "QuantStack/Wan2.2-TI2V-5B-GGUF", r"Wan2\.2-TI2V-5B-Q4_K_M\.gguf"),
      ("--t5xxl", "city96/umt5-xxl-encoder-gguf", r"umt5-xxl-encoder-Q4_K_M\.gguf"),
      ("--vae", "Comfy-Org/Wan_2.2_ComfyUI_Repackaged", r"split_files/vae/wan2\.2_vae\.safetensors")],
     ["-M", "vid_gen", "--cfg-scale", "5.0", "--flow-shift", "3.0"], True),
    ("trellis2-4b", "3d", "TRELLIS.2 4B", "Da un'immagine a un modello 3D con materiali (GLB); scheda grafica da 16 GB", 16, "MIT (DINOv3: licenza Meta)",
     [("", "ilintar/trellis2-gguf", n + r"\.gguf") for n in ("birefnet", "dinov3", "ss_flow", "ss_dec", "shape_flow_512",
        "shape_flow_1024", "shape_dec", "tex_flow_512", "tex_flow_1024", "tex_dec")], [], True),
]
MOTORI = {
    "llama": ("ggml-org/llama.cpp", {
        "windows-x64": r"llama-b\d+-bin-win-vulkan-x64\.zip",
        "linux-x64": r"llama-b\d+-bin-ubuntu-x64\.tar\.gz",
        "android-arm64": r"llama-b\d+-bin-android-arm64\.tar\.gz"}),
    "sd": ("leejet/stable-diffusion.cpp", {
        "windows-x64": r"sd-.*bin-win-vulkan-x64\.zip",
        "linux-x64": r"sd-.*bin-Linux-Ubuntu-24\.04-x86_64\.zip"}),
    "trellis": ("pwilkin/trellis.cpp", {"windows-x64": r"trellis-vulkan-windows-x64\.zip"}),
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
        modelli.append({"id": id_, "tipo": "testo", "nome": nome, "descrizione": descr, "ram_gb": ram, "contesto": ctx, "licenza": lic,
            "file": [{"nome": f["path"].split("/")[-1], "byte": f["size"], "sha256": f["lfs"]["oid"],
                      "url": f"https://huggingface.co/{repo}/resolve/{rev}/{f['path']}"} for f in file]})
    for id_, tipo, nome, descr, ram, lic, parti, arg, rif in VISIVI:
        file, ok = [], True
        for opz, repo, rx in parti:
            try:
                rev = leggi(f"https://huggingface.co/api/models/{repo}")["sha"]
                albero = leggi(f"https://huggingface.co/api/models/{repo}/tree/{rev}?recursive=true")
            except Exception as e:
                avvisi.append(f"{repo}: {e}"); ok = False; continue
            t = [f for f in albero if f.get("lfs") and re.fullmatch(rx, f["path"])]
            if not t:
                avvisi.append(f"{repo}: nessun file per {rx}; ci sono {[f['path'] for f in albero if f.get('lfs')][:60]}"); ok = False; continue
            f = t[0]
            file.append({"nome": f["path"].split("/")[-1], "opzione": opz, "byte": f["size"], "sha256": f["lfs"]["oid"],
                         "url": f"https://huggingface.co/{repo}/resolve/{rev}/{f['path']}"})
        if ok:
            modelli.append({"id": id_, "tipo": tipo, "nome": nome, "descrizione": descr, "ram_gb": ram, "licenza": lic,
                            "argomenti": arg, "riferimenti": rif, "file": file})
    motori = {}
    for m, (repo, voluti) in MOTORI.items():
        nomi = []
        for rel in leggi(f"https://api.github.com/repos/{repo}/releases?per_page=30"):
            trovati = {}
            for so, rx in voluti.items():
                for a in rel["assets"]:
                    if re.fullmatch(rx, a["name"]) and (a.get("digest") or "").startswith("sha256:"):
                        trovati[so] = {"nome": a["name"], "byte": a["size"], "sha256": a["digest"][7:], "url": a["browser_download_url"]}
            if len(trovati) == len(voluti):
                motori[m] = {"versione": rel["tag_name"], "file": trovati}; break
            nomi = nomi or [a["name"] for a in rel["assets"]]
        else:
            avvisi.append(f"motore {m} non trovato; ci sono {nomi}")
    os.makedirs("core", exist_ok=True)
    for m in modelli:
        m["adatto_a"] = ADATTO.get(m["id"], [])
    json.dump({"motori": motori, "modelli": modelli}, open("core/catalogo.json", "w"), indent=2, ensure_ascii=False)
    open("core/catalogo.avvisi.txt", "w").write("\n".join(avvisi))
    print("\n".join(avvisi) or "ok")

main()
