package io.github.tachionx2.nostra

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Identita' del telefono: 32 byte casuali, cifrati con una chiave che non lascia mai il chip. */
object Chiave {
    private const val NOME = "nostra"
    private fun cassaforte(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(NOME, null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply {
            init(KeyGenParameterSpec.Builder(NOME, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build())
        }.generateKey()
    }
    fun leggi(c: Context): ByteArray {
        val f = File(c.noBackupFilesDir, "identita")
        if (f.exists()) runCatching {
            val b = f.readBytes()
            val x = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, cassaforte(), GCMParameterSpec(128, b, 0, 12)) }
            return x.doFinal(b, 12, b.size - 12)
        } // chiave del chip persa (per esempio dopo un ripristino): se ne crea una nuova e si riabbina
        val k = ByteArray(32).also { SecureRandom().nextBytes(it) }
        val x = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, cassaforte()) }
        f.writeBytes(x.iv + x.doFinal(k))
        return k
    }
}
