#!/usr/bin/env python3
"""Riconoscimento vocale finto: stessa riga di comando di whisper-cli. Controlla che l'audio sia un WAV a 16 kHz e "sente" una frase fissa."""
import sys, wave
a = sys.argv[1:]
w = wave.open(a[a.index("-f") + 1])
assert w.getframerate() == 16000 and w.getnchannels() == 1 and w.getsampwidth() == 2, "audio non adatto a Whisper"
sec = w.getnframes() / 16000
print("\n [musica] Quanto dura la garanzia? (%s, %.1f secondi)\n" % (a[a.index("-l") + 1], sec) if sec > 0.2 else "[BLANK_AUDIO]")
