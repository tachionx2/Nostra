#!/usr/bin/env bash
# Avvia l'app molte volte, da nuova e gia' usata, e conta le chiusure improvvise.
adb logcat -G 16M; adb install -r "$1" || exit 1
P=$(adb shell pm list packages io.github.tachionx2.nostra | cut -d: -f2 | tr -d '\r' | head -1); male=0
for i in $(seq "${2:-20}"); do
  [ $((i % 2)) = 1 ] && adb shell pm clear "$P" > /dev/null || adb shell am force-stop "$P"
  adb shell pm grant "$P" android.permission.POST_NOTIFICATIONS
  adb shell am start -W -n "$P/io.github.tachionx2.nostra.MainActivity" > /dev/null; sleep 14
  if [ -n "$(adb shell pidof "$P" | tr -d '\r')" ]; then echo "avvio $i: ok"; else echo "avvio $i: CHIUSA"; male=$((male+1)); fi
done
echo "chiusure improvvise: $male"; adb logcat -d -b crash | tail -260
[ $male = 0 ]
