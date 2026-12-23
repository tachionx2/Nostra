package io.github.tachionx2.nostra

import android.content.Context

/** Riceve le risposte, una riga alla volta; null quando sono finite. */
fun interface Ascolto { fun riga(testo: String?) }

/** Funzioni scritte in Rust (cartella jni). */
object Ponte {
    init { System.loadLibrary("nostra") }
    @JvmStatic external fun avvia(ctx: Context, cartella: String, librerie: String, chiave: ByteArray): String
    @JvmStatic external fun chiedi(id: Long, dove: String, richiesta: String, ascolto: Ascolto)
    @JvmStatic external fun annulla(id: Long)
    @JvmStatic external fun leggiBiglietto(link: String): String
}
