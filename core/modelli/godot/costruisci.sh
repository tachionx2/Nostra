#!/usr/bin/env bash
# Scarica Godot, i modelli di esportazione e crea exe, versione web e APK in uscita/.
set -euo pipefail
V=$(gh release view -R godotengine/godot --json tagName -q .tagName)   # per esempio 4.7.2-stable
D="$HOME/godot-$V"; T="$HOME/.local/share/godot/export_templates/${V/-/.}"
if [ ! -d "$T" ]; then
  mkdir -p "$D" "$T"
  gh release download "$V" -R godotengine/godot -p "Godot_v${V}_linux.x86_64.zip" -p "Godot_v${V}_export_templates.tpz" -D "$D"
  unzip -qo "$D/Godot_v${V}_linux.x86_64.zip" -d "$D"; unzip -qo "$D/Godot_v${V}_export_templates.tpz" -d "$D"; mv "$D"/templates/* "$T"/
fi
G="$D/Godot_v${V}_linux.x86_64"; chmod +x "$G"; mkdir -p uscita build/web
"$G" --headless --path . --import
"$G" --headless --path . --export-release "Windows" "uscita/@FILE@.exe"
"$G" --headless --path . --export-release "Web" build/web/index.html
(cd build/web && zip -qr "../../uscita/@FILE@-web.zip" .)
if [ -n "${ANDROID_HOME:-}" ] && [ -n "${JAVA_HOME:-}" ]; then
  K="$HOME/godot-debug.keystore"
  [ -f "$K" ] || keytool -genkeypair -keystore "$K" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug" 2>/dev/null
  mkdir -p "$HOME/.config/godot"
  printf '[gd_resource type="EditorSettings" format=3]\n\n[resource]\nexport/android/java_sdk_path = "%s"\nexport/android/android_sdk_path = "%s"\n' "$JAVA_HOME" "$ANDROID_HOME" > "$HOME/.config/godot/editor_settings-$(echo "$V" | cut -d. -f1,2 | cut -d- -f1).tres"
  export GODOT_ANDROID_KEYSTORE_DEBUG_PATH="$K" GODOT_ANDROID_KEYSTORE_DEBUG_USER=androiddebugkey GODOT_ANDROID_KEYSTORE_DEBUG_PASSWORD=android
  "$G" --headless --path . --export-debug "Android" "uscita/@FILE@.apk"
fi
for f in "uscita/@FILE@.exe" "uscita/@FILE@-web.zip"; do [ -s "$f" ] || { echo "error: manca $f"; exit 1; }; done
ls -la uscita
