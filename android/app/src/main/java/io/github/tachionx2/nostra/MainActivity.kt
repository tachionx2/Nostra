package io.github.tachionx2.nostra

import android.Manifest
import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.print.PrintAttributes
import android.print.PrintManager
import android.provider.MediaStore
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.util.Base64
import android.view.View
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.PermissionRequest
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.app.NotificationCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.File
import java.io.OutputStream
import java.util.Locale

private const val SITO = "https://nostra.locale"

class MainActivity : ComponentActivity() {
    private lateinit var web: WebView
    private val ui = Handler(Looper.getMainLooper())
    private var ponte: JavaScriptReplyProxy? = null
    private var linkInAttesa: String? = null
    private var pronta = false
    private var suScansione: ((String?) -> Unit)? = null
    private var suFile: ValueCallback<Array<Uri>>? = null
    private class Salvataggio(val o: OutputStream, val chiudi: () -> Unit)
    private val salvataggi = HashMap<String, Salvataggio>()

    private val scansione = registerForActivityResult(ScanContract()) { r -> suScansione?.invoke(r.contents); suScansione = null }
    private val scegli = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val molti = r.data?.clipData?.let { c -> Array(c.itemCount) { c.getItemAt(it).uri } }
        suFile?.onReceiveValue(molti ?: WebChromeClient.FileChooserParams.parseResult(r.resultCode, r.data)); suFile = null
    }
    private val permesso = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}
    // Voce: riconoscimento e sintesi sono quelli di Android.
    private var orecchio: SpeechRecognizer? = null
    private var fermaAscolto: (() -> Unit)? = null
    private var bocca: TextToSpeech? = null
    private var boccaPronta = false
    private var suMicrofono: ((Boolean) -> Unit)? = null
    private val microfono = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> suMicrofono?.invoke(ok); suMicrofono = null }

    /** Ascolta una frase. `fine` riceve il testo capito e, se qualcosa non va, il motivo. */
    private fun ascolta(lingua: String, parziale: (String) -> Unit, fine: (String, String) -> Unit) {
        if (!SpeechRecognizer.isRecognitionAvailable(this)) return fine("", "Su questo telefono manca il riconoscimento vocale: installa o attiva un servizio di riconoscimento nelle impostazioni di Android")
        fun parti(senzaRete: Boolean) {
            fermaAscolto?.invoke()
            val o = SpeechRecognizer.createSpeechRecognizer(this)
            orecchio = o
            var chiuso = false
            var ultimo = ""
            fun chiudi(t: String, e: String) {
                if (chiuso) return
                chiuso = true
                runCatching { o.destroy() }
                if (orecchio === o) { orecchio = null; fermaAscolto = null }
                fine(t, e)
            }
            fermaAscolto = { runCatching { o.cancel() }; chiudi(ultimo, "") }
            o.setRecognitionListener(object : RecognitionListener {
                private fun primo(b: Bundle?) = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
                override fun onResults(b: Bundle?) = chiudi(primo(b).ifEmpty { ultimo }, "")
                override fun onPartialResults(b: Bundle?) { val t = primo(b); if (t.isNotEmpty()) { ultimo = t; parziale(t) } }
                override fun onError(e: Int) {
                    when (e) {
                        SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT, SpeechRecognizer.ERROR_CLIENT -> chiudi(ultimo, "")
                        SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> chiudi("", "Per parlare serve il permesso del microfono")
                        SpeechRecognizer.ERROR_RECOGNIZER_BUSY -> chiudi("", "Il riconoscimento vocale è occupato: riprova tra un momento")
                        // Senza i dati della lingua sul telefono si riprova con il servizio in rete.
                        else -> if (senzaRete && !chiuso) { chiuso = true; runCatching { o.destroy() }; ui.post { parti(false) } }
                            else chiudi("", if (e == SpeechRecognizer.ERROR_NETWORK || e == SpeechRecognizer.ERROR_NETWORK_TIMEOUT || e == SpeechRecognizer.ERROR_SERVER) "Il riconoscimento vocale di questo telefono richiede la rete: per usarlo senza rete scarica la lingua nelle impostazioni vocali di Android" else "Riconoscimento vocale non riuscito (errore $e)")
                    }
                }
                override fun onReadyForSpeech(p: Bundle?) {}
                override fun onBeginningOfSpeech() {}
                override fun onRmsChanged(v: Float) {}
                override fun onBufferReceived(b: ByteArray?) {}
                override fun onEndOfSpeech() {}
                override fun onEvent(t: Int, b: Bundle?) {}
            })
            o.startListening(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
                .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
                .putExtra(RecognizerIntent.EXTRA_LANGUAGE, lingua)
                .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
                .putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, senzaRete))
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) parti(true)
        else { suMicrofono = { ok -> if (ok) parti(true) else fine("", "Per parlare serve il permesso del microfono") }; microfono.launch(Manifest.permission.RECORD_AUDIO) }
    }

    /** Legge un testo ad alta voce. `fine` riceve il motivo se non ci riesce. */
    private fun parla(testo: String, lingua: String, fine: (String) -> Unit) {
        fun di() {
            val b = bocca ?: return fine("Sintesi vocale non disponibile")
            runCatching { b.language = Locale.forLanguageTag(lingua) }
            // Il motore accetta testi di lunghezza limitata: si accodano pezzi brevi e conta la fine dell'ultimo.
            val pezzi = Regex("[^.!?;:\\n]{1,300}[.!?;:\\n]*|[^.!?;:\\n]+").findAll(testo).map { it.value.trim() }.filter { it.isNotEmpty() }.toList().ifEmpty { listOf(testo.take(300)) }
            val base = "n${System.nanoTime()}"
            val ultimo = "$base-${pezzi.size - 1}"
            var detto = false
            fun basta(e: String) { if (!detto) { detto = true; fine(e) } }
            b.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                override fun onStart(u: String?) {}
                override fun onDone(u: String?) { if (u == ultimo) basta("") }
                @Deprecated("Richiesto dall'interfaccia") override fun onError(u: String?) { if (u?.startsWith(base) == true) basta("") }
                override fun onStop(u: String?, interrotto: Boolean) { if (u?.startsWith(base) == true) basta("") }
            })
            b.stop()
            pezzi.forEachIndexed { i, p -> b.speak(p, if (i == 0) TextToSpeech.QUEUE_FLUSH else TextToSpeech.QUEUE_ADD, null, "$base-$i") }
        }
        if (boccaPronta) di() else bocca = TextToSpeech(this) { st -> ui.post { boccaPronta = st == TextToSpeech.SUCCESS; if (boccaPronta) di() else fine("Su questo telefono manca la sintesi vocale: installa una voce nelle impostazioni di Android") } }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(stato: Bundle?) {
        super.onCreate(stato)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        val errore = try {
            Ponte.avvia(applicationContext, File(filesDir, "nostra").apply { mkdirs() }.path, applicationInfo.nativeLibraryDir, Chiave.leggi(this))
        } catch (e: Throwable) { e.toString() }
        if (errore.isNotEmpty() || !WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            setContentView(TextView(this).apply { setPadding(48, 160, 48, 48); textSize = 17f; text = errore.ifEmpty { "Aggiorna \"Android System WebView\" dal Play Store e riapri Nostra." } })
            return
        }
        web = WebView(this)
        val cornice = FrameLayout(this).apply { addView(web) }
        setContentView(cornice)
        // La pagina resta sopra la tastiera e sotto la barra di stato.
        ViewCompat.setOnApplyWindowInsetsListener(cornice) { v, i ->
            val b = i.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime() or WindowInsetsCompat.Type.displayCutout())
            v.setPadding(b.left, b.top, b.right, b.bottom); WindowInsetsCompat.CONSUMED
        }
        web.settings.apply { javaScriptEnabled = true; domStorageEnabled = true; allowFileAccess = false; allowContentAccess = false; mediaPlaybackRequiresUserGesture = false }
        WebView.setWebContentsDebuggingEnabled(packageName.endsWith(".prova"))
        // Solo la pagina principale di Nostra puo' parlare con il telefono: i laboratori isolati no.
        WebViewCompat.addWebMessageListener(web, "NostraNativa", setOf(SITO)) { _, m, origine, principale, r ->
            if (principale && origine.toString().trimEnd('/') == SITO) { ponte = r; runCatching { messaggio(JSONObject(m.data ?: "{}"), r) } }
        }
        web.webViewClient = Pagine()
        web.webChromeClient = object : WebChromeClient() {
            // Microfono per la pagina principale di Nostra (Whisper sul PC collegato): mai per i laboratori isolati.
            override fun onPermissionRequest(r: PermissionRequest) {
                val audio = r.resources.filter { it == PermissionRequest.RESOURCE_AUDIO_CAPTURE }.toTypedArray()
                if (audio.isEmpty() || r.origin.toString().trimEnd('/') != SITO) return r.deny()
                ui.post {
                    if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) r.grant(audio)
                    else { suMicrofono = { ok -> if (ok) r.grant(audio) else r.deny() }; microfono.launch(Manifest.permission.RECORD_AUDIO) }
                }
            }
            override fun onShowFileChooser(w: WebView, f: ValueCallback<Array<Uri>>, p: FileChooserParams): Boolean {
                suFile?.onReceiveValue(null); suFile = f
                val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(if (p.acceptTypes.joinToString(",").startsWith("image/")) "image/*" else "*/*")
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, p.mode == FileChooserParams.MODE_OPEN_MULTIPLE)
                return runCatching { scegli.launch(i); true }.getOrElse { suFile = null; false }
            }
        }
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() { web.evaluateJavascript("window.nostraIndietro?.()") { if (it != "true") moveTaskToBack(true) } }
        })
        barre(resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES)
        accogli(intent)
        web.loadUrl("$SITO/index.html")
    }

    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); accogli(intent) }
    override fun onDestroy() { runCatching { orecchio?.destroy(); bocca?.shutdown() }; if (::web.isInitialized) web.destroy(); super.onDestroy() }

    private fun accogli(i: Intent?) {
        val l = i?.data?.takeIf { it.scheme == "nostra" }?.toString() ?: return
        i.data = null
        linkInAttesa = l
        if (pronta) mandaLink()
    }
    private fun mandaLink() {
        val l = linkInAttesa ?: return
        linkInAttesa = null
        ponte?.postMessage(JSONObject().put("evento", "link").put("link", l).toString())
    }

    private fun messaggio(m: JSONObject, r: JavaScriptReplyProxy) {
        val id = m.getLong("id")
        fun di(x: JSONObject) { ui.post { runCatching { r.postMessage(x.put("id", id).toString()) } } }
        fun fine(x: JSONObject = JSONObject()) = di(x.put("fine", true))
        when (m.getString("tipo")) {
            "chiedi" -> Ponte.chiedi(id, if (m.isNull("dove")) "null" else m.get("dove").toString(), m.getJSONObject("req").toString(), Ascolto { t -> if (t == null) fine() else di(JSONObject().put("riga", t)) })
            "biglietto" -> fine(JSONObject().put("dati", Ponte.leggiBiglietto(m.getString("link"))))
            "scansiona" -> {
                suScansione = { t -> fine(JSONObject().put("link", t ?: JSONObject.NULL)) }
                scansione.launch(ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE).setPrompt("Inquadra il codice mostrato da Nostra sul PC").setBeepEnabled(false).setOrientationLocked(false))
            }
            "info" -> fine(JSONObject().put("nome", "${Build.MANUFACTURER.replaceFirstChar { it.uppercase() }} ${Build.MODEL}"))
            "apri" -> {
                val u = Uri.parse(m.getString("url"))
                if (u.scheme == "https" || u.scheme == "http") runCatching { startActivity(Intent(Intent.ACTION_VIEW, u).addCategory(Intent.CATEGORY_BROWSABLE)) }
                fine()
            }
            "condividi" -> { startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, m.getString("testo")), null)); fine() }
            "salva_file" -> fine(try { salva(m); JSONObject() } catch (e: Exception) { JSONObject().put("errore", "Non riesco a salvare: ${e.message}") })
            "notifica" -> { notifica(m.getString("titolo"), m.getString("testo")); fine() }
            "stampa" -> { ui.post { runCatching { val n = m.optString("titolo").ifEmpty { "Nostra" }; (getSystemService(PRINT_SERVICE) as PrintManager).print(n, web.createPrintDocumentAdapter(n), PrintAttributes.Builder().build()) } }; fine() }
            "ascolta" -> ui.post { ascolta(m.optString("lingua").ifEmpty { "it-IT" }, { p -> di(JSONObject().put("parziale", p)) }) { t, e -> fine(JSONObject().put("testo", t).put("errore", if (e.isEmpty()) JSONObject.NULL else e)) } }
            "zitto" -> { ui.post { fermaAscolto?.invoke() }; fine() }
            "parla" -> ui.post { parla(m.optString("testo"), m.optString("lingua").ifEmpty { "it-IT" }) { e -> fine(JSONObject().put("errore", if (e.isEmpty()) JSONObject.NULL else e)) } }
            "taci" -> { ui.post { runCatching { bocca?.stop() } }; fine() }
            "tema" -> { ui.post { barre(m.optBoolean("scuro")) }; fine() }
            "pronta" -> { pronta = true; fine(); mandaLink(); chiediNotifiche() }
            else -> fine()
        }
    }

    /** Icone di sistema leggibili sullo sfondo di Nostra. */
    private fun barre(scuro: Boolean) {
        findViewById<View>(android.R.id.content).setBackgroundColor(if (scuro) 0xFF121516.toInt() else 0xFFF6F7F5.toInt())
        @Suppress("DEPRECATION") run { window.statusBarColor = Color.TRANSPARENT; window.navigationBarColor = Color.TRANSPARENT }
        WindowCompat.getInsetsController(window, window.decorView).apply { isAppearanceLightStatusBars = !scuro; isAppearanceLightNavigationBars = !scuro }
    }

    private fun puoNotificare() = Build.VERSION.SDK_INT < 33 || checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
    private fun chiediNotifiche() {
        val p = getPreferences(MODE_PRIVATE)
        if (Build.VERSION.SDK_INT < 33 || puoNotificare() || p.getBoolean("chiesto", false)) return
        p.edit().putBoolean("chiesto", true).apply()
        permesso.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    /** I file arrivano a pezzi e finiscono nella cartella Download. */
    private fun salva(m: JSONObject) {
        val g = m.getString("gruppo")
        val nome = m.getString("nome").replace(Regex("[\\\\/:*?\"<>|\\p{Cntrl}]"), "_").trim('.', ' ').ifEmpty { "nostra" }
        val s = salvataggi.getOrPut(g) {
            if (Build.VERSION.SDK_INT >= 29) {
                val v = ContentValues().apply { put(MediaStore.MediaColumns.DISPLAY_NAME, nome); put(MediaStore.MediaColumns.MIME_TYPE, m.optString("mime").ifEmpty { "application/octet-stream" }); put(MediaStore.MediaColumns.IS_PENDING, 1) }
                val u = contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v)!!
                Salvataggio(contentResolver.openOutputStream(u)!!) { contentResolver.update(u, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null) }
            } else Salvataggio(File(getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), nome).outputStream()) {}
        }
        s.o.write(Base64.decode(m.getString("dati"), Base64.DEFAULT))
        if (m.optBoolean("ultimo")) { s.o.close(); s.chiudi(); salvataggi.remove(g) }
    }

    @SuppressLint("MissingPermission")
    private fun notifica(titolo: String, testo: String) {
        if (!puoNotificare()) return
        val n = getSystemService(NotificationManager::class.java)
        n.createNotificationChannel(NotificationChannel("lavori", "Lavori finiti", NotificationManager.IMPORTANCE_DEFAULT))
        val apri = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE)
        n.notify(1, NotificationCompat.Builder(this, "lavori").setSmallIcon(R.drawable.notifica).setContentTitle(titolo).setContentText(testo).setAutoCancel(true).setContentIntent(apri).build())
    }

    /** Serve l'interfaccia dai file dell'app: nessuna pagina arriva da internet. */
    private inner class Pagine : WebViewClient() {
        private fun manca() = WebResourceResponse("text/plain", "utf-8", 404, "Non trovato", emptyMap<String, String>(), ByteArrayInputStream(ByteArray(0)))
        override fun shouldInterceptRequest(v: WebView, r: WebResourceRequest): WebResourceResponse? {
            if (r.url.scheme == "data" || r.url.scheme == "blob") return null
            if (r.url.host != "nostra.locale") return manca()
            val p = r.url.path.orEmpty().trimStart('/').ifEmpty { "index.html" }
            if (p.contains("..")) return manca()
            val tipo = when (p.substringAfterLast('.')) {
                "html" -> "text/html"; "js", "mjs" -> "text/javascript"; "css" -> "text/css"; "json" -> "application/json"; "wasm" -> "application/wasm"
                "svg" -> "image/svg+xml"; "png" -> "image/png"; "woff2" -> "font/woff2"; "py" -> "text/plain"; else -> "application/octet-stream"
            }
            val f = runCatching { assets.open(p) }.getOrNull() ?: return manca()
            return WebResourceResponse(tipo, if (tipo.startsWith("text/")) "utf-8" else null, 200, "OK", mapOf("Access-Control-Allow-Origin" to "*", "Cache-Control" to "no-cache"), f)
        }
        override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest) = r.isForMainFrame && r.url.host != "nostra.locale"
        override fun onRenderProcessGone(v: WebView, d: RenderProcessGoneDetail): Boolean { recreate(); return true }
    }
}
