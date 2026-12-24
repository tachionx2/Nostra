#!/usr/bin/env python3
"""Motore finto per immagini e video: stessa riga di comando di sd-cli, file veri ma semplici."""
import sys, os, json, zlib, struct, subprocess, hashlib
a = sys.argv[1:]
def val(k, d=None): return a[a.index(k) + 1] if k in a else d
usc, w, h, p = val("-o"), int(val("-W", 64)), int(val("-H", 64)), val("-p", "")
if os.environ.get("NOSTRA_SD_LOG"):
    open(os.environ["NOSTRA_SD_LOG"], "a").write(json.dumps({"uscita": os.path.basename(usc), "p": p, "r": a.count("-r"), "i": "-i" in a, "fine": "--end-img" in a, "video": val("-M") == "vid_gen", "w": w, "h": h}) + "\n")
print("  |==========| 1/2 - 1.0s/it"); print("  |==========| 2/2 - 1.0s/it"); sys.stdout.flush()
c = hashlib.sha256(p.encode()).digest()[:3]
if usc.endswith(".png"):
    riga = b"\x00" + bytes(c) * w
    def pezzo(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    open(usc, "wb").write(b"\x89PNG\r\n\x1a\n" + pezzo(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + pezzo(b"IDAT", zlib.compress(riga * h)) + pezzo(b"IEND", b""))
else:
    sec = int(val("--video-frames", 25)) / int(val("--fps", 24))
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", f"color=c=0x{c.hex()}:s={w}x{h}:r=24", "-t", f"{sec:.3f}", "-c:v", "mpeg4", "-f", "matroska", usc], check=True)
