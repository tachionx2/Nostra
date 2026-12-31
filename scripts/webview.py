"""Comanda la WebView dell'app attraverso gli strumenti di sviluppo (solo versione di prova)."""
import json, time, urllib.request, websocket
w = None; n = 0
def collega():
    global w
    for tentativo in range(20):  # il collegamento con la WebView puo' tardare
        try: p = next(x for x in json.load(urllib.request.urlopen("http://127.0.0.1:9222/json", timeout=10)) if "nostra.locale" in x["url"]); break
        except Exception:
            if tentativo == 19: raise
            time.sleep(3)
    w = websocket.create_connection(p["webSocketDebuggerUrl"], suppress_origin=True, timeout=300)
collega()
def riaggancia():
    """Se il processo dell'app e' cambiato (chiuso dal simulatore o caduto) la porta degli strumenti va ricollegata; il diario dice perche'."""
    import subprocess
    N = "io.github.tachionx2.nostra.prova"
    try:
        print("::warning::Collegamento con l'app caduto nel simulatore. Diario:\n" + subprocess.run("adb logcat -d -b crash | tail -40; adb logcat -d -b events | grep -E 'am_proc_died|am_kill|am_crash|am_low_memory|am_anr' | tail -12; adb logcat -d | grep -E 'lmkd|lowmemorykiller|has died|Fatal signal|F DEBUG|F libc|tombstone|panicked|nostra' | tail -40; adb shell cat /proc/meminfo | head -4", shell=True, capture_output=True, text=True, timeout=60).stdout[-7000:])
        pid = subprocess.run(["adb", "shell", "pidof", N], capture_output=True, text=True, timeout=30).stdout.strip()
        if not pid:
            subprocess.run(["adb", "shell", "am", "start", "-W", "-n", N + "/io.github.tachionx2.nostra.MainActivity"], timeout=120); time.sleep(12)
            pid = subprocess.run(["adb", "shell", "pidof", N], capture_output=True, text=True, timeout=30).stdout.strip()
        subprocess.run(["adb", "forward", "tcp:9222", "localabstract:webview_devtools_remote_" + pid], timeout=30)
    except Exception as z: print("riaggancio non riuscito:", z)
def js(e):
    global n
    # Il simulatore a volte lascia cadere il collegamento con gli strumenti: se la pagina c'e' ancora ci si ricollega, altrimenti l'errore resta.
    for giro in range(3):
        try:
            n += 1; w.send(json.dumps({"id": n, "method": "Runtime.evaluate", "params": {"expression": e, "awaitPromise": True, "returnByValue": True}}))
            while True:
                m = json.loads(w.recv())
                if m.get("id") == n: return m["result"]["result"].get("value")
        except (websocket.WebSocketConnectionClosedException, ConnectionError, BrokenPipeError) as x:
            if giro == 2: raise
            print("collegamento con la WebView caduto, mi ricollego:", x); time.sleep(3); riaggancia(); collega()
