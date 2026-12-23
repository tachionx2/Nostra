#!/usr/bin/env bash
# App vera in un telefono simulato, collegata a Nostra Server su questo computer.
N=io.github.tachionx2.nostra.prova; mkdir -p foto
adb install -r "$1" || exit 1
foto() { adb exec-out screencap -p > "foto/$1.png"; }
adb shell pm grant $N android.permission.POST_NOTIFICATIONS
adb shell am start -W -n $N/io.github.tachionx2.nostra.MainActivity; sleep 12; foto 1-avvio
python3 scripts/prova_abbina.py; R=$?; sleep 6; foto 2-abbinato
if [ $R = 0 ]; then
  adb forward tcp:9222 localabstract:webview_devtools_remote_$(adb shell pidof $N | tr -d '\r')
  python3 -u scripts/prova_webview.py; R=$?; sleep 2; foto 3-chat
fi
# Modello sul telefono: l'APK vero (arm64) nel telefono simulato, che traduce le istruzioni. Lento, quindi solo informativo.
if [ $R = 0 ] && [ -n "$2" ]; then
  adb uninstall $N; adb install -r "$2" && P=$(adb shell pm list packages io.github.tachionx2.nostra | cut -d: -f2 | tr -d '\r' | head -1)
  adb shell pm grant $P android.permission.POST_NOTIFICATIONS; adb shell am start -W -n $P/io.github.tachionx2.nostra.MainActivity; sleep 25; foto 4-telefono
  for i in $(seq 15); do Q=$(adb shell pidof $P | tr -d '\r'); [ -n "$Q" ] && adb forward tcp:9222 localabstract:webview_devtools_remote_$Q && curl -sf -m 5 http://127.0.0.1:9222/json > /dev/null && break; sleep 4; done
  timeout 900 python3 -u scripts/prova_locale.py && echo "MODELLO SUL TELEFONO: funziona" || echo "::warning::Modello sul telefono non provato nel simulatore"
  foto 5-modello-telefono
  adb shell ps -A | grep -iE 'nostra|llama'; adb shell cat /proc/meminfo | head -3
fi
{ adb logcat -d -b crash | tail -120; adb logcat -d | grep -E "AndroidRuntime|FATAL|chromium|DEBUG|libc|nostra" | tail -120; } > foto/diario.txt
exit $R
