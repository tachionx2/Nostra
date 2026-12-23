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
  python3 scripts/prova_webview.py; R=$?; sleep 2; foto 3-chat
fi
adb logcat -d | grep -E "AndroidRuntime|FATAL|chromium" | tail -60 > foto/diario.txt
exit $R
