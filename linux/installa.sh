#!/bin/sh
# Installa Nostra per l'utente corrente (Ubuntu, Linux Mint, Debian e simili). Non servono permessi di amministratore.
set -e
QUI=$(cd "$(dirname "$0")" && pwd)
DEST="$HOME/.local/share/nostra"
mkdir -p "$DEST" "$HOME/.local/share/applications" "$HOME/.local/bin"
cp "$QUI/Nostra" "$DEST/Nostra"
chmod +x "$DEST/Nostra"
# Il riconoscimento vocale locale (Whisper) sta accanto a Nostra.
if [ -f "$QUI/whisper-cli" ]; then cp "$QUI/whisper-cli" "$DEST/whisper-cli"; chmod +x "$DEST/whisper-cli"; fi
ln -sf "$DEST/Nostra" "$HOME/.local/bin/nostra"
cat > "$HOME/.local/share/applications/nostra.desktop" <<FINE
[Desktop Entry]
Type=Application
Name=Nostra
Comment=AI locale
Exec=$DEST/Nostra
Terminal=false
Categories=Utility;
FINE
if [ "$1" = "--avvio-automatico" ]; then mkdir -p "$HOME/.config/autostart"; cp "$HOME/.local/share/applications/nostra.desktop" "$HOME/.config/autostart/nostra.desktop"; fi
echo "Nostra è installata: cercala nel menu delle applicazioni, oppure avviala con: $DEST/Nostra"
echo "Per avviarla da sola all'accensione: sh installa.sh --avvio-automatico"
